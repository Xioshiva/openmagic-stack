//! What happens when somebody taps a permanent for mana (rule 106.12): effects
//! that change how much it gives, and triggered mana abilities, which resolve
//! at once and without the stack (rules 605.1b, 605.4a).

use crate::card::*;
use crate::chars::*;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::mana::*;
use crate::triggers::Waiting;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// More of these at once are not told apart.
const MOST: usize = 150;

/// What using a mana ability gives in the end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Yield {
    /// All of it.
    pub mana: ManaPool,
    /// What the ability itself gives.
    pub own: ManaPool,
    /// Triggered mana abilities, with the mana that each of them adds. `None`
    /// if the engine has to find that out while it resolves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<(Waiting, Option<ManaPool>)>,
}

impl Yield {
    pub fn plain(mana: ManaPool) -> Self {
        Yield {
            mana,
            own: mana,
            more: vec![],
        }
    }
    /// The part that is not from the permanent itself.
    pub fn others_part(&self) -> ManaPool {
        let mut out = ManaPool::default();
        self.more.iter().filter_map(|(_, m)| *m).for_each(|m| out.add(&m));
        out
    }
}

/// Everything that taking one of these this many times can come to.
fn mixtures(options: &[ManaPool], times: u32) -> Vec<ManaPool> {
    let mut all = vec![ManaPool::default()];
    for _ in 0..times {
        let mut next: Vec<ManaPool> = vec![];
        for (old, more) in all.iter().flat_map(|a| options.iter().map(move |o| (a, o))) {
            let mut new = *old;
            new.add(more);
            if next.len() < MOST && !next.contains(&new) {
                next.push(new);
            }
        }
        all = next;
    }
    all
}

/// Whether something in it is about tapping for mana.
pub(crate) fn watches_taps(card: &CardDef) -> bool {
    let text = format!("{card:?}");
    text.contains("TapsForMana") || text.contains("ChangeMana")
}

/// Whether something in it minds which lands mana is from.
pub(crate) fn minds_basics(card: &CardDef) -> bool {
    let only = |a: &Arc<Ability>| {
        matches!(
            &**a,
            Ability::OnlyManaFrom {
                from: SpentKind::BasicLand,
                ..
            }
        )
    };
    card.abilities.iter().any(only)
}

impl Triggered {
    /// Rule 605.1b: it triggers from a mana ability, has no target and could
    /// add mana.
    pub(crate) fn is_mana_ability(&self) -> bool {
        matches!(self.when, Trigger::TapsForMana { .. })
            && self.body.targets.is_empty()
            && self.body.modes.is_empty()
            && self.body.could_add_mana()
    }
}

impl Ability {
    /// An activated or a triggered mana ability.
    pub(crate) fn is_for_mana(&self) -> bool {
        match self {
            Ability::Activated(a) => a.is_mana_ability(),
            Ability::Triggered(t) => t.is_mana_ability(),
            _ => false,
        }
    }
}

impl Body {
    /// Perhaps only if something is true, or if somebody chooses so.
    pub(crate) fn could_add_mana(&self) -> bool {
        fn could(all: &[Effect]) -> bool {
            all.iter().any(|e| match e {
                Effect::AddMana { .. } => true,
                Effect::If { then, otherwise, .. } | Effect::Pay { then, otherwise, .. } => {
                    could(then) || could(otherwise)
                }
                Effect::May { effects, otherwise, .. } => could(effects) || could(otherwise),
                _ => false,
            })
        }
        could(&self.effects)
    }
}

impl Look<'_> {
    /// What these effects come to now, if it is one "if" for all of it.
    pub(crate) fn branch<'a>(&self, all: &'a [Effect], ctx: &EffectCtx) -> &'a [Effect] {
        match all {
            [Effect::If {
                condition,
                then,
                otherwise,
            }] => self.branch(
                if self.condition(condition, ctx) {
                    then
                } else {
                    otherwise
                },
                ctx,
            ),
            _ => all,
        }
    }
}

impl ManaPool {
    /// Which types of mana are in it.
    pub(crate) fn kinds(&self) -> impl Iterator<Item = ManaType> + '_ {
        ManaType::ALL.into_iter().filter(|t| self.0[*t as usize] > 0)
    }
}

impl Game {
    /// Everything that using a mana ability of `object` can come to, if the
    /// ability itself gives one of these amounts. `taps` says whether {T} is
    /// a part of its cost.
    pub(crate) fn yields(&self, p: PlayerId, object: ObjectId, taps: bool, options: Vec<ManaPool>) -> Vec<Yield> {
        if !self.watches_taps {
            return options.into_iter().map(Yield::plain).collect();
        }
        let mut out: Vec<Yield> = vec![];
        let options = self.changed_mana(p, object, taps, options);
        for own in options {
            let mut all = vec![Yield::plain(own)];
            for w in self.mana_triggers(p, object, taps, own) {
                let gives = self.gives_more(&w);
                let mut next: Vec<Yield> = vec![];
                for y in &all {
                    for m in &gives {
                        let mut y = y.clone();
                        y.more.push((w.clone(), *m));
                        m.iter().for_each(|m| y.mana.add(m));
                        if next.len() < MOST && next.iter().all(|o| o.mana != y.mana) {
                            next.push(y);
                        }
                    }
                }
                all = next;
            }
            for y in all {
                if out.iter().all(|o| o.mana != y.mana) {
                    out.push(y);
                }
            }
        }
        out
    }

    /// The amounts that a triggered mana ability can add. It is one unknown
    /// amount if that is not the first thing that it does.
    fn gives_more(&self, w: &Waiting) -> Vec<Option<ManaPool>> {
        let Ability::Triggered(t) = &*w.ability else {
            return vec![None];
        };
        let look = self.look();
        let mut found = vec![];
        if let [Effect::AddMana {
            who,
            mana,
            of,
            times,
            mixed,
            rule,
        }, ..] = look.branch(&t.body.effects, &w.ctx)
        {
            // What it can be spent on is not known where these are added up.
            if rule.as_ref().is_some_and(|r| r.only.is_some()) {
                return vec![None];
            }
            let gets = look.players(who, &w.ctx);
            if gets[..] == [w.ctx.that_player.unwrap_or(w.ctx.controller)] {
                let times = look.value(times, &w.ctx).max(0) as u32;
                found = look.mana_options(mana, of.as_ref(), &w.ctx);
                match mixed {
                    true => found = mixtures(&found, times),
                    false => found.iter_mut().for_each(|m| *m = m.times(times)),
                }
            }
        }
        match found.is_empty() {
            true => vec![None],
            false => found.into_iter().map(Some).collect(),
        }
    }

    /// "It produces twice as much of that mana instead" (rule 614).
    pub(crate) fn changed_mana(
        &self,
        p: PlayerId,
        object: ObjectId,
        taps: bool,
        mut options: Vec<ManaPool>,
    ) -> Vec<ManaPool> {
        let look = self.look();
        let abilities = self.acting().flat_map(|(id, c)| {
            let changes = c.abilities.iter().filter_map(|a| match &**a {
                Ability::ChangeMana(m) => Some(m),
                _ => None,
            });
            let pov = Pov::new(c.controller, id);
            changes
                .filter(move |m| m.who.is(p, c.controller))
                .map(move |m| (m, pov))
        });
        let rules = look.rules_of(p).filter_map(|r| match &r.rule {
            PlayerRule::ChangeMana(m) => Some((m, r.pov())),
            _ => None,
        });
        for (m, pov) in abilities.chain(rules) {
            if !(taps || m.any_way) || !look.matches(object, &m.what, pov) {
                continue;
            }
            let mut next: Vec<ManaPool> = vec![];
            let mut add = |new: ManaPool| match next.contains(&new) {
                true => (),
                false => next.push(new),
            };
            for old in options {
                let mut stays = ManaPool::default();
                for t in ManaType::ALL
                    .into_iter()
                    .filter(|t| !m.of.is_empty() && !m.of.contains(t))
                {
                    stays.0[t as usize] = old.0[t as usize];
                }
                let n = old.total() - stays.total();
                let into = look.mana_into(m, pov);
                if n == 0 || n < m.at_least || into.is_empty() {
                    add(old.times(if n < m.at_least { 1 } else { m.times }));
                    continue;
                }
                let n = if m.only_one { 1 } else { n * m.times };
                for t in into {
                    let mut new = ManaPool::one(t).times(n);
                    new.add(&stays);
                    add(new);
                }
            }
            options = next;
        }
        options
    }

    /// The triggered mana abilities that this sets off.
    fn mana_triggers(&self, p: PlayerId, object: ObjectId, taps: bool, mana: ManaPool) -> Vec<Waiting> {
        let look = self.look();
        let ev = Event::TappedForMana {
            player: p,
            source: object,
            mana,
            taps,
        };
        let mut found = vec![];
        for (id, c) in self.acting() {
            for (index, a) in c.abilities.iter().enumerate() {
                let Ability::Triggered(t) = &**a else { continue };
                if t.from != Zone::Battlefield || !t.is_mana_ability() {
                    continue;
                }
                let you = c.controller;
                let Some(about) = look.triggers(&t.when, &ev, Pov::new(you, id), false) else {
                    continue;
                };
                let o = look.object(id);
                if t.is_limited() && o.is_some_and(|o| o.used_up(c, index)) {
                    continue;
                }
                let ctx = EffectCtx {
                    that: about.that,
                    that_player: about.player,
                    amount: about.amount as i32,
                    produced: mana.kinds().collect(),
                    ability: Some(a.clone()),
                    giver: c.giver(index),
                    cast: o.map(|o| o.cast.clone()).unwrap_or_default(),
                    ..EffectCtx::new(id, you)
                };
                let conditions = t.condition.iter().chain(&t.only_while);
                if conditions.into_iter().all(|c| look.condition(c, &ctx)) {
                    found.push(Waiting::new(you, a.clone(), ctx));
                }
            }
        }
        for d in self.delayed.iter().filter(|d| d.every) {
            let Ability::Triggered(t) = &*d.waiting.ability else {
                continue;
            };
            if !t.is_mana_ability() {
                continue;
            }
            let mut w = d.waiting.clone();
            let Some(about) = look.triggers(&t.when, &ev, w.ctx.pov(), false) else {
                continue;
            };
            (w.ctx.that, w.ctx.that_player) = (about.that, about.player);
            w.ctx.amount = about.amount as i32;
            w.ctx.produced = mana.kinds().collect();
            if t.condition.as_ref().is_none_or(|c| look.condition(c, &w.ctx)) {
                found.push(w);
            }
        }
        found
    }

    /// The mana of the ability and of what it triggers is added. Returns what
    /// else happens then; the last task comes first.
    pub(crate) fn add_yield(
        &mut self,
        p: PlayerId,
        object: ObjectId,
        taps: bool,
        y: Yield,
        from: ManaFrom,
        rule: Option<Arc<ManaRule>>,
    ) -> Vec<Task> {
        self.add_mana(p, object, y.own, from, rule);
        let mut tasks = vec![];
        for (w, mana) in y.more {
            let Ability::Triggered(t) = &*w.ability else { continue };
            let mut queue = self.look().branch(&t.body.effects, &w.ctx).to_vec();
            if let (Some(mana), [Effect::AddMana { rule, .. }, ..]) = (mana, &queue[..]) {
                let look = self.look();
                let from = look.chars(w.ctx.source).map(|c| self.mana_from(c)).unwrap_or_default();
                let rule = look.settled_mana(rule, w.ctx.pov());
                self.add_mana(p, w.ctx.source, mana, from, rule);
                queue.remove(0);
            }
            if t.is_limited() {
                self.note_trigger(&w);
            }
            if !queue.is_empty() {
                tasks.push(Task::Effects {
                    ctx: w.ctx,
                    queue: queue.into(),
                });
            }
        }
        tasks.reverse();
        if self.watches_taps {
            self.emit(Event::TappedForMana {
                player: p,
                source: object,
                mana: y.own,
                taps,
            });
        }
        tasks
    }

    /// "This ability triggers only once each turn."
    fn note_trigger(&mut self, w: &Waiting) {
        let used = self.look().chars(w.ctx.source).and_then(|c| {
            let index = c.abilities.iter().position(|a| *a == w.ability)?;
            c.limited(index)
        });
        if let Some(o) = self.objects.get_mut(&w.ctx.source) {
            o.note_use(used);
        }
    }
}
