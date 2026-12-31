//! What creatures must do in combat if able, and limits on how they attack and
//! block (rules 508.1c, 508.1d, 509.1b, 509.1c).
//!
//! A declaration has to meet as many requirements as is possible without
//! breaking a restriction. Players declare one creature at a time, so an
//! option is only there if the best total can still be reached after it.

use crate::card::*;
use crate::chars::{Characteristics, CombatDuty, Look};
use crate::combat::Attacker;
use crate::effects::EffectCtx;
use crate::game::Game;
use crate::types::*;
use std::collections::BTreeMap;

pub(crate) fn duty_ctx(d: &CombatDuty) -> EffectCtx {
    EffectCtx::new(d.source, d.you)
}

/// Whether an effect can read this again later, or has to keep what it found.
fn lasting(s: &Sel) -> bool {
    match s {
        Sel::This | Sel::Host | Sel::You | Sel::EachOpponent | Sel::EachPlayer | Sel::Each(_) | Sel::These(_) => true,
        Sel::OwnerOf(s) | Sel::ControllerOf(s) => lasting(s),
        _ => false,
    }
}

impl Look<'_> {
    /// A rule for combat as an effect begins, with its targets written into it.
    pub(crate) fn settled_duty(&self, rule: CombatRule, ctx: &EffectCtx) -> CombatRule {
        let these = |s: Sel| match lasting(&s) {
            true => s,
            false => Sel::These(self.select(&s, ctx)),
        };
        let of = |a: AttackOf| match a {
            AttackOf::Player(s) => AttackOf::Player(these(s)),
            AttackOf::Near(s) => AttackOf::Near(these(s)),
            AttackOf::Like(s) => AttackOf::Like(these(s)),
            AttackOf::Blocking(s) => AttackOf::Blocking(these(s)),
        };
        match rule {
            CombatRule::MustAttack(a) => CombatRule::MustAttack(of(a)),
            CombatRule::CantAttack(a) => CombatRule::CantAttack(of(a)),
            CombatRule::HasteAgainst(a) => CombatRule::HasteAgainst(of(a)),
            CombatRule::MustBlock(s) => CombatRule::MustBlock(these(s)),
            CombatRule::CantBlock(s) => CombatRule::CantBlock(these(s)),
            r => r,
        }
    }

    /// Whether a selection has this object in it.
    fn has_object(&self, s: &Sel, id: ObjectId, ctx: &EffectCtx) -> bool {
        match s {
            Sel::Each(f) => self.matches(id, f, ctx.pov()),
            s => self.objects(s, ctx).contains(&id),
        }
    }
}

/// A creature that could still attack.
pub(crate) struct Ready {
    pub id: ObjectId,
    /// What it can attack, how many requirements that meets, and whether its
    /// controller has to pay for it.
    pub at: Vec<(Target, u32, bool)>,
}

impl Ready {
    /// The most requirements that it can meet. Nobody has to pay for them.
    fn best(&self) -> u32 {
        let free = self.at.iter().filter(|(_, _, pay)| !pay);
        free.map(|(_, n, _)| *n).max().unwrap_or(0)
    }
}

impl Game {
    // ---- Attackers ----

    /// Whether no rule for this creature forbids attacking this.
    pub(crate) fn may_attack(&self, id: ObjectId, what: Target) -> bool {
        let quick = |d: &CombatDuty| matches!(&d.rule, CombatRule::HasteAgainst(of) if self.is_attack_of(what, of, d));
        !self.attack_forbidden(id, what)
            && (!self.too_new(id) || self.cache[&id].combat.iter().any(quick))
            && self.cache[&id].combat.iter().all(|d| match &d.rule {
                CombatRule::CantAttack(of) => !self.is_attack_of(what, of, d),
                CombatRule::AttacksOnlyIf(c) => {
                    let ctx = EffectCtx {
                        that_player: self.defending_player(what),
                        ..duty_ctx(d)
                    };
                    self.look().condition(c, &ctx)
                }
                _ => true,
            })
    }

    fn is_attack_of(&self, what: Target, of: &AttackOf, d: &CombatDuty) -> bool {
        self.attacks_of(of, &duty_ctx(d)).contains(&what)
    }

    /// How many requirements this creature meets by attacking this.
    pub(crate) fn met_by_attack(&self, id: ObjectId, what: Target) -> u32 {
        let c = &self.cache[&id];
        let one = |d: &CombatDuty| match &d.rule {
            CombatRule::Goaded => 1 + u32::from(what.player().is_some_and(|p| p != d.you)),
            CombatRule::MustAttack(of) => u32::from(self.is_attack_of(what, of, d)),
            _ => 0,
        };
        u32::from(c.restricted(Restriction::MustAttack)) + c.combat.iter().map(one).sum::<u32>()
    }

    /// Whether these creatures have to be looked at together.
    pub(crate) fn attack_is_bound(&self, ids: impl IntoIterator<Item = ObjectId>) -> bool {
        ids.into_iter()
            .any(|id| self.cache[&id].restricted(Restriction::MustAttack) || !self.cache[&id].combat.is_empty())
    }

    /// Whether enough others in `set` attack, or block, with this creature.
    fn has_company(&self, id: ObjectId, set: &[ObjectId], attacking: bool) -> bool {
        self.cache[&id].combat.iter().all(|d| match &d.rule {
            CombatRule::AttacksOnlyWith(c) if attacking => {
                let ctx = duty_ctx(d);
                let fits = |o: &&ObjectId| **o != id && self.look().matches(**o, &c.what, ctx.pov());
                set.iter().filter(fits).count() >= c.count as usize
            }
            _ => true,
        })
    }

    fn attacks_alone(&self, id: ObjectId) -> bool {
        let c = &self.cache[&id];
        c.combat.iter().any(|d| d.rule == CombatRule::AttacksOnlyAlone)
    }

    /// The most requirements that can be met if `declared` attack, and some of
    /// the others with them. `None` if that can't be legal.
    pub(crate) fn best_attack(&self, declared: &[(ObjectId, u32)], ready: &[&Ready]) -> Option<u32> {
        let score: u32 = declared.iter().map(|(_, n)| n).sum();
        let ids: Vec<ObjectId> = declared.iter().map(|(id, _)| *id).collect();
        if ids.iter().any(|id| self.attacks_alone(*id)) {
            return (ids.len() == 1 && self.has_company(ids[0], &[], true)).then_some(score);
        }
        let others = ready.iter().filter(|r| !r.at.is_empty() && !self.attacks_alone(r.id));
        let mut others: Vec<(ObjectId, u32)> = others.map(|r| (r.id, r.best())).collect();
        // More attackers never hurt, so it is enough to take out those that
        // don't have enough company.
        loop {
            let set: Vec<ObjectId> = ids.iter().copied().chain(others.iter().map(|o| o.0)).collect();
            if !ids.iter().all(|id| self.has_company(*id, &set, true)) {
                return None;
            }
            let before = others.len();
            others.retain(|(id, _)| self.has_company(*id, &set, true));
            if others.len() == before {
                break;
            }
        }
        let together = score + others.iter().map(|o| o.1).sum::<u32>();
        if !ids.is_empty() {
            return Some(together);
        }
        let alone = ready.iter().filter(|r| self.attacks_alone(r.id));
        let alone = alone.filter(|r| self.has_company(r.id, &[], true));
        Some(alone.map(|r| r.best()).fold(together, u32::max))
    }

    // ---- Blockers ----

    /// Whether no rule for one of them forbids this block.
    pub(crate) fn may_block(&self, blocker: ObjectId, attacker: ObjectId) -> bool {
        self.cache[&blocker].combat.iter().all(|d| match &d.rule {
            CombatRule::CantBlock(s) => !self.look().has_object(s, attacker, &duty_ctx(d)),
            CombatRule::BlocksOnlyIf(c) => {
                let ctx = EffectCtx {
                    that_player: Some(self.cache[&attacker].controller),
                    ..duty_ctx(d)
                };
                self.look().condition(c, &ctx)
            }
            _ => true,
        })
    }

    /// The least and the most creatures that can block this.
    pub(crate) fn blockers_needed(&self, attacker: ObjectId) -> (usize, usize) {
        let c: &Characteristics = &self.cache[&attacker];
        let menace = if c.has(&Keyword::Menace) { 2 } else { 1 };
        c.combat
            .iter()
            .fold((menace, usize::MAX), |(min, max), d| match d.rule {
                CombatRule::MinBlockers(n) => (min.max(n as usize), max),
                CombatRule::MaxBlockers(n) => (min, max.min(n as usize)),
                _ => (min, max),
            })
    }

    /// The blocks that this player could make. `able` says which attackers
    /// each creature can block, and how many more of them. `None` if there is
    /// no requirement, so that any legal block will do.
    pub(crate) fn wall(&self, attackers: &[&Attacker], able: &[(ObjectId, usize, Vec<ObjectId>)]) -> Option<Wall> {
        let mut bound = false;
        let mut guards: Vec<Guard> = vec![];
        let mut ids: Vec<ObjectId> = able.iter().map(|x| x.0).collect();
        // Creatures that can't block any more count too.
        for b in attackers.iter().flat_map(|a| &a.blockers) {
            if !ids.contains(b) {
                ids.push(*b);
            }
        }
        for (i, &id) in ids.iter().enumerate() {
            let c = &self.cache[&id];
            let (left, can) = able.get(i).map_or((0, &[][..]), |x| (x.1, &x.2));
            let mut g = Guard {
                left,
                must: u32::from(c.restricted(Restriction::MustBlock)),
                can: vec![None; attackers.len()],
                now: attackers.iter().map(|a| a.blockers.contains(&id)).collect(),
                company: vec![],
            };
            bound |= g.must > 0;
            // Nobody has to pay for a block (rule 509.1c).
            let pays = |a: &&&Attacker| !self.block_due(id, &[a.id]).is_free();
            if !can.is_empty() && attackers.iter().filter(|a| can.contains(&a.id)).all(|a| pays(&a)) {
                g.must = 0;
            }
            for (k, a) in attackers.iter().enumerate() {
                let blocks = |d: &&CombatDuty| match &d.rule {
                    CombatRule::MustBlock(s) => self.look().has_object(s, a.id, &duty_ctx(d)),
                    _ => false,
                };
                let lured = |d: &&CombatDuty| match &d.rule {
                    CombatRule::Lures(f) => self.look().matches(id, f, duty_ctx(d).pov()),
                    _ => false,
                };
                let n = match !g.now[k] && pays(&a) {
                    true => 0,
                    false => c.combat.iter().filter(blocks).count() + self.duties(a.id).filter(lured).count(),
                };
                if can.contains(&a.id) || g.now[k] {
                    bound |= n > 0;
                    g.can[k] = Some(n as u32);
                }
            }
            for d in &c.combat {
                if let CombatRule::BlocksOnlyWith(c) = &d.rule {
                    let ctx = duty_ctx(d);
                    let fits = |o: &ObjectId| *o != id && self.look().matches(*o, &c.what, ctx.pov());
                    g.company.push((ids.iter().map(fits).collect(), c.count as usize));
                    bound = true;
                }
            }
            guards.push(g);
        }
        let mut lines = vec![];
        for a in attackers {
            let (min, max) = self.blockers_needed(a.id);
            let musts = self.duties(a.id).filter_map(|d| match &d.rule {
                CombatRule::MustBeBlocked(f) => {
                    let ctx = duty_ctx(d);
                    let free = |o: &ObjectId| a.blockers.contains(o) || self.block_due(*o, &[a.id]).is_free();
                    let fits = |o: &ObjectId| self.look().matches(*o, f, ctx.pov()) && free(o);
                    Some(ids.iter().map(fits).collect())
                }
                _ => None,
            });
            let musts: Vec<Vec<bool>> = musts.collect();
            bound |= !musts.is_empty();
            lines.push(Line { min, max, musts });
        }
        bound.then_some(Wall { lines, guards })
    }

    /// The rules for an attacker, also if it is gone.
    fn duties(&self, id: ObjectId) -> impl Iterator<Item = &CombatDuty> {
        self.cache.get(&id).into_iter().flat_map(|c| &c.combat)
    }
}

/// An attacker, for whoever blocks it.
#[derive(Clone)]
struct Line {
    min: usize,
    max: usize,
    /// For each "must be blocked by ... if able", which creatures count.
    musts: Vec<Vec<bool>>,
}

/// A creature that blocks or could block.
#[derive(Clone)]
struct Guard {
    /// How many more attackers it can block.
    left: usize,
    /// How often it has to block something if able.
    must: u32,
    /// For each attacker: the requirements that blocking it meets, or `None`
    /// if it can't block it.
    can: Vec<Option<u32>>,
    now: Vec<bool>,
    /// Which others have to block too, and how many of them.
    company: Vec<(Vec<bool>, usize)>,
}

/// All blocks that one player could make.
#[derive(Clone)]
pub(crate) struct Wall {
    lines: Vec<Line>,
    guards: Vec<Guard>,
}

impl Wall {
    /// The same after one more block, by their places in the lists.
    pub fn with(&self, guard: usize, line: usize) -> Wall {
        let mut w = self.clone();
        let g = &mut w.guards[guard];
        g.now[line] = true;
        g.left = g.left.saturating_sub(1);
        w
    }

    /// The same if nobody blocks anything else.
    pub fn done(&self) -> Wall {
        let mut w = self.clone();
        w.guards.iter_mut().for_each(|g| g.left = 0);
        w
    }

    /// The most requirements that can be met with these blocks and more.
    /// `None` if nothing legal comes of it.
    pub fn best(&self) -> Option<u32> {
        let count = |l: usize| self.guards.iter().filter(|g| g.now[l]).count();
        let anything = self.guards.iter().any(|g| g.must > 0 || !g.company.is_empty());
        let pays = |l: usize| self.guards.iter().any(|g| g.can[l].is_some_and(|n| n > 0));
        // Attackers that nobody needs to think about are left out, except for
        // one that a creature can block just to block something.
        let plain = |l: usize| self.lines[l].min <= 1 && self.lines[l].max == usize::MAX;
        let matters = |l: &usize| !self.lines[*l].musts.is_empty() || pays(*l) || count(*l) > 0 || anything;
        let all: Vec<usize> = (0..self.lines.len()).filter(matters).collect();
        // The state: how many block each attacker, as far as that matters,
        // which attackers are blocked as they must be, and what company there is.
        let cap = |l: usize| match self.lines[l].max {
            _ if plain(l) => 0,
            usize::MAX => self.lines[l].min,
            max => max.max(self.lines[l].min) + 1,
        };
        let musts: Vec<(usize, usize)> = (all.iter())
            .flat_map(|&l| (0..self.lines[l].musts.len()).map(move |i| (l, i)))
            .collect();
        let company: Vec<(usize, &(Vec<bool>, usize))> = (self.guards.iter().enumerate())
            .flat_map(|(i, g)| g.company.iter().map(move |c| (i, c)))
            .collect();
        let (at_musts, at_company) = (all.len(), all.len() + musts.len());
        let mut start = vec![0u8; at_company + 2 * company.len()];
        let mut score = 0;
        // What one more block changes.
        let block = |s: &mut Vec<u8>, g: usize, k: usize| -> u32 {
            let l = all[k];
            s[k] = (s[k] as usize + 1).min(cap(l)) as u8;
            let mut n = self.guards[g].can[l].unwrap_or(0);
            for (i, (of, must)) in musts.iter().enumerate() {
                if *of == l && self.lines[l].musts[*must][g] && s[at_musts + i] == 0 {
                    s[at_musts + i] = 1;
                    n += 1;
                }
            }
            n
        };
        let joins = |s: &mut Vec<u8>, g: usize| -> u32 {
            for (i, (who, (fits, count))) in company.iter().enumerate() {
                let at = at_company + 2 * i;
                if fits[g] {
                    s[at] = (s[at] as usize + 1).min(*count) as u8;
                }
                if *who == g {
                    s[at + 1] = 1;
                }
            }
            self.guards[g].must
        };
        for (g, guard) in self.guards.iter().enumerate() {
            for (k, l) in all.iter().enumerate() {
                if guard.now[*l] {
                    score += block(&mut start, g, k);
                }
            }
            if guard.now.contains(&true) {
                score += joins(&mut start, g);
            }
        }
        let mut states = BTreeMap::from([(start, score)]);
        for (g, guard) in self.guards.iter().enumerate().filter(|(_, g)| g.left > 0) {
            let blocks = guard.now.contains(&true);
            let mut now: BTreeMap<(Vec<u8>, usize), u32> = states.into_iter().map(|(s, n)| ((s, 0), n)).collect();
            let mut idle = false;
            for (k, &l) in all.iter().enumerate() {
                if guard.now[l] || guard.can[l].is_none() {
                    continue;
                }
                // One attacker is enough to block just anything.
                let dull = plain(l) && guard.can[l] == Some(0) && self.lines[l].musts.is_empty();
                if dull && std::mem::replace(&mut idle, true) {
                    continue;
                }
                let mut more = vec![];
                for ((s, used), n) in &now {
                    let full = self.lines[l].max != usize::MAX && s[k] as usize >= self.lines[l].max;
                    if *used < guard.left && !full {
                        let mut s = s.clone();
                        let n = n + block(&mut s, g, k);
                        more.push(((s, used + 1), n));
                    }
                }
                for (key, n) in more {
                    let old = now.entry(key).or_insert(n);
                    *old = n.max(*old);
                }
            }
            states = BTreeMap::new();
            for ((mut s, used), mut n) in now {
                if used > 0 && !blocks {
                    n += joins(&mut s, g);
                }
                let old = states.entry(s).or_insert(n);
                *old = n.max(*old);
            }
        }
        let legal = |s: &&Vec<u8>| {
            let full = |(k, l): (usize, &usize)| {
                let (n, l) = (s[k] as usize, &self.lines[*l]);
                n == 0 || (n >= l.min && n <= l.max) || (l.min <= 1 && l.max == usize::MAX)
            };
            let with = |(i, (_, (_, count))): (usize, &(usize, &(Vec<bool>, usize)))| {
                let at = at_company + 2 * i;
                s[at + 1] == 0 || s[at] as usize >= *count
            };
            all.iter().enumerate().all(full) && company.iter().enumerate().all(with)
        };
        states.iter().filter(|(s, _)| legal(s)).map(|(_, n)| *n).max()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Simple random numbers, always the same ones.
    struct Dice(u64);
    impl Dice {
        fn below(&mut self, n: usize) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) as usize % n
        }
        fn chance(&mut self, one_in: usize) -> bool {
            self.below(one_in) == 0
        }
    }

    fn some_wall(d: &mut Dice) -> Wall {
        let (lines, guards) = (1 + d.below(3), 1 + d.below(4));
        let of = |d: &mut Dice| (0..guards).map(|_| !d.chance(3)).collect::<Vec<bool>>();
        let line = |d: &mut Dice| Line {
            min: 1 + [0, 0, 1, 2][d.below(4)],
            max: [usize::MAX, usize::MAX, 1, 2][d.below(4)],
            musts: (0..[0, 0, 1, 2][d.below(4)]).map(|_| of(d)).collect(),
        };
        let guard = |d: &mut Dice| Guard {
            left: 1 + [0, 0, 1, 5][d.below(4)],
            must: [0, 0, 1][d.below(3)],
            can: (0..lines)
                .map(|_| (!d.chance(4)).then_some([0, 0, 0, 1, 2][d.below(5)]))
                .collect(),
            now: vec![false; lines],
            company: match d.chance(5) {
                true => vec![(of(d), 1 + d.below(2))],
                false => vec![],
            },
        };
        let lines_ = (0..lines).map(|_| line(d)).collect();
        let mut w = Wall {
            lines: lines_,
            guards: (0..guards).map(|_| guard(d)).collect(),
        };
        for (i, g) in w.guards.iter_mut().enumerate() {
            g.company.iter_mut().for_each(|c| c.0[i] = false);
        }
        w
    }

    /// How many requirements these blocks meet, if they are legal.
    fn score(w: &Wall) -> Option<u32> {
        let blocks = |g: &Guard| g.now.contains(&true);
        let mut n = 0;
        for (l, line) in w.lines.iter().enumerate() {
            let count = w.guards.iter().filter(|g| g.now[l]).count();
            if count > 0 && (count < line.min || count > line.max) {
                return None;
            }
            let met = |m: &&Vec<bool>| w.guards.iter().zip(*m).any(|(g, fits)| *fits && g.now[l]);
            n += line.musts.iter().filter(met).count() as u32;
        }
        for g in w.guards.iter().filter(|g| blocks(g)) {
            let with = |(fits, count): &(Vec<bool>, usize)| {
                w.guards
                    .iter()
                    .zip(fits)
                    .filter(|(g, fits)| **fits && blocks(g))
                    .count()
                    >= *count
            };
            if !g.company.iter().all(with) {
                return None;
            }
            n += g.must
                + (0..w.lines.len())
                    .filter(|l| g.now[*l])
                    .filter_map(|l| g.can[l])
                    .sum::<u32>();
        }
        Some(n)
    }

    /// Tries everything that is left for this creature and the ones after it.
    fn all_ways(w: &Wall, g: usize) -> Option<u32> {
        if g == w.guards.len() {
            return score(w);
        }
        let open = |l: &usize| w.guards[g].left > 0 && !w.guards[g].now[*l] && w.guards[g].can[*l].is_some();
        let more = (0..w.lines.len()).filter(open).map(|l| all_ways(&w.with(g, l), g));
        more.chain([all_ways(w, g + 1)]).max().flatten()
    }

    #[test]
    fn best_blocks_are_the_best() {
        let mut d = Dice(7);
        for _ in 0..3000 {
            let w = some_wall(&mut d);
            assert_eq!(w.best(), all_ways(&w, 0));
            // The same after a first block, whether it was a good one or not.
            let g = d.below(w.guards.len());
            let l = d.below(w.lines.len());
            if w.guards[g].can[l].is_some() {
                let w = w.with(g, l);
                assert_eq!(w.best(), all_ways(&w, 0));
                assert_eq!(w.done().best(), score(&w));
            }
        }
    }
}
