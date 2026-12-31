//! Casting spells, activating abilities, choosing targets and paying costs
//! (rules 601, 602, 603.3), and resolving (rule 608).

use crate::card::*;
use crate::chars::*;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::mana::{self, ManaCost, ManaPool, ManaSource, Payment};
use crate::types::*;
use crate::view::Announcement;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum CastKind {
    Spell { flashback: bool },
    Ability { index: usize },
    Trigger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Stage {
    Modes,
    Kicker,
    X,
    Targets,
    Divide,
    CostChoices,
    Mana,
    Finish,
}

/// A spell or ability on its way to the stack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Casting {
    kind: CastKind,
    stage: Stage,
    body: Body,
    condition: Option<Condition>,
    ctx: EffectCtx,
    modes: Vec<usize>,
    parts: Vec<Part>,
    /// How many target slots are settled.
    slots: usize,
    mana: ManaCost,
    kicker: Option<ManaCost>,
    costs: Vec<Cost>,
    /// Where a spell is cast from.
    from: Zone,
    /// Objects chosen for each entry of `costs`.
    chosen: Vec<Vec<ObjectId>>,
}

impl Casting {
    pub fn controller(&self) -> PlayerId {
        self.ctx.controller
    }
    pub fn new(kind: CastKind, body: Body, condition: Option<Condition>, ctx: EffectCtx) -> Self {
        Casting {
            kind,
            stage: Stage::Modes,
            body,
            condition,
            ctx,
            modes: vec![],
            parts: vec![],
            slots: 0,
            mana: ManaCost::default(),
            kicker: None,
            costs: vec![],
            from: Zone::Hand,
            chosen: vec![],
        }
    }
}

/// What a card costs. For free, also cards without a mana cost can be cast
/// (rule 118.6a), but never lands.
fn cost_with(def: &CardDef, free: bool) -> Option<ManaCost> {
    if free {
        (!def.is(CardType::Land)).then(ManaCost::default)
    } else {
        def.cost.clone()
    }
}

/// What a spell does as far as targets are concerned. Auras target.
fn spell_body(def: &CardDef) -> Body {
    match (&def.spell, &def.enchant) {
        (Some(b), _) => b.clone(),
        (None, Some(f)) => Body {
            targets: vec![TargetSpec {
                what: TargetKind::Permanent(f.clone()),
                min: 1,
                max: 1,
                another: false,
                divide: None,
            }],
            choose: 1,
            ..Body::default()
        },
        _ => Body::default(),
    }
}

impl Game {
    pub(crate) fn announcement(&self, c: &Casting) -> Announcement {
        let spell = matches!(c.kind, CastKind::Spell { .. });
        Announcement {
            controller: c.ctx.controller,
            source: c.ctx.source,
            name: self.name(c.ctx.source),
            card: self.objects.get(&c.ctx.source).filter(|_| spell).map(|o| o.face()),
            triggered: c.kind == CastKind::Trigger,
            body: c.body.clone(),
            modes: c.modes.clone(),
            targets: c
                .parts
                .iter()
                .flat_map(|p| p.targets.iter().flatten().copied())
                .collect(),
            x: c.ctx.x,
            kicked: c.ctx.kicked,
        }
    }

    // ---- What is possible ----

    pub(crate) fn can_cast(&self, p: PlayerId, id: ObjectId) -> bool {
        let def = self.db.card(self.objects[&id].card);
        let instant = def.is(CardType::Instant) || def.keywords.contains(&Keyword::Flash);
        (instant || self.sorcery_timing(p)) && self.cost_from_here(p, id).is_some_and(|c| self.can_pay_for(p, id, &c))
    }

    fn can_pay_for(&self, p: PlayerId, id: ObjectId, cost: &ManaCost) -> bool {
        let def = self.db.card(self.objects[&id].card);
        let mana = self.adjusted_cost(p, id, cost.with_x(0));
        self.body_possible(&spell_body(def), id, p) && self.payable(p, id, &mana, &def.additional_costs, &[])
    }

    /// A permission to play this card from an unusual place, free if possible.
    fn permission(&self, p: PlayerId, id: ObjectId) -> Option<&Permission> {
        let mine = self.permissions.iter().filter(|x| x.object == id && x.player == p);
        mine.max_by_key(|x| x.free)
    }

    /// The mana cost of casting a card from where it is, if that is allowed.
    fn cost_from_here(&self, p: PlayerId, id: ObjectId) -> Option<ManaCost> {
        let o = &self.objects[&id];
        let def = self.db.card(o.card);
        let cost = def.cost.clone();
        if let Some(x) = self.permission(p, id) {
            return cost_with(def, x.free);
        }
        match o.zone {
            _ if o.owner != p => None,
            Zone::Hand => cost,
            Zone::Graveyard => def.flashback.clone(),
            Zone::Command => cost.map(|c| c.plus(&ManaCost::generic(self.commander_tax(id)))),
            _ => None,
        }
    }

    /// Abilities of `id` that `p` can activate now, apart from simple mana
    /// abilities, which [`Game::mana_choices`] lists.
    pub(crate) fn activatable(&self, p: PlayerId, id: ObjectId) -> Vec<usize> {
        let o = &self.objects[&id];
        let Some(c) = self.look().chars(id) else { return vec![] };
        let mut out = vec![];
        for (i, a) in c.abilities.iter().enumerate() {
            let Ability::Activated(a) = &**a else { continue };
            if a.from != o.zone || simple_mana(a).is_some() {
                continue;
            }
            if !self.may_activate(a, id, p) {
                continue;
            }
            if (a.sorcery_speed || a.is_loyalty()) && !self.sorcery_timing(p) {
                continue;
            }
            if (a.once_per_turn && o.used_this_turn.contains(&i)) || (a.is_loyalty() && o.loyalty_used) {
                continue;
            }
            if self.body_possible(&a.body, id, p) && self.payable(p, id, &a.mana_cost().with_x(0), &a.cost, &[]) {
                out.push(i);
            }
        }
        out
    }

    /// Cost after static increases and reductions (rule 601.2f).
    fn adjusted_cost(&self, p: PlayerId, spell: ObjectId, mut cost: ManaCost) -> ManaCost {
        let look = self.look();
        let mut by = 0;
        for id in self.controlled_by(p) {
            for a in &self.cache[&id].abilities {
                if let Ability::ChangeCost { spells, by: n } = &**a {
                    if look.matches(
                        spell,
                        spells,
                        Pov {
                            you: p,
                            source: Some(id),
                        },
                    ) {
                        by += n;
                    }
                }
            }
        }
        cost.generic = (cost.generic as i32 + by).max(0) as u32;
        cost
    }

    fn body_possible(&self, b: &Body, source: ObjectId, p: PlayerId) -> bool {
        if b.modes.is_empty() {
            return self.targets_possible(&b.targets, source, p);
        }
        let ok = b
            .modes
            .iter()
            .filter(|m| self.targets_possible(&m.targets, source, p))
            .count();
        ok >= b.choose as usize
    }

    fn targets_possible(&self, specs: &[TargetSpec], source: ObjectId, p: PlayerId) -> bool {
        let lists: Vec<Vec<Target>> = specs.iter().map(|s| self.legal_targets(&s.what, source, p)).collect();
        fits(specs, &lists, 0, &mut vec![vec![]; specs.len()])
    }

    pub(crate) fn legal_targets(&self, kind: &TargetKind, source: ObjectId, p: PlayerId) -> Vec<Target> {
        let mut all: Vec<Target> = vec![];
        match kind {
            TargetKind::AnyTarget => {
                all.extend(self.apnap().into_iter().map(Target::Player));
                all.extend(self.battlefield.iter().map(|o| Target::Object(*o)));
            }
            TargetKind::Permanent(_) => all.extend(self.battlefield.iter().map(|o| Target::Object(*o))),
            TargetKind::Player(_) => all.extend(self.apnap().into_iter().map(Target::Player)),
            TargetKind::Spell(_) => {
                all.extend(self.stack.iter().filter(|i| i.is_spell()).map(|i| Target::Object(i.id)))
            }
            TargetKind::CardIn { zone, .. } => all.extend(
                self.objects
                    .values()
                    .filter(|o| o.zone == *zone)
                    .map(|o| Target::Object(o.id)),
            ),
        }
        all.retain(|t| self.is_legal_target(kind, *t, source, p));
        all
    }

    fn is_legal_target(&self, kind: &TargetKind, t: Target, source: ObjectId, p: PlayerId) -> bool {
        let look = self.look();
        let pov = Pov {
            you: p,
            source: Some(source),
        };
        let permanent = |id: ObjectId| {
            self.cache.get(&id).is_some_and(|c| {
                !c.has(&Keyword::Shroud)
                    && !(c.has(&Keyword::Hexproof) && c.controller != p)
                    && !self.protected(id, source)
            })
        };
        match (kind, t) {
            (TargetKind::AnyTarget, Target::Player(q)) => !self.player(q).lost,
            (TargetKind::AnyTarget, Target::Object(o)) => {
                permanent(o) && (self.cache[&o].is_creature() || self.cache[&o].is(CardType::Planeswalker))
            }
            (TargetKind::Permanent(f), Target::Object(o)) => permanent(o) && look.matches(o, f, pov),
            (TargetKind::Player(w), Target::Player(q)) => {
                !self.player(q).lost
                    && match w {
                        Who::Any => true,
                        Who::You => q == p,
                        Who::Opponent => q != p,
                    }
            }
            (TargetKind::Spell(f), Target::Object(o)) => {
                o != source && self.stack.iter().any(|i| i.id == o && i.is_spell()) && look.matches(o, f, pov)
            }
            (TargetKind::CardIn { zone, filter }, Target::Object(o)) => {
                self.objects.get(&o).is_some_and(|x| x.zone == *zone) && look.matches(o, filter, pov)
            }
            _ => false,
        }
    }

    // ---- Costs ----

    /// Permanents or cards that could pay a cost that needs a choice.
    fn cost_candidates(
        &self,
        p: PlayerId,
        source: ObjectId,
        cost: &Cost,
        all: &[Cost],
    ) -> Option<(Vec<ObjectId>, u32)> {
        match cost {
            Cost::Sacrifice { what, count } => {
                let look = self.look();
                let pov = Pov {
                    you: p,
                    source: Some(source),
                };
                let self_gone = all.contains(&Cost::SacrificeThis) || all.contains(&Cost::ExileThis);
                let c = self
                    .controlled_by(p)
                    .filter(|id| look.matches(*id, what, pov) && !(self_gone && *id == source))
                    .collect();
                Some((c, *count))
            }
            Cost::Discard { count } => Some((
                self.player(p).hand.iter().copied().filter(|c| *c != source).collect(),
                *count,
            )),
            _ => None,
        }
    }

    /// Whether the whole cost can be paid, given the objects `chosen` so far.
    fn payable(
        &self,
        p: PlayerId,
        source: ObjectId,
        mana: &ManaCost,
        costs: &[Cost],
        chosen: &[Vec<ObjectId>],
    ) -> bool {
        let o = &self.objects[&source];
        let pl = self.player(p);
        let mut leaving: Vec<ObjectId> = chosen.iter().flatten().copied().collect();
        let mut busy = vec![];
        let mut life = 0;
        for (i, c) in costs.iter().enumerate() {
            let ok = match c {
                Cost::Mana(_) => true,
                Cost::Tap => {
                    busy.push(source);
                    self.can_tap(source)
                }
                Cost::SacrificeThis | Cost::ExileThis => {
                    leaving.push(source);
                    true
                }
                Cost::DiscardThis => o.zone == Zone::Hand,
                Cost::PayLife(n) => {
                    life += *n as i32;
                    pl.life >= life
                }
                Cost::RemoveCounters { kind, count } => o.counters.get(kind).copied().unwrap_or(0) >= *count,
                Cost::Loyalty(n) => *n >= 0 || o.counters.get(counters::LOYALTY).copied().unwrap_or(0) as i32 >= -n,
                Cost::Sacrifice { .. } | Cost::Discard { .. } => {
                    let (mut cands, count) = self.cost_candidates(p, source, c, costs).unwrap();
                    let have = chosen.get(i).map_or(0, |v| v.len()) as u32;
                    let need = count.saturating_sub(have) as usize;
                    cands.retain(|c| !leaving.contains(c));
                    // Prefer giving up things that would not have to be sacrificed for mana.
                    cands.sort_by_key(|c| self.mana_source(*c).is_some_and(|s| s.sacrifices));
                    let enough = cands.len() >= need;
                    cands.truncate(need);
                    leaving.extend(cands);
                    enough
                }
            };
            if !ok {
                return false;
            }
        }
        self.payment(p, mana, &busy, &leaving).is_some()
    }

    fn can_tap(&self, id: ObjectId) -> bool {
        let o = &self.objects[&id];
        let sick = o.sick
            && self
                .cache
                .get(&id)
                .is_some_and(|c| c.is_creature() && !c.has(&Keyword::Haste));
        o.zone == Zone::Battlefield && !o.tapped && !sick
    }

    /// The simple mana abilities of a permanent that could be used now.
    fn mana_source(&self, id: ObjectId) -> Option<ManaSource> {
        let c = self.cache.get(&id)?;
        let mut s = ManaSource {
            object: id,
            alternatives: vec![],
            abilities: vec![],
            sacrifices: false,
        };
        for (i, a) in c.abilities.iter().enumerate() {
            let Ability::Activated(a) = &**a else { continue };
            let Some((mana, times)) = simple_mana(a) else { continue };
            if !self.can_tap(id) || !self.may_activate(a, id, c.controller) {
                continue;
            }
            let ctx = EffectCtx::new(id, c.controller);
            let times = self.look().value(times, &ctx).max(0) as u32;
            if times == 0 {
                continue;
            }
            s.sacrifices |= a.cost.contains(&Cost::SacrificeThis);
            for m in mana {
                s.alternatives.push(m.as_mana().times(times));
                s.abilities.push(i);
            }
        }
        (!s.alternatives.is_empty()).then_some(s)
    }

    /// `busy` objects cannot be tapped; `leaving` ones cannot be sacrificed.
    fn mana_sources(&self, p: PlayerId, busy: &[ObjectId], leaving: &[ObjectId]) -> Vec<ManaSource> {
        self.controlled_by(p)
            .filter(|id| !busy.contains(id))
            .filter_map(|id| self.mana_source(id))
            .filter(|s| !(s.sacrifices && leaving.contains(&s.object)))
            .collect()
    }

    pub(crate) fn mana_choices(&self, p: PlayerId, busy: &[ObjectId], leaving: &[ObjectId]) -> Vec<Choice> {
        let mut out = vec![];
        for s in self.mana_sources(p, busy, leaving) {
            for (mana, ability) in s.alternatives.iter().zip(&s.abilities) {
                out.push(Choice::TapForMana {
                    object: s.object,
                    ability: *ability,
                    mana: *mana,
                });
            }
        }
        out
    }

    /// A way to pay, if there is one.
    pub(crate) fn payment(
        &self,
        p: PlayerId,
        cost: &ManaCost,
        busy: &[ObjectId],
        leaving: &[ObjectId],
    ) -> Option<(Payment, Vec<ManaSource>)> {
        let sources = self.mana_sources(p, busy, leaving);
        mana::solve(&self.player(p).mana, &sources, cost).map(|x| (x, sources))
    }

    /// Mana abilities resolve at once, without the stack (rule 605.3b).
    pub(crate) fn use_mana_ability(&mut self, p: PlayerId, id: ObjectId, ability: usize, mana: ManaPool) {
        let sacrifice = matches!(&*self.cache[&id].abilities[ability], Ability::Activated(a) if a.cost.contains(&Cost::SacrificeThis));
        self.tap(id);
        self.add_mana(p, id, mana);
        if sacrifice {
            self.sacrifice(p, vec![id]);
        }
        self.refresh();
    }

    /// One round of paying mana. Returns true when the cost is paid; otherwise
    /// a decision is pending and `again` follows it.
    pub(crate) fn pay_mana(
        &mut self,
        p: PlayerId,
        cost: &ManaCost,
        busy: &[ObjectId],
        leaving: &[ObjectId],
        answer: Option<Choice>,
        again: impl FnOnce(ManaCost) -> Task,
    ) -> bool {
        if let Some(Choice::TapForMana { object, ability, mana }) = answer {
            self.use_mana_ability(p, object, ability, mana);
        }
        let from_pool = mana::solve(&self.player(p).mana, &[], cost);
        let spend = match from_pool {
            Some(pay) => pay.spend,
            None if answer == Some(Choice::AutoPay) => {
                let (pay, sources) = self.payment(p, cost, busy, leaving).expect("the cost was payable");
                for (s, a) in &pay.uses {
                    let s = &sources[*s];
                    self.use_mana_ability(p, s.object, s.abilities[*a], s.alternatives[*a]);
                }
                pay.spend
            }
            None => {
                let mut options = vec![Choice::AutoPay];
                let sources = self.mana_sources(p, busy, leaving);
                for (i, s) in sources.iter().enumerate() {
                    let mut rest = sources.clone();
                    rest.remove(i);
                    for (m, ability) in s.alternatives.iter().zip(&s.abilities) {
                        // Only offer what still leads to a full payment.
                        let mut pool = self.player(p).mana;
                        pool.add(m);
                        if mana::solve(&pool, &rest, cost).is_some() {
                            options.push(Choice::TapForMana {
                                object: s.object,
                                ability: *ability,
                                mana: *m,
                            });
                        }
                    }
                }
                self.ask(
                    p,
                    DecisionKind::PayMana { cost: cost.to_string() },
                    options,
                    again(cost.clone()),
                );
                return false;
            }
        };
        self.players[p.0 as usize].mana.subtract(&spend);
        true
    }

    // ---- The casting process ----

    pub(crate) fn begin_cast(&mut self, p: PlayerId, id: ObjectId) {
        let flashback = self.objects[&id].zone == Zone::Graveyard && self.permission(p, id).is_none();
        let cost = self.cost_from_here(p, id).unwrap_or_default();
        self.cast_for(p, id, cost, flashback);
    }

    /// Starts casting a card for this cost, from wherever it is. Returns the spell.
    fn cast_for(&mut self, p: PlayerId, id: ObjectId, cost: ManaCost, flashback: bool) -> ObjectId {
        let o = &self.objects[&id];
        let def = self.db.card(o.card).clone();
        let from = o.zone;
        let new = self.move_objects(vec![Move {
            controller: Some(p),
            ..Move::new(id, Zone::Stack)
        }])[0]
            .expect("cards keep existing on the stack");
        let mut c = Casting::new(
            CastKind::Spell { flashback },
            spell_body(&def),
            None,
            EffectCtx::new(new, p),
        );
        c.mana = cost;
        c.kicker = def.kicker.clone();
        c.costs = def.additional_costs.clone();
        c.from = from;
        self.agenda.push(Task::Cast(Box::new(c)));
        new
    }

    /// Offers cards for casting while something else resolves (rule 608.2g).
    pub(crate) fn may_cast(
        &mut self,
        player: PlayerId,
        mut objects: Vec<ObjectId>,
        free: bool,
        mut cast: Vec<Target>,
        answer: Option<Choice>,
    ) {
        let cost = |g: &Game, id: ObjectId| cost_with(g.db.card(g.objects[&id].card), free);
        match answer {
            Some(Choice::Cast(id)) => {
                objects.remove(0);
                let at = self.agenda.len();
                let cost = cost(self, id).unwrap_or_default();
                cast.push(Target::Object(self.cast_for(player, id, cost, false)));
                let next = Task::MayCast {
                    player,
                    objects,
                    free,
                    cast,
                };
                self.agenda.insert(at, next);
                return;
            }
            Some(_) => {
                objects.remove(0);
            }
            None => {}
        }
        while let Some(&object) = objects.first() {
            let there = self
                .objects
                .get(&object)
                .is_some_and(|o| !matches!(o.zone, Zone::Battlefield | Zone::Stack));
            if there && cost(self, object).is_some_and(|c| self.can_pay_for(player, object, &c)) {
                self.ask(
                    player,
                    DecisionKind::MayCast { object, free },
                    vec![Choice::Cast(object), Choice::No],
                    Task::MayCast {
                        player,
                        objects,
                        free,
                        cast,
                    },
                );
                return;
            }
            objects.remove(0);
        }
        self.set_last(cast);
    }

    pub(crate) fn begin_activate(&mut self, p: PlayerId, id: ObjectId, index: usize) {
        let ability = self.look().chars(id).unwrap().abilities[index].clone();
        let Ability::Activated(a) = &*ability else { return };
        let mut c = Casting::new(CastKind::Ability { index }, a.body.clone(), None, EffectCtx::new(id, p));
        c.mana = a.mana_cost();
        c.costs = a.cost.clone();
        self.agenda.push(Task::Cast(Box::new(c)));
    }

    /// Runs the casting process until it needs an answer or is complete.
    pub(crate) fn continue_cast(&mut self, mut c: Casting, mut answer: Option<Choice>) {
        let p = c.ctx.controller;
        loop {
            match c.stage {
                Stage::Modes => {
                    if let Some(Choice::Mode(m)) = answer.take() {
                        c.modes.push(m);
                    }
                    if !c.body.modes.is_empty() && c.modes.len() < c.body.choose as usize {
                        let options: Vec<Choice> = (0..c.body.modes.len())
                            .filter(|m| !c.modes.contains(m))
                            .filter(|m| self.targets_possible(&c.body.modes[*m].targets, c.ctx.source, p))
                            .map(Choice::Mode)
                            .collect();
                        if options.is_empty() {
                            return; // Only a trigger gets here; it is removed (rule 603.3c).
                        }
                        self.ask(p, DecisionKind::ChooseMode, options, Task::Cast(Box::new(c)));
                        return;
                    }
                    c.modes.sort();
                    let modes: Vec<Option<usize>> = if c.body.modes.is_empty() {
                        vec![None]
                    } else {
                        c.modes.iter().map(|m| Some(*m)).collect()
                    };
                    for m in modes {
                        let (specs, effects) = c.body.part(m);
                        if !self.targets_possible(specs, c.ctx.source, p) {
                            return;
                        }
                        c.parts.push(Part {
                            specs: specs.to_vec(),
                            effects: effects.to_vec(),
                            targets: vec![vec![]; specs.len()],
                            divided: vec![vec![]; specs.len()],
                        });
                    }
                    c.stage = Stage::Kicker;
                }
                Stage::Kicker => {
                    if let Some(k) = c.kicker.clone() {
                        let with = c.mana.plus(&k);
                        match answer.take() {
                            None => {
                                let total = self.adjusted_cost(p, c.ctx.source, with.with_x(0));
                                if self.payable(p, c.ctx.source, &total, &c.costs, &[]) {
                                    let options = vec![Choice::Yes, Choice::No];
                                    self.ask(p, DecisionKind::PayKicker, options, Task::Cast(Box::new(c)));
                                    return;
                                }
                            }
                            Some(Choice::Yes) => {
                                c.ctx.kicked = true;
                                c.mana = with;
                            }
                            Some(_) => {}
                        }
                    }
                    c.stage = Stage::X;
                }
                Stage::X => {
                    if c.mana.x > 0 {
                        let Some(Choice::Number(x)) = answer.take() else {
                            let mut options = vec![];
                            for x in 0.. {
                                let total = self.final_mana(&c, x);
                                if !self.payable(p, c.ctx.source, &total, &c.costs, &[]) {
                                    break;
                                }
                                options.push(Choice::Number(x));
                            }
                            self.ask(p, DecisionKind::ChooseX, options, Task::Cast(Box::new(c)));
                            return;
                        };
                        c.ctx.x = x;
                    }
                    c.stage = Stage::Targets;
                }
                Stage::Targets => {
                    if !self.choose_targets(&mut c, answer.take()) {
                        return;
                    }
                    c.stage = Stage::Divide;
                }
                Stage::Divide => {
                    if !self.divide(&mut c, answer.take()) {
                        return;
                    }
                    if c.kind == CastKind::Trigger {
                        c.stage = Stage::Finish;
                        continue;
                    }
                    c.mana = self.final_mana(&c, c.ctx.x);
                    c.chosen = vec![vec![]; c.costs.len()];
                    c.stage = Stage::CostChoices;
                }
                Stage::CostChoices => {
                    let next = (0..c.costs.len()).find_map(|i| {
                        let (mut cands, count) = self.cost_candidates(p, c.ctx.source, &c.costs[i], &c.costs)?;
                        cands.retain(|x| !c.chosen.iter().flatten().any(|y| x == y));
                        (c.chosen[i].len() < count as usize).then_some((i, cands))
                    });
                    let Some((i, cands)) = next else {
                        c.stage = Stage::Mana;
                        continue;
                    };
                    if let Some(Choice::Object(o)) = answer.take() {
                        c.chosen[i].push(o);
                        continue;
                    }
                    let options: Vec<Choice> = cands
                        .into_iter()
                        .filter(|o| {
                            let mut chosen = c.chosen.clone();
                            chosen[i].push(*o);
                            self.payable(p, c.ctx.source, &c.mana, &c.costs, &chosen)
                        })
                        .map(Choice::Object)
                        .collect();
                    if options.is_empty() {
                        // Cannot happen for costs checked by `payable`, but never get stuck.
                        self.rewind();
                        return;
                    }
                    let kind = match c.costs[i] {
                        Cost::Discard { .. } => DecisionKind::Discard,
                        _ => DecisionKind::Sacrifice,
                    };
                    self.ask(p, kind, options, Task::Cast(Box::new(c)));
                    return;
                }
                Stage::Mana => {
                    if !c.mana.is_free() {
                        let mut leaving: Vec<ObjectId> = c.chosen.iter().flatten().copied().collect();
                        let mut busy = vec![];
                        for cost in &c.costs {
                            match cost {
                                Cost::Tap => busy.push(c.ctx.source),
                                Cost::SacrificeThis | Cost::ExileThis => leaving.push(c.ctx.source),
                                _ => {}
                            }
                        }
                        let again = c.clone();
                        if !self.pay_mana(p, &c.mana, &busy, &leaving, answer.take(), |_| {
                            Task::Cast(Box::new(again))
                        }) {
                            return;
                        }
                    }
                    self.pay_other_costs(&mut c);
                    c.stage = Stage::Finish;
                }
                Stage::Finish => {
                    self.finish_cast(c);
                    return;
                }
            }
        }
    }

    fn rewind(&mut self) {
        if let Some(s) = self.snapshot.take() {
            *self = *s;
        }
    }

    fn final_mana(&self, c: &Casting, x: u32) -> ManaCost {
        let cost = c.mana.with_x(x);
        match c.kind {
            CastKind::Spell { .. } => self.adjusted_cost(c.ctx.controller, c.ctx.source, cost),
            _ => cost,
        }
    }

    /// Returns false if a decision is pending, or the trigger was dropped.
    fn choose_targets(&mut self, c: &mut Casting, answer: Option<Choice>) -> bool {
        let p = c.ctx.controller;
        let mut answer = answer;
        let mut finished = false;
        // Find the first open slot. `Done` closes the one that was asked about.
        let mut number = 0;
        for part in 0..c.parts.len() {
            let specs = c.parts[part].specs.clone();
            let lists: Vec<Vec<Target>> = specs
                .iter()
                .map(|s| self.legal_targets(&s.what, c.ctx.source, p))
                .collect();
            for (i, s) in specs.iter().enumerate() {
                let index = number;
                number += 1;
                if c.slots > index {
                    continue; // This slot is closed.
                }
                match answer.take() {
                    Some(Choice::Target(t)) => c.parts[part].targets[i].push(t),
                    Some(_) => finished = true,
                    None => {}
                }
                let chosen = &c.parts[part].targets;
                let n = chosen[i].len() as u32;
                // Every target of a divided amount needs at least 1.
                let max = match &s.divide {
                    Some(v) => s.max.min(self.look().value(v, &c.ctx).max(1) as u32),
                    None => s.max,
                };
                let mut options: Vec<Choice> = vec![];
                if !finished && n < max {
                    let open = lists[i].iter().filter(|t| {
                        let mut trial = chosen.clone();
                        if trial[i].contains(t) || (s.another && trial[..i].iter().flatten().any(|x| x == *t)) {
                            return false;
                        }
                        trial[i].push(**t);
                        fits(&specs, &lists, i, &mut trial)
                    });
                    options.extend(open.map(|t| Choice::Target(*t)));
                }
                if !options.is_empty() {
                    if n >= s.min {
                        options.push(Choice::Done);
                    }
                    let kind = DecisionKind::ChooseTarget {
                        source: c.ctx.source,
                        index,
                    };
                    self.ask(p, kind, options, Task::Cast(Box::new(c.clone())));
                    return false;
                }
                finished = false;
                c.slots += 1;
            }
        }
        true
    }

    /// Splits divided amounts among the chosen targets (rule 601.2d).
    fn divide(&mut self, c: &mut Casting, mut answer: Option<Choice>) -> bool {
        for part in 0..c.parts.len() {
            for i in 0..c.parts[part].specs.len() {
                let Some(v) = &c.parts[part].specs[i].divide else {
                    continue;
                };
                let total = self.look().value(v, &c.ctx).max(0) as u32;
                while c.parts[part].divided[i].len() < c.parts[part].targets[i].len() {
                    let p = &c.parts[part];
                    let done = p.divided[i].len();
                    let target = p.targets[i][done];
                    let after = (p.targets[i].len() - done - 1) as u32;
                    let remaining = total.saturating_sub(p.divided[i].iter().map(|d| d.1).sum());
                    let most = remaining.saturating_sub(after);
                    let share = match answer.take() {
                        Some(Choice::Number(n)) => n,
                        _ if after == 0 || most <= 1 => most,
                        _ => {
                            let options = (1..=most).map(Choice::Number).collect();
                            let kind = DecisionKind::Divide { target, remaining };
                            self.ask(c.ctx.controller, kind, options, Task::Cast(Box::new(c.clone())));
                            return false;
                        }
                    };
                    c.parts[part].divided[i].push((target, share));
                }
            }
        }
        true
    }

    fn pay_other_costs(&mut self, c: &mut Casting) {
        let p = c.ctx.controller;
        let source = c.ctx.source;
        let costs = c.costs.clone();
        for (i, cost) in costs.iter().enumerate() {
            match cost {
                Cost::Mana(_) => {}
                Cost::Tap => self.tap(source),
                Cost::SacrificeThis => self.sacrifice(p, vec![source]),
                Cost::ExileThis => {
                    self.move_objects(vec![Move::new(source, Zone::Exile)]);
                }
                Cost::DiscardThis => {
                    self.discard(p, vec![source]);
                }
                Cost::Sacrifice { .. } => {
                    c.ctx.last = c.chosen[i].iter().map(|o| Target::Object(*o)).collect();
                    self.sacrifice(p, c.chosen[i].clone());
                }
                Cost::Discard { .. } => {
                    self.discard(p, c.chosen[i].clone());
                }
                Cost::PayLife(n) => self.lose_life(p, *n),
                Cost::RemoveCounters { kind, count } => self.remove_counters(source, kind, *count),
                Cost::Loyalty(n) => {
                    if *n > 0 {
                        self.put_counters(source, counters::LOYALTY, *n as u32);
                    } else {
                        self.remove_counters(source, counters::LOYALTY, n.unsigned_abs());
                    }
                }
            }
        }
        self.dirty = true;
        self.refresh();
    }

    fn finish_cast(&mut self, mut c: Casting) {
        self.snapshot = None;
        let p = c.ctx.controller;
        let targets: Vec<Target> = c
            .parts
            .iter()
            .flat_map(|p| p.targets.iter().flatten().copied())
            .collect();
        let (id, kind) = match c.kind {
            CastKind::Spell { flashback } => {
                let o = self.objects.get_mut(&c.ctx.source).unwrap();
                o.x = c.ctx.x;
                o.kicked = c.ctx.kicked;
                if let (Zone::Command, Some(i)) = (c.from, o.commander) {
                    self.commanders[i as usize].casts += 1;
                }
                (
                    c.ctx.source,
                    if flashback {
                        StackKind::FlashbackSpell
                    } else {
                        StackKind::Spell
                    },
                )
            }
            CastKind::Ability { index } => {
                if let Some(o) = self.objects.get_mut(&c.ctx.source) {
                    o.used_this_turn.push(index);
                    o.loyalty_used |= c.costs.iter().any(|x| matches!(x, Cost::Loyalty(_)));
                }
                let mana = Activated {
                    condition: None,
                    cost: c.costs.clone(),
                    body: c.body.clone(),
                    sorcery_speed: false,
                    once_per_turn: false,
                    from: Zone::Battlefield,
                };
                if mana.is_mana_ability() {
                    let queue = c.body.effects.into();
                    self.agenda.push(Task::Effects { ctx: c.ctx, queue });
                    return;
                }
                (self.new_id(), StackKind::Activated)
            }
            CastKind::Trigger => (self.new_id(), StackKind::Triggered),
        };
        c.ctx.item = id;
        let source = c.ctx.source;
        self.stack.push(StackItem {
            id,
            controller: p,
            source,
            kind,
            condition: c.condition,
            parts: c.parts,
            ctx: c.ctx,
        });
        match c.kind {
            CastKind::Spell { .. } => {
                let card = self.objects[&id].card;
                self.emit(Event::SpellCast {
                    player: p,
                    spell: id,
                    card,
                    targets: targets.clone(),
                });
            }
            CastKind::Ability { .. } => self.emit(Event::AbilityActivated {
                player: p,
                source,
                item: id,
                targets: targets.clone(),
            }),
            CastKind::Trigger => self.emit(Event::AbilityTriggered {
                player: p,
                source,
                item: id,
                targets: targets.clone(),
            }),
        }
        let mut told = vec![];
        for target in targets {
            if !told.contains(&target) {
                told.push(target);
                self.emit(Event::BecameTarget {
                    target,
                    item: id,
                    by: p,
                });
            }
        }
    }

    // ---- Resolving ----

    pub(crate) fn resolve_top(&mut self) {
        let Some(mut item) = self.stack.last().cloned() else {
            return;
        };
        let id = item.id;
        // Rule 608.2a, 608.2b: recheck the "if" and the targets.
        let mut stopped = item
            .condition
            .as_ref()
            .is_some_and(|c| !self.look().condition(c, &item.ctx));
        let had = item.targets().count();
        for part in &mut item.parts {
            for (spec, list) in part.specs.iter().zip(&mut part.targets) {
                list.retain(|t| self.is_legal_target(&spec.what, *t, item.source, item.controller));
            }
        }
        stopped |= had > 0 && item.targets().count() == 0;
        if stopped {
            self.off_stack(id);
            self.events.push(Event::DidNotResolve { item: id });
            if item.is_spell() {
                self.leave_stack(id, item.kind);
            }
            return;
        }
        self.events.push(Event::Resolved { item: id });
        let permanent = item.is_spell() && self.db.card(self.objects[&id].face()).is_permanent();
        if permanent && self.ask_what_to_copy(id, item.controller, false) {
            return;
        }
        if permanent {
            self.off_stack(id);
            let host = item.targets().next().and_then(Target::object);
            let m = Move {
                controller: Some(item.controller),
                attach: host,
                ..Move::new(id, Zone::Battlefield)
            };
            self.move_objects(vec![m]);
            return;
        }
        if item.is_spell() {
            // The card stays on the stack until everything is done (rule 608.2n).
            self.agenda.push(Task::FinishSpell(id));
        } else {
            self.off_stack(id);
        }
        for part in item.parts.into_iter().rev() {
            let mut ctx = item.ctx.clone();
            if !part.specs.is_empty() {
                ctx.targets = part.targets;
                ctx.divided = part.divided;
            }
            self.agenda.push(Task::Effects {
                ctx,
                queue: part.effects.into(),
            });
        }
    }

    pub(crate) fn finish_spell(&mut self, id: ObjectId) {
        if let Some(item) = self.off_stack(id) {
            self.leave_stack(id, item.kind);
        }
    }

    fn leave_stack(&mut self, id: ObjectId, kind: StackKind) {
        let to = if kind == StackKind::FlashbackSpell {
            Zone::Exile
        } else {
            Zone::Graveyard
        };
        self.move_objects(vec![Move::new(id, to)]);
    }
}

/// `{T}` (and perhaps sacrificing itself) for mana and nothing else. The
/// payment solver understands these; other mana abilities are activated by hand.
fn simple_mana(a: &Activated) -> Option<(&Vec<ManaCost>, &Value)> {
    let cost_ok = a.cost.contains(&Cost::Tap) && a.cost.iter().all(|c| matches!(c, Cost::Tap | Cost::SacrificeThis));
    if !cost_ok || a.from != Zone::Battlefield || a.once_per_turn || a.sorcery_speed || !a.body.modes.is_empty() {
        return None;
    }
    match &a.body.effects[..] {
        [Effect::AddMana { mana, times }] if a.body.targets.is_empty() => Some((mana, times)),
        _ => None,
    }
}

/// Whether slots `from..` can still reach their minimum with different targets
/// where that is needed.
fn fits(specs: &[TargetSpec], lists: &[Vec<Target>], from: usize, chosen: &mut Vec<Vec<Target>>) -> bool {
    let Some(i) = (from..specs.len()).find(|&i| (chosen[i].len() as u32) < specs[i].min) else {
        return true;
    };
    for t in &lists[i] {
        if chosen[i].contains(t) || (specs[i].another && chosen[..i].iter().flatten().any(|x| x == t)) {
            continue;
        }
        chosen[i].push(*t);
        let ok = fits(specs, lists, i, chosen);
        chosen[i].pop();
        if ok {
            return true;
        }
    }
    false
}
