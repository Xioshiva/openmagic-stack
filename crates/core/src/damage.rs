//! Dealing damage (rule 120).

use crate::card::*;
use crate::chars::*;
use crate::decision::*;
use crate::event::Event;
use crate::game::{Game, Task};
use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DamageSpec {
    pub source: ObjectId,
    pub target: Target,
    pub amount: u32,
    pub combat: bool,
}

/// Damage on its way: replacement and prevention effects still have to apply.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct DamageEvent {
    specs: Vec<DamageSpec>,
    /// Entries before this one are settled.
    at: usize,
    /// Effects that had their one chance on the current entry (rule 614.5).
    used: Vec<Changer>,
    /// What lost a shield counter for all of it.
    #[serde(default)]
    shielded: Vec<Target>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Changer {
    /// `ChangeDamage` ability of a permanent, by index.
    Ability(ObjectId, usize),
    /// Prevention shield, by index.
    Shield(usize),
    /// Shield counter on what the damage is for (rule 122.1c).
    ShieldCounter,
}

impl Look<'_> {
    pub(crate) fn hits(&self, to: DamageTo, target: Target, you: PlayerId) -> bool {
        let is = |t| target.object().and_then(|o| self.chars(o)).is_some_and(|c| c.is(t));
        match to {
            DamageTo::Anything => true,
            DamageTo::Player | DamageTo::PlayerOrBattle => target.player().is_some(),
            DamageTo::You => target.player() == Some(you),
            DamageTo::Opponent => target.player().is_some_and(|p| p != you),
            DamageTo::PlayerOrPlaneswalker => target.player().is_some() || is(CardType::Planeswalker),
            DamageTo::Creature => is(CardType::Creature),
        }
    }
}

impl Game {
    /// Deals all of this damage at the same time, before anything else happens.
    pub(crate) fn deal_damage(&mut self, specs: Vec<DamageSpec>) {
        self.agenda.push(Task::DealDamage(DamageEvent {
            specs,
            at: 0,
            used: vec![],
            shielded: vec![],
        }));
    }

    /// Applies replacement and prevention effects (rule 616.1), then deals.
    pub(crate) fn run_damage(&mut self, mut e: DamageEvent, answer: Option<Choice>) {
        let mut pick = match answer {
            Some(Choice::Replacement { index, .. }) => Some(index),
            _ => None,
        };
        while let Some(&d) = e.specs.get(e.at) {
            let affected = match d.target {
                Target::Player(p) => (!self.player(p).lost).then_some(p),
                Target::Object(o) => self
                    .cache
                    .get(&o)
                    .filter(|c| c.is_creature() || c.is(CardType::Planeswalker))
                    .map(|c| c.controller),
            };
            // Damage of 0 is no damage and cannot be increased (rule 120.8, 614.7a).
            let Some(affected) = affected.filter(|_| d.amount > 0) else {
                e.specs[e.at].amount = 0;
                e.at += 1;
                e.used.clear();
                continue;
            };
            let protected = match d.target {
                Target::Object(o) => self.protected(o, d.source),
                Target::Player(p) => self.look().player_protected(p, d.source),
            };
            let stoppable = !self.cannot_be_prevented(d.source);
            if stoppable && (protected || (d.combat && self.prevent_combat_damage)) {
                self.events.push(Event::DamagePrevented {
                    to: d.target,
                    amount: d.amount,
                });
                e.specs[e.at].amount = 0;
                continue;
            }
            let open = self.changers(&d, &e);
            if open.is_empty() {
                e.at += 1;
                e.used.clear();
                continue;
            }
            let index = match pick.take() {
                Some(i) => i,
                None if self.order_matters(&open) => {
                    let options = open
                        .iter()
                        .enumerate()
                        .map(|(index, c)| {
                            let source = match c {
                                Changer::Ability(id, _) => *id,
                                Changer::Shield(i) => self.shields[*i].source,
                                Changer::ShieldCounter => d.target.object().unwrap_or(d.source),
                            };
                            Choice::Replacement { source, index }
                        })
                        .collect();
                    self.ask(
                        affected,
                        DecisionKind::OrderReplacements { damage: d },
                        options,
                        Task::DealDamage(e),
                    );
                    return;
                }
                None => 0,
            };
            let changer = open[index];
            e.used.push(changer);
            let amount = &mut e.specs[e.at].amount;
            match changer {
                Changer::Ability(id, i) => {
                    if let Ability::ChangeDamage { times, plus, .. } = &*self.actor(id).abilities[i] {
                        *amount = amount.saturating_mul(*times).saturating_add(*plus);
                    }
                }
                Changer::ShieldCounter => {
                    // One counter stops everything that is dealt at the same
                    // time, but not what cannot be prevented (rule 615.12).
                    e.shielded.push(d.target);
                    for d in e.specs.iter_mut().filter(|x| x.target == d.target && x.amount > 0) {
                        if self.cannot_be_prevented(d.source) {
                            continue;
                        }
                        self.events.push(Event::DamagePrevented {
                            to: d.target,
                            amount: d.amount,
                        });
                        d.amount = 0;
                    }
                    if let Some(id) = d.target.object() {
                        self.remove_counters(id, counters::SHIELD, 1);
                    }
                }
                Changer::Shield(i) => {
                    let s = &mut self.shields[i];
                    let n = s.amount.min(*amount);
                    s.amount -= n;
                    *amount -= n;
                    self.events.push(Event::DamagePrevented {
                        to: d.target,
                        amount: n,
                    });
                }
            }
        }
        e.specs.retain(|d| d.amount > 0);
        self.finish_damage(e.specs);
    }

    /// Effects that can still change this damage.
    fn changers(&self, d: &DamageSpec, e: &DamageEvent) -> Vec<Changer> {
        let look = self.look();
        let mut out = vec![];
        for (id, c) in self.acting() {
            for (i, a) in c.abilities.iter().enumerate() {
                let Ability::ChangeDamage { from, to, .. } = &**a else {
                    continue;
                };
                let pov = Pov::new(c.controller, id);
                if look.hits(*to, d.target, c.controller) && look.matches(d.source, from, pov) {
                    out.push(Changer::Ability(id, i));
                }
            }
        }
        let shields = self
            .shields
            .iter()
            .enumerate()
            .filter(|(_, s)| s.to == d.target && s.amount > 0);
        if !self.cannot_be_prevented(d.source) {
            out.extend(shields.map(|(i, _)| Changer::Shield(i)));
        }
        let guarded = |id: ObjectId| self.has_counter(id, counters::SHIELD) && !e.shielded.contains(&d.target);
        if d.target.object().is_some_and(guarded) {
            out.push(Changer::ShieldCounter);
        }
        out.retain(|c| !e.used.contains(c));
        out
    }

    /// Effects of one kind give the same result in any order.
    fn order_matters(&self, open: &[Changer]) -> bool {
        let kind = |c: &Changer| match c {
            Changer::Shield(_) => 0,
            Changer::ShieldCounter => 4,
            Changer::Ability(id, i) => match &*self.actor(*id).abilities[*i] {
                Ability::ChangeDamage { plus: 0, .. } => 1,
                Ability::ChangeDamage { times: 1, .. } => 2,
                _ => 3,
            },
        };
        let first = kind(&open[0]);
        open.len() > 1 && (first == 3 || open.iter().any(|c| kind(c) != first))
    }

    /// How much more than lethal damage each permanent is dealt (rule 120.10).
    fn excess(&self, dealt: &[DamageSpec]) -> Vec<(Target, u32)> {
        let mut out = vec![];
        for (id, c) in self.cache.iter() {
            let to: Vec<_> = dealt.iter().filter(|d| d.target == Target::Object(*id)).collect();
            if to.is_empty() {
                continue;
            }
            let total: u32 = to.iter().map(|d| d.amount).sum();
            let deadly = |d: &DamageSpec| self.look().chars(d.source).is_some_and(|c| c.has(&Keyword::Deathtouch));
            let mut over = vec![];
            if c.is_creature() {
                let left = (c.tough() - self.objects[id].damage as i32).max(0) as u32;
                let lethal = if to.iter().any(|d| deadly(d)) {
                    left.min(1)
                } else {
                    left
                };
                over.push(total.saturating_sub(lethal));
            }
            if c.is(CardType::Planeswalker) {
                let loyalty = self.objects[id].counters.get(counters::LOYALTY).copied();
                over.push(total.saturating_sub(loyalty.unwrap_or(0)));
            }
            if let Some(n) = over.into_iter().max().filter(|n| *n > 0) {
                out.push((Target::Object(*id), n));
            }
        }
        out
    }

    fn finish_damage(&mut self, dealt: Vec<DamageSpec>) {
        let amounts: Vec<_> = dealt.iter().map(|d| (d.target, d.amount)).collect();
        let excess = self.excess(&dealt);
        self.set_damaged(&amounts, excess.clone());
        // Results first, for everything, then what they trigger.
        let mut lost = vec![0; dealt.len()];
        for (at, d) in dealt.iter().enumerate() {
            let source = self.look().chars(d.source).cloned();
            let has = |k: Keyword| source.as_ref().is_some_and(|c| c.has(&k));
            match d.target {
                Target::Player(p) => {
                    if has(Keyword::Infect) {
                        self.give_counters(p, counters::POISON, d.amount);
                    } else if !self.has_rule(p, &PlayerRule::CantLoseLife) {
                        let life = self.player(p).life;
                        let mut left = life - d.amount as i32;
                        if life > 0 && self.has_rule(p, &PlayerRule::SurviveDamage) {
                            left = left.max(1);
                        }
                        lost[at] = (life - left) as u32;
                        self.players[p.0 as usize].life = left;
                    }
                    if d.combat {
                        let toxic = source.iter().flat_map(|c| &c.keywords).map(|k| match k {
                            Keyword::Toxic(n) => *n,
                            _ => 0,
                        });
                        self.give_counters(p, counters::POISON, toxic.sum());
                        let commander = self.look().object(d.source).and_then(|o| o.commander);
                        if let Some(c) = commander {
                            self.commanders[c as usize].damage[p.0 as usize] += d.amount;
                        }
                    }
                }
                Target::Object(o) => {
                    let (creature, walker) = {
                        let c = &self.cache[&o];
                        (c.is_creature(), c.is(CardType::Planeswalker))
                    };
                    if walker {
                        self.remove_counters(o, counters::LOYALTY, d.amount);
                    }
                    if creature && (has(Keyword::Wither) || has(Keyword::Infect)) {
                        let by = source.as_ref().map_or(PlayerId(0), |c| c.controller);
                        self.add_counters(o, counters::MINUS_ONE, d.amount, by);
                        self.objects.get_mut(&o).unwrap().deathtouched |= has(Keyword::Deathtouch);
                    } else if creature {
                        let obj = self.objects.get_mut(&o).unwrap();
                        obj.damage += d.amount;
                        obj.deathtouched |= has(Keyword::Deathtouch);
                    }
                }
            }
        }
        self.dirty = true;
        self.begin_batch();
        for (at, (d, amount)) in dealt.iter().zip(lost).enumerate() {
            // Once for everything that hit the same permanent.
            let last = !dealt[at + 1..].iter().any(|x| x.target == d.target);
            let over = excess.iter().find(|(t, _)| last && *t == d.target);
            self.emit(Event::Damage {
                source: d.source,
                to: d.target,
                amount: d.amount,
                combat: d.combat,
                excess: over.map_or(0, |(_, n)| *n),
            });
            if let (Target::Player(player), true) = (d.target, amount > 0) {
                self.emit(Event::LifeLost { player, amount });
            }
            // Lifelink is part of the damage event (rule 702.15e).
            let look = self.look();
            let link = look.chars(d.source).is_some_and(|c| c.has(&Keyword::Lifelink));
            if let (true, Some(p)) = (link, look.controller(d.source)) {
                self.gain_life(p, d.amount);
            }
        }
    }
}
