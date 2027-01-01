//! Taking counters away and moving them (rule 122), with the choices of
//! kinds and numbers that belong to it.

use crate::card::*;
use crate::costs::counters_on;
use crate::damage::DamageSpec;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Counters that are taken from one permanent, once the player has picked them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Taking {
    pub player: PlayerId,
    source: ObjectId,
    from: ObjectId,
    /// Where they are moved to.
    to: Option<ObjectId>,
    /// What can still be picked.
    there: BTreeMap<String, u32>,
    left: u32,
    up_to: bool,
    picked: BTreeMap<String, u32>,
}

impl Taking {
    fn pick(&mut self, kind: &str, n: u32) {
        let Some(there) = self.there.get_mut(kind) else { return };
        let n = n.min(*there);
        *there -= n;
        self.there.retain(|_, n| *n > 0);
        self.left -= n.min(self.left);
        if n > 0 {
            *self.picked.entry(kind.into()).or_insert(0) += n;
        }
    }
}

/// What is divided among permanents as an effect says so.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Share {
    Counters(String),
    /// Damage from this.
    Damage(ObjectId),
}

/// Counters or damage that a player distributes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Sharing {
    pub player: PlayerId,
    kind: Share,
    left: u32,
    /// What can still get some.
    open: Vec<ObjectId>,
    shares: Vec<(ObjectId, u32)>,
}

impl Sharing {
    pub(crate) fn new(player: PlayerId, kind: Share, left: u32, open: Vec<ObjectId>) -> Self {
        Sharing {
            player,
            kind,
            left,
            open,
            shares: vec![],
        }
    }

    fn give(&mut self, n: u32) {
        let n = n.min(self.left);
        self.left -= n;
        self.shares.push((self.open.remove(0), n));
    }
}

impl Game {
    /// Asks for one permanent after the other, and then puts all counters on
    /// them or deals all damage at the same time. The last one gets what is left.
    pub(crate) fn share_out(&mut self, mut s: Sharing, answer: Option<Choice>) {
        if let Some(Choice::Number(n)) = answer {
            s.give(n);
        }
        if s.left > 0 && s.open.len() > 1 {
            let kind = DecisionKind::Divide {
                target: Target::Object(s.open[0]),
                remaining: s.left,
            };
            let options = (0..=s.left).map(Choice::Number).collect();
            return self.ask(s.player, kind, options, Task::Sharing(s));
        }
        if !s.open.is_empty() {
            s.give(s.left);
        }
        let shares = s.shares.into_iter().filter(|(_, n)| *n > 0);
        match s.kind {
            Share::Counters(kind) => {
                self.begin_batch();
                shares.for_each(|(id, n)| self.add_counters(id, &kind, n, s.player));
            }
            Share::Damage(from) => {
                let damage = |(id, amount)| DamageSpec {
                    source: from,
                    target: Target::Object(id),
                    amount,
                    combat: false,
                    for_sure: false,
                };
                let all = shares.map(damage).collect();
                self.deal_damage(all);
            }
        }
    }

    /// Counters go away from each of these permanents, or onto `to`.
    pub(crate) fn take_from_permanents(
        &mut self,
        from: Vec<ObjectId>,
        to: Option<ObjectId>,
        kind: Option<&String>,
        count: Option<u32>,
        up_to: bool,
        ctx: &EffectCtx,
    ) {
        self.set_removed(0);
        self.begin_batch();
        for id in from.into_iter().rev() {
            let mut there = self.objects[&id].counters.clone();
            let c = self.cache.get(&id);
            let stuck = c.is_some_and(|c| c.restricted(Restriction::KeepsStunCounters));
            there.retain(|k, _| kind.is_none_or(|kind| kind == k) && !(stuck && k == counters::STUN));
            self.agenda.push(Task::Taking(Taking {
                player: ctx.controller,
                source: ctx.source,
                from: id,
                to,
                there,
                left: count.unwrap_or(u32::MAX),
                up_to,
                picked: BTreeMap::new(),
            }));
        }
    }

    pub(crate) fn take_picked(&mut self, mut t: Taking, answer: Option<Choice>) {
        match answer {
            Some(Choice::Word(k)) => t.pick(&k, 1),
            Some(Choice::Number(n)) => {
                let only = t.there.keys().next().cloned().unwrap_or_default();
                t.pick(&only, n);
                t.left = 0;
            }
            Some(_) => t.left = 0,
            None => {}
        }
        let all: u32 = t.there.values().sum();
        if t.left > 0 && all > 0 && (t.up_to || all > t.left) {
            let kinds: Vec<(String, u32)> = t.there.clone().into_iter().collect();
            let kind = DecisionKind::ChooseCounters {
                object: t.from,
                source: t.source,
                moved: t.to,
            };
            let options = match &kinds[..] {
                [(k, n)] => {
                    if !t.up_to {
                        t.pick(k, t.left);
                        return self.take_picked(t, Some(Choice::Done));
                    }
                    (0..=(*n).min(t.left)).map(Choice::Number).collect()
                }
                _ => {
                    let words = kinds.into_iter().map(|(k, _)| Choice::Word(k));
                    words.chain(t.up_to.then_some(Choice::Done)).collect()
                }
            };
            return self.ask(t.player, kind, options, Task::Taking(t));
        }
        if t.left > 0 {
            for (k, n) in t.there.clone() {
                t.pick(&k, n);
            }
        }
        let mut removed = 0;
        for (k, n) in &t.picked {
            // Both or nothing (rule 122.5).
            if t.to
                .is_some_and(|to| self.counters_to_add(to, k, *n, t.player, false) == 0)
            {
                continue;
            }
            self.remove_counters(t.from, k, *n);
            removed += n;
            if let Some(to) = t.to {
                self.add_counters(to, k, *n, t.player);
            }
        }
        if let Some(Task::Effects { ctx, .. }) =
            self.agenda.iter_mut().rev().find(|t| matches!(t, Task::Effects { .. }))
        {
            ctx.removed += removed;
        }
    }

    fn set_removed(&mut self, n: u32) {
        if let Some(Task::Effects { ctx, .. }) = self.agenda.last_mut() {
            ctx.removed = n;
        }
    }

    /// The kinds of counters that can still pay the cost `costs[i]`, which
    /// takes one of any kind, when the ones before it are paid.
    pub(crate) fn kinds_to_pay_with(
        &self,
        ctx: &EffectCtx,
        costs: &[Cost],
        chosen: &[Vec<ObjectId>],
        i: usize,
    ) -> Vec<String> {
        let Cost::RemoveCounters { from, .. } = &costs[i] else {
            return vec![];
        };
        let look = self.look();
        let from: Vec<ObjectId> = match from {
            None => vec![ctx.source],
            Some(f) => {
                let mine = self.controlled_by(ctx.controller);
                mine.filter(|id| look.matches(*id, f, ctx.pov())).collect()
            }
        };
        let mut there: BTreeMap<String, u32> = BTreeMap::new();
        for id in from {
            let Some(o) = self.objects.get(&id) else { continue };
            for kind in o.counters.keys() {
                let used = costs[..i].iter().zip(chosen).map(|(c, chosen)| match c {
                    Cost::RemoveCounters {
                        kind: Some(k),
                        count,
                        from,
                    } if k == kind => match from {
                        Some(_) => chosen.iter().filter(|c| **c == id).count() as i32,
                        None if id == ctx.source => look.value(count, ctx),
                        None => 0,
                    },
                    _ => 0,
                });
                let left = counters_on(o, kind) as i32 - used.sum::<i32>();
                *there.entry(kind.clone()).or_insert(0) += left.max(0) as u32;
            }
        }
        there.into_iter().filter(|(_, n)| *n > 0).map(|(k, _)| k).collect()
    }
}
