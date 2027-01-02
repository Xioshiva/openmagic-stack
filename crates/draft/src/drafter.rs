//! Bots that draft.

use crate::build::{best_deck, choose, pairs};
use crate::judge::Kind;
use crate::{DraftCard, Judge};
use rules_core::Rng;
use std::sync::Arc;

/// Somebody who drafts. It sees what a person in the same seat would.
pub trait Drafter: Send {
    /// The place of the card that it takes out of the pack. `pool` is what it has so far.
    fn pick(&mut self, pool: &[DraftCard], pack: &[DraftCard]) -> usize;

    /// The main deck that it builds, out of its cards and as many basic lands as it likes.
    fn build(&mut self, pool: &[DraftCard]) -> Vec<(String, u32)>;
}

/// Names of the built-in bots that can draft, the best one first. Bots of the same names
/// can play the games.
pub const DRAFTERS: &[&str] = &["rules", "random"];

/// A built-in bot. `seed` is for those that use chance.
pub fn drafter(name: &str, judge: &Arc<Judge>, seed: u64) -> Option<Box<dyn Drafter>> {
    let judge = judge.clone();
    match name {
        "rules" => Some(Box::new(RuleDrafter { judge })),
        "random" => Some(Box::new(RandomDrafter {
            judge,
            rng: Rng::new(seed),
        })),
        _ => None,
    }
}

/// Takes what makes the best deck of two colours better, and is less and less open about the
/// colours the better such a deck gets.
struct RuleDrafter {
    judge: Arc<Judge>,
}

/// How much better a deck has to be for its colours to count almost three times as much.
const OPEN: f32 = 4.0;

impl Drafter for RuleDrafter {
    fn pick(&mut self, pool: &[DraftCard], pack: &[DraftCard]) -> usize {
        let mut cards: Vec<_> = pool.iter().map(|c| self.judge.rate(&c.name)).collect();
        let worth = pack.iter().map(|c| {
            let card = self.judge.rate(&c.name);
            // Everybody has as many of them as they like.
            if card.kind == Kind::BasicLand {
                return f32::MIN;
            }
            // If no deck wants it, somebody else might.
            let small = 0.01 * card.rating;
            cards.push(card);
            let decks: Vec<f32> = pairs().map(|p| choose(&cards, p).worth).collect();
            cards.pop();
            // As good as the best deck, and a little better for each other one that is almost as
            // good. So a card for every deck is not better than a good one for the best.
            let best = decks.iter().copied().fold(f32::MIN, f32::max);
            let open: f32 = decks.iter().map(|d| ((d - best) / OPEN).exp()).sum();
            small + best + OPEN * open.ln()
        });
        let best = worth.enumerate().max_by(|a, b| a.1.total_cmp(&b.1));
        best.map_or(0, |(i, _)| i)
    }
    fn build(&mut self, pool: &[DraftCard]) -> Vec<(String, u32)> {
        best_deck(&self.judge, pool)
    }
}

/// Takes anything. To compare others with.
struct RandomDrafter {
    judge: Arc<Judge>,
    rng: Rng,
}

impl Drafter for RandomDrafter {
    fn pick(&mut self, _: &[DraftCard], pack: &[DraftCard]) -> usize {
        self.rng.below(pack.len())
    }
    fn build(&mut self, pool: &[DraftCard]) -> Vec<(String, u32)> {
        best_deck(&self.judge, pool)
    }
}
