//! Everything the engine can do behind one function, for programs in any language:
//! [`Host::handle`] takes a request as JSON and answers with JSON. A host runs as many
//! games as you like and lets its own bots play in them.
//!
//! ```
//! let mut host = rules_host::Host::new();
//! let started = host.handle(r#"{"type": "start", "seed": 1, "seats": [
//!     {"name": "Ann", "deck": "red-green"}, {"name": "Bot", "deck": "red-green", "bot": "rules"}]}"#);
//! assert!(started.contains(r#""game":1"#));
//! let update = host.handle(r#"{"type": "look", "game": 1, "seat": 0}"#);
//! assert!(update.contains(r#""question":"#));
//! ```
//!
//! `docs/HOST.md` lists the requests. `rules-cli serve` is this over standard input and
//! output, `crates/ffi` is this as a C library.

use rules_cards::{MAGIC_DECKS, MAGIC_FORMATS, MAGIC_POOLS, MAGIC_SETS};
use rules_core::*;
use rules_formats::{CardIndex, CardSearch, Deck, DeckRules, Format};
use rules_session::{Match, Record, Seat, MESSAGES};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::hash::{BuildHasher, RandomState};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

mod drafts;
mod table;
pub use table::Table;

/// What a host is asked besides the requests for a seat, which go to the game as they are.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Order {
    /// Who is there, in which version.
    Hello {},
    Start(Start),
    /// Goes on with a saved game.
    Load {
        record: Box<Record>,
        #[serde(default = "yes")]
        play_bots: bool,
    },
    /// The game so far, to save it. It gives away hidden cards.
    Record {
        game: u32,
    },
    /// Lets bots decide until a person has to, the game is over or the limit is reached.
    PlayBots {
        game: u32,
        #[serde(default = "no_limit")]
        limit: u32,
    },
    /// Which option a bot would pick for whoever has to decide.
    AskBot {
        game: u32,
        #[serde(default = "best_bot")]
        bot: String,
    },
    /// Forgets a game.
    Close {
        game: u32,
    },
    Card {
        name: String,
    },
    Search {
        search: CardSearch,
    },
    /// Explains words on cards.
    Terms {
        text: String,
    },
    Formats {},
    Bots {},
    /// The ready-made decks, all or those that a format allows.
    Decks {
        format: Option<String>,
    },
    ReadDeck {
        deck: DeckIn,
    },
    CheckDeck {
        format: String,
        deck: DeckIn,
    },
    /// The sets that come with the engine, to draft them.
    Sets {},
    StartDraft(drafts::StartDraft),
    /// Goes on with a saved draft.
    LoadDraft {
        record: rules_draft::DraftRecord,
    },
    /// The draft so far, to save it. It gives away everybody's cards.
    DraftRecord {
        draft: u32,
    },
    /// The decks of all seats, to start games with them.
    DraftDecks {
        draft: u32,
    },
    /// Forgets a draft.
    CloseDraft {
        draft: u32,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    #[serde(default = "open")]
    format: String,
    /// A number, or a text for numbers that JSON cannot hold in every language.
    #[serde(default)]
    seed: Option<Seed>,
    first_player: Option<PlayerId>,
    /// 3 for a match that somebody wins with two games, and so on.
    #[serde(default = "one")]
    best_of: u32,
    seats: Vec<SeatIn>,
    /// Whether bots answer by themselves as soon as it is their turn to.
    #[serde(default = "yes")]
    play_bots: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Seed {
    Number(u64),
    Text(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SeatIn {
    #[serde(default)]
    name: Option<String>,
    deck: DeckIn,
    #[serde(default)]
    bot: Option<String>,
}

/// A deck as an object, as a list in a text, or the name of a ready-made one.
#[derive(Deserialize)]
#[serde(transparent)]
struct DeckIn(Value);

fn yes() -> bool {
    true
}
fn one() -> u32 {
    1
}
fn no_limit() -> u32 {
    u32::MAX
}
fn open() -> String {
    "open".into()
}
fn best_bot() -> String {
    rules_bots::NAMES[0].into()
}

/// Why a request was refused.
struct Refused {
    code: &'static str,
    message: String,
}

impl Refused {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        let message = message.into();
        Refused { code, message }
    }
}

/// Something about the decks, the seats or the cards.
impl From<String> for Refused {
    fn from(message: String) -> Self {
        Refused::new("bad_setup", message)
    }
}

type Answer = Result<Value, Refused>;

/// Runs games for a program in any language.
pub struct Host {
    db: Arc<CardDb>,
    formats: Vec<DeckRules>,
    index: Option<CardIndex>,
    games: BTreeMap<u32, Table>,
    drafts: BTreeMap<u32, drafts::Drafting>,
    /// The number of the last game or draft.
    latest: u32,
}

impl Default for Host {
    fn default() -> Self {
        Host::new()
    }
}

impl Host {
    /// With all cards that come with the engine.
    pub fn new() -> Self {
        Host::with_cards(rules_cards::full_db())
    }

    /// With these cards, as `rules_cards::build_db` makes them.
    pub fn with_cards(db: Arc<CardDb>) -> Self {
        Host {
            db,
            formats: rules_formats::formats(MAGIC_FORMATS, MAGIC_POOLS).expect("the formats are valid"),
            index: None,
            games: BTreeMap::new(),
            drafts: BTreeMap::new(),
            latest: 0,
        }
    }

    /// Answers a request. Both are JSON texts. It always answers, with
    /// `{"type": "error", "code", "message"}` if the request can't be fulfilled.
    pub fn handle(&mut self, request: &str) -> String {
        let fields: Result<Map<String, Value>, _> = serde_json::from_str(request);
        let mut fields = match fields {
            Ok(f) => f,
            Err(e) => return said(None, &error("bad_request", &e.to_string())),
        };
        let id = fields.remove("id");
        let number = |of: &str| fields.get(of).and_then(Value::as_u64).map(|n| n as u32);
        let (game, draft) = (number("game"), number("draft"));
        let answer = catch_unwind(AssertUnwindSafe(|| self.answer(fields)));
        said(
            id,
            &answer.unwrap_or_else(|panic| {
                // The rest of the program goes on, but not this game or draft.
                if let Some(table) = game.and_then(|g| self.games.get_mut(&g)) {
                    table.broken = true;
                }
                if let Some(drafting) = draft.and_then(|d| self.drafts.get_mut(&d)) {
                    drafting.broken = true;
                }
                let text = panic.downcast_ref::<String>().map(String::as_str);
                let text = text.or(panic.downcast_ref::<&str>().copied()).unwrap_or("unknown");
                error(
                    "crash",
                    &format!("a mistake in the engine, please report it with the record: {text}"),
                )
            }),
        )
    }

    fn answer(&mut self, mut fields: Map<String, Value>) -> String {
        let answer = match fields.remove("seat") {
            Some(seat) => self.for_seat(seat, fields),
            None => self.for_host(fields).map(|v| v.to_string()),
        };
        answer.unwrap_or_else(|e| error(e.code, &e.message))
    }

    /// The rest of the request is for the game or the draft.
    fn for_seat(&mut self, seat: Value, mut fields: Map<String, Value>) -> Result<String, Refused> {
        let seat: PlayerId = read(seat).map_err(|e| Refused::new("bad_request", format!("seat: {}", e.message)))?;
        if let Some(draft) = fields.remove("draft") {
            return self.draft_for_seat(read(draft)?, seat, &Value::Object(fields).to_string());
        }
        let game = fields
            .remove("game")
            .ok_or_else(|| Refused::new("bad_request", "`game` is missing"))?;
        let request = Value::Object(fields).to_string();
        let db = self.db.clone();
        self.table(read(game)?)?.handle(&db, seat, &request).map_err(crashed)
    }

    fn table(&mut self, game: u32) -> Result<&mut Table, Refused> {
        let found = self.games.get_mut(&game);
        found.ok_or_else(|| Refused::new("unknown_game", format!("there is no game {game}")))
    }

    fn for_host(&mut self, fields: Map<String, Value>) -> Answer {
        Ok(match read::<Order>(Value::Object(fields))? {
            Order::Hello {} => json!({
                "type": "hello",
                "engine": env!("CARGO_PKG_VERSION"),
                "messages": MESSAGES,
                "cards": self.db.names().filter(|(id, _)| !self.db.is_token(*id)).count(),
            }),
            Order::Start(start) => {
                let play_bots = start.play_bots;
                let game = self.start(start)?;
                self.sit_down(game, play_bots)?
            }
            Order::Load { record, play_bots } => {
                let find = |id: &str| self.format(id).ok().map(|f| Arc::new(f.clone()) as Arc<dyn Format>);
                let game = Match::from_record(self.db.clone(), &record, find)?;
                self.sit_down(game, play_bots)?
            }
            Order::Record { game } => {
                json!({"type": "record", "game": game, "record": self.table(game)?.game().record()})
            }
            Order::PlayBots { game, limit } => {
                let db = self.db.clone();
                let table = self.table(game)?;
                let decisions = table.play_bots(&db, limit).map_err(crashed)?;
                json!({"type": "played", "game": game, "decisions": decisions, "waiting_for": table.game().waiting_for()})
            }
            Order::AskBot { game, bot } => {
                let db = self.db.clone();
                let option = self.table(game)?.ask_bot(&db, &bot)?;
                json!({"type": "advice", "game": game, "option": option})
            }
            Order::Close { game } => {
                self.table(game)?;
                self.games.remove(&game);
                json!({"type": "closed", "game": game})
            }
            Order::Card { name } => {
                let id = self.db.find(&name);
                let id = id.ok_or_else(|| Refused::new("unknown_card", format!("{name} is not a known card")))?;
                json!({"type": "card", "card": self.db.read(id)?})
            }
            Order::Search { search } => {
                let index = self.index.get_or_insert_with(|| CardIndex::new(self.db.clone()));
                json!({"type": "found", "found": index.find(&search, &self.formats)?})
            }
            Order::Terms { text } => json!({"type": "terms", "terms": terms_in(&text)}),
            Order::Formats {} => json!({"type": "formats", "formats": self.formats}),
            Order::Bots {} => json!({"type": "bots", "bots": rules_bots::NAMES, "draft_bots": rules_draft::DRAFTERS}),
            Order::Decks { format } => {
                let all = match format {
                    Some(f) => {
                        let f = self.format(&f)?;
                        let fits = |list: &str| list.parse::<Deck>().is_ok_and(|d| f.check(&d, &self.db).is_empty());
                        ready_made().filter(|(_, list)| fits(list)).collect::<Vec<_>>()
                    }
                    None => ready_made().collect(),
                };
                let all: Vec<Value> = all
                    .iter()
                    .map(|(name, list)| json!({"name": name, "list": list}))
                    .collect();
                json!({"type": "decks", "decks": all})
            }
            Order::ReadDeck { deck } => {
                let text = deck
                    .0
                    .as_str()
                    .ok_or_else(|| Refused::new("bad_request", "`deck` has to be a text"))?;
                json!({"type": "deck", "deck": rules_formats::import(text, &self.db)})
            }
            Order::CheckDeck { format, deck } => {
                let problems = self.format(&format)?.check(&self.deck(&deck)?, &self.db);
                json!({"type": "checked", "problems": problems})
            }
            Order::Sets {} => Host::sets()?,
            Order::StartDraft(new) => self.start_draft(new)?,
            Order::LoadDraft { record } => self.load_draft(record)?,
            Order::DraftRecord { draft } => self.draft_record(draft)?,
            Order::DraftDecks { draft } => self.draft_decks(draft)?,
            Order::CloseDraft { draft } => self.close_draft(draft)?,
        })
    }

    fn start(&self, new: Start) -> Result<Match, Refused> {
        let seed = seed(new.seed)?;
        let mut seats = vec![];
        for (i, s) in new.seats.into_iter().enumerate() {
            let name = s.name.unwrap_or_else(|| format!("Player {}", i + 1));
            let deck = self
                .deck(&s.deck)
                .map_err(|e| Refused::new(e.code, format!("the deck of {name}: {}", e.message)))?;
            seats.push(Seat { name, deck, bot: s.bot });
        }
        let format = Arc::new(self.format(&new.format)?.clone());
        Ok(Match::start(
            self.db.clone(),
            format,
            seats,
            seed,
            new.best_of,
            new.first_player,
        )?)
    }

    fn sit_down(&mut self, game: Match, play_bots: bool) -> Answer {
        let mut table = Table::new(game, &self.db)?;
        if play_bots {
            table.always_play_bots(&self.db).map_err(crashed)?;
        }
        self.latest += 1;
        let game = self.latest;
        let waiting_for = table.game().waiting_for();
        self.games.insert(game, table);
        Ok(json!({"type": "started", "game": game, "waiting_for": waiting_for}))
    }

    fn format(&self, id: &str) -> Result<&DeckRules, Refused> {
        let found = self.formats.iter().find(|f| f.id() == id);
        found.ok_or_else(|| {
            let all: Vec<&str> = self.formats.iter().map(|f| f.id()).collect();
            Refused::new(
                "unknown_format",
                format!("there is no format {id:?}, only {}", all.join(", ")),
            )
        })
    }

    fn deck(&self, deck: &DeckIn) -> Result<Deck, Refused> {
        let Value::String(text) = &deck.0 else {
            return read(deck.0.clone());
        };
        if let Some((_, list)) = ready_made().find(|(name, _)| *name == text.trim()) {
            return Ok(list.parse::<Deck>()?);
        }
        let found = rules_formats::import(text, &self.db);
        if !found.unknown.is_empty() {
            return Err(Refused::new(
                "unknown_card",
                format!("unknown cards: {}", found.unknown.join(", ")),
            ));
        }
        Ok(found.deck)
    }
}

/// The decks that come with the engine: name and list.
fn ready_made() -> impl Iterator<Item = (&'static str, &'static str)> {
    let own = rules_cards::DECKS.iter().copied();
    own.chain(rules_formats::ready_decks(MAGIC_DECKS))
}

/// A random one if there is none.
fn seed(given: Option<Seed>) -> Result<u64, Refused> {
    match given {
        Some(Seed::Number(n)) => Ok(n),
        Some(Seed::Text(t)) => {
            let wrong = |_| Refused::new("bad_request", format!("the seed {t:?} is not a number"));
            t.parse().map_err(wrong)
        }
        None => Ok(RandomState::new().hash_one("seed")),
    }
}

fn read<T: serde::de::DeserializeOwned>(v: Value) -> Result<T, Refused> {
    serde_json::from_value(v).map_err(|e| Refused::new("bad_request", e.to_string()))
}

fn crashed(message: String) -> Refused {
    Refused::new("crash", message)
}

fn error(code: &str, message: &str) -> String {
    json!({"type": "error", "code": code, "message": message}).to_string()
}

/// The answer with the `id` of the request, if it had one.
fn said(id: Option<Value>, answer: &str) -> String {
    match id {
        Some(id) => format!("{{\"id\":{id},{}", &answer[1..]),
        None => answer.into(),
    }
}
