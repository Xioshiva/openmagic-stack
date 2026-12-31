//! Costs and paying all of them except mana (rules 118, 601.2h).

use crate::card::*;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::mana::ManaCost;
use crate::payment::{simple_mana, Bill, Reserved};
use crate::types::*;
use std::sync::Arc;

/// What is given up or used for a cost that the player picks objects for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Use {
    /// It leaves where it is, so nothing else can use it.
    Gone,
    /// It is tapped.
    Tapped,
    /// Only looked at, or counters are taken from it.
    Kept,
}

/// Objects that could pay a part of a cost.
pub(crate) struct Candidates {
    pub objects: Vec<ObjectId>,
    pub count: u32,
    /// Creatures with this total power instead of a number of them.
    pub power: Option<i32>,
    pub how: Use,
}

pub(crate) fn counters_on(o: &Object, kind: &str) -> u32 {
    o.counters.get(kind).copied().unwrap_or(0)
}

/// Whether X stands for a number that is only in the other costs.
pub(crate) fn uses_x(costs: &[Cost]) -> bool {
    costs.iter().any(|c| {
        use Cost::*;
        match c {
            LoyaltyMinusX => true,
            Sacrifice { count, .. }
            | Discard { count, .. }
            | Reveal { count, .. }
            | Exile { count, .. }
            | Return { count, .. }
            | TapOthers { count, .. }
            | RemoveCounters { count, .. }
            | AddCounters { count, .. }
            | PayCounters { count, .. }
            | Mill(count)
            | ExileTop(count)
            | PayLife(count) => *count == Value::X,
            _ => false,
        }
    })
}

impl Game {
    /// Permanents or cards that could pay a cost that needs a choice.
    pub(crate) fn cost_candidates(&self, ctx: &EffectCtx, cost: &Cost, all: &[Cost]) -> Option<Candidates> {
        let (p, source) = (ctx.controller, ctx.source);
        let look = self.look();
        let fits = |id: &ObjectId, what: &Filter| look.matches(*id, what, ctx.pov());
        let n = |v: &Value| look.value(v, ctx).max(0) as u32;
        let source_goes = all
            .iter()
            .any(|c| matches!(c, Cost::SacrificeThis | Cost::ExileThis | Cost::ReturnThis));
        let mine = |what: &Filter| -> Vec<ObjectId> {
            let stays = |id: &ObjectId| !(source_goes && *id == source);
            self.controlled_by(p).filter(|id| stays(id) && fits(id, what)).collect()
        };
        let hand = |what: &Filter| -> Vec<ObjectId> {
            let cards = self.player(p).hand.iter().copied();
            cards.filter(|c| *c != source && fits(c, what)).collect()
        };
        let found = |objects, count: &Value, how| {
            Some(Candidates {
                objects,
                count: n(count),
                power: None,
                how,
            })
        };
        match cost {
            Cost::Sacrifice { what, count } => found(mine(what), count, Use::Gone),
            Cost::Return { what, count } => found(mine(what), count, Use::Gone),
            Cost::TapOthers { what, count, power } => {
                let mut c = mine(what);
                c.retain(|id| !self.objects[id].tapped && !(all.contains(&Cost::Tap) && *id == source));
                let power = power.as_ref().map(|v| look.value(v, ctx));
                found(c, count, Use::Tapped).map(|c| Candidates { power, ..c })
            }
            Cost::Discard {
                what,
                count,
                random: false,
            } => found(hand(what), count, Use::Gone),
            Cost::Reveal { what, count } => found(hand(what), count, Use::Kept),
            Cost::Exile { what, from, count } => {
                let cards = match from {
                    Zone::Hand => hand(what),
                    Zone::Battlefield => mine(what),
                    _ => {
                        let there = self.objects.values().filter(|o| o.zone == *from && o.owner == p);
                        there
                            .map(|o| o.id)
                            .filter(|id| *id != source && fits(id, what))
                            .collect()
                    }
                };
                found(cards, count, Use::Gone)
            }
            Cost::RemoveCounters {
                kind,
                count,
                from: Some(what),
            } => {
                // One entry for each counter, so that several can come from one permanent.
                let all = mine(what).into_iter();
                let each = all.flat_map(|id| vec![id; counters_on(&self.objects[&id], kind) as usize]);
                found(each.collect(), count, Use::Kept)
            }
            _ => None,
        }
    }

    /// Whether these objects pay the whole cost that `cands` are for.
    pub(crate) fn enough(&self, cands: &Candidates, chosen: &[ObjectId]) -> bool {
        match cands.power {
            Some(n) => chosen.iter().map(|id| self.cache[id].pow()).sum::<i32>() >= n && (n <= 0 || !chosen.is_empty()),
            None => chosen.len() >= cands.count as usize,
        }
    }

    /// Whether the whole cost can be paid, given the objects `chosen` so far.
    pub(crate) fn payable(&self, bill: &Bill, mana: &ManaCost, costs: &[Cost], chosen: &[Vec<ObjectId>]) -> bool {
        let ctx = bill.ctx;
        // Each choice has to lead to a cost that can be paid.
        if let Some(i) = costs.iter().position(|c| matches!(c, Cost::OneOf(_))) {
            let Cost::OneOf(options) = &costs[i] else {
                unreachable!()
            };
            return options.iter().any(|o| {
                let mut costs = costs.to_vec();
                costs.splice(i..=i, o.rest().cloned());
                self.payable(bill, &mana.plus(&o.mana().with_x(0)), &costs, &[])
            });
        }
        let (p, source) = (ctx.controller, ctx.source);
        let o = self.objects.get(&source);
        let pl = self.player(p);
        let n = |v: &Value| self.look().value(v, ctx).max(0) as u32;
        let own = |kind: &str| o.map_or(0, |o| counters_on(o, kind));
        let mut r = self.reserved(ctx, costs, chosen);
        for (i, c) in costs.iter().enumerate() {
            if let Some(Candidates {
                objects: mut cands,
                count,
                power,
                how,
            }) = self.cost_candidates(ctx, c, costs)
            {
                let have = chosen.get(i).map_or(0, |v| v.len()) as u32;
                let need = count.saturating_sub(have) as usize;
                match how {
                    Use::Gone => cands.retain(|c| !r.leaving.contains(c)),
                    Use::Tapped => cands.retain(|c| !r.leaving.contains(c) && !r.busy.contains(c)),
                    Use::Kept => {
                        for used in chosen.get(i).into_iter().flatten() {
                            if let Some(at) = cands.iter().position(|c| c == used) {
                                cands.remove(at);
                            }
                        }
                    }
                }
                // Prefer giving up things that are not needed for mana.
                cands.sort_by_key(|c| self.worth_as_mana(*c));
                if let Some(goal) = power {
                    let pow = |id: &ObjectId| self.cache[id].pow();
                    let mut missing = goal - chosen.get(i).into_iter().flatten().map(pow).sum::<i32>();
                    cands.retain(|id| pow(id) > 0);
                    cands.sort_by_key(|id| (self.worth_as_mana(*id) > 0, -pow(id)));
                    cands.retain(|id| {
                        let use_it = missing > 0;
                        missing -= if use_it { pow(id) } else { 0 };
                        use_it
                    });
                    if missing > 0 {
                        return false;
                    }
                } else if cands.len() < need {
                    return false;
                } else {
                    cands.truncate(need);
                }
                match how {
                    Use::Gone => r.leaving.extend(cands),
                    Use::Tapped => r.busy.extend(cands),
                    Use::Kept => {}
                }
                continue;
            }
            let ok = match c {
                Cost::Tap => self.can_tap(source),
                Cost::Untap => self.can_untap(source),
                Cost::DiscardThis => o.is_some_and(|o| o.zone == Zone::Hand),
                Cost::SacrificeThis | Cost::ExileThis | Cost::ReturnThis => o.is_some(),
                Cost::PayLife(_) => r.life == 0 || self.life_to_pay(ctx.controller) >= r.life,
                Cost::Discard { count, .. } => pl.hand.iter().filter(|c| **c != source).count() >= n(count) as usize,
                Cost::Mill(v) | Cost::ExileTop(v) => pl.library.len() >= n(v) as usize,
                Cost::RemoveCounters { kind, count, .. } => own(kind) >= n(count),
                Cost::PayCounters { kind, count } => pl.counter(kind) >= n(count),
                Cost::Loyalty(n) => *n >= 0 || own(counters::LOYALTY) as i32 >= -n,
                Cost::LoyaltyMinusX => own(counters::LOYALTY) >= ctx.x,
                _ => true,
            };
            if !ok {
                return false;
            }
        }
        self.can_pay(bill, mana, &r)
    }

    /// 2 if a permanent has to go to add mana, 1 if it adds mana otherwise.
    fn worth_as_mana(&self, id: ObjectId) -> u32 {
        let Some(c) = self.cache.get(&id) else { return 0 };
        let one = |a: &Arc<Ability>| match &**a {
            Ability::Activated(a) => simple_mana(a).map_or(0, |s| if s.goes { 2 } else { 1 }),
            _ => 0,
        };
        c.abilities.iter().map(one).max().unwrap_or(0)
    }

    /// What the chosen objects and the source itself are needed for.
    pub(crate) fn reserved(&self, ctx: &EffectCtx, costs: &[Cost], chosen: &[Vec<ObjectId>]) -> Reserved {
        let mut r = Reserved::default();
        for (i, c) in costs.iter().enumerate() {
            let picked = chosen.get(i).into_iter().flatten().copied();
            match c {
                Cost::Tap | Cost::Untap => r.busy.push(ctx.source),
                Cost::SacrificeThis | Cost::ExileThis | Cost::ReturnThis | Cost::DiscardThis => {
                    r.leaving.push(ctx.source)
                }
                Cost::TapOthers { .. } => r.busy.extend(picked),
                Cost::PayLife(v) => r.life += self.look().value(v, ctx).max(0),
                Cost::Reveal { .. } | Cost::RemoveCounters { .. } => {}
                _ => r.leaving.extend(picked),
            }
        }
        r
    }

    fn sick(&self, id: ObjectId) -> bool {
        let c = self.cache.get(&id);
        self.objects[&id].sick && c.is_some_and(|c| c.is_creature() && !c.has(&Keyword::Haste))
    }
    pub(crate) fn can_tap(&self, id: ObjectId) -> bool {
        let o = self.objects.get(&id);
        o.is_some_and(|o| o.zone == Zone::Battlefield && !o.tapped) && !self.sick(id)
    }
    fn can_untap(&self, id: ObjectId) -> bool {
        let o = self.objects.get(&id);
        o.is_some_and(|o| o.zone == Zone::Battlefield && o.tapped) && !self.sick(id)
    }

    /// Pays everything except mana.
    pub(crate) fn pay_costs(&mut self, ctx: &mut EffectCtx, costs: &[Cost], chosen: &[Vec<ObjectId>]) {
        let p = ctx.controller;
        let source = ctx.source;
        let n = |g: &Game, v: &Value| g.look().value(v, ctx).max(0) as u32;
        let mut paid: Vec<ObjectId> = vec![];
        for (i, cost) in costs.iter().enumerate() {
            let picked = chosen.get(i).cloned().unwrap_or_default();
            paid.extend(&picked);
            match cost {
                Cost::Mana(_) | Cost::OneOf(_) => {}
                Cost::Tap => self.tap(source),
                Cost::Untap => self.untap(source),
                Cost::SacrificeThis => self.sacrifice(p, vec![source]),
                Cost::ExileThis => {
                    self.move_objects(vec![Move {
                        by: Some(source),
                        ..Move::new(source, Zone::Exile)
                    }]);
                }
                Cost::ReturnThis => {
                    self.move_objects(vec![Move::new(source, Zone::Hand)]);
                }
                Cost::DiscardThis => {
                    self.discard(p, vec![source]);
                }
                Cost::Sacrifice { .. } => self.sacrifice(p, picked),
                Cost::Discard { count, random, .. } => {
                    let mut cards = picked;
                    if *random {
                        cards = self.player(p).hand.iter().copied().filter(|c| *c != source).collect();
                        self.rng.shuffle(&mut cards);
                        cards.truncate(n(self, count) as usize);
                        paid.extend(&cards);
                    }
                    self.discard(p, cards);
                }
                Cost::DiscardHand => {
                    let hand = self.player(p).hand.iter().copied().filter(|c| *c != source);
                    let hand: Vec<ObjectId> = hand.collect();
                    paid.extend(&hand);
                    self.discard(p, hand);
                }
                Cost::Reveal { .. } => {
                    for card in picked {
                        self.reveal(p, card);
                    }
                }
                Cost::Exile { .. } => {
                    let exile = |id| Move {
                        by: Some(source),
                        ..Move::new(id, Zone::Exile)
                    };
                    self.move_objects(picked.into_iter().map(exile).collect());
                }
                Cost::Return { .. } => {
                    self.move_objects(picked.into_iter().map(|id| Move::new(id, Zone::Hand)).collect());
                }
                Cost::TapOthers { .. } => picked.into_iter().for_each(|id| self.tap(id)),
                Cost::Mill(v) | Cost::ExileTop(v) => {
                    let to = if matches!(cost, Cost::Mill(_)) {
                        Zone::Graveyard
                    } else {
                        Zone::Exile
                    };
                    let count = n(self, v) as usize;
                    let top: Vec<ObjectId> = self.player(p).library.iter().rev().take(count).copied().collect();
                    paid.extend(&top);
                    let away = |id| Move {
                        by: Some(source),
                        ..Move::new(id, to)
                    };
                    self.move_objects(top.into_iter().map(away).collect());
                }
                Cost::PayLife(v) => self.lose_life(p, n(self, v)),
                Cost::RemoveCounters {
                    kind, from: Some(_), ..
                } => {
                    picked.into_iter().for_each(|id| self.remove_counters(id, kind, 1));
                }
                Cost::RemoveCounters { kind, count, .. } => self.remove_counters(source, kind, n(self, count)),
                Cost::PayCounters { kind, count } => self.take_counters(p, kind, n(self, count)),
                Cost::AddCounters { kind, count } => self.add_counters(source, kind, n(self, count)),
                Cost::Loyalty(n) => {
                    if *n > 0 {
                        self.put_counters(source, counters::LOYALTY, *n as u32);
                    } else {
                        self.remove_counters(source, counters::LOYALTY, n.unsigned_abs());
                    }
                }
                Cost::LoyaltyMinusX => self.remove_counters(source, counters::LOYALTY, ctx.x),
            }
        }
        ctx.last = paid.iter().map(|o| Target::Object(*o)).collect();
        ctx.paid = paid;
        self.dirty = true;
        self.refresh();
    }
}
