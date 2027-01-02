//! Booster drafts: everybody opens a pack, takes a card and passes the rest on, until all
//! cards are taken. Then everybody builds a deck (rule 100.2b). Bots can sit in any seat.
//!
//! ```
//! use rules_core::PlayerId;
//! use rules_draft::{CardSet, Draft, DraftSeat};
//!
//! let set: CardSet = serde_json::from_str(r#"{"code": "mine", "name": "My cards",
//!     "sheets": {"any": ["Ember Bolt", "Timber Bear", "Forest", "Mountain"]},
//!     "pack": [{"cards": 3, "from": {"any": 1}}]}"#).unwrap();
//! let seats = vec![DraftSeat::person("Ann"), DraftSeat::bot("Bot", "rules")];
//! let mut draft = Draft::open(rules_cards::full_db(), seats, &[&set, &set, &set], 7).unwrap();
//! let update = draft.handle_json(PlayerId(0), r#"{"type": "look"}"#);
//! assert!(update.contains(r#""pack":[{"#));
//! ```
//!
//! Like a game, a draft speaks JSON with each seat and trusts the caller about who is
//! talking. What comes back for a seat only holds what that player may know. See
//! `docs/DRAFT.md`.

mod build;
mod draft;
mod drafter;
mod judge;
mod message;
mod set;

pub use draft::{Advice, Draft, DraftAction, DraftCard, DraftRecord, DraftSeat, MAX_SEATS};
pub use drafter::{drafter, Drafter, DRAFTERS};
pub use judge::Judge;
pub use message::*;
pub use set::{open_packs, CardSet, Pack, Slot};
