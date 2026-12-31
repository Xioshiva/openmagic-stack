//! Triggered abilities, and replacing a death.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// Gains its controller 1 life whenever another creature dies.
fn mourner(name: &str) -> Json {
    with(
        creature(name, 1, 1),
        json!({"abilities": [trigger(
            json!({"dies": {"all": ["other", {"type": "creature"}]}}),
            json!([{"gain_life": {"amount": 1}}]),
        )]}),
    )
}

fn kill() -> Json {
    instant(
        "Kill",
        &[json!({"permanent": "any"})],
        json!([{"destroy": {"target": 0}}]),
    )
}

/// R1, rule 603.3b: the active player's triggers go on the stack first, so the
/// other player's resolve first.
#[test]
fn triggers_are_stacked_in_apnap_order() {
    let clock = card(
        "Clock",
        json!({"types": ["artifact"], "abilities": [trigger(
            json!({"step_begins": {"step": "upkeep", "whose": "any"}}),
            json!([{"gain_life": {"amount": 1}}]),
        )]}),
    );
    let mut t = game(vec![clock]).field(A, &["Clock"]).field(B, &["Clock"]).start();
    for (turn, order) in [(2, [B, A]), (3, [A, B])] {
        t.go_to_turn(turn, Step::Upkeep);
        let stacked: Vec<PlayerId> = t.game.stack().iter().map(|i| i.controller).collect();
        assert_eq!(stacked, order, "bottom to top, turn {turn}");
    }
    let (a, b) = (t.life(A), t.life(B));
    t.resolve();
    assert_eq!((t.life(A), t.life(B)), (a, b + 1));
}

/// R2, rule 603.10a: creatures that die together see each other die.
#[test]
fn simultaneous_deaths_see_each_other() {
    let wrath = instant("Wrath", &[], json!([{"destroy": {"each": {"type": "creature"}}}]));
    let mut t = game(vec![mourner("Mourner"), mourner("Weeper"), wrath])
        .field(A, &["Mourner", "Weeper"])
        .hand(A, &["Wrath"])
        .start();
    t.cast_and_resolve(A, "Wrath", &[]);
    assert_eq!(t.life(A), 22);
}

/// R3, rule 603.4: an "if" right after the trigger is checked again on resolution.
#[test]
fn intervening_if_is_checked_twice() {
    let scholar = with(
        creature("Scholar", 1, 1),
        json!({"abilities": [{"triggered": {
            "when": {"enters": "this"},
            "if": {"at_least": [{"count": {"type": "artifact"}}, 1]},
            "do": {"effects": [{"gain_life": {"amount": 1}}]}
        }}]}),
    );
    let trinket = card("Trinket", json!({"types": ["artifact"]}));
    for (respond, life) in [(false, 21), (true, 20)] {
        let mut t = game(vec![scholar.clone(), trinket.clone(), kill()])
            .field(A, &["Trinket"])
            .hand(A, &["Scholar"])
            .hand(B, &["Kill"])
            .start();
        t.cast(A, "Scholar", &[]);
        t.resolve();
        assert_eq!(t.game.stack().len(), 1, "it triggered");
        if respond {
            t.cast(B, "Kill", &[t.target("Trinket")]);
        }
        t.resolve_all();
        assert_eq!(t.life(A), life);
    }
    // False from the start: it does not even trigger.
    let mut t = game(vec![scholar]).hand(A, &["Scholar"]).start();
    t.cast(A, "Scholar", &[]);
    t.resolve();
    assert!(t.game.stack().is_empty());
}

/// R6, rule 111.7: a token does die, and then it is gone.
#[test]
fn token_dies_and_ceases_to_exist() {
    let imp = with(creature("Imp", 1, 1), json!({"token": true, "cost": null}));
    let summon = instant("Summon", &[], json!([{"create_token": {"token": "Imp"}}]));
    let mut t = game(vec![mourner("Mourner"), imp, summon, kill()])
        .field(A, &["Mourner"])
        .hand(A, &["Summon", "Kill"])
        .start();
    t.cast_and_resolve(A, "Summon", &[]);
    let imp = t.on_field("Imp");
    t.cast_and_resolve(A, "Kill", &[Target::Object(imp)]);
    assert_eq!(t.life(A), 21);
    assert!(!t.lives("Imp") && !t.in_graveyard(A, "Imp"));
    assert_eq!(t.game.object(imp), None);
}

/// R8, rules 603.2g and 614.6: a creature that is exiled instead never died.
#[test]
fn exile_instead_of_dying_does_not_trigger() {
    let void = card(
        "Void",
        json!({"types": ["enchantment"], "abilities": [{"exile_instead_of_dying": {"type": "creature"}}]}),
    );
    let mut t = game(vec![mourner("Mourner"), creature("Bear", 2, 2), void, kill()])
        .field(A, &["Mourner", "Void"])
        .field(B, &["Bear"])
        .hand(A, &["Kill"])
        .start();
    t.cast_and_resolve(A, "Kill", &[t.target("Bear")]);
    assert!(t.in_exile("Bear"));
    assert!(!t.in_graveyard(B, "Bear"));
    assert_eq!(t.life(A), 20);
}

/// R7, rules 120.8 and 614.7a: 0 damage is not dealt at all, so an effect that
/// adds 1 has nothing to change.
#[test]
fn zero_damage_cannot_be_increased() {
    let adder = card(
        "Adder",
        json!({"types": ["enchantment"], "abilities": [{"change_damage": {"to": "anything", "plus": 1}}]}),
    );
    for (amount, life) in [(0, 20), (1, 18)] {
        let zap = instant(
            "Zap",
            &[json!("any_target")],
            json!([{"damage": {"amount": amount, "to": {"target": 0}}}]),
        );
        let mut t = game(vec![adder.clone(), zap])
            .field(A, &["Adder"])
            .hand(A, &["Zap"])
            .start();
        t.cast_and_resolve(A, "Zap", &[Target::Player(B)]);
        assert_eq!(t.life(B), life);
    }
}
