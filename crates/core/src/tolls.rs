//! What it costs to attack and to block, and how many creatures can (rules
//! 508.1c, 508.1h, 509.1b, 509.1d).

use crate::card::*;
use crate::cast::Casting;
use crate::chars::Look;
use crate::combat::Attacker;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::pay::Paying;
use crate::payment::{Bill, Purpose};
use crate::requirements::duty_ctx;
use crate::types::*;

/// What a player has to pay for creatures, and the first thing that asks for it.
#[derive(Clone, Default)]
pub(crate) struct Due {
    costs: Vec<Cost>,
    source: Option<ObjectId>,
}

impl Due {
    pub fn is_free(&self) -> bool {
        self.costs.is_empty()
    }

    pub fn and(mut self, more: Due) -> Due {
        self.costs.extend(more.costs);
        self.source = self.source.or(more.source);
        self
    }
}

impl Look<'_> {
    /// The same after it was settled how much it is.
    pub(crate) fn settled_toll(&self, t: &Toll, ctx: &EffectCtx) -> Toll {
        Toll {
            cost: t.cost.clone(),
            times: Value::N(self.value(&t.times, ctx)),
        }
    }
}

impl Game {
    /// Adds a toll for this creature.
    fn charge(&self, due: &mut Due, toll: &Toll, id: ObjectId, ctx: EffectCtx) {
        let ctx = EffectCtx { that: Some(id), ..ctx };
        let n = self.look().value(&toll.times, &ctx).max(0) as usize;
        let costs = toll.cost.0.iter().cloned().cycle().take(n * toll.cost.0.len());
        due.costs.extend(costs);
        due.source = due.source.or((n > 0).then_some(ctx.source));
    }

    /// What its controller pays if this creature attacks this (rule 508.1h).
    pub(crate) fn attack_due(&self, id: ObjectId, what: Target) -> Due {
        let mut due = Due::default();
        for d in &self.cache[&id].combat {
            if let CombatRule::AttackCost(t) = &d.rule {
                self.charge(&mut due, t, id, duty_ctx(d));
            }
        }
        let Some(p) = self.defending_player(what) else {
            return due;
        };
        let meant = |t: &AttackToll| match what {
            Target::Player(_) => t.player,
            _ if self.look().is_player_or_walker(what) => t.planeswalkers,
            _ => t.battles,
        };
        let mut each = |t: &AttackToll, ctx: EffectCtx| {
            if meant(t) && self.look().matches(id, &t.by, ctx.pov()) {
                self.charge(&mut due, &t.toll, id, ctx);
            }
        };
        for (source, c) in self.acting().filter(|(_, c)| c.controller == p) {
            for a in &c.abilities {
                if let Ability::AttackCost(t) = &**a {
                    each(t, EffectCtx::new(source, p));
                }
            }
        }
        for r in self.look().rules_of(p) {
            if let PlayerRule::AttackCost(t) = &r.rule {
                each(t, r.ctx());
            }
        }
        due
    }

    /// What its controller pays if this creature blocks these (rule 509.1d).
    pub(crate) fn block_due(&self, id: ObjectId, attackers: &[ObjectId]) -> Due {
        self.more_block_due(id, attackers, &[])
    }

    /// What its controller pays more if this creature blocks these as well as
    /// the ones before. A cost to block is for the creature, not for each
    /// creature that it blocks.
    pub(crate) fn more_block_due(&self, id: ObjectId, attackers: &[ObjectId], before: &[ObjectId]) -> Due {
        let mut due = Due::default();
        if attackers.is_empty() {
            return due;
        }
        let c = &self.cache[&id];
        for d in &c.combat {
            if let CombatRule::BlockCost { toll, what } = &d.rule {
                let ctx = duty_ctx(d);
                let meant = |a: &ObjectId| self.look().matches(*a, what, ctx.pov());
                if attackers.iter().any(meant) && !before.iter().any(meant) {
                    self.charge(&mut due, toll, id, ctx);
                }
            }
        }
        for r in self.look().rules_of(c.controller).filter(|_| before.is_empty()) {
            if let PlayerRule::BlockCost(t) = &r.rule {
                self.charge(&mut due, t, id, r.ctx());
            }
        }
        due
    }

    /// Whether this player can pay it. `busy` can't be tapped for mana.
    pub(crate) fn can_pay_due(&self, p: PlayerId, due: &Due, busy: &[ObjectId]) -> bool {
        let ctx = EffectCtx::new(due.source.unwrap_or(ObjectId(0)), p);
        let bill = Bill {
            busy,
            ..Bill::new(self.look(), &ctx, Purpose::Other)
        };
        due.is_free() || self.payable(&bill, &mana_in(&due.costs), &due.costs, &[])
    }

    /// Whether this player can pay for a change to the dice.
    pub(crate) fn can_pay_for_roll(&self, p: PlayerId, source: ObjectId, change: &ChangeRolls) -> bool {
        let due = Due {
            costs: change.cost.0.clone(),
            source: Some(source),
        };
        self.can_pay_due(p, &due, &[])
    }

    /// The payment, which comes before anything else that is waiting.
    pub(crate) fn collect(&mut self, p: PlayerId, due: Due) {
        if due.is_free() {
            return;
        }
        let ctx = EffectCtx::new(due.source.unwrap_or(ObjectId(0)), p);
        let paying = Paying {
            ctx: ctx.clone(),
            then: vec![],
            otherwise: vec![],
            save: None,
            dice: false,
            together: false,
        };
        let pay = Casting::payment(ctx, &Costs(due.costs), paying).agreed();
        self.agenda.push(Task::Cast(Box::new(pay)));
    }

    // ---- How many ----

    /// Whether one more creature can attack this, after these.
    pub(crate) fn room_to_attack(&self, attackers: &[Attacker], what: Target) -> bool {
        let there = attackers.iter().filter(|a| a.defender == what).count();
        self.room_for_attackers(attackers) > 0 && there < self.most_attackers(what)
    }

    /// How many more creatures can attack after these.
    pub(crate) fn room_for_attackers(&self, attackers: &[Attacker]) -> usize {
        let most = self.look().rules_of(self.active).filter_map(|r| match &r.rule {
            PlayerRule::AttacksWithAtMost(n) => Some(*n as usize),
            _ => None,
        });
        most.min().map_or(usize::MAX, |n| n.saturating_sub(attackers.len()))
    }

    /// How many creatures can attack this each combat.
    pub(crate) fn most_attackers(&self, what: Target) -> usize {
        let most = match what {
            Target::Player(p) => {
                let rules = self.look().rules_of(p).filter_map(|r| match r.rule {
                    PlayerRule::MaxAttackers(n) => Some(n),
                    _ => None,
                });
                rules.min()
            }
            Target::Object(id) => {
                let duties = self.cache.get(&id).into_iter().flat_map(|c| &c.combat);
                let rules = duties.filter_map(|d| match d.rule {
                    CombatRule::MaxAttackers(n) => Some(n),
                    _ => None,
                });
                rules.min()
            }
        };
        most.map_or(usize::MAX, |n| n as usize)
    }

    /// How many of these a player can pay for together, the cheapest ones first.
    pub(crate) fn payable_together(&self, p: PlayerId, so_far: &Due, mut each: Vec<Due>) -> usize {
        each.sort_by_key(|d| mana_in(&d.costs).mana_value());
        let mut all = so_far.clone();
        let enough = |d: Due| {
            all = std::mem::take(&mut all).and(d);
            self.can_pay_due(p, &all, &[])
        };
        each.into_iter().map(enough).take_while(|paid| *paid).count()
    }

    /// How many more creatures this player can block with.
    pub(crate) fn room_to_block(&self, p: PlayerId) -> usize {
        let attackers = self.combat.iter().flat_map(|c| &c.attackers);
        let mut all: Vec<ObjectId> = attackers.flat_map(|a| a.blockers.iter().copied()).collect();
        all.sort();
        all.dedup();
        let own = |id: &&ObjectId| self.cache.get(id).is_some_and(|c| c.controller == p);
        let own = all.iter().filter(own).count();
        let left = |r: &PlayerRule| match r {
            PlayerRule::BlocksWithAtMost(n) => (*n as usize).saturating_sub(own),
            PlayerRule::BlocksInAll(n) => (*n as usize).saturating_sub(all.len()),
            _ => usize::MAX,
        };
        let left = self.look().rules_of(p).map(|r| left(&r.rule)).min();
        left.unwrap_or(usize::MAX)
    }
}
