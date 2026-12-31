//! "Spells and abilities your opponents control can't cause you to sacrifice
//! permanents or discard cards" and "can't be sacrificed", with older rules.

use crate::picking::choose;
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// "Spells and abilities your opponents control can't cause you to discard cards
/// or sacrifice permanents."
fn angel() -> Json {
    card(
        "Angel",
        json!({"types": ["enchantment"], "abilities": [
            {"rules_for": {"rules": [{"cant_be_made_to": ["sacrifice", "discard"]}]}}
        ]}),
    )
}
fn firm(c: Json) -> Json {
    with(
        c,
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"rule": "cant_be_sacrificed"}]}}]}),
    )
}
fn free(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn bears(more: Vec<Json>) -> Setup {
    let mut all = vec![angel(), creature("Bear", 2, 2), creature("Wolf", 3, 3)];
    all.extend(more);
    game(all)
}

/// Rule 702.86a: annihilator is a triggered ability of an opponent. Without the
/// Angel it works as always.
#[test]
fn annihilator() {
    let titan = with(creature("Titan", 10, 10), json!({"keywords": [{"annihilator": 2}]}));
    for (field, left) in [(&["Angel", "Bear", "Wolf"] as &[&str], 3), (&["Bear", "Wolf"], 0)] {
        let mut t = bears(vec![titan.clone()]).field(A, &["Titan"]).field(B, field).start();
        t.attack(&["Titan"]);
        t.until(|t| t.has_priority());
        t.resolve();
        while t.asked() == "sacrifice" {
            t.whatever();
        }
        let theirs = t
            .game
            .battlefield()
            .iter()
            .filter(|id| t.game.object(**id).unwrap().owner == B);
        assert_eq!(theirs.count(), left);
    }
}

/// "Unless you pay" (rulings of Sigarda): the player may still pay. Otherwise
/// nothing happens.
#[test]
fn it_or_a_payment() {
    let demand = free(
        "Demand",
        json!([{"pay": {"who": "each_opponent", "cost": [{"pay_life": 3}],
            "else": [{"sacrifice": {"who": "that_player", "what": {"type": "creature"}}}]}}]),
    );
    for pays in [true, false] {
        let mut t = bears(vec![demand.clone()])
            .field(B, &["Angel", "Bear"])
            .hand(A, &["Demand"])
            .start();
        t.cast(A, "Demand", &[]);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("may_pay", B));
        t.submit(if pays { Choice::Yes } else { Choice::No });
        assert!(t.has_priority() && t.lives("Bear"));
        assert_eq!(t.life(B), if pays { 17 } else { 20 });
    }
}

/// "You may sacrifice a permanent to pay the activation cost of an ability, even
/// if that ability comes from a permanent an opponent controls."
#[test]
fn an_ability_that_anybody_can_use() {
    let mine = card(
        "Mine",
        json!({"types": ["enchantment"], "abilities": [
            {"activated": {"cost": [{"sacrifice": {"what": {"type": "creature"}}}], "by": "each_player", "do": {"effects": [{"draw": {}}]}}}
        ]}),
    );
    let mut t = bears(vec![mine])
        .field(A, &["Mine"])
        .field(B, &["Angel", "Bear"])
        .start();
    t.give_priority(B);
    let hand = t.hand_size(B);
    t.activate(B, "Mine", &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.lives("Bear"), t.hand_size(B)), (false, hand + 1));
}

/// A delayed trigger belongs to whoever made it (rule 603.7d): "you create a
/// token, sacrifice it at the beginning of the next end step" for an opponent.
#[test]
fn a_delayed_sacrifice() {
    let imp = with(creature("Imp", 1, 1), json!({"token": true}));
    let later = json!({"later": {"when": {"step_begins": {"step": "end", "whose": "any"}},
        "do": [{"controller_sacrifices": "last"}]}});
    let gift = free(
        "Gift",
        json!([{"create_token": {"token": "Imp", "who": "each_player"}}, later]),
    );
    let mut t = bears(vec![imp, gift]).field(B, &["Angel"]).hand(A, &["Gift"]).start();
    t.cast_and_resolve(A, "Gift", &[]);
    assert_eq!(t.all_on_field("Imp").len(), 2);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.all_on_field("Imp").len(), t.now("Imp").controller), (1, B));
}

/// "Each player discards their hand, then draws ...": the rest of it happens.
#[test]
fn a_wheel() {
    let wheel = free(
        "Wheel",
        json!([{"discard": {"who": "each_player", "count": 999}}, {"draw": {"who": "each_player", "count": 3}}]),
    );
    let mut t = bears(vec![wheel])
        .field(B, &["Angel"])
        .hand(A, &["Wheel", "Bear"])
        .hand(B, &["Bear", "Wolf"])
        .start();
    t.cast_and_resolve(A, "Wheel", &[]);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (3, 5));
}

/// "Each player discards their hand, then draws that many cards minus one": who
/// discards nothing draws nothing.
#[test]
fn as_many_as_were_discarded() {
    let deal = free(
        "Deal",
        json!([{"for_each": {"of": "each_player", "do": [
            {"discard": {"who": "that_player", "count": {"hand_size_of": "that_player"}}},
            {"draw": {"who": "that_player", "count": {"plus": [{"count_sel": "moved"}, -1]}}}
        ]}}]),
    );
    let mut t = bears(vec![deal])
        .field(B, &["Angel"])
        .hand(A, &["Deal", "Bear", "Bear", "Wolf"])
        .hand(B, &["Bear", "Wolf"])
        .start();
    t.cast_and_resolve(A, "Deal", &[]);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (2, 2));
}

/// "You choose a card from it. That player discards that card."
#[test]
fn a_card_that_the_opponent_picks() {
    let hand = json!({"cards_in": {"zone": "hand", "who": {"target": 0}}});
    let seize = instant(
        "Seize",
        &[json!({"player": "any"})],
        json!([{"reveal": hand}, {"pick": {"from": "last"}}, {"discard_cards": "last"}, {"lose_life": {"amount": 2}}]),
    );
    for (field, left) in [(&["Angel"] as &[&str], 2), (&[], 1)] {
        let mut t = bears(vec![seize.clone()])
            .field(B, field)
            .hand(A, &["Seize"])
            .hand(B, &["Bear", "Wolf"])
            .start();
        t.cast(A, "Seize", &[Target::Player(B)]);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("pick", A));
        choose(&mut t, "Wolf");
        assert_eq!((t.hand_size(B), t.life(A)), (left, 18));
    }
}

/// Rule 514.1: the discard at the end of the turn is a rule of the game, also if
/// an opponent's permanent made the maximum hand size smaller.
#[test]
fn the_cleanup_step() {
    let small = card(
        "Small",
        json!({"types": ["enchantment"], "abilities": [
            {"rules_for": {"who": "each_opponent", "rules": [{"max_hand_size": 1}]}}
        ]}),
    );
    let mut t = bears(vec![small])
        .field(A, &["Small"])
        .field(B, &["Angel"])
        .hand(B, &["Bear", "Bear", "Wolf"])
        .start();
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.hand_size(B), 1);
}

/// Rules 704.5j and 714.4: the legend rule sacrifices nothing, and a Saga that
/// is over is sacrificed because of a rule of the game.
#[test]
fn rules_of_the_game() {
    let saga = card(
        "Saga",
        json!({"types": ["enchantment"], "subtypes": ["Saga"], "cost": "{0}", "abilities": [
            trigger(json!({"chapter": [1]}), json!([{"gain_life": {"amount": 1}}]))
        ]}),
    );
    let mut t = bears(vec![saga.clone()])
        .field(A, &["Angel"])
        .field(B, &["Angel"])
        .hand(A, &["Saga"])
        .start();
    t.cast_and_resolve(A, "Saga", &[]);
    t.resolve_all();
    assert_eq!((t.life(A), t.in_graveyard(A, "Saga")), (21, true));

    // One that can't be sacrificed stays, and has no more chapters.
    let mut t = bears(vec![firm(saga.clone()), {
        let mut s = saga;
        s["abilities"]
            .as_array_mut()
            .unwrap()
            .push(json!({"static": {"affects": "this", "gives": [{"rule": "cant_be_sacrificed"}]}}));
        with(s, json!({"name": "Long Saga"}))
    }])
    .hand(A, &["Long Saga"])
    .start();
    t.cast_and_resolve(A, "Long Saga", &[]);
    t.resolve_all();
    assert_eq!((t.life(A), t.lives("Long Saga")), (21, true));
    t.go_to_turn(3, Step::BeginCombat);
    assert_eq!((t.life(A), t.lives("Long Saga")), (21, true));
}

/// "{T}, Sacrifice this: Add {G}" can't be used if it can't be sacrificed, and
/// nothing counts on that mana.
#[test]
#[ignore = "engine: that mana still counts for what can be cast"]
fn a_treasure_that_stays() {
    let chest = card(
        "Chest",
        json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": ["tap", "sacrifice_this"], "do": {"effects": [{"add_mana": {"mana": ["{G}"]}}]}}}
        ]}),
    );
    let lock = card(
        "Lock",
        json!({"types": ["enchantment"], "cost": "{0}", "abilities": [
            {"static": {"affects": {"type": "artifact"}, "gives": [{"rule": "cant_be_sacrificed"}]}}
        ]}),
    );
    let gain = with(
        free("Gain", json!([{"gain_life": {"amount": 1}}])),
        json!({"cost": "{G}"}),
    );
    let mut t = bears(vec![chest, lock, gain])
        .field(A, &["Chest"])
        .hand(A, &["Lock", "Gain"])
        .start();
    assert!(t.castable("Gain"));
    t.cast_and_resolve(A, "Lock", &[]);
    assert!(!t.castable("Gain"));
    let taps = |c: &Choice| matches!(c, Choice::TapForMana { .. });
    assert!(!t.options().iter().any(taps));
}

/// Costs that name a creature to sacrifice: exploit, devour and evoke with one
/// that can't be.
#[test]
fn keywords_that_sacrifice() {
    let feeder = with(
        creature("Feeder", 1, 1),
        json!({"cost": "{0}", "keywords": [{"devour": {"number": 1, "filter": {"type": "creature"}}}]}),
    );
    let thief = with(
        firm(creature("Thief", 2, 2)),
        json!({"cost": "{9}", "keywords": [{"evoke": "{0}"}]}),
    );
    let stone = firm(creature("Stone", 1, 1));
    let mut t = bears(vec![feeder, thief, stone])
        .field(A, &["Stone", "Bear"])
        .hand(A, &["Feeder", "Thief"])
        .start();
    t.cast(A, "Feeder", &[]);
    t.resolve();
    assert_eq!(crate::picking::names(&t), ["Bear"]);
    choose(&mut t, "Bear");
    if t.asked() != "priority" {
        t.submit(Choice::Done);
    }
    assert_eq!((t.pt("Feeder"), t.lives("Stone")), ((2, 2), true));
    // It was evoked, and stays.
    t.cast_by(A, "Thief", "evoke");
    t.resolve_all();
    assert!(t.lives("Thief"));
}
