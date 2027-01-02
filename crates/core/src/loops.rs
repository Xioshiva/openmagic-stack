//! Endless loops in which nobody does anything but pass (rule 104.4b).
//!
//! Three Oblivion Rings on an otherwise empty table exile each other for ever.
//! Everybody gets priority in between, so this can't be told from the engine
//! going on by itself. What tells it is that the same game comes up again and
//! again while nobody chooses anything.
//!
//! Loops that leave something behind each time, such as one more token, count
//! too, as long as nothing wears away that could end them. They get longer,
//! because a card may wait for a number.

use crate::db::Fnv;
use crate::decision::*;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt::Write;

/// How often something resolves in a row before anything is compared.
const PATIENCE: u32 = 50;
/// How often the same game has to come up again. Players who can end the loop
/// have that many chances to do so, but nobody has to (rule 733).
const ROUNDS: u32 = 20;
/// The same for a game with more and more permanents, and with more and more
/// of anything else.
const ROUNDS_WITH_MORE_PERMANENTS: u32 = 300;
const ROUNDS_WITH_MORE: u32 = 2000;

/// What a game in a loop is compared with.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Watch {
    /// How often something resolved since somebody chose anything.
    resolved: u32,
    /// When that was so the last time.
    last: u32,
    mark: Mark,
    /// How often the game was the same again, and how often there was more.
    same: u32,
    more: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Mark {
    /// How many spells and abilities are on the stack.
    height: usize,
    /// What the game is like, without the numbers.
    kind: u64,
    /// What ends the game or the loop when it runs out.
    left: Vec<i64>,
    permanents: usize,
    /// Everything.
    sign: u64,
}

impl Game {
    /// Whether the player who decides can't or doesn't want to do anything.
    pub(crate) fn is_idle(d: &Decision, choice: &Choice) -> bool {
        *choice == Choice::Pass || d.options.len() == 1
    }

    /// Players get priority again. Whether this has gone on for ever.
    pub(crate) fn goes_on_for_ever(&mut self) -> bool {
        if self.passes > 0 || self.stack.is_empty() {
            return false;
        }
        self.watch.resolved += 1;
        let n = self.watch.resolved;
        if n < PATIENCE {
            return false;
        }
        // Looking back at ever later times finds loops of any length.
        let new = (n == PATIENCE || n.is_power_of_two()) && self.watch.last < n / 2;
        if !new && self.watch.mark.height != self.stack.len() {
            return false;
        }
        let now = self.mark();
        let w = &mut self.watch;
        let wears = || now.left.iter().zip(&w.mark.left).any(|(now, then)| now < then);
        if now.kind == w.mark.kind && now.permanents >= w.mark.permanents && !wears() {
            w.last = n;
            w.more += 1;
            w.same += (now.sign == w.mark.sign) as u32;
        } else if new {
            (w.mark, w.same, w.more) = (now, 0, 0);
            return false;
        }
        let most = match now.permanents > w.mark.permanents {
            true => ROUNDS_WITH_MORE_PERMANENTS,
            false => ROUNDS_WITH_MORE,
        };
        w.same >= ROUNDS || w.more >= most
    }

    /// How the game stands. Objects that moved are new ones, so this says what
    /// they are and not which.
    fn mark(&self) -> Mark {
        let look = self.look();
        let what = |id: &ObjectId| self.objects.get(id).map(|o| (o.card, o.token));
        let cards = |ids: &[ObjectId]| ids.iter().map(what).collect::<Vec<_>>();
        let [mut kind, mut sign] = [Fnv::default(), Fnv::default()];
        let _ = write!(kind, "{:?} {:?} {}", self.rng, self.priority, self.combat.is_some());
        for i in &self.stack {
            let aims = i.targets().map(|t| (t.object().map(|o| what(&o)), t.player()));
            let aims: Vec<_> = aims.collect();
            let _ = write!(kind, "{:?} {:?} {:?} {aims:?}", i.controller, i.kind, what(&i.source));
            let _ = write!(kind, "{}", i.parts.len());
            let _ = write!(sign, "{:?}", i.ctx.x);
        }
        // What an effect made of permanents shows on them. There can be more and
        // more effects for those that are gone.
        let lasting = [
            self.shields.len(),
            self.delayed.len(),
            self.extra_turns.len(),
            self.extra_phases.len(),
            self.phased.len(),
        ];
        let _ = write!(sign, "{lasting:?}");
        let mut left = vec![];
        for p in &self.players {
            let zones = [&p.library, &p.hand, &p.graveyard, &p.command, &p.outside].map(|z| cards(z));
            let _ = write!(kind, "{} {:?}", p.lost, cards(&p.hand));
            let _ = write!(sign, "{} {:?} {:?} {zones:?}", p.life, p.counters, p.mana);
            // Whoever has less than that and is still here can't lose for it.
            left.extend([p.life.max(0) as i64, p.library.len() as i64]);
        }
        // The order of permanents and exiled cards can't matter.
        let (mut kinds, mut all, mut strength) = (BTreeSet::new(), 0u64, 0);
        for id in self.battlefield.iter().chain(&self.exile) {
            let Some(o) = self.objects.get(id) else { continue };
            let mut h = Fnv::default();
            let on = o.attached_to.map(|id| what(&id));
            let _ = write!(h, "{:?} {:?} {:?} {} {}", o.zone, o.card, o.owner, o.token, o.tapped);
            let _ = write!(h, "{} {:?} {on:?} {:?}", o.damage, o.counters, o.face_down);
            if let Some(c) = look.chars(*id) {
                let _ = write!(h, "{} {:?} {:?} {:?}", c.name, c.controller, c.power, c.toughness);
                let _ = write!(h, "{:?} {:?} {:?}", c.types, c.colors, c.keywords);
                let _ = write!(h, "{}", c.abilities.len());
                if o.zone == Zone::Battlefield {
                    kinds.insert((c.controller, o.card, o.token));
                }
                if o.zone == Zone::Battlefield && !o.token {
                    strength += c.toughness.unwrap_or(0) as i64 - o.damage as i64;
                    strength += o.counters.values().map(|n| *n as i64).sum::<i64>();
                }
            }
            all = all.wrapping_add(h.0);
        }
        left.push(strength);
        let _ = write!(kind, "{kinds:?}");
        let _ = write!(sign, "{all} {}", kind.0);
        Mark {
            height: self.stack.len(),
            kind: kind.0,
            left,
            permanents: self.battlefield.len(),
            sign: sign.0,
        }
    }
}
