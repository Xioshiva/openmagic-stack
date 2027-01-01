//! Battles (rule 310): who protects them, what attacks them and what happens
//! when their defense runs out.

use crate::card::Topic;
use crate::chars::{Characteristics, Look};
use crate::decision::*;
use crate::game::*;
use crate::types::*;

const SIEGE: &str = "Siege";

impl Characteristics {
    /// Whether damage does anything to it (rules 115.4, 120.3).
    pub(crate) fn can_be_dealt_damage(&self) -> bool {
        self.is_creature() || self.is(CardType::Planeswalker) || self.is(CardType::Battle)
    }

    pub(crate) fn can_be_attacked(&self) -> bool {
        self.is(CardType::Planeswalker) || self.is(CardType::Battle)
    }

    /// Battles neither attack nor block, even as creatures (rules 508.1a, 509.1a).
    pub(crate) fn can_fight(&self) -> bool {
        self.is_creature() && !self.is(CardType::Battle)
    }
}

impl Look<'_> {
    /// The defending player if this is attacked: for a battle the one that
    /// protects it (rule 310.9d).
    pub(crate) fn defending(&self, t: Target) -> Option<PlayerId> {
        t.player().or_else(|| {
            let id = t.object()?;
            match self.chars(id)?.is(CardType::Battle) {
                true => self.object(id)?.protector,
                false => self.controller(id),
            }
        })
    }

    /// Whether attacking this is attacking a player or their planeswalker, and
    /// not a battle.
    pub(crate) fn is_player_or_walker(&self, t: Target) -> bool {
        let battle = |id| self.chars(id).is_some_and(|c| c.is(CardType::Battle));
        !t.object().is_some_and(battle)
    }
}

impl Game {
    /// Everything that is attacked and is still there (rules 506.4, 506.4c).
    pub(crate) fn still_attacked(&self, a: &crate::combat::Attacker) -> Option<Target> {
        let there = match a.defender {
            Target::Player(p) => !self.player(p).lost,
            Target::Object(id) => self.cache.get(&id).is_some_and(|c| {
                c.can_be_attacked()
                    && Some(c.controller) == a.whose
                    && self.defending_player(a.defender) == Some(a.defending)
            }),
        };
        there.then_some(a.defender)
    }

    /// Who could protect this battle: an opponent if it is a Siege, otherwise
    /// its controller (rules 310.9a, 310.12a).
    fn protectors(&self, id: ObjectId) -> Vec<PlayerId> {
        let c = &self.cache[&id];
        let siege = c.is_a(SIEGE);
        let fits = |p: &PlayerId| (*p != c.controller) == siege;
        self.apnap().into_iter().filter(fits).collect()
    }

    /// Whether somebody has to be chosen to protect it. If nobody is left who
    /// does, that waits as long as it is attacked, but somebody who can't
    /// protect it is replaced right away (rules 704.5x, 704.5y).
    pub(crate) fn lacks_protector(&self, id: ObjectId) -> bool {
        let now = self.objects[&id].protector.filter(|p| !self.player(*p).lost);
        let attacked = || {
            let mut all = self.combat.iter().flat_map(|c| &c.attackers);
            all.any(|a| a.defender == Target::Object(id))
        };
        match now {
            Some(p) => !self.protectors(id).contains(&p),
            None => !attacked(),
        }
    }

    /// Its controller chooses, if there is a choice. Without anybody to choose
    /// it goes to the graveyard, see [`Game::state_based_actions`].
    pub(crate) fn choose_protector(&mut self, id: ObjectId, answer: Option<Choice>) {
        let Some(player) = self.cache.get(&id).map(|c| c.controller) else {
            return;
        };
        let all = self.protectors(id);
        let chosen = match (answer, all.as_slice()) {
            (Some(Choice::Player(p)), _) => p,
            (_, []) => return,
            (_, [only]) => *only,
            _ => {
                let kind = DecisionKind::Choose {
                    source: id,
                    topic: Topic::Player,
                    flips: vec![],
                };
                let options = all.into_iter().map(Choice::Player).collect();
                return self.ask(player, kind, options, Task::Protector { player, battle: id });
            }
        };
        self.objects.get_mut(&id).unwrap().protector = Some(chosen);
        self.dirty = true;
    }

    /// Whether nobody can protect it.
    pub(crate) fn is_defenseless(&self, id: ObjectId) -> bool {
        self.protectors(id).is_empty() && self.lacks_protector(id)
    }

    /// Whether it goes to the graveyard for having no defense. A Siege waits
    /// for its triggered abilities (rules 704.5v, 704.5w).
    pub(crate) fn is_defeated(&self, id: ObjectId) -> bool {
        if self.objects[&id].counters.contains_key(counters::DEFENSE) {
            return false;
        }
        let triggered = || {
            let waits = self.waiting.iter().any(|w| w.ctx.source == id);
            waits
                || self
                    .stack
                    .iter()
                    .any(|i| i.source == id && i.kind == StackKind::Triggered)
        };
        !self.cache[&id].is_a(SIEGE) || !triggered()
    }
}
