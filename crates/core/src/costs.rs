//! Paying costs (rules 118, 601.2g, 601.2h).

use crate::card::*;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::mana::{self, ManaCost, ManaPool, ManaSource, Payment};
use crate::types::*;

/// What is given up or used for a cost that the player picks objects for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Use {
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
    how: Use,
}

fn counters_on(o: &Object, kind: &str) -> u32 {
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
    pub(crate) fn payable(&self, ctx: &EffectCtx, mana: &ManaCost, costs: &[Cost], chosen: &[Vec<ObjectId>]) -> bool {
        // Each choice has to lead to a cost that can be paid.
        if let Some(i) = costs.iter().position(|c| matches!(c, Cost::OneOf(_))) {
            let Cost::OneOf(options) = &costs[i] else {
                unreachable!()
            };
            return options.iter().any(|o| {
                let mut costs = costs.to_vec();
                costs.splice(i..=i, o.rest().cloned());
                self.payable(ctx, &mana.plus(&o.mana().with_x(0)), &costs, &[])
            });
        }
        let (p, source) = (ctx.controller, ctx.source);
        let o = self.objects.get(&source);
        let pl = self.player(p);
        let n = |v: &Value| self.look().value(v, ctx).max(0) as u32;
        let own = |kind: &str| o.map_or(0, |o| counters_on(o, kind));
        let (mut leaving, mut busy) = self.used_up(ctx, costs, chosen);
        let mut life = 0;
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
                    Use::Gone => cands.retain(|c| !leaving.contains(c)),
                    Use::Tapped => cands.retain(|c| !leaving.contains(c) && !busy.contains(c)),
                    Use::Kept => {
                        for used in chosen.get(i).into_iter().flatten() {
                            if let Some(at) = cands.iter().position(|c| c == used) {
                                cands.remove(at);
                            }
                        }
                    }
                }
                // Prefer giving up things that are not needed for mana.
                cands.sort_by_key(|c| self.mana_source(*c).map_or(0, |s| if s.sacrifices { 2 } else { 1 }));
                if let Some(goal) = power {
                    let pow = |id: &ObjectId| self.cache[id].pow();
                    let mut missing = goal - chosen.get(i).into_iter().flatten().map(pow).sum::<i32>();
                    cands.retain(|id| pow(id) > 0);
                    cands.sort_by_key(|id| (self.mana_source(*id).is_some(), -pow(id)));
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
                    Use::Gone => leaving.extend(cands),
                    Use::Tapped => busy.extend(cands),
                    Use::Kept => {}
                }
                continue;
            }
            let ok = match c {
                Cost::Tap => self.can_tap(source),
                Cost::Untap => self.can_untap(source),
                Cost::DiscardThis => o.is_some_and(|o| o.zone == Zone::Hand),
                Cost::SacrificeThis | Cost::ExileThis | Cost::ReturnThis => o.is_some(),
                Cost::PayLife(v) => {
                    life += n(v) as i32;
                    pl.life >= life
                }
                Cost::Discard { count, .. } => pl.hand.iter().filter(|c| **c != source).count() >= n(count) as usize,
                Cost::Mill(v) | Cost::ExileTop(v) => pl.library.len() >= n(v) as usize,
                Cost::RemoveCounters { kind, count, .. } => own(kind) >= n(count),
                Cost::Loyalty(n) => *n >= 0 || own(counters::LOYALTY) as i32 >= -n,
                Cost::LoyaltyMinusX => own(counters::LOYALTY) >= ctx.x,
                _ => true,
            };
            if !ok {
                return false;
            }
        }
        self.payment(p, mana, &busy, &leaving).is_some()
    }

    /// What the chosen objects and the source itself are needed for: things
    /// that leave, and things that get tapped.
    pub(crate) fn used_up(
        &self,
        ctx: &EffectCtx,
        costs: &[Cost],
        chosen: &[Vec<ObjectId>],
    ) -> (Vec<ObjectId>, Vec<ObjectId>) {
        let (mut leaving, mut busy) = (vec![], vec![]);
        for (i, c) in costs.iter().enumerate() {
            let picked = chosen.get(i).into_iter().flatten().copied();
            match c {
                Cost::Tap | Cost::Untap => busy.push(ctx.source),
                Cost::SacrificeThis | Cost::ExileThis | Cost::ReturnThis => leaving.push(ctx.source),
                Cost::TapOthers { .. } => busy.extend(picked),
                Cost::Reveal { .. } | Cost::RemoveCounters { .. } => {}
                _ => leaving.extend(picked),
            }
        }
        (leaving, busy)
    }

    fn sick(&self, id: ObjectId) -> bool {
        let c = self.cache.get(&id);
        self.objects[&id].sick && c.is_some_and(|c| c.is_creature() && !c.has(&Keyword::Haste))
    }
    fn can_tap(&self, id: ObjectId) -> bool {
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
                    self.move_objects(vec![Move::new(source, Zone::Exile)]);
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
                    self.move_objects(picked.into_iter().map(|id| Move::new(id, Zone::Exile)).collect());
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
                    self.move_objects(top.into_iter().map(|id| Move::new(id, to)).collect());
                }
                Cost::PayLife(v) => self.lose_life(p, n(self, v)),
                Cost::RemoveCounters {
                    kind, from: Some(_), ..
                } => {
                    picked.into_iter().for_each(|id| self.remove_counters(id, kind, 1));
                }
                Cost::RemoveCounters { kind, count, .. } => self.remove_counters(source, kind, n(self, count)),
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

    // ---- Mana ----

    /// The simple mana abilities of a permanent that could be used now.
    pub(crate) fn mana_source(&self, id: ObjectId) -> Option<ManaSource> {
        let c = self.cache.get(&id)?;
        let mut s = ManaSource {
            object: id,
            alternatives: vec![],
            abilities: vec![],
            sacrifices: false,
        };
        for (i, a) in c.abilities.iter().enumerate() {
            let Ability::Activated(a) = &**a else { continue };
            let Some((mana, times)) = simple_mana(a) else { continue };
            if !self.can_tap(id) || !self.may_activate(a, id, c.controller) {
                continue;
            }
            let ctx = EffectCtx::new(id, c.controller);
            let times = self.look().value(times, &ctx).max(0) as u32;
            if times == 0 {
                continue;
            }
            s.sacrifices |= a.cost.contains(&Cost::SacrificeThis);
            for m in mana {
                s.alternatives.push(m.as_mana().times(times));
                s.abilities.push(i);
            }
        }
        (!s.alternatives.is_empty()).then_some(s)
    }

    /// `busy` objects cannot be tapped; `leaving` ones cannot be sacrificed.
    fn mana_sources(&self, p: PlayerId, busy: &[ObjectId], leaving: &[ObjectId]) -> Vec<ManaSource> {
        self.controlled_by(p)
            .filter(|id| !busy.contains(id))
            .filter_map(|id| self.mana_source(id))
            .filter(|s| !(s.sacrifices && leaving.contains(&s.object)))
            .collect()
    }

    pub(crate) fn mana_choices(&self, p: PlayerId, busy: &[ObjectId], leaving: &[ObjectId]) -> Vec<Choice> {
        let mut out = vec![];
        for s in self.mana_sources(p, busy, leaving) {
            for (mana, ability) in s.alternatives.iter().zip(&s.abilities) {
                out.push(Choice::TapForMana {
                    object: s.object,
                    ability: *ability,
                    mana: *mana,
                });
            }
        }
        out
    }

    /// A way to pay, if there is one.
    pub(crate) fn payment(
        &self,
        p: PlayerId,
        cost: &ManaCost,
        busy: &[ObjectId],
        leaving: &[ObjectId],
    ) -> Option<(Payment, Vec<ManaSource>)> {
        let sources = self.mana_sources(p, busy, leaving);
        mana::solve(&self.player(p).mana, &sources, cost).map(|x| (x, sources))
    }

    /// Mana abilities resolve at once, without the stack (rule 605.3b).
    pub(crate) fn use_mana_ability(&mut self, p: PlayerId, id: ObjectId, ability: usize, mana: ManaPool) {
        let sacrifice = matches!(&*self.cache[&id].abilities[ability], Ability::Activated(a) if a.cost.contains(&Cost::SacrificeThis));
        self.tap(id);
        self.add_mana(p, id, mana);
        if sacrifice {
            self.sacrifice(p, vec![id]);
        }
        self.refresh();
    }

    /// One round of paying mana. Returns what was spent when the cost is
    /// paid; otherwise a decision is pending and `again` follows it.
    pub(crate) fn pay_mana(
        &mut self,
        p: PlayerId,
        cost: &ManaCost,
        busy: &[ObjectId],
        leaving: &[ObjectId],
        answer: Option<Choice>,
        again: impl FnOnce(ManaCost) -> Task,
    ) -> Option<ManaPool> {
        if let Some(Choice::TapForMana { object, ability, mana }) = answer {
            self.use_mana_ability(p, object, ability, mana);
        }
        let from_pool = mana::solve(&self.player(p).mana, &[], cost);
        let spend = match from_pool {
            Some(pay) => pay.spend,
            None if answer == Some(Choice::AutoPay) => {
                let (pay, sources) = self.payment(p, cost, busy, leaving).expect("the cost was payable");
                for (s, a) in &pay.uses {
                    let s = &sources[*s];
                    self.use_mana_ability(p, s.object, s.abilities[*a], s.alternatives[*a]);
                }
                pay.spend
            }
            None => {
                let mut options = vec![Choice::AutoPay];
                let sources = self.mana_sources(p, busy, leaving);
                for (i, s) in sources.iter().enumerate() {
                    let mut rest = sources.clone();
                    rest.remove(i);
                    for (m, ability) in s.alternatives.iter().zip(&s.abilities) {
                        // Only offer what still leads to a full payment.
                        let mut pool = self.player(p).mana;
                        pool.add(m);
                        if mana::solve(&pool, &rest, cost).is_some() {
                            options.push(Choice::TapForMana {
                                object: s.object,
                                ability: *ability,
                                mana: *m,
                            });
                        }
                    }
                }
                self.ask(
                    p,
                    DecisionKind::PayMana { cost: cost.to_string() },
                    options,
                    again(cost.clone()),
                );
                return None;
            }
        };
        self.players[p.0 as usize].mana.subtract(&spend);
        Some(spend)
    }
}

/// `{T}` (and perhaps sacrificing itself) for mana and nothing else. The
/// payment solver understands these; other mana abilities are activated by hand.
pub(crate) fn simple_mana(a: &Activated) -> Option<(&Vec<ManaCost>, &Value)> {
    let limited = a.once_per_turn || a.times_per_turn.is_some() || a.only_once;
    let cost_ok = a.cost.contains(&Cost::Tap) && a.cost.iter().all(|c| matches!(c, Cost::Tap | Cost::SacrificeThis));
    if !cost_ok || a.from != Zone::Battlefield || limited || a.sorcery_speed || !a.body.modes.is_empty() {
        return None;
    }
    match &a.body.effects[..] {
        [Effect::AddMana { mana, times }] if a.body.targets.is_empty() => Some((mana, times)),
        _ => None,
    }
}
