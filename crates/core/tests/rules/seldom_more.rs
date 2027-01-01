//! More rules that only a few cards need: which targets have to be chosen, what an Aura could
//! enchant, cards that an effect let somebody draw, and how many creatures were devoured.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn law(name: &str, who: &str, rule: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"rules_for": {"who": who, "rules": [rule]}}]}),
    )
}
fn bear(name: &str) -> Json {
    with(creature(name, 2, 2), json!({"subtypes": ["Bear"]}))
}
/// Announces the spell and waits for its first target.
fn begin(t: &mut Table, p: PlayerId, name: &str) {
    t.give_priority(p);
    let id = t.in_hand(p, name);
    t.submit(Choice::Cast(id));
}
fn chosen(t: &Table) -> Vec<Target> {
    let target = |c: &Choice| match c {
        Choice::Target(t) => Some(*t),
        _ => None,
    };
    t.options().iter().filter_map(target).collect()
}

/// "While an opponent is choosing targets, that player must choose at least one
/// Flagbearer on the battlefield if able."
#[test]
fn a_target_that_has_to_be_chosen() {
    let flag = law(
        "Banner",
        "each_opponent",
        json!({"must_target": {"subtype": "Flagbearer"}}),
    );
    let bearer = with(creature("Bearer", 1, 1), json!({"subtypes": ["Flagbearer"]}));
    let bolt = instant(
        "Bolt",
        &[json!("any_target")],
        json!([{"damage": {"amount": 1, "to": {"target": 0}}}]),
    );
    let both = card(
        "Both",
        json!({"types": ["instant"], "cost": "{0}", "spell": {"targets": [{"what": {"permanent": {"type": "creature"}}, "min": 0, "max": 2}], "effects": [{"tap": {"target": 0}}]}}),
    );
    let pair = instant(
        "Pair",
        &[json!({"permanent": {"type": "creature"}}), json!("any_target")],
        json!([{"tap": {"target": 0}}]),
    );
    let mut t = game(vec![flag, bearer, bolt, both, pair, bear("Ann"), bear("Bob")])
        .hand(A, &["Bolt", "Both", "Pair"])
        .hand(B, &["Bolt"])
        .field(B, &["Banner", "Bearer", "Ann", "Bob"])
        .start();
    let (bearer, ann, bob) = (t.target("Bearer"), t.target("Ann"), t.target("Bob"));
    begin(&mut t, A, "Bolt");
    assert_eq!(chosen(&t), [bearer]);
    t.submit(Choice::Target(bearer));
    // The first target can still be another one, but not both of them.
    begin(&mut t, A, "Both");
    assert_eq!(chosen(&t).len(), 3);
    assert!(!t.options().contains(&Choice::Done));
    t.submit(Choice::Target(ann));
    assert_eq!(chosen(&t), [bearer]);
    t.submit(Choice::Target(bearer));
    // The second target can be it.
    begin(&mut t, A, "Pair");
    assert_eq!(chosen(&t).len(), 3);
    t.submit(Choice::Target(bob));
    assert_eq!(chosen(&t), [bearer]);
    t.submit(Choice::Target(bearer));
    // It is only about opponents.
    begin(&mut t, B, "Bolt");
    assert!(chosen(&t).len() > 3);
}

/// "Search your library for an Aura card that could enchant that creature."
#[test]
fn what_an_aura_could_enchant() {
    let aura = |name: &str, on: Json| {
        card(
            name,
            json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": on}),
        )
    };
    let seek = instant(
        "Seek",
        &[a_creature()],
        json!([{"search": {"what": {"could_enchant": {"target": 0}}, "to": "hand"}}]),
    );
    let black = json!({"type": "creature", "color": "B"});
    let black = json!({"all": [{"type": black["type"]}, {"color": black["color"]}]});
    let move_it = card(
        "Move",
        json!({"types": ["instant"], "cost": "{0}", "spell": {"targets": [{"what": {"permanent": {"subtype": "Aura"}}}], "effects": [
            {"pick": {"from": {"each": {"all": [{"enchantable_by": {"target": 0}}, {"not": {"has_attached": {"is": {"target": 0}}}}]}}}},
            {"attach": {"what": {"target": 0}, "to": "picked"}}]}}),
    );
    let warded = with(
        creature("Warded", 2, 2),
        json!({"keywords": [{"protection": {"type": "enchantment"}}]}),
    );
    let mut t = game(vec![
        aura("Collar", json!({"type": "creature"})),
        aura("Shade", black),
        aura("Fence", json!({"type": "land"})),
        seek,
        move_it,
        warded,
        bear("Ann"),
        bear("Bob"),
        bear("Cid"),
    ])
    .hand(A, &["Seek", "Move", "Collar"])
    .on_top(A, &["Collar", "Shade", "Fence"])
    .field(A, &["Ann", "Bob", "Cid", "Warded"])
    .start();
    let ann = t.target("Ann");
    t.cast(A, "Seek", &[ann]);
    t.resolve();
    let found = t.options().iter().filter(|c| matches!(c, Choice::Object(_))).count();
    assert_eq!(found, 1, "{:?}", t.options());
    t.submit(t.options()[0].clone());
    t.resolve_all();
    t.cast_and_resolve(A, "Collar", &[ann]);
    let collar = t.target("Collar");
    t.cast(A, "Move", &[collar]);
    t.resolve();
    let bob = t.on_field("Bob");
    assert_eq!(t.options().len(), 2, "{:?}", t.options());
    t.submit(Choice::Object(bob));
    assert_eq!(t.object("Collar").attached_to, Some(bob));
}

/// "Draw a card and reveal it. If it isn't a land card, discard it."
#[test]
fn the_cards_that_were_drawn() {
    let seer = instant(
        "Seer",
        &[],
        json!([{"draw": {}}, {"reveal": "drawn"}, {"discard_cards": {"among": {"those": "drawn", "what": {"not": {"type": "land"}}}}}]),
    );
    let mut t = game(vec![seer, bear("Ann"), card("Forest", json!({"types": ["land"]}))])
        .hand(A, &["Seer", "Seer"])
        .on_top(A, &["Ann", "Forest"])
        .start();
    t.cast_and_resolve(A, "Seer", &[]);
    assert!(t.in_graveyard(A, "Ann"));
    t.cast_and_resolve(A, "Seer", &[]);
    assert!(t.holds(A, "Forest"));
}

/// Rule 702.82: "a card for each creature it devoured".
#[test]
fn how_many_it_devoured() {
    let mulcher = with(
        creature("Mulcher", 3, 3),
        json!({"cost": "{0}", "keywords": [{"devour": {"number": 2, "filter": {"type": "creature"}}}], "abilities": [
            trigger(json!({"enters": "this"}), json!([{"draw": {"count": "chosen_number"}}]))]}),
    );
    let mut t = game(vec![mulcher, bear("Ann"), bear("Bob"), bear("Cid")])
        .hand(A, &["Mulcher"])
        .field(A, &["Ann", "Bob", "Cid"])
        .start();
    let hand = t.hand_size(A);
    t.cast(A, "Mulcher", &[]);
    t.resolve();
    for name in ["Ann", "Bob"] {
        t.submit(Choice::Object(t.on_field(name)));
    }
    t.submit(Choice::Done);
    assert_eq!(t.asked(), "priority");
    t.resolve_all();
    assert_eq!(t.pt("Mulcher"), (7, 7));
    assert_eq!(t.hand_size(A), hand - 1 + 2);
}

/// "Counter all other spells. Draw a card for each spell countered this way."
#[test]
fn all_other_spells() {
    let silence = instant(
        "Silence",
        &[],
        json!([{"counter": {"cards_in": {"zone": "stack", "who": "each_player", "filter": "other"}}}, {"draw": {"count": {"count_sel": "moved"}}}]),
    );
    let life = instant("Life", &[], json!([{"gain_life": {"amount": 5}}]));
    let sure = with(
        life.clone(),
        json!({"name": "Sure", "abilities": [{"static": {"affects": "this", "gives": [{"rule": "cant_be_countered"}]}}]}),
    );
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = game(vec![silence, life, sure, echo])
        .hand(A, &["Life", "Sure", "Echo", "Silence"])
        .hand(B, &["Life"])
        .start();
    t.cast(A, "Life", &[]);
    let life = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Echo", &[life]);
    t.resolve();
    t.cast(A, "Sure", &[]);
    t.cast(B, "Life", &[]);
    let hand = t.hand_size(A);
    t.cast(A, "Silence", &[]);
    t.resolve();
    // Two cards and the copy.
    assert_eq!(t.hand_size(A), hand - 1 + 3);
    assert_eq!(t.game.stack().len(), 1);
}

/// "Can't attack, block, or crew Vehicles."
#[test]
fn it_does_not_crew() {
    let car = card(
        "Car",
        json!({"types": ["artifact"], "subtypes": ["Vehicle"], "power": 4, "toughness": 4, "keywords": [{"crew": 2}]}),
    );
    let lazy = card(
        "Lazy",
        json!({"types": ["enchantment"], "abilities": [{"static": {"affects": {"subtype": "Bear"}, "gives": [{"rule": "cant_crew"}]}}]}),
    );
    let setup = |more: &[&str]| {
        let field = [&["Car", "Ann"], more].concat();
        game(vec![car.clone(), lazy.clone(), bear("Ann")])
            .field(A, &field)
            .start()
    };
    assert_eq!(setup(&[]).activations("Car").len(), 1);
    assert!(setup(&["Lazy"]).activations("Car").is_empty());
}
