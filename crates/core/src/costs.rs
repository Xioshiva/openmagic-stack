//! Costs and paying all of them except mana (rules 118, 601.2h).

use crate::card::*;
use crate::chars::{Characteristics, Look};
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
    /// Creatures with this total power instead of a number of them, or cards
    /// with this total mana value.
    pub power: Option<i32>,
    pub by_mana_value: bool,
    /// Any number of them for which this is true.
    pub until: Option<(Condition, EffectCtx)>,
    pub how: Use,
    /// What a creature has more than its power for this cost.
    pub extra: fn(&Characteristics) -> i32,
}

impl Candidates {
    /// There can be more of them than needed.
    pub fn any_number(&self) -> bool {
        self.power.is_some() || self.until.is_some()
    }
}

fn nothing(_: &Characteristics) -> i32 {
    0
}

/// How much more its toughness is, if a rule says to use that.
fn swapped(c: &Characteristics, rule: Restriction) -> i32 {
    if c.restricted(rule) {
        c.tough() - c.pow()
    } else {
        0
    }
}

/// A cost that objects still have to be picked for.
struct ToPick {
    from: Candidates,
    /// How many, or how much power.
    missing: i32,
    /// How much mana each of them saves, if this depends on it.
    saves: Vec<(ObjectId, u32)>,
    /// Their mana costs are taken off the cost, or added to it.
    costs: Option<Cost>,
    /// What each two of them have to do with each other.
    pairs: Option<Pairs>,
}

#[derive(Clone, Copy, PartialEq)]
enum Pairs {
    DifferentNames,
    SameOwner,
    Sharing(Quality),
}

impl ToPick {
    fn saves(&self, id: ObjectId) -> u32 {
        self.saves.iter().find(|s| s.0 == id).map_or(0, |s| s.1)
    }
}

/// No card has a higher mana value.
pub(crate) const MOST_MANA_VALUE: u32 = 16;

/// How many ways to pick objects for costs are tried.
const PICKS: u32 = 300;

pub(crate) fn counters_on(o: &Object, kind: &str) -> u32 {
    o.counters.get(kind).copied().unwrap_or(0)
}

/// Of this kind, or of all kinds.
fn counters_of(o: &Object, kind: &Option<String>) -> u32 {
    kind.as_ref()
        .map_or_else(|| o.counters.values().sum(), |k| counters_on(o, k))
}

/// "X can't be 0."
pub(crate) fn least_x(costs: &[Cost]) -> u32 {
    costs.contains(&Cost::NonzeroX).into()
}

impl Look<'_> {
    /// "X can't be greater than the number of players in the game."
    pub(crate) fn most_x(&self, costs: &[Cost], ctx: &EffectCtx) -> u32 {
        let most = costs.iter().filter_map(|c| match c {
            Cost::XAtMost(v) => Some(self.value(v, ctx).max(0) as u32),
            _ => None,
        });
        most.min().unwrap_or(999)
    }
}

/// Whether X stands for a number that is only in the other costs.
pub(crate) fn uses_x(costs: &[Cost]) -> bool {
    costs.iter().any(|c| {
        use Cost::*;
        match c {
            LoyaltyMinusX | ManaXTimes(_) | XIsOneOf { .. } => true,
            Sacrifice { count, .. }
            | Discard { count, .. }
            | Reveal { count, .. }
            | Exile { count, .. }
            | Return { count, .. }
            | TapOthers { count, .. }
            | Unattach { count, .. }
            | UntapOthers { count, .. }
            | Put { count, .. }
            | Behold { count, .. }
            | RemoveCounters { count, .. }
            | AddCounters { count, .. }
            | PayCounters { count, .. }
            | Mill(count)
            | ExileTop(count)
            | PayLife(count) => *count == Value::X || picks_by_x(c),
            _ => false,
        }
    })
}

impl Cost {
    /// "Sacrifice all lands you control": nothing to choose.
    pub(crate) fn takes_all(&self) -> bool {
        use Cost::*;
        match self {
            Sacrifice { count, .. } | Exile { count, .. } | TapOthers { count, .. } => matches!(count, Value::Count(_)),
            _ => false,
        }
    }

    /// The source moves for it.
    fn takes_the_source(&self) -> bool {
        use Cost::*;
        matches!(
            self,
            SacrificeThis | ExileThis | ReturnThis | DiscardThis | ThisToBottom
        )
    }
}

/// "A blue card with mana value X": what can be picked depends on X, so a
/// higher number can be possible where a lower one is not.
pub(crate) fn picks_by_x(cost: &Cost) -> bool {
    // "Exile one or more artifacts with total mana value X."
    fn until_x(c: &Condition) -> bool {
        match c {
            Condition::AtLeast(_, v) => *v == Value::X,
            Condition::All(all) => all.iter().any(until_x),
            _ => false,
        }
    }
    fn about_x(f: &Filter) -> bool {
        match f {
            Filter::ManaValueAtLeast(v) | Filter::ManaValueAtMost(v) => **v == Value::X,
            Filter::All(all) | Filter::AnyOf(all) => all.iter().any(about_x),
            Filter::Not(f) => about_x(f),
            _ => false,
        }
    }
    match cost {
        Cost::XIsOneOf { .. } => true,
        Cost::Exile { until: Some(c), .. } if until_x(c) => true,
        Cost::Sacrifice { what, .. }
        | Cost::Discard { what, .. }
        | Cost::Exile { what, .. }
        | Cost::Unattach { what, .. } => about_x(what),
        _ => false,
    }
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
                by_mana_value: false,
                until: None,
                how,
                extra: nothing,
            })
        };
        match cost {
            Cost::Sacrifice { what, count, power } => {
                let power = power.as_ref().map(|v| look.value(v, ctx));
                let mut all = mine(what);
                all.retain(|id| self.can_sacrifice(p, *id));
                found(all, count, Use::Gone).map(|c| Candidates { power, ..c })
            }
            Cost::Return { what, count } => found(mine(what), count, Use::Gone),
            Cost::TapOthers { what, count, power } => {
                let mut c = mine(what);
                c.retain(|id| !self.objects[id].tapped && !(all.contains(&Cost::Tap) && *id == source));
                let power = power.as_ref().map(|v| look.value(v, ctx));
                let extra = match self.cache.get(&source) {
                    Some(v) if v.is_a("Vehicle") => {
                        c.retain(|id| !self.cache[id].restricted(Restriction::CantCrew));
                        |c: &Characteristics| {
                            let extra = c.crew_power + swapped(c, Restriction::CrewsByToughness);
                            extra + (c.pow() + extra) * (c.crew_times.max(1) - 1)
                        }
                    }
                    Some(c) if c.is_a("Mount") => {
                        |c: &Characteristics| c.saddle_power + swapped(c, Restriction::SaddlesByToughness)
                    }
                    _ => nothing,
                };
                found(c, count, Use::Tapped).map(|c| Candidates { power, extra, ..c })
            }
            Cost::UntapOthers { what, count } => {
                let all = self.battlefield.iter().copied();
                let tapped = all.filter(|id| self.objects[id].tapped && !self.stuck(*id) && fits(id, what));
                found(tapped.collect(), count, Use::Kept)
            }
            Cost::Behold {
                what,
                count,
                exile,
                from,
            } => {
                let mut all = match from {
                    Zone::Hand => hand(what),
                    _ => {
                        let there = self.cards_there(p, *from, false).into_iter();
                        there.filter(|id| fits(id, what)).collect()
                    }
                };
                all.extend(mine(what));
                found(all, count, if *exile { Use::Gone } else { Use::Kept })
            }
            Cost::Put {
                what,
                count,
                from,
                anyones,
                ..
            } => {
                let cards = match from {
                    Zone::Hand => hand(what),
                    Zone::Battlefield => mine(what),
                    _ => self
                        .cards_there(p, *from, *anyones)
                        .into_iter()
                        .filter(|id| *id != source && fits(id, what))
                        .collect(),
                };
                found(cards, count, Use::Gone)
            }
            Cost::Unattach { what, count } => {
                let on = |id: &ObjectId| self.objects[id].attached_to.is_some();
                let all = self.battlefield.iter().copied();
                found(all.filter(|id| on(id) && fits(id, what)).collect(), count, Use::Kept)
            }
            Cost::Discard {
                what,
                count,
                random: false,
            } => found(hand(what), count, Use::Gone),
            Cost::Reveal { what, count } => found(hand(what), count, Use::Kept),
            Cost::Exile {
                what,
                from,
                count,
                mana_value,
                until,
                top,
                or_from,
            } => {
                let there = |zone: &Zone| match zone {
                    Zone::Hand => hand(what),
                    Zone::Battlefield => mine(what),
                    // "A spell you control".
                    Zone::Stack => {
                        let spells = self.stack.iter().filter(|i| i.is_spell() && i.controller == p);
                        spells.map(|i| i.id).filter(|id| fits(id, what)).collect()
                    }
                    _ => {
                        let all = self.cards_there(p, *zone, false).into_iter();
                        all.filter(|id| *id != source && fits(id, what)).collect()
                    }
                };
                let mut cards: Vec<ObjectId> = [Some(from), or_from.as_ref()]
                    .into_iter()
                    .flatten()
                    .flat_map(there)
                    .collect();
                if *top {
                    let graveyard = &self.player(p).graveyard;
                    cards.sort_by_key(|id| std::cmp::Reverse(graveyard.iter().position(|x| x == id)));
                    cards.truncate(n(count) as usize);
                }
                let power = mana_value.as_ref().map(|v| look.value(v, ctx));
                found(cards, count, Use::Gone).map(|c| Candidates {
                    power,
                    by_mana_value: true,
                    until: until.as_ref().map(|u| (*u.clone(), ctx.clone())),
                    ..c
                })
            }
            Cost::AddCounters {
                on: Some(what),
                kind,
                anyones,
                ..
            } => {
                let ids = match anyones {
                    true => self.battlefield.iter().copied().filter(|id| fits(id, what)).collect(),
                    false => mine(what),
                };
                let ids = ids.into_iter().filter(|id| !self.never_gets(*id, kind));
                found(ids.collect(), &Value::N(1), Use::Kept)
            }
            Cost::RemoveCounters {
                kind,
                count,
                from: Some(what),
            } => {
                // One entry for each counter, so that several can come from one permanent.
                let all = mine(what).into_iter();
                let each = all.flat_map(|id| vec![id; counters_of(&self.objects[&id], kind) as usize]);
                found(each.collect(), count, Use::Kept)
            }
            _ => None,
        }
    }

    fn cards_there(&self, p: PlayerId, zone: Zone, anyones: bool) -> Vec<ObjectId> {
        let there = self
            .objects
            .values()
            .filter(|o| o.zone == zone && (anyones || o.owner == p));
        there.map(|o| o.id).collect()
    }

    /// The power or the mana value that something has for a cost.
    fn counts_as(&self, id: ObjectId, cands: &Candidates) -> i32 {
        if cands.by_mana_value {
            return self.look().mana_value(id) as i32;
        }
        let c = &self.cache[&id];
        c.pow() + (cands.extra)(c)
    }

    /// Whether these objects pay the whole cost that `cands` are for.
    pub(crate) fn enough(&self, cands: &Candidates, chosen: &[ObjectId]) -> bool {
        if let Some((until, ctx)) = &cands.until {
            let last = chosen.iter().copied().map(Target::Object).collect();
            return self.look().condition(until, &EffectCtx { last, ..ctx.clone() });
        }
        match cands.power {
            Some(n) => {
                let power = |id: &ObjectId| self.counts_as(*id, cands);
                chosen.iter().map(power).sum::<i32>() >= n && (n <= 0 || !chosen.is_empty())
            }
            None => chosen.len() >= cands.count as usize,
        }
    }

    /// Whether the whole cost can be paid, given the objects `chosen` so far.
    /// With assist others may be willing to help.
    pub(crate) fn payable(&self, bill: &Bill, mana: &ManaCost, costs: &[Cost], chosen: &[Vec<ObjectId>]) -> bool {
        if bill.x_known {
            return self.payable_for_x(bill, mana, costs, chosen);
        }
        // As long as X is not known, some X has to work.
        let least = least_x(costs);
        if bill.ctx.x < least && !costs.iter().any(picks_by_x) {
            let ctx = &EffectCtx {
                x: least,
                ..bill.ctx.clone()
            };
            return self.payable_for_x(&Bill { ctx, ..*bill }, mana, costs, chosen);
        }
        if bill.ctx.x == 0 && costs.iter().any(picks_by_x) {
            return (least..=MOST_MANA_VALUE).any(|x| {
                let ctx = &EffectCtx { x, ..bill.ctx.clone() };
                self.payable_for_x(&Bill { ctx, ..*bill }, mana, costs, chosen)
            });
        }
        self.payable_for_x(bill, mana, costs, chosen)
    }

    /// The same for the X that `bill` says.
    pub(crate) fn payable_for_x(&self, bill: &Bill, mana: &ManaCost, costs: &[Cost], chosen: &[Vec<ObjectId>]) -> bool {
        self.payable_alone(bill, mana, costs, chosen) || {
            let others = self.assistants(bill, mana);
            let most = others.iter().map(|(_, n)| *n).max().unwrap_or(0);
            most > 0 && self.payable_alone(bill, &mana.without_generic(most), costs, chosen)
        }
    }

    /// Whether players can gain the life that a cost gives them. Without a
    /// chosen opponent one of them has to be able to. And whether there is enough
    /// to choose from, if they do this so many times.
    pub(crate) fn can_do(&self, effects: &[Effect], ctx: &EffectCtx, times: usize) -> bool {
        let look = self.look();
        let gains = |p: PlayerId| self.can_gain_life(p);
        effects.iter().all(|e| match e {
            Effect::GainLife { who: Sel::Promised, .. } if ctx.cast.promised.is_none() => {
                look.players(&Sel::EachOpponent, ctx).into_iter().any(gains)
            }
            Effect::GainLife { who, .. } => look.players(who, ctx).into_iter().all(gains),
            Effect::Pick(p) if !p.up_to && !p.any_number && !p.all => {
                let from = look.objects(&p.from, ctx).into_iter();
                let fits = from.filter(|id| look.matches(*id, &p.what, ctx.pov())).count();
                fits >= times * look.value(&p.count, ctx).max(0) as usize
            }
            _ => true,
        })
    }

    fn payable_alone(&self, bill: &Bill, mana: &ManaCost, costs: &[Cost], chosen: &[Vec<ObjectId>]) -> bool {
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
        let mana = &self.with_life_for(bill, mana);
        let (p, source) = (ctx.controller, ctx.source);
        let o = self.objects.get(&source);
        let pl = self.player(p);
        let n = |v: &Value| bill.look.value(v, ctx).max(0) as u32;
        let own = |kind: &str| o.map_or(0, |o| counters_on(o, kind));
        let mut r = self.reserved(bill.look, ctx, costs, chosen);
        r.busy.extend(bill.busy);
        let mut picks: Vec<ToPick> = vec![];
        for (i, c) in costs.iter().enumerate() {
            if let Some(mut cands) = self.cost_candidates(ctx, c, costs) {
                let have = chosen.get(i).map_or(&[][..], |v| v);
                if matches!(c, Cost::Sacrifice { .. }) {
                    let kept = |id: &ObjectId| self.bill_forbids(bill, Some(*id));
                    if have.iter().any(kept) {
                        return false;
                    }
                    cands.objects.retain(|id| !kept(id));
                }
                if cands.until.is_some() {
                    if !self.enough(&cands, &[have, &cands.objects].concat()) {
                        return false;
                    }
                    continue;
                }
                let missing = match cands.power {
                    Some(goal) => goal - have.iter().map(|id| self.counts_as(*id, &cands)).sum::<i32>(),
                    None => cands.count as i32 - have.len() as i32,
                };
                if cands.how == Use::Kept {
                    // No counter can be removed for two costs.
                    let times = match c {
                        Cost::RemoveCounters { .. } => costs.iter().filter(|x| *x == c).count(),
                        _ => 1,
                    };
                    if cands.objects.len() < times * cands.count as usize {
                        return false;
                    }
                    continue;
                }
                // Prefer giving up things that are not needed for mana.
                match cands.power {
                    Some(_) => {
                        let mut objects = std::mem::take(&mut cands.objects);
                        objects.retain(|id| self.counts_as(*id, &cands) > 0);
                        objects.sort_by_key(|id| (self.worth_as_mana(*id) > 0, -self.counts_as(*id, &cands)));
                        cands.objects = objects;
                    }
                    None => cands.objects.sort_by_key(|id| self.worth_as_mana(*id)),
                }
                let mut saves: Vec<(ObjectId, u32)> = vec![];
                let its_cost = costs
                    .get(i + 1)
                    .filter(|c| matches!(c, Cost::LessItsCost | Cost::PlusItsCost));
                if its_cost == Some(&Cost::PlusItsCost) {
                    // Without a mana cost it can't be paid (rule 118.6).
                    let has_one = |id: &ObjectId| self.db.card(self.objects[id].face()).cost.is_some();
                    cands.objects.retain(has_one);
                }
                if its_cost == Some(&Cost::LessItsCost) || matches!(costs.get(i + 1), Some(Cost::LessForIt(_))) {
                    saves.extend(cands.objects.iter().map(|id| (*id, self.saves(ctx, costs, i, *id))));
                    saves.sort_by_key(|s| std::cmp::Reverse(s.1));
                    cands.objects = saves.iter().map(|s| s.0).collect();
                }
                let pairs = match costs.get(i + 1) {
                    Some(Cost::DifferentNames) => Some(Pairs::DifferentNames),
                    Some(Cost::SameOwner) => Some(Pairs::SameOwner),
                    Some(Cost::Sharing(q)) => Some(Pairs::Sharing(*q)),
                    _ => None,
                };
                if self.clash(pairs, have) {
                    return false;
                }
                picks.push(ToPick {
                    missing,
                    saves,
                    costs: its_cost.cloned(),
                    pairs,
                    from: cands,
                });
                continue;
            }
            let ok = match c {
                Cost::Tap => self.can_tap(source),
                Cost::Untap => self.can_untap(source),
                Cost::DiscardThis => o.is_some_and(|o| o.zone == Zone::Hand),
                Cost::SacrificeThis => {
                    o.is_some() && self.can_sacrifice(ctx.controller, source) && !self.bill_forbids(bill, Some(source))
                }
                Cost::ExileThis | Cost::ReturnThis | Cost::ThisToBottom => o.is_some(),
                // Nobody can pay that without a commander (rule 903.4f).
                Cost::PayLife(Value::IdentityColors) if !self.commanders.iter().any(|c| c.owner == ctx.controller) => {
                    false
                }
                Cost::PayLife(_) => {
                    r.life == 0 || self.life_to_pay(ctx.controller) >= r.life && !self.bill_forbids(bill, None)
                }
                Cost::Discard { count, .. } => pl.hand.iter().filter(|c| **c != source).count() >= n(count) as usize,
                Cost::Mill(v) | Cost::ExileTop(v) => pl.library.len() >= n(v) as usize,
                Cost::RemoveCounters { kind, count, .. } => o.map_or(0, |o| counters_of(o, kind)) >= n(count),
                Cost::PayCounters { kind, count } => pl.counter(kind) >= n(count),
                Cost::Loyalty(n) if *n > 0 => !self.never_gets(source, counters::LOYALTY),
                Cost::Loyalty(n) => own(counters::LOYALTY) as i32 >= -n,
                Cost::AddCounters { kind, .. } => !self.never_gets(source, kind),
                Cost::LoyaltyMinusX => {
                    let more = costs.iter().map(|c| if let Cost::Loyalty(n) = c { *n } else { 0 });
                    own(counters::LOYALTY) as i32 + more.sum::<i32>() >= ctx.x as i32
                }
                // "Rather than pay this spell's mana cost, you may have an opponent gain 3 life."
                Cost::Do(effects) => self.can_do(effects, ctx, costs.iter().filter(|x| *x == c).count()),
                Cost::XIsOneOf { among, value } => {
                    let look = self.look();
                    let is = |t: Target| {
                        let whom = EffectCtx {
                            whom: Some(t),
                            ..ctx.clone()
                        };
                        look.value(value, &whom).max(0) as u32 == ctx.x
                    };
                    look.select(among, ctx).into_iter().any(is)
                }
                _ => true,
            };
            if !ok {
                return false;
            }
        }
        if picks.is_empty() {
            return self.can_pay(bill, mana, &r);
        }
        self.pick_and_pay(bill, mana, &picks, r)
    }

    /// Whether objects can be picked so that the mana can still be paid.
    fn pick_and_pay(&self, bill: &Bill, mana: &ManaCost, picks: &[ToPick], mut r: Reserved) -> bool {
        // Most of the time the first objects will do.
        let mut works = |r: &Reserved| self.can_pay(bill, mana, r);
        if self.try_picks(
            picks,
            &|_, _| false,
            &mut 1,
            (0, 0, picks[0].missing),
            &mut r,
            &mut works,
        ) {
            return true;
        }
        // Without anything picked it is easier to pay.
        if !works(&r) {
            return false;
        }
        let mut tries = PICKS;
        let usable = self.usable_beside(bill, &r);
        let combiner = self.combiner(bill, mana, &r, &usable);
        let alike = |a: ObjectId, b: ObjectId| {
            let same = |p: &ToPick| {
                p.from.objects.contains(&a) == p.from.objects.contains(&b)
                    && p.saves(a) == p.saves(b)
                    && (p.costs.is_none() || self.printed_cost(a) == self.printed_cost(b))
                    && match p.pairs {
                        None => true,
                        Some(Pairs::DifferentNames) => self.share_a_name(&[a, b]),
                        Some(Pairs::SameOwner) => self.objects[&a].owner == self.objects[&b].owner,
                        Some(Pairs::Sharing(_)) => false,
                    }
                    && (p.from.power.is_none() || self.counts_as(a, &p.from) == self.counts_as(b, &p.from))
            };
            picks.iter().all(same) && combiner.alike(a, b)
        };
        self.try_picks(picks, &alike, &mut tries, (0, 0, picks[0].missing), &mut r, &mut works)
    }

    /// Goes through the ways to pick objects for the costs `at` and later.
    /// Those before `from` were left out, and `missing` is what the cost needs.
    fn try_picks(
        &self,
        picks: &[ToPick],
        alike: &dyn Fn(ObjectId, ObjectId) -> bool,
        tries: &mut u32,
        (at, from, missing): (usize, usize, i32),
        r: &mut Reserved,
        works: &mut dyn FnMut(&Reserved) -> bool,
    ) -> bool {
        let Some(pick) = picks.get(at) else {
            *tries -= 1;
            return works(r);
        };
        if missing <= 0 {
            let next = picks.get(at + 1).map_or(0, |p| p.missing);
            return self.try_picks(picks, alike, tries, (at + 1, 0, next), r, works);
        }
        let mut tried: Vec<ObjectId> = vec![];
        let tapped = pick.from.how == Use::Tapped;
        for (i, id) in pick.from.objects.iter().enumerate().skip(from) {
            let taken = if tapped { &r.busy } else { &r.leaving };
            if *tries == 0 {
                return false;
            }
            if self.still_there(pick, i, taken) < missing {
                // What was picked for the costs before this one leaves too little.
                *tries -= tried.is_empty() as u32;
                return false;
            }
            let used = if tapped { &r.busy } else { &r.leaving };
            if used.contains(id) || tried.iter().any(|t| alike(*t, *id)) {
                continue;
            }
            let before = used.iter().filter(|u| pick.from.objects.contains(u));
            if before.into_iter().any(|u| self.clash(pick.pairs, &[*u, *id])) {
                continue;
            }
            tried.push(*id);
            let worth = pick.from.power.map_or(1, |_| self.counts_as(*id, &pick.from));
            let used = if tapped { &mut r.busy } else { &mut r.leaving };
            used.push(*id);
            let before = (r.saves, r.less.clone(), r.more.clone());
            match pick.costs {
                Some(Cost::PlusItsCost) => r.more = r.more.plus(&self.printed_cost(*id)),
                Some(_) => r.less = r.less.plus(&self.printed_cost(*id)),
                None => r.saves += pick.saves(*id),
            }
            let found = self.try_picks(picks, alike, tries, (at, i + 1, missing - worth), r, works);
            let used = if tapped { &mut r.busy } else { &mut r.leaving };
            used.pop();
            (r.saves, r.less, r.more) = before;
            if found {
                return true;
            }
        }
        false
    }

    /// How much of this cost the objects from `first` on can pay at most, next to
    /// those that are taken. Without it, too few cards with different names or
    /// too little power would be tried in every combination.
    fn still_there(&self, pick: &ToPick, first: usize, taken: &[ObjectId]) -> i32 {
        let free = pick.from.objects[first..]
            .iter()
            .filter(|id| !taken.contains(id))
            .copied();
        match (pick.from.power, pick.pairs) {
            (Some(_), _) => free.map(|id| self.counts_as(id, &pick.from)).sum(),
            (None, None) => free.count() as i32,
            (None, pairs) => {
                let picked: Vec<ObjectId> =
                    (pick.from.objects.iter().filter(|id| taken.contains(id)).copied()).collect();
                let fits = free.filter(|id| !picked.iter().any(|p| self.clash(pairs, &[*p, *id])));
                let fits: Vec<ObjectId> = fits.collect();
                match pairs {
                    Some(Pairs::DifferentNames) => self.look().kinds_of(&fits, Quality::Name),
                    _ => fits.len() as i32,
                }
            }
        }
    }

    /// Whether two of these can't be picked together.
    fn clash(&self, pairs: Option<Pairs>, of: &[ObjectId]) -> bool {
        match pairs {
            None => false,
            Some(Pairs::DifferentNames) => self.share_a_name(of),
            Some(Pairs::SameOwner) => of.iter().any(|id| self.objects[id].owner != self.objects[&of[0]].owner),
            Some(Pairs::Sharing(q)) => {
                let mut all = (1..of.len()).flat_map(|i| (0..i).map(move |j| (of[i], of[j])));
                all.any(|(a, b)| self.look().alike(&[a, b], q) < 2)
            }
        }
    }

    /// Whether two of these don't have different names: they have one in common,
    /// or one of them has no name (rule 201.2b).
    fn share_a_name(&self, of: &[ObjectId]) -> bool {
        let mut pairs = (1..of.len()).flat_map(|i| (0..i).map(move |j| (of[i], of[j])));
        pairs.any(|(a, b)| self.look().kinds_of(&[a, b], Quality::Name) < 2)
    }

    /// 2 if a permanent has to go to add mana, 1 if it adds mana otherwise.
    fn worth_as_mana(&self, id: ObjectId) -> u32 {
        let Some(c) = self.cache.get(&id) else { return 0 };
        let (look, ctx) = (self.look(), EffectCtx::new(id, c.controller));
        let one = |a: &Arc<Ability>| match &**a {
            Ability::Activated(a) => {
                let simple = simple_mana(look, a, &ctx).filter(|s| s.is_free());
                simple.map_or(0, |s| if s.goes { 2 } else { 1 })
            }
            _ => 0,
        };
        c.abilities.iter().map(one).max().unwrap_or(0)
    }

    /// What the chosen objects and the source itself are needed for.
    pub(crate) fn reserved(&self, look: Look, ctx: &EffectCtx, costs: &[Cost], chosen: &[Vec<ObjectId>]) -> Reserved {
        let mut r = Reserved::default();
        for (i, c) in costs.iter().enumerate() {
            let picked = chosen.get(i).into_iter().flatten().copied();
            match costs.get(i + 1) {
                Some(c @ (Cost::LessItsCost | Cost::PlusItsCost)) => {
                    let all = picked.clone().map(|id| self.printed_cost(id));
                    let to = if *c == Cost::PlusItsCost {
                        &mut r.more
                    } else {
                        &mut r.less
                    };
                    all.for_each(|c| *to = to.plus(&c));
                }
                _ => r.saves += picked.clone().map(|id| self.saves(ctx, costs, i, id)).sum::<u32>(),
            }
            match c {
                Cost::Tap | Cost::Untap => r.busy.push(ctx.source),
                Cost::SacrificeThis | Cost::ExileThis | Cost::ReturnThis | Cost::DiscardThis | Cost::ThisToBottom => {
                    r.leaving.push(ctx.source)
                }
                Cost::TapOthers { .. } => r.busy.extend(picked),
                Cost::PayLife(v) => r.life += look.value(v, ctx).max(0),
                Cost::Reveal { .. }
                | Cost::RevealThis
                | Cost::Behold { exile: false, .. }
                | Cost::UntapOthers { .. }
                | Cost::Unattach { .. }
                | Cost::PromiseOpponent
                | Cost::RemoveCounters { .. }
                | Cost::AddCounters { .. } => {}
                _ => r.leaving.extend(picked),
            }
        }
        r
    }

    /// Without X. Nothing if it has none.
    fn printed_cost(&self, id: ObjectId) -> ManaCost {
        let o = self.objects.get(&id).map(|o| self.db.card(o.face()));
        o.and_then(|d| d.cost.clone()).unwrap_or_default().with_x(0)
    }

    /// How much generic mana it saves to use this object for the cost `i`.
    fn saves(&self, ctx: &EffectCtx, costs: &[Cost], i: usize, id: ObjectId) -> u32 {
        let v = match costs.get(i + 1) {
            Some(Cost::LessForIt(v)) => v,
            Some(Cost::LessItsCost) => return self.printed_cost(id).mana_value(),
            _ => return 0,
        };
        let with = EffectCtx {
            paid: vec![id],
            ..ctx.clone()
        };
        self.look().value(v, &with).max(0) as u32
    }

    fn sick(&self, id: ObjectId) -> bool {
        let c = self.cache.get(&id);
        let quick = |c: &Characteristics| c.has(&Keyword::Haste) || c.restricted(Restriction::AbilitiesWithHaste);
        self.objects[&id].sick && c.is_some_and(|c| c.is_creature() && !quick(c))
    }
    pub(crate) fn can_tap(&self, id: ObjectId) -> bool {
        let o = self.objects.get(&id);
        o.is_some_and(|o| o.zone == Zone::Battlefield && !o.tapped) && !self.sick(id)
    }
    fn can_untap(&self, id: ObjectId) -> bool {
        let o = self.objects.get(&id);
        o.is_some_and(|o| o.zone == Zone::Battlefield && o.tapped) && !self.sick(id) && !self.stuck(id)
    }

    /// For [`Game::is_linked`], `through` is what [`Game::printed_on`] says.
    pub(crate) fn exile_by(&mut self, source: ObjectId, through: Vec<CardId>, all: Vec<ObjectId>) {
        let exile = |id| Move {
            by: Some(source),
            through: through.clone(),
            ..Move::new(id, Zone::Exile)
        };
        for id in &all {
            self.off_stack(*id);
        }
        self.move_objects(all.into_iter().map(exile).collect());
    }

    /// Tells what was done with these to pay for something.
    fn did_all(&mut self, objects: Vec<ObjectId>, word: &str, to: ObjectId) {
        for object in objects {
            self.emit(crate::event::Event::Did {
                object,
                word: word.into(),
                to: Some(to),
            });
        }
    }

    /// Pays everything except mana.
    pub(crate) fn pay_costs(&mut self, ctx: &mut EffectCtx, costs: &[Cost], chosen: &[Vec<ObjectId>]) {
        let p = ctx.controller;
        let source = ctx.source;
        let n = |g: &Game, v: &Value| g.look().value(v, ctx).max(0) as u32;
        let mut paid: Vec<ObjectId> = vec![];
        let (mut removed, mut life_paid, mut sacrificed) = (0, 0, 0);
        // Something can be tapped and then sacrificed for the same costs.
        let mut order: Vec<(usize, &Cost)> = costs.iter().enumerate().collect();
        order.sort_by_key(|(_, c)| match c {
            Cost::Tap | Cost::Untap | Cost::TapOthers { .. } => 0,
            Cost::Reveal { .. } | Cost::RevealThis | Cost::RevealHand | Cost::RemoveCounters { .. } => 1,
            Cost::Named(_)
            | Cost::Waterbend(_)
            | Cost::NonzeroX
            | Cost::XAtMost(_)
            | Cost::XIsOneOf { .. }
            | Cost::XOf(_)
            | Cost::OnlyChosenColor
            | Cost::ManaXTimes(_)
            | Cost::Generic(_)
            | Cost::LessForIt(_)
            | Cost::LessItsCost
            | Cost::PlusItsCost
            | Cost::DifferentNames
            | Cost::SameOwner
            | Cost::Sharing(_)
            | Cost::ToDo { .. }
            | Cost::ItsMana { .. } => 3,
            Cost::Do(_) | Cost::LoyaltyMinusX => 4,
            _ => 2,
        });
        for (i, cost) in order {
            let picked = chosen.get(i).cloned().unwrap_or_default();
            paid.extend(&picked);
            self.begin_batch();
            match cost {
                Cost::Mana(_) | Cost::OneOf(_) => {}
                Cost::Tap => self.tap(source),
                Cost::Untap => self.untap(source),
                Cost::SacrificeThis => {
                    sacrificed += 1;
                    self.sacrifice(p, vec![source]);
                }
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
                    if matches!(ctx.ability.as_deref(), Some(Ability::Activated(a)) if a.cycling) {
                        self.objects.entry(source).and_modify(|o| o.cast.way = "cycled".into());
                    }
                    self.discard(p, vec![source]);
                }
                Cost::Sacrifice { .. } => {
                    sacrificed += picked.len() as u32;
                    // Before it goes, so that its own ability can trigger.
                    if matches!(costs.get(i + 1), Some(Cost::LessForIt(_))) {
                        self.did_all(picked.clone(), "is sacrificed for emerge", source);
                    }
                    self.sacrifice(p, picked);
                }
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
                Cost::PromiseOpponent => {} // It was said as the spell was cast.
                Cost::Do(effects) => self.agenda.push(Task::Effects {
                    ctx: EffectCtx {
                        for_cost: true,
                        ..ctx.clone()
                    },
                    queue: effects.clone().into(),
                }),
                Cost::RevealThis => self.reveal(p, source),
                Cost::RevealHand => {
                    let hand = self.player(p).hand.clone();
                    hand.iter().for_each(|id| self.reveal(p, *id));
                    paid.extend(hand);
                }
                Cost::Behold { exile, .. } => {
                    for id in &picked {
                        if self.objects.get(id).is_some_and(|o| o.zone == Zone::Hand) {
                            self.reveal(p, *id);
                        }
                    }
                    if *exile {
                        self.exile_by(source, self.printed_on(ctx), picked);
                    }
                }
                Cost::Put { to, bottom, .. } => {
                    let put = |id| Move {
                        bottom: *bottom,
                        ..Move::new(id, *to)
                    };
                    self.move_objects(picked.into_iter().map(put).collect());
                }
                Cost::ThisToBottom => {
                    self.move_objects(vec![Move {
                        bottom: true,
                        ..Move::new(source, Zone::Library)
                    }]);
                }
                Cost::Reveal { .. } => {
                    for card in picked {
                        self.reveal(p, card);
                    }
                }
                Cost::Exile { .. } => {
                    // Said before it is gone, so that it can still trigger itself.
                    if matches!(ctx.ability.as_deref(), Some(Ability::Activated(a)) if a.called == "craft") {
                        self.did_all(picked.clone(), "is exiled for crafting", source);
                    }
                    self.exile_by(source, self.printed_on(ctx), picked);
                }
                Cost::Return { .. } => {
                    self.move_objects(picked.into_iter().map(|id| Move::new(id, Zone::Hand)).collect());
                }
                Cost::TapOthers { .. } => {
                    picked.iter().for_each(|id| self.tap(*id));
                    self.did_all(picked, "is tapped for", source);
                }
                Cost::UntapOthers { .. } => picked.into_iter().for_each(|id| self.untap(id)),
                Cost::Unattach { .. } => picked.into_iter().for_each(|id| self.unattach(id)),
                Cost::Mill(v) | Cost::ExileTop(v) => {
                    let to = if matches!(cost, Cost::Mill(_)) {
                        Zone::Graveyard
                    } else {
                        Zone::Exile
                    };
                    let mut count = n(self, v) as usize;
                    if to == Zone::Graveyard {
                        count = self.to_mill(p, count as u32) as usize;
                    }
                    let top: Vec<ObjectId> = self.player(p).library.iter().rev().take(count).copied().collect();
                    paid.extend(&top);
                    let through = self.printed_on(ctx);
                    let away = |id| Move {
                        by: Some(source),
                        through: through.clone(),
                        ..Move::new(id, to)
                    };
                    let new = self.move_objects(top.into_iter().map(away).collect());
                    if to == Zone::Graveyard {
                        self.tell_milled(&new);
                    }
                }
                Cost::PayLife(v) => {
                    let n = n(self, v);
                    life_paid += n;
                    self.pay_life(p, n);
                }
                Cost::RemoveCounters { kind: None, .. } => {}
                Cost::RemoveCounters {
                    kind: Some(kind),
                    from: Some(_),
                    ..
                } => {
                    removed += picked.len() as u32;
                    picked.into_iter().for_each(|id| self.remove_counters(id, kind, 1));
                }
                Cost::RemoveCounters {
                    kind: Some(kind),
                    count,
                    ..
                } => {
                    let n = n(self, count);
                    removed += n;
                    self.remove_counters(source, kind, n);
                }
                Cost::PayCounters { kind, count } => self.take_counters(p, kind, n(self, count)),
                Cost::AddCounters { kind, count, on, .. } => {
                    let n = n(self, count);
                    let on = if on.is_some() { picked } else { vec![source] };
                    for id in on {
                        self.put_counters(id, kind, self.counters_to_add(id, kind, n, p, true), p);
                    }
                }
                Cost::ExertThis => self.exert(source, p),
                Cost::Named(word) => self.player_did(p, word, 0),
                Cost::Waterbend(_) => self.player_did(p, "waterbends", 0),
                Cost::Loyalty(n) => {
                    if *n > 0 {
                        let n = self.counters_to_add(source, counters::LOYALTY, *n as u32, p, true);
                        self.put_counters(source, counters::LOYALTY, n, p);
                    } else {
                        self.remove_counters(source, counters::LOYALTY, n.unsigned_abs());
                        removed += n.unsigned_abs();
                    }
                }
                Cost::LoyaltyMinusX => {
                    self.remove_counters(source, counters::LOYALTY, ctx.x);
                    removed += ctx.x;
                }
                // They were dealt with before.
                Cost::ItsMana { .. }
                | Cost::ToDo { .. }
                | Cost::NonzeroX
                | Cost::XAtMost(_)
                | Cost::XIsOneOf { .. }
                | Cost::XOf(_)
                | Cost::OnlyChosenColor
                | Cost::ManaXTimes(_)
                | Cost::Generic(_)
                | Cost::LessForIt(_)
                | Cost::LessItsCost
                | Cost::PlusItsCost
                | Cost::DifferentNames
                | Cost::SameOwner
                | Cost::Sharing(_) => {}
            }
        }
        if !paid.is_empty() {
            // Otherwise it stays what it was before a payment was offered.
            ctx.last = paid.iter().map(|o| Target::Object(*o)).collect();
        }
        ctx.paid = paid;
        ctx.left |= costs.iter().any(Cost::takes_the_source);
        ctx.removed = removed;
        ctx.life_paid = life_paid;
        ctx.sacrificed = sacrificed;
        // What a cost moved can be found in its new zone (rule 400.7j).
        if !self.objects.contains_key(&source) {
            ctx.went.push(source);
        }
        self.dirty = true;
        self.refresh();
    }
}
