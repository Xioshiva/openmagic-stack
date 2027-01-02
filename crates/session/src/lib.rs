//! One game, or a match of several, with everything a program around it needs:
//! named seats, a log, JSON messages, and a record for saves and replays.
//!
//! ```text
//! let mut s = Session::start(db, &DeckRules::sixty_card(), seats, seed)?;
//! let reply = s.handle_json(PlayerId(0), r#"{"type": "look"}"#);
//! ```
//!
//! The session trusts the caller about who is talking: a server decides which
//! seat a connection belongs to and passes it in. What comes back for a seat
//! only holds what that player may know. See `docs/SESSION.md`.

use rules_core::*;
use rules_formats::{Deck, DeckRules, Format};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

mod after;
mod auto;
mod foresee;
mod matches;
mod message;
mod payment;
mod record;
use after::After;
pub use after::AfterView;
pub use auto::*;
pub use foresee::*;
pub use matches::*;
pub use message::*;
pub use record::*;

/// The version of the JSON messages. It goes up when a program that was written for the
/// old ones could stop working. New fields, requests and kinds of decisions or events
/// don't change it. `CHANGELOG.md` has them all.
pub const MESSAGES: u32 = 1;

/// No real deck comes close, with everything beside it. Stops a typo or a hostile client from using up the memory.
pub const MAX_DECK: u64 = 2_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seat {
    pub name: String,
    pub deck: Deck,
    /// Which computer player sits here. The session only remembers it; the
    /// program around it makes the bot play.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Session {
    game: Game,
    setup: Setup,
    actions: Vec<Action>,
    log: Vec<LogEntry>,
    /// The turn and step in which each seat last tapped something for mana
    /// without anything to pay, for [`Session::automatic`].
    tapped: Vec<Option<(u32, Step)>>,
    /// What each seat shows once the game is over.
    after: Vec<After>,
}

#[derive(Clone, Debug)]
struct LogEntry {
    event: Event,
    text: Option<String>,
}

impl Session {
    /// Checks the decks against the format and starts the game. The seed
    /// decides every shuffle, so keep it from the players.
    pub fn start(db: Arc<CardDb>, format: &dyn Format, seats: Vec<Seat>, seed: u64) -> Result<Session, String> {
        Self::start_with(db, format, seats, seed, None)
    }

    /// The same, where `first` takes the first turn. Without it, it is chosen at random.
    pub fn start_with(
        db: Arc<CardDb>,
        format: &dyn Format,
        seats: Vec<Seat>,
        seed: u64,
        first: Option<PlayerId>,
    ) -> Result<Session, String> {
        let setup = Setup::checked(&db, format, seats, seed, first)?;
        Self::from_setup(db, setup)
    }

    fn from_setup(db: Arc<CardDb>, setup: Setup) -> Result<Session, String> {
        if setup.best_of != 1 {
            return Err("this is a match of several games and not a single one".into());
        }
        if let Some(s) = setup.seats.iter().find(|s| s.deck.size() > MAX_DECK) {
            return Err(format!("the deck of {} has more than {MAX_DECK} cards", s.name));
        }
        let seat = |s: &Seat| SeatCards {
            deck: s.deck.main.clone(),
            commanders: s.deck.commanders.clone(),
            sideboard: s.deck.sideboard.clone(),
            attractions: s.deck.attractions.clone(),
            stickers: s.deck.stickers.clone(),
            drafted: s.deck.drafted.clone(),
        };
        let seats: Vec<_> = setup.seats.iter().map(seat).collect();
        let mut game = Game::with_seats(db, setup.config.clone(), &seats, setup.seed)?;
        let events = game.take_events();
        let mut s = Session {
            game,
            tapped: vec![None; setup.seats.len()],
            after: vec![After::default(); setup.seats.len()],
            setup,
            actions: vec![],
            log: vec![],
        };
        s.append(events);
        Ok(s)
    }

    /// The real game, with everything hidden in it. Do not hand it to players.
    pub fn game(&self) -> &Game {
        &self.game
    }
    pub fn seats(&self) -> &[Seat] {
        &self.setup.seats
    }
    /// Grows by one with every action. An answer names the revision it was
    /// made for, so a late or doubled answer cannot hit the next decision.
    pub fn revision(&self) -> usize {
        self.actions.len()
    }
    /// Whose decision the game waits for. Empty when it is over.
    pub fn waiting_for(&self) -> Option<PlayerId> {
        self.game.decision().map(|d| d.player)
    }
    pub fn result(&self) -> Option<GameResult> {
        self.game.result()
    }

    /// Everything that happened, as lines of text. It tells hidden things too, so it is
    /// for the time after the game. [`Session::update`] has what a seat may know.
    pub fn log(&self) -> impl Iterator<Item = &str> {
        self.log.iter().filter_map(|e| e.text.as_deref())
    }

    /// Picks an option of the current decision.
    pub fn choose(&mut self, seat: PlayerId, option: usize) -> Result<(), Refusal> {
        self.must_decide(seat)?;
        self.note_taps(seat, option);
        let events = self.game.choose(option).map_err(Refusal::illegal)?;
        self.done(Action::Choose(option as u32), events);
        Ok(())
    }

    /// Lets a bot decide: `pick` gets the view and the decision and returns
    /// the number of an option. Fits `rules_bots::Agent::choose`.
    pub fn choose_with(
        &mut self,
        seat: PlayerId,
        pick: impl FnOnce(&PlayerView, &Decision) -> usize,
    ) -> Result<(), Refusal> {
        let option = self.picked(seat, pick)?;
        self.choose(seat, option)
    }

    fn picked(&self, seat: PlayerId, pick: impl FnOnce(&PlayerView, &Decision) -> usize) -> Result<usize, Refusal> {
        self.must_decide(seat)?;
        let view = self.game.view(seat);
        Ok(pick(&view, view.decision.as_ref().expect("it is this seat's decision")))
    }

    /// Whether the player can undo the spell or ability they are announcing.
    pub fn can_take_back(&self, seat: PlayerId) -> bool {
        self.waiting_for() == Some(seat) && self.game.can_take_back()
    }

    pub fn take_back(&mut self, seat: PlayerId) -> Result<(), Refusal> {
        self.must_decide(seat)?;
        let events = self.game.take_back().map_err(Refusal::illegal)?;
        self.done(Action::TakeBack, events);
        Ok(())
    }

    /// Works at any time, also while somebody else decides.
    pub fn concede(&mut self, seat: PlayerId) -> Result<(), Refusal> {
        let events = self.game.concede(seat).map_err(Refusal::illegal)?;
        self.done(Action::Concede(seat), events);
        Ok(())
    }

    fn must_decide(&self, seat: PlayerId) -> Result<(), Refusal> {
        match self.waiting_for() {
            Some(p) if p == seat => Ok(()),
            Some(p) => Err(Refusal::new(ErrorCode::NotYourDecision, format!("{p} has to decide"))),
            None => Err(Refusal::new(ErrorCode::GameOver, "the game is over")),
        }
    }

    fn done(&mut self, action: Action, events: Vec<Event>) {
        self.actions.push(action);
        self.append(events);
    }

    fn append(&mut self, events: Vec<Event>) {
        for event in events {
            // Names have to be looked up now: objects are forgotten later.
            let text = self.game.describe_event(&event);
            self.log.push(LogEntry { event, text });
        }
    }
}
