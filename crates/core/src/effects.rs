//! Reading selectors and values, and carrying out effects.

use crate::builtin;
use crate::card::*;
use crate::cast::{CastInfo, Offer};
use crate::chars::*;
use crate::chosen::Chosen;
use crate::copies::{Change, Copied, Retarget};
use crate::costs::counters_on;
use crate::counting::{Share, Sharing};
use crate::damage::DamageSpec;
use crate::decision::*;
use crate::dice::{tally_up, Rerolling};
use crate::drawing::Applied;
use crate::elsewhere::own_cost;
use crate::entering::{Arrival, Asked};
use crate::event::{Event, GameResult, LossReason};
use crate::face_down::FaceDown;
use crate::game::*;
use crate::history::about_the_past;
use crate::mana::{ManaPool, Pip};
use crate::mastery::{Mastery, Reign};
use crate::pay::Paying;
use crate::payment::{combinations, Mixing};
use crate::tapped::Yield;
use crate::titles::Venturing;
use crate::triggers::{Delayed, Waiting};
use crate::types::*;
use crate::voting::{count_votes, numbers_voted, opponents_who_voted, voted, Votes};
use crate::ways::paid_for;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Everything a resolving spell or ability knows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectCtx {
    pub source: ObjectId,
    pub controller: PlayerId,
    /// The item on the stack.
    pub item: ObjectId,
    pub targets: Vec<Vec<Target>>,
    /// Shares of a divided amount, per entry of `targets`.
    pub divided: Vec<Vec<(Target, u32)>>,
    pub x: u32,
    /// How the spell was cast, or the permanent that the ability is from.
    pub cast: CastInfo,
    /// What was sacrificed, discarded, exiled... to pay the costs.
    pub paid: Vec<ObjectId>,
    /// Object and player that the trigger is about.
    pub that: Option<ObjectId>,
    pub that_player: Option<PlayerId>,
    /// All the objects, if it is about several.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub those: Vec<ObjectId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub those_players: Vec<PlayerId>,
    /// What became the target of `that`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aimed: Option<ObjectId>,
    /// The kinds of counters that the trigger is about, and how many.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<(String, u32)>,
    /// The kind of the counters that a trigger is about.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub counter: String,
    /// `that_player` is one of several who each do it. So nobody does it in the
    /// place of one who leaves.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub each: bool,
    /// Who or what an amount or a condition is about at the moment.
    #[serde(skip)]
    pub whom: Option<Target>,
    pub amount: i32,
    /// The ability that this comes from, if it is not a spell.
    pub ability: Option<Arc<Ability>>,
    /// The permanent whose static ability gave the source this ability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub giver: Option<ObjectId>,
    /// It is a triggered ability, or one that an effect has set up.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub triggered: bool,
    /// What it is exiled with, if that is not the source: a spell that
    /// something else exiles as it resolves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exiler: Option<ObjectId>,
    /// Result of the previous effect.
    pub last: Vec<Target>,
    /// Everything that it has moved, as it was before: other parts of the effect
    /// can find it in its new zone (rule 400.7j).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub went: Vec<ObjectId>,
    /// The latest things that were moved, as they were before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moved: Vec<ObjectId>,
    /// What was chosen with the latest `pick`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picked: Vec<Target>,
    /// The other cards that were turned over, and all of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rest: Vec<Target>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dug: Vec<Target>,
    /// What the latest damage was dealt to.
    #[serde(default)]
    pub damaged: Vec<Target>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drawn: Vec<ObjectId>,
    /// How much each one was dealt, lost, gained or drew.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub done: Vec<(Target, u32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excess: Vec<(Target, u32)>,
    /// Whether the previous effect did anything, for "when you do".
    pub did: bool,
    /// The trigger is about a zone change, so it finds the card in its new
    /// zone (rule 603.6).
    pub follow: bool,
    /// Its own cost took the source away, and it is found there, too (rule
    /// 400.7j).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub left: bool,
    /// For delayed triggers: the last [`ObjectId`] when it was set up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made: Option<ObjectId>,
    /// The results of the last dice, or how many coin flips were won.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rolled: Vec<u32>,
    /// These effects are part of a cost.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub for_cost: bool,
    /// The results that were not chosen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_rolls: Vec<u32>,
    /// How many counters the cost or the latest effect took away.
    #[serde(default, skip_serializing_if = "crate::cast::is_zero")]
    pub removed: u32,
    /// Life that was paid, and how many permanents were sacrificed.
    #[serde(default, skip_serializing_if = "crate::cast::is_zero")]
    pub life_paid: u32,
    #[serde(default, skip_serializing_if = "crate::cast::is_zero")]
    pub sacrificed: u32,
    /// What was chosen while it resolves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<Arc<Chosen>>,
    /// What "repeat this process" does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub again: Option<Arc<Vec<Effect>>>,
    /// For what happens instead of a draw: what has changed that draw.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) applied: Vec<Applied>,
    /// Who would have drawn that card, until somebody draws in its place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) instead_of: Option<PlayerId>,
    /// Who searched a library so far.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub searched: Vec<PlayerId>,
    /// Who did what the latest `may` or `pay` offered.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agreed: Vec<PlayerId>,
    /// The types of mana that something was tapped for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub produced: Vec<ManaType>,
    /// The latest votes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub votes: Votes,
    /// What the effect added up for players.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sums: Vec<(PlayerId, u32)>,
}

impl EffectCtx {
    /// Whether this is what a triggered ability does.
    pub(crate) fn is_trigger(&self) -> bool {
        matches!(self.ability.as_deref(), Some(Ability::Triggered(_)))
    }
    /// "chosen" is the kind of counter that was chosen, if there is one.
    fn counter_kind(&self, kind: String) -> Option<String> {
        if kind == "that" {
            return Some(self.counter.clone()).filter(|k| !k.is_empty());
        }
        if kind != "chosen" {
            return Some(kind);
        }
        self.chosen.as_ref()?.words.first().cloned()
    }

    pub fn new(source: ObjectId, controller: PlayerId) -> Self {
        EffectCtx {
            source,
            controller,
            counter: String::new(),
            item: source,
            targets: vec![],
            divided: vec![],
            x: 0,
            cast: CastInfo::default(),
            paid: vec![],
            that: None,
            that_player: None,
            those: vec![],
            those_players: vec![],
            aimed: None,
            kinds: vec![],
            each: false,
            whom: None,
            amount: 0,
            ability: None,
            giver: None,
            triggered: false,
            exiler: None,
            last: vec![],
            went: vec![],
            moved: vec![],
            picked: vec![],
            rest: vec![],
            dug: vec![],
            damaged: vec![],
            drawn: vec![],
            done: vec![],
            excess: vec![],
            did: true,
            follow: false,
            left: false,
            made: None,
            rolled: vec![],
            for_cost: false,
            other_rolls: vec![],
            removed: 0,
            life_paid: 0,
            sacrificed: 0,
            chosen: None,
            again: None,
            applied: vec![],
            instead_of: None,
            searched: vec![],
            agreed: vec![],
            produced: vec![],
            votes: vec![],
            sums: vec![],
        }
    }
    /// For what one of the players that `who` names does. Unless that is "you",
    /// it is "that player".
    pub(crate) fn about(&self, who: &Sel, player: PlayerId) -> Self {
        let mut ctx = self.clone();
        if *who != Sel::You {
            ctx.that_player = Some(player);
        }
        ctx
    }
    /// For a number or a condition that is about this one.
    pub(crate) fn whose(&self, whom: Target) -> Self {
        let whom = Some(whom);
        EffectCtx { whom, ..self.clone() }
    }
    /// Whether an object is known to it that it may ask about later.
    pub(crate) fn knows_of(&self, id: ObjectId) -> bool {
        let is = |t: &Target| *t == Target::Object(id);
        self.source == id
            || self.that == Some(id)
            || self
                .last
                .iter()
                .chain(&self.picked)
                .chain(self.targets.iter().flatten())
                .any(is)
    }
    pub(crate) fn pov(&self) -> Pov<'_> {
        Pov {
            you: self.controller,
            source: Some(self.source),
            ctx: Some(self),
        }
    }

    /// The same with another player as "you".
    pub(crate) fn told_by(&self, p: PlayerId) -> EffectCtx {
        EffectCtx {
            controller: p,
            ..self.clone()
        }
    }
}

/// An effect that prevents or changes damage for a while.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shield {
    pub ctx: EffectCtx,
    pub how: Box<DamageChange>,
    pub until: Duration,
    /// The turn in which it began.
    pub since: u32,
    /// Only the next time.
    pub next: bool,
    /// How much it still prevents.
    pub left: Option<u32>,
}

/// What the players before have picked already, and whether another one is next.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Together {
    pub earlier: Vec<(PlayerId, Vec<ObjectId>)>,
    pub more: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum PickThen {
    Discard(Together),
    Sacrifice(Together),
    /// All that players discard, who was asked already, and the cards that go
    /// on top of a library. So do the picked ones.
    DiscardOnTop {
        each: Vec<(PlayerId, Vec<ObjectId>)>,
        asked: Vec<PlayerId>,
        on_top: Vec<ObjectId>,
    },
    HandToBottom,
    /// Scry and surveil: the cards looked at; the picked ones go away and the
    /// rest is ordered on top.
    LookedAt {
        cards: Vec<ObjectId>,
        graveyard: bool,
    },
    OrderTop,
    /// The picked cards go on top of their graveyard, the last one highest.
    OnGraveyard,
    /// The cards that are not picked are the lowest ones.
    IntoLibrary {
        bottom: bool,
    },
    Found {
        to: Zone,
        tapped: bool,
    },
    /// Legend rule: the others leave together with everything else that
    /// state-based actions take away.
    KeepLegend,
    /// It was exiled after the others.
    CameLast,
    /// Untap step: the others of these untap.
    UntapRest {
        ids: Vec<ObjectId>,
    },
    /// Untap step: all of these untap, but of the second ones only the picked.
    UntapOnly {
        ids: Vec<ObjectId>,
        among: Vec<ObjectId>,
    },
    /// Manifest dread: the cards looked at. The pick stays, the rest goes to
    /// the graveyard.
    ManifestDread {
        cards: Vec<ObjectId>,
    },
    /// This Aura enters attached to the pick.
    AttachTo {
        aura: ObjectId,
    },
    RingBearer,
    /// The pick is the next one of these.
    Next(Box<OneByOne>),
    /// This enters as a copy of the pick, if there is one.
    EnterAsCopy {
        object: ObjectId,
        except: Vec<Modification>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unless: Option<Filter>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        with: Vec<EntersWith>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        until: Option<Duration>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        if_it: Vec<(Filter, Vec<Modification>)>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        when_you_do: Option<Box<Body>>,
    },
}

/// Objects for which these effects still have to happen, one after the other.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct OneByOne {
    ids: Vec<ObjectId>,
    pub ctx: EffectCtx,
    effects: Vec<Effect>,
}

/// The same for objects and players, in the order of the one whose effect it is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct InYourOrder {
    left: Vec<Target>,
    pub ctx: EffectCtx,
    effects: Vec<Effect>,
}

/// Picking cards or permanents one at a time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Pick {
    pub player: PlayerId,
    pub kind: DecisionKind,
    pub from: Vec<ObjectId>,
    pub min: u32,
    pub max: u32,
    pub picked: Vec<ObjectId>,
    pub then: PickThen,
}

impl Pick {
    /// What goes on without the player who picks.
    pub fn rest(&self) -> Option<Task> {
        match &self.then {
            PickThen::Next(all) => Some(Task::OneByOne(all.clone())),
            _ => None,
        }
    }

    pub fn new(player: PlayerId, kind: DecisionKind, from: Vec<ObjectId>, min: u32, max: u32, then: PickThen) -> Self {
        Pick {
            player,
            kind,
            from,
            min,
            max,
            picked: vec![],
            then,
        }
    }
}

impl Look<'_> {
    /// Whether `object` has protection from `source`.
    pub fn protected(&self, object: ObjectId, source: ObjectId) -> bool {
        self.map.get(&object).is_some_and(|c| {
            c.keywords.iter().any(|k| match k {
                Keyword::Protection(f) => self.matches(source, f, Pov::new(c.controller, object)),
                _ => false,
            })
        })
    }

    /// Whether it is an ability that this keyword stands for.
    pub(crate) fn is_of_keyword(&self, ctx: &EffectCtx, name: &str) -> bool {
        let (Some(c), Some(a)) = (self.chars(ctx.source), &ctx.ability) else {
            return false;
        };
        c.keywords.iter().any(|k| match k {
            Keyword::Named(k) => k.name == name && k.abilities().iter().any(|x| x == a),
            _ => false,
        })
    }

    /// Whether protection, or "can't be enchanted", keeps this from being
    /// attached to `host`, or from staying there.
    pub(crate) fn repels(&self, host: ObjectId, what: ObjectId) -> bool {
        let there = self.object(what).is_some_and(|o| o.attached_to == Some(host));
        let kept_off = |f: &Filter, pov: Pov| self.matches(what, f, pov) && !(there && self.stays(what, f, pov));
        self.map.get(&host).is_some_and(|c| {
            let pov = Pov::new(c.controller, host);
            let protected = c.keywords.iter().any(|k| match k {
                Keyword::Protection(f) => kept_off(f, pov),
                _ => false,
            });
            protected || c.repels.iter().any(|r| kept_off(&r.what, Pov::new(r.you, r.source)))
        })
    }

    /// "This effect doesn't remove Auras."
    fn stays(&self, what: ObjectId, f: &Filter, pov: Pov) -> bool {
        match f {
            Filter::Keeps(f) => self.matches(what, f, pov),
            Filter::All(v) => v.iter().any(|f| self.stays(what, f, pov)),
            _ => false,
        }
    }

    /// Whether `object` has hexproof from `source`, which an opponent controls.
    pub(crate) fn hexproof_from(&self, object: ObjectId, source: ObjectId) -> bool {
        self.map.get(&object).is_some_and(|c| {
            c.keywords.iter().any(|k| match k {
                Keyword::HexproofFrom(f) => self.matches(source, f, Pov::new(c.controller, object)),
                _ => false,
            })
        })
    }

    /// The same players, for a question about them. If that is about what they
    /// did, those who left the game count, too (rule 800.4i).
    fn players_ever(&self, who: &Sel, is: &Condition, ctx: &EffectCtx) -> Vec<PlayerId> {
        let mut all = self.players(who, ctx);
        if matches!(who, Sel::EachOpponent | Sel::EachPlayer) && about_the_past(is) {
            let left = self.g.players.iter().filter(|p| p.lost).map(|p| p.id);
            all.extend(left.filter(|p| *who == Sel::EachPlayer || *p != ctx.controller));
        }
        all
    }

    pub fn select(&self, s: &Sel, ctx: &EffectCtx) -> Vec<Target> {
        let g = self.g;
        let obj = |o: Option<ObjectId>| o.map(Target::Object).into_iter().collect::<Vec<_>>();
        match s {
            Sel::This => obj(Some(ctx.source)),
            Sel::Target(i) => ctx.targets.get(*i).cloned().unwrap_or_default(),
            Sel::That => obj(ctx.that),
            Sel::Those => ctx.those.iter().map(|o| Target::Object(*o)).collect(),
            Sel::ThatPlayer => ctx.that_player.map(Target::Player).into_iter().collect(),
            Sel::ThosePlayers => ctx.those_players.iter().copied().map(Target::Player).collect(),
            Sel::Whom => ctx.whom.into_iter().collect(),
            Sel::PlayersWho(all, is) => {
                let mut all = self.select(all, ctx);
                all.retain(|t| self.condition(is, &ctx.whose(*t)));
                all
            }
            Sel::Last => ctx.last.clone(),
            Sel::Damaged => ctx.damaged.clone(),
            Sel::Drawn => ctx.drawn.iter().map(|id| Target::Object(*id)).collect(),
            Sel::Affected => ctx.done.iter().map(|(t, _)| *t).collect(),
            Sel::Moved => ctx.moved.iter().map(|id| Target::Object(*id)).collect(),
            Sel::MovedTo(zone) => {
                let there = |id: &&ObjectId| g.lki.get(id).is_some_and(|l| l.went == Some(*zone));
                ctx.moved.iter().filter(there).map(|id| Target::Object(*id)).collect()
            }
            Sel::Convoked => ctx.cast.convoked.iter().map(|o| Target::Object(*o)).collect(),
            Sel::Voters(w) => {
                let all = ctx.votes.iter().filter(|(_, v)| matches!(v, Choice::Word(x) if x == w));
                let mut all: Vec<_> = all.map(|(p, _)| *p).collect();
                let order = g.apnap();
                all.sort_by_key(|p| order.iter().position(|q| q == p));
                all.into_iter().map(Target::Player).collect()
            }
            Sel::AttachedTo(s) => {
                let to = self.objects(s, ctx).into_iter();
                to.flat_map(|id| self.attached_to(id)).map(Target::Object).collect()
            }
            Sel::Newest(s) => {
                let all = self.select(s, ctx).into_iter().enumerate();
                let last = all.max_by_key(|(i, t)| match t {
                    Target::Object(id) => (g.objects.get(id).map(|o| o.came), id.0 as usize),
                    Target::Player(_) => (None, *i),
                });
                last.into_iter().map(|(_, t)| t).collect()
            }
            Sel::VotersOfNumber(v) => {
                let n = self.value(v, ctx);
                let those = numbers_voted(&ctx.votes).filter(|(_, x)| *x == n);
                those.map(|(p, _)| Target::Player(p)).collect()
            }
            Sel::Voted => voted(&ctx.votes, false),
            Sel::MostVoted => voted(&ctx.votes, true),
            Sel::VotedAsYou => opponents_who_voted(&ctx.votes, ctx.controller, true),
            Sel::VotedDifferently => opponents_who_voted(&ctx.votes, ctx.controller, false),
            Sel::Promised => ctx.cast.promised.map(Target::Player).into_iter().collect(),
            Sel::Paid => ctx.paid.iter().map(|o| Target::Object(*o)).collect(),
            Sel::Giver => obj(ctx.giver),
            Sel::Aimed => obj(ctx.aimed),
            Sel::Host => obj(self.object(ctx.source).and_then(|o| o.attached_to)),
            Sel::YourCommanders => {
                let mine = self.g.commanders().iter().filter(|c| c.owner == ctx.controller);
                mine.map(|c| Target::Object(c.object)).collect()
            }
            Sel::EnchantedPlayer => {
                let on = self.object(ctx.source).and_then(|o| o.on_player);
                on.map(Target::Player).into_iter().collect()
            }
            Sel::Each(f) => self
                .map
                .keys()
                .filter(|id| self.matches(**id, f, ctx.pov()))
                .map(|id| Target::Object(*id))
                .collect(),
            Sel::CardsIn { zone, who, filter } => {
                let players = self.players(who, ctx);
                // A card that is being cast is on the stack as its cost is worked out.
                let leaves = self.guise.map(|g| g.id).filter(|_| *zone != Zone::Battlefield);
                g.objects
                    .values()
                    .filter(|o| Some(o.id) != leaves)
                    .filter(|o| {
                        let whose = match zone {
                            Zone::Battlefield => self.controller(o.id),
                            _ => Some(o.owner),
                        };
                        o.zone == *zone
                            && (*zone != Zone::Outside || g.may_come_in(o))
                            && (*zone == Zone::Stack || !o.copy_of_a_card())
                            && whose.is_some_and(|p| players.contains(&p))
                            && self.matches(o.id, filter, ctx.pov())
                    })
                    .map(|o| Target::Object(o.id))
                    .collect()
            }
            Sel::OnStack(kind) => {
                // What can't be a target is meant, too.
                let all = g
                    .stack
                    .iter()
                    .map(|i| i.id)
                    .filter(|id| ![ctx.item, ctx.source].contains(id));
                let all = all.map(Target::Object);
                all.filter(|t| self.is_kind(kind, *t, ctx.pov())).collect()
            }
            Sel::DamageSources => self.damage_sources().into_iter().map(Target::Object).collect(),
            Sel::TopCards { who, count } => {
                // Not the same number for each of several players.
                let of = |p| match ctx.whom {
                    None => self.value(count, &ctx.whose(Target::Player(p))),
                    Some(_) => self.value(count, ctx),
                };
                let some = |p| g.player(p).library.iter().rev().take(of(p).max(0) as usize);
                let top = self.players(who, ctx).into_iter().flat_map(some);
                top.map(|id| Target::Object(*id)).collect()
            }
            Sel::ObjectsOf(t) => {
                let mut out: Vec<Target> = vec![];
                for id in self.happened(t, ctx.pov()).filter_map(|a| a.that) {
                    if !out.contains(&Target::Object(id)) {
                        out.push(Target::Object(id));
                    }
                }
                out
            }
            Sel::LastOf(t) => {
                let last = self.happened(t, ctx.pov()).filter_map(|a| a.that).last();
                last.map(Target::Object).into_iter().collect()
            }
            Sel::AllNoted => {
                let noted = self.object(ctx.source).map(|o| o.noted.clone()).unwrap_or_default();
                noted.into_iter().map(Target::Object).collect()
            }
            Sel::LastNoted => obj(self.object(ctx.source).and_then(|o| o.noted.last().copied())),
            Sel::SplicedOnto(s) => {
                let onto = self.objects(s, ctx).into_iter().filter_map(|id| self.object(id));
                let all = onto.flat_map(|o| &o.cast.spliced);
                all.map(|id| Target::Object(*id)).collect()
            }
            Sel::TopOfGraveyard {
                who,
                count,
                what,
                bottom,
            } => {
                let n = self.value(count, ctx).max(0) as usize;
                let yards = self.players(who, ctx).into_iter().map(|p| &g.player(p).graveyard);
                let fits = |id: &&ObjectId| self.matches(**id, what, ctx.pov());
                if *bottom {
                    let bottom = yards.flat_map(|y| y.iter().filter(fits).take(n));
                    return bottom.map(|id| Target::Object(*id)).collect();
                }
                let top = yards.flat_map(|y| y.iter().rev().filter(fits).take(n));
                top.map(|id| Target::Object(*id)).collect()
            }
            Sel::BottomCards { who, count } => {
                let n = self.value(count, ctx).max(0) as usize;
                let libraries = self.players(who, ctx).into_iter().map(|p| &g.player(p).library);
                let bottom = libraries.flat_map(|l| l.iter().take(n));
                bottom.map(|id| Target::Object(*id)).collect()
            }
            Sel::You => vec![Target::Player(ctx.controller)],
            Sel::EachOpponent => g
                .apnap()
                .into_iter()
                .filter(|p| *p != ctx.controller)
                .map(Target::Player)
                .collect(),
            Sel::EachPlayer => g.apnap().into_iter().map(Target::Player).collect(),
            Sel::StartingWith(first) => {
                let first = self.players(first, ctx).first().copied();
                let all = first.map_or(vec![], |p| g.seats_from(p));
                all.into_iter().map(Target::Player).collect()
            }
            Sel::LeftOf(who) | Sel::RightOf(who) => {
                let Some(p) = self.players(who, ctx).first().copied() else {
                    return vec![];
                };
                let mut others = g.seats_from(p);
                others.retain(|q| *q != p);
                // Where they sit has nothing to do with the order of the turns.
                let next = if matches!(s, Sel::LeftOf(_)) != g.backwards {
                    others.first()
                } else {
                    others.last()
                };
                next.map(|p| Target::Player(*p)).into_iter().collect()
            }
            // Once, however many of them a player has.
            Sel::ControllerOf(s) => {
                let all = self.select(s, ctx).into_iter().filter_map(|t| match t {
                    // "That player or that planeswalker's controller".
                    Target::Player(p) => Some(p),
                    Target::Object(id) => self.controller(id),
                });
                each_once(all)
            }
            Sel::Among { those, what } => {
                let mut all = self.select(those, ctx);
                if matches!(what, Filter::InZone(_)) && **those != Sel::Moved {
                    // It is about where they are now, so they are followed there.
                    // What was moved is as it was before.
                    let ids = all.iter().filter_map(|t| t.object());
                    all = ids.flat_map(|id| self.now_is(id, ctx)).map(Target::Object).collect();
                }
                all.retain(|t| t.object().is_some_and(|id| self.matches(id, what, ctx.pov())));
                all
            }
            Sel::Except(all, but) => {
                let mut but = self.select(but, ctx);
                // Also what it is by now, such as this card in exile.
                let now = but
                    .iter()
                    .filter_map(|t| t.object())
                    .flat_map(|id| self.now_is(id, ctx));
                but.extend(now.map(Target::Object).collect::<Vec<_>>());
                let mut all = self.select(all, ctx);
                all.retain(|t| !but.contains(t));
                all
            }
            Sel::Together(all) => {
                let mut out: Vec<Target> = vec![];
                for t in all.iter().flat_map(|s| self.select(s, ctx)) {
                    if !out.contains(&t) {
                        out.push(t);
                    }
                }
                out
            }
            Sel::Picked => ctx.picked.clone(),
            Sel::These(all) => all.clone(),
            Sel::Rest => ctx.rest.clone(),
            Sel::Dug => ctx.dug.clone(),
            Sel::Agreed => ctx.agreed.iter().copied().map(Target::Player).collect(),
            Sel::Searched => ctx.searched.iter().copied().map(Target::Player).collect(),
            Sel::Now(s) => self.select(s, ctx),
            Sel::Became(s) => {
                let public = |id: &ObjectId| {
                    let o = g.objects.get(id);
                    o.is_some_and(|o| o.zone != Zone::Hand && o.zone != Zone::Library)
                };
                let now = |id: ObjectId| match g.lki.get(&id) {
                    Some(was) if !g.objects.contains_key(&id) => {
                        was.became.iter().chain(&was.others).copied().collect()
                    }
                    _ => vec![id],
                };
                let all = self.objects(s, ctx).into_iter().flat_map(now);
                all.filter(public).map(Target::Object).collect()
            }
            Sel::NotedPlayers(with) => {
                let players = self.draft_players(ctx.controller, with).into_iter();
                players.map(Target::Player).collect()
            }
            Sel::AttackedPlayers => {
                let players = g.combat.iter().flat_map(|c| &c.attacked_players);
                players.map(|p| Target::Player(*p)).collect()
            }
            Sel::Defending(s) => {
                // What attacks no more still has the last one (rule 508.5).
                let of = self.objects(s, ctx);
                let last = |c: &crate::Combat| {
                    let now = c.attackers.iter().map(|a| (a.id, a.defending));
                    let former = c.former.iter().rev().map(|f| (f.0, f.2));
                    let all: Vec<_> = now.chain(former).collect();
                    let of = of.iter().filter_map(|id| all.iter().find(|a| a.0 == *id));
                    of.map(|a| Target::Player(a.1)).collect()
                };
                g.combat.as_ref().map_or(vec![], last)
            }
            Sel::AttackedBy(s) => {
                let of = self.objects(s, ctx);
                let all = g.combat.iter().flat_map(|c| &c.attackers);
                all.filter(|a| of.contains(&a.id)).map(|a| a.defender).collect()
            }
            Sel::HurtBy(s) => {
                let by = self.objects(s, ctx).into_iter().filter_map(|id| self.object(id));
                by.flat_map(|o| o.hurt.iter().copied()).collect()
            }
            Sel::TargetsOf(s) => {
                let items = self.objects(s, ctx).into_iter().filter_map(|id| self.on_stack(id));
                let mut all: Vec<Target> = items.flat_map(StackItem::targets).collect();
                all.sort();
                all.dedup();
                all
            }
            Sel::ChosenPlayer => self.chosen_players(ctx.pov()).into_iter().map(Target::Player).collect(),
            Sel::PartnerOf(s) => {
                let of = self.objects(s, ctx).into_iter().filter_map(|id| self.object(id));
                let there = |id: &ObjectId| self.chars(*id).is_some();
                of.filter_map(|o| o.paired_with)
                    .filter(there)
                    .map(Target::Object)
                    .collect()
            }
            Sel::OwnerOf(s) => {
                let all = self.select(s, ctx).into_iter();
                each_once(all.filter_map(|t| self.object(t.object()?).map(|o| o.owner)))
            }
        }
    }

    pub fn objects(&self, s: &Sel, ctx: &EffectCtx) -> Vec<ObjectId> {
        self.select(s, ctx).into_iter().filter_map(Target::object).collect()
    }

    pub fn players(&self, s: &Sel, ctx: &EffectCtx) -> Vec<PlayerId> {
        self.select(s, ctx)
            .into_iter()
            .filter_map(Target::player)
            .filter(|p| !self.g.player(*p).lost)
            .collect()
    }

    pub fn value(&self, v: &Value, ctx: &EffectCtx) -> i32 {
        self.worked_out(v, ctx).clamp(-MOST, MOST)
    }

    fn worked_out(&self, v: &Value, ctx: &EffectCtx) -> i32 {
        let sum_chars = |s: &Sel, f: &dyn Fn(&Characteristics) -> i32| -> i32 {
            self.objects(s, ctx)
                .into_iter()
                .filter_map(|o| self.chars(o))
                .map(f)
                .add_up()
        };
        match v {
            Value::N(n) => *n,
            Value::X => ctx.x as i32,
            Value::ThatMuch => ctx.amount,
            Value::Count(f) => {
                let counts = |id: &&ObjectId| self.g.arriving != Some(**id) && self.matches(**id, f, ctx.pov());
                self.map.keys().filter(counts).count() as i32
            }
            Value::CountSel(Sel::PlayersWho(who, is)) => {
                let mut all = self.players_ever(who, is, ctx);
                all.retain(|p| self.condition(is, &ctx.whose(Target::Player(*p))));
                all.len() as i32
            }
            Value::CountSel(s) => self.select(s, ctx).len() as i32,
            Value::DoneTo(s) => amount_to(&ctx.done, self.select(s, ctx)),
            Value::ExcessOn(s) => amount_to(&ctx.excess, self.select(s, ctx)),
            Value::PowerOf(s) => sum_chars(s, &|c| c.pow()),
            Value::StationPowerOf(s) => sum_chars(s, &|c| {
                let own = match c.restricted(Restriction::StationsByToughness) {
                    true => c.tough(),
                    false => c.pow(),
                };
                own * c.station_times.max(1)
            }),
            Value::ToxicOf(s) => sum_chars(s, &|c| c.toxic() as i32),
            Value::TypesNotedFor(s) => {
                let of = self.objects(s, ctx).into_iter().filter_map(|id| self.object(id));
                let types = |o: &Object| BTreeSet::from_iter(o.chosen.iter().flat_map(|c| c.all_types())).len() as i32;
                of.map(types).add_up()
            }
            Value::KeywordOf { of, named } => {
                let one = |id: ObjectId| -> i32 {
                    let Some(c) = self.chars(id) else { return 0 };
                    let its = EffectCtx::new(id, c.controller);
                    let numbers = c.named(named).filter_map(|k| k.number.as_ref());
                    numbers.map(|n| self.value(n, &its)).add_up()
                };
                self.objects(of, ctx).into_iter().map(one).add_up()
            }
            Value::ToughnessOf(s) => sum_chars(s, &|c| c.tough()),
            Value::BasePowerOf(s) => sum_chars(s, &|c| c.base_power.unwrap_or(0)),
            Value::BaseToughnessOf(s) => sum_chars(s, &|c| c.base_toughness.unwrap_or(0)),
            Value::ManaValueOf(s) => self
                .objects(s, ctx)
                .into_iter()
                .map(|o| self.mana_value(o) as i32)
                .add_up(),
            Value::ManaSymbols { of, colors, phyrexian } => {
                let all = self.objects(of, ctx).into_iter();
                let cost = |id| self.g.db.card(self.object(id)?.face()).cost.as_ref();
                let colors = if colors.is_empty() { &Color::ALL } else { &colors[..] };
                let fits = |p: &&Pip| p.any_of(colors) && (!phyrexian || p.is_phyrexian());
                all.filter_map(cost)
                    .map(|c| c.pips.iter().filter(fits).count() as i32)
                    .add_up()
            }
            Value::GenericOf(s) => {
                let all = self.objects(s, ctx).into_iter();
                let cost = |id| self.g.db.card(self.object(id)?.face()).cost.as_ref();
                all.filter_map(cost).map(|c| c.generic as i32).add_up()
            }
            Value::LifeOf(s) => self.players(s, ctx).into_iter().map(|p| self.g.player(p).life).add_up(),
            Value::HandSizeOf(s) => self
                .players(s, ctx)
                .into_iter()
                .map(|p| {
                    let stays = |id: &&ObjectId| self.guise.is_none_or(|g| g.id != **id);
                    self.g.player(p).hand.iter().filter(stays).count() as i32
                })
                .add_up(),
            Value::PoisonOf(s) => self
                .players(s, ctx)
                .into_iter()
                .map(|p| self.g.player(p).poison() as i32)
                .add_up(),
            Value::Devotion(colors) => self.devotion(colors, ctx.controller),
            Value::Kinds { of, what } => self.kinds(of, *what, ctx),
            Value::Alike { of, what } => self.alike(&self.objects(of, ctx), *what) as i32,
            Value::Share { of, parts, rounded_up } => {
                let (n, parts) = (self.value(of, ctx), self.value(parts, ctx).max(1));
                (n + if *rounded_up { parts - 1 } else { 0 }).div_euclid(parts)
            }
            Value::AddedUp(who) => {
                let who = self.players(who, ctx);
                let all = ctx.sums.iter().filter(|(p, _)| who.contains(p));
                all.map(|(_, n)| *n as i32).add_up()
            }
            Value::Half { of, rounded_up } => (self.value(of, ctx) + *rounded_up as i32).div_euclid(2),
            Value::PowerOfTwo(n) => 1 << self.value(n, ctx).clamp(0, 30),
            Value::UnspentMana(who) => {
                let who = self.players(who, ctx).into_iter();
                who.map(|p| self.g.player(p).mana.total() as i32).add_up()
            }
            Value::UnspentManaOf { who, kinds } => {
                let of = |p: PlayerId| kinds.iter().map(move |k| self.g.player(p).mana.0[*k as usize] as i32);
                self.players(who, ctx).into_iter().flat_map(of).add_up()
            }
            Value::Highest { among, value } => self.for_each_of(among, value, ctx).max().unwrap_or(0),
            Value::Lowest { among, value } => self.for_each_of(among, value, ctx).min().unwrap_or(0),
            Value::Greatest { of, what } => self.greatest(of, *what, ctx),
            Value::Least { of, what } => self.least(of, *what, ctx),
            Value::CountersOn { on, kind } => self
                .objects(on, ctx)
                .into_iter()
                .filter_map(|o| self.object(o))
                .map(|o| match kind.clone().map(|k| ctx.counter_kind(k)) {
                    Some(kind) => kind.map_or(0, |k| counters_on(o, &k) as i32),
                    None => o.counters.values().sum::<u32>() as i32,
                })
                .add_up(),
            Value::Happened(t) => self.happened(t, ctx.pov()).count() as i32,
            Value::Stickers(v) => self.count_stickers(v, ctx),
            Value::ObjectsOf(t) => {
                let all: BTreeSet<_> = self.happened(t, ctx.pov()).filter_map(|a| a.that).collect();
                all.len() as i32
            }
            Value::PlayersOf(t) => {
                let all: BTreeSet<_> = self.happened(t, ctx.pov()).filter_map(|a| a.player).collect();
                all.len() as i32
            }
            Value::TotalOf(t) => self.happened(t, ctx.pov()).map(|a| a.amount as i32).add_up(),
            Value::HappenedTo {
                what,
                who,
                total,
                different,
            } => {
                // Also those who left the game (rule 800.4i).
                let who: Vec<_> = self.select(who, ctx).into_iter().filter_map(Target::player).collect();
                let all = self.happened(what, ctx.pov());
                let all = all.filter(|a| a.player.is_some_and(|p| who.contains(&p)));
                if *different {
                    return all.filter_map(|a| a.that).collect::<BTreeSet<_>>().len() as i32;
                }
                all.map(|a| if *total { a.amount as i32 } else { 1 }).add_up()
            }
            Value::TimesMutated(s) => {
                let of = self.objects(s, ctx).into_iter().filter_map(|id| self.object(id));
                of.map(Object::times_mutated).add_up()
            }
            Value::DraftNumber(with) => self.draft_number(ctx.controller, with) as i32,
            Value::DraftRemoved { with, what } => self.draft_removed(ctx.controller, with, what.as_deref()) as i32,
            Value::TimesPaid(name) => {
                let here = ctx.giver.map(|g| ctx.cast.times_paid(&paid_for(name, g)));
                (ctx.cast.times_paid(name) + here.unwrap_or(0)) as i32
            }
            Value::TimesPaidFor { cost, of } => {
                let of = self.objects(of, ctx).into_iter().filter_map(|id| self.object(id));
                of.map(|o| self.cast_info(o).times_paid(cost) as i32).add_up()
            }
            Value::HandAtTurnStart(s) => {
                let had = |p: PlayerId| self.g.turn_start.hands.get(p.0 as usize).copied();
                self.players(s, ctx).into_iter().filter_map(had).sum::<u32>() as i32
            }
            Value::LifeAtTurnStart(s) => {
                // Also for a player who has just lost the game.
                let all = self.select(s, ctx).into_iter().filter_map(Target::player);
                all.filter_map(|p| self.g.turn_start.life.get(p.0 as usize))
                    .copied()
                    .add_up()
            }
            Value::ManaSpent => ctx.cast.spent.total() as i32,
            Value::SnowSpent => ctx.cast.snow_spent as i32,
            Value::PaidWithLife => ctx.cast.paid_with_life as i32,
            Value::SpentOf { what, on: None, .. } => ctx.cast.spent_of(*what) as i32,
            Value::SpentOf {
                what,
                on: Some(Sel::Paid),
                ..
            } => ctx.cast.payment.as_ref().map_or(0, |p| p.spent_of(*what) as i32),
            Value::SpentOf {
                what: SpentKind::SnowOfItsColors,
                on: Some(s),
                ..
            } => {
                let of = self.objects(s, ctx).into_iter();
                let snow = |id: ObjectId| {
                    let (o, c) = (self.object(id)?, self.chars(id)?);
                    let mana = &self.cast_info(o).snow_mana;
                    Some(
                        c.colors
                            .iter()
                            .map(|c| mana.0[ManaType::from(*c) as usize])
                            .sum::<u32>(),
                    )
                };
                of.filter_map(snow).sum::<u32>() as i32
            }
            Value::SpentOf { what, on: Some(s), .. } => {
                let of = self.objects(s, ctx).into_iter().filter_map(|id| self.object(id));
                of.map(|o| self.cast_info(o).spent_of(*what) as i32).add_up()
            }
            Value::CastThisGame(name) => {
                let all = self.g.player(ctx.controller).has_cast.iter();
                let named = |c: &&CardId| name.as_ref().is_none_or(|n| self.g.db.card(**c).name == *n);
                all.filter(named).count() as i32
            }
            Value::CycledThisGame(name) => {
                let all = self.g.player(ctx.controller).has_cycled.iter();
                all.filter(|c| self.g.db.card(**c).name == *name).count() as i32
            }
            Value::TimesResolved => {
                let name = self.chars(ctx.source).map(|c| &c.name);
                let all = self.g.player(ctx.controller).resolved.iter();
                all.filter(|c| Some(&self.g.db.card(**c).name) == name).count() as i32
            }
            Value::StartingLife => self.g.config.starting_life,
            Value::IdentityColors => self.identity(ctx.controller).len() as i32,
            Value::PlayersLost => self.g.players.iter().filter(|p| p.lost).count() as i32,
            Value::UnlockedDoors(f) => {
                let there = self.map.keys().filter(|id| self.matches(**id, f, ctx.pov()));
                there.map(|id| self.g.doors(*id, true).len() as i32).add_up()
            }
            Value::Party(s) => self.players(s, ctx).into_iter().map(|p| self.party(p) as i32).add_up(),
            Value::AttackPower => self.g.combat.as_ref().map_or(0, |c| c.attack_power),
            Value::CommandZoneCasts(s) => {
                let of = self
                    .objects(s, ctx)
                    .into_iter()
                    .filter_map(|id| self.object(id)?.commander);
                of.map(|i| self.g.commanders()[i as usize].casts as i32).add_up()
            }
            Value::Votes(w) => count_votes(&ctx.votes, &Choice::Word(w.clone())),
            Value::HighestVote => numbers_voted(&ctx.votes).map(|(_, n)| n).max().unwrap_or(0),
            Value::LowestVote => numbers_voted(&ctx.votes).map(|(_, n)| n).min().unwrap_or(0),
            Value::CountedAsCast(n) => ctx.cast.counted_as_cast.get(*n).copied().unwrap_or(0),
            Value::VotesFor(s) => {
                let vote = |t: Target| match t {
                    Target::Object(id) => Choice::Object(id),
                    Target::Player(p) => Choice::Player(p),
                };
                let all = self.select(s, ctx).into_iter();
                all.map(|t| count_votes(&ctx.votes, &vote(t))).add_up()
            }
            Value::ManaSpentOn(s) => {
                let spent = |id| match self.object(id) {
                    Some(o) => self.cast_info(o).spent.total(),
                    None => self.on_stack(id).map_or(0, |i| i.ctx.cast.spent.total()),
                };
                self.objects(s, ctx).into_iter().map(|id| spent(id) as i32).add_up()
            }
            Value::ColorsSpentOn(s) => {
                let of = self.objects(s, ctx).into_iter().filter_map(|id| self.object(id));
                let colors = |o| self.cast_info(o).spent.0[..5].iter().filter(|n| **n > 0).count();
                of.map(|o| colors(o) as i32).add_up()
            }
            Value::XOf(s) => {
                let x = |id| match self.object(id) {
                    Some(o) => self.cast_info(o).x,
                    None => self.on_stack(id).map_or(0, |i| i.ctx.x),
                };
                self.objects(s, ctx).into_iter().map(|id| x(id) as i32).add_up()
            }
            Value::Rolled => ctx.rolled.iter().sum::<u32>() as i32,
            Value::HighestRoll => ctx.rolled.iter().max().copied().unwrap_or(0) as i32,
            Value::CountersRemoved => ctx.removed as i32,
            Value::RemovedFor(s) => self.stack_sum(s, ctx, |x| x.removed as i32),
            Value::LifePaidFor(s) => self.stack_sum(s, ctx, |x| (x.life_paid + 2 * x.cast.paid_with_life) as i32),
            Value::SacrificedFor(s) => self.stack_sum(s, ctx, |x| x.sacrificed as i32),
            Value::ModesChosen(s) => self.stack_sum(s, ctx, |x| x.cast.modes as i32),
            Value::LifeBefore(s) => {
                let had = |p: PlayerId| self.g.life_before.get(p.0 as usize).copied();
                self.players(s, ctx).into_iter().filter_map(had).add_up()
            }
            Value::VotedNumber(s) => {
                let who = self.players(s, ctx);
                numbers_voted(&ctx.votes)
                    .filter(|(p, _)| who.contains(p))
                    .map(|(_, n)| n)
                    .add_up()
            }
            Value::MostOf(t) => self.happened(t, ctx.pov()).map(|a| a.amount as i32).max().unwrap_or(0),
            Value::WouldBeExcess { amount, on } => {
                let amount = self.value(amount, ctx).max(0) as u32;
                let specs = self.select(on, ctx).into_iter().map(|target| DamageSpec {
                    source: ctx.source,
                    target,
                    amount,
                    combat: false,
                    for_sure: false,
                });
                specs.map(|d| self.g.over_the_top(&d) as i32).add_up()
            }
            Value::LowestRoll => ctx.rolled.iter().min().copied().unwrap_or(0) as i32,
            Value::OtherRoll => ctx.other_rolls.iter().sum::<u32>() as i32,
            Value::DifferentRolls => tally_up(&ctx.rolled).len() as i32,
            Value::AlikeRolls => tally_up(&ctx.rolled).into_values().max().unwrap_or(0),
            Value::RollsOf(n) => ctx.rolled.iter().filter(|r| *r == n).count() as i32,
            Value::EvenRolls => ctx.rolled.iter().filter(|r| *r % 2 == 0).count() as i32,
            Value::OddRolls => ctx.rolled.iter().filter(|r| *r % 2 == 1).count() as i32,
            Value::AlikeStored(s) => {
                let of = self.objects(s, ctx).into_iter().filter_map(|id| self.object(id));
                let stored: Vec<u32> = of.flat_map(|o| o.stored.iter().map(|x| x.1)).collect();
                tally_up(&stored).into_values().max().unwrap_or(0)
            }
            Value::PlayerCounters { of, kind } => {
                let players = self.players(of, ctx).into_iter();
                let of = |p: PlayerId| match kind {
                    Some(kind) => self.g.player(p).counter(kind),
                    None => self.g.player(p).counters.values().sum(),
                };
                players.map(|p| of(p) as i32).add_up()
            }
            Value::Tally { who, of } => {
                let one = |p: PlayerId| {
                    let s = &self.g.player(p).status;
                    match of {
                        Tally::Speed => s.speed,
                        Tally::Turns => self.g.player(p).turns,
                        Tally::ExtraTurns => self.g.player(p).extra_turns,
                        Tally::SpellsCast => self.g.spells_cast(p, &Filter::Any, ctx.pov()) as u32,
                        Tally::RingTemptations => s.temptations,
                        Tally::Dungeons => s.completed.len() as u32,
                        Tally::DungeonNames => BTreeSet::from_iter(&s.completed).len() as u32,
                        Tally::CommanderCasts => {
                            let mine = self.g.commanders().iter().filter(|c| c.owner == p);
                            mine.map(|c| c.casts).sum()
                        }
                    }
                };
                self.players(who, ctx).into_iter().map(|p| one(p) as i32).add_up()
            }
            Value::ChosenNumber => self.chosen_number(ctx.pov()) as i32,
            Value::ColorsSpent => ctx.cast.spent.0[..5].iter().filter(|n| **n > 0).count() as i32,
            Value::If {
                condition,
                then,
                otherwise,
            } => self.value(
                if self.condition(condition, ctx) {
                    then
                } else {
                    otherwise
                },
                ctx,
            ),
            Value::Plus(v) => v.iter().map(|v| self.value(v, ctx)).add_up(),
            Value::Times(v) => v.iter().map(|v| self.value(v, ctx)).fold(1, i32::saturating_mul),
        }
    }

    pub fn condition(&self, c: &Condition, ctx: &EffectCtx) -> bool {
        match c {
            Condition::AtLeast(a, b) => self.value(a, ctx) >= self.value(b, ctx),
            Condition::Prime(n) => is_prime(self.value(n, ctx)),
            Condition::WouldDestroy { spell, what } => self.would_destroy(spell, what, ctx),
            Condition::Kicked => ctx.cast.kicked(),
            Condition::Done => ctx.did,
            Condition::Paid(name) => ctx.cast.times_paid(name) > 0,
            Condition::CastAs(way) => ctx.cast.way == *way,
            Condition::WasCast => ctx.cast.from.is_some(),
            Condition::CastOffTime => ctx.cast.off_time,
            Condition::CastFrom(zone) => ctx.cast.from == Some(*zone),
            Condition::YourTurn => self.g.active == ctx.controller,
            Condition::ExtraTurn => self.g.is_extra,
            Condition::StartingPlayer => self.g.first == ctx.controller,
            Condition::FirstUpkeep(s) => self.g.is_first_upkeep(&self.players(s, ctx)),
            Condition::PoolUsed => self.g.player(ctx.controller).pool_used,
            Condition::TurnOf(s) => self.select(s, ctx).contains(&Target::Player(self.g.active)),
            Condition::During(steps) => steps.contains(&self.g.step),
            Condition::SharesProducedColor(s) => {
                let mut of = self.objects(s, ctx).into_iter().filter_map(|id| self.chars(id));
                of.any(|c| c.colors.iter().any(|c| ctx.produced.contains(&(*c).into())))
            }
            Condition::AreAmong(some, all) => {
                let (some, all) = (self.select(some, ctx), self.select(all, ctx));
                !some.is_empty() && some.iter().all(|t| all.contains(t))
            }
            Condition::Matches(s, f) => {
                let o = self.objects(s, ctx);
                !o.is_empty() && o.into_iter().all(|o| self.matches(o, f, ctx.pov()))
            }
            Condition::AnyPlayer(who, c) => self.players_ever(who, c, ctx).into_iter().any(|p| {
                let ctx = EffectCtx {
                    that_player: Some(p),
                    ..ctx.clone()
                };
                self.condition(c, &ctx)
            }),
            Condition::HasTitle {
                who,
                title,
                as_turn_began,
            } => {
                let mut players = self.players(who, ctx).into_iter();
                match as_turn_began {
                    true => players.any(|p| self.g.turn_start.titles.contains(&(p, *title))),
                    false => players.any(|p| self.g.player(p).has_title(*title)),
                }
            }
            Condition::Time(t) => self.g.time == Some(*t),
            Condition::LastTurn { of, is, since } => {
                let of = of.as_ref().map(|s| self.players(s, ctx));
                match since {
                    None => self.last_turn(of).condition(is, ctx),
                    Some(since) => {
                        self.condition(is, ctx) || self.turns_since(of, *since).any(|x| x.condition(is, ctx))
                    }
                }
            }
            Condition::ThisCombat(c) => self.since(true).condition(c, ctx),
            Condition::ThisStep(c) => self.since(false).condition(c, ctx),
            Condition::LastCombat { of, is } => {
                let of = of.as_ref().map(|s| self.players(s, ctx));
                self.last_combat(of).condition(is, ctx)
            }
            Condition::AsCast(n) => ctx.cast.as_cast.get(*n) == Some(&true),
            Condition::StruckBy { who, by } => {
                let players = self.players(who, ctx);
                players.iter().any(|p| self.g.player(*p).struck_by.contains(by))
            }
            Condition::CompletedDungeon(name) => {
                let mut done = self.g.player(ctx.controller).status.completed.iter();
                done.any(|c| self.g.db.card(*c).name == *name)
            }
            Condition::Chose(word) => self.chose_word(word, ctx.pov()),
            Condition::CameSinceUpkeep(s) => {
                let mut of = self.objects(s, ctx).into_iter();
                of.any(|id| match (self.object(id), self.controller(id)) {
                    (Some(o), Some(p)) => o.came > self.g.player(p).upkeeps[0],
                    _ => false,
                })
            }
            Condition::Not(c) => !self.condition(c, ctx),
            Condition::All(v) => v.iter().all(|c| self.condition(c, ctx)),
            Condition::AnyOf(v) => v.iter().any(|c| self.condition(c, ctx)),
        }
    }

    pub(crate) fn plain_ctx(&self, pov: Pov) -> EffectCtx {
        let source = pov.source.unwrap_or(ObjectId(0));
        let mut ctx = EffectCtx::new(source, pov.you);
        if let Some(o) = self.object(source) {
            ctx.x = o.cast.x;
            ctx.cast = o.cast.clone();
            ctx.paid = o.cast.with.clone();
        }
        ctx
    }
    /// For static abilities, which have no stack context.
    pub fn simple_value(&self, v: &Value, pov: Pov) -> i32 {
        match (v, pov.ctx) {
            (Value::N(n), _) => *n,
            (_, Some(ctx)) => self.value(v, ctx),
            _ => self.value(v, &self.plain_ctx(pov)),
        }
    }
    /// The same for one of the objects that a static ability changes, which is
    /// `that` in it: "gets +1/+1 for each Aura attached to it".
    pub(crate) fn value_for(&self, v: &Value, pov: Pov, id: ObjectId) -> i32 {
        if pov.ctx.is_some() || !v.about(&|s| *s == Sel::That) {
            return self.simple_value(v, pov);
        }
        let mut ctx = self.plain_ctx(pov);
        ctx.that = Some(id);
        self.value(v, &ctx)
    }
    pub fn simple_players(&self, s: &Sel, pov: Pov) -> Vec<PlayerId> {
        match pov.ctx {
            Some(ctx) => self.players(s, ctx),
            _ => self.players(s, &self.plain_ctx(pov)),
        }
    }
    pub fn simple_objects(&self, s: &Sel, pov: Pov) -> Vec<ObjectId> {
        match pov.ctx {
            Some(ctx) => self.objects(s, ctx),
            _ => self.objects(s, &self.plain_ctx(pov)),
        }
    }
    pub fn simple_condition(&self, c: &Condition, pov: Pov) -> bool {
        self.condition(c, &self.plain_ctx(pov))
    }
}

impl Look<'_> {
    /// Adds up what these spells and abilities on the stack remember.
    fn stack_sum(&self, s: &Sel, ctx: &EffectCtx, of: impl Fn(&EffectCtx) -> i32) -> i32 {
        let all = self.objects(s, ctx);
        let items = self.g.stack.iter().filter(|i| all.contains(&i.id));
        items.map(|i| of(&i.ctx)).sum()
    }
}

/// How it enters has to be known before it is there, the rest not.
pub(crate) fn apart_entering(gives: Vec<Modification>) -> (Vec<EntersWith>, Vec<Modification>) {
    let mut enters = vec![];
    let other = |m| match m {
        Modification::EntersWith(how) => {
            enters.push(*how);
            None
        }
        m => Some(m),
    };
    let rest = gives.into_iter().filter_map(other).collect();
    (enters, rest)
}

fn amount_to(all: &[(Target, u32)], these: Vec<Target>) -> i32 {
    let of = all.iter().filter(|(t, _)| these.contains(t));
    of.map(|(_, n)| *n as i32).sum()
}

/// Adds to what one of them has already.
pub(crate) fn add_to(all: &mut Vec<(Target, u32)>, to: Target, n: u32) {
    match all.iter_mut().find(|(t, _)| *t == to) {
        Some((_, sum)) => *sum += n,
        None if n > 0 => all.push((to, n)),
        None => {}
    }
}

fn objs(ids: Vec<Option<ObjectId>>) -> Vec<Target> {
    ids.into_iter().flatten().map(Target::Object).collect()
}

/// Whether these are cards that nothing has happened to yet: "put the rest on the
/// bottom of your library".
fn leftovers(s: &Sel) -> bool {
    match s {
        Sel::Dug | Sel::Rest => true,
        Sel::Among { those, .. } => leftovers(those),
        Sel::Except(all, _) => leftovers(all),
        _ => false,
    }
}

/// "Starting with you, each player": these players are in an order of their own,
/// whoever's turn it is.
fn says_who_begins(s: &Sel) -> bool {
    match s {
        Sel::StartingWith(_) => true,
        Sel::Except(all, _) => says_who_begins(all),
        Sel::Together(all) => all.iter().any(says_who_begins),
        _ => false,
    }
}

impl Look<'_> {
    /// Objects that an effect can still act on.
    pub(crate) fn live(&self, s: &Sel, ctx: &EffectCtx) -> Vec<ObjectId> {
        let mut all = self.objects(s, ctx);
        if leftovers(s) {
            all.retain(|id| self.g.objects.contains_key(id));
        }
        all.into_iter().flat_map(|id| self.now_is(id, ctx)).collect()
    }

    /// Whose libraries are shuffled if these are shuffled into them. That happens also if
    /// they are gone already, or if there are none in a hand or a graveyard (rules 701.24c
    /// and 701.24d).
    fn libraries_of(&self, s: &Sel, ctx: &EffectCtx) -> BTreeSet<PlayerId> {
        match s {
            Sel::Together(all) => all.iter().flat_map(|s| self.libraries_of(s, ctx)).collect(),
            Sel::CardsIn { who, .. } => self.players(who, ctx).into_iter().collect(),
            _ => {
                let was = |id: &ObjectId| self.g.lki.get(id).map(|l| l.object.owner);
                let owner = |id: ObjectId| self.g.objects.get(&id).map(|o| o.owner).or_else(|| was(&id));
                let all = self.objects(s, ctx).into_iter().chain(self.live(s, ctx));
                all.filter_map(owner).collect()
            }
        }
    }

    /// This object, or what it became where the effect can find it.
    fn now_is(&self, id: ObjectId, ctx: &EffectCtx) -> Vec<ObjectId> {
        let g = self.g;
        if g.objects.contains_key(&id) {
            return vec![id];
        }
        let about_trigger = ctx.that == Some(id) || ctx.source == id || ctx.those.contains(&id);
        // What the effect or its cost has moved can be found, too (rule 400.7j).
        let known = (ctx.follow && about_trigger)
            || (ctx.left && ctx.source == id)
            || ctx.paid.contains(&id)
            || ctx.went.contains(&id);
        let Some(was) = g.lki.get(&id).filter(|_| known) else {
            return vec![];
        };
        let public = |id: &ObjectId| {
            let o = g.objects.get(id);
            o.is_some_and(|o| o.zone != Zone::Hand && o.zone != Zone::Library)
        };
        was.became.iter().chain(&was.others).copied().filter(public).collect()
    }
}

impl Game {
    /// Objects that an effect can still act on.
    pub(crate) fn live(&self, s: &Sel, ctx: &EffectCtx) -> Vec<ObjectId> {
        self.look().live(s, ctx)
    }

    pub(crate) fn on_battlefield(&self, s: &Sel, ctx: &EffectCtx) -> Vec<ObjectId> {
        self.look()
            .objects(s, ctx)
            .into_iter()
            .filter(|o| self.cache.contains_key(o))
            .collect()
    }

    /// What can have counters: permanents, spells and cards in exile (rule 122.1).
    fn with_counters(&self, s: &Sel, ctx: &EffectCtx) -> Vec<ObjectId> {
        let mut out = self.live(s, ctx);
        out.retain(|id| {
            let zone = self.objects.get(id).map(|o| o.zone);
            matches!(zone, Some(Zone::Battlefield | Zone::Exile | Zone::Stack))
        });
        out
    }

    /// Runs this, and notes for "if you do" whether it changed any of these.
    pub(crate) fn changing<T: PartialEq>(
        &mut self,
        ids: &[ObjectId],
        state: impl Fn(&Object) -> T,
        run: impl FnOnce(&mut Game),
    ) {
        let states = |g: &Game| -> Vec<Option<T>> { ids.iter().map(|id| g.objects.get(id).map(&state)).collect() };
        let before = states(self);
        run(self);
        let did = states(self) != before;
        if let Some(Task::Effects { ctx, .. }) = self.agenda.last_mut() {
            ctx.did = did;
        }
    }

    /// Hands a result to the rest of the resolving effects.
    pub(crate) fn set_last(&mut self, last: Vec<Target>) {
        if let Some(Task::Effects { ctx, .. }) =
            self.agenda.iter_mut().rev().find(|t| matches!(t, Task::Effects { .. }))
        {
            ctx.did = !last.is_empty();
            ctx.last = last;
        }
    }

    /// The same for something that was done even if nothing came of it.
    fn set_last_anyway(&mut self, last: Vec<Target>) {
        let mut tasks = self.agenda.iter_mut().rev();
        if let Some(Task::Effects { ctx, .. }) = tasks.find(|t| matches!(t, Task::Effects { .. })) {
            ctx.did = true;
            ctx.last = last;
        }
    }

    /// Those of these objects that are gone are what was moved. A token that
    /// left the battlefield is among them, but not in `last`.
    pub(crate) fn set_moved(&mut self, mut ids: Vec<ObjectId>) {
        ids.retain(|id| !self.objects.contains_key(id));
        let mut tasks = self.agenda.iter_mut().rev();
        if let Some(Task::Effects { ctx, .. }) = tasks.find(|t| matches!(t, Task::Effects { .. })) {
            ctx.did |= !ids.is_empty();
            ctx.went.extend(&ids);
            ctx.moved = ids;
        }
    }

    /// The same for what moved after the rest.
    fn add_moved(&mut self, mut ids: Vec<ObjectId>) {
        ids.retain(|id| !self.objects.contains_key(id));
        let mut tasks = self.agenda.iter_mut().rev();
        if let Some(Task::Effects { ctx, .. }) = tasks.find(|t| matches!(t, Task::Effects { .. })) {
            ctx.went.extend(&ids);
            ctx.moved.extend(ids);
        }
    }

    /// More of the same result, from another player.
    pub(crate) fn add_last(&mut self, more: Vec<Target>) {
        if let Some(Task::Effects { ctx, .. }) =
            self.agenda.iter_mut().rev().find(|t| matches!(t, Task::Effects { .. }))
        {
            ctx.last.extend(more);
            ctx.did = !ctx.last.is_empty();
        }
    }

    /// The first `pick` begins, or the next player chose something.
    pub(crate) fn note_picked(&mut self, more: Option<Vec<Target>>) {
        let mut tasks = self.agenda.iter_mut().rev();
        if let Some(Task::Effects { ctx, .. }) = tasks.find(|t| matches!(t, Task::Effects { .. })) {
            match more {
                Some(more) => ctx.picked.extend(more),
                None => ctx.picked.clear(),
            }
        }
    }

    /// What was picked for the resolving spell or ability up to now.
    pub(crate) fn picked_so_far(&self) -> Vec<ObjectId> {
        let mut tasks = self.agenda.iter().rev();
        let ctx = tasks.find_map(|t| match t {
            Task::Effects { ctx, .. } => Some(ctx),
            _ => None,
        });
        ctx.map_or(vec![], |c| c.picked.iter().filter_map(|t| t.object()).collect())
    }

    /// A new offer is made, or this player took it.
    pub(crate) fn note_agreed(&mut self, player: Option<PlayerId>) {
        let mut tasks = self.agenda.iter_mut().rev();
        if let Some(Task::Effects { ctx, .. }) = tasks.find(|t| matches!(t, Task::Effects { .. })) {
            match player {
                Some(p) => ctx.agreed.push(p),
                None => ctx.agreed.clear(),
            }
        }
    }

    /// What was not chosen or found.
    pub(crate) fn set_rest(&mut self, rest: Vec<Target>) {
        let mut tasks = self.agenda.iter_mut().rev();
        if let Some(Task::Effects { ctx, .. }) = tasks.find(|t| matches!(t, Task::Effects { .. })) {
            ctx.rest = rest;
        }
    }
    pub(crate) fn add_rest(&mut self, more: Vec<Target>) {
        let mut tasks = self.agenda.iter_mut().rev();
        if let Some(Task::Effects { ctx, .. }) = tasks.find(|t| matches!(t, Task::Effects { .. })) {
            ctx.rest.extend(more);
        }
    }

    /// What one player left and another one took isn't left.
    pub(crate) fn forget_picked_rest(&mut self) {
        let mut tasks = self.agenda.iter_mut().rev();
        if let Some(Task::Effects { ctx, .. }) = tasks.find(|t| matches!(t, Task::Effects { .. })) {
            let mut rest: Vec<Target> = vec![];
            for t in ctx.rest.drain(..) {
                if !ctx.picked.contains(&t) && !rest.contains(&t) {
                    rest.push(t);
                }
            }
            ctx.rest = rest;
        }
    }

    /// Tells the rest of the resolving effects what was dealt damage.
    pub(crate) fn set_damaged(&mut self, dealt: &[(Target, u32)], excess: Vec<(Target, u32)>) {
        if let Some(Task::Effects { ctx, .. }) = self.agenda.last_mut() {
            ctx.damaged = dealt.iter().map(|(t, _)| *t).collect();
            ctx.done = vec![];
            dealt.iter().for_each(|(t, n)| add_to(&mut ctx.done, *t, *n));
            ctx.excess = excess;
        }
    }

    fn set_done(&mut self, done: Vec<(Target, u32)>) {
        if let Some(Task::Effects { ctx, .. }) = self.agenda.last_mut() {
            ctx.done = done;
        }
    }

    /// Puts counters on it, and says how many really got there.
    fn counters_put(&mut self, id: ObjectId, kind: &str, count: u32, by: PlayerId) -> u32 {
        let on = |g: &Game| g.objects.get(&id).map_or(0, |o| counters_on(o, kind));
        let had = on(self);
        self.add_counters(id, kind, count, by);
        on(self).saturating_sub(had)
    }

    /// An amount for each of them. It can depend on whom it is for.
    fn each_amount(&self, amount: &Value, all: Vec<Target>, ctx: &EffectCtx) -> Vec<(Target, u32)> {
        let look = self.look();
        let n = |t: Target| match amount {
            Value::N(n) => *n,
            _ => look.value(amount, &ctx.whose(t)),
        };
        all.into_iter().map(|t| (t, n(t).max(0) as u32)).collect()
    }

    fn amounts(&self, who: &Sel, amount: &Value, ctx: &EffectCtx) -> Vec<(PlayerId, u32)> {
        let all = self.each_amount(amount, self.look().select(who, ctx), ctx).into_iter();
        all.filter_map(|(t, n)| Some((t.player()?, n))).collect()
    }

    /// The same for each player who lost life, gained life or drew cards.
    fn for_players(&mut self, players: Vec<(PlayerId, u32)>, what: impl Fn(&mut Game, PlayerId, u32) -> u32) {
        let mut all = vec![];
        for (p, n) in players {
            let n = what(self, p, n);
            add_to(&mut all, Target::Player(p), n);
        }
        if let Some(Task::Effects { ctx, .. }) = self.agenda.last_mut() {
            ctx.done = all;
        }
    }

    /// Runs these effects next, before the rest of the same list.
    fn insert_effects(&mut self, effects: Vec<Effect>) {
        if let Some(Task::Effects { queue, .. }) = self.agenda.last_mut() {
            for e in effects.into_iter().rev() {
                queue.push_front(e);
            }
        }
    }

    pub(crate) fn run_effect(&mut self, e: Effect, ctx: EffectCtx) {
        let num = |g: &Game, v: &Value| g.look().value(v, &ctx).max(0) as u32;
        match e {
            Effect::Damage {
                amount,
                to,
                from,
                each,
                for_sure,
                excess,
            } => {
                let mut sources = match &from {
                    None => vec![ctx.source],
                    Some(s) => self.look().objects(s, &ctx),
                };
                sources.truncate(if each { usize::MAX } else { 1 });
                let to = self.look().select(&to, &ctx);
                let spec = |source, target, amount| DamageSpec {
                    source,
                    target,
                    amount,
                    combat: false,
                    for_sure,
                };
                let mut specs = vec![];
                for s in sources {
                    let amounts = if each {
                        let n = self.look().value(&amount, &ctx.whose(Target::Object(s)));
                        to.iter().map(|t| (*t, n.max(0) as u32)).collect()
                    } else {
                        self.each_amount(&amount, to.clone(), &ctx)
                    };
                    specs.extend(amounts.into_iter().map(|(t, n)| spec(s, t, n)));
                }
                if let Some(other) = excess {
                    // Rule 120.10: only what is needed goes there.
                    for i in 0..specs.len() {
                        let Target::Object(id) = specs[i].target else { continue };
                        let over = self.over_the_top(&specs[i]);
                        let it = EffectCtx {
                            that: Some(id),
                            ..ctx.clone()
                        };
                        let to = self.look().select(&other, &it);
                        specs[i].amount -= over;
                        specs.extend(to.first().map(|t| spec(specs[i].source, *t, over)));
                    }
                    specs.retain(|s| s.amount > 0);
                }
                self.deal_damage(specs);
            }
            Effect::DamageDivided(i) => {
                // Shares of targets that became illegal are lost (rule 601.2d, 608.2b).
                let legal = ctx.targets.get(i).cloned().unwrap_or_default();
                let shares = ctx.divided.get(i).cloned().unwrap_or_default();
                let specs = shares
                    .into_iter()
                    .filter(|(t, _)| legal.contains(t))
                    .map(|(target, amount)| DamageSpec {
                        source: ctx.source,
                        target,
                        amount,
                        combat: false,
                        for_sure: false,
                    })
                    .collect();
                self.deal_damage(specs);
            }
            Effect::Destroy(s) => {
                let ids = self.on_battlefield(&s, &ctx);
                let gone = self.destroy(&ids);
                self.set_last(gone);
                self.set_moved(ids);
            }
            Effect::Exile(s) => {
                let mut ids = self.live(&s, &ctx);
                ids.retain(|id| !self.spared_by_triggers(*id));
                let through = self.printed_on(&ctx);
                self.move_and_remember(ids.clone(), |id| Move {
                    by: ctx.exiler.or(Some(ctx.source)),
                    through: through.clone(),
                    ..Move::new(id, Zone::Exile)
                });
                self.which_half_came_last(&ids, &ctx);
            }
            Effect::ExileUntilLeaves(s) => self.exile_until_leaves(&s, &ctx),
            Effect::ExileUntil { what, until } => self.exile_until(&what, Some(until), &ctx),
            Effect::PhaseOut(how) => self.effect_phase_out(&how, &ctx),
            Effect::ReturnToHand(s) => {
                let ids = self.live(&s, &ctx);
                self.move_and_remember(ids, |id| Move::new(id, Zone::Hand));
            }
            Effect::PutIntoGraveyard(s) => {
                let ids = self.live(&s, &ctx);
                self.move_and_remember(ids, |id| Move::new(id, Zone::Graveyard));
            }
            Effect::PutIntoCommandZone(s) => {
                let ids = self.live(&s, &ctx);
                self.move_and_remember(ids, |id| Move::new(id, Zone::Command));
            }
            Effect::Ante { who, what } => {
                let players = self.look().players(&who, &ctx);
                let mut ids = self.live(&what, &ctx);
                ids.retain(|id| self.objects.get(id).is_some_and(|o| players.contains(&o.owner)));
                self.move_and_remember(ids, |id| Move::new(id, Zone::Ante));
            }
            Effect::PlaySubgame => self.begin_subgame(),
            Effect::Restart { leaving, then } => {
                let leaving = self.look().objects(&leaving, &ctx);
                self.restart(ctx.controller, leaving, then);
            }
            Effect::FlipCard { at, what } => {
                let at = self.live(&at, &ctx).first().copied();
                self.flip_card(at, &what, &ctx);
            }
            Effect::ChangeOwner { what, to } => {
                let to = self.look().players(&to, &ctx).first().copied();
                let ids = self.live(&what, &ctx);
                for id in ids.into_iter().filter(|_| to.is_some()) {
                    self.change_owner(id, to.unwrap_or(ctx.controller));
                }
            }
            Effect::PutOnLibrary {
                what,
                bottom,
                random,
                shuffled,
                under,
                ordered,
                by,
            } => {
                let ids = self.live(&what, &ctx);
                let under = num(self, &under);
                if shuffled {
                    self.shuffle_without(&ids);
                }
                if under > 0 {
                    self.move_and_remember(ids, |id| Move {
                        under,
                        ..Move::new(id, Zone::Library)
                    });
                    return;
                }
                let by = by.and_then(|w| self.look().players(&w, &ctx).first().copied());
                self.put_on_library(
                    ids,
                    bottom,
                    random,
                    ordered || by.is_some(),
                    by.unwrap_or(ctx.controller),
                );
            }
            Effect::DigUntil {
                who,
                until,
                count,
                by_mana_value,
                exile,
                at_most,
            } => {
                let n = num(self, &count);
                let most = at_most.map_or(usize::MAX, |v| num(self, &v) as usize);
                self.dig_until(&who, &until, (n, by_mana_value), most, exile, &ctx);
            }
            Effect::ShuffleIntoLibrary(s) => {
                let owners = self.look().libraries_of(&s, &ctx);
                self.move_and_remember(self.live(&s, &ctx), |id| Move::new(id, Zone::Library));
                for p in owners {
                    self.shuffle(p);
                }
            }
            Effect::Shuffle(who) => {
                for p in self.look().players(&who, &ctx) {
                    self.shuffle(p);
                }
            }
            Effect::PutOntoBattlefield {
                what,
                tapped,
                yours,
                under,
                attacking,
                transformed,
                counters,
                attached_to,
                gives,
                face_down,
            } => {
                let mut ids = self.live(&what, &ctx);
                let mut who = yours.then_some(ctx.controller);
                if let Some(s) = under {
                    who = self.look().players(&s, &ctx).first().copied();
                    // Nobody is there to control it.
                    if who.is_none() {
                        return;
                    }
                }
                if let Some(looks) = face_down {
                    return self.put_face_down(ids, who, tapped, looks, &ctx);
                }
                if transformed {
                    // Other cards stay where they are (rule 701.28f). Flip cards
                    // come back flipped.
                    ids.retain(|id| {
                        let card = self.objects[id].card;
                        let back = || self.db.is_double_faced(card) && self.db.card(card.on_side(1)).is_permanent();
                        self.db.card(card).layout == Layout::Flip || back()
                    });
                }
                let (enters, gives) = apart_entering(self.settled(gives, &ctx));
                let gives = (!gives.is_empty()).then_some((gives, Duration::Forever));
                let how = Arrival {
                    tapped,
                    with: (!enters.is_empty()).then_some((enters, ctx.source)),
                    gives: gives.into_iter().collect(),
                    counters: counters.iter().map(|(k, v)| (k.clone(), num(self, v))).collect(),
                    side: transformed.into(),
                    paid: if transformed { ctx.paid.clone() } else { vec![] },
                    ..Arrival::new(ctx.source, ctx.controller)
                };
                if let Some(to) = attached_to {
                    let hosts = self.on_battlefield(&to, &ctx);
                    let host = hosts.first().copied().map(Target::Object);
                    let player = || self.look().players(&to, &ctx).first().copied().map(Target::Player);
                    let host = host.or_else(player);
                    return self.put_attached(ids, who, host, hosts, &how);
                }
                let how = Arrival {
                    attacks: self.what_it_attacks(&attacking, &ctx),
                    ..how
                };
                self.put_onto_battlefield(ids, who, &how);
            }
            Effect::Meld {
                what,
                into,
                tapped,
                attacking,
            } => {
                let attacks = self.what_it_attacks(&attacking, &ctx);
                self.meld(self.live(&what, &ctx), &into, tapped, attacks, &ctx);
            }
            Effect::Transform(s) => {
                let ids = self.on_battlefield(&s, &ctx);
                let turn = |g: &mut Game, id: ObjectId| {
                    // Day and night are the only things that turn these over
                    // (rules 702.145b, 702.145e).
                    let mut kept = [Keyword::Daybound, Keyword::Nightbound].iter();
                    // Not if it did so since the ability went on the stack, or
                    // since a delayed trigger was set up (rule 701.27g).
                    let new = ctx.source != id || g.objects[&id].turned < ctx.made.unwrap_or(ctx.item);
                    if new && !kept.any(|k| g.cache[&id].has(k)) {
                        g.transform(id);
                    }
                };
                self.changing(&ids, |o| o.turned, |g| ids.iter().for_each(|id| turn(g, *id)));
            }
            Effect::Tap(s) => {
                let ids = self.on_battlefield(&s, &ctx);
                self.changing(&ids, |o| o.tapped, |g| ids.iter().for_each(|id| g.tap(*id)));
            }
            Effect::Untap(s) => {
                let ids = self.on_battlefield(&s, &ctx);
                self.changing(&ids, |o| o.tapped, |g| ids.iter().for_each(|id| g.untap(*id)));
            }
            Effect::JoinAttack { what, attacking, who } => {
                let to = self.what_it_attacks(&attacking, &ctx);
                let by = who.and_then(|s| self.look().players(&s, &ctx).first().copied());
                for id in self.on_battlefield(&what, &ctx) {
                    self.attacks_now(id, &to, by.unwrap_or(self.active));
                }
            }
            Effect::RemoveFromCombat(s) => {
                let ids = self.on_battlefield(&s, &ctx);
                ids.into_iter().for_each(|id| self.stop_fighting(id));
            }
            Effect::StopBlocking(s) => {
                let ids = self.on_battlefield(&s, &ctx);
                ids.into_iter().for_each(|id| self.stop_blocking(id));
            }
            Effect::SwapBlocks(s) => {
                let ids = self.on_battlefield(&s, &ctx);
                if let [a, b] = ids[..] {
                    self.swap_blocks(a, b);
                }
            }
            Effect::NoLongerGoaded(s) => {
                let ids = self.on_battlefield(&s, &ctx);
                let goads = |m: &Modification| matches!(m, Modification::Combat(CombatRule::Goaded));
                for f in self.floating.iter_mut().filter(|f| f.gives.iter().any(goads)) {
                    f.objects.retain(|id| !ids.contains(id));
                }
                self.dirty = true;
            }
            Effect::BlocksNow { what, whom } => {
                let (what, whom) = (self.on_battlefield(&what, &ctx), self.on_battlefield(&whom, &ctx));
                if let (Some(blocker), Some(attacker)) = (what.first(), whom.first()) {
                    self.blocks_now(*blocker, *attacker);
                }
            }
            Effect::StaysTapped(s) => {
                for id in self.on_battlefield(&s, &ctx) {
                    let o = self.objects.get_mut(&id).unwrap();
                    o.stays_tapped = o.stays_tapped.max(1);
                }
            }
            Effect::StaysTappedFor { what, times } => {
                let times = self.look().value(&times, &ctx).max(0) as u32;
                for id in self.on_battlefield(&what, &ctx) {
                    let o = self.objects.get_mut(&id).unwrap();
                    o.stays_tapped = o.stays_tapped.max(times);
                }
            }
            Effect::KeepTapped { who, what, everyones } => {
                for p in self.look().players(&who, &ctx) {
                    self.players[p.0 as usize].keeps_tapped.push(KeepsTapped {
                        source: ctx.source,
                        what: what.clone(),
                        everyones,
                    });
                }
            }
            Effect::Exert(s) => {
                for id in self.on_battlefield(&s, &ctx) {
                    self.exert(id, ctx.controller);
                }
            }
            Effect::ExileSpell { what, counters } => {
                let counters: Vec<_> = counters.iter().map(|(k, v)| (k.clone(), num(self, v))).collect();
                let gone = self.look().objects(&what, &ctx).into_iter();
                let gone: Vec<_> = gone.filter_map(|id| self.exile_spell(id, counters.clone())).collect();
                self.set_last(gone.into_iter().map(Target::Object).collect());
            }
            Effect::ResumeSpell(s) => {
                let back = self.look().objects(&s, &ctx).into_iter();
                let back: Vec<_> = back.filter_map(|id| self.resume_spell(id)).collect();
                self.set_last(back.into_iter().map(Target::Object).collect());
            }
            Effect::ExileAfter(s) => {
                for id in self.look().objects(&s, &ctx) {
                    if let Some(o) = self.objects.get_mut(&id).filter(|o| o.zone == Zone::Stack) {
                        o.cast.exile_if_buried = true;
                        o.cast.exiler = Some(ctx.source);
                    }
                }
            }
            Effect::BottomAfter(s) => {
                for id in self.look().objects(&s, &ctx) {
                    if let Some(o) = self.objects.get_mut(&id).filter(|o| o.zone == Zone::Stack) {
                        o.cast.bottom_after = true;
                    }
                }
            }
            Effect::ReorderGraveyard(s) => {
                for p in self.look().players(&s, &ctx).into_iter().rev() {
                    self.reorder_graveyard(p);
                }
            }
            Effect::Draw { who, count } => {
                let each = self.amounts(&who, &count, &ctx);
                self.let_them_draw(each, ctx.applied);
            }
            Effect::Discard { who, count, random } => {
                let mut players = self.amounts(&who, &count, &ctx);
                players.retain(|(p, _)| !self.spared(*p, Forced::Discard));
                if random {
                    let mut all = vec![];
                    for (p, n) in players {
                        let mut hand = self.player(p).hand.clone();
                        self.rng.shuffle(&mut hand);
                        hand.truncate(n as usize);
                        all.push((p, hand));
                    }
                    self.discard_and_remember(all);
                    return;
                }
                let each = players.into_iter().map(|(p, n)| {
                    let hand = self.player(p).hand.clone();
                    Pick::new(
                        p,
                        DecisionKind::Discard,
                        hand,
                        n,
                        n,
                        PickThen::Discard(Together::default()),
                    )
                });
                let each = each.collect();
                self.pick_together(each);
            }
            Effect::Mill { who, count } => {
                let mut cards = vec![];
                for (p, n) in self.amounts(&who, &count, &ctx) {
                    let n = self.to_mill(p, n);
                    let library = self.player(p).library.iter().rev();
                    cards.extend(library.filter(|id| !self.is_arriving(**id)).take(n as usize).copied());
                }
                let new = self.move_and_remember(cards, |id| Move::new(id, Zone::Graveyard));
                self.tell_milled(&new);
            }
            Effect::GainLife { who, amount } => {
                self.for_players(self.amounts(&who, &amount, &ctx), |g, p, n| g.gain_life(p, n));
            }
            Effect::LoseLife { who, amount } => {
                let radiation = self
                    .objects
                    .get(&ctx.source)
                    .is_some_and(|o| o.card.front() == builtin::RADIATION);
                if radiation && self.has_rule(ctx.controller, &PlayerRule::GainsLifeFromRadiation) {
                    return self.for_players(self.amounts(&who, &amount, &ctx), |g, p, n| g.gain_life(p, n));
                }
                self.for_players(self.amounts(&who, &amount, &ctx), |g, p, n| g.lose_life(p, n));
            }
            Effect::Choose {
                who,
                what,
                count,
                or_more,
                random,
                adds,
                secret,
            } => self.choose_something(&who, what, (count, or_more), (random, adds, secret), &ctx),
            Effect::RevealChoice(s) => {
                for id in self.look().objects(&s, &ctx) {
                    let Some(o) = self.objects.get_mut(&id) else { continue };
                    let other = o.chosen_as.as_mut().map(|(_, c)| c);
                    for c in o.chosen.iter_mut().chain(other) {
                        Arc::make_mut(c).secret = None;
                    }
                }
            }
            Effect::Enter {
                tapped,
                counters,
                attacking,
                instead,
                attached_to,
            } => {
                let host = attached_to.and_then(|s| self.look().objects(&s, &ctx).first().copied());
                let counters: Vec<_> = counters.into_iter().map(|(k, v)| (k, num(self, &v))).collect();
                let attacks = self.what_it_attacks(&attacking, &ctx);
                if let Some(a) = self.arrival(ctx.source) {
                    a.attacks.extend(attacks);
                    a.tapped |= tapped;
                    a.counters.extend(counters);
                    a.instead = instead.or(a.instead);
                    a.attach = host.map(Target::Object).or(a.attach);
                }
            }
            Effect::AddMana {
                who,
                mana,
                of,
                times,
                mixed,
                rule,
            } => {
                let taps = self
                    .giving
                    .take()
                    .filter(|(id, _)| *id == ctx.source)
                    .map(|(_, taps)| taps);
                for p in self.look().players(&who, &ctx).into_iter().rev() {
                    let ctx = ctx.about(&who, p);
                    let times = num(self, &times);
                    let mut options = self.look().mana_options(&mana, of.as_ref(), &ctx);
                    options.retain(|m| m.total() > 0);
                    if options.is_empty() || times == 0 {
                        continue;
                    }
                    let options = match mixed.then(|| combinations(&options, times)) {
                        None => options.into_iter().map(|m| m.times(times)).collect(),
                        Some(Some(all)) => all,
                        Some(None) => {
                            self.agenda.push(Task::MixMana(Mixing {
                                ctx,
                                who: p,
                                options,
                                left: times,
                                got: ManaPool::default(),
                                taps,
                                rule: rule.clone(),
                            }));
                            continue;
                        }
                    };
                    let options = match taps {
                        Some(taps) => self.yields(p, ctx.source, taps, options),
                        None if self.watches_taps => {
                            let options = self.changed_mana(p, ctx.source, false, options);
                            options.into_iter().map(Yield::plain).collect()
                        }
                        None => options.into_iter().map(Yield::plain).collect(),
                    };
                    self.agenda.push(Task::ChooseMana {
                        ctx,
                        who: p,
                        options,
                        taps: taps == Some(true),
                        rule: rule.clone(),
                    });
                }
            }
            Effect::Counter(s) => {
                let spells = self.look().objects(&s, &ctx);
                let new = spells.iter().flat_map(|id| self.counter(*id, None, &ctx)).collect();
                self.set_last(new);
                // "For each spell countered this way": not what stayed there.
                let stays = |id: &ObjectId| self.stack.iter().any(|i| i.id == *id);
                let gone = spells.iter().copied().filter(|id| !stays(id)).collect();
                self.set_moved(gone);
            }
            Effect::CounterInto { what, zone } => {
                let spells = self.look().objects(&what, &ctx);
                let new = spells
                    .iter()
                    .flat_map(|id| self.counter(*id, Some(zone), &ctx))
                    .collect();
                self.set_last(new);
                self.set_moved(spells);
            }
            Effect::CounterUnlessPays { what, cost } => {
                let Some(known) = self.look().known_costs(&cost.0, &ctx) else {
                    return;
                };
                let cost = Costs(known.into_owned());
                for item in self.look().objects(&what, &ctx) {
                    if let Some(player) = self.stack.iter().find(|i| i.id == item).map(|i| i.controller) {
                        let paying = Paying {
                            ctx: ctx.clone(),
                            then: vec![],
                            otherwise: vec![],
                            save: Some(item),
                            dice: false,
                            together: false,
                        };
                        self.offer_to_pay(player, &cost, paying);
                    }
                }
            }
            Effect::Pay {
                who,
                cost,
                times,
                then,
                otherwise,
            } => {
                let n = num(self, &times) as usize;
                let source = self.look().object(ctx.source);
                let mana = source.and_then(|o| self.db.card(o.face()).cost.as_ref());
                // Without a mana cost it can't be paid (rule 118.6).
                let known = self.look().known_costs(&cost.0, &ctx);
                let Some(cost) = known.and_then(|c| own_cost(&c, mana)).map(Costs) else {
                    for player in self.look().players(&who, &ctx).into_iter().rev() {
                        let ctx = ctx.about(&who, player);
                        self.go_on_with(ctx, player, otherwise.clone());
                    }
                    return;
                };
                let cost = Costs(cost.0.iter().cloned().cycle().take(n * cost.0.len()).collect());
                self.note_agreed(None);
                let players = self.look().players(&who, &ctx);
                let together = players.len() > 1 && !otherwise.is_empty();
                if together {
                    self.agenda.push(Task::Payments(Default::default()));
                }
                for player in players.into_iter().rev() {
                    let paying = Paying {
                        ctx: ctx.about(&who, player),
                        then: then.clone(),
                        otherwise: otherwise.clone(),
                        save: None,
                        dice: false,
                        together,
                    };
                    self.offer_to_pay(player, &cost, paying);
                }
            }
            Effect::GiveControl { what, to, until } => {
                let who = to.map(|s| self.look().players(&s, &ctx));
                let mut each: std::collections::BTreeMap<PlayerId, Vec<ObjectId>> = Default::default();
                let mut changed = vec![];
                for id in self.live(&what, &ctx) {
                    let new = match &who {
                        Some(all) => all.first().copied(),
                        None => self.objects.get(&id).map(|o| o.owner),
                    };
                    let (Some(p), Some(old)) = (new, self.cache.get(&id)) else {
                        continue;
                    };
                    changed.extend((old.controller != p).then_some(Target::Object(id)));
                    each.entry(p).or_default().push(id);
                }
                for (controller, ids) in each {
                    let ctx = EffectCtx {
                        controller,
                        ..ctx.clone()
                    };
                    self.modify(ids, None, vec![Modification::GainControl], until.clone(), &ctx);
                }
                self.set_last(changed);
            }
            Effect::CreateToken { .. } | Effect::CreateCopy { .. } | Effect::CreateTogether(_) => {
                let orders = self.token_order(&e, &ctx);
                self.create_tokens(vec![(orders.unwrap_or_default(), ctx)], vec![]);
            }
            Effect::CopyCards { what, count, into } => {
                let ids = match into {
                    Some(_) => self.look().objects(&what, &ctx),
                    None => self.live(&what, &ctx),
                };
                let n = num(self, &count);
                let made = self.copy_cards(&ids, n, ctx.controller, into);
                self.set_last(made.into_iter().map(Target::Object).collect());
            }
            Effect::CopyNamed(name) => {
                let made = self
                    .db
                    .find(&name)
                    .map(|c| self.copy_card(c, ctx.controller, Zone::Exile));
                self.set_last(made.into_iter().map(Target::Object).collect());
            }
            Effect::Prepare(s) => self.live(&s, &ctx).into_iter().for_each(|id| self.prepare(id)),
            Effect::ChangeDoor { what, how, door } => {
                let ids = self.live(&what, &ctx);
                self.change_doors(ids, how, door, &ctx);
            }
            Effect::Unprepare(s) => self.live(&s, &ctx).into_iter().for_each(|id| self.unprepare(id)),
            Effect::CopySpell {
                who,
                what,
                count,
                new_targets,
                except,
                aimed_at,
            } => {
                let n = num(self, &count);
                let except = self.settled(except, &ctx);
                let mut made = vec![];
                let mut more = vec![];
                for p in self.look().players(&who, &ctx) {
                    let rules = self.look().rules_of(p).map(|r| &r.rule);
                    let extra = rules.filter(|r| **r == PlayerRule::CopiesSpellsOnceMore).count();
                    for id in self.look().objects(&what, &ctx) {
                        if n > 0 && self.look().on_stack(id).is_some_and(|i| i.is_spell()) {
                            more.extend((0..extra).map(|_| (id, p)));
                        }
                        let Some(aims) = &aimed_at else {
                            let copies = (0..n).filter_map(|_| self.copy_on_stack(id, p, &except));
                            made.extend(copies.map(|id| (id, p)));
                            continue;
                        };
                        let look = self.look();
                        let Some(item) = look.on_stack(id) else { continue };
                        let mut aims = look.select(aims, &ctx);
                        aims.retain(|t| look.could_aim_at(item, *t));
                        for t in aims {
                            if let Some(copy) = self.copy_on_stack(id, p, &except) {
                                self.aim_all_at(copy, t);
                                made.push((copy, p));
                            }
                        }
                    }
                }
                let again = more
                    .into_iter()
                    .filter_map(|(id, p)| Some((self.copy_on_stack(id, p, &except)?, p)));
                let again: Vec<_> = again.collect();
                let all = made.iter().chain(&again);
                self.set_last(all.map(|(id, _)| Target::Object(*id)).collect());
                let change = if new_targets { Change::May } else { Change::No };
                let ask = |(id, p), change| Task::NewTargets(Retarget::new(id, p, change, true));
                self.agenda.extend(made.into_iter().map(|c| ask(c, change.clone())));
                self.agenda.extend(again.into_iter().map(|c| ask(c, Change::May)));
            }
            Effect::NewTargets(s) => {
                let ask = |id| Task::NewTargets(Retarget::new(id, ctx.controller, Change::May, false));
                let items = self.look().objects(&s, &ctx);
                self.agenda.extend(items.into_iter().map(ask));
            }
            Effect::ChangeTargets {
                of,
                to,
                only,
                one,
                random,
            } => {
                let look = self.look();
                let items = look.objects(&of, &ctx);
                let mut new = to.as_ref().map(|to| look.select(to, &ctx));
                if let Some(kind) = only {
                    let mut all = new.unwrap_or_else(|| look.everything());
                    all.retain(|t| look.is_kind(&kind, *t, ctx.pov()));
                    new = Some(all);
                }
                let change = match random {
                    true => Change::Random(new),
                    false if one => Change::One(new),
                    false => Change::Must(new),
                };
                let ask = |id| Task::NewTargets(Retarget::new(id, ctx.controller, change.clone(), false));
                self.agenda.extend(items.into_iter().map(ask));
            }
            Effect::ExchangeControl(all) => self.exchange_control(&all, &ctx),
            Effect::ChangeText {
                what,
                words,
                to,
                not,
                until,
            } => self.change_text(&what, words, (to, not), until, &ctx),
            Effect::ExchangeText { what, until } => self.exchange_text(&what, until, &ctx),
            Effect::ExchangePower { what, until } => {
                let mut ids: Vec<ObjectId> = what.iter().flat_map(|s| self.on_battlefield(s, &ctx)).collect();
                ids.dedup();
                if let [a, b] = ids[..] {
                    let power = |id: ObjectId| self.cache.get(&id).map_or(0, |c| c.pow());
                    for (id, n) in [(a, power(b)), (b, power(a))] {
                        let gives = vec![Modification::SetPt(Some(Value::N(n)), None)];
                        self.modify(vec![id], None, gives, until.clone(), &ctx);
                    }
                }
            }
            Effect::Cast {
                who,
                what,
                free,
                cost,
                by,
                spell,
                count,
                total_mana_value,
                must,
                play,
                rest,
                exile_after,
                transformed,
                masked,
                any_mana,
                plus,
            } => {
                let mut objects = self.live(&what, &ctx);
                if masked {
                    objects.retain(|id| {
                        let card = self.objects[id].card.front();
                        let cost = self.db.card(card).cost.as_ref();
                        self.db.card(card).is(CardType::Creature)
                            && cost.is_some_and(|c| crate::mana::could_pay(c, &ctx.cast.spent, ctx.x))
                    });
                }
                // The madness cost can be the mana cost of the card itself.
                let mana = self
                    .objects
                    .get(&ctx.source)
                    .and_then(|o| self.db.card(o.card).cost.as_ref());
                let known = cost.map(|c| self.look().known_costs(&c.0, &ctx).map(|c| Costs(c.into_owned())));
                let cost = match known {
                    Some(None) => return,
                    Some(known) => known,
                    None => None,
                };
                let cost = match cost {
                    Some(c) => match own_cost(&c.0, mana) {
                        Some(c) => Some(Costs(c)),
                        None => return,
                    },
                    None => None,
                };
                let left = count.map_or(u32::MAX, |c| num(self, &c));
                let total = total_mana_value.map(|v| num(self, &v));
                for player in self.look().players(&who, &ctx).into_iter().rev() {
                    self.agenda.push(Task::MayCast(Box::new(Offer {
                        player,
                        ctx: ctx.clone(),
                        objects: objects.clone(),
                        free: free && cost.is_none(),
                        cost: cost.clone(),
                        by: by.clone(),
                        spell: spell.clone(),
                        left,
                        total,
                        must,
                        play,
                        rest,
                        exile_after,
                        transformed,
                        masked,
                        any_mana,
                        plus: plus.clone(),
                        cast: vec![],
                    })));
                }
            }
            Effect::MayPlay {
                what,
                who,
                until,
                free,
                cost,
                plus,
                by,
                later,
                at_sorcery_speed,
                only_cast,
                spell,
                any_mana,
                exile_after,
                bottom_after,
                gives,
                count,
                condition,
            } => {
                let until = self.settled_until(until, &ctx);
                let begins = self.begins(&until, &ctx);
                let most = count.map(|n| num(self, &n));
                let offer = most.map(|n| (self.tick(), n));
                if until == Duration::UntilAnother && !self.live(&what, &ctx).is_empty() {
                    let old = |x: &Permission| x.source == ctx.source && x.until == until;
                    self.permissions.retain(|x| !old(x));
                }
                for object in self.live(&what, &ctx).into_iter().filter(|_| begins) {
                    for player in self.look().players(&who, &ctx) {
                        self.permissions.push(Permission {
                            object,
                            player,
                            free,
                            cost: cost.clone(),
                            plus: plus.clone(),
                            by: by.clone(),
                            side: None,
                            later,
                            at_sorcery_speed,
                            only_cast,
                            spell: spell.clone(),
                            any_mana,
                            until: until.clone(),
                            source: ctx.source,
                            exile_after,
                            bottom_after,
                            gives: gives.clone(),
                            offer,
                            condition: condition.clone(),
                            since: self.turn,
                        });
                    }
                }
            }
            Effect::WhenYouDo(_) if !ctx.did => {}
            Effect::WhenYouDo(body) => {
                let ability = Arc::new(Ability::from(Triggered::new(Trigger::WhenYouDo, body)));
                let ctx = EffectCtx {
                    targets: vec![],
                    divided: vec![],
                    ..ctx
                };
                self.waiting.push(Waiting::new(ctx.controller, ability, ctx));
            }
            Effect::Poison { who, count } => {
                for (p, n) in self.amounts(&who, &count, &ctx) {
                    self.give_counters(p, counters::POISON, n, ctx.controller);
                }
            }
            Effect::GetCounters { who, kind, count } => {
                for (p, n) in self.amounts(&who, &count, &ctx) {
                    self.give_counters(p, &kind, n, ctx.controller);
                }
            }
            Effect::LoseCounters { who, kind, count } => {
                let n = count.map_or(u32::MAX, |c| num(self, &c));
                for p in self.look().players(&who, &ctx) {
                    let there: Vec<String> = self.player(p).counters.keys().cloned().collect();
                    for kind in kind.as_ref().map_or(there, |k| vec![k.clone()]) {
                        self.take_counters(p, &kind, n);
                    }
                }
            }
            Effect::FlipCoins { who, coins } => self.flip_coins(who, coins, ctx),
            Effect::RollDice { who, dice } => self.roll_dice(who, dice, ctx),
            Effect::SetCopiable(gives) => {
                let gives = self.settled(gives, &ctx);
                self.set_copiable(ctx.source, gives);
            }
            Effect::ExtraDie(who) => {
                for p in self.look().players(&who, &ctx) {
                    self.players[p.0 as usize].extra_dice.push(ctx.controller);
                }
            }
            Effect::RerollStored(what) => {
                for on in self.look().objects(&what, &ctx).into_iter().rev() {
                    self.agenda.push(Task::Rerolling(Rerolling {
                        player: ctx.controller,
                        on,
                        picked: vec![],
                    }));
                }
            }
            Effect::OpenAttraction { who, count } => {
                let n = num(self, &count) as usize;
                let who = self.look().players(&who, &ctx);
                let all = who.iter().rev().flat_map(|p| std::iter::repeat_n(*p, n));
                self.agenda.extend(all.map(Task::OpenAttraction));
            }
            Effect::PutSticker(e) => self.put_stickers(&e, &ctx),
            Effect::NoteObjects(s) => {
                let ids = self.look().objects(&s, &ctx);
                if let Some(o) = self.objects.get_mut(&ctx.source) {
                    o.noted.extend(ids);
                    self.dirty = true;
                }
            }
            Effect::ExiledWith { what, with } => {
                let by = self.look().objects(&with, &ctx).first().copied();
                for id in self.live(&what, &ctx) {
                    if let Some(o) = self.objects.get_mut(&id).filter(|o| o.zone == Zone::Exile) {
                        o.exiled_by = by;
                    }
                }
            }
            Effect::Proliferate => self.begin_to_proliferate(ctx.controller),
            Effect::Pick(how) => self.begin_to_pick(how, &ctx),
            Effect::Piles([one, other]) => {
                let look = self.look();
                let (one, other) = (look.objects(&one, &ctx), look.objects(&other, &ctx));
                self.set_last(crate::picking::targets(&one));
                self.set_rest(crate::picking::targets(&other));
            }
            Effect::ChoosePile { who, face_down } => self.choose_pile(&who, face_down, &ctx),
            Effect::LookAt(s) => self.look_at(&s, &ctx),
            Effect::Reveal(s) => self.reveal_all(&s, &ctx),
            Effect::DiscardCards(s) => self.discard_cards(&s, &ctx),
            Effect::MoveCounters {
                from,
                to,
                kind,
                count,
                up_to,
            } => {
                let mut from = self.on_battlefield(&from, &ctx);
                let to = self.on_battlefield(&to, &ctx).first().copied();
                from.retain(|id| to.is_some_and(|to| to != *id));
                let any = kind.is_none();
                let kind = kind.and_then(|k| ctx.counter_kind(k));
                if kind.is_none() && !any {
                    return;
                }
                let count = count.map(|c| num(self, &c));
                self.take_from_permanents(from, to, kind.as_ref(), count, up_to, &ctx);
            }
            Effect::DoubleCounters { on, kind } => {
                for p in self.look().players(&on, &ctx) {
                    let there = self.player(p).counters.clone();
                    let those = there
                        .into_iter()
                        .filter(|(k, _)| kind.as_ref().is_none_or(|kind| kind == k));
                    those.for_each(|(k, n)| self.give_counters(p, &k, n, ctx.controller));
                }
                for id in self.on_battlefield(&on, &ctx) {
                    let there = self.objects[&id].counters.clone();
                    for (k, n) in there
                        .into_iter()
                        .filter(|(k, _)| kind.as_ref().is_none_or(|kind| kind == k))
                    {
                        self.add_counters(id, &k, n, ctx.controller);
                    }
                }
            }
            Effect::BecomeCopy {
                what,
                of,
                except,
                until,
            } => {
                let what = self.on_battlefield(&what, &ctx);
                let of = self.look().objects(&of, &ctx).first().copied();
                let except = self.settled(except, &ctx);
                let copied = of.and_then(|id| self.copy_of(id, except, false));
                match (copied, self.arrival(ctx.source)) {
                    // As it enters: nobody has seen it as anything else.
                    (copied @ Some(_), Some(a)) if what.is_empty() => a.copies = copied,
                    (Some(copied), _) => self.become_copy(what, copied, until, &ctx),
                    (None, _) => {}
                }
            }
            Effect::TurnFaceUp(s) => {
                let mut all = self.live(&s, &ctx);
                all.retain(|id| matches!(self.objects[id].zone, Zone::Exile | Zone::Command));
                all.extend(self.on_battlefield(&s, &ctx));
                let turn = |g: &mut Game| all.iter().for_each(|id| g.turn_up_by_effect(*id, &ctx));
                self.changing(&all, |o| o.face_down.is_some(), turn);
            }
            Effect::TurnFaceDown(s) => self.turn_these_down(&s, vec![], &ctx),
            Effect::TurnFaceDownAs { what, looks } => self.turn_these_down(&what, looks, &ctx),
            Effect::ShufflePile(s) => {
                let cards = self.live(&s, &ctx);
                self.shuffle_pile(&cards);
            }
            Effect::Manifest {
                what,
                who,
                cloak,
                tapped,
            } => {
                let how = if cloak { FaceDown::Cloak } else { FaceDown::Manifest };
                let cards = self.live(&what, &ctx);
                let who = who.and_then(|s| self.look().players(&s, &ctx).first().copied());
                let new = self.manifest(cards, who.unwrap_or(ctx.controller), how, tapped);
                self.set_last(new);
            }
            Effect::ManifestDread => self.manifest_dread(ctx.controller),
            Effect::ExileFaceDown {
                what,
                seen_by,
                by_controller,
            } => {
                let seen_by = seen_by.map_or(vec![], |s| self.look().players(&s, &ctx));
                let cards = self.live(&what, &ctx);
                self.move_and_remember(cards, |id| Move {
                    face_down: Some(FaceDown::Exiled),
                    seen_by: seen_by.clone(),
                    seen_with: by_controller,
                    by: Some(ctx.source),
                    ..Move::new(id, Zone::Exile)
                });
            }
            Effect::Later {
                when,
                effects,
                until,
                every,
                one_or_more,
                condition,
                targets,
                unless,
            } => {
                let until = self.settled_until(until, &ctx);
                let unless = unless.and_then(|u| Some((*self.look().players(&u.who, &ctx).first()?, u.cost)));
                let body = Body {
                    effects,
                    targets,
                    ..Body::default()
                };
                let trigger = Triggered {
                    condition,
                    one_or_more,
                    ..Triggered::new(when, body)
                };
                let made = Some(self.new_id());
                self.delayed.push(Delayed {
                    waiting: Waiting::new(
                        ctx.controller,
                        Arc::new(Ability::from(trigger)),
                        EffectCtx { made, ..ctx },
                    ),
                    until,
                    since: self.turn,
                    every,
                    unless,
                });
            }
            Effect::ForEachKind { on, those, effects } => {
                let kinds = self.counter_kinds(&on, &ctx).into_iter().map(|k| (k, None));
                let new = ctx.kinds.iter().filter(|_| those);
                let kinds: Vec<(String, Option<u32>)> = kinds.chain(new.map(|(k, n)| (k.clone(), Some(*n)))).collect();
                for (kind, n) in kinds.into_iter().rev() {
                    let mut ctx = ctx.clone();
                    ctx.amount = n.map_or(ctx.amount, |n| n as i32);
                    Arc::make_mut(ctx.chosen.get_or_insert_default()).words = vec![kind];
                    let queue = effects.clone().into();
                    self.agenda.push(Task::Effects { ctx, queue });
                }
            }
            Effect::PutCounters { on, kind, count } => {
                let Some(kind) = ctx.counter_kind(kind) else { return };
                let players = self.look().players(&on, &ctx).into_iter().map(Target::Player).collect();
                for (t, n) in self.each_amount(&count, players, &ctx) {
                    self.give_counters(t.player().unwrap(), &kind, n, ctx.controller);
                }
                let on = objs(self.with_counters(&on, &ctx).into_iter().map(Some).collect());
                let mut done = vec![];
                for (t, n) in self.each_amount(&count, on, &ctx) {
                    done.push((t, self.counters_put(t.object().unwrap(), &kind, n, ctx.controller)));
                }
                self.set_done(done);
            }
            Effect::RemoveCounters {
                from,
                kind,
                count,
                up_to,
            } => {
                let any = kind.is_none();
                let kind = kind.and_then(|k| ctx.counter_kind(k));
                if kind.is_none() && !any {
                    return;
                }
                let n = num(self, &count);
                let from = self.with_counters(&from, &ctx);
                self.take_from_permanents(from, None, kind.as_ref(), Some(n), up_to, &ctx);
            }
            Effect::RemoveAllCounters { from, kind } => {
                let from = self.with_counters(&from, &ctx);
                self.take_from_permanents(from, None, kind.as_ref(), None, false, &ctx);
            }
            Effect::PutCountersOf { of, on } => {
                let look = self.look();
                let of = look.objects(&of, &ctx).first().and_then(|id| look.object(*id));
                let counters = of.map(|o| o.counters.clone()).unwrap_or_default();
                for id in self.on_battlefield(&on, &ctx) {
                    for (kind, n) in &counters {
                        self.add_counters(id, kind, *n, ctx.controller);
                    }
                }
            }
            Effect::CountersDivided { targets, kind } => {
                // Shares of targets that became illegal are lost (rule 608.2b).
                let legal = ctx.targets.get(targets).cloned().unwrap_or_default();
                let mut done = vec![];
                for (t, n) in ctx.divided.get(targets).cloned().unwrap_or_default() {
                    if let (Target::Object(id), true) = (t, legal.contains(&t)) {
                        done.push((t, self.counters_put(id, &kind, n, ctx.controller)));
                    }
                }
                self.set_done(done);
            }
            Effect::DistributeCounters { among, kind, count } => {
                let left = num(self, &count);
                let open = self.with_counters(&among, &ctx);
                self.share_out(Sharing::new(ctx.controller, Share::Counters(kind), left, open), None);
            }
            Effect::DamageShared {
                from,
                amount,
                among,
                by,
            } => {
                let look = self.look();
                let (by, from) = (look.players(&by, &ctx), look.objects(&from, &ctx));
                let n = num(self, &amount);
                let open = self.live(&among, &ctx);
                if let (Some(by), Some(from), true) = (by.first(), from.first(), n > 0) {
                    self.share_out(Sharing::new(*by, Share::Damage(*from), n, open), None);
                }
            }
            Effect::Modify { what, gives, until } => {
                if what == Sel::This && self.is_arriving(ctx.source) {
                    let gives = self.settled(gives, &ctx);
                    self.arrival(ctx.source).unwrap().gives.push((gives, until));
                    return;
                }
                // Also cards in the graveyard and the like, and spells.
                let mut objects = self.live(&what, &ctx);
                if gives
                    .iter()
                    .any(|m| matches!(m, Modification::Mark(w) if w == "suspected"))
                {
                    // What is suspected doesn't become it again (rule 701.60d).
                    objects.retain(|id| {
                        let c = &self.cache[id];
                        !c.restricted(Restriction::CantBecomeSuspected) && !c.marks.contains("suspected")
                    });
                }
                if gives.contains(&Modification::Rule(Restriction::CantPhaseIn)) {
                    let away = self.look().objects(&what, &ctx);
                    objects.extend(away.into_iter().filter(|id| self.is_phased_out(*id)));
                }
                // Restrictions on a whole group are a separate, open-ended part (rule 611.2c).
                let group = match what {
                    Sel::Each(f) => Some(self.look().settled_filter(&f, ctx.pov())),
                    _ => None,
                };
                let marks: Vec<String> = (gives.iter())
                    .filter_map(|g| match g {
                        Modification::Mark(word) => Some(word.clone()),
                        _ => None,
                    })
                    .collect();
                let has = |g: &Game, id: &ObjectId, w: &String| g.cache.get(id).is_some_and(|c| c.marks.contains(w));
                let new = marks
                    .iter()
                    .flat_map(|w| objects.iter().map(move |id| (*id, w.clone())));
                let mut new: Vec<(ObjectId, String)> = new.filter(|(id, w)| !has(self, id, w)).collect();
                self.modify(objects, group, gives, until, &ctx);
                if !new.is_empty() {
                    self.refresh();
                    new.retain(|(id, w)| has(self, id, w));
                    for (object, word) in new {
                        self.emit(Event::Marked { object, word });
                    }
                }
            }
            Effect::Unmark { what, word } => {
                let objects = self.live(&what, &ctx);
                self.floating.retain_mut(|e| {
                    if !e.gives.contains(&Modification::Mark(word.clone())) {
                        return true;
                    }
                    e.objects.retain(|id| !objects.contains(id));
                    !e.objects.is_empty()
                });
                self.dirty = true;
            }
            Effect::DoubleX(s) => {
                for id in self.look().objects(&s, &ctx) {
                    if let Some(item) = self.stack.iter_mut().find(|i| i.id == id) {
                        item.ctx.x *= 2;
                        item.ctx.cast.x *= 2;
                    }
                    if let Some(o) = self.objects.get_mut(&id) {
                        o.cast.x *= 2;
                    }
                }
                self.dirty = true;
            }
            Effect::Reselect { what, players, to } => {
                let ids = self.live(&what, &ctx);
                match to {
                    Some(to) => {
                        if let [p] = self.look().players(&to, &ctx)[..] {
                            ids.into_iter()
                                .for_each(|id| self.attack_instead(id, Target::Player(p)));
                        }
                    }
                    None => self.reselect(ctx.controller, ids, players, None),
                }
            }
            Effect::NoteCopy(s) => {
                let of = self.live(&s, &ctx);
                if let Some(copied) = of.first().and_then(|id| self.copy_of(*id, vec![], false)) {
                    self.note_copy(&ctx, copied);
                }
            }
            Effect::MultiplyPt {
                what,
                power,
                toughness,
                times,
                until,
            } => {
                let more = self.look().value(&times, &ctx) - 1;
                let objects = self.live(&what, &ctx);
                // All of them at once: what each has now (rule 701.10c).
                let now = objects
                    .into_iter()
                    .filter_map(|id| self.cache.get(&id).map(|c| (id, c.pow(), c.tough())));
                for (id, p, t) in now.collect::<Vec<_>>() {
                    let part = |on: bool, n: i32| Value::N(if on { n.saturating_mul(more) } else { 0 });
                    let gives = vec![Modification::AddPt(part(power, p), part(toughness, t))];
                    self.modify(vec![id], None, gives, until.clone(), &ctx);
                }
            }
            Effect::Sacrifice {
                who,
                what,
                count,
                any_number,
                among,
            } => {
                let among = among.map(|s| self.look().objects(&s, &ctx));
                let each = self.amounts(&who, &count, &ctx).into_iter().map(|(p, n)| {
                    let (min, max) = if any_number { (0, u32::MAX) } else { (n, n) };
                    // "A creature" means one of the sacrificing player's.
                    let own = ctx.told_by(p);
                    let from = self.controlled_by(p);
                    let is = |id: ObjectId| self.look().matches(id, &what, own.pov());
                    let from = from.filter(|id| is(*id) && self.can_sacrifice(p, *id));
                    let from = from.filter(|id| among.as_ref().is_none_or(|a| a.contains(id)));
                    let from = from.collect();
                    let then = PickThen::Sacrifice(Together::default());
                    Pick::new(p, DecisionKind::Sacrifice, from, min, max, then)
                });
                let each = each.collect();
                self.pick_together(each);
            }
            Effect::SacrificeObjects(s) => {
                // Only a permanent's controller can sacrifice it (rule 701.21a).
                let mine: Vec<ObjectId> = self
                    .on_battlefield(&s, &ctx)
                    .into_iter()
                    .filter(|id| self.cache[id].controller == ctx.controller && self.can_sacrifice(ctx.controller, *id))
                    .collect();
                self.sacrifice(ctx.controller, mine.clone());
                self.set_last(mine.iter().copied().map(Target::Object).collect());
                self.set_moved(mine);
            }
            Effect::ControllerSacrifices(s) => {
                let mut all = self.on_battlefield(&s, &ctx);
                all.retain(|id| self.can_sacrifice(self.cache[id].controller, *id));
                self.begin_batch();
                for id in &all {
                    let player = self.cache[id].controller;
                    self.emit(Event::Sacrificed { player, object: *id });
                }
                self.move_objects(all.iter().map(|id| Move::new(*id, Zone::Graveyard)).collect());
                self.set_last(all.iter().copied().map(Target::Object).collect());
                self.set_moved(all);
            }
            Effect::Search {
                who,
                what,
                to,
                count,
                tapped,
            } => {
                let max = num(self, &count);
                for p in self.look().players(&who, &ctx).into_iter().rev() {
                    let Some(library) = self.search(p, p, ctx.controller) else {
                        self.agenda.push(Task::Shuffle(p));
                        continue;
                    };
                    let look = self.look();
                    let from = (library.into_iter())
                        .filter(|id| look.matches(*id, &what, ctx.pov()))
                        .collect();
                    // Finding nothing is always allowed for cards with a quality (rule 701.23b).
                    let min = if what == Filter::Any { max } else { 0 };
                    let then = PickThen::Found { to, tapped };
                    let pick = Pick::new(p, DecisionKind::Search, from, min, max, then);
                    let offers = self.cast_while_searching(p);
                    self.agenda.push(Task::Pick(pick));
                    self.agenda.extend(offers);
                }
            }
            Effect::Scry(n) | Effect::Surveil(n) if num(self, &n) == 0 => {}
            Effect::Scry(ref n) => self.scry(ctx.controller, num(self, n), false),
            Effect::Surveil(ref n) => self.scry(ctx.controller, num(self, n), true),
            Effect::TheyScry { who, count, surveil } => {
                let players = self.look().players(&who, &ctx);
                if let [p] = players[..] {
                    return self.scry(p, self.look().value(&count, &ctx.about(&who, p)).max(0) as u32, surveil);
                }
                for p in players.into_iter().rev() {
                    let one = Effect::TheyScry {
                        who: Sel::ThatPlayer,
                        count: count.clone(),
                        surveil,
                    };
                    let mut ctx = ctx.clone();
                    ctx.that_player = Some(p);
                    let queue = vec![one].into();
                    self.agenda.push(Task::Effects { ctx, queue });
                }
            }
            Effect::BecomeBlocked(s) => {
                let all = self.on_battlefield(&s, &ctx);
                self.become_blocked(&all, None);
            }
            Effect::Fight(a, b) => {
                let (a, b) = (self.on_battlefield(&a, &ctx), self.on_battlefield(&b, &ctx));
                if let (Some(&a), Some(&b)) = (a.first(), b.first()) {
                    self.fight(&[(a, b)]);
                }
            }
            Effect::FightEach { each, different } => {
                let a = self.on_battlefield(&each, &ctx);
                let b = self.on_battlefield(&different, &ctx);
                let pairs: Vec<_> = a.into_iter().zip(b).collect();
                self.fight(&pairs);
            }
            Effect::Encode { what, on } => {
                let on = self.on_battlefield(&on, &ctx).first().copied();
                for id in self.live(&what, &ctx) {
                    self.objects.get_mut(&id).unwrap().attached_to = on;
                    self.dirty = true;
                }
            }
            Effect::Attach { what, to } => {
                let a = self.on_battlefield(&what, &ctx);
                let player = self.look().players(&to, &ctx).first().copied();
                // Some Auras enchant a card in a graveyard.
                let there = |id: &ObjectId| {
                    let zone = self.objects.get(id).map(|o| o.zone);
                    self.cache.contains_key(id) || zone == Some(Zone::Graveyard)
                };
                let to = self.look().objects(&to, &ctx).into_iter().find(there);
                let attach = |g: &mut Game| match (to, player) {
                    (Some(to), _) => a.iter().for_each(|a| g.attach(*a, to)),
                    (None, Some(p)) => a.iter().for_each(|a| g.attach_to_player(*a, p)),
                    _ => {}
                };
                self.changing(&a, |o| (o.attached_to, o.on_player), attach);
            }
            Effect::Pair { what, with } => {
                let (a, b) = (self.on_battlefield(&what, &ctx), self.on_battlefield(&with, &ctx));
                if let (Some(a), Some(b)) = (a.first(), b.first()) {
                    self.pair(*a, *b, ctx.controller);
                }
            }
            Effect::Unattach(s) => {
                for id in self.on_battlefield(&s, &ctx) {
                    self.unattach(id);
                }
            }
            Effect::May {
                who,
                effects,
                otherwise,
                villainous,
            } => {
                self.note_agreed(None);
                for player in self.look().players(&who, &ctx).into_iter().rev() {
                    let again = self.look().rules_of(player);
                    let again = again.filter(|r| villainous && r.rule == PlayerRule::FacesChoicesAgain);
                    let times = 1 + again.count();
                    let ask = Task::May {
                        player,
                        ctx: ctx.about(&who, player),
                        yes: effects.clone(),
                        no: otherwise.clone(),
                        villainous,
                    };
                    self.agenda.extend(std::iter::repeat_n(ask, times));
                }
            }
            Effect::If {
                condition,
                then,
                otherwise,
            } => {
                let yes = self.look().condition(&condition, &ctx);
                self.insert_effects(if yes { then } else { otherwise });
            }
            Effect::Does {
                what,
                who: None,
                word,
                to,
                ..
            } => {
                let to = to.and_then(|s| self.look().objects(&s, &ctx).first().copied());
                // What is gone did it all the same (rules 701.44b, 701.50f).
                let mut ids = self.look().objects(&what, &ctx);
                ids.retain(|id| !self.objects.contains_key(id) && self.lki.contains_key(id));
                let moved = self.with_counters(&what, &ctx);
                ids.retain(|id| self.lki[id].became.is_none_or(|new| !moved.contains(&new)));
                for object in moved.into_iter().chain(ids) {
                    let word = word.clone();
                    self.emit(Event::Did { object, word, to });
                }
            }
            Effect::Does {
                what,
                who: Some(who),
                word,
                amount,
                to: _,
            } => {
                let amount = amount.map_or(0, |v| num(self, &v));
                let object = self.look().objects(&what, &ctx).first().copied();
                for player in self.look().players(&who, &ctx) {
                    self.emit(Event::PlayerDid {
                        player,
                        word: word.clone(),
                        object,
                        amount,
                    });
                }
            }
            Effect::Action(a) => {
                let look = self.look();
                let a = a.settled(|v| look.value(v, &ctx), |s| look.select(s, &ctx));
                let changes: Vec<(ObjectId, PlayerId, ActionChange)> = (self.acting())
                    .flat_map(|(id, c)| c.abilities.iter().map(move |x| (id, c.controller, x)))
                    .filter_map(|(id, you, x)| match &**x {
                        Ability::ChangeAction(change) if change.action == a.name => Some((id, you, change.clone())),
                        _ => None,
                    })
                    .collect();
                if changes.is_empty() {
                    return self.insert_effects(a.effects().to_vec());
                }
                // One after the other, each of them with what changes for it.
                for by in a.by().into_iter().rev() {
                    let look = self.look();
                    let fits = |(id, you, x): &&(ObjectId, PlayerId, ActionChange)| {
                        look.matches(by, &x.what, Pov::new(*you, *id))
                    };
                    let for_it: Vec<_> = changes.iter().filter(fits).cloned().collect();
                    // Twice as often with each of those that say "again".
                    let times = for_it.iter().fold(1, |n, (_, _, x)| n * (1 + x.more));
                    let once = a.only_by(by).effects().to_vec();
                    let queue = (0..times).flat_map(|_| once.clone()).collect();
                    let now = ctx.clone();
                    self.agenda.push(Task::Effects { ctx: now, queue });
                    for (id, you, x) in for_it.into_iter().rev().filter(|(_, _, x)| !x.first.is_empty()) {
                        let ctx = EffectCtx {
                            that: Some(by),
                            last: ctx.last.clone(),
                            dug: ctx.dug.clone(),
                            ..EffectCtx::new(id, you)
                        };
                        let queue = x.first.into();
                        self.agenda.push(Task::Effects { ctx, queue });
                    }
                }
            }
            Effect::ForEach {
                of,
                in_chosen_order: true,
                effects,
                ..
            } => {
                let ids = self.look().objects(&of, &ctx);
                self.do_next(Box::new(OneByOne { ids, ctx, effects }));
            }
            Effect::ForEach {
                of,
                in_your_order: true,
                effects,
                ..
            } => {
                let left = self.look().select(&of, &ctx);
                self.agenda
                    .push(Task::InYourOrder(Box::new(InYourOrder { left, ctx, effects })));
            }
            Effect::ForEach {
                of, effects, as_them, ..
            } => {
                let about = |t: Target| {
                    let mut ctx = ctx.clone();
                    match t {
                        Target::Object(id) => ctx.that = Some(id),
                        Target::Player(p) => {
                            ctx.that_player = Some(p);
                            ctx.each = true;
                            if as_them {
                                ctx.controller = p;
                            }
                        }
                    }
                    ctx
                };
                let mut all = self.look().select(&of, &ctx);
                if !says_who_begins(&of) {
                    let order = self.apnap();
                    all.sort_by_key(|t| match t {
                        Target::Player(p) => order.iter().position(|q| q == p).map_or(order.len(), |i| i + 1),
                        Target::Object(_) => 0,
                    });
                }
                let each: Vec<_> = all.into_iter().map(about).collect();
                // Tokens for all of them are created at the same time.
                if let [first @ (Effect::CreateToken { .. } | Effect::CreateCopy { .. } | Effect::CreateTogether(_)), then @ ..] =
                    &effects[..]
                {
                    let group = |ctx: EffectCtx| (self.token_order(first, &ctx).unwrap_or_default(), ctx);
                    let groups = each.into_iter().map(group).collect();
                    return self.create_tokens(groups, then.to_vec());
                }
                for ctx in each.into_iter().rev() {
                    let queue = effects.clone().into();
                    self.agenda.push(Task::Effects { ctx, queue });
                }
            }
            Effect::Vote {
                what,
                choosers,
                secret,
                optional,
            } => {
                let only = choosers.map(|s| self.look().players(&s, &ctx));
                self.begin_voting(what, only, (secret, optional), ctx)
            }
            Effect::Repeat { times, effects } => {
                let again = Some(Arc::new(effects.clone()));
                let ctx = EffectCtx { again, ..ctx.clone() };
                let queue = std::collections::VecDeque::from(effects);
                let one = Task::Effects { ctx, queue };
                let times = num(self, &times) as usize;
                self.agenda.extend(std::iter::repeat_n(one, times));
            }
            Effect::Note(word) => self.note(&ctx, word),
            Effect::TakeMana(who) => {
                let who = self.look().players(&who, &ctx);
                self.take_mana(who, &ctx);
            }
            Effect::NoteMana => {
                let spent = ctx.cast.spent;
                if let Some(o) = self.objects.get_mut(&ctx.source) {
                    o.noted_mana = Some(spent);
                }
            }
            Effect::UseManaOf { who, what } => {
                let players = self.look().players(&who, &ctx);
                for p in players.into_iter().rev() {
                    let look = self.look();
                    let all = self.controlled_by(p).filter(|id| look.matches(*id, &what, ctx.pov()));
                    let all = all.collect();
                    self.agenda.push(Task::UseManaOf(p, all));
                }
            }
            Effect::LoseMana(who) => {
                for p in self.look().players(&who, &ctx) {
                    let lost = self.lose_all_mana(p).total();
                    self.add_up(ctx.item, p, lost);
                }
            }
            Effect::AddUp(n) => {
                let p = ctx.that_player.unwrap_or(ctx.controller);
                let n = num(self, &n);
                self.add_up(ctx.item, p, n);
            }
            Effect::Again => {
                let all = ctx.again.as_ref().map(|a| a.to_vec());
                self.insert_effects(all.unwrap_or_default());
            }
            Effect::PreventDamage { to, amount } => {
                let amount = num(self, &amount);
                let to = self.look().select(&to, &ctx);
                self.prevent_next(to.into_iter().map(|t| (t, amount)).collect(), &ctx);
            }
            Effect::PreventDivided(i) => {
                let legal = ctx.targets.get(i).cloned().unwrap_or_default();
                let mut shares = ctx.divided.get(i).cloned().unwrap_or_default();
                shares.retain(|(t, _)| legal.contains(t));
                self.prevent_next(shares, &ctx);
            }
            Effect::ChangeDamage {
                how,
                until,
                next,
                amount,
            } => {
                if self.lasts(&until, ctx.source, ctx.controller) {
                    let left = amount.map(|v| num(self, &v));
                    let how = Box::new(self.look().settled_damage(*how, &ctx));
                    self.shields.push(Shield {
                        ctx,
                        how,
                        until,
                        since: self.turn,
                        next,
                        left,
                    });
                }
            }
            Effect::Regenerate(s) => {
                for id in self.on_battlefield(&s, &ctx) {
                    self.objects.get_mut(&id).unwrap().regeneration.push(ctx.item);
                }
            }
            Effect::LoseGame(s) => {
                let mut losers: Vec<_> = self
                    .look()
                    .players(&s, &ctx)
                    .into_iter()
                    .filter(|p| !self.has_rule(*p, &PlayerRule::CantLose))
                    .map(|p| (p, LossReason::Effect))
                    .collect();
                let saved = self.saved(&mut losers);
                if !losers.is_empty() {
                    self.lose(&losers);
                }
                self.agenda.extend(saved.into_iter().rev());
            }
            Effect::WinGame if self.has_rule(ctx.controller, &PlayerRule::CantWin) => {}
            Effect::WinGame => {
                // Everyone else loses; that is the same for a free-for-all game.
                let losers: Vec<_> = self
                    .living()
                    .into_iter()
                    .filter(|p| *p != ctx.controller)
                    .map(|p| (p, LossReason::Effect))
                    .collect();
                self.lose(&losers);
            }
            Effect::DrawGame => self.finish(GameResult::Draw),
            Effect::PreventAllCombatDamage => self.prevent_combat_damage = true,
            Effect::ExtraTurn(s) => {
                let turn = |player| ExtraTurn { player, begins: None };
                let all = self.look().players(&s, &ctx).into_iter().map(turn);
                self.extra_turns.extend(all);
            }
            Effect::ExtraTurnWith { who, begins } => {
                let turn = |player| ExtraTurn {
                    player,
                    begins: Some((ctx.about(&who, player), begins.clone().into())),
                };
                let all = self.look().players(&who, &ctx).into_iter().map(turn);
                self.extra_turns.extend(all);
            }
            Effect::ControlPlayer {
                by,
                who,
                during,
                spell,
                extra_turn,
            } => {
                let by = match by {
                    Some(s) => self.look().players(&s, &ctx).first().copied(),
                    None => Some(ctx.controller),
                };
                let items = match spell {
                    _ if during != Reign::Resolving => vec![None],
                    None => vec![Some(ctx.item)],
                    Some(s) => self.look().objects(&s, &ctx).into_iter().map(Some).collect(),
                };
                for of in self.look().players(&who, &ctx) {
                    let Some(by) = by else { continue };
                    self.masteries.extend(items.iter().map(|item| Mastery {
                        of,
                        by,
                        during,
                        active: during == Reign::Resolving,
                        item: *item,
                        extra_turn,
                    }));
                }
            }
            Effect::ReverseTurnOrder => self.backwards = !self.backwards,
            Effect::SkipTurn(s) => {
                for p in self.look().players(&s, &ctx) {
                    self.players[p.0 as usize].skip_turns += 1;
                }
            }
            Effect::SkipStep { who, step, this_turn } => {
                for p in self.look().players(&who, &ctx) {
                    let p = &mut self.players[p.0 as usize];
                    match this_turn {
                        true => p.skips_now.push(step),
                        false => p.skips.push(step),
                    }
                }
            }
            Effect::AsYouUntap(effects) => {
                let p = ctx.controller.0 as usize;
                self.players[p].as_untaps.push((ctx, effects));
            }
            Effect::ExtraPhases(phases) => {
                let first = |p: &Phase| match p {
                    Phase::Beginning => Step::Untap,
                    Phase::Combat => Step::BeginCombat,
                    Phase::Main => Step::PostcombatMain,
                };
                let phases = phases.iter().rev();
                self.extra_phases
                    .extend(phases.map(|p| ExtraPhase::new(first(p), false)));
            }
            Effect::ExtraCombat { after_first: true, .. } if self.first_combat_over => {}
            Effect::ExtraCombat {
                after_second_main: true,
                ..
            } if self.second_main_over => {}
            Effect::ExtraCombat {
                begins,
                only,
                after_first,
                after_second_main,
            } => {
                if after_second_main {
                    self.extra_phases.push(ExtraPhase {
                        after_second_main,
                        ..ExtraPhase::new(Step::PostcombatMain, false)
                    });
                }
                self.extra_phases.push(ExtraPhase {
                    only: only.map(|x| (ctx.clone(), x)),
                    begins: (!begins.is_empty()).then_some((ctx, begins)),
                    after_first,
                    after_second_main,
                    ..ExtraPhase::new(Step::BeginCombat, false)
                })
            }
            Effect::ExtraSteps {
                step,
                count,
                after_phase,
            } => {
                let n = num(self, &count) as usize;
                match after_phase {
                    // A phase with only this step (rule 500.8).
                    true => {
                        let phase = ExtraPhase::new(step, true);
                        self.extra_phases.extend(std::iter::repeat_n(phase, n));
                    }
                    false => self.extra_steps.extend(std::iter::repeat_n(step, n)),
                }
            }
            Effect::End(what) => self.end_now(what, &ctx),
            Effect::RulesFor { until, .. } if !self.begins(&until, &ctx) => {}
            Effect::RulesFor { who, rules, until } => {
                let rules: Vec<_> = rules.iter().map(|r| self.look().settled_rule(r, &ctx)).collect();
                let acts = |r: &PlayerRule| matches!(r, PlayerRule::InsteadOfDraw(_) | PlayerRule::InsteadOfLosing(_));
                let keep = rules.iter().any(acts).then(|| Arc::new(ctx.clone()));
                let timestamp = self.tick();
                let until = self.settled_until(until, &ctx);
                self.floating.push(FloatingEffect {
                    timestamp,
                    source: ctx.source,
                    controller: ctx.controller,
                    objects: vec![],
                    matching: None,
                    gives: vec![],
                    players: self.look().players(&who, &ctx),
                    rules,
                    ctx: keep,
                    until,
                    since: self.turn,
                });
            }
            Effect::SetLife { who, to } => {
                let look = self.look();
                let to = |p| (p, look.value(&to, &ctx.whose(Target::Player(p))));
                let all: Vec<_> = look.players(&who, &ctx).into_iter().map(to).collect();
                for (p, to) in all {
                    self.set_life(p, to);
                }
            }
            Effect::ExchangeLife(a, b) => {
                let one = |s: &Sel| self.look().players(s, &ctx).first().copied();
                let lost = match (one(&a), one(&b)) {
                    (Some(a), Some(b)) => self.exchange_life(a, b),
                    _ => vec![],
                };
                self.for_players(lost, |_, _, n| n);
            }
            Effect::ExchangeLifeWith { who, what, toughness } => {
                let who = self.look().players(&who, &ctx).first().copied();
                let what = self.live(&what, &ctx).first().copied();
                if let (Some(p), Some(id)) = (who, what) {
                    self.exchange_life_with(p, id, toughness, &ctx);
                }
            }
            Effect::GainTitle { who, title } => {
                let players = self.look().players(&who, &ctx);
                players.into_iter().for_each(|p| self.gain_title(p, title));
            }
            Effect::Venture { who, into } => {
                for player in self.look().players(&who, &ctx).into_iter().rev() {
                    let into = into.clone();
                    self.agenda.push(Task::Venture(Venturing { player, into }));
                }
            }
            Effect::TheRingTempts(s) => {
                let players = self.look().players(&s, &ctx);
                players.into_iter().rev().for_each(|p| self.tempt(p));
            }
            Effect::SpeedUp(s) => {
                let players = self.look().players(&s, &ctx);
                players.into_iter().for_each(|p| self.speed_up(p));
            }
            Effect::SlowDown(s) => {
                let players = self.look().players(&s, &ctx);
                players.into_iter().for_each(|p| self.slow_down(p));
            }
            Effect::SetTime(t) => self.set_time(t),
            Effect::Emblem {
                who,
                abilities,
                text,
                until,
            } => {
                let abilities: Vec<_> = abilities.into_iter().map(|a| self.settled_now(a, &ctx)).collect();
                let chosen = self.look().choices_for(ctx.pov());
                let card = match until {
                    Some(_) => builtin::EFFECT,
                    None => builtin::EMBLEM,
                };
                for p in self.look().players(&who, &ctx) {
                    let id = self.make_emblem(p, card, abilities.clone(), text.clone());
                    let until = until.clone().map(|until| (until, self.turn));
                    let o = self.objects.get_mut(&id).unwrap();
                    (o.chosen, o.passes) = (chosen.clone(), until);
                }
            }
            Effect::Script(name) => {
                let Some(f) = self.db.script(&name).cloned() else {
                    return;
                };
                let effects = f(self, &ctx);
                self.insert_effects(effects);
            }
        }
    }

    /// A continuous effect on these objects. Restrictions apply to everything
    /// that matches `group`, if there is one, also later.
    /// Whether an effect that lasts so long begins at all (rule 611.2b).
    pub(crate) fn begins(&mut self, until: &Duration, ctx: &EffectCtx) -> bool {
        self.refresh();
        self.lasts(until, ctx.source, ctx.controller)
    }

    /// Whose turn it is about is known from now on.
    pub(crate) fn settled_until(&self, until: Duration, ctx: &EffectCtx) -> Duration {
        let these = |s: &Sel| {
            let p = self.look().players(s, ctx).into_iter().map(Target::Player);
            Box::new(Sel::These(p.collect()))
        };
        match until {
            Duration::NextTurnOf(s) => Duration::NextTurnOf(these(&s)),
            Duration::EndOfNextTurnOf(s) => Duration::EndOfNextTurnOf(these(&s)),
            Duration::UntapStepOf(s) => Duration::UntapStepOf(these(&s)),
            Duration::TurnOf(s) => Duration::TurnOf(these(&s)),
            Duration::WhileIt(f) => Duration::WhileIt(self.look().settled_filter(&f, ctx.pov())),
            Duration::While(c) => Duration::While(Box::new(self.settled_condition(*c, ctx))),
            until => until,
        }
    }

    /// "For as long as that creature remains tapped": which one is known from
    /// now on.
    fn settled_condition(&self, c: Condition, ctx: &EffectCtx) -> Condition {
        let all = |v: Vec<Condition>| v.into_iter().map(|c| self.settled_condition(c, ctx)).collect();
        match c {
            Condition::Matches(s, f) if matches!(s, Sel::Target(_) | Sel::That | Sel::Last | Sel::Picked) => {
                Condition::Matches(Sel::These(self.look().select(&s, ctx)), f)
            }
            Condition::TurnOf(s) => {
                let players = self.look().players(&s, ctx).into_iter().map(Target::Player);
                Condition::TurnOf(Sel::These(players.collect()))
            }
            Condition::Not(c) => Condition::Not(Box::new(self.settled_condition(*c, ctx))),
            Condition::All(v) => Condition::All(all(v)),
            Condition::AnyOf(v) => Condition::AnyOf(all(v)),
            c => c,
        }
    }

    pub(crate) fn modify(
        &mut self,
        mut objects: Vec<ObjectId>,
        group: Option<Filter>,
        gives: Vec<Modification>,
        until: Duration,
        ctx: &EffectCtx,
    ) {
        let until = self.settled_until(until, ctx);
        if !self.begins(&until, ctx) {
            return;
        }
        let gives = self.settled(gives, ctx);
        if gives.contains(&Modification::GainControl) {
            objects.retain(|id| {
                let kept = |c: &Arc<Characteristics>| {
                    c.restricted(Restriction::KeepsController) && c.controller != ctx.controller
                };
                !self.cache.get(id).is_some_and(kept)
            });
            for id in &objects {
                self.take_from_stack(*id, ctx.controller);
            }
        }
        // What does not change characteristics is also true for what matches later.
        let open = |g: &Modification| match g {
            Modification::Rule(_)
            | Modification::BlockMore(_)
            | Modification::MoreLoyalty(_)
            | Modification::ManaCostsLife(_)
            | Modification::MoreUses { .. }
            | Modification::BlockedOnlyBy(_)
            | Modification::BlocksOnly(_)
            | Modification::CantBeTargetOf(_)
            | Modification::CantBeAttached(_)
            | Modification::EntersWith(_) => true,
            Modification::Combat(rule) => *rule != CombatRule::Goaded,
            _ => false,
        };
        let (open, fixed): (Vec<_>, Vec<_>) = gives.into_iter().partition(|g| group.is_some() && open(g));
        let timestamp = self.tick();
        let effect = |objects, matching, gives| FloatingEffect {
            timestamp,
            source: ctx.source,
            controller: ctx.controller,
            objects,
            matching,
            gives,
            players: vec![],
            rules: vec![],
            ctx: None,
            until: until.clone(),
            since: self.turn,
        };
        let mut new = vec![];
        if !open.is_empty() {
            new.push(effect(vec![], group, open));
        }
        // What it can't have at this moment it won't have later either (rule 113.11).
        let barred = |id: &ObjectId, g: &Modification| {
            let cant = |k: &Keyword| self.cache.get(id).is_some_and(|c| c.cant_have.contains(k.name()));
            matches!(g, Modification::AddKeyword(k) if cant(k))
        };
        let (some, all): (Vec<_>, Vec<_>) = (objects.into_iter()).partition(|id| fixed.iter().any(|g| barred(id, g)));
        for id in some {
            let rest: Vec<_> = fixed.iter().filter(|g| !barred(&id, g)).cloned().collect();
            if !rest.is_empty() {
                new.push(effect(vec![id], None, rest));
            }
        }
        if !fixed.is_empty() && !all.is_empty() {
            new.push(effect(all, None, fixed));
        }
        self.dirty |= !new.is_empty();
        // "Becomes a 3/3 creature" again and again: only the last one matters.
        let turn = self.turn;
        for n in new.iter().filter(|n| n.gives.iter().all(only_the_last)) {
            self.floating.retain(|f| {
                let now = FloatingEffect {
                    timestamp: n.timestamp,
                    since: turn,
                    ..f.clone()
                };
                (f.since != turn && f.until != Duration::Forever) || now != *n
            });
        }
        self.floating.extend(new);
    }

    pub(crate) fn move_and_remember(
        &mut self,
        ids: Vec<ObjectId>,
        f: impl Fn(ObjectId) -> Move,
    ) -> Vec<Option<ObjectId>> {
        // Spells leave the stack as items too.
        for id in &ids {
            if self.stack.iter().any(|i| i.is_spell() && i.id == *id) {
                self.off_stack(*id);
            }
        }
        let new = self.move_objects(ids.iter().copied().map(f).collect());
        self.set_last(objs(new.clone()));
        self.follow_the_chosen(&ids, &new);
        self.set_moved(ids);
        new
    }

    /// How many cards they mill instead of `n`, in the order that leads to the
    /// fewest (rule 616.1).
    pub(crate) fn to_mill(&self, p: PlayerId, n: u32) -> u32 {
        let changes = self.look().rules_of(p).filter_map(|r| match r.rule {
            PlayerRule::ChangeMill { times, plus } => Some((times, plus)),
            _ => None,
        });
        let add = |(t, p): (u32, u32), (times, plus): (u32, u32)| (t.saturating_mul(times), p.saturating_add(plus));
        let (times, plus) = changes.fold((1, 0), add);
        match n.saturating_mul(times) {
            0 => 0,
            n => n.saturating_add(plus),
        }
    }

    /// All of these cards were milled at the same time.
    pub(crate) fn tell_milled(&mut self, cards: &[Option<ObjectId>]) {
        for card in cards.iter().flatten().copied() {
            // One that was shuffled into a library instead can't be found any more.
            if let Some(player) = self.objects.get(&card).map(|o| o.owner) {
                self.emit(Event::Milled { player, card });
            }
        }
    }

    /// The rest of the effect can still find the cards that were chosen for it
    /// (rule 400.7j). What was a permanent or a spell is remembered as it was.
    fn follow_the_chosen(&mut self, old: &[ObjectId], new: &[Option<ObjectId>]) {
        let was_card = |id: &ObjectId| {
            let zone = self.lki.get(id).map(|l| l.object.zone);
            zone.is_some_and(|z| !matches!(z, Zone::Battlefield | Zone::Stack))
        };
        let moved: Vec<_> = old.iter().zip(new).filter_map(|(o, n)| Some((*o, (*n)?))).collect();
        let moved: Vec<_> = moved.into_iter().filter(|(o, _)| was_card(o)).collect();
        let mut tasks = self.agenda.iter_mut().rev();
        if let Some(Task::Effects { ctx, .. }) = tasks.find(|t| matches!(t, Task::Effects { .. })) {
            for t in ctx.picked.iter_mut().chain(&mut ctx.rest) {
                if let Some((_, new)) = moved.iter().find(|(o, _)| *t == Target::Object(*o)) {
                    *t = Target::Object(*new);
                }
            }
        }
    }

    /// Whether it matters in which order these go into the libraries of their
    /// owners. That of equal cards does not.
    pub(crate) fn have_an_order(&self, ids: &[ObjectId]) -> bool {
        let kind = |id: &ObjectId| (self.objects[id].owner, self.objects[id].card);
        let differs = |a: &ObjectId| ids.iter().any(|b| kind(a).0 == kind(b).0 && kind(a).1 != kind(b).1);
        ids.iter().any(differs)
    }

    /// Two or more cards go into a library in the order that their owner likes
    /// (rule 401.4), or whoever puts them back where they were.
    fn put_on_library(&mut self, mut ids: Vec<ObjectId>, bottom: bool, random: bool, ordered: bool, you: PlayerId) {
        if random {
            self.rng.shuffle(&mut ids);
        }
        let mut owners: Vec<PlayerId> = ids.iter().map(|id| self.objects[id].owner).collect();
        owners.sort();
        owners.dedup();
        if random || !self.have_an_order(&ids) {
            self.move_and_remember(ids, |id| Move {
                bottom,
                ..Move::new(id, Zone::Library)
            });
            return;
        }
        self.set_last(vec![]);
        self.set_moved(vec![]);
        for p in self.apnap().into_iter().rev().filter(|p| owners.contains(p)) {
            let mine: Vec<ObjectId> = ids.iter().copied().filter(|id| self.objects[id].owner == p).collect();
            let n = mine.len() as u32;
            let then = PickThen::IntoLibrary { bottom };
            let back = self.objects[&mine[0]].zone == Zone::Library;
            let pick = Pick::new(
                if back || ordered { you } else { p },
                DecisionKind::OrderTop { bottom },
                mine,
                0,
                n,
                then,
            );
            self.agenda.push(Task::Pick(pick));
        }
    }

    /// See [`Effect::DigUntil`].
    fn dig_until(
        &mut self,
        who: &Sel,
        until: &Filter,
        (count, by_mana_value): (u32, bool),
        most: usize,
        exile: bool,
        ctx: &EffectCtx,
    ) {
        let (mut found, mut dug) = (vec![], vec![]);
        for p in self.look().players(who, ctx) {
            let mut left = count;
            for id in self.player(p).library.iter().rev().take(most) {
                if left == 0 {
                    break;
                }
                dug.push(*id);
                if self.look().matches(*id, until, ctx.pov()) {
                    found.push(*id);
                    let counts = if by_mana_value {
                        self.look().chars(*id).map_or(0, |c| c.mana_value)
                    } else {
                        1
                    };
                    left = left.saturating_sub(counts);
                }
            }
        }
        let mut hit: Vec<bool> = dug.iter().map(|id| found.contains(id)).collect();
        if exile {
            // One card after the other, as each could be the last one.
            let mut exiled = vec![];
            for (id, hit) in dug.into_iter().zip(hit) {
                let m = Move {
                    by: Some(ctx.source),
                    ..Move::new(id, Zone::Exile)
                };
                exiled.extend(self.move_objects(vec![m]).into_iter().flatten().map(|new| (new, hit)));
            }
            (dug, hit) = exiled.into_iter().unzip();
        } else {
            dug.iter().for_each(|id| self.reveal(self.objects[id].owner, *id));
        }
        let part = |yes: bool| {
            let of = dug.iter().zip(&hit).filter(move |(_, hit)| **hit == yes);
            of.map(|(id, _)| Target::Object(*id)).collect::<Vec<_>>()
        };
        let (found, rest) = (part(true), part(false));
        self.set_last(found);
        if let Some(Task::Effects { ctx, .. }) = self.agenda.last_mut() {
            ctx.rest = rest;
            ctx.dug = dug.into_iter().map(Target::Object).collect();
        }
    }

    pub(crate) fn player_did(&mut self, player: PlayerId, word: &str, amount: u32) {
        self.emit(Event::PlayerDid {
            player,
            word: word.into(),
            object: None,
            amount,
        });
    }

    pub(crate) fn sacrifice(&mut self, player: PlayerId, ids: Vec<ObjectId>) {
        self.sacrifice_together(vec![(player, ids)]);
    }

    pub(crate) fn sacrifice_together(&mut self, each: Vec<(PlayerId, Vec<ObjectId>)>) {
        self.begin_batch();
        for (player, ids) in &each {
            for id in ids {
                let (player, object) = (*player, *id);
                self.emit(Event::Sacrificed { player, object });
            }
        }
        let all = each.into_iter().flat_map(|(_, ids)| ids);
        self.move_objects(all.map(|id| Move::new(id, Zone::Graveyard)).collect());
    }

    pub(crate) fn discard(&mut self, player: PlayerId, ids: Vec<ObjectId>) -> Vec<Target> {
        self.discard_together(vec![(player, ids)])
    }

    pub(crate) fn discard_together(&mut self, each: Vec<(PlayerId, Vec<ObjectId>)>) -> Vec<Target> {
        self.discard_onto(each, &[])
    }

    /// The same, but these go on top of the library, one after the other.
    fn discard_onto(&mut self, mut each: Vec<(PlayerId, Vec<ObjectId>)>, on_top: &[ObjectId]) -> Vec<Target> {
        for (_, ids) in &mut each {
            ids.sort_by_key(|id| on_top.iter().position(|x| x == id));
        }
        each.retain(|(p, _)| !self.spared(*p, Forced::Discard));
        let who: Vec<PlayerId> = each.iter().flat_map(|(p, ids)| ids.iter().map(|_| *p)).collect();
        // Madness (rule 702.35a), and cards that an opponent better doesn't touch.
        let by = self.cause().map(|ctx| ctx.controller);
        let look = self.look();
        let own = |p: PlayerId, a: &Arc<Ability>| match &**a {
            Ability::InsteadOfGraveyard {
                what: Filter::This,
                to,
                discarded: true,
                by: who,
                counters,
                ..
            } if who.is_none_or(|w| by.is_some_and(|by| w.is(by, p))) => Some((*to, counters.clone())),
            _ => None,
        };
        let to = |(p, id): (PlayerId, ObjectId)| {
            if on_top.contains(&id) {
                return Move::new(id, Zone::Library);
            }
            let mut own = look
                .chars(id)
                .into_iter()
                .flat_map(|c| &c.abilities)
                .filter_map(|a| own(p, a));
            let (to, counters) = own.next().unwrap_or((Zone::Graveyard, Default::default()));
            Move {
                counters: counters.into_iter().collect(),
                controller: (to == Zone::Battlefield).then_some(p),
                ..Move::new(id, to)
            }
        };
        let cards = each
            .into_iter()
            .flat_map(|(p, ids)| ids.into_iter().map(move |id| (p, id)));
        let moves = cards.map(to).collect();
        let new = self.move_objects(moves);
        self.begin_batch();
        for (id, player) in new.iter().zip(who) {
            if let Some(card) = *id {
                self.emit(Event::Discarded { player, card });
            }
        }
        objs(new)
    }

    pub(crate) fn discard_and_remember(&mut self, each: Vec<(PlayerId, Vec<ObjectId>)>) {
        self.discard_where(each, vec![], vec![]);
    }

    /// Asks who may put cards on top of their library instead, and then all of
    /// them are discarded.
    fn discard_where(&mut self, each: Vec<(PlayerId, Vec<ObjectId>)>, asked: Vec<PlayerId>, on_top: Vec<ObjectId>) {
        let free = |p: PlayerId| !asked.contains(&p) && !self.spared(p, Forced::Discard);
        let may = |p: PlayerId| {
            let mut rules = self.rules.iter().filter(|r| r.player == p);
            rules
                .find(|r| match r.rule {
                    PlayerRule::DiscardsOnLibrary => true,
                    PlayerRule::DiscardsOnLibraryFor(who) => self.cause().is_some_and(|x| who.is(x.controller, p)),
                    _ => false,
                })
                .map(|r| r.source)
        };
        let mut next = each.iter().filter(|(p, ids)| !ids.is_empty() && free(*p));
        let next = next.find_map(|(p, ids)| Some((*p, ids.clone(), may(*p)?)));
        if let Some((p, ids, source)) = next.filter(|_| self.cause().is_some()) {
            let n = ids.len() as u32;
            let kind = DecisionKind::Pick {
                source,
                left: n,
                then: vec![Effect::PutOnLibrary {
                    what: Sel::Last,
                    bottom: false,
                    random: false,
                    ordered: true,
                    shuffled: false,
                    under: Value::N(0),
                    by: None,
                }],
            };
            let then = PickThen::DiscardOnTop { each, asked, on_top };
            return self.agenda.push(Task::Pick(Pick::new(p, kind, ids, 0, n, then)));
        }
        let ids = each.iter().flat_map(|(_, ids)| ids.clone()).collect();
        let new = self.discard_onto(each, &on_top);
        self.set_last(new);
        self.set_moved(ids);
    }

    /// Each player chooses in turn, and then all of it happens at once (rule
    /// 101.4).
    fn pick_together(&mut self, mut each: Vec<Pick>) {
        let n = each.len();
        for (i, p) in each.iter_mut().enumerate() {
            if let PickThen::Discard(t) | PickThen::Sacrifice(t) = &mut p.then {
                t.more = i + 1 < n;
            }
        }
        self.agenda.extend(each.into_iter().rev().map(Task::Pick));
    }

    /// What all of them picked, once the last one has.
    fn all_picked(
        &mut self,
        with: Together,
        player: PlayerId,
        ids: Vec<ObjectId>,
    ) -> Option<Vec<(PlayerId, Vec<ObjectId>)>> {
        let mut all = with.earlier;
        all.push((player, ids));
        if with.more {
            if let Some(Task::Pick(next)) = self.agenda.last_mut() {
                if let PickThen::Discard(t) | PickThen::Sacrifice(t) = &mut next.then {
                    t.earlier = all;
                    return None;
                }
            }
        }
        Some(all)
    }

    /// Whether `aura` (in any zone) could be attached to `to`.
    pub(crate) fn can_enchant(&self, aura: ObjectId, controller: PlayerId, to: ObjectId) -> bool {
        if let Some(f) = self.cache.get(&aura).and_then(|c| c.enchant.as_ref()) {
            return self.fits_on(aura, f, controller, to);
        }
        let card = self.look().object(aura).map(|o| o.face());
        card.is_some_and(|c| self.can_enchant_as(aura, c, controller, to))
    }

    /// The same if the Aura had the values of this card.
    pub(crate) fn can_enchant_as(&self, aura: ObjectId, card: CardId, controller: PlayerId, to: ObjectId) -> bool {
        let def = self.db.card(card);
        let lies = |f: &Filter| {
            let there = self.objects.get(&to).is_some_and(|o| o.zone == Zone::Graveyard);
            there && self.look().matches(to, f, Pov::new(controller, aura))
        };
        let on = |f: &Filter| self.fits_on(aura, &self.reworded(aura, f), controller, to);
        def.enchant.as_ref().is_some_and(on) || def.enchant_card.as_ref().is_some_and(lies)
    }

    pub(crate) fn fits_on(&self, aura: ObjectId, f: &Filter, controller: PlayerId, to: ObjectId) -> bool {
        let look = self.look();
        aura != to
            && self.cache.contains_key(&to)
            && look.matches(to, f, Pov::new(controller, aura))
            && !look.repels(to, aura)
    }

    /// Whether an Aura with the values of this card could be attached to a player.
    pub(crate) fn can_enchant_player(&self, aura: ObjectId, card: CardId, controller: PlayerId, p: PlayerId) -> bool {
        let who = self.db.card(card).enchant_player;
        let fits = who.is_some_and(|w| w.is(p, controller)) && !self.player(p).lost;
        fits && !self.look().player_protected(p, aura)
    }

    /// Whether `object` has protection from `source`.
    pub(crate) fn protected(&self, object: ObjectId, source: ObjectId) -> bool {
        self.look().protected(object, source)
    }

    /// Makes a bestowed Aura a creature again (rules 702.103e, 702.103f).
    pub(crate) fn stop_bestowing(&mut self, id: ObjectId) -> bool {
        let o = self.objects.get_mut(&id).unwrap();
        if !self.db.is_bestowed(o.card.on_side(o.side)) {
            return false;
        }
        (o.side, o.attached_to) = (0, None);
        self.dirty = true;
        true
    }

    /// Turns a double-faced permanent over (rule 701.28), or flips a flip card.
    pub(crate) fn transform(&mut self, id: ObjectId) {
        let flips = self.db.card(self.objects[&id].true_face().front()).layout == Layout::Flip;
        let stuck = |c: &Arc<Characteristics>| c.restricted(Restriction::CantTransform);
        if !flips && self.cache.get(&id).is_some_and(stuck) {
            return;
        }
        if self.turn_over(id) {
            self.refresh();
            let card = self.objects[&id].face();
            let ctx = EffectCtx::new(id, self.cache.get(&id).map_or(self.active, |c| c.controller));
            let first = |a: &Ability| match a {
                Ability::AsTransforms(effects) => effects.clone(),
                _ => vec![],
            };
            self.emit_after(Event::Transformed { object: id, card }, ctx, first);
        }
    }

    /// The same without telling anybody. Says whether it can turn over.
    pub(crate) fn turn_over(&mut self, id: ObjectId) -> bool {
        let o = &self.objects[&id];
        if o.face_down.is_some() {
            return false;
        }
        if !o.made_of.is_empty() && self.db.card(o.true_face()).layout != Layout::Flip {
            return self.turn_components(id);
        }
        let layout = |card: CardId| self.db.card(card.front()).layout;
        let now = o.true_face();
        let flips = layout(now) == Layout::Flip;
        let own = o.card.on_side(o.side);
        let back = own.on_side(1 - own.side().min(1));
        // A copy can flip, but it only turns over if it has two faces itself.
        let turns = match flips {
            true => !o.flipped,
            false => self.double_faced(o) && self.db.card(back).is_permanent(),
        };
        let turns_over = !flips || layout(o.card) == Layout::Flip;
        if turns {
            self.new_timestamp(id); // Rule 613.7g.
            let turned = self.new_id();
            let o = self.objects.get_mut(&id).unwrap();
            o.turned = turned;
            o.flipped = flips;
            if turns_over {
                o.side = back.side();
            }
            // A token that copies a double-faced card has both faces (rule 707.8a).
            if let Some(c) = o.copies.as_ref().filter(|_| o.token && !flips) {
                o.copies = Some(Arc::new(Copied::new(c.card.on_side(back.side()), c.except.clone())));
            }
            self.dirty = true;
        }
        turns
    }

    /// Shows a card to everyone.
    pub(crate) fn reveal(&mut self, player: PlayerId, object: ObjectId) {
        if let Some(o) = self.objects.get(&object) {
            let card = o.true_face();
            self.events.push(Event::Revealed { player, object, card });
        }
    }

    fn attach(&mut self, what: ObjectId, to: ObjectId) {
        let aura = self.db.card(self.objects[&what].face()).is_aura();
        let legal = if self.cache[&what].enchant.is_some() || aura {
            self.can_enchant(what, self.cache[&what].controller, to)
        } else {
            self.can_hold(to, what)
        };
        let c = &self.cache[&what];
        let stuck = c.is_creature() && !c.has_named("reconfigure");
        if !legal || what == to || self.objects[&what].attached_to == Some(to) || stuck {
            return;
        }
        self.fit(what);
        self.new_timestamp(what);
        let o = self.objects.get_mut(&what).unwrap();
        let before = o.attached_to.replace(to);
        self.dirty = true;
        if let Some(from) = before {
            self.emit(Event::Unattached { object: what, from });
        }
        self.emit(Event::Attached { object: what, to });
        self.as_attached(what);
    }

    /// What happens as this becomes attached, without the stack.
    pub(crate) fn as_attached(&mut self, what: ObjectId) {
        let Some(c) = self.cache.get(&what) else { return };
        let of = |a: &Arc<Ability>| match &**a {
            Ability::AsAttached(effects) => effects.clone(),
            _ => vec![],
        };
        let queue: std::collections::VecDeque<Effect> = c.abilities.iter().flat_map(of).collect();
        if !queue.is_empty() {
            let ctx = EffectCtx::new(what, c.controller);
            self.agenda.push(Task::Effects { ctx, queue });
        }
    }

    /// A creature with reconfigure stops being one until it is unattached,
    /// whatever happens to its abilities (rule 702.151b).
    pub(crate) fn fit(&mut self, what: ObjectId) {
        let c = &self.cache[&what];
        if c.is_creature() && c.has_named("reconfigure") {
            let ctx = EffectCtx::new(what, c.controller);
            let gives = vec![Modification::RemoveType(CardType::Creature)];
            self.modify(vec![what], None, gives, Duration::UntilUnattached, &ctx);
        }
    }

    fn attach_to_player(&mut self, aura: ObjectId, p: PlayerId) {
        let (card, controller) = (self.objects[&aura].face(), self.cache[&aura].controller);
        let there = self.objects[&aura].on_player == Some(p);
        if there || !self.can_enchant_player(aura, card, controller, p) {
            return;
        }
        self.new_timestamp(aura);
        self.objects.get_mut(&aura).unwrap().on_player = Some(p);
        self.dirty = true;
    }

    /// It stays on the battlefield, attached to nothing (rule 701.3d).
    pub(crate) fn unattach(&mut self, object: ObjectId) {
        let Some(o) = self.objects.get_mut(&object) else { return };
        self.dirty |= o.on_player.take().is_some();
        if let Some(from) = o.attached_to.take() {
            self.dirty = true;
            self.emit(Event::Unattached { object, from });
        }
    }

    /// The spell or ability that says what happens now, if it is not a cost or
    /// a rule of the game.
    pub(crate) fn cause(&self) -> Option<&EffectCtx> {
        // What a search found is put somewhere before the library is shuffled.
        let mut tasks = self.agenda.iter().rev().skip_while(|t| matches!(t, Task::Shuffle(_)));
        match tasks.next() {
            Some(Task::Effects { ctx, .. }) => Some(ctx),
            _ => None,
        }
    }

    /// Whether an Equipment or a Fortification can be attached to this.
    pub(crate) fn can_hold(&self, host: ObjectId, what: ObjectId) -> bool {
        let kind = match self.cache[&what].subtypes.contains("Fortification") {
            true => CardType::Land, // Rule 301.6.
            false => CardType::Creature,
        };
        // "Equipped permanent is a creature": it is one as soon as this is attached.
        let turns = |a: &Arc<Ability>| match &**a {
            Ability::Static(s) => s.affects == Filter::Host && s.gives.contains(&Modification::AddType(kind)),
            _ => false,
        };
        let fits = |h: &Arc<Characteristics>| h.is(kind) || self.cache[&what].abilities.iter().any(turns);
        let look = self.look();
        let pov = Pov::new(self.cache[&what].controller, what);
        let only = &self.cache[&what].attached_only_to;
        self.cache.get(&host).is_some_and(fits)
            && !look.repels(host, what)
            && only.iter().all(|f| look.matches(host, f, pov))
    }

    /// `by` is the spell or ability that does it. Returns the card where it is now.
    pub(crate) fn counter(&mut self, id: ObjectId, into: Option<Zone>, by: &EffectCtx) -> Vec<Target> {
        let Some(at) = self.stack.iter().position(|i| i.id == id) else {
            return vec![];
        };
        let item = &self.stack[at];
        if item.is_spell() {
            // A spell's own "can't be countered" works on the stack.
            let rule = Modification::Rule(Restriction::CantBeCountered);
            let look = self.look();
            let now = look.chars(id).expect("it is on the stack");
            // "If X is 5 or more"
            let holds = |c: &Option<Condition>| c.as_ref().is_none_or(|c| look.condition(c, &item.ctx));
            let says_so = |a: &Arc<Ability>| match &**a {
                Ability::Static(s) => s.affects == Filter::This && s.gives.contains(&rule) && holds(&s.condition),
                _ => false,
            };
            let safe = now.restricted(Restriction::CantBeCountered) || now.abilities.iter().any(says_so);
            if safe {
                return vec![];
            }
        }
        if self.is_safe_on_stack(id, item.controller, by) {
            return vec![];
        }
        if self.stack[at].is_spell() && self.has_rule(by.controller, &PlayerRule::PlaysInsteadOfCountering) {
            self.off_stack(id);
            let new = objs(self.move_objects(vec![Move::new(id, Zone::Exile)]));
            let json = serde_json::json!({"cast": {"what": {"these": new}, "play": true}});
            let plays: Effect = serde_json::from_value(json).expect("it is a known effect");
            self.agenda.push(Task::Effects {
                ctx: by.clone(),
                queue: vec![plays].into(),
            });
            return new;
        }
        let source = item.ability_of();
        self.emit(Event::Countered { item: id, source });
        let item = self.off_stack(id).unwrap();
        if !item.is_spell() {
            // "If a permanent's ability is countered this way, destroy it."
            return self
                .battlefield
                .contains(&item.source)
                .then_some(Target::Object(item.source))
                .into_iter()
                .collect();
        }
        objs(self.move_objects(vec![Move::new(id, into.unwrap_or(Zone::Graveyard))]))
    }

    /// Nobody can choose to do what is impossible (rule 608.2d): sacrifice,
    /// discard or mill more than there is, tap what is tapped, or put onto the
    /// battlefield what can't enter.
    pub(crate) fn is_possible(&self, ctx: &EffectCtx, first: Option<&Effect>) -> bool {
        let look = self.look();
        let enough = |who: &Sel, count: &Value, has: &dyn Fn(PlayerId) -> usize| {
            self.amounts(who, count, ctx)
                .into_iter()
                .all(|(p, n)| has(p) >= n as usize)
        };
        match first {
            Some(Effect::Discard { who, count, .. }) => {
                enough(who, count, &|p| match self.spared(p, Forced::Discard) {
                    true => 0,
                    false => self.player(p).hand.len(),
                })
            }
            Some(Effect::Sacrifice {
                who,
                what,
                count,
                any_number: false,
                among,
            }) => enough(who, count, &|p| {
                let own = ctx.told_by(p);
                let among = among.as_ref().map(|s| look.objects(s, ctx));
                let mine = self.controlled_by(p).filter(|id| look.matches(*id, what, own.pov()));
                let mine = mine.filter(|id| among.as_ref().is_none_or(|a| a.contains(id)));
                mine.filter(|id| self.can_sacrifice(p, *id)).count()
            }),
            // Rules 121.2b and 121.3. An empty library does not matter.
            Some(Effect::Draw { who, count }) => enough(who, count, &|p| self.may_draw(p)),
            // Rule 701.17b.
            Some(Effect::Mill { who, count }) => enough(who, count, &|p| self.player(p).library.len()),
            Some(Effect::Ante { who, what }) => {
                let players = look.players(who, ctx);
                let own = |id: ObjectId| self.objects.get(&id).is_some_and(|o| players.contains(&o.owner));
                look.objects(what, ctx).into_iter().any(own)
            }
            Some(Effect::Tap(what)) => {
                let ids = self.on_battlefield(what, ctx);
                ids.is_empty() || ids.iter().any(|id| !self.objects[id].tapped)
            }
            Some(Effect::PutOntoBattlefield { what, face_down, .. }) => {
                let ids = look.live(what, ctx);
                let can = |id: &ObjectId| match face_down {
                    Some(looks) => self.can_enter_face_down(*id, looks, ctx),
                    None => !self.cant_enter(*id),
                };
                ids.is_empty() || ids.iter().any(can)
            }
            _ => true,
        }
    }

    pub(crate) fn may(
        &mut self,
        player: PlayerId,
        ctx: EffectCtx,
        (yes, no): (Vec<Effect>, Vec<Effect>),
        villainous: bool,
        answer: Option<Choice>,
    ) {
        let Some(answer) = answer else {
            if !villainous && !self.is_possible(&ctx, yes.first()) {
                return self.go_on_with(ctx, player, no);
            }
            let kind = DecisionKind::May {
                source: ctx.source,
                effects: yes.clone(),
                triggered: ctx.is_trigger(),
            };
            let options = vec![Choice::Yes, Choice::No];
            let next = Task::May {
                player,
                ctx,
                yes,
                no,
                villainous,
            };
            self.ask(player, kind, options, next);
            return;
        };
        if answer == Choice::Yes {
            self.note_agreed(Some(player));
        }
        self.go_on_with(ctx, player, if answer == Choice::Yes { yes } else { no });
    }

    /// Too many combinations to list, so its player chooses one mana after the other.
    pub(crate) fn mix_mana(&mut self, mut m: Mixing, answer: Option<Choice>) {
        if let Some(Choice::Mana(one)) = answer {
            m.got.add(&one);
            m.left -= 1;
        }
        if m.left > 0 {
            let choices = m.options.iter().copied().map(Choice::Mana).collect();
            self.ask(m.who, DecisionKind::ChooseMana, choices, Task::MixMana(m));
            return;
        }
        let options = match m.taps {
            Some(taps) => self.yields(m.who, m.ctx.source, taps, vec![m.got]),
            None => vec![Yield::plain(m.got)],
        };
        self.agenda.push(Task::ChooseMana {
            ctx: m.ctx,
            who: m.who,
            options,
            taps: m.taps == Some(true),
            rule: m.rule,
        });
    }

    pub(crate) fn choose_mana(
        &mut self,
        ctx: EffectCtx,
        who: PlayerId,
        mut options: Vec<Yield>,
        taps: bool,
        rule: Option<Arc<ManaRule>>,
        answer: Option<Choice>,
    ) {
        let at = match answer {
            Some(Choice::Mana(m)) => options.iter().position(|y| y.mana == m).unwrap_or(0),
            _ if options.len() == 1 => 0,
            _ => {
                let choices = options.iter().map(|y| Choice::Mana(y.mana)).collect();
                let task = Task::ChooseMana {
                    ctx,
                    who,
                    options,
                    taps,
                    rule,
                };
                self.ask(who, DecisionKind::ChooseMana, choices, task);
                return;
            }
        };
        let source = self.look().chars(ctx.source);
        let from = source.map(|c| self.mana_from(c)).unwrap_or_default();
        let rule = self.look().settled_mana(&rule, ctx.pov());
        let more = self.add_yield(who, ctx.source, taps, options.swap_remove(at), from, rule);
        self.agenda.extend(more);
    }

    /// The first player in turn order who controls some of these chooses one
    /// of them, for which the effects happen (rules 701.44d, 701.50c).
    pub(crate) fn do_next(&mut self, all: Box<OneByOne>) {
        let look = self.look();
        let whose = |p: PlayerId| -> Vec<ObjectId> {
            let ids = all.ids.iter().copied();
            ids.filter(|id| look.controller(*id) == Some(p)).collect()
        };
        let Some((p, ids)) = self
            .apnap()
            .into_iter()
            .map(|p| (p, whose(p)))
            .find(|x| !x.1.is_empty())
        else {
            return;
        };
        let kind = DecisionKind::WhichNext {
            source: all.ctx.source,
            effects: all.effects.clone(),
        };
        let then = PickThen::Next(all);
        self.agenda.push(Task::Pick(Pick::new(p, kind, ids, 1, 1, then)));
    }

    /// Whoever's effect it is says which one is next among those of one player, the
    /// active player first (rule 608.2f).
    pub(crate) fn in_your_order(&mut self, mut all: Box<InYourOrder>, answer: Option<Choice>) {
        let look = self.look();
        let whose = |t: &Target| match t {
            Target::Player(p) => Some(*p),
            Target::Object(id) => look.controller(*id),
        };
        let of = |p: PlayerId| -> Vec<Target> { all.left.iter().copied().filter(|t| whose(t) == Some(p)).collect() };
        let Some(next) = self.apnap().into_iter().map(of).find(|x| !x.is_empty()) else {
            return;
        };
        let chosen = match (answer, &next[..]) {
            (Some(Choice::Object(id)), _) => Target::Object(id),
            (Some(Choice::Player(p)), _) => Target::Player(p),
            (_, [only]) => *only,
            _ => {
                let kind = DecisionKind::WhichNext {
                    source: all.ctx.source,
                    effects: all.effects.clone(),
                };
                let option = |t: &Target| match t {
                    Target::Object(id) => Choice::Object(*id),
                    Target::Player(p) => Choice::Player(*p),
                };
                let options = next.iter().map(option).collect();
                return self.ask(all.ctx.controller, kind, options, Task::InYourOrder(all));
            }
        };
        all.left.retain(|t| *t != chosen);
        let mut ctx = all.ctx.clone();
        match chosen {
            Target::Object(id) => ctx.that = Some(id),
            Target::Player(p) => (ctx.that_player, ctx.each) = (Some(p), true),
        }
        let queue = all.effects.clone().into();
        self.agenda.push(Task::InYourOrder(all));
        self.agenda.push(Task::Effects { ctx, queue });
    }

    pub(crate) fn pick(&mut self, mut p: Pick, answer: Option<Choice>) {
        if p.kind == DecisionKind::Search {
            // Something could be cast from there meanwhile.
            p.from.retain(|id| self.objects.contains_key(id));
        }
        let mut done = false;
        match answer {
            Some(Choice::Object(o)) => {
                p.from.retain(|i| *i != o);
                p.picked.push(o);
            }
            Some(_) => done = true,
            None => {}
        }
        let ordered = matches!(p.then, PickThen::OrderTop | PickThen::HandToBottom);
        let last_one = matches!(p.then, PickThen::IntoLibrary { .. }) && p.from.len() == 1;
        if p.picked.len() as u32 >= p.max || p.from.is_empty() {
            done = true;
        } else if last_one && !done {
            p.picked.append(&mut p.from);
            done = true;
        } else if !done && (p.picked.len() + p.from.len()) as u32 <= p.min && (!ordered || p.from.len() == 1) {
            // No choice left.
            p.picked.append(&mut p.from);
            done = true;
        }
        if !done {
            let mut options: Vec<Choice> = p.from.iter().map(|o| Choice::Object(*o)).collect();
            if p.picked.len() as u32 >= p.min {
                options.push(Choice::Done);
            }
            self.ask(p.player, p.kind.clone(), options, Task::Pick(p));
            return;
        }
        let picked = p.picked;
        match p.then {
            PickThen::Discard(with) => {
                if let Some(all) = self.all_picked(with, p.player, picked) {
                    self.discard_and_remember(all);
                }
            }
            PickThen::Sacrifice(with) => {
                if let Some(all) = self.all_picked(with, p.player, picked) {
                    let ids: Vec<ObjectId> = all.iter().flat_map(|(_, ids)| ids.clone()).collect();
                    self.sacrifice_together(all);
                    self.set_last(ids.iter().copied().map(Target::Object).collect());
                    self.set_moved(ids);
                }
            }
            PickThen::DiscardOnTop {
                each,
                mut asked,
                mut on_top,
            } => {
                asked.push(p.player);
                on_top.extend(picked);
                self.discard_where(each, asked, on_top);
            }
            PickThen::HandToBottom => {
                let moves = picked.into_iter().map(|id| Move {
                    bottom: true,
                    ..Move::new(id, Zone::Library)
                });
                self.move_objects(moves.collect());
            }
            PickThen::OnGraveyard => {
                let graveyard = &mut self.players[p.player.0 as usize].graveyard;
                graveyard.retain(|c| !picked.contains(c));
                graveyard.extend(picked);
                self.dirty = true;
            }
            PickThen::LookedAt { cards, graveyard } => {
                let seen = cards.len() as u32;
                let rest: Vec<ObjectId> = cards.into_iter().filter(|c| !picked.contains(c)).collect();
                if graveyard {
                    let put = self.move_objects(picked.into_iter().map(|id| Move::new(id, Zone::Graveyard)).collect());
                    for card in put.iter().flatten() {
                        let word = "is surveilled".into();
                        self.emit(Event::Did {
                            object: *card,
                            word,
                            to: None,
                        });
                    }
                    // They have surveilled, even if nothing was put there.
                    self.set_last_anyway(put.into_iter().flatten().map(Target::Object).collect());
                    self.set_rest(rest.iter().copied().map(Target::Object).collect());
                } else {
                    let lib = &mut self.players[p.player.0 as usize].library;
                    lib.retain(|c| !picked.contains(c));
                    let down = picked.len() as u32;
                    for c in picked {
                        lib.insert(0, c);
                    }
                    self.dirty = true;
                    if down > 0 {
                        self.player_did(p.player, "puts cards on the bottom while scrying", down);
                    }
                }
                if rest.len() > 1 {
                    let n = rest.len() as u32;
                    self.agenda.push(Task::Pick(Pick::new(
                        p.player,
                        DecisionKind::OrderTop { bottom: false },
                        rest,
                        n,
                        n,
                        PickThen::OrderTop,
                    )));
                }
                self.emit(Event::Scried {
                    player: p.player,
                    surveil: graveyard,
                    count: seen,
                });
            }
            PickThen::OrderTop => {
                let lib = &mut self.players[p.player.0 as usize].library;
                lib.retain(|c| !picked.contains(c));
                lib.extend(picked);
                self.dirty = true;
            }
            PickThen::IntoLibrary { bottom } => {
                let mut order = p.from;
                order.extend(picked);
                if bottom {
                    order.reverse(); // Each one goes below the one before.
                }
                let into = order.iter().map(|id| Move {
                    bottom,
                    ..Move::new(*id, Zone::Library)
                });
                let new = objs(self.move_objects(into.collect()));
                self.add_last(new);
                self.add_moved(order);
            }
            PickThen::Found { to, tapped } => {
                let picked = match self.takes_what_is_found(p.player, &picked) {
                    true => vec![],
                    false => picked,
                };
                match to {
                    Zone::Battlefield => {
                        self.agenda.push(Task::Shuffle(p.player));
                        let how = Arrival {
                            tapped,
                            ..Arrival::new(ObjectId(0), p.player)
                        };
                        self.put_onto_battlefield(picked, Some(p.player), &how);
                        return;
                    }
                    Zone::Library => {
                        // "Shuffle and put that card on top."
                        let at = p.player.0 as usize;
                        self.players[at].library.retain(|c| !picked.contains(c));
                        self.shuffle(p.player);
                        self.players[at].library.extend(picked);
                        self.dirty = true;
                        return;
                    }
                    _ => {
                        self.move_and_remember(picked, |id| Move::new(id, to));
                    }
                }
                self.shuffle(p.player);
            }
            PickThen::UntapRest { ids } => {
                let rest = ids.into_iter().filter(|id| !picked.contains(id));
                self.untap_these(p.player, rest.collect());
            }
            PickThen::UntapOnly { ids, among } => {
                let left = ids.into_iter().filter(|id| !among.contains(id) || picked.contains(id));
                self.untap_these(p.player, left.collect());
            }
            PickThen::CameLast => {
                let now = self.tick();
                for id in picked {
                    self.objects.get_mut(&id).into_iter().for_each(|o| o.came = now);
                }
                self.dirty = true;
            }
            PickThen::KeepLegend => {
                self.kept.extend(picked);
            }
            PickThen::RingBearer => {
                self.set_last(picked.iter().map(|id| Target::Object(*id)).collect());
                self.tempted(p.player, picked.first().copied());
            }
            PickThen::Next(mut all) => {
                let Some(next) = picked.first().copied() else { return };
                all.ids.retain(|id| *id != next);
                let ctx = EffectCtx {
                    that: Some(next),
                    ..all.ctx.clone()
                };
                let queue = all.effects.clone().into();
                self.agenda.push(Task::OneByOne(all));
                self.agenda.push(Task::Effects { ctx, queue });
            }
            PickThen::EnterAsCopy {
                object,
                mut except,
                unless,
                with,
                until,
                if_it,
                when_you_do,
            } => {
                // Without a copy, another ability may still have something to copy.
                if let Some(a) = self.arrival(object) {
                    a.asked = Asked::Nothing;
                }
                let Some(id) = picked.first().copied() else { return };
                let pov = Pov::new(p.player, object);
                if unless.is_some_and(|f| self.look().matches(id, &f, pov)) {
                    except.clear();
                }
                if !if_it.is_empty() {
                    let Some(as_copy) = self.copy_of(id, except.clone(), false) else {
                        return;
                    };
                    for (f, more) in if_it {
                        if self.would_be(object, as_copy.clone(), &f, p.player) {
                            except.extend(more);
                        }
                    }
                }
                let Some(copies) = self.copy_of(id, except, false) else {
                    return;
                };
                if let Some(body) = when_you_do {
                    let ability = Arc::new(Ability::from(Triggered::new(Trigger::WhenYouDo, *body)));
                    let ctx = EffectCtx {
                        that: Some(id),
                        ..EffectCtx::new(object, p.player)
                    };
                    self.waiting.push(Waiting::new(p.player, ability, ctx));
                }
                if let Some(a) = self.arrival(object) {
                    // What it is now may be able to copy something again. The
                    // extra is lost then (rules 707.5, 707.9e).
                    a.copied.push(id);
                    a.passed = 0;
                    a.with = (!with.is_empty()).then_some((with, id));
                    (a.until, a.copies) = (until, Some(copies));
                }
            }
            PickThen::AttachTo { aura } => {
                if let Some(a) = self.arrival(aura) {
                    a.attach = picked.first().copied().map(Target::Object);
                }
            }
            PickThen::ManifestDread { cards } => {
                let new = self.manifest(picked.clone(), p.player, FaceDown::Manifest, false);
                // Also the one that couldn't be manifested.
                let rest = cards.into_iter().filter(|c| self.objects.contains_key(c));
                let gone = self.move_objects(rest.map(|id| Move::new(id, Zone::Graveyard)).collect());
                self.set_last(new);
                self.emit(Event::PlayerDid {
                    player: p.player,
                    word: "manifests dread".into(),
                    object: gone.into_iter().flatten().next(),
                    amount: 0,
                });
            }
        }
    }
}

/// These players, each of them once.
fn each_once(all: impl Iterator<Item = PlayerId>) -> Vec<Target> {
    let mut out = vec![];
    for p in all.map(Target::Player) {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// Whether doing this twice is the same as only the second time.
fn only_the_last(m: &Modification) -> bool {
    use Modification::*;
    match m {
        AddType(_) | RemoveType(_) | SetTypes(_) | AddSubtype(_) | SetCreatureTypes(_) | SetSubtypes(_)
        | SetLandTypes(_) | EveryCreatureType | AddColor(_) | SetColors(_) => true,
        SetPt(a, b) => [a, b].into_iter().flatten().all(|v| matches!(v, Value::N(_))),
        AddKeyword(k) => crate::chars::keyword_abilities(k).is_empty(),
        _ => false,
    }
}
