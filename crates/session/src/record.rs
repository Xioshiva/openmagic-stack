//! A game or a match written down as its setup and every action. It serves as a save, to
//! go on playing, and as a replay, to watch again.

use crate::message::Table;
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
    /// More than 1 if it is a [`Match`] of several games.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub best_of: u32,
    /// With the decks as they are at the start.
    pub seats: Vec<Seat>,
}

fn one() -> u32 {
    1
}
fn is_one(n: &u32) -> bool {
    *n == 1
}

impl Setup {
    /// A single game, if the format allows it.
    pub(crate) fn checked(
        db: &CardDb,
        format: &dyn Format,
        seats: Vec<Seat>,
        seed: u64,
        first: Option<PlayerId>,
    ) -> Result<Setup, String> {
        let allowed = format.players();
        if !allowed.contains(&seats.len()) {
            return Err(format!(
                "{} is for {} to {} players, not {}",
                format.name(),
                allowed.start(),
                allowed.end(),
                seats.len()
            ));
        }
        for s in &seats {
            if let Some(p) = format.check(&s.deck, db).first() {
                return Err(format!("the deck of {}: {}", s.name, p.message));
            }
        }
        let mut config = format.config();
        config.first_player = first.or(config.first_player);
        Ok(Setup {
            format: format.id().into(),
            config,
            seed,
            best_of: 1,
            seats,
        })
    }
}

/// The two parts of a deck that change between the games of a [`Match`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeckLists {
    pub main: Vec<(String, u32)>,
    pub sideboard: Vec<(String, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// The deciding player picked this option.
    Choose(u32),
    TakeBack,
    Concede(PlayerId),
    /// Plays the next game of the match with these lists, or with the same deck as before.
    Sideboard {
        seat: PlayerId,
        #[serde(default, flatten, skip_serializing_if = "Option::is_none")]
        lists: Option<DeckLists>,
    },
    ConcedeMatch(PlayerId),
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
    /// How many games each of them has won, in a [`Match`] of several games. The rest is
    /// about the last one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wins: Vec<u32>,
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
            wins: vec![],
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
        check_version(record)?;
        let mut s = Self::from_setup(db, record.setup.clone())?;
        let cards = s.game.cards_fingerprint();
        replay(&mut s, cards, record)?;
        Ok(s)
    }
}

pub(crate) fn check_version(record: &Record) -> Result<(), String> {
    if record.version != VERSION {
        return Err(format!("this record has layout {}, expected {VERSION}", record.version));
    }
    if record.engine != ENGINE {
        return Err(format!(
            "this game was played with engine {}, this is {ENGINE}",
            record.engine
        ));
    }
    Ok(())
}

/// Does everything again in a game that has just begun with the same setup.
pub(crate) fn replay(table: &mut impl Table, cards: u64, record: &Record) -> Result<(), String> {
    if record.cards != cards {
        return Err("this game was played with other definitions of its cards".into());
    }
    for (i, a) in record.actions.iter().enumerate() {
        let seat = match a {
            Action::Concede(p) | Action::ConcedeMatch(p) | Action::Sideboard { seat: p, .. } => Some(*p),
            Action::Choose(_) | Action::TakeBack => table.waiting_for(),
        };
        let done = match seat {
            Some(p) if (p.0 as usize) < table.seats() => table.act(p, a.clone()),
            Some(p) => Err(Refusal::new(ErrorCode::UnknownSeat, format!("there is no {p}"))),
            None => Err(Refusal::new(ErrorCode::GameOver, "the game is already over")),
        };
        done.map_err(|e| format!("action {}: {e}", i + 1))?;
    }
    if record.summary.as_ref().is_some_and(|x| *x != table.summary()) {
        return Err("playing this record leads to a different game; the engine must have changed".into());
    }
    Ok(())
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
