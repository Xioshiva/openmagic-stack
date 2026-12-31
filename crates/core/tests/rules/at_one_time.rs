//! Damage that is dealt at the same time by several things, or to several
//! things, counts once (rule 603.2c), and cards that a discard cannot hurt.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: Json) -> Json {
    json!([{"gain_life": {"amount": n}}])
}
fn that_much() -> Json {
    gain(json!("that_much"))
}
fn with_ability(c: Json, when: Json, effects: Json) -> Json {
    with(c, json!({"abilities": [trigger(when, effects)]}))
}
/// What the triggers on the stack after combat damage bring in, and how many they are.
fn after_damage(t: &mut Table) -> (usize, i32) {
    t.until(|t| !t.game.stack().is_empty());
    let (n, before) = (t.game.stack().len(), t.life(A));
    t.resolve_all();
    (n, t.life(A) - before)
}

/// "Whenever this is dealt damage": two blockers hit it at once.
#[test]
fn dealt_damage_by_two() {
    let cards = |when: Json| {
        vec![
            with_ability(creature("Raptor", 4, 9), when, that_much()),
            creature("Ox", 2, 5),
            creature("Cow", 3, 5),
        ]
    };
    let forms = [
        (json!({"is_dealt_damage": "this"}), (1, 5)),
        (json!({"is_dealt": {"what": "this", "combat_only": true}}), (1, 5)),
        (
            json!({"any_of": [{"attacks_alone": "other"}, {"is_dealt_damage": "this"}]}),
            (1, 5),
        ),
        // "Whenever a source deals damage to this": each of them.
        (json!({"is_dealt": {"what": "this", "source": true}}), (2, 5)),
    ];
    for (when, wanted) in forms {
        let mut t = game(cards(when.clone()))
            .field(A, &["Raptor"])
            .field(B, &["Ox", "Cow"])
            .start();
        t.attack(&["Raptor"]);
        t.block(&[("Ox", "Raptor"), ("Cow", "Raptor")]);
        while t.asked() == "assign_damage" {
            t.whatever();
        }
        assert_eq!(after_damage(&mut t), wanted, "{when}");
    }
}

/// "Whenever this deals damage": to a blocker and, with trample, to the player.
#[test]
fn deals_damage_to_two() {
    let cards = |to: &str| {
        let when = json!({"deals_damage": {"source": "this", "to": to}});
        vec![
            with_ability(keywords(creature("Ram", 6, 6), &["trample"]), when, that_much()),
            creature("Ox", 0, 2),
        ]
    };
    for (to, wanted) in [("anything", (1, 6)), ("creature", (1, 4)), ("player", (1, 2))] {
        let mut t = game(cards(to)).field(A, &["Ram"]).field(B, &["Ox"]).start();
        t.attack(&["Ram"]);
        t.block(&[("Ox", "Ram")]);
        t.go_to_damage_choice();
        t.submit(Choice::Number(2));
        assert_eq!(after_damage(&mut t), wanted, "{to}");
    }
}

/// Different creatures are different events, and so is damage that comes later.
#[test]
fn not_together() {
    let when = json!({"is_dealt_damage": {"type": "creature"}});
    let sweep = instant(
        "Sweep",
        &[],
        json!([{"damage": {"amount": 1, "to": {"each": {"type": "creature"}}}}]),
    );
    let twice = json!([
        {"damage": {"amount": 1, "to": {"target": 0}}},
        {"damage": {"amount": 1, "to": {"target": 0}}}
    ]);
    let mut t = game(vec![
        with_ability(card("Shrine", json!({"types": ["enchantment"]})), when, gain(json!(1))),
        sweep,
        instant("Twice", &[a_creature()], twice),
        creature("Ox", 2, 9),
        creature("Cow", 2, 9),
    ])
    .field(A, &["Shrine"])
    .field(B, &["Ox", "Cow"])
    .hand(A, &["Sweep", "Twice"])
    .start();
    t.cast_and_resolve(A, "Sweep", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Twice", &[ox]);
    t.resolve_all();
    assert_eq!(t.life(A), 24);
}

/// The same for an ability that waits: "whenever that creature is dealt damage this turn".
#[test]
fn a_delayed_one() {
    let later = json!([{"later": {
        "when": {"is_dealt_damage": {"is": {"target": 0}}}, "until": "end_of_turn", "every": true, "do": that_much()
    }}]);
    let mut t = game(vec![
        instant("Bond", &[a_creature()], later),
        creature("Raptor", 4, 9),
        creature("Ox", 2, 5),
        creature("Cow", 3, 5),
    ])
    .field(A, &["Raptor"])
    .field(B, &["Ox", "Cow"])
    .hand(A, &["Bond"])
    .start();
    let it = t.target("Raptor");
    t.cast_and_resolve(A, "Bond", &[it]);
    t.attack(&["Raptor"]);
    t.block(&[("Ox", "Raptor"), ("Cow", "Raptor")]);
    while t.asked() == "assign_damage" {
        t.whatever();
    }
    assert_eq!(after_damage(&mut t), (1, 5));
}

// ---- Discarding ----

/// "If a spell or ability an opponent controls causes you to discard this card, put it
/// onto the battlefield with two +1/+1 counters on it instead of into your graveyard."
#[test]
fn better_not_discarded() {
    let own = json!({"instead_of_graveyard": {
        "what": "this", "to": "battlefield", "discarded": true, "by": "opponent", "counters": {"+1/+1": 2}
    }});
    let claw = instant(
        "Claw",
        &[json!({"player": "any"})],
        json!([{"discard": {"who": {"target": 0}, "count": 1}}]),
    );
    let mut t = game(vec![
        with(creature("Pod", 3, 3), json!({"abilities": [own]})),
        claw,
        watcher("Eye", json!({"discards": "any"})),
    ])
    .field(A, &["Eye"])
    .hand(A, &["Claw", "Pod"])
    .hand(B, &["Pod"])
    .start();
    t.cast_and_resolve(A, "Claw", &[Target::Player(B)]);
    t.resolve_all();
    let pod = t.on_field("Pod");
    assert_eq!(
        (t.pt("Pod"), t.game.characteristics(pod).unwrap().controller),
        ((5, 5), B)
    );
    assert_eq!(t.game.object(pod).unwrap().owner, B);
    assert_eq!(t.life(A), 21, "it was discarded all the same");
}

/// The player's own effect does not help.
#[test]
fn discarded_by_the_owner() {
    let own =
        json!({"instead_of_graveyard": {"what": "this", "to": "battlefield", "discarded": true, "by": "opponent"}});
    let rummage = instant("Rummage", &[], json!([{"discard": {"count": 1}}]));
    let mut t = game(vec![with(creature("Pod", 3, 3), json!({"abilities": [own]})), rummage])
        .hand(A, &["Rummage", "Pod"])
        .start();
    t.cast_and_resolve(A, "Rummage", &[]);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Pod") && !t.lives("Pod"));
}

// ---- Paying any number of times ----

/// "You may pay {1}{W} any number of times. When you pay this cost one or more times,
/// put that many counters on this."
#[test]
fn paying_any_number_of_times() {
    let then = json!([{"when_you_do": {"effects": [
        {"put_counters": {"on": "this", "kind": "+1/+1", "count": "x"}},
        {"damage": {"amount": 1, "to": {"target": 0}}}
    ], "targets": [{"what": "any_target", "min": 0, "max": "x"}]}}]);
    let pay = json!([{"pay": {"cost": [{"mana_x_times": "{1}{W}"}, "nonzero_x"], "then": then}}]);
    let hero = with_ability(creature("Hero", 1, 1), json!({"enters": "this"}), pay);
    let cards = vec![with(hero, json!({"cost": "{0}"})), mana_rock("Pearl", "{W}")];
    let start = |rocks: usize| {
        let mut t = game(cards.clone())
            .field(A, &vec!["Pearl"; rocks])
            .hand(A, &["Hero"])
            .start();
        t.cast(A, "Hero", &[]);
        t.resolve();
        t.until(|t| t.asked() == "may_pay" || t.has_priority() && t.game.stack().is_empty());
        t
    };
    let mut t = start(5);
    t.yes();
    assert_eq!(t.asked(), "choose_x");
    assert_eq!(t.options(), [Choice::Number(1), Choice::Number(2)]);
    t.submit(Choice::Number(2));
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(Target::Player(B)));
    t.submit(Choice::Done);
    t.resolve_all();
    assert_eq!((t.pt("Hero"), t.life(B)), ((3, 3), 19));
    // One mana is not enough, and "no" is no payment.
    assert_eq!(start(1).pt("Hero"), (1, 1));
    let mut t = start(2);
    t.no();
    assert!(t.has_priority() && t.game.stack().is_empty());
}
