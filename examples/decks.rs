//! Reads a deck list, says in which formats it is legal, and looks for cards.
//!
//! cargo run --release --example decks

use rules_cards::{MAGIC_FORMATS, MAGIC_POOLS};
use rules_core::Color;
use rules_formats::{CardIndex, CardSearch, Format};

fn main() -> Result<(), String> {
    let cards = rules_cards::full_db();
    // Lists of Arena, MTGO, Moxfield and others can be read as they are.
    let list = "Deck
20 Mountain
4 Lightning Bolt (2XM) 129
4 Goblin Guide
4 Monastery Swiftspear
4 Eidolon of the Great Revel
4 Lava Spike
4 Rift Bolt
4 Skullcrack
4 Searing Blaze
4 Shard Volley
4 Light Up the Stage

Sideboard
4 Smash to Smithereens";
    let read = rules_formats::import(list, &cards);
    println!("{} cards, not known: {:?}", read.deck.size(), read.unknown);
    let formats = rules_formats::formats(MAGIC_FORMATS, MAGIC_POOLS)?;
    for format in &formats {
        // Nothing comes back if the deck is legal.
        match &format.check(&read.deck, &cards)[..] {
            [] => println!("{}: legal", format.name()),
            [first, ..] => println!("{}: {}", format.name(), first.message),
        }
    }

    let search = CardSearch {
        types: vec!["goblin".into()],
        text: "haste".into(),
        colors: Some(vec![Color::R]),
        max_mana_value: Some(2),
        format: Some("modern".into()),
        limit: 5,
        ..CardSearch::default()
    };
    let found = CardIndex::new(cards).find(&search, &formats)?;
    println!("\n{} goblins like that, among them:", found.total);
    for card in found.cards {
        println!("{} {}, {}: {}", card.name, card.cost, card.stats, card.text);
    }
    Ok(())
}
