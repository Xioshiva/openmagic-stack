//! Paying mana costs (rules 601.2g, 601.2h, 605): what there is to pay with,
//! what the engine picks by itself, and paying by hand.

use crate::card::*;
use crate::chars::*;
use crate::costs::*;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::mana::*;
use crate::types::*;
use std::collections::BTreeSet;
use std::sync::Arc;

/// What a cost is paid for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Purpose {
    Spell,
    Ability,
    Other,
}

/// Something that has to be paid for.
#[derive(Clone, Copy)]
pub(crate) struct Bill<'a> {
    /// Shows a card that is not cast yet as the spell that it would be.
    pub look: Look<'a>,
    pub ctx: &'a EffectCtx,
    pub what: Purpose,
}

/// What the other parts of a cost need, so that mana cannot have it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Reserved {
    /// Objects that leave the zone they are in.
    pub leaving: Vec<ObjectId>,
    /// Objects that get tapped or untapped.
    pub busy: Vec<ObjectId>,
    pub life: i32,
}

/// The mana that paid for something.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Spent {
    pub mana: ManaPool,
    pub snow: u32,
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

/// A mana ability that the payment solver understands: it needs no mana,
/// something limits it, and adding mana is the first thing that it does.
/// Players activate the others like any other ability.
pub(crate) struct SimpleMana<'a> {
    mana: &'a [ManaCost],
    of: Option<&'a ManaOf>,
    times: &'a Value,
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
}

pub(crate) fn simple_mana(a: &Activated) -> Option<SimpleMana<'_>> {
    let [Effect::AddMana { mana, of, times, rule }, more @ ..] = &a.body.effects[..] else {
        return None;
    };
    if a.sorcery_speed || !matches!(a.from, Zone::Battlefield | Zone::Hand) || !a.is_mana_ability() || uses_x(&a.cost) {
        return None;
    }
    let mut s = SimpleMana {
        mana,
        of: of.as_ref(),
        times,
        rule,
        more,
        taps: false,
        goes: false,
        life: None,
        counters: None,
        with: None,
    };
    for c in &a.cost {
        match c {
            Cost::Tap => s.taps = true,
            Cost::SacrificeThis | Cost::ExileThis | Cost::ReturnThis | Cost::DiscardThis => s.goes = true,
            Cost::PayLife(v) if s.life.is_none() => s.life = Some(v),
            Cost::RemoveCounters {
                kind,
                count,
                from: None,
            } if s.counters.is_none() => s.counters = Some((kind, count)),
            Cost::Sacrifice { count: Value::N(1), .. }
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
    let costs = s.taps || s.goes || s.life.is_some() || s.counters.is_some() || s.with.is_some();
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

impl Look<'_> {
    /// The amounts that an effect lets its controller choose from.
    pub(crate) fn mana_options(&self, mana: &[ManaCost], of: Option<&ManaOf>, ctx: &EffectCtx) -> Vec<ManaPool> {
        let listed = mana.iter().map(|m| m.as_mana());
        let Some(of) = of else {
            return listed.collect();
        };
        let kinds: BTreeSet<ManaType> = match of {
            ManaOf::Chosen => self.chosen_colors(ctx.pov()).into_iter().map(ManaType::from).collect(),
            ManaOf::Commander => {
                let mine = self.g.commanders.iter().filter(|c| c.owner == ctx.controller);
                let colors = mine.flat_map(|c| self.g.db.card(c.card).color_identity());
                colors.map(ManaType::from).collect()
            }
            ManaOf::ColorsOf(s) => {
                let all = self.objects(s, ctx).into_iter().filter_map(|id| self.chars(id));
                all.flat_map(|c| c.colors.iter().copied()).map(ManaType::from).collect()
            }
            ManaOf::Lands(f) => self.lands_could_produce(f, ctx, false),
            ManaOf::LandsAnyType(f) => self.lands_could_produce(f, ctx, true),
        };
        let mut options: Vec<ManaPool> = listed.collect();
        for one in kinds.into_iter().map(ManaPool::one) {
            if !options.contains(&one) {
                options.push(one);
            }
        }
        options
    }

    /// Rule 106.7. Lands that ask the same question add nothing.
    fn lands_could_produce(&self, f: &Filter, ctx: &EffectCtx, any_type: bool) -> BTreeSet<ManaType> {
        let mut out = BTreeSet::new();
        for (id, c) in self.map.iter().filter(|(_, c)| c.is(CardType::Land)) {
            if !self.matches(*id, f, ctx.pov()) {
                continue;
            }
            for a in &c.abilities {
                let Ability::Activated(a) = &**a else { continue };
                if !a.is_mana_ability() {
                    continue;
                }
                for e in &a.body.effects {
                    let Effect::AddMana { mana, of, .. } = e else { continue };
                    if matches!(of, Some(ManaOf::Lands(_) | ManaOf::LandsAnyType(_))) {
                        continue;
                    }
                    let ctx = EffectCtx::new(*id, c.controller);
                    for m in self.mana_options(mana, of.as_ref(), &ctx) {
                        out.extend(ManaType::ALL.into_iter().filter(|t| m.0[*t as usize] > 0));
                    }
                }
            }
        }
        out.retain(|t| any_type || *t != ManaType::C);
        out
    }
}

/// A simple mana ability that could be used now.
struct Usable {
    object: ObjectId,
    ability: usize,
    rule: Option<Arc<ManaRule>>,
    snow: bool,
    taps: bool,
    goes: bool,
    /// Life that is paid or lost.
    life: u32,
    hurts: bool,
    /// How often, if the object itself does not limit it.
    uses: u32,
    /// The mana, for each object that could pay for it. `None` if it needs no
    /// other object.
    gives: Vec<(Option<ObjectId>, Vec<ManaPool>)>,
    /// What happens to that object.
    how: Use,
    price: u32,
}

impl Usable {
    fn offers<'a>(&'a self, with: Option<ObjectId>, mana: &'a [ManaPool]) -> impl Iterator<Item = Offer> + 'a {
        mana.iter().map(move |mana| Offer {
            object: self.object,
            gives: Gives::Mana {
                ability: self.ability,
                mana: *mana,
                snow: self.snow,
                with,
            },
            price: self.price,
            life: self.life,
            hurts: self.hurts,
        })
    }
    /// The object that it uses up by itself, and offers for it.
    fn alone(&self) -> bool {
        self.taps || self.goes
    }
}

impl Offer {
    fn choice(&self) -> Choice {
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
    /// Whether something leaves the battlefield for it.
    fn gives_up(&self) -> bool {
        self.price >= GIVE_UP
    }
}

// How much it hurts to pay with something.
const TAP: u32 = 1;
const TAP_CREATURE: u32 = 3;
const LIFE: u32 = 4;
const GIVE_UP: u32 = 6;
const GIVE_UP_OTHER: u32 = 7;

/// Collects sources so that no object is used twice.
#[derive(Default)]
struct Sources {
    /// What each object can do by itself, once.
    own: Vec<(ObjectId, ManaSource)>,
    others: Vec<ManaSource>,
    /// Objects that another source taps, or gives up.
    tapped: Vec<ObjectId>,
    gone: Vec<ObjectId>,
    life: i32,
    /// How many of them cost life, and how many may.
    painful: usize,
    most_painful: usize,
}

impl Sources {
    fn own(&self, id: ObjectId) -> Option<usize> {
        self.own.iter().position(|(o, _)| *o == id)
    }
    /// Only offers that there is enough life for.
    fn afford(&mut self, mut offers: ManaSource) -> ManaSource {
        let (life, one_more) = (self.life, self.painful < self.most_painful);
        offers.retain(|o| o.life == 0 || (one_more && o.life as i32 + i32::from(o.hurts) <= life));
        let most = offers.iter().map(|o| o.life).max().unwrap_or(0);
        self.life -= most as i32;
        self.painful += usize::from(most > 0);
        offers
    }
    fn add_own(&mut self, id: ObjectId, offers: ManaSource) {
        let offers = self.afford(offers);
        match self.own(id) {
            Some(at) => self.own[at].1.extend(offers),
            None if offers.is_empty() => {}
            None => self.own.push((id, offers)),
        }
    }
    fn add_other(&mut self, offers: ManaSource) {
        let offers = self.afford(offers);
        if !offers.is_empty() {
            self.others.push(offers);
        }
    }
}

impl Game {
    /// Everything a player could add mana with now, apart from abilities that
    /// need mana themselves.
    fn usable(&self, p: PlayerId) -> Vec<Usable> {
        let look = self.look();
        let mut out = vec![];
        for id in self.controlled_by(p).chain(self.player(p).hand.iter().copied()) {
            let Some(c) = look.chars(id) else { continue };
            let o = &self.objects[&id];
            for (ability, a) in c.abilities.iter().enumerate() {
                let Ability::Activated(a) = &**a else { continue };
                if a.from != o.zone {
                    continue;
                }
                let Some(s) = simple_mana(a) else { continue };
                if (s.taps && !self.can_tap(id)) || o.used_up(c, ability) || !self.may_activate(a, id, p) {
                    continue;
                }
                if self.use_forbidden(p, id, true) {
                    continue;
                }
                let mut ctx = EffectCtx::new(id, p);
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
                        Some(c) => (c.objects.into_iter().map(Some).collect(), c.how),
                        None => continue,
                    },
                };
                let mut gives = vec![];
                for with in with {
                    ctx.paid = with.into_iter().collect();
                    let times = n(s.times, &ctx);
                    if times > 0 {
                        let mana = look.mana_options(s.mana, s.of, &ctx).into_iter();
                        gives.push((with, mana.map(|m| m.times(times)).collect()));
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
                    taps: s.taps,
                    goes: s.goes,
                    life,
                    hurts: harm > 0,
                    uses,
                    gives,
                    how,
                    price,
                });
            }
        }
        out
    }

    /// Every simple mana ability, for a player with priority.
    pub(crate) fn mana_choices(&self, p: PlayerId) -> Vec<Choice> {
        let life = self.life_to_pay(p);
        let mut out = vec![];
        for u in self.usable(p) {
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
        let life = simple_mana(a).and_then(|s| s.life);
        life.map_or(0, |v| look.value(v, &EffectCtx::new(*object, self.priority)))
    }

    /// Whether mana with this rule can be spent on this.
    fn may_spend(&self, b: &Bill, on: &SpendOn) -> bool {
        let is = |f: &Filter| b.look.matches(b.ctx.source, f, b.ctx.pov());
        match on {
            SpendOn::Spell(f) => b.what == Purpose::Spell && is(f),
            SpendOn::Ability(f) => b.what == Purpose::Ability && is(f),
            SpendOn::AnyOf(all) => all.iter().any(|on| self.may_spend(b, on)),
        }
    }
    fn fits_rule(&self, b: &Bill, rule: Option<&Arc<ManaRule>>) -> bool {
        rule.and_then(|r| r.only.as_ref())
            .is_none_or(|on| self.may_spend(b, on))
    }

    fn any_mana(&self, b: &Bill) -> AnyMana {
        let p = b.ctx.controller;
        let given = self.acting_for(p).flat_map(|(_, c)| &c.abilities);
        let given = given.filter_map(|a| match &**a {
            Ability::AnyMana { on, any } if on.as_ref().is_none_or(|on| self.may_spend(b, on)) => Some(*any),
            _ => None,
        });
        given.max().unwrap_or_default().max(b.ctx.cast.any_mana)
    }

    /// The mana in the pool that can be spent on this.
    fn pool(&self, b: &Bill) -> Vec<InPool> {
        let pl = self.player(b.ctx.controller);
        let mut left = pl.mana;
        let mut out = vec![];
        for (i, m) in pl.marked.iter().enumerate() {
            left.0[m.kind as usize] -= 1;
            if self.fits_rule(b, m.rule.as_ref()) {
                out.push(InPool {
                    kind: m.kind,
                    snow: m.snow,
                    marked: Some(i),
                });
            }
        }
        for kind in ManaType::ALL {
            let plain = InPool {
                kind,
                snow: false,
                marked: None,
            };
            out.extend((0..left.0[kind as usize]).map(|_| plain));
        }
        out
    }

    fn pool_budget(&self, b: &Bill) -> Budget {
        Budget {
            pool: self.pool(b),
            any: self.any_mana(b),
            ..Budget::default()
        }
    }

    /// Everything to pay with, apart from what is reserved. Not more than this
    /// many of the sources cost life.
    fn budget(&self, b: &Bill, r: &Reserved, most_painful: usize) -> Budget {
        let p = b.ctx.controller;
        let mut out = self.pool_budget(b);
        let mut all = Sources {
            life: self.life_to_pay(p) - r.life,
            most_painful,
            ..Sources::default()
        };
        let mut usable = self.usable(p);
        usable.retain(|u| {
            // A card does not pay for itself while it is cast.
            let itself = b.what == Purpose::Spell && u.object == b.ctx.source;
            let reserved = (u.taps && r.busy.contains(&u.object)) || (u.goes && r.leaving.contains(&u.object));
            !itself && !reserved && self.fits_rule(b, u.rule.as_ref())
        });
        for u in usable.iter_mut() {
            u.gives.retain(|(with, _)| {
                with.is_none_or(|w| {
                    let used = r.leaving.contains(&w) || (u.how == Use::Tapped && r.busy.contains(&w));
                    !used && w != b.ctx.source
                })
            });
        }
        // What an object does by itself comes first...
        for u in usable.iter().filter(|u| u.gives.first().is_some_and(|g| g.0.is_none())) {
            let offers: ManaSource = u.offers(None, &u.gives[0].1).collect();
            if u.alone() {
                all.add_own(u.object, offers);
            } else {
                (0..u.uses).for_each(|_| all.add_other(offers.clone()));
            }
        }
        self.add_helpers(b, r, &mut all);
        // ... then what needs another object and taps for it...
        let with_others = || usable.iter().filter(|u| u.gives.first().is_some_and(|g| g.0.is_some()));
        for u in with_others().filter(|u| u.alone()) {
            // Another object that is good for nothing else, if there is one.
            let used = if u.how == Use::Tapped { &all.tapped } else { &all.gone };
            let idle = |w: &ObjectId| *w != u.object && !used.contains(w) && all.own(*w).is_none();
            let worth = |w: &ObjectId| (!self.objects[w].token, self.look().mana_value(*w));
            let idle = u.gives.iter().filter(|g| g.0.as_ref().is_some_and(idle));
            let best = idle.min_by_key(|g| g.0.as_ref().map(worth));
            if let Some((Some(w), mana)) = best {
                match u.how {
                    Use::Tapped => all.tapped.push(*w),
                    _ => all.gone.push(*w),
                }
                all.add_own(u.object, u.offers(Some(*w), mana).collect());
            } else if u.how == Use::Tapped && all.own(u.object).is_none() {
                let busy = |w: &ObjectId| *w != u.object && !used.contains(w);
                if let Some((Some(w), mana)) = u.gives.iter().find(|g| g.0.as_ref().is_some_and(busy)) {
                    all.tapped.extend([*w, u.object]);
                    all.add_own(*w, u.offers(Some(*w), mana).collect());
                }
            }
        }
        // ... and then what other objects are given up or tapped for.
        let altar = |id: ObjectId| with_others().any(|u| u.object == id && !u.alone());
        let mut each: Vec<(ObjectId, ManaSource)> = vec![];
        for u in with_others().filter(|u| !u.alone()) {
            for (w, mana) in &u.gives {
                let w = w.expect("all of them need another object");
                // Something that is given up can only be used for itself then.
                if all.gone.contains(&w) || (altar(w) && w != u.object) {
                    continue;
                }
                let offers = u.offers(Some(w), mana);
                match each.iter_mut().find(|e| e.0 == w) {
                    Some(e) => e.1.extend(offers),
                    None => each.push((w, offers.collect())),
                }
            }
        }
        for (w, offers) in each {
            let tapped = |o: &Offer| usable.iter().any(|u| u.object == o.object && u.how == Use::Tapped);
            // Tapping it for mana first and then giving it up is fine.
            let own = all.own(w).map(|at| &all.own[at].1);
            let both = own.is_some_and(|s| s.iter().any(|o| o.gives_up() || matches!(o.gives, Gives::Help(..))));
            if both || offers.iter().any(tapped) {
                all.add_own(w, offers);
            } else {
                all.add_other(offers);
            }
        }
        out.life = all.life.max(0) as u32;
        out.painful = all.painful;
        out.sources = all.own.into_iter().map(|s| s.1).chain(all.others).collect();
        for s in &mut out.sources {
            s.sort_by_key(|o| o.price);
        }
        out.sources.sort_by_key(|s| (s[0].price, s.last().map(|o| o.price)));
        if self.helps(b, Help::Delve) {
            out.delve = self.to_delve(b, r).len() as u32;
        }
        out
    }

    /// Whether the spell has convoke, improvise or delve.
    fn helps(&self, b: &Bill, by: Help) -> bool {
        let keyword = match by {
            Help::Convoke => Keyword::Convoke,
            Help::Improvise => Keyword::Improvise,
            Help::Delve => Keyword::Delve,
        };
        b.what == Purpose::Spell && b.look.chars(b.ctx.source).is_some_and(|c| c.has(&keyword))
    }

    /// Creatures and artifacts that help to pay for the spell.
    fn add_helpers(&self, b: &Bill, r: &Reserved, all: &mut Sources) {
        let (convoke, improvise) = (self.helps(b, Help::Convoke), self.helps(b, Help::Improvise));
        if !convoke && !improvise {
            return;
        }
        for id in self.controlled_by(b.ctx.controller) {
            if self.objects[&id].tapped || r.busy.contains(&id) {
                continue;
            }
            let c = &self.cache[&id];
            let offer = |by, color, price| Offer {
                object: id,
                gives: Gives::Help(by, color),
                price,
                life: 0,
                hurts: false,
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
            all.add_own(id, offers);
        }
    }

    /// Cards that can be exiled for a spell with delve, the least useful first.
    fn to_delve(&self, b: &Bill, r: &Reserved) -> Vec<ObjectId> {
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
            def.ways.iter().any(|w| w.from == Zone::Graveyard) || def.abilities.iter().any(useful)
        });
        cards
    }

    pub(crate) fn can_pay(&self, b: &Bill, cost: &ManaCost, r: &Reserved) -> bool {
        self.first_budget(b, cost, r, |budget| can_pay(budget, cost).then_some(()))
            .is_some()
    }

    /// The way to pay that the engine picks, if there is one.
    fn payment(&self, b: &Bill, cost: &ManaCost, r: &Reserved) -> Option<(Payment, Budget)> {
        self.first_budget(b, cost, r, |budget| solve(budget, cost).map(|p| (p, budget.clone())))
    }

    /// Life may be better spent on the symbols than on mana abilities, so
    /// this tries again with fewer of those.
    fn first_budget<T>(
        &self,
        b: &Bill,
        cost: &ManaCost,
        r: &Reserved,
        works: impl Fn(&Budget) -> Option<T>,
    ) -> Option<T> {
        let mut most = usize::MAX;
        loop {
            let budget = self.budget(b, r, most);
            let found = works(&budget);
            let last = budget.painful == 0 || !cost.pips.iter().any(|p| p.takes_life());
            if found.is_some() || last {
                return found;
            }
            most = budget.painful - 1;
        }
    }

    /// Mana abilities resolve at once, without the stack (rule 605.3b).
    /// Returns what else the ability does.
    pub(crate) fn use_mana_ability(&mut self, p: PlayerId, choice: &Choice) -> Option<Task> {
        let Choice::TapForMana {
            object,
            ability,
            mana,
            with,
        } = *choice
        else {
            return None;
        };
        let chars = self.look().shared_chars(object)?;
        let used = chars.limited(ability);
        let ability = chars.abilities[ability].clone();
        let Ability::Activated(a) = &*ability else { return None };
        let s = simple_mana(a)?;
        let snow = chars.supertypes.contains(&Supertype::Snow);
        let rule = self.look().settled_mana(s.rule, EffectCtx::new(object, p).pov());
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
        self.add_mana(p, object, mana, snow, rule);
        if s.more.is_empty() {
            return None;
        }
        let mut ctx = EffectCtx::new(object, p);
        ctx.paid = with.into_iter().collect();
        ctx.ability = Some(ability.clone());
        let queue = s.more.to_vec().into();
        Some(Task::Effects { ctx, queue })
    }

    fn help(&mut self, by: Help, objects: Vec<ObjectId>) {
        match by {
            Help::Convoke | Help::Improvise => objects.into_iter().for_each(|id| self.tap(id)),
            Help::Delve => {
                let moves = objects.into_iter().map(|id| Move::new(id, Zone::Exile));
                self.move_objects(moves.collect());
            }
        }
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
        let mut more = vec![];
        match answer {
            Some(c @ Choice::TapForMana { .. }) => more.extend(self.use_mana_ability(p, &c)),
            Some(Choice::Help { object, by, color }) => {
                cost = cost.helped(color).unwrap_or(cost);
                self.help(by, vec![object]);
            }
            Some(Choice::PayLife(symbol)) => {
                cost = symbol.pips.first().and_then(|p| cost.without(*p)).unwrap_or(cost);
                self.lose_life(p, 2);
            }
            Some(Choice::AutoPay) => {
                let look = self.look();
                let bill = Bill { look, ctx, what };
                let Some((pay, budget)) = self.payment(&bill, &cost, r) else {
                    return Paid::Impossible;
                };
                let mut exiled = self.to_delve(&bill, r);
                exiled.truncate(pay.delve as usize);
                let mut uses: Vec<&Offer> = pay.uses.iter().map(|(s, o)| &budget.sources[*s][*o]).collect();
                // What is given up can be tapped before.
                uses.sort_by_key(|o| o.gives_up());
                for o in uses {
                    match o.gives {
                        Gives::Help(by, _) => self.help(by, vec![o.object]),
                        Gives::Mana { .. } => more.extend(self.use_mana_ability(p, &o.choice())),
                    }
                }
                if !exiled.is_empty() {
                    self.help(Help::Delve, exiled);
                }
                self.lose_life(p, 2 * pay.with_life);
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
        let bill = Bill { look, ctx, what };
        let pool = self.pool_budget(&bill);
        if let Some(pay) = solve(&pool, &cost) {
            let spent: Vec<InPool> = pay.spend.iter().map(|i| pool.pool[*i]).collect();
            return Paid::Yes(self.spend(p, &spent));
        }
        let Some((pay, budget)) = self.payment(&bill, &cost, r) else {
            return Paid::Impossible;
        };
        let lost = pay.uses.iter().map(|(s, o)| budget.sources[*s][*o].life);
        let life = lost.sum::<u32>() + 2 * pay.with_life;
        let mut options = vec![Choice::AutoPay];
        options.extend(self.ways_to_pay(&bill, &cost, r));
        let kind = DecisionKind::PayMana {
            cost: cost.to_string(),
            life,
        };
        self.ask(p, kind, options, again(cost));
        Paid::NotYet
    }

    /// Everything that can be done by hand so that the rest can still be paid.
    fn ways_to_pay(&self, b: &Bill, cost: &ManaCost, r: &Reserved) -> Vec<Choice> {
        let budget = self.budget(b, r, usize::MAX);
        let mut out: Vec<Choice> = useful(&budget, cost).iter().map(|o| o.choice()).collect();
        if budget.delve > 0 {
            let one = Budget {
                delve: budget.delve - 1,
                ..budget.clone()
            };
            if cost.helped(None).is_some_and(|rest| can_pay(&one, &rest)) {
                let cards = self.to_delve(b, r).into_iter();
                out.extend(cards.map(|object| Choice::Help {
                    object,
                    by: Help::Delve,
                    color: None,
                }));
            }
        }
        // The budget has only one way to use each of these.
        for u in self.usable(b.ctx.controller) {
            for (with, mana) in &u.gives {
                let Some(w) = *with else { continue };
                let (tapped, gone) = (u.how == Use::Tapped, r.leaving.contains(&w));
                let reserved = (u.taps && r.busy.contains(&u.object)) || (u.goes && r.leaving.contains(&u.object));
                if reserved || gone || (tapped && r.busy.contains(&w)) || !self.fits_rule(b, u.rule.as_ref()) {
                    continue;
                }
                let mut rest = r.clone();
                rest.life += u.life as i32;
                rest.busy.extend(u.taps.then_some(u.object));
                rest.leaving.extend(u.goes.then_some(u.object));
                if tapped {
                    rest.busy.push(w);
                } else {
                    rest.busy.push(w);
                    rest.leaving.push(w);
                }
                for o in u.offers(*with, mana) {
                    if out.contains(&o.choice()) || rest.life > self.life_to_pay(b.ctx.controller) {
                        continue;
                    }
                    let left = self.budget(b, &rest, usize::MAX);
                    let all: Vec<usize> = (0..left.sources.len()).collect();
                    if left.pay(&all, &o.units(), cost).is_some() {
                        out.push(o.choice());
                    }
                }
            }
        }
        let mut symbols: Vec<Pip> = cost.pips.iter().copied().filter(|p| p.takes_life()).collect();
        symbols.dedup();
        for pip in symbols {
            let mut less = r.clone();
            less.life += 2;
            let enough = self.life_to_pay(b.ctx.controller) >= less.life;
            let rest = cost.without(pip);
            let choice = Choice::PayLife(ManaCost {
                pips: vec![pip],
                ..ManaCost::default()
            });
            if enough && !out.contains(&choice) && rest.is_some_and(|rest| self.can_pay(b, &rest, &less)) {
                out.push(choice);
            }
        }
        out
    }

    fn spend(&mut self, p: PlayerId, spent: &[InPool]) -> Spent {
        let pl = &mut self.players[p.0 as usize];
        let mut out = Spent::default();
        let mut marked: Vec<usize> = vec![];
        for m in spent {
            pl.mana.0[m.kind as usize] -= 1;
            out.mana.0[m.kind as usize] += 1;
            out.snow += u32::from(m.snow);
            if let Some(i) = m.marked {
                out.rules.extend(pl.marked[i].rule.clone());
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
        snow: bool,
        rule: Option<Arc<ManaRule>>,
    ) {
        let pl = &mut self.players[player.0 as usize];
        pl.mana.add(&mana);
        if snow || rule.is_some() {
            for kind in ManaType::ALL {
                let one = Mana {
                    kind,
                    snow,
                    rule: rule.clone(),
                };
                pl.marked.extend((0..mana.0[kind as usize]).map(|_| one.clone()));
            }
        }
        self.events
            .push(crate::event::Event::ManaAdded { player, source, mana });
    }

    /// Mana goes away as each step and phase ends (rule 106.4). Some stays
    /// until the turn is over.
    pub(crate) fn empty_pools(&mut self, turn_ends: bool) {
        for i in 0..self.players.len() {
            let kept = self.mana_kept(PlayerId(i as u8));
            let p = &mut self.players[i];
            let keeps = |m: &Mana| !turn_ends && m.rule.as_ref().is_some_and(|r| r.keeps);
            p.marked.retain(|m| keeps(m) || kept.contains(&m.kind));
            for kind in ManaType::ALL.into_iter().filter(|k| !kept.contains(k)) {
                p.mana.0[kind as usize] = p.marked.iter().filter(|m| m.kind == kind).count() as u32;
            }
        }
    }
}
