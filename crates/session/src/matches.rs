//! A match: games between the same players until somebody has won most of them, with
//! sideboarding between the games (rules 100.4, 100.6a and 103.1).

use crate::message::{answer, answer_json, Table};
use crate::record::{check_version, replay};
use crate::*;

/// Keeps the seeds of the later games apart from that of the first one.
const LATER: u64 = 0x6265_7374_206f_6633;

/// Runs a whole match. It understands the same requests as a [`Session`], and two more:
/// `sideboard` and `concede_match`. With `best_of` 1 it is a single game, and nothing
/// about it differs from a [`Session`].
///
/// ```text
/// let mut m = Match::start(db, Arc::new(DeckRules::sixty_card()), seats, seed, 3, None)?;
/// let reply = m.handle_json(PlayerId(0), r#"{"type": "look"}"#);
/// ```
#[derive(Clone)]
pub struct Match {
    db: Arc<CardDb>,
    format: Arc<dyn Format>,
    /// With the decks as they were at the start of the match.
    setup: Setup,
    /// The game that is played, or the last one until the next one begins. Its seats
    /// have the decks that are in use.
    session: Session,
    /// Everything since the start of the match.
    actions: Vec<Action>,
    /// How many events there were in the games before this one.
    seen_before: usize,
    /// How the games ended, also the last one.
    results: Vec<GameResult>,
    result: Option<GameResult>,
    /// Who decides who begins, in this game or between two games in the next one.
    chooser: PlayerId,
    /// Only between two games: the new decks of those who have finished sideboarding.
    next: Option<Vec<Option<Deck>>>,
    later: Rng,
    /// The cards of the first game, see [`Record::cards`].
    cards: u64,
}

impl Match {
    /// Checks the decks and starts the first game. `best_of` is 1, 3, 5 and so on; draws
    /// don't count. More than one game are only for two players and formats with
    /// sideboards, see [`Format::has_matches`].
    ///
    /// `first` takes the first turn of the first game. Without it, chance decides who
    /// chooses that (rule 103.1), or who begins if there is only one game.
    pub fn start(
        db: Arc<CardDb>,
        format: Arc<dyn Format>,
        seats: Vec<Seat>,
        seed: u64,
        best_of: u32,
        first: Option<PlayerId>,
    ) -> Result<Match, String> {
        let single = Setup::checked(&db, &*format, seats, seed, first)?;
        Self::from_setup(db, format, Setup { best_of, ..single })
    }

    fn from_setup(db: Arc<CardDb>, format: Arc<dyn Format>, setup: Setup) -> Result<Match, String> {
        if setup.best_of.is_multiple_of(2) {
            return Err("a match is best of 1, 3, 5 or another odd number of games".into());
        }
        let several = setup.best_of > 1;
        if several && setup.seats.len() != 2 {
            return Err("a match of several games is for two players".into());
        }
        if several && !format.has_matches() {
            return Err(format!(
                "{} has no sideboards, so a match is a single game",
                format.name()
            ));
        }
        let mut later = Rng::new(setup.seed ^ LATER);
        let chance = PlayerId(later.below(setup.seats.len().max(1)) as u8);
        let chooser = setup.config.first_player.unwrap_or(chance);
        let mut first = Setup {
            best_of: 1,
            ..setup.clone()
        };
        if several {
            first.config.chooses_first = Some(chooser);
        }
        let session = Session::from_setup(db.clone(), first)?;
        let mut m = Match {
            db,
            format,
            cards: session.game().cards_fingerprint(),
            session,
            setup,
            actions: vec![],
            seen_before: 0,
            results: vec![],
            result: None,
            chooser,
            next: None,
            later,
        };
        m.note_end();
        Ok(m)
    }

    /// The current game, or the last one between two games and after the match. Its
    /// seats have the decks of this game.
    pub fn session(&self) -> &Session {
        &self.session
    }
    /// The players, with the decks that they had at the start of the match.
    pub fn seats(&self) -> &[Seat] {
        &self.setup.seats
    }
    pub fn best_of(&self) -> u32 {
        self.setup.best_of
    }
    /// The number of the current game, from 1 on.
    pub fn number(&self) -> usize {
        self.results.len() + usize::from(self.session.result().is_none())
    }
    /// How the games ended so far.
    pub fn results(&self) -> &[GameResult] {
        &self.results
    }
    /// How many games each seat has won.
    pub fn wins(&self) -> Vec<u32> {
        let won = |p| self.results.iter().filter(|r| **r == GameResult::Won(p)).count() as u32;
        (0..self.setup.seats.len()).map(|i| won(PlayerId(i as u8))).collect()
    }
    /// Who won the match. Only a single game can end as a draw.
    pub fn result(&self) -> Option<GameResult> {
        self.result
    }
    /// Grows by one with every action of the match.
    pub fn revision(&self) -> usize {
        self.actions.len()
    }
    /// Whether this seat still has to say with which deck it plays the next game.
    pub fn is_sideboarding(&self, seat: PlayerId) -> bool {
        let deck = self.next.as_ref().and_then(|n| n.get(seat.0 as usize));
        deck.is_some_and(Option::is_none)
    }
    /// Whose decision the match waits for. Between two games that is the first seat that
    /// is still sideboarding, but the others can do so at the same time.
    pub fn waiting_for(&self) -> Option<PlayerId> {
        let mut seats = (0..self.setup.seats.len()).map(|i| PlayerId(i as u8));
        let beside = seats.find(|p| self.is_sideboarding(*p));
        beside.or_else(|| self.session.waiting_for())
    }

    /// Picks an option of the current decision, see [`Session::choose`].
    pub fn choose(&mut self, seat: PlayerId, option: usize) -> Result<(), Refusal> {
        self.session.choose(seat, option)?;
        self.done(Action::Choose(option as u32));
        Ok(())
    }

    /// Lets a bot decide, see [`Session::choose_with`].
    pub fn choose_with(
        &mut self,
        seat: PlayerId,
        pick: impl FnOnce(&PlayerView, &Decision) -> usize,
    ) -> Result<(), Refusal> {
        let option = self.session.picked(seat, pick)?;
        self.choose(seat, option)
    }

    pub fn can_take_back(&self, seat: PlayerId) -> bool {
        self.session.can_take_back(seat)
    }

    pub fn take_back(&mut self, seat: PlayerId) -> Result<(), Refusal> {
        self.session.take_back(seat)?;
        self.done(Action::TakeBack);
        Ok(())
    }

    /// Gives up this game, but not the match.
    pub fn concede(&mut self, seat: PlayerId) -> Result<(), Refusal> {
        if self.next.is_some() {
            return Err(Refusal::new(ErrorCode::GameOver, "the next game has not begun"));
        }
        self.session.concede(seat)?;
        self.done(Action::Concede(seat));
        Ok(())
    }

    /// Gives up the whole match, at any time.
    pub fn concede_match(&mut self, seat: PlayerId) -> Result<(), Refusal> {
        if self.result.is_some() {
            return Err(Refusal::new(ErrorCode::GameOver, "the match is over"));
        }
        // More than once if it is a game within the game.
        let plays = |s: &Session| s.result().is_none() && !s.game().players()[seat.0 as usize].lost;
        if self.setup.best_of == 1 {
            // Written down like in a session, which doesn't know matches.
            self.concede(seat)?;
            while plays(&self.session) {
                self.concede(seat)?;
            }
            return Ok(());
        }
        while plays(&self.session) {
            self.session.concede(seat)?;
        }
        self.done(Action::ConcedeMatch(seat));
        self.next = None;
        self.result = Some(GameResult::Won(PlayerId(1 - seat.0)));
        Ok(())
    }

    /// Says with which main deck and sideboard this seat plays the next game, or that it
    /// keeps both as they are. Both together are the same cards as at the start of the
    /// match, and the format has to allow the deck. It can be said again until everybody
    /// has: then the next game begins.
    pub fn sideboard(&mut self, seat: PlayerId, lists: Option<DeckLists>) -> Result<(), Refusal> {
        let Some(next) = &self.next else {
            let over = self.result.is_some();
            let code = if over { ErrorCode::GameOver } else { ErrorCode::Illegal };
            return Err(Refusal::new(
                code,
                "sideboards are only used between two games of a match",
            ));
        };
        let i = seat.0 as usize;
        let deck = match &lists {
            None => self.session.seats()[i].deck.clone(),
            Some(lists) => self.changed_deck(i, lists).map_err(Refusal::illegal)?,
        };
        let mut next = next.clone();
        next[i] = Some(deck);
        if next.iter().all(Option::is_some) {
            self.begin(next.into_iter().flatten().collect())
                .map_err(Refusal::illegal)?;
        } else {
            self.next = Some(next);
        }
        self.done(Action::Sideboard { seat, lists });
        Ok(())
    }

    /// Once this game is over, also between two games: see [`Session::next_card`].
    pub fn next_card(&mut self, seat: PlayerId) -> Result<(), Refusal> {
        self.session.next_card(seat)
    }

    /// Once this game is over, also between two games: see [`Session::show_hand`].
    pub fn show_hand(&mut self, seat: PlayerId) -> Result<(), Refusal> {
        self.session.show_hand(seat)
    }

    fn changed_deck(&self, seat: usize, lists: &DeckLists) -> Result<Deck, String> {
        let registered = &self.setup.seats[seat].deck;
        let there = |list: &[(String, u32)]| list.iter().filter(|c| c.1 > 0).cloned().collect();
        let deck = Deck {
            main: there(&lists.main),
            sideboard: there(&lists.sideboard),
            ..registered.clone()
        };
        if deck.size() > MAX_DECK {
            return Err(format!("the deck has more than {MAX_DECK} cards"));
        }
        let wrong = self.format.check_sideboarding(registered, &deck, &self.db);
        match wrong.len() {
            0 => Ok(deck),
            // A list of everything if somebody sends a wrong deck helps nobody.
            _ => Err(wrong
                .iter()
                .take(5)
                .map(|p| &p.message[..])
                .collect::<Vec<_>>()
                .join("; ")),
        }
    }

    fn begin(&mut self, decks: Vec<Deck>) -> Result<(), String> {
        let mut setup = Setup {
            best_of: 1,
            ..self.setup.clone()
        };
        for (seat, deck) in setup.seats.iter_mut().zip(decks) {
            seat.deck = deck;
        }
        let mut later = self.later.clone();
        setup.seed = later.next_u64();
        setup.config.first_player = None;
        setup.config.chooses_first = Some(self.chooser);
        let session = Session::from_setup(self.db.clone(), setup)?;
        self.seen_before += self.session.log.len();
        (self.session, self.later, self.next) = (session, later, None);
        Ok(())
    }

    fn done(&mut self, action: Action) {
        self.actions.push(action);
        self.note_end();
    }

    /// Counts a game that has just ended.
    fn note_end(&mut self) {
        let Some(result) = self.session.result().filter(|_| self.next.is_none()) else {
            return;
        };
        if self.result.is_some() {
            return;
        }
        self.results.push(result);
        if self.setup.best_of == 1 {
            self.result = Some(result);
            return;
        }
        // The loser chooses who begins, and after a draw whoever chose before.
        if let GameResult::Won(p) = result {
            self.chooser = PlayerId(1 - p.0);
            if self.wins()[p.0 as usize] > self.setup.best_of / 2 {
                self.result = Some(result);
                return;
            }
        }
        self.next = Some(vec![None; self.setup.seats.len()]);
    }

    /// Answers a request from this seat, which the caller has to be sure of.
    pub fn handle(&mut self, seat: PlayerId, request: Request) -> Response {
        answer(self, seat, request)
    }

    /// Like [`Match::handle`] for JSON text. Always answers with JSON.
    pub fn handle_json(&mut self, seat: PlayerId, request: &str) -> String {
        answer_json(self, seat, request)
    }

    /// The current game for one seat, see [`Session::update`]. The events of earlier
    /// games are left out.
    pub fn update(&self, seat: PlayerId, seen: usize) -> Update {
        let game = self.session.update(seat, seen.saturating_sub(self.seen_before));
        Update {
            revision: self.revision(),
            seen: self.seen_before + game.seen,
            of_match: (self.setup.best_of > 1).then(|| self.view(seat)),
            ..game
        }
    }

    fn view(&self, seat: PlayerId) -> MatchView {
        let i = seat.0 as usize;
        let next = self.next.as_ref().map(|next| NextGame {
            ready: next.iter().map(Option::is_some).collect(),
            chooser: self.chooser,
            deck: (next.get(i)).map(|d| d.as_ref().unwrap_or(&self.session.seats()[i].deck).clone()),
            original: self.setup.seats.get(i).map(|s| s.deck.clone()),
            free_cards: self.format.free_cards().to_vec(),
        });
        MatchView {
            best_of: self.setup.best_of,
            game: self.number(),
            wins: self.wins(),
            results: self.results.clone(),
            result: self.result,
            next,
        }
    }

    /// Which option these settings stand for now, see [`Session::automatic`].
    pub fn automatic(&self, seat: PlayerId, prefs: &Prefs) -> Option<usize> {
        self.session.automatic(seat, prefs)
    }

    pub fn summary(&self) -> Summary {
        let wins = if self.setup.best_of > 1 { self.wins() } else { vec![] };
        Summary {
            waiting_for: self.waiting_for(),
            wins,
            ..self.session.summary()
        }
    }

    /// The whole match so far, as a save or a replay. Like that of a [`Session`], it gives
    /// away hidden cards.
    pub fn record(&self) -> Record {
        Record {
            cards: self.cards,
            setup: self.setup.clone(),
            actions: self.actions.clone(),
            summary: Some(self.summary()),
            ..self.session.record()
        }
    }

    /// Goes on with a record of a match or of a [`Session`]. `find` gets the id of the
    /// format, which is needed for sideboarding. Single games open without it.
    pub fn from_record(
        db: Arc<CardDb>,
        record: &Record,
        find: impl FnOnce(&str) -> Option<Arc<dyn Format>>,
    ) -> Result<Match, String> {
        check_version(record)?;
        let format = match record.setup.best_of {
            1 => Arc::new(DeckRules::open()),
            _ => find(&record.setup.format).ok_or_else(|| format!("unknown format {:?}", record.setup.format))?,
        };
        let mut m = Self::from_setup(db, format, record.setup.clone())?;
        let cards = m.cards;
        replay(&mut m, cards, record)?;
        Ok(m)
    }
}

impl Table for Match {
    fn seats(&self) -> usize {
        self.setup.seats.len()
    }
    fn revision(&self) -> usize {
        self.revision()
    }
    fn waiting_for(&self) -> Option<PlayerId> {
        self.session.waiting_for()
    }
    fn act(&mut self, seat: PlayerId, action: Action) -> Result<(), Refusal> {
        match action {
            Action::Choose(option) => self.choose(seat, option as usize),
            Action::TakeBack => self.take_back(seat),
            Action::Concede(p) => self.concede(p),
            Action::ConcedeMatch(p) => self.concede_match(p),
            Action::Sideboard { seat, lists } => self.sideboard(seat, lists),
        }
    }
    fn next_card(&mut self, seat: PlayerId) -> Result<(), Refusal> {
        self.next_card(seat)
    }
    fn show_hand(&mut self, seat: PlayerId) -> Result<(), Refusal> {
        self.show_hand(seat)
    }
    fn automatic(&self, seat: PlayerId, prefs: &Prefs) -> Option<usize> {
        self.automatic(seat, prefs)
    }
    fn payment(&self, seat: PlayerId, option: Option<usize>) -> Option<AutoPayment> {
        self.payment(seat, option)
    }
    fn foresee_fight(&self, seat: PlayerId, plan: &[Fight]) -> Result<Foreseen, Refusal> {
        self.session.foresee_fight(seat, plan)
    }
    fn update(&self, seat: PlayerId, seen: usize) -> Update {
        self.update(seat, seen)
    }
    fn summary(&self) -> Summary {
        self.summary()
    }
}
