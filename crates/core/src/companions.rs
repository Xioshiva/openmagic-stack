//! Companions (rule 702.139): a card from outside the game that a player shows
//! before the game, if their deck is built for it, and can pay for later.

use crate::card::Filter;
use crate::chars::Pov;
use crate::decision::{Choice, DecisionKind};
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What a card asks of the starting deck, which includes the commander.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeckRule {
    /// Every card is like this.
    Every(Filter),
    /// All cards that are like this have different names.
    DifferentNames(Filter),
    /// All cards that are like this have a card type in common.
    SharedType(Filter),
    /// So many cards more than a deck needs, see [`GameConfig::min_deck`].
    Larger(u32),
}

impl Game {
    fn deck_fits(&self, p: PlayerId, companion: ObjectId, rule: &DeckRule) -> bool {
        let leaders = self.commanders.iter().filter(|c| c.owner == p).map(|c| c.object);
        let deck: Vec<ObjectId> = self.player(p).library.iter().copied().chain(leaders).collect();
        let look = self.look();
        let like = |f: &Filter| {
            let pov = Pov::new(p, companion);
            let all = deck.iter().filter(|id| look.matches(**id, f, pov));
            all.filter_map(|id| look.chars(*id)).collect::<Vec<_>>()
        };
        match rule {
            DeckRule::Every(f) => like(f).len() == deck.len(),
            DeckRule::DifferentNames(f) => {
                let mut names = BTreeSet::new();
                like(f).iter().all(|c| names.insert(&c.name))
            }
            DeckRule::SharedType(f) => {
                let all = like(f);
                all.is_empty() || CardType::ALL.iter().any(|t| all.iter().all(|c| c.is(*t)))
            }
            DeckRule::Larger(n) => deck.len() >= (self.config.min_deck + n) as usize,
        }
    }

    fn possible_companions(&self, p: PlayerId) -> Vec<ObjectId> {
        let mut cards = BTreeSet::new();
        let fits = |id: &ObjectId| {
            let card = self.objects[id].card;
            let rule = self.db.card(card).companion.as_ref();
            rule.is_some_and(|r| self.deck_fits(p, *id, r)) && cards.insert(card)
        };
        self.player(p).outside.iter().copied().filter(fits).collect()
    }

    /// The one that they showed, as long as it is not used.
    pub(crate) fn companion(&self, p: PlayerId) -> Option<ObjectId> {
        self.player(p).companion.filter(|id| self.objects.contains_key(id))
    }

    /// Everybody can show one (rule 103.2b), before they see any of their cards.
    pub(crate) fn choose_companions(&mut self, mut waiting: Vec<PlayerId>, answer: Option<Choice>) {
        if let Some(choice) = answer {
            let p = waiting.remove(0);
            if let Choice::Object(id) = choice {
                self.players[p.0 as usize].companion = Some(id);
                self.reveal(p, id);
            }
        }
        while let Some(&p) = waiting.first() {
            let all = self.possible_companions(p);
            if !all.is_empty() {
                let options = all.into_iter().map(Choice::Object).chain([Choice::Done]).collect();
                return self.ask(p, DecisionKind::Companion, options, Task::Companions(waiting));
            }
            waiting.remove(0);
        }
        for p in self.apnap() {
            self.draw_hand(p);
        }
    }
}
