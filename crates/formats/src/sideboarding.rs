//! What players may change about their decks between the games of a match (rule 100.4).

use crate::{Deck, Problem};
use rules_core::{CardDb, CardId};
use std::collections::BTreeMap;

/// Cards that are in one of the two decks more often than in the other, main deck and
/// sideboard together. Of `free` cards there can be any number.
pub(crate) fn exchanged(registered: &Deck, changed: &Deck, free: &[String], db: &CardDb) -> Vec<Problem> {
    // `Front // Back` is the same card as `Front`. Unknown ones are reported by name.
    let mut cards: BTreeMap<Result<CardId, &str>, (&str, u64, u64)> = BTreeMap::new();
    let all = |d| {
        let Deck { main, sideboard, .. }: &Deck = d;
        main.iter().chain(sideboard)
    };
    for (name, n) in all(registered) {
        let entry = cards.entry(db.find(name).ok_or(name));
        entry.or_insert((name, 0, 0)).1 += *n as u64;
    }
    for (name, n) in all(changed) {
        let entry = cards.entry(db.find(name).ok_or(name));
        entry.or_insert((name, 0, 0)).2 += *n as u64;
    }
    let mut all: Vec<_> = cards.into_values().collect();
    all.sort();
    let wrong = all.into_iter().filter(|(name, before, now)| {
        let any_number = free.iter().any(|f| f == name);
        before != now && !any_number
    });
    let message = |(name, before, now): (&str, u64, u64)| Problem {
        card: Some(name.to_string()),
        message: format!("{now} copies of {name} in main deck and sideboard, but there are {before}"),
    };
    wrong.map(message).collect()
}
