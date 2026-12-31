use rules_formats::*;

fn problems(format: &DeckRules, list: &str) -> Vec<String> {
    let db = rules_cards::starter_db();
    let found = format.check(&list.parse().unwrap(), &db);
    found.into_iter().map(|p| p.message).collect()
}

#[test]
fn text_lists_round_trip() {
    let text = "// my deck\nDeck\n20 Forest\n4x Timber Bear\n\nSideboard:\n2 Ember Bolt\n";
    let deck: Deck = text.parse().unwrap();
    assert_eq!(deck.main, [("Forest".into(), 20), ("Timber Bear".into(), 4)]);
    assert_eq!(deck.sideboard, [("Ember Bolt".into(), 2)]);
    assert_eq!(deck.to_string().parse::<Deck>().unwrap(), deck);
    assert_eq!(
        "4 Forest\nTimber Bear".parse::<Deck>().unwrap_err(),
        "line 2: expected \"4 Card Name\", got \"Timber Bear\""
    );
}

/// Rule 100.2a: 60 cards, four copies, any number of basic lands.
#[test]
fn sixty_card_main_deck() {
    let f = DeckRules::sixty_card();
    assert!(problems(&f, "56 Forest\n4 Timber Bear").is_empty());
    assert_eq!(problems(&f, "55 Forest\n4 Timber Bear").len(), 1);
    assert_eq!(problems(&f, "55 Forest\n5 Timber Bear").len(), 1);
    // Split entries count together.
    assert_eq!(problems(&f, "55 Forest\n3 Timber Bear\n2 Timber Bear").len(), 1);
    assert_eq!(problems(&f, "60 No Such Card"), ["No Such Card is not a known card"]);
}

/// Rule 100.4a: up to 15 sideboard cards, sharing the limit of four.
#[test]
fn sixty_card_sideboard() {
    let f = DeckRules::sixty_card();
    assert!(problems(&f, "60 Forest\nSideboard\n15 Island").is_empty());
    assert_eq!(problems(&f, "60 Forest\nSideboard\n16 Island").len(), 1);
    assert_eq!(
        problems(&f, "57 Forest\n3 Timber Bear\nSideboard\n2 Timber Bear").len(),
        1
    );
}

#[test]
fn a_format_can_be_data() {
    let f: DeckRules = serde_json::from_str(
        r#"{"id": "mini", "name": "Mini", "min_main": 10, "max_main": 12, "config": {"starting_life": 10},
            "allowed": ["Timber Bear"], "banned": ["Forest"]}"#,
    )
    .unwrap();
    assert_eq!(f.config().starting_life, 10);
    assert_eq!(f.config().starting_hand, 7);
    assert!(problems(&f, "8 Island\n4 Timber Bear").is_empty());
    assert_eq!(problems(&f, "13 Island").len(), 1);
    assert_eq!(problems(&f, "10 Forest"), ["Forest is banned"]);
    assert_eq!(
        problems(&f, "9 Island\n1 Ember Bolt"),
        ["Ember Bolt is not part of this format"]
    );
}

/// Rule 903.5: 100 cards with the commander, one of each, and only its colours.
#[test]
fn commander_decks() {
    let f = DeckRules::commander();
    let deck = |commander: &str, rest: &str| format!("Commander\n{commander}\nDeck\n{rest}");
    let oriane = "1 Sister Oriane, Lifekeeper"; // green and white
    assert!(problems(&f, &deck(oriane, "50 Forest\n48 Plains\n1 Timber Bear")).is_empty());
    for (list, problem) in [
        (
            deck(oriane, "50 Forest\n48 Plains"),
            "the main deck has 99 cards and needs at least 100",
        ),
        (
            deck(oriane, "100 Forest"),
            "the main deck has 101 cards and may have at most 100",
        ),
        (
            deck(oriane, "97 Forest\n2 Timber Bear"),
            "2 copies of Timber Bear, at most 1 are allowed",
        ),
        (
            deck(oriane, "98 Forest\n1 Ember Bolt"),
            "Ember Bolt has a colour that the commander does not have",
        ),
        (
            deck(oriane, "98 Forest\n1 Island"),
            "Island has a colour that the commander does not have",
        ),
        ("100 Forest".into(), "the deck has 0 commanders and needs one"),
        (
            deck("1 Timber Bear", "99 Forest"),
            "Timber Bear is not a legendary creature and cannot be a commander",
        ),
    ] {
        assert_eq!(problems(&f, &list), [problem], "{list}");
    }
    assert_eq!(f.config().starting_life, 40);
    // Other formats do not have one.
    assert_eq!(problems(&DeckRules::sixty_card(), &deck(oriane, "60 Forest")).len(), 1);
}

#[test]
fn commanders_in_text_lists() {
    let deck: Deck = "Commander\n1 Sister Oriane, Lifekeeper\n\nDeck\n99 Forest\n"
        .parse()
        .unwrap();
    assert_eq!(deck.commanders, ["Sister Oriane, Lifekeeper"]);
    assert_eq!(deck.to_string().parse::<Deck>().unwrap(), deck);
    assert!("Commander\n2 Sister Oriane, Lifekeeper".parse::<Deck>().is_err());
}

#[test]
fn bundled_commander_decks_are_legal() {
    let f = DeckRules::commander();
    assert!(rules_cards::DECKS.len() >= 2);
    for (name, list) in rules_cards::DECKS {
        assert!(problems(&f, list).is_empty(), "{name}: {:?}", problems(&f, list));
    }
}
