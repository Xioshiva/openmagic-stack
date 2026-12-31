//! Triggered abilities (rule 603).

use crate::card::*;
use crate::cast::{CastKind, Casting};
use crate::chars::*;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// An ability that has triggered and waits to go on the stack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Waiting {
    pub controller: PlayerId,
    pub ability: Arc<Ability>,
    pub ctx: EffectCtx,
}

#[derive(Default)]
struct About {
    that: Option<ObjectId>,
    player: Option<PlayerId>,
    amount: u32,
    follow: bool,
}

impl Look<'_> {
    fn triggers(&self, t: &Trigger, ev: &Event, pov: Pov, looking_back: bool) -> Option<About> {
        let you = pov.you;
        let about = |that: Option<ObjectId>, player: Option<PlayerId>, amount: u32| {
            Some(About {
                that,
                player,
                amount,
                follow: false,
            })
        };
        let object = |id: ObjectId, f: &Filter| {
            self.matches(id, f, pov).then(|| About {
                that: Some(id),
                player: self.controller(id),
                ..About::default()
            })
        };
        match (t, ev) {
            (
                Trigger::Enters(f),
                Event::Moved {
                    new: Some(id),
                    to: Zone::Battlefield,
                    ..
                },
            ) if !looking_back => object(*id, f),
            (
                Trigger::Dies(f),
                Event::Moved {
                    old,
                    from: Zone::Battlefield,
                    to: Zone::Graveyard,
                    ..
                },
            ) if looking_back => {
                let creature = self.chars(*old).is_some_and(|c| c.is_creature());
                object(*old, f)
                    .filter(|_| creature || matches!(f, Filter::This))
                    .map(|a| About { follow: true, ..a })
            }
            (
                Trigger::Leaves(f),
                Event::Moved {
                    old,
                    from: Zone::Battlefield,
                    ..
                },
            ) if looking_back => object(*old, f).map(|a| About { follow: true, ..a }),
            (Trigger::Attacks(f), Event::Attacked { attacker, defender }) => object(*attacker, f).map(|a| About {
                player: defender.player().or_else(|| self.controller(defender.object()?)),
                ..a
            }),
            (
                Trigger::Blocks(f),
                Event::Blocked {
                    blocker, first: true, ..
                },
            ) => object(*blocker, f),
            (Trigger::BlocksOne { who, what }, Event::Blocked { blocker, attacker, .. }) => {
                object(*attacker, what).filter(|_| self.matches(*blocker, who, pov))
            }
            (Trigger::BlockedBy { who, by }, Event::Blocked { blocker, attacker, .. }) => {
                object(*blocker, by).filter(|_| self.matches(*attacker, who, pov))
            }
            (Trigger::BecomesBlocked(f), Event::BecameBlocked { attacker }) => object(*attacker, f),
            (Trigger::Transforms(f), Event::Transformed { object: o, .. }) => object(*o, f),
            (
                Trigger::DealsDamage {
                    source,
                    to,
                    combat_only,
                },
                Event::Damage {
                    source: s,
                    to: hit,
                    amount,
                    combat,
                },
            ) => {
                let right_kind = match (to, hit) {
                    (DamageTo::Anything, _) => true,
                    (DamageTo::Player, Target::Player(_)) => true,
                    (DamageTo::Opponent, Target::Player(p)) => *p != you,
                    (DamageTo::Creature, Target::Object(o)) => self.chars(*o).is_some_and(|c| c.is_creature()),
                    _ => false,
                };
                if right_kind && (*combat || !combat_only) && self.matches(*s, source, pov) {
                    // "That" is the damaged object if there is one.
                    let that = hit.object().or(Some(*s));
                    return about(that, hit.player(), *amount);
                }
                None
            }
            (
                Trigger::IsDealtDamage(f),
                Event::Damage {
                    to: Target::Object(o),
                    amount,
                    ..
                },
            ) => object(*o, f).map(|a| About { amount: *amount, ..a }),
            (Trigger::StepBegins { step, whose }, Event::StepBegan { step: s }) => {
                (step == s && whose.is(self.g.active, you)).then(|| About {
                    player: Some(self.g.active),
                    ..About::default()
                })
            }
            (Trigger::CastsSpell { who, what }, Event::SpellCast { player, spell, .. }) => {
                if who.is(*player, you) && self.matches(*spell, what, pov) {
                    return about(Some(*spell), Some(*player), 0);
                }
                None
            }
            (Trigger::GainsLife(w), Event::LifeGained { player, amount })
            | (Trigger::LosesLife(w), Event::LifeLost { player, amount })
                if w.is(*player, you) =>
            {
                about(None, Some(*player), *amount)
            }
            (Trigger::Draws(w), Event::Drew { player, card })
            | (Trigger::Discards(w), Event::Discarded { player, card })
                if w.is(*player, you) =>
            {
                about(Some(*card), Some(*player), 1)
            }
            (
                Trigger::BecomesTarget { what, by },
                Event::BecameTarget {
                    target: Target::Object(o),
                    item,
                    by: p,
                },
            ) => {
                if by.is(*p, you) && self.matches(*o, what, pov) {
                    return about(Some(*item), Some(*p), 0);
                }
                None
            }
            _ => None,
        }
    }
}

impl Game {
    /// Finds the abilities in `map` that the event triggers.
    pub(crate) fn collect_triggers(&mut self, ev: &Event, map: &CharMap, looking_back: bool) {
        let look = Look::new(self, map);
        let mut found = vec![];
        for (&id, c) in map {
            for a in &c.abilities {
                let Ability::Triggered(t) = &**a else { continue };
                let pov = Pov::new(c.controller, id);
                let Some(about) = look.triggers(&t.when, ev, pov, looking_back) else {
                    continue;
                };
                let o = look.object(id);
                let ctx = EffectCtx {
                    that: about.that,
                    that_player: about.player,
                    amount: about.amount as i32,
                    follow: about.follow,
                    x: o.map_or(0, |o| o.cast.x),
                    cast: o.map(|o| o.cast.clone()).unwrap_or_default(),
                    ..EffectCtx::new(id, c.controller)
                };
                if t.condition.as_ref().is_some_and(|c| !look.condition(c, &ctx)) {
                    continue;
                }
                found.push(Waiting {
                    controller: c.controller,
                    ability: a.clone(),
                    ctx,
                });
            }
        }
        // Delayed triggers happen once and keep what they knew (rule 603.7).
        let fires = |w: &Waiting| {
            let Ability::Triggered(t) = &*w.ability else {
                return false;
            };
            look.triggers(&t.when, ev, w.ctx.pov(), looking_back).is_some()
        };
        let (now, later): (Vec<Waiting>, Vec<Waiting>) = self.delayed.iter().cloned().partition(fires);
        found.extend(now);
        self.delayed = later;
        self.waiting.extend(found);
    }

    /// Puts one waiting trigger on the stack, in APNAP order (rule 603.3b).
    /// The caller has already put the task that comes next on the agenda.
    pub(crate) fn place_trigger(&mut self, chosen: Option<usize>) {
        self.waiting.retain(|w| !self.players[w.controller.0 as usize].lost);
        let index = match chosen {
            Some(i) => i,
            None => {
                let Some(player) = self
                    .apnap()
                    .into_iter()
                    .find(|p| self.waiting.iter().any(|w| w.controller == *p))
                else {
                    return;
                };
                let mine: Vec<usize> = (0..self.waiting.len())
                    .filter(|&i| self.waiting[i].controller == player)
                    .collect();
                let first = &self.waiting[mine[0]];
                // The order of identical triggers makes no difference.
                let same = mine.iter().all(|&i| {
                    let w = &self.waiting[i];
                    w.ability == first.ability
                        && w.ctx.that == first.ctx.that
                        && w.ctx.amount == first.ctx.amount
                        && w.ctx.targets == first.ctx.targets
                        && w.ctx.last == first.ctx.last
                });
                if !same {
                    let options = mine
                        .iter()
                        .map(|&index| Choice::Trigger {
                            source: self.waiting[index].ctx.source,
                            index,
                        })
                        .collect();
                    let then = self.agenda.pop().expect("a task follows");
                    self.ask(player, DecisionKind::OrderTriggers, options, then);
                    return;
                }
                mine[0]
            }
        };
        let w = self.waiting.remove(index);
        let Ability::Triggered(t) = &*w.ability else { return };
        self.agenda.push(Task::Cast(Box::new(Casting::new(
            CastKind::Trigger,
            t.body.clone(),
            t.condition.clone(),
            w.ctx,
        ))));
    }
}
