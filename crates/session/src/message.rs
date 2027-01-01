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
    /// Which option these [`Prefs`] stand for now. Changes nothing.
    Automatic { prefs: Prefs },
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

impl Session {
    pub fn handle(&mut self, seat: PlayerId, request: Request) -> Response {
        match self.try_handle(seat, request) {
            Ok(r) => r,
            Err(e) => Response::Error(e),
        }
    }

    /// Like [`Session::handle`] for JSON text. Always answers with JSON.
    pub fn handle_json(&mut self, seat: PlayerId, request: &str) -> String {
        let response = match serde_json::from_str(request) {
            Ok(r) => self.handle(seat, r),
            Err(e) => Response::Error(Refusal::new(ErrorCode::BadRequest, e.to_string())),
        };
        serde_json::to_string(&response).expect("responses are plain data")
    }

    fn try_handle(&mut self, seat: PlayerId, request: Request) -> Result<Response, Refusal> {
        let watches = seat == SPECTATOR && matches!(request, Request::Look { .. });
        if seat.0 as usize >= self.setup.seats.len() && !watches {
            return Err(Refusal::new(ErrorCode::UnknownSeat, format!("there is no {seat}")));
        }
        let seen = match request {
            Request::Look { seen } => seen,
            Request::Choose { revision, option, seen } => {
                self.must_be_current(revision)?;
                self.choose(seat, option)?;
                seen
            }
            Request::TakeBack { revision, seen } => {
                self.must_be_current(revision)?;
                self.take_back(seat)?;
                seen
            }
            Request::Concede { seen } => {
                self.concede(seat)?;
                seen
            }
            Request::Automatic { prefs } => {
                return Ok(Response::Automatic {
                    revision: self.revision(),
                    option: self.automatic(seat, &prefs),
                });
            }
        };
        Ok(Response::Update(Box::new(self.update(seat, seen))))
    }

    fn must_be_current(&self, revision: usize) -> Result<(), Refusal> {
        if revision == self.revision() {
            return Ok(());
        }
        let message = format!("this answers revision {revision}, the game is at {}", self.revision());
        Err(Refusal::new(ErrorCode::Stale, message))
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
