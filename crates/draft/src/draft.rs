//! The draft itself: whose pack is where, and who has taken what.

use crate::*;
use rules_core::{CardDb, PlayerId};
use rules_formats::{Deck, DeckRules, Format, Problem};
use rules_session::{ErrorCode, Refusal, MAX_DECK};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

/// As many as one table has.
pub const MAX_SEATS: usize = 8;

/// More than anybody wants to draft. Stops a hostile client from using up the memory.
const MAX_ROUNDS: usize = 12;

/// A card in a pack or taken out of one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftCard {
    pub name: String,
    /// The group of its set that it came from. In sets of real cards that is mostly its
    /// rarity: "common", "uncommon", "rare" or "mythic".
    pub sheet: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftSeat {
    pub name: String,
    /// The bot that drafts here, one of [`DRAFTERS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot: Option<String>,
}

impl DraftSeat {
    pub fn person(name: &str) -> Self {
        let name = name.into();
        DraftSeat { name, bot: None }
    }
    pub fn bot(name: &str, bot: &str) -> Self {
        DraftSeat {
            name: name.into(),
            bot: Some(bot.into()),
        }
    }
}

/// Something that a seat did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum DraftAction {
    /// The place of the card in the pack.
    Pick(PlayerId, usize),
    /// The main deck. Everything else is the sideboard.
    Deck(PlayerId, Vec<(String, u32)>),
}

/// A draft written down, to save it or to look at it later. It holds everybody's cards, so
/// only show it to players after their games.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftRecord {
    /// Layout of this struct.
    pub version: u32,
    pub seats: Vec<DraftSeat>,
    /// For each round, what each seat opened.
    pub packs: Vec<Vec<Pack>>,
    /// What the sets say about their cards, for the bots.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ratings: BTreeMap<String, f32>,
    /// The same for people, who ask what a bot would do.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub people: BTreeMap<String, f32>,
    pub actions: Vec<DraftAction>,
}

const VERSION: u32 = 1;

/// What belongs to one seat.
#[derive(Clone, Debug, Default)]
struct Place {
    /// In the order in which they were taken.
    pool: Vec<DraftCard>,
    /// The packs in front of this seat. Only the first one may be looked at.
    packs: VecDeque<Pack>,
    main: Option<Vec<(String, u32)>>,
    /// How much this seat has done.
    revision: usize,
}

/// A draft with its bots, which do their part as soon as they can. Everybody picks when
/// they like: a pack waits in front of who is still thinking.
pub struct Draft {
    db: Arc<CardDb>,
    format: DeckRules,
    record: DraftRecord,
    places: Vec<Place>,
    /// Counted from 0. As many as there are once all cards are taken.
    round: usize,
    bots: Vec<Option<Box<dyn Drafter>>>,
    /// Knows what is good for people, for those who ask a bot.
    adviser: Arc<Judge>,
}

impl Draft {
    /// Starts with packs of these sets, one set for each round. The same seed opens the same
    /// packs.
    pub fn open(db: Arc<CardDb>, seats: Vec<DraftSeat>, rounds: &[&CardSet], seed: u64) -> Result<Draft, String> {
        if rounds.len() > MAX_ROUNDS {
            return Err(too_many(rounds.len()));
        }
        for set in rounds {
            set.check(&db)?;
        }
        let packs = open_packs(rounds, seats.len().min(MAX_SEATS), seed)?;
        let ratings = rounds.iter().flat_map(|s| s.ratings.clone()).collect();
        let people = rounds.iter().flat_map(|s| s.people.clone()).collect();
        Self::from_record(
            db,
            DraftRecord {
                version: VERSION,
                seats,
                packs,
                ratings,
                people,
                actions: vec![],
            },
        )
    }

    /// Starts with packs from somewhere else: for each round one for each seat.
    pub fn new(db: Arc<CardDb>, seats: Vec<DraftSeat>, packs: Vec<Vec<Pack>>) -> Result<Draft, String> {
        Self::from_record(
            db,
            DraftRecord {
                version: VERSION,
                seats,
                packs,
                ratings: BTreeMap::new(),
                people: BTreeMap::new(),
                actions: vec![],
            },
        )
    }

    /// Goes on with a saved draft.
    pub fn from_record(db: Arc<CardDb>, record: DraftRecord) -> Result<Draft, String> {
        if record.version != VERSION {
            return Err(format!("the draft has the version {}, not {VERSION}", record.version));
        }
        let n = record.seats.len();
        if !(2..=MAX_SEATS).contains(&n) {
            return Err(format!("a draft is for 2 to {MAX_SEATS} players, not {n}"));
        }
        if !(1..=MAX_ROUNDS).contains(&record.packs.len()) {
            return Err(too_many(record.packs.len()));
        }
        for round in &record.packs {
            let size = round.first().map_or(0, Vec::len);
            if round.len() != n || size == 0 || round.iter().any(|p| p.len() != size) {
                return Err("each round needs a pack for each seat, all of the same size".into());
            }
        }
        let cards = || record.packs.iter().flatten().flatten().map(|c| c.name.as_str());
        can_be_drafted(cards(), &db)?;
        let judge = || Judge::new(db.clone(), cards()).knowing(&record.ratings);
        let (judge, adviser) = (Arc::new(judge()), Arc::new(judge().knowing(&record.people)));
        let bot = |(i, s): (usize, &DraftSeat)| {
            let Some(name) = &s.bot else { return Ok(None) };
            let all = DRAFTERS.join(", ");
            let found = drafter(name, &judge, i as u64 + 1);
            found
                .map(Some)
                .ok_or_else(|| format!("no bot {name:?} can draft, only {all}"))
        };
        let bots = record.seats.iter().enumerate().map(bot).collect::<Result<_, _>>()?;
        let (seats, packs) = (record.seats.clone(), record.packs.clone());
        let mut draft = Draft {
            db,
            format: DeckRules::limited(),
            record: DraftRecord {
                version: VERSION,
                seats,
                packs,
                ratings: record.ratings,
                people: record.people,
                actions: vec![],
            },
            places: vec![Place::default(); n],
            round: 0,
            bots,
            adviser,
        };
        draft.open_round();
        for action in record.actions {
            draft.act(action).map_err(|e| format!("the saved draft: {e}"))?;
        }
        draft.let_bots_act();
        Ok(draft)
    }

    /// The draft so far, to save it. It gives away everybody's cards.
    pub fn record(&self) -> &DraftRecord {
        &self.record
    }

    pub fn seats(&self) -> &[DraftSeat] {
        &self.record.seats
    }

    /// Takes a card out of the pack in front of this seat, by its place in the pack.
    pub fn pick(&mut self, seat: PlayerId, card: usize) -> Result<(), Refusal> {
        self.do_it(seat, DraftAction::Pick(seat, card))
    }

    /// Says with which main deck this seat plays, after all cards are taken. It can still
    /// change its mind.
    pub fn set_deck(&mut self, seat: PlayerId, main: Vec<(String, u32)>) -> Result<(), Refusal> {
        self.do_it(seat, DraftAction::Deck(seat, main))
    }

    /// The deck of a seat, with all its other cards as the sideboard, or nothing if it isn't
    /// finished.
    pub fn deck(&self, seat: PlayerId) -> Option<Deck> {
        let place = self.places.get(seat.0 as usize)?;
        Some(self.with_rest(place, place.main.clone()?))
    }

    /// Whether everybody has a deck.
    pub fn is_over(&self) -> bool {
        self.places.iter().all(|p| p.main.is_some())
    }

    /// What a bot would do in this seat now: the place of a card in the pack, or a main deck.
    /// It is advice for a person, so it goes by what the sets say is good for people.
    pub fn ask_bot(&self, seat: PlayerId, bot: &str) -> Result<Advice, String> {
        self.must_exist(seat).map_err(|r| r.message)?;
        let all = DRAFTERS.join(", ");
        let mut bot = drafter(bot, &self.adviser, self.record.actions.len() as u64)
            .ok_or_else(|| format!("no bot {bot:?} can draft, only {all}"))?;
        let place = &self.places[seat.0 as usize];
        Ok(match place.packs.front() {
            Some(pack) => Advice::Pick(bot.pick(&place.pool, pack)),
            None if self.is_building() => Advice::Deck(self.with_rest(place, bot.build(&place.pool))),
            None => Advice::Wait,
        })
    }

    pub(crate) fn is_building(&self) -> bool {
        self.round == self.record.packs.len()
    }

    /// Checks that there is such a seat.
    pub(crate) fn must_exist(&self, seat: PlayerId) -> Result<(), Refusal> {
        match (seat.0 as usize) < self.places.len() {
            true => Ok(()),
            false => Err(refusal(ErrorCode::UnknownSeat, format!("there is no {seat}"))),
        }
    }

    fn do_it(&mut self, seat: PlayerId, action: DraftAction) -> Result<(), Refusal> {
        self.must_exist(seat)?;
        self.act(action)?;
        self.let_bots_act();
        Ok(())
    }

    fn act(&mut self, action: DraftAction) -> Result<(), Refusal> {
        let seat = match &action {
            DraftAction::Pick(seat, _) | DraftAction::Deck(seat, _) => *seat,
        };
        self.must_exist(seat)?;
        let at = seat.0 as usize;
        match &action {
            DraftAction::Pick(_, card) => {
                let place = &mut self.places[at];
                let Some(pack) = place.packs.front_mut() else {
                    return Err(refusal(ErrorCode::NotYourDecision, "there is no pack to pick from"));
                };
                if *card >= pack.len() {
                    let message = format!("there is no card {card} in a pack of {}", pack.len());
                    return Err(refusal(ErrorCode::Illegal, message));
                }
                place.pool.push(pack.remove(*card));
                let pack = place.packs.pop_front().expect("it was there");
                place.revision += 1;
                if !pack.is_empty() {
                    let next = self.passes_to(at);
                    self.places[next].packs.push_back(pack);
                } else if self.places.iter().all(|p| p.packs.is_empty()) {
                    self.round += 1;
                    self.open_round();
                }
            }
            DraftAction::Deck(_, main) => {
                if !self.is_building() {
                    return Err(refusal(ErrorCode::Illegal, "the cards are not all taken yet"));
                }
                if let Some(p) = self.problems(seat, main).first() {
                    return Err(refusal(ErrorCode::Illegal, p.message.clone()));
                }
                let place = &mut self.places[at];
                place.main = Some(main.clone());
                place.revision += 1;
            }
        }
        self.record.actions.push(action);
        Ok(())
    }

    /// Everything wrong with a main deck of this seat. The seat must exist.
    pub fn problems(&self, seat: PlayerId, main: &[(String, u32)]) -> Vec<Problem> {
        let place = &self.places[seat.0 as usize];
        let have = counted(place.pool.iter().map(|c| (&c.name, 1)));
        let mut out = vec![];
        for (name, n) in counted(main.iter().map(|(name, n)| (name, *n))) {
            let there = have.get(name).copied().unwrap_or(0);
            if n > there && !self.format.free_cards().contains(name) {
                out.push(Problem {
                    card: Some(name.clone()),
                    message: format!("{n} copies of {name}, but only {there} were drafted"),
                });
            }
        }
        let deck = self.with_rest(place, main.to_vec());
        if deck.size() > MAX_DECK {
            out.push(Problem {
                card: None,
                message: format!("the deck has more than {MAX_DECK} cards"),
            });
        }
        out.extend(self.format.check(&deck, &self.db));
        out
    }

    /// A main deck with what is left over as the sideboard.
    fn with_rest(&self, place: &Place, main: Vec<(String, u32)>) -> Deck {
        let mut used = counted(main.iter().map(|(name, n)| (name, *n)));
        let mut rest: BTreeMap<&String, u32> = BTreeMap::new();
        for card in &place.pool {
            match used.get_mut(&card.name).filter(|n| **n > 0) {
                Some(n) => *n -= 1,
                None => *rest.entry(&card.name).or_default() += 1,
            }
        }
        let sideboard = rest.into_iter().map(|(name, n)| (name.clone(), n)).collect();
        Deck {
            main,
            sideboard,
            ..Deck::default()
        }
    }

    pub(crate) fn free_cards(&self) -> &[String] {
        self.format.free_cards()
    }

    /// Packs go to the left in the first round, then to the right, and so on. The next seat
    /// is the one to the left.
    fn passes_to(&self, seat: usize) -> usize {
        let n = self.places.len();
        (seat + if self.round.is_multiple_of(2) { 1 } else { n - 1 }) % n
    }

    fn open_round(&mut self) {
        let Some(packs) = self.record.packs.get(self.round) else {
            return;
        };
        for (place, pack) in self.places.iter_mut().zip(packs) {
            place.packs.push_back(pack.clone());
        }
    }

    fn let_bots_act(&mut self) {
        while let Some(action) = self.bot_action() {
            self.act(action).expect("bots only do what is allowed");
        }
    }

    /// What one of the bots does next.
    fn bot_action(&mut self) -> Option<DraftAction> {
        let building = self.is_building();
        let mut all = self.places.iter().zip(&mut self.bots).enumerate();
        all.find_map(|(i, (place, bot))| {
            let (seat, bot) = (PlayerId(i as u8), bot.as_mut()?);
            match place.packs.front() {
                Some(pack) => Some(DraftAction::Pick(seat, bot.pick(&place.pool, pack))),
                None if building && place.main.is_none() => Some(DraftAction::Deck(seat, bot.build(&place.pool))),
                None => None,
            }
        })
    }

    /// Everything that this seat may know. The seat must exist.
    pub fn view(&self, seat: PlayerId) -> DraftUpdate {
        let place = &self.places[seat.0 as usize];
        let (building, rounds) = (self.is_building(), self.record.packs.len());
        let seats = self.record.seats.iter().zip(&self.places).map(|(s, p)| DraftSeatView {
            name: s.name.clone(),
            bot: s.bot.clone(),
            cards: p.pool.len(),
            packs: p.packs.len(),
            ready: p.main.is_some(),
        });
        let before: usize = self.record.packs[..self.round].iter().map(|r| r[0].len()).sum();
        let (taken, size) = (
            place.pool.len() - before,
            self.record.packs.get(self.round).map_or(0, |r| r[0].len()),
        );
        DraftUpdate {
            seat,
            revision: place.revision,
            stage: match building {
                false => Stage::Picking,
                true if self.is_over() => Stage::Done,
                true => Stage::Building,
            },
            round: (self.round + 1).min(rounds),
            rounds,
            pick: (taken < size).then_some(taken + 1),
            passes_to: (!building).then(|| PlayerId(self.passes_to(seat.0 as usize) as u8)),
            seats: seats.collect(),
            pack: place.packs.front().cloned(),
            pool: place.pool.clone(),
            deck: self.deck(seat),
            free_cards: self.free_cards().to_vec(),
        }
    }

    pub(crate) fn revision(&self, seat: PlayerId) -> usize {
        self.places[seat.0 as usize].revision
    }
}

/// What a bot would do, see [`Draft::ask_bot`].
#[derive(Clone, Debug, PartialEq)]
pub enum Advice {
    Pick(usize),
    Deck(Deck),
    /// There is nothing to do.
    Wait,
}

/// Checks that everybody can play with these cards, or at least have them in the sideboard. So
/// whoever takes one can still build a deck.
pub(crate) fn can_be_drafted<'a>(names: impl Iterator<Item = &'a str>, db: &CardDb) -> Result<(), String> {
    let names: BTreeSet<&str> = names.collect();
    let deck = Deck {
        main: vec![("Plains".into(), DeckRules::limited().min_main)],
        sideboard: names.into_iter().map(|name| (name.into(), 1)).collect(),
        ..Deck::default()
    };
    match DeckRules::limited().check(&deck, db).into_iter().next() {
        Some(problem) => Err(problem.message),
        None => Ok(()),
    }
}

fn too_many(rounds: usize) -> String {
    format!("a draft has 1 to {MAX_ROUNDS} rounds, not {rounds}")
}

/// Each name once.
fn counted<'a>(cards: impl Iterator<Item = (&'a String, u32)>) -> BTreeMap<&'a String, u32> {
    let mut out = BTreeMap::new();
    for (name, n) in cards {
        let all: &mut u32 = out.entry(name).or_default();
        *all = all.saturating_add(n);
    }
    out
}

pub(crate) fn refusal(code: ErrorCode, message: impl Into<String>) -> Refusal {
    let message = message.into();
    Refusal { code, message }
}
