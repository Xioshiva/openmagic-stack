//! What players choose for a card or an effect: a colour, a creature type, a
//! name, a player... (rules 607.2d, 701.5, 608.2d).

use crate::card::*;
use crate::chars::{basic_land_ability, Look, Pov};
use crate::copies::Copied;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::keywords::NamedKeyword;
use crate::subtypes::{CREATURE, LAND};
use crate::types::*;
use crate::wording::NewWord;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::Arc;

/// The latest choices of each kind.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chosen {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<Color>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub creature_types: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    /// Creature types that were chosen before these, if each has to be new.
    pub earlier: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub land_types: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub card_types: Vec<CardType>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub players: Vec<PlayerId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    /// Words that stand for something on the card.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<String>,
    /// What a copy of something was at that moment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copy: Option<Arc<Copied>>,
    /// Only this player knows what was chosen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret: Option<PlayerId>,
}

impl Chosen {
    /// The creature types that were chosen so far, if each has to be new.
    pub(crate) fn all_types(&self) -> impl Iterator<Item = &String> {
        self.earlier.iter().chain(&self.creature_types)
    }

    /// The later choices replace the earlier ones of the same kind.
    fn update(&mut self, new: &Chosen) {
        self.take_in(new, false);
    }

    /// With `adds` they join them: every player chooses a colour.
    fn take_in(&mut self, new: &Chosen, adds: bool) {
        fn list<T: Clone + PartialEq>(old: &mut Vec<T>, new: &[T], adds: bool) {
            if adds {
                new.iter().for_each(|x| {
                    if !old.contains(x) {
                        old.push(x.clone());
                    }
                });
            } else if !new.is_empty() {
                *old = new.to_vec();
            }
        }
        list(&mut self.colors, &new.colors, adds);
        list(&mut self.creature_types, &new.creature_types, adds);
        list(&mut self.earlier, &new.earlier, false);
        list(&mut self.land_types, &new.land_types, adds);
        list(&mut self.card_types, &new.card_types, adds);
        list(&mut self.names, &new.names, adds);
        list(&mut self.players, &new.players, adds);
        list(&mut self.words, &new.words, adds);
        self.number = new.number.or(self.number);
        self.secret = new.secret;
    }

    fn add(&mut self, topic: Topic, c: Choice) {
        match (topic, c) {
            (_, Choice::Color(x)) => self.colors.push(x),
            (_, Choice::Player(p)) => self.players.push(p),
            (_, Choice::Number(n)) => self.number = Some(n),
            (Topic::CreatureType, Choice::Word(w)) => self.creature_types.push(w),
            (Topic::LandType, Choice::Word(w)) => self.land_types.push(w),
            (Topic::CardType, Choice::Word(w)) => {
                self.card_types.extend(CardType::ALL.iter().find(|t| t.word() == w));
            }
            (Topic::Name, Choice::Word(w)) => self.names.push(w),
            (_, Choice::Word(w)) => self.words.push(w),
            _ => {}
        }
    }
}

/// A choice that is being made.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Choosing {
    pub player: PlayerId,
    pub source: ObjectId,
    item: ObjectId,
    topic: Topic,
    pub options: Vec<Choice>,
    count: u32,
    #[serde(default)]
    or_more: bool,
    /// Somebody chose before for the same effect.
    #[serde(default)]
    adds: bool,
    /// Several players choose, each for themselves.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub each: bool,
    chosen: Chosen,
}

impl Game {
    pub(crate) fn choose_something(
        &mut self,
        who: &Sel,
        what: ChooseWhat,
        (count, or_more): (u32, bool),
        (random, adds, secret): (bool, bool, bool),
        ctx: &EffectCtx,
    ) {
        if adds {
            // The rest of the effect knows the earlier ones as well.
            let before = self.look().choices_for(ctx.pov());
            for t in &mut self.agenda {
                match t {
                    Task::Effects { ctx: c, .. } if c.item == ctx.item => c.chosen = before.clone(),
                    _ => {}
                }
            }
        }
        let players = self.look().players(who, ctx);
        let ctx = &EffectCtx {
            each: ctx.each || players.len() > 1,
            ..ctx.clone()
        };
        for (i, p) in players.into_iter().enumerate().rev() {
            self.one_chooses(p, what.clone(), (count, or_more), (random, adds || i > 0, secret), ctx);
        }
    }

    fn one_chooses(
        &mut self,
        player: PlayerId,
        what: ChooseWhat,
        (count, or_more): (u32, bool),
        (random, adds, secret): (bool, bool, bool),
        ctx: &EffectCtx,
    ) {
        let look = self.look();
        let words = |w: &[String]| w.iter().cloned().map(Choice::Word).collect();
        let (topic, mut options): (Topic, Vec<Choice>) = match &what {
            ChooseWhat::Color => (Topic::Color, Color::ALL.map(Choice::Color).into()),
            ChooseWhat::Colors(c) => (Topic::Color, c.iter().copied().map(Choice::Color).collect()),
            ChooseWhat::CreatureType => {
                let all = CREATURE.iter().map(|w| Choice::Word(w.to_string()));
                (Topic::CreatureType, all.collect())
            }
            ChooseWhat::CreatureTypeBut(w) => {
                let all = CREATURE.iter().filter(|t| !w.iter().any(|w| w == *t));
                (Topic::CreatureType, all.map(|w| Choice::Word(w.to_string())).collect())
            }
            ChooseWhat::NewCreatureType | ChooseWhat::NewCreatureTypeOf(_) => {
                let before = look.choices_for(ctx.pov()).unwrap_or_default();
                let used = |t: &&&str| before.all_types().any(|w| w == **t);
                let of = match &what {
                    ChooseWhat::NewCreatureTypeOf(s) => Some(look.objects(s, ctx)),
                    _ => None,
                };
                let has = |t: &&&str| {
                    let mut of = of.iter().flatten().filter_map(|id| look.chars(*id));
                    what == ChooseWhat::NewCreatureType || of.any(|c| c.is_a(t))
                };
                let all = CREATURE.iter().filter(|t| has(t) && !used(t));
                (Topic::CreatureType, all.map(|w| Choice::Word(w.to_string())).collect())
            }
            ChooseWhat::LandType => {
                let all = LAND.iter().map(|w| Choice::Word(w.to_string()));
                (Topic::LandType, all.collect())
            }
            ChooseWhat::CreatureTypes(w) => (Topic::CreatureType, words(w)),
            ChooseWhat::BasicLandType => {
                let all = BASIC_LAND_TYPES.iter().map(|(w, _)| Choice::Word(w.to_string()));
                (Topic::LandType, all.collect())
            }
            ChooseWhat::NonbasicLandType => {
                let basic = |w: &&&str| BASIC_LAND_TYPES.iter().any(|(b, _)| b == *w);
                let all = LAND.iter().filter(|w| !basic(w));
                (Topic::LandType, all.map(|w| Choice::Word(w.to_string())).collect())
            }
            ChooseWhat::CardType(t) => {
                let all = t.iter().map(|t| Choice::Word(t.word()));
                (Topic::CardType, all.collect())
            }
            ChooseWhat::SharedCardType(s) => {
                let these: Vec<_> = look
                    .objects(s, ctx)
                    .into_iter()
                    .filter_map(|id| look.chars(id))
                    .collect();
                let shared = |t: &&CardType| these.iter().filter(|c| c.is(**t)).count() > 1;
                let all = CardType::ALL.iter().filter(shared).map(|t| Choice::Word(t.word()));
                (Topic::CardType, all.collect())
            }
            ChooseWhat::Name(f) => (Topic::Name, words(&self.db.names_like(f))),
            ChooseWhat::NameOf(s) => {
                let these = look.objects(s, ctx).into_iter().filter_map(|id| look.chars(id));
                // Of a split card one of its two names (rule 201.4b).
                let names: BTreeSet<&str> = these.flat_map(|c| c.name.split(" // ")).collect();
                let names = names.into_iter().filter(|n| !n.is_empty());
                (Topic::Name, names.map(|n| Choice::Word(n.into())).collect())
            }
            ChooseWhat::Player(s) => {
                let players = look.players(s, ctx).into_iter();
                (Topic::Player, players.map(Choice::Player).collect())
            }
            ChooseWhat::Number(a, b) => {
                let n = |v| look.value(v, ctx).max(0) as u32;
                (Topic::Number, (n(a)..=n(b)).map(Choice::Number).collect())
            }
            ChooseWhat::UnmarkedNumber(a, b) => {
                let n = |v| look.value(v, ctx).max(0) as u32;
                let free = |n: &u32| !look.matches(ctx.source, &Filter::Marked(n.to_string()), ctx.pov());
                (Topic::Number, (n(a)..=n(b)).filter(free).map(Choice::Number).collect())
            }
            ChooseWhat::Word(w) => (Topic::Word, words(w)),
            ChooseWhat::CounterKind(s) => (Topic::Word, words(&self.counter_kinds(s, ctx))),
            ChooseWhat::NewCounterKind { kinds, without } => {
                let there = self.counter_kinds(without, ctx);
                let new: Vec<_> = kinds.iter().filter(|k| !there.contains(k)).cloned().collect();
                (Topic::Word, words(&new))
            }
        };
        if options.is_empty() && matches!(what, ChooseWhat::CounterKind(_) | ChooseWhat::NewCounterKind { .. }) {
            // Not a kind that was chosen for something else.
            for t in &mut self.agenda {
                match t {
                    Task::Effects { ctx: c, .. } if c.item == ctx.item => {
                        c.chosen
                            .as_mut()
                            .into_iter()
                            .for_each(|c| Arc::make_mut(c).words.clear());
                    }
                    _ => {}
                }
            }
        }
        let count = count.min(options.len() as u32);
        if options.is_empty() || count == 0 && !or_more {
            return;
        }
        let mut chosen = Chosen {
            earlier: match self
                .look()
                .choices_for(ctx.pov())
                .filter(|_| matches!(what, ChooseWhat::NewCreatureType | ChooseWhat::NewCreatureTypeOf(_)))
            {
                Some(c) => c.all_types().cloned().collect(),
                None => vec![],
            },
            secret: secret.then_some(player),
            ..Chosen::default()
        };
        if random {
            self.rng.shuffle(&mut options);
            options.truncate(count as usize);
            options.drain(..).for_each(|c| chosen.add(topic, c));
        }
        let choosing = Choosing {
            player,
            source: ctx.source,
            item: ctx.item,
            topic,
            options,
            count: if random { 0 } else { count },
            or_more,
            adds,
            each: ctx.each,
            chosen,
        };
        self.agenda.push(Task::Choosing(choosing));
    }

    /// The kinds of counters on these permanents and players.
    pub(crate) fn counter_kinds(&self, on: &Sel, ctx: &EffectCtx) -> Vec<String> {
        let look = self.look();
        let counters = |t: Target| match t {
            Target::Object(id) => look.object(id).map(|o| &o.counters),
            Target::Player(p) => Some(&self.player(p).counters),
        };
        let all = look.select(on, ctx).into_iter().filter_map(counters);
        let there = all.flat_map(|c| c.iter().filter(|(_, n)| **n > 0).map(|(k, _)| k.to_string()));
        there.collect::<std::collections::BTreeSet<_>>().into_iter().collect()
    }

    pub(crate) fn go_on_choosing(&mut self, mut c: Choosing, answer: Option<Choice>) {
        if let Some(a) = answer {
            c.options.retain(|o| *o != a);
            c.or_more &= a != Choice::Done;
            c.chosen.add(c.topic, a);
            c.count = c.count.saturating_sub(1);
        }
        if c.count == 0 && !c.or_more || c.options.is_empty() {
            return self.keep_choice(&c);
        }
        if c.options.len() == 1 && c.count > 0 {
            let only = c.options[0].clone();
            return self.go_on_choosing(c, Some(only));
        }
        let kind = DecisionKind::Choose {
            source: c.source,
            topic: c.topic,
            flips: vec![],
        };
        let mut options = c.options.clone();
        options.extend((c.count == 0).then_some(Choice::Done));
        self.ask(c.player, kind, options, Task::Choosing(c));
    }

    /// The effect remembers a word, which [`Condition::Chose`] asks for.
    pub(crate) fn note(&mut self, ctx: &EffectCtx, word: String) {
        if ctx.for_cost {
            // What was done to pay for it: the spell or ability knows it later.
            let paid = self.stack.last_mut().filter(|i| i.source == ctx.source);
            paid.into_iter().for_each(|i| {
                Arc::make_mut(i.ctx.chosen.get_or_insert_default()).words = vec![word.clone()];
            });
        }
        for t in &mut self.agenda {
            match t {
                Task::Effects { ctx: other, .. } if other.item == ctx.item => {
                    Arc::make_mut(other.chosen.get_or_insert_default()).words = vec![word.clone()];
                }
                _ => {}
            }
        }
    }

    /// The effect adds this much for a player, see [`Value::AddedUp`].
    pub(crate) fn add_up(&mut self, item: ObjectId, p: PlayerId, n: u32) {
        for t in &mut self.agenda {
            match t {
                Task::Effects { ctx, .. } if ctx.item == item => ctx.sums.push((p, n)),
                Task::OneByOne(all) if all.ctx.item == item => all.ctx.sums.push((p, n)),
                Task::InYourOrder(all) if all.ctx.item == item => all.ctx.sums.push((p, n)),
                _ => {}
            }
        }
    }

    /// The target of one ability is "that player" in another one.
    pub(crate) fn choose_players(&mut self, source: ObjectId, players: Vec<PlayerId>) {
        let now = self.objects.get_mut(&source);
        let gone = self.lki.get_mut(&source).map(|l| &mut l.object);
        if let Some(o) = now.or(gone) {
            Arc::make_mut(o.chosen.get_or_insert_default()).players = players;
            self.dirty = true;
        }
    }

    /// The source remembers what a copy of this would be, see
    /// [`Modification::BecomeNoted`].
    pub(crate) fn note_copy(&mut self, ctx: &EffectCtx, copied: Arc<Copied>) {
        let note =
            |old: &mut Option<Arc<Chosen>>| Arc::make_mut(old.get_or_insert_default()).copy = Some(copied.clone());
        if let Some(a) = self.arrival(ctx.source) {
            note(&mut a.chosen);
        } else if let Some(o) = self.objects.get_mut(&ctx.source) {
            note(&mut o.chosen);
        }
        self.dirty = true;
    }

    /// The rest of the effect knows it, and so does the permanent.
    fn keep_choice(&mut self, c: &Choosing) {
        let update = |old: &mut Option<Arc<Chosen>>| {
            Arc::make_mut(old.get_or_insert_default()).take_in(&c.chosen, c.adds);
        };
        for t in &mut self.agenda {
            match t {
                Task::Effects { ctx, .. } if ctx.item == c.item => update(&mut ctx.chosen),
                _ => {}
            }
        }
        if let Some(a) = self.arrival(c.source) {
            update(&mut a.chosen);
        }
        // "As an additional cost to cast this spell, choose a number."
        for i in &mut self.stack {
            if i.id == c.item {
                update(&mut i.ctx.chosen);
            }
        }
        let keeps = |o: &Object| o.zone == Zone::Battlefield || self.is_conspiracy(o);
        let keeps = self.objects.get(&c.source).is_some_and(keeps);
        if let Some(o) = self.objects.get_mut(&c.source).filter(|_| keeps) {
            match o.becomes.clone() {
                None => update(&mut o.chosen),
                Some(copied) => {
                    let mut now = o.choices().cloned();
                    update(&mut now);
                    o.chosen_as = now.map(|c| (copied, c));
                }
            }
            self.dirty = true;
        }
    }
}

impl Object {
    /// What was chosen for the abilities it has now.
    pub(crate) fn choices(&self) -> Option<&Arc<Chosen>> {
        match (&self.becomes, &self.chosen_as) {
            (None, _) => self.chosen.as_ref(),
            (Some(now), Some((then, chosen))) if now == then => Some(chosen),
            _ => None,
        }
    }
}

impl Look<'_> {
    /// The choices that count for an effect: its own, then those of its source.
    pub(crate) fn chosen<'b>(&'b self, pov: Pov<'b>) -> impl Iterator<Item = &'b Chosen> + 'b {
        let own = pov.ctx.and_then(|c| c.chosen.as_deref());
        let source = pov
            .source
            .and_then(|s| self.object(s))
            .and_then(|o| o.choices().map(|c| &**c));
        own.into_iter().chain(source)
    }

    /// What an emblem has to know: "creatures of the chosen type".
    pub(crate) fn choices_for(&self, pov: Pov) -> Option<Arc<Chosen>> {
        let mut out = Chosen::default();
        // The later choices are the first ones here.
        let all: Vec<&Chosen> = self.chosen(pov).collect();
        all.into_iter().rev().for_each(|c| out.update(c));
        (out != Chosen::default()).then(|| Arc::new(out))
    }

    pub(crate) fn chosen_players(&self, pov: Pov) -> Vec<PlayerId> {
        let mut all = self.chosen(pov).map(|c| &c.players);
        all.find(|p| !p.is_empty()).cloned().unwrap_or_default()
    }

    pub(crate) fn chosen_number(&self, pov: Pov) -> u32 {
        self.chosen(pov).find_map(|c| c.number).unwrap_or(0)
    }

    pub(crate) fn chose_word(&self, word: &str, pov: Pov) -> bool {
        if let Some(color) = Color::from_letter(word) {
            return self.chosen_colors(pov).contains(&color);
        }
        let mut all = self.chosen(pov).map(|c| &c.words);
        all.find(|w| !w.is_empty()).is_some_and(|w| w.iter().any(|w| w == word))
    }

    /// The types of mana that this makes of others.
    pub(crate) fn mana_into(&self, m: &ManaChange, pov: Pov) -> Vec<ManaType> {
        let chosen = if m.into_chosen { self.chosen_colors(pov) } else { vec![] };
        let chosen = chosen.into_iter().map(ManaType::from);
        m.into.iter().copied().chain(chosen).collect()
    }

    pub(crate) fn chosen_colors(&self, pov: Pov) -> Vec<Color> {
        let mut all = self.chosen(pov).map(|c| &c.colors);
        all.find(|p| !p.is_empty()).cloned().unwrap_or_default()
    }

    /// What `{"chosen": ...}` stands for now.
    pub(crate) fn chosen_filter(&self, topic: Topic, pov: Pov) -> Filter {
        let any = |f: &dyn Fn(&Chosen) -> Vec<Filter>| {
            let found = self.chosen(pov).map(f).find(|v| !v.is_empty());
            Filter::AnyOf(found.unwrap_or_default())
        };
        match topic {
            Topic::Color => any(&|c| c.colors.iter().copied().map(Filter::Color).collect()),
            Topic::CreatureType => any(&|c| c.creature_types.iter().cloned().map(Filter::Subtype).collect()),
            Topic::LandType => any(&|c| c.land_types.iter().cloned().map(Filter::Subtype).collect()),
            Topic::CardType => any(&|c| c.card_types.iter().copied().map(Filter::Type).collect()),
            Topic::Name => any(&|c| c.names.iter().cloned().map(Filter::Named).collect()),
            Topic::Player => Filter::ControlledBy(Box::new(Sel::ChosenPlayer)),
            Topic::Number => Filter::All(vec![
                Filter::ManaValueAtLeast(Box::new(Value::ChosenNumber)),
                Filter::ManaValueAtMost(Box::new(Value::ChosenNumber)),
            ]),
            Topic::Word | Topic::OldWord | Topic::NewWord => Filter::AnyOf(vec![]),
        }
    }

    /// The same filter with what was chosen written into it.
    pub(crate) fn settled_filter(&self, f: &Filter, pov: Pov) -> Filter {
        let all = |v: &[Filter]| v.iter().map(|f| self.settled_filter(f, pov)).collect();
        match f {
            Filter::Chosen(Topic::Player) => {
                let players = self.chosen_players(pov);
                Filter::AnyOf(players.into_iter().map(Filter::ControlledByPlayer).collect())
            }
            Filter::Chosen(t) => self.chosen_filter(*t, pov),
            Filter::OddAsChosen(of) if self.chose_word("odd", pov) => Filter::Odd(*of),
            Filter::OddAsChosen(of) if self.chose_word("even", pov) => Filter::Not(Box::new(Filter::Odd(*of))),
            Filter::OddAsChosen(_) => Filter::AnyOf(vec![]),
            Filter::Is(s) => {
                let these = self.simple_objects(s, pov);
                Filter::Is(Box::new(Sel::These(these.into_iter().map(Target::Object).collect())))
            }
            Filter::Was(s) => {
                let these = self.simple_objects(s, pov);
                Filter::Was(Box::new(Sel::These(these.into_iter().map(Target::Object).collect())))
            }
            Filter::All(v) => Filter::All(all(v)),
            Filter::AnyOf(v) => Filter::AnyOf(all(v)),
            Filter::Not(f) => Filter::Not(Box::new(self.settled_filter(f, pov))),
            Filter::HasAttached(f) => Filter::HasAttached(Box::new(self.settled_filter(f, pov))),
            Filter::ControlledBy(s) => {
                let players = self.simple_players(s, pov);
                Filter::AnyOf(players.into_iter().map(Filter::ControlledByPlayer).collect())
            }
            Filter::OwnedBy(s) => {
                let players = self.simple_players(s, pov);
                Filter::OwnedBy(Box::new(Sel::These(players.into_iter().map(Target::Player).collect())))
            }
            // "From that spell's colors" is about the colors that it has now.
            // "From its colors" is about whatever has the protection.
            Filter::Shares {
                what: Quality::Color,
                with,
                ..
            } if **with != Sel::This => {
                let of = self.simple_objects(with, pov);
                let has = |c: &Color| {
                    of.iter()
                        .any(|id| self.chars(*id).is_some_and(|o| o.colors.contains(c)))
                };
                Filter::AnyOf(Color::ALL.into_iter().filter(has).map(Filter::Color).collect())
            }
            Filter::OutsideIdentity => {
                Filter::AnyOf(self.outside_identity(pov.you).into_iter().map(Filter::Color).collect())
            }
            Filter::Keeps(f) => Filter::Keeps(Box::new(seen_from(f, pov))),
            _ => f.clone(),
        }
    }

    /// The same for what mana can be spent on, which is asked from the point
    /// of view of the spell or ability that it is spent on.
    pub(crate) fn settled_mana(&self, rule: &Option<Arc<ManaRule>>, pov: Pov) -> Option<Arc<ManaRule>> {
        let borrowed = pov.source.and_then(|id| self.g.borrowed_for(pov.you, id));
        let own = self.settled_own_mana(rule, pov);
        let Some(on) = borrowed else { return own };
        let mut r = own.as_deref().cloned().unwrap_or_default();
        r.only = Some(match r.only.take() {
            Some(only) => SpendOn::AllOf(vec![only, on.clone()]),
            None => on.clone(),
        });
        Some(Arc::new(r))
    }

    fn settled_own_mana(&self, rule: &Option<Arc<ManaRule>>, pov: Pov) -> Option<Arc<ManaRule>> {
        let watched = pov.source.and_then(|id| self.chars(id)).and_then(|c| {
            c.abilities.iter().find_map(|a| match &**a {
                Ability::WhenManaSpent { on, body } => Some((on, body)),
                _ => None,
            })
        });
        let own = rule.as_ref().is_some_and(|r| r.when_spent.is_some());
        if let (Some((on, body)), false) = (watched, own) {
            let r = rule.as_deref().cloned().unwrap_or_default();
            // What the mana gives spells is for others than those that are watched.
            let also = r.gives.is_empty();
            return Some(Arc::new(ManaRule {
                only: r.only.as_ref().map(|on| self.settled_purpose(on, pov)),
                to: self.settled_filter(if also { on } else { &r.to }, pov),
                source: pov.source,
                when_spent: Some(body.clone()),
                watched: true,
                ..r
            }));
        }
        let r = rule.as_ref()?;
        if !r.only.as_ref().is_some_and(depends) && !chooses(&r.to) && r.when_spent.is_none() {
            return Some(r.clone());
        }
        Some(Arc::new(ManaRule {
            only: r.only.as_ref().map(|on| self.settled_purpose(on, pov)),
            to: self.settled_filter(&r.to, pov),
            source: r.when_spent.as_ref().and(pov.source),
            ..(**r).clone()
        }))
    }
    fn settled_purpose(&self, on: &SpendOn, pov: Pov) -> SpendOn {
        match on {
            SpendOn::Spell(f) => SpendOn::Spell(self.settled_filter(f, pov)),
            SpendOn::Ability(f) => SpendOn::Ability(self.settled_filter(f, pov)),
            SpendOn::AbilityCalled(_)
            | SpendOn::CostsWithX
            | SpendOn::CostsWithColorless
            | SpendOn::Foretell
            | SpendOn::AnythingElse
            | SpendOn::Unlock
            | SpendOn::TurnFaceUp => on.clone(),
            SpendOn::AnyOf(all) => SpendOn::AnyOf(all.iter().map(|on| self.settled_purpose(on, pov)).collect()),
            SpendOn::AllOf(all) => SpendOn::AllOf(all.iter().map(|on| self.settled_purpose(on, pov)).collect()),
        }
    }

    /// The same for a modification, which can become several. Others read it
    /// from their own point of view, so it has to say what was chosen.
    pub(crate) fn settled_choice<'m>(&self, m: &'m Modification, pov: Pov) -> Vec<Cow<'m, Modification>> {
        use Modification::*;
        let first = |f: &dyn Fn(&crate::Chosen) -> Vec<Modification>| {
            let found = self.chosen(pov).map(f).find(|v| !v.is_empty()).unwrap_or_default();
            found.into_iter().map(Cow::Owned).collect()
        };
        match m {
            Chosen(ChosenAs::AddColor) => first(&|c| c.colors.iter().copied().map(AddColor).collect()),
            Chosen(ChosenAs::SetColor) => first(&|c| match c.colors.is_empty() {
                true => vec![],
                false => vec![SetColors(c.colors.clone())],
            }),
            Chosen(ChosenAs::AddCreatureType) => first(&|c| c.creature_types.iter().cloned().map(AddSubtype).collect()),
            Chosen(ChosenAs::SetCreatureType) => first(&|c| match c.creature_types.is_empty() {
                true => vec![],
                false => vec![SetCreatureTypes(c.creature_types.clone())],
            }),
            Chosen(ChosenAs::SetName) => first(&|c| c.names.iter().take(1).cloned().map(SetName).collect()),
            Chosen(ChosenAs::AddLandType) => first(&|c| c.land_types.iter().cloned().map(AddSubtype).collect()),
            Chosen(ChosenAs::SetLandType) => first(&|c| match c.land_types.is_empty() {
                true => vec![],
                false => vec![SetLandTypes(c.land_types.clone())],
            }),
            Chosen(ChosenAs::ColorWords) => first(&|c| {
                let words = c.colors.iter().flat_map(|to| NewWord::all_colors(*to));
                words.map(|w| ChangeWord(Box::new(w))).collect()
            }),
            ControlledBy(who) => {
                let who = self.simple_players(who, pov);
                who.first().map(|p| Cow::Owned(Controller(*p))).into_iter().collect()
            }
            FullTextOf(of) => {
                let of = self.simple_objects(of, pov);
                let text = of.first().and_then(|id| self.object(*id));
                let text = text.map(|o| FullText(self.g.db.base_of(o).clone()));
                text.into_iter().map(Cow::Owned).collect()
            }
            AddAbilitiesOf {
                of,
                only,
                any_mana,
                mana_as,
                once_per_turn,
            } => {
                let of = self.simple_objects(of, pov);
                let changed = |x: &Activated| Activated {
                    any_mana: if is_no(any_mana) { x.any_mana } else { *any_mana },
                    mana_as: mana_as.clone().or(x.mana_as.clone()),
                    once_per_turn: x.once_per_turn || *once_per_turn,
                    ..x.clone()
                };
                let paid_with_any = |a: Arc<Ability>| match &*a {
                    Ability::Activated(x) if *once_per_turn || !is_no(any_mana) || mana_as.is_some() => {
                        Arc::new(Ability::Activated(Box::new(changed(x))))
                    }
                    _ => a,
                };
                let all = self.abilities_of(&of, *only).into_iter();
                all.map(|a| Cow::Owned(AddAbility(paid_with_any(a)))).collect()
            }
            SetCreatureTypesOf(of) => {
                let of = self.simple_objects(of, pov);
                let all = Vec::from_iter(of.into_iter().filter_map(|id| self.chars(id)));
                let types = all.iter().flat_map(|c| &c.subtypes);
                let types = types
                    .filter(|t| crate::subtypes::subtype_of(t) == CardType::Creature)
                    .cloned();
                let mut out = vec![Cow::Owned(SetCreatureTypes(types.collect()))];
                if all.iter().any(|c| c.every_creature_type) {
                    out.push(Cow::Owned(EveryCreatureType));
                }
                out
            }
            AddStickerAbilities(of) => {
                let all = self.sticker_abilities(of, pov).into_iter();
                all.map(Cow::Owned).collect()
            }
            AddKeywordsOf { of, named } => {
                let mut all: Vec<Keyword> = vec![];
                for id in self.simple_objects(of, pov) {
                    for k in self.chars(id).into_iter().flat_map(|c| &c.keywords) {
                        if k.name() == named && !all.contains(k) {
                            all.push(k.clone());
                        }
                    }
                }
                all.into_iter().map(|k| Cow::Owned(AddKeyword(k))).collect()
            }
            AddKeyword(Keyword::Protection(f)) if own_view(f) => {
                match self.settled_filter(f, pov) {
                    // Nothing was chosen.
                    Filter::AnyOf(v) if v.is_empty() => vec![],
                    f => vec![Cow::Owned(AddKeyword(Keyword::Protection(Box::new(f))))],
                }
            }
            // "Landwalk of the chosen type".
            AddKeyword(Keyword::Named(k)) if k.filter.as_ref().is_some_and(chooses) => {
                let f = k.filter.as_ref().map(|f| self.settled_filter(f, pov));
                let new = NamedKeyword::new(&k.name, k.number.clone(), k.cost.clone(), f);
                new.into_iter()
                    .map(|k| Cow::Owned(AddKeyword(Keyword::Named(Box::new(k)))))
                    .collect()
            }
            AddKeyword(Keyword::HexproofFrom(f)) if own_view(f) => match self.settled_filter(f, pov) {
                Filter::AnyOf(v) if v.is_empty() => vec![],
                f => vec![Cow::Owned(AddKeyword(Keyword::HexproofFrom(Box::new(f))))],
            },
            BlockedOnlyBy(f) if chooses(f) => vec![Cow::Owned(BlockedOnlyBy(self.settled_filter(f, pov)))],
            Combat(CombatRule::MustBeBlocked(f)) if chooses(f) => {
                vec![Cow::Owned(Combat(CombatRule::MustBeBlocked(
                    self.settled_filter(f, pov),
                )))]
            }
            Combat(CombatRule::Lures(f)) if chooses(f) => {
                vec![Cow::Owned(Combat(CombatRule::Lures(self.settled_filter(f, pov))))]
            }
            CantBeTargetOf(u) if chooses(&u.from) => {
                let from = self.settled_filter(&u.from, pov);
                vec![Cow::Owned(CantBeTargetOf(Untargetable { from, ..u.clone() }))]
            }
            CantBeAttached(f) if chooses(f) => vec![Cow::Owned(CantBeAttached(self.settled_filter(f, pov)))],
            BlocksOnly(f) if chooses(f) => vec![Cow::Owned(BlocksOnly(self.settled_filter(f, pov)))],
            AttachedOnlyTo(f) if chooses(f) => vec![Cow::Owned(AttachedOnlyTo(self.settled_filter(f, pov)))],
            _ => vec![Cow::Borrowed(m)],
        }
    }
}

impl Look<'_> {
    /// The abilities of these that would work on the battlefield. Equal ones
    /// count once, unless they can be used only so often.
    fn abilities_of(&self, of: &[ObjectId], only: AbilityKind) -> Vec<Arc<Ability>> {
        let mut all: Vec<Arc<Ability>> = vec![];
        for id in of {
            let Some(c) = self.chars(*id) else { continue };
            // Basic land types bring their ability in every zone (rule 305.6),
            // but only permanents have it in their list.
            let there = self.g.objects.get(id).is_some_and(|o| o.zone == Zone::Battlefield);
            let basic = BASIC_LAND_TYPES
                .into_iter()
                .filter(|(t, _)| !there && c.subtypes.contains(*t));
            let basic = basic.map(|(_, color)| basic_land_ability(color));
            for a in c.abilities.iter().cloned().chain(basic) {
                let limited = match &*a {
                    Ability::Activated(x) if x.from != Zone::Battlefield => continue,
                    Ability::Triggered(x) if x.from != Zone::Battlefield => continue,
                    Ability::Activated(x) => x.once_per_turn || x.only_once || x.times_per_turn.is_some(),
                    _ => true,
                };
                if only.is(&a) && (limited || !all.contains(&a)) {
                    all.push(a);
                }
            }
        }
        all
    }
}

fn depends(on: &SpendOn) -> bool {
    match on {
        SpendOn::Spell(f) | SpendOn::Ability(f) => chooses(f),
        SpendOn::AnyOf(all) | SpendOn::AllOf(all) => all.iter().any(depends),
        _ => false,
    }
}

/// Whether protection from this is about what the effect that gives it sees.
fn own_view(f: &Filter) -> bool {
    match f {
        Filter::Chosen(_)
        | Filter::OddAsChosen(_)
        | Filter::Keeps(_)
        | Filter::ControlledBy(_)
        | Filter::OutsideIdentity => true,
        Filter::Shares {
            what: Quality::Color,
            with,
            ..
        } => **with != Sel::This,
        Filter::All(v) | Filter::AnyOf(v) => v.iter().any(own_view),
        Filter::Not(f) => own_view(f),
        _ => false,
    }
}

/// The same filter for somebody else to ask.
fn seen_from(f: &Filter, pov: Pov) -> Filter {
    let all = |v: &[Filter]| v.iter().map(|f| seen_from(f, pov)).collect();
    match f {
        Filter::This => {
            let source = pov.source.map(Target::Object);
            Filter::Is(Box::new(Sel::These(source.into_iter().collect())))
        }
        Filter::Controller(Who::You) => Filter::ControlledByPlayer(pov.you),
        Filter::All(v) => Filter::All(all(v)),
        Filter::AnyOf(v) => Filter::AnyOf(all(v)),
        Filter::Not(f) => Filter::Not(Box::new(seen_from(f, pov))),
        _ => f.clone(),
    }
}

/// Whether a filter asks for something chosen.
fn chooses(f: &Filter) -> bool {
    match f {
        Filter::Chosen(_) | Filter::OddAsChosen(_) | Filter::Was(_) => true,
        Filter::All(v) | Filter::AnyOf(v) => v.iter().any(chooses),
        Filter::Not(f) => chooses(f),
        _ => false,
    }
}
