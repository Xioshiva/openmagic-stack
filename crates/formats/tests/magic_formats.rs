//! The formats of real cards: their data files, and decks that are and aren't allowed.

use rules_core::CardDb;
use rules_formats::*;
use std::sync::{Arc, OnceLock};

fn db() -> Arc<CardDb> {
    static DB: OnceLock<Arc<CardDb>> = OnceLock::new();
    DB.get_or_init(rules_cards::full_db).clone()
}

fn all() -> Vec<DeckRules> {
    formats(rules_cards::MAGIC_FORMATS, rules_cards::MAGIC_POOLS).unwrap()
}

fn format(id: &str) -> DeckRules {
    all().into_iter().find(|f| f.id == id).unwrap()
}

fn problems(id: &str, list: &str) -> Vec<String> {
    let found = format(id).check(&list.parse().unwrap(), &db());
    found.into_iter().map(|p| p.message).collect()
}

#[test]
fn the_data_fit_the_cards() {
    let ids: Vec<String> = all().into_iter().map(|f| f.id).collect();
    for id in [
        "commander",
        "standard",
        "modern",
        "pauper",
        "brawl",
        "sixty_card",
        "open",
    ] {
        assert_eq!(ids.iter().filter(|i| *i == id).count(), 1, "{id}");
    }
    let known = |name: &str| db().find(name).is_some_and(|id| db().read(id).unwrap().name == name);
    for f in all() {
        for name in f.banned.iter().chain(&f.restricted).chain(&f.banned_companions) {
            assert!(known(name), "{}: {name}", f.name);
        }
    }
    let listed: Vec<&str> = rules_cards::MAGIC_POOLS.lines().skip(1).collect();
    assert!(listed.len() > 32_000);
    for line in listed {
        let name = line.split_once(' ').unwrap().1;
        assert!(db().find(name).is_some(), "{name}");
    }
}

/// Each ready-made deck fits a format, and each format for real cards has some.
#[test]
fn ready_made_decks() {
    let decks = ready_decks(rules_cards::MAGIC_DECKS);
    let mut names: Vec<&str> = decks.iter().map(|d| d.0).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), decks.len());
    let formats = all();
    for (name, list) in &decks {
        let deck: Deck = list.parse().unwrap();
        let mut real = formats.iter().filter(|f| f.max_copies.is_some());
        assert!(real.any(|f| f.check(&deck, &db()).is_empty()), "{name} fits no format");
        // Those without a commander are ready for matches of several games.
        let side: u32 = deck.sideboard.iter().map(|(_, n)| n).sum();
        let wanted = if deck.commanders.is_empty() { 15 } else { 0 };
        assert_eq!(side, wanted, "sideboard of {name}");
    }
    for f in &formats {
        let found = f.ready_decks(rules_cards::MAGIC_DECKS, &db());
        assert!(found.len() >= 3, "only {} decks for {}", found.len(), f.name);
        for (name, list) in found {
            let deck: Deck = list.parse().unwrap();
            assert!(f.check(&deck, &db()).is_empty(), "{name} in {}", f.name);
            assert_eq!(deck.commanders.is_empty(), !f.commander, "{name} in {}", f.name);
        }
    }
}

#[test]
fn sets_and_bans() {
    let with = |cards: &str| format!("56 Plains\n{cards}");
    assert!(problems("modern", &with("4 Lightning Bolt")).is_empty());
    assert_eq!(
        problems("pioneer", &with("4 Lightning Bolt")),
        ["Lightning Bolt is not part of this format"]
    );
    assert_eq!(
        problems("modern", &with("4 Mental Misstep")),
        ["Mental Misstep is banned"]
    );
    assert_eq!(
        problems("vintage", &with("4 Black Lotus")),
        ["4 copies of Black Lotus, which is restricted to 1"]
    );
    assert!(problems("vintage", "59 Plains\n1 Black Lotus").is_empty());
    assert_eq!(
        problems("legacy", "59 Plains\n1 Black Lotus"),
        ["Black Lotus is banned"]
    );
    assert_eq!(
        problems("pauper", &with("4 Baneslayer Angel")),
        ["Baneslayer Angel is not part of this format"]
    );
    // Cards of the starter set are no real ones, and only some formats care.
    assert_eq!(
        problems("vintage", &with("4 Timber Bear")),
        ["Timber Bear is not part of this format"]
    );
    assert!(problems("sixty_card", &with("4 Timber Bear")).is_empty());
}

/// A card with two faces is the same under its long name.
#[test]
fn long_names() {
    let list = "59 Forest\n1 Erayo, Soratami Ascendant // Erayo's Essence";
    let found = problems(
        "commander",
        &format!("Commander\n1 Nissa, Vastwood Seer\n\nDeck\n{list}\n39 Forest"),
    );
    assert!(
        found.contains(&"Erayo, Soratami Ascendant is banned".into()),
        "{found:?}"
    );
    let list = "52 Island\n4 Delver of Secrets\n4 Delver of Secrets // Insectile Aberration";
    assert_eq!(
        problems("modern", list),
        ["8 copies of Delver of Secrets, at most 4 are allowed"]
    );
}

#[test]
fn a_banned_companion() {
    let deck = "Commander\n1 Niv-Mizzet, Parun\n\nDeck\n49 Island\n49 Mountain\n1 Opt";
    assert!(problems("commander", deck).is_empty());
    assert_eq!(
        problems("commander", &format!("{deck}\n\nSideboard\n1 Lutri, the Spellchaser")),
        ["Lutri, the Spellchaser is banned as a companion"]
    );
    let inside = deck.replace("1 Opt", "1 Lutri, the Spellchaser");
    assert!(problems("commander", &inside).is_empty());
}

/// Rule 903.12: a planeswalker may lead, and a deck without colours has basic lands
/// of one type.
#[test]
fn brawl() {
    let led = |leader: &str, cards: &str| format!("Commander\n1 {leader}\n\nDeck\n{cards}");
    let jace = led("Jace, the Mind Sculptor", "99 Island");
    assert!(problems("brawl", &jace).is_empty());
    assert_eq!(
        problems("commander", &jace),
        ["Jace, the Mind Sculptor is not a legendary creature and cannot be a commander"]
    );
    assert_eq!(
        problems("brawl", &led("Serra Angel", "99 Plains")),
        ["Serra Angel is not a legendary creature or planeswalker and cannot be a commander"]
    );
    let karn = |cards: &str| problems("brawl", &led("Karn, Living Legacy", cards));
    assert!(karn("99 Island").is_empty());
    assert_eq!(
        karn("50 Island\n49 Swamp"),
        ["Swamp has a colour that the commander does not have"]
    );
    let config = format("brawl").config();
    assert_eq!((config.starting_life, config.multiplayer_life), (25, Some(30)));
}

/// Rules 903.4 to 903.5d: a colour can also be in the text, on the back of the card, or in
/// a basic land type.
#[test]
fn colours_of_a_commander() {
    let led = |leader: &str, cards: &str| problems("commander", &format!("Commander\n1 {leader}\n\nDeck\n{cards}"));
    let wrong = |card: &str| vec![format!("{card} has a colour that the commander does not have")];
    assert!(led("Bosh, Iron Golem", "99 Mountain").is_empty());
    assert_eq!(led("Bosh, Iron Golem", "99 Forest"), wrong("Forest"));
    let wort = |card: &str| led("Wort, the Raidmother", &format!("50 Mountain\n48 Forest\n1 {card}"));
    for card in [
        "Stomping Ground",
        "Evolving Wilds",
        "Kitchen Finks",
        "Civilized Scholar",
        "Breeding Pool",
    ] {
        let fits = matches!(card, "Stomping Ground" | "Evolving Wilds");
        assert_eq!(wort(card), if fits { vec![] } else { wrong(card) });
    }
    let red_back = |leader: &str| led(leader, "98 Island\n1 Civilized Scholar");
    assert!(red_back("Niv-Mizzet, Parun").is_empty());
    assert_eq!(red_back("Talrand, Sky Summoner"), wrong("Civilized Scholar"));
}

#[test]
fn oathbreaker() {
    let deck = |leaders: &str, cards: &str| format!("Commander\n{leaders}\n\nDeck\n{cards}");
    let good = deck("1 Garruk Wildspeaker\n1 Overrun", "58 Forest");
    assert!(problems("oathbreaker", &good).is_empty());
    let needs = "the deck needs a planeswalker that leads it and an instant or sorcery as its signature spell";
    assert_eq!(
        problems("oathbreaker", &deck("1 Garruk Wildspeaker", "59 Forest")),
        [needs]
    );
    assert_eq!(
        problems(
            "oathbreaker",
            &deck("1 Garruk Wildspeaker\n1 Llanowar Elves", "58 Forest")
        ),
        ["Garruk Wildspeaker and Llanowar Elves are not a planeswalker and an instant or sorcery"]
    );
    // The colours are those of the planeswalker.
    assert_eq!(
        problems("oathbreaker", &deck("1 Garruk Wildspeaker\n1 Opt", "58 Forest")),
        ["Opt has a colour that the commander does not have"]
    );
}

/// What a list may mean with "Commander" left out.
#[test]
fn who_can_lead() {
    let leaders = |id: &str, list: &str| -> Vec<Vec<String>> {
        let found = format(id).with_leaders(&list.parse().unwrap(), &db());
        found.into_iter().map(|d| d.commanders).collect()
    };
    let list = "1 Talrand, Sky Summoner\n1 Krenko, Mob Boss\n1 Goblin Guide\n97 Mountain";
    assert_eq!(
        leaders("commander", list),
        [["Krenko, Mob Boss"], ["Talrand, Sky Summoner"]]
    );
    // What the list says comes first.
    let said = "Commander\n1 Talrand, Sky Summoner\n\nDeck\n1 Krenko, Mob Boss\n98 Mountain";
    assert_eq!(
        leaders("commander", said),
        [["Talrand, Sky Summoner"], ["Krenko, Mob Boss"]]
    );
    assert_eq!(
        leaders("oathbreaker", "1 Overrun\n1 Garruk Wildspeaker\n58 Forest"),
        [["Garruk Wildspeaker", "Overrun"]]
    );
    assert!(leaders("modern", list).is_empty());
    assert_eq!(problems("limited", said), ["this format has no commanders"]);
    assert!(leaders("commander", "100 Forest").is_empty());
    assert!(leaders("commander", "0 Krenko, Mob Boss\n99 Mountain").is_empty());
}

#[test]
fn own_formats() {
    let list = r#"[{"id": "ours", "name": "Ours", "pool": "best"}, {"id": "open", "name": "Ours as well"}]"#;
    let found = formats(list, "best=b all=*\nb Forest\n- Island\n").unwrap();
    assert_eq!(found.iter().filter(|f| f.id == "open").count(), 1);
    let check = |list: &str| found[0].check(&list.parse().unwrap(), &db()).len();
    assert_eq!((check("1 Forest"), check("1 Island"), check("1 Swamp")), (0, 1, 1));
    assert_eq!(
        formats(list, "").unwrap_err(),
        "Ours needs the unknown card pool \"best\""
    );
    // With the line ends of Windows.
    let pools = Pools::new("best=b all=*\r\nb Forest\r\n- Island\r\nb Swamp\r\n").unwrap();
    for (card, best, all) in [
        ("Forest", true, true),
        ("Island", false, true),
        ("Plains", false, false),
    ] {
        assert_eq!(
            (pools.has("best", card), pools.has("all", card)),
            (Some(best), Some(all))
        );
    }
    assert!(Pools::new("a=a\n- Island\n- Forest\n").unwrap_err().contains("Forest"));
    assert!(Pools::new("a=letters\n").is_err());
}
