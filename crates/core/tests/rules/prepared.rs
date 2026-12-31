//! Preparation cards (rule 723), and copies of cards that are cast (rule 707.12).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// A 2/2 with the spell "Bite" that costs {1}: "you gain 3 life".
fn eater(kind: &str, abilities: Json) -> Json {
    let bite = json!({"name": "Bite", "types": [kind], "cost": "{1}",
        "spell": {"effects": [{"gain_life": {"amount": 3}}]}});
    let c = json!({"cost": "{2}", "layout": "prepare", "faces": [bite], "abilities": abilities});
    with(creature("Eater", 2, 2), c)
}
fn enters_prepared() -> Json {
    json!([{"enters_with": {"prepared": true}}])
}
fn removal() -> Json {
    instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]))
}
fn ready(name: &str) -> Json {
    instant(name, &[a_creature()], json!([{"prepare": {"target": 0}}]))
}
fn prepared(t: &Table, name: &str) -> bool {
    t.now(name).marks.contains("prepared")
}
/// Who can cast the spell now.
fn can(t: &mut Table, p: PlayerId) -> bool {
    t.give_priority(p);
    !t.ways("Bite").is_empty()
}
fn start(kind: &str, abilities: Json, hand: &[&str]) -> Table {
    let steal = instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let nope = instant("Nope", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let clone = with(
        creature("Clone", 0, 0),
        json!({"cost": "{0}", "abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    );
    let cards = vec![
        eater(kind, abilities),
        removal(),
        ready("Ready"),
        steal,
        nope,
        clone,
        mana_rock("Rock", "{C}{C}{C}{C}"),
    ];
    let mut t = game(cards)
        .field(A, &["Rock"])
        .field(B, &["Rock"])
        .hand(A, hand)
        .hand(B, &["Kill", "Steal", "Nope"])
        .start();
    t.to(Step::PrecombatMain);
    t
}

/// Rule 723.3c: while it is prepared, a copy of its spell can be cast, once.
#[test]
fn one_copy_is_cast() {
    let mut t = start("sorcery", enters_prepared(), &["Eater"]);
    assert!(!can(&mut t, A), "the card itself can't be the spell (rule 723.3)");
    t.cast_and_resolve(A, "Eater", &[]);
    assert!(prepared(&t, "Eater"));
    assert_eq!(t.game.exile().len(), 1);
    assert_eq!(t.ways("Bite"), [("Bite".to_string(), "prepared".to_string())]);
    t.cast_by(A, "Bite", "prepared");
    // It is cast, so the permanent is not prepared any more.
    assert!(!prepared(&t, "Eater") && !can(&mut t, A));
    t.resolve_all();
    assert_eq!((t.life(A), t.game.exile().len()), (23, 0));
    assert!(t.game.player(A).graveyard.is_empty());
}

/// It follows the usual timing: a sorcery only in the main phase.
#[test]
fn the_usual_timing() {
    for (kind, now) in [("sorcery", false), ("instant", true)] {
        let mut t = start(kind, enters_prepared(), &["Eater"]);
        t.cast_and_resolve(A, "Eater", &[]);
        t.go_to_turn(3, Step::Upkeep);
        assert_eq!(can(&mut t, A), now, "{kind}");
        assert!(!can(&mut t, B), "only whoever controls the permanent");
    }
}

/// Rule 723.3a: being prepared twice does nothing, and only something with such a
/// spell can be prepared.
#[test]
fn only_once_and_only_with_a_spell() {
    let mut t = start("instant", json!([]), &["Eater", "Ready", "Ready", "Ready", "Clone"]);
    t.cast_and_resolve(A, "Eater", &[]);
    assert!(!prepared(&t, "Eater"));
    let it = t.target("Eater");
    for _ in 0..2 {
        t.cast_and_resolve(A, "Ready", &[it]);
        assert!(prepared(&t, "Eater"));
        assert_eq!(t.game.exile().len(), 1);
    }
    let mut t = start("instant", json!([]), &["Clone", "Ready"]);
    t.cast(A, "Clone", &[]);
    t.resolve_all();
    assert!(!t.lives("Clone"));
}

/// The copy stays only as long as the prepared permanent, also in response.
#[test]
fn it_is_gone_with_the_permanent() {
    let mut t = start("instant", enters_prepared(), &["Eater"]);
    t.cast_and_resolve(A, "Eater", &[]);
    let it = t.target("Eater");
    t.cast_and_resolve(B, "Kill", &[it]);
    assert!(t.game.exile().is_empty() && !can(&mut t, A));
}

/// Whoever controls the permanent may cast the copy.
#[test]
fn stolen_with_its_spell() {
    let mut t = start("instant", enters_prepared(), &["Eater"]);
    t.cast_and_resolve(A, "Eater", &[]);
    let it = t.target("Eater");
    t.cast_and_resolve(B, "Steal", &[it]);
    assert!(!can(&mut t, A) && can(&mut t, B));
    t.cast_by(B, "Bite", "prepared");
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 23));
    assert!(!prepared(&t, "Eater"));
}

/// Rule 601.2i: it is enough that the spell was cast.
#[test]
fn a_countered_copy() {
    let mut t = start("instant", enters_prepared(), &["Eater"]);
    t.cast_and_resolve(A, "Eater", &[]);
    t.cast_by(A, "Bite", "prepared");
    let it = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(B, "Nope", &[it]);
    assert!(!prepared(&t, "Eater") && !can(&mut t, A));
    assert_eq!((t.life(A), t.game.exile().len()), (20, 0));
}

/// Rule 723.2b: the spell is a part of what a copy of the permanent copies.
#[test]
fn a_clone_has_its_own() {
    let mut t = start("instant", enters_prepared(), &["Eater", "Clone"]);
    t.cast_and_resolve(A, "Eater", &[]);
    t.cast(A, "Clone", &[]);
    t.resolve();
    t.whatever();
    let both = t.all_on_field("Eater");
    assert_eq!((both.len(), t.game.exile().len()), (2, 2));
    t.cast_by(A, "Bite", "prepared");
    t.resolve_all();
    let left = both.iter().filter(|id| t.game.object(**id).unwrap().prepared.is_some());
    assert_eq!(left.count(), 1);
    assert!(can(&mut t, A));
}

/// An imprinted card is copied each time, and the copy is not a card in exile.
#[test]
fn a_scepter() {
    let kept = json!({"cards_in": {"zone": "exile", "who": "each_player", "filter": "exiled_with_this"}});
    let scepter = card(
        "Scepter",
        json!({"types": ["artifact"], "abilities": [
            trigger(json!({"enters": "this"}), json!([
                {"pick": {"from": {"cards_in": {"zone": "hand", "who": "you"}}}}, {"exile": "last"}
            ])),
            {"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [
                {"copy_cards": {"what": kept}}, {"cast": {"what": "last", "free": true}}
            ]}}}
        ]}),
    );
    let bolt = with(
        instant(
            "Bolt",
            &[json!("any_target")],
            json!([{"damage": {"to": {"target": 0}, "amount": 3}}]),
        ),
        json!({"cost": "{9}"}),
    );
    let mut t = game(vec![scepter, bolt]).hand(A, &["Scepter", "Bolt"]).start();
    t.cast(A, "Scepter", &[]);
    t.resolve_all();
    t.until(|t| t.asked() == "priority" && t.game.stack().is_empty());
    for (say_yes, life) in [(true, 17), (false, 17), (true, 14)] {
        t.activate(A, "Scepter", &[]);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.game.exile().len()), ("may_cast", 2));
        if say_yes {
            t.submit(t.options()[0].clone());
            t.until(|t| t.options().contains(&Choice::Target(Target::Player(B))));
            t.submit(Choice::Target(Target::Player(B)));
        } else {
            t.submit(Choice::No);
        }
        t.whatever();
        t.resolve_all();
        assert_eq!((t.life(B), t.game.exile().len()), (life, 1));
        assert!(t.game.player(A).graveyard.is_empty());
    }
}
