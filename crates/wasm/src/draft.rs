//! Booster drafts for JavaScript, see `docs/DRAFT.md`.

use super::*;
use rules_draft::{CardSet, Draft, DraftRecord, DraftSeat, DRAFTERS};

/// What [`DraftSession::new`] expects.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewDraft {
    /// One set for each round.
    sets: Vec<CardSet>,
    #[serde(with = "text_number")]
    seed: u64,
    seats: Vec<DraftSeat>,
}

/// A booster draft with its bots, up to the decks. Play with them in a [`GameSession`] of the
/// format `limited`.
#[wasm_bindgen]
pub struct DraftSession {
    draft: Draft,
}

#[wasm_bindgen]
impl DraftSession {
    /// Starts a draft from `{"sets": [...], "seed", "seats": [{"name", "bot"}]}`, with one set
    /// for each round and the cards in use.
    #[wasm_bindgen(constructor)]
    pub fn new(setup: &str) -> Outcome<DraftSession> {
        let new: NewDraft = read(setup)?;
        let sets: Vec<&CardSet> = new.sets.iter().collect();
        let draft = Draft::open(db(), new.seats, &sets, new.seed).map_err(fail)?;
        Ok(DraftSession { draft })
    }

    /// Goes on with a draft from [`DraftSession::record`].
    #[wasm_bindgen(js_name = fromRecord)]
    pub fn from_record(record: &str) -> Outcome<DraftSession> {
        let record: DraftRecord = read(record)?;
        let draft = Draft::from_record(db(), record).map_err(fail)?;
        Ok(DraftSession { draft })
    }

    /// The draft so far, to save it. It gives away everybody's cards.
    pub fn record(&self) -> String {
        write(self.draft.record())
    }

    /// Answers a request from the player in this seat.
    pub fn handle(&mut self, seat: u8, request: &str) -> String {
        self.draft.handle_json(PlayerId(seat), request)
    }

    /// The deck of a seat with its sideboard, or `undefined` while it has none. Only for
    /// starting the games: it gives away the cards of others.
    pub fn deck(&self, seat: u8) -> Option<String> {
        self.draft.deck(PlayerId(seat)).map(|deck| write(&deck))
    }
}

/// The names of the bots that can draft, the best one first.
#[wasm_bindgen(js_name = draftBots)]
pub fn draft_bots() -> String {
    write(&DRAFTERS)
}
