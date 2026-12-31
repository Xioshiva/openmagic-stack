//! Who sits at the table: a built-in bot, a person, or another program.

use crate::person::Person;
use rules_bots::*;
use rules_core::*;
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
        Some(("cmd", line)) => Program::start(line).map(Seat::Program),
        _ => match name {
            "rules" => Ok(Seat::Bot(Box::new(RuleBot::new(db.clone())))),
            "random" => Ok(Seat::Bot(Box::new(RandomBot::new(seed)))),
            _ => Err(format!("unknown bot {name:?}; use rules, random or cmd:PROGRAM")),
        },
    }
}

/// A bot in another process and any language. It gets one line of JSON per
/// decision and answers with a line that holds the number of an option.
pub struct Program {
    child: Child,
    /// Closed when the game is over.
    to: Option<ChildStdin>,
    from: BufReader<ChildStdout>,
}

impl Program {
    fn start(line: &str) -> Result<Self, String> {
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
        Ok(Program { child, to, from })
    }

    fn choose(&mut self, game: &Game, d: &Decision) -> Result<usize, String> {
        let options: Vec<String> = d.options.iter().map(|o| game.describe(o)).collect();
        let message = serde_json::json!({ "view": game.view(d.player), "options": options });
        let to = self.to.as_mut().ok_or("the game is over")?;
        writeln!(to, "{message}").map_err(|e| format!("the bot program stopped: {e}"))?;
        let mut answer = String::new();
        self.from.read_line(&mut answer).map_err(|e| e.to_string())?;
        match answer.trim().parse() {
            Ok(n) if n < d.options.len() => Ok(n),
            _ => Err(format!(
                "the bot program answered {:?}, expected a number below {}",
                answer.trim(),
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
            let _ = writeln!(to, "{}", serde_json::json!({ "view": view, "options": [] }));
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
    let start = game.take_events();
    on_events(game, &start);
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
                    on_events(game, &events);
                    continue;
                }
            },
        };
        let events = game.choose(index)?;
        on_events(game, &events);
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
