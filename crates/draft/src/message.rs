//! The JSON messages of a draft. Everything a client sends is a [`DraftRequest`] and
//! everything it gets is a [`DraftResponse`].

use crate::draft::refusal;
use crate::*;
use rules_core::PlayerId;
use rules_formats::Deck;
use rules_session::{ErrorCode, Refusal};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum DraftRequest {
    /// Changes nothing.
    Look {},
    /// I take this card.
    Pick {
        /// That of the update with the pack.
        revision: usize,
        /// Its place in `pack`, counted from 0.
        card: usize,
    },
    /// I play with this main deck. All my other cards are the sideboard.
    Deck { main: Vec<(String, u32)> },
    /// What a bot would do here if it were a person: it goes by what is good for people, if the
    /// sets say so. Changes nothing.
    AskBot {
        #[serde(default = "best")]
        bot: String,
    },
}
fn best() -> String {
    DRAFTERS[0].into()
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DraftResponse {
    Draft(DraftUpdate),
    /// The answer to [`DraftRequest::AskBot`]. Both are `null` if there is nothing to do.
    DraftAdvice {
        revision: usize,
        /// The place of a card in `pack`.
        card: Option<usize>,
        /// A deck, once all cards are taken.
        deck: Option<Deck>,
    },
    /// Nothing changed.
    Error(Refusal),
}

/// Everything a client needs to show the draft to one seat.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DraftUpdate {
    pub seat: PlayerId,
    /// How much this seat has done. Unlike in a game, it stays the same when others do
    /// something.
    pub revision: usize,
    pub stage: Stage,
    /// From 1 on. One round is one pack for everybody.
    pub round: usize,
    pub rounds: usize,
    /// The number of the card in this round that this seat takes next, from 1 on. `null` if it
    /// has taken its last one of this round.
    pub pick: Option<usize>,
    /// Who gets the rest of the pack. `null` once all cards are taken.
    pub passes_to: Option<PlayerId>,
    pub seats: Vec<DraftSeatView>,
    /// The cards to choose from, or `null` while this seat waits for a pack.
    pub pack: Option<Vec<DraftCard>>,
    /// What this seat has taken, in that order.
    pub pool: Vec<DraftCard>,
    /// The deck of this seat, once it is finished.
    pub deck: Option<Deck>,
    /// Cards of which everybody can add as many to their deck as they like: basic lands.
    pub free_cards: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// Cards are being taken.
    Picking,
    /// All cards are taken, and not everybody has a deck.
    Building,
    /// Everybody has a deck. They can still change it until their game starts.
    Done,
}

/// What everybody may know about a seat.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DraftSeatView {
    pub name: String,
    pub bot: Option<String>,
    /// How many it has taken.
    pub cards: usize,
    /// How many packs are in front of it.
    pub packs: usize,
    /// Whether its deck is finished.
    pub ready: bool,
}

impl Draft {
    /// Answers a request from the player in this seat.
    pub fn handle(&mut self, seat: PlayerId, request: DraftRequest) -> DraftResponse {
        self.try_handle(seat, request).unwrap_or_else(DraftResponse::Error)
    }

    /// Like [`Draft::handle`] for JSON text. Always answers with JSON.
    pub fn handle_json(&mut self, seat: PlayerId, request: &str) -> String {
        let response = match serde_json::from_str(request) {
            Ok(r) => self.handle(seat, r),
            Err(e) => DraftResponse::Error(refusal(ErrorCode::BadRequest, e.to_string())),
        };
        serde_json::to_string(&response).expect("responses are plain data")
    }

    fn try_handle(&mut self, seat: PlayerId, request: DraftRequest) -> Result<DraftResponse, Refusal> {
        self.must_exist(seat)?;
        match request {
            DraftRequest::Look {} => {}
            DraftRequest::Pick { revision, card } => {
                let now = self.revision(seat);
                if revision != now {
                    let message = format!("this answers revision {revision}, the seat is at {now}");
                    return Err(refusal(ErrorCode::Stale, message));
                }
                self.pick(seat, card)?;
            }
            DraftRequest::Deck { main } => self.set_deck(seat, main)?,
            DraftRequest::AskBot { bot } => {
                let advice = self.ask_bot(seat, &bot);
                let (card, deck) = match advice.map_err(|e| refusal(ErrorCode::BadRequest, e))? {
                    Advice::Pick(card) => (Some(card), None),
                    Advice::Deck(deck) => (None, Some(deck)),
                    Advice::Wait => (None, None),
                };
                let revision = self.revision(seat);
                return Ok(DraftResponse::DraftAdvice { revision, card, deck });
            }
        }
        Ok(DraftResponse::Draft(self.view(seat)))
    }
}
