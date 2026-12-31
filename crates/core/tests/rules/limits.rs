//! Limits that begin later or hold only sometimes, names that effects give, and
//! what a trigger about damage knows (rules 101.2, 500.11, 603.2, 612.8).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn free(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
/// "Each opponent can't cast instants during that player's next turn."
fn hush() -> Json {
    free(
        "Hush",
        json!([{"for_each": {"of": "each_opponent", "do": [
            {"rules_for": {"who": "that_player", "rules": [{"cant_cast": {"what": {"type": "instant"}}}], "until": {"next_turn_of": "that_player"}}}]}}]),
    )
}

/// Each of them in their own next turn, and not before or after it.
#[test]
fn the_next_turn_of_each_player() {
    let zap = || free("Zap", json!([{"gain_life": {"amount": 1}}]));
    let mut t = game(vec![hush(), zap()])
        .players(3)
        .hand(A, &["Hush"])
        .hand(B, &["Zap"])
        .hand(C, &["Zap"])
        .start();
    t.cast_and_resolve(A, "Hush", &[]);
    let can = |t: &mut Table, p: PlayerId| {
        t.give_priority(p);
        t.castable("Zap")
    };
    assert!(can(&mut t, B));
    for (turn, b, c) in [(2, false, true), (3, true, false), (4, true, true), (5, true, true)] {
        t.go_to_turn(turn, Step::Upkeep);
        assert_eq!((can(&mut t, B), turn), (b, turn));
        t.go_to_turn(turn, Step::Draw);
        assert_eq!((can(&mut t, C), turn), (c, turn));
    }
}

/// In your own turn, "your next turn" is another one.
#[test]
fn not_this_turn() {
    let calm = free(
        "Calm",
        json!([{"rules_for": {"who": "you", "rules": ["cant_play_lands"], "until": {"next_turn_of": "you"}}}]),
    );
    let hill = card("Hill", json!({"types": ["land"]}));
    let mut t = game(vec![calm, hill])
        .hand(A, &["Calm", "Hill", "Hill", "Hill"])
        .start();
    let can = |t: &Table| t.options().iter().any(|c| matches!(c, Choice::PlayLand(_)));
    t.cast_and_resolve(A, "Calm", &[]);
    assert!(can(&t));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!can(&t));
    t.go_to_turn(5, Step::PrecombatMain);
    assert!(can(&t));
}

/// "If you control a creature, this spell can't be countered."
#[test]
fn it_cant_be_countered_if() {
    let sure = card(
        "Sure Thing",
        json!({"types": ["instant"], "spell": {"effects": [{"gain_life": {"amount": 5}}]}, "abilities": [
            {"static": {"affects": "this", "gives": [{"rule": "cant_be_countered"}], "if": {"at_least": [{"count": {"all": [{"type": "creature"}, {"controller": "you"}]}}, 1]}}}]}),
    );
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    for (field, life) in [(&["Bear"][..], 25), (&[], 20)] {
        let mut t = game(vec![creature("Bear", 2, 2), sure.clone(), no.clone()])
            .field(A, field)
            .hand(A, &["Sure Thing"])
            .hand(B, &["No"])
            .start();
        t.cast(A, "Sure Thing", &[]);
        let spell = Target::Object(t.game.stack()[0].id);
        t.cast(B, "No", &[spell]);
        t.resolve_all();
        assert_eq!(t.life(A), life);
    }
}

/// An effect that names something takes its other name away (rule 612.8).
#[test]
fn another_name() {
    let badge = card(
        "Badge",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"},
            "abilities": [{"static": {"affects": "host", "gives": [{"set_name": "Somebody"}]}}]}),
    );
    let honor = enchantment(
        "Honor",
        json!([{"static": {"affects": {"named": "Somebody"}, "gives": [{"add_pt": [1, 1]}]}}]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), badge, honor])
        .field(A, &["Bear", "Honor"])
        .hand(A, &["Badge"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Badge", &[bear]);
    assert!(!t.lives("Bear"));
    assert_eq!(t.pt("Somebody"), (3, 3));
}

/// Who or what was dealt the damage gets more of it.
#[test]
fn more_for_the_same() {
    let more = enchantment(
        "More",
        json!([trigger(
            json!({"deals_damage": {"source": {"all": ["other", {"controller": "you"}]}, "to": "anything", "at_least": 1, "at_most": 1}}),
            json!([{"damage": {"amount": 2, "to": "damaged"}}])
        )]),
    );
    let ping = instant(
        "Ping",
        &[json!("any_target")],
        json!([{"damage": {"amount": 1, "to": {"target": 0}}}]),
    );
    let mut t = game(vec![creature("Wall", 0, 9), more, ping])
        .field(A, &["More"])
        .field(B, &["Wall"])
        .hand(A, &["Ping", "Ping"])
        .start();
    t.cast_and_resolve(A, "Ping", &[Target::Player(B)]);
    t.resolve_all();
    let wall = t.target("Wall");
    t.cast_and_resolve(A, "Ping", &[wall]);
    t.resolve_all();
    assert_eq!((t.life(B), t.object("Wall").damage), (17, 3));
}

/// A combat phase and a main phase after the second main phase, also if that
/// one is already there.
#[test]
fn a_combat_phase_after_the_second_main_phase() {
    let again = || free("Again", json!([{"extra_combat": {"after_second_main": true}}]));
    for late in [false, true] {
        let mut t = game(vec![again()]).hand(A, &["Again"]).start();
        if late {
            t.to(Step::PostcombatMain);
        }
        t.cast_and_resolve(A, "Again", &[]);
        t.go_to_turn(2, Step::Upkeep);
        let of = |s: Step| t.steps().iter().filter(|x| **x == s).count();
        // The step in which the test began isn't among them.
        assert_eq!((of(Step::PostcombatMain), of(Step::BeginCombat)), (2, 2), "{late}");
    }
}
