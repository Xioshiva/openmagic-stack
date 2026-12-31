//! A small model of combat: what happens if these attackers meet these
//! blockers, how a defender would block, and which attack pays off.

use crate::value::{life_value, Eval};
use rules_core::*;

/// Score for winning the game on the spot.
pub const WIN: f32 = 1000.0;

/// The parts of a creature that matter in a fight.
#[derive(Clone, Debug)]
pub struct Fighter {
    pub id: ObjectId,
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

/// A temporary change to one creature, to try out a combat trick.
#[derive(Clone, Debug, Default)]
pub struct Boost {
    pub power: i32,
    pub toughness: i32,
    pub keywords: Vec<Keyword>,
}

impl Fighter {
    pub fn new(e: &Eval, c: &CardView, boost: Option<&Boost>) -> Self {
        let has = |k: Keyword| c.now.has(&k) || boost.is_some_and(|b| b.keywords.contains(&k));
        let more = |f: fn(&Boost) -> i32| boost.map_or(0, f);
        let damage = if c.now.restricted(Restriction::NoCombatDamage) {
            0
        } else if c.now.restricted(Restriction::DamageByToughness) {
            c.now.tough() + more(|b| b.toughness)
        } else {
            c.now.pow() + more(|b| b.power)
        };
        Fighter {
            id: c.id,
            power: damage.max(0),
            left: c.now.tough() + more(|b| b.toughness) - c.damage as i32,
            double: has(Keyword::DoubleStrike),
            first: has(Keyword::FirstStrike) || has(Keyword::DoubleStrike),
            deathtouch: has(Keyword::Deathtouch),
            trample: has(Keyword::Trample),
            lifelink: has(Keyword::Lifelink),
            indestructible: has(Keyword::Indestructible),
            menace: has(Keyword::Menace),
            value: e.permanent(c),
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

/// How good a combat is for the attacker.
fn total(clashes: &[Clash], lives: Lives) -> f32 {
    let through: i32 = clashes.iter().map(|c| c.through).sum();
    let up: i32 = clashes.iter().map(|c| c.attacker_gains).sum();
    let down: i32 = clashes.iter().map(|c| c.defender_gains).sum();
    let trade: f32 = clashes.iter().map(|c| c.trade).sum();
    trade + life_value(lives.defender) - life_value(lives.defender - through + down) + life_value(lives.attacker + up)
        - life_value(lives.attacker)
}

/// Attackers with their blockers.
pub type Lanes = Vec<(Fighter, Vec<Fighter>)>;

/// Score for the attacker, and which creatures die.
pub fn outcome(lanes: &Lanes, lives: Lives) -> (f32, Vec<ObjectId>) {
    let mut dead = vec![];
    let clashes: Vec<Clash> = lanes
        .iter()
        .map(|(a, b)| clash(a, &b.iter().collect::<Vec<_>>(), &mut dead))
        .collect();
    (total(&clashes, lives), dead)
}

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
    let fight = |at: &[Option<usize>], a: usize, dead: &mut Vec<ObjectId>| {
        let who: Vec<&Fighter> = (0..blockers.len())
            .filter(|b| at[*b] == Some(a))
            .map(|b| &blockers[b])
            .collect();
        clash(&attackers[a], &who, dead)
    };
    let mut lanes: Vec<Clash> = (0..attackers.len()).map(|a| fight(&at, a, &mut vec![])).collect();
    let mut score = total(&lanes, lives);
    // Trying pairs finds double blocks, but costs too much on huge boards.
    let pairs = blockers.len() * blockers.len() * attackers.len() <= 600;
    for _ in 0..blockers.len() + 4 {
        let mut moves: Vec<Vec<(usize, Option<usize>)>> = vec![];
        for b in 0..blockers.len() {
            if at[b].is_some() {
                moves.push(vec![(b, None)]);
            }
            for a in (0..attackers.len()).filter(|a| able[b][*a] && at[b] != Some(*a)) {
                moves.push(vec![(b, Some(a))]);
                if pairs {
                    let partners = (b + 1..blockers.len()).filter(|c| able[*c][a] && at[*c] != Some(a));
                    moves.extend(partners.map(|c| vec![(b, Some(a)), (c, Some(a))]));
                }
            }
        }
        let mut best: Option<(f32, Vec<Option<usize>>, Vec<Clash>)> = None;
        for m in moves {
            let mut to = at.clone();
            let mut touched = vec![];
            for (b, a) in m {
                touched.extend(to[b]);
                touched.extend(a);
                to[b] = a;
            }
            let count = |a: usize| to.iter().filter(|x| **x == Some(a)).count();
            if touched.iter().any(|a| attackers[*a].menace && count(*a) == 1) {
                continue;
            }
            let mut l = lanes.clone();
            for a in touched {
                l[a] = fight(&to, a, &mut vec![]);
            }
            let s = total(&l, lives);
            if s < score - 0.05 && best.as_ref().is_none_or(|b| s < b.0) {
                best = Some((s, to, l));
            }
        }
        let Some((s, to, l)) = best else { break };
        (score, at, lanes) = (s, to, l);
    }
    let mut dead = vec![];
    for a in 0..attackers.len() {
        fight(&at, a, &mut dead);
    }
    (at, score, dead)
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

/// What the opponent's next attack would cost, if only `home` can block.
/// `gone` are creatures that died before that.
fn swing_back(e: &Eval, foe: PlayerId, gone: &[ObjectId], home: &[Fighter], lives: Lives) -> f32 {
    let theirs = e.creatures(foe).filter(|c| {
        !gone.contains(&c.id) && !c.now.has(&Keyword::Defender) && !c.now.restricted(Restriction::CantAttack)
    });
    let mut attackers: Vec<Fighter> = theirs.map(|c| Fighter::new(e, c, None)).collect();
    let can = |b: &Fighter, a: &Fighter| can_block(e, b.id, a.id);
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

/// Decides who attacks. `able` are the creatures that may attack.
pub fn plan_attack(e: &Eval, able: &[ObjectId], foe: PlayerId) -> Vec<ObjectId> {
    let me = e.you;
    let life = |p: PlayerId| e.view.players[p.0 as usize].life;
    let lives = Lives {
        attacker: life(me),
        defender: life(foe),
    };
    let mine: Vec<&CardView> = e.creatures(me).collect();
    let fighters: Vec<Fighter> = mine.iter().map(|c| Fighter::new(e, c, None)).collect();
    let blockers: Vec<Fighter> = e
        .creatures(foe)
        .filter(|c| !c.tapped)
        .map(|c| Fighter::new(e, c, None))
        .collect();
    let can = |b: &Fighter, a: &Fighter| can_block(e, b.id, a.id);
    let score = |set: &[bool]| -> f32 {
        let attackers: Vec<Fighter> = (0..mine.len())
            .filter(|i| set[*i])
            .map(|i| fighters[i].clone())
            .collect();
        let (_, now, dead) = best_blocks(&attackers, &blockers, &can, lives);
        if now > WIN / 2.0 {
            return now;
        }
        let home: Vec<Fighter> = (0..mine.len())
            .filter(|i| {
                let c = mine[*i];
                !dead.contains(&c.id) && !c.tapped && (!set[*i] || c.now.has(&Keyword::Vigilance))
            })
            .map(|i| fighters[i].clone())
            .collect();
        let back = swing_back(
            e,
            foe,
            &dead,
            &home,
            Lives {
                attacker: lives.defender,
                defender: lives.attacker,
            },
        );
        // Attacking a little too often beats waiting forever.
        now - 0.6 * back + 0.1 * attackers.len() as f32
    };
    let choosable: Vec<usize> = (0..mine.len()).filter(|i| able.contains(&mine[*i].id)).collect();
    let mut best: (f32, Vec<bool>) = (f32::MIN, vec![]);
    // Climb from "nobody" and from "everybody", changing one creature at a time.
    for start in [false, true] {
        let mut set = vec![false; mine.len()];
        for &i in &choosable {
            set[i] = start;
        }
        let mut s = score(&set);
        for _ in 0..choosable.len().min(8) {
            let mut step: Option<(f32, usize)> = None;
            for &i in choosable.iter().take(16) {
                set[i] = !set[i];
                let t = score(&set);
                set[i] = !set[i];
                if t > s + 0.01 && step.is_none_or(|b| t > b.0) {
                    step = Some((t, i));
                }
            }
            let Some((t, i)) = step else { break };
            set[i] = !set[i];
            s = t;
        }
        if s > best.0 {
            best = (s, set);
        }
    }
    (0..mine.len()).filter(|i| best.1[*i]).map(|i| mine[i].id).collect()
}

/// Decides who blocks what, as `(blocker, attacker)` pairs.
pub fn plan_blocks(e: &Eval) -> Vec<(ObjectId, ObjectId)> {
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
    let (at, _, _) = best_blocks(&attackers, &blockers, &can, lives);
    at.iter()
        .enumerate()
        .filter_map(|(b, a)| Some((blockers[b].id, attackers[(*a)?].id)))
        .collect()
}
