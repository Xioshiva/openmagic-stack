//! State-based actions (rule 704.5).

use crate::card::*;
use crate::decision::DecisionKind;
use crate::effects::{Pick, PickThen};
use crate::event::{Event, LossReason};
use crate::game::*;
use crate::triggers::Waiting;
use crate::types::*;
use std::collections::BTreeMap;

/// What the state of the game does to a creature.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Dying {
    NoToughness,
    Destroyed,
}

impl Game {
    /// Much damage doesn't destroy it, because no source alone dealt enough.
    fn shrugs_off(&self, id: ObjectId) -> bool {
        let c = &self.cache[&id];
        if !c.restricted(Restriction::SurvivesSharedDamage) {
            return false;
        }
        let mut by: BTreeMap<ObjectId, i32> = BTreeMap::new();
        for e in &self.this_turn {
            if let Event::Damage { source, to, amount, .. } = e.event {
                if to == Target::Object(id) {
                    *by.entry(source).or_default() += amount as i32;
                }
            }
        }
        by.values().all(|n| *n < c.takes_to_die())
    }

    /// Whether it dies at the next check, as a creature (rules 704.5f to h).
    pub(crate) fn is_dying(&self, id: ObjectId) -> Option<Dying> {
        let (o, c) = (self.objects.get(&id)?, self.cache.get(&id)?);
        if !c.is_creature() {
            return None;
        }
        if c.tough() <= 0 {
            return Some(Dying::NoToughness);
        }
        let lethal = o.damage as i32 >= c.takes_to_die() && !self.shrugs_off(id);
        let sturdy = c.has(&Keyword::Indestructible);
        (!sturdy && (lethal || o.deathtouched)).then_some(Dying::Destroyed)
    }

    /// Performs everything that applies right now as one event. `None` means
    /// nothing did. The list holds choices players still have to make.
    pub(crate) fn state_based_actions(&mut self) -> Option<Vec<Task>> {
        self.refresh();
        self.keep_statuses();
        self.refresh();
        let homeless = self.exile_what_nobody_controls() | self.drop_copies();
        let mut losers = vec![];
        let slain: Vec<bool> = self
            .players
            .iter()
            .map(|p| self.too_much_commander_damage(p.id))
            .collect();
        for p in self.players.iter().filter(|p| !p.lost) {
            if self.has_rule(p.id, &PlayerRule::CantLose) {
                continue;
            }
            let reason = if p.life <= 0 && !self.has_rule(p.id, &PlayerRule::NoLossFromLife) {
                Some(LossReason::Life)
            } else if p.drew_from_empty {
                Some(LossReason::EmptyLibrary)
            } else if p.poison() >= self.config.poison_to_lose {
                Some(LossReason::Poison)
            } else if slain[p.id.0 as usize] {
                Some(LossReason::CommanderDamage)
            } else {
                None
            };
            losers.extend(reason.map(|r| (p.id, r)));
        }
        // What happens instead comes first. It can change everything else.
        let saved = self.saved(&mut losers);
        if !saved.is_empty() {
            for p in &mut self.players {
                p.drew_from_empty = false;
            }
            if !losers.is_empty() {
                self.lose(&losers);
            }
            return Some(saved);
        }

        let mut gone: Vec<ObjectId> = vec![];
        let mut destroyed: Vec<ObjectId> = vec![];
        let mut finished: Vec<(PlayerId, ObjectId)> = vec![];
        let mut detach: Vec<ObjectId> = vec![];
        let mut fallen = vec![];
        let mut unprotected: Vec<(PlayerId, ObjectId)> = vec![];
        let mut cancel: Vec<(ObjectId, u32)> = vec![];
        let mut spare: Vec<(ObjectId, String, u32)> = vec![];
        let mut legends: BTreeMap<(PlayerId, String), Vec<ObjectId>> = BTreeMap::new();
        let mut roles: BTreeMap<(PlayerId, ObjectId), Vec<(u64, ObjectId)>> = BTreeMap::new();
        for &id in &self.battlefield {
            let (o, c) = (&self.objects[&id], &self.cache[&id]);
            match self.is_dying(id) {
                Some(Dying::Destroyed) => {
                    destroyed.push(id);
                    continue;
                }
                Some(Dying::NoToughness) => {
                    gone.push(id);
                    continue;
                }
                None => {}
            }
            let stays = c.restricted(Restriction::LivesWithoutLoyalty);
            if c.is(CardType::Planeswalker) && !o.counters.contains_key(counters::LOYALTY) && !stays {
                gone.push(id);
                continue;
            }
            if c.is(CardType::Battle) {
                if self.is_defeated(id) || self.is_defenseless(id) {
                    gone.push(id);
                    continue;
                }
                if self.lacks_protector(id) {
                    unprotected.push((c.controller, id));
                }
            }
            if self.story_over(id) && !c.restricted(Restriction::CantBeSacrificed) {
                finished.push((c.controller, id));
                continue;
            }
            let aura = c.subtypes.contains("Aura");
            if self.db.is_bestowed(o.card.on_side(o.side))
                && o.copied().is_none()
                && o.attached_to
                    .is_none_or(|host| !self.can_enchant(id, c.controller, host))
            {
                fallen.push(id); // Rule 702.103f.
                continue;
            }
            match o.attached_to {
                // It is no Aura any more (rule 704.5p).
                None if o.on_player.is_some() && !aura => detach.push(id),
                None if aura => {
                    let on = |p| self.can_enchant_player(id, o.face(), c.controller, p);
                    if !o.on_player.is_some_and(on) || c.is_creature() {
                        gone.push(id);
                        continue;
                    }
                }
                Some(host) if aura && !c.is_creature() => {
                    if !self.can_enchant(id, c.controller, host) {
                        gone.push(id);
                        continue;
                    }
                    if c.subtypes.contains("Role") {
                        roles.entry((c.controller, host)).or_default().push((o.timestamp, id));
                    }
                }
                Some(host) => {
                    let ok = !c.is_creature()
                        && !c.is(CardType::Battle)
                        && ["Equipment", "Fortification"].iter().any(|s| c.subtypes.contains(*s))
                        && self.can_hold(host, id);
                    if !ok {
                        detach.push(id);
                    }
                }
                None => {}
            }
            let n = |k: &str| o.counters.get(k).copied().unwrap_or(0);
            for (kind, most) in c.max_counters.iter().filter(|(kind, most)| n(kind) > *most) {
                spare.push((id, kind.clone(), n(kind) - most));
            }
            let pairs = n(counters::PLUS_ONE).min(n(counters::MINUS_ONE));
            if pairs > 0 {
                cancel.push((id, pairs));
            }
            // Without a name they do not have the same one (rule 201.2a).
            let legend = c.supertypes.contains(&Supertype::Legendary) && !c.name.is_empty();
            if legend && !self.ignores_legend_rule(c.controller, id) {
                // One name in common is enough (rule 201.2b).
                let every = c.every_creature_name.then_some("*");
                for name in c.name.split(" // ").chain(every) {
                    legends.entry((c.controller, name.to_string())).or_default().push(id);
                }
            }
        }
        // Only the newest Role of a player stays on a permanent (rule 704.5y).
        for mut ids in roles.into_values() {
            ids.sort();
            ids.pop();
            gone.extend(ids.into_iter().map(|(_, id)| id));
        }
        // Only the newest world stays, and none of two that came together (rule 704.5k).
        let is_world = |id: &&ObjectId| self.cache[id].supertypes.contains(&Supertype::World);
        let since = |id: &ObjectId| self.objects[id].since;
        let worlds: Vec<ObjectId> = self.battlefield.iter().filter(is_world).copied().collect();
        if worlds.len() > 1 {
            let newest = worlds.iter().map(since).max();
            let alone = worlds.iter().filter(|id| Some(since(id)) == newest).count() == 1;
            let leaves = |id: &ObjectId| (!alone || Some(since(id)) != newest) && !gone.contains(id);
            let old: Vec<ObjectId> = worlds.iter().copied().filter(leaves).collect();
            gone.extend(old);
        }
        // Everything happens at once, so which legends stay is asked first.
        let over = self.living().len() <= losers.len() + 1;
        let mut choose: Vec<(PlayerId, Vec<ObjectId>)> = vec![];
        for ((p, _), ids) in legends.into_iter().filter(|(_, ids)| ids.len() > 1) {
            if losers.iter().any(|(q, _)| *q == p) {
                continue;
            }
            match ids.iter().find(|id| self.kept.contains(id)) {
                Some(keep) => gone.extend(ids.iter().filter(|id| *id != keep)),
                // Two copies of a Room with both names are asked about once.
                None if choose.iter().any(|(_, same)| *same == ids) => {}
                None => choose.push((p, ids)),
            }
        }
        if !choose.is_empty() && !over {
            let order = self.apnap();
            choose.sort_by_key(|(p, _)| order.iter().position(|q| q == p));
            let ask = |(p, ids)| Pick::new(p, DecisionKind::KeepLegend, ids, 1, 1, PickThen::KeepLegend);
            return Some(choose.into_iter().map(ask).map(Task::Pick).collect());
        }
        if let Some(task) = self.which_way_out(&destroyed, false).filter(|_| !over) {
            return Some(vec![task]);
        }
        if !unprotected.is_empty() && !over {
            let ask = |(player, battle)| Task::Protector { player, battle };
            return Some(unprotected.into_iter().map(ask).collect());
        }
        let sectors = self.without_a_sector();
        if !sectors.is_empty() && !over {
            return Some(sectors);
        }
        self.kept.clear();
        for p in &mut self.players {
            p.drew_from_empty = false;
        }
        // The flag only covers damage since the last check.
        for id in &self.battlefield {
            if let Some(o) = self.objects.get_mut(id).filter(|o| o.deathtouched) {
                o.deathtouched = false;
            }
        }

        let explored = self.finish_dungeons();
        let mut picks = self.commanders_to_save();
        if !homeless
            && !explored
            && losers.is_empty()
            && gone.is_empty()
            && destroyed.is_empty()
            && finished.is_empty()
            && detach.is_empty()
            && fallen.is_empty()
            && cancel.is_empty()
            && spare.is_empty()
            && picks.is_empty()
        {
            return None;
        }
        let (destroyed, next) = self.rescue(&destroyed, false);
        picks.extend(next);
        for id in &destroyed {
            self.emit(Event::Destroyed { object: *id });
        }
        gone.extend(destroyed);
        if !finished.is_empty() {
            self.begin_batch();
        }
        for (player, object) in finished {
            self.emit(Event::Sacrificed { player, object });
            gone.push(object);
        }
        self.move_objects(gone.into_iter().map(|id| Move::new(id, Zone::Graveyard)).collect());
        // All of this happens at the same time. What left looks back at how
        // everything was (rules 603.10a, 704.3), so the rest comes after it.
        let stays = |id: &ObjectId| self.objects.contains_key(id);
        cancel.retain(|(id, _)| stays(id));
        spare.retain(|(id, ..)| stays(id));
        fallen.retain(stays);
        detach.retain(stays);
        for (id, kind, n) in spare {
            self.remove_counters(id, &kind, n);
        }
        for (id, n) in cancel {
            self.remove_counters(id, counters::PLUS_ONE, n);
            self.remove_counters(id, counters::MINUS_ONE, n);
        }
        for id in fallen {
            self.stop_bestowing(id);
        }
        for id in detach {
            self.unattach(id);
        }
        if !losers.is_empty() {
            self.lose(&losers);
        }
        Some(picks)
    }

    /// Whether a Saga has told its last chapter (rule 715.4).
    fn story_over(&self, id: ObjectId) -> bool {
        let Some(&lore) = self.objects[&id].counters.get(counters::LORE) else {
            return false;
        };
        let Some(last) = self.cache[&id].last_chapter() else {
            return false;
        };
        let waits = |w: &Waiting| w.ctx.source == id && w.is_chapter();
        lore >= last && !self.waiting.iter().any(waits) && !self.stack.iter().any(|i| i.source == id && i.chapter)
    }
}
