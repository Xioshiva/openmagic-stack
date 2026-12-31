//! Flipping coins (rule 705). Which of several coins counts is asked for before
//! anything sees the results.

use crate::card::*;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// One coin: who flips it, and what it is for.
type Coin = (PlayerId, Option<ObjectId>);

/// Coins that are being flipped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Flipping {
    who: Sel,
    coins: Coins,
    ctx: EffectCtx,
    waiting: VecDeque<Coin>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    done: Vec<(Coin, bool)>,
    /// All of their coins come up heads and win.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    sure: Vec<PlayerId>,
}

impl Flipping {
    /// Nothing is left of what this player flips.
    pub fn leaves(&mut self, p: PlayerId) -> bool {
        self.waiting.retain(|c| c.0 != p);
        self.done.retain(|(c, _)| c.0 != p);
        self.ctx.controller != p
    }
}

impl Game {
    pub(crate) fn flip_coins(&mut self, who: Sel, coins: Coins, ctx: EffectCtx) {
        let look = self.look();
        let count = look.value(&coins.count, &ctx).max(0) as usize;
        let of = |s: &Sel| look.objects(s, &ctx).into_iter().map(Some).collect();
        let each: Vec<Option<ObjectId>> = coins.each.as_ref().map_or(vec![None; count], of);
        let players = look.players(&who, &ctx);
        let waiting: VecDeque<Coin> = (players.iter()).flat_map(|p| each.iter().map(|x| (*p, *x))).collect();
        let sure = |p: &PlayerId| {
            let first = !self.player(*p).flipped;
            first && self.any_rule(*p, |r| r.rule == PlayerRule::WinsFirstFlips)
        };
        let sure = players.iter().copied().filter(sure).collect();
        for (p, _) in &waiting {
            self.players[p.0 as usize].flipped = true;
        }
        let flipping = Flipping {
            who,
            coins,
            ctx,
            waiting,
            done: vec![],
            sure,
        };
        self.go_on_flipping(flipping, None);
    }

    /// Calling heads or tails does not change the chances, so nobody is asked
    /// for that.
    pub(crate) fn go_on_flipping(&mut self, mut f: Flipping, answer: Option<Choice>) {
        let words = if f.coins.uncalled {
            ["heads", "tails"]
        } else {
            ["win", "lose"]
        };
        let mut answer = answer.map(|a| a == Choice::Word(words[0].into()));
        while let Some(coin) = f.waiting.front().copied() {
            let good = match answer.take() {
                Some(good) => good,
                None => {
                    // All but one of them are ignored.
                    let all = 1u32 << self.luck(coin.0, Luck::Coins).min(5);
                    let sure = f.sure.contains(&coin.0);
                    let good = (0..all).filter(|_| self.rng.below(2) == 0 || sure).count() as u32;
                    if good > 0 && good < all {
                        let kind = DecisionKind::Choose {
                            source: f.ctx.source,
                            topic: Topic::Word,
                        };
                        let options = words.map(|w| Choice::Word(w.into())).to_vec();
                        return self.ask(coin.0, kind, options, Task::Flipping(Box::new(f)));
                    }
                    good > 0
                }
            };
            f.done.push((coin, good));
            // "Flip a coin until you lose a flip": only the first one is sure.
            if f.coins.until_lose {
                f.sure.retain(|p| *p != coin.0);
            }
            if !(f.coins.until_lose && good) {
                f.waiting.pop_front();
            }
        }
        self.coins_are_flipped(f);
    }

    fn coins_are_flipped(&mut self, f: Flipping) {
        self.begin_batch();
        for ((player, _), won) in &f.done {
            self.emit(Event::CoinFlipped {
                player: *player,
                won: *won,
                // Rule 705.3: whoever is sure of these flips wins them anyway.
                uncalled: f.coins.uncalled && !f.sure.contains(player),
            });
        }
        let wins = f.done.iter().filter(|(_, won)| *won).count();
        self.note_rolls(vec![wins as u32]);
        let several = f.done.iter().any(|(c, _)| c.0 != f.done[0].0 .0);
        if several || f.coins.each.is_some() {
            // "Each player whose coin comes up tails ..."
            let of = |good: bool| -> Vec<Target> {
                let these = f.done.iter().filter(|(_, won)| *won == good);
                these
                    .map(|((p, x), _)| x.map_or(Target::Player(*p), Target::Object))
                    .collect()
            };
            let (heads, tails) = (of(true), of(false));
            if let Some(Task::Effects { ctx, .. }) = self.agenda.last_mut() {
                (ctx.picked, ctx.rest) = (heads, tails);
            }
        }
        for ((player, _), won) in f.done.into_iter().rev() {
            let ctx = EffectCtx {
                rolled: vec![won as u32],
                ..f.ctx.about(&f.who, player)
            };
            let then = if won { &f.coins.win } else { &f.coins.lose };
            self.run_apart(ctx, player, then.clone());
        }
    }
}
