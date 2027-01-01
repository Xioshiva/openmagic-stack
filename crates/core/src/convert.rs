//! Mana abilities that cost mana themselves, such as those of Signets and
//! filter lands, while something else is being paid for (rule 605.3a).
//!
//! They are only looked at if everything else is not enough, or if the player
//! picks one. Some of them are used one after the other: the mana of each can
//! pay for the next ones, and nothing pays for itself.

use crate::combine::{in_order, Combiner};
use crate::decision::Choice;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::mana::*;
use crate::payment::*;
use crate::types::*;

/// How many sets of them, and orders in each set, are tried.
const TRIES: u32 = 150;
/// More of them at once are left to the player.
const MOST: usize = 10;

/// The ability that is to be used first, and the mana that it adds then.
pub(crate) type First = (ObjectId, usize, ManaPool);

/// Using such an ability once.
struct Turn<'a> {
    u: &'a Usable,
    offers: ManaSource,
    cost: &'a ManaCost,
}

impl Turn<'_> {
    fn same(&self, o: &Turn, look: &Game) -> bool {
        let face = |t: &Turn| look.objects.get(&t.u.object).map(|o| (o.face(), o.counters.clone()));
        let what = |t: &Turn| {
            let units = t.offers.iter().map(Offer::units).collect::<Vec<_>>();
            (units, t.u.price, t.u.life, t.u.hurts, t.u.alone())
        };
        self.cost == o.cost && what(self) == what(o) && face(self) == face(o)
    }
    /// How much more mana there can be because of it.
    fn gain(&self) -> i32 {
        let most = self.offers.iter().map(|o| o.units().len()).max().unwrap_or(0);
        most as i32 - self.cost.mana_value() as i32
    }
}

/// Uses these in this order.
fn plan(b: &Budget, all: &[Turn], order: &[usize], any_order: bool) -> Budget {
    let mut b = b.clone();
    for i in order {
        b.converts.push(Convert {
            source: b.sources.len(),
            cost: all[*i].cost.clone(),
        });
        b.sources.push(all[*i].offers.clone());
    }
    b.any_order = any_order;
    b
}

/// The next order of these numbers, if this is not the last one.
fn next_order(all: &mut [usize]) -> bool {
    let Some(i) = all.windows(2).rposition(|w| w[0] < w[1]) else {
        return false;
    };
    let j = all.iter().rposition(|x| *x > all[i]).unwrap();
    all.swap(i, j);
    all[i + 1..].reverse();
    true
}

impl Game {
    /// Goes through the ways to use some of these abilities beside everything
    /// else, until something works. If one has to be first, the others follow.
    pub(crate) fn converting<T>(
        &self,
        b: &Bill,
        r: &Reserved,
        (cost, extra): (&ManaCost, &[Kinds]),
        first: Option<First>,
        mut works: impl FnMut(&Budget, &[ObjectId]) -> Option<T>,
    ) -> Option<T> {
        let (costly, plain): (Vec<_>, Vec<_>) = self.usable_beside(b, r).into_iter().partition(|u| u.cost.is_some());
        let for_mana = b.what == Purpose::Ability && self.look().is_mana_ability(b.ctx);
        let mut all: Vec<Turn> = vec![];
        for u in &costly {
            let ([(None, made)], Some(price)) = (&u.gives[..], &u.cost) else {
                continue;
            };
            // Nothing pays for itself, and some give no mana now.
            if for_mana && u.object == b.ctx.source || made.is_empty() {
                continue;
            }
            let often = if u.alone() {
                1
            } else {
                u.uses.min(cost.mana_value() as u32 + 1).min(4)
            };
            for _ in 0..often {
                all.push(Turn {
                    u,
                    offers: u.offers(None, made).collect(),
                    cost: price,
                });
            }
        }
        if let Some((object, ability, mana)) = first {
            let at = all
                .iter()
                .position(|t| (t.u.object, t.u.ability) == (object, ability))?;
            all.swap(0, at);
            let gives = |o: &Offer| matches!(&o.gives, Gives::Mana { mana: m, .. } if *m == mana);
            all[0].offers.retain(gives);
            if all[0].offers.is_empty() {
                return None;
            }
        }
        let fixed = usize::from(first.is_some()).min(all.len());
        all[fixed..].sort_by_key(|t| (t.u.price, t.cost.pips.len(), std::cmp::Reverse(t.gain())));
        all.truncate(MOST);
        if all.is_empty() || self.hopeless(&self.combiner(b, cost, r, &plain), &all, (cost, extra)) {
            return None;
        }
        let like: Vec<bool> = (0..all.len())
            .map(|i| i > fixed && all[i].same(&all[i - 1], self))
            .collect();
        let mut sets: Vec<u32> = (1..1 << all.len()).collect();
        sets.retain(|s| fixed == 0 || s & 1 == 1);
        sets.sort_by_key(|s| s.count_ones());
        let mut tries = TRIES;
        for set in sets {
            let has = |i: &usize| set >> i & 1 == 1;
            let chosen: Vec<usize> = (0..all.len()).filter(has).collect();
            if chosen.iter().any(|i| like[*i] && !has(&(i - 1))) {
                continue;
            }
            let Some(then) = self.beside_these(b, r, &all, &chosen) else {
                continue;
            };
            let usable = self.still_usable(b, &then, plain.clone());
            let add = |best: Budget| plan(&best, &all, &chosen, true);
            let found = self.each_budget_of(b, &then, &usable, (cost, extra), &add, |budget, outlets| {
                let every: Vec<usize> = (0..budget.sources.len() + chosen.len()).collect();
                tries = tries.checked_sub(1)?;
                let loose = plan(budget, &all, &chosen, true);
                loose.pay(&every, extra, cost)?;
                let mut order = chosen.clone();
                loop {
                    let found = works(&plan(budget, &all, &order, false), outlets);
                    if found.is_some() || tries == 0 || !next_order(&mut order[fixed..]) {
                        return found;
                    }
                    tries -= 1;
                }
            });
            if found.is_some() || tries == 0 {
                return found;
            }
        }
        None
    }

    /// What is reserved as well if these are used, or `None` if they can't be
    /// used together.
    fn beside_these(&self, b: &Bill, r: &Reserved, all: &[Turn], chosen: &[usize]) -> Option<Reserved> {
        let mut then = r.clone();
        let mut hurts = false;
        for i in chosen {
            let u = all[*i].u;
            let others = chosen.iter().filter(|j| *j != i).map(|j| all[*j].u);
            let mut same = others.filter(|o| o.object == u.object);
            if same.any(|o| u.goes || o.goes || u.taps && o.taps) {
                return None;
            }
            if u.alone() {
                then.busy.push(u.object);
            }
            // It has to be there when its turn comes.
            then.leaving.push(u.object);
            then.life += u.life as i32;
            hurts |= u.hurts;
        }
        let enough = then.life + i32::from(hurts) <= self.life_to_pay(b.ctx.controller);
        (enough || then.life == r.life).then_some(then)
    }

    /// Whether the cost is too high, or asks for the wrong colours, even if all
    /// of these were free and everything could be used at once.
    fn hopeless(&self, c: &Combiner, all: &[Turn], (cost, extra): (&ManaCost, &[Kinds])) -> bool {
        let mut best = c.at_best();
        let most = |s: &ManaSource| s.iter().map(|o| o.units().len()).max().unwrap_or(0) as i32;
        let there = best.pool.len() + extra.len() + best.delve as usize;
        let have = there as i32 + best.sources.iter().map(most).sum::<i32>();
        let have = have + all.iter().map(|t| t.gain().max(0)).sum::<i32>();
        let need = cost.pips.iter().filter(|p| !p.takes_life()).count() as i32 + cost.generic as i32;
        best.sources.extend(all.iter().map(|t| t.offers.clone()));
        let every: Vec<usize> = (0..best.sources.len()).collect();
        have < need || best.pay(&every, extra, cost).is_none()
    }

    /// What has to be used for this ability, in order, so that the rest of the
    /// cost can still be paid: first what pays for it, and then itself.
    pub(crate) fn first_use(&self, b: &Bill, cost: &ManaCost, r: &Reserved, c: &Choice) -> Option<Vec<Offer>> {
        let Choice::TapForMana {
            object, ability, mana, ..
        } = *c
        else {
            return None;
        };
        let first = Some((object, ability, mana));
        self.converting(b, r, (cost, &[]), first, |budget, outlets| {
            let pay = solve(budget, cost)?;
            let feed = pay.feeds.first()?;
            let offer = |u: &(usize, usize)| &budget.sources[u.0][u.1];
            let itself = budget.converts.first()?.source;
            let (mut now, mut later): (Vec<_>, Vec<_>) = pay
                .uses
                .iter()
                .filter(|u| u.0 != itself)
                .partition(|u| feed.iter().any(|f| f.0 == Some(u.0)));
            // What is given up for it has to be used before.
            while let Some(i) = later.iter().position(|u| now.iter().any(|n| offer(n).ends(offer(u)))) {
                now.push(later.remove(i));
            }
            let mut out: Vec<Offer> = now.iter().map(|u| offer(u).clone()).collect();
            out.sort_by_key(|o| in_order(o, outlets));
            out.push(Offer {
                feed: feed.iter().map(|f| f.1).collect(),
                ..offer(pay.uses.iter().find(|u| u.0 == itself)?).clone()
            });
            Some(out)
        })
    }

    /// Whether the rest could be paid if this ability was used now.
    pub(crate) fn can_be_first(&self, b: &Bill, cost: &ManaCost, r: &Reserved, first: First) -> bool {
        let works = |budget: &Budget, _: &[ObjectId]| {
            let every: Vec<usize> = (0..budget.sources.len()).collect();
            budget.pay(&every, &[], cost).map(|_| ())
        };
        self.converting(b, r, (cost, &[]), Some(first), works).is_some()
    }

    /// Uses a mana ability, and pays for it with the mana that was picked.
    pub(crate) fn use_offer(&mut self, p: PlayerId, o: &Offer) -> Vec<Task> {
        match o.feed.is_empty() || self.feed(p, o).is_some() {
            true => self.use_mana_ability(p, &o.choice()),
            false => vec![],
        }
    }

    fn feed(&mut self, p: PlayerId, o: &Offer) -> Option<()> {
        let Gives::Mana { ability, .. } = o.gives else {
            return None;
        };
        let ctx = EffectCtx {
            ability: self.look().chars(o.object)?.abilities.get(ability).cloned(),
            ..EffectCtx::new(o.object, p)
        };
        let mut pool = self.pool(&Bill::new(self.look(), &ctx, Purpose::Ability));
        let mut spent = vec![];
        for kinds in &o.feed {
            let at = pool.iter().position(|m| m.kinds() == *kinds)?;
            spent.push(pool.remove(at));
        }
        self.spend(p, &spent);
        Some(())
    }
}
