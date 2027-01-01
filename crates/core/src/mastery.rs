//! Controlling another player (rule 724): one player makes the decisions of
//! another one, with what the other one has. Everything else stays as it is.

use crate::card::PlayerRule;
use crate::decision::DecisionKind;
use crate::effects::Pick;
use crate::game::*;
use crate::mana::AnyMana;
use crate::picking::Selecting;
use crate::types::*;
use serde::{Deserialize, Serialize};

/// "During that player's next turn".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reign {
    NextTurn,
    NextCombat,
    /// While a spell or ability resolves.
    Resolving,
}

/// The later ones overwrite the earlier ones (rule 724.1a).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Mastery {
    pub of: PlayerId,
    pub by: PlayerId,
    pub during: Reign,
    /// The turn or phase has begun.
    #[serde(default)]
    pub active: bool,
    /// What has to resolve for it to count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<ObjectId>,
    /// "After that turn, that player takes an extra turn."
    #[serde(default)]
    pub extra_turn: bool,
}

impl Game {
    /// Who makes the decisions of this player now. Usually they do.
    pub fn master_of(&self, p: PlayerId) -> PlayerId {
        let (mut seen, mut now) = (vec![p], p);
        while let Some(next) = self.direct_master(now) {
            if seen.contains(&next) {
                return next;
            }
            seen.push(next);
            now = next;
        }
        now
    }

    fn direct_master(&self, p: PlayerId) -> Option<PlayerId> {
        let searching = || self.searching() == Some(p);
        // Not for long, so it is always the later one.
        let agent = self.agents(p).filter(|_| searching());
        let agent = agent.max_by_key(|(_, source)| self.objects.get(source).map(|o| o.timestamp));
        let now = |m: &Mastery| m.active && m.of == p && m.item.is_none_or(|i| self.is_resolving(i));
        let ruled = || self.masteries.iter().rev().find(|m| now(m));
        agent.map(|(by, _)| by).or_else(|| ruled().map(|m| m.by))
    }

    /// Whether this spell resolves now. What is put onto the battlefield then
    /// belongs to it.
    fn is_resolving(&self, item: ObjectId) -> bool {
        self.agenda.iter().any(|t| match t {
            Task::FinishSpell(id) => *id == item,
            Task::Enter(e) => e.all.iter().any(|a| a.object == item),
            _ => false,
        })
    }

    /// "You control your opponents while they're searching their libraries."
    fn agents(&self, p: PlayerId) -> impl Iterator<Item = (PlayerId, ObjectId)> + '_ {
        let of = self.rules.iter().filter(move |r| r.player == p);
        of.filter(|r| r.rule == PlayerRule::ControlledWhileSearching)
            .map(|r| (r.you, r.source))
    }

    /// The player who is choosing cards from their own library now.
    fn searching(&self) -> Option<PlayerId> {
        match self.agenda.last()? {
            Task::Pick(Pick {
                kind: DecisionKind::Search,
                player,
                ..
            }) => Some(*player),
            Task::Select(Selecting {
                searching: true,
                player,
                ..
            }) => Some(*player),
            _ => None,
        }
    }

    /// Everyone whose cards this player sees now (rule 724.4), and they
    /// themselves first.
    pub(crate) fn eyes(&self, viewer: PlayerId) -> Vec<PlayerId> {
        let others = self.players.iter().map(|p| p.id).filter(|p| *p != viewer);
        let theirs = others.filter(|p| !self.player(*p).lost && self.sees_with(viewer, *p));
        [viewer].into_iter().chain(theirs).collect()
    }

    /// Whether `viewer` controls `p`, also through somebody else.
    fn sees_with(&self, viewer: PlayerId, p: PlayerId) -> bool {
        let mut now = p;
        for _ in &self.players {
            match self.direct_master(now) {
                Some(next) if next == viewer => return true,
                Some(next) => now = next,
                None => return false,
            }
        }
        false
    }

    /// Whether this player can see the front of it now.
    pub(crate) fn sees(&self, viewer: PlayerId, id: ObjectId) -> bool {
        self.knows(viewer, id) || self.eyes(viewer)[1..].iter().any(|p| self.knows(*p, id))
    }

    pub(crate) fn mastery_begins(&mut self, of: PlayerId, during: Reign) {
        for m in &mut self.masteries {
            if m.of == of && m.during == during && !m.active {
                m.active = true;
                if m.extra_turn {
                    let player = of;
                    self.extra_turns.push(ExtraTurn { player, begins: None });
                }
            }
        }
    }

    pub(crate) fn mastery_ends(&mut self, during: Reign) {
        self.masteries.retain(|m| !m.active || m.during != during);
        // What has left the stack never resolves any more.
        let there = |m: &Mastery| m.item.is_none_or(|i| self.stack.iter().any(|s| s.id == i));
        let gone: Vec<bool> = self.masteries.iter().map(|m| !there(m)).collect();
        let mut gone = gone.into_iter();
        self.masteries.retain(|_| !gone.next().unwrap());
    }

    /// "While an opponent is searching their library, they exile each card they
    /// find. You may play those cards for as long as they remain exiled, and you
    /// may spend mana as though it were mana of any color to cast them." Whether
    /// that is what happens to these cards.
    pub(crate) fn takes_what_is_found(&mut self, p: PlayerId, found: &[ObjectId]) -> bool {
        let rules = self.rules.iter().filter(|r| r.player == p);
        let rules = rules.filter(|r| r.rule == PlayerRule::ExilesWhatTheyFind);
        // Whoever makes the decisions now would take their own.
        let latest = rules.max_by_key(|r| self.objects.get(&r.source).map(|o| o.timestamp));
        let Some((you, source)) = latest.map(|r| (r.you, r.source)) else {
            return false;
        };
        let to_exile = found.iter().map(|id| Move::new(*id, Zone::Exile)).collect();
        for object in self.move_objects(to_exile).into_iter().flatten() {
            self.permissions.push(Permission {
                any_mana: AnyMana::Color,
                ..Permission::new(object, you, source, self.turn)
            });
        }
        true
    }
}
