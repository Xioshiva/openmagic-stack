//! Measures how good the cards of a set are for the built-in bots: they draft, each with its
//! own opinion of the cards, they play with what they got, and then we look which cards were
//! in the decks that won.
//!
//! cargo run --release -p rules-draft --example measure -- SET.json [drafts]
//!
//! It doesn't start from nothing. What is good for people, if the set says it, or else what the
//! judge works out from what a card does, is right until the games say something else.
//!
//! Prints the ratings as JSON. `python3 tools/draft_sets.py --measure CODE` puts them into
//! one of our sets. At the end, bots with these ratings play against bots without them.

use rules_core::{CardDb, CardType, GameConfig, GameResult, PlayerId, Rng};
use rules_draft::*;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

type Cards = Vec<(String, u32)>;

/// A game: which of the two kinds of bots won, the deck that won and the one that lost.
type Played = (usize, Cards, Cards);

type Ratings = BTreeMap<String, f32>;

/// Drafts with four seats of each of two kinds, 0 and 1. `judge` is what a seat of this kind
/// thinks of the cards, in the draft with this seed. Each deck plays four others, all of the
/// other kind.
fn play(
    db: &Arc<CardDb>,
    set: &CardSet,
    seeds: std::ops::Range<u64>,
    judge: impl Fn(usize, u64, usize) -> Arc<Judge> + Sync,
) -> Vec<Played> {
    let (next, games) = (AtomicU64::new(seeds.start), Mutex::new(vec![]));
    let work = || loop {
        let seed = next.fetch_add(1, Ordering::Relaxed);
        if seed >= seeds.end {
            return;
        }
        let kind_of = |seat: usize| (seat + seed as usize) % 2;
        let decks = decks(db, set, seed, |seat| judge(kind_of(seat), seed, seat));
        for (a, b) in (0..8).flat_map(|a| [(a, (a + 1) % 8), (a, (a + 3) % 8)]) {
            let mut bots: Vec<_> = (0..2).filter_map(|i| rules_bots::by_name("rules", db, i)).collect();
            let both = [decks[a].clone(), decks[b].clone()];
            let game = rules_core::Game::new(db.clone(), GameConfig::default(), &both, seed * 64 + (a * 8 + b) as u64);
            let result = rules_bots::play(&mut game.expect("the decks are fine"), &mut bots, 20_000, |_, _| {});
            if let Some(GameResult::Won(winner)) = result {
                let (won, lost) = if winner == PlayerId(0) { (a, b) } else { (b, a) };
                let game = (kind_of(won), decks[won].clone(), decks[lost].clone());
                games.lock().expect("no thread stops").push((seed, a, b, game));
            }
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|s| (0..threads).for_each(|_| drop(s.spawn(work))));
    let mut games = games.into_inner().expect("no thread stops");
    games.sort_by_key(|(seed, a, b, _)| (*seed, *a, *b));
    games.into_iter().map(|(.., game)| game).collect()
}

/// The decks out of one draft, where each seat goes by its own judge.
fn decks(db: &Arc<CardDb>, set: &CardSet, seed: u64, judge: impl Fn(usize) -> Arc<Judge>) -> Vec<Cards> {
    let seats = (0..8).map(|i| DraftSeat::person(&i.to_string())).collect();
    let mut draft = Draft::open(db.clone(), seats, &[set, set, set], seed).expect("the set is fine");
    let bot = |i| drafter("rules", &judge(i), 0).expect("a name of DRAFTERS");
    let mut bots: Vec<_> = (0..8).map(bot).collect();
    while !draft.is_over() {
        for (i, bot) in bots.iter_mut().enumerate() {
            let seat = PlayerId(i as u8);
            let view = draft.view(seat);
            match view.pack {
                Some(pack) => draft.pick(seat, bot.pick(&view.pool, &pack)),
                None if view.stage == Stage::Building => draft.set_deck(seat, bot.build(&view.pool)),
                None => continue,
            }
            .expect("bots do what is possible");
        }
    }
    let deck = |i| draft.deck(PlayerId(i)).expect("it is over").main.clone();
    (0..8).map(deck).collect()
}

/// Somebody who thinks a little differently about each card. So the decks are sensible, and
/// still every card is in some of them.
fn own_opinion(db: &Arc<CardDb>, start: &Ratings, seed: u64) -> Arc<Judge> {
    const DIFFERENCE: f32 = 2.5;
    let mut rng = Rng::new(seed);
    // Twelve dice together are close to a normal distribution.
    let mut chance = || (0..12).map(|_| rng.below(10_001) as f32 / 10_000.0).sum::<f32>() - 6.0;
    let ratings = start
        .iter()
        .map(|(name, r)| (name.clone(), r + DIFFERENCE * chance()))
        .collect();
    Arc::new(Judge::new(db.clone(), []).knowing(&ratings))
}

/// A card that makes its deck win 51 instead of 50 of 100 games has a rating 2.4 higher.
const SCALE: f64 = 60.0;

/// How much a card does for its deck: the logarithm of the odds to win, for each copy. This is a
/// logistic regression. Each card does as much as `start` says, times a number that is the same
/// for all of them, and something of its own. The less it was played, the less that can be.
fn strength(games: &[Played], start: &Ratings) -> BTreeMap<String, f64> {
    /// As if each card had been in about 800 more games, where it did what `start` says.
    const DOUBT: f64 = 200.0;
    let index: BTreeMap<&str, usize> = start.keys().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
    let before: Vec<f64> = start.values().map(|r| f64::from(*r) / SCALE).collect();
    // For each card the games where the decks don't have the same number of it, and the
    // difference. Then the same for how many of these cards there are at all, and for what
    // `start` says about all of them.
    let (all, started) = (index.len(), index.len() + 1);
    let mut seen: Vec<Vec<(usize, f64)>> = vec![vec![]; index.len() + 2];
    for (g, (_, won, lost)) in games.iter().enumerate() {
        let mut more = vec![0.0; seen.len()];
        for (deck, sign) in [(won, 1.0), (lost, -1.0)] {
            for (name, n) in deck {
                if let Some(i) = index.get(name.as_str()) {
                    let n = sign * f64::from(*n);
                    more[*i] += n;
                    more[all] += n;
                    more[started] += n * before[*i];
                }
            }
        }
        let uneven = more.iter().enumerate().filter(|(_, m)| **m != 0.0);
        uneven.for_each(|(i, m)| seen[i].push((g, *m)));
    }
    let (mut worth, mut lead) = (vec![0.0; seen.len()], vec![0.0; games.len()]);
    for _ in 0..500 {
        for (i, seen) in seen.iter().enumerate() {
            let doubt = if i < all { DOUBT } else { 0.1 };
            let (mut slope, mut curve) = (-doubt * worth[i], doubt);
            for (g, m) in seen {
                let lost = 1.0 / (1.0 + f64::exp(lead[*g]));
                slope += m * lost;
                curve += m * m * lost * (1.0 - lost);
            }
            let step = slope / curve;
            worth[i] += step;
            seen.iter().for_each(|(g, m)| lead[*g] += m * step);
        }
    }
    eprintln!("what it started from counts {:.2} times as much", worth[started]);
    let sum = |i: usize| worth[i] + worth[started] * before[i];
    index.iter().map(|(name, i)| (name.to_string(), sum(*i))).collect()
}

/// The ratings as the bots use them.
fn ratings(strength: &BTreeMap<String, f64>) -> Ratings {
    let middle = strength.values().sum::<f64>() / strength.len() as f64;
    let rating = |w: &f64| ((w - middle) * SCALE * 10.0).round() as f32 / 10.0 + 0.9;
    let rating = |w| (rating(w) * 10.0).round() / 10.0;
    strength.iter().map(|(n, w)| (n.clone(), rating(w))).collect()
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("which set? Give its file")?;
    let drafts = args
        .next()
        .map_or(Ok(1_500), |n| n.parse())
        .map_err(|_| "how many drafts?")?;
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut set: CardSet = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    set.ratings.clear();
    let db = rules_cards::full_db();
    set.check(&db)?;
    let names = || set.sheets.values().flatten().map(String::as_str);
    let alone = Arc::new(Judge::new(db.clone(), names()));
    let is_land = |n: &str| db.find(n).is_some_and(|id| db.card(id).is(CardType::Land));
    let first = |n: &str| set.people.get(n).copied().unwrap_or_else(|| alone.rating(n));
    let start = names()
        .filter(|n| !is_land(n))
        .map(|n| (n.to_string(), first(n)))
        .collect();

    let games = play(&db, &set, 0..drafts, |_, seed, seat| {
        own_opinion(&db, &start, seed * 8 + seat as u64)
    });
    eprintln!("{} games out of {drafts} drafts", games.len());
    let ratings = ratings(&strength(&games, &start));
    println!("{}", serde_json::to_string(&ratings).map_err(|e| e.to_string())?);

    // Other packs than before, so that it can't just remember.
    let kinds = [
        Arc::new(Judge::new(db.clone(), names()).knowing(&ratings)),
        alone.clone(),
    ];
    let games = play(&db, &set, 1_000_000..1_000_064, |kind, _, _| kinds[kind].clone());
    let won = games.iter().filter(|g| g.0 == 0).count() as f64 / games.len() as f64;
    let doubt = 1.96 * (won * (1.0 - won) / games.len() as f64).sqrt();
    eprintln!(
        "with these ratings the bots win {:.1}% (give or take {:.1}) of {} games against bots without them",
        won * 100.0,
        doubt * 100.0,
        games.len()
    );
    Ok(())
}
