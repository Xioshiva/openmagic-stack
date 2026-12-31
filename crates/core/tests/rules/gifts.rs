//! Gifts: an opponent who is promised something as the spell is cast
//! (rule 702.174), and targets that depend on it.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gift() -> Json {
    json!([{"name": "gift", "cost": ["promise_opponent"]}])
}
/// What the opponent gets first: a card.
fn given() -> Json {
    json!({"if": {"is": {"paid": "gift"}, "then": [{"draw": {"who": "promised"}}, {"does": {"who": "you", "word": "gives a gift"}}]}})
}
/// "Gift a card. Return target creature to its owner's hand. If the gift was
/// promised, instead return target nonland permanent to its owner's hand."
fn flood() -> Json {
    let count = |yes: u32, no: u32| json!({"if": {"is": {"paid": "gift"}, "then": yes, "else": no}});
    let one = |what: Json, yes, no| json!({"what": {"permanent": what}, "min": count(yes, no), "max": count(yes, no)});
    let targets = json!([
        one(json!({"type": "creature"}), 0, 1),
        one(json!({"not": {"type": "land"}}), 1, 0)
    ]);
    let back = |n: u32| json!([{"return_to_hand": {"target": n}}]);
    let effects = json!([given(), {"if": {"is": {"paid": "gift"}, "then": back(1), "else": back(0)}}]);
    card(
        "Flood",
        json!({"types": ["instant"], "optional_costs": gift(), "spell": {"targets": targets, "effects": effects}}),
    )
}
fn things() -> Vec<Json> {
    let when = json!({"does": {"who": "you", "word": "gives a gift"}});
    vec![
        flood(),
        creature("Bear", 2, 2),
        card("Cup", json!({"types": ["artifact"]})),
        watcher("Joy", when),
        instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}])),
    ]
}
fn begin(t: &mut Table, name: &str) {
    let id = t.in_hand(A, name);
    t.submit(Choice::Cast(id));
}
fn targets(t: &Table) -> Vec<String> {
    let name = |c: &Choice| match c {
        Choice::Target(Target::Object(id)) => t.game.name(*id).to_string(),
        c => format!("{c:?}"),
    };
    let mut all: Vec<String> = t.options().iter().map(name).collect();
    all.sort();
    all
}

/// The promise is made before targets are chosen, so it can change them, and the
/// opponent gets the gift before anything else happens.
#[test]
fn a_promise_changes_the_targets() {
    let start = || {
        game(things())
            .players(3)
            .field(B, &["Bear", "Cup"])
            .hand(A, &["Flood"])
            .start()
    };
    let mut t = start();
    begin(&mut t, "Flood");
    t.no();
    assert_eq!(targets(&t), ["Bear"]);
    t.submit(Choice::Target(t.target("Bear")));
    t.resolve_all();
    assert!(t.holds(B, "Bear"));
    assert_eq!((t.hand_size(B), t.hand_size(C)), (1, 0));

    let mut t = start();
    begin(&mut t, "Flood");
    t.yes();
    assert_eq!(targets(&t), ["Bear", "Cup"]);
    t.submit(Choice::Target(t.target("Cup")));
    assert_eq!(t.options(), [B, C].map(Choice::Player));
    t.submit(Choice::Player(C));
    t.resolve_all();
    assert!(t.holds(B, "Cup") && t.lives("Bear"));
    assert_eq!((t.hand_size(B), t.hand_size(C)), (1, 1));
}

/// With the only fitting target for the promise, it can be cast in no other way.
#[test]
fn only_possible_with_a_promise() {
    let mut t = game(things()).field(B, &["Cup"]).hand(A, &["Flood"]).start();
    begin(&mut t, "Flood");
    assert!(!t.options().contains(&Choice::No));
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    t.resolve_all();
    assert!(t.holds(B, "Cup"));
    assert_eq!(t.hand_size(B), 2);
}

/// Nobody gets anything from a spell that is countered, and "whenever you give a
/// gift" is only about gifts that are given (rule 702.174).
#[test]
fn a_gift_that_is_not_given() {
    let start = || {
        let mut t = game(things())
            .field(A, &["Joy"])
            .field(B, &["Bear"])
            .hand(A, &["Flood"])
            .hand(B, &["No"])
            .start();
        begin(&mut t, "Flood");
        t.yes();
        t.submit(Choice::Target(t.target("Bear")));
        while !t.has_priority() {
            t.submit(t.options()[0].clone());
        }
        t
    };
    let mut t = start();
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(B)), (21, 3));

    let mut t = start();
    let flood = t.game.stack().last().unwrap().id;
    t.cast_and_resolve(B, "No", &[Target::Object(flood)]);
    assert_eq!((t.life(A), t.hand_size(B)), (20, 0));
    assert!(t.lives("Bear"));
}

/// A permanent gives it with an ability that triggers as it enters. A copy of the
/// permanent was not cast, so there is no gift, but a copy of the spell has it too.
#[test]
fn a_permanent_with_a_gift() {
    let enters = |effects: Json| json!({"triggered": {"when": {"enters": "this"}, "if": {"paid": "gift"}, "do": {"effects": effects}}});
    let shooter = with(
        creature("Shooter", 2, 2),
        json!({"optional_costs": gift(), "abilities": [
            enters(json!([{"draw": {"who": "promised"}}])),
            enters(json!([{"gain_life": {"amount": 3}}]))
        ]}),
    );
    let clone = instant(
        "Clone",
        &[a_creature()],
        json!([{"create_copy": {"of": {"target": 0}}}]),
    );
    let twice = instant(
        "Twice",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = game(vec![shooter, clone, twice])
        .hand(A, &["Shooter", "Shooter", "Shooter", "Clone", "Twice"])
        .start();
    let cast = |t: &mut Table, gift: bool| {
        begin(t, "Shooter");
        if gift {
            t.yes()
        } else {
            t.no()
        }
    };
    cast(&mut t, false);
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(B)), (20, 0));
    let first = t.target("Shooter");
    t.cast_and_resolve(A, "Clone", &[first]);
    assert_eq!((t.life(A), t.hand_size(B)), (20, 0));
    cast(&mut t, true);
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(B)), (23, 1));
    cast(&mut t, true);
    let spell = t.game.stack().last().unwrap().id;
    t.cast_and_resolve(A, "Twice", &[Target::Object(spell)]);
    assert_eq!((t.life(A), t.hand_size(B)), (29, 3));
}
