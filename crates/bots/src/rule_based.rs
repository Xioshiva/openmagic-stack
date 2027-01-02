//! A player that follows sensible rules of thumb. It looks at the
//! [`PlayerView`] and the public card definitions, and nothing else.

use crate::combat::{self, WIN};
use crate::mana;
use crate::tricks::Tricks;
use crate::value::{Eval, ABILITY, CARD};
use crate::worth::arrival;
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
    /// The whole attack goes at one player.
    attacks: Option<(u32, Option<PlayerId>, Vec<ObjectId>)>,
    blocks: Option<(u32, Vec<(ObjectId, ObjectId)>)>,
    this_turn: ThisTurn,
    /// What it agreed to this turn and how often, by card, so that a loop ends.
    agreed: (u32, Vec<(CardId, Vec<Effect>, u32)>),
}

/// What it did in a turn that the view doesn't show.
#[derive(Default)]
struct ThisTurn {
    turn: u32,
    /// Abilities it used and the cards that they are on, so that free ones do not
    /// go on forever, also if each time a new copy of the card has the ability.
    used: Vec<(ObjectId, CardId, usize)>,
    /// Creatures that got a shield, which regenerates them.
    shielded: Vec<ObjectId>,
    /// Creatures that it took from somebody until the end of the turn.
    borrowed: Vec<ObjectId>,
}

impl ThisTurn {
    fn enough(&self, c: &CardView, ability: usize) -> bool {
        let same = |u: &&(ObjectId, CardId, usize)| u.1 == c.card && u.2 == ability;
        let same = self.used.iter().filter(same);
        same.clone().filter(|u| u.0 == c.id).count() >= 5 || same.count() >= ENOUGH as usize
    }
}

/// How often in a turn it agrees to the same offer, or uses abilities of cards
/// with the same name.
const ENOUGH: u32 = 50;

/// Choices for a spell or ability that is about to be announced.
#[derive(Clone, Debug, Default)]
pub(crate) struct Plan {
    pub value: f32,
    modes: Vec<usize>,
    pub x: u32,
    /// Optional costs to pay, and how often.
    paid: Vec<(String, u32)>,
    /// Which one to pay of costs that are alternatives.
    pays: Option<usize>,
    /// Mana for optional costs and modes.
    pub extra: u32,
    /// Mana for the ward of its targets. `value` already counts this.
    ward: u32,
    /// Per target entry, counted across all chosen modes.
    targets: Vec<Vec<Target>>,
    /// For [`ThisTurn`].
    shielded: Vec<ObjectId>,
    borrowed: Vec<ObjectId>,
}

/// When something is best used.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum When {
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
            this_turn: ThisTurn::default(),
            agreed: (0, vec![]),
        }
    }

    /// Whether to take an offer that is good. Some can be repeated as often as
    /// a player likes, and then somebody has to stop.
    fn agree(&mut self, view: &PlayerView, source: ObjectId, effects: &[Effect]) -> bool {
        let spell = view.stack.iter().find(|s| s.id == source).and_then(|s| s.card);
        let Some(card) = spell.or(view.card(source).map(|c| c.card)) else {
            return true;
        };
        if self.agreed.0 != view.turn {
            self.agreed = (view.turn, vec![]);
        }
        let before = self.agreed.1.iter_mut().find(|a| a.0 == card && a.1 == effects);
        match before {
            Some(a) => {
                a.2 += 1;
                a.2 <= ENOUGH
            }
            None => {
                self.agreed.1.push((card, effects.to_vec(), 1));
                true
            }
        }
    }

    /// What to choose for a player whom this bot controls (rule 724): nothing
    /// useful, and otherwise what costs them most.
    fn misplay(&self, e: &Eval, them: PlayerId, options: &[Choice]) -> usize {
        for nothing in [Choice::Pass, Choice::Done, Choice::No, Choice::AutoPay] {
            if let Some(i) = find(options, &nothing) {
                return i;
            }
        }
        best(options, |c| match c {
            Choice::Object(o) | Choice::Target(Target::Object(o)) => {
                let theirs = e.view.card(*o).is_none_or(|c| c.now.controller == them);
                e.wanted(*o) * if theirs { 1.0 } else { -1.0 }
            }
            Choice::Player(p) | Choice::Target(Target::Player(p)) if *p == them => 1.0,
            _ => 0.0,
        })
    }

    /// Whether it used this ability often enough this turn.
    pub(crate) fn enough(&self, c: &CardView, ability: usize) -> bool {
        self.this_turn.enough(c, ability)
    }

    pub(crate) fn db(&self) -> &Arc<CardDb> {
        &self.db
    }

    /// What casting a card brings, without what it costs.
    pub(crate) fn casting(&self, e: &Eval, choice: &Choice) -> Option<f32> {
        let c = self.candidate(e, 0, choice, e.spare.unwrap_or(0))?;
        let def = e.db.card(e.view.card(c.object)?.card);
        if def.spell.is_some() {
            return Some(c.plan.value + price(c.mana - c.plan.ward));
        }
        let (arrival, abilities) = arrival(self, &e.with_source(e.view.card(c.object)), def);
        let counted = if def.is(CardType::Creature) {
            ABILITY * abilities as f32
        } else {
            0.0
        };
        Some(c.plan.value - counted + arrival)
    }

    /// What a body does that costs nothing, with the best targets and modes.
    pub(crate) fn free(&self, e: &Eval, body: &Body) -> f32 {
        self.plan(e, body, &ManaCost::default(), &[], 0).value
    }

    pub(crate) fn eval<'a>(&mut self, view: &'a PlayerView, db: &'a CardDb) -> Eval<'a> {
        if self.this_turn.turn != view.turn {
            self.this_turn = ThisTurn {
                turn: view.turn,
                ..ThisTurn::default()
            };
        }
        let mut e = Eval::new(view, db, view.viewer);
        e.shielded.clone_from(&self.this_turn.shielded);
        e.borrowed.clone_from(&self.this_turn.borrowed);
        e.spare = Some(mana::available(&e));
        e.attack = Some(Default::default());
        e
    }

    // ---- Priority ----

    fn priority(&mut self, view: &PlayerView, options: &[Choice]) -> usize {
        self.doing = None;
        let pass = find(options, &Choice::Pass).unwrap_or(0);
        let db = self.db.clone();
        let mut e = self.eval(view, &db);
        if view.stack.is_empty() {
            if let Some(land) = self.best_land(&e, options) {
                return land;
            }
        }
        let mana = mana::available(&e);
        let candidates = |e: &Eval| -> Vec<Candidate> {
            let all = (0..options.len()).flat_map(|i| self.candidates(e, i, &options[i], mana));
            all.collect()
        };
        let mut all = candidates(&e);
        // Winning now beats every plan.
        if let Some(i) = all.iter().position(|c| c.plan.value > WIN / 2.0) {
            return self.go(view, all.swap_remove(i), options);
        }
        let mine = view.active == view.viewer;
        if let Some(top) = view.stack.last() {
            if top.controller == view.viewer {
                return pass;
            }
            all.retain(|c| c.when == When::Answer && c.plan.value > 0.0);
            // Or a trick saves a creature from it.
            e.threat = Some(e.threat(top));
            let saves = candidates(&e).into_iter();
            all.extend(saves.filter(|c| c.when == When::Combat && c.plan.value > 0.0));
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
                        When::Combat => blocked || !mine && view.step == Step::End,
                        When::Removal => !mine && matches!(view.step, Step::DeclareAttackers | Step::End),
                        When::LastMoment => !mine && view.step == Step::End,
                        _ => false,
                    }
            });
        }
        let best = all.into_iter().max_by(|a, b| a.plan.value.total_cmp(&b.plan.value));
        match best {
            Some(c) => self.go(view, c, options),
            None => pass,
        }
    }

    fn go(&mut self, view: &PlayerView, c: Candidate, options: &[Choice]) -> usize {
        if let Choice::Activate { object, ability } = options[c.option] {
            let card = view.card(object).map(|c| (object, c.card, ability));
            self.this_turn.used.extend(card);
        }
        self.this_turn.shielded.extend(&c.plan.shielded);
        self.this_turn.borrowed.extend(&c.plan.borrowed);
        self.doing = Some(c.plan);
        c.option
    }

    fn candidate(&self, e: &Eval, option: usize, choice: &Choice, mana: u32) -> Option<Candidate> {
        let all = self.candidates(e, option, choice, mana).into_iter();
        all.max_by(|a, b| a.plan.value.total_cmp(&b.plan.value))
    }

    /// The ways to go about a choice: one for each of the costs that are alternatives, such as
    /// to sacrifice a creature or to pay more mana.
    fn candidates(&self, e: &Eval, option: usize, choice: &Choice, mana: u32) -> Vec<Candidate> {
        let one = |pays| self.candidate_for(e, option, choice, mana, pays);
        let ways = match choice {
            Choice::Cast(object) => cast_costs(e, *object, 0),
            Choice::CastAs { object, way, .. } => cast_costs(e, *object, *way),
            Choice::Activate { object, ability } => {
                let card = e.view.card(*object);
                card.and_then(|c| match &**c.now.abilities.get(*ability)? {
                    Ability::Activated(a) => Some(&a.cost[..]),
                    _ => None,
                })
            }
            _ => None,
        };
        match ways.and_then(alternatives) {
            Some(n) => (0..n).filter_map(|i| one(Some(i))).collect(),
            None => one(None).into_iter().collect(),
        }
    }

    fn candidate_for(
        &self,
        e: &Eval,
        option: usize,
        choice: &Choice,
        mana: u32,
        pays: Option<usize>,
    ) -> Option<Candidate> {
        match choice {
            Choice::Cast(object) => self.cast_candidate(e, option, *object, 0, mana, pays),
            Choice::CastAs { object, way, .. } => self.cast_candidate(e, option, *object, *way, mana, pays),
            Choice::Activate { object, ability } => {
                let card = e.view.card(*object)?;
                let a = card.now.abilities.get(*ability)?;
                let Ability::Activated(a) = &**a else { return None };
                if a.is_mana_ability() || self.this_turn.enough(card, *ability) {
                    return None;
                }
                let mut e = e.with_source(Some(card));
                if spell_timing(&a.body, !a.sorcery_speed) != When::Early {
                    e.attack = None;
                }
                let (more, costs) = paying(&e, &a.cost, a.mana_cost().with_x(0).mana_value(), mana, pays)?;
                let cost = a.mana_cost();
                let mut plan = self.plan(&e.spend(more), &a.body, &cost, &[], mana.saturating_sub(more));
                plan.pays = pays;
                plan.value += e.extra_costs(&costs) - 0.2;
                let slow = a.sorcery_speed || a.is_loyalty();
                let land = a.body.effects.iter().any(|x| mana::at_once(&e, x));
                Some(Candidate {
                    option,
                    mana: cost.with_x(plan.x).mana_value() + plan.extra + plan.ward + more,
                    when: spell_timing(&a.body, !slow && !land),
                    plan,
                    object: *object,
                })
            }
            Choice::Special { object, action, cost } => {
                let card = e.view.card(*object)?;
                let mana = cost.mana().with_x(0).mana_value();
                let e = e.with_source(Some(card));
                let def = e.db.card(card.secret.unwrap_or(card.card));
                let (value, when) = match action {
                    SpecialAction::TurnFaceUp if card.zone == Zone::Command => (1.0, When::Early),
                    SpecialAction::TurnFaceUp => (e.card(def) - e.permanent(card), When::AfterCombat),
                    // It can be cast later for less, so this is only for mana that is left.
                    SpecialAction::Foretell => (0.8, When::AfterCombat),
                    SpecialAction::Plot => (0.5 * e.card(def), When::AfterCombat),
                    SpecialAction::Suspend => (0.6 * e.card(def), When::AfterCombat),
                    SpecialAction::Companion => (0.8 * e.card(def), When::AfterCombat),
                    SpecialAction::EndEffect | SpecialAction::Offered | SpecialAction::AtMulligan => {
                        (-0.1, When::AfterCombat)
                    }
                    SpecialAction::Unlock(door) => {
                        let half = e.db.card(card.card.front().on_side(*door as u8 + 1));
                        (e.card(half), When::Early)
                    }
                };
                let value = value + e.extra_costs(&cost.0);
                Some(Candidate {
                    option,
                    mana,
                    when,
                    plan: Plan {
                        value,
                        ..Plan::default()
                    },
                    object: *object,
                })
            }
            _ => None,
        }
    }

    fn cast_candidate(
        &self,
        e: &Eval,
        option: usize,
        object: ObjectId,
        way: usize,
        mana: u32,
        pays: Option<usize>,
    ) -> Option<Candidate> {
        let card = e.view.card(object)?;
        let ways = &e.view.casting;
        let w = ways.iter().find(|w| w.object == object && w.way == way)?;
        let face = w.face_down.map_or(card.card.on_side(w.side), |f| f.card());
        let def = e.db.card(face).clone();
        let mut e = e.with_source(Some(card));
        e.patient = could_hit_creatures(&w.body);
        let instant = def.is(CardType::Instant) || def.keywords.contains(&Keyword::Flash);
        if spell_timing(&w.body, instant) != When::Early {
            e.attack = None;
        }
        e.cast.way = w.by.clone();
        e.cast.from = Some(card.zone);
        let cost = w.mana.with_x(0).mana_value();
        let (more, costs) = paying(&e, &w.costs.0, cost, mana, pays)?;
        let (e, mana) = (e.spend(more), mana.saturating_sub(more));
        let mut plan = match (&def.enchant, def.spell.is_some() || !w.body.effects.is_empty()) {
            (_, true) => self.plan(&e, &w.body, &w.mana, &def.optional_costs, mana),
            (Some(what), _) => aura_plan(&e.spend(cost), &def, what),
            _ if def.enchant_player.is_some() => {
                let targets = vec![cursed(&e, &def).map(Target::Player).into_iter().collect()];
                let toll = e.spend(cost).toll(&targets);
                Plan {
                    value: toll.map_or(0.0, |t| e.card(&def) + t.0),
                    ward: toll.map_or(0, |t| t.1),
                    targets,
                    ..Plan::default()
                }
            }
            // The card comes back, mostly.
            _ if def.enchant_card.is_some() => {
                let what = def.enchant_card.as_ref().unwrap();
                let cards = e.view.players.iter().flat_map(|p| &p.graveyard);
                let fits = |c: &&CardView| e.matches(c, what);
                let worth = |c: &CardView| (e.card(e.db.card(c.card)), Target::Object(c.id));
                let best = cards.filter(fits).map(worth).max_by(|a, b| a.0.total_cmp(&b.0));
                Plan {
                    value: best.map_or(0.0, |b| b.0),
                    targets: vec![best.into_iter().map(|b| b.1).collect()],
                    ..Plan::default()
                }
            }
            _ => {
                let mut value = e.card(&def);
                if leaves_again(&def, &w.by) {
                    value *= 0.4;
                }
                let paid = affordable(&e, &def.optional_costs, mana.saturating_sub(cost));
                let extra = extra_mana(&def.optional_costs, &paid);
                Plan {
                    value: value + 0.6 * extra as f32,
                    paid,
                    extra,
                    ..Plan::default()
                }
            }
        };
        plan.pays = pays;
        plan.value += e.extra_costs(&costs);
        let when = match &def.spell {
            Some(_) => spell_timing(&w.body, instant),
            None if def.keywords.contains(&Keyword::Haste) || improves_team(&def) => When::Early,
            None if def.enchant.is_some() => When::Early,
            None => When::AfterCombat,
        };
        let total = w.mana.with_x(plan.x).mana_value() + plan.extra + more;
        if def.spell.is_some() && plan.value < WIN / 2.0 {
            // A card is worth something, so do not waste it on a trifle.
            let price = price(total) - if card.zone == Zone::Hand { 0.0 } else { 1.0 };
            let crowded = e.view.hand.len() >= 7;
            plan.value -= if crowded { 0.5 * price } else { price };
            if matches!(when, When::Combat | When::Removal) && !e.view.step.is_main() {
                plan.value -= delays(&e, mana, total);
            }
        }
        if when == When::Answer && e.view.stack.is_empty() {
            plan.value = 2.5; // Worth keeping mana for.
        }
        Some(Candidate {
            option,
            mana: total + plan.ward,
            plan,
            when,
            object,
        })
    }

    /// The best modes, X, optional costs and targets for a body, and what they
    /// are worth.
    pub(crate) fn plan(&self, e: &Eval, body: &Body, cost: &ManaCost, optional: &[OptionalCost], mana: u32) -> Plan {
        let base = cost.with_x(0).mana_value();
        let left = mana.saturating_sub(base);
        let mut sets = vec![affordable(e, optional, left)];
        if !sets[0].is_empty() {
            sets.push(vec![]);
        }
        let mut best = Plan {
            value: f32::MIN,
            ..Plan::default()
        };
        let mut top = f32::MIN;
        for paid in sets {
            let extra = extra_mana(optional, &paid);
            let most = left.saturating_sub(extra).checked_div(cost.x).unwrap_or(0);
            for x in 0..=most {
                let mut e = e.spend(base + extra + x * cost.x);
                e.x = x;
                e.cast.paid = paid.clone();
                let mut p = Plan {
                    x,
                    paid: paid.clone(),
                    extra,
                    ..Plan::default()
                };
                for (name, times) in &paid {
                    let o = optional.iter().find(|o| o.name == *name);
                    p.value += o.map_or(0.0, |o| *times as f32 * e.extra_costs(&o.cost.0));
                    if name == "buyback" {
                        p.value += CARD;
                    }
                }
                self.plan_modes(&e, body, left - extra - x * cost.x, &mut p);
                // A bigger X and more extras have to earn their mana.
                let worth = p.value - 0.4 * (x * cost.x + p.extra) as f32;
                if worth > top {
                    (best, top) = (p, worth);
                }
            }
        }
        let mut e = e.clone();
        e.set_targets(&body.targets, best.targets.clone());
        e.note(&body.effects, &mut best.shielded, &mut best.borrowed);
        best
    }

    /// Adds modes and targets to a plan. `left` is the mana that is not spent yet.
    fn plan_modes(&self, e: &Eval, body: &Body, mut left: u32, p: &mut Plan) {
        if body.parts(&[]).len() == 1 {
            let (v, t) = pick_targets(e, &body.targets, &body.effects);
            p.value += v;
            p.ward = e.toll(&t).map_or(0, |t| t.1);
            p.targets = t;
        }
        let own = |m: &Mode| m.cost.as_ref().map_or(0, |c| c.mana().mana_value());
        let mut modes: Vec<(usize, f32, Vec<Vec<Target>>)> = body
            .modes
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let (v, t) = pick_targets(&e.spend(own(m)), &m.targets, &m.effects);
                (i, v + m.cost.as_ref().map_or(0.0, |c| e.costs(c)), t)
            })
            .collect();
        modes.sort_by(|a, b| b.1.total_cmp(&a.1));
        let most = e.number(&body.choose).max(0) as usize;
        let least = body.at_least.as_ref().map_or(most, |v| e.number(v).max(0) as usize);
        let worth = |m: usize| body.modes[m].worth as usize;
        if body.repeat {
            modes.sort_by(|a, b| (b.1 / worth(b.0) as f32).total_cmp(&(a.1 / worth(a.0) as f32)));
            let again = |m| std::iter::repeat_n(m, most);
            modes = modes.into_iter().flat_map(again).collect();
        }
        let (mut chosen, mut so_far) = (vec![], 0);
        let mut spare = e.spare.unwrap_or(left);
        for m in modes {
            let price = own(&body.modes[m.0]);
            let ward = e.toll(&m.2).map_or(0, |t| t.1);
            if so_far + worth(m.0) <= most
                && price <= left
                && price + ward <= spare
                && (m.1 > 0.0 || chosen.len() < least)
            {
                so_far += worth(m.0);
                left -= price;
                spare -= price + ward;
                p.extra += price;
                p.ward += ward;
                chosen.push(m);
            }
        }
        chosen.sort_by_key(|m| m.0); // The engine asks for targets in printed order.
        for (i, v, t) in chosen {
            p.value += v;
            p.modes.push(i);
            p.targets.extend(t);
        }
    }

    fn best_land(&self, e: &Eval, options: &[Choice]) -> Option<usize> {
        let view = e.view;
        let (need, short) = (mana::need(e), mana::short(e));
        let worth = |o: &ObjectId| view.card(*o).map_or(0.0, |c| mana::land(e, c, &need, short));
        let lands = view
            .battlefield
            .iter()
            .filter(|c| c.now.controller == e.you && c.now.is(CardType::Land));
        let few = lands.count() < 3;
        options
            .iter()
            .enumerate()
            .filter_map(|(i, c)| match c {
                Choice::PlayLand(o) => Some((i, worth(o))),
                // The other side can do more, later.
                Choice::PlayLandAs { .. } if few => Some((i, -5.0)),
                _ => None,
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    // ---- Everything else ----

    fn target(&mut self, e: &Eval, source: ObjectId, index: usize, options: &[Choice]) -> usize {
        let announced = e.view.announcing.as_ref();
        // Somebody else's: "target creature of an opponent's choice".
        let theirs = announced.is_some_and(|a| a.controller != e.you);
        if !theirs && announced.is_none_or(|a| !a.triggered) {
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
            (e.you, e.x, e.cast) = (a.controller, a.x, a.cast.clone());
            e.spare = e.spare.filter(|_| !theirs);
            for m in a.body.parts(&a.modes) {
                let (specs, effects) = a.body.part(m);
                if slot < specs.len() {
                    part = Some((specs, effects));
                    break;
                }
                slot -= specs.len();
            }
        }
        let aimed = |t: Target, specs: &[TargetSpec]| {
            let mut e = e.clone();
            let mut targets = vec![vec![]; specs.len()];
            targets[slot].push(t);
            e.set_targets(specs, targets);
            e
        };
        let at = best(options, |c| match (c, part) {
            (Choice::Target(t), Some((specs, effects))) => {
                let late = t.player().map_or(0.0, |p| e.late(p));
                aimed(*t, specs).guarded(effects) * if theirs { -1.0 } else { 1.0 } - late
            }
            _ => 0.05,
        });
        if let (Choice::Target(t), Some((specs, effects)), false) = (&options[at], part, theirs) {
            let now = &mut self.this_turn;
            aimed(*t, specs).note(effects, &mut now.shielded, &mut now.borrowed);
        }
        at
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
            let tricks = Tricks::new(self, e);
            let (foe, set) = combat::plan_attack(e, &able, tricks.as_ref()).unzip();
            self.attacks = Some((view.turn, foe, set.unwrap_or_default()));
        }
        let (_, foe, plan) = self.attacks.as_mut().unwrap();
        let foe = foe.map(|p| &view.players[p.0 as usize]).filter(|p| !p.lost);
        while !plan.is_empty() {
            let attacker = plan.remove(0);
            let power = |o: ObjectId| view.card(o).map_or(0, |c| c.now.pow().max(0));
            // Send this one at a planeswalker or a battle if the rest can not win now and it helps to finish it.
            let coming: i32 = plan.iter().map(|o| power(*o)).sum::<i32>() + power(attacker);
            let walker = options.iter().find(|c| match c {
                Choice::Attack {
                    attacker: a,
                    defender: Target::Object(o),
                } if *a == attacker => {
                    let left = |kind| view.card(*o).and_then(|c| c.counters.get(kind)).copied();
                    let left = left(counters::LOYALTY).or(left(counters::DEFENSE));
                    let left = left.unwrap_or(0) as i32;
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
                Choice::Attack { attacker, defender } => {
                    let forced = view.card(*attacker);
                    let must = |c: &CardView| c.now.restricted(Restriction::MustAttack) || !c.now.combat.is_empty();
                    let chosen = foe.is_some_and(|f| *defender == Target::Player(f.id));
                    f32::from(forced.is_some_and(must)) + 0.5 * f32::from(chosen)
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
            let plan = combat::plan_blocks(e, Tricks::new(self, e).as_ref());
            self.blocks = Some((e.view.turn, plan));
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

    /// What it is worth to pick this one when these effects come next.
    fn pick_value(&self, e: &Eval, o: ObjectId, then: &[Effect]) -> f32 {
        if matches!(then.first(), Some(Effect::ChangeDamage { .. })) {
            return hurts(e, o);
        }
        let Some(c) = e.view.card(o) else { return 0.0 };
        if !matches!(c.zone, Zone::Hand | Zone::Library) {
            return e.picked(vec![Target::Object(o)], vec![]).effects(then);
        }
        // Whether it is good for the owner of the card.
        let good = |e: &Effect| {
            let (what, good) = match e {
                Effect::ReturnToHand(s) | Effect::PutOntoBattlefield { what: s, .. } => (s, 1.0),
                Effect::Cast { what: s, .. } | Effect::MayPlay { what: s, .. } => (s, 1.0),
                Effect::DiscardCards(s) | Effect::PutIntoGraveyard(s) | Effect::Exile(s) => (s, -1.0),
                Effect::PutOnLibrary { what: s, .. } => (s, -1.0),
                _ => return None,
            };
            match what {
                Sel::Last | Sel::Picked => Some(good),
                Sel::Rest => Some(-good),
                _ => None,
            }
        };
        let good = then.iter().find_map(good).unwrap_or(0.5);
        if c.owner == e.you {
            good * e.wanted(o)
        } else {
            -good * e.card(e.db.card(c.card))
        }
    }
}

/// How much damage this may be about to deal to this player.
fn hurts(e: &Eval, o: ObjectId) -> f32 {
    let you = Target::Player(e.you);
    let on_stack = e.view.stack.iter().filter(|i| i.source == o && i.controller != e.you);
    let aimed = on_stack.map(|i| if i.targets.contains(&you) { 20.0 } else { 5.0 });
    let attacks = e
        .view
        .combat
        .iter()
        .any(|a| a.attacker == o && a.defender == you && !a.blocked);
    let power = e.view.card(o).filter(|c| c.now.controller != e.you);
    let power = power.map_or(0.0, |c| c.now.power.unwrap_or(0) as f32);
    aimed.sum::<f32>() + if attacks { power } else { 0.1 * power }
}

impl Agent for RuleBot {
    fn choose(&mut self, view: &PlayerView, d: &Decision) -> usize {
        let db = self.db.clone();
        let e = self.eval(view, &db);
        let options = &d.options;
        if let Some(p) = d.acts_for {
            return self.misplay(&e, p, options);
        }
        let wanted = |o: &ObjectId| e.wanted(*o);
        let first = |c: Choice| find(options, &c).unwrap_or(0);
        match &d.kind {
            DecisionKind::Mulligan { taken } => {
                // A new hand that costs nothing is better than a mulligan.
                let free = options.iter().find(|c| matches!(c, Choice::Special { .. })).cloned();
                first(match self.keep(view, *taken) {
                    true => Choice::Keep,
                    false => free.unwrap_or(Choice::Mulligan),
                })
            }
            DecisionKind::Priority => self.priority(view, options),
            DecisionKind::ChooseMode => {
                let count = |list: &[usize], m: &usize| list.iter().filter(|n| *n == m).count();
                let chosen = view.announcing.as_ref().map_or(vec![], |a| a.modes.clone());
                let planned = self.doing.as_ref().map_or(vec![], |p| p.modes.clone());
                let mut open = planned.iter().filter(|m| count(&planned, m) > count(&chosen, m));
                open.find_map(|m| find(options, &Choice::Mode(*m)))
                    .or(find(options, &Choice::Done))
                    .unwrap_or(0)
            }
            DecisionKind::ChooseCost { .. } => {
                let planned = self.doing.as_ref().and_then(|p| p.pays);
                planned.and_then(|i| find(options, &Choice::Mode(i))).unwrap_or(0)
            }
            // As little as possible.
            DecisionKind::PayExtra { .. } if matches!(options[0], Choice::Number(_)) => 0,
            DecisionKind::PayExtra { name, .. } => {
                let times = |list: &[(String, u32)]| list.iter().find(|p| p.0 == *name).map_or(0, |p| p.1);
                let paid = view.announcing.as_ref().map_or(0, |a| times(&a.cast.paid));
                first(match &self.doing {
                    Some(p) if times(&p.paid) <= paid => Choice::No,
                    _ => Choice::Yes,
                })
            }
            DecisionKind::ChooseX => {
                let x = self.doing.as_ref().map(|p| p.x);
                x.and_then(|x| find(options, &Choice::Number(x)))
                    .unwrap_or(options.len() - 1)
            }
            DecisionKind::ChooseTarget { source, index } => self.target(&e, *source, *index, options),
            DecisionKind::NewTarget { item, old } => new_target(&e, *item, *old, options),
            DecisionKind::PayMana { .. } => first(Choice::AutoPay),
            DecisionKind::DeclareAttackers => self.attack(&e, options),
            DecisionKind::DeclareBlockers => self.block(&e, options),
            DecisionKind::FormBands => best(options, |c| match c {
                Choice::Band { creature, with } => combat::band_worth(&e, *creature, *with),
                _ => 0.0,
            }),
            // With a band one says oneself what happens to it.
            DecisionKind::AssignDamage {
                attacker,
                to: Target::Object(o),
                remaining,
            } if view.card(*o).is_some_and(|c| c.now.controller == view.viewer) => {
                let all = combat::takes_best(&e, *attacker, *remaining) == Some(*o);
                best(options, |c| match c {
                    Choice::Number(n) if all => *n as f32,
                    Choice::Number(n) => -(*n as f32),
                    _ => 0.0,
                })
            }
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
            // What cannot attack anyway is best for tapping.
            DecisionKind::PayWith { .. } => best(options, |c| match c {
                Choice::Object(o) => {
                    -wanted(o)
                        - if view.card(*o).is_some_and(|c| c.sick) {
                            0.0
                        } else {
                            5.0
                        }
                }
                _ => 0.0,
            }),
            DecisionKind::ChooseToManifest => best(options, |c| match c {
                Choice::Object(o) => {
                    let def = view.card(*o).map(|c| e.db.card(c.card));
                    def.map_or(0.0, |d| if d.is(CardType::Creature) { e.card(d) } else { 0.0 })
                }
                _ => 0.0,
            }),
            DecisionKind::LeaveTapped if options.contains(&Choice::Done) => first(Choice::Done),
            DecisionKind::LeaveTapped => best(options, |c| match c {
                Choice::Object(o) => -wanted(o),
                _ => 0.0,
            }),
            // It is hard to block with little power.
            DecisionKind::RingBearer => best(options, |c| match c {
                Choice::Object(o) => view.card(*o).map_or(0.0, |c| {
                    let evades = c.now.has(&Keyword::Flying) || c.now.has(&Keyword::Menace);
                    let stays = c.now.has(&Keyword::Defender);
                    f32::from(evades) * 2.0 - f32::from(stays) * 5.0 - 0.5 * c.now.pow() as f32
                }),
                _ => 0.0,
            }),
            DecisionKind::Venture { .. } => {
                let me = view.me();
                let here = me.status.dungeon.and_then(|(id, _)| view.card(id));
                best(options, |c| {
                    let Choice::Word(name) = c else { return 0.0 };
                    let card = here.map(|c| c.card).or_else(|| e.db.find(name));
                    let rooms = card.map_or(&[][..], |c| &e.db.card(c).rooms);
                    let at = rooms.iter().position(|r| r.name == *name).unwrap_or(0);
                    way_down(&e, rooms, at)
                })
            }
            DecisionKind::ToBottom | DecisionKind::ToGraveyard => best(options, |c| match c {
                Choice::Object(o) => 1.8 - wanted(o),
                _ => 0.0,
            }),
            // The last pick ends up above the others.
            DecisionKind::OrderTop { .. } => best(options, |c| match c {
                Choice::Object(o) => -wanted(o),
                _ => 0.0,
            }),
            DecisionKind::Search | DecisionKind::KeepLegend | DecisionKind::LastExiled { .. } => {
                best(options, |c| match c {
                    Choice::Object(o) => wanted(o),
                    _ => -1.0,
                })
            }
            DecisionKind::AttachTo { aura } => {
                let bonus = view.card(*aura).map_or(1.0, |a| e.host_bonus(e.db.card(a.card)));
                best(options, |c| match c {
                    Choice::Object(o) => view.card(*o).map_or(0.0, |c| {
                        let side = if c.now.controller == e.you { 1.0 } else { -1.0 };
                        side * bonus.signum() * (1.0 + e.permanent(c))
                    }),
                    Choice::Player(p) => (view.card(*aura))
                        .and_then(|a| cursed(&e, e.db.card(a.card)))
                        .map_or(0.0, |q| (q == *p).into()),
                    _ => 0.0,
                })
            }
            DecisionKind::MergeOnTop { spell, with } => {
                // The creature on top gives its power and toughness.
                let size = |id: &ObjectId| view.card(*id).map_or(0, |c| c.now.pow() + c.now.tough());
                first(if size(spell) > size(with) {
                    Choice::Yes
                } else {
                    Choice::No
                })
            }
            DecisionKind::May { source, effects, .. } => {
                let e = e.with_source(view.card(*source));
                let good = match effects.iter().any(copies_this) {
                    true => another_copy(&e, *source) > 0.1,
                    false => e.effects(effects) >= 0.0,
                };
                first(if good && self.agree(view, *source, effects) {
                    Choice::Yes
                } else {
                    Choice::No
                })
            }
            DecisionKind::Divide { target, remaining } => self.divide(&e, *target, *remaining, options),
            DecisionKind::ChooseCounters { object, moved, .. } => {
                best(options, |c| e.pick_counters(*object, *moved, c))
            }
            DecisionKind::Proliferate => best(options, |c| match c {
                Choice::Target(t) => e.more_counters(*t),
                _ => 0.0,
            }),
            DecisionKind::Pick { source, then, .. } => {
                let e = e.with_source(view.card(*source));
                best(options, |c| match c {
                    Choice::Object(o) => self.pick_value(&e, *o, then),
                    _ => 0.0,
                })
            }
            DecisionKind::WhichNext { .. } => 0,
            DecisionKind::InsteadOfDraw { instead } | DecisionKind::InsteadOfLosing { instead } => {
                let worth = |c: &Choice| {
                    let (Choice::Object(o) | Choice::Replacement { source: o, .. }) = c else {
                        return CARD;
                    };
                    let i = options.iter().position(|x| x == c).unwrap_or(0);
                    e.clone().with_source(view.card(*o)).effects(&instead[i])
                };
                best(options, worth)
            }
            DecisionKind::ChoosePile { source, piles, then } => {
                let e = e.with_source(view.card(*source));
                let worth = |pile: &[ObjectId]| pile.iter().map(|o| self.pick_value(&e, *o, then)).sum::<f32>();
                usize::from(worth(&piles[1]) > worth(&piles[0]))
            }
            DecisionKind::Vote {
                source,
                player,
                votes,
                then,
                ..
            } => {
                let (card, you) = (view.card(*source), e.you);
                let whose = card.map_or(e.you, |c| c.now.controller);
                let e = Eval::new(view, &self.db, whose).with_source(card);
                let sign = if whose == you { 1.0 } else { -1.0 };
                best(options, |c| match c {
                    // Even a vote that changes nothing can make up for another one.
                    Choice::Done => -0.01,
                    _ => sign * e.vote(*player, c, votes, then),
                })
            }
            DecisionKind::Choose { source, topic, .. } => {
                let e = e.with_source(view.card(*source));
                best(options, |c| e.choice(*topic, c))
            }
            DecisionKind::ChooseCopy { .. } => best(options, |c| match c {
                Choice::Object(o) => view.card(*o).map_or(0.0, |c| e.permanent(c)),
                Choice::Target(Target::Object(o)) => view.card(*o).map_or(0.0, |c| e.permanent(c)),
                _ => 0.0,
            }),
            // Mana is for this turn only, and nothing it paid so far comes back.
            DecisionKind::PayToSave { item, pay, .. } => {
                let saved = view.stack.iter().find(|i| i.id == *item);
                let worth = saved.map_or(0.0, |i| e.stack_item(i)).max(0.5);
                first(if worth + e.extra_costs(&pay.0) > 0.0 {
                    Choice::Yes
                } else {
                    Choice::No
                })
            }
            DecisionKind::MayPay {
                source,
                pay,
                then,
                otherwise,
                ..
            } => {
                let e = e.with_source(view.card(*source));
                let good = e.effects(then) + e.costs(pay) > e.effects(otherwise);
                first(if good && self.agree(view, *source, then) {
                    Choice::Yes
                } else {
                    Choice::No
                })
            }
            // From a hand it costs no more than before.
            DecisionKind::OntoLibrary { .. } => first(Choice::No),
            // Its own effects, then what has no source, then those of others.
            DecisionKind::OrderReplacements { damage } => best(options, |c| match c {
                Choice::Replacement { source, .. } if *source == damage.source => 0.0,
                Choice::Replacement { source, .. }
                    if view.card(*source).is_some_and(|c| c.now.controller == view.viewer) =>
                {
                    1.0
                }
                _ => -1.0,
            }),
            // What the card says itself is good for its owner, and what others do
            // with it is not.
            DecisionKind::InsteadOfGraveyard { object } => best(options, |c| match c {
                Choice::Replacement { source, .. } if source == object => 2.0,
                Choice::Replacement { source, .. }
                    if view.card(*source).is_some_and(|c| c.now.controller == view.viewer) =>
                {
                    1.0
                }
                Choice::Replacement { .. } => -1.0,
                _ => 0.0,
            }),
            DecisionKind::CommandZone { to, .. } => first(if *to == Zone::Hand { Choice::No } else { Choice::Yes }),
            // Words don't cost a permanent.
            DecisionKind::SaveIt { .. } => best(options, |c| match c {
                Choice::Object(o) => -view.card(*o).map_or(0.0, |c| e.permanent(c)),
                _ => 0.0,
            }),
            // It was worth a card before, and does not cost the card.
            DecisionKind::Splice { .. } => 0,
            // Chance says whom it would block.
            DecisionKind::PutIntoPile { .. } => first(Choice::Number(0)),
            DecisionKind::UseManaAbility { .. } => 0,
            DecisionKind::MayCast { free, .. } => {
                // Without the mana cost, others may still take mana.
                let mana = mana::available(&e);
                let plans = (0..options.len()).filter_map(|i| self.candidate(&e, i, &options[i], mana));
                let plan = plans.max_by(|a, b| a.plan.value.total_cmp(&b.plan.value));
                match plan {
                    Some(c) if c.plan.value > if *free { -1.2 } else { 0.0 } => {
                        self.doing = Some(c.plan);
                        c.option
                    }
                    _ => {
                        let land = |c: &Choice| matches!(c, Choice::PlayLand(_) | Choice::PlayLandAs { .. });
                        options.iter().position(land).unwrap_or(first(Choice::No))
                    }
                }
            }
            // The most expensive ones are the best, but a size should be a gain.
            DecisionKind::ChooseSticker { .. } => {
                let mine = |c: &&CardView| c.owner == e.you && c.now.is_creature();
                let mine: Vec<&CardView> = view.battlefield.iter().filter(mine).collect();
                best(options, |c| match c {
                    Choice::Sticker(s) if s.kind == StickerKind::PowerAndToughness => {
                        let gains = mine.iter().map(|c| larger(s, c));
                        gains.fold(-1.0, f32::max) - 0.5 * s.cost as f32
                    }
                    Choice::Sticker(s) => 0.1 + s.cost as f32 / 3.0,
                    _ => 0.0,
                })
            }
            DecisionKind::StickOn { sticker } => best(options, |c| match c {
                Choice::Object(o) => view.card(*o).map_or(0.0, |c| match sticker.kind {
                    StickerKind::PowerAndToughness => larger(sticker, c),
                    _ => e.permanent(c),
                }),
                _ => 0.0,
            }),
            // The first option of anything else is always legal.
            _ => 0,
        }
    }
}

/// How much larger this creature is with a power and toughness sticker.
fn larger(s: &StickerView, c: &CardView) -> f32 {
    let size: i32 = s.text.split('/').filter_map(|n| n.parse::<i32>().ok()).sum();
    match c.now.is_creature() {
        true => (size - c.now.pow() - c.now.tough()) as f32,
        false => -1.0,
    }
}

/// What it is worth to go into this room and on from there.
fn way_down(e: &Eval, rooms: &[Room], at: usize) -> f32 {
    let Some(r) = rooms.get(at) else { return 0.0 };
    let here = pick_targets(e, &r.body.targets, &r.body.effects).0;
    let on = r.next.iter().map(|n| way_down(e, rooms, *n)).reduce(f32::max);
    here + 0.8 * on.unwrap_or(0.0)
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
    let mut now = e.guarded(effects);
    for (i, s) in specs.iter().enumerate() {
        let (least, most) = (e.number(&s.min).max(0) as usize, e.number(&s.max).max(0) as usize);
        let mut open = e.legal_targets(&s.what);
        if s.another {
            open.retain(|t| !e.targets.iter().flatten().any(|u| u == t));
        }
        while e.targets[i].len() < most {
            let mut top: Option<(f32, usize)> = None;
            for (n, t) in open.iter().enumerate() {
                e.targets[i].push(*t);
                let v = e.guarded(effects);
                e.targets[i].pop();
                if top.is_none_or(|b| v > b.0) {
                    top = Some((v, n));
                }
            }
            let needed = e.targets[i].len() < least;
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

/// The best other target for something on the stack.
fn new_target(e: &Eval, item: ObjectId, old: Target, options: &[Choice]) -> usize {
    let Some(item) = e.view.stack.iter().find(|i| i.id == item) else {
        return 0;
    };
    let slot = |p: &Part| {
        let at = |list: &Vec<Target>| list.iter().position(|t| *t == old);
        p.targets.iter().enumerate().find_map(|(i, list)| Some((i, at(list)?)))
    };
    let Some((part, (i, n))) = item.parts.iter().find_map(|p| Some((p, slot(p)?))) else {
        return 0;
    };
    // Somebody else's should do its controller as little good as possible.
    let sign = if item.controller == e.you { 1.0 } else { -1.0 };
    let mut e = e.clone();
    (e.you, e.x, e.cast) = (item.controller, item.x, item.cast.clone());
    e.spare = e.spare.filter(|_| sign > 0.0);
    best(options, |c| {
        let Choice::Target(t) = c else { return 0.0 };
        let mut targets = part.targets.clone();
        targets[i][n] = *t;
        let mut e = e.clone();
        e.set_targets(&part.specs, targets);
        sign * e.guarded(&part.effects)
    })
}

/// What it costs to cast this, besides the mana of the spell itself.
fn cast_costs<'a>(e: &'a Eval, object: ObjectId, way: usize) -> Option<&'a [Cost]> {
    let w = e.view.casting.iter().find(|w| w.object == object && w.way == way)?;
    Some(&w.costs.0)
}

/// How many costs there are to choose from, if one of several has to be paid.
fn alternatives(costs: &[Cost]) -> Option<usize> {
    costs.iter().find_map(|c| match c {
        Cost::OneOf(all) => Some(all.len()),
        _ => None,
    })
}

/// The costs if this one of the alternatives is paid, and how much mana it adds to the rest.
/// `None` if that can't be paid.
fn paying(e: &Eval, costs: &[Cost], rest: u32, mana: u32, pays: Option<usize>) -> Option<(u32, Vec<Cost>)> {
    let mut all = costs.to_vec();
    let at = all.iter().position(|c| matches!(c, Cost::OneOf(_)));
    let (Some(at), Some(pays)) = (at, pays) else {
        return Some((0, all));
    };
    let Cost::OneOf(ways) = all.remove(at) else { return None };
    let way = ways.get(pays)?;
    let more = way.mana().with_x(0).mana_value();
    if more > 0 && rest + more > mana || !e.affords(way) {
        return None;
    }
    all.extend(way.rest().cloned());
    Some((more, all))
}

/// What a spell for this much mana has to bring.
pub(crate) fn price(mana: u32) -> f32 {
    1.2 + 0.4 * mana as f32
}

/// What it costs to use so much of this mana before the main phase after combat: the
/// permanents that can't be cast then.
pub(crate) fn delays(e: &Eval, mana: u32, used: u32) -> f32 {
    0.7 * (mana::later(e, mana) - mana::later(e, mana.saturating_sub(used)))
}

/// Whether the spell that resolves copies itself with this.
fn copies_this(e: &Effect) -> bool {
    match e {
        Effect::CopySpell { what, .. } => *what == Sel::This,
        Effect::May { effects, .. } => effects.iter().any(copies_this),
        Effect::Pay { then, .. } => then.iter().any(copies_this),
        _ => false,
    }
}

/// What one more copy of the spell that resolves is worth with the best targets.
fn another_copy(e: &Eval, spell: ObjectId) -> f32 {
    let card = e.view.stack.iter().find(|s| s.id == spell).and_then(|s| s.card);
    let spell = card.and_then(|c| e.db.card(c).spell.as_ref());
    let Some(body) = spell else { return 1.0 };
    let once: Vec<Effect> = body.effects.iter().filter(|x| !copies_this(x)).cloned().collect();
    pick_targets(e, &body.targets, &once).0
}

/// Optional costs that this much mana can pay for as well.
fn affordable(e: &Eval, optional: &[OptionalCost], mut mana: u32) -> Vec<(String, u32)> {
    let mut out = vec![];
    for o in optional {
        let each = o.cost.mana().mana_value();
        let most = if o.repeat && each > 0 { mana / each } else { 1 };
        // Giving up more than a card is rarely a good extra.
        if each * most <= mana && most > 0 && e.extra_costs(&o.cost.0) > -2.0 {
            mana -= each * most;
            out.push((o.name.clone(), most));
        }
    }
    out
}

fn extra_mana(optional: &[OptionalCost], paid: &[(String, u32)]) -> u32 {
    let price = |name: &str| {
        let o = optional.iter().find(|o| o.name == name);
        o.map_or(0, |o| o.cost.mana().mana_value())
    };
    paid.iter().map(|(name, times)| times * price(name)).sum()
}

/// Whether a permanent cast this way does not stay, as with evoke or dash.
fn leaves_again(def: &CardDef, way: &str) -> bool {
    let this_way = Condition::CastAs(way.into());
    let gone = |e: &Effect| {
        let what = match e {
            Effect::SacrificeObjects(s) | Effect::Exile(s) | Effect::ReturnToHand(s) => s,
            _ => return false,
        };
        *what == Sel::This
    };
    !way.is_empty()
        && def.abilities.iter().any(|a| match &**a {
            Ability::Triggered(t) => t.condition.as_ref() == Some(&this_way) && t.body.effects.iter().any(gone),
            _ => false,
        })
}

/// The player that an Aura like this is best attached to: the opponent with
/// the most life, or this player if it only gives another step.
fn cursed(e: &Eval, def: &CardDef) -> Option<PlayerId> {
    let more = |b: &Body| {
        b.effects
            .iter()
            .any(|x| matches!(x, Effect::ExtraPhases(_) | Effect::ExtraSteps { .. }))
    };
    let helps = |a: &Arc<Ability>| matches!(&**a, Ability::Triggered(t) if more(&t.body));
    match def.enchant_player {
        Some(Who::Any) if def.abilities.iter().any(helps) => Some(e.you),
        _ => e.opponents().max_by_key(|p| p.life).map(|p| p.id),
    }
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
    let options = e.legal_targets(&TargetKind::Permanent(what.clone())).into_iter();
    let open = options.filter_map(|t| {
        let (toll, ward) = e.toll(&[vec![t]])?;
        Some((score(&t) + toll, ward, t))
    });
    let top = open.max_by(|a, b| a.0.total_cmp(&b.0));
    Plan {
        value: top.map_or(f32::MIN, |t| t.0 - 0.5),
        ward: top.map_or(0, |t| t.1),
        targets: vec![top.into_iter().map(|t| t.2).collect()],
        ..Plan::default()
    }
}

/// Whether it has targets that are not only players.
pub(crate) fn could_hit_creatures(b: &Body) -> bool {
    let mut all = b.targets.iter().chain(b.modes.iter().flat_map(|m| &m.targets));
    all.any(|s| !matches!(s.what, TargetKind::Player(_) | TargetKind::PlayerWho(_)))
}

/// This effect, and those that it runs at once if something is so.
fn inside<'a>(e: &'a Effect, out: &mut Vec<&'a Effect>) {
    out.push(e);
    let parts: [&[Effect]; 2] = match e {
        Effect::If { then, otherwise, .. } => [then, otherwise],
        Effect::May { effects, otherwise, .. } => [effects, otherwise],
        Effect::ForEach { effects, .. } | Effect::Repeat { effects, .. } => [effects, &[]],
        _ => return,
    };
    parts.into_iter().flatten().for_each(|e| inside(e, out));
}

/// Whether all that this does to creatures is that they can't be blocked well.
fn only_evades(all: &[&Effect]) -> bool {
    let evades = |m: &Modification| match m {
        Modification::AddKeyword(Keyword::Flying | Keyword::Menace) => true,
        Modification::AddKeyword(Keyword::Named(k)) => {
            matches!(
                &*k.name,
                "fear" | "intimidate" | "shadow" | "horsemanship" | "skulk" | "landwalk"
            )
        }
        Modification::Rule(Restriction::CantBeBlocked | Restriction::CantBlock) => true,
        _ => false,
    };
    let mut gives = all.iter().filter_map(|x| match x {
        Effect::Modify { gives, .. } => Some(gives),
        _ => None,
    });
    gives.clone().next().is_some() && gives.all(|g| g.iter().all(evades))
}

/// Finds out from the effects when a spell or ability should be used.
pub(crate) fn spell_timing(b: &Body, instant: bool) -> When {
    let mut list = vec![];
    b.effects.iter().for_each(|e| inside(e, &mut list));
    b.modes
        .iter()
        .flat_map(|m| &m.effects)
        .for_each(|e| inside(e, &mut list));
    let all = || list.iter().copied();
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
            } | Effect::Regenerate(_)
        );
        short
            || matches!(
                x,
                Effect::MultiplyPt { .. }
                    | Effect::PreventDamage { .. }
                    | Effect::PreventDivided(_)
                    | Effect::PreventAllCombatDamage
                    | Effect::ChangeDamage { .. }
            )
    };
    let animates = |x: &Effect| matches!(x, Effect::Modify { gives, .. } if gives.contains(&Modification::AddType(CardType::Creature)));
    if all().any(animates) || instant && only_evades(&list) {
        return When::Early;
    }
    // Growing helps from this turn's attack on, or in the middle of a fight.
    if all().any(|x| {
        matches!(
            x,
            Effect::PutCounters { .. } | Effect::CountersDivided { .. } | Effect::DistributeCounters { .. }
        )
    }) {
        let fights = |x: &Effect| matches!(x, Effect::PutCounters { kind, .. } if kind == counters::PLUS_ONE);
        return match instant && all().any(fights) {
            true => When::Combat,
            false => When::Early,
        };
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
            // One alone can be paid, or it would not be offered.
            if cost > mana && set.count_ones() > 1 || twice {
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
