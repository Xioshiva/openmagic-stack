//! Cards that do something from the opening hand, before the first turn
//! (rule 103.6).

use crate::card::*;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// A card and one of its abilities.
type Used = (ObjectId, Arc<Ability>);

/// The players who use such cards, one after the other.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Opening {
    /// Who has not finished, the one who acts now first.
    pub waiting: Vec<PlayerId>,
    /// What the current player used, or did not want to use for now. They are
    /// asked about the latter once more whenever they use something, so they
    /// can choose any order.
    used: Vec<Used>,
    passed: Vec<Used>,
    asked: Option<Used>,
}

impl Opening {
    /// The starting player acts first.
    pub fn new(waiting: Vec<PlayerId>) -> Opening {
        Opening {
            waiting,
            used: vec![],
            passed: vec![],
            asked: None,
        }
    }
}

impl Game {
    pub(crate) fn go_on_opening(&mut self, mut o: Opening, answer: Option<Choice>) {
        let asked = o.asked.take();
        if let Some((card, ability)) = asked {
            let Ability::OpeningHand { effects, .. } = &*ability else {
                return;
            };
            if answer == Some(Choice::Yes) {
                let player = o.waiting[0];
                let ctx = EffectCtx::new(card, player);
                let queue = effects.clone().into();
                o.used.push((card, ability));
                o.passed.clear();
                self.agenda.push(Task::Opening(o));
                self.agenda.push(Task::Effects { ctx, queue });
                return;
            }
            o.passed.push((card, ability));
        }
        self.refresh();
        while let Some(&player) = o.waiting.first() {
            if let Some((card, ability)) = self.used_from_opening_hand(player, &o) {
                let Ability::OpeningHand { effects, .. } = &*ability else {
                    return;
                };
                let kind = DecisionKind::May {
                    triggered: false,
                    source: card,
                    effects: effects.clone(),
                };
                o.asked = Some((card, ability));
                self.ask(player, kind, vec![Choice::Yes, Choice::No], Task::Opening(o));
                return;
            }
            o = Opening::new(o.waiting.split_off(1));
        }
    }

    /// The cards that do something any time this player could mulligan, with
    /// what they do (rule 103.5b).
    pub(crate) fn used_at_mulligans(&self, player: PlayerId) -> Vec<(ObjectId, Vec<Effect>)> {
        let look = self.look();
        let mut out = vec![];
        for &card in &self.player(player).hand {
            for a in look.chars(card).iter().flat_map(|c| &c.abilities) {
                if let Ability::OpeningHand {
                    effects,
                    any_mulligan: true,
                    ..
                } = &**a
                {
                    out.push((card, effects.clone()));
                }
            }
        }
        out
    }

    /// The next card that this player can use.
    fn used_from_opening_hand(&self, player: PlayerId, o: &Opening) -> Option<Used> {
        let look = self.look();
        for &card in &self.player(player).hand {
            for a in look.chars(card).iter().flat_map(|c| &c.abilities) {
                let Ability::OpeningHand {
                    condition,
                    any_mulligan: false,
                    ..
                } = &**a
                else {
                    continue;
                };
                let new = (card, a.clone());
                let ctx = EffectCtx::new(card, player);
                if !o.used.contains(&new)
                    && !o.passed.contains(&new)
                    && condition.as_ref().is_none_or(|c| look.condition(c, &ctx))
                {
                    return Some(new);
                }
            }
        }
        None
    }
}
