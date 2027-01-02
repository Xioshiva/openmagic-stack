//! What automatic payment would use, asked before anything is paid.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn cards() -> Vec<Json> {
    let spell = |name: &str, more: Json| with(instant(name, &[], json!([])), more);
    let treasure = json!([{"activated": {"cost": ["tap", "sacrifice_this"], "do": {"effects": [
        {"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"]}}]}}}]);
    let signet = json!([{"activated": {"cost": [{"mana": "{1}"}, "tap"], "do": {"effects": [
        {"add_mana": {"mana": ["{R}{G}"]}}]}}}]);
    vec![
        mana_rock("Ruby", "{R}"),
        mana_rock("Jet", "{B}"),
        card("Coin", json!({"types": ["artifact"], "abilities": treasure})),
        card("Signet", json!({"types": ["artifact"], "abilities": signet})),
        creature("Bear", 2, 2),
        spell("Two", json!({"cost": "{1}{R}"})),
        spell("Helped", json!({"cost": "{2}{R}", "keywords": ["convoke"]})),
        spell("Dug", json!({"cost": "{2}{R}", "keywords": ["delve"]})),
        spell("Blood", json!({"cost": "{R/P}"})),
        spell("Any", json!({"cost": "{X}{R}"})),
        spell("More", json!({"cost": "{R}", "kicker": "{1}"})),
        spell("Free", json!({})),
        instant("Tire", &[a_creature()], json!([{"tap": {"target": 0}}])),
        with(
            instant("Cheaper", &[a_creature()], json!([{"tap": {"target": 0}}])),
            json!({"cost": "{2}", "abilities": [{"change_cost": {
                "spells": "this", "targets": {"all": [{"type": "creature"}, "tapped"]}, "by": -1}}]}),
        ),
    ]
}
fn start(field: &[&str], hand: &[&str]) -> Table {
    game(cards()).field(A, field).hand(A, hand).start()
}
fn ahead(t: &Table, name: &str) -> Option<AutoPayment> {
    let id = t.in_hand(A, name);
    let option = t.options().iter().position(|c| *c == Choice::Cast(id));
    t.game.payment_ahead(Some(option.unwrap()))
}
/// The names of what would be used.
fn uses(t: &Table, p: &AutoPayment) -> Vec<String> {
    let mut all: Vec<String> = p.objects.iter().map(|o| t.game.name(*o)).collect();
    all.sort();
    all
}

#[test]
fn it_is_what_happens() {
    for (field, name, used, cost) in [
        (&["Ruby", "Jet", "Jet"][..], "Two", &["Jet", "Ruby"][..], "{1}{R}"),
        // Lands and rocks stay for later if a Treasure is the only red mana.
        (&["Coin", "Jet", "Jet"], "Two", &["Coin", "Jet"], "{1}{R}"),
        (&["Signet", "Jet"], "Two", &["Jet", "Signet"], "{1}{R}"),
        (&["Ruby", "Bear", "Bear"], "Helped", &["Bear", "Bear", "Ruby"], "{2}{R}"),
        (&["Ruby", "Jet"], "Any", &["Ruby"], "{R}"),
        (&["Ruby", "Jet"], "More", &["Ruby"], "{R}"),
        (&["Ruby"], "Free", &[], ""),
    ] {
        let mut t = start(field, &[name]);
        let before = serde_json::to_string(&t.game).unwrap();
        let said = ahead(&t, name).unwrap();
        assert_eq!(
            (uses(&t, &said), &*said.cost),
            (used.iter().map(|n| n.to_string()).collect(), cost),
            "{name}"
        );
        assert_eq!(said.life, 0);
        assert_eq!(serde_json::to_string(&t.game).unwrap(), before, "nothing changed");
        let all: Vec<ObjectId> = t.game.battlefield().to_vec();
        t.submit(Choice::Cast(t.in_hand(A, name)));
        while !t.has_priority() {
            let least = [Choice::No, Choice::Number(0), Choice::AutoPay];
            t.submit(least.into_iter().find(|c| t.options().contains(c)).unwrap());
        }
        for id in all {
            let tapped = t.game.object(id).is_none_or(|o| o.tapped);
            assert_eq!(tapped, said.objects.contains(&id), "{name}: {}", t.game.name(id));
        }
    }
}

#[test]
fn cards_and_life_count_too() {
    let mut t = start(&["Ruby"], &["Dug", "Bear", "Free", "Free"]);
    t.cast_and_resolve(A, "Free", &[]);
    t.cast_and_resolve(A, "Free", &[]);
    assert_eq!(uses(&t, &ahead(&t, "Dug").unwrap()), ["Free", "Free", "Ruby"]);

    let t = start(&["Jet"], &["Blood"]);
    let said = ahead(&t, "Blood").unwrap();
    assert_eq!((said.objects.len(), said.life), (0, 2));
}

/// The answers of the player change it, so they can ask again after each of them.
#[test]
fn while_it_is_announced() {
    let mut t = start(&["Ruby", "Jet", "Jet"], &["Any"]);
    assert_eq!(t.game.payment_ahead(None), None, "nothing is announced");
    let pass = t.options().iter().position(|c| *c == Choice::Pass);
    assert_eq!(t.game.payment_ahead(pass), None);
    assert_eq!(t.game.payment_ahead(Some(999)), None);
    t.submit(Choice::Cast(t.in_hand(A, "Any")));
    assert_eq!(uses(&t, &t.game.payment_ahead(None).unwrap()), ["Ruby"]);
    t.submit(Choice::Number(2));
    assert_eq!(t.asked(), "pay_mana");
    assert_eq!(uses(&t, &t.game.payment_ahead(None).unwrap()), ["Jet", "Jet", "Ruby"]);
    // One of them by hand, and then the rest.
    let jet = t.all_on_field("Jet")[0];
    let by_hand = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == jet);
    let c = t.options().iter().find(by_hand).unwrap().clone();
    t.submit(c);
    let rest = t.game.payment_ahead(None).unwrap();
    assert_eq!(uses(&t, &rest), ["Jet", "Ruby"]);
    assert!(!rest.objects.contains(&jet));
}

/// Mana that is there already is used first.
#[test]
fn with_floating_mana() {
    let mut t = start(&["Ruby", "Jet"], &["Two"]);
    let tap = |t: &mut Table, name: &str| {
        let id = t.on_field(name);
        let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == id);
        let c = t.options().iter().find(of).unwrap().clone();
        t.submit(c);
    };
    tap(&mut t, "Jet");
    assert_eq!(uses(&t, &ahead(&t, "Two").unwrap()), ["Ruby"]);
    tap(&mut t, "Ruby");
    assert_eq!(ahead(&t, "Two"), Some(AutoPayment::default()));
}

/// The untapped creature is no choice, because that would cost more than there is.
#[test]
fn a_target_makes_it_cheaper() {
    let mut t = start(&["Ruby", "Bear", "Bear"], &["Cheaper", "Tire"]);
    let bears = t.all_on_field("Bear");
    t.cast_and_resolve(A, "Tire", &[Target::Object(bears[1])]);
    let said = ahead(&t, "Cheaper").unwrap();
    assert_eq!((uses(&t, &said), &*said.cost), (vec!["Ruby".to_string()], "{1}"));
}
