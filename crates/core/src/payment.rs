//! Paying mana costs (rules 601.2g, 601.2h, 605): what there is to pay with,
//! what the engine picks by itself, and paying by hand.

use crate::card::*;
use crate::chars::*;
use crate::costs::*;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::mana::*;
use crate::pricing::{Aims, Priced};
use crate::special::SpecialAction;
use crate::tapped::Yield;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

/// What a cost is paid for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    Spell,
    /// A spell of somebody else.
    Assist,
    Ability,
    Action(SpecialAction),
    Other,
}

impl Filter {
    /// Whether it asks if this optional cost was paid.
    fn about_paid(&self, name: &str) -> bool {
        match self {
            Filter::Paid(n) => n == name,
            Filter::All(all) | Filter::AnyOf(all) => all.iter().any(|f| f.about_paid(name)),
            Filter::Not(f) => f.about_paid(name),
            _ => false,
        }
    }
}

/// For what this player pays of somebody else's spell.
pub(crate) fn assisting(spell: ObjectId, player: PlayerId) -> EffectCtx {
    EffectCtx::new(spell, player)
}

/// Something that has to be paid for.
#[derive(Clone, Copy)]
pub(crate) struct Bill<'a> {
    /// Shows a card that is not cast yet as the spell that it would be.
    pub look: Look<'a>,
    pub ctx: &'a EffectCtx,
    pub what: Purpose,
    /// What can't be tapped for it.
    pub busy: &'a [ObjectId],
    /// Whether X is really the number in `ctx`. If not, any number is fine.
    pub x_known: bool,
}

impl<'a> Bill<'a> {
    pub fn new(look: Look<'a>, ctx: &'a EffectCtx, what: Purpose) -> Self {
        Bill {
            look,
            ctx,
            what,
            busy: &[],
            x_known: false,
        }
    }
}

/// What the other parts of a cost need, so that mana cannot have it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Reserved {
    /// Objects that leave the zone they are in. Before that, they can be tapped.
    pub leaving: Vec<ObjectId>,
    /// Objects that get tapped or untapped, so they have to stay until then.
    pub busy: Vec<ObjectId>,
    pub life: i32,
    /// Generic mana that need not be paid because of what was picked.
    pub saves: u32,
    /// The mana costs of what was picked, which are taken off the cost.
    pub less: ManaCost,
    /// The mana costs of what was picked, which are paid as well.
    pub more: ManaCost,
    /// What mana abilities would have done already, to find out whether the
    /// rest can be paid then.
    pub tapped: Vec<ObjectId>,
    pub gone: Vec<ObjectId>,
    pub used: Vec<(ObjectId, usize)>,
}

/// The mana that paid for something.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Spent {
    pub mana: ManaPool,
    pub snow: u32,
    pub snow_mana: ManaPool,
    pub treasure: u32,
    pub creature: u32,
    pub artifact: u32,
    pub desert: u32,
    pub cave: u32,
    /// For how many symbols life was paid.
    pub with_life: u32,
    pub rules: Vec<Arc<ManaRule>>,
}

/// What came out of one round of paying.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Paid {
    Yes(Spent),
    /// Something else has to happen or be decided first.
    NotYet,
    Impossible,
}

/// A mana ability that the payment solver understands: something limits it,
/// and adding mana is the first thing that it does. Players activate the others
/// like any other ability, and with priority also those that need mana.
pub(crate) struct SimpleMana<'a> {
    mana: &'a [ManaCost],
    of: Option<&'a ManaOf>,
    times: &'a Value,
    mixed: bool,
    rule: &'a Option<Arc<ManaRule>>,
    /// What it does afterwards.
    pub more: &'a [Effect],
    taps: bool,
    /// The object itself leaves.
    pub goes: bool,
    life: Option<&'a Value>,
    counters: Option<(&'a str, &'a Value)>,
    /// Another object is sacrificed, tapped... for it.
    with: Option<&'a Cost>,
    /// It costs mana, before anything changes that.
    mana_cost: bool,
}

impl SimpleMana<'_> {
    /// Whether players can use it at any time in one go.
    pub fn is_free(&self) -> bool {
        !self.mana_cost
    }
}

/// A mana ability that only needs to be described by what it costs and the mana
/// that it adds now.
pub(crate) fn simple_mana<'a>(look: Look, a: &'a Activated, ctx: &EffectCtx) -> Option<SimpleMana<'a>> {
    let [Effect::AddMana {
        who: Sel::You,
        mana,
        of,
        times,
        mixed,
        rule,
    }, more @ ..] = look.branch(&a.body.effects, ctx)
    else {
        return None;
    };
    // Players choose each mana of a large mixed amount on its own.
    if *mixed && !matches!(times, Value::N(n) if *n <= 3) {
        return None;
    }
    if a.sorcery_speed
        || a.instant_speed
        || !matches!(a.from, Zone::Battlefield | Zone::Hand)
        || !a.is_mana_ability()
        || uses_x(&a.cost)
    {
        return None;
    }
    let mut s = SimpleMana {
        mana,
        of: of.as_ref(),
        times,
        mixed: *mixed,
        rule,
        more,
        taps: false,
        goes: false,
        life: None,
        counters: None,
        with: None,
        mana_cost: false,
    };
    for c in &a.cost {
        match c {
            Cost::Mana(m) if m.x == 0 => s.mana_cost = !m.is_free(),
            Cost::Tap => s.taps = true,
            Cost::SacrificeThis | Cost::ExileThis | Cost::ReturnThis | Cost::DiscardThis => s.goes = true,
            Cost::PayLife(v) if s.life.is_none() => s.life = Some(v),
            Cost::RemoveCounters {
                kind: Some(kind),
                count,
                from: None,
            } if s.counters.is_none() => s.counters = Some((kind, count)),
            Cost::Sacrifice {
                count: Value::N(1),
                power: None,
                ..
            }
            | Cost::Return { count: Value::N(1), .. }
            | Cost::Exile { count: Value::N(1), .. }
            | Cost::Discard {
                count: Value::N(1),
                random: false,
                ..
            }
            | Cost::TapOthers {
                count: Value::N(1),
                power: None,
                ..
            } if s.with.is_none() => s.with = Some(c),
            _ => return None,
        }
    }
    let limits = a.once_per_turn || a.times_per_turn.is_some() || a.only_once;
    let costs = s.taps || s.goes || s.life.is_some() || s.counters.is_some() || s.with.is_some() || s.mana_cost;
    (limits || costs).then_some(s)
}

/// Life that the controller loses from what a mana ability does.
pub(crate) fn harm(more: &[Effect]) -> u32 {
    let one = |e: &Effect| match e {
        Effect::Damage {
            amount: Value::N(n),
            to: Sel::You,
            ..
        }
        | Effect::LoseLife {
            amount: Value::N(n),
            who: Sel::You,
        } => (*n).max(0) as u32,
        _ => 0,
    };
    more.iter().map(one).sum()
}

/// Adding a large amount in which each mana can be another one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Mixing {
    pub ctx: EffectCtx,
    pub who: PlayerId,
    pub options: Vec<ManaPool>,
    pub left: u32,
    pub got: ManaPool,
    /// See [`Task::ChooseMana`]; `None` if it is not from a mana ability.
    pub taps: Option<bool>,
    pub rule: Option<Arc<ManaRule>>,
}

/// Every way to add `n` mana when each can be another of these, or `None` if
/// that is a long list.
pub(crate) fn combinations(options: &[ManaPool], n: u32) -> Option<Vec<ManaPool>> {
    let mut all = vec![(ManaPool::default(), 0)];
    for _ in 0..n {
        let mut next = vec![];
        for (pool, from) in &all {
            for (i, one) in options.iter().enumerate().skip(*from) {
                let mut pool = *pool;
                pool.add(one);
                next.push((pool, i));
            }
        }
        if next.len() > 35 {
            return None;
        }
        all = next;
    }
    Some(all.into_iter().map(|(pool, _)| pool).collect())
}

impl SimpleMana<'_> {
    fn amounts(&self, options: Vec<ManaPool>, times: u32) -> Vec<ManaPool> {
        match self.mixed {
            true => combinations(&options, times).unwrap_or_default(),
            false => options.into_iter().map(|m| m.times(times)).collect(),
        }
    }
}

impl Look<'_> {
    /// The colour identity of a player's commanders.
    pub(crate) fn identity(&self, p: PlayerId) -> BTreeSet<Color> {
        self.g.commander_colors(p)
    }

    fn colors_of(&self, s: &Sel, ctx: &EffectCtx) -> BTreeSet<ManaType> {
        let all = self.objects(s, ctx).into_iter().filter_map(|id| self.chars(id));
        all.flat_map(|c| c.colors.iter().copied()).map(ManaType::from).collect()
    }

    /// The amounts that an effect lets its controller choose from.
    pub(crate) fn mana_options(&self, mana: &[ManaCost], of: Option<&ManaOf>, ctx: &EffectCtx) -> Vec<ManaPool> {
        let listed = mana.iter().map(|m| m.as_mana());
        let Some(of) = of else {
            return listed.collect();
        };
        let kinds: BTreeSet<ManaType> = match of {
            ManaOf::Chosen => self.chosen_colors(ctx.pov()).into_iter().map(ManaType::from).collect(),
            ManaOf::Commander => self.identity(ctx.controller).into_iter().map(ManaType::from).collect(),
            ManaOf::ColorsOf(s) => self.colors_of(s, ctx),
            ManaOf::NotedColors(with) => {
                let colors = self.draft_colors(ctx.controller, with);
                colors.into_iter().map(ManaType::from).collect()
            }
            ManaOf::EachColorOf(s) => {
                let mut all = ManaPool::default();
                self.colors_of(s, ctx)
                    .into_iter()
                    .for_each(|t| all.add(&ManaPool::one(t)));
                return listed.chain([all]).filter(|m| m.total() > 0).collect();
            }
            ManaOf::SymbolsOf(s) => {
                let cost = |id| self.g.db.card(self.object(id)?.face()).cost.as_ref();
                let costs = self.objects(s, ctx).into_iter().filter_map(cost);
                let mut all = vec![ManaPool::default()];
                for p in costs.flat_map(|c| &c.pips).filter(|p| p.any_of(&Color::ALL)) {
                    let kinds = || p.options().into_iter().flatten().filter(|t| *t != ManaType::C);
                    let with = |sum: &ManaPool, t| {
                        let mut sum = *sum;
                        sum.add(&ManaPool::one(t));
                        sum
                    };
                    let more: Vec<_> = all.iter().flat_map(|sum| kinds().map(|t| with(sum, t))).collect();
                    all.clear();
                    for m in more {
                        if !all.contains(&m) {
                            all.push(m);
                        }
                    }
                }
                return listed.chain(all).filter(|m| m.total() > 0).collect();
            }
            ManaOf::Devotion => {
                let much = |c: Color| self.value(&Value::Devotion(vec![c]), ctx).max(0) as u32;
                let each = Color::ALL.into_iter().map(|c| ManaPool::one(c.into()).times(much(c)));
                return listed.chain(each).filter(|m| m.total() > 0).collect();
            }
            ManaOf::Lands(f) => self.lands_could_produce(f, ctx, false, &mut vec![]),
            ManaOf::LandsAnyType(f) => self.lands_could_produce(f, ctx, true, &mut vec![]),
            ManaOf::Produced => ctx.produced.iter().copied().collect(),
            ManaOf::Type(t) => [*t].into(),
            ManaOf::CostOf(s) => {
                let first = self.objects(s, ctx).into_iter().next();
                let card = first.and_then(|id| self.object(id)).map(|o| self.g.db.card(o.face()));
                let cost = card.and_then(|c| c.cost.as_ref());
                return listed.chain(cost.iter().flat_map(|c| c.as_each_mana())).collect();
            }
            ManaOf::Noted => {
                let noted = self.object(ctx.source).and_then(|o| o.noted_mana);
                return listed.chain(noted).collect();
            }
        };
        let mut options: Vec<ManaPool> = listed.collect();
        for one in kinds.into_iter().map(ManaPool::one) {
            if !options.contains(&one) {
                options.push(one);
            }
        }
        options
    }

    /// Rule 106.7. A land that asks others only counts them once.
    fn lands_could_produce(
        &self,
        f: &Filter,
        ctx: &EffectCtx,
        any_type: bool,
        asked: &mut Vec<(ObjectId, usize)>,
    ) -> BTreeSet<ManaType> {
        let mut out = BTreeSet::new();
        // Also one that was just sacrificed for it.
        let gone = match f {
            Filter::Is(s) => self
                .objects(s, ctx)
                .into_iter()
                .filter(|id| !self.map.contains_key(id))
                .collect(),
            _ => vec![],
        };
        let here = self.map.iter().map(|(id, c)| (id, &**c));
        let gone = gone.iter().filter_map(|id| Some((id, self.chars(*id)?)));
        for (id, c) in here.chain(gone).filter(|(_, c)| c.is(CardType::Land)) {
            if !self.matches(*id, f, ctx.pov()) {
                continue;
            }
            for (i, a) in c.abilities.iter().enumerate() {
                let Ability::Activated(a) = &**a else { continue };
                if !a.is_mana_ability() || asked.contains(&(*id, i)) {
                    continue;
                }
                let ctx = EffectCtx::new(*id, c.controller);
                for e in &a.body.effects {
                    let Effect::AddMana { mana, of, times, .. } = e else {
                        continue;
                    };
                    match of {
                        _ if self.value(times, &ctx) <= 0 => {}
                        Some(ManaOf::Lands(f) | ManaOf::LandsAnyType(f)) => {
                            let any_type = matches!(of, Some(ManaOf::LandsAnyType(_)));
                            asked.push((*id, i));
                            out.extend(self.lands_could_produce(f, &ctx, any_type, asked));
                            asked.pop();
                        }
                        _ => {
                            for m in self.mana_options(mana, of.as_ref(), &ctx) {
                                out.extend(ManaType::ALL.into_iter().filter(|t| m.0[*t as usize] > 0));
                            }
                        }
                    }
                }
            }
        }
        out.retain(|t| any_type || *t != ManaType::C);
        out
    }
}

/// A simple mana ability that could be used now.
#[derive(Clone)]
pub(crate) struct Usable {
    pub object: ObjectId,
    pub ability: usize,
    pub rule: Option<Arc<ManaRule>>,
    pub snow: bool,
    pub from: ManaFrom,
    pub taps: bool,
    pub goes: bool,
    /// Life that is paid or lost.
    pub life: u32,
    pub hurts: bool,
    /// How often, if the object itself does not limit it.
    pub uses: u32,
    /// The mana, for each object that could pay for it. `None` if it needs no
    /// other object.
    pub gives: Vec<(Option<ObjectId>, Vec<Made>)>,
    /// What happens to that object.
    pub how: Use,
    pub price: u32,
    /// The mana that it costs, if it costs some.
    pub cost: Option<ManaCost>,
    /// What other permanents add to its mana is of no use.
    pub only_own: bool,
}

/// All the mana, and the part of it that other permanents add.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Made {
    mana: ManaPool,
    others: ManaPool,
}

impl Usable {
    pub(crate) fn offers<'a>(&'a self, with: Option<ObjectId>, mana: &'a [Made]) -> impl Iterator<Item = Offer> + 'a {
        mana.iter().map(move |m| Offer {
            object: self.object,
            gives: Gives::Mana {
                ability: self.ability,
                mana: m.mana,
                others: m.others,
                only_own: self.only_own,
                snow: self.snow,
                not_generic: self.rule.as_ref().is_some_and(|r| r.not_generic),
                bound: is_bound(self.rule.as_ref()),
                with,
            },
            price: self.price,
            life: self.life,
            hurts: self.hurts,
            feed: vec![],
        })
    }
    /// Whether it uses up the object that has it.
    pub(crate) fn alone(&self) -> bool {
        self.taps || self.goes
    }
}

impl ManaFrom {
    pub(crate) fn of(c: &Characteristics) -> ManaFrom {
        ManaFrom {
            snow: c.supertypes.contains(&Supertype::Snow),
            treasure: c.is_a("Treasure"),
            creature: c.is_creature(),
            artifact: c.types.contains(&CardType::Artifact),
            desert: c.is_a("Desert"),
            cave: c.is_a("Cave"),
            basic_land: c.is(CardType::Land) && c.supertypes.contains(&Supertype::Basic),
        }
    }
    fn is(&self, what: SpentKind, kind: ManaType) -> bool {
        match what {
            SpentKind::Nothing | SpentKind::SnowOfItsColors => false,
            SpentKind::W => kind == ManaType::W,
            SpentKind::U => kind == ManaType::U,
            SpentKind::B => kind == ManaType::B,
            SpentKind::R => kind == ManaType::R,
            SpentKind::G => kind == ManaType::G,
            SpentKind::C => kind == ManaType::C,
            SpentKind::Snow => self.snow,
            SpentKind::Treasure => self.treasure,
            SpentKind::Creature => self.creature,
            SpentKind::Artifact => self.artifact,
            SpentKind::Desert => self.desert,
            SpentKind::Cave => self.cave,
            SpentKind::BasicLand => self.basic_land,
        }
    }
}

impl Look<'_> {
    /// Whether this is about activating a mana ability.
    pub(crate) fn is_mana_ability(&self, ctx: &EffectCtx) -> bool {
        matches!(ctx.ability.as_deref(), Some(Ability::Activated(a)) if a.is_mana_ability())
    }

    /// What this land could produce (rule 106.7).
    pub(crate) fn could_produce(&self, land: ObjectId) -> BTreeSet<ManaType> {
        let this = Filter::Is(Box::new(Sel::These(vec![Target::Object(land)])));
        let Some(you) = self.controller(land) else {
            return BTreeSet::new();
        };
        self.lands_could_produce(&this, &EffectCtx::new(land, you), true, &mut vec![])
    }
}

impl Offer {
    pub(crate) fn choice(&self) -> Choice {
        let object = self.object;
        match self.gives {
            Gives::Help(by, color) => Choice::Help { object, by, color },
            Gives::Mana {
                ability, mana, with, ..
            } => Choice::TapForMana {
                object,
                ability,
                mana,
                with,
            },
        }
    }
    /// What leaves the battlefield for it.
    pub(crate) fn gives_up(&self) -> Option<ObjectId> {
        match (self.price, &self.gives) {
            (GIVE_UP, _) => Some(self.object),
            (GIVE_UP_OTHER, Gives::Mana { with, .. }) => *with,
            _ => None,
        }
    }
    /// Whether the other one has to be used before this, because something that
    /// it needs leaves the battlefield.
    pub(crate) fn ends(&self, other: &Offer) -> bool {
        let uses =
            |w: ObjectId| other.object == w || matches!(other.gives, Gives::Mana { with: Some(x), .. } if x == w);
        self.gives_up().is_some_and(uses)
    }
}

/// Whether mana with this rule is only for what is paid for now, not for a
/// mana ability on the way to it.
fn is_bound(rule: Option<&Arc<ManaRule>>) -> bool {
    rule.is_some_and(|r| r.only.is_some())
}

// How much it hurts to pay with something.
const TAP: u32 = 1;
const TAP_CREATURE: u32 = 3;
const LIFE: u32 = 4;
const GIVE_UP: u32 = 6;
const GIVE_UP_OTHER: u32 = 7;

/// A land that turns into a creature should not be tapped for that, as long as
/// other lands can pay.
pub(crate) fn own_mana_last(b: &Bill, usable: &mut [Usable]) {
    let own = |u: &&mut Usable| b.what == Purpose::Ability && u.object == b.ctx.source && u.taps;
    for u in usable.iter_mut().filter(own) {
        u.price = u.price.max(TAP_CREATURE);
    }
}

/// Whether this mana stays as a step or phase ends, unless the turn is over.
fn stays(m: &Mana, fighting: bool) -> bool {
    m.rule.as_ref().is_some_and(|r| r.keeps || r.in_combat && fighting)
}

impl Game {
    /// What a mana ability costs now, if that is mana.
    fn mana_price(&self, ctx: &EffectCtx, a: &Arc<Ability>) -> Option<ManaCost> {
        let Ability::Activated(own) = &**a else { return None };
        let printed = own.mana_cost();
        if !self.changes_prices && own.costs.is_empty() {
            return (!printed.is_free()).then_some(printed);
        }
        let ctx = EffectCtx {
            ability: Some(a.clone()),
            ..ctx.clone()
        };
        let price = self.adjusted_cost(self.look(), &ctx, printed, Priced::Ability(own), &Aims::default);
        (!price.mana.is_free()).then_some(price.mana)
    }

    fn costs_mana(&self, p: PlayerId, c: &Choice) -> bool {
        let Choice::TapForMana { object, ability, .. } = c else {
            return false;
        };
        let chars = self.look().chars(*object);
        let mut ctx = EffectCtx::new(*object, p);
        ctx.giver = chars.and_then(|c| c.giver(*ability));
        let a = chars.and_then(|c| c.abilities.get(*ability));
        a.is_some_and(|a| self.mana_price(&ctx, a).is_some())
    }

    /// Whether this is a mana ability that needs no mana, so that using it is
    /// one step.
    pub(crate) fn is_one_step(&self, a: &Arc<Ability>, ctx: &EffectCtx) -> bool {
        let Ability::Activated(own) = &**a else { return false };
        simple_mana(self.look(), own, ctx).is_some_and(|s| s.is_free()) && self.mana_price(ctx, a).is_none()
    }

    /// Everything a player could add mana with now. Some of it costs mana.
    pub(crate) fn usable(&self, p: PlayerId) -> Vec<Usable> {
        let look = self.look();
        let mut out = vec![];
        for id in self.usable_by(p).chain(self.player(p).hand.iter().copied()) {
            let Some(c) = look.chars(id) else { continue };
            let o = &self.objects[&id];
            for (ability, whole) in c.abilities.iter().enumerate() {
                let Ability::Activated(a) = &**whole else { continue };
                if a.from != o.zone {
                    continue;
                }
                let mut ctx = EffectCtx::new(id, p);
                ctx.giver = c.giver(ability);
                let Some(s) = simple_mana(look, a, &ctx) else { continue };
                let cant = |with: Option<ObjectId>| self.cant_pay_with(p, Purpose::Ability, with, true);
                let stays = a.cost.contains(&Cost::SacrificeThis) && (!self.can_sacrifice(p, id) || cant(Some(id)))
                    || s.life.is_some() && cant(None);
                if stays || (s.taps && !self.can_tap(id)) || o.used_up(c, ability) || !self.may_activate(a, id, p) {
                    continue;
                }
                if self.use_forbidden(p, id, a) {
                    continue;
                }
                let cost = self.mana_price(&ctx, whole);
                let n = |v: &Value, ctx: &EffectCtx| look.value(v, ctx).max(0) as u32;
                let harm = harm(s.more);
                let life = s.life.map_or(0, |v| n(v, &ctx)) + harm;
                let mut uses = if a.once_per_turn || a.times_per_turn.is_some() || a.only_once {
                    1
                } else {
                    20
                };
                if let Some((kind, count)) = s.counters {
                    uses = uses.min(counters_on(o, kind) / n(count, &ctx).max(1));
                }
                if life > 0 && !s.taps && !s.goes && s.with.is_none() {
                    uses = uses.min(self.life_to_pay(p).max(0) as u32 / life);
                }
                if uses == 0 {
                    continue;
                }
                let (with, how) = match s.with {
                    None => (vec![None], Use::Kept),
                    Some(cost) => match self.cost_candidates(&ctx, cost, &a.cost) {
                        Some(mut c) => {
                            if matches!(cost, Cost::Sacrifice { .. }) {
                                c.objects.retain(|x| !cant(Some(*x)));
                            }
                            (c.objects.into_iter().map(Some).collect(), c.how)
                        }
                        None => continue,
                    },
                };
                let mut gives = vec![];
                for with in with {
                    ctx.paid = with.into_iter().collect();
                    let times = n(s.times, &ctx);
                    if times > 0 {
                        let mana = s.amounts(look.mana_options(s.mana, s.of, &ctx), times);
                        let mana = self.yields(p, id, s.taps, mana);
                        let made = mana.iter().map(|y| Made {
                            mana: y.mana,
                            others: y.others_part(),
                        });
                        gives.push((with, made.collect()));
                    }
                }
                let price = match (s.goes, how) {
                    _ if s.with.is_some() && how == Use::Gone => GIVE_UP_OTHER,
                    (true, _) => GIVE_UP,
                    _ if life > 0 || s.counters.is_some() => LIFE,
                    (_, Use::Tapped) => TAP_CREATURE,
                    _ => TAP + u32::from(c.is_creature()),
                };
                out.push(Usable {
                    object: id,
                    ability,
                    rule: look.settled_mana(s.rule, ctx.pov()),
                    snow: c.supertypes.contains(&Supertype::Snow),
                    from: ManaFrom::of(c),
                    taps: s.taps,
                    goes: s.goes,
                    life,
                    hurts: harm > 0,
                    uses,
                    gives,
                    how,
                    price,
                    cost,
                    only_own: false,
                });
            }
        }
        out
    }

    /// Every simple mana ability that costs no mana, for a player with priority.
    pub(crate) fn mana_choices(&self, p: PlayerId) -> Vec<Choice> {
        let life = self.life_to_pay(p);
        let mut out = vec![];
        for u in self.usable(p).iter().filter(|u| u.cost.is_none()) {
            for (with, mana) in &u.gives {
                out.extend(u.offers(*with, mana).map(|o| o.choice()));
            }
        }
        out.retain(|c| self.life_of(c) <= life);
        out
    }

    /// Life that has to be paid for a mana ability.
    fn life_of(&self, c: &Choice) -> i32 {
        let Choice::TapForMana { object, ability, .. } = c else {
            return 0;
        };
        let look = self.look();
        let Some(Ability::Activated(a)) = look.chars(*object).map(|c| &*c.abilities[*ability]) else {
            return 0;
        };
        let ctx = EffectCtx::new(*object, self.priority);
        let life = simple_mana(look, a, &ctx).and_then(|s| s.life);
        life.map_or(0, |v| look.value(v, &ctx))
    }

    /// Whether mana with this rule can be spent on this.
    fn may_spend(&self, b: &Bill, on: &SpendOn) -> bool {
        let look = Look {
            being_cast: (b.what == Purpose::Spell).then_some(b.ctx),
            ..b.look
        };
        let is = |f: &Filter| look.matches(b.ctx.source, f, b.ctx.pov());
        let named = |name: &str| matches!(b.ctx.ability.as_deref(), Some(Ability::Activated(a)) if a.is_called(name));
        match on {
            SpendOn::Spell(f) => matches!(b.what, Purpose::Spell | Purpose::Assist) && is(f),
            SpendOn::Ability(f) => b.what == Purpose::Ability && is(f),
            SpendOn::AbilityCalled(name) => match b.what {
                Purpose::Ability => named(name),
                Purpose::Other => look.is_of_keyword(b.ctx, name),
                _ => false,
            },
            SpendOn::CostsWithX => b.ctx.cast.costs_x,
            SpendOn::CostsWithColorless => b.ctx.cast.costs_c,
            SpendOn::Foretell => b.what == Purpose::Action(SpecialAction::Foretell),
            SpendOn::AnythingElse => matches!(b.what, Purpose::Other | Purpose::Action(_)),
            SpendOn::Unlock => matches!(b.what, Purpose::Action(SpecialAction::Unlock(_))),
            SpendOn::TurnFaceUp => b.what == Purpose::Action(SpecialAction::TurnFaceUp),
            SpendOn::AnyOf(all) => all.iter().any(|on| self.may_spend(b, on)),
            SpendOn::AllOf(all) => all.iter().all(|on| self.may_spend(b, on)),
        }
    }
    pub(crate) fn fits_rule(&self, b: &Bill, rule: Option<&Arc<ManaRule>>) -> bool {
        rule.and_then(|r| r.only.as_ref())
            .is_none_or(|on| self.may_spend(b, on))
    }

    /// Whether some mana can only be spent on spells for which this optional
    /// cost was paid.
    pub(crate) fn mana_asks_for(&self, p: PlayerId, name: &str) -> bool {
        fn asks(on: &SpendOn, name: &str) -> bool {
            match on {
                SpendOn::Spell(f) => f.about_paid(name),
                SpendOn::AnyOf(all) | SpendOn::AllOf(all) => all.iter().any(|on| asks(on, name)),
                _ => false,
            }
        }
        let so = |r: &Option<Arc<ManaRule>>| {
            let only = r.as_ref().and_then(|r| r.only.as_ref());
            only.is_some_and(|on| asks(on, name))
        };
        self.player(p).marked.iter().any(|m| so(&m.rule)) || self.usable(p).iter().any(|u| so(&u.rule))
    }

    /// What kind of mana this has to be paid with, and nothing else.
    fn only_mana(&self, b: &Bill) -> Option<SpentKind> {
        let c = b.look.chars(b.ctx.source).filter(|_| b.what == Purpose::Spell)?;
        c.abilities.iter().find_map(|a| match &**a {
            Ability::OnlyManaFrom { from, way } if way.as_ref().is_none_or(|w| *w == b.ctx.cast.way) => Some(*from),
            _ => None,
        })
    }
    /// Keeps what can be used for this, if it has to be a kind of mana.
    pub(crate) fn right_mana(&self, b: &Bill, usable: &mut Vec<Usable>) {
        let Some(only) = self.only_mana(b) else { return };
        for u in usable.iter_mut() {
            let own = |m: &Made| {
                let (all, others) = (m.mana, m.others);
                ManaType::ALL
                    .into_iter()
                    .filter(move |t| all.0[*t as usize] > others.0[*t as usize])
            };
            let right = |m: &Made| own(m).next().is_some() && own(m).all(|k| u.from.is(only, k));
            u.only_own = true;
            u.gives.iter_mut().for_each(|(_, all)| all.retain(right));
            u.gives.retain(|(_, all)| !all.is_empty());
        }
        usable.retain(|u| !u.gives.is_empty());
    }

    /// The source of mana, as far as anything in this game could mind.
    pub(crate) fn mana_from(&self, c: &Characteristics) -> ManaFrom {
        let from = ManaFrom::of(c);
        ManaFrom {
            basic_land: from.basic_land && self.minds_basics,
            ..from
        }
    }

    /// Which mana counts as what else, for whoever pays this.
    fn as_though(&self, b: &Bill) -> Vec<(ManaType, Kinds)> {
        let p = b.ctx.controller;
        let all = self
            .acting()
            .flat_map(|(_, c)| c.abilities.iter().map(move |a| (c.controller == p, a)));
        let own = match b.ctx.ability.as_deref() {
            Some(Ability::Activated(a)) if b.what == Purpose::Ability => a.mana_as.as_ref(),
            _ => None,
        };
        let own = own.map(|(from, to)| (*from, kinds_of(to)));
        let all = all.filter_map(|(own, a)| match &**a {
            Ability::AnyMana {
                on,
                everyone,
                only: Some((from, to)),
                others_as_colorless,
                ..
            } if own || *everyone => {
                let fits = on.as_ref().is_none_or(|on| self.may_spend(b, on));
                let others = Color::ALL.into_iter().map(ManaType::from);
                let others = others.filter(|t| *others_as_colorless && t != from).map(|t| (t, 0));
                fits.then(|| [(*from, kinds_of(to))].into_iter().chain(others).collect::<Vec<_>>())
            }
            _ => None,
        });
        let all = all.flatten();
        all.chain(own).collect()
    }

    fn any_mana(&self, b: &Bill) -> AnyMana {
        let p = b.ctx.controller;
        let given = self
            .acting()
            .flat_map(|(_, c)| c.abilities.iter().map(move |a| (c.controller == p, a)));
        let given = given.filter_map(|(own, a)| match &**a {
            Ability::AnyMana {
                on,
                any,
                everyone,
                only: None,
                ..
            } if own || *everyone => on.as_ref().is_none_or(|on| self.may_spend(b, on)).then_some(*any),
            _ => None,
        });
        let own = match b.ctx.ability.as_deref() {
            Some(Ability::Activated(a)) if b.what == Purpose::Ability => a.any_mana,
            _ => AnyMana::No,
        };
        given.max().unwrap_or(own).max(own).max(b.ctx.cast.any_mana)
    }

    /// The mana in the pool that can be spent on this.
    pub(crate) fn pool(&self, b: &Bill) -> Vec<InPool> {
        let pl = self.player(b.ctx.controller);
        let only = self.only_mana(b);
        let mut left = pl.mana;
        let mut out = vec![];
        for (i, m) in pl.marked.iter().enumerate() {
            left.0[m.kind as usize] -= 1;
            if self.fits_rule(b, m.rule.as_ref()) && only.is_none_or(|only| m.from.is(only, m.kind)) {
                out.push(InPool {
                    kind: m.kind,
                    snow: m.from.snow,
                    not_generic: m.rule.as_ref().is_some_and(|r| r.not_generic),
                    bound: is_bound(m.rule.as_ref()),
                    marked: Some(i),
                });
            }
        }
        for kind in ManaType::ALL {
            let plain = InPool {
                kind,
                snow: false,
                not_generic: false,
                bound: false,
                marked: None,
            };
            let fits = only.is_none_or(|only| ManaFrom::default().is(only, kind));
            out.extend((0..left.0[kind as usize]).filter(|_| fits).map(|_| plain));
        }
        out
    }

    pub(crate) fn pool_budget(&self, b: &Bill) -> Budget {
        Budget {
            pool: self.pool(b),
            any: self.any_mana(b),
            as_though: self.as_though(b),
            ..Budget::default()
        }
    }

    /// Whether the spell has convoke, improvise or delve.
    pub(crate) fn helps(&self, b: &Bill, by: Help) -> bool {
        let keyword = match by {
            Help::Convoke => Keyword::Convoke,
            Help::Improvise => Keyword::Improvise,
            Help::Delve => Keyword::Delve,
            Help::Waterbend => return false,
        };
        b.what == Purpose::Spell && b.look.chars(b.ctx.source).is_some_and(|c| c.has(&keyword))
    }

    /// The creatures that were tapped for the convoke of this spell.
    pub(crate) fn convoked(&self, spell: ObjectId) -> Vec<ObjectId> {
        let look = self.look();
        let chars = |id: ObjectId| look.chars(id);
        if !chars(spell).is_some_and(|c| c.has(&Keyword::Convoke)) {
            return vec![];
        }
        let creature = |id: &ObjectId| chars(*id).is_some_and(|c| c.is_creature());
        self.helped.iter().copied().filter(creature).collect()
    }

    /// Creatures and artifacts that help to pay for the spell.
    pub(crate) fn helpers(&self, b: &Bill, cost: &ManaCost) -> Vec<(ObjectId, ManaSource)> {
        let (convoke, improvise) = (self.helps(b, Help::Convoke), self.helps(b, Help::Improvise));
        let waterbend = cost.pips.contains(&Pip::Tap);
        let mut out = vec![];
        if !convoke && !improvise && !waterbend {
            return out;
        }
        for id in self
            .controlled_by(b.ctx.controller)
            .filter(|id| !self.objects[id].tapped)
        {
            let c = &self.cache[&id];
            let offer = |by, color, price| Offer {
                object: id,
                gives: Gives::Help(by, color),
                price,
                life: 0,
                hurts: false,
                feed: vec![],
            };
            let mut offers = vec![];
            if improvise && c.is(CardType::Artifact) {
                let price = if c.is_creature() { TAP_CREATURE } else { TAP };
                offers.push(offer(Help::Improvise, None, price));
            }
            if convoke && c.is_creature() {
                let colors = c.colors.iter().map(|x| offer(Help::Convoke, Some(*x), TAP_CREATURE));
                offers.extend(colors);
                if c.colors.is_empty() {
                    offers.push(offer(Help::Convoke, None, TAP_CREATURE));
                }
            }
            if waterbend && (c.is(CardType::Artifact) || c.is_creature()) {
                let price = if c.is_creature() { TAP_CREATURE } else { TAP };
                offers.push(offer(Help::Waterbend, None, price));
            }
            if !offers.is_empty() {
                out.push((id, offers));
            }
        }
        out
    }

    /// The players who may help to pay for a spell with assist, and how much
    /// each of them could pay of its generic mana.
    pub(crate) fn assistants(&self, b: &Bill, cost: &ManaCost) -> Vec<(PlayerId, u32)> {
        let helps = b.what == Purpose::Spell && cost.generic > 0;
        if !helps || !b.look.chars(b.ctx.source).is_some_and(|c| c.has_named("assist")) {
            return vec![];
        }
        let others = self.apnap().into_iter().filter(|p| *p != b.ctx.controller);
        let most = |p: PlayerId| {
            let ctx = assisting(b.ctx.source, p);
            let bill = Bill::new(b.look, &ctx, Purpose::Assist);
            let can = |n: &u32| self.can_pay(&bill, &ManaCost::generic(*n), &Reserved::default());
            (p, (1..=cost.generic).take_while(can).count() as u32)
        };
        others.map(most).collect()
    }

    /// Cards that can be exiled for a spell with delve, the least useful first.
    pub(crate) fn to_delve(&self, b: &Bill, r: &Reserved) -> Vec<ObjectId> {
        let cards = self.player(b.ctx.controller).graveyard.iter().copied();
        let mut cards: Vec<ObjectId> = cards
            .filter(|id| *id != b.ctx.source && !r.leaving.contains(id))
            .collect();
        cards.sort_by_key(|id| {
            let def = self.db.card(self.objects[id].card);
            let useful = |a: &Arc<Ability>| match &**a {
                Ability::Activated(a) => a.from == Zone::Graveyard,
                Ability::Triggered(t) => t.from == Zone::Graveyard,
                _ => false,
            };
            def.ways.iter().any(|w| w.from == Some(Zone::Graveyard)) || def.abilities.iter().any(useful)
        });
        cards
    }

    /// Mana abilities resolve at once, without the stack (rule 605.3b).
    /// Returns what else happens; the last task comes first.
    pub(crate) fn use_mana_ability(&mut self, p: PlayerId, choice: &Choice) -> Vec<Task> {
        self.try_mana_ability(p, choice).unwrap_or_default()
    }

    fn try_mana_ability(&mut self, p: PlayerId, choice: &Choice) -> Option<Vec<Task>> {
        let Choice::TapForMana {
            object,
            ability,
            mana,
            with,
        } = *choice
        else {
            return None;
        };
        // Not at the same time as the last one (rule 605.3b).
        self.begin_batch();
        let chars = self.look().shared_chars(object)?;
        let (used, giver) = (chars.limited(ability), chars.giver(ability));
        let ability = chars.abilities[ability].clone();
        let Ability::Activated(a) = &*ability else { return None };
        let mut ctx = EffectCtx::new(object, p);
        ctx.giver = giver;
        let s = simple_mana(self.look(), a, &ctx)?;
        let from = self.mana_from(&chars);
        let rule = self.look().settled_mana(s.rule, ctx.pov());
        ctx.paid = with.into_iter().collect();
        let given = match self.watches_taps {
            true => {
                let look = self.look();
                let times = look.value(s.times, &ctx).max(0) as u32;
                let options = s.amounts(look.mana_options(s.mana, s.of, &ctx), times);
                let all = self.yields(p, object, s.taps, options);
                all.into_iter().find(|y| y.mana == mana)?
            }
            false => Yield::plain(mana),
        };
        if a.cost == [Cost::Tap] {
            self.tap(object);
        } else {
            let chosen = |c: &Cost| match s.with {
                Some(w) if w == c => with.into_iter().collect(),
                _ => vec![],
            };
            let chosen: Vec<Vec<ObjectId>> = a.cost.iter().map(chosen).collect();
            self.objects.get_mut(&object)?.note_use(used);
            self.pay_costs(&mut EffectCtx::new(object, p), &a.cost, &chosen);
        }
        let made = given.mana.total();
        let mut tasks = self.add_yield(p, object, s.taps, given, from, rule);
        self.note_mana_ability(p, object, a, made);
        if !s.more.is_empty() {
            ctx.ability = Some(ability.clone());
            let queue = s.more.to_vec().into();
            tasks.push(Task::Effects { ctx, queue });
        }
        Some(tasks)
    }

    /// Tells whatever waits for abilities to be activated.
    pub(crate) fn note_mana_ability(&mut self, player: PlayerId, source: ObjectId, a: &Activated, mana: u32) {
        if self.watches_mana {
            self.emit(Event::ManaAbilityUsed {
                player,
                source,
                called: a.called.clone(),
                taps: a.cost.contains(&Cost::Tap),
                mana,
            });
        }
    }

    /// How much mana an ability is about to add.
    pub(crate) fn mana_to_come(&self, a: &Activated, ctx: &EffectCtx) -> u32 {
        let look = self.look();
        let one = |e: &Effect| match e {
            Effect::AddMana { mana, of, times, .. } => {
                let each = look
                    .mana_options(mana, of.as_ref(), ctx)
                    .first()
                    .map_or(0, |m| m.total());
                each * look.value(times, ctx).max(0) as u32
            }
            _ => 0,
        };
        look.branch(&a.body.effects, ctx).iter().map(one).sum()
    }

    fn help(&mut self, source: ObjectId, by: Help, objects: Vec<ObjectId>) {
        self.begin_batch();
        match by {
            Help::Convoke | Help::Improvise | Help::Waterbend => {
                self.helped.extend(&objects);
                objects.into_iter().for_each(|id| self.tap(id));
            }
            Help::Delve => self.exile_by(source, vec![], objects),
        }
    }

    /// Whether this player can't pay life for this, or can't sacrifice `id`.
    pub(crate) fn cant_pay_with(&self, p: PlayerId, what: Purpose, id: Option<ObjectId>, mana: bool) -> bool {
        matches!(what, Purpose::Spell | Purpose::Ability)
            && self.any_rule(p, |r| match &r.rule {
                PlayerRule::CantPayWith {
                    life,
                    sacrifices,
                    but_mana,
                } if !(*but_mana && mana) => match (id, sacrifices) {
                    (None, _) => *life,
                    (Some(id), Some(f)) => self.look().matches(id, f, r.pov()),
                    _ => false,
                },
                _ => false,
            })
    }

    /// The same with the ability or spell that is paid for.
    pub(crate) fn bill_forbids(&self, bill: &Bill, id: Option<ObjectId>) -> bool {
        self.cant_pay_with(
            bill.ctx.controller,
            bill.what,
            id,
            self.look().is_mana_ability(bill.ctx),
        )
    }

    /// The cost with `{B/P}` for each `{B}`, if they may pay life for that.
    pub(crate) fn with_life_for(&self, bill: &Bill, cost: &ManaCost) -> ManaCost {
        let p = bill.ctx.controller;
        let mut cost = cost.clone();
        if self.bill_forbids(bill, None) {
            cost.pips.iter_mut().for_each(|pip| *pip = pip.without_life());
            return cost;
        }
        // What was changed in the last round, or paid already.
        let before = cost.pips.iter().filter(|p| p.takes_life()).count() + self.life_for_mana as usize;
        let mut singles = 0;
        for r in self.look().rules_of(p) {
            let PlayerRule::PaysLifeFor { color, spells } = &r.rule else {
                continue;
            };
            let mut most = usize::MAX;
            if let Some(f) = spells {
                let pov = Pov::new(p, bill.ctx.source);
                if bill.what != Purpose::Spell || !bill.look.matches(bill.ctx.source, f, pov) {
                    continue;
                }
                singles += 1;
                most = usize::from(singles > before);
            }
            let changes = |pip: &&mut Pip| pip.or_life(*color) != **pip;
            for pip in cost.pips.iter_mut().filter(changes).take(most) {
                *pip = pip.or_life(*color);
            }
        }
        cost
    }

    /// One round of paying mana. Unless it is paid, `again` goes on with what
    /// is left of the cost.
    pub(crate) fn pay_mana(
        &mut self,
        what: Purpose,
        ctx: &EffectCtx,
        mut cost: ManaCost,
        r: &Reserved,
        answer: Option<Choice>,
        again: impl FnOnce(ManaCost) -> Task,
    ) -> Paid {
        let p = ctx.controller;
        cost = self.with_life_for(&Bill::new(self.look(), ctx, what), &cost);
        let mut more = vec![];
        // What helped already was tapped for the cost, after all mana abilities.
        let beside = |g: &Game| {
            let mut r = r.clone();
            r.busy.extend(&g.helped);
            r
        };
        match answer {
            Some(c @ Choice::TapForMana { .. }) => {
                if self.costs_mana(p, &c) {
                    let bill = Bill::new(self.look(), ctx, what);
                    let all = self.first_use(&bill, &cost, &beside(self), &c).unwrap_or_default();
                    all.iter().for_each(|o| more.extend(self.use_offer(p, o)));
                } else {
                    more.extend(self.use_mana_ability(p, &c));
                }
            }
            Some(Choice::Help { object, by, color }) => {
                cost = cost.helped(by, color).unwrap_or(cost);
                self.help(ctx.source, by, vec![object]);
            }
            Some(Choice::PayLife(symbol)) => {
                cost = symbol.pips.first().and_then(|p| cost.without(*p)).unwrap_or(cost);
                self.pay_life(p, 2);
                self.life_for_mana += 1;
            }
            Some(Choice::AutoPay) => {
                let look = self.look();
                let bill = Bill::new(look, ctx, what);
                let r = beside(self);
                let Some((pay, uses)) = self.payment(&bill, &cost, &r) else {
                    return Paid::Impossible;
                };
                let mut exiled = self.to_delve(&bill, &r);
                exiled.truncate(pay.delve as usize);
                for o in uses {
                    match o.gives {
                        Gives::Help(by, _) => self.help(ctx.source, by, vec![o.object]),
                        Gives::Mana { .. } => more.extend(self.use_offer(p, &o)),
                    }
                }
                if !exiled.is_empty() {
                    self.help(ctx.source, Help::Delve, exiled);
                }
                for _ in 0..pay.with_life {
                    self.begin_batch();
                    self.pay_life(p, 2);
                    self.life_for_mana += 1;
                }
                cost = pay.rest;
            }
            _ => {}
        }
        self.refresh();
        if !more.is_empty() {
            self.agenda.push(again(cost));
            self.agenda.extend(more);
            return Paid::NotYet;
        }
        let look = self.look();
        let bill = Bill::new(look, ctx, what);
        let pool = self.pool_budget(&bill);
        if let Some(pay) = solve(&pool, &cost) {
            let spent: Vec<InPool> = pay.spend.iter().map(|i| pool.pool[*i]).collect();
            if matches!(what, Purpose::Action(_) | Purpose::Other) {
                self.helped.clear();
            }
            let with_life = std::mem::take(&mut self.life_for_mana);
            let spent = self.spend(p, &spent);
            return Paid::Yes(Spent { with_life, ..spent });
        }
        let r = beside(self);
        let Some((pay, uses)) = self.payment(&bill, &cost, &r) else {
            return Paid::Impossible;
        };
        let life = uses.iter().map(|o| o.life).sum::<u32>() + 2 * pay.with_life;
        let mut options = vec![Choice::AutoPay];
        options.extend(self.ways_to_pay(&bill, &cost, &r));
        let kind = DecisionKind::PayMana {
            cost: cost.to_string(),
            life,
        };
        self.ask(p, kind, options, again(cost));
        Paid::NotYet
    }

    pub(crate) fn spend(&mut self, p: PlayerId, spent: &[InPool]) -> Spent {
        // "For each unspent mana you have."
        self.dirty |= !spent.is_empty();
        let pl = &mut self.players[p.0 as usize];
        let mut out = Spent::default();
        let mut marked: Vec<usize> = vec![];
        for m in spent {
            pl.mana.0[m.kind as usize] -= 1;
            out.mana.0[m.kind as usize] += 1;
            out.snow += u32::from(m.snow);
            out.snow_mana.0[m.kind as usize] += u32::from(m.snow);
            if let Some(i) = m.marked {
                let m = &pl.marked[i];
                out.treasure += u32::from(m.from.treasure);
                out.creature += u32::from(m.from.creature);
                out.artifact += u32::from(m.from.artifact);
                out.desert += u32::from(m.from.desert);
                out.cave += u32::from(m.from.cave);
                out.rules.extend(m.rule.clone());
                marked.push(i);
            }
        }
        marked.sort();
        for i in marked.into_iter().rev() {
            pl.marked.remove(i);
        }
        out
    }

    pub(crate) fn add_mana(
        &mut self,
        player: PlayerId,
        source: ObjectId,
        mana: ManaPool,
        from: ManaFrom,
        rule: Option<Arc<ManaRule>>,
    ) {
        self.dirty = true;
        let pl = &mut self.players[player.0 as usize];
        let before = pl.mana;
        pl.mana.add(&mana);
        if from != ManaFrom::default() || rule.is_some() {
            for kind in ManaType::ALL {
                let one = Mana {
                    kind,
                    from,
                    rule: rule.clone(),
                };
                let new = pl.mana.0[kind as usize] - before.0[kind as usize];
                pl.marked.extend((0..new).map(|_| one.clone()));
            }
        }
        self.events
            .push(crate::event::Event::ManaAdded { player, source, mana });
    }

    /// Mana goes away as each step and phase ends (rule 106.4). Some stays
    /// until the turn is over.
    pub(crate) fn empty_pools(&mut self, turn_ends: bool) {
        let fighting = self.step >= Step::BeginCombat && self.step < Step::EndCombat;
        for i in 0..self.players.len() {
            let p = PlayerId(i as u8);
            let kept = self.mana_kept(p);
            self.lose_mana(p, |m| !turn_ends && stays(m, fighting), &kept);
        }
    }

    /// What this player loses if the step or phase ends now.
    pub(crate) fn mana_leaves(&self, p: PlayerId) -> ManaPool {
        let pl = self.player(p);
        if pl.mana.total() == 0 || self.mana_becomes(p).is_some() {
            return ManaPool::default();
        }
        let fighting = self.step >= Step::BeginCombat && self.step < Step::EndCombat;
        let turn_ends = self.step == Step::Cleanup;
        let kept = self.mana_kept(p);
        let mut out = pl.mana;
        out.subtract(&ManaPool(ManaType::ALL.map(|kind| match kept.contains(&kind) {
            true => pl.mana.0[kind as usize],
            false => {
                let stay = |m: &&Mana| m.kind == kind && !turn_ends && stays(m, fighting);
                pl.marked.iter().filter(stay).count() as u32
            }
        })));
        out
    }

    /// All of it but what the first tells and mana of these types.
    pub(crate) fn lose_mana(&mut self, p: PlayerId, keeps: impl Fn(&Mana) -> bool, kept: &[ManaType]) {
        let before = self.player(p).mana.total();
        if before == 0 {
            return;
        }
        let becomes = self.mana_becomes(p);
        self.dirty = true;
        let pl = &mut self.players[p.0 as usize];
        if let Some(new) = becomes {
            // Nothing is lost, and what is special about it stays.
            for m in &mut pl.marked {
                if !keeps(m) && !kept.contains(&m.kind) {
                    m.kind = new;
                }
            }
            for kind in ManaType::ALL.into_iter().filter(|k| !kept.contains(k)) {
                let n = pl.marked.iter().filter(|m| m.kind == kind).count() as u32;
                if kind != new && pl.mana.0[kind as usize] > n {
                    pl.mana.0[new as usize] += pl.mana.0[kind as usize] - n;
                    pl.mana.0[kind as usize] = n;
                }
            }
            return;
        }
        pl.marked.retain(|m| keeps(m) || kept.contains(&m.kind));
        for kind in ManaType::ALL.into_iter().filter(|k| !kept.contains(k)) {
            pl.mana.0[kind as usize] = pl.marked.iter().filter(|m| m.kind == kind).count() as u32;
        }
        let lost = before - self.player(p).mana.total();
        if lost > 0 && self.look().rules_of(p).any(|r| r.rule == PlayerRule::ManaBurns) {
            self.lose_life(p, lost);
        }
    }
}
