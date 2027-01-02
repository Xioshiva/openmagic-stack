//! The JSON messages. Everything a client sends is a [`Request`] and
//! everything it gets is a [`Response`].

use crate::*;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    /// Changes nothing.
    Look {
        /// How many events the client already has. It gets the later ones.
        #[serde(default)]
        seen: usize,
    },
    Choose {
        revision: usize,
        /// `index` of an entry in `decision.options`.
        option: usize,
        #[serde(default)]
        seen: usize,
    },
    TakeBack {
        revision: usize,
        #[serde(default)]
        seen: usize,
    },
    Concede {
        #[serde(default)]
        seen: usize,
    },
    /// Between two games of a [`Match`]: I play the next game with this deck. Without
    /// the lists I keep the one I have.
    Sideboard {
        #[serde(default)]
        main: Option<Vec<(String, u32)>>,
        #[serde(default)]
        sideboard: Option<Vec<(String, u32)>>,
        #[serde(default)]
        seen: usize,
    },
    /// I give up the whole [`Match`].
    ConcedeMatch {
        #[serde(default)]
        seen: usize,
    },
    /// Once the game is over: turn up the next card of my library. See
    /// [`Session::next_card`].
    NextCard {
        #[serde(default)]
        seen: usize,
    },
    /// Once the game is over: everybody may see my hand. See [`Session::show_hand`].
    ShowHand {
        #[serde(default)]
        seen: usize,
    },
    /// Which option these [`Prefs`] stand for now. Changes nothing.
    Automatic { prefs: Prefs },
    /// What the engine would use to pay the mana, see [`Game::payment_ahead`]. Changes nothing.
    Payment {
        revision: usize,
        /// Without it, for what is being announced.
        #[serde(default)]
        option: Option<usize>,
    },
    /// How the fight ends if nobody does anything else, as it stands or with these
    /// attackers or blocks. Changes nothing.
    ForeseeFight {
        revision: usize,
        #[serde(default)]
        plan: Vec<Fight>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Update(Box<Update>),
    /// The answer to [`Request::Automatic`]: `null` if the player has to say
    /// it themselves, or it is not their decision.
    Automatic {
        revision: usize,
        option: Option<usize>,
    },
    /// The answer to [`Request::Payment`]: `null` if there is nothing to pay for.
    Payment {
        revision: usize,
        payment: Option<AutoPayment>,
    },
    /// The answer to [`Request::ForeseeFight`].
    FightForeseen {
        revision: usize,
        #[serde(flatten)]
        seen: Foreseen,
    },
    /// Nothing changed.
    Error(Refusal),
}

/// Everything a client needs to draw the game for one seat.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Update {
    pub seat: PlayerId,
    pub revision: usize,
    /// Player names by seat.
    pub names: Vec<String>,
    /// What the client had not seen yet.
    pub events: Vec<EventLine>,
    /// Pass this as `seen` next time.
    pub seen: usize,
    /// Its `decision` is always empty; use the one below, which has texts.
    pub view: PlayerView,
    /// Only there when this seat has to decide.
    pub decision: Option<DecisionView>,
    pub can_take_back: bool,
    /// Only there in a [`Match`] of several games.
    #[serde(rename = "match", skip_serializing_if = "Option::is_none")]
    pub of_match: Option<MatchView>,
    /// By seat, once the game is over: the cards that were never played, as far as this
    /// seat may know them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<AfterView>,
}

/// Where a [`Match`] stands.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MatchView {
    pub best_of: u32,
    /// The number of the game that the rest of the update is about, from 1 on.
    pub game: usize,
    /// How many games each seat has won.
    pub wins: Vec<u32>,
    /// How each game ended so far.
    pub results: Vec<GameResult>,
    /// Who won the match, once it is over.
    pub result: Option<GameResult>,
    /// Only there between two games, when everybody can change their deck. The rest of
    /// the update is about the game before then.
    pub next: Option<NextGame>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NextGame {
    /// Which seats have said with which deck they play. Once all have, the game begins.
    pub ready: Vec<bool>,
    /// Who decides at the start of the game who takes the first turn.
    pub chooser: PlayerId,
    /// The deck of this seat: what it has just said, or else the one of the last game.
    /// Others never see it, and neither do they learn that it changed.
    pub deck: Option<Deck>,
    /// The deck of this seat at the start of the match.
    pub original: Option<Deck>,
    /// Cards of which everybody can take as many as they like, such as basic lands in
    /// Limited. All others have to be in `original`.
    pub free_cards: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EventLine {
    /// Plain English, or nothing if it is not worth a line in a log.
    pub text: Option<String>,
    /// An [`Event`]. Object ids that this seat may not know are `null`.
    pub event: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DecisionView {
    pub kind: DecisionKind,
    /// The player whose decision this is, if the seat makes it for somebody
    /// they control. The options are about that player's cards then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acts_for: Option<PlayerId>,
    /// The kind in plain English, such as "Choose a target for Ember Bolt."
    pub question: String,
    pub options: Vec<OptionView>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OptionView {
    pub index: usize,
    /// Plain English.
    pub text: String,
    pub choice: Choice,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Refusal {
    pub code: ErrorCode,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// The message is not a valid request.
    BadRequest,
    UnknownSeat,
    NotYourDecision,
    /// The game went on since the client last looked. Look again.
    Stale,
    /// Not possible now.
    Illegal,
    GameOver,
}

impl Refusal {
    pub(crate) fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Refusal {
            code,
            message: message.into(),
        }
    }
    pub(crate) fn illegal(message: String) -> Self {
        Self::new(ErrorCode::Illegal, message)
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for Refusal {}

/// What answers requests and plays records again: one game or a match.
pub(crate) trait Table {
    /// How many there are.
    fn seats(&self) -> usize;
    fn revision(&self) -> usize;
    /// Who has to decide something in the game.
    fn waiting_for(&self) -> Option<PlayerId>;
    fn act(&mut self, seat: PlayerId, action: Action) -> Result<(), Refusal>;
    fn next_card(&mut self, seat: PlayerId) -> Result<(), Refusal>;
    fn show_hand(&mut self, seat: PlayerId) -> Result<(), Refusal>;
    fn automatic(&self, seat: PlayerId, prefs: &Prefs) -> Option<usize>;
    fn payment(&self, seat: PlayerId, option: Option<usize>) -> Option<AutoPayment>;
    fn foresee_fight(&self, seat: PlayerId, plan: &[Fight]) -> Result<Foreseen, Refusal>;
    fn update(&self, seat: PlayerId, seen: usize) -> Update;
    fn summary(&self) -> Summary;
}

pub(crate) fn answer(table: &mut impl Table, seat: PlayerId, request: Request) -> Response {
    try_answer(table, seat, request).unwrap_or_else(Response::Error)
}

pub(crate) fn answer_json(table: &mut impl Table, seat: PlayerId, request: &str) -> String {
    let response = match serde_json::from_str(request) {
        Ok(r) => answer(table, seat, r),
        Err(e) => Response::Error(Refusal::new(ErrorCode::BadRequest, e.to_string())),
    };
    serde_json::to_string(&response).expect("responses are plain data")
}

fn try_answer(table: &mut impl Table, seat: PlayerId, request: Request) -> Result<Response, Refusal> {
    let watches = seat == SPECTATOR && matches!(request, Request::Look { .. });
    if seat.0 as usize >= table.seats() && !watches {
        return Err(Refusal::new(ErrorCode::UnknownSeat, format!("there is no {seat}")));
    }
    let (action, seen) = match request {
        Request::Look { seen } => return Ok(Response::Update(Box::new(table.update(seat, seen)))),
        Request::Automatic { prefs } => {
            return Ok(Response::Automatic {
                revision: table.revision(),
                option: table.automatic(seat, &prefs),
            });
        }
        // These two are no actions of the game.
        Request::NextCard { seen } => {
            table.next_card(seat)?;
            return Ok(Response::Update(Box::new(table.update(seat, seen))));
        }
        Request::ShowHand { seen } => {
            table.show_hand(seat)?;
            return Ok(Response::Update(Box::new(table.update(seat, seen))));
        }
        Request::Payment { revision, option } => {
            must_be_current(table, revision)?;
            return Ok(Response::Payment {
                revision,
                payment: table.payment(seat, option),
            });
        }
        Request::ForeseeFight { revision, plan } => {
            must_be_current(table, revision)?;
            let seen = table.foresee_fight(seat, &plan)?;
            return Ok(Response::FightForeseen { revision, seen });
        }
        Request::Choose { revision, option, seen } => {
            must_be_current(table, revision)?;
            // There are never that many options.
            (Action::Choose(option.try_into().unwrap_or(u32::MAX)), seen)
        }
        Request::TakeBack { revision, seen } => {
            must_be_current(table, revision)?;
            (Action::TakeBack, seen)
        }
        Request::Concede { seen } => (Action::Concede(seat), seen),
        Request::ConcedeMatch { seen } => (Action::ConcedeMatch(seat), seen),
        Request::Sideboard { main, sideboard, seen } => {
            let lists = match (main, sideboard) {
                (None, None) => None,
                // Decks leave out a sideboard without cards, too.
                (Some(main), sideboard) => Some(DeckLists {
                    main,
                    sideboard: sideboard.unwrap_or_default(),
                }),
                (None, Some(_)) => {
                    let message = "a new deck needs its `main` list";
                    return Err(Refusal::new(ErrorCode::BadRequest, message));
                }
            };
            (Action::Sideboard { seat, lists }, seen)
        }
    };
    table.act(seat, action)?;
    Ok(Response::Update(Box::new(table.update(seat, seen))))
}

fn must_be_current(table: &impl Table, revision: usize) -> Result<(), Refusal> {
    let now = table.revision();
    if revision == now {
        return Ok(());
    }
    let message = format!("this answers revision {revision}, the game is at {now}");
    Err(Refusal::new(ErrorCode::Stale, message))
}

impl Table for Session {
    fn seats(&self) -> usize {
        self.setup.seats.len()
    }
    fn revision(&self) -> usize {
        self.revision()
    }
    fn waiting_for(&self) -> Option<PlayerId> {
        self.waiting_for()
    }
    fn act(&mut self, seat: PlayerId, action: Action) -> Result<(), Refusal> {
        match action {
            Action::Choose(option) => self.choose(seat, option as usize),
            Action::TakeBack => self.take_back(seat),
            Action::Concede(p) => self.concede(p),
            Action::ConcedeMatch(_) | Action::Sideboard { .. } => {
                Err(Refusal::illegal("this is a single game and not a match".into()))
            }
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
        self.foresee_fight(seat, plan)
    }
    fn update(&self, seat: PlayerId, seen: usize) -> Update {
        self.update(seat, seen)
    }
    fn summary(&self) -> Summary {
        self.summary()
    }
}

impl Session {
    pub fn handle(&mut self, seat: PlayerId, request: Request) -> Response {
        answer(self, seat, request)
    }

    /// Like [`Session::handle`] for JSON text. Always answers with JSON.
    pub fn handle_json(&mut self, seat: PlayerId, request: &str) -> String {
        answer_json(self, seat, request)
    }

    /// The game for one seat, with the events after the first `seen`. The seat
    /// must exist, or be [`SPECTATOR`] for somebody who only watches.
    pub fn update(&self, seat: PlayerId, seen: usize) -> Update {
        let mut view = self.game.view(seat);
        let decision = view.decision.take().map(|d| DecisionView {
            question: self.game.question(&d),
            kind: d.kind,
            acts_for: d.acts_for,
            options: d
                .options
                .into_iter()
                .enumerate()
                .map(|(index, choice)| OptionView {
                    index,
                    text: self.game.describe(&choice),
                    choice,
                })
                .collect(),
        });
        Update {
            seat,
            revision: self.revision(),
            names: self.setup.seats.iter().map(|s| s.name.clone()).collect(),
            events: self
                .log
                .iter()
                .skip(seen)
                .map(|l| EventLine {
                    text: l.text.clone(),
                    event: hide(&l.event, seat),
                })
                .collect(),
            seen: self.log.len(),
            view,
            decision,
            can_take_back: self.can_take_back(seat),
            of_match: None,
            after: self.after(seat),
        }
    }
}

/// Ids of cards in hidden zones let the others follow a card from the deck
/// list to the hand and on to the table, so only the owner gets them.
fn hide(event: &Event, seat: PlayerId) -> Value {
    let mut v = serde_json::to_value(event).expect("events are plain data");
    let hidden = |z: Zone| matches!(z, Zone::Library | Zone::Hand);
    match event {
        Event::Drew { player, .. } if *player != seat => v["card"] = Value::Null,
        Event::Moved { owner, from, to, .. } if *owner != seat => {
            if hidden(*from) {
                v["old"] = Value::Null;
            }
            if hidden(*to) {
                v["new"] = Value::Null;
            }
        }
        _ => {}
    }
    v
}
