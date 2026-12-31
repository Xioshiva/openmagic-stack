//! Large sets: read card by card, only when a game needs them.

use rules_cards::{build_db, CardPack, CardSource, StarterSet};
use rules_core::*;
use std::sync::Arc;
use std::time::Instant;

fn game(db: &Arc<CardDb>, deck: &[(&str, u32)]) -> Result<Game, String> {
    let deck: Vec<(String, u32)> = deck.iter().map(|(n, c)| (n.to_string(), *c)).collect();
    Game::new(db.clone(), GameConfig::default(), &[deck.clone(), deck], 1)
}

const PACK: &str = r#"
{"name":"Heath","types":["land"],"supertypes":["basic"],"subtypes":["Forest"]}
{"name":"Rally","cost":"{G}","types":["sorcery"],"spell":{"effects":[{"create_token":{"token":"Soldier 2/2"}}]}}
{"name":"Soldier","id":"Soldier 1/1","token":true,"types":["creature"],"power":1,"toughness":1}
{"name":"Soldier","id":"Soldier 2/2","token":true,"types":["creature"],"power":2,"toughness":2}

{"name":"Broken","cost":"{G}","types":["creature"]}
{"name":"Lost","cost":"{G}","types":["sorcery"],"spell":{"effects":[{"create_token":{"token":"Nobody"}}]}}
"#;

#[test]
fn a_pack_reads_cards_when_they_are_needed() {
    let db = Arc::new(build_db(&[&CardPack::new(PACK)]).unwrap());
    assert_eq!(db.len(), 6);
    assert!(db.check().unwrap_err().contains("Broken"));
    assert!(game(&db, &[("Broken", 60)])
        .unwrap_err()
        .contains("power and toughness"));
    assert!(game(&db, &[("Lost", 60)]).unwrap_err().contains("Nobody"));
    assert!(game(&db, &[("Soldier 1/1", 60)]).unwrap_err().contains("token"));
    game(&db, &[("Heath", 60)]).unwrap();
}

#[test]
fn tokens_with_the_same_name_are_told_apart_by_id() {
    let db = Arc::new(build_db(&[&CardPack::new(PACK)]).unwrap());
    let seat = SeatSetup {
        hand: vec!["Rally".into()],
        battlefield: vec!["Heath".into()],
        ..SeatSetup::default()
    };
    let seats = [seat, SeatSetup::default()];
    let mut g = Game::from_position(db, GameConfig::default(), &seats, 1).unwrap();
    while let Some(d) = g
        .decision()
        .filter(|d| d.kind != DecisionKind::Priority || g.battlefield().len() < 2)
    {
        let cast = d.options.iter().position(|c| matches!(c, Choice::Cast(_)));
        g.choose(cast.unwrap_or(0)).unwrap();
    }
    let c = g.characteristics(*g.battlefield().last().unwrap()).unwrap();
    assert_eq!((c.name.as_str(), c.power), ("Soldier", Some(2)));
}

/// Every Magic card there is, and then some.
#[test]
fn thirty_five_thousand_cards_load_quickly() {
    let cards = StarterSet.load().unwrap();
    let mut text = String::new();
    for i in 0..250 {
        for c in cards.iter().filter(|c| !c.token) {
            let mut c = c.clone();
            if i > 0 {
                c.name = format!("{} {i}", c.name);
            }
            text += &serde_json::to_string(&c).unwrap();
            text.push('\n');
        }
    }
    let tokens: Vec<_> = cards.into_iter().filter(|c| c.token).collect();
    text.extend(tokens.iter().map(|c| serde_json::to_string(c).unwrap() + "\n"));

    let start = Instant::now();
    let db = Arc::new(build_db(&[&CardPack::new(text.clone())]).unwrap());
    let loaded = start.elapsed();
    game(&db, &[("Forest 7", 30), ("Timber Bear 99", 30)]).unwrap();
    let ready = start.elapsed();
    println!(
        "{} cards, {} MB: {loaded:?} to load, {ready:?} until the game starts",
        db.len(),
        text.len() >> 20
    );
    assert!(ready.as_secs() < 5);
}

/// Dungeons are found although no card names them.
#[test]
fn dungeons_in_a_pack() {
    let text = r#"
{"name": "Old Cellar", "types": ["dungeon"], "rooms": [{"name": "Door", "do": {"effects": [{"draw": {}}]}}]}
{"name": "Explorer", "cost": "{0}", "types": ["sorcery"], "spell": {"effects": [{"venture": {}}]}}
"#;
    let db = Arc::new(build_db(&[&CardPack::new(text)]).unwrap());
    let seat = SeatSetup {
        hand: vec!["Explorer".into()],
        library: vec!["Explorer".into(); 2],
        ..Default::default()
    };
    let mut g = Game::from_position(db, GameConfig::default(), &[seat.clone(), seat], 1).unwrap();
    let explorer = g.player(PlayerId(0)).hand[0];
    g.submit(&Choice::Cast(explorer)).unwrap();
    while g.player(PlayerId(0)).status.completed.is_empty() {
        g.submit(&Choice::Pass).unwrap();
    }
    assert_eq!(g.player(PlayerId(0)).hand.len(), 1);
}
