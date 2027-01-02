//! What has happened this turn. Conditions, values and filters ask about it
//! with the same patterns that triggered abilities use.

use crate::card::*;
use crate::chars::*;
use crate::damage::DamageSpec;
use crate::event::Event;
use crate::game::*;
use crate::triggers::{About, Waiting};
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// An event of this turn, with the objects in it as they were at that moment.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Past {
    pub(crate) event: Event,
    pub(crate) chars: CharMap,
    looking_back: bool,
    /// The source and the controller of the spell or ability that did it, if it
    /// was neither a cost nor a rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) cause: Option<(ObjectId, PlayerId)>,
}

impl Event {
    /// The objects that a pattern may ask about. Nothing for events that no
    /// card looks back at.
    fn worth_remembering(&self) -> Option<Vec<ObjectId>> {
        Some(match self {
            Event::Moved { old, new, .. } => [Some(*old), *new].into_iter().flatten().collect(),
            Event::Attacked { attacker, defender } => {
                [Some(*attacker), defender.object()].into_iter().flatten().collect()
            }
            Event::AttackersDeclared { attackers, .. } => attackers.clone(),
            Event::Damage { source, to, .. } => [Some(*source), to.object()].into_iter().flatten().collect(),
            Event::Drew { card, .. }
            | Event::Discarded { card, .. }
            | Event::Cycled { card, .. }
            | Event::Milled { card, .. } => vec![*card],
            Event::LandPlayed { land, .. } => vec![*land],
            Event::Regenerated { object, .. } | Event::Tapped { object, .. } => vec![*object],
            Event::RingTempted { bearer, .. } => bearer.iter().copied().collect(),
            Event::SpellCast { spell, targets, .. } => {
                let objects = targets.iter().filter_map(|t| t.object());
                objects.chain([*spell]).collect()
            }
            Event::Sacrificed { object, .. }
            | Event::Destroyed { object }
            | Event::TurnedFaceUp { object, .. }
            | Event::Unlocked { object, .. } => vec![*object],
            Event::Countered { item, .. } => vec![*item],
            Event::TappedForMana { source, .. } => vec![*source],
            Event::TokenCreated { token, .. } => vec![*token],
            Event::Blocked { blocker, attacker, .. } => vec![*blocker, *attacker],
            Event::BecameBlocked { attacker }
            | Event::BlockerAdded { attacker }
            | Event::NotBlocked { attacker, .. } => vec![*attacker],
            Event::Attached { object, to } => vec![*object, *to],
            Event::CountersAdded { object, .. }
            | Event::CountersRemoved { object, .. }
            | Event::ControlChanged { object, .. }
            | Event::OwnerChanged { object, .. }
            | Event::Marked { object, .. } => vec![*object],
            Event::Did { object, to, .. } => [Some(*object), *to].into_iter().flatten().collect(),
            Event::PlayerDid { object, .. } => object.iter().copied().collect(),
            Event::BecameTarget { target, item, .. } => target.object().into_iter().chain([*item]).collect(),
            Event::AbilityTriggered { targets, .. } if targets.is_empty() => return None,
            Event::AbilityTriggered { targets, .. } => targets.iter().filter_map(|t| t.object()).collect(),
            Event::AbilityActivated { source, targets, .. } => {
                let objects = targets.iter().filter_map(|t| t.object());
                objects.chain([*source]).collect()
            }
            Event::ManaAbilityUsed { source, .. } => vec![*source],
            Event::LifeGained { .. }
            | Event::LifeLost { .. }
            | Event::Scried { .. }
            | Event::VotingFinished { .. }
            | Event::Searched { .. }
            | Event::PlayerGotCounters { .. }
            | Event::PlayerLostCounters { .. }
            | Event::Proliferated { .. }
            | Event::TitleGained { .. }
            | Event::Ventured { .. }
            | Event::DungeonCompleted { .. }
            | Event::TimeChanged { .. }
            | Event::CoinFlipped { .. }
            | Event::CardFlipped { .. }
            | Event::StepBegan { .. }
            | Event::DiceRolled { .. } => vec![],
            _ => return None,
        })
    }
}

impl Game {
    /// `map` holds the characteristics that count for this event.
    pub(crate) fn remember(&mut self, event: &Event, map: &CharMap, looking_back: bool) {
        let Some(ids) = event.worth_remembering() else { return };
        let look = Look::new(self, map);
        let cause = self.cause().map(|c| (c.source, c.controller));
        let as_it_is = |id: ObjectId| {
            let (mut chars, who) = (look.shared_chars(id)?, look.controller(id)?);
            if chars.controller != who {
                Arc::make_mut(&mut chars).controller = who;
            }
            Some((id, chars))
        };
        let chars = { ids.into_iter() }
            .chain(cause.map(|(source, _)| source))
            .filter_map(as_it_is)
            .collect();
        self.this_turn.push(Arc::new(Past {
            event: event.clone(),
            chars,
            looking_back,
            cause,
        }));
        // Static abilities can depend on it.
        self.dirty |= self.looks_back;
    }
}

/// An ability with the player or permanent it triggers for, if each of them counts.
type Key = (ObjectId, usize, Option<Target>);

/// Things that happen at the same time, for "whenever one or more".
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Batch {
    /// The clock when it began.
    pub start: u64,
    /// Abilities that triggered already, where they are in `waiting`, and how
    /// often they triggered.
    pub seen: Vec<(Key, usize, usize)>,
    /// Abilities whose "if" about this turn was not true yet when they would have triggered.
    pub unsure: Vec<Waiting>,
    /// All the damage that is dealt now.
    pub damage: Vec<DamageSpec>,
    /// The targets of the spell or ability that deals it.
    pub aimed_at: Vec<Target>,
}

impl Batch {
    pub fn waiting(&self, key: Key) -> Option<std::ops::Range<usize>> {
        let seen = self.seen.iter().find(|(k, ..)| *k == key);
        seen.map(|(_, at, n)| *at..*at + *n)
    }
}

impl Game {
    /// What is emitted from now on happens at the same time.
    pub(crate) fn begin_batch(&mut self) {
        self.batch = Batch {
            start: self.tick(),
            ..Batch::default()
        };
    }

    /// Whether an object has only existed since the last event.
    pub(crate) fn arrived(&self, id: ObjectId) -> bool {
        self.objects.get(&id).is_some_and(|o| o.timestamp > self.batch.start)
    }

    /// Counters that a permanent entered with count as put on it (rule 122.6).
    pub(crate) fn collect_entered_counters(&mut self, id: ObjectId, now: &CharMap) {
        let counters = self.objects[&id].counters.clone();
        for (kind, count) in counters {
            let object = id;
            let by = self.objects[&id].controller;
            self.collect_triggers(
                &Event::CountersAdded {
                    object,
                    kind,
                    count,
                    by,
                },
                now,
                false,
            );
        }
    }

    /// What entered attached to something has become attached to it.
    pub(crate) fn collect_entered_attached(&mut self, object: ObjectId, now: &CharMap) {
        if let Some(to) = self.objects.get(&object).and_then(|o| o.attached_to) {
            self.collect_triggers(&Event::Attached { object, to }, now, false);
            self.as_attached(object);
        }
    }

    pub(crate) fn entered_this_turn(&self, id: ObjectId) -> bool {
        let entered = |e: &Event| matches!(e, Event::Moved { new, to: Zone::Battlefield, .. } if *new == Some(id));
        self.this_turn.iter().any(|past| entered(&past.event))
    }

    /// How many cards the player has drawn this turn.
    pub(crate) fn cards_drawn(&self, p: PlayerId) -> usize {
        let drew = |e: &&Arc<Past>| matches!(e.event, Event::Drew { player, .. } if player == p);
        self.this_turn.iter().filter(drew).count()
    }

    /// Spells and cards elsewhere whose abilities may trigger there.
    pub(crate) fn outside_the_battlefield(&self) -> impl Iterator<Item = (ObjectId, Zone, PlayerId, &Characteristics)> {
        let cards = self
            .players
            .iter()
            .flat_map(|p| p.graveyard.iter().chain(&p.hand).chain(&p.command));
        let cards = cards.chain(&self.exile).map(|id| &self.objects[id]);
        let cards = cards.filter(|o| o.face_down.is_none()).map(|o| (o.id, o.zone, o.owner));
        let cast = self.stack.iter().filter(|i| i.is_spell());
        cards
            .chain(cast.map(|i| (i.id, Zone::Stack, i.controller)))
            .map(|(id, zone, you)| (id, zone, you, self.look().chars(id).expect("it is there")))
    }
}

/// An ability that can only be used so many times, and what gave it to the
/// object that has it. The same words from something else are another ability
/// (rule 602.5c).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Limited {
    ability: Arc<Ability>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    giver: Option<Giver>,
}

impl Characteristics {
    /// The object whose static ability gives it this ability.
    pub(crate) fn giver(&self, index: usize) -> Option<ObjectId> {
        self.given.iter().find_map(|(i, giver)| match giver {
            Giver::Object(id) if *i == index => Some(*id),
            _ => None,
        })
    }
    /// The same, also for what an effect gave it.
    pub(crate) fn given_by(&self, index: usize, effects: &[FloatingEffect]) -> Option<ObjectId> {
        let (_, giver) = self.given.iter().find(|(i, _)| *i == index)?;
        match giver {
            Giver::Object(id) => Some(*id),
            Giver::Effect(at) => effects.iter().find(|f| f.timestamp == *at).map(|f| f.source),
        }
    }
    /// What to remember when this ability is used, if that matters.
    pub(crate) fn limited(&self, index: usize) -> Option<Limited> {
        let ability = self.abilities.get(index)?;
        (ability.limits() != (None, false)).then(|| Limited {
            ability: ability.clone(),
            giver: self.given.iter().find(|(i, _)| *i == index).map(|(_, giver)| *giver),
        })
    }
}

impl Object {
    /// Whether an ability was used as often as it can be (rule 602.5b). Among
    /// equal ones the first are used first.
    pub(crate) fn used_up(&self, c: &Characteristics, index: usize) -> bool {
        let Some(a) = c.limited(index) else { return false };
        let (each_turn, only_once) = a.ability.limits();
        let used = |list: &[Limited]| list.iter().filter(|b| **b == a).count() as u32;
        let earlier = (0..index).filter(|i| c.limited(*i).as_ref() == Some(&a)).count() as u32;
        let twice = a.ability.is_called("boast") && c.restricted(Restriction::BoastTwice);
        let more = c.more_uses.iter().filter(|(called, _)| a.ability.is_called(called));
        // `None` is without an end.
        let more = more.map(|(_, n)| *n).sum::<Option<u32>>().unwrap_or(1_000_000);
        let nth = |per: u32| (earlier + 1) * (per + u32::from(twice) + more);
        each_turn.is_some_and(|n| used(&self.used_this_turn) >= nth(n)) || (only_once && used(&self.used_up) >= nth(1))
    }

    /// Remembers that an ability was used.
    pub(crate) fn note_use(&mut self, used: Option<Limited>) {
        let Some(a) = used else { return };
        let (each_turn, only_once) = a.ability.limits();
        if each_turn.is_some() {
            self.used_this_turn.push(a.clone());
        }
        if only_once {
            self.used_up.push(a);
        }
    }
}

impl<'a> Look<'a> {
    /// How much of this damage is dealt at the same time as `now`, which is `n` of it.
    pub(crate) fn at_once(&self, now: &Event, n: u32, which: impl Fn(&&DamageSpec) -> bool) -> u32 {
        let Event::Damage { source, to, .. } = now else {
            return n;
        };
        let all = &self.g.batch.damage;
        match all.iter().any(|d| (d.source, d.target, d.amount) == (*source, *to, n)) {
            true => all.iter().filter(which).map(|d| d.amount).sum(),
            false => n,
        }
    }

    /// How many such events there were this turn, for the same player or about
    /// the same object. The current one is among them.
    pub(crate) fn how_many_so_far(&self, t: &Trigger, now: &About, pov: Pov) -> usize {
        let same = |a: &About| match t {
            Trigger::BecomesTarget { .. }
            | Trigger::ChoosesTargets { .. }
            | Trigger::PutOnStack(_)
            | Trigger::Moves { .. }
            | Trigger::Enters(_)
            | Trigger::Dies(_)
            | Trigger::Leaves(_) => true,
            _ if now.player.is_some() && !about_an_object(t) => a.player == now.player,
            _ => a.that == now.that,
        };
        self.happened(t, pov).filter(same).count()
    }

    /// The same game, but "this turn" is the one before it, or the last turn of
    /// one of these players.
    pub(crate) fn last_turn(&self, of: Option<Vec<PlayerId>>) -> Look<'a> {
        let turns = &self.g.last_turns;
        let turn = turns
            .iter()
            .rev()
            .find(|(p, _)| of.as_ref().is_none_or(|of| of.contains(p)));
        Look {
            past: Some(turn.map_or(&[], |(_, all)| all)),
            ..*self
        }
    }

    /// The same game for each of the turns from the last turn of one of these
    /// players on, or after it.
    pub(crate) fn turns_since(&self, of: Option<Vec<PlayerId>>, since: Since) -> impl Iterator<Item = Look<'a>> + 'a {
        let all = &self.g.last_turns;
        let one = |(p, _): &(PlayerId, _)| of.as_ref().is_none_or(|of| of.contains(p));
        let from = all.iter().rposition(one).map_or(0, |at| match since {
            Since::ItsStart => at,
            Since::ItsEnd => at + 1,
        });
        let look = *self;
        all[from..].iter().map(move |(_, turn)| Look {
            past: Some(turn),
            ..look
        })
    }

    /// The same game, but "this turn" is only what happened since the last
    /// combat began, or the last step.
    pub(crate) fn since(&self, combat: bool) -> Look<'a> {
        let all = self.past.unwrap_or(&self.g.this_turn);
        let begins = |e: &Arc<Past>| match e.event {
            Event::StepBegan { step } => !combat || step == Step::BeginCombat,
            _ => false,
        };
        Look {
            past: Some(all.iter().rposition(begins).map_or(&[], |at| &all[at..])),
            ..*self
        }
    }

    /// The same game, but "this turn" is only the combat phase before the one
    /// that goes on, in the turns of these players.
    pub(crate) fn last_combat(&self, of: Option<Vec<PlayerId>>) -> Look<'a> {
        let theirs = |p: PlayerId| of.as_ref().is_none_or(|of| of.contains(&p));
        let begins = |e: &Arc<Past>| matches!(e.event, Event::StepBegan { step } if step == Step::BeginCombat);
        let last = |all: &'a [Arc<Past>]| all.iter().rposition(begins).map(|at| (&all[..at], &all[at..]));
        let fighting = (Step::BeginCombat..=Step::EndCombat).contains(&self.g.step);
        let mut now: &[_] = if theirs(self.g.active) { &self.g.this_turn } else { &[] };
        if fighting {
            now = last(now).map_or(&[], |(before, _)| before);
        }
        let turns = self.g.last_turns.iter().rev().filter(|(p, _)| theirs(*p));
        let all = [now].into_iter().chain(turns.map(|(_, all)| &all[..]));
        Look {
            past: Some(all.filter_map(last).next().map_or(&[], |(_, combat)| combat)),
            ..*self
        }
    }

    /// Everything this turn that would have set off this trigger.
    pub(crate) fn happened<'b>(&'b self, t: &'b Trigger, pov: Pov<'b>) -> impl Iterator<Item = About> + 'b {
        let mut of = self.past.unwrap_or(&self.g.this_turn);
        let t = match t {
            Trigger::WhileHere(t) => {
                let came = |p: &Arc<Past>| match p.event {
                    Event::Moved { new, to, .. } => to == Zone::Battlefield && new.is_some() && new == pov.source,
                    _ => false,
                };
                let here = pov
                    .source
                    .and_then(|id| self.g.object(id))
                    .is_some_and(|o| o.zone == Zone::Battlefield);
                let from = of.iter().rposition(came).map_or(0, |at| at + 1);
                of = &of[if here { from } else { of.len() }..];
                t
            }
            t => t,
        };
        of.iter().filter_map(move |p| {
            let then = Look {
                past: self.past,
                then: Some(p),
                ..Look::new(self.g, &p.chars)
            };
            then.triggers(t, &p.event, pov, p.looking_back)
        })
    }
}

impl Game {
    /// The card that was discarded, if this was a cycling ability.
    pub(crate) fn cycling(&self, id: ObjectId, index: usize) -> Option<ObjectId> {
        match &**self.look().chars(id)?.abilities.get(index)? {
            Ability::Activated(a) if a.cycling => self.lki.get(&id)?.became,
            _ => None,
        }
    }

    /// "Activate only if ..." (rule 602.5b).
    /// What the mana can be spent on, if this player may tap a permanent for
    /// mana that somebody else controls.
    pub(crate) fn borrowed_for(&self, p: PlayerId, id: ObjectId) -> Option<&SpendOn> {
        if self.cache.get(&id).is_none_or(|c| c.controller == p) {
            return None;
        }
        let look = self.look();
        look.rules_of(p).find_map(|r| match &r.rule {
            PlayerRule::TapsOthers { what, only } if look.matches(id, what, r.pov()) => Some(only),
            _ => None,
        })
    }

    pub(crate) fn borrows(&self, p: PlayerId, id: ObjectId) -> bool {
        self.borrowed_for(p, id).is_some()
    }

    pub(crate) fn may_activate(&self, a: &Activated, id: ObjectId, p: PlayerId) -> bool {
        let stopped = |r| self.cache.get(&id).is_some_and(|c| c.restricted(r));
        let tap = || a.cost.iter().any(|c| matches!(c, Cost::Tap));
        if stopped(Restriction::CantActivate)
            || stopped(Restriction::CantActivateButMana) && !a.is_mana_ability()
            || stopped(Restriction::CantActivateWithTap) && tap()
        {
            return false;
        }
        let owner = self.cache.get(&id).map_or(self.objects[&id].owner, |c| c.controller);
        let by = match &a.by {
            None => owner == p || a.is_mana_ability() && tap() && self.borrows(p, id),
            Some(who) => self.look().players(who, &crate::EffectCtx::new(id, owner)).contains(&p),
        };
        if !by {
            return false;
        }
        let pov = Pov::new(p, id);
        a.condition
            .as_ref()
            .is_none_or(|c| self.look().simple_condition(c, pov))
    }
}

/// Whether any part of a card asks what happened this turn.
pub(crate) fn looks_back(card: &CardDef) -> bool {
    let text = format!("{card:?}");
    [
        "Happened(",
        "HappenedTo {",
        "TotalOf(",
        "ObjectsOf(",
        "LastOf(",
        "DamageDealt",
        "PlayersOf(",
        "ThisTurn(",
        "SpellsCast",
        "LastTurn",
        "LastCombat",
        "FirstEachTurn(",
        "CastAsNumber(",
    ]
    .iter()
    .any(|w| text.contains(w))
}

/// Whether this only asks what happened.
pub(crate) fn about_the_past(c: &Condition) -> bool {
    let happened = |v: &Value| matches!(v, Value::HappenedTo { .. });
    let number = |v: &Value| matches!(v, Value::N(_));
    match c {
        Condition::AtLeast(a, b) => happened(a) && (number(b) || happened(b)) || number(a) && happened(b),
        Condition::All(all) | Condition::AnyOf(all) => all.iter().all(about_the_past),
        Condition::LastTurn { is, .. } => about_the_past(is),
        _ => false,
    }
}

/// Whether this counts events, so that more of them at the same time can make it true.
pub(crate) fn counts_events(c: &Condition) -> bool {
    match c {
        Condition::AtLeast(a, _) => matches!(a, Value::Happened(_) | Value::HappenedTo { .. }),
        Condition::All(all) | Condition::AnyOf(all) => all.iter().any(counts_events),
        _ => false,
    }
}

/// Whether something in it triggers when mana abilities are used.
pub(crate) fn watches_mana(card: &CardDef) -> bool {
    format!("{card:?}").contains("not_mana: false")
}

/// Whether a card has triggers that work outside the battlefield.
pub(crate) fn works_outside(card: &CardDef) -> bool {
    let outside = |a: &Arc<Ability>| matches!(&**a, Ability::Triggered(t) if t.from != Zone::Battlefield);
    card.all_abilities().any(outside)
}

/// Whether a card has other abilities that do.
pub(crate) fn reaches_out(card: &CardDef) -> bool {
    card.all_abilities().any(|a| matches!(&**a, Ability::In { .. }))
}

fn about_an_object(t: &Trigger) -> bool {
    match t {
        Trigger::AnyOf(l) => return l.iter().all(about_an_object),
        Trigger::Caused { event, .. } | Trigger::WhileHere(event) => return about_an_object(event),
        _ => {}
    }
    !matches!(
        t,
        Trigger::CastsSpell { .. }
            | Trigger::CopiesSpell { .. }
            | Trigger::CommitsCrime(_)
            | Trigger::Does { who: Some(_), .. }
            | Trigger::Scries(_)
            | Trigger::Surveils(_)
            | Trigger::SearchesLibrary(_)
            | Trigger::PlayerGetsCounters { .. }
            | Trigger::PlayerLosesCounters { .. }
            | Trigger::Proliferates(_)
            | Trigger::GainsTitle { .. }
            | Trigger::Ventures(_)
            | Trigger::CompletesDungeon(_)
            | Trigger::Unlocks { .. }
            | Trigger::RingTempts(_)
            | Trigger::FlipsCoin { .. }
            | Trigger::RollsDice { .. }
            | Trigger::GainsLife(_)
            | Trigger::LosesLife(_)
            | Trigger::Draws(_)
            | Trigger::DrawsCard { .. }
            | Trigger::Shuffles(_)
            | Trigger::LosesGame(_)
            | Trigger::Regenerates { .. }
            | Trigger::LosesControl { .. }
            | Trigger::Mills { .. }
            | Trigger::Discards(_)
            | Trigger::DiscardsOne { .. }
            | Trigger::Cycles { .. }
            | Trigger::PlaysLand { .. }
            | Trigger::Activates { .. }
            | Trigger::Sacrifices { .. }
            | Trigger::Creates { .. }
            | Trigger::AttackWith { .. }
    )
}
