//! Builds decks of 40 cards out of what somebody has drafted.

use crate::judge::{Kind, Rated};
use crate::{DraftCard, Judge};
use rules_core::Color;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Cards besides lands, and all cards, in a usual deck.
const CARDS: usize = 23;
const DECK: usize = 40;
/// A finished deck has at least so many cards besides lands, if there are any to be had.
const FEWEST: usize = 22;

/// More of these only if there is nothing better: cards that are no creatures, cards for five
/// or more mana, and cards for six or more.
const MOST: [usize; 3] = [9, 6, 3];

/// What a card loses that is one too many of its kind.
const TOO_MANY: f32 = 1.5;
/// How much worse an empty place is than a card that just fills the deck.
const EMPTY: f32 = -4.0;
/// What else it costs to have a 19th land, a 20th and so on.
const LANDS_ONLY: f32 = -4.0;
/// A land that gives both colours of the deck. It takes the place of a basic land.
const BOTH_COLORS: f32 = 0.6;

/// The colours that a deck can have.
pub(crate) fn pairs() -> impl Iterator<Item = [Color; 2]> {
    let all = Color::ALL;
    (0..all.len()).flat_map(move |i| (0..i).map(move |j| [all[j], all[i]]))
}

/// The best cards for a deck of these colours, and how good they are all together.
pub(crate) struct Chosen {
    pub worth: f32,
    /// Their places in the list.
    pub cards: Vec<usize>,
    pub lands: Vec<usize>,
}

pub(crate) fn choose(pool: &[Arc<Rated>], colors: [Color; 2]) -> Chosen {
    let fits = (0..pool.len()).filter(|i| pool[*i].fits(&colors));
    let (lands, mut left): (Vec<usize>, Vec<usize>) = fits.partition(|i| matches!(pool[*i].kind, Kind::Land(_)));
    left.sort_by(|a, b| pool[*b].rating.total_cmp(&pool[*a].rating));
    let (mut cards, mut worth) = (vec![], BOTH_COLORS * lands.len() as f32);
    // First a deck with some of everything, then what is left over.
    for penalty in [0.0, TOO_MANY] {
        let mut counts = [0; 3];
        left.retain(|i| {
            let c = &pool[*i];
            let kinds = [c.kind == Kind::Spell, c.mana_value >= 5, c.mana_value >= 6];
            let full = penalty == 0.0 && (0..3).any(|k| kinds[k] && counts[k] >= MOST[k]);
            if cards.len() >= CARDS || full || c.rating - penalty <= EMPTY {
                return true;
            }
            (0..3).for_each(|k| counts[k] += usize::from(kinds[k]));
            worth += c.rating - penalty;
            cards.push(*i);
            false
        });
    }
    worth += EMPTY * (CARDS - cards.len()) as f32;
    Chosen { worth, cards, lands }
}

/// A poor card is still better than land number 19, which is worse than the empty places before it.
fn fill(mut deck: Chosen, pool: &[Arc<Rated>], colors: [Color; 2]) -> Chosen {
    let fits = |i: &usize| pool[*i].fits(&colors) && !deck.cards.contains(i) && !deck.lands.contains(i);
    let mut left: Vec<usize> = (0..pool.len()).filter(fits).collect();
    left.sort_by(|a, b| pool[*b].rating.total_cmp(&pool[*a].rating));
    let missing = FEWEST.saturating_sub(deck.cards.len());
    left.truncate(missing);
    deck.worth += left.iter().map(|i| pool[*i].rating - EMPTY).sum::<f32>();
    deck.worth += LANDS_ONLY * (missing - left.len()) as f32;
    deck.cards.extend(left);
    deck
}

/// The best deck of two colours. Basic lands fill it up.
pub(crate) fn best_deck(judge: &Judge, pool: &[DraftCard]) -> Vec<(String, u32)> {
    let rated: Vec<Arc<Rated>> = pool.iter().map(|c| judge.rate(&c.name)).collect();
    let decks = pairs().map(|colors| (fill(choose(&rated, colors), &rated, colors), colors));
    let (best, colors) = decks
        .max_by(|a, b| a.0.worth.total_cmp(&b.0.worth))
        .expect("there are colours");
    let mut main: BTreeMap<&str, u32> = BTreeMap::new();
    for i in best.cards.iter().chain(&best.lands) {
        *main.entry(&pool[*i].name).or_default() += 1;
    }
    // Basic lands by how many symbols there are of each colour.
    let places = DECK.saturating_sub(best.cards.len() + best.lands.len()) as u32;
    let symbols = |c: Color| {
        let pips = best.cards.iter().flat_map(|i| &rated[*i].pips);
        pips.filter(|p| p.any_of(&[c])).count() as u32
    };
    let [a, b] = colors.map(symbols);
    let first = match (a, b) {
        (_, 0) => places,
        (0, _) => 0,
        // Also the lesser colour has to be there early.
        _ => {
            let least = (places / 2).min(6);
            (((places * a) as f32 / (a + b) as f32).round() as u32).clamp(least, places - least)
        }
    };
    for (color, n) in colors.into_iter().zip([first, places - first]) {
        if n > 0 {
            *main.entry(basic_land(color)).or_default() += n;
        }
    }
    main.into_iter().map(|(name, n)| (name.to_string(), n)).collect()
}

pub(crate) fn basic_land(color: Color) -> &'static str {
    ["Plains", "Island", "Swamp", "Mountain", "Forest"][color as usize]
}
