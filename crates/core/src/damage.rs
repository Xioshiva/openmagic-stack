//! Dealing damage (rule 120).

use crate::builtin;
use crate::card::*;
use crate::chars::*;
use crate::decision::*;
use crate::effects::{EffectCtx, Shield};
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
    /// It can't be prevented.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub for_sure: bool,
}

/// Damage on its way: replacement and prevention effects still have to apply.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct DamageEvent {
    specs: Vec<DamageSpec>,
    /// Entries before this one are settled.
    at: usize,
    /// Effects that had their one chance on the current entry (rule 614.5).
    used: Vec<Changer>,
    /// The same for the next entries, where only a part of one was moved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rest: Vec<Vec<Changer>>,
    /// What lost a shield counter for all of it.
    #[serde(default)]
    shielded: Vec<Target>,
    /// What effects changed about it, for what they do afterwards.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    changed: Vec<Changed>,
    /// What was prevented so far, for each player and permanent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    prevented: Vec<(Target, u32)>,
    /// What the spell or ability that deals it targets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    aimed_at: Vec<Target>,
    /// Somebody is asked whether to apply this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    asked: Option<usize>,
}

/// Whether something in it asks who was ever dealt combat damage by what.
pub(crate) fn minds_strikes(card: &CardDef) -> bool {
    format!("{card:?}").contains("StruckBy")
}

impl DamageEvent {
    fn prevented(&mut self, to: Target, amount: u32) {
        match self.prevented.iter_mut().find(|x| x.0 == to) {
            Some(x) => x.1 += amount,
            None => self.prevented.push((to, amount)),
        }
    }
}

/// Damage that an effect changed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Changed {
    by: Changer,
    source: ObjectId,
    target: Target,
    /// How much was prevented, or how much it was before.
    amount: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Changer {
    /// `ChangeDamage` ability of a permanent, by index.
    Ability(ObjectId, usize),
    /// An effect that lasts for a while, by index.
    Shield(usize),
    /// Shield counter on what the damage is for (rule 122.1c).
    ShieldCounter,
    /// Protection (rule 702.16e), or no combat damage is dealt this turn.
    Barrier,
}

/// Damage takes these counters away (rules 120.3c, 120.3h).
const LOSES_COUNTERS: [(CardType, &str); 2] = [
    (CardType::Planeswalker, counters::LOYALTY),
    (CardType::Battle, counters::DEFENSE),
];

impl Look<'_> {
    pub(crate) fn hits(&self, to: DamageTo, target: Target, you: PlayerId) -> bool {
        let is = |t| target.object().and_then(|o| self.chars(o)).is_some_and(|c| c.is(t));
        match to {
            DamageTo::Anything => true,
            DamageTo::Player => target.player().is_some(),
            DamageTo::PlayerOrBattle => target.player().is_some() || is(CardType::Battle),
            DamageTo::OpponentOrBattle => target.player().is_some_and(|p| p != you) || is(CardType::Battle),
            DamageTo::You => target.player() == Some(you),
            DamageTo::Opponent => target.player().is_some_and(|p| p != you),
            DamageTo::PlayerOrPlaneswalker => target.player().is_some() || is(CardType::Planeswalker),
            DamageTo::Creature => is(CardType::Creature),
        }
    }

    /// Whether an effect says something about this damage.
    fn changes(&self, how: &DamageChange, d: &DamageSpec, ctx: &EffectCtx) -> bool {
        let to = match &how.to {
            DamageOn::Kind(kind) => self.hits(*kind, d.target, ctx.controller),
            DamageOn::These(Recipients { players, permanents }) => {
                let among = players
                    .as_ref()
                    .is_some_and(|s| self.select(s, ctx).contains(&d.target));
                let fits = |f: &Filter| d.target.object().is_some_and(|o| self.matches(o, f, ctx.pov()));
                among || permanents.as_ref().is_some_and(fits)
            }
        };
        let number = |v: &Value| self.value(v, ctx);
        let hurt = d.target.player().or_else(|| self.controller(d.target.object()?));
        to && (!how.across || hurt != self.controller(d.source))
            && how.combat.is_none_or(|c| c == d.combat)
            && self.matches(d.source, &how.from, ctx.pov())
            && how.at_least.as_ref().is_none_or(|v| d.amount as i32 >= number(v))
            && how.at_most.as_ref().is_none_or(|v| d.amount as i32 <= number(v))
            && how.condition.as_ref().is_none_or(|c| self.condition(c, ctx))
    }

    /// Everything that can be chosen as a source of damage (rule 609.7a).
    pub(crate) fn damage_sources(&self) -> Vec<ObjectId> {
        let g = self.g;
        let known = |id: &ObjectId| {
            let zone = self.object(*id).map(|o| o.zone);
            zone.is_some_and(|z| !matches!(z, Zone::Hand | Zone::Library | Zone::Outside))
        };
        let on_stack = g.stack.iter().map(|i| &i.ctx);
        let waiting = on_stack.chain(g.delayed.iter().map(|d| &d.waiting.ctx));
        let about = waiting.flat_map(|c| [Some(c.source), c.that.filter(known)]).flatten();
        let command = g.players.iter().flat_map(|p| &p.command).copied();
        let command = command.filter(|id| g.objects[id].card != builtin::EFFECT && g.objects[id].face_down.is_none());
        let mut all: Vec<ObjectId> = self.map.keys().copied().chain(about).chain(command).collect();
        all.retain(|id| self.object(*id).is_some());
        all.sort();
        all.dedup();
        all
    }

    /// The same change for an effect that begins, which knows what it is about
    /// from then on: "those creatures", "the source of your choice".
    pub(crate) fn settled_damage(&self, mut how: DamageChange, ctx: &EffectCtx) -> DamageChange {
        how.from = self.settled_filter(&how.from, ctx.pov());
        if let DamageOn::These(to) = &mut how.to {
            to.players = to.players.as_ref().map(|s| Sel::These(self.select(s, ctx)));
            to.permanents = to.permanents.as_ref().map(|f| self.settled_filter(f, ctx.pov()));
        }
        how
    }
}

impl Filter {
    /// What is about this spell is about the permanent from now on.
    pub(crate) fn follow(&mut self, spell: ObjectId, permanent: ObjectId) {
        match self {
            Filter::Is(s) => {
                if let Sel::These(all) = &mut **s {
                    let it = all.iter_mut().filter(|t| **t == Target::Object(spell));
                    it.for_each(|t| *t = Target::Object(permanent));
                }
            }
            Filter::All(all) | Filter::AnyOf(all) => all.iter_mut().for_each(|f| f.follow(spell, permanent)),
            Filter::Not(f) => f.follow(spell, permanent),
            _ => {}
        }
    }
}

impl DamageChange {
    /// It prevents all of the damage, and nothing else.
    fn just_stops(&self) -> bool {
        self.prevent == Some(Value::ThatMuch) && self.then.is_empty() && !self.may
    }
}

impl DamageEvent {
    /// Somebody left, so that other effects may change it now.
    pub fn ask_again(&mut self) {
        self.asked = None;
    }
}

impl Game {
    /// Deals all of this damage at the same time, before anything else happens.
    pub(crate) fn deal_damage(&mut self, specs: Vec<DamageSpec>) {
        let real = specs.iter().filter(|d| d.amount > 0);
        let both = real.flat_map(|d| [Some(d.source), d.target.object()]);
        self.unmask(both.flatten().collect::<Vec<_>>());
        self.agenda.push(Task::DealDamage(DamageEvent {
            specs,
            at: 0,
            used: vec![],
            rest: vec![],
            shielded: vec![],
            prevented: vec![],
            changed: vec![],
            aimed_at: self.cause().map_or(vec![], |x| x.targets.concat()),
            asked: None,
        }));
    }

    /// Applies replacement and prevention effects (rule 616.1), then deals.
    pub(crate) fn run_damage(&mut self, mut e: DamageEvent, answer: Option<Choice>) {
        let mut agreed = match answer {
            Some(Choice::Yes) => Some(true),
            Some(Choice::No) => Some(false),
            _ => None,
        };
        let mut pick = match answer {
            Some(Choice::Replacement { index, .. }) => Some(index),
            _ => e.asked.take(),
        };
        while let Some(&d) = e.specs.get(e.at) {
            let affected = match d.target {
                Target::Player(p) => (!self.player(p).lost).then_some(p),
                Target::Object(o) => self
                    .cache
                    .get(&o)
                    .filter(|c| c.can_be_dealt_damage())
                    .map(|c| c.controller),
            };
            // Damage of 0 is no damage and cannot be increased (rule 120.8, 614.7a).
            let Some(affected) = affected.filter(|_| d.amount > 0) else {
                e.specs[e.at].amount = 0;
                e.at += 1;
                e.used = e.rest.pop().unwrap_or_default();
                continue;
            };
            let stoppable = self.is_stoppable(&d);
            let open = self.changers(&d, &e, stoppable);
            if open.is_empty() {
                e.at += 1;
                e.used = e.rest.pop().unwrap_or_default();
                continue;
            }
            let index = match pick.take() {
                Some(i) => i,
                None if self.stops_it(&open, stoppable).is_some() => self.stops_it(&open, stoppable).unwrap_or(0),
                None if self.order_matters(&open, d.amount) => {
                    let options = open
                        .iter()
                        .enumerate()
                        .map(|(index, c)| {
                            let source = match c {
                                Changer::Ability(id, _) => *id,
                                Changer::Shield(i) => self.shields[*i].ctx.source,
                                Changer::ShieldCounter | Changer::Barrier => d.target.object().unwrap_or(d.source),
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
            if let Some((how, ctx)) = self.changer(changer, d.amount).filter(|(how, _)| how.may) {
                let Some(yes) = agreed.take() else {
                    let amount = how.prevent.as_ref().map_or(0, |v| self.look().value(v, &ctx));
                    let kind = DecisionKind::May {
                        source: ctx.source,
                        effects: vec![Effect::PreventDamage {
                            to: Sel::These(vec![d.target]),
                            amount: Value::N(amount.min(d.amount as i32)),
                        }],
                        triggered: false,
                    };
                    e.asked = Some(index);
                    return self.ask(ctx.controller, kind, vec![Choice::Yes, Choice::No], Task::DealDamage(e));
                };
                if !yes {
                    e.used.push(changer);
                    continue;
                }
            }
            e.used.push(changer);
            match changer {
                Changer::Ability(..) => {
                    let Some((how, ctx)) = self.changer(changer, d.amount) else {
                        continue;
                    };
                    self.change_damage(&mut e, changer, &how, &ctx, stoppable, None);
                }
                Changer::Barrier => {
                    e.prevented(d.target, d.amount);
                    e.specs[e.at].amount = 0;
                }
                Changer::ShieldCounter => {
                    // One counter stops everything that is dealt at the same
                    // time, but not what cannot be prevented (rule 615.12).
                    e.shielded.push(d.target);
                    let mut stopped = 0;
                    for d in e.specs.iter_mut().filter(|x| x.target == d.target && x.amount > 0) {
                        if self.is_stoppable(d) {
                            stopped += std::mem::take(&mut d.amount);
                        }
                    }
                    e.prevented(d.target, stopped);
                    if let Some(id) = d.target.object() {
                        self.remove_counters(id, counters::SHIELD, 1);
                    }
                }
                Changer::Shield(i) => {
                    let Some((how, ctx)) = self.changer(changer, d.amount) else {
                        continue;
                    };
                    let left = self.shields[i].left;
                    let used = self.change_damage(&mut e, changer, &how, &ctx, stoppable, left);
                    if let Some(left) = &mut self.shields[i].left {
                        *left -= used;
                    }
                }
            }
        }
        // "The next time" is over, and shields are used up.
        let spent = |i: usize| e.changed.iter().any(|c| c.by == Changer::Shield(i));
        let mut at = 0;
        let tasks = self.after_damage(&e.changed);
        self.shields.retain(|s| {
            at += 1;
            !(s.next && spent(at - 1) || s.left == Some(0))
        });
        e.specs.retain(|d| d.amount > 0);
        if !e.prevented.is_empty() {
            self.begin_batch();
            for (to, amount) in e.prevented {
                self.emit(Event::DamagePrevented { to, amount });
            }
        }
        self.finish_damage(e.specs, e.aimed_at);
        self.agenda.extend(tasks);
    }

    /// The two of each pair fight each other, all at the same time (rule
    /// 701.14).
    pub(crate) fn fight(&mut self, pairs: &[(ObjectId, ObjectId)]) {
        let creatures = |(a, b): &&(_, _)| self.cache[a].is_creature() && self.cache[b].is_creature();
        let pairs: Vec<_> = pairs.iter().filter(creatures).copied().collect();
        let hit = |(source, target): (ObjectId, ObjectId)| DamageSpec {
            source,
            target: Target::Object(target),
            amount: self.cache[&source].pow().max(0) as u32,
            combat: false,
            for_sure: false,
        };
        let specs: Vec<_> = pairs.iter().flat_map(|&(a, b)| [hit((a, b)), hit((b, a))]).collect();
        if specs.is_empty() {
            return;
        }
        self.deal_damage(specs);
        self.begin_batch();
        for object in pairs.iter().flat_map(|&(a, b)| [a, b]) {
            let word = "fights".into();
            self.emit(Event::Did { object, word, to: None });
        }
    }

    /// The next damage to each of these is prevented, up to so much this turn.
    pub(crate) fn prevent_next(&mut self, shares: Vec<(Target, u32)>, ctx: &EffectCtx) {
        for (to, amount) in shares {
            let how = DamageChange {
                to: DamageOn::These(Recipients {
                    players: Some(Sel::These(vec![to])),
                    permanents: None,
                }),
                prevent: Some(Value::ThatMuch),
                ..DamageChange::default()
            };
            self.shields.push(Shield {
                ctx: ctx.clone(),
                how: Box::new(how),
                until: Duration::EndOfTurn,
                since: self.turn,
                next: false,
                left: Some(amount),
            });
        }
    }

    /// "That source" and "its controller".
    fn about_source(&self, source: ObjectId, ctx: EffectCtx) -> EffectCtx {
        EffectCtx {
            that: Some(source),
            that_player: self.look().controller(source),
            ..ctx
        }
    }

    /// The effect that changes damage, and what it knows.
    fn changer(&self, c: Changer, amount: u32) -> Option<(Box<DamageChange>, EffectCtx)> {
        let amount = amount as i32;
        match c {
            Changer::Ability(id, i) => {
                let c = self.actor(id);
                let Ability::ChangeDamage(how) = &*c.abilities[i] else {
                    return None;
                };
                let ctx = EffectCtx {
                    amount,
                    ability: Some(c.abilities[i].clone()),
                    giver: c.giver(i),
                    ..EffectCtx::new(id, c.controller)
                };
                Some((how.clone(), ctx))
            }
            Changer::Shield(i) => {
                let s = &self.shields[i];
                let ctx = EffectCtx {
                    amount,
                    ..s.ctx.clone()
                };
                Some((s.how.clone(), ctx))
            }
            Changer::ShieldCounter | Changer::Barrier => None,
        }
    }

    /// Returns how much is prevented or moved.
    fn change_damage(
        &mut self,
        e: &mut DamageEvent,
        by: Changer,
        how: &DamageChange,
        ctx: &EffectCtx,
        stoppable: bool,
        left: Option<u32>,
    ) -> u32 {
        let d = e.specs[e.at];
        let look = self.look();
        let number = |v: &Value| look.value(v, ctx).max(0) as u32;
        let mut amount = how.becomes.as_ref().map_or(d.amount, number);
        let plus = look.value(&how.plus, ctx);
        amount = amount.saturating_mul(how.times).saturating_add_signed(plus);
        let most = left.unwrap_or(u32::MAX).min(d.amount);
        let mut prevented = how.prevent.as_ref().filter(|_| stoppable).map_or(0, number);
        if how.per_source {
            let same = e.changed.iter().filter(|c| c.by == by && c.source == d.source);
            prevented = prevented.saturating_sub(same.map(|c| c.amount).sum());
        }
        prevented = prevented.min(most);
        amount = amount.saturating_sub(prevented);
        let onto = how.onto.as_ref().and_then(|s| {
            let ctx = self.about_source(d.source, ctx.clone());
            look.select(s, &ctx).first().copied()
        });
        let there = |t: &Target| match t {
            Target::Player(p) => !self.player(*p).lost,
            Target::Object(o) => {
                let c = self.cache.get(o);
                c.is_some_and(|c| c.can_be_dealt_damage())
            }
        };
        let onto = onto.filter(there);
        let moved = onto.filter(|_| left.is_some()).map(|_| most);
        if let Some(n) = moved {
            amount = n;
            if n < d.amount {
                // The rest stays where it was.
                let amount = d.amount - n;
                e.specs.insert(e.at + 1, DamageSpec { amount, ..d });
                e.rest.push(e.used.clone());
            }
        }
        if prevented > 0 {
            e.prevented(d.target, prevented);
        }
        let target = onto.unwrap_or(d.target);
        if let Target::Object(id) = target {
            if let Some(o) = self.objects.get_mut(&id).filter(|_| how.heals && amount > 0) {
                o.heal();
            }
        }
        e.specs[e.at] = DamageSpec { amount, target, ..d };
        e.changed.push(Changed {
            by,
            source: d.source,
            target: d.target,
            amount: match moved {
                Some(n) => n,
                None if how.prevent.is_some() && !how.anyway => prevented,
                None => d.amount,
            },
        });
        moved.unwrap_or(prevented)
    }

    /// What effects do because of damage that they changed. The last one comes
    /// first.
    fn after_damage(&self, changed: &[Changed]) -> Vec<Task> {
        let mut out: Vec<Changed> = vec![];
        let mut tasks = vec![];
        for c in changed {
            let Some((how, _)) = self.changer(c.by, 0).filter(|(how, _)| !how.then.is_empty()) else {
                continue;
            };
            // Once for all of it, unless it asks where the damage came from or
            // went to.
            let text = format!("{:?}", how.then).replace("ThatMuch", "");
            let (from, to) = (text.contains("That"), text.contains("Damaged"));
            let same =
                |o: &&mut Changed| o.by == c.by && (!from || o.source == c.source) && (!to || o.target == c.target);
            match out.iter_mut().find(same) {
                Some(o) => o.amount += c.amount,
                None => out.push(*c),
            }
        }
        for c in out.into_iter().rev() {
            let Some((how, ctx)) = self.changer(c.by, c.amount) else {
                continue;
            };
            let ctx = EffectCtx {
                damaged: vec![c.target],
                ..self.about_source(c.source, ctx)
            };
            tasks.push(Task::Effects {
                ctx,
                queue: how.then.into(),
            });
        }
        tasks
    }

    /// Which of these stops all of the damage, if nothing that comes before it
    /// could do anything more.
    fn stops_it(&self, open: &[Changer], stoppable: bool) -> Option<usize> {
        let plain = |c: &Changer| match self.changer(*c, 0) {
            Some((how, _)) => how.then.is_empty() && how.onto.is_none(),
            None => true,
        };
        let stops = |c: &Changer| match c {
            Changer::Barrier => true,
            Changer::Shield(i) if self.shields[*i].left.is_some() => false,
            _ => self.changer(*c, 0).is_some_and(|(how, _)| how.just_stops()),
        };
        let at = open.iter().position(stops).filter(|_| stoppable)?;
        open.iter().all(plain).then_some(at)
    }

    /// Effects that can still change this damage.
    fn changers(&self, d: &DamageSpec, e: &DamageEvent, stoppable: bool) -> Vec<Changer> {
        let look = self.look_at_sources();
        // It can't be dealt to something else instead.
        let fixed = |how: &DamageChange| how.onto.is_some() && self.is_hit_for_sure(d.target);
        let fits = |how: &DamageChange| !fixed(how) && (!how.aimed || e.aimed_at.contains(&d.target));
        let mut out = vec![];
        for (id, c) in self.acting() {
            for (i, a) in c.abilities.iter().enumerate() {
                let Ability::ChangeDamage(how) = &**a else {
                    continue;
                };
                let ctx = EffectCtx {
                    amount: d.amount as i32,
                    giver: c.giver(i),
                    ..EffectCtx::new(id, c.controller)
                };
                if fits(how) && look.changes(how, d, &ctx) {
                    out.push(Changer::Ability(id, i));
                }
            }
        }
        for (i, s) in self.shields.iter().enumerate() {
            // What can't be prevented uses up no shield (rule 615.12).
            let limited = s.left.is_some() || s.next;
            if s.left == Some(0) || !stoppable && limited && s.how.prevent.is_some() {
                continue;
            }
            if fits(&s.how) && look.changes(&s.how, d, &s.ctx) {
                out.push(Changer::Shield(i));
            }
        }
        let guarded = |id: ObjectId| self.has_counter(id, counters::SHIELD) && !e.shielded.contains(&d.target);
        if d.target.object().is_some_and(guarded) {
            out.push(Changer::ShieldCounter);
        }
        let protected = || match d.target {
            Target::Object(o) => look.protected(o, d.source),
            Target::Player(p) => look.player_protected(p, d.source),
        };
        if stoppable && (d.combat && self.prevent_combat_damage || protected()) {
            out.push(Changer::Barrier);
        }
        out.retain(|c| !e.used.contains(c));
        out
    }

    /// What this one of the effects that change the damage does, in words.
    pub(crate) fn said_of_damage(&self, e: &DamageEvent, index: usize) -> String {
        let Some(d) = e.specs.get(e.at) else {
            return String::new();
        };
        let all = self.changers(d, e, self.is_stoppable(d));
        let (how, ctx, left) = match all.get(index) {
            Some(Changer::Ability(id, i)) => {
                let Some(a) = self.cache.get(id).and_then(|c| c.abilities.get(*i)) else {
                    return String::new();
                };
                let text = self.own_text(*id, a);
                match &**a {
                    Ability::ChangeDamage(how) if text.is_empty() => {
                        (how, EffectCtx::new(*id, self.cache[id].controller), None)
                    }
                    _ => return text,
                }
            }
            Some(Changer::Shield(i)) => {
                let s = &self.shields[*i];
                (&s.how, s.ctx.clone(), s.left)
            }
            Some(Changer::ShieldCounter) => return "a shield counter is removed and prevents it".into(),
            Some(Changer::Barrier) if d.combat && self.prevent_combat_damage => {
                return "no combat damage is dealt this turn".into()
            }
            Some(Changer::Barrier) => return "protection prevents it".into(),
            None => return String::new(),
        };
        let mut out = vec![];
        match (&how.prevent, left) {
            (Some(_), Some(n)) => out.push(format!("prevents {n} of it")),
            (Some(Value::N(n)), _) => out.push(format!("prevents {n} of it")),
            (Some(_), _) => out.push("prevents it".into()),
            _ => {}
        }
        match how.times {
            1 => {}
            2 => out.push("twice as much".into()),
            n => out.push(format!("{n} times as much")),
        }
        match how.plus {
            Value::N(0) => {}
            Value::N(n) => out.push(format!("{n:+}")),
            _ => out.push("another amount".into()),
        }
        if how.becomes.is_some() {
            out.push("another amount".into());
        }
        if let Some(to) = &how.onto {
            let to = self.look().select(to, &self.about_source(d.source, ctx));
            let to: Vec<String> = to.into_iter().map(|t| self.target_name(t)).collect();
            out.push(format!("dealt to {} instead", to.join(", ")));
        }
        out.join(", ")
    }

    /// The game with what sources of damage look like to what it is dealt to.
    fn look_at_sources(&self) -> Look<'_> {
        Look {
            dealing: true,
            ..self.look()
        }
    }

    /// Damage to this can't be prevented or dealt to something else instead.
    fn is_hit_for_sure(&self, t: Target) -> bool {
        let c = t.object().and_then(|id| self.cache.get(&id));
        c.is_some_and(|c| c.restricted(Restriction::DamageForSure))
    }

    fn is_stoppable(&self, d: &DamageSpec) -> bool {
        !d.for_sure && !self.cannot_be_prevented(d.source, d.combat) && !self.is_hit_for_sure(d.target)
    }

    /// Whether these are one and the same change, several times.
    fn same_change(&self, open: &[Changer], amount: u32) -> bool {
        let does = |c: &Changer| {
            // Of limited shields, the chosen one is used up first.
            let limited = matches!(c, Changer::Shield(i) if self.shields[*i].left.is_some());
            let (how, ctx) = (!limited).then(|| self.changer(*c, amount))??;
            let value = |v: &Value| self.look().value(v, &ctx);
            let numbers = [&how.at_least, &how.at_most, &how.prevent, &how.becomes].map(|v| v.as_ref().map(value));
            let plus = value(&how.plus);
            (!how.may && how.onto.is_none() && how.then.is_empty()).then_some((how, numbers, plus))
        };
        let Some(first) = open.first().and_then(does) else {
            return false;
        };
        open[1..].iter().all(|c| does(c).as_ref() == Some(&first))
    }

    /// Effects of one kind give the same result in any order. So do those that
    /// add or take away a number, unless nothing is left in between.
    fn order_matters(&self, open: &[Changer], amount: u32) -> bool {
        if self.same_change(open, amount) {
            return false;
        }
        let mut less = 0u32;
        let mut kind = |c: &Changer| {
            let Some((how, ctx)) = self.changer(*c, amount) else {
                return 4;
            };
            let depends = how.at_least.is_some() || how.at_most.is_some();
            if depends || how.may || how.becomes.is_some() || how.onto.is_some() || !how.then.is_empty() {
                return 3;
            }
            let plus = self.look().value(&how.plus, &ctx);
            if let Some(prevent) = &how.prevent {
                let left = match c {
                    Changer::Shield(i) => self.shields[*i].left,
                    _ => None,
                };
                let n = self.look().value(prevent, &ctx).max(0) as u32;
                less = less.saturating_add(n.min(left.unwrap_or(n)));
                let fixed = matches!(prevent, Value::N(_) | Value::ThatMuch);
                return if how.times == 1 && plus == 0 && fixed { 0 } else { 3 };
            }
            less = less.saturating_add(plus.min(0).unsigned_abs());
            match (how.times, plus) {
                (1, 0) => 0,
                (_, 0) => 1,
                (1, 1..) => 2,
                (1, _) => 5,
                _ => 3,
            }
        };
        let kinds: Vec<u8> = open.iter().map(&mut kind).collect();
        let Some(first) = kinds.first().filter(|_| kinds.len() > 1) else {
            return false;
        };
        if kinds.iter().all(|k| matches!(k, 0 | 2 | 5)) {
            return kinds.contains(&2) && less >= amount;
        }
        *first == 3 || kinds.iter().any(|k| k != first)
    }

    /// How much more than lethal damage each permanent is dealt (rule 120.10).
    fn excess(&self, dealt: &[DamageSpec]) -> Vec<(Target, u32)> {
        let mut out = vec![];
        for (id, c) in self.cache.iter() {
            let to: Vec<_> = dealt.iter().filter(|d| d.target == Target::Object(*id)).collect();
            if to.is_empty() {
                continue;
            }
            let total: u32 = to.iter().map(|d| d.amount).fold(0, u32::saturating_add);
            let deadly = |d: &DamageSpec| self.look().chars(d.source).is_some_and(|c| c.has(&Keyword::Deathtouch));
            let mut over = vec![];
            if c.is_creature() {
                let left = (c.takes_to_die() - self.objects[id].damage as i32).max(0) as u32;
                let lethal = if to.iter().any(|d| deadly(d)) {
                    left.min(1)
                } else {
                    left
                };
                over.push(total.saturating_sub(lethal));
            }
            for (kind, counter) in LOSES_COUNTERS {
                if c.is(kind) {
                    let left = self.objects[id].counters.get(counter).copied();
                    over.push(total.saturating_sub(left.unwrap_or(0)));
                }
            }
            if let Some(n) = over.into_iter().max().filter(|n| *n > 0) {
                out.push((Target::Object(*id), n));
            }
        }
        out
    }

    /// How much of this would be excess damage, if it was all.
    pub(crate) fn over_the_top(&self, d: &DamageSpec) -> u32 {
        let all = self.excess(std::slice::from_ref(d));
        all.first().map_or(0, |(_, n)| *n)
    }

    fn finish_damage(&mut self, mut dealt: Vec<DamageSpec>, aimed_at: Vec<Target>) {
        for d in &mut dealt {
            d.amount = d.amount.min(MOST as u32);
        }
        let amounts: Vec<_> = dealt.iter().map(|d| (d.target, d.amount)).collect();
        let excess = self.excess(&dealt);
        self.set_damaged(&amounts, excess.clone());
        // Results first, for everything, then what they trigger.
        let mut lost = vec![0; dealt.len()];
        let mut saved = vec![];
        for (at, d) in dealt.iter().enumerate() {
            let source = self.look().chars(d.source).cloned();
            let has = |k: Keyword| source.as_ref().is_some_and(|c| c.has(&k));
            let by = self.look().controller(d.source).unwrap_or(PlayerId(0));
            match d.target {
                Target::Player(p) => {
                    if has(Keyword::Infect) || self.has_rule(p, &PlayerRule::DamageAsInfect) {
                        self.give_counters(p, counters::POISON, d.amount, by);
                    } else if !self.has_rule(p, &PlayerRule::CantLoseLife)
                        && !self.has_rule(p, &PlayerRule::DamageCostsNoLife)
                    {
                        let life = self.player(p).life;
                        let mut left = life - self.life_to_lose(p, d.amount) as i32;
                        if life > 0 && self.has_rule(p, &PlayerRule::SurviveDamage) {
                            left = left.max(1);
                        }
                        for r in self.look().rules_of(p) {
                            if let PlayerRule::DamageLeaves(n) = r.rule {
                                left = if life >= n { left.max(n) } else { left };
                            }
                        }
                        lost[at] = (life - left) as u32;
                        if saved.contains(&p) || self.something_instead_of_no_life(p, lost[at]) {
                            saved.push(p);
                            lost[at] = 0;
                            continue;
                        }
                        self.players[p.0 as usize].life = left.max(-MOST);
                    }
                    if d.combat {
                        let toxic = source.as_ref().map_or(0, |c| c.toxic());
                        self.give_counters(p, counters::POISON, toxic, by);
                        let commander = self.look().object(d.source).and_then(|o| o.commander);
                        if let Some(c) = commander {
                            let all = &mut self.commanders[c as usize].damage[p.0 as usize];
                            *all = (*all + d.amount).min(MOST as u32);
                        }
                    }
                }
                Target::Object(o) => {
                    let c = self.cache[&o].clone();
                    let creature = c.is_creature();
                    for (kind, counter) in LOSES_COUNTERS.iter().filter(|(kind, _)| c.is(*kind)) {
                        let there = self.objects[&o].counters.get(*counter).copied().unwrap_or(0);
                        let keeps = *kind == CardType::Planeswalker && c.restricted(Restriction::KeepsOneLoyalty);
                        let n = if keeps {
                            d.amount.min(there.saturating_sub(1))
                        } else {
                            d.amount
                        };
                        self.remove_counters(o, counter, n);
                    }
                    let withers = self.has_rule(c.controller, &PlayerRule::DamageAsWither);
                    if creature && (withers || has(Keyword::Wither) || has(Keyword::Infect)) {
                        self.add_counters(o, counters::MINUS_ONE, d.amount, by);
                        self.objects.get_mut(&o).unwrap().deathtouched |= has(Keyword::Deathtouch);
                    } else if creature {
                        let obj = self.objects.get_mut(&o).unwrap();
                        obj.damage = (obj.damage + d.amount).min(MOST as u32);
                        obj.deathtouched |= has(Keyword::Deathtouch);
                    }
                }
            }
        }
        if self.minds_strikes {
            for d in dealt.iter().filter(|d| d.combat) {
                let c = self.look().chars(d.source).filter(|c| c.is_creature());
                if let (Some(c), Some(p)) = (c, d.target.player()) {
                    let name = c.name.to_string();
                    let known = &mut self.players[p.0 as usize].struck_by;
                    if !known.contains(&name) {
                        known.push(name);
                    }
                }
            }
        }
        for d in &dealt {
            let walker = |id| self.cache.get(&id).is_some_and(|c| c.is(CardType::Planeswalker));
            let lasting = d.target.object().is_none_or(walker);
            if let Some(o) = self.objects.get_mut(&d.source) {
                o.dealt_damage = true;
                o.dealt_combat_damage |= d.combat;
                if lasting && !o.hurt.contains(&d.target) {
                    o.hurt.push(d.target);
                }
            }
        }
        self.dirty = true;
        self.begin_batch();
        self.batch.damage = dealt.clone();
        self.batch.aimed_at = aimed_at;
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
            // Lifelink is part of the damage event (rule 702.15e), and one source
            // is one gain of life, whatever it hits (rule 119.9).
            let look = self.look();
            let link = look.chars(d.source).is_some_and(|c| c.has(&Keyword::Lifelink));
            if dealt[at + 1..].iter().any(|x| x.source == d.source) {
                continue;
            }
            if let (true, Some(p)) = (link, look.controller(d.source)) {
                let all = dealt.iter().filter(|x| x.source == d.source);
                self.gain_life(p, all.map(|x| x.amount).fold(0, u32::saturating_add));
            }
        }
    }
}
