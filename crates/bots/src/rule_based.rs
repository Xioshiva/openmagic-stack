//! A player that follows sensible rules of thumb. It looks at the
//! [`PlayerView`] and the public card definitions, and nothing else.

use crate::combat::{self, WIN};
use crate::value::{mana_value, Eval};
use crate::Agent;
use rules_core::*;
use std::sync::Arc;

/// Plays lands on curve, casts what is worth most for its mana, attacks and
/// blocks by working out the fights, and keeps tricks and counterspells for
/// the right moment. The same view always gets the same answer.
pub struct RuleBot {
    db: Arc<CardDb>,
    /// What it is casting or activating, chosen when it had priority.
    doing: Option<Plan>,
    /// Attacks or blocks still to declare, with the turn they were planned in.
    attacks: Option<(u32, Vec<ObjectId>)>,
    blocks: Option<(u32, Vec<(ObjectId, ObjectId)>)>,
    /// Abilities used this turn, so that free ones do not go on forever.
    used: (u32, Vec<(ObjectId, usize)>),
}

/// Choices for a spell or ability that is about to be announced.
#[derive(Clone, Debug, Default)]
struct Plan {
    value: f32,
    modes: Vec<usize>,
    x: u32,
    kicked: bool,
    /// Per target entry, counted across all chosen modes.
    targets: Vec<Vec<Target>>,
}

/// When something is best used.
#[derive(Clone, Copy, PartialEq, Debug)]
enum When {
    /// In the first main phase.
    Early,
    /// After combat, or at once if nobody can attack.
    AfterCombat,
    /// Any main phase of its own, or the opponent's attack or end step.
    Removal,
    /// Once blockers are declared.
    Combat,
    /// The end of the opponent's turn.
    LastMoment,
    /// In answer to a spell.
    Answer,
}

struct Candidate {
    option: usize,
    plan: Plan,
    mana: u32,
    when: When,
    /// Only one use of each object fits in a turn's plan.
    object: ObjectId,
}

impl RuleBot {
    pub fn new(db: Arc<CardDb>) -> Self {
        RuleBot {
            db,
            doing: None,
            attacks: None,
            blocks: None,
            used: (0, vec![]),
        }
    }

    // ---- Priority ----

    fn priority(&mut self, view: &PlayerView, options: &[Choice]) -> usize {
        self.doing = None;
        let pass = find(options, &Choice::Pass).unwrap_or(0);
        let db = self.db.clone();
        let e = Eval::new(view, &db, view.viewer);
        if self.used.0 != view.turn {
            self.used = (view.turn, vec![]);
        }
        if view.stack.is_empty() {
            if let Some(land) = self.best_land(&e, options) {
                return land;
            }
        }
        let mana = available_mana(view);
        let mut all: Vec<Candidate> = (0..options.len())
            .filter_map(|i| self.candidate(&e, i, &options[i], mana))
            .collect();
        // Winning now beats every plan.
        if let Some(i) = all.iter().position(|c| c.plan.value > WIN / 2.0) {
            return self.go(all.swap_remove(i), options);
        }
        let mine = view.active == view.viewer;
        if let Some(top) = view.stack.last() {
            if top.controller == view.viewer {
                return pass;
            }
            all.retain(|c| c.when == When::Answer && c.plan.value > 0.0);
        } else if mine && view.step.is_main() {
            let main1 = view.step == Step::PrecombatMain;
            let can_attack = e.creatures(e.you).any(|c| !c.tapped && !c.sick);
            all.retain(|c| c.plan.value > 0.0);
            all = best_set(all, mana);
            all.retain(|c| match c.when {
                When::Early | When::Removal => true,
                When::AfterCombat => !main1 || !can_attack,
                _ => false,
            });
            // Clear the way first, then build.
            if all.iter().any(|c| c.when == When::Removal) {
                all.retain(|c| c.when == When::Removal);
            }
        } else {
            let blocked = matches!(view.step, Step::DeclareBlockers | Step::FirstStrikeDamage);
            all.retain(|c| {
                c.plan.value > 0.0
                    && match c.when {
                        When::Combat => blocked,
                        When::Removal => !mine && matches!(view.step, Step::DeclareAttackers | Step::End),
                        When::LastMoment => !mine && view.step == Step::End,
                        _ => false,
                    }
            });
        }
        let best = all.into_iter().max_by(|a, b| a.plan.value.total_cmp(&b.plan.value));
        match best {
            Some(c) => self.go(c, options),
            None => pass,
        }
    }

    fn go(&mut self, c: Candidate, options: &[Choice]) -> usize {
        if let Choice::Activate { object, ability } = options[c.option] {
            self.used.1.push((object, ability));
        }
        self.doing = Some(c.plan);
        c.option
    }

    fn candidate(&self, e: &Eval, option: usize, choice: &Choice, mana: u32) -> Option<Candidate> {
        match choice {
            Choice::Cast(o) => {
                let card = e.view.card(*o)?;
                let def = e.db.card(card.card).clone();
                let e = e.with_source(Some(card));
                let free = e.view.may_play.iter().filter(|x| x.0 == *o).map(|x| x.1).max();
                let cost = match (free, card.zone) {
                    (Some(true), _) => Some(ManaCost::default()),
                    (None, Zone::Graveyard) => def.flashback.clone(),
                    (None, Zone::Command) => {
                        let casts = e.view.me().commanders.iter().find(|c| c.object == Some(*o));
                        let tax = ManaCost::generic(2 * casts.map_or(0, |c| c.casts));
                        def.cost.as_ref().map(|c| c.plus(&tax))
                    }
                    _ => def.cost.clone(),
                }
                .unwrap_or_default();
                let mut plan = match (&def.spell, &def.enchant) {
                    (Some(body), _) => self.plan(&e, body, &cost, def.kicker.as_ref(), mana),
                    (None, Some(what)) => aura_plan(&e, &def, what),
                    _ => Plan {
                        value: e.card(&def),
                        ..Plan::default()
                    },
                };
                plan.value += e.extra_costs(&def.additional_costs);
                let instant = def.is(CardType::Instant) || def.keywords.contains(&Keyword::Flash);
                let when = match &def.spell {
                    Some(b) => spell_timing(b, instant),
                    None if def.keywords.contains(&Keyword::Haste) || improves_team(&def) => When::Early,
                    None if def.enchant.is_some() => When::Early,
                    None => When::AfterCombat,
                };
                if def.spell.is_some() && plan.value < WIN / 2.0 {
                    // A card is worth something, so do not waste it on a trifle.
                    let price = 1.2 + 0.4 * cost.with_x(plan.x).mana_value() as f32;
                    let crowded = e.view.hand.len() >= 7;
                    plan.value -= if crowded { 0.5 * price } else { price };
                }
                if when == When::Answer && e.view.stack.is_empty() {
                    plan.value = 2.5; // Worth keeping mana for.
                }
                let kick = def.kicker.iter().filter(|_| plan.kicked).map(|k| k.mana_value());
                Some(Candidate {
                    option,
                    mana: cost.with_x(plan.x).mana_value() + kick.sum::<u32>(),
                    plan,
                    when,
                    object: *o,
                })
            }
            Choice::Activate { object, ability } => {
                let card = e.view.card(*object)?;
                let a = card.now.abilities.get(*ability)?;
                let Ability::Activated(a) = &**a else { return None };
                if a.is_mana_ability() || self.used.1.iter().filter(|u| **u == (*object, *ability)).count() >= 5 {
                    return None;
                }
                let e = e.with_source(Some(card));
                let cost = a.mana_cost();
                let mut plan = self.plan(&e, &a.body, &cost, None, mana);
                plan.value += e.extra_costs(&a.cost) - 0.2;
                let slow = a.sorcery_speed || a.is_loyalty();
                Some(Candidate {
                    option,
                    mana: cost.with_x(plan.x).mana_value(),
                    when: spell_timing(&a.body, !slow),
                    plan,
                    object: *object,
                })
            }
            _ => None,
        }
    }

    /// The best modes, X and targets for a body, and what they are worth.
    fn plan(&self, e: &Eval, body: &Body, cost: &ManaCost, kicker: Option<&ManaCost>, mana: u32) -> Plan {
        let base = cost.with_x(0).mana_value();
        let kicked = kicker.is_some_and(|k| base + k.mana_value() <= mana);
        let most = mana.saturating_sub(base).checked_div(cost.x).unwrap_or(0);
        let mut best = Plan {
            value: f32::MIN,
            ..Plan::default()
        };
        for x in 0..=most {
            let mut e = e.clone();
            (e.x, e.kicked) = (x, kicked);
            let mut p = Plan {
                x,
                kicked,
                ..Plan::default()
            };
            if body.modes.is_empty() {
                (p.value, p.targets) = pick_targets(&e, &body.targets, &body.effects);
            } else {
                let mut modes: Vec<(usize, f32, Vec<Vec<Target>>)> = body
                    .modes
                    .iter()
                    .enumerate()
                    .map(|(i, m)| {
                        let (v, t) = pick_targets(&e, &m.targets, &m.effects);
                        (i, v, t)
                    })
                    .collect();
                modes.sort_by(|a, b| b.1.total_cmp(&a.1));
                modes.truncate(body.choose as usize);
                modes.sort_by_key(|m| m.0); // The engine asks for targets in printed order.
                for (i, v, t) in modes {
                    p.value += v;
                    p.modes.push(i);
                    p.targets.extend(t);
                }
            }
            // A bigger X has to earn its mana.
            if p.value - 0.4 * (x * cost.x) as f32 > best.value - 0.4 * (best.x * cost.x) as f32 {
                best = p;
            }
        }
        best
    }

    fn best_land(&self, e: &Eval, options: &[Choice]) -> Option<usize> {
        let view = e.view;
        let mut have = [0u32; 6];
        for c in view.battlefield.iter().filter(|c| c.now.controller == view.viewer) {
            for (n, more) in have.iter_mut().zip(produces(&c.now.abilities).0) {
                *n += more;
            }
        }
        let mut need = [0f32; 6];
        for c in &view.hand {
            if let Some(cost) = &e.db.card(c.card).cost {
                for (i, n) in cost.as_mana().0.iter().enumerate().take(5) {
                    need[i] += *n as f32 / (1.0 + have[i] as f32 * have[i] as f32);
                }
            }
        }
        let score = |o: &ObjectId| {
            let land = view.card(*o)?;
            let gives = produces(&land.now.abilities).0;
            Some((0..6).filter(|i| gives[*i] > 0).map(|i| 0.1 + need[i]).sum::<f32>())
        };
        options
            .iter()
            .enumerate()
            .filter_map(|(i, c)| match c {
                Choice::PlayLand(o) => Some((i, score(o).unwrap_or(0.0))),
                _ => None,
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    // ---- Everything else ----

    fn target(&mut self, e: &Eval, source: ObjectId, index: usize, options: &[Choice]) -> usize {
        let announced = e.view.announcing.as_ref();
        if announced.is_none_or(|a| !a.triggered) {
            if let Some(slot) = self.doing.as_mut().and_then(|p| p.targets.get_mut(index)) {
                while !slot.is_empty() {
                    if let Some(i) = find(options, &Choice::Target(slot.remove(0))) {
                        return i;
                    }
                }
                if let Some(i) = find(options, &Choice::Done) {
                    return i;
                }
            }
        }
        // A trigger, or a plan that did not work out: judge each target alone.
        let mut e = e.with_source(e.view.card(source));
        let mut slot = index;
        let mut part: Option<(&[TargetSpec], &[Effect])> = None;
        if let Some(a) = announced {
            (e.x, e.kicked) = (a.x, a.kicked);
            let modes: Vec<Option<usize>> = if a.body.modes.is_empty() {
                vec![None]
            } else {
                a.modes.iter().map(|m| Some(*m)).collect()
            };
            for m in modes {
                let (specs, effects) = a.body.part(m);
                if slot < specs.len() {
                    part = Some((specs, effects));
                    break;
                }
                slot -= specs.len();
            }
        }
        best(options, |c| match (c, part) {
            (Choice::Target(t), Some((specs, effects))) => {
                let mut e = e.clone();
                let mut targets = vec![vec![]; specs.len()];
                targets[slot].push(*t);
                e.set_targets(specs, targets);
                e.effects(effects)
            }
            _ => 0.05,
        })
    }

    fn divide(&self, e: &Eval, target: Target, remaining: u32, options: &[Choice]) -> usize {
        let all = e.view.announcing.as_ref().map_or(vec![target], |a| a.targets.clone());
        let from = all.iter().position(|t| *t == target).unwrap_or(0);
        let share = e.split(&all[from..], remaining as i32)[0].max(0) as u32;
        find(options, &Choice::Number(share)).unwrap_or(0)
    }

    fn attack(&mut self, e: &Eval, options: &[Choice]) -> usize {
        let view = e.view;
        if self.attacks.as_ref().is_none_or(|a| a.0 != view.turn) || view.combat.is_empty() {
            let mut able: Vec<ObjectId> = options
                .iter()
                .filter_map(|c| match c {
                    Choice::Attack { attacker, .. } => Some(*attacker),
                    _ => None,
                })
                .collect();
            able.dedup();
            let foe = e.opponents().min_by_key(|p| p.life).map(|p| p.id);
            let set = foe.map_or(vec![], |f| combat::plan_attack(e, &able, f));
            self.attacks = Some((view.turn, set));
        }
        let foe = e.opponents().min_by_key(|p| p.life);
        let plan = &mut self.attacks.as_mut().unwrap().1;
        while !plan.is_empty() {
            let attacker = plan.remove(0);
            let power = |o: ObjectId| view.card(o).map_or(0, |c| c.now.pow().max(0));
            // Send this one at a planeswalker if the rest can not win now and it helps to finish it.
            let coming: i32 = plan.iter().map(|o| power(*o)).sum::<i32>() + power(attacker);
            let walker = options.iter().find(|c| match c {
                Choice::Attack {
                    attacker: a,
                    defender: Target::Object(o),
                } if *a == attacker => {
                    let left = view
                        .card(*o)
                        .and_then(|c| c.counters.get(counters::LOYALTY))
                        .copied()
                        .unwrap_or(0) as i32;
                    let sent = view.combat.iter().filter(|a| a.defender == Target::Object(*o));
                    let sent: i32 = sent.map(|a| power(a.attacker)).sum();
                    sent < left && coming + sent >= left
                }
                _ => false,
            });
            let lethal = foe.is_some_and(|f| coming >= f.life);
            let player = foe.map(|f| Choice::Attack {
                attacker,
                defender: Target::Player(f.id),
            });
            let choice = walker.filter(|_| !lethal).cloned().or(player);
            if let Some(i) = choice.and_then(|c| find(options, &c)) {
                return i;
            }
        }
        // Without "done" some creature has to attack.
        find(options, &Choice::Done).unwrap_or_else(|| {
            best(options, |c| match c {
                Choice::Attack { attacker, .. } => {
                    let forced = view.card(*attacker);
                    f32::from(forced.is_some_and(|c| c.now.restricted(Restriction::MustAttack)))
                }
                _ => 0.0,
            })
        })
    }

    fn block(&mut self, e: &Eval, options: &[Choice]) -> usize {
        let started = e.view.combat.iter().any(|a| {
            let mine = |b: &ObjectId| e.view.card(*b).is_some_and(|c| c.now.controller == e.you);
            a.blockers.iter().any(mine)
        });
        if !started || self.blocks.as_ref().is_none_or(|b| b.0 != e.view.turn) {
            self.blocks = Some((e.view.turn, combat::plan_blocks(e)));
        }
        let plan = &mut self.blocks.as_mut().unwrap().1;
        // An attacker with menace has to get its second blocker right away.
        let next = plan.iter().enumerate().find_map(|(i, (blocker, attacker))| {
            let c = Choice::Block {
                blocker: *blocker,
                attacker: *attacker,
            };
            find(options, &c).map(|o| (i, o))
        });
        match next {
            Some((i, option)) => {
                plan.remove(i);
                option
            }
            None => find(options, &Choice::Done).unwrap_or(0),
        }
    }

    /// Whether to keep the opening hand.
    fn keep(&self, view: &PlayerView, taken: u32) -> bool {
        let lands = view.hand.iter().filter(|c| c.now.is(CardType::Land)).count();
        let cheap = view
            .hand
            .iter()
            .any(|c| !c.now.is(CardType::Land) && c.now.mana_value <= 3);
        match taken {
            0 => (2..=5).contains(&lands) && cheap,
            1 => (2..=5).contains(&lands),
            2 => (1..=6).contains(&lands),
            _ => true,
        }
    }

    /// How much this player wants a card in hand right now.
    fn wanted(&self, e: &Eval, o: ObjectId) -> f32 {
        let Some(c) = e.view.card(o) else { return 0.0 };
        if c.zone == Zone::Battlefield {
            return e.permanent(c);
        }
        let mine = |c: &&CardView| c.now.is(CardType::Land);
        let on_table = e
            .view
            .battlefield
            .iter()
            .filter(|c| c.now.controller == e.you)
            .filter(mine)
            .count();
        let in_hand = e.view.hand.iter().filter(mine).count();
        let others = in_hand - usize::from(c.zone == Zone::Hand && c.now.is(CardType::Land)).min(in_hand);
        if c.now.is(CardType::Land) {
            return match on_table + others {
                0..=2 => 9.0,
                3 => 5.0,
                4..=5 => 2.0,
                _ => 0.5,
            };
        }
        let d = e.db.card(c.card);
        // Cards that stay out of reach for long are worth less.
        let late = mana_value(d).saturating_sub((on_table + in_hand).max(2) as u32 + 1);
        e.card(d) - late as f32
    }
}

impl Agent for RuleBot {
    fn choose(&mut self, view: &PlayerView, d: &Decision) -> usize {
        let db = self.db.clone();
        let e = Eval::new(view, &db, view.viewer);
        let options = &d.options;
        let wanted = |o: &ObjectId| self.wanted(&e, *o);
        let first = |c: Choice| find(options, &c).unwrap_or(0);
        match &d.kind {
            DecisionKind::Mulligan { taken } => first(if self.keep(view, *taken) {
                Choice::Keep
            } else {
                Choice::Mulligan
            }),
            DecisionKind::Priority => self.priority(view, options),
            DecisionKind::ChooseMode => {
                let planned = self.doing.iter().flat_map(|p| &p.modes);
                let mut planned = planned.filter_map(|m| find(options, &Choice::Mode(*m)));
                planned.next().unwrap_or(0)
            }
            DecisionKind::PayKicker => first(match &self.doing {
                Some(p) if !p.kicked => Choice::No,
                _ => Choice::Yes,
            }),
            DecisionKind::ChooseX => {
                let x = self.doing.as_ref().map(|p| p.x);
                x.and_then(|x| find(options, &Choice::Number(x)))
                    .unwrap_or(options.len() - 1)
            }
            DecisionKind::ChooseTarget { source, index } => self.target(&e, *source, *index, options),
            DecisionKind::PayMana { .. } => first(Choice::AutoPay),
            DecisionKind::DeclareAttackers => self.attack(&e, options),
            DecisionKind::DeclareBlockers => self.block(&e, options),
            DecisionKind::AssignDamage {
                attacker,
                to,
                remaining,
            } => match to {
                Target::Player(_) => 0, // As much as possible tramples over.
                Target::Object(o) => match view.card(*o) {
                    Some(c) if c.now.is_creature() => {
                        let deathtouch = view.card(*attacker).is_some_and(|a| a.now.has(&Keyword::Deathtouch));
                        let need = (c.now.tough() - c.damage as i32).max(0) as u32;
                        let kills = deathtouch || need <= *remaining;
                        // If this one survives anyway, save the damage for the next.
                        if kills && !c.now.has(&Keyword::Indestructible) {
                            0
                        } else {
                            best(options, |c| match c {
                                Choice::Number(n) => -(*n as f32),
                                _ => 0.0,
                            })
                        }
                    }
                    _ => 0,
                },
            },
            // These ask which cards to give up, so take the least wanted ones.
            DecisionKind::Discard | DecisionKind::Sacrifice => best(options, |c| match c {
                Choice::Object(o) => -wanted(o),
                _ => 0.0,
            }),
            DecisionKind::ToBottom | DecisionKind::ToGraveyard => best(options, |c| match c {
                Choice::Object(o) => 1.8 - wanted(o),
                _ => 0.0,
            }),
            // The last pick ends up on top.
            DecisionKind::OrderTop => best(options, |c| match c {
                Choice::Object(o) => -wanted(o),
                _ => 0.0,
            }),
            DecisionKind::Search | DecisionKind::KeepLegend => best(options, |c| match c {
                Choice::Object(o) => wanted(o),
                _ => -1.0,
            }),
            DecisionKind::AttachTo { aura } => {
                let bonus = view.card(*aura).map_or(1.0, |a| e.host_bonus(e.db.card(a.card)));
                best(options, |c| match c {
                    Choice::Object(o) => view.card(*o).map_or(0.0, |c| {
                        let side = if c.now.controller == e.you { 1.0 } else { -1.0 };
                        side * bonus.signum() * (1.0 + e.permanent(c))
                    }),
                    _ => 0.0,
                })
            }
            DecisionKind::May { source, effects } => {
                let e = e.with_source(view.card(*source));
                first(if e.effects(effects) < 0.0 {
                    Choice::No
                } else {
                    Choice::Yes
                })
            }
            DecisionKind::Divide { target, remaining } => self.divide(&e, *target, *remaining, options),
            DecisionKind::ChooseCopy { .. } => best(options, |c| match c {
                Choice::Object(o) => view.card(*o).map_or(0.0, |c| e.permanent(c)),
                Choice::Target(Target::Object(o)) => view.card(*o).map_or(0.0, |c| e.permanent(c)),
                _ => 0.0,
            }),
            DecisionKind::PayToSave { .. } => first(Choice::Yes),
            // From a hand it costs no more than before.
            DecisionKind::CommandZone { to, .. } => first(if *to == Zone::Hand { Choice::No } else { Choice::Yes }),
            DecisionKind::MayCast { free, .. } => {
                let mana = if *free { 0 } else { available_mana(view) };
                let plan = (0..options.len()).find_map(|i| self.candidate(&e, i, &options[i], mana));
                match plan {
                    Some(c) if c.plan.value > if *free { -1.2 } else { 0.0 } => {
                        self.doing = Some(c.plan);
                        c.option
                    }
                    _ => first(Choice::No),
                }
            }
            // The first option of anything else is always legal.
            _ => 0,
        }
    }
}

fn find(options: &[Choice], c: &Choice) -> Option<usize> {
    options.iter().position(|o| o == c)
}

/// The option with the highest score; the first one if several share it.
fn best(options: &[Choice], score: impl Fn(&Choice) -> f32) -> usize {
    let mut top = (0, f32::MIN);
    for (i, c) in options.iter().enumerate() {
        let s = score(c);
        if s > top.1 {
            top = (i, s);
        }
    }
    top.0
}

/// Fills target slots one after the other with what helps most.
fn pick_targets(e: &Eval, specs: &[TargetSpec], effects: &[Effect]) -> (f32, Vec<Vec<Target>>) {
    let mut e = e.clone();
    e.set_targets(specs, vec![vec![]; specs.len()]);
    let mut now = e.effects(effects);
    for (i, s) in specs.iter().enumerate() {
        let mut open = e.legal_targets(&s.what);
        if s.another {
            open.retain(|t| !e.targets.iter().flatten().any(|u| u == t));
        }
        while (e.targets[i].len() as u32) < s.max {
            let mut top: Option<(f32, usize)> = None;
            for (n, t) in open.iter().enumerate() {
                e.targets[i].push(*t);
                let v = e.effects(effects);
                e.targets[i].pop();
                if top.is_none_or(|b| v > b.0) {
                    top = Some((v, n));
                }
            }
            let needed = (e.targets[i].len() as u32) < s.min;
            match top {
                Some((v, n)) if needed || v > now + 0.1 => {
                    e.targets[i].push(open.remove(n));
                    now = v;
                }
                _ => break,
            }
        }
    }
    (now, e.targets)
}

fn aura_plan(e: &Eval, def: &CardDef, what: &Filter) -> Plan {
    let steals = e.takes_control(def);
    let bonus = e.host_bonus(def);
    let score = |t: &Target| -> f32 {
        let Some(c) = t.object().and_then(|o| e.view.card(o)) else {
            return f32::MIN;
        };
        let mine = c.now.controller == e.you;
        let worth = e.permanent(c);
        match (steals, mine) {
            (true, true) => -1.0,
            (true, false) => 2.0 * worth,
            // A good creature makes a boost, or a curse, count for more.
            (false, true) => bonus + 0.1 * worth * bonus.signum(),
            (false, false) => -bonus - 0.4 * worth * bonus.signum(),
        }
    };
    let options = e.legal_targets(&TargetKind::Permanent(what.clone()));
    let top = options.into_iter().max_by(|a, b| score(a).total_cmp(&score(b)));
    Plan {
        value: top.as_ref().map_or(f32::MIN, |t| score(t) - 0.5),
        targets: vec![top.into_iter().collect()],
        ..Plan::default()
    }
}

/// Finds out from the effects when a spell or ability should be used.
fn spell_timing(b: &Body, instant: bool) -> When {
    let all = || b.effects.iter().chain(b.modes.iter().flat_map(|m| &m.effects));
    if all().any(|x| {
        matches!(
            x,
            Effect::Counter(_) | Effect::CounterInto { .. } | Effect::CounterUnlessPays { .. }
        )
    }) {
        return When::Answer;
    }
    let harms = |g: &Modification| matches!(g, Modification::AddPt(_, Value::N(t)) if *t < 0);
    let removal = |x: &Effect| match x {
        Effect::Damage { .. }
        | Effect::DamageDivided(_)
        | Effect::Destroy(_)
        | Effect::Exile(_)
        | Effect::ReturnToHand(_) => true,
        Effect::Fight(..) | Effect::PutOnLibrary { .. } | Effect::Sacrifice { .. } => true,
        Effect::Modify { gives, .. } => gives.iter().any(harms),
        _ => false,
    };
    if all().any(removal) {
        return When::Removal;
    }
    let trick = |x: &Effect| {
        let short = matches!(
            x,
            Effect::Modify {
                until: Duration::EndOfTurn,
                ..
            }
        );
        short || matches!(x, Effect::PreventDamage { .. } | Effect::PreventAllCombatDamage)
    };
    if all().any(|x| matches!(x, Effect::PutCounters { .. })) {
        return When::Early; // Growing helps from this turn's attack on.
    }
    match (all().any(trick), instant) {
        (true, true) => When::Combat,
        (false, true) => When::LastMoment,
        _ => When::Early,
    }
}

fn improves_team(d: &CardDef) -> bool {
    d.abilities
        .iter()
        .any(|a| matches!(&**a, Ability::Static(s) if s.affects != Filter::This))
}

/// The candidates that together are worth most for the mana.
fn best_set(mut all: Vec<Candidate>, mana: u32) -> Vec<Candidate> {
    all.sort_by(|a, b| b.plan.value.total_cmp(&a.plan.value));
    all.truncate(12);
    let mut top = (0.0, 0usize);
    'sets: for set in 1usize..1 << all.len() {
        let (mut cost, mut value) = (0, 0.0);
        for (i, c) in all.iter().enumerate().filter(|(i, _)| set >> i & 1 == 1) {
            let twice = all[..i]
                .iter()
                .enumerate()
                .any(|(j, o)| set >> j & 1 == 1 && o.object == c.object);
            cost += c.mana;
            value += c.plan.value;
            if cost > mana || twice {
                continue 'sets;
            }
        }
        if value > top.0 {
            top = (value, set);
        }
    }
    let mut i = 0;
    all.retain(|_| {
        i += 1;
        top.1 >> (i - 1) & 1 == 1
    });
    all
}

/// What the tap abilities among these can add; every alternative counts.
fn produces(abilities: &[Arc<Ability>]) -> ManaPool {
    let mut out = ManaPool::default();
    for a in abilities {
        if let Ability::Activated(a) = &**a {
            for x in a.body.effects.iter().filter(|_| a.is_mana_ability()) {
                if let Effect::AddMana { mana, .. } = x {
                    mana.iter().for_each(|m| out.add(&m.as_mana()));
                }
            }
        }
    }
    out
}

/// Mana the viewer could spend now, counting one per source.
fn available_mana(view: &PlayerView) -> u32 {
    let ready = view.battlefield.iter().filter(|c| {
        let sick = c.sick && c.now.is_creature() && !c.now.has(&Keyword::Haste);
        c.now.controller == view.viewer && !c.tapped && !sick && produces(&c.now.abilities).total() > 0
    });
    ready.count() as u32 + view.me().mana.total()
}
