//! The engine for JavaScript. Everything goes in and out as JSON text; see
//! `docs/SESSION.md` for the messages.

use rules_bots::Agent;
use rules_cards::{CardPack, JsonCards};
use rules_core::*;
use rules_formats::{builtin, CardIndex, CardSearch, Deck, DeckRules, Format};
use rules_session::*;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::cell::RefCell;
use std::sync::Arc;
use wasm_bindgen::prelude::*;

/// What [`GameSession::new`] expects.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewGame {
    /// Id of a format, see [`formats`].
    #[serde(default = "sixty_card")]
    format: String,
    /// A number, or a text for numbers JavaScript cannot hold.
    #[serde(with = "text_number")]
    seed: u64,
    /// The place in `seats` of who takes the first turn. Random without it.
    first_player: Option<PlayerId>,
    seats: Vec<Seat>,
}
fn sixty_card() -> String {
    "sixty_card".into()
}

/// One game with its bots.
#[wasm_bindgen]
pub struct GameSession {
    session: Session,
    bots: Vec<Option<Box<dyn Agent>>>,
}

type Outcome<T> = Result<T, JsError>;

fn fail(message: impl AsRef<str>) -> JsError {
    JsError::new(message.as_ref())
}
fn read<T: DeserializeOwned>(json: &str) -> Outcome<T> {
    serde_json::from_str(json).map_err(|e| fail(e.to_string()))
}
fn write(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("plain data")
}

thread_local!(static DB: RefCell<Option<Arc<CardDb>>> = const { RefCell::new(None) });

thread_local!(static INDEX: RefCell<Option<CardIndex>> = const { RefCell::new(None) });

/// What [`search_cards`] looks through, for the cards in use.
fn with_index<T>(f: impl FnOnce(&mut CardIndex) -> T) -> T {
    INDEX.with(|i| f(i.borrow_mut().get_or_insert_with(|| CardIndex::new(db()))))
}

/// The cards in use: the starter set, unless [`use_cards`] changed that.
fn db() -> Arc<CardDb> {
    DB.with(|d| d.borrow_mut().get_or_insert_with(rules_cards::starter_db).clone())
}

thread_local!(static FORMATS: RefCell<Option<Vec<DeckRules>>> = const { RefCell::new(None) });

/// The formats in use: the builtin ones, unless [`use_formats`] changed that.
fn all_formats() -> Vec<DeckRules> {
    FORMATS.with(|f| f.borrow_mut().get_or_insert_with(builtin).clone())
}

fn format(id: &str) -> Outcome<DeckRules> {
    let found = all_formats().into_iter().find(|f| f.id() == id);
    found.ok_or_else(|| fail(format!("unknown format {id:?}")))
}

#[wasm_bindgen]
impl GameSession {
    /// Starts a game from `{"format", "seed", "first_player", "seats": [{"name", "deck", "bot"}]}`.
    #[wasm_bindgen(constructor)]
    pub fn new(setup: &str) -> Outcome<GameSession> {
        let new: NewGame = read(setup)?;
        let session =
            Session::start_with(db(), &format(&new.format)?, new.seats, new.seed, new.first_player).map_err(fail)?;
        Self::with_bots(session)
    }

    /// Goes on with a game from [`GameSession::record`].
    #[wasm_bindgen(js_name = fromRecord)]
    pub fn from_record(record: &str) -> Outcome<GameSession> {
        let record: Record = read(record)?;
        Self::with_bots(Session::from_record(db(), &record).map_err(fail)?)
    }

    /// The game so far, for saves and replays. It gives away hidden cards.
    pub fn record(&self) -> String {
        write(&self.session.record())
    }

    /// Answers a request from the player in this seat.
    pub fn handle(&mut self, seat: u8, request: &str) -> String {
        self.session.handle_json(PlayerId(seat), request)
    }

    /// Seat that has to decide, or `undefined` when the game is over.
    #[wasm_bindgen(js_name = waitingFor)]
    pub fn waiting_for(&self) -> Option<u8> {
        self.session.waiting_for().map(|p| p.0)
    }

    /// Lets bots decide until a person has to, the game is over, or `limit`
    /// decisions were made. Returns how many were. Use a limit of 1 to show
    /// every step.
    #[wasm_bindgen(js_name = runBots)]
    pub fn run_bots(&mut self, limit: u32) -> Outcome<u32> {
        for done in 0..limit {
            let Some(p) = self.session.waiting_for() else {
                return Ok(done);
            };
            let Some(bot) = &mut self.bots[p.0 as usize] else {
                return Ok(done);
            };
            self.session
                .choose_with(p, |v, d| bot.choose(v, d))
                .map_err(|e| fail(e.message))?;
        }
        Ok(limit)
    }

    fn with_bots(session: Session) -> Outcome<GameSession> {
        let mut bots: Vec<Option<Box<dyn Agent>>> = vec![];
        let seed = session.record().setup.seed ^ ((session.revision() as u64) << 32);
        for (i, s) in session.seats().iter().enumerate() {
            let seed = seed.wrapping_add(i as u64 + 1);
            let bot = s.bot.as_deref().map(|name| {
                rules_bots::by_name(name, &db(), seed).ok_or_else(|| fail(format!("unknown bot {name:?}")))
            });
            bots.push(bot.transpose()?);
        }
        Ok(GameSession { session, bots })
    }
}

/// Uses these card definitions instead of the starter set: a JSON list as in
/// `docs/CARD_FORMAT.md`, with all lands and tokens it needs. Without a list,
/// goes back to the starter set. Games that are already running keep their cards.
///
/// For thousands of cards, pass a text with one card per line instead of a
/// list. Each card is then read and checked only when a game needs it.
#[wasm_bindgen(js_name = useCards)]
pub fn use_cards(list: Option<String>) -> Outcome<()> {
    let new = match list {
        Some(text) => {
            let db = if text.trim_start().starts_with('[') {
                let db = rules_cards::build_db(&[&JsonCards(&text)]).map_err(fail)?;
                db.check().map_err(fail)?;
                db
            } else {
                rules_cards::build_db(&[&CardPack::new(text)]).map_err(fail)?
            };
            Some(Arc::new(db))
        }
        None => None,
    };
    DB.with(|d| *d.borrow_mut() = new);
    INDEX.with(|i| *i.borrow_mut() = None);
    Ok(())
}

/// Uses these formats besides the builtin ones: a JSON list and a text with the
/// card pools they name, see `docs/FORMATS.md`. Without a list, only the builtin
/// ones are left. Those for real cards are in `crates/cards/data/magic`.
#[wasm_bindgen(js_name = useFormats)]
pub fn use_formats(list: Option<String>, pools: Option<String>) -> Outcome<()> {
    let new = list.map(|list| rules_formats::formats(&list, pools.unwrap_or_default()));
    let new = new.transpose().map_err(fail)?;
    FORMATS.with(|f| *f.borrow_mut() = new);
    Ok(())
}

/// Every card definition. The position in the list is the `card` number in
/// views and events. With thousands of cards, use [`card_names`] and [`card`].
#[wasm_bindgen]
pub fn cards() -> Outcome<String> {
    let db = db();
    db.check().map_err(fail)?;
    Ok(write(&db.iter().map(|(_, c)| c.clone()).collect::<Vec<_>>()))
}

/// The names of all cards and tokens, in the same order as [`cards`].
#[wasm_bindgen(js_name = cardNames)]
pub fn card_names() -> String {
    write(&db().names().map(|(_, n)| n).collect::<Vec<_>>())
}

/// The definition of one card.
#[wasm_bindgen]
pub fn card(name: &str) -> Outcome<String> {
    let db = db();
    let id = db
        .find(name)
        .ok_or_else(|| fail(format!("{name} is not a known card")))?;
    db.read(id).map(|c| write(&**c)).map_err(fail)
}

/// The words in a text that the engine can explain, in their order: `[{"name",
/// "text"}]`. For what a card says and the keywords that it has.
#[wasm_bindgen(js_name = termsIn)]
pub fn terms_in(text: &str) -> String {
    write(&rules_core::terms_in(text))
}

/// One page of the cards that fit a search: `{"total", "cards": [{"name", "cost",
/// "types", "stats", "text", "colors", "identity", "mana_value"}]}`. `{}` finds them
/// all. See `docs/FORMATS.md` for what a search can say.
#[wasm_bindgen(js_name = searchCards)]
pub fn search_cards(search: &str) -> Outcome<String> {
    let search: CardSearch = read(search)?;
    let found = with_index(|i| i.find(&search, &all_formats()));
    found.map(|f| write(&f)).map_err(fail)
}

/// Gets this many more cards ready for [`search_cards`] and returns how many are
/// left. The first search does that by itself, but with thousands of cards the page
/// stands still meanwhile. So call it again and again with pauses, until it says 0.
#[wasm_bindgen(js_name = prepareSearch)]
pub fn prepare_search(cards: u32) -> u32 {
    with_index(|i| i.read(cards as usize)) as u32
}

/// The built-in formats.
#[wasm_bindgen]
pub fn formats() -> String {
    write(&all_formats())
}

/// Names of the bots a seat can have, the best one first.
#[wasm_bindgen]
pub fn bots() -> String {
    write(&rules_bots::NAMES)
}

/// Turns a text deck list into the deck a seat needs.
#[wasm_bindgen(js_name = parseDeck)]
pub fn parse_deck(list: &str) -> Outcome<String> {
    Ok(write(&list.parse::<Deck>().map_err(fail)?))
}

/// Reads a deck list from another program or website, with the cards in use:
/// `{"deck", "list", "name", "unknown", "notes"}`, see `docs/FORMATS.md`.
#[wasm_bindgen(js_name = importDeck)]
pub fn import_deck(text: &str) -> String {
    write(&rules_formats::import(text, &db()))
}

/// Everything wrong with a deck: `[{"card", "message"}]`.
#[wasm_bindgen(js_name = checkDeck)]
pub fn check_deck(format_id: &str, deck: &str) -> Outcome<String> {
    Ok(write(&format(format_id)?.check(&read(deck)?, &db())))
}

#[derive(Serialize)]
struct Listed {
    deck: Deck,
    /// The same as a text.
    list: String,
}

/// A deck with each of its cards that can be the commander in this format, the
/// likeliest first: `[{"deck", "list"}]`.
#[wasm_bindgen(js_name = withLeaders)]
pub fn with_leaders(format_id: &str, deck: &str) -> Outcome<String> {
    let decks = format(format_id)?.with_leaders(&read(deck)?, &db());
    let listed = decks.into_iter().map(|deck| Listed {
        list: deck.to_string(),
        deck,
    });
    Ok(write(&listed.collect::<Vec<_>>()))
}

/// The decks that a format allows, from a text with a line `== Name` before each
/// list: `[{"name", "list"}]`.
#[wasm_bindgen(js_name = readyDecks)]
pub fn ready_decks(text: &str, format_id: &str) -> Outcome<String> {
    #[derive(Serialize)]
    struct Ready<'a> {
        name: &'a str,
        list: &'a str,
    }
    let decks = format(format_id)?.ready_decks(text, &db()).into_iter();
    let fitting = decks.map(|(name, list)| Ready { name, list });
    Ok(write(&fitting.collect::<Vec<_>>()))
}
