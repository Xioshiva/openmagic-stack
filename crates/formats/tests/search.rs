//! Looking for cards, with real ones.

use rules_core::{CardDb, CardType, Color};
use rules_formats::{formats, CardIndex, CardSearch, ColorMatch, Deck, DeckRules, Format, FoundCards};
use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock, Mutex};

static DB: LazyLock<Arc<CardDb>> = LazyLock::new(rules_cards::full_db);
static INDEX: LazyLock<Mutex<CardIndex>> = LazyLock::new(|| Mutex::new(CardIndex::new(DB.clone())));

fn all_formats() -> Vec<DeckRules> {
    formats(rules_cards::MAGIC_FORMATS, rules_cards::MAGIC_POOLS).unwrap()
}

fn find(search: CardSearch) -> FoundCards {
    let found = INDEX.lock().unwrap().find(&search, &all_formats());
    found.unwrap()
}

fn names(search: CardSearch) -> Vec<String> {
    find(search).cards.into_iter().map(|c| c.name).collect()
}

fn words(words: &str) -> CardSearch {
    CardSearch {
        words: words.into(),
        ..Default::default()
    }
}

#[test]
fn the_name_counts_first() {
    let found = names(words("lightning bolt"));
    assert_eq!(found[0], "Lightning Bolt");
    // Without accents, capitals and the right apostrophe.
    assert_eq!(names(words("LIM-DUL’S VAULT"))[0], "Lim-Dûl's Vault");
    assert_eq!(names(words("fire // ice"))[0], "Fire // Ice");
    // "Goblin" in the name stands before goblins with other names.
    let found = names(CardSearch {
        limit: 5000,
        ..words("goblin")
    });
    let first = |name: &str| found.iter().position(|n| n == name).unwrap();
    assert!(first("Goblin Guide") < first("Mons's Goblin Raiders"));
    assert!(first("Mons's Goblin Raiders") < first("Krenko, Mob Boss"));
}

#[test]
fn the_text_is_found_in_the_words_of_printed_cards() {
    let has = |text: &str, name: &str| {
        let found = names(CardSearch {
            text: text.into(),
            limit: usize::MAX,
            ..Default::default()
        });
        found.contains(&name.to_string())
    };
    assert!(has("Whenever another creature enters the battlefield", "Soul Warden"));
    assert!(has("target player discards two cards", "Mind Rot"));
    assert!(has("Draw two cards.", "Divination") && !has("Draw two cards.", "Opt"));
    assert!(has("{T}: Add {G}", "Llanowar Elves"));
    assert!(has("deals three damage", "Lightning Bolt"));
    assert!(has("destroy all creatures", "Wrath of God"));
    assert!(has("return target creature card from your graveyard", "Raise Dead"));
    // In quotes only the engine's own words count, one after the other.
    assert!(has("\"draw 2\"", "Divination") && !has("\"2 draw\"", "Divination"));
}

#[test]
fn words_begin_where_the_search_does_but_not_in_names() {
    let elves = find(CardSearch {
        text: "elf".into(),
        limit: usize::MAX,
        ..Default::default()
    });
    assert!(
        elves.total > 50
            && elves
                .cards
                .iter()
                .all(|c| c.text.contains("Elf") || c.text.contains("elf "))
    );
    assert!(names(words("yptic comm")).contains(&"Cryptic Command".to_string()));
}

#[test]
fn types_colors_and_cost() {
    let found = find(CardSearch {
        types: vec!["Legendary".into(), "creature".into(), "goblin".into()],
        colors: Some(vec![Color::R]),
        color_match: ColorMatch::Exactly,
        min_mana_value: 4,
        max_mana_value: Some(4),
        limit: 500,
        ..Default::default()
    });
    assert!(found.cards.iter().any(|c| c.name == "Krenko, Mob Boss"), "{found:?}");
    for c in &found.cards {
        assert_eq!((&c.colors[..], c.mana_value), (&[Color::R][..], 4), "{c:?}");
        let fits = |face: &str| face.starts_with("Legendary") && face.contains("Goblin");
        assert!(c.types.split(" // ").any(fits), "{c:?}");
    }
    let colors = |colors: &[Color], color_match| {
        let limit = usize::MAX;
        let colors = Some(colors.to_vec());
        names(CardSearch {
            colors,
            color_match,
            limit,
            ..Default::default()
        })
        .into_iter()
        .collect::<BTreeSet<_>>()
    };
    let (red, green) = (&[Color::R][..], &[Color::G][..]);
    let both = &[Color::R, Color::G][..];
    let all = |c| colors(c, ColorMatch::All);
    assert_eq!(all(both), &all(red) & &all(green));
    assert_eq!(colors(both, ColorMatch::Any), &all(red) | &all(green));
    let only = colors(both, ColorMatch::Only);
    let parts = [
        colors(both, ColorMatch::Exactly),
        colors(red, ColorMatch::Exactly),
        colors(green, ColorMatch::Exactly),
        all(&[]),
    ];
    assert_eq!(only.len(), parts.iter().map(|p| p.len()).sum::<usize>());
    assert!(all(&[]).contains("Ornithopter") && !all(&[]).contains("Goblin Guide"));
}

#[test]
fn cards_with_several_faces() {
    let one = |name: &str| find(words(name)).cards.remove(0);
    let split = one("Fire // Ice");
    assert_eq!(split.cost, "{1}{R} // {1}{U}");
    assert_eq!(split.types, "Instant // Instant");
    assert_eq!((&split.colors[..], split.mana_value), (&[Color::U, Color::R][..], 4));
    let adventure = one("Brazen Borrower");
    assert_eq!(adventure.cost, "{1}{U}{U} // {1}{U}");
    assert!(
        adventure.types.starts_with("Creature - Faerie Rogue // Instant"),
        "{adventure:?}"
    );
    assert_eq!(adventure.stats, "3/1");
    // No green in its cost, but an ability with it.
    let king = one("Kenrith, the Returned King");
    assert_eq!(
        (&king.colors[..], &king.identity[..]),
        (&[Color::W][..], &Color::ALL[..])
    );
    let walker = one("Jace, the Mind Sculptor");
    assert_eq!(walker.stats, "loyalty 3");
    // The land on its back counts as well.
    let back = CardSearch {
        types: vec!["land".into()],
        ..words("turntimber symbiosis")
    };
    assert_eq!(find(back.clone()).total, 1);
    // But no face is both.
    let both = vec!["land".into(), "sorcery".into()];
    assert_eq!(find(CardSearch { types: both, ..back }).total, 0);
}

#[test]
fn one_page_after_the_other() {
    let page = |skip, limit| {
        find(CardSearch {
            skip,
            limit,
            ..words("angel")
        })
    };
    let all = page(0, usize::MAX);
    assert_eq!(all.total, all.cards.len());
    assert!(all.total > 120);
    let mut pages = vec![];
    for skip in (0..all.total).step_by(50) {
        let one = page(skip, 50);
        assert_eq!(one.total, all.total);
        pages.extend(one.cards);
    }
    assert_eq!(pages, all.cards);
    assert!(page(all.total, 50).cards.is_empty() && page(0, 0).cards.is_empty());
    assert_eq!(page(0, 0).total, all.total);
}

#[test]
fn leaders_and_what_fits_them() {
    let leaders = |format: Option<&str>, words: &str| {
        find(CardSearch {
            words: words.into(),
            format: format.map(String::from),
            leader: true,
            ..Default::default()
        })
    };
    assert_eq!(leaders(Some("commander"), "krenko, mob boss").total, 1);
    assert_eq!(leaders(None, "krenko, mob boss").total, 1);
    assert_eq!(leaders(Some("commander"), "\"goblin guide\"").total, 0);
    assert_eq!(leaders(Some("modern"), "krenko, mob boss").total, 0);
    assert!(leaders(Some("oathbreaker"), "jace").total > 5);
    let fitting = CardSearch {
        identity: Some(vec![Color::R]),
        limit: usize::MAX,
        ..Default::default()
    };
    let fitting: BTreeSet<String> = names(fitting).into_iter().collect();
    assert!(["Goblin Guide", "Sol Ring", "Mountain"]
        .iter()
        .all(|c| fitting.contains(*c)));
    // It has no colour, but a green mana symbol in its text.
    assert!(!fitting.contains("Forest") && !fitting.contains("Dryad Arbor"));
    assert!(!fitting.contains("Kenrith, the Returned King"));
}

/// The search by format and the check of a whole deck are two pieces of code.
#[test]
fn a_format_finds_what_its_decks_can_have() {
    let db = &DB;
    let names: Vec<(String, CardType)> = db
        .names()
        .filter(|(id, _)| !db.is_token(*id))
        .map(|(id, name)| {
            let (card, _) = &db.faces(id).unwrap()[0];
            let kind = match card {
                c if c.is_attraction() => CardType::Artifact,
                c if c.is(CardType::Conspiracy) => CardType::Conspiracy,
                _ => CardType::Land,
            };
            (name.to_string(), kind)
        })
        .collect();
    let of = |kind| {
        names
            .iter()
            .filter(move |n| n.1 == kind)
            .map(|n| (n.0.clone(), 1))
            .collect()
    };
    let deck = Deck {
        main: of(CardType::Land),
        sideboard: of(CardType::Conspiracy),
        attractions: of(CardType::Artifact),
        ..Default::default()
    };
    for f in all_formats() {
        let wrong: BTreeSet<String> = f.check(&deck, db).into_iter().filter_map(|p| p.card).collect();
        let found = find_names(&f.id);
        for (name, kind) in names.iter().filter(|n| n.1 != CardType::Artifact) {
            let (found, wrong) = (found.contains(name), wrong.contains(name));
            assert_eq!(found, !wrong, "{name} ({kind:?}) in {}", f.name);
        }
    }
}

fn find_names(format: &str) -> BTreeSet<String> {
    let search = CardSearch {
        format: Some(format.into()),
        limit: usize::MAX,
        ..Default::default()
    };
    names(search).into_iter().collect()
}

#[test]
fn prepared_in_parts() {
    let db = rules_cards::starter_db();
    let mut parts = CardIndex::new(db.clone());
    let mut left = parts.read(0);
    assert!(left > 50);
    while left > 0 {
        let now = parts.read(7);
        assert_eq!(now, left.saturating_sub(7));
        left = now;
    }
    let all = CardSearch {
        limit: usize::MAX,
        ..Default::default()
    };
    let found = parts.find(&all, &[]).unwrap();
    assert_eq!(found, CardIndex::new(db.clone()).find(&all, &[]).unwrap());
    let cards = db.names().filter(|(id, _)| !db.is_token(*id)).count();
    assert_eq!(found.total, cards);
    let mut sorted = found.cards.iter().map(|c| c.name.to_lowercase()).collect::<Vec<_>>();
    sorted.sort();
    assert_eq!(sorted[0], found.cards[0].name.to_lowercase());
}

#[test]
fn unknown_formats_and_fields_are_mistakes() {
    let search = CardSearch {
        format: Some("nonsense".into()),
        ..Default::default()
    };
    let mut index = CardIndex::new(rules_cards::starter_db());
    assert!(index.find(&search, &[]).unwrap_err().contains("nonsense"));
    assert!(serde_json::from_str::<CardSearch>(r#"{"color": ["R"]}"#).is_err());
    let read: CardSearch = serde_json::from_str(r#"{"colors": ["R"], "color_match": "only"}"#).unwrap();
    assert_eq!((read.color_match, read.limit), (ColorMatch::Only, 50));
}
