//! What players show each other after a game: the cards that they would have drawn
//! next, and their hands.

use rules_cards::{build_db, JsonCards, StarterSet};
use rules_core::*;
use rules_formats::DeckRules;
use rules_session::*;
use serde_json::{json, Value};
use std::sync::Arc;

const ANN: PlayerId = PlayerId(0);
const BEN: PlayerId = PlayerId(1);
const CLEO: PlayerId = PlayerId(2);

/// Ends a game at once, with no winner.
const TRUCE: &str = r#"[{"name": "Truce", "cost": "{0}", "types": ["instant"], "spell": {"effects": ["draw_game"]}}]"#;
const DECK: &str = "24 Forest\n20 Timber Bear\n16 Island";

fn start(players: usize, best_of: u32, deck: &str) -> Match {
    let db = Arc::new(build_db(&[&StarterSet, &JsonCards(TRUCE)]).unwrap());
    let seat = |name: &&str| Seat {
        name: name.to_string(),
        deck: deck.parse().unwrap(),
        bot: None,
    };
    let seats = ["Ann", "Ben", "Cleo"][..players].iter().map(seat).collect();
    Match::start(db, Arc::new(DeckRules::open()), seats, 7, best_of, None).unwrap()
}
fn ask(m: &mut Match, p: PlayerId, request: Value) -> Value {
    serde_json::from_str(&m.handle_json(p, &request.to_string())).unwrap()
}
fn after(m: &mut Match, p: PlayerId) -> Value {
    ask(m, p, json!({"type": "look"}))["after"].clone()
}
/// The cards in hand, and those in the library from the top.
fn cards(m: &Match, p: PlayerId) -> (Vec<CardId>, Vec<CardId>) {
    let g = m.session().game();
    let card = |id: &ObjectId| g.object(*id).unwrap().card;
    let pl = g.player(p);
    (
        pl.hand.iter().map(card).collect(),
        pl.library.iter().rev().map(card).collect(),
    )
}
fn deal(m: &mut Match) {
    while m.session().game().turn() == 0 {
        let p = m.waiting_for().unwrap();
        m.choose_with(p, |_, d| d.options.iter().position(|o| *o == Choice::Keep).unwrap_or(0))
            .unwrap();
    }
}

#[test]
fn cards_that_would_have_come_next() {
    let mut m = start(2, 1, DECK);
    deal(&mut m);
    for what in ["next_card", "show_hand"] {
        assert_eq!(ask(&mut m, ANN, json!({"type": what}))["code"], "illegal");
    }
    assert_eq!(after(&mut m, ANN), Value::Null, "nothing while the game goes on");
    let ((hand, library), theirs) = (cards(&m, ANN), cards(&m, BEN).1.len());
    m.concede(ANN).unwrap();

    let (now, saved) = (m.revision(), serde_json::to_value(m.record()).unwrap());
    let mine = json!({"hand": hand, "next": [], "left": library.len(), "shown": false});
    let other = json!({"left": theirs, "shown": false});
    assert_eq!(after(&mut m, ANN), json!([mine, other]));
    for n in 1..=2 {
        let u = ask(&mut m, ANN, json!({"type": "next_card", "seen": 3}));
        assert_eq!(u["after"][0]["next"], json!(library[..n]));
        assert_eq!(u["after"][0]["left"], library.len() - n);
    }
    // The others only see that there are fewer cards, until Ann shows them.
    let secret = json!({"left": library.len() - 2, "shown": false});
    assert_eq!(after(&mut m, BEN)[0], secret);
    assert_eq!(after(&mut m, SPECTATOR)[0], secret);
    ask(&mut m, ANN, json!({"type": "show_hand"}));
    ask(&mut m, ANN, json!({"type": "next_card"}));
    let open = json!({"hand": hand, "next": library[..3], "left": library.len() - 3, "shown": true});
    assert_eq!(after(&mut m, BEN)[0], open);
    assert_eq!(after(&mut m, SPECTATOR), json!([open, other]));
    assert!(after(&mut m, ANN)[1].get("hand").is_none());

    // The game and its record are the same as before.
    assert_eq!(m.revision(), now);
    assert_eq!(serde_json::to_value(m.record()).unwrap(), saved);
    for left in (0..library.len() - 3).rev() {
        let u = ask(&mut m, ANN, json!({"type": "next_card"}));
        assert_eq!(u["after"][0]["left"], left);
    }
    assert_eq!(ask(&mut m, ANN, json!({"type": "next_card"}))["code"], "illegal");
    let nobody = PlayerId(4);
    assert_eq!(
        ask(&mut m, nobody, json!({"type": "show_hand"}))["code"],
        "unknown_seat"
    );
    assert_eq!(
        ask(&mut m, SPECTATOR, json!({"type": "next_card"}))["code"],
        "unknown_seat"
    );
}

/// Rule 800.4a takes the cards of whoever leaves out of the game. They can look at them
/// when it is over, and not before.
#[test]
fn whoever_was_out_early() {
    let mut m = start(3, 1, DECK);
    deal(&mut m);
    let (hand, library) = cards(&m, BEN);
    m.concede(BEN).unwrap();
    assert!(m.session().game().player(BEN).library.is_empty());
    assert_eq!(ask(&mut m, BEN, json!({"type": "next_card"}))["code"], "illegal");
    for p in [ANN, BEN, CLEO, SPECTATOR] {
        assert_eq!(after(&mut m, p), Value::Null);
    }
    m.concede(CLEO).unwrap();
    ask(&mut m, BEN, json!({"type": "next_card"}));
    let u = ask(&mut m, BEN, json!({"type": "show_hand"}));
    let open = json!({"hand": hand, "next": library[..1], "left": library.len() - 1, "shown": true});
    assert_eq!(u["after"][1], open);
    assert_eq!(after(&mut m, ANN)[1], open);
}

#[test]
fn a_draw() {
    let mut m = start(2, 1, "60 Truce");
    while m.result().is_none() {
        let p = m.waiting_for().unwrap();
        let cast = |c: &Choice| matches!(c, Choice::Cast(_));
        m.choose_with(p, |_, d| d.options.iter().position(cast).unwrap_or(0))
            .unwrap();
    }
    assert_eq!(m.result(), Some(GameResult::Draw));
    for p in [ANN, BEN] {
        let u = ask(&mut m, p, json!({"type": "next_card"}));
        assert_eq!(u["after"][p.0 as usize]["next"].as_array().unwrap().len(), 1);
    }
}

/// Between two games of a match both can show something, and the next game begins
/// without it.
#[test]
fn between_two_games() {
    let mut m = start(2, 3, DECK);
    deal(&mut m);
    m.concede(ANN).unwrap();
    assert!(m.is_sideboarding(ANN));
    ask(&mut m, ANN, json!({"type": "next_card"}));
    let u = ask(&mut m, ANN, json!({"type": "show_hand"}));
    assert_eq!(u["after"][0]["shown"], true);
    m.sideboard(ANN, None).unwrap();
    m.sideboard(BEN, None).unwrap();
    assert_eq!(after(&mut m, BEN), Value::Null);
    assert_eq!(ask(&mut m, ANN, json!({"type": "show_hand"}))["code"], "illegal");
    deal(&mut m);
    let library = cards(&m, ANN).1.len();
    m.concede_match(BEN).unwrap();
    let clean = json!({"left": library, "shown": false});
    assert_eq!(after(&mut m, BEN)[0], clean);
}
