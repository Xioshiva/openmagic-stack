//! Crew and saddle (rules 702.122, 702.171).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn cart(crew: u32) -> Json {
    card(
        "Cart",
        json!({"types": ["artifact"], "subtypes": ["Vehicle"], "power": 5, "toughness": 5, "keywords": [{"crew": crew}]}),
    )
}

/// Rules 702.122a, 301.7: creatures with enough power make it a creature for a
/// turn. Creatures that just arrived can help, and more than needed can.
#[test]
fn crewing() {
    let mut t = game(vec![
        cart(3),
        creature("One", 1, 1),
        creature("Two", 2, 2),
        creature("Four", 4, 4),
    ])
    .field(A, &["Cart", "One", "Two"])
    .hand(A, &["Four"])
    .start();
    assert!(!t.now("Cart").is_creature());
    assert_eq!(t.now("Cart").power, Some(5));
    t.cast_and_resolve(A, "Four", &[]);
    t.activate(A, "Cart", &[]);
    assert_eq!(t.asked(), "pay_with");
    assert_eq!(t.options().len(), 3);
    let one = Choice::Object(t.on_field("One"));
    t.submit(one);
    assert!(!t.options().contains(&Choice::Done), "1 is not enough");
    let four = Choice::Object(t.on_field("Four"));
    t.submit(four);
    assert_eq!(t.options().len(), 2, "the last one or done");
    t.submit(Choice::Done);
    t.resolve();
    let c = t.now("Cart");
    assert!(c.is_creature() && c.is(CardType::Artifact) && c.is_a("Vehicle"));
    t.attack(&["Cart"]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.life(B), 15);
    assert!(!t.now("Cart").is_creature());
}

/// Rule 702.122a: without enough power among untapped creatures it cannot be
/// crewed. The vehicle does not count for itself.
#[test]
fn too_little_power() {
    let t = game(vec![cart(4), creature("One", 1, 1), creature("Two", 2, 2)])
        .field(A, &["Cart", "One", "Two"])
        .start();
    assert!(t.activations("Cart").is_empty());
    let mut t = game(vec![cart(2), creature("Two", 2, 2)])
        .field(A, &["Cart", "Two"])
        .start();
    t.activate(A, "Cart", &[]);
    t.whatever();
    t.resolve();
    assert!(t.now("Cart").is_creature());
    assert!(t.activations("Cart").is_empty(), "nobody else is left");
}

/// Rule 702.171: saddling works like crewing, but only as a sorcery, and other
/// abilities ask for it.
#[test]
fn saddling() {
    let mount = with(
        creature("Mount", 3, 3),
        json!({
            "keywords": [{"saddle": 1}],
            "abilities": [{"triggered": {
                "when": {"attacks": "this"},
                "while": {"matches": ["this", {"marked": "saddled"}]},
                "do": {"effects": [{"gain_life": {"amount": 1}}]},
            }}],
        }),
    );
    let cards = || vec![mount.clone(), creature("One", 1, 1)];
    let mut t = game(cards()).field(A, &["Mount", "One"]).start();
    t.activate(A, "Mount", &[]);
    t.whatever();
    t.resolve();
    assert!(t.now("Mount").marks.contains("saddled"));
    t.attack(&["Mount"]);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.now("Mount").marks.is_empty());
    let mut t = game(cards()).field(A, &["Mount", "One"]).start();
    t.to(Step::BeginCombat);
    assert!(t.activations("Mount").is_empty());
    t.attack(&["Mount"]);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
}
