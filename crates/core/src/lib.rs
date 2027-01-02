//! OpenMagic Stack: a rules engine for two or more players.
//!
//! The engine only knows the rules. It does no input or output, uses no clock
//! and no threads, and never calls back into your program. It stops whenever a
//! player has to choose and lists every legal option:
//!
//! ```text
//! let mut game = Game::new(db, GameConfig::default(), &decks, seed)?;
//! while let Some(decision) = game.decision() {
//!     let view = game.view(decision.player);     // what that player may see
//!     let index = pick(&view, decision);         // a person, a bot, a network...
//!     let events = game.choose(index)?;          // what happened, in order
//! }
//! ```

mod actions;
mod ahead;
mod ante;
mod attractions;
mod battles;
mod block_piles;
mod builtin;
mod card;
mod cast;
mod chars;
mod chosen;
mod coins;
mod combat;
mod combine;
mod commander;
mod companions;
mod conspiracies;
mod convert;
mod copies;
mod costs;
mod counting;
mod damage;
mod db;
mod decision;
mod destruction;
mod detours;
mod dice;
mod doors;
mod drafted;
mod drawing;
mod effects;
mod elsewhere;
mod entering;
mod event;
mod face_down;
mod foreseen;
mod foresight;
mod game;
mod glossary;
mod held;
mod history;
mod identity;
mod keywords;
mod land_mana;
mod layers;
mod leaving;
mod linked;
mod loops;
mod mana;
mod mastery;
mod merging;
mod opening;
mod pay;
mod payment;
mod phasing;
mod picking;
mod players;
mod prepared;
mod pricing;
mod question;
mod random;
mod requirements;
mod rng;
mod saying;
mod sba;
mod searching;
mod sectors;
mod special;
mod states;
mod stickers;
mod subgame;
mod subtypes;
mod tally;
mod tapped;
mod targets;
mod thrown;
mod titles;
mod tolls;
mod triggers;
mod types;
mod view;
mod voting;
mod ways;
mod wording;

pub use actions::{action_table, ActionInfo, NamedAction};
pub use ahead::AutoPayment;
pub use attractions::name_and_lights;
pub use card::*;
pub use cast::CastInfo;
pub use chars::{Characteristics, FloatingEffect, Pov, Repelled};
pub use chosen::Chosen;
pub use combat::{Attacker, Combat};
pub use commander::Commander;
pub use companions::DeckRule;
pub use conspiracies::Beginning;
pub use copies::Copied;
pub use damage::DamageSpec;
pub use db::{CardDb, Script, Sides};
pub use decision::*;
pub use dice::RollTo;
pub use drafted::{DraftNote, DraftedBy};
pub use effects::{EffectCtx, Shield};
pub use event::*;
pub use face_down::FaceDown;
pub use foreseen::{Foreseen, ForeseenPlayer};
pub use game::{Game, GameConfig, Idle, Object, Part, Player, SeatCards, SeatSetup, StackItem, StackKind, Unplayed};
pub use glossary::{glossary, terms_in, Term};
pub use keywords::{keyword_table, KeywordInfo, NamedKeyword, Takes};
pub use mana::*;
pub use mastery::Reign;
pub use merging::Component;
pub use rng::Rng;
pub use special::SpecialAction;
pub use stickers::StickerView;
pub use titles::Status;
pub use types::*;
pub use view::*;
pub use wording::{NewWord, TextBox};
