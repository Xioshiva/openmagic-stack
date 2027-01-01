//! Conspiracies (rule 315): cards from the sideboard that a player puts into the
//! command zone before the game. They act from there like emblems and never leave.
//! Also how the game begins once everybody has put theirs there.

use crate::card::*;
use crate::companions::DeckRule;
use crate::decision::{Choice, DecisionKind};
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::face_down::FaceDown;
use crate::game::*;
use crate::opening::Opening;
use crate::picking::PILES;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What a conspiracy changes about how the game starts (rule 315.5a).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Beginning {
    /// What the starting deck has to be like.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deck: Option<DeckRule>,
    /// How many cards less a deck needs. [`GameConfig`] is not changed: the
    /// format has to look at it when it checks decks.
    #[serde(skip_serializing_if = "none")]
    pub smaller_deck: u32,
    /// The size of the starting hand.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hand: Option<u32>,
    /// More hands of the same size are drawn, and only one is kept.
    #[serde(skip_serializing_if = "none")]
    pub more_hands: u32,
    /// The player takes the first turn.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub starts: bool,
    /// There are as many of these cards outside the game as the player needs.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub endless: Vec<String>,
}

fn none(n: &u32) -> bool {
    *n == 0
}

/// Of these hands the player keeps one, before mulligans.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Hands {
    pub player: PlayerId,
    source: ObjectId,
    /// The one that is best so far comes first.
    hands: Vec<Vec<ObjectId>>,
}

impl CardDef {
    /// Whether it starts the game face down (rule 702.106).
    fn has_agenda(&self) -> bool {
        let agenda =
            |k: &Keyword| matches!(k, Keyword::Named(k) if k.name == "hidden_agenda" || k.name == "double_agenda");
        self.keywords.iter().any(agenda)
    }
}

impl Game {
    pub(crate) fn is_conspiracy(&self, o: &Object) -> bool {
        o.zone == Zone::Command && !o.card.is_built_in() && self.db.card(o.card).is(CardType::Conspiracy)
    }

    /// What this player's face-up conspiracies say about the start of the game.
    fn beginnings(&self, p: PlayerId) -> impl Iterator<Item = (ObjectId, &Beginning)> {
        let mine = self.player(p).command.iter().map(|id| &self.objects[id]);
        let mine = mine.filter(|o| self.is_conspiracy(o) && o.face_down.is_none());
        mine.filter_map(|o| Some((o.id, self.db.card(o.card).beginning.as_deref()?)))
    }

    /// How many cards a hand has at the start of the game.
    pub(crate) fn starting_hand(&self, p: PlayerId) -> u32 {
        let said = self.beginnings(p).filter_map(|(_, b)| b.hand).last();
        said.unwrap_or(self.config.starting_hand)
    }

    fn possible_conspiracies(&self, p: PlayerId) -> Vec<ObjectId> {
        let mut cards = BTreeSet::new();
        let fits = |id: &ObjectId| {
            let card = self.objects[id].card;
            let def = self.db.card(card);
            let rule = def.beginning.as_ref().and_then(|b| b.deck.as_ref());
            def.is(CardType::Conspiracy) && rule.is_none_or(|r| self.deck_fits(p, *id, r)) && cards.insert(card)
        };
        self.player(p).outside.iter().copied().filter(fits).collect()
    }

    /// Everybody puts any number of them into the command zone (rule 103.2e).
    pub(crate) fn choose_conspiracies(&mut self, mut waiting: Vec<PlayerId>, answer: Option<Choice>) {
        match answer {
            Some(Choice::Object(id)) => {
                let p = waiting[0];
                self.agenda.push(Task::Conspiracies(waiting));
                return self.begin_conspiracy(p, id);
            }
            Some(_) => {
                waiting.remove(0);
            }
            None => {}
        }
        while let Some(&p) = waiting.first() {
            let all = self.possible_conspiracies(p);
            if !all.is_empty() {
                let options = all.into_iter().map(Choice::Object).chain([Choice::Done]).collect();
                return self.ask(p, DecisionKind::Conspiracy, options, Task::Conspiracies(waiting));
            }
            waiting.remove(0);
        }
        self.settle_first_player();
    }

    fn begin_conspiracy(&mut self, p: PlayerId, id: ObjectId) {
        let def = self.db.card(self.objects[&id].card).clone();
        let secret = def.has_agenda();
        let to = Move {
            face_down: secret.then_some(FaceDown::Agenda),
            ..Move::new(id, Zone::Command)
        };
        let Some(Some(id)) = self.move_objects(vec![to]).first().copied() else {
            return;
        };
        let mut queue = vec![];
        for a in def.all_abilities() {
            if let Ability::AsEnters(effects) = &**a {
                queue.extend(effects.clone());
            }
        }
        for name in def.beginning.iter().flat_map(|b| &b.endless) {
            let Some(card) = self.db.find(name) else { continue };
            if self.player(p).endless.contains(&card) {
                continue;
            }
            self.players[p.0 as usize].endless.push(card);
            self.one_more_outside(card, p);
        }
        if !queue.is_empty() {
            let ctx = EffectCtx::new(id, p);
            let queue = queue.into();
            self.agenda.push(Task::Effects { ctx, queue });
        }
    }

    /// There are always more of some cards outside the game.
    pub(crate) fn one_more_outside(&mut self, card: CardId, p: PlayerId) {
        if self.player(p).endless.contains(&card) {
            let id = self.new_object(card, p, Zone::Outside);
            self.players[p.0 as usize].outside.push(id);
        }
    }

    /// "You are the starting player." One of them at random, if there are more.
    fn settle_first_player(&mut self) {
        let all = self.apnap();
        let mut start: Vec<PlayerId> = all
            .into_iter()
            .filter(|p| self.beginnings(*p).any(|(_, b)| b.starts))
            .collect();
        self.rng.shuffle(&mut start);
        if let Some(&p) = start.first().filter(|p| **p != self.first) {
            (self.active, self.regular, self.first) = (p, p, p);
            self.events.push(Event::GameStarted { first: p });
        }
    }

    /// Everybody shuffles and draws, and then mulligans begin (rules 103.3 to 103.5).
    pub(crate) fn deal(&mut self) {
        let mut choose = vec![];
        for p in self.apnap() {
            let basic = |id: &ObjectId| {
                let card = self.db.card(self.objects[id].card);
                card.is(CardType::Land) && card.supertypes.contains(&Supertype::Basic)
            };
            let all_used = self.player(p).outside.iter().all(basic);
            self.players[p.0 as usize].pool_used = all_used;
            self.shuffle(p);
        }
        if self.config.ante {
            self.put_at_stake();
        }
        for p in self.apnap() {
            let mut attractions = std::mem::take(&mut self.players[p.0 as usize].attractions);
            if !attractions.is_empty() {
                self.rng.shuffle(&mut attractions);
                self.players[p.0 as usize].attractions = attractions;
            }
            self.draw_hand(p);
            let more: Vec<(ObjectId, u32)> = self.beginnings(p).map(|(id, b)| (id, b.more_hands)).collect();
            let mut hands = vec![self.player(p).hand.clone()];
            for (_, n) in &more {
                for _ in 0..*n {
                    let before = self.player(p).hand.len();
                    self.draw_hand(p);
                    hands.push(self.player(p).hand[before..].to_vec());
                }
            }
            if let Some((source, _)) = more.iter().find(|(_, n)| *n > 0) {
                choose.push(Hands {
                    player: p,
                    source: *source,
                    hands,
                });
            }
        }
        self.agenda.push(Task::BeginTurn(self.first));
        self.agenda.extend(self.after_restart.take().map(|t| *t));
        self.agenda.push(Task::Opening(Opening::new(self.apnap())));
        self.agenda.push(Task::Mulligans {
            waiting: self.apnap(),
            again: vec![],
        });
        self.agenda.extend(choose.into_iter().rev().map(Task::Hands));
    }

    /// Two hands at a time are compared. The ones that aren't kept go back.
    pub(crate) fn keep_one_hand(&mut self, mut h: Hands, answer: Option<Choice>) {
        if let Some(a) = answer {
            let first = a == Choice::Word(PILES[0].into());
            let back = h.hands.remove(first as usize);
            let back = back.into_iter().map(|id| Move::new(id, Zone::Library)).collect();
            self.move_objects(back);
            if h.hands.len() == 1 {
                return self.shuffle(h.player);
            }
        }
        let kind = DecisionKind::ChoosePile {
            source: h.source,
            piles: [h.hands[0].clone(), h.hands[1].clone()],
            then: vec![],
        };
        let options = PILES.map(|w| Choice::Word(w.into())).to_vec();
        self.ask(h.player, kind, options, Task::Hands(h));
    }

    /// "The first upkeep" of these players together.
    pub(crate) fn is_first_upkeep(&self, of: &[PlayerId]) -> bool {
        let begun = of.iter().flat_map(|p| self.player(*p).upkeeps);
        begun.filter(|t| *t > 0).count() == 1
    }

    /// Everybody sees what was hidden when the game ends or its owner leaves
    /// (rule 702.106e).
    pub(crate) fn show_agendas(&mut self, of: &[PlayerId]) {
        for p in of {
            for id in self.player(*p).command.clone() {
                let Some(o) = self.objects.get(&id).filter(|o| o.face_down.is_some()) else {
                    continue;
                };
                let card = o.true_face();
                self.events.push(Event::Revealed {
                    player: *p,
                    object: id,
                    card,
                });
            }
        }
    }
}
