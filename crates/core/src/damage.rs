//! Dealing damage (rule 120).

use crate::card::*;
use crate::event::Event;
use crate::game::Game;
use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DamageSpec {
    pub source: ObjectId,
    pub target: Target,
    pub amount: u32,
    pub combat: bool,
}

impl Game {
    /// Deals all of this damage at the same time.
    pub(crate) fn deal_damage(&mut self, specs: Vec<DamageSpec>) {
        self.refresh();
        let mut dealt = vec![];
        for mut d in specs {
            let valid = match d.target {
                Target::Player(p) => !self.player(p).lost,
                Target::Object(o) => self
                    .cache
                    .get(&o)
                    .is_some_and(|c| c.is_creature() || c.is(CardType::Planeswalker)),
            };
            if d.amount == 0 || !valid {
                continue;
            }
            let before = d.amount;
            let protected = d.target.object().is_some_and(|o| self.protected(o, d.source));
            if protected || (d.combat && self.prevent_combat_damage) {
                d.amount = 0;
            }
            for s in self.shields.iter_mut().filter(|s| s.to == d.target) {
                let n = s.amount.min(d.amount);
                s.amount -= n;
                d.amount -= n;
            }
            if d.amount < before {
                self.events.push(Event::DamagePrevented {
                    to: d.target,
                    amount: before - d.amount,
                });
            }
            if d.amount > 0 {
                dealt.push(d);
            }
        }
        // Results first, for everything, then what they trigger.
        for d in &dealt {
            let source = self.look().chars(d.source).cloned();
            let has = |k: Keyword| source.as_ref().is_some_and(|c| c.has(&k));
            match d.target {
                Target::Player(p) => self.players[p.0 as usize].life -= d.amount as i32,
                Target::Object(o) => {
                    let (creature, walker) = {
                        let c = &self.cache[&o];
                        (c.is_creature(), c.is(CardType::Planeswalker))
                    };
                    if walker {
                        self.remove_counters(o, counters::LOYALTY, d.amount);
                    }
                    if creature {
                        let obj = self.objects.get_mut(&o).unwrap();
                        obj.damage += d.amount;
                        obj.deathtouched |= has(Keyword::Deathtouch);
                    }
                }
            }
        }
        self.dirty = true;
        for d in &dealt {
            self.emit(Event::Damage {
                source: d.source,
                to: d.target,
                amount: d.amount,
                combat: d.combat,
            });
            if let Target::Player(player) = d.target {
                self.emit(Event::LifeLost {
                    player,
                    amount: d.amount,
                });
            }
            // Lifelink is part of the damage event (rule 702.15e).
            let look = self.look();
            let link = look.chars(d.source).is_some_and(|c| c.has(&Keyword::Lifelink));
            if let (true, Some(p)) = (link, look.controller(d.source)) {
                self.gain_life(p, d.amount);
            }
        }
    }
}
