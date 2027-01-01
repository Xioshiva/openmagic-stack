//! Rolling dice (rule 706). What changes a roll is asked for before anything
//! sees the results, so only the final ones make abilities trigger.

use crate::card::*;
use crate::cast::Casting;
use crate::chars::FloatingEffect;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::pay::Paying;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What happens to one of the dice in [`Choice::Roll`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RollTo {
    Again,
    Number(u32),
    /// It is exchanged for a base power or toughness of this much.
    Power(u32),
    Toughness(u32),
    /// It is as if it was never rolled (rule 706.6).
    Ignored,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Die {
    /// The number on it.
    natural: u32,
    result: u32,
    /// The abilities that have changed the result already.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    changed: Vec<(ObjectId, usize)>,
}

/// What one player rolls at once.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Roll {
    player: PlayerId,
    dice: Vec<Die>,
    /// Each of these players still picks a die to ignore.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    ignoring: Vec<PlayerId>,
    /// The ability that may change the dice now, by its place on an object, and
    /// those that are through with them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    with: Option<(ObjectId, usize)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    over: Vec<(ObjectId, usize)>,
    /// What the player wants to change.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    picks: Vec<(usize, RollTo)>,
    /// Whether that was paid, once it's known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    paid: Option<bool>,
}

impl Roll {
    fn results(&self) -> Vec<u32> {
        self.dice.iter().map(|d| d.result).collect()
    }
    /// The highest dice stay.
    fn keep(&mut self, count: usize) {
        self.dice.sort_by_key(|d| std::cmp::Reverse(d.result));
        self.dice.truncate(count);
    }
}

/// Dice that are being rolled.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Rolling {
    who: Sel,
    dice: Dice,
    ctx: EffectCtx,
    sides: u32,
    count: u32,
    plus: i32,
    /// Who still has to roll.
    waiting: Vec<PlayerId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    now: Option<Roll>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    done: Vec<Roll>,
}

impl Rolling {
    /// Nothing is left of what this player rolls.
    pub fn leaves(&mut self, p: PlayerId) -> bool {
        self.waiting.retain(|q| *q != p);
        self.now.take_if(|r| r.player == p);
        self.done.retain(|r| r.player != p);
        self.now.iter_mut().for_each(|r| r.ignoring.retain(|q| *q != p));
        self.ctx.controller != p
    }
}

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

/// How often each of these results came up.
pub(crate) fn tally_up(rolls: &[u32]) -> BTreeMap<u32, i32> {
    let mut all = BTreeMap::new();
    rolls.iter().for_each(|n| *all.entry(*n).or_insert(0) += 1);
    all
}

impl Game {
    pub(crate) fn roll_dice(&mut self, who: Sel, dice: Dice, ctx: EffectCtx) {
        let look = self.look();
        let number = |v: &Value| look.value(v, &ctx);
        let (sides, count, plus) = (
            number(&dice.sides).max(1) as u32,
            number(&dice.count).max(0) as u32,
            number(&dice.plus),
        );
        let waiting = if count == 0 { vec![] } else { look.players(&who, &ctx) };
        self.go_on_rolling(
            Rolling {
                who,
                dice,
                ctx,
                sides,
                count,
                plus,
                waiting,
                now: None,
                done: vec![],
            },
            None,
        );
    }

    fn die(&mut self, r: &Rolling) -> Die {
        let natural = self.rng.below(r.sides as usize) as u32 + 1;
        Die {
            natural,
            result: (natural as i32 + r.plus).max(0) as u32,
            changed: vec![],
        }
    }

    fn throw(&mut self, r: &Rolling, player: PlayerId) -> Roll {
        let ignoring = std::mem::take(&mut self.players[player.0 as usize].extra_dice);
        let count = r.count as usize + ignoring.len();
        let more = self.luck(player, Luck::Dice) as usize;
        let dice = (0..count + more).map(|_| self.die(r)).collect();
        let mut roll = Roll {
            player,
            dice,
            ignoring,
            with: None,
            over: vec![],
            picks: vec![],
            paid: None,
        };
        if more > 0 {
            roll.keep(count);
        }
        roll
    }

    /// Goes on until a player has to say something about the dice.
    pub(crate) fn go_on_rolling(&mut self, mut r: Rolling, mut answer: Option<Choice>) {
        loop {
            let Some(mut roll) = r.now.take() else {
                if r.waiting.is_empty() {
                    return self.dice_are_rolled(r);
                }
                let player = r.waiting.remove(0);
                r.now = Some(self.throw(&r, player));
                continue;
            };
            let answer = answer.take();
            if let Some(p) = roll.ignoring.first().copied() {
                let mut results = roll.results();
                results.sort_unstable();
                results.dedup();
                // The first option is what suits this player.
                if p != roll.player {
                    results.reverse();
                }
                let ignored = match answer {
                    Some(Choice::Roll { die, .. }) => Some(die),
                    _ => results.first().copied().filter(|_| results.len() == 1),
                };
                let Some(n) = ignored else {
                    let options = results.into_iter().map(|die| Choice::Roll {
                        die,
                        to: RollTo::Ignored,
                    });
                    return self.ask_about_roll(p, r, roll, options.collect());
                };
                roll.ignoring.remove(0);
                let at = roll.dice.iter().position(|d| d.result == n);
                at.map(|at| roll.dice.remove(at));
                r.now = Some(roll);
                continue;
            }
            if let Some(keep) = r.dice.keep {
                roll.keep(keep as usize);
            }
            let Some(by) = roll.with else {
                match self.what_changes(&r, &roll) {
                    Some(by) => {
                        roll.with = Some(by);
                        r.now = Some(roll);
                    }
                    None => r.done.push(roll),
                }
                continue;
            };
            let change = self.roll_change(by).cloned();
            let Some(change) = change else {
                self.through_with(&mut r, roll, by);
                continue;
            };
            let mut stop = false;
            match answer {
                Some(Choice::Roll { die, to }) => {
                    let free = |(i, d): (usize, &Die)| {
                        let fits = d.result == die && !d.changed.contains(&by);
                        (fits && roll.picks.iter().all(|p| p.0 != i)).then_some(i)
                    };
                    let at = roll.dice.iter().enumerate().find_map(free);
                    roll.picks.extend(at.map(|at| (at, to)));
                }
                Some(_) => stop = true,
                None => {}
            }
            if let Some(paid) = roll.paid.take() {
                let picks = std::mem::take(&mut roll.picks);
                if !paid {
                    self.through_with(&mut r, roll, by);
                    continue;
                }
                for (at, to) in picks {
                    self.change_die(&r, &mut roll.dice[at], to, by);
                }
                // Another one of these dice.
                match change.how == RollChange::ByOne && !change.once_each_turn {
                    true => r.now = Some(roll),
                    false => self.through_with(&mut r, roll, by),
                }
                continue;
            }
            // Only rerolling is for several dice at once.
            let more = roll.picks.is_empty() || change.how == RollChange::Reroll;
            let options = match more && !stop {
                true => self.roll_options(&roll, by, &change),
                false => vec![],
            };
            if !options.is_empty() {
                let options = std::iter::once(Choice::Done).chain(options).collect();
                return self.ask_about_roll(roll.player, r, roll, options);
            }
            if roll.picks.is_empty() {
                self.through_with(&mut r, roll, by);
                continue;
            }
            let used = self.actor(by.0).limited(by.1);
            if let Some(o) = self.objects.get_mut(&by.0) {
                o.note_use(used);
            }
            if change.cost.0.is_empty() {
                roll.paid = Some(true);
                r.now = Some(roll);
                continue;
            }
            let ctx = EffectCtx::new(by.0, roll.player);
            r.now = Some(roll);
            self.agenda.push(Task::Rolling(Box::new(r)));
            let paying = Paying {
                ctx: ctx.clone(),
                then: vec![],
                otherwise: vec![],
                save: None,
                dice: true,
                together: false,
            };
            let pay = Casting::payment(ctx, &change.cost, paying).agreed();
            self.agenda.push(Task::Cast(Box::new(pay)));
            return;
        }
    }

    /// The cost of changing the dice on top of the agenda was paid, or not.
    pub(crate) fn dice_paid(&mut self, paid: bool) {
        if let Some(Task::Rolling(r)) = self.agenda.last_mut() {
            r.now.iter_mut().for_each(|roll| roll.paid = Some(paid));
        }
    }

    fn through_with(&self, r: &mut Rolling, mut roll: Roll, by: (ObjectId, usize)) {
        roll.with = None;
        roll.over.push(by);
        r.now = Some(roll);
    }

    fn ask_about_roll(&mut self, p: PlayerId, mut r: Rolling, roll: Roll, options: Vec<Choice>) {
        let kind = DecisionKind::ChangeRoll {
            source: roll.with.map_or(r.ctx.source, |w| w.0),
            player: roll.player,
            rolls: roll.results(),
        };
        r.now = Some(roll);
        self.ask(p, kind, options, Task::Rolling(Box::new(r)));
    }

    fn roll_change(&self, by: (ObjectId, usize)) -> Option<&ChangeRolls> {
        let c = self.cache.get(&by.0).or_else(|| self.beyond.get(&by.0))?;
        match &**c.abilities.get(by.1)? {
            Ability::ChangeRolls(x) => Some(x),
            _ => None,
        }
    }

    /// The next ability that can change this roll. Rolling again comes first
    /// (rule 706.2b).
    fn what_changes(&self, r: &Rolling, roll: &Roll) -> Option<(ObjectId, usize)> {
        let mut all = vec![];
        for (id, c) in self.acting_for(roll.player) {
            for (i, a) in c.abilities.iter().enumerate() {
                let Ability::ChangeRolls(x) = &**a else { continue };
                let used = || self.objects.get(&id).is_some_and(|o| o.used_up(c, i));
                // Only rolling it again does not need a number (rule 706.7).
                let kind = !r.dice.planar || x.how == RollChange::Reroll;
                let fits = kind && x.sides.is_none_or(|n| n == r.sides) && !roll.over.contains(&(id, i));
                if fits && !used() && self.can_pay_for_roll(roll.player, id, x) {
                    all.push((x.how != RollChange::Reroll, id, i));
                }
            }
        }
        all.into_iter().min().map(|(_, id, i)| (id, i))
    }

    fn roll_options(&self, roll: &Roll, by: (ObjectId, usize), change: &ChangeRolls) -> Vec<Choice> {
        if !self.can_pay_for_roll(roll.player, by.0, change) {
            return vec![];
        }
        let free = |(i, d): &(usize, &Die)| !d.changed.contains(&by) && roll.picks.iter().all(|p| p.0 != *i);
        let left = roll.dice.iter().enumerate().filter(free);
        let mut left: Vec<u32> = left.map(|(_, d)| d.result).collect();
        left.sort_unstable();
        left.dedup();
        let now = self.actor(by.0);
        let to = |die: u32| match change.how {
            RollChange::Reroll => vec![RollTo::Again],
            RollChange::ByOne => {
                let less = die.checked_sub(1).map(RollTo::Number);
                [Some(RollTo::Number(die + 1)), less].into_iter().flatten().collect()
            }
            RollChange::Exchange => {
                let size = |n: Option<i32>| n.unwrap_or(0).max(0) as u32;
                vec![
                    RollTo::Power(size(now.base_power)),
                    RollTo::Toughness(size(now.base_toughness)),
                ]
            }
        };
        let each = |die: u32| to(die).into_iter().map(move |to| Choice::Roll { die, to });
        left.into_iter().flat_map(each).collect()
    }

    fn change_die(&mut self, r: &Rolling, d: &mut Die, to: RollTo, by: (ObjectId, usize)) {
        let old = Some(Value::N(d.result as i32));
        let set = match to {
            RollTo::Again => {
                let changed = std::mem::take(&mut d.changed);
                *d = Die { changed, ..self.die(r) };
                None
            }
            RollTo::Number(n) => {
                d.result = n;
                None
            }
            RollTo::Power(n) => {
                d.result = n;
                Some(Modification::SetPt(old, None))
            }
            RollTo::Toughness(n) => {
                d.result = n;
                Some(Modification::SetPt(None, old))
            }
            RollTo::Ignored => None,
        };
        d.changed.push(by);
        if let Some(set) = set {
            let timestamp = self.tick();
            self.floating.push(FloatingEffect {
                timestamp,
                source: by.0,
                controller: self.actor(by.0).controller,
                objects: vec![by.0],
                matching: None,
                gives: vec![set],
                players: vec![],
                rules: vec![],
                ctx: None,
                until: Duration::Forever,
                since: self.turn,
            });
            self.dirty = true;
        }
    }

    /// The dice stay as they are now.
    fn dice_are_rolled(&mut self, r: Rolling) {
        self.begin_batch();
        for roll in &r.done {
            for d in &roll.dice {
                self.emit(Event::DiceRolled {
                    player: roll.player,
                    sides: r.sides,
                    natural: if r.dice.planar { 0 } else { d.natural },
                    result: if r.dice.planar { 0 } else { d.result },
                    visit: r.dice.visit,
                    planar: r.dice.planar,
                });
            }
        }
        if r.dice.planar {
            return;
        }
        self.note_rolls(r.done.iter().flat_map(|x| x.results()).collect());
        if r.done.len() > 1 {
            // "If one or more opponents had the highest result, ..."
            let best = |x: &Roll| x.results().into_iter().max();
            let most = r.done.iter().map(best).max().flatten();
            let these = r.done.iter().filter(|x| best(x) == most);
            self.set_last(these.map(|x| Target::Player(x.player)).collect());
        }
        if r.dice.store {
            let stored = r.done.iter().flat_map(|x| x.results());
            let stored: Vec<(u32, u32)> = stored.map(|n| (r.sides, n)).collect();
            if let Some(o) = self.objects.get_mut(&r.ctx.source) {
                o.stored.extend(stored);
                self.dirty = true;
            }
        }
        for roll in r.done.into_iter().rev() {
            let rolled = Rolled {
                player: roll.player,
                dice: roll.results(),
                results: r.dice.results.clone(),
                visit: r.dice.visit,
                ctx: r.ctx.about(&r.who, roll.player),
            };
            if r.dice.choose && rolled.dice.len() > 1 {
                self.agenda.push(Task::Rolled(rolled));
            } else {
                self.use_rolls(rolled);
            }
        }
    }

    /// The player keeps one of the results.
    pub(crate) fn choose_roll(&mut self, mut r: Rolled, answer: Option<Choice>) {
        let mut options = r.dice.clone();
        options.sort_unstable();
        options.dedup();
        let one = match answer {
            Some(Choice::Number(n)) => Some(n),
            _ => options.first().copied().filter(|_| options.len() == 1),
        };
        if let Some(n) = one {
            let at = r.dice.iter().position(|d| *d == n);
            at.map(|at| r.dice.remove(at));
            let others = std::mem::replace(&mut r.dice, vec![n]);
            self.note_rolls(vec![n]);
            if let Some(Task::Effects { ctx, .. }) = self.agenda.last_mut() {
                ctx.other_rolls = others;
            }
            return self.use_rolls(r);
        }
        let kind = DecisionKind::Choose {
            source: r.ctx.source,
            topic: Topic::Number,
            flips: vec![],
        };
        let options = options.into_iter().map(Choice::Number).collect();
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

    // ---- Stored results ----

    /// Rule 706.8b: any number of the results that are stored on this.
    pub(crate) fn reroll_stored(&mut self, mut t: Rerolling, answer: Option<Choice>) {
        let Some(o) = self.objects.get(&t.on) else { return };
        let stored = o.stored.clone();
        let stop = answer == Some(Choice::Done);
        if let Some(Choice::Roll { die, .. }) = answer {
            let free = |i: &usize| stored[*i].1 == die && !t.picked.contains(i);
            let at = (0..stored.len()).find(free);
            t.picked.extend(at);
        }
        let mut left: Vec<u32> = (0..stored.len())
            .filter(|i| !t.picked.contains(i))
            .map(|i| stored[i].1)
            .collect();
        let rolls = left.clone();
        left.sort_unstable();
        left.dedup();
        if !stop && !left.is_empty() {
            let kind = DecisionKind::ChangeRoll {
                source: t.on,
                player: t.player,
                rolls,
            };
            let options = left.into_iter().map(|die| Choice::Roll { die, to: RollTo::Again });
            let options = std::iter::once(Choice::Done).chain(options).collect();
            return self.ask(t.player, kind, options, Task::Rerolling(t));
        }
        let (mut again, mut stay): (Vec<(u32, u32)>, _) = (vec![], vec![]);
        for (i, x) in stored.into_iter().enumerate() {
            if t.picked.contains(&i) { &mut again } else { &mut stay }.push(x);
        }
        self.objects.get_mut(&t.on).unwrap().stored = stay;
        self.dirty = true;
        while let Some((sides, _)) = again.first().copied() {
            let count = again.iter().filter(|x| x.0 == sides).count();
            again.retain(|x| x.0 != sides);
            let dice = Dice {
                count: Value::N(count as i32),
                store: true,
                ..Dice::new(Value::N(sides as i32))
            };
            self.roll_dice(Sel::You, dice, EffectCtx::new(t.on, t.player));
        }
    }
}

/// A player picks stored results to roll again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Rerolling {
    pub player: PlayerId,
    pub on: ObjectId,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picked: Vec<usize>,
}
