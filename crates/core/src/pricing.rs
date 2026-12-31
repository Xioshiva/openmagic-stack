//! What spells and abilities cost after everything that changes it (rules
//! 118.7, 601.2f, 602.2b).

use crate::card::*;
use crate::chars::*;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::mana::{ManaCost, Pip};
use crate::types::*;
use std::cell::OnceCell;

/// What has a cost.
#[derive(Clone, Copy)]
pub(crate) enum Priced<'a> {
    Spell,
    Ability(&'a Activated),
}

/// The targets, as far as they are known while a cost is worked out. Until
/// they are chosen, the player counts on the ones that make it cheaper.
#[derive(Default)]
pub(crate) struct Aims {
    pub chosen: Vec<Target>,
    /// How many each open slot still needs, and what is possible for it.
    pub open: Vec<(u32, Vec<Target>)>,
}

impl Aims {
    /// Whether one of the targets is like that. If it can be avoided and is
    /// not wanted, it is not.
    fn any(&self, wanted: bool, is: impl Fn(&Target) -> bool) -> bool {
        self.chosen.iter().any(&is)
            || self.open.iter().any(|(needs, all)| match wanted {
                true => all.iter().any(&is),
                false => (all.iter().filter(|t| !is(t)).count() as u32) < *needs,
            })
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

    /// Rules 118.7b to 118.7g.
    fn reduce(&mut self, by: &ManaCost, only_colored: bool) {
        for p in &by.pips {
            let kinds: Vec<_> = p.options().into_iter().flatten().collect();
            let exactly = |have: &Pip| kinds.iter().any(|k| *have == Pip::One(*k));
            let also = |have: &Pip| have.options().iter().flatten().any(|o| kinds.contains(o));
            let at = self
                .pips
                .iter()
                .position(exactly)
                .or_else(|| self.pips.iter().position(also));
            match at {
                Some(i) => drop(self.pips.remove(i)),
                None if only_colored => {}
                None => self.generic = self.generic.saturating_sub(p.mana_value()),
            }
        }
        if !only_colored {
            self.generic = self.generic.saturating_sub(by.generic);
        }
    }

    fn at_least(&mut self, n: u32) {
        self.generic += n.saturating_sub(self.mana_value());
    }
}

impl Look<'_> {
    /// Before anything is chosen. A mode that is not chosen needs no targets.
    pub(crate) fn open_aims(&self, b: &Body, ctx: &EffectCtx) -> Aims {
        let one = |s: &TargetSpec, chosen: bool| {
            let least = if chosen {
                self.value(&s.min, ctx).max(0) as u32
            } else {
                0
            };
            (least, self.legal_targets(&s.what, ctx))
        };
        let first = b.targets.iter().map(|s| one(s, true));
        let modes = b.modes.iter().flat_map(|m| &m.targets).map(|s| one(s, false));
        Aims {
            chosen: vec![],
            open: first.chain(modes).collect(),
        }
    }
}

impl Game {
    /// The cost after everything that changes it. `aims` is only asked for if
    /// something depends on the targets.
    pub(crate) fn adjusted_cost(
        &self,
        look: Look,
        ctx: &EffectCtx,
        mut cost: ManaCost,
        what: Priced,
        aims: &dyn Fn() -> Aims,
    ) -> ManaCost {
        let (p, it) = (ctx.controller, ctx.source);
        let found = OnceCell::new();
        let aims = || found.get_or_init(aims);
        let mut steps: Vec<Step> = vec![];
        let mut at_least = 0;
        let mut apply = |c: &CostChange, own: &EffectCtx| {
            let cheaper = c.less.is_some() || c.less_cost_of.is_some() || matches!(c.by, Value::N(n) if n < 0);
            let is = |f: &Filter| {
                let hit = |t: &Target| matches!(t, Target::Object(o) if look.matches(*o, f, own.pov()));
                aims().any(cheaper, hit)
            };
            if !c.condition.as_ref().is_none_or(|c| look.condition(c, own)) || !c.targets.as_ref().is_none_or(is) {
                return;
            }
            let often = match c.each_target {
                true => aims().count() as i32 - 1,
                false => 1,
            };
            let times = often * look.value(&c.times, own);
            let of = |m: &Option<ManaCost>| m.as_ref().map(|m| m.times(times)).unwrap_or_default();
            let mut less = of(&c.less);
            for id in c.less_cost_of.iter().flat_map(|s| look.objects(s, own)) {
                let printed = self.objects.get(&id).map(|o| self.db.card(o.face()));
                less = less.plus(&printed.and_then(|d| d.cost.clone()).unwrap_or_default().with_x(0));
            }
            steps.push(Step {
                by: look.value(&c.by, own) * often.max(0),
                more: of(&c.more),
                less,
                only_colored: c.only_colored,
                keeps: c.keeps,
            });
            at_least = at_least.max(c.at_least);
        };
        let from = ctx.cast.from.filter(|_| matches!(what, Priced::Spell));
        let from = from.or_else(|| self.objects.get(&it).map(|o| o.zone));
        let called = |c: &CostChange| {
            let named = c.called.as_ref().is_none_or(|n| match what {
                Priced::Spell => *n == ctx.cast.way,
                Priced::Ability(a) => a.is_called(n),
            });
            let ability = matches!(what, Priced::Ability(_)) && c.called.is_none();
            let there = match &c.from[..] {
                [] => !ability || from == Some(Zone::Battlefield),
                zones => from.is_some_and(|z| zones.contains(&z)),
            };
            named && there
        };
        // From elsewhere.
        let fits = |c: &CostChange, pov: Pov| {
            let f = match what {
                Priced::Spell => &c.spells,
                Priced::Ability(a) if c.except_mana && a.is_mana_ability() => &None,
                Priced::Ability(_) => &c.abilities,
            };
            f.as_ref()
                .is_some_and(|f| *f != Filter::This && look.matches(it, f, pov))
                && called(c)
        };
        for (source, c) in self.acting() {
            for a in &c.abilities {
                let Ability::ChangeCost(a) = &**a else { continue };
                let own = EffectCtx::new(source, c.controller);
                let itself = matches!(what, Priced::Ability(_)) && a.abilities == Some(Filter::This) && source == it;
                if a.who.is(p, c.controller) && (itself && called(a) || fits(a, own.pov())) {
                    apply(a, &own);
                }
            }
        }
        for (rule, own) in look.cost_rules(p) {
            if fits(rule, own.pov()) {
                apply(rule, &own);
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
        for s in &steps {
            cost.generic += s.by.max(0) as u32;
            cost = cost.plus(&s.more);
        }
        for s in &steps {
            let before = cost.mana_value();
            cost.generic = cost.generic.saturating_sub((-s.by).max(0) as u32);
            cost.reduce(&s.less, s.only_colored);
            cost.at_least(s.keeps.min(before));
        }
        cost.at_least(at_least);
        cost
    }
}
