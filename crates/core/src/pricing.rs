//! What spells and abilities cost after everything that changes it (rules
//! 118.7, 601.2f, 602.2b).

use crate::card::*;
use crate::chars::*;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::mana::{ManaCost, Pip};
use crate::payment::Reserved;
use crate::types::*;
use std::borrow::Cow;
use std::cell::OnceCell;

/// Whether something in it changes what abilities cost.
pub(crate) fn changes_prices(card: &CardDef) -> bool {
    format!("{card:?}").contains("abilities: Some(")
}

/// What has a cost.
#[derive(Clone, Copy)]
pub(crate) enum Priced<'a> {
    Spell,
    Ability(&'a Activated),
}

/// What something costs after all changes.
pub(crate) struct Price {
    pub mana: ManaCost,
    /// What the changes ask for on top, apart from mana.
    pub plus: Vec<Cost>,
    /// Something is paid instead of the whole cost of a keyword ability, such
    /// as the equip cost.
    pub replaced: bool,
}
impl From<ManaCost> for Price {
    fn from(mana: ManaCost) -> Self {
        Price {
            mana,
            plus: vec![],
            replaced: false,
        }
    }
}
impl Price {
    /// All costs apart from mana, if these are its own.
    pub fn with<'a>(&self, own: &'a [Cost]) -> Cow<'a, [Cost]> {
        // Cycling a card discards it, whatever the cycling cost is.
        let stays = |c: &&Cost| !self.replaced || matches!(c, Cost::Mana(_) | Cost::DiscardThis | Cost::Named(_));
        match self.plus.is_empty() && !self.replaced {
            true => Cow::Borrowed(own),
            false => {
                let mut all: Vec<Cost> = own.iter().filter(stays).cloned().collect();
                for c in &self.plus {
                    let loyalty = all.iter_mut().find_map(|c| match c {
                        Cost::Loyalty(n) => Some(n),
                        _ => None,
                    });
                    match (loyalty, c) {
                        // "Cost an additional [+1]" makes [-3] a [-2].
                        (Some(n), Cost::Loyalty(more)) => *n += more,
                        _ => all.push(c.clone()),
                    }
                }
                all.into()
            }
        }
    }
}

/// The targets, as far as they are known while a cost is worked out. Until
/// they are chosen, the player counts on the ones that make it cheaper.
#[derive(Default)]
pub(crate) struct Aims {
    pub chosen: Vec<Target>,
    /// How many each open slot still needs, how many more it can have, and
    /// what is possible for it.
    pub open: Vec<(u32, u32, Vec<Target>)>,
}

impl Aims {
    /// Whether at least `n` of the targets are like that. If it can be
    /// avoided and is not wanted, they are not.
    fn at_least(&self, n: u32, wanted: bool, is: impl Fn(&Target) -> bool) -> bool {
        let count = |all: &[Target], like: bool| all.iter().filter(|t| is(t) == like).count() as u32;
        let open = |(needs, _, all): &(u32, _, Vec<Target>)| match wanted {
            true => count(all, true).min((*needs).max(1)),
            false => needs.saturating_sub(count(all, false)),
        };
        count(&self.chosen, true) + self.open.iter().map(open).sum::<u32>() >= n
    }

    /// What the target can be, for something with one target.
    fn each(&self) -> impl Iterator<Item = &Target> {
        let open = self.open.iter().filter(|_| self.chosen.is_empty());
        self.chosen.iter().chain(open.flat_map(|o| &o.2))
    }

    /// How many different targets are like that, or can be. If that is not
    /// wanted, as few as possible.
    fn like(&self, wanted: bool, is: impl Fn(&Target) -> bool) -> i32 {
        let mut all: Vec<Target> = self.chosen.iter().copied().filter(&is).collect();
        for (needs, most, possible) in &self.open {
            let new: Vec<Target> = possible.iter().filter(|t| !all.contains(t) && is(t)).copied().collect();
            let others = possible.iter().filter(|t| all.contains(t) || !is(t)).count();
            let n = match wanted {
                true => *most as usize,
                false => (*needs as usize).saturating_sub(others),
            };
            all.extend(new.into_iter().take(n));
        }
        all.sort();
        all.dedup();
        all.len() as i32
    }

    fn count(&self) -> u32 {
        self.chosen.len() as u32 + self.open.iter().map(|o| o.0).sum::<u32>()
    }
}

/// A change, worked out.
struct Step {
    by: i32,
    more: ManaCost,
    less: ManaCost,
    only_colored: bool,
    keeps: u32,
}

impl ManaCost {
    fn times(&self, n: i32) -> ManaCost {
        (0..n).fold(ManaCost::default(), |all, _| all.plus(self))
    }

    /// Rules 118.7b to 118.7g. For `{R/W}` the player chooses what helps the
    /// most, so as many symbols as possible take one away.
    pub(crate) fn reduce(&mut self, by: &ManaCost, only_colored: bool) {
        fn place(n: usize, takes: &[Vec<usize>], taken: &mut [Option<usize>], seen: &mut Vec<usize>) -> bool {
            takes[n].iter().any(|at| {
                if seen.contains(at) {
                    return false;
                }
                seen.push(*at);
                let free = taken[*at].is_none_or(|other| place(other, takes, taken, seen));
                if free {
                    taken[*at] = Some(n);
                }
                free
            })
        }
        let takes = |p: &Pip| {
            let kinds: Vec<_> = p.options().into_iter().flatten().collect();
            let exactly = |have: &Pip| kinds.iter().any(|k| *have == Pip::One(*k));
            let also = |have: &Pip| have.options().iter().flatten().any(|o| kinds.contains(o));
            let mut all: Vec<usize> = (0..self.pips.len()).filter(|i| also(&self.pips[*i])).collect();
            all.sort_by_key(|i| !exactly(&self.pips[*i]));
            all
        };
        let takes: Vec<Vec<usize>> = by.pips.iter().map(takes).collect();
        let mut taken = vec![None; self.pips.len()];
        let mut other = by.generic;
        for (n, p) in by.pips.iter().enumerate() {
            if !place(n, &takes, &mut taken, &mut vec![]) {
                other += p.mana_value();
            }
        }
        let mut stays = taken.iter().map(Option::is_none);
        self.pips.retain(|_| stays.next().unwrap());
        if !only_colored {
            self.less_generic(other);
        }
    }

    /// Whoever pays `{2}` for `{2/W}` has two generic mana more in the cost.
    fn less_generic(&mut self, mut n: u32) {
        let now = n.min(self.generic);
        (self.generic, n) = (self.generic - now, n - now);
        while n > 0 {
            if let Some(rest) = self.without(Pip::Tap) {
                (*self, n) = (rest, n - 1);
                continue;
            }
            let Some(at) = self.pips.iter().position(|p| matches!(p, Pip::TwoOr(_))) else {
                return;
            };
            self.pips.remove(at);
            self.generic += u32::from(n == 1);
            n = n.saturating_sub(2);
        }
    }

    /// With so much generic mana less, after everything else that changes it.
    pub(crate) fn cheaper(&self, n: u32) -> ManaCost {
        let mut cost = self.clone();
        cost.less_generic(n);
        cost.at_least(cost.least);
        cost
    }

    /// Without what the picked objects save, and with what they cost.
    pub(crate) fn saved(&self, r: &Reserved) -> ManaCost {
        let mut cost = self.clone();
        cost.reduce(&r.less, false);
        cost.cheaper(r.saves).plus(&r.more)
    }

    fn at_least(&mut self, n: u32) {
        self.generic += n.saturating_sub(self.mana_value());
    }
}

/// "{X} less, where X is its power" does nothing if that is negative (rule 107.1b).
fn no_less_than_nothing(look: Look, v: &Value, ctx: &EffectCtx) -> i32 {
    match v {
        Value::Times(all) => match &all[..] {
            [Value::N(n), rest @ ..] => n * rest.iter().map(|v| look.value(v, ctx)).product::<i32>().max(0),
            _ => look.value(v, ctx),
        },
        _ => look.value(v, ctx),
    }
}

impl Look<'_> {
    /// Before anything is chosen. A mode that is not chosen needs no targets.
    pub(crate) fn open_aims(&self, b: &Body, ctx: &EffectCtx) -> Aims {
        let number = |v: &Value| self.value(v, ctx).max(0) as u32;
        let one = |s: &TargetSpec, chosen: bool| {
            let least = if chosen { number(&s.min) } else { 0 };
            (least, number(&s.max), self.legal_targets(&s.what, ctx))
        };
        let first = b.targets.iter().map(|s| one(s, true));
        let modes = b.modes.iter().flat_map(|m| &m.targets).map(|s| one(s, false));
        let spliced = b.spliced.iter().flat_map(|m| &m.targets).map(|s| one(s, true));
        Aims {
            chosen: vec![],
            open: first.chain(modes).chain(spliced).collect(),
        }
    }
}

impl Game {
    /// Whether it is cast or activated in the way that this is about, and from
    /// the right place.
    fn right_kind(&self, ctx: &EffectCtx, what: Priced, c: &CostChange) -> bool {
        let named = c.called.as_ref().is_none_or(|n| match what {
            Priced::Spell => *n == ctx.cast.way,
            Priced::Ability(a) => a.is_called(n),
        });
        let from = ctx.cast.from.filter(|_| matches!(what, Priced::Spell));
        let from = from.or_else(|| self.objects.get(&ctx.source).map(|o| o.zone));
        let ability = matches!(what, Priced::Ability(_)) && c.called.is_none();
        let there = match &c.from[..] {
            [] => !ability || from == Some(Zone::Battlefield),
            zones => from.is_some_and(|z| zones.contains(&z)),
        };
        named && there
    }

    /// Whether something elsewhere changes what this costs, apart from its
    /// conditions.
    fn change_fits(&self, look: Look, ctx: &EffectCtx, what: Priced, c: &CostChange, pov: Pov) -> bool {
        let f = match what {
            Priced::Spell => &c.spells,
            Priced::Ability(a) if c.except_mana && a.is_mana_ability() => &None,
            Priced::Ability(_) => &c.abilities,
        };
        let paid = |n: &String| matches!(what, Priced::Spell) && ctx.cast.times_paid(n) > 0;
        f.as_ref()
            .is_some_and(|f| *f != Filter::This && look.matches(ctx.source, f, pov))
            && self.right_kind(ctx, what, c)
            && c.of_extra.as_ref().is_none_or(paid)
    }

    /// Ends the rules about the next such spell or ability.
    pub(crate) fn use_up_changes(&mut self, ctx: &EffectCtx, what: Priced) {
        let p = ctx.controller;
        let look = self.look();
        let used = |f: &FloatingEffect| {
            let pov = Pov::new(f.controller, f.source);
            let next = |r: &PlayerRule| matches!(r, PlayerRule::ChangeCost(c) if c.next && self.change_fits(look, ctx, what, c, pov));
            f.players.contains(&p) && f.rules.iter().any(next)
        };
        let used: Vec<u64> = self.floating.iter().filter(|f| used(f)).map(|f| f.timestamp).collect();
        if !used.is_empty() {
            for f in self.floating.iter_mut().filter(|f| used.contains(&f.timestamp)) {
                f.players.retain(|q| *q != p);
            }
            self.dirty = true;
        }
    }

    /// The cost after everything that changes it. `aims` is only asked for if
    /// something depends on the targets.
    pub(crate) fn adjusted_cost(
        &self,
        look: Look,
        ctx: &EffectCtx,
        mut cost: ManaCost,
        what: Priced,
        aims: &dyn Fn() -> Aims,
    ) -> Price {
        let (p, it) = (ctx.controller, ctx.source);
        let found = OnceCell::new();
        let aims = || found.get_or_init(aims);
        let about_them = |source: ObjectId, you: PlayerId| EffectCtx {
            that: Some(it),
            that_player: Some(p),
            ..EffectCtx::new(source, you)
        };
        let mut steps: Vec<Step> = vec![];
        let mut at_least = 0;
        let mut plus = vec![];
        let mut instead = None;
        let mut apply = |c: &CostChange, own: &EffectCtx| {
            let cheaper = c.less.is_some() || c.less_cost_of.is_some() || matches!(c.by, Value::N(n) if n < 0);
            let these = c.targets_these.as_ref().map(|s| look.select(s, own));
            let hit = |t: &Target| {
                let like = match t {
                    Target::Object(o) => c.targets.as_ref().is_some_and(|f| look.matches(*o, f, own.pov())),
                    Target::Player(p) => c.targets_player.is_some_and(|who| who.is(*p, own.controller)),
                };
                like || these.as_ref().is_some_and(|all| all.contains(t))
            };
            let any_target = c.targets.is_none() && c.targets_player.is_none() && these.is_none();
            if !c.condition.as_ref().is_none_or(|c| look.condition(c, own))
                || !(any_target || aims().at_least(c.targets_at_least, cheaper, hit))
            {
                return;
            }
            let often = match &c.for_targets {
                _ if c.each_target => aims().count() as i32 - 1,
                Some(f) => aims().like(cheaper, |t| match t {
                    Target::Object(o) => look.matches(*o, f, own.pov()),
                    Target::Player(_) => *f == Filter::Any,
                }),
                None => 1,
            };
            let symbols = c.each_symbol.map_or(1, |color| {
                let own = self.objects.get(&it).map(|o| self.db.card(o.face()));
                let of = match what {
                    Priced::Spell => own.and_then(|d| d.cost.clone()).unwrap_or_default(),
                    Priced::Ability(a) => a.mana_cost(),
                };
                of.pips.iter().filter(|p| p.any_of(&[color])).count() as i32
            });
            let times = often * symbols * look.value(&c.times, own);
            let of = |m: &Option<ManaCost>| m.as_ref().map(|m| m.times(times)).unwrap_or_default();
            for _ in 0..times {
                plus.extend(c.plus.rest().cloned());
            }
            instead = instead.take().or(c.instead.clone());
            let mut less = of(&c.less);
            for id in c.less_cost_of.iter().flat_map(|s| look.objects(s, own)) {
                let printed = self.objects.get(&id).map(|o| self.db.card(o.face()));
                less = less.plus(&printed.and_then(|d| d.cost.clone()).unwrap_or_default().with_x(0));
            }
            // "Where X is the power of the creature it targets."
            let by = match format!("{:?}", c.by).contains("Target(") {
                false => no_less_than_nothing(look, &c.by, own),
                true => {
                    let with = |t: &Target| {
                        let targets = vec![vec![*t]];
                        no_less_than_nothing(look, &c.by, &EffectCtx { targets, ..own.clone() })
                    };
                    aims().each().map(with).min().unwrap_or(0)
                }
            };
            let by = match &c.of_extra {
                Some(name) => {
                    let o = self.objects.get(&it);
                    let extras = o.map(|o| &self.db.card(o.face()).optional_costs);
                    let extras = extras.into_iter().flatten().filter(|x| x.name == *name);
                    by.max(-extras.map(|x| x.cost.mana().generic as i32).sum::<i32>())
                }
                None => by,
            };
            steps.push(Step {
                by: by * often.max(0),
                more: of(&c.more),
                less,
                only_colored: c.only_colored,
                keeps: c.keeps,
            });
            at_least = at_least.max(c.at_least);
        };
        let called = |c: &CostChange| self.right_kind(ctx, what, c);
        let fits = |c: &CostChange, pov: Pov| self.change_fits(look, ctx, what, c, pov);
        for (source, c) in self.acting() {
            for a in &c.abilities {
                let Ability::ChangeCost(a) = &**a else { continue };
                let own = about_them(source, c.controller);
                let itself = matches!(what, Priced::Ability(_)) && a.abilities == Some(Filter::This) && source == it;
                if a.who.is(p, c.controller) && (itself && called(a) || fits(a, own.pov())) {
                    apply(a, &own);
                }
            }
        }
        for (rule, own) in look.cost_rules(p) {
            if fits(rule, own.pov()) {
                apply(rule, &about_them(own.source, own.controller));
            }
        }
        // Its own.
        match what {
            Priced::Spell => {
                for a in look.chars(it).iter().flat_map(|c| &c.abilities) {
                    match &**a {
                        Ability::ChangeCost(a) if a.spells == Some(Filter::This) && called(a) => apply(a, ctx),
                        _ => {}
                    }
                }
            }
            Priced::Ability(a) => a.costs.iter().for_each(|c| apply(c, ctx)),
        }
        let replaced = instead.is_some() && matches!(what, Priced::Ability(_));
        cost = instead.unwrap_or(cost);
        for s in &steps {
            cost.generic += s.by.max(0) as u32;
            cost = cost.plus(&s.more);
        }
        // The player applies them in any order. What leaves something goes
        // first, and then what is only for coloured mana.
        steps.sort_by_key(|s| (std::cmp::Reverse(s.keeps), !s.only_colored, s.less.pips.is_empty()));
        for s in &steps {
            let before = cost.mana_value();
            cost.reduce(&s.less, s.only_colored);
            cost.less_generic((-s.by).max(0) as u32);
            cost.at_least(s.keeps.min(before));
        }
        cost.at_least(at_least);
        // What is sacrificed for emerge makes it cheaper later.
        if at_least > 0 && matches!(what, Priced::Spell)
            || cost.pips.iter().any(|p| p.takes_life() || matches!(p, Pip::TwoOr(_)))
        {
            cost.least = at_least;
        }
        Price {
            mana: cost,
            plus,
            replaced,
        }
    }
}
