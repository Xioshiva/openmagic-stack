//! Card types, subtypes and what changes them.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn law(name: &str, affects: Json, gives: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"static": {"affects": affects, "gives": gives}}]}),
    )
}

fn land(name: &str, subtypes: &[&str], supertypes: &[&str], abilities: Json) -> Json {
    json!({"name": name, "types": ["land"], "subtypes": subtypes, "supertypes": supertypes, "abilities": abilities})
}

fn abilities_of(t: &Table, name: &str) -> usize {
    t.now(name).abilities.len()
}

/// Rule 305.7: a land that becomes a Mountain loses its own abilities and has
/// the one of a Mountain. It keeps its supertypes.
#[test]
fn lands_that_become_mountains() {
    let moon = law(
        "Moon",
        json!({"all": [{"type": "land"}, {"not": {"supertype": "basic"}}]}),
        json!([{"set_land_types": ["Mountain"]}]),
    );
    let mana = |m: &str| json!({"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": [format!("{{{m}}}")]}}]}}});
    let tower = land("Spire", &["Tower"], &["legendary"], json!([mana("U"), mana("B")]));
    let wood = land("Wood", &["Forest"], &["basic"], json!([]));
    let t = game(vec![moon, tower, wood])
        .field(A, &["Spire", "Wood", "Moon"])
        .start();
    let c = t.now("Spire");
    assert!(c.is_a("Mountain") && !c.is_a("Tower"));
    assert!(c.supertypes.contains(&Supertype::Legendary));
    assert_eq!(abilities_of(&t, "Spire"), 1);
    assert!(t.now("Wood").is_a("Forest") && !t.now("Wood").is_a("Mountain"));
}

/// Rule 613.8: "each land is a Swamp in addition" is the ability of a land.
/// If that land becomes a Mountain, the ability is gone and nothing happens,
/// whatever came first.
#[test]
fn a_land_that_changes_all_lands() {
    let moon = law(
        "Moon",
        json!({"all": [{"type": "land"}, {"not": {"supertype": "basic"}}]}),
        json!([{"set_land_types": ["Mountain"]}]),
    );
    let bog = land(
        "Bog",
        &[],
        &["legendary"],
        json!([{"static": {"affects": {"type": "land"}, "gives": [{"add_subtype": "Swamp"}]}}]),
    );
    let wood = land("Wood", &["Forest"], &["basic"], json!([]));
    for order in [["Moon", "Bog"], ["Bog", "Moon"]] {
        let t = game(vec![moon.clone(), bog.clone(), wood.clone()])
            .field(A, &[order[0], order[1], "Wood"])
            .start();
        assert!(!t.now("Wood").is_a("Swamp"), "{order:?}");
        assert!(t.now("Bog").is_a("Mountain") && !t.now("Bog").is_a("Swamp"));
    }
    let t = game(vec![bog, wood]).field(A, &["Bog", "Wood"]).start();
    assert!(t.now("Wood").is_a("Swamp") && t.now("Wood").is_a("Forest"));
    assert_eq!((abilities_of(&t, "Wood"), abilities_of(&t, "Bog")), (2, 2));
}

/// Rule 205.1a: setting the card type takes the subtypes of the other types
/// away. Setting creature types leaves the other subtypes alone.
#[test]
fn setting_types() {
    let blade = with(
        creature("Blade", 2, 2),
        json!({"types": ["artifact", "creature"], "subtypes": ["Equipment", "Golem"]}),
    );
    let change = |name: &str, gives: Json| {
        instant(
            name,
            &[json!({"permanent": "any"})],
            json!([{"modify": {"what": {"target": 0}, "gives": gives}}]),
        )
    };
    let statue = change("Statue", json!([{"remove_type": "creature"}]));
    let frog = change(
        "Frog",
        json!([{"set_creature_types": ["Frog"]}, {"set_colors": ["U"]}, {"set_pt": [1, 1]}]),
    );
    let pet = change("Pet", json!([{"set_types": ["creature"]}]));
    let start = |card: &str| {
        let mut t = game(vec![blade.clone(), statue.clone(), frog.clone(), pet.clone()])
            .field(A, &["Blade"])
            .hand(A, &[card])
            .start();
        t.cast_and_resolve(A, card, &[t.target("Blade")]);
        t.now("Blade").clone()
    };
    let c = start("Statue");
    assert!(!c.is_creature() && c.is(CardType::Artifact) && c.is_a("Equipment") && !c.is_a("Golem"));
    let c = start("Frog");
    assert!(c.is_a("Equipment") && c.is_a("Frog") && !c.is_a("Golem"));
    assert_eq!((c.power, c.toughness), (Some(1), Some(1)));
    let c = start("Pet");
    assert!(!c.is(CardType::Artifact) && !c.is_a("Equipment") && c.is_a("Golem"));
}

/// Rules 604.3, 702.73: a card with every creature type has them in every zone.
#[test]
fn every_creature_type() {
    let shifter = with(
        creature("Shifter", 1, 1),
        json!({"abilities": [{"static": {"affects": "this", "gives": ["every_creature_type"]}}]}),
    );
    let king = law("King", json!({"subtype": "Elf"}), json!([{"add_pt": [1, 1]}]));
    let find = instant(
        "Find",
        &[json!({"card_in": {"zone": "graveyard", "filter": {"subtype": "Goblin"}}})],
        json!([{"put_onto_battlefield": {"what": {"target": 0}}}]),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![shifter, king, find, kill])
        .field(A, &["Shifter", "King"])
        .hand(A, &["Kill", "Find"])
        .start();
    assert_eq!(t.pt("Shifter"), (2, 2));
    assert!(!t.now("Shifter").is_a("Equipment") && !t.now("Shifter").is_a("Forest"));
    t.cast_and_resolve(A, "Kill", &[t.target("Shifter")]);
    let card = t.game.player(A).graveyard[0];
    t.cast_and_resolve(A, "Find", &[Target::Object(card)]);
    assert_eq!(t.pt("Shifter"), (2, 2));
}

/// Rule 604.3: a colour that the card defines is there in every zone.
#[test]
fn a_defined_colour() {
    let ghost = with(
        creature("Ghost", 1, 1),
        json!({"cost": "{1}", "abilities": [{"static": {"affects": "this", "gives": [{"set_colors": ["R"]}]}}]}),
    );
    let t = game(vec![ghost]).field(A, &["Ghost"]).hand(A, &["Ghost"]).start();
    assert_eq!(t.now("Ghost").colors, [Color::R].into());
    let held = t.game.player(A).hand[0];
    assert_eq!(t.game.characteristics(held).unwrap().colors, [Color::R].into());
}

/// Rules 122.1b, 613.7c: a flying counter gives flying as long as it is there,
/// with the time at which it was put there.
#[test]
fn keyword_counters() {
    let wings = instant(
        "Wings",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "flying"}}]),
    );
    let hush = instant(
        "Hush",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"]}}]),
    );
    let start = || {
        game(vec![wings.clone(), hush.clone(), creature("Bear", 2, 2)])
            .field(A, &["Bear"])
            .hand(A, &["Wings", "Hush"])
            .start()
    };
    let mut t = start();
    t.cast_and_resolve(A, "Wings", &[t.target("Bear")]);
    assert!(t.now("Bear").has(&Keyword::Flying));
    t.cast_and_resolve(A, "Hush", &[t.target("Bear")]);
    assert!(!t.now("Bear").has(&Keyword::Flying));
    let mut t = start();
    t.cast_and_resolve(A, "Hush", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Wings", &[t.target("Bear")]);
    assert!(t.now("Bear").has(&Keyword::Flying));
}

/// Rule 604.3: only the power is defined, the toughness is printed.
#[test]
fn only_the_power_is_defined() {
    let rider = with(
        creature("Rider", 0, 4),
        json!({"abilities": [{"static": {"affects": "this", "gives": [
            {"define_pt": [{"count": {"type": "land"}}, null]}
        ]}}]}),
    );
    let t = game(vec![rider])
        .field(A, &["Rider", "Pebble", "Pebble"])
        .hand(A, &["Rider"])
        .start();
    assert_eq!(t.pt("Rider"), (2, 4));
    let held = t.game.player(A).hand[0];
    let c = t.game.characteristics(held).unwrap();
    assert_eq!((c.power, c.toughness), (Some(2), Some(4)));
}

/// Rule 208.3: something that is not a creature has no power for others to
/// look at, even if it is printed.
#[test]
fn power_of_what_is_not_a_creature() {
    let cart = with(
        creature("Cart", 5, 5),
        json!({"types": ["artifact"], "subtypes": ["Vehicle"]}),
    );
    let strong = instant(
        "Judge",
        &[json!({"permanent": {"power_at_least": 4}})],
        json!([{"destroy": {"target": 0}}]),
    );
    let t = game(vec![cart, strong]).field(A, &["Cart"]).hand(A, &["Judge"]).start();
    let judge = t.game.player(A).hand[0];
    assert!(!t.options().contains(&Choice::Cast(judge)));
}
