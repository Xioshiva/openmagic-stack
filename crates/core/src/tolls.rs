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
        let mut due = Due::default();
        if attackers.is_empty() {
            return due;
        }
        let c = &self.cache[&id];
        for d in &c.combat {
            if let CombatRule::BlockCost { toll, what } = &d.rule {
                let ctx = duty_ctx(d);
                if attackers.iter().any(|a| self.look().matches(*a, what, ctx.pov())) {
                    self.charge(&mut due, toll, id, ctx);
                }
            }
        }
        for r in self.look().rules_of(c.controller) {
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
        };
        let pay = Casting::payment(ctx, &Costs(due.costs), paying).agreed();
        self.agenda.push(Task::Cast(Box::new(pay)));
    }

    // ---- How many ----

    /// Whether one more creature can attack this, after these.
    pub(crate) fn room_to_attack(&self, attackers: &[Attacker], what: Target) -> bool {
        let there = || attackers.iter().filter(|a| a.defender == what).count() as u32;
        let own = |r: &PlayerRule| match r {
            PlayerRule::AttacksWithAtMost(n) => attackers.len() as u32 >= *n,
            _ => false,
        };
        if self.look().rules_of(self.active).any(|r| own(&r.rule)) {
            return false;
        }
        match what {
            Target::Player(p) => !self
                .look()
                .rules_of(p)
                .any(|r| matches!(r.rule, PlayerRule::MaxAttackers(n) if there() >= n)),
            Target::Object(id) => {
                let full = |r: &CombatRule| matches!(r, CombatRule::MaxAttackers(n) if there() >= *n);
                !self
                    .cache
                    .get(&id)
                    .is_some_and(|c| c.combat.iter().any(|d| full(&d.rule)))
            }
        }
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
