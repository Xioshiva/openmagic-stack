//! Triggered abilities (rule 603).

use crate::card::*;
use crate::cast::{CastKind, Casting};
use crate::chars::*;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// An ability that has triggered and waits to go on the stack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Waiting {
    pub controller: PlayerId,
    pub ability: Arc<Ability>,
    pub ctx: EffectCtx,
}

/// A trigger that an effect has set up (rule 603.7).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Delayed {
    pub waiting: Waiting,
    /// How long it waits, from this turn on.
    pub until: Duration,
    pub since: u32,
    /// It can happen more than once.
    pub every: bool,
}

impl Waiting {
    pub fn is_chapter(&self) -> bool {
        matches!(&*self.ability, Ability::Triggered(t) if !t.when.chapters().is_empty())
    }
}

impl Trigger {
    /// The chapter numbers of a chapter ability.
    pub(crate) fn chapters(&self) -> &[u32] {
        match self {
            Trigger::Chapter(n) => n,
            _ => &[],
        }
    }
}

#[derive(Default)]
pub(crate) struct About {
    pub that: Option<ObjectId>,
    pub player: Option<PlayerId>,
    pub amount: u32,
    /// See [`EffectCtx::follow`].
    follow: bool,
}

impl Look<'_> {
    fn defending(&self, t: Target) -> Option<PlayerId> {
        t.player().or_else(|| self.controller(t.object()?))
    }

    /// The defending player for an attacking creature.
    fn attacked_by(&self, attacker: ObjectId) -> Option<PlayerId> {
        let mut attackers = self.g.combat.as_ref()?.attackers.iter();
        attackers.find(|a| a.id == attacker).map(|a| a.defending)
    }

    /// Whether the source of an ability is like this. "An ability of a creature"
    /// is about permanents, not about creature cards elsewhere (rule 109.2).
    fn has_ability_like(&self, source: ObjectId, of: &Filter, pov: Pov) -> bool {
        let there = || self.object(source).is_some_and(|o| o.zone == Zone::Battlefield);
        self.matches(source, of, pov) && (matches!(of, Filter::Any | Filter::This) || there())
    }

    pub(crate) fn triggers(&self, t: &Trigger, ev: &Event, pov: Pov, looking_back: bool) -> Option<About> {
        let you = pov.you;
        let about = |that: Option<ObjectId>, player: Option<PlayerId>, amount: u32| {
            Some(About {
                that,
                player,
                amount,
                follow: false,
            })
        };
        let object = |id: ObjectId, f: &Filter| {
            self.matches(id, f, pov).then(|| About {
                that: Some(id),
                player: self.controller(id),
                ..About::default()
            })
        };
        match (t, ev) {
            (Trigger::AnyOf(l), _) => l.iter().find_map(|t| self.triggers(t, ev, pov, looking_back)),
            (
                Trigger::Enters(f),
                Event::Moved {
                    new: Some(id),
                    to: Zone::Battlefield,
                    ..
                },
            ) if !looking_back => object(*id, f),
            (
                Trigger::Dies(f),
                Event::Moved {
                    old,
                    from: Zone::Battlefield,
                    to: Zone::Graveyard,
                    part: false,
                    ..
                },
            ) if looking_back => object(*old, f).map(|a| About { follow: true, ..a }),
            (
                Trigger::Moves { what, from, to },
                Event::Moved {
                    old,
                    new,
                    from: a,
                    to: b,
                    part,
                    ..
                },
            ) if looking_back && from.is_none_or(|z| z == *a) && to.allow(*b) => {
                // One permanent leaves, but each of its cards is put there.
                if *part && (*from == Some(Zone::Battlefield) || !matches!(b, Zone::Graveyard | Zone::Exile)) {
                    return None;
                }
                // What leaves the battlefield is judged as it was there, but
                // what is put somewhere "from anywhere" as the card it is now
                // (rule 603.6c).
                let id = match b {
                    Zone::Graveyard | Zone::Exile if *from != Some(Zone::Battlefield) => new.unwrap_or(*old),
                    _ => *old,
                };
                let follow = |a| About {
                    follow: true,
                    amount: 1,
                    ..a
                };
                object(id, what).map(follow)
            }
            (
                Trigger::GetsCounters {
                    what,
                    kind,
                    by,
                    reaches,
                },
                Event::CountersAdded {
                    object: o,
                    kind: k,
                    count,
                    by: player,
                },
            ) if kind.as_ref().is_none_or(|kind| kind == k) && by.is_none_or(|w| w.is(*player, you)) => {
                if let Some(n) = reaches {
                    let now = self.object(*o)?.counters.get(k).copied().unwrap_or(0);
                    if now < *n || now >= *n + *count {
                        return None;
                    }
                }
                object(*o, what).map(|a| About { amount: *count, ..a })
            }
            (
                Trigger::Chapter(numbers),
                Event::CountersAdded {
                    object: o, kind, count, ..
                },
            ) if pov.source == Some(*o) && kind == counters::LORE => {
                let now = self.object(*o)?.counters.get(kind).copied().unwrap_or(0);
                // Rule 702.155a.
                let skips = self.shared_chars(*o)?.has_named("read_ahead") && self.g.entered_this_turn(*o);
                let reached = (numbers.iter()).filter(|n| **n <= now && **n + count > now && (!skips || **n == now));
                let amount = reached.count() as u32;
                (amount > 0).then(|| About {
                    amount,
                    ..About::default()
                })
            }
            (Trigger::CommitsCrime(w), ev) => {
                let (player, targets) = match ev {
                    Event::SpellCast { player, targets, .. }
                    | Event::AbilityActivated { player, targets, .. }
                    | Event::AbilityTriggered { player, targets, .. } => (*player, targets),
                    _ => return None,
                };
                let victim = |t: &Target| match t {
                    Target::Player(p) => *p != player,
                    Target::Object(o) => {
                        self.object(*o).is_none_or(|o| o.zone != Zone::Exile) && self.controller(*o) != Some(player)
                    }
                };
                (w.is(player, you) && targets.iter().any(victim)).then(|| About {
                    player: Some(player),
                    ..About::default()
                })
            }
            (Trigger::Scries(w), Event::Scried { player, surveil: false })
            | (Trigger::Surveils(w), Event::Scried { player, surveil: true })
                if w.is(*player, you) =>
            {
                about(None, Some(*player), 0)
            }
            (Trigger::SearchesLibrary(w), Event::Searched { player, whose })
                if player == whose && w.is(*player, you) =>
            {
                about(None, Some(*player), 0)
            }
            (Trigger::PlayerGetsCounters { who, kind }, Event::PlayerGotCounters { player, kind: k, count })
                if who.is(*player, you) && kind.as_ref().is_none_or(|kind| kind == k) =>
            {
                about(None, Some(*player), *count)
            }
            (Trigger::Proliferates(w), Event::Proliferated { player }) if w.is(*player, you) => {
                about(None, Some(*player), 0)
            }
            (Trigger::GainsTitle { who, title }, Event::TitleGained { player, title: t })
                if title == t && who.is(*player, you) =>
            {
                about(None, Some(*player), 0)
            }
            (
                Trigger::Unlocks { who, what },
                Event::Unlocked {
                    player,
                    object,
                    door,
                    whole,
                },
            ) if who.is(*player, you) => {
                let this = pov.source == Some(*object);
                let is = match what {
                    Unlocked::ThisDoor => this,
                    Unlocked::Door(d) => this && d == door,
                    Unlocked::WholeRoom => *whole,
                };
                is.then(|| about(Some(*object), Some(*player), 0)).flatten()
            }
            (Trigger::Ventures(w), Event::Ventured { player, .. })
            | (Trigger::CompletesDungeon(w), Event::DungeonCompleted { player, .. })
                if w.is(*player, you) =>
            {
                about(None, Some(*player), 0)
            }
            (Trigger::RingTempts(w), Event::RingTempted { player, bearer }) if w.is(*player, you) => {
                about(*bearer, Some(*player), 0)
            }
            (Trigger::TimeChanges, Event::TimeChanged { was: Some(_), .. }) => about(None, None, 0),
            (Trigger::EntersRoom(at), Event::Ventured { dungeon, room, player })
                if room == at && pov.source == Some(*dungeon) =>
            {
                about(None, Some(*player), 0)
            }
            (Trigger::FlipsCoin { who, won }, Event::CoinFlipped { player, won: w })
                if who.is(*player, you) && won.is_none_or(|won| won == *w) =>
            {
                about(None, Some(*player), *w as u32)
            }
            (
                Trigger::RollsDice { who, at_least, highest },
                Event::DiceRolled {
                    player,
                    sides,
                    natural,
                    result,
                },
            ) if who.is(*player, you) && at_least.is_none_or(|n| *result >= n) && (!highest || natural == sides) => {
                about(None, Some(*player), *result)
            }
            (
                Trigger::Leaves(f),
                Event::Moved {
                    old,
                    from: Zone::Battlefield,
                    part: false,
                    ..
                },
            ) if looking_back => object(*old, f).map(|a| About { follow: true, ..a }),
            (Trigger::Attacks(f), Event::Attacked { attacker, defender }) => object(*attacker, f).map(|a| About {
                player: self.defending(*defender),
                ..a
            }),
            (
                Trigger::AttacksPlayer {
                    what,
                    whom,
                    planeswalkers,
                },
                Event::Attacked { attacker, defender },
            ) if *planeswalkers || defender.player().is_some() => {
                let player = self.defending(*defender).filter(|p| whom.is(*p, you))?;
                object(*attacker, what).map(|a| About {
                    player: Some(player),
                    ..a
                })
            }
            (
                Trigger::Blocks(f),
                Event::Blocked {
                    blocker, first: true, ..
                },
            ) => object(*blocker, f),
            (Trigger::BlocksOne { who, what }, Event::Blocked { blocker, attacker, .. }) => {
                object(*attacker, what).filter(|_| self.matches(*blocker, who, pov))
            }
            (Trigger::BlockedBy { who, by }, Event::Blocked { blocker, attacker, .. }) => {
                object(*blocker, by).filter(|_| self.matches(*attacker, who, pov))
            }
            (
                Trigger::AttackWith {
                    who,
                    what,
                    at_least,
                    this,
                },
                Event::AttackersDeclared { player, attackers },
            ) if who.is(*player, you) && (!this || pov.source.is_some_and(|s| attackers.contains(&s))) => {
                let n = attackers.iter().filter(|a| self.matches(**a, what, pov)).count() as u32;
                (n > 0 && n >= *at_least).then(|| About {
                    player: Some(*player),
                    amount: n,
                    ..About::default()
                })
            }
            (Trigger::AttacksAlone(f), Event::AttackersDeclared { attackers, .. }) if attackers.len() == 1 => {
                object(attackers[0], f).map(|a| About {
                    player: self.attacked_by(attackers[0]),
                    ..a
                })
            }
            (Trigger::BecomesBlocked(f), Event::BecameBlocked { attacker }) => object(*attacker, f).map(|a| About {
                player: self.attacked_by(*attacker),
                ..a
            }),
            (Trigger::Unblocked(f), Event::NotBlocked { attacker, defender }) => object(*attacker, f).map(|a| About {
                player: self.defending(*defender),
                ..a
            }),
            (Trigger::Becomes { what, word }, Event::Marked { object: o, word: w })
            | (Trigger::Does { who: None, what, word }, Event::Did { object: o, word: w })
                if word == w =>
            {
                object(*o, what)
            }
            (
                Trigger::Does {
                    who: Some(who),
                    what,
                    word,
                },
                Event::PlayerDid {
                    player,
                    word: w,
                    object: o,
                    amount,
                },
            ) if word == w && who.is(*player, you) => {
                let fits = |f: &Filter| o.is_some_and(|o| self.matches(o, f, pov));
                (*what == Filter::Any || fits(what)).then_some(About {
                    that: *o,
                    player: Some(*player),
                    amount: *amount,
                    follow: false,
                })
            }
            (
                Trigger::LosesCounters { what, kind, last },
                Event::CountersRemoved {
                    object: o,
                    kind: k,
                    count,
                },
            ) if kind.as_ref().is_none_or(|kind| kind == k) => {
                let left = self.object(*o)?.counters.get(k).copied().unwrap_or(0);
                if *last && left > 0 {
                    return None;
                }
                object(*o, what).map(|a| About { amount: *count, ..a })
            }
            (Trigger::BecomesTapped(f), Event::Tapped { object: o })
            | (Trigger::BecomesUntapped(f), Event::Untapped { object: o }) => object(*o, f),
            (Trigger::Sacrifices { who, what }, Event::Sacrificed { player, object: o })
                if who.is(*player, you) && self.matches(*o, what, pov) =>
            {
                Some(About {
                    that: Some(*o),
                    player: Some(*player),
                    amount: 1,
                    follow: true,
                })
            }
            (
                Trigger::Creates { who, what },
                Event::TokenCreated {
                    token: o,
                    controller: player,
                    ..
                },
            ) if who.is(*player, you) && self.matches(*o, what, pov) => Some(About {
                player: Some(*player),
                ..object(*o, &Filter::Any)?
            }),
            (Trigger::Transforms(f), Event::Transformed { object: o, .. })
            | (Trigger::TurnedFaceUp(f), Event::TurnedFaceUp { object: o, .. }) => object(*o, f),
            (
                Trigger::DealsDamage {
                    source,
                    to,
                    combat_only,
                    noncombat_only,
                },
                Event::Damage {
                    source: s,
                    to: hit,
                    amount,
                    combat,
                    ..
                },
            ) => {
                let right_kind = if *combat { !noncombat_only } else { !combat_only };
                if right_kind && self.hits(*to, *hit, you) && self.matches(*s, source, pov) {
                    // "That" is the damaged object if there is one.
                    let that = hit.object().or(Some(*s));
                    return about(that, hit.player(), *amount);
                }
                None
            }
            (
                Trigger::IsDealtDamage(f),
                Event::Damage {
                    to: Target::Object(o),
                    amount,
                    ..
                },
            ) => object(*o, f).map(|a| About { amount: *amount, ..a }),
            (
                Trigger::IsDealtExcess { what, noncombat_only },
                Event::Damage {
                    to: Target::Object(o),
                    excess: n @ 1..,
                    combat,
                    ..
                },
            ) if !(*combat && *noncombat_only) => object(*o, what).map(|a| About { amount: *n, ..a }),
            (Trigger::StepBegins { step, whose }, Event::StepBegan { step: s }) => {
                (step == s && whose.is(self.g.active, you)).then(|| About {
                    player: Some(self.g.active),
                    ..About::default()
                })
            }
            (
                Trigger::CastsSpell {
                    who,
                    what,
                    targets: None,
                    copies: true,
                },
                Event::StackCopied { player, item, .. },
            )
            | (Trigger::CopiesSpell { who, what }, Event::StackCopied { player, item, .. })
                if who.is(*player, you) && self.is_spell(*item) && self.matches(*item, what, pov) =>
            {
                about(Some(*item), Some(*player), 0)
            }
            (
                Trigger::CastsSpell { who, what, targets, .. },
                Event::SpellCast {
                    player,
                    spell,
                    targets: chosen,
                    ..
                },
            ) => {
                let aimed = targets.as_ref().is_none_or(|f| {
                    let mut objects = chosen.iter().filter_map(|t| t.object());
                    objects.any(|o| self.matches(o, f, pov))
                });
                if aimed && who.is(*player, you) && self.matches(*spell, what, pov) {
                    return about(Some(*spell), Some(*player), 0);
                }
                None
            }
            (
                Trigger::Activates {
                    who,
                    of,
                    called: name,
                    targets,
                    ..
                },
                Event::AbilityActivated {
                    player,
                    source,
                    item,
                    targets: chosen,
                    called,
                },
            ) => {
                let aimed = targets.as_ref().is_none_or(|f| {
                    let mut objects = chosen.iter().filter_map(|t| t.object());
                    objects.any(|o| self.matches(o, f, pov))
                });
                let fits = aimed && who.is(*player, you) && name.as_ref().is_none_or(|n| n == called);
                match fits && self.has_ability_like(*source, of, pov) {
                    true => about(Some(*item), Some(*player), 0),
                    false => None,
                }
            }
            (
                Trigger::Activates {
                    who,
                    of,
                    called: name,
                    targets: None,
                    not_mana: false,
                },
                Event::ManaAbilityUsed { player, source, called },
            ) if who.is(*player, you) && name.as_ref().is_none_or(|n| n == called) => {
                match self.has_ability_like(*source, of, pov) {
                    true => about(None, Some(*player), 0),
                    false => None,
                }
            }
            (Trigger::GainsLife(w), Event::LifeGained { player, amount })
            | (Trigger::LosesLife(w), Event::LifeLost { player, amount })
                if w.is(*player, you) =>
            {
                about(None, Some(*player), *amount)
            }
            (Trigger::Draws(w), Event::Drew { player, card })
            | (Trigger::Discards(w), Event::Discarded { player, card })
                if w.is(*player, you) =>
            {
                about(Some(*card), Some(*player), 1)
            }
            (Trigger::DiscardsOne { who, what }, Event::Discarded { player, card })
            | (Trigger::Cycles { who, what }, Event::Cycled { player, card })
            | (Trigger::PlaysLand { who, what }, Event::LandPlayed { player, land: card })
                if who.is(*player, you) && self.matches(*card, what, pov) =>
            {
                about(Some(*card), Some(*player), 1)
            }
            (
                Trigger::BecomesTarget { what, by },
                Event::BecameTarget {
                    target: Target::Object(o),
                    item,
                    by: p,
                },
            ) => {
                if by.is(*p, you) && self.matches(*o, what, pov) {
                    return about(Some(*item), Some(*p), 0);
                }
                None
            }
            _ => None,
        }
    }
}

impl Game {
    /// Finds the abilities that the event triggers. `map` holds the permanents
    /// that count for it, as they were or are.
    pub(crate) fn collect_triggers(&mut self, ev: &Event, map: &CharMap, looking_back: bool) {
        self.remember(ev, map, looking_back);
        let look = Look::new(self, map);
        let mut found: Vec<Waiting> = vec![];
        let (mut used, mut again, mut first) = (vec![], vec![], vec![]);
        let outside = (self.outside || !self.defined.is_empty()).then(|| self.outside_the_battlefield(looking_back));
        let everywhere = map
            .iter()
            .chain(&self.beyond)
            .map(|(id, c)| (*id, Zone::Battlefield, c.controller, &**c))
            .chain(outside.into_iter().flatten());
        for (id, zone, you, chars) in everywhere {
            for (index, a) in chars.abilities.iter().enumerate() {
                let Ability::Triggered(t) = &**a else { continue };
                if t.from != zone {
                    continue;
                }
                let pov = Pov::new(you, id);
                let Some(about) = look.triggers(&t.when, ev, pov, looking_back) else {
                    continue;
                };
                // Each player who is attacked or dealt damage counts on their
                // own, and so does each permanent or player with new counters.
                let group = match t.when {
                    _ if t.players_too && t.one_or_more => None,
                    _ if t.players_too => about.that.map(Target::Object),
                    Trigger::DealsDamage { .. }
                    | Trigger::AttacksPlayer { .. }
                    | Trigger::PlayerGetsCounters { .. } => about.player.map(Target::Player),
                    Trigger::GetsCounters { .. } => about.that.map(Target::Object),
                    _ => None,
                };
                let key = (id, index, group);
                let together = t.one_or_more || t.players_too;
                if let (true, Some(at)) = (together, self.batch.waiting(key)) {
                    again.push((at, about.amount.max(1)));
                    continue;
                }
                let o = look.object(id);
                let mut ctx = EffectCtx {
                    that: about.that,
                    that_player: about.player,
                    amount: if together { about.amount.max(1) } else { about.amount } as i32,
                    follow: about.follow,
                    ability: Some(a.clone()),
                    giver: chars.giver(index),
                    x: o.map_or(0, |o| o.cast.x),
                    cast: o.map(|o| o.cast.clone()).unwrap_or_default(),
                    paid: o.map(|o| o.cast.with.clone()).unwrap_or_default(),
                    ..EffectCtx::new(id, you)
                };
                if let Some(v) = &t.amount {
                    ctx.amount = look.value(v, &ctx);
                }
                let true_now = |c: &Option<Condition>| c.as_ref().is_none_or(|c| look.condition(c, &ctx));
                if !true_now(&t.condition) || !true_now(&t.only_while) {
                    continue;
                }
                if t.nth
                    .is_some_and(|n| look.how_many_so_far(&t.when, &about, pov) != n as usize)
                {
                    continue;
                }
                if t.once_per_turn {
                    if o.is_some_and(|o| o.used_up(chars, index)) {
                        continue;
                    }
                    used.push((id, chars.limited(index)));
                }
                if together {
                    first.push((key, self.waiting.len() + found.len()));
                }
                // Once for each chapter that was reached.
                let times = match t.each_counter && !t.once_per_turn || !t.when.chapters().is_empty() {
                    true => about.amount,
                    false => 1,
                };
                let waiting = Waiting {
                    controller: you,
                    ability: a.clone(),
                    ctx,
                };
                found.extend((0..times).map(|_| waiting.clone()));
            }
        }
        // Delayed triggers keep what they knew (rule 603.7).
        let fires = |d: &Delayed| {
            let Ability::Triggered(t) = &*d.waiting.ability else {
                return None;
            };
            let mut now = d.waiting.clone();
            let about = look.triggers(&t.when, ev, now.ctx.pov(), looking_back)?;
            if about.that.is_some() {
                now.ctx.that = about.that;
                now.ctx.that_player = about.player;
                now.ctx.amount = about.amount as i32;
                now.ctx.follow = about.follow;
            }
            let true_now = t.condition.as_ref().is_none_or(|c| look.condition(c, &now.ctx));
            true_now.then_some(now)
        };
        let now: Vec<Option<Waiting>> = self.delayed.iter().map(fires).collect();
        let mut all = now.iter();
        self.delayed.retain(|d| all.next().unwrap().is_none() || d.every);
        found.extend(now.into_iter().flatten());
        self.waiting.extend(found);
        self.batch.seen.extend(first);
        for (at, more) in again {
            self.waiting[at].ctx.amount += more as i32;
        }
        for (id, ability) in used {
            if let Some(o) = self.objects.get_mut(&id) {
                o.note_use(ability);
            }
        }
    }

    /// Puts one waiting trigger on the stack, in APNAP order (rule 603.3b).
    /// The caller has already put the task that comes next on the agenda.
    pub(crate) fn place_trigger(&mut self, chosen: Option<usize>) {
        self.waiting.retain(|w| !self.players[w.controller.0 as usize].lost);
        let index = match chosen {
            Some(i) => i,
            None => {
                let Some(player) = self
                    .apnap()
                    .into_iter()
                    .find(|p| self.waiting.iter().any(|w| w.controller == *p))
                else {
                    return;
                };
                let mine: Vec<usize> = (0..self.waiting.len())
                    .filter(|&i| self.waiting[i].controller == player)
                    .collect();
                let first = &self.waiting[mine[0]];
                // The order of identical triggers makes no difference.
                let same = mine.iter().all(|&i| {
                    let w = &self.waiting[i];
                    w.ability == first.ability
                        && w.ctx.that == first.ctx.that
                        && w.ctx.amount == first.ctx.amount
                        && w.ctx.targets == first.ctx.targets
                        && w.ctx.last == first.ctx.last
                        && w.ctx.picked == first.ctx.picked
                });
                if !same {
                    let options = mine
                        .iter()
                        .map(|&index| Choice::Trigger {
                            source: self.waiting[index].ctx.source,
                            index,
                        })
                        .collect();
                    let then = self.agenda.pop().expect("a task follows");
                    self.ask(player, DecisionKind::OrderTriggers, options, then);
                    return;
                }
                mine[0]
            }
        };
        let w = self.waiting.remove(index);
        let chapter = w.is_chapter();
        let Ability::Triggered(t) = &*w.ability else { return };
        let c = Casting::new(CastKind::Trigger, t.body.clone(), t.condition.clone(), w.ctx);
        self.agenda.push(Task::Cast(Box::new(c.chapter(chapter))));
    }
}
