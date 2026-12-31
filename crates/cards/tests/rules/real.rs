//! Real cards for the test table.

use crate::table::*;
use rules_cards::CardSource;
use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const BASICS: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// Eight lands of each type, and these permanents.
pub fn lands_and<'a>(names: &[&'a str]) -> Vec<&'a str> {
    let lands = BASICS.iter().flat_map(|b| [*b; 8]);
    lands.chain(names.iter().copied()).collect()
}

/// These cards, with all tokens and basic lands.
pub fn real(names: &[&str]) -> Setup {
    static ALL: OnceLock<BTreeMap<String, Json>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let packs = rules_cards::magic_cards();
        let cards = packs.iter().flat_map(|p| p.load().unwrap());
        cards
            .map(|c| (c.key().to_string(), serde_json::to_value(c).unwrap()))
            .collect()
    });
    let wanted = |c: &&Json| {
        let name = c["name"].as_str().unwrap();
        c["token"] == true || BASICS.contains(&name) || names.contains(&name)
    };
    let cards: Vec<Json> = all.values().filter(wanted).cloned().collect();
    for n in names {
        assert!(cards.iter().any(|c| c["name"] == *n), "{n} is not supported");
    }
    game(cards)
}
