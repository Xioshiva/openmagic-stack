//! What the view says about one ability: the words of the card that has it, or
//! of whatever gave it, and which modes were chosen.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

const SHOT: &str = "{0}: 1 damage to any target";

fn shot() -> Json {
    json!({"activated": {"cost": [{"mana": "{0}"}], "do": {
        "targets": [{"what": "any_target"}], "effects": [{"damage": {"amount": 1, "to": {"target": 0}}}]}}})
}
fn gains(n: u32) -> Json {
    json!([{"gain_life": {"amount": n}}])
}
fn gives(all: Json) -> Json {
    json!([{"modify": {"what": {"target": 0}, "gives": all}}])
}
/// What is being announced, and then the same on the stack.
fn says_of_shot(t: &mut Table, name: &str) -> [String; 2] {
    let choice = t.activations(name)[0].clone();
    t.submit(choice);
    let announced = t.game.view(B).announcing.expect("a target is chosen").own_text;
    t.submit(Choice::Target(Target::Player(B)));
    [announced, t.game.view(B).stack[0].own_text.clone()]
}

/// A permanent gives an ability: those are its words, also once it is gone.
#[test]
fn from_a_permanent() {
    let hive = card(
        "Hive",
        json!({"types": ["enchantment"], "text": format!("When this enters: gain 1. Creature has \"{SHOT}\" and has \"when this dies: gain 2\"."),
            "abilities": [trigger(json!({"enters": "this"}), gains(1)), {"static": {"affects": {"type": "creature"}, "gives": [
                {"add_ability": shot()}, {"add_ability": trigger(json!({"dies": "this"}), gains(2))}]}}]}),
    );
    let end = instant(
        "End",
        &[json!({"permanent": "any"})],
        json!([{"destroy": {"target": 0}}]),
    );
    let mut t = game(vec![hive, creature("Bear", 2, 2), end])
        .field(A, &["Hive", "Bear"])
        .hand(A, &["End", "End"])
        .start();
    assert_eq!(says_of_shot(&mut t, "Bear"), [SHOT, SHOT]);
    t.resolve();
    t.cast(A, "End", &[t.target("Bear")]);
    t.resolve();
    assert_eq!(t.game.view(B).stack[0].own_text, "when this dies: gain 2");
    t.cast(A, "End", &[t.target("Hive")]);
    t.resolve();
    assert_eq!(t.game.view(B).stack[0].own_text, "when this dies: gain 2");
}

/// A spell gives an ability for a while. Among several, the one that it is.
#[test]
fn from_a_spell() {
    let lend = with(
        instant(
            "Lend",
            &[a_creature()],
            gives(
                json!([{"add_keyword": "flying"}, {"add_ability": shot()}, {"add_ability": trigger(json!({"dies": "this"}), gains(3))}]),
            ),
        ),
        json!({"text": format!("Target creature has flying, has \"{SHOT}\" and has \"when this dies, if how often this turn \"when you draw\" is at least 0: gain 3\" this turn.")}),
    );
    let end = instant("End", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![lend, creature("Bear", 2, 2), end])
        .field(A, &["Bear"])
        .hand(A, &["Lend", "End"])
        .start();
    t.cast_and_resolve(A, "Lend", &[t.target("Bear")]);
    assert_eq!(says_of_shot(&mut t, "Bear"), [SHOT, SHOT]);
    t.resolve();
    t.cast(A, "End", &[t.target("Bear")]);
    t.resolve();
    let dies = "when this dies, if how often this turn \"when you draw\" is at least 0: gain 3";
    assert_eq!(t.game.view(B).stack[0].own_text, dies);
}

/// Nobody is told what is on a card that is face down now.
#[test]
fn from_something_face_down() {
    let lender = with(
        creature("Lender", 1, 1),
        json!({"text": format!("{{0}}: target creature has \"{SHOT}\" this turn."), "abilities": [{"activated": {"cost": [{"mana": "{0}"}], "do": {
            "targets": [{"what": a_creature()}], "effects": gives(json!([{"add_ability": shot()}]))}}}]}),
    );
    let hide = instant("Hide", &[a_creature()], json!([{"turn_face_down": {"target": 0}}]));
    let mut t = game(vec![lender, creature("Bear", 2, 2), hide])
        .field(A, &["Lender", "Bear"])
        .hand(A, &["Hide"])
        .start();
    t.activate(A, "Lender", &[t.target("Bear")]);
    t.resolve();
    assert_eq!(says_of_shot(&mut t, "Bear"), [SHOT, SHOT]);
    t.resolve();
    t.cast_and_resolve(A, "Hide", &[t.target("Lender")]);
    assert_eq!(says_of_shot(&mut t, "Bear"), ["", ""]);
}

/// A keyword that something has for a while says what it means.
#[test]
fn from_a_keyword() {
    let mut t = game(vec![
        creature("Bear", 2, 2),
        instant("Train", &[a_creature()], gives(json!([{"add_keyword": "prowess"}]))),
    ])
    .field(A, &["Bear"])
    .hand(A, &["Train", "Train"])
    .start();
    t.cast_and_resolve(A, "Train", &[t.target("Bear")]);
    t.cast(A, "Train", &[t.target("Bear")]);
    t.until(|t| t.game.stack().len() == 2);
    let says = &t.game.view(B).stack[1].own_text;
    assert!(says.starts_with("prowess ("), "{says}");
}

/// So do the keywords with a cost, in which a target is chosen as well.
#[test]
fn from_equip() {
    let blade = card(
        "Blade",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "text": "Equip {0}.", "keywords": [{"equip": "{0}"}]}),
    );
    let mut t = game(vec![creature("Bear", 2, 2), blade])
        .field(A, &["Bear", "Blade"])
        .start();
    let choice = t.activations("Blade")[0].clone();
    t.submit(choice);
    let says = t.game.view(A).announcing.unwrap().own_text;
    assert!(says.starts_with("equip ("), "{says}");
}

/// An emblem says what its abilities do and what it gives.
#[test]
fn from_an_emblem() {
    let vow = |name: &str, abilities: Json, text: &str| {
        instant(name, &[], json!([{"emblem": {"text": text, "abilities": abilities}}]))
    };
    let casts = |n: u32| trigger(json!({"casts_spell": {"who": "you"}}), gains(n));
    let lends = json!({"static": {"affects": {"type": "creature"}, "gives": [{"add_ability": shot()}]}});
    let mut t = game(vec![
        vow("One", json!([casts(1)]), "Whenever you cast a spell: gain 1. Really."),
        vow(
            "Two",
            json!([casts(2), lends]),
            &format!("When you cast a spell: gain 2. Creature has \"{SHOT}\"."),
        ),
        creature("Bear", 2, 2),
        instant("Nod", &[], json!([])),
    ])
    .field(A, &["Bear"])
    .hand(A, &["One", "Two", "Nod"])
    .start();
    t.cast_and_resolve(A, "One", &[]);
    t.cast(A, "Two", &[]);
    assert_eq!(
        t.game.view(B).stack[1].own_text,
        "Whenever you cast a spell: gain 1. Really."
    );
    t.resolve_all();
    assert_eq!(says_of_shot(&mut t, "Bear"), [SHOT, SHOT]);
    t.resolve();
    t.cast(A, "Nod", &[]);
    t.until(|t| t.game.stack().len() == 3);
    let says: Vec<String> = t.game.view(B).stack.iter().map(|i| i.own_text.clone()).collect();
    assert!(says.contains(&"When you cast a spell: gain 2.".into()), "{says:?}");
    // Without quotes it is the whole emblem that tells what the creature can do.
    let free = vow("Free", json!([lends]), "Creatures can shoot.");
    let mut t = game(vec![free, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Free"])
        .start();
    t.cast_and_resolve(A, "Free", &[]);
    assert_eq!(says_of_shot(&mut t, "Bear"), ["Creatures can shoot."; 2]);
}

/// A Room with both doors open says it for the half that the ability is on.
#[test]
fn from_half_a_room() {
    let door = |name: &str, n: u32| {
        json!({"name": name, "cost": "{0}", "types": ["enchantment"], "subtypes": ["Room"], "abilities": [
            trigger(json!({"unlocks": {"who": "you", "what": "this_door"}}), gains(5)),
            trigger(json!({"enters": {"type": "creature"}}), gains(n))]})
    };
    let text = "Cellar: When you unlock this door: gain 5. When a creature enters: gain 1. // Attic: When you unlock this door: gain 5. When a creature enters: gain 2.";
    let room = json!({"name": "Cellar // Attic", "layout": "room", "text": text, "faces": [door("Cellar", 1), door("Attic", 2)]});
    let mut t = game(vec![room, creature("Bear", 2, 2)])
        .hand(A, &["Cellar // Attic", "Bear"])
        .start();
    t.cast_by(A, "Attic", "");
    t.resolve_all();
    let unlock = t
        .options()
        .iter()
        .find(|c| !matches!(c, Choice::Pass | Choice::Cast(_)))
        .unwrap()
        .clone();
    t.submit(unlock);
    t.resolve_all();
    t.cast(A, "Bear", &[]);
    t.until(|t| t.asked() == "order_triggers");
    let first = t.options()[0].clone();
    t.submit(first);
    let mut says: Vec<String> = t.game.view(B).stack.iter().map(|i| i.own_text.clone()).collect();
    says.sort();
    assert_eq!(
        says,
        ["When a creature enters: gain 1.", "When a creature enters: gain 2."]
    );
}

/// The stack tells which modes were chosen, also for a copy.
#[test]
fn chosen_modes() {
    let modes = json!({"choose": 2, "modes": [{"effects": gains(1)}, {"effects": gains(2)}, {"effects": gains(3)}]});
    let charm = card("Charm", json!({"types": ["instant"], "spell": modes}));
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = game(vec![charm, echo]).hand(A, &["Charm", "Echo"]).start();
    t.cast(A, "Charm", &[]);
    for mode in [2, 1] {
        t.submit(Choice::Mode(mode));
    }
    assert_eq!(t.game.view(B).stack[0].modes, [1, 2]);
    let charm = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Echo", &[charm]);
    assert_eq!(t.game.view(B).stack[1].modes, [0; 0]);
    t.resolve();
    assert_eq!(t.game.view(B).stack[1].modes, [1, 2]);
    let saved = serde_json::to_string(&t.game.view(B).stack[0]).unwrap();
    assert!(saved.contains("\"modes\":[1,2]"));
}
