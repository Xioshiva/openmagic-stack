use rules_core::CardDb;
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
        ("100 Forest".into(), "the deck needs a commander"),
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
fn bundled_decks_are_legal() {
    let (sixty_card, commander) = (DeckRules::sixty_card(), DeckRules::commander());
    for (name, list) in rules_cards::DECKS {
        let f = if name.starts_with("commander-") {
            &commander
        } else {
            &sixty_card
        };
        assert!(problems(f, list).is_empty(), "{name}: {:?}", problems(f, list));
    }
}

/// Rules 702.124 and 903.3: who can lead a deck, alone or as one of two.
#[test]
fn two_commanders() {
    let mut db = CardDb::new();
    let mut add = |name: &str, types: &[&str], subtypes: &[&str], keyword: serde_json::Value| {
        let card = serde_json::json!({
            "name": name, "cost": "{1}", "types": types, "supertypes": ["legendary"], "subtypes": subtypes,
            "power": 1, "toughness": 1, "loyalty": 3, "keywords": if keyword.is_null() { vec![] } else { vec![keyword] }
        });
        db.add(serde_json::from_value(card).unwrap()).unwrap();
    };
    let creature = &["creature"][..];
    add("Ann", creature, &["Human"], "partner".into());
    add("Ben", creature, &["Human"], "partner".into());
    add("Cat", creature, &["Cat"], "friends_forever".into());
    add(
        "Dan",
        creature,
        &["Human"],
        serde_json::json!({"partner_with": {"named": "Eve"}}),
    );
    add(
        "Eve",
        creature,
        &["Human"],
        serde_json::json!({"partner_with": {"named": "Dan"}}),
    );
    add(
        "Fay",
        creature,
        &["Faerie"],
        serde_json::json!({"partner_with": {"named": "Dan"}}),
    );
    add("Gus", creature, &["Human"], "choose_a_background".into());
    add("Past", &["enchantment"], &["Background"], serde_json::Value::Null);
    add("Hal", creature, &["Human"], "doctors_companion".into());
    add("Who", creature, &["Time Lord", "Doctor"], serde_json::Value::Null);
    add(
        "Odd",
        creature,
        &["Time Lord", "Doctor", "Human"],
        serde_json::Value::Null,
    );
    add("Car", &["artifact"], &["Vehicle"], serde_json::Value::Null);
    add("Hoop", &["artifact"], &["Spacecraft"], serde_json::Value::Null);
    add("Mage", &["planeswalker"], &["Mage"], "can_be_commander".into());
    add("Relic", &["artifact"], &[], serde_json::Value::Null);
    let f = DeckRules {
        min_main: 1,
        ..DeckRules::commander()
    };
    let legal = |names: &[&str]| {
        let deck = Deck {
            commanders: names.iter().map(|n| n.to_string()).collect(),
            ..Deck::default()
        };
        f.check(&deck, &db).is_empty()
    };
    for pair in [
        ["Ann", "Ben"],
        ["Dan", "Eve"],
        ["Gus", "Past"],
        ["Past", "Gus"],
        ["Hal", "Who"],
    ] {
        assert!(legal(&pair), "{pair:?}");
    }
    for pair in [
        ["Ann", "Cat"],
        ["Dan", "Fay"],
        ["Ann", "Dan"],
        ["Ann", "Past"],
        ["Gus", "Ben"],
        ["Hal", "Odd"],
        ["Who", "Odd"],
        ["Relic", "Ann"],
    ] {
        assert!(!legal(&pair), "{pair:?}");
    }
    for (name, can) in [
        ("Ann", true),
        ("Past", false),
        ("Car", true),
        ("Hoop", true),
        ("Mage", true),
        ("Relic", false),
    ] {
        assert_eq!(legal(&[name]), can, "{name}");
    }
    assert!(!legal(&["Ann", "Ben", "Cat"]) && !legal(&[]));
}

/// Rules 702.124 and 903: what else holds for a deck with two commanders.
#[test]
fn decks_with_two_commanders() {
    let mut db = CardDb::new();
    let mut add = |name: &str, fields: serde_json::Value| {
        let mut card = serde_json::json!({
            "name": name, "cost": "{1}", "types": ["creature"], "supertypes": ["legendary"], "power": 1, "toughness": 1
        });
        for (k, v) in fields.as_object().unwrap() {
            card[k] = v.clone();
        }
        db.add(serde_json::from_value(card).unwrap()).unwrap();
    };
    use serde_json::json;
    let with = |name: &str| json!([{"partner_with": {"named": name}}]);
    add("Ann", json!({"cost": "{W}", "keywords": ["partner"]}));
    add("Ben", json!({"cost": "{U}", "keywords": ["partner"]}));
    add("Low", json!({"supertypes": [], "keywords": ["partner"]}));
    add("Dan", json!({"cost": "{W}", "keywords": with("Eve")}));
    add("Eve", json!({"cost": "{B}", "keywords": with("Dan")}));
    add(
        "Ida",
        json!({"keywords": ["partner", {"partner_with": {"named": "Joe"}}, "choose_a_background"]}),
    );
    add("Joe", json!({"keywords": with("Ida")}));
    add("Kim", json!({"keywords": ["survivors"]}));
    add("Lee", json!({"keywords": ["character_select"]}));
    add("Max", json!({"keywords": ["character_select"]}));
    add(
        "Past",
        json!({"types": ["enchantment"], "subtypes": ["Background"], "cost": "{G}"}),
    );
    add(
        "Fame",
        json!({"types": ["enchantment"], "subtypes": ["Background"], "supertypes": []}),
    );
    add("Gus", json!({"cost": "{R}", "keywords": ["choose_a_background"]}));
    add("Hal", json!({"keywords": ["doctors_companion"]}));
    add("Pat", json!({"keywords": ["doctors_companion"]}));
    add("Who", json!({"subtypes": ["Time Lord", "Doctor"]}));
    add("Vet", json!({"subtypes": ["Doctor"]}));
    add(
        "Mel",
        json!({"types": ["planeswalker"], "loyalty": 3, "keywords": ["can_be_commander", "partner"]}),
    );
    add(
        "Nan",
        json!({"types": ["planeswalker"], "loyalty": 3, "keywords": ["can_be_commander", "partner"]}),
    );
    add(
        "Rock",
        json!({"types": ["land"], "supertypes": ["basic"], "cost": null, "colors": []}),
    );
    for (name, cost) in [("Sun", "{W}"), ("Sea", "{U}"), ("Both", "{W}{U}"), ("Fire", "{R}")] {
        add(name, json!({"supertypes": [], "cost": cost}));
    }
    let check = |commanders: &[&str], main: &[(&str, u32)]| -> Vec<String> {
        let deck = Deck {
            commanders: commanders.iter().map(|n| n.to_string()).collect(),
            main: main.iter().map(|(n, count)| (n.to_string(), *count)).collect(),
            ..Deck::default()
        };
        let all = DeckRules::commander().check(&deck, &db);
        all.into_iter().map(|p| p.message).collect()
    };
    let fits = |a: &str, b: &str| {
        let one = check(&[a, b], &[("Rock", 98)]).is_empty();
        assert_eq!(one, check(&[b, a], &[("Rock", 98)]).is_empty(), "{a} and {b}");
        one
    };
    // Any of its abilities can be used, but both need the same one.
    for (a, b) in [
        ("Ann", "Ben"),
        ("Dan", "Eve"),
        ("Ida", "Joe"),
        ("Ida", "Ann"),
        ("Ida", "Past"),
        ("Lee", "Max"),
        ("Hal", "Who"),
        ("Mel", "Nan"),
        ("Mel", "Ann"),
    ] {
        assert!(fits(a, b), "{a} and {b}");
    }
    for (a, b) in [
        ("Ann", "Low"),
        ("Ann", "Joe"),
        ("Kim", "Lee"),
        ("Gus", "Fame"),
        ("Gus", "Hal"),
        ("Hal", "Pat"),
        ("Hal", "Vet"),
        ("Hal", "Past"),
        ("Past", "Past"),
        ("Ann", "Ann"),
        ("Who", "Vet"),
    ] {
        assert!(!fits(a, b), "{a} and {b}");
    }
    // Both count for the 100 cards, for the one copy of each and for the colours.
    assert!(check(&["Ann", "Ben"], &[("Rock", 95), ("Sun", 1), ("Sea", 1), ("Both", 1)]).is_empty());
    for (main, problem) in [
        (
            vec![("Rock", 99)],
            "the main deck has 101 cards and may have at most 100",
        ),
        (vec![("Rock", 97)], "the main deck has 99 cards and needs at least 100"),
        (vec![("Rock", 97), ("Ben", 1)], "2 copies of Ben, at most 1 are allowed"),
        (
            vec![("Rock", 97), ("Fire", 1)],
            "Fire has a colour that the commander does not have",
        ),
    ] {
        assert_eq!(check(&["Ann", "Ben"], &main), [problem]);
    }
    // One that could have a partner can also lead alone, a Background cannot.
    assert!(check(&["Ann"], &[("Rock", 98), ("Sun", 1)]).is_empty());
    assert!(!check(&["Ann"], &[("Rock", 98), ("Sea", 1)]).is_empty());
    assert!(!check(&["Past"], &[("Rock", 99)]).is_empty());
}

/// Rule 702.124j: "two legendary cards". Some pairs that name each other are not.
#[test]
fn partners_that_are_not_legendary() {
    let mut db = CardDb::new();
    for (name, other) in [("Cub", "Den"), ("Den", "Cub")] {
        let card = serde_json::json!({"name": name, "cost": "{1}", "types": ["creature"], "power": 1, "toughness": 1,
                                      "keywords": [{"partner_with": {"named": other}}]});
        db.add(serde_json::from_value(card).unwrap()).unwrap();
    }
    let deck = Deck {
        commanders: vec!["Cub".into(), "Den".into()],
        ..Deck::default()
    };
    let rules = DeckRules {
        min_main: 1,
        ..DeckRules::commander()
    };
    assert!(!rules.check(&deck, &db).is_empty());
}

/// Cards that say how many of them a deck can have.
#[test]
fn many_copies() {
    let mut db = CardDb::new();
    for (name, keyword) in [
        ("Rat", serde_json::json!("any_number_in_deck")),
        ("Dwarf", serde_json::json!({"number_in_deck": 7})),
        ("Bear", serde_json::json!("vigilance")),
    ] {
        let card = serde_json::json!({"name": name, "cost": "{1}", "types": ["creature"], "power": 1, "toughness": 1, "keywords": [keyword]});
        db.add(serde_json::from_value(card).unwrap()).unwrap();
    }
    let ok = |list: &str| DeckRules::sixty_card().check(&list.parse().unwrap(), &db).is_empty();
    assert!(ok("49 Rat\n7 Dwarf\n4 Bear"));
    assert!(!ok("48 Rat\n8 Dwarf\n4 Bear") && !ok("55 Rat\n5 Bear"));
}

/// Rule 903.5: a companion is not one of the 100 cards, but keeps to the colours.
#[test]
fn a_companion_next_to_a_commander_deck() {
    let mut db = CardDb::new();
    let cards = r#"[
      {"name": "Boss", "cost": "{G}", "types": ["creature"], "supertypes": ["legendary"], "power": 1, "toughness": 1},
      {"name": "Friend", "cost": "{G}", "types": ["creature"], "power": 1, "toughness": 1, "companion": {"every": "any"}},
      {"name": "Stranger", "cost": "{R}", "types": ["creature"], "power": 1, "toughness": 1, "companion": {"every": "any"}},
      {"name": "Forest", "types": ["land"], "supertypes": ["basic"], "subtypes": ["Forest"]}
    ]"#;
    for card in serde_json::from_str::<Vec<rules_core::CardDef>>(cards).unwrap() {
        db.add(card).unwrap();
    }
    let f = DeckRules::commander();
    let with = |side: &str| {
        let list = format!("Commander\n1 Boss\nDeck\n99 Forest\nSideboard\n{side}");
        f.check(&list.parse().unwrap(), &db).len()
    };
    assert_eq!(with("1 Friend"), 0);
    assert_eq!(with("1 Forest"), 1, "not a companion");
    assert_eq!(with("1 Friend\n1 Forest"), 1);
    assert_eq!(with("1 Stranger"), 1, "red");
    assert_eq!(f.config().min_deck, 100);
}

/// Attractions have a deck of their own (rule 718.2).
#[test]
fn attraction_decks() {
    let ride = |i: u32| {
        serde_json::json!({"name": format!("Ride {i}"), "types": ["artifact"], "subtypes": ["Attraction"],
            "colors": [], "lights": [[2, 6], [3, 6]]})
    };
    let mut db = CardDb::new();
    let forest =
        serde_json::json!({"name": "Forest", "types": ["land"], "supertypes": ["basic"], "subtypes": ["Forest"]});
    for card in (0..10).map(ride).chain([forest]) {
        db.add(serde_json::from_value(card).unwrap()).unwrap();
    }
    let rides = |n: u32| (0..n).map(|i| format!("1 Ride {i}\n")).collect::<String>();
    let wrong = |f: DeckRules, main: &str, attractions: &str| {
        let list = format!("{main}\nAttractions\n{attractions}");
        f.check(&list.parse().unwrap(), &db).len()
    };
    let sixty = DeckRules::sixty_card;
    assert_eq!(wrong(sixty(), "60 Forest", ""), 0);
    assert_eq!(wrong(sixty(), "60 Forest", &rides(10)), 0);
    assert_eq!(wrong(sixty(), "60 Forest", &rides(9)), 1, "too few");
    assert_eq!(
        wrong(sixty(), "60 Forest", &(rides(10) + "1 Ride 3 (2, 6)")),
        1,
        "twice"
    );
    assert_eq!(wrong(sixty(), "60 Forest\n1 Ride 0", &rides(10)), 1, "in the deck");
    assert_eq!(wrong(DeckRules::limited(), "40 Forest", "3 Ride 0 (3, 6)"), 0);
    assert_eq!(
        wrong(DeckRules::limited(), "40 Forest", "3 Ride 0 (4, 6)"),
        1,
        "no such version"
    );
    assert_eq!(wrong(DeckRules::limited(), "40 Forest", "3 Forest"), 1);
    let deck: Deck = "1 Forest\n\nAttractions\n2 Ride 0 (2, 6)\n".parse().unwrap();
    assert_eq!(deck.attractions, [("Ride 0 (2, 6)".to_string(), 2)]);
    assert_eq!(deck.to_string().parse::<Deck>().unwrap(), deck);
}

/// Conspiracies are for limited play and stay out of the deck (rule 315).
#[test]
fn conspiracies() {
    let mut db = CardDb::new();
    let cards = r#"[
      {"name": "Plan", "types": ["conspiracy"], "colors": [], "beginning": {"smaller_deck": 5}},
      {"name": "Forest", "types": ["land"], "supertypes": ["basic"], "subtypes": ["Forest"]}
    ]"#;
    for card in serde_json::from_str::<Vec<rules_core::CardDef>>(cards).unwrap() {
        db.add(card).unwrap();
    }
    let wrong = |f: DeckRules, list: &str| f.check(&list.parse().unwrap(), &db).len();
    let limited = DeckRules::limited;
    assert_eq!(wrong(limited(), "40 Forest"), 0);
    assert_eq!(wrong(limited(), "39 Forest"), 1);
    assert_eq!(wrong(limited(), "30 Forest\nSideboard\n2 Plan"), 0);
    assert_eq!(wrong(limited(), "29 Forest\nSideboard\n2 Plan"), 1);
    assert_eq!(wrong(limited(), "40 Forest\n1 Plan"), 1);
    assert_eq!(wrong(DeckRules::sixty_card(), "60 Forest\nSideboard\n1 Plan"), 1);
}

/// Rule 100.4: between the games of a match, cards change places with the sideboard.
#[test]
fn sideboarding() {
    let db = rules_cards::starter_db();
    let wrong = |f: &DeckRules, before: &str, after: &str| {
        let [before, after] = [before, after].map(|list| list.parse().unwrap());
        let found = f.check_sideboarding(&before, &after, &db);
        found.into_iter().map(|p| p.message).collect::<Vec<_>>()
    };
    let (sixty, limited) = (DeckRules::sixty_card(), DeckRules::limited());
    let before = "56 Forest\n4 Timber Bear\nSideboard\n4 Ember Bolt";
    assert_eq!(wrong(&sixty, before, before), [""; 0]);
    assert_eq!(
        wrong(&sixty, before, "56 Forest\n4 Ember Bolt\nSideboard\n4 Timber Bear"),
        [""; 0]
    );
    assert_eq!(wrong(&sixty, before, "56 Forest\n4 Ember Bolt\n4 Timber Bear"), [""; 0]);
    // The same card in two lines.
    assert_eq!(
        wrong(
            &sixty,
            before,
            "50 Forest\n6 Forest\n4 Timber Bear\nSideboard\n4 Ember Bolt"
        ),
        [""; 0]
    );
    let more = wrong(&sixty, before, "57 Forest\n4 Timber Bear\nSideboard\n3 Ember Bolt");
    assert_eq!(
        more,
        [
            "3 copies of Ember Bolt in main deck and sideboard, but there are 4",
            "57 copies of Forest in main deck and sideboard, but there are 56",
        ]
        .map(String::from)
    );
    assert_eq!(
        wrong(&sixty, before, "56 Forest\nSideboard\n4 Ember Bolt\n4 Timber Bear").len(),
        1
    );
    // In Limited there are always more basic lands.
    let pool = "40 Forest\nSideboard\n4 Ember Bolt";
    assert_eq!(wrong(&limited, pool, "20 Forest\n20 Mountain\n4 Ember Bolt"), [""; 0]);
    assert_eq!(wrong(&limited, pool, "36 Forest\n5 Ember Bolt").len(), 1);

    assert!(sixty.has_matches() && limited.has_matches() && DeckRules::open().has_matches());
    assert!(!DeckRules::commander().has_matches());
}
