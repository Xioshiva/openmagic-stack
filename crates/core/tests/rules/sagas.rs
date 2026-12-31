//! Sagas (rule 714).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// Gains 1, 10 and 100 life.
fn saga() -> Json {
    let chapter = |n: u32, life: u32| trigger(json!({"chapter": [n]}), json!([{"gain_life": {"amount": life}}]));
    card(
        "Tale",
        json!({
            "types": ["enchantment"], "subtypes": ["Saga"],
            "abilities": [chapter(1, 1), chapter(2, 10), chapter(3, 100)],
        }),
    )
}

fn lore(t: &Table) -> u32 {
    let counters = &t.object("Tale").counters;
    counters.get(counters::LORE).copied().unwrap_or(0)
}

/// Rules 715.3, 715.4: one chapter as it enters and one at each of its
/// controller's main phases. It is sacrificed once the last one is told.
#[test]
fn telling_a_saga() {
    let mourner = watcher("Mourner", json!({"sacrifices": {"who": "you", "what": "any"}}));
    let mut t = game(vec![saga(), mourner])
        .hand(A, &["Tale"])
        .field(A, &["Mourner"])
        .start();
    t.cast(A, "Tale", &[]);
    t.resolve();
    assert_eq!((lore(&t), t.game.stack().len()), (1, 1));
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(lore(&t), 1, "not in the other player's turn");
    t.go_to_turn(3, Step::Draw);
    assert_eq!(lore(&t), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!((lore(&t), t.game.stack().len()), (2, 1));
    t.resolve_all();
    assert_eq!(t.life(A), 31);
    t.go_to_turn(5, Step::PrecombatMain);
    assert_eq!(lore(&t), 3);
    assert!(t.lives("Tale"), "its last chapter is on the stack");
    t.resolve();
    assert!(t.in_graveyard(A, "Tale"));
    t.resolve_all();
    assert_eq!(t.life(A), 132, "with the trigger for the sacrifice");
}

/// Rules 715.2c, 614.16: with two counters at once two chapters trigger.
#[test]
fn two_chapters_at_once() {
    let double = card(
        "Double",
        json!({"types": ["enchantment"], "abilities": [{"change_counters": {"on": "any", "times": 2}}]}),
    );
    let mut t = game(vec![saga(), double])
        .field(A, &["Double"])
        .hand(A, &["Tale"])
        .start();
    t.cast(A, "Tale", &[]);
    t.resolve_all();
    assert_eq!((lore(&t), t.life(A)), (2, 31));
}

/// Rule 715.4: a Saga without chapters stays. A last chapter that is countered
/// is over too.
#[test]
fn sagas_that_lose_their_story() {
    let hush = instant(
        "Hush",
        &[json!({"permanent": "any"})],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "lore", "count": 5}},
               {"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"]}}]),
    );
    let stifle = instant(
        "Stifle",
        &[json!({"ability": "any"})],
        json!([{"counter": {"target": 0}}]),
    );
    let more = instant(
        "More",
        &[json!({"permanent": "any"})],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "lore", "count": 1}}]),
    );
    let mut t = game(vec![saga(), hush, stifle, more])
        .hand(A, &["Tale", "Hush", "More", "More", "Stifle"])
        .start();
    t.cast_and_resolve(A, "Tale", &[]);
    let tale = t.target("Tale");
    t.cast_and_resolve(A, "More", &[tale]);
    t.cast(A, "More", &[tale]);
    t.resolve();
    let last = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Stifle", &[last]);
    t.resolve();
    assert!(t.in_graveyard(A, "Tale"));
    assert_eq!(t.life(A), 31);
}

/// Rule 715.4: chapters that are gone do not end it.
#[test]
fn a_saga_without_chapters() {
    let hush = instant(
        "Hush",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"]}},
               {"put_counters": {"on": {"target": 0}, "kind": "lore", "count": 5}}]),
    );
    let mut t = game(vec![saga(), hush]).hand(A, &["Tale", "Hush"]).start();
    t.cast_and_resolve(A, "Tale", &[]);
    let tale = t.target("Tale");
    t.cast_and_resolve(A, "Hush", &[tale]);
    assert!(t.lives("Tale"));
    assert_eq!((lore(&t), t.life(A)), (6, 21));
}
