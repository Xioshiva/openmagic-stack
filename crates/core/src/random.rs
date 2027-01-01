//! What coins and dice have in common, counters on players, and proliferate.

use crate::builtin;
use crate::card::*;
use crate::chars::{FloatingEffect, Pov};
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};

impl Game {
    /// How many abilities let this player ignore the worst of one more try.
    pub(crate) fn luck(&self, p: PlayerId, with: Luck) -> u32 {
        let all = self.acting_for(p).flat_map(|(_, c)| &c.abilities);
        all.filter(|a| ***a == Ability::RollExtra(with)).count() as u32
    }

    pub(crate) fn note_rolls(&mut self, rolled: Vec<u32>) {
        let Some(Task::Effects { ctx, .. }) = self.agenda.last_mut() else {
            return;
        };
        ctx.rolled = rolled.clone();
        if ctx.for_cost {
            // "{6}, Roll a d8: ..., where X is the result."
            let paid = self.stack.last_mut().filter(|i| i.source == ctx.source);
            paid.into_iter().for_each(|i| i.ctx.rolled = rolled.clone());
        }
    }

    /// Runs effects next. In them, "that player" is this one, unless it is
    /// about "you".
    pub(crate) fn run_apart(&mut self, mut ctx: EffectCtx, player: PlayerId, effects: Vec<Effect>) {
        if effects.is_empty() {
            return;
        }
        if player != ctx.controller {
            ctx.that_player = Some(player);
        }
        self.agenda.push(Task::Effects {
            ctx,
            queue: effects.into(),
        });
    }
}

// ---- Counters on players ----

impl Player {
    pub fn counter(&self, kind: &str) -> u32 {
        self.counters.get(kind).copied().unwrap_or(0)
    }
    pub fn poison(&self) -> u32 {
        self.counter(counters::POISON)
    }
}

impl Game {
    /// `by` is who puts them there.
    pub(crate) fn give_counters(&mut self, player: PlayerId, kind: &str, count: u32, by: PlayerId) {
        if self.player(player).lost || self.has_rule(player, &PlayerRule::CantGetCounters) {
            return;
        }
        let good = kind != counters::POISON && kind != counters::RAD;
        let stop = PlayerRule::CantGetMore(kind.into());
        if self.has_rule(player, &stop) {
            return;
        }
        let once = std::cell::Cell::new(false);
        let count = self.changed_amount(count, good, |a, pov: Pov| match a {
            Ability::ChangePlayerCounters {
                who,
                kind: only,
                change,
            } if only.as_ref().is_none_or(|k| k == kind)
                && change.by.is_none_or(|w| w.is(by, pov.you))
                && who.is(player, pov.you) =>
            {
                once.set(once.get() || change.no_more_this_turn);
                Some(change.clone())
            }
            _ => None,
        });
        if count == 0 {
            return;
        }
        if once.get() {
            let timestamp = self.tick();
            self.floating.push(FloatingEffect {
                timestamp,
                source: ObjectId(0),
                controller: player,
                objects: vec![],
                matching: None,
                gives: vec![],
                players: vec![player],
                rules: vec![stop],
                ctx: None,
                until: Duration::EndOfTurn,
                since: self.turn,
            });
        }
        let there = self.players[player.0 as usize].counters.entry(kind.into()).or_insert(0);
        *there = there.saturating_add(count).min(MOST as u32);
        self.dirty = true;
        if kind == counters::RAD {
            self.add_rule_card(player, builtin::RADIATION);
        }
        self.emit(Event::PlayerGotCounters {
            player,
            kind: kind.into(),
            count,
            by,
        });
    }

    pub(crate) fn take_counters(&mut self, player: PlayerId, kind: &str, count: u32) {
        let all = &mut self.players[player.0 as usize].counters;
        let have = all.get(kind).copied().unwrap_or(0);
        let count = count.min(have);
        if count == 0 {
            return;
        }
        match have - count {
            0 => drop(all.remove(kind)),
            left => drop(all.insert(kind.into(), left)),
        }
        self.dirty = true;
        self.emit(Event::PlayerLostCounters {
            player,
            kind: kind.into(),
            count,
        });
    }
}

// ---- Proliferate ----

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Proliferating {
    pub player: PlayerId,
    from: Vec<Target>,
    picked: Vec<Target>,
    /// How many more times, and who got counters so far.
    #[serde(default)]
    again: u32,
    #[serde(default)]
    before: Vec<Target>,
}

impl Game {
    /// Rule 701.34.
    pub(crate) fn begin_to_proliferate(&mut self, player: PlayerId) {
        let twice = self.look().rules_of(player);
        let twice = twice.filter(|r| r.rule == PlayerRule::ProliferatesTwice).count() as u32;
        self.proliferate_again(player, 2u32.saturating_pow(twice) - 1, vec![]);
    }

    fn proliferate_again(&mut self, player: PlayerId, again: u32, before: Vec<Target>) {
        let players = self
            .apnap()
            .into_iter()
            .filter(|p| !self.player(*p).counters.is_empty());
        let there = self
            .battlefield
            .iter()
            .filter(|id| !self.objects[id].counters.is_empty());
        let from = players
            .map(Target::Player)
            .chain(there.copied().map(Target::Object))
            .collect();
        self.proliferate(
            Proliferating {
                player,
                from,
                picked: vec![],
                again,
                before,
            },
            None,
        );
    }

    pub(crate) fn proliferate(&mut self, mut p: Proliferating, answer: Option<Choice>) {
        let done = answer == Some(Choice::Done);
        if let Some(Choice::Target(t)) = answer {
            p.from.retain(|x| *x != t);
            p.picked.push(t);
        }
        if !done && !p.from.is_empty() {
            let mut options: Vec<Choice> = p.from.iter().copied().map(Choice::Target).collect();
            options.push(Choice::Done);
            return self.ask(p.player, DecisionKind::Proliferate, options, Task::Proliferate(p));
        }
        self.begin_batch();
        for t in &p.picked {
            match t {
                Target::Player(q) => {
                    let kinds: Vec<String> = self.player(*q).counters.keys().cloned().collect();
                    kinds.iter().for_each(|k| self.give_counters(*q, k, 1, p.player));
                }
                Target::Object(id) => {
                    let Some(o) = self.objects.get(id) else { continue };
                    let kinds: Vec<String> = o.counters.keys().cloned().collect();
                    kinds.iter().for_each(|k| self.add_counters(*id, k, 1, p.player));
                }
            }
        }
        self.emit(Event::Proliferated { player: p.player });
        let mut all = p.before;
        let new = p.picked.into_iter().filter(|t| !all.contains(t)).collect::<Vec<_>>();
        all.extend(new);
        match p.again {
            0 => self.set_last(all),
            n => self.proliferate_again(p.player, n - 1, all),
        }
    }
}
