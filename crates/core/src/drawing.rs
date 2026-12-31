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
    drawn: u32,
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
    pub(crate) fn start_drawing(&mut self, player: PlayerId, n: u32, applied: Vec<Applied>) {
        self.agenda.push(Task::Drawing(Drawing {
            player,
            left: n,
            drawn: 0,
            whole: true,
            counted: false,
            applied,
        }));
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

    /// What can happen instead of the next draw.
    fn instead_of_draw(&self, d: &Drawing) -> Vec<Ruled> {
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
            if !std::mem::replace(&mut d.counted, true) && d.applied.is_empty() {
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
            let chosen = match answer.take() {
                Some(Choice::Object(id)) => open.iter().position(|r| r.source == id),
                Some(Choice::Replacement { index, .. }) => Some(index),
                Some(_) => None,
                None if open.is_empty() => None,
                None => {
                    let one = what(&open[0]);
                    // The same ability that was activated twice is one option,
                    // but not if it has other targets.
                    let twice = |a: &Ruled, b: &Ruled| a.source == b.source && a.rule == b.rule;
                    let new = |(i, r): &(usize, &Ruled)| {
                        let same = |o: &Ruled| twice(o, r) && o.ctx().targets == r.ctx().targets;
                        !open[..*i].iter().any(same)
                    };
                    let shown: Vec<_> = open.iter().enumerate().filter(new).collect();
                    // The order does not matter for several of the same.
                    let same = shown.len() == 1 || only_draws(&one) && open.iter().all(|r| what(r) == one);
                    if one.optional || !same {
                        let instead = shown.iter().map(|(_, r)| what(r).effects.clone()).collect();
                        let option = |(index, r): &(usize, &Ruled)| {
                            let source = r.source;
                            match shown.iter().filter(|(_, o)| o.source == source).count() {
                                1 => Choice::Object(source),
                                _ => Choice::Replacement { source, index: *index },
                            }
                        };
                        let mut options: Vec<_> = shown.iter().map(option).collect();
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
            d.drawn += 1;
            let then = self.as_drawn(p, card);
            if !then.is_empty() {
                self.agenda.push(Task::Drawing(d));
                self.agenda.extend(then);
                return;
            }
        }
        let resolving = |t: &&mut Task| matches!(t, Task::Effects { .. });
        if let Some(Task::Effects { ctx, .. }) = self.agenda.iter_mut().rev().find(resolving) {
            add_to(&mut ctx.done, Target::Player(p), d.drawn);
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
            that_player: Some(d.player),
            amount: n as i32,
            applied,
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
        let Some(&top) = self.player(p).library.last() else {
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
