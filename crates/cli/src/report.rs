//! Plays many games between two bots and sums them up.

use crate::decks;
use crate::seat::{bot, run};
use rules_core::*;
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// Far more than a normal game takes; stops games that never end.
const LIMIT: usize = 200_000;

#[derive(Clone, Default, Debug, Serialize)]
pub struct Score {
    pub games: u64,
    pub wins: u64,
}

impl Score {
    fn add(&mut self, won: bool) {
        self.games += 1;
        self.wins += u64::from(won);
    }
    /// Win rate with its 95% Wilson interval, in percent.
    fn text(&self) -> String {
        if self.games == 0 {
            return "no games".into();
        }
        let (n, z) = (self.games as f64, 1.96f64);
        let p = self.wins as f64 / n;
        let mid = (p + z * z / (2.0 * n)) / (1.0 + z * z / n);
        let half = z / (1.0 + z * z / n) * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt();
        format!(
            "{:.1}% of {} games (95% sure: {:.1}% to {:.1}%)",
            100.0 * p,
            self.games,
            100.0 * (mid - half).max(0.0),
            100.0 * (mid + half)
        )
    }
}

/// The result of a match, seen from bot `a`. Draws and unfinished games are
/// only in their own counters.
#[derive(Clone, Default, Debug, Serialize)]
pub struct Report {
    pub a: String,
    pub b: String,
    pub first_seed: u64,
    pub games: u64,
    pub draws: u64,
    pub unfinished: u64,
    pub decided: Score,
    pub when_first: Score,
    pub when_second: Score,
    /// By deck of `a`, then deck of `b`.
    pub by_decks: BTreeMap<String, Score>,
    pub losses_by: BTreeMap<String, u64>,
    pub turns: u64,
    pub decisions: u64,
}

struct Played {
    decks: String,
    a_first: bool,
    result: Option<GameResult>,
    reasons: Vec<String>,
    turns: u64,
    decisions: u64,
}

fn play_one(db: &Arc<CardDb>, a: &str, b: &str, first_seed: u64, i: u64) -> Result<Played, String> {
    // Every deck pairing, with each side going first, on the same seed.
    let decks = decks();
    let n = decks.len() as u64;
    let (x, y) = ((i / 2 % n) as usize, (i / 2 / n % n) as usize);
    let seed = first_seed + i / (2 * n * n);
    let a_first = i.is_multiple_of(2);
    let config = GameConfig {
        first_player: Some(PlayerId(u8::from(!a_first))),
        ..GameConfig::default()
    };
    let cards = [decks[x].1.main.clone(), decks[y].1.main.clone()];
    let mut game = Game::new(db.clone(), config, &cards, seed)?;
    let mut seats = [bot(a, db, 2 * seed)?, bot(b, db, 2 * seed + 1)?];
    let mut reasons = vec![];
    let result = run(&mut game, &mut seats, LIMIT, |_, events| {
        for e in events {
            if let Event::PlayerLost { reason, .. } = e {
                reasons.push(format!("{reason:?}"));
            }
        }
    })
    .map_err(|e| format!("game {i} (seed {seed}): {e}"))?;
    Ok(Played {
        decks: format!("{} vs {}", decks[x].0, decks[y].0),
        a_first,
        result,
        reasons,
        turns: game.turn() as u64,
        decisions: game.history().len() as u64,
    })
}

/// Plays `games` games on all processor cores. The result does not depend on
/// how many there are.
pub fn selfplay(db: &Arc<CardDb>, a: &str, b: &str, games: u64, first_seed: u64) -> Result<Report, String> {
    let next = AtomicU64::new(0);
    let work = || {
        let mut out = vec![];
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= games {
                return Ok(out);
            }
            out.push(play_one(db, a, b, first_seed, i)?);
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let parts: Vec<Result<Vec<Played>, String>> = std::thread::scope(|s| {
        let running: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        running.into_iter().map(|t| t.join().expect("a game crashed")).collect()
    });
    let mut r = Report {
        a: a.into(),
        b: b.into(),
        first_seed,
        ..Report::default()
    };
    for part in parts {
        for g in part? {
            r.games += 1;
            r.turns += g.turns;
            r.decisions += g.decisions;
            for reason in g.reasons {
                *r.losses_by.entry(reason).or_default() += 1;
            }
            match g.result {
                Some(GameResult::Won(p)) => {
                    let won = p == PlayerId(0);
                    r.decided.add(won);
                    if g.a_first {
                        r.when_first.add(won);
                    } else {
                        r.when_second.add(won);
                    }
                    r.by_decks.entry(g.decks).or_default().add(won);
                }
                Some(GameResult::Draw) => r.draws += 1,
                None => r.unfinished += 1,
            }
        }
    }
    Ok(r)
}

pub fn print(r: &Report, started: Instant) {
    let per_game = |n: u64| n as f64 / r.games.max(1) as f64;
    println!("{} against {}", r.a, r.b);
    println!("  {} wins {}", r.a, r.decided.text());
    println!("  going first:  {}", r.when_first.text());
    println!("  going second: {}", r.when_second.text());
    println!("  draws {}, unfinished {}", r.draws, r.unfinished);
    for (decks, score) in &r.by_decks {
        println!("  {decks}: {}", score.text());
    }
    let reasons: Vec<String> = r.losses_by.iter().map(|(k, n)| format!("{k} {n}")).collect();
    println!("  games lost by: {}", reasons.join(", "));
    println!(
        "  per game: {:.1} turns, {:.0} decisions",
        per_game(r.turns),
        per_game(r.decisions)
    );
    println!("  took {:.1?}", started.elapsed());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 160 games: a coin flip would reach 85% once in many billions of runs.
    #[test]
    fn rule_bot_clearly_beats_random_bot() {
        let r = selfplay(&rules_cards::starter_db(), "rules", "random", 160, 1).unwrap();
        assert_eq!(r.unfinished, 0);
        assert!(r.decided.wins * 100 >= r.games * 85, "{r:?}");
    }

    /// This `sed` answers every message with the name of the built-in bot.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_program_can_let_a_built_in_bot_decide() {
        let db = rules_cards::starter_db();
        let played = |a: &str| {
            let r = selfplay(&db, a, "random", 8, 3).unwrap();
            (r.decided.wins, r.turns, r.decisions)
        };
        assert_eq!(played("cmd:sed -u s/.*/rules/"), played("rules"));
        assert!(selfplay(&db, "cmd:sed -u s/.*/maybe/", "random", 1, 3)
            .unwrap_err()
            .contains("\"maybe\""));
    }

    #[test]
    fn same_seed_same_report() {
        let db = rules_cards::starter_db();
        let run = || format!("{:?}", selfplay(&db, "rules", "rules", 16, 7).unwrap());
        assert_eq!(run(), run());
    }
}
