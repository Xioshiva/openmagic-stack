use rules_cards::*;
use rules_core::*;
use std::collections::BTreeSet;
use std::sync::Arc;

#[test]
fn every_card_is_valid_and_described() {
    let db = starter_db();
    for (_, c) in db.iter() {
        assert!(!c.text.is_empty(), "{} has no text", c.name);
    }
}

#[test]
fn card_list_is_up_to_date() {
    let file = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/CARDS.md")).unwrap();
    assert!(
        file == card_list(&starter_db()),
        "run `cargo run -p rules-cards --bin card-list`"
    );
}

#[test]
fn keyword_list_is_up_to_date() {
    let file = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/KEYWORDS.md")).unwrap();
    assert!(
        file == rules_cards::keyword_list(),
        "run `cargo run -p rules-cards --bin card-list`"
    );
}

/// A Commander deck needs about 62 different cards besides lands. Every colour
/// pair also needs somebody to lead it.
#[test]
fn every_colour_pair_can_fill_a_commander_deck() {
    let db = starter_db();
    for (i, a) in Color::ALL.into_iter().enumerate() {
        for b in &Color::ALL[i + 1..] {
            let pair = BTreeSet::from([a, *b]);
            let fits = |c: &&Arc<CardDef>| !c.token && c.color_identity().is_subset(&pair);
            let cards: Vec<_> = db.iter().map(|c| c.1).filter(fits).collect();
            let spells = cards.iter().filter(|c| !c.is(CardType::Land)).count();
            assert!(spells >= 63, "{pair:?} has only {spells} cards besides lands");
            let leads = |c: &&Arc<CardDef>| {
                c.is(CardType::Creature) && c.supertypes.contains(&Supertype::Legendary) && c.color_identity() == pair
            };
            assert!(cards.iter().any(leads), "{pair:?} has no commander");
        }
    }
}
