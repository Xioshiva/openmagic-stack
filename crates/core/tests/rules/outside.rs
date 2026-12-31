//! Cards from outside the game (rules 400.11, 701.48, 903.11) with copies,
//! replacement effects, commanders, and players who leave.

use crate::picking::{begin, choose, names};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn does(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn lesson(name: &str, cost: &str) -> Json {
    card(
        name,
        json!({"cost": cost, "types": ["sorcery"], "subtypes": ["Lesson"],
            "spell": {"effects": [{"gain_life": {"amount": 1}}]}}),
    )
}
/// "You may put a card you own from outside the game into your hand."
fn wish() -> Json {
    does(
        "Wish",
        json!([
            {"pick": {"from": {"cards_in": {"zone": "outside", "who": "you", "filter": "any"}}, "up_to": true, "reveal": true}},
            {"return_to_hand": "picked"}
        ]),
    )
}
fn table(more: Vec<Json>, side: &[&str]) -> Setup {
    let mut all = vec![
        does("Study", json!([{"action": "learn"}])),
        lesson("Sums", "{0}"),
        wish(),
    ];
    all.extend(more);
    let mut s = game(all).hand(A, &["Study"]);
    s.seat(A).sideboard = side.iter().map(|n| n.to_string()).collect();
    s
}
fn outside(t: &Table, p: PlayerId) -> Vec<String> {
    t.game.player(p).outside.iter().map(|id| t.game.name(*id)).collect()
}

/// Rule 701.48a: without a card in the hand nobody is asked to discard one, and
/// the Lesson is still there to take, or to leave.
#[test]
fn learn_without_a_hand() {
    for take in [true, false] {
        let mut t = table(vec![], &["Sums"]).start();
        begin(&mut t, "Study", &[]);
        assert_eq!(names(&t), ["Sums"]);
        if take {
            choose(&mut t, "Sums");
        } else {
            t.submit(Choice::Done);
        }
        assert_eq!(*t.kind(), DecisionKind::Priority);
        assert_eq!((t.holds(A, "Sums"), t.hand_size(A)), (take, take as usize));
    }
    // Without either nothing happens.
    let mut t = table(vec![], &[]).start();
    begin(&mut t, "Study", &[]);
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("priority", 0));
}

/// Rules 614.1a, 701.9a: a card that is exiled instead was discarded all the
/// same, so a card is drawn, and whatever waits for a discard triggers.
#[test]
fn learn_and_discard_into_exile() {
    let lock = card(
        "Lock",
        json!({"types": ["enchantment"], "abilities": [
            {"instead_of_graveyard": {"what": "any", "to": "exile"}}
        ]}),
    );
    let mut t = table(vec![lock, watcher("Eye", json!({"discards": "you"}))], &["Sums"])
        .field(A, &["Lock", "Eye"])
        .hand(A, &["Study", "Pebble"])
        .start();
    let hand = t.hand_size(A);
    begin(&mut t, "Study", &[]);
    t.yes();
    choose(&mut t, "Pebble");
    t.resolve_all();
    assert!(t.in_exile("Pebble") && !t.holds(A, "Sums"));
    assert_eq!((t.hand_size(A), t.life(A)), (hand - 1, 21));
    assert_eq!(outside(&t, A), ["Sums"]);
}

/// Rule 400.11b: the card stays in the game, and can come back from the
/// graveyard. It does not go outside again.
#[test]
fn it_stays_in_the_game() {
    let again = does(
        "Again",
        json!([{"return_to_hand": {"cards_in": {"zone": "graveyard", "who": "you", "filter": {"subtype": "Lesson"}}}}]),
    );
    let mut t = table(vec![again], &["Sums", "Sums"])
        .hand(A, &["Study", "Again"])
        .start();
    begin(&mut t, "Study", &[]);
    t.no();
    choose(&mut t, "Sums");
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Sums", &[]);
    assert!(t.in_graveyard(A, "Sums") && outside(&t, A).len() == 1);
    t.cast_and_resolve(A, "Again", &[]);
    t.cast_and_resolve(A, "Sums", &[]);
    assert_eq!((t.life(A), outside(&t, A).len()), (22, 1));
}

/// Rule 400.11: a player only has their own cards there. Whoever controls the
/// copy learns, and nobody else sees what there is.
#[test]
fn a_copy_of_somebody_else() {
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut s = table(vec![echo, lesson("Art", "{0}")], &["Sums"]).hand(B, &["Echo"]);
    s.seat(B).sideboard = vec!["Art".into()];
    let mut t = s.start();
    let sees = |t: &Table, p| {
        t.game
            .view(p)
            .sideboard
            .iter()
            .map(|c| c.now.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        (sees(&t, A), sees(&t, B)),
        (vec!["Sums".to_string()], vec!["Art".to_string()])
    );
    t.cast(A, "Study", &[]);
    let study = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Echo", &[study]);
    t.resolve();
    t.resolve();
    assert_eq!((t.player_to_act(), names(&t)), (B, vec!["Art".to_string()]));
    choose(&mut t, "Art");
    t.resolve();
    assert_eq!((t.player_to_act(), names(&t)), (A, vec!["Sums".to_string()]));
    choose(&mut t, "Sums");
    assert!(t.holds(A, "Sums") && t.holds(B, "Art"));
}

/// Rule 400.11c: what is outside does nothing, can't be cast, and nothing
/// changes or counts it.
#[test]
fn nothing_works_out_there() {
    let spirit = with(
        creature("Spirit", 1, 1),
        json!({"cost": "{0}", "subtypes": ["Lesson"], "keywords": ["flash"],
        "ways": [{"name": "disturb", "from": "graveyard", "side": 0, "cost": "{0}"}],
        "abilities": [
            {"triggered": {"when": {"enters": {"type": "creature"}}, "from": "graveyard", "do": {"effects": [{"gain_life": {"amount": 1}}]}}},
            {"static": {"affects": {"type": "creature"}, "gives": [{"add_pt": [1, 1]}]}}
        ]}),
    );
    let cheap = with(creature("Bear", 2, 2), json!({"cost": "{0}"}));
    let mut t = table(vec![spirit, cheap], &["Spirit"])
        .hand(A, &["Study", "Bear"])
        .start();
    t.to(Step::PrecombatMain);
    t.give_priority(A);
    assert!(!t.castable("Spirit"));
    t.cast_and_resolve(A, "Bear", &[]);
    assert_eq!((t.life(A), t.pt("Bear")), (20, (2, 2)));
    begin(&mut t, "Study", &[]);
    choose(&mut t, "Spirit");
    t.cast_and_resolve(A, "Spirit", &[]);
    assert_eq!(t.pt("Bear"), (3, 3));
}

/// Rule 800.4a: with a player their cards outside are gone too, also while that
/// player chooses among them.
#[test]
fn who_leaves_takes_them_along() {
    for early in [true, false] {
        let mut s = table(vec![lesson("Art", "{0}")], &["Sums"])
            .players(3)
            .hand(B, &["Study"]);
        s.seat(B).sideboard = vec!["Art".into()];
        let mut t = s.start();
        t.cast(B, "Study", &[]);
        if !early {
            t.resolve();
            assert_eq!(names(&t), ["Art"]);
        }
        t.leave(B);
        t.resolve_all();
        assert!(outside(&t, B).is_empty());
        assert_eq!(outside(&t, A), ["Sums"]);
        assert!(t.game.view(A).card(t.game.player(A).outside[0]).is_some());
    }
}

/// Rule 903.11a: in a Commander game the card has to fit the commander's colours,
/// and there must be no card with its name in the player's deck or in the game
/// that belongs to the same player.
#[test]
#[ignore = "engine: neither colours nor names are checked"]
fn what_a_commander_allows() {
    let boss = with(
        creature("Boss", 2, 2),
        json!({"cost": "{U}", "supertypes": ["legendary"]}),
    );
    let more = vec![
        boss,
        lesson("Fire", "{R}"),
        lesson("Water", "{U}"),
        lesson("Snow", "{W}{U}"),
    ];
    let mut s = table(more, &["Sums", "Fire", "Water", "Snow"])
        .commanders(A, &["Boss"])
        .hand(A, &["Study", "Wish"])
        .hand(B, &["Water"]);
    s.seat(A).graveyard = vec!["Sums".into()];
    let mut t = s.start();
    begin(&mut t, "Wish", &[]);
    assert_eq!(names(&t), ["Water"]);
}
