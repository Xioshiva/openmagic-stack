//! Cards that do something from the opening hand, before the first turn
//! (rule 103.6).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value};

/// An enchantment with which you may begin the game.
fn leyline(name: &str) -> Value {
    let ability = json!({"opening_hand": {"do": [{"put_onto_battlefield": {"what": "this"}}]}});
    json!({"name": name, "cost": "{4}", "types": ["enchantment"], "abilities": [ability]})
}

/// "You may reveal this card from your opening hand. If you do, ..."
fn chancellor(name: &str, whose: &str, effects: Value) -> Value {
    let later = json!({"later": {"when": {"step_begins": {"step": "upkeep", "whose": whose}}, "do": effects}});
    with(
        creature(name, 5, 6),
        json!({"abilities": [{"opening_hand": {"do": [{"reveal": "this"}, later]}}]}),
    )
}

fn bear() -> Value {
    creature("Bear", 2, 2)
}

/// The players keep these hands. A goes first.
fn keep(cards: Vec<Value>, hands: &[&[&str]]) -> Table {
    let mut db = CardDb::new();
    for c in cards {
        db.add(serde_json::from_value(c).unwrap()).unwrap();
    }
    let size = hands[0].len();
    let config = GameConfig {
        first_player: Some(A),
        starting_hand: size as u32,
        ..Default::default()
    };
    // Nothing is left in the libraries.
    let deck = |h: &&[&str]| h.iter().map(|c| (c.to_string(), 1)).collect::<Vec<_>>();
    let decks: Vec<_> = hands.iter().map(deck).collect();
    let game = Game::new(std::sync::Arc::new(db), config, &decks, 1).unwrap();
    let mut t = Table { game, log: vec![] };
    for _ in hands {
        t.submit(Choice::Keep);
    }
    t
}

/// The name of the card that the question is about.
fn about(t: &Table) -> String {
    match t.kind() {
        DecisionKind::May { source, .. } => t.game.name(*source).to_string(),
        k => panic!("{k:?}"),
    }
}

#[test]
fn it_begins_the_game_on_the_battlefield() {
    let mut t = keep(vec![leyline("Line"), bear()], &[&["Line", "Bear"], &["Line", "Bear"]]);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("may", A));
    t.yes();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("may", B));
    t.no();
    assert_eq!((t.game.turn(), t.asked().as_str()), (1, "priority"));
    assert_eq!((t.hand_size(A), t.hand_size(B)), (1, 2));
    assert_eq!(t.now("Line").controller, A);
}

/// All of them can be used in any order: who says no is asked again once
/// something else was used.
#[test]
fn any_order_is_possible() {
    let hand: &[&str] = &["One", "Two"];
    let cards = || vec![leyline("One"), leyline("Two"), bear()];
    let mut t = keep(cards(), &[hand, &["Bear", "Bear"]]);
    let first = about(&t);
    t.no();
    let second = about(&t);
    assert_ne!(first, second);
    t.yes();
    assert_eq!(about(&t), first);
    t.yes();
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("priority", 0));

    let mut t = keep(cards(), &[hand, &["Bear", "Bear"]]);
    t.no();
    t.no();
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("priority", 2));
}

/// "At the beginning of the first upkeep" is that of the starting player, "your
/// first upkeep" can come later.
#[test]
fn something_waits_for_the_first_upkeep() {
    let any = chancellor(
        "Any",
        "any",
        json!([{"lose_life": {"amount": 3, "who": "each_opponent"}}]),
    );
    let own = chancellor("Own", "you", json!([{"gain_life": {"amount": 2}}]));
    let mut t = keep(vec![any, own, bear()], &[&["Bear", "Bear"], &["Any", "Own"]]);
    assert_eq!(t.player_to_act(), B);
    t.yes();
    t.yes();
    assert_eq!(
        (t.game.turn(), t.game.step(), t.game.stack().len()),
        (1, Step::Upkeep, 1)
    );
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B), t.hand_size(B)), (17, 20, 2));
    t.go_to_turn(2, Step::Upkeep);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (17, 22));
}

/// "If you're not the starting player ... with a luck counter on it. If you do,
/// exile a card from your hand."
#[test]
fn only_for_who_does_not_begin() {
    let caverns = json!({
        "name": "Cave", "types": ["land"],
        "abilities": [{"opening_hand": {"if": {"not": "starting_player"}, "do": [
            {"put_onto_battlefield": {"what": "this", "counters": [["luck", 1]]}},
            {"pick": {"from": {"cards_in": {"zone": "hand", "who": "you"}}}},
            {"exile": "picked"},
        ]}}],
    });
    let hand: &[&str] = &["Cave", "Bear", "Ox"];
    let ox = creature("Ox", 2, 4);
    let mut t = keep(vec![caverns, bear(), ox], &[hand, hand]);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("may", B));
    t.yes();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("pick", B));
    t.submit(Choice::Object(t.in_hand(B, "Ox")));
    assert_eq!((t.asked().as_str(), t.hand_size(A), t.hand_size(B)), ("priority", 3, 1));
    assert_eq!(t.object("Cave").counters.get("luck"), Some(&1));
}

/// "When each opponent casts their first spell of the game, ..."
#[test]
fn once_for_each_opponent() {
    let later = json!({"later": {
        "when": {"casts_spell": {"who": "any", "what": {"controlled_by": "that_player"}}},
        "do": [{"lose_life": {"amount": 1, "who": "that_player"}}],
    }});
    let ability = json!({"opening_hand": {"do": [{"for_each": {"of": "each_opponent", "do": [later]}}]}});
    let warden = with(creature("Warden", 5, 6), json!({"abilities": [ability]}));
    let free = instant("Free", &[], json!([{"gain_life": {"amount": 5}}]));
    let free = with(free, json!({"cost": "{0}"}));
    let hand: &[&str] = &["Free", "Free"];
    let mut t = keep(vec![warden, free], &[&["Warden", "Free"], hand, hand]);
    t.yes();
    t.cast_and_resolve(A, "Free", &[]);
    t.cast_and_resolve(B, "Free", &[]);
    t.cast_and_resolve(B, "Free", &[]);
    t.cast_and_resolve(C, "Free", &[]);
    assert_eq!((t.life(A), t.life(B), t.life(C)), (25, 29, 24));
}

/// Whoever leaves before the first turn is not asked anymore.
#[test]
fn leaving_before_the_first_turn() {
    let hand: &[&str] = &["Line"];
    let mut t = keep(vec![leyline("Line")], &[hand, hand, hand]);
    t.game.concede(A).unwrap();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("may", B));
    t.no();
    assert_eq!(t.player_to_act(), C);
    t.yes();
    assert_eq!((t.asked().as_str(), t.hand_size(B), t.hand_size(C)), ("priority", 1, 0));
}
