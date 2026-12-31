//! State-based actions (rule 704.5).

use crate::card::*;
use crate::decision::DecisionKind;
use crate::effects::{Pick, PickThen};
use crate::event::{Event, LossReason};
use crate::game::*;
use crate::types::*;
use std::collections::BTreeMap;

impl Game {
    /// Performs everything that applies right now as one event. `None` means
    /// nothing did. The list holds choices players still have to make.
    pub(crate) fn state_based_actions(&mut self) -> Option<Vec<Task>> {
        self.refresh();
        let mut losers = vec![];
        let slain: Vec<bool> = self
            .players
            .iter()
            .map(|p| self.too_much_commander_damage(p.id))
            .collect();
        for p in self.players.iter_mut().filter(|p| !p.lost) {
            let reason = if p.leaving {
                Some(LossReason::Conceded)
            } else if p.life <= 0 {
                Some(LossReason::Life)
            } else if p.drew_from_empty {
                Some(LossReason::EmptyLibrary)
            } else if p.poison >= self.config.poison_to_lose {
                Some(LossReason::Poison)
            } else if slain[p.id.0 as usize] {
                Some(LossReason::CommanderDamage)
            } else {
                None
            };
            p.drew_from_empty = false;
            losers.extend(reason.map(|r| (p.id, r)));
        }

        let mut gone: Vec<ObjectId> = vec![];
        let mut destroyed: Vec<ObjectId> = vec![];
        let mut detach: Vec<ObjectId> = vec![];
        let mut cancel: Vec<(ObjectId, u32)> = vec![];
        let mut legends: BTreeMap<(PlayerId, String), Vec<ObjectId>> = BTreeMap::new();
        for &id in &self.battlefield {
            let (o, c) = (&self.objects[&id], &self.cache[&id]);
            let sturdy = c.has(&Keyword::Indestructible);
            if c.is_creature() {
                if c.tough() <= 0 {
                    gone.push(id);
                    continue;
                }
                if !sturdy && (o.damage as i32 >= c.tough() || o.deathtouched) {
                    destroyed.push(id);
                    continue;
                }
            }
            if c.is(CardType::Planeswalker) && !o.counters.contains_key(counters::LOYALTY) {
                gone.push(id);
                continue;
            }
            let aura = c.subtypes.contains("Aura");
            match o.attached_to {
                None if aura => {
                    gone.push(id);
                    continue;
                }
                Some(host) if aura && !c.is_creature() => {
                    if !self.can_enchant(id, c.controller, host) {
                        gone.push(id);
                        continue;
                    }
                }
                Some(host) => {
                    let ok = !c.is_creature()
                        && c.subtypes.contains("Equipment")
                        && self.cache.get(&host).is_some_and(|h| h.is_creature())
                        && !self.protected(host, id);
                    if !ok {
                        detach.push(id);
                    }
                }
                None => {}
            }
            let n = |k: &str| o.counters.get(k).copied().unwrap_or(0);
            let pairs = n(counters::PLUS_ONE).min(n(counters::MINUS_ONE));
            if pairs > 0 {
                cancel.push((id, pairs));
            }
            if c.supertypes.contains(&Supertype::Legendary) {
                legends.entry((c.controller, c.name.clone())).or_default().push(id);
            }
        }
        // The flag only covers damage since the last check.
        for o in self.objects.values_mut() {
            o.deathtouched = false;
        }

        let mut picks: Vec<Task> = legends
            .into_iter()
            .filter(|(_, ids)| ids.len() > 1)
            .map(|((p, _), ids)| {
                Task::Pick(Pick::new(
                    p,
                    DecisionKind::KeepLegend,
                    ids.clone(),
                    1,
                    1,
                    PickThen::KeepLegend(ids),
                ))
            })
            .collect();
        picks.extend(self.commanders_to_save());
        if losers.is_empty()
            && gone.is_empty()
            && destroyed.is_empty()
            && detach.is_empty()
            && cancel.is_empty()
            && picks.is_empty()
        {
            return None;
        }
        for (id, n) in cancel {
            self.remove_counters(id, counters::PLUS_ONE, n);
            self.remove_counters(id, counters::MINUS_ONE, n);
        }
        for id in detach {
            self.objects.get_mut(&id).unwrap().attached_to = None;
        }
        let destroyed = self.regenerate(destroyed);
        for id in &destroyed {
            self.events.push(Event::Destroyed { object: *id });
        }
        gone.extend(destroyed);
        self.move_objects(gone.into_iter().map(|id| Move::new(id, Zone::Graveyard)).collect());
        if !losers.is_empty() {
            self.lose(&losers);
            picks.retain(|t| !matches!(t, Task::Pick(p) if self.player(p.player).lost));
        }
        Some(picks)
    }
}
