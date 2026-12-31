//! Assist (rule 702.132), and spells that come back every turn: epic (702.50) and
//! paradigm (702.192).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn does(name: &str, targets: &[Json], effects: Json) -> Json {
    instant(name, targets, effects)
}
fn numbers(t: &Table) -> Vec<u32> {
    let of = |c: &Choice| match c {
        Choice::Number(n) => *n,
        c => panic!("{c:?}"),
    };
    t.options().iter().map(of).collect()
}
fn wound() -> Json {
    json!([{"damage": {"amount": 3, "to": {"target": 0}}}])
}
fn big(cost: &str) -> Json {
    let c = does("Big", &[json!({"player": "any"})], wound());
    with(c, json!({"cost": cost, "keywords": ["assist"]}))
}
fn rocks() -> Vec<Json> {
    let only = json!([{"activated": {"cost": ["tap"], "do": {"effects": [
        {"add_mana": {"mana": ["{G}"], "rule": {"only": {"spell": {"type": "creature"}}}}}]}}}]);
    vec![
        mana_rock("Ruby", "{R}"),
        mana_rock("Jet", "{B}"),
        card("Grove", json!({"types": ["land"], "abilities": only})),
    ]
}

/// The caster asks somebody, who says how much they pay.
#[test]
fn another_player_pays_a_part() {
    for (paid, rest) in [(0, 3), (1, 2), (2, 1)] {
        let mut t = game([rocks(), vec![big("{2}{R}")]].concat())
            .players(3)
            .field(A, &["Ruby", "Ruby", "Ruby"])
            .field(B, &["Jet", "Jet", "Jet"])
            .hand(A, &["Big"])
            .start();
        t.submit(Choice::Cast(t.in_hand(A, "Big")));
        t.submit(Choice::Target(Target::Player(C)));
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("assist", A));
        // C has nothing to pay with.
        assert_eq!(t.options(), [Choice::Done, Choice::Target(Target::Player(B))]);
        t.submit(Choice::Target(Target::Player(B)));
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("assist", B));
        assert_eq!(numbers(&t), [0, 1, 2], "only the generic mana");
        t.submit(Choice::Number(paid));
        if paid > 0 {
            assert_eq!((t.asked().as_str(), t.player_to_act()), ("pay_mana", B));
            t.submit(Choice::AutoPay);
        }
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("pay_mana", A));
        t.submit(Choice::AutoPay);
        let tapped = |t: &Table, name: &str| {
            t.all_on_field(name)
                .iter()
                .filter(|id| t.game.object(**id).unwrap().tapped)
                .count()
        };
        assert_eq!((tapped(&t, "Jet"), tapped(&t, "Ruby")), (paid as usize, rest));
        t.resolve_all();
        assert_eq!(t.life(C), 17);
    }
}

/// A spell that only works with help can be tried. Without the help it is taken
/// back, and not offered again at once.
#[test]
fn it_is_too_much_alone() {
    let start = |cards: &[&str]| {
        game([rocks(), vec![big("{2}{R}")]].concat())
            .field(A, &["Ruby"])
            .field(B, cards)
            .hand(A, &["Big"])
            .start()
    };
    let cast = |t: &mut Table| {
        t.submit(Choice::Cast(t.in_hand(A, "Big")));
        t.submit(Choice::Target(Target::Player(B)));
        t.submit(Choice::Target(Target::Player(B)));
    };
    assert!(!start(&["Jet"]).castable("Big"));
    let mut t = start(&["Jet", "Jet"]);
    assert!(t.castable("Big"));
    cast(&mut t);
    t.submit(Choice::Number(2));
    t.submit(Choice::AutoPay);
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!(t.life(B), 17);

    let mut t = start(&["Jet", "Jet"]);
    cast(&mut t);
    t.submit(Choice::Number(1));
    t.submit(Choice::AutoPay);
    assert!(t.has_priority() && t.game.stack().is_empty());
    assert!(t.holds(A, "Big") && !t.castable("Big"));
    assert!(t
        .all_on_field("Jet")
        .iter()
        .all(|id| !t.game.object(*id).unwrap().tapped));
}

/// They choose X with the help in mind. Mana that is only for creature spells
/// helps with those. What others paid was spent on the spell as well.
#[test]
fn x_and_special_mana() {
    let x = json!([{"gain_life": {"amount": "x"}}, {"gain_life": {"amount": "colors_spent"}}]);
    let x = with(does("Xs", &[], x), json!({"cost": "{X}{R}", "keywords": ["assist"]}));
    let mut t = game([rocks(), vec![x]].concat())
        .field(A, &["Ruby", "Ruby"])
        .field(B, &["Jet", "Jet", "Grove"])
        .hand(A, &["Xs"])
        .start();
    t.submit(Choice::Cast(t.in_hand(A, "Xs")));
    assert_eq!(numbers(&t), [0, 1, 2, 3]);
    t.submit(Choice::Number(2));
    t.submit(Choice::Target(Target::Player(B)));
    assert_eq!(numbers(&t), [0, 1, 2]);
    t.submit(Choice::Number(1));
    t.submit(Choice::AutoPay);
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!(t.life(A), 20 + 2 + 2);

    let giant = with(
        creature("Giant", 7, 7),
        json!({"cost": "{1}{R}", "keywords": ["assist"]}),
    );
    let mut t = game([rocks(), vec![giant]].concat())
        .field(A, &["Ruby"])
        .field(B, &["Grove"])
        .hand(A, &["Giant"])
        .start();
    t.submit(Choice::Cast(t.in_hand(A, "Giant")));
    t.submit(Choice::Target(Target::Player(B)));
    t.submit(Choice::Number(1));
    t.submit(Choice::AutoPay);
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert!(t.lives("Giant"));
}

/// Whoever leaves while being asked does not stop the spell.
#[test]
fn the_other_player_leaves() {
    let mut t = game([rocks(), vec![big("{1}{R}")]].concat())
        .players(3)
        .field(A, &["Ruby", "Ruby"])
        .field(B, &["Jet"])
        .hand(A, &["Big"])
        .start();
    t.submit(Choice::Cast(t.in_hand(A, "Big")));
    t.submit(Choice::Target(Target::Player(C)));
    t.submit(Choice::Target(Target::Player(B)));
    t.leave(B);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("pay_mana", A));
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!(t.life(C), 17);
}

// ---- Epic ----

fn epic() -> Json {
    with(
        does("Saga", &[json!({"player": "any"})], wound()),
        json!({"keywords": ["epic"]}),
    )
}
fn gain() -> Json {
    does("Gain", &[], json!([{"gain_life": {"amount": 1}}]))
}

/// Rule 702.50a, b: every upkeep a copy with new targets, no other spells.
#[test]
fn epic_for_the_rest_of_the_game() {
    let mut t = game(vec![epic(), gain()])
        .players(3)
        .hand(A, &["Saga", "Gain"])
        .hand(B, &["Gain"])
        .library_size(A, 30)
        .start();
    t.cast_and_resolve(A, "Saga", &[Target::Player(B)]);
    assert_eq!(t.life(B), 17);
    assert!(t.in_graveyard(A, "Saga"));
    t.give_priority(A);
    assert!(!t.castable("Gain"));
    t.give_priority(B);
    assert!(t.castable("Gain"));
    for (turn, at) in [(4, B), (7, C), (10, C)] {
        t.until(|t| t.game.turn() == turn);
        t.to(Step::Upkeep);
        assert_eq!(t.game.stack().len(), 1, "the ability");
        t.resolve();
        assert_eq!(t.asked(), "new_target", "turn {turn}: {:?}", t.log);
        t.submit(Choice::Target(Target::Player(at)));
        assert_eq!(t.game.stack().len(), 1, "the copy");
        t.resolve_all();
    }
    assert_eq!((t.life(B), t.life(C)), (14, 14));
    t.give_priority(A);
    assert!(!t.castable("Gain"));
}

// ---- Paradigm ----

fn paradigm() -> Json {
    with(
        does("Lesson", &[json!({"player": "any"})], wound()),
        json!({"cost": "{1}", "keywords": ["paradigm"]}),
    )
}

/// Rule 702.192a: only the first one sets it off, also if the card is not in
/// exile any more.
#[test]
fn paradigm_every_main_phase() {
    let fetch = does(
        "Fetch",
        &[json!({"card_in": {"zone": "exile", "filter": "any"}})],
        json!([{"return_to_hand": {"target": 0}}]),
    );
    let mut t = game([rocks(), vec![paradigm(), fetch]].concat())
        .field(A, &["Ruby"])
        .hand(A, &["Lesson", "Lesson", "Fetch"])
        .start();
    t.cast_and_resolve(A, "Lesson", &[Target::Player(B)]);
    assert!(t.in_exile("Lesson"));
    let card = t.game.view(A).exile[0].id;
    t.cast_and_resolve(A, "Fetch", &[Target::Object(card)]);
    assert!(!t.in_exile("Lesson"));
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.game.stack().is_empty(), "not the turn of A");
    for (turn, take) in [(3, true), (5, false), (7, true)] {
        let before = t.life(B);
        t.go_to_turn(turn, Step::PrecombatMain);
        t.resolve();
        assert_eq!(t.asked(), "may_cast");
        if take {
            t.submit(Choice::Cast(match &t.options()[0] {
                Choice::Cast(id) => *id,
                c => panic!("{c:?}"),
            }));
            t.submit(Choice::Target(Target::Player(B)));
        } else {
            t.no();
        }
        t.resolve_all();
        assert_eq!(t.life(B), before - if take { 3 } else { 0 });
        assert!(!t.in_exile("Lesson"), "the copy is gone");
    }
}

/// The second one from the hand only does what it says.
#[test]
fn paradigm_only_for_the_first_one() {
    let mut t = game([rocks(), vec![paradigm()]].concat())
        .field(A, &["Ruby", "Ruby"])
        .field(B, &["Ruby"])
        .hand(A, &["Lesson", "Lesson"])
        .hand(B, &["Lesson"])
        .start();
    for (p, at) in [(A, B), (A, B), (B, A)] {
        t.cast(p, "Lesson", &[Target::Player(at)]);
        t.resolve();
    }
    assert_eq!((t.life(A), t.life(B)), (17, 14));
    // B has one of their own.
    for turn in [2, 3] {
        t.go_to_turn(turn, Step::PrecombatMain);
        assert_eq!(t.game.stack().len(), 1);
        t.resolve();
        assert_eq!(t.player_to_act(), if turn == 2 { B } else { A });
        t.no();
    }
}
