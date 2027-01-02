//! One game or match, and the bots in it.

use rules_bots::Agent;
use rules_core::*;
use rules_session::{Match, Refusal};
use std::sync::Arc;

/// A game or a match with its bots. Somebody else says which player a request comes from.
pub struct Table {
    game: Match,
    bots: Vec<Option<Box<dyn Agent + Send>>>,
    /// The number of the game in the match that the bots were made for.
    bots_for: usize,
    /// Whether bots answer by themselves.
    alone: bool,
    /// The engine failed in the middle of something. The record still works.
    pub(crate) broken: bool,
}

/// After so many decisions of bots in a row it is a game that never ends.
const ENDLESS: u32 = 200_000;

impl Table {
    /// With the bots that the seats name.
    pub fn new(game: Match, db: &Arc<CardDb>) -> Result<Table, String> {
        Ok(Table {
            bots: bots_of(&game, db)?,
            bots_for: game.number(),
            game,
            alone: false,
            broken: false,
        })
    }

    pub fn game(&self) -> &Match {
        &self.game
    }

    /// From now on, bots answer as soon as it is their turn to.
    pub fn always_play_bots(&mut self, db: &Arc<CardDb>) -> Result<(), String> {
        self.alone = true;
        self.play_bots(db, ENDLESS).map(|_| ())
    }

    /// Lets bots decide until a person has to, the game is over, or `limit` decisions
    /// were made. Returns how many were. A limit of 1 shows every step. Between two games
    /// of a match, bots keep their decks.
    pub fn play_bots(&mut self, db: &Arc<CardDb>, limit: u32) -> Result<u32, String> {
        let said = |e: Refusal| e.message;
        for done in 0..limit {
            let seats = (0..self.bots.len()).map(|i| PlayerId(i as u8));
            let mut bots = seats.filter(|p| self.bots[p.0 as usize].is_some() && !self.broken);
            if let Some(p) = bots.find(|p| self.game.is_sideboarding(*p)) {
                self.game.sideboard(p, None).map_err(said)?;
                continue;
            }
            if self.bots_for != self.game.number() {
                (self.bots, self.bots_for) = (bots_of(&self.game, db)?, self.game.number());
            }
            let bot = self
                .game
                .waiting_for()
                .and_then(|p| Some((p, self.bots[p.0 as usize].as_mut()?)));
            let Some((p, bot)) = bot.filter(|_| !self.broken) else {
                return Ok(done);
            };
            self.game.choose_with(p, |v, d| bot.choose(v, d)).map_err(said)?;
        }
        Ok(limit)
    }

    /// Which option a bot would pick now. `None` if nobody has to decide anything, as
    /// after the end of the game.
    pub fn ask_bot(&self, db: &Arc<CardDb>, name: &str) -> Result<Option<usize>, String> {
        let session = self.game.session();
        let Some(p) = session.waiting_for() else {
            return Ok(None);
        };
        let view = session.game().view(p);
        let decision = view.decision.as_ref().expect("it is this seat's decision");
        Ok(Some(
            bot(name, db, self.game.revision() as u64)?.choose(&view, decision),
        ))
    }

    /// Answers a request from the player in this seat, see `docs/SESSION.md`.
    pub fn handle(&mut self, db: &Arc<CardDb>, seat: PlayerId, request: &str) -> Result<String, String> {
        if self.broken {
            return Err("this game broke off because of a mistake in the engine, only its record is left".into());
        }
        let before = self.game.revision();
        let answer = self.game.handle_json(seat, request);
        if self.game.revision() == before || !self.alone || self.play_bots(db, ENDLESS)? == 0 {
            return Ok(answer);
        }
        // The bots went on, so the answer is old.
        let seen = serde_json::from_str::<Seen>(request).map_or(0, |r| r.seen);
        Ok(self
            .game
            .handle_json(seat, &format!(r#"{{"type": "look", "seen": {seen}}}"#)))
    }
}

#[derive(serde::Deserialize)]
struct Seen {
    #[serde(default)]
    seen: usize,
}

/// New bots for the current game of a match.
fn bots_of(game: &Match, db: &Arc<CardDb>) -> Result<Vec<Option<Box<dyn Agent + Send>>>, String> {
    let seed = game.record().setup.seed ^ ((game.revision() as u64) << 32);
    let bots = game.seats().iter().enumerate();
    bots.map(|(i, s)| {
        let bot = s
            .bot
            .as_deref()
            .map(|name| bot(name, db, seed.wrapping_add(i as u64 + 1)));
        bot.transpose()
    })
    .collect()
}

fn bot(name: &str, db: &Arc<CardDb>, seed: u64) -> Result<Box<dyn Agent + Send>, String> {
    let all = rules_bots::NAMES.join(", ");
    rules_bots::built_in(name, db, seed).ok_or_else(|| format!("there is no bot {name:?}, only {all}"))
}
