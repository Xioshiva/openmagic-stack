//! Abilities that speak about the Equipment or Aura that gives them:
//! `Equipped creature has "{T}, Sacrifice Blazing Torch: ..."` (rule 201.5).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn equipment(name: &str, abilities: Json) -> Json {
    let gives: Vec<Json> = abilities
        .as_array()
        .unwrap()
        .iter()
        .map(|a| json!({"add_ability": a}))
        .collect();
    card(
        name,
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}],
               "abilities": [{"static": {"affects": "host", "gives": gives}}]}),
    )
}
fn torch() -> Json {
    equipment(
        "Torch",
        json!([{"activated": {
            "cost": ["tap", {"sacrifice": {"what": "giver"}}],
            "do": {"targets": [{"what": "any_target"}],
                   "effects": [{"damage": {"amount": 2, "to": {"target": 0}, "from": "giver"}}]}}}]),
    )
}
fn equip(t: &mut Table, name: &str, to: &str) {
    t.activate(A, name, &[t.target(to)]);
    t.resolve_all();
}

/// The Equipment is sacrificed and deals the damage, and the creature stays.
#[test]
fn sacrificing_the_equipment() {
    let mut t = game(vec![creature("Elf", 1, 1), torch()])
        .field(A, &["Elf", "Torch", "Torch"])
        .start();
    let torches = t.all_on_field("Torch");
    let first = t.activations_of(torches[0])[0].clone();
    t.submit(first);
    t.submit(Choice::Target(t.target("Elf")));
    t.resolve_all();
    // Only the one that is attached can be used.
    t.activate(A, "Elf", &[Target::Player(B)]);
    assert_eq!(t.options(), [Choice::Object(torches[0])]);
    t.submit(Choice::Object(torches[0]));
    assert_eq!(t.all_on_field("Torch"), [torches[1]]);
    t.resolve_all();
    assert_eq!((t.life(B), t.lives("Elf")), (18, true));
    assert_eq!(t.damage_by(torches[0]), [(Target::Player(B), 2)]);
}

/// Nobody can sacrifice what someone else controls (rule 701.21a).
#[test]
fn someone_else_has_the_creature() {
    let take = instant(
        "Take",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let mut t = game(vec![creature("Elf", 1, 1), torch(), take])
        .field(A, &["Elf", "Torch"])
        .hand(B, &["Take"])
        .start();
    equip(&mut t, "Torch", "Elf");
    t.give_priority(B);
    t.cast_and_resolve(B, "Take", &[t.target("Elf")]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(B);
    assert!(t.activations("Elf").is_empty());
}

/// Counters on the Equipment, put there and removed by the creature's abilities.
#[test]
fn counters_on_the_equipment() {
    let aim = json!({"counters_on": {"on": "giver", "kind": "aim"}});
    let bow = equipment(
        "Bow",
        json!([
            {"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [{"put_counters": {"on": "giver", "kind": "aim"}}]}}},
            {"activated": {
                "cost": ["tap", {"remove_counters": {"kind": "aim", "count": aim, "from": "giver"}}],
                "do": {"targets": [{"what": "any_target"}],
                       "effects": [{"damage": {"amount": "counters_removed", "to": {"target": 0}}}]}}}
        ]),
    );
    let mut t = game(vec![creature("Elf", 1, 1), bow]).field(A, &["Elf", "Bow"]).start();
    equip(&mut t, "Bow", "Elf");
    for _ in 0..3 {
        let ready = t.activations("Elf")[0].clone();
        t.submit(ready);
        t.resolve_all();
    }
    assert_eq!(t.object("Bow").counters.get("aim"), Some(&3));
    let shoot = t.activations("Elf")[1].clone();
    t.submit(shoot);
    t.submit(Choice::Target(Target::Player(B)));
    t.until(|t| matches!(t.kind(), DecisionKind::Priority));
    t.resolve_all();
    assert_eq!((t.life(B), t.object("Bow").counters.get("aim")), (17, None));
}

/// A triggered ability that moves the Aura to another creature.
#[test]
fn moving_the_aura() {
    let blight = card(
        "Blight",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"},
        "abilities": [{"static": {"affects": "host", "gives": [{"add_ability": trigger(
            json!({"step_begins": {"step": "end"}}),
            json!([
                {"sacrifice_objects": "this"},
                {"pick": {"from": {"each": {"all": [{"type": "creature"}, {"controller": "you"}]}}}},
                {"attach": {"what": "giver", "to": "picked"}}
            ]),
        )}]}}]}),
    );
    let mut t = game(vec![creature("Elf", 1, 1), creature("Ox", 3, 3), blight])
        .field(A, &["Elf", "Ox"])
        .hand(A, &["Blight"])
        .start();
    t.cast_and_resolve(A, "Blight", &[t.target("Elf")]);
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.lives("Elf"));
    assert_eq!(t.object("Blight").attached_to, Some(t.on_field("Ox")));
}
