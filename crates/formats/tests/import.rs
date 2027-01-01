//! Lists as websites and other programs write them, with real cards.

use rules_core::CardDb;
use rules_formats::{import, Deck, DeckRules, Format, Import};
use std::sync::Arc;

fn db() -> Arc<CardDb> {
    rules_cards::full_db()
}

fn read(list: &str) -> Import {
    let found = import(list, &db());
    // What goes into the text field is the same deck.
    assert_eq!(found.list.parse::<Deck>().unwrap(), found.deck, "{}", found.list);
    found
}

fn cards(list: &[(&str, u32)]) -> Vec<(String, u32)> {
    list.iter().map(|(name, n)| (name.to_string(), *n)).collect()
}

#[test]
fn moxfield() {
    let found = read(
        "1 Krenko, Mob Boss (DDN) 24 *F*\n1 Abrade (HOU) 83 #Removal #!Cheap ones\n\
         1 Lightning Bolt (PLST) M10-146\n1 Brainstorm (SLD) 123★ *E*\n2 Mountain (ZEN) 242a\n\nSIDEBOARD:\n1 Smash to Smithereens (M15) 158\n",
    );
    let main = [
        ("Krenko, Mob Boss", 1),
        ("Abrade", 1),
        ("Lightning Bolt", 1),
        ("Brainstorm", 1),
        ("Mountain", 2),
    ];
    assert_eq!(found.deck.main, cards(&main));
    assert_eq!(found.deck.sideboard, cards(&[("Smash to Smithereens", 1)]));
    assert!(found.unknown.is_empty() && found.notes.is_empty(), "{found:?}");
}

#[test]
fn archidekt() {
    let found = read(
        "1x Krenko, Mob Boss (ddn) 24 [Commander{top}]\n1x Abrade (otj) 188 *F* [Removal] ^Have,#37d67a^\n\
         1x Counterspell (mh2) 267 [Maybeboard{noDeck}{noPrice},Counterspell]\n1x Goblin Guide (zen) 126 [Sideboard]\n\
         30x Mountain (one) 275 [Land]\n",
    );
    assert_eq!(found.deck.commanders, ["Krenko, Mob Boss"]);
    assert_eq!(found.deck.main, cards(&[("Abrade", 1), ("Mountain", 30)]));
    assert_eq!(found.deck.sideboard, cards(&[("Goblin Guide", 1)]));
    assert_eq!(
        found.notes,
        ["1 card was left out: a token, or not part of the deck itself"]
    );
}

#[test]
fn arena() {
    let found = read(
        "About\nName Cats and more\n\nCompanion\n1 Lurrus of the Dream-Den (IKO) 226\n\nDeck\n4 A-Luminarch Aspirant (ZNR) 24\n\
         4 Delver of Secrets // Insectile Aberration (MID) 47\n20 Plains (ANB) 115\n\nSideboard\n1 Lurrus of the Dream-Den (IKO) 226\n2 Duress (STA) 29\n",
    );
    assert_eq!(found.name.as_deref(), Some("Cats and more"));
    let main = [("Luminarch Aspirant", 4), ("Delver of Secrets", 4), ("Plains", 20)];
    assert_eq!(found.deck.main, cards(&main));
    let side = [("Lurrus of the Dream-Den", 1), ("Duress", 2)];
    assert_eq!(found.deck.sideboard, cards(&side));
}

/// Both files of MTGTop8. Its Commander decks have the commander in the sideboard.
#[test]
fn mtgtop8() {
    let found = read("4 Fire/Ice\r\n4 Lim-Dul's Vault\r\n52 Island\r\nSideboard\r\n3 Negate\r\n");
    let main = [("Fire // Ice", 4), ("Lim-Dûl's Vault", 4), ("Island", 52)];
    assert_eq!(found.deck.main, cards(&main));
    assert_eq!(found.deck.sideboard, cards(&[("Negate", 3)]));

    let found = read(
        "// Deck file created with mtgtop8.com\n1 [RTR] Izzet Charm\n98 [A] Island\nSB:  1 [KTK] Niv-Mizzet, Parun\n",
    );
    assert_eq!(found.deck.commanders, ["Niv-Mizzet, Parun"]);
    assert!(found.deck.sideboard.is_empty());
    assert!(DeckRules::commander().check(&found.deck, &db()).is_empty());
    assert!(found.notes[0].contains("Niv-Mizzet, Parun"));
}

/// An empty line is all that stands before the sideboard.
#[test]
fn mtggoldfish() {
    let found = read(
        "4 Ragavan, Nimble Pilferer <138> [MH2] (F)\n2 Fable of the Mirror-Breaker <extended> [NEO]\n54 Mountain\n\n3 Blood Moon [2XM]\n",
    );
    let main = [
        ("Ragavan, Nimble Pilferer", 4),
        ("Fable of the Mirror-Breaker", 2),
        ("Mountain", 54),
    ];
    assert_eq!(found.deck.main, cards(&main));
    assert_eq!(found.deck.sideboard, cards(&[("Blood Moon", 3)]));
}

#[test]
fn deckstats_and_tappedout() {
    let found = read(
        "//Main\n1 [DDN#24] Krenko, Mob Boss # !Commander\n//burn\n1 Lightning Bolt\n\n//Sideboard\nSB: 1 Abrade\n\n//Maybeboard\n1 Shock\n",
    );
    assert_eq!(found.deck.commanders, ["Krenko, Mob Boss"]);
    assert_eq!(found.deck.main, cards(&[("Lightning Bolt", 1)]));
    assert_eq!(found.deck.sideboard, cards(&[("Abrade", 1)]));

    let found = read("1x Abrade (HOU:83) *F*\n1x Krenko, Mob Boss *CMDR*\n");
    assert_eq!(found.deck.commanders, ["Krenko, Mob Boss"]);
    assert_eq!(found.deck.main, cards(&[("Abrade", 1)]));
}

/// Copied off a page, with a heading for every kind of card.
#[test]
fn headings_with_numbers() {
    let found = read(
        "Commander (1)\n1 Krenko, Mob Boss\nCreatures (2)\n1 Goblin Guide\t$ 4.00\nGoblin King\n2 LANDS\n2 Mountain\nMy favourites (1)\n1 Shock\nSideboard (1)\n1 Abrade",
    );
    assert_eq!(found.deck.commanders, ["Krenko, Mob Boss"]);
    let main = [("Goblin Guide", 1), ("Goblin King", 1), ("Mountain", 2), ("Shock", 1)];
    assert_eq!(found.deck.main, cards(&main));
    assert_eq!(found.deck.sideboard, cards(&[("Abrade", 1)]));
    assert!(found.notes.is_empty(), "{:?}", found.notes);
}

/// The commander stands first, apart from the others or not, or last.
#[test]
fn a_commander_without_a_word() {
    for list in [
        "1 Krenko, Mob Boss\n1 Squee, Goblin Nabob\n98 Mountain",
        "1 Krenko, Mob Boss\n\n1 Squee, Goblin Nabob\n98 Mountain",
        "98 Mountain\n1 Squee, Goblin Nabob\n\n1 Krenko, Mob Boss",
        "98 Mountain\n1 Squee, Goblin Nabob\nSideboard\n1 Krenko, Mob Boss",
    ] {
        let found = read(list);
        assert_eq!(found.deck.commanders, ["Krenko, Mob Boss"], "{list}");
        assert_eq!(found.notes.len(), 1);
    }
    // Partners, and a card with all the colours somewhere in the list.
    let found = read("1 Tymna the Weaver\n1 Thrasios, Triton Hero\n98 Island");
    assert_eq!(found.deck.commanders, ["Tymna the Weaver", "Thrasios, Triton Hero"]);
    let found = read("1 Abrade\n1 Niv-Mizzet, Parun\n50 Island\n48 Mountain");
    assert_eq!(found.deck.commanders, ["Niv-Mizzet, Parun"]);
    // Nobody can tell here, and other decks have none.
    let found = read("1 Abrade\n1 Krenko, Mob Boss\n1 Squee, Goblin Nabob\n96 Mountain\n1 Shock");
    assert!(found.deck.commanders.is_empty());
    let found = read("1 Krenko, Mob Boss\n59 Mountain");
    assert!(found.deck.commanders.is_empty());
    let found = read("1 Krenko, Mob Boss\n4 Shock\n95 Mountain");
    assert!(found.deck.commanders.is_empty());
}

#[test]
fn names_in_other_ways() {
    let found = read(
        "1 jotun grunt\n1 Æther Vial\n1 Urza’s Saga\n1 SP//dr, Piloted by Peni\n1 Fire\n1 Fire // Ice (MH2) 290\n1 Forest (A)\n2 Forest (B) 3\n1 +2 Mace\n1 Who Knows This (ABC) 12\n1 Who Knows This\n",
    );
    let main = [
        ("Jötun Grunt", 1),
        ("Aether Vial", 1),
        ("Urza's Saga", 1),
        ("SP//dr, Piloted by Peni", 1),
        ("Fire // Ice", 2),
        ("Forest", 3),
        ("+2 Mace", 1),
        ("Who Knows This", 2),
    ];
    assert_eq!(found.deck.main, cards(&main));
    assert_eq!(found.unknown, ["Who Knows This"]);
}

#[test]
fn other_piles_and_lines_that_are_no_cards() {
    let found = read(
        "https://example.com/deck\n1 Balloon Stand (2, 6)\n1 Treasure\n0 Shock\n1 Shock\nAttractions\n1 Balloon Stand\n",
    );
    assert_eq!(
        found.deck.attractions,
        cards(&[("Balloon Stand (2, 6)", 1), ("Balloon Stand", 1)])
    );
    assert_eq!(found.deck.main, cards(&[("Shock", 1)]));
    assert!(found.notes[0].contains("https://example.com/deck"));
    assert_eq!(read(""), Import::default());
    assert_eq!(read("(\n[\n] )\n1 \n1 [\n1 []\n*F*").deck.size(), 1);
}

/// Somebody gives the file of the web page instead of the list.
#[test]
fn a_web_page_in_one_line() {
    let page = format!("{}\n1 Shock\n", "<b>1 Forest</b>".repeat(20_000));
    let found = read(&page);
    assert_eq!(found.deck.main, cards(&[("Shock", 1)]));
    assert_eq!(found.notes.len(), 1);
}

/// Every ready deck and every card survives the way through a list.
#[test]
fn all_cards_keep_their_names() {
    let db = db();
    let list: String = db
        .names()
        .filter(|(id, _)| !db.is_token(*id))
        .map(|(_, name)| format!("2 {name} (ABC) 12 *F* [Some{{top}}]\n"))
        .collect();
    let found = import(&list, &db);
    assert!(found.unknown.is_empty(), "{:?}", found.unknown);
    let n = db.names().filter(|(id, _)| !db.is_token(*id)).count();
    let size = found.deck.main.len() + found.deck.attractions.len() + found.deck.stickers.len() / 2;
    assert_eq!(size, n, "{:?}", found.notes);
    for (name, list) in rules_cards::DECKS {
        let plain: Deck = list.parse().unwrap();
        assert_eq!(import(list, &db).deck, plain, "{name}");
    }
}
