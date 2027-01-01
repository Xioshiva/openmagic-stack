//! Everything on the stack at once, what others do themselves, how far
//! somebody looked, and who knows what X is.

use crate::table::*;
use rules_core::*;
use serde_json::json;

fn ping(name: &str) -> serde_json::Value {
    let ability =
        json!({"activated": {"cost": ["tap"], "do": {"effects": [{"damage": {"amount": 1, "to": "each_opponent"}}]}}});
    with(creature(name, 1, 1), json!({"abilities": [ability]}))
}
fn bolt() -> serde_json::Value {
    instant(
        "Bolt",
        &[json!({"player": "any"})],
        json!([{"damage": {"amount": 3, "to": {"target": 0}}}]),
    )
}
fn stubborn() -> serde_json::Value {
    let rule = json!({"static": {"affects": "this", "gives": [{"rule": "cant_be_countered"}]}});
    with(
        instant(
            "Stubborn",
            &[],
            json!([{"lose_life": {"who": "each_opponent", "amount": 5}}]),
        ),
        json!({"abilities": [rule]}),
    )
}
/// Counters all of these and draws a card for each.
fn silence(name: &str, kind: serde_json::Value) -> serde_json::Value {
    instant(
        name,
        &[],
        json!([{"counter": {"on_stack": kind}}, {"draw": {"count": {"count_sel": "moved"}}}]),
    )
}

/// The one that resolves is not among them, and `moved` is what was countered.
#[test]
fn all_that_is_on_the_stack() {
    let any = json!({"spell": "any"});
    let theirs = json!({"any_of": [{"spell": {"controller": "opponent"}}, {"ability": {"controller": "opponent"}}]});
    for (kind, left, cards) in [(any, 2, 2), (theirs, 2, 2)] {
        let mut t = game(vec![bolt(), stubborn(), ping("Pinger"), silence("Silence", kind)])
            .hand(A, &["Silence", "Bolt"])
            .hand(B, &["Bolt", "Stubborn"])
            .field(B, &["Pinger"])
            .start();
        t.cast(A, "Bolt", &[Target::Player(B)]);
        t.cast(B, "Bolt", &[Target::Player(A)]);
        t.cast(B, "Stubborn", &[]);
        t.activate(B, "Pinger", &[]);
        t.cast(A, "Silence", &[]);
        t.resolve();
        assert_eq!((t.game.stack().len(), t.hand_size(A)), (left, cards));
        t.resolve_all();
        assert!(t.life(A) <= 15);
    }
}

/// "Its controller" is the player who does it, and so are "you" and "your".
#[test]
fn as_them() {
    for as_them in [true, false] {
        let effects = json!([{"for_each": {"of": {"controller_of": {"target": 0}}, "as_them": as_them, "do": [
            {"gain_life": {"amount": {"count": {"controller": "you"}}}}, {"lose_life": {"who": "each_opponent", "amount": 1}}]}}]);
        let mut t = game(vec![instant("Gift", &[a_creature()], effects), creature("Ox", 2, 2)])
            .hand(A, &["Gift"])
            .field(B, &["Ox", "Ox", "Ox"])
            .start();
        let ox = Target::Object(t.all_on_field("Ox")[0]);
        t.cast_and_resolve(A, "Gift", &[ox]);
        assert_eq!((t.life(A), t.life(B)), if as_them { (19, 23) } else { (20, 19) });
    }
}

/// With two cards in the library, scrying three looks at two.
#[test]
fn how_many_were_looked_at() {
    for (effect, event) in [("scry", "scries"), ("surveil", "surveils")] {
        let gain = trigger(json!({ event: "you" }), json!([{"gain_life": {"amount": "that_much"}}]));
        let watcher = card("Watcher", json!({"types": ["enchantment"], "abilities": [gain]}));
        for (library, seen) in [(5, 3), (2, 2)] {
            let mut t = game(vec![watcher.clone(), instant("Look", &[], json!([{ effect: 3 }]))])
                .hand(A, &["Look"])
                .field(A, &["Watcher"])
                .library_size(A, library)
                .start();
            t.cast(A, "Look", &[]);
            t.resolve();
            t.whatever();
            t.resolve_all();
            assert_eq!(t.life(A), 20 + seen);
        }
    }
}

/// The card comes back when that permanent leaves, and doesn't go at all if
/// it left before.
#[test]
fn exiled_until_something_else_leaves() {
    for gone in [false, true] {
        let effects = json!([{"exile_until": {"what": {"target": 0}, "until": {"leaves": {"is": {"target": 1}}}}}]);
        let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
        let hold = instant("Hold", &[a_creature(), a_creature()], effects);
        let mut t = game(vec![hold, kill, creature("Ox", 2, 2), creature("Jailer", 1, 1)])
            .hand(A, &["Hold", "Kill"])
            .field(A, &["Jailer"])
            .field(B, &["Ox"])
            .start();
        let (ox, jailer) = (t.target("Ox"), t.target("Jailer"));
        t.cast(A, "Hold", &[ox, jailer]);
        if gone {
            t.cast(A, "Kill", &[jailer]);
            t.resolve_all();
            assert!(t.lives("Ox"));
            continue;
        }
        t.resolve();
        assert!(t.in_exile("Ox"));
        t.cast(A, "Kill", &[jailer]);
        t.resolve();
        assert!(t.lives("Ox"));
    }
}

/// The X of a spell is known when somebody else has to pay it. A payment that
/// is the first to speak of X lets the payer choose.
#[test]
fn whose_x_it_is() {
    let tax = with(
        instant(
            "Tax",
            &[json!({"spell": "any"})],
            json!([{"counter_unless_pays": {"what": {"target": 0}, "cost": "{X}"}}]),
        ),
        json!({"cost": "{X}"}),
    );
    let offer = instant(
        "Offer",
        &[],
        json!([{"pay": {"cost": [{"mana": "{X}"}], "then": [{"gain_life": {"amount": "x"}}]}}]),
    );
    let rocks = |n| vec!["Rock"; n];
    let cards = vec![tax, offer, bolt(), mana_rock("Rock", "{C}")];
    for (mana, saved) in [(3, true), (2, false)] {
        let mut t = game(cards.clone())
            .hand(A, &["Tax"])
            .hand(B, &["Bolt"])
            .field(A, &rocks(3))
            .field(B, &rocks(mana))
            .start();
        t.cast(B, "Bolt", &[Target::Player(A)]);
        t.give_priority(A);
        let tax = t.in_hand(A, "Tax");
        t.submit(Choice::Cast(tax));
        t.submit(Choice::Number(3));
        let bolt = t.options()[0].clone();
        t.submit(bolt);
        t.submit(Choice::AutoPay);
        t.resolve();
        if saved {
            t.yes();
            t.submit(Choice::AutoPay);
        }
        t.resolve_all();
        assert_eq!(t.life(A), if saved { 17 } else { 20 });
    }
    let mut t = game(cards).hand(A, &["Offer"]).field(A, &rocks(3)).start();
    t.cast(A, "Offer", &[]);
    t.resolve();
    t.yes();
    t.submit(Choice::Number(2));
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!(t.life(A), 22);
}
