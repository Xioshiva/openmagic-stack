//! Flipping coins and rolling dice (rules 705, 706).

use crate::builtin;
use crate::card::*;
use crate::chars::Pov;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};

/// Dice that were rolled; the player still picks one of them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Rolled {
    pub player: PlayerId,
    dice: Vec<u32>,
    results: Vec<RollResult>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    visit: bool,
    ctx: EffectCtx,
}

impl Game {
    /// How many abilities let this player ignore the worst of one more try.
    fn luck(&self, p: PlayerId, with: Luck) -> u32 {
        let all = self.acting_for(p).flat_map(|(_, c)| &c.abilities);
        all.filter(|a| ***a == Ability::RollExtra(with)).count() as u32
    }

    /// Calling heads or tails does not change the chances, so nobody is asked.
    pub(crate) fn flip_coins(
        &mut self,
        who: &Sel,
        count: u32,
        until_lose: bool,
        win: Vec<Effect>,
        lose: Vec<Effect>,
        ctx: EffectCtx,
    ) {
        self.begin_batch();
        let mut after = vec![];
        let mut all_wins = 0;
        for player in self.look().players(who, &ctx) {
            let tries = 1u32 << self.luck(player, Luck::Coins).min(5);
            let mut wins = 0;
            let mut left = count;
            while left > 0 {
                // One of several coins counts, and a win suits everybody.
                let won = (0..tries).fold(false, |won, _| won | (self.rng.below(2) == 0));
                wins += won as u32;
                self.emit(Event::CoinFlipped { player, won });
                after.push((player, won));
                left = match until_lose {
                    true => won as u32,
                    false => left - 1,
                };
            }
            all_wins += wins;
        }
        self.note_rolls(vec![all_wins]);
        for (player, won) in after.into_iter().rev() {
            let ctx = EffectCtx {
                rolled: vec![won as u32],
                ..ctx.about(who, player)
            };
            self.run_apart(ctx, player, if won { win.clone() } else { lose.clone() });
        }
    }

    pub(crate) fn roll_dice(&mut self, who: &Sel, dice: Dice, ctx: EffectCtx) {
        let look = self.look();
        let number = |v: &Value| look.value(v, &ctx);
        let (sides, count, plus) = (
            number(&dice.sides).max(1) as u32,
            number(&dice.count).max(0) as u32,
            number(&dice.plus),
        );
        self.begin_batch();
        let mut all = vec![];
        for player in self.look().players(who, &ctx) {
            if count == 0 {
                continue;
            }
            let more = self.luck(player, Luck::Dice);
            let mut rolls: Vec<u32> = (0..count + more)
                .map(|_| self.rng.below(sides as usize) as u32 + 1)
                .collect();
            if more > 0 {
                rolls.sort_by(|a, b| b.cmp(a));
                rolls.truncate(count as usize);
            }
            for r in &mut rolls {
                let natural = *r;
                *r = (natural as i32 + plus).max(0) as u32;
                self.emit(Event::DiceRolled {
                    player,
                    sides,
                    natural,
                    result: *r,
                    visit: dice.visit,
                });
            }
            all.push((player, rolls));
        }
        self.note_rolls(all.iter().flat_map(|(_, r)| r).copied().collect());
        for (player, dice_) in all.into_iter().rev() {
            let rolled = Rolled {
                player,
                dice: dice_,
                results: dice.results.clone(),
                visit: dice.visit,
                ctx: ctx.about(who, player),
            };
            if dice.choose && rolled.dice.len() > 1 {
                self.agenda.push(Task::Rolled(rolled));
            } else {
                self.use_rolls(rolled);
            }
        }
    }

    /// The player keeps one of the results.
    pub(crate) fn choose_roll(&mut self, mut r: Rolled, answer: Option<Choice>) {
        r.dice.sort_unstable();
        r.dice.dedup();
        if let Some(Choice::Number(n)) = answer {
            r.dice = vec![n];
        }
        if r.dice.len() == 1 {
            self.note_rolls(r.dice.clone());
            return self.use_rolls(r);
        }
        let kind = DecisionKind::Choose {
            source: r.ctx.source,
            topic: Topic::Number,
        };
        let options = r.dice.iter().copied().map(Choice::Number).collect();
        self.ask(r.player, kind, options, Task::Rolled(r));
    }

    /// Does what the table says for each result (rule 706.3).
    fn use_rolls(&mut self, r: Rolled) {
        for n in r.dice.iter().rev() {
            let hit = |row: &&RollResult| row.from <= *n && row.to.is_none_or(|to| *n <= to);
            let rows = r.results.iter().filter(hit).flat_map(|row| row.effects.clone());
            let ctx = EffectCtx {
                rolled: vec![*n],
                ..r.ctx.clone()
            };
            self.run_apart(ctx, r.player, rows.collect());
        }
        for n in r.dice.iter().filter(|_| r.visit) {
            self.visit(r.player, *n);
        }
    }

    fn note_rolls(&mut self, rolled: Vec<u32>) {
        if let Some(Task::Effects { ctx, .. }) = self.agenda.last_mut() {
            ctx.rolled = rolled;
        }
    }

    /// Runs effects next. In them, "that player" is this one, unless it is
    /// about "you".
    fn run_apart(&mut self, mut ctx: EffectCtx, player: PlayerId, effects: Vec<Effect>) {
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
        let count = self.changed_amount(count, good, |a, pov: Pov| match a {
            Ability::ChangePlayerCounters {
                who,
                kind: only,
                change,
            } if only.as_ref().is_none_or(|k| k == kind)
                && change.by.is_none_or(|w| w.is(by, pov.you))
                && who.is(player, pov.you) =>
            {
                Some(change.clone())
            }
            _ => None,
        });
        if count == 0 {
            return;
        }
        *self.players[player.0 as usize].counters.entry(kind.into()).or_insert(0) += count;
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
        self.events.push(Event::PlayerLostCounters {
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
