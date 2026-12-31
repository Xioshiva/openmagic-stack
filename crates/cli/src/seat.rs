//! Who sits at the table: a built-in bot, a person, or another program.

use crate::person::Person;
use rules_bots::*;
use rules_core::*;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;

/// Something that answers decisions. Unlike an [`Agent`] it may ask the game
/// for descriptions, which people and language models need.
pub enum Seat {
    Bot(Box<dyn Agent>),
    Person(Person),
    Program(Program),
}

/// Bots by name: `rules`, `random` or `cmd:PROGRAM ARGS`.
pub fn bot(name: &str, db: &Arc<CardDb>, seed: u64) -> Result<Seat, String> {
    match name.split_once(':') {
        Some(("cmd", line)) => Program::start(line, db, seed).map(Seat::Program),
        _ => by_name(name, db, seed)
            .map(Seat::Bot)
            .ok_or_else(|| format!("unknown bot {name:?}; use {} or cmd:PROGRAM", NAMES.join(", "))),
    }
}

/// A bot in another process and any language. It gets one line of JSON per
/// decision and answers with a line that holds the number of an option, or
/// the name of a built-in bot that decides instead.
pub struct Program {
    child: Child,
    /// Closed when the game is over.
    to: Option<ChildStdin>,
    from: BufReader<ChildStdout>,
    /// What happened since the last message, as text.
    events: Vec<String>,
    /// Built-in bots that have decided for this one.
    helpers: BTreeMap<String, Box<dyn Agent>>,
    db: Arc<CardDb>,
    seed: u64,
}

impl Program {
    fn start(line: &str, db: &Arc<CardDb>, seed: u64) -> Result<Self, String> {
        let mut words = line.split_whitespace();
        let name = words.next().ok_or("cmd: needs a program")?;
        let mut child = Command::new(name)
            .args(words)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot start {name}: {e}"))?;
        let to = child.stdin.take();
        let from = BufReader::new(child.stdout.take().unwrap());
        Ok(Program {
            child,
            to,
            from,
            events: vec![],
            helpers: BTreeMap::new(),
            db: db.clone(),
            seed,
        })
    }

    fn choose(&mut self, game: &Game, d: &Decision) -> Result<usize, String> {
        let options: Vec<String> = d.options.iter().map(|o| game.describe(o)).collect();
        let view = game.view(d.player);
        let message = serde_json::json!({
            "question": game.question(d),
            "options": options,
            "events": std::mem::take(&mut self.events),
            "view": view,
        });
        let to = self.to.as_mut().ok_or("the game is over")?;
        writeln!(to, "{message}").map_err(|e| format!("the bot program stopped: {e}"))?;
        let mut answer = String::new();
        self.from.read_line(&mut answer).map_err(|e| e.to_string())?;
        let answer = answer.trim();
        if NAMES.contains(&answer) && !self.helpers.contains_key(answer) {
            let new = by_name(answer, &self.db, self.seed).expect("a listed bot");
            self.helpers.insert(answer.into(), new);
        }
        if let Some(helper) = self.helpers.get_mut(answer) {
            return Ok(helper.choose(&view, d));
        }
        match answer.parse() {
            Ok(n) if n < d.options.len() => Ok(n),
            _ => Err(format!(
                "the bot program answered {answer:?}, expected a number below {} or the name of a bot",
                d.options.len()
            )),
        }
    }
}

impl Program {
    /// Sends the final view without options, then gives the program a few
    /// seconds to save what it learned.
    fn game_over(&mut self, view: &PlayerView) {
        if let Some(mut to) = self.to.take() {
            let events = std::mem::take(&mut self.events);
            let last = serde_json::json!({ "options": [], "events": events, "view": view });
            let _ = writeln!(to, "{last}");
        }
        for _ in 0..500 {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Runs a game until it ends, or `limit` decisions were made.
pub fn run(
    game: &mut Game,
    seats: &mut [Seat],
    limit: usize,
    mut on_events: impl FnMut(&Game, &[Event]),
) -> Result<Option<GameResult>, String> {
    // Texts have to be made now, because the game forgets objects that are gone.
    let mut tell = |game: &Game, seats: &mut [Seat], events: &[Event]| {
        on_events(game, events);
        for seat in seats {
            if let Seat::Program(p) = seat {
                p.events.extend(events.iter().filter_map(|e| game.describe_event(e)));
            }
        }
    };
    let start = game.take_events();
    tell(game, seats, &start);
    for _ in 0..limit {
        let Some(d) = game.decision().cloned() else { break };
        let index = match &mut seats[d.player.0 as usize] {
            Seat::Bot(b) => b.choose(&game.view(d.player), &d),
            Seat::Program(p) => p.choose(game, &d)?,
            Seat::Person(p) => match p.choose(game, &d) {
                Some(i) => i,
                None => {
                    // The person took something back or gave up.
                    let events = game.take_events();
                    tell(game, seats, &events);
                    continue;
                }
            },
        };
        let events = game.choose(index)?;
        tell(game, seats, &events);
    }
    if game.result().is_some() {
        for (i, seat) in seats.iter_mut().enumerate() {
            let view = game.view(PlayerId(i as u8));
            match seat {
                Seat::Bot(b) => b.game_over(&view),
                Seat::Program(p) => p.game_over(&view),
                Seat::Person(_) => {}
            }
        }
    }
    Ok(game.result())
}
