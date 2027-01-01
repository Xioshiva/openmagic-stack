//! Drawing cards one at a time, and what happens instead (rules 121 and 614.11).

use crate::card::*;
use crate::decision::*;
use crate::effects::{add_to, EffectCtx};
use crate::event::Event;
use crate::game::*;
use crate::players::Ruled;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Something that has already changed a draw, and what it is from. It does not
/// change what became of that draw again (rule 614.5).
pub(crate) type Applied = (ObjectId, Arc<InsteadOfDraw>);

/// A player who draws some cards.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Drawing {
    pub player: PlayerId,
    left: u32,
    drawn: Vec<ObjectId>,
    /// Whether it is still about all these cards at once (rule 121.2a).
    whole: bool,
    /// Whether the next draw counts already.
    counted: bool,
    /// What has changed the draw that all of this happens instead of.
    applied: Vec<Applied>,
}

/// What a player has drawn lately.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Draws {
    /// Cards drawn in this step.
    step: u32,
    /// How many times they would draw a card this turn, and without the first
    /// card of the draw step.
    turn: u32,
    apart: u32,
}

fn only_draws(change: &InsteadOfDraw) -> bool {
    !change.optional && matches!(change.effects[..], [Effect::Draw { .. }])
}

impl Game {
    pub(crate) fn start_drawing(&mut self, player: PlayerId, n: u32) {
        self.agenda.push(Task::Drawing(Drawing {
            player,
            left: n,
            drawn: vec![],
            whole: true,
            counted: false,
            applied: vec![],
        }));
    }

    /// The resolving effect lets these players draw, the first one first.
    pub(crate) fn let_them_draw(&mut self, each: Vec<(PlayerId, u32)>, applied: Vec<Applied>) {
        let Some(Task::Effects { ctx, .. }) = self.agenda.last_mut() else {
            return;
        };
        // "If you didn't draw cards this way"
        ctx.did = false;
        (ctx.done, ctx.drawn) = (vec![], vec![]);
        // The first card takes the place of the one that is not drawn (rule 616.1f).
        let counted = ctx.instead_of.filter(|p| each.iter().any(|(q, n)| p == q && *n > 0));
        if counted.is_some() {
            ctx.instead_of = None;
        }
        for (player, left) in each.into_iter().rev() {
            self.agenda.push(Task::Drawing(Drawing {
                player,
                left,
                drawn: vec![],
                whole: true,
                counted: counted == Some(player),
                applied: applied.clone(),
            }));
        }
    }

    /// Nothing is counted for a new turn or step.
    pub(crate) fn forget_draws(&mut self, turn: bool) {
        for p in &mut self.players {
            p.draws = match turn {
                true => Draws::default(),
                false => Draws { step: 0, ..p.draws },
            };
        }
    }

    /// Whether this would be the first card of the player's draw step.
    fn first_of_draw_step(&self, p: PlayerId) -> bool {
        self.step == Step::Draw && self.active == p && self.player(p).draws.step == 0
    }

    /// Whether the card that this player has just drawn was that one.
    pub(crate) fn drew_first_of_draw_step(&self, p: PlayerId) -> bool {
        self.step == Step::Draw && self.active == p && self.player(p).draws.step == 1
    }

    /// The matching card whose cycling ability lets the player draw right now.
    fn cycled(&self, p: PlayerId, what: &Filter, r: &Ruled) -> Option<ObjectId> {
        let ctx = self.cause().filter(|c| c.controller == p)?;
        let cycling = matches!(ctx.ability.as_deref(), Some(Ability::Activated(a)) if a.cycling);
        (cycling && self.look().matches(ctx.source, what, r.pov())).then_some(ctx.source)
    }

    /// What can happen instead of the next draw.
    pub(crate) fn instead_of_draw(&self, d: &Drawing) -> Vec<Ruled> {
        let p = d.player;
        let draws = self.player(p).draws;
        let fits = |r: &&Ruled| {
            let PlayerRule::InsteadOfDraw(i) = &r.rule else {
                return false;
            };
            let first = if i.except_first_in_draw_step {
                draws.apart
            } else {
                draws.turn
            } == 1;
            i.at_least.is_none_or(|n| d.whole && d.left >= n)
                && (!i.first || first)
                && !(i.except_first_in_draw_step && self.first_of_draw_step(p))
                && i.cycling.as_ref().is_none_or(|f| self.cycled(p, f, r).is_some())
                && !d.applied.iter().any(|(id, x)| *id == r.source && x == i)
        };
        let look = self.look();
        let mut all: Vec<Ruled> = look.rules_of(p).filter(fits).cloned().collect();
        // Dredge that something else gave to a card.
        let mut given = vec![];
        for id in &self.player(p).graveyard {
            let known = |a: &Arc<Ability>| self.beyond.get(id).is_some_and(|c| c.abilities.contains(a));
            for a in look.chars(*id).iter().flat_map(|c| &c.abilities) {
                match &**a {
                    Ability::In {
                        zone: Zone::Graveyard,
                        ability,
                    } if !known(ability) => {
                        self.rules_from(ability, p, *id, &mut given);
                    }
                    _ => {}
                }
            }
        }
        all.extend(given.into_iter().filter(|r| fits(&r)));
        // First what is about all the cards (rule 616.1g).
        let whole = |r: &Ruled| matches!(&r.rule, PlayerRule::InsteadOfDraw(i) if i.at_least.is_some());
        if all.iter().any(whole) {
            all.retain(whole);
        }
        all
    }

    pub(crate) fn go_on_drawing(&mut self, mut d: Drawing, mut answer: Option<Choice>) {
        let p = d.player;
        while d.left > 0 && !self.player(p).lost && self.can_draw(p) {
            if !std::mem::replace(&mut d.counted, true) {
                let apart = u32::from(!self.first_of_draw_step(p));
                let draws = &mut self.players[p.0 as usize].draws;
                draws.turn += 1;
                draws.apart += apart;
            }
            let mut open = self.instead_of_draw(&d);
            let what = |r: &Ruled| match &r.rule {
                PlayerRule::InsteadOfDraw(i) => i.clone(),
                _ => unreachable!(),
            };
            // The same ability that was activated twice is one option, but not if
            // it has other targets.
            let twice = |a: &Ruled, b: &Ruled| {
                let about = |r: &Ruled| (r.source, r.pov().you, r.ctx().targets.clone());
                a.rule == b.rule && about(a) == about(b)
            };
            let new = |i: &usize| !open[..*i].iter().any(|r| twice(r, &open[*i]));
            let shown: Vec<usize> = (0..open.len()).filter(new).collect();
            // What each of them is called: the same permanent can have several.
            let options: Vec<Choice> = shown
                .iter()
                .map(|&index| {
                    let source = open[index].source;
                    match shown.iter().filter(|i| open[**i].source == source).count() {
                        1 => Choice::Object(source),
                        _ => Choice::Replacement { source, index },
                    }
                })
                .collect();
            let chosen = match answer.take() {
                Some(c) => options.iter().position(|o| *o == c).map(|i| shown[i]),
                None if open.is_empty() => None,
                None => {
                    let one = what(&open[0]);
                    // The order does not matter for several of the same, unless
                    // other players draw for them.
                    let alike = |r: &Ruled| what(r) == one && r.pov().you == open[0].pov().you;
                    let same = shown.len() == 1 || only_draws(&one) && open.iter().all(alike);
                    if one.optional || !same {
                        let instead = shown.iter().map(|i| what(&open[*i]).effects.clone()).collect();
                        let mut options = options;
                        if open.iter().all(|r| what(r).optional) {
                            options.push(Choice::Done);
                        }
                        self.ask(p, DecisionKind::InsteadOfDraw { instead }, options, Task::Drawing(d));
                        return;
                    }
                    Some(0)
                }
            };
            d.counted = false;
            if let Some(i) = chosen {
                self.replace_draw(d, open.swap_remove(i));
                return;
            }
            d.whole = false;
            d.left -= 1;
            let Some(card) = self.draw_one(p) else { continue };
            d.drawn.push(card);
            let then = self.as_drawn(p, card);
            if !then.is_empty() {
                self.agenda.push(Task::Drawing(d));
                self.agenda.extend(then);
                return;
            }
        }
        // "Cards drawn this way" are also those that something else added, and those
        // of an offer to somebody else (rule 614.6).
        let mut inner: Option<(ObjectId, ObjectId)> = None;
        let mut instead = false;
        for t in self.agenda.iter_mut().rev() {
            let Task::Effects { ctx, .. } = t else { continue };
            let here = (ctx.source, ctx.item);
            if inner.is_some_and(|x| x != here) {
                break;
            }
            ctx.did |= !d.drawn.is_empty();
            add_to(&mut ctx.done, Target::Player(p), d.drawn.len() as u32);
            // But what an effect does with the card that it draws is not for one that
            // is drawn instead (rule 121.6c).
            if !instead {
                ctx.drawn.extend(&d.drawn);
            }
            instead |= !ctx.applied.is_empty();
            inner = ctx.applied.is_empty().then_some(here);
            // What a thief has drawn was not drawn by whoever it is about.
            if inner.is_none() && ctx.that_player != Some(p) {
                break;
            }
        }
    }

    fn replace_draw(&mut self, mut d: Drawing, r: Ruled) {
        let PlayerRule::InsteadOfDraw(change) = &r.rule else {
            return;
        };
        let mut applied = d.applied.clone();
        applied.push((r.source, change.clone()));
        let n = if change.at_least.is_some() { d.left } else { 1 };
        d.left -= n;
        d.whole = false;
        let ctx = EffectCtx {
            that: (change.cycling.as_ref()).and_then(|f| self.cycled(d.player, f, &r)),
            that_player: Some(d.player),
            amount: n as i32,
            applied,
            instead_of: Some(d.player),
            ..r.ctx()
        };
        let queue = change.effects.clone().into();
        if change.once {
            self.floating.retain(|f| Some(f.timestamp) != r.lasting);
            self.dirty = true;
        }
        self.agenda.push(Task::Drawing(d));
        self.agenda.push(Task::Effects { ctx, queue });
    }

    /// Draws a card. An empty library is noted (rule 121.4).
    pub(crate) fn draw_one(&mut self, p: PlayerId) -> Option<ObjectId> {
        let library = &self.player(p).library;
        let top = match self.any_rule(p, |r| r.rule == PlayerRule::DrawsFromBottom) {
            true => library.first(),
            false => library.last(),
        };
        let Some(&top) = top else {
            self.players[p.0 as usize].drew_from_empty = true;
            return None;
        };
        let card = self.move_objects(vec![Move::new(top, Zone::Hand)])[0]?;
        self.players[p.0 as usize].draws.step += 1;
        self.emit(Event::Drew { player: p, card });
        Some(card)
    }

    /// What can be done with a card as it is drawn (rules 121.9 and 702.94a).
    fn as_drawn(&mut self, p: PlayerId, card: ObjectId) -> Vec<Task> {
        self.refresh();
        let first = self.cards_drawn(p) == 1;
        let look = self.look();
        let mut out = vec![];
        let mut add = |source: ObjectId, a: &Arc<Ability>| {
            let Ability::AsDrawn {
                what,
                first: only,
                effects,
            } = &**a
            else {
                return;
            };
            let ctx = EffectCtx {
                that: Some(card),
                that_player: Some(p),
                ability: Some(a.clone()),
                ..EffectCtx::new(source, p)
            };
            if (first || !only) && look.matches(card, what, ctx.pov()) {
                let queue = effects.clone().into();
                out.push(Task::Effects { ctx, queue });
            }
        };
        for (id, c) in self.cache.iter() {
            if c.controller == p {
                c.abilities.iter().for_each(|a| add(*id, a));
            }
        }
        for a in look.chars(card).iter().flat_map(|c| &c.abilities) {
            if let Ability::In {
                zone: Zone::Hand,
                ability,
            } = &**a
            {
                add(card, ability);
            }
        }
        out
    }
}
