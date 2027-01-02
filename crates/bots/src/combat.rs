//! A small model of combat: what happens if these attackers meet these
//! blockers, how a defender would block, and which attack pays off.

use crate::tricks::{Fight, Tricks, SHARE};
use crate::value::{life_value, Eval};
use rules_core::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// Score for winning the game on the spot.
pub const WIN: f32 = 1000.0;

/// The parts of a creature that matter in a fight.
#[derive(Clone, Debug)]
pub struct Fighter {
    pub id: ObjectId,
    /// The first creature on the battlefield that is just like this one. Trying one
    /// of them is enough, which matters once there are many equal tokens.
    like: ObjectId,
    power: i32,
    /// Toughness minus damage already marked.
    left: i32,
    first: bool,
    double: bool,
    deathtouch: bool,
    trample: bool,
    lifelink: bool,
    indestructible: bool,
    menace: bool,
    pub value: f32,
}

/// What happens to one creature this turn, to try out a combat trick.
#[derive(Clone, Debug, Default)]
pub struct Boost {
    pub power: i32,
    /// Damage counts as less of it.
    pub toughness: i32,
    pub keywords: Vec<Keyword>,
    pub regenerates: bool,
    /// Opponents can't target it any more.
    pub hides: bool,
    /// It comes back if it dies.
    pub returns: bool,
    /// Its combat damage is prevented.
    pub harmless: bool,
    /// It leaves before there is damage, and that costs this part of its value.
    pub gone: Option<f32>,
    /// What it can't do.
    pub rules: Vec<Restriction>,
    pub taps: bool,
    pub untaps: bool,
    /// It changes sides.
    pub joins: bool,
}

impl Boost {
    /// Both together.
    pub fn and(&mut self, other: &Boost) {
        self.power += other.power;
        self.toughness += other.toughness;
        self.keywords.extend(other.keywords.iter().cloned());
        self.regenerates |= other.regenerates;
        self.hides |= other.hides;
        self.returns |= other.returns;
        self.harmless |= other.harmless;
        self.gone = self.gone.or(other.gone);
        self.rules.extend(&other.rules);
        self.taps |= other.taps;
        self.untaps |= other.untaps;
        self.joins |= other.joins;
    }

    /// Shows all this on the creature, for `you` who do it.
    pub fn show(&self, c: &mut CardView, you: PlayerId) {
        let n = Arc::make_mut(&mut c.now);
        n.power = n.power.map(|p| p + self.power);
        n.toughness = n.toughness.map(|t| t + self.toughness);
        n.keywords.extend(self.keywords.iter().cloned());
        n.restrictions.extend(&self.rules);
        if self.joins {
            n.controller = you;
            c.sick = true;
        }
        c.tapped = (c.tapped || self.taps) && !self.untaps;
    }
}

impl Fighter {
    pub fn new(e: &Eval, c: &CardView, boost: Option<&Boost>) -> Self {
        let has = |k: Keyword| c.now.has(&k) || boost.is_some_and(|b| b.keywords.contains(&k));
        let more = |f: fn(&Boost) -> i32| boost.map_or(0, f);
        let damage = if c.now.restricted(Restriction::NoCombatDamage) || boost.is_some_and(|b| b.harmless) {
            0
        } else if c.now.restricted(Restriction::DamageByToughness) {
            c.now.tough() + more(|b| b.toughness)
        } else {
            c.now.pow() + more(|b| b.power)
        };
        Fighter {
            id: c.id,
            like: if boost.is_some() { c.id } else { first_like(e, c) },
            power: damage.max(0),
            left: c.now.tough() + more(|b| b.toughness) - c.damage as i32,
            double: has(Keyword::DoubleStrike),
            first: has(Keyword::FirstStrike) || has(Keyword::DoubleStrike),
            deathtouch: has(Keyword::Deathtouch),
            trample: has(Keyword::Trample),
            lifelink: has(Keyword::Lifelink),
            // Close enough for a shield that it gets by regenerating.
            indestructible: has(Keyword::Indestructible)
                || e.shielded.contains(&c.id)
                || boost.is_some_and(|b| b.regenerates),
            menace: has(Keyword::Menace),
            // What goes back at the end of the turn may die, and somebody else loses it.
            value: match e.borrowed.contains(&c.id) && c.now.controller == e.you {
                true => -0.5 * e.permanent(c),
                false if boost.is_some_and(|b| b.returns) => 0.0,
                false => e.permanent(c),
            },
        }
    }

    fn strikes(&self, first: bool) -> bool {
        if first {
            self.first
        } else {
            !self.first || self.double
        }
    }
}

fn first_like(e: &Eval, c: &CardView) -> ObjectId {
    let same = |x: &&CardView| {
        x.id == c.id
            || x.card == c.card
                && (x.tapped, x.sick, x.damage) == (c.tapped, c.sick, c.damage)
                && x.counters == c.counters
                && (Arc::ptr_eq(&x.now, &c.now) || x.now == c.now)
                && e.borrowed.contains(&x.id) == e.borrowed.contains(&c.id)
                && e.shielded.contains(&x.id) == e.shielded.contains(&c.id)
    };
    e.view.battlefield.iter().find(same).map_or(c.id, |x| x.id)
}

/// The result of one attacker and everything that blocks it.
#[derive(Clone, Copy, Debug, Default)]
struct Clash {
    /// Value the defender loses minus value the attacker loses.
    trade: f32,
    through: i32,
    attacker_gains: i32,
    defender_gains: i32,
}

/// Plays out one attacker against its blockers. Adds everything that dies to `dead`.
fn clash(a: &Fighter, blockers: &[&Fighter], dead: &mut Vec<ObjectId>) -> Clash {
    let mut r = Clash::default();
    let mut a_left = a.left;
    let mut left: Vec<i32> = blockers.iter().map(|b| b.left).collect();
    // The attacker would rather kill the most valuable blockers.
    let mut order: Vec<usize> = (0..blockers.len()).collect();
    order.sort_by(|x, y| blockers[*y].value.total_cmp(&blockers[*x].value));
    for first in [true, false] {
        let a_alive = a_left > 0 || a.indestructible;
        let standing: Vec<bool> = blockers
            .iter()
            .zip(&left)
            .map(|(b, l)| *l > 0 || b.indestructible)
            .collect();
        if a_alive && a.strikes(first) {
            let mut power = a.power;
            if blockers.is_empty() {
                r.through += power;
                r.attacker_gains += if a.lifelink { power } else { 0 };
            } else {
                let mut all_covered = true;
                for &i in order.iter().filter(|i| standing[**i]) {
                    let need = if a.deathtouch { 1 } else { left[i].max(1) };
                    if power >= need {
                        power -= need;
                        left[i] = if blockers[i].indestructible { left[i] } else { 0 };
                    } else {
                        all_covered = false;
                    }
                }
                if a.trample && all_covered {
                    r.through += power;
                }
                r.attacker_gains += if a.lifelink { a.power } else { 0 };
            }
        }
        for (i, b) in blockers.iter().enumerate() {
            if standing[i] && b.strikes(first) && b.power > 0 {
                a_left -= if b.deathtouch { b.power.max(a.left) } else { b.power };
                r.defender_gains += if b.lifelink { b.power } else { 0 };
            }
        }
    }
    if a_left <= 0 && !a.indestructible {
        r.trade -= a.value;
        dead.push(a.id);
    }
    for (b, l) in blockers.iter().zip(&left) {
        if *l <= 0 && !b.indestructible {
            r.trade += b.value;
            dead.push(b.id);
        }
    }
    r
}

/// Life totals of the two sides.
#[derive(Clone, Copy, Debug)]
pub struct Lives {
    pub attacker: i32,
    pub defender: i32,
}

impl Clash {
    fn and(self, other: &Clash, sign: i32) -> Clash {
        Clash {
            trade: self.trade + other.trade * sign as f32,
            through: self.through + other.through * sign,
            attacker_gains: self.attacker_gains + other.attacker_gains * sign,
            defender_gains: self.defender_gains + other.defender_gains * sign,
        }
    }

    /// How good it is for the attacker, if this is the whole combat.
    fn worth(&self, lives: Lives) -> f32 {
        let after = lives.defender - self.through + self.defender_gains;
        let change = |from: i32, to: i32| match from == to {
            true => 0.0,
            false => life_value(to) - life_value(from),
        };
        let won = change(lives.attacker, lives.attacker + self.attacker_gains);
        self.trade + won - change(lives.defender, after)
    }
}

fn total(clashes: &[Clash]) -> Clash {
    clashes.iter().fold(Clash::default(), |all, c| all.and(c, 1))
}

/// Attackers with their blockers.
pub type Lanes = Vec<(Fighter, Vec<Fighter>)>;

/// How a combat ends.
pub struct Outcome {
    /// For the attacker.
    pub score: f32,
    pub dead: Vec<ObjectId>,
    /// Life of the defender.
    pub left: i32,
}

pub fn outcome(lanes: &Lanes, lives: Lives) -> Outcome {
    let mut dead = vec![];
    let clashes: Vec<Clash> = lanes
        .iter()
        .map(|(a, b)| clash(a, &b.iter().collect::<Vec<_>>(), &mut dead))
        .collect();
    let all = total(&clashes);
    Outcome {
        score: all.worth(lives),
        dead,
        left: lives.defender - all.through + all.defender_gains,
    }
}

/// A blocker, and the attacker that it takes instead of the one before.
type Move = (usize, Option<usize>);

/// Blocks for the defender, found by improving one step at a time. Returns
/// the attacker each blocker takes, and the score for the attacker.
pub fn best_blocks(
    attackers: &[Fighter],
    blockers: &[Fighter],
    can: &dyn Fn(&Fighter, &Fighter) -> bool,
    lives: Lives,
) -> (Vec<Option<usize>>, f32, Vec<ObjectId>) {
    let able: Vec<Vec<bool>> = blockers
        .iter()
        .map(|b| attackers.iter().map(|a| can(b, a)).collect())
        .collect();
    let mut at: Vec<Option<usize>> = vec![None; blockers.len()];
    // The same by attacker, in order.
    let mut with: Vec<Vec<usize>> = vec![vec![]; attackers.len()];
    // Who blocks this attacker after a few of the blockers have moved.
    let who = |with: &[usize], moved: &[Move], a: usize| -> Vec<&Fighter> {
        let stays = |b: &usize| !moved.iter().any(|m| m.0 == *b);
        let comes = moved.iter().filter(|m| m.1 == Some(a)).map(|m| m.0);
        let mut all: Vec<usize> = with.iter().copied().filter(stays).chain(comes).collect();
        all.sort_unstable();
        all.into_iter().map(|b| &blockers[b]).collect()
    };
    let fight = |who: &[&Fighter], a: usize, dead: &mut Vec<ObjectId>| clash(&attackers[a], who, dead);
    let mut lanes: Vec<Clash> = (0..attackers.len()).map(|a| fight(&[], a, &mut vec![])).collect();
    let mut all = total(&lanes);
    // While the defender dies, any blow less is a step towards enough blocks.
    let rate = |all: &Clash| {
        let after = lives.defender - all.through + all.defender_gains;
        all.worth(lives) + 10.0 * after.min(0).abs() as f32
    };
    let mut score = rate(&all);
    // Trying pairs finds double blocks, but costs too much on huge boards.
    let pairs = blockers.len() * blockers.len() * attackers.len() <= 600;
    // How each fight would be if one blocker more came or one of them went, as far
    // as it is known. Most fights stay as they are while others change.
    let mut changed: Vec<Vec<Option<Option<Clash>>>> = vec![vec![None; blockers.len()]; attackers.len()];
    // Each attacker with its blockers, by what stands for them.
    let like = |b: &usize| blockers[*b].like;
    let mut looks: Vec<(ObjectId, Vec<ObjectId>)> = attackers.iter().map(|a| (a.like, vec![])).collect();
    for _ in 0..2 * blockers.len() + 4 {
        let mut best: Option<(f32, Vec<Move>)> = None;
        let mut consider = |moved: &[Move]| {
            let mut sum = all;
            let goals = moved.iter().flat_map(|(b, a)| [at[*b], *a]).flatten();
            let mut seen = [None; 4];
            for (n, a) in goals.enumerate() {
                if seen.contains(&Some(a)) {
                    continue;
                }
                seen[n] = Some(a);
                let find = || {
                    let who = who(&with[a], moved, a);
                    let forbidden = attackers[a].menace && who.len() == 1;
                    (!forbidden).then(|| fight(&who, a, &mut vec![]))
                };
                let new = match moved {
                    [(b, _)] => *changed[a][*b].get_or_insert_with(find),
                    _ => find(),
                };
                let Some(new) = new else { return };
                sum = sum.and(&lanes[a], -1).and(&new, 1);
            }
            let s = rate(&sum);
            if s < score - 0.05 && best.as_ref().is_none_or(|b| s < b.0) {
                best = Some((s, moved.to_vec()));
            }
        };
        // Somebody before who is the same and does the same stands for the others. In big
        // armies one of many equal fights stands for the others as well, and a second one
        // for going from one to another.
        let first = |b: usize, from: usize| (from..b).all(|c| like(&c) != like(&b) || at[c] != at[b]);
        let mut fights: Vec<(usize, u32)> = vec![];
        let mut goals: Vec<usize> = vec![];
        let mut same = vec![0; attackers.len()];
        for a in 0..attackers.len() {
            same[a] = a;
            match fights.iter_mut().find(|(x, _)| looks[*x] == looks[a]) {
                Some((x, n)) => {
                    *n += 1;
                    same[a] = *x;
                    if looks[a].1.is_empty() || !pairs && *n > 2 {
                        continue;
                    }
                }
                None => fights.push((a, 1)),
            }
            goals.push(a);
        }
        let mut tried: Vec<(ObjectId, Option<usize>)> = vec![];
        for b in 0..blockers.len() {
            let does = (like(&b), at[b].map(|a| if pairs { a } else { same[a] }));
            if tried.contains(&does) {
                continue;
            }
            tried.push(does);
            if at[b].is_some() {
                consider(&[(b, None)]);
            }
            for &a in goals.iter().filter(|a| able[b][**a] && at[b] != Some(**a)) {
                consider(&[(b, Some(a))]);
                if pairs {
                    let partners = (b + 1..blockers.len()).filter(|c| able[*c][a] && at[*c] != Some(a));
                    let partners = partners.filter(|c| first(*c, b + 1));
                    partners.for_each(|c| consider(&[(b, Some(a)), (c, Some(a))]));
                }
            }
        }
        let Some((_, moved)) = best else { break };
        let touched: Vec<usize> = moved.iter().flat_map(|(b, a)| [at[*b], *a]).flatten().collect();
        for (b, a) in moved {
            at[b] = a;
        }
        for a in touched {
            with[a] = (0..blockers.len()).filter(|b| at[*b] == Some(a)).collect();
            lanes[a] = fight(&who(&with[a], &[], a), a, &mut vec![]);
            looks[a].1 = with[a].iter().map(like).collect();
            changed[a].fill(None);
        }
        all = total(&lanes);
        score = rate(&all);
    }
    let mut dead = vec![];
    for (a, with) in with.iter().enumerate() {
        fight(&who(with, &[], a), a, &mut dead);
    }
    (at, all.worth(lives), dead)
}

/// The rules for a single block, as far as the view shows them.
pub fn can_block(e: &Eval, blocker: ObjectId, attacker: ObjectId) -> bool {
    let (Some(b), Some(a)) = (e.view.card(blocker), e.view.card(attacker)) else {
        return false;
    };
    b.now.is_creature()
        && !b.now.restricted(Restriction::CantBlock)
        && !a.now.restricted(Restriction::CantBeBlocked)
        && (!a.now.has(&Keyword::Flying) || b.now.has(&Keyword::Flying) || b.now.has(&Keyword::Reach))
        && (a.now.blocked_only_by.iter()).all(|f| {
            let mut e = e.with_source(Some(a));
            e.you = a.now.controller;
            e.matches(b, f)
        })
        && (b.now.blocks_only.iter()).all(|f| {
            let mut e = e.with_source(Some(b));
            e.you = b.now.controller;
            e.matches(a, f)
        })
        && !e.protected(a, b)
}

/// How much it helps an attacker to join another one, or its band. What can
/// block one of them then blocks them all, but its damage goes where their own
/// player wants it.
pub fn band_worth(e: &Eval, creature: ObjectId, with: ObjectId) -> f32 {
    let of = |id: ObjectId| e.view.combat.iter().find(|a| a.attacker == id);
    let (Some(new), Some(old)) = (of(creature), of(with)) else {
        return 0.0;
    };
    let mates = |a: &&AttackView| a.attacker == with || a.band.is_some() && a.band == old.band;
    let band = e.view.combat.iter().filter(mates).map(|a| a.attacker);
    let fighter = |id| e.view.card(id).map(|c| Fighter::new(e, c, None));
    let all: Vec<Fighter> = band.chain([new.attacker]).filter_map(fighter).collect();
    let foes = e.view.battlefield.iter();
    let foes: Vec<&CardView> = foes.filter(|c| c.now.controller != e.you && !c.tapped).collect();
    let blockers = |f: &Fighter| foes.iter().filter(|b| can_block(e, b.id, f.id)).count();
    if all.iter().any(|f| blockers(f) == 0) {
        return 0.0;
    }
    let strongest = foes.iter().filter(|b| all.iter().any(|f| can_block(e, b.id, f.id)));
    let hit = strongest.map(|b| Fighter::new(e, b, None).power).max().unwrap_or(0);
    let dies = |f: &&Fighter| f.left <= hit && !f.indestructible;
    let loses = |f: &Fighter| if dies(&f) { f.value } else { 0.0 };
    // Alone the best of them could die, together only the least.
    let most = all.iter().map(loses).fold(0.0, f32::max);
    let least = all.iter().map(loses).fold(f32::MAX, f32::min);
    let unblocked = all.iter().map(|f| f.power).min().unwrap_or(0);
    most - least - 0.3 * unblocked as f32
}

/// Which of the creatures that this one fights with takes its damage best.
pub fn takes_best(e: &Eval, by: ObjectId, damage: u32) -> Option<ObjectId> {
    let deadly = e.view.card(by).is_some_and(|c| c.now.has(&Keyword::Deathtouch));
    let mut all = vec![];
    for a in &e.view.combat {
        if a.attacker == by {
            all.extend(&a.blockers);
        } else if a.blockers.contains(&by) {
            all.push(a.attacker);
        }
    }
    let all = all.into_iter().filter_map(|id| e.view.card(id));
    let all = all.map(|c| Fighter::new(e, c, None)).map(|f| {
        let dies = !f.indestructible && (deadly || f.left <= damage as i32);
        (if dies { f.value } else { 0.0 }, f.id)
    });
    all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
}

/// What an attack needs to know about all creatures. Most of it takes long to find
/// out and is needed again for the next idea.
struct Field<'a> {
    e: &'a Eval<'a>,
    /// The same as it is for this turn's attack only, with what a spell would change.
    now: &'a Eval<'a>,
    /// For each opponent, the creatures that could attack in their next turn.
    raiders: HashMap<PlayerId, Vec<Fighter>>,
    can: RefCell<HashMap<(ObjectId, ObjectId), bool>>,
    can_now: RefCell<HashMap<(ObjectId, ObjectId), bool>>,
    /// What the attack of somebody costs against these blockers.
    backs: RefCell<HashMap<(PlayerId, Vec<ObjectId>), f32>>,
}

impl<'a> Field<'a> {
    fn new(e: &'a Eval<'a>, now: &'a Eval<'a>) -> Self {
        let raids = |c: &&CardView| !c.now.has(&Keyword::Defender) && !c.now.restricted(Restriction::CantAttack);
        let of = |p: PlayerId| {
            let theirs = e.creatures(p).filter(raids);
            theirs.map(|c| Fighter::new(e, c, None)).collect()
        };
        Field {
            e,
            now,
            raiders: e.opponents().map(|p| (p.id, of(p.id))).collect(),
            can: RefCell::default(),
            can_now: RefCell::default(),
            backs: RefCell::default(),
        }
    }

    fn can(&self, b: &Fighter, a: &Fighter) -> bool {
        let mut known = self.can.borrow_mut();
        *(known.entry((b.id, a.id))).or_insert_with(|| can_block(self.e, b.id, a.id))
    }

    fn can_now(&self, b: &Fighter, a: &Fighter) -> bool {
        let mut known = self.can_now.borrow_mut();
        *(known.entry((b.id, a.id))).or_insert_with(|| can_block(self.now, b.id, a.id))
    }

    fn life(&self, p: PlayerId) -> i32 {
        self.e.view.players[p.0 as usize].life
    }

    /// What the next attack of this opponent would cost, if only `home` can block.
    /// `gone` are creatures that died before that.
    fn swing_back(&self, foe: PlayerId, gone: &[ObjectId], home: &[Fighter]) -> f32 {
        let lives = Lives {
            attacker: self.life(foe),
            defender: self.life(self.e.you),
        };
        let there = self.raiders[&foe].iter().filter(|f| !gone.contains(&f.id));
        let mut attackers: Vec<Fighter> = there.cloned().collect();
        let can = |b: &Fighter, a: &Fighter| self.can(b, a);
        let (at, all_in, _) = best_blocks(&attackers, home, &can, lives);
        // They would leave the creatures at home that only die.
        let mut i = 0;
        attackers.retain(|a| {
            let who: Vec<&Fighter> = (0..home.len())
                .filter(|b| at[*b] == Some(i))
                .map(|b| &home[b])
                .collect();
            i += 1;
            let c = clash(a, &who, &mut vec![]);
            c.trade + c.through as f32 * 0.6 >= 0.0
        });
        let (_, picked, _) = best_blocks(&attackers, home, &can, lives);
        all_in.max(picked).max(0.0)
    }
}

/// Who fights whom, if `at` says for each of the blockers which attacker it takes.
fn fights(attackers: &[Fighter], blockers: &[Fighter], at: &[Option<usize>]) -> Vec<Fight> {
    let with = |a: usize| {
        let all = blockers.iter().zip(at).filter(|(_, x)| **x == Some(a));
        all.map(|(b, _)| b.id).collect()
    };
    attackers.iter().enumerate().map(|(i, a)| (a.id, with(i))).collect()
}

/// An attack on one player.
struct Attack<'a> {
    field: &'a Field<'a>,
    foe: PlayerId,
    lives: Lives,
    mine: Vec<&'a CardView>,
    /// The same creatures, and as they can block later if they are still here then.
    fighters: Vec<Fighter>,
    later: Vec<Option<Fighter>>,
    /// Places in `mine` of those that may attack.
    able: Vec<usize>,
    blockers: Vec<Fighter>,
    /// The one of the other opponents with the most power.
    other: Option<PlayerId>,
    tricks: Option<&'a Tricks<'a>>,
}

impl<'a> Attack<'a> {
    fn new(field: &'a Field<'a>, able: &[ObjectId], foe: PlayerId, tricks: Option<&'a Tricks<'a>>) -> Self {
        let e = field.now;
        let force = |p: &PlayerId| field.raiders[p].iter().map(|f| f.power).sum::<i32>();
        let others = e.opponents().map(|p| p.id).filter(|p| *p != foe);
        let mine: Vec<&CardView> = e.creatures(e.you).collect();
        let fighter = |c: &CardView| Fighter::new(e, c, None);
        let stays = |c: &&&CardView| c.now.controller == e.you && !e.borrowed.contains(&c.id);
        let later = |c: &&CardView| {
            let old = field.e.view.battlefield.iter().find(|x| x.id == c.id);
            old.as_ref().filter(stays).map(|c| Fighter::new(field.e, c, None))
        };
        Attack {
            field,
            foe,
            lives: Lives {
                attacker: field.life(e.you),
                defender: field.life(foe),
            },
            fighters: mine.iter().map(|c| fighter(c)).collect(),
            later: mine.iter().map(later).collect(),
            able: (0..mine.len()).filter(|i| able.contains(&mine[*i].id)).collect(),
            blockers: e.creatures(foe).filter(|c| !c.tapped).map(fighter).collect(),
            other: others.max_by_key(force),
            mine,
            tricks,
        }
    }

    /// How good it is if these attack, by their places in `mine`.
    fn score(&self, set: &[bool]) -> f32 {
        let places = (0..self.mine.len()).filter(|i| set[*i]);
        let attackers: Vec<Fighter> = places.map(|i| self.fighters[i].clone()).collect();
        let can = |b: &Fighter, a: &Fighter| self.field.can_now(b, a);
        let (at, now, dead) = best_blocks(&attackers, &self.blockers, &can, self.lives);
        if now > WIN / 2.0 {
            return now;
        }
        let more = self.tricks.map_or(0.0, |t| {
            // They may block in another way, so even a win is no more than this.
            SHARE * t.add(self.foe, fights(&attackers, &self.blockers, &at)).min(30.0)
        });
        let home = (0..self.mine.len()).filter(|i| {
            let c = self.mine[*i];
            let back = !set[*i] || c.now.has(&Keyword::Vigilance);
            back && !dead.contains(&c.id) && !c.tapped
        });
        let home: Vec<Fighter> = home.filter_map(|i| self.later[i].clone()).collect();
        // Somebody else can use it, too, if too few stay at home.
        let other = self.other.map_or(0.0, |p| {
            let key = (p, home.iter().map(|f| f.id).collect());
            let mut known = self.field.backs.borrow_mut();
            *(known.entry(key)).or_insert_with(|| self.field.swing_back(p, &[], &home))
        });
        let back = self.field.swing_back(self.foe, &dead, &home).max(other);
        // Attacking a little too often beats waiting forever.
        now + more - 0.6 * back + 0.1 * attackers.len() as f32
    }

    /// About how much better an attack is than none: each creature alone, or all
    /// of them together.
    fn gain(&self) -> f32 {
        let score = |which: &[usize]| self.score(&self.set(|i| which.contains(&i)));
        let nobody = score(&[]);
        let gain = |which: &[usize]| (score(which) - nobody).max(0.0);
        let alone: f32 = self.able.iter().take(16).map(|i| gain(&[*i])).sum();
        alone.max(gain(&self.able))
    }

    /// The attack of these, out of those that may.
    fn set(&self, of: impl Fn(usize) -> bool) -> Vec<bool> {
        let mut set = vec![false; self.mine.len()];
        self.able.iter().for_each(|i| set[*i] = of(*i));
        set
    }

    /// Changes one creature at a time as long as that helps.
    fn climb(&self, mut set: Vec<bool>, mut s: f32) -> (f32, Vec<bool>) {
        for _ in 0..self.able.len().min(8) {
            let mut step: Option<(f32, usize)> = None;
            let first = |i: usize, set: &[bool]| {
                let before = self.able.iter().take_while(|j| **j < i);
                let mut before = before.filter(|j| set[**j] == set[i]);
                before.all(|j| self.fighters[*j].like != self.fighters[i].like)
            };
            let each: Vec<usize> = self.able.iter().copied().filter(|i| first(*i, &set)).take(16).collect();
            for i in each {
                set[i] = !set[i];
                let t = self.score(&set);
                set[i] = !set[i];
                if t > s + 0.01 && step.is_none_or(|b| t > b.0) {
                    step = Some((t, i));
                }
            }
            let Some((t, i)) = step else { break };
            set[i] = !set[i];
            s = t;
        }
        (s, set)
    }

    /// Decides who attacks. Returns how good that is, too.
    fn plan(&self) -> (f32, Vec<ObjectId>) {
        let climb = |all: bool| {
            let set = self.set(|_| all);
            let s = self.score(&set);
            self.climb(set, s)
        };
        let (nobody, everybody) = (climb(false), climb(true));
        let (s, set) = if everybody.0 > nobody.0 { everybody } else { nobody };
        let chosen = (0..self.mine.len()).filter(|i| set[*i]);
        (s, chosen.map(|i| self.mine[i].id).collect())
    }

    /// How good the best attack is, looked for with less effort: from a good one before
    /// something changed.
    fn again(&self, before: &[ObjectId]) -> f32 {
        let like_before = self.set(|i| before.contains(&self.mine[i].id));
        let starts = [like_before, self.set(|_| false), self.set(|_| true)];
        let scored = starts.into_iter().map(|set| (self.score(&set), set));
        let best = scored.reduce(|a, b| if b.0 > a.0 { b } else { a });
        best.map_or(0.0, |(s, set)| self.climb(set, s).0)
    }
}

/// Whom to attack and with which creatures. `able` are those that may attack.
///
/// With several opponents it is the one where an attack gains most, and a gain
/// counts for more against somebody whose creatures are a large part of all. That
/// one is the greater danger, and whoever is weakest is not hit by everybody. If
/// all are the same, it is the next player.
pub fn plan_attack(e: &Eval, able: &[ObjectId], tricks: Option<&Tricks>) -> Option<(PlayerId, Vec<ObjectId>)> {
    let field = Field::new(e, e);
    let foe = pick_foe(&field, able)?;
    Some((foe, Attack::new(&field, able, foe, tricks).plan().1))
}

fn pick_foe(field: &Field, able: &[ObjectId]) -> Option<PlayerId> {
    let e = field.now;
    let foes: Vec<PlayerId> = e.opponents().map(|p| p.id).collect();
    let mut foe = *foes.first()?;
    if foes.len() > 1 {
        let board = |p: PlayerId| e.creatures(p).map(|c| e.permanent(c).max(0.0)).sum::<f32>();
        let all = foes.iter().map(|p| board(*p)).sum::<f32>().max(1.0);
        let mut most = f32::MIN;
        for p in foes {
            let worth = Attack::new(field, able, p, None).gain() * (1.0 + board(p) / all);
            if worth > most {
                (most, foe) = (worth, p);
            }
        }
    }
    Some(foe)
}

/// How good this turn's attack looks: how much better the best one is than none, and who
/// attacks then.
#[derive(Clone, Debug, Default)]
pub struct Prospects {
    pub gain: f32,
    who: Vec<ObjectId>,
}

/// Looks for the best attack if everything is as in `now` for this turn. `before` is what was
/// found without this change.
pub fn prospects(e: &Eval, now: &Eval, before: Option<&Prospects>) -> Prospects {
    let field = Field::new(e, now);
    let able = now.creatures(now.you).filter(|c| {
        let ready = !c.sick || c.now.has(&Keyword::Haste) || c.now.restricted(Restriction::AttacksWithHaste);
        let may = !c.now.has(&Keyword::Defender) || c.now.restricted(Restriction::IgnoresDefender);
        ready && may && !c.tapped && !c.now.restricted(Restriction::CantAttack)
    });
    let able: Vec<ObjectId> = able.map(|c| c.id).collect();
    let Some(foe) = pick_foe(&field, &able).filter(|_| !able.is_empty()) else {
        return Prospects::default();
    };
    let attack = Attack::new(&field, &able, foe, None);
    let (s, who) = match before {
        Some(b) => (attack.again(&b.who), vec![]),
        None => attack.plan(),
    };
    Prospects {
        gain: s - attack.score(&attack.set(|_| false)),
        who,
    }
}

/// Decides who blocks what, as `(blocker, attacker)` pairs.
pub fn plan_blocks(e: &Eval, tricks: Option<&Tricks>) -> Vec<(ObjectId, ObjectId)> {
    let life = |p: PlayerId| e.view.players[p.0 as usize].life;
    let on_me = e.view.combat.iter().filter(|a| match a.defender {
        Target::Player(p) => p == e.you,
        Target::Object(o) => (e.view.card(o)).is_some_and(|c| c.protector.unwrap_or(c.now.controller) == e.you),
    });
    let attackers: Vec<Fighter> = on_me
        .filter_map(|a| e.view.card(a.attacker))
        .map(|c| Fighter::new(e, c, None))
        .collect();
    let blockers: Vec<Fighter> = e
        .creatures(e.you)
        .filter(|c| !c.tapped)
        .map(|c| Fighter::new(e, c, None))
        .collect();
    let can = |b: &Fighter, a: &Fighter| can_block(e, b.id, a.id);
    let lives = Lives {
        attacker: life(e.view.active),
        defender: life(e.you),
    };
    let (mut at, _, _) = best_blocks(&attackers, &blockers, &can, lives);
    if let Some(tricks) = tricks {
        // For the attacker, if the best trick follows.
        let score = |at: &[Option<usize>]| {
            let with = |a: usize| (0..blockers.len()).filter(move |b| at[*b] == Some(a));
            if (0..attackers.len()).any(|a| attackers[a].menace && with(a).count() == 1) {
                return f32::MAX;
            }
            let lanes = attackers
                .iter()
                .enumerate()
                .map(|(a, f)| (f.clone(), with(a).map(|b| blockers[b].clone()).collect()));
            let now = outcome(&lanes.collect(), lives).score;
            now - SHARE * tricks.add(e.view.active, fights(&attackers, &blockers, at))
        };
        let mut top = score(&at);
        for _ in 0..blockers.len().min(6) {
            let mut step = None;
            for b in 0..blockers.len().min(12) {
                let old = at[b];
                let goals = (0..attackers.len())
                    .filter(|a| can(&blockers[b], &attackers[*a]))
                    .map(Some);
                for goal in goals.chain([None]).filter(|g| *g != old) {
                    at[b] = goal;
                    let s = score(&at);
                    if s < top - 0.05 {
                        (top, step) = (s, Some((b, goal)));
                    }
                }
                at[b] = old;
            }
            let Some((b, goal)) = step else { break };
            at[b] = goal;
        }
    }
    at.iter()
        .enumerate()
        .filter_map(|(b, a)| Some((blockers[b].id, attackers[(*a)?].id)))
        .collect()
}
