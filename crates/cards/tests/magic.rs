//! Checks the pack of real cards: every definition is valid, and random games
//! with random decks from it run without problems.
#![cfg(feature = "magic")]

use rules_cards::full_db;
use rules_core::*;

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
#[test]
fn random_games_with_random_cards() {
    let db = full_db();
    let mut lands = vec![];
    let mut others = vec![];
    for (id, _) in db.iter() {
        let c = db.card(id);
        if !c.token {
            let list = if c.types.contains(&CardType::Land) {
                &mut lands
            } else {
                &mut others
            };
            list.push(c.name.clone());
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
            let (db, lands, others) = (&db, &lands, &others);
            s.spawn(move || {
                for seed in (first..first + games).filter(|g| g % threads == t) {
                    play(db.clone(), lands, others, seed);
                }
            });
        }
    });
}

fn play(db: std::sync::Arc<CardDb>, lands: &[String], others: &[String], seed: u64) {
    let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let decks: Vec<Vec<(String, u32)>> = (0..2)
        .map(|_| {
            // Lands for all colours, so that most cards can be cast.
            let mut d: Vec<(String, u32)> = ["Plains", "Island", "Swamp", "Mountain", "Forest"]
                .iter()
                .map(|l| (l.to_string(), 5))
                .collect();
            d.extend((0..4).map(|_| (lands[rng.below(lands.len())].clone(), 1)));
            d.extend((0..36).map(|_| (others[rng.below(others.len())].clone(), 1)));
            d
        })
        .collect();
    let config = GameConfig {
        starting_hand: 10,
        ..Default::default()
    };
    let mut log = vec![];
    let guard = Report(seed, format!("{decks:?}"));
    let mut g = Game::new(db, config, &decks, seed).unwrap();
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
        g.choose(i).unwrap();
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
