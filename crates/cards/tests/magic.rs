//! Checks the pack of real cards: every definition is valid, and random games
//! with random decks from it run without problems.
#![cfg(feature = "magic")]

use rules_cards::full_db;
use rules_core::*;
use std::time::Instant;

#[test]
fn every_real_card_is_valid() {
    let db = full_db();
    let errors: Vec<String> = db.iter().filter_map(|(id, _)| db.read(id).err()).collect();
    assert!(
        errors.is_empty(),
        "{} errors: {:#?}",
        errors.len(),
        &errors[..errors.len().min(40)]
    );
    db.check().unwrap();
}

#[test]
fn name_list_is_up_to_date() {
    let packs = rules_cards::magic_cards();
    let sources: Vec<&dyn rules_cards::CardSource> = packs.iter().map(|p| p as _).collect();
    let db = rules_cards::build_db(&sources).unwrap();
    let file = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/MAGIC_CARDS.md")).unwrap();
    assert!(
        file == rules_cards::name_list(&db, rules_cards::magic_total()),
        "run `cargo run -p rules-cards --features magic --bin card-list`"
    );
}

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// Plays random games with decks of random cards. `MAGIC_GAMES` sets how many.
/// Half of the cards are those in the file `MAGIC_NAMES`, if there is one, with a
/// name in each line. With `MAGIC_TRACE` every choice is printed before it is
/// made, with the seconds since the start, for `tools/nightly`.
#[test]
fn random_games_with_random_cards() {
    let db = full_db();
    let mut lands = vec![];
    let mut others = vec![];
    let mut conspiracies = vec![];
    let mut attractions = vec![];
    for (id, _) in db.iter() {
        let c = db.card(id);
        if !c.token {
            let list = if c.types.contains(&CardType::Land) {
                &mut lands
            } else if c.types.contains(&CardType::Conspiracy) {
                &mut conspiracies
            } else if c.is_attraction() {
                &mut attractions
            } else {
                &mut others
            };
            list.push(c.name.clone());
        }
    }
    if let Ok(file) = std::env::var("MAGIC_NAMES") {
        let names = std::fs::read_to_string(file).unwrap();
        for list in [&mut lands, &mut others] {
            let some: Vec<String> = list
                .iter()
                .filter(|c| names.lines().any(|n| n == *c))
                .cloned()
                .collect();
            let times = list.len() / some.len().max(1);
            list.extend((0..times).flat_map(|_| some.clone()));
        }
    }
    let games: u64 = std::env::var("MAGIC_GAMES")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(40);
    let first: u64 = std::env::var("MAGIC_SEED")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(1);
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()) as u64;
    std::thread::scope(|s| {
        for t in 0..threads {
            let (db, from) = (&db, [&lands[..], &others, &conspiracies, &attractions]);
            s.spawn(move || {
                for seed in (first..first + games).filter(|g| g % threads == t) {
                    play(db.clone(), from, seed);
                }
            });
        }
    });
}

fn play(db: std::sync::Arc<CardDb>, from: [&[String]; 4], seed: u64) {
    let [lands, others, conspiracies, attractions] = from;
    let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let mut any = |of: &[String], n: usize| -> Vec<(String, u32)> {
        (0..n).map(|_| (of[rng.below(of.len())].clone(), 1)).collect()
    };
    let seats: Vec<SeatCards> = (0..2)
        .map(|_| {
            // Lands for all colours, so that most cards can be cast.
            let mut d: Vec<(String, u32)> = ["Plains", "Island", "Swamp", "Mountain", "Forest"]
                .iter()
                .map(|l| (l.to_string(), 5))
                .collect();
            d.extend(any(lands, 4));
            d.extend(any(others, 36));
            SeatCards {
                deck: d,
                sideboard: any(conspiracies, (seed % 3) as usize),
                attractions: any(attractions, (seed % 5) as usize),
                ..SeatCards::default()
            }
        })
        .collect();
    let config = GameConfig {
        starting_hand: 10,
        ante: seed.is_multiple_of(4),
        ..Default::default()
    };
    let mut log = vec![];
    let guard = Report(seed, format!("{seats:?}"));
    let trace = std::env::var_os("MAGIC_TRACE").map(|_| Instant::now());
    let mut g = Game::with_seats(db, config, &seats, seed).unwrap();
    for _ in 0..6000 {
        let Some(d) = g.decision() else { break };
        assert!(!d.options.is_empty(), "seed {seed}: no options for {:?}", d.kind);
        // Passing priority too often would leave most cards in hand.
        let mut i = rng.below(d.options.len());
        if d.options.len() > 1 && d.options[i] == Choice::Pass {
            i = rng.below(d.options.len());
        }
        // A free ability would be activated again and again, and each time takes longer.
        if g.stack().len() > 40 {
            i = d.options.iter().position(|c| *c == Choice::Pass).unwrap_or(i);
        }
        log.push(i);
        if let Some(start) = trace {
            let (at, what) = (start.elapsed().as_secs_f32(), g.describe(&d.options[i]));
            eprintln!("[{at:.3}] turn {}, {:?}, {}: {what}", g.turn(), g.step(), d.player);
        }
        g.choose(i).unwrap();
    }
    if let Some(start) = trace {
        eprintln!("[{:.3}] done", start.elapsed().as_secs_f32());
    }
    std::mem::forget(guard);
}

/// Says which game was running when something panics.
struct Report(u64, String);
impl Drop for Report {
    fn drop(&mut self) {
        eprintln!(
            "problem in the game with MAGIC_SEED={} MAGIC_GAMES=1: {}",
            self.0, self.1
        );
    }
}
