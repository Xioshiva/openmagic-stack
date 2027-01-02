//! Triggered abilities (rule 603).

use crate::card::*;
use crate::cast::{CastKind, Casting};
use crate::chars::*;
use crate::damage::DamageSpec;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::history::counts_events;
use crate::stickers::same_deed;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// An ability that has triggered and waits to go on the stack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Waiting {
    pub controller: PlayerId,
    pub ability: Arc<Ability>,
    pub ctx: EffectCtx,
    /// What it will be on the stack, if another ability is about that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<ObjectId>,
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
    /// Who can pay what to end it before it happens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unless: Option<(PlayerId, Costs)>,
}

impl Waiting {
    /// "When you do": an effect has set it up (rule 603.12).
    pub(crate) fn is_about_a_deed(&self) -> bool {
        matches!(&*self.ability, Ability::Triggered(t) if t.when == Trigger::WhenYouDo)
    }

    /// Whether two triggers of the same ability could do something else, as they
    /// are about other things: "whenever a creature enters, you gain 1 life"
    /// does the same for every creature.
    fn differs(&self, other: &Waiting) -> bool {
        let Ability::Triggered(t) = &*self.ability else {
            return true;
        };
        let (a, b) = (&self.ctx, &other.ctx);
        let words = serde_json::to_string(&(&t.body, &t.condition)).unwrap_or_default();
        let says = |w: &[&str]| w.iter().any(|w| words.contains(w));
        (&self.ability, self.item, &a.targets) != (&other.ability, other.item, &b.targets)
            || (a.that, a.aimed, a.amount) != (b.that, b.aimed, b.amount)
                && says(&["that", "those", "aimed", "\"roll", "_roll"])
            || a.last != b.last && says(&["last"])
            || a.picked != b.picked && says(&["picked"])
    }

    pub fn new(controller: PlayerId, ability: Arc<Ability>, ctx: EffectCtx) -> Self {
        let item = None;
        Waiting {
            controller,
            ability,
            ctx,
            item,
        }
    }
    /// It has triggered because another ability did, and is put on the stack
    /// after the others (rule 603.3b).
    fn comes_later(&self) -> bool {
        matches!(&*self.ability, Ability::Triggered(t) if matches!(t.when, Trigger::CausesTrigger { .. }))
    }
    pub fn is_chapter(&self) -> bool {
        matches!(&*self.ability, Ability::Triggered(t) if !t.when.chapters().is_empty())
    }
}

/// Each player who is attacked or dealt damage counts on their own, and so does
/// each permanent or player with new counters.
fn group_of(t: &Triggered, ev: &Event, about: &About) -> Option<Target> {
    match t.when {
        _ if t.players_too && t.one_or_more => None,
        _ if t.players_too => about.that.map(Target::Object),
        // The player and each of their planeswalkers.
        Trigger::AttacksPlayer { .. } | Trigger::AttacksA { .. } => match ev {
            Event::Attacked { defender, .. } => Some(*defender),
            _ => None,
        },
        Trigger::DealsDamage { .. }
        | Trigger::DiscardsOne { .. }
        | Trigger::Sacrifices { .. }
        | Trigger::Mills { .. }
        | Trigger::PlayerGetsCounters { .. }
        | Trigger::PlayerLosesCounters { .. } => about.player.map(Target::Player),
        Trigger::GetsCounters { .. } => about.that.map(Target::Object),
        _ => None,
    }
}

/// Damage from or to one thing at one time counts once, however many others
/// were part of it: this is that thing. "Whenever this is dealt damage" is about
/// what is dealt damage, "whenever this deals damage" about the source.
fn hit_at_once(t: &Trigger, ev: &Event) -> Option<Target> {
    let Event::Damage { source, to, .. } = ev else {
        return None;
    };
    match t {
        Trigger::AnyOf(all) => all.iter().find_map(|t| hit_at_once(t, ev)),
        Trigger::IsDealtDamage(_) | Trigger::IsDealt { source: false, .. } | Trigger::IsDealtExcess { .. } => Some(*to),
        Trigger::DealsDamage {
            to: DamageTo::Anything, ..
        } => Some(Target::Object(*source)),
        _ => None,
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
    /// What became the target of `that`.
    aimed: Option<ObjectId>,
    /// Everything that it is about, if that is not only `that`.
    those: Vec<ObjectId>,
    /// The chapters that a Saga has reached.
    chapters: Vec<u32>,
}

impl About {
    fn all(&self) -> Vec<ObjectId> {
        match self.those.is_empty() {
            true => self.that.into_iter().collect(),
            false => self.those.clone(),
        }
    }
}

/// "Put into a graveyard from anywhere" is never about leaving the
/// battlefield, whatever happens to leave it (rule 603.6c).
fn from_anywhere(t: &Trigger) -> bool {
    match t {
        Trigger::Moves { from, to, .. } => {
            from.0.is_empty() && !to.0.is_empty() && to.0.iter().all(|z| matches!(z, Zone::Graveyard | Zone::Exile))
        }
        Trigger::AnyOf(all) => all.iter().all(from_anywhere),
        _ => false,
    }
}

impl Look<'_> {
    /// The defending player for an attacking creature.
    fn attacked_by(&self, attacker: ObjectId) -> Option<PlayerId> {
        let mut attackers = self.g.combat.as_ref()?.attackers.iter();
        attackers.find(|a| a.id == attacker).map(|a| a.defending)
    }

    /// Whether the source of an ability is like this. "An ability of a creature"
    /// is about permanents, not about creature cards elsewhere (rule 109.2).
    fn has_ability_like(&self, source: ObjectId, of: &Filter, pov: Pov) -> bool {
        let there = || self.object(source).is_some_and(|o| o.zone == Zone::Battlefield);
        *of == Filter::Any || self.matches(source, of, pov) && (*of == Filter::This || there())
    }

    /// "An artifact they control" in what triggers: "they" is who does it.
    fn knowing(&self, of: &Filter, player: PlayerId, pov: Pov) -> Option<EffectCtx> {
        let asks = pov.ctx.is_none() && of.about(&|s| *s == Sel::ThatPlayer);
        asks.then(|| EffectCtx {
            that_player: Some(player),
            ..self.plain_ctx(pov)
        })
    }

    pub(crate) fn triggers(&self, t: &Trigger, ev: &Event, pov: Pov, looking_back: bool) -> Option<About> {
        let you = pov.you;
        let about = |that: Option<ObjectId>, player: Option<PlayerId>, amount: u32| {
            Some(About {
                that,
                player,
                amount,
                ..About::default()
            })
        };
        let object = |id: ObjectId, f: &Filter| {
            self.matches(id, f, pov).then(|| About {
                that: Some(id),
                player: self.controller(id),
                ..About::default()
            })
        };
        let much =
            |n: u32, least: Option<u32>, most: Option<u32>| least.is_none_or(|m| n >= m) && most.is_none_or(|m| n <= m);
        match (t, ev) {
            (Trigger::Caused { by, of, event }, _) => {
                let (source, controller) = match self.then {
                    Some(past) => past.cause?,
                    None => self.g.cause().map(|c| (c.source, c.controller))?,
                };
                let fits = by.is(controller, you) && (*of == Filter::Any || self.matches(source, of, pov));
                let about = self.triggers(event, ev, pov, looking_back).filter(|_| fits)?;
                Some(match by {
                    Who::Any => about,
                    _ => About {
                        player: Some(controller),
                        ..about
                    },
                })
            }
            (Trigger::AnyOf(l), _) => l.iter().find_map(|t| self.triggers(t, ev, pov, looking_back)),
            (Trigger::WhileHere(t), _) => self.triggers(t, ev, pov, looking_back),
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
            ) if looking_back != (*b == Zone::Battlefield) && from.allow(*a) && to.allow(*b) => {
                // One permanent leaves, but each of its cards is put there.
                if *part && (from.0 == [Zone::Battlefield] || !matches!(b, Zone::Graveyard | Zone::Exile)) {
                    return None;
                }
                // What leaves the battlefield is judged as it was there, but
                // what is put somewhere "from anywhere" as the card it is now
                // (rule 603.6c).
                let id = match b {
                    Zone::Battlefield => (*new)?, // Rule 603.6a.
                    Zone::Graveyard | Zone::Exile if from.0 != [Zone::Battlefield] => new.unwrap_or(*old),
                    Zone::Hand if to.0 == [Zone::Hand] && from.0 != [Zone::Battlefield] => new.unwrap_or(*old),
                    _ => *old,
                };
                let follow = |a| About {
                    follow: *b != Zone::Battlefield,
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
                object(*o, what).map(|a| About {
                    amount: *count,
                    player: Some(*player),
                    ..a
                })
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
                let chapters: Vec<u32> = reached.copied().collect();
                (!chapters.is_empty()).then(|| About {
                    chapters,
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
            (Trigger::PlayersFinishVoting, Event::VotingFinished { .. }) => about(None, None, 0),
            (
                Trigger::Scries(w),
                Event::Scried {
                    player,
                    surveil: false,
                    count,
                },
            )
            | (
                Trigger::Surveils(w),
                Event::Scried {
                    player,
                    surveil: true,
                    count,
                },
            ) if w.is(*player, you) => about(None, Some(*player), *count),
            (Trigger::SearchesLibrary(w), Event::Searched { player, whose })
                if player == whose && w.is(*player, you) =>
            {
                about(None, Some(*player), 0)
            }
            (
                Trigger::PlayerGetsCounters { who, kind, by },
                Event::PlayerGotCounters {
                    player,
                    kind: k,
                    count,
                    by: from,
                },
            ) if who.is(*player, you)
                && kind.as_ref().is_none_or(|kind| kind == k)
                && by.is_none_or(|w| w.is(*from, you)) =>
            {
                about(None, Some(*player), *count)
            }
            (Trigger::PlayerLosesCounters { who, kind }, Event::PlayerLostCounters { player, kind: k, count })
                if who.is(*player, you) && kind == k =>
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
            (
                Trigger::FlipsCoin { who, won },
                Event::CoinFlipped {
                    player,
                    won: w,
                    uncalled,
                },
            ) if who.is(*player, you) && won.is_none_or(|won| won == *w && !uncalled) => {
                about(None, Some(*player), *w as u32)
            }
            (
                Trigger::RollsDice {
                    who,
                    at_least,
                    at_most,
                    highest,
                    natural: shows,
                    to_visit,
                },
                Event::DiceRolled {
                    player,
                    sides,
                    natural,
                    result,
                    visit,
                    planar,
                },
            ) if who.is(*player, you)
                && at_least.is_none_or(|n| *result >= n)
                && at_most.is_none_or(|n| *result <= n)
                && (!highest || natural == sides)
                && shows.is_none_or(|n| *natural == n)
                && (!to_visit || *visit)
                && (!planar || !highest && shows.or(*at_least).or(*at_most).is_none()) =>
            {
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
            ) if defender.player().is_some() || (*planeswalkers && self.is_player_or_walker(*defender)) => {
                let player = self.defending(*defender).filter(|p| whom.is(*p, you))?;
                object(*attacker, what).map(|a| About {
                    player: Some(player),
                    ..a
                })
            }
            (Trigger::AttacksA { what, permanent }, Event::Attacked { attacker, defender }) => {
                let attacked = defender.object().filter(|o| self.matches(*o, permanent, pov))?;
                object(*attacker, what).map(|a| About {
                    player: self.defending(Target::Object(attacked)),
                    ..a
                })
            }
            (Trigger::Countered(f), Event::Countered { item, .. }) if self.is_like(self.on_stack(*item)?, f, pov) => {
                about(Some(*item), self.controller(*item), 0)
            }
            (Trigger::Destroyed(f), Event::Destroyed { object: o }) => {
                object(*o, f).map(|a| About { follow: true, ..a })
            }
            (Trigger::Regenerates { what, this_way }, Event::Regenerated { object: o, by }) => {
                let own = pov.ctx.map(|c| c.item);
                object(*o, what).filter(|_| !this_way || by.is_some() && own == *by)
            }
            (
                Trigger::LosesControl { who, what, to },
                Event::ControlChanged {
                    object: o,
                    from,
                    to: now,
                },
            ) if looking_back != (*to == Some(Who::You))
                && who.is(*from, you)
                && to.is_none_or(|w| now.is_some_and(|p| w.is(p, you))) =>
            {
                object(*o, what)
            }
            (
                Trigger::LosesControl { who, what, to: None },
                Event::Moved {
                    old,
                    from: Zone::Battlefield,
                    part: false,
                    ..
                },
            ) if looking_back && self.controller(*old).is_some_and(|p| who.is(p, you)) => {
                object(*old, what).map(|a| About { follow: true, ..a })
            }
            (Trigger::Mills { who, what }, Event::Milled { player, card })
                if who.is(*player, you) && self.matches(*card, what, pov) =>
            {
                about(Some(*card), Some(*player), 1)
            }
            (Trigger::BecomesAttached { what, to }, Event::Attached { object: o, to: host }) => {
                let about = object(*host, to).filter(|_| self.matches(*o, what, pov));
                about.map(|a| About { aimed: Some(*o), ..a })
            }
            (Trigger::BecomesUnattached { what, from }, Event::Unattached { object: o, from: host }) => {
                let fits = self.matches(*o, what, pov) && (*from == Filter::Any || self.matches(*host, from, pov));
                fits.then(|| about(Some(*host), None, 0)).flatten()
            }
            (Trigger::Shuffles(w), Event::Shuffled { player })
            | (Trigger::LosesGame(w), Event::PlayerLost { player, .. })
                if w.is(*player, you) =>
            {
                about(None, Some(*player), 0)
            }
            (
                Trigger::DrawsCard {
                    who,
                    first_of_draw_step,
                },
                Event::Drew { player, card },
            ) if self.past.is_none()
                && who.is(*player, you)
                && self.g.drew_first_of_draw_step(*player) == *first_of_draw_step =>
            {
                about(Some(*card), Some(*player), 1)
            }
            (
                Trigger::Blocks(f),
                Event::Blocked {
                    blocker, first: true, ..
                },
            ) => object(*blocker, f),
            (
                Trigger::BlocksOne { who, what },
                Event::Blocked {
                    blocker,
                    attacker,
                    entered: false,
                    ..
                },
            ) => object(*attacker, what)
                .filter(|_| self.matches(*blocker, who, pov))
                .map(|a| About {
                    aimed: Some(*blocker),
                    ..a
                }),
            (Trigger::BlockedBy { who, by }, Event::Blocked { blocker, attacker, .. }) => object(*blocker, by)
                .filter(|_| self.matches(*attacker, who, pov))
                .map(|a| About {
                    aimed: Some(*attacker),
                    ..a
                }),
            (
                Trigger::AttackWith {
                    who,
                    what,
                    at_least,
                    this,
                    exactly,
                    total_power,
                },
                Event::AttackersDeclared { player, attackers },
            ) if who.is(*player, you) && (!this || pov.source.is_some_and(|s| attackers.contains(&s))) => {
                let fits: Vec<_> = attackers.iter().filter(|a| self.matches(**a, what, pov)).collect();
                let n = fits.len() as u32;
                let power = || {
                    let each = fits.iter().filter_map(|a| self.chars(**a));
                    each.map(|c| c.pow()).sum::<i32>()
                };
                let enough = n >= *at_least && !(*exactly && n > *at_least);
                (n > 0 && enough && total_power.is_none_or(|p| power() >= p)).then(|| About {
                    player: Some(*player),
                    amount: n,
                    those: fits.into_iter().copied().collect(),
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
            (
                Trigger::BlockedByMany { who, at_least },
                Event::BecameBlocked { attacker } | Event::BlockerAdded { attacker },
            ) => {
                let attackers = &self.g.combat.as_ref()?.attackers;
                let n = attackers.iter().find(|a| a.id == *attacker)?.blockers.len() as u32;
                // One more than enough is nothing new.
                let now = if matches!(ev, Event::BlockerAdded { .. }) {
                    n == *at_least
                } else {
                    n >= *at_least
                };
                object(*attacker, who).filter(|_| now).map(|a| About {
                    player: self.attacked_by(*attacker),
                    ..a
                })
            }
            (Trigger::Unblocked(f), Event::NotBlocked { attacker, defender }) => object(*attacker, f).map(|a| About {
                player: self.defending(*defender),
                ..a
            }),
            (Trigger::Becomes { what, word }, Event::Marked { object: o, word: w }) if word == w => object(*o, what),
            (
                Trigger::Does { who, what, word, to },
                Event::Did {
                    object: o,
                    word: w,
                    to: whom,
                },
            ) if word == w && who.is_none_or(|who| self.controller(*o).is_some_and(|p| who.is(p, you))) => {
                let fits = |f| whom.is_some_and(|o| self.matches(o, f, pov));
                let about = to.as_ref().is_none_or(fits).then(|| object(*o, what)).flatten();
                about.map(|a| About { aimed: *whom, ..a })
            }
            (
                Trigger::Does {
                    who,
                    what,
                    word,
                    to: None,
                },
                Event::PlayerDid {
                    player,
                    word: w,
                    object: o,
                    amount,
                },
            ) if same_deed(word, w) && who.is_none_or(|who| who.is(*player, you)) => {
                let fits = |f: &Filter| o.is_some_and(|o| self.matches(o, f, pov));
                (*what == Filter::Any || fits(what)).then_some(About {
                    that: *o,
                    player: Some(*player),
                    amount: *amount,
                    ..About::default()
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
            (Trigger::BecomesTapped(f), Event::Tapped { object: o, .. })
            | (
                Trigger::TappedNotToAttack(f),
                Event::Tapped {
                    object: o,
                    to_attack: false,
                },
            )
            | (Trigger::BecomesUntapped(f), Event::Untapped { object: o }) => object(*o, f),
            (
                Trigger::TapsForMana {
                    who,
                    what,
                    mana,
                    in_any_way,
                },
                Event::TappedForMana {
                    player,
                    source,
                    mana: made,
                    taps,
                },
            ) if (*taps || *in_any_way) && who.is(*player, you) => {
                let some = mana.as_ref().is_none_or(|of| {
                    let new = || EffectCtx::new(pov.source.unwrap_or(*source), you);
                    let ctx = pov.ctx.cloned().unwrap_or_else(new);
                    let of = self.mana_options(&[], Some(of), &ctx);
                    of.iter().any(|m| m.kinds().any(|t| made.0[t as usize] > 0))
                });
                object(*source, what).filter(|_| some).map(|a| About {
                    player: Some(*player),
                    amount: made.total(),
                    ..a
                })
            }
            (Trigger::Sacrifices { who, what }, Event::Sacrificed { player, object: o })
                if who.is(*player, you) && self.matches(*o, what, pov) =>
            {
                Some(About {
                    that: Some(*o),
                    player: Some(*player),
                    amount: 1,
                    follow: true,
                    ..About::default()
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
                    at_least,
                    at_most,
                },
                Event::Damage {
                    source: s,
                    to: hit,
                    amount,
                    combat,
                    ..
                },
            ) => {
                let right = |combat: bool| if combat { !noncombat_only } else { !combat_only };
                let all = |d: &&DamageSpec| d.source == *s && right(d.combat) && self.hits(*to, d.target, you);
                let much = |n, least, most| match to {
                    DamageTo::Anything => much(self.at_once(ev, n, all), least, most),
                    _ => much(n, least, most),
                };
                if right(*combat)
                    && much(*amount, *at_least, *at_most)
                    && self.hits(*to, *hit, you)
                    && (Look { dealing: true, ..*self }).matches(*s, source, pov)
                {
                    // "That" is the damaged object if there is one, but the
                    // source for all damage of it together.
                    let hit_object = hit.object().filter(|_| *to != DamageTo::Anything);
                    let that = hit_object.or(Some(*s));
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
                Trigger::IsDealt {
                    what,
                    by,
                    source: about_it,
                    aimed,
                    combat_only,
                    noncombat_only,
                    at_least,
                },
                Event::Damage {
                    source,
                    to: Target::Object(o),
                    amount,
                    combat,
                    ..
                },
            ) if (if *combat { !noncombat_only } else { !combat_only })
                && (*by == Filter::Any || self.matches(*source, by, pov))
                && (!aimed || self.g.batch.aimed_at.contains(&Target::Object(*o))) =>
            {
                let a = object(*o, what)?;
                let right = |d: &&DamageSpec| if d.combat { !noncombat_only } else { !combat_only };
                let by_these = |d: &&DamageSpec| *by == Filter::Any || self.matches(d.source, by, pov);
                let all = |d: &&DamageSpec| d.target == Target::Object(*o) && right(d) && by_these(d);
                let total = if *about_it {
                    *amount
                } else {
                    self.at_once(ev, *amount, all)
                };
                if !much(total, *at_least, None) {
                    return None;
                }
                match about_it {
                    true => about(Some(*source), self.controller(*source), *amount),
                    false => Some(About { amount: *amount, ..a }),
                }
            }
            (
                Trigger::IsDealtExcess { what, noncombat_only },
                Event::Damage {
                    to: Target::Object(o),
                    excess: n @ 1..,
                    combat,
                    ..
                },
            ) if !(*combat && *noncombat_only) => object(*o, what).map(|a| About { amount: *n, ..a }),
            (Trigger::DamagePrevented { to }, Event::DamagePrevented { to: hit, amount }) => {
                self.hits(*to, *hit, you).then(|| About {
                    amount: *amount,
                    ..About::default()
                })
            }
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
                    // "The total mana value of the spells you've cast this turn."
                    return about(Some(*spell), Some(*player), self.mana_value(*spell));
                }
                None
            }
            (
                Trigger::Activates {
                    who,
                    of,
                    called: name,
                    targets,
                    x_in_cost,
                    with_tap,
                    from,
                    only_mana: false,
                    ..
                },
                Event::AbilityActivated {
                    player,
                    source,
                    item,
                    targets: chosen,
                    called,
                    taps,
                },
            ) => {
                let aimed = targets.as_ref().is_none_or(|f| {
                    let mut objects = chosen.iter().filter_map(|t| t.object());
                    objects.any(|o| self.matches(o, f, pov))
                });
                let ability = match self.on_stack(*item).and_then(|i| i.ctx.ability.as_deref()) {
                    Some(Ability::Activated(a)) => Some(a),
                    _ => None,
                };
                let with_x = || ability.is_some_and(|a| a.mana_cost().x > 0);
                let knows = self.knowing(of, *player, pov);
                let pov = Pov {
                    ctx: knows.as_ref().or(pov.ctx),
                    ..pov
                };
                // The card may have left the zone to pay for it.
                let fits_source = || match from.is_empty() {
                    true => self.has_ability_like(*source, of, pov),
                    false => ability.is_some_and(|a| from.allow(a.from)) && self.matches(*source, of, pov),
                };
                let fits = aimed
                    && who.is(*player, you)
                    && name.as_ref().is_none_or(|n| n == called)
                    && with_tap.is_none_or(|t| t == *taps);
                match fits && (!x_in_cost || with_x()) && fits_source() {
                    true => Some(About {
                        that: Some(*item),
                        player: Some(*player),
                        aimed: Some(*source),
                        ..About::default()
                    }),
                    false => None,
                }
            }
            (
                Trigger::Activates {
                    who,
                    of,
                    called: name,
                    targets: None,
                    x_in_cost: false,
                    not_mana: false,
                    with_tap,
                    from,
                    ..
                },
                Event::ManaAbilityUsed {
                    player,
                    source,
                    called,
                    taps,
                    mana,
                },
            ) if from.is_empty()
                && who.is(*player, you)
                && name.as_ref().is_none_or(|n| n == called)
                && with_tap.is_none_or(|t| t == *taps) =>
            {
                let knows = self.knowing(of, *player, pov);
                let pov = Pov {
                    ctx: knows.as_ref().or(pov.ctx),
                    ..pov
                };
                self.has_ability_like(*source, of, pov).then(|| About {
                    player: Some(*player),
                    aimed: Some(*source),
                    amount: *mana,
                    ..About::default()
                })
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
                if who.is(*player, you) && self.matches(*card, what, pov) =>
            {
                about(Some(*card), Some(*player), 1)
            }
            (
                Trigger::PlaysLand { who, what, from },
                Event::LandPlayed {
                    player,
                    land,
                    from: zone,
                },
            ) if from.allow(*zone) && who.is(*player, you) && self.matches(*land, what, pov) => {
                about(Some(*land), Some(*player), 1)
            }
            (
                Trigger::BecomesTarget {
                    what,
                    by,
                    of,
                    player,
                    spells,
                },
                Event::BecameTarget { target, item, by: p },
            ) => {
                let spell = |o| *spells && self.g.objects.get(o).is_some_and(|o| o.zone == Zone::Stack);
                let fits = match target {
                    // Only permanents: "a creature" is no spell or card elsewhere.
                    Target::Object(o) => (self.map.contains_key(o) || spell(o)) && self.matches(*o, what, pov),
                    Target::Player(t) => player.is_some_and(|w| w.is(*t, you)),
                };
                let aims = || *of == Filter::Any || self.on_stack(*item).is_some_and(|i| self.is_like(i, of, pov));
                (fits && by.is(*p, you) && aims()).then(|| About {
                    that: Some(*item),
                    player: Some(*p),
                    aimed: target.object(),
                    ..About::default()
                })
            }
            (
                Trigger::PutOnStack(f),
                Event::SpellCast {
                    player, spell: item, ..
                }
                | Event::AbilityActivated { player, item, .. }
                | Event::AbilityTriggered { player, item, .. }
                | Event::StackCopied { player, item, .. },
            ) => {
                let fits = self.on_stack(*item).is_some_and(|i| self.is_like(i, f, pov));
                fits.then(|| About {
                    that: Some(*item),
                    player: Some(*player),
                    ..About::default()
                })
            }
            (Trigger::ChoosesTargets { who, except_by }, Event::BecameTarget { item, by, .. }) => {
                let source = self.g.cause().map(|c| c.source);
                let spared = |f: &Filter| source.is_some_and(|s| self.matches(s, f, pov));
                let fits = who.is(*by, you) && !except_by.as_ref().is_some_and(spared);
                fits.then(|| About {
                    that: Some(*item),
                    player: Some(*by),
                    ..About::default()
                })
            }
            _ => None,
        }
    }
}

/// Permanents that something is about, and who says so.
type Meddler<'a> = (Pov<'a>, &'a Filter, bool);

impl<'a> Look<'a> {
    /// What makes abilities trigger once more because of this event, and what
    /// stops them.
    fn meddlers(&self, ev: &Event, looking_back: bool) -> (Vec<(Pov<'a>, &'a Ability)>, Vec<Meddler<'a>>) {
        let (mut more, mut less) = (vec![], vec![]);
        for (id, c) in self.map.iter().chain(&self.g.beyond) {
            for a in &c.abilities {
                let pov = Pov::new(c.controller, *id);
                let caused = |by: &Trigger| self.causes(by, None, ev, pov, looking_back);
                match &**a {
                    Ability::TriggersAgain { of, by, condition, .. }
                        if by.as_ref().is_none_or(caused)
                            && condition
                                .as_ref()
                                .is_none_or(|x| self.condition(x, &EffectCtx::new(*id, c.controller))) =>
                    {
                        more.push((pov, &**a));
                    }
                    Ability::StopsTriggers { by, of, ward } if caused(by) => less.push((pov, of, *ward)),
                    _ => {}
                }
            }
        }
        (more, less)
    }

    /// Whether this event is what `by` says, about `of` if there is one. "A
    /// creature attacking" also makes "whenever you attack" trigger.
    fn causes(&self, by: &Trigger, of: Option<ObjectId>, ev: &Event, pov: Pov, looking_back: bool) -> bool {
        let this = |id: Option<ObjectId>| of.is_none() || of == id;
        match (by, ev) {
            (Trigger::AnyOf(all), _) => all.iter().any(|t| self.causes(t, of, ev, pov, looking_back)),
            (Trigger::Attacks(f), Event::AttackersDeclared { attackers, .. }) => {
                attackers.iter().any(|a| this(Some(*a)) && self.matches(*a, f, pov))
            }
            _ => self.triggers(by, ev, pov, looking_back).is_some_and(|x| this(x.that)),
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
        // Those of permanents, with the group that "one or more" is about.
        let mut own: Vec<(Waiting, Zone, Option<_>)> = vec![];
        let (mut used, mut again) = (vec![], vec![]);
        // "If another land entered this turn": also if it comes at the same time.
        let mut unsure = self.batch.unsure.clone();
        let true_now = |w: &mut Waiting| {
            let Ability::Triggered(t) = &*w.ability else {
                return true;
            };
            t.condition.as_ref().is_none_or(|c| look.condition(c, &w.ctx))
        };
        own.extend(unsure.extract_if(.., true_now).map(|w| (w, Zone::Battlefield, None)));
        let (more, less) = look.meddlers(ev, looking_back);
        let outside = (self.outside || !self.defined.is_empty()).then(|| self.outside_the_battlefield());
        let everywhere = map
            .iter()
            .chain(&self.beyond)
            .map(|(id, c)| (*id, Zone::Battlefield, c.controller, &**c))
            .chain(outside.into_iter().flatten());
        for (id, zone, you, chars) in everywhere {
            for (index, a) in chars.abilities.iter().enumerate() {
                let Ability::Triggered(t) = &**a else { continue };
                // A card that is discarded into exile instead looks back just as well.
                let discarded = || {
                    t.from == Zone::Graveyard
                        && matches!(ev, Event::Discarded { card, .. } | Event::Cycled { card, .. } if *card == id)
                };
                if t.from != zone && !discarded() || t.is_mana_ability() {
                    continue;
                }
                // Cards that arrive with this very event do not see it when it
                // looks back, but they do see themselves being put there "from
                // anywhere" (rule 603.6c).
                let itself = |w: &Trigger| matches!(w, Trigger::Moves { what: Filter::This, .. });
                if looking_back
                    && !matches!(zone, Zone::Battlefield | Zone::Stack)
                    && self.arrived(id)
                    && !itself(&t.when)
                {
                    continue;
                }
                // Nor does what left the battlefield together with them see it.
                let gone = || !self.objects.contains_key(&id);
                if looking_back && zone == Zone::Battlefield && from_anywhere(&t.when) && gone() {
                    continue;
                }
                let pov = Pov::new(you, id);
                let Some(about) = look.triggers(&t.when, ev, pov, looking_back) else {
                    continue;
                };
                let once = (!t.one_or_more).then(|| hit_at_once(&t.when, ev)).flatten();
                let group = once.or_else(|| group_of(t, ev, &about));
                let stops = |(at, of, ward): &(Pov, &Filter, bool)| {
                    (!ward || t.is_ward()) && (**of == Filter::Any || look.matches(id, of, *at))
                };
                if less.iter().any(stops) {
                    continue;
                }
                // "If any of those results was 10 or higher, ..."
                let die = match ev {
                    Event::DiceRolled {
                        planar: false, result, ..
                    } => Some(*result),
                    _ => None,
                };
                let counter = match ev {
                    Event::CountersAdded { kind, .. } => Some(kind.to_string()),
                    _ => None,
                };
                let key = (id, index, group);
                let together = t.one_or_more || t.players_too || once.is_some();
                if let (true, Some(at)) = (together, self.batch.waiting(key)) {
                    again.push((at, about.amount.max(1), about, die, counter));
                    continue;
                }
                let o = look.object(id);
                let mut ctx = EffectCtx {
                    that: about.that,
                    that_player: about.player,
                    those: about.all(),
                    those_players: about.player.into_iter().collect(),
                    aimed: about.aimed,
                    kinds: counter.into_iter().map(|k| (k, about.amount)).collect(),
                    counter: match ev {
                        Event::CountersAdded { kind, .. } => kind.clone(),
                        _ => String::new(),
                    },
                    produced: match ev {
                        Event::TappedForMana { mana, .. } => mana.kinds().collect(),
                        _ => vec![],
                    },
                    damaged: match ev {
                        Event::Damage { to, .. } => vec![*to],
                        _ => vec![],
                    },
                    amount: if together { about.amount.max(1) } else { about.amount } as i32,
                    follow: about.follow,
                    rolled: die.into_iter().collect(),
                    votes: match ev {
                        Event::VotingFinished { votes } => votes.clone(),
                        _ => vec![],
                    },
                    ability: Some(a.clone()),
                    giver: chars.giver(index),
                    x: match t.when {
                        // The X of "monstrosity X" (rule 701.37c).
                        Trigger::Becomes { what: Filter::This, .. } => self.cause().map_or(0, |c| c.x),
                        _ => o.map_or(0, |o| o.cast.x),
                    },
                    cast: o.map(|o| o.cast.clone()).unwrap_or_default(),
                    paid: o.map(|o| o.cast.with.clone()).unwrap_or_default(),
                    ..EffectCtx::new(id, you)
                };
                if let Some(v) = &t.amount {
                    ctx.amount = look.value(v, &ctx);
                }
                let true_now = |c: &Option<Condition>| c.as_ref().is_none_or(|c| look.condition(c, &ctx));
                if !true_now(&t.only_while) {
                    continue;
                }
                if !true_now(&t.condition) {
                    let past = t.condition.as_ref().is_some_and(counts_events);
                    if past && !t.is_limited() && t.nth.is_none() && !together {
                        unsure.push(Waiting::new(you, a.clone(), ctx));
                    }
                    continue;
                }
                if t.nth
                    .is_some_and(|n| look.how_many_so_far(&t.when, &about, pov) != n as usize)
                {
                    continue;
                }
                if t.is_limited() {
                    if o.is_some_and(|o| o.used_up(chars, index)) {
                        continue;
                    }
                    used.push((id, chars.limited(index)));
                }
                let times = match t.each_counter && !t.is_limited() {
                    true => about.amount,
                    false => 1,
                };
                let waiting = Waiting::new(you, a.clone(), ctx);
                let all = match about.chapters.is_empty() {
                    true => vec![waiting; times as usize],
                    // Once for each chapter that was reached, which is its amount.
                    false => (about.chapters.iter())
                        .map(|n| {
                            let mut one = waiting.clone();
                            one.ctx.amount = *n as i32;
                            one
                        })
                        .collect(),
                };
                let key = (t.one_or_more || once.is_some()).then_some(key);
                own.extend(all.into_iter().map(|w| (w, zone, key)));
            }
        }
        let mut seen = vec![];
        for (w, zone, key) in own {
            let id = w.ctx.source;
            let again = |(at, a): &&(Pov, &Ability)| {
                let Ability::TriggersAgain {
                    of,
                    spells,
                    emblems,
                    rooms,
                    ..
                } = a
                else {
                    return false;
                };
                match zone {
                    Zone::Battlefield if map.contains_key(&id) => look.matches(id, of, *at),
                    Zone::Stack => spells.as_ref().is_some_and(|f| look.matches(id, f, *at)),
                    _ => look.object(id).is_some_and(|o| {
                        let room =
                            || matches!(&*w.ability, Ability::Triggered(t) if matches!(t.when, Trigger::EntersRoom(_)));
                        o.owner == at.you && (*emblems && o.is_emblem() || *rooms && room())
                    }),
                }
            };
            let times = 1 + more.iter().filter(again).count();
            if let Some(key) = key {
                seen.push((key, self.waiting.len() + found.len(), times));
            }
            found.extend(std::iter::repeat_n(w, times));
        }
        // Delayed triggers keep what they knew (rule 603.7).
        let fires = |d: &Delayed| {
            let Ability::Triggered(t) = &*d.waiting.ability else {
                return None;
            };
            // "On your next turn": not before that.
            let early = matches!(&d.until, Duration::NextTurnOf(p) if d.since >= self.turn || !self.is_about(p));
            if early || t.is_mana_ability() {
                return None;
            }
            let mut now = d.waiting.clone();
            let about = look.triggers(&t.when, ev, now.ctx.pov(), looking_back)?;
            let once = (!t.one_or_more).then(|| hit_at_once(&t.when, ev)).flatten();
            let together = t.one_or_more || once.is_some();
            let group = once.or_else(|| group_of(t, ev, &about));
            let key = together.then_some((now.ctx.source, Arc::as_ptr(&d.waiting.ability) as usize, group));
            if let Some(at) = key.and_then(|key| self.batch.waiting(key)) {
                return Some(Err((at, about.amount, about, None, None)));
            }
            if !about.those.is_empty() || about.that.is_some() {
                now.ctx.those = about.all();
            }
            if about.that.is_some() {
                now.ctx.that = about.that;
                now.ctx.that_player = about.player;
                now.ctx.amount = about.amount as i32;
                now.ctx.follow = about.follow;
                now.ctx.aimed = about.aimed;
            } else if about.amount > 0 {
                // Somebody gained life: who it was and how much is news too.
                now.ctx.that_player = about.player;
                now.ctx.amount = about.amount as i32;
            }
            let true_now = t.condition.as_ref().is_none_or(|c| look.condition(c, &now.ctx));
            true_now.then_some(Ok((now, key)))
        };
        let now: Vec<Option<Result<_, _>>> = self.delayed.iter().map(fires).collect();
        let mut all = now.iter();
        self.delayed.retain(|d| all.next().unwrap().is_none() || d.every);
        for one in now.into_iter().flatten() {
            match one {
                Ok((w, key)) => {
                    seen.extend(key.map(|key| (key, self.waiting.len() + found.len(), 1)));
                    found.push(w);
                }
                Err(more) => again.push(more),
            }
        }
        self.those_caused(&mut found, ev, map, looking_back);
        self.waiting.extend(found);
        self.batch.seen.extend(seen);
        self.batch.unsure = unsure;
        for (at, more, about, die, counter) in again {
            for w in &mut self.waiting[at] {
                if let Some(kind) = &counter {
                    match w.ctx.kinds.iter_mut().find(|(k, _)| k == kind) {
                        Some((_, n)) => *n += about.amount,
                        None => w.ctx.kinds.push((kind.clone(), about.amount)),
                    }
                }
                w.ctx.amount += more as i32;
                w.ctx.those.extend(about.all());
                w.ctx.rolled.extend(die);
                let new = about.player.filter(|p| !w.ctx.those_players.contains(p));
                w.ctx.those_players.extend(new);
            }
        }
        for (id, ability) in used {
            if let Some(o) = self.objects.get_mut(&id) {
                o.note_use(ability);
            }
        }
    }

    /// Abilities that trigger because these ones do.
    fn those_caused(&mut self, found: &mut Vec<Waiting>, ev: &Event, map: &CharMap, looking_back: bool) {
        let look = Look::new(self, map);
        let mut caused: Vec<(usize, Waiting)> = vec![];
        for (id, c) in map.iter() {
            for (index, a) in c.abilities.iter().enumerate() {
                let Ability::Triggered(t) = &**a else { continue };
                let Trigger::CausesTrigger { by, of_any } = &t.when else {
                    continue;
                };
                let pov = Pov::new(c.controller, *id);
                for (i, w) in found.iter().enumerate() {
                    let of = w.ctx.source;
                    let fits = match of_any {
                        true => look.causes(by, None, ev, pov, looking_back),
                        false => map.contains_key(&of) && look.causes(by, Some(of), ev, pov, looking_back),
                    };
                    if !fits {
                        continue;
                    }
                    let ctx = EffectCtx {
                        that_player: Some(w.controller),
                        ability: Some(a.clone()),
                        giver: c.giver(index),
                        ..EffectCtx::new(*id, c.controller)
                    };
                    if t.condition.as_ref().is_none_or(|x| look.condition(x, &ctx)) {
                        caused.push((i, Waiting::new(c.controller, a.clone(), ctx)));
                    }
                }
            }
        }
        for (i, mut w) in caused {
            let item = found[i].item.unwrap_or_else(|| self.new_id());
            found[i].item = Some(item);
            w.ctx.that = Some(item);
            w.ctx.those = vec![item];
            found.push(w);
        }
    }

    /// Puts one waiting trigger on the stack, in APNAP order (rule 603.3b).
    /// The caller has already put the task that comes next on the agenda.
    pub(crate) fn place_trigger(&mut self, chosen: Option<usize>) {
        // Somebody was asked for the order of triggers that this copy has none of.
        if self.quiet {
            return;
        }
        self.waiting.retain(|w| !self.players[w.controller.0 as usize].lost);
        let index = match chosen {
            Some(i) => i,
            None => {
                let later = self.waiting.iter().all(|w| w.comes_later());
                let ready = |w: &Waiting| later || !w.comes_later();
                let Some(player) = self
                    .apnap()
                    .into_iter()
                    .find(|p| self.waiting.iter().any(|w| ready(w) && w.controller == *p))
                else {
                    return;
                };
                let mine: Vec<usize> = (0..self.waiting.len())
                    .filter(|&i| ready(&self.waiting[i]) && self.waiting[i].controller == player)
                    .collect();
                let first = &self.waiting[mine[0]];
                // The order of identical triggers makes no difference.
                let same = mine.iter().all(|&i| !first.differs(&self.waiting[i]));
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
        let ctx = EffectCtx {
            triggered: true,
            ..w.ctx
        };
        let c = Casting::new(CastKind::Trigger, t.body.clone(), t.condition.clone(), ctx);
        self.agenda
            .push(Task::Cast(Box::new(c.chapter(chapter).called(w.item))));
    }
}
