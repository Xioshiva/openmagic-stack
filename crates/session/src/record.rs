//! A game written down as its setup and every action. It serves as a save, to
//! go on playing, and as a replay, to watch again.

use crate::*;

/// Contains the seed and all decks, so it gives away hidden cards. Only show
/// it to players after the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    /// Layout of this struct.
    pub version: u32,
    /// Version of the engine that played the game.
    pub engine: String,
    /// [`Game::cards_fingerprint`]: the cards it was played with.
    #[serde(with = "text_number")]
    pub cards: u64,
    pub setup: Setup,
    pub actions: Vec<Action>,
    /// Where the game stood at the end of `actions`. Used to notice when the
    /// engine changed and the record no longer leads to the same game. Remove
    /// it if you shorten `actions` to go to an earlier moment.
    pub summary: Option<Summary>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setup {
    /// Only for information; the numbers that matter are in `config`.
    pub format: String,
    pub config: GameConfig,
    #[serde(with = "text_number")]
    pub seed: u64,
    pub seats: Vec<Seat>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// The deciding player picked this option.
    Choose(u32),
    TakeBack,
    Concede(PlayerId),
}

/// The state of a game in a few numbers, also handy for a list of saves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    pub turn: u32,
    pub step: Step,
    pub waiting_for: Option<PlayerId>,
    pub result: Option<GameResult>,
    pub battlefield: usize,
    pub players: Vec<PlayerCounts>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerCounts {
    pub life: i32,
    pub hand: usize,
    pub library: usize,
    pub graveyard: usize,
}

const VERSION: u32 = 1;
const ENGINE: &str = env!("CARGO_PKG_VERSION");

impl Session {
    pub fn summary(&self) -> Summary {
        let g = &self.game;
        Summary {
            turn: g.turn(),
            step: g.step(),
            waiting_for: self.waiting_for(),
            result: g.result(),
            battlefield: g.battlefield().len(),
            players: g
                .players()
                .iter()
                .map(|p| PlayerCounts {
                    life: p.life,
                    hand: p.hand.len(),
                    library: p.library.len(),
                    graveyard: p.graveyard.len(),
                })
                .collect(),
        }
    }

    pub fn record(&self) -> Record {
        Record {
            version: VERSION,
            engine: ENGINE.into(),
            cards: self.game.cards_fingerprint(),
            setup: self.setup.clone(),
            actions: self.actions.clone(),
            summary: Some(self.summary()),
        }
    }

    /// Plays a record again and stops where it ends. Needs the same cards and
    /// the same engine version.
    pub fn from_record(db: Arc<CardDb>, record: &Record) -> Result<Session, String> {
        if record.version != VERSION {
            return Err(format!("this record has layout {}, expected {VERSION}", record.version));
        }
        if record.engine != ENGINE {
            return Err(format!(
                "this game was played with engine {}, this is {ENGINE}",
                record.engine
            ));
        }
        let mut s = Self::from_setup(db, record.setup.clone())?;
        if record.cards != s.game.cards_fingerprint() {
            return Err("this game was played with other definitions of its cards".into());
        }
        for (i, a) in record.actions.iter().enumerate() {
            let done = match (a, s.waiting_for()) {
                (Action::Concede(p), _) => s.concede(*p),
                (_, None) => Err(Refusal::new(ErrorCode::GameOver, "the game is already over")),
                (Action::Choose(o), Some(p)) => s.choose(p, *o as usize),
                (Action::TakeBack, Some(p)) => s.take_back(p),
            };
            done.map_err(|e| format!("action {}: {e}", i + 1))?;
        }
        if record.summary.as_ref().is_some_and(|x| *x != s.summary()) {
            return Err("playing this record leads to a different game; the engine must have changed".into());
        }
        Ok(s)
    }
}

/// JavaScript rounds large numbers, so they are written as text. Plain
/// numbers can be read too.
pub mod text_number {
    use serde::{de::Error, Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(n: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(n)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Either {
            Number(u64),
            Text(String),
        }
        match Either::deserialize(d)? {
            Either::Number(n) => Ok(n),
            Either::Text(t) => t.parse().map_err(D::Error::custom),
        }
    }
}
