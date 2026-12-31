//! Turn structure and priority.

use crate::table::*;
use rules_core::*;
use serde_json::json;

fn gain(n: i32) -> serde_json::Value {
    instant("Gain", &[], json!([{"gain_life": {"amount": n}}]))
}

/// T1, rule 103.8a: in a two-player game the starting player skips the first draw.
#[test]
fn starting_player_does_not_draw_on_turn_one() {
    let mut t = game_from_the_start();
    t.go_to_turn(1, Step::PrecombatMain);
    assert_eq!(t.hand_size(A), 7);
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.hand_size(B), 8);
}

/// T2, rule 500.5: unspent mana is lost as a step or phase ends.
#[test]
fn mana_empties_between_steps() {
    let mut t = game(vec![mana_rock("Red Rock", "{R}")]).field(A, &["Red Rock"]).start();
    let tap = t.options().iter().find(|c| matches!(c, Choice::TapForMana { .. }));
    t.submit(tap.expect("the rock can be tapped").clone());
    assert_eq!(t.game.player(A).mana.total(), 1);
    t.to(Step::BeginCombat);
    assert_eq!(t.game.player(A).mana.total(), 0);
}

/// T3, rules 117.3b and 500.2: after the last thing on the stack resolves, the
/// step goes on and the active player gets priority.
#[test]
fn active_player_gets_priority_after_a_resolution() {
    let mut t = game(vec![gain(1)]).hand(B, &["Gain"]).start();
    t.cast(B, "Gain", &[]);
    t.resolve();
    assert!(t.game.stack().is_empty());
    assert_eq!(t.game.step(), Step::PrecombatMain);
    assert_eq!((t.kind(), t.player_to_act()), (&DecisionKind::Priority, A));
}

/// T4, rule 117.3c: whoever casts a spell gets priority again first.
#[test]
fn caster_keeps_priority() {
    for p in [A, B] {
        let mut t = game(vec![gain(1)]).hand(p, &["Gain"]).start();
        t.cast(p, "Gain", &[]);
        assert_eq!(t.game.stack().len(), 1);
        assert_eq!((t.kind(), t.player_to_act()), (&DecisionKind::Priority, p));
    }
}

/// T5, rules 514.1 and 514.3: discard down to seven, and nobody gets priority.
#[test]
fn cleanup_discards_without_priority() {
    let mut t = game(vec![]).hand(A, &["Pebble"; 9]).start();
    t.until(|t| *t.kind() == DecisionKind::Discard);
    assert_eq!((t.game.step(), t.player_to_act()), (Step::Cleanup, A));
    for _ in 0..2 {
        assert_eq!(*t.kind(), DecisionKind::Discard);
        t.submit(t.options()[0].clone());
    }
    assert_eq!(t.hand_size(A), 7);
    assert_eq!((t.game.turn(), t.game.step()), (2, Step::Upkeep));
}

/// T6, rule 514.3a: a trigger during cleanup is stacked, players get priority,
/// and another cleanup step follows.
#[test]
fn trigger_in_cleanup_gives_priority_and_another_cleanup() {
    let ledger = card(
        "Ledger",
        json!({"types": ["enchantment"], "abilities": [trigger(json!({"discards": "you"}), json!([{"gain_life": {"amount": 1}}]))]}),
    );
    let mut t = game(vec![ledger]).field(A, &["Ledger"]).hand(A, &["Pebble"; 8]).start();
    t.until(|t| *t.kind() == DecisionKind::Discard);
    t.submit(t.options()[0].clone());
    assert_eq!((t.kind(), t.player_to_act()), (&DecisionKind::Priority, A));
    assert_eq!((t.game.step(), t.game.stack().len()), (Step::Cleanup, 1));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.life(A), 21);
    assert_eq!(t.steps().iter().filter(|s| **s == Step::Cleanup).count(), 2);
}

/// T7, rule 513.2: something that arrives during the end step has missed this
/// turn's "at the beginning of the end step".
#[test]
fn end_step_does_not_back_up_for_new_permanents() {
    let bell = with(
        creature("Bell", 1, 1),
        json!({"keywords": ["flash"], "abilities": [
            trigger(json!({"step_begins": {"step": "end", "whose": "any"}}), json!([{"gain_life": {"amount": 1}}]))
        ]}),
    );
    let mut t = game(vec![bell]).hand(A, &["Bell"]).start();
    t.to(Step::End);
    t.cast_and_resolve(A, "Bell", &[]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.life(A), 20);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.life(A), 21);
}

/// T7b, rule 513.2: the same for "at the beginning of the next end step" made
/// during an end step.
#[test]
fn end_step_does_not_back_up_for_delayed_triggers() {
    let promise = instant(
        "Promise",
        &[],
        json!([{"later": {
            "when": {"step_begins": {"step": "end", "whose": "any"}},
            "do": [{"gain_life": {"amount": 1}}]
        }}]),
    );
    let mut t = game(vec![promise]).hand(A, &["Promise"]).start();
    t.to(Step::End);
    t.cast_and_resolve(A, "Promise", &[]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.life(A), 20);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.life(A), 21);
    t.go_to_turn(5, Step::Upkeep);
    assert_eq!(t.life(A), 21, "it only happens once");
}

/// T8, rule 508.8: without attackers there are no blockers or damage steps.
#[test]
fn no_attack_skips_blocks_and_damage() {
    let mut t = game(vec![creature("Bear", 2, 2)]).field(A, &["Bear"]).start();
    t.to(Step::PostcombatMain);
    use Step::*;
    assert_eq!(t.steps(), [BeginCombat, DeclareAttackers, EndCombat, PostcombatMain]);
}

/// T8b, rule 508.8: only the declaration counts. If the attacker dies before
/// blocks, the declare blockers step still happens.
#[test]
#[ignore = "engine: rule 508.8, end_step looks at who is attacking now"]
fn blockers_step_happens_after_the_only_attacker_died() {
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![creature("Bear", 2, 2), kill])
        .field(A, &["Bear"])
        .hand(B, &["Kill"])
        .start();
    t.attack(&["Bear"]);
    t.cast_and_resolve(B, "Kill", &[t.target("Bear")]);
    t.to(Step::PostcombatMain);
    assert!(t.steps().contains(&Step::DeclareBlockers), "{:?}", t.steps());
}

/// T9, rule 305.2: one land per turn.
#[test]
fn second_land_is_not_allowed() {
    let mut t = game(vec![]).hand(A, &["Pebble", "Pebble"]).start();
    let land = |t: &Table| t.options().iter().find(|c| matches!(c, Choice::PlayLand(_))).cloned();
    t.submit(land(&t).expect("the first land is fine"));
    assert_eq!(land(&t), None);
}
