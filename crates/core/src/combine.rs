//! Which ways to pay can be used together (rules 601.2g, 601.2h). Mana
//! abilities come first and the costs afterwards, so an object can be tapped
//! for mana and then sacrificed, but not the other way round. A creature that
//! is sacrificed for mana cannot help to pay any more.
//!
//! Most boards have nothing that competes, and then there is only one budget
//! to look at. Otherwise this goes through the possible ones.

use crate::costs::Use;
use crate::decision::*;
use crate::game::*;
use crate::mana::*;
use crate::payment::*;
use crate::types::*;

/// How many combinations are tried before the engine gives up.
const TRIES: u32 = 1500;

/// Everything there is to pay with, sorted by what it uses up.
pub(crate) struct Combiner<'a> {
    base: Budget,
    /// Mana abilities that use another object, and only work once.
    pairs: Vec<&'a Usable>,
    objects: Vec<Object>,
    /// What nothing else competes with.
    free: Vec<ManaSource>,
    /// Objects that others are given up for, in the order in which they can be
    /// given up themselves.
    outlets: Vec<ObjectId>,
    /// Life that can be paid, and what symbols of the cost could take of it.
    life: i32,
    symbols: i32,
    tapped: Vec<ObjectId>,
    gone: Vec<ObjectId>,
    sources: Vec<ManaSource>,
    tries: u32,
}

/// What one object can do.
struct Object {
    id: ObjectId,
    /// Mana for tapping it, also through the ability of something else.
    tap: ManaSource,
    /// Help with convoke or improvise. It has to stay for that.
    help: ManaSource,
    /// Mana for giving it up, and who else could want it.
    gone: ManaSource,
    /// Mana for tapping it and giving it up at once.
    both: ManaSource,
}

/// Equal objects are interchangeable.
fn same(a: &ManaSource, b: &ManaSource) -> bool {
    let what = |o: &Offer| (o.units(), o.price, o.life, o.hurts);
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| what(x) == what(y))
}

impl Object {
    fn like(&self, o: &Object) -> bool {
        same(&self.tap, &o.tap) && same(&self.help, &o.help) && same(&self.gone, &o.gone) && same(&self.both, &o.both)
    }
}

fn most_life(s: &ManaSource) -> i32 {
    s.iter().map(|o| o.life as i32).max().unwrap_or(0)
}

fn cheapest_first(sources: &mut Vec<ManaSource>) {
    sources.retain(|s| !s.is_empty());
    for s in sources.iter_mut() {
        s.sort_by_key(|o| o.price);
    }
    sources.sort_by_key(|s| (s[0].price, s.last().map(|o| o.price)));
}

/// Gets a budget and the outlets in their order.
type Works<'w, T> = &'w mut dyn FnMut(&Budget, &[ObjectId]) -> Option<T>;

impl Combiner<'_> {
    /// A budget in which nothing competes with anything.
    pub(crate) fn at_best(&self) -> Budget {
        let mut sources = self.free.clone();
        for u in &self.pairs {
            sources.push(u.gives.iter().flat_map(|(w, mana)| u.offers(*w, mana)).collect());
        }
        for o in &self.objects {
            sources.push([&o.tap[..], &o.help, &o.both].concat());
            sources.push(o.gone.clone());
        }
        cheapest_first(&mut sources);
        Budget {
            sources,
            life: self.life.max(0) as u32,
            ..self.base.clone()
        }
    }

    /// Finds an object for each ability that needs one.
    fn pair<T>(&mut self, at: usize, works: Works<T>) -> Option<T> {
        let Some(&u) = self.pairs.get(at) else {
            return self.each(0, false, works);
        };
        let itself = u.object;
        let free = !(u.taps && self.tapped.contains(&itself)) && !(u.goes && self.gone.contains(&itself));
        let mut tried: Vec<ObjectId> = vec![];
        for (with, mana) in u.gives.iter().filter(|_| free) {
            let Some(w) = *with else { continue };
            let taken = match u.how {
                Use::Tapped => self.tapped.contains(&w) || self.gone.contains(&w),
                Use::Gone => self.gone.contains(&w) || !self.may_go(w, itself),
                Use::Kept => false,
            };
            if taken || self.tries == 0 || tried.iter().any(|t| self.alike(*t, w)) {
                continue;
            }
            tried.push(w);
            let marks = (self.tapped.len(), self.gone.len());
            self.tapped.extend(u.taps.then_some(itself));
            self.gone.extend(u.goes.then_some(itself));
            match u.how {
                Use::Tapped => self.tapped.push(w),
                Use::Gone => self.gone.push(w),
                Use::Kept => {}
            }
            self.sources.push(u.offers(*with, mana).collect());
            let found = self.pair(at + 1, works);
            self.sources.pop();
            self.tapped.truncate(marks.0);
            self.gone.truncate(marks.1);
            if found.is_some() {
                return found;
            }
        }
        self.pair(at + 1, works)
    }

    /// Whether two objects are worth the same for everything here.
    pub(crate) fn alike(&self, a: ObjectId, b: ObjectId) -> bool {
        let plain = |id: ObjectId| !self.outlets.contains(&id) && !self.pairs.iter().any(|u| u.object == id);
        let object = |id: ObjectId| self.objects.iter().find(|o| o.id == id);
        let given = |u: &Usable, id: ObjectId| u.gives.iter().position(|g| g.0 == Some(id));
        let like = match (object(a), object(b)) {
            (Some(a), Some(b)) => a.like(b),
            (None, None) => true,
            _ => false,
        };
        let same_for = |u: &&Usable| given(u, a).map(|i| &u.gives[i].1) == given(u, b).map(|i| &u.gives[i].1);
        like && plain(a) && plain(b) && self.pairs.iter().all(same_for)
    }

    /// Something can only be given up for an ability if it was used before.
    fn may_go(&self, what: ObjectId, to: ObjectId) -> bool {
        let rank = |id| self.outlets.iter().position(|o| *o == id);
        what == to || rank(what).is_none_or(|w| rank(to).is_some_and(|t| w < t))
    }

    /// Decides for each object whether it is used once, or tapped and then
    /// given up. `split` tells about the object before it.
    fn each<T>(&mut self, at: usize, split: bool, works: Works<T>) -> Option<T> {
        if at == self.objects.len() {
            return self.finish(works);
        }
        let o = &self.objects[at];
        let (tapped, gone) = (self.tapped.contains(&o.id), self.gone.contains(&o.id));
        let list = |yes: bool, s: &ManaSource| if yes { s.clone() } else { vec![] };
        let mut go = list(!gone, &o.gone);
        go.retain(|x| self.may_go(o.id, x.object));
        let tap = list(!tapped, &o.tap);
        // An object that is given up for something else cannot help any more.
        let once = [list(!tapped && !gone, &o.help), list(!tapped && !gone, &o.both)].concat();
        let competes = !go.is_empty() && !once.is_empty();
        let mark = self.sources.len();
        // The same as for an equal object before it, or the other way.
        let before = at > 0 && split && self.objects[at - 1].like(o) && !tapped && !gone;
        if !before || !competes {
            let one = [&tap[..], &once].concat();
            self.sources.push(one);
            if !competes {
                self.sources.push(go.clone());
            }
            let found = self.each(at + 1, false, works);
            self.sources.truncate(mark);
            if found.is_some() || !competes || self.tries == 0 {
                return found;
            }
        }
        self.sources.extend([tap, go]);
        let found = self.each(at + 1, true, works);
        self.sources.truncate(mark);
        found
    }

    /// Life may not be enough for everything that costs some, and it may be
    /// better spent on symbols.
    fn finish<T>(&mut self, works: Works<T>) -> Option<T> {
        let mut sources = [&self.sources[..], &self.free].concat();
        cheapest_first(&mut sources);
        let mut painful: Vec<usize> = (0..sources.len()).filter(|i| most_life(&sources[*i]) > 0).collect();
        painful.sort_by_key(|i| most_life(&sources[*i]));
        self.with_life(&mut sources, &painful, None, (self.life, false), works)
    }

    /// What costs life is used, or left out as far as it does. Of several
    /// equal sources, the last ones are left out.
    fn with_life<T>(
        &mut self,
        sources: &mut Vec<ManaSource>,
        painful: &[usize],
        left_out: Option<&ManaSource>,
        (life, hurts): (i32, bool),
        works: Works<T>,
    ) -> Option<T> {
        let Some((&at, rest)) = painful.split_first() else {
            self.tries = self.tries.checked_sub(1)?;
            let mut sources = sources.clone();
            sources.retain(|s| !s.is_empty());
            let budget = Budget {
                sources,
                life: (life - i32::from(hurts)).max(0) as u32,
                ..self.base.clone()
            };
            return works(&budget, &self.outlets);
        };
        let full = sources[at].clone();
        let left = life - most_life(&full);
        let hurt = hurts || full.iter().any(|o| o.hurts);
        // Nothing has to be left out if there is enough life for all of it.
        let hurt_by_any = hurts || painful.iter().flat_map(|i| &sources[*i]).any(|o| o.hurts);
        let all: i32 = painful.iter().map(|i| most_life(&sources[*i])).sum();
        if all + self.symbols + i32::from(hurt_by_any) <= life {
            return self.with_life(sources, &[], None, (life - all, hurt_by_any), works);
        }
        if left >= i32::from(hurt) && !left_out.is_some_and(|s| same(s, &full)) {
            let found = self.with_life(sources, rest, None, (left, hurt), works);
            if found.is_some() || self.tries == 0 {
                return found;
            }
        }
        sources[at].retain(|o| o.life == 0);
        let found = self.with_life(sources, rest, Some(&full), (life, hurts), works);
        sources[at] = full;
        found
    }
}

/// Tapping first, then giving things up in the order of the outlets.
pub(crate) fn in_order(o: &Offer, outlets: &[ObjectId]) -> (bool, Option<usize>) {
    let given = o.gives_up();
    (
        given.is_some(),
        given.and_then(|w| outlets.iter().position(|x| *x == w)),
    )
}

/// The best way to pay with this, and what is used for it in an order that works.
fn pick(budget: &Budget, cost: &ManaCost, outlets: &[ObjectId]) -> Option<(Payment, Vec<Offer>)> {
    let pay = solve(budget, cost)?;
    let turn = |s: usize| budget.converts.iter().position(|c| c.source == s);
    let offer = |(s, o): &(usize, usize)| {
        let mut offer = budget.sources[*s][*o].clone();
        if let Some(i) = turn(*s) {
            offer.feed = pay.feeds[i].iter().map(|f| f.1).collect();
        }
        (turn(*s), offer)
    };
    let mut uses: Vec<(Option<usize>, Offer)> = pay.uses.iter().map(offer).collect();
    // What costs mana comes after the rest, and what helps to pay last.
    uses.sort_by_key(|(turn, o)| match o.gives {
        Gives::Help(..) => (true, None, (false, None)),
        _ => (false, *turn, in_order(o, outlets)),
    });
    let uses = uses.into_iter().map(|u| u.1).collect();
    Some((pay, uses))
}

/// Every order of the first few, with the others behind them.
fn orders(all: &[ObjectId]) -> Vec<Vec<ObjectId>> {
    let mut out: Vec<Vec<ObjectId>> = vec![vec![]];
    for (i, id) in all.iter().enumerate() {
        let places = |o: &Vec<ObjectId>| if i < 3 { 0..o.len() + 1 } else { o.len()..o.len() + 1 };
        let put = |o: &Vec<ObjectId>, at: usize| {
            let mut o = o.clone();
            o.insert(at, *id);
            o
        };
        out = out.iter().flat_map(|o| places(o).map(move |at| put(o, at))).collect();
    }
    out
}

impl Game {
    /// Mana abilities that can still be used if these things are reserved.
    pub(crate) fn usable_beside(&self, b: &Bill, r: &Reserved) -> Vec<Usable> {
        let mut usable = self.usable(b.ctx.controller);
        self.right_mana(b, &mut usable);
        own_mana_last(b, &mut usable);
        self.still_usable(b, r, usable)
    }

    /// Those of them that can still be used if these things are reserved.
    pub(crate) fn still_usable(&self, b: &Bill, r: &Reserved, mut usable: Vec<Usable>) -> Vec<Usable> {
        usable.retain_mut(|u| {
            let id = u.object;
            // A card does not pay for itself while it is cast.
            let itself = b.what == Purpose::Spell && id == b.ctx.source;
            let tapped = u.taps && (r.busy.contains(&id) || r.tapped.contains(&id));
            let gone = u.goes && (r.busy.contains(&id) || r.leaving.contains(&id));
            if itself || tapped || gone || r.gone.contains(&id) || !self.fits_rule(b, u.rule.as_ref()) {
                return false;
            }
            u.uses = u
                .uses
                .saturating_sub(r.used.iter().filter(|x| **x == (id, u.ability)).count() as u32);
            let how = u.how;
            u.gives.retain(|(with, _)| {
                with.is_none_or(|w| {
                    let away = r.gone.contains(&w) || r.busy.contains(&w) && how != Use::Kept;
                    let other = match how {
                        Use::Tapped => r.tapped.contains(&w),
                        Use::Gone => r.leaving.contains(&w),
                        Use::Kept => false,
                    };
                    !away && !other && w != b.ctx.source
                })
            });
            u.uses > 0 && !u.gives.is_empty()
        });
        usable
    }

    fn helpers_beside(&self, b: &Bill, cost: &ManaCost, r: &Reserved) -> Vec<(ObjectId, ManaSource)> {
        let mut all = self.helpers(b, cost);
        all.retain(|(id, _)| ![&r.busy, &r.tapped, &r.gone].iter().any(|v| v.contains(id)));
        all
    }

    pub(crate) fn combiner<'a>(&self, b: &Bill, cost: &ManaCost, r: &Reserved, usable: &'a [Usable]) -> Combiner<'a> {
        let mut c = Combiner {
            base: self.pool_budget(b),
            pairs: vec![],
            objects: vec![],
            free: vec![],
            outlets: vec![],
            life: self.life_to_pay(b.ctx.controller) - r.life,
            symbols: 2 * cost.pips.iter().filter(|p| p.takes_life()).count() as i32,
            tapped: vec![],
            gone: vec![],
            sources: vec![],
            tries: TRIES,
        };
        if self.helps(b, Help::Delve) {
            c.base.delve = self.to_delve(b, r).len() as u32;
        }
        fn of(objects: &mut Vec<Object>, id: ObjectId) -> &mut Object {
            let at = objects.iter().position(|o| o.id == id).unwrap_or_else(|| {
                objects.push(Object {
                    id,
                    tap: vec![],
                    help: vec![],
                    gone: vec![],
                    both: vec![],
                });
                objects.len() - 1
            });
            &mut objects[at]
        }
        for u in usable {
            let needs_another = u.gives.first().is_some_and(|g| g.0.is_some());
            if needs_another && u.how == Use::Gone && !c.outlets.contains(&u.object) {
                c.outlets.push(u.object);
            }
            if needs_another && (u.alone() || u.uses == 1) {
                c.pairs.push(u);
                continue;
            }
            for (with, mana) in &u.gives {
                let offers = u.offers(*with, mana);
                match (with, u.how) {
                    (Some(w), Use::Gone) => of(&mut c.objects, *w).gone.extend(offers),
                    (Some(w), Use::Tapped) => of(&mut c.objects, *w).tap.extend(offers),
                    (Some(_), Use::Kept) => c.free.push(offers.collect()),
                    (None, _) => match (u.taps, u.goes) {
                        (true, true) => of(&mut c.objects, u.object).both.extend(offers),
                        (true, false) => of(&mut c.objects, u.object).tap.extend(offers),
                        (false, true) => of(&mut c.objects, u.object).gone.extend(offers),
                        (false, false) => {
                            let one: ManaSource = offers.collect();
                            c.free.extend((0..u.uses).map(|_| one.clone()));
                        }
                    },
                }
            }
        }
        for (id, offers) in self.helpers_beside(b, cost, r) {
            of(&mut c.objects, id).help = offers;
        }
        // Equal objects stand next to each other.
        let mut objects: Vec<Object> = vec![];
        for o in std::mem::take(&mut c.objects) {
            let at = objects
                .iter()
                .rposition(|x| x.like(&o))
                .map_or(objects.len(), |at| at + 1);
            objects.insert(at, o);
        }
        c.objects = objects;
        c
    }

    /// Goes through everything that the player could pay with, until something
    /// works with it. `extra` mana is there as well. Mana abilities that cost
    /// mana are left out.
    fn each_budget<T>(
        &self,
        b: &Bill,
        r: &Reserved,
        (cost, extra): (&ManaCost, &[Kinds]),
        works: impl FnMut(&Budget, &[ObjectId]) -> Option<T>,
    ) -> Option<T> {
        let mut usable = self.usable_beside(b, r);
        usable.retain(|u| u.cost.is_none());
        self.each_budget_of(b, r, &usable, (cost, extra), &|best| best, works)
    }

    /// The same with these abilities. `add` is what else there is in every
    /// budget.
    pub(crate) fn each_budget_of<T>(
        &self,
        b: &Bill,
        r: &Reserved,
        usable: &[Usable],
        (cost, extra): (&ManaCost, &[Kinds]),
        add: &dyn Fn(Budget) -> Budget,
        mut works: impl FnMut(&Budget, &[ObjectId]) -> Option<T>,
    ) -> Option<T> {
        let mut c = self.combiner(b, cost, r, usable);
        if !c.is_simple() {
            let best = add(c.at_best());
            let all: Vec<usize> = (0..best.sources.len()).collect();
            best.pay(&all, extra, cost)?;
        }
        for order in orders(&c.rivals()) {
            // What is only given up for itself goes last.
            c.outlets.retain(|id| !order.contains(id));
            c.outlets.splice(0..0, order);
            let found = c.pair(0, &mut works);
            if found.is_some() || c.tries == 0 {
                return found;
            }
        }
        None
    }

    /// Whether the rest can be paid with `extra` mana.
    fn enough_with(&self, b: &Bill, cost: &ManaCost, r: &Reserved, extra: &[Kinds]) -> bool {
        let works = |budget: &Budget, _: &[ObjectId]| {
            let all: Vec<usize> = (0..budget.sources.len()).collect();
            budget.pay(&all, extra, cost).map(|_| ())
        };
        self.each_budget(b, r, (cost, extra), works).is_some()
            || self.converting(b, r, (cost, extra), None, works).is_some()
    }

    pub(crate) fn can_pay(&self, b: &Bill, cost: &ManaCost, r: &Reserved) -> bool {
        match r.saves == 0 && r.less == ManaCost::default() && r.more == ManaCost::default() {
            true => self.enough_with(b, cost, r, &[]),
            false => self.enough_with(b, &cost.saved(r), r, &[]),
        }
    }

    /// The way to pay that the engine picks, if there is one, and what is used
    /// for it in an order that works.
    /// What counts the colours of its mana gets as many of them as there can be.
    pub(crate) fn payment(&self, b: &Bill, cost: &ManaCost, r: &Reserved) -> Option<(Payment, Vec<Offer>)> {
        let counts = b.what == Purpose::Spell && self.counts_colors(b.ctx.source);
        let colorful = if counts { cost.in_more_colors() } else { vec![] };
        let all = || colorful.iter().chain([cost]);
        let simple = all().find_map(|cost| self.each_budget(b, r, (cost, &[]), |budget, o| pick(budget, cost, o)));
        simple.or_else(|| {
            all().find_map(|cost| self.converting(b, r, (cost, &[]), None, |budget, o| pick(budget, cost, o)))
        })
    }

    /// Whether it matters for this card how many colours of mana pay for it.
    fn counts_colors(&self, card: ObjectId) -> bool {
        let front = self.objects.get(&card).map(|o| self.db.card(o.card.front()));
        let json = front.and_then(|def| serde_json::to_string(def).ok());
        json.is_some_and(|t| t.contains("\"colors_spent\"") || t.contains("\"sunburst\""))
    }

    /// Everything that can be done by hand so that the rest can still be paid.
    pub(crate) fn ways_to_pay(&self, b: &Bill, cost: &ManaCost, r: &Reserved) -> Vec<Choice> {
        let all = self.usable_beside(b, r);
        let (costly, usable): (Vec<Usable>, Vec<Usable>) = all.into_iter().partition(|u| u.cost.is_some());
        let mut c = self.combiner(b, cost, r, &usable);
        let plain = |budget: &Budget, _: &[ObjectId]| {
            let all: Vec<usize> = (0..budget.sources.len()).collect();
            budget.pay(&all, &[], cost).map(|_| ())
        };
        let enough = costly.is_empty() || self.each_budget(b, r, (cost, &[]), plain).is_some();
        let mut out: Vec<Choice> = if c.is_simple() && enough {
            let only = c.pair(0, &mut |budget, _| Some(budget.clone()));
            let mut offers = only.map_or(vec![], |budget| useful(&budget, cost));
            // Something may have to be used before it is given up.
            offers.retain(|o| !c.gives_up_too_much(o) || self.works_after(b, cost, r, &usable, o));
            offers.iter().map(|o| o.choice()).collect()
        } else {
            self.each_way(b, cost, r, &usable)
        };
        for u in &costly {
            for (_, mana) in u.gives.iter().filter(|g| g.0.is_none()) {
                let all = u.offers(None, mana);
                let good = all.filter(|o| match o.gives {
                    Gives::Mana { ability, mana, .. } => self.can_be_first(b, cost, r, (o.object, ability, mana)),
                    _ => false,
                });
                out.extend(good.map(|o| o.choice()));
            }
        }
        let delve = c.base.delve;
        if delve > 0
            && cost
                .helped(Help::Delve, None)
                .is_some_and(|rest| self.one_card_less(b, &rest, r))
        {
            let cards = self.to_delve(b, r).into_iter();
            out.extend(cards.map(|object| Choice::Help {
                object,
                by: Help::Delve,
                color: None,
            }));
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

    /// Whether the rest can be paid after one card was exiled for delve.
    fn one_card_less(&self, b: &Bill, rest: &ManaCost, r: &Reserved) -> bool {
        let mut less = r.clone();
        less.leaving.extend(self.to_delve(b, r).first());
        self.can_pay(b, rest, &less)
    }

    /// Whether the rest can be paid after this mana ability.
    fn works_after(&self, b: &Bill, cost: &ManaCost, r: &Reserved, usable: &[Usable], o: &Offer) -> bool {
        let Gives::Mana { ability, with, .. } = o.gives else {
            return false;
        };
        let Some(u) = usable.iter().find(|u| (u.object, u.ability) == (o.object, ability)) else {
            return false;
        };
        let mut then = r.clone();
        then.life += u.life as i32;
        then.used.push((u.object, u.ability));
        then.tapped.extend(u.taps.then_some(u.object));
        then.gone.extend(u.goes.then_some(u.object));
        match u.how {
            Use::Tapped => then.tapped.extend(with),
            Use::Gone => then.gone.extend(with),
            Use::Kept => {}
        }
        then.life + i32::from(u.hurts) <= self.life_to_pay(b.ctx.controller)
            && self.enough_with(b, cost, &then, &o.units())
    }

    /// Tries everything that could be done next.
    fn each_way(&self, b: &Bill, cost: &ManaCost, r: &Reserved, usable: &[Usable]) -> Vec<Choice> {
        let mut out = vec![];
        for u in usable {
            for (with, mana) in &u.gives {
                let good = u
                    .offers(*with, mana)
                    .filter(|o| self.works_after(b, cost, r, usable, o));
                out.extend(good.map(|o| o.choice()));
            }
        }
        for (id, offers) in self.helpers_beside(b, cost, r) {
            let mut then = r.clone();
            then.busy.push(id);
            let Some(Gives::Help(by, _)) = offers.first().map(|o| &o.gives) else {
                continue;
            };
            let mut ways: Vec<(Help, Option<Color>)> = vec![];
            for o in &offers {
                if let Gives::Help(by, color) = o.gives {
                    ways.push((by, color));
                }
            }
            if !ways.iter().any(|w| w.1.is_none()) {
                ways.push((*by, None));
            }
            for (by, color) in ways {
                if cost.helped(by, color).is_some_and(|rest| self.can_pay(b, &rest, &then)) {
                    out.push(Choice::Help { object: id, by, color });
                }
            }
        }
        out
    }
}

impl Combiner<'_> {
    /// Whether there is only one budget.
    fn is_simple(&self) -> bool {
        let competes = |o: &Object| !o.gone.is_empty() && !(o.help.is_empty() && o.both.is_empty());
        let objects = self.objects.iter();
        let sources = objects
            .flat_map(|o| [&o.tap, &o.help, &o.gone, &o.both])
            .chain(&self.free);
        let hurts = sources.clone().flatten().any(|o| o.hurts);
        let painful: i32 = sources.map(most_life).sum();
        self.pairs.is_empty()
            && !self.objects.iter().any(competes)
            && self.rivals().is_empty()
            && (painful == 0 || painful + i32::from(hurts) + self.symbols <= self.life)
    }

    /// Whether something else could still be done with what this gives up.
    fn gives_up_too_much(&self, offer: &Offer) -> bool {
        offer.gives_up().is_some_and(|w| {
            let taps = |o: &Object| o.id == w && !o.tap.is_empty();
            let more = |s: &ManaSource| s.iter().any(|o| o.object == w);
            self.outlets.contains(&w) || self.objects.iter().any(taps) || self.free.iter().any(more)
        })
    }

    /// Outlets that can be given up for each other, so that their order matters.
    fn rivals(&self) -> Vec<ObjectId> {
        let offered = |id: ObjectId| {
            let other = |o: &Offer| o.object != id;
            let by_others = |o: &Object| o.id == id && o.gone.iter().any(other);
            let in_pair = |u: &&Usable| u.object != id && u.gives.iter().any(|g| g.0 == Some(id));
            self.objects.iter().any(by_others) || self.pairs.iter().any(in_pair)
        };
        let all: Vec<ObjectId> = self.outlets.iter().copied().filter(|id| offered(*id)).collect();
        if self.outlets.len() < 2 {
            return vec![];
        }
        all
    }
}
