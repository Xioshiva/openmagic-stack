//! Combat: attackers, blockers and combat damage (rules 508 to 510).

use crate::card::*;
use crate::damage::DamageSpec;
use crate::decision::*;
use crate::event::Event;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attacker {
    pub id: ObjectId,
    pub defender: Target,
    /// The defending player, also after an attacked planeswalker left (rule 506.4c).
    pub defending: PlayerId,
    pub blockers: Vec<ObjectId>,
    /// Stays true even if every blocker leaves (rule 509.1h).
    pub blocked: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Combat {
    pub attackers: Vec<Attacker>,
    /// Whether anything attacked, even if it is gone now (rule 508.8).
    pub(crate) attacked: bool,
    /// Who had first or double strike when the first damage step began.
    pub(crate) struck_first: Vec<ObjectId>,
}

/// Damage being assigned; it is all dealt together at the end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct DamageTask {
    /// Attackers that have not been handled.
    attackers: Vec<ObjectId>,
    /// The split of the current attacker: blockers left, damage left, and
    /// whether each blocker must get lethal damage because of trample.
    split: Option<Split>,
    assigned: Vec<DamageSpec>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Split {
    /// `None` means the amount that tramples over has not been chosen yet.
    over: Option<u32>,
    blockers: Vec<ObjectId>,
    remaining: u32,
}

impl Game {
    pub(crate) fn remove_from_combat(&mut self, id: ObjectId) {
        if let Some(c) = &mut self.combat {
            c.attackers.retain(|a| a.id != id);
            for a in &mut c.attackers {
                a.blockers.retain(|b| *b != id);
            }
        }
    }

    // ---- Attackers ----

    fn can_attack(&self, id: ObjectId) -> bool {
        let (o, c) = (&self.objects[&id], &self.cache[&id]);
        c.is_creature()
            && c.controller == self.active
            && !o.tapped
            && (!o.sick || c.has(&Keyword::Haste))
            && !c.has(&Keyword::Defender)
            && !c.restricted(Restriction::CantAttack)
    }

    fn defenders(&self) -> Vec<Target> {
        let mut out: Vec<Target> = self
            .apnap()
            .into_iter()
            .filter(|p| *p != self.active)
            .map(Target::Player)
            .collect();
        for &id in &self.battlefield {
            let c = &self.cache[&id];
            if c.is(CardType::Planeswalker) && c.controller != self.active {
                out.push(Target::Object(id));
            }
        }
        out
    }

    pub(crate) fn declare_attackers(&mut self, answer: Option<Choice>) {
        let done = answer == Some(Choice::Done);
        let defending = match &answer {
            Some(Choice::Attack { defender, .. }) => self.defending_player(*defender),
            _ => None,
        };
        if let (Some(Choice::Attack { attacker, defender }), Some(defending), Some(c)) =
            (&answer, defending, &mut self.combat)
        {
            c.attackers.push(Attacker {
                id: *attacker,
                defender: *defender,
                defending,
                blockers: vec![],
                blocked: false,
            });
        }
        let declared: Vec<ObjectId> = self.combat.iter().flat_map(|c| &c.attackers).map(|a| a.id).collect();
        let free: Vec<ObjectId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|id| !declared.contains(id) && self.can_attack(*id))
            .collect();
        if !done && !free.is_empty() {
            let defenders = self.defenders();
            let mut options = vec![];
            // Creatures that must attack come before "done" is allowed.
            if !free.iter().any(|id| self.cache[id].restricted(Restriction::MustAttack)) {
                options.push(Choice::Done);
            }
            for &attacker in &free {
                options.extend(defenders.iter().map(|&defender| Choice::Attack { attacker, defender }));
            }
            self.ask(self.active, DecisionKind::DeclareAttackers, options, Task::Attackers);
            return;
        }
        let attackers = self.combat.as_ref().map_or(vec![], |c| c.attackers.clone());
        if let Some(c) = &mut self.combat {
            c.attacked = !attackers.is_empty();
        }
        for a in &attackers {
            if !self.cache[&a.id].has(&Keyword::Vigilance) {
                self.tap(a.id);
            }
        }
        for a in &attackers {
            self.emit(Event::Attacked {
                attacker: a.id,
                defender: a.defender,
            });
        }
    }

    // ---- Blockers ----

    fn defending_player(&self, t: Target) -> Option<PlayerId> {
        match t {
            Target::Player(p) => Some(p),
            Target::Object(o) => self.cache.get(&o).map(|c| c.controller),
        }
    }

    fn can_block(&self, blocker: ObjectId, attacker: ObjectId) -> bool {
        let (b, a) = (&self.cache[&blocker], &self.cache[&attacker]);
        b.is_creature()
            && !self.objects[&blocker].tapped
            && !b.restricted(Restriction::CantBlock)
            && !a.restricted(Restriction::CantBeBlocked)
            && (!a.has(&Keyword::Flying) || b.has(&Keyword::Flying) || b.has(&Keyword::Reach))
            && !self.protected(attacker, blocker)
    }

    pub(crate) fn declare_blockers(&mut self, mut players: Vec<PlayerId>, answer: Option<Choice>) {
        if let (Some(Choice::Block { blocker, attacker }), Some(c)) = (&answer, &mut self.combat) {
            if let Some(a) = c.attackers.iter_mut().find(|a| a.id == *attacker) {
                a.blockers.push(*blocker);
            }
        }
        if answer == Some(Choice::Done) {
            players.remove(0);
        }
        let attackers = self.combat.as_ref().map_or(vec![], |c| c.attackers.clone());
        while let Some(&p) = players.first() {
            let blocking = |id: &ObjectId| attackers.iter().any(|a| a.blockers.contains(id));
            let free: Vec<ObjectId> = self.controlled_by(p).filter(|id| !blocking(id)).collect();
            let mine: Vec<&Attacker> = attackers.iter().filter(|a| a.defending == p).collect();
            let able =
                |a: &Attacker| -> Vec<ObjectId> { free.iter().copied().filter(|b| self.can_block(*b, a.id)).collect() };
            let menace = |a: &Attacker| self.cache[&a.id].has(&Keyword::Menace);
            // A lone blocker on a menace attacker has to get company first.
            let unfinished = mine.iter().find(|a| menace(a) && a.blockers.len() == 1);
            let mut options = vec![];
            if let Some(a) = unfinished {
                options.extend(able(a).into_iter().map(|blocker| Choice::Block {
                    blocker,
                    attacker: a.id,
                }));
            } else {
                options.push(Choice::Done);
                for a in &mine {
                    let able = able(a);
                    if menace(a) && a.blockers.is_empty() && able.len() < 2 {
                        continue;
                    }
                    options.extend(able.into_iter().map(|blocker| Choice::Block {
                        blocker,
                        attacker: a.id,
                    }));
                }
            }
            if options.len() > 1 || unfinished.is_some() {
                self.ask(p, DecisionKind::DeclareBlockers, options, Task::Blockers(players));
                return;
            }
            players.remove(0);
        }
        let mut events = vec![];
        if let Some(c) = &mut self.combat {
            for a in c.attackers.iter_mut().filter(|a| !a.blockers.is_empty()) {
                a.blocked = true;
                events.extend(a.blockers.iter().map(|b| Event::Blocked {
                    blocker: *b,
                    attacker: a.id,
                }));
                events.push(Event::BecameBlocked { attacker: a.id });
            }
        }
        for e in events {
            self.emit(e);
        }
    }

    // ---- Damage ----

    fn fighters(&self) -> Vec<ObjectId> {
        let c = self.combat.iter().flat_map(|c| &c.attackers);
        c.flat_map(|a| std::iter::once(a.id).chain(a.blockers.iter().copied()))
            .collect()
    }

    fn strikes_first(&self, id: ObjectId) -> bool {
        let c = &self.cache[&id];
        c.has(&Keyword::FirstStrike) || c.has(&Keyword::DoubleStrike)
    }

    pub(crate) fn has_first_strikers(&self) -> bool {
        self.fighters().into_iter().any(|id| self.strikes_first(id))
    }

    pub(crate) fn start_combat_damage(&mut self, first: bool) {
        let mut dealing = self.fighters();
        if first {
            dealing.retain(|id| self.strikes_first(*id));
            self.combat.as_mut().unwrap().struck_first = dealing.clone();
        } else {
            // Rule 510.4: everyone who has not hit yet, and double strikers.
            let before = &self.combat.as_ref().unwrap().struck_first;
            dealing.retain(|id| !before.contains(id) || self.cache[id].has(&Keyword::DoubleStrike));
        }
        let mut task = DamageTask {
            attackers: vec![],
            split: None,
            assigned: vec![],
        };
        for a in &self.combat.as_ref().unwrap().attackers {
            if dealing.contains(&a.id) {
                task.attackers.push(a.id);
            }
            for &b in a.blockers.iter().filter(|b| dealing.contains(b)) {
                task.assigned.push(self.hit(b, Target::Object(a.id), self.power(b)));
            }
        }
        self.agenda.push(Task::Damage(task));
    }

    fn power(&self, id: ObjectId) -> u32 {
        self.cache[&id].pow().max(0) as u32
    }

    fn hit(&self, source: ObjectId, target: Target, amount: u32) -> DamageSpec {
        DamageSpec {
            source,
            target,
            amount,
            combat: true,
        }
    }

    /// Lethal damage for a blocker, counting what is already marked and
    /// assigned (rule 702.19b).
    fn lethal(&self, attacker: ObjectId, blocker: ObjectId, assigned: &[DamageSpec]) -> u32 {
        let c = &self.cache[&blocker];
        let already: u32 = self.objects[&blocker].damage
            + assigned
                .iter()
                .filter(|d| d.target == Target::Object(blocker))
                .map(|d| d.amount)
                .sum::<u32>();
        let need = (c.tough() - already as i32).max(0) as u32;
        if self.cache[&attacker].has(&Keyword::Deathtouch) {
            need.min(1)
        } else {
            need
        }
    }

    pub(crate) fn combat_damage(&mut self, mut t: DamageTask, answer: Option<Choice>) {
        let mut answer = match answer {
            Some(Choice::Number(n)) => Some(n),
            _ => None,
        };
        while let Some(&id) = t.attackers.first() {
            let a = self
                .combat
                .as_ref()
                .unwrap()
                .attackers
                .iter()
                .find(|a| a.id == id)
                .unwrap()
                .clone();
            // An attacked planeswalker may have left (rule 506.4c).
            let defender = match a.defender {
                Target::Object(o)
                    if !self
                        .cache
                        .get(&o)
                        .is_some_and(|c| c.is(CardType::Planeswalker) && c.controller == a.defending) =>
                {
                    None
                }
                d => Some(d),
            };
            let trample = self.cache[&id].has(&Keyword::Trample);
            if !a.blocked || (a.blockers.is_empty() && trample) {
                if let Some(d) = defender {
                    t.assigned.push(self.hit(id, d, self.power(id)));
                }
                t.attackers.remove(0);
                continue;
            }
            if a.blockers.is_empty() {
                t.attackers.remove(0);
                continue;
            }
            let mut s = t.split.take().unwrap_or(Split {
                over: None,
                blockers: a.blockers.clone(),
                remaining: self.power(id),
            });
            let Some(over) = s.over else {
                // First: how much goes over the blockers.
                let need: u32 = a.blockers.iter().map(|b| self.lethal(id, *b, &t.assigned)).sum();
                let most = if trample && defender.is_some() {
                    s.remaining.saturating_sub(need)
                } else {
                    0
                };
                match answer.take() {
                    None if most > 0 => {
                        let kind = DecisionKind::AssignDamage {
                            attacker: id,
                            to: defender.unwrap(),
                            remaining: s.remaining,
                        };
                        let options = (0..=most).rev().map(Choice::Number).collect();
                        t.split = Some(s);
                        self.ask(self.active, kind, options, Task::Damage(t));
                        return;
                    }
                    n => {
                        let n = n.unwrap_or(0);
                        if let (Some(d), true) = (defender, n > 0) {
                            t.assigned.push(self.hit(id, d, n));
                        }
                        s.remaining -= n;
                        s.over = Some(n);
                        t.split = Some(s);
                    }
                }
                continue;
            };
            let b = s.blockers[0];
            // If anything tramples over, every blocker needs lethal damage.
            let low = |b: ObjectId| if over > 0 { self.lethal(id, b, &t.assigned) } else { 0 };
            let n = if s.blockers.len() == 1 {
                s.remaining
            } else if let Some(n) = answer.take() {
                n
            } else {
                let others: u32 = s.blockers[1..].iter().map(|b| low(*b)).sum();
                let (min, max) = (low(b), s.remaining - others);
                if min == max {
                    min
                } else {
                    let kind = DecisionKind::AssignDamage {
                        attacker: id,
                        to: Target::Object(b),
                        remaining: s.remaining,
                    };
                    // Lethal damage is the usual choice, so it comes first.
                    let usual = self.lethal(id, b, &t.assigned).clamp(min, max);
                    let mut options = vec![Choice::Number(usual)];
                    options.extend((min..=max).filter(|n| *n != usual).map(Choice::Number));
                    t.split = Some(s);
                    self.ask(self.active, kind, options, Task::Damage(t));
                    return;
                }
            };
            t.assigned.push(self.hit(id, Target::Object(b), n));
            s.remaining -= n;
            s.blockers.remove(0);
            if s.blockers.is_empty() {
                t.attackers.remove(0);
            } else {
                t.split = Some(s);
            }
        }
        self.deal_damage(t.assigned);
    }
}
