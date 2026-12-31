//! Exchanging control (rules 701.12a, 701.12b), and changing one or all
//! targets of something (rules 115.7a, 115.7b).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// "Exchange control of two target permanents. If nothing changed hands, gain
/// 1 life."
fn swap() -> Json {
    let spell = json!({
        "targets": [{"what": {"permanent": "any"}, "min": 2, "max": 2}],
        "effects": [
            {"exchange_control": [{"target": 0}]},
            {"if": {"is": {"not": {"at_least": [{"count_sel": "last"}, 1]}}, "then": [{"gain_life": {"amount": 1}}]}}
        ]
    });
    card("Swap", json!({"types": ["instant"], "spell": spell}))
}
fn murder() -> Json {
    instant("Murder", &[a_creature()], json!([{"destroy": {"target": 0}}]))
}
fn who(t: &Table, name: &str) -> PlayerId {
    t.game.controller(t.on_field(name)).unwrap()
}

#[test]
fn two_creatures() {
    let mut t = game(vec![creature("Bear", 2, 2), creature("Ox", 2, 4), swap(), murder()])
        .field(A, &["Bear"])
        .field(B, &["Ox"])
        .hand(A, &["Swap", "Murder"])
        .start();
    let both = [t.target("Bear"), t.target("Ox")];
    t.cast_and_resolve(A, "Swap", &both);
    assert_eq!((who(&t, "Bear"), who(&t, "Ox")), (B, A));
    assert_eq!(t.life(A), 20);
    // It is new for its controller (rule 302.6).
    t.go_to_attackers();
    assert_eq!((t.game.turn(), t.player_to_act()), (2, B));
    t.submit(Choice::Done);
    // It belongs to its owner all the same.
    t.cast_and_resolve(A, "Murder", &[both[0]]);
    assert!(t.in_graveyard(A, "Bear"));
}

/// Without a real exchange nothing happens: with one player, or if one of them is gone.
#[test]
fn nothing_to_exchange() {
    let start = |field: &[&str]| {
        game(vec![creature("Bear", 2, 2), creature("Ox", 2, 4), swap(), murder()])
            .field(A, field)
            .field(B, &["Ox"])
            .hand(A, &["Swap"])
            .hand(B, &["Murder"])
            .start()
    };
    let mut t = start(&["Bear", "Bear"]);
    let bears: Vec<Target> = t.all_on_field("Bear").into_iter().map(Target::Object).collect();
    t.cast_and_resolve(A, "Swap", &bears);
    assert_eq!(t.life(A), 21);
    let mut t = start(&["Bear"]);
    let both = [t.target("Bear"), t.target("Ox")];
    t.cast(A, "Swap", &both);
    t.cast(B, "Murder", &both[..1]);
    t.resolve_all();
    assert_eq!((who(&t, "Ox"), t.life(A)), (B, 21));
}

/// The latest exchange counts.
#[test]
fn back_and_forth() {
    let mut t = game(vec![creature("Bear", 2, 2), creature("Ox", 2, 4), swap()])
        .field(A, &["Bear"])
        .field(B, &["Ox"])
        .hand(A, &["Swap", "Swap", "Swap"])
        .start();
    let both = [t.target("Bear"), t.target("Ox")];
    for (bear, ox) in [(B, A), (A, B), (B, A)] {
        t.cast_and_resolve(A, "Swap", &both);
        assert_eq!((who(&t, "Bear"), who(&t, "Ox")), (bear, ox));
    }
}

/// "Whenever an opponent casts a spell, you may exchange control of this creature and
/// that spell. If you do, you may choose new targets for the spell."
#[test]
fn a_creature_for_a_spell() {
    let chimera = with(
        creature("Chimera", 3, 3),
        json!({"abilities": [trigger(
            json!({"casts_spell": {"who": "opponent"}}),
            json!([{"may": {"do": [
                {"exchange_control": ["this", "that"]},
                {"new_targets": "that"}
            ]}}])
        )]}),
    );
    let bolt = instant(
        "Bolt",
        &[json!("any_target")],
        json!([{"damage": {"to": {"target": 0}, "amount": 3}}, {"gain_life": {"amount": 1}}]),
    );
    let start = |name: &str, targets: &[Target]| {
        let mut t = game(vec![chimera.clone(), bolt.clone(), creature("Bear", 2, 2)])
            .field(B, &["Chimera"])
            .hand(A, &[name])
            .start();
        t.cast(A, name, targets);
        t.until(|t| t.asked() == "may");
        t.yes();
        t
    };
    let mut t = start("Bear", &[]);
    t.resolve_all();
    assert_eq!((who(&t, "Bear"), who(&t, "Chimera")), (B, A));
    let mut t = start("Bolt", &[Target::Player(B)]);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("new_target", B));
    t.submit(Choice::Target(Target::Player(A)));
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (17, 21));
}

/// "Change a target of target spell to this creature."
#[test]
fn one_target() {
    let kite = with(
        creature("Kite", 0, 4),
        json!({"abilities": [{"activated": {"cost": [{"pay_life": 2}], "do": {
            "targets": [{"what": {"spell": "any"}}],
            "effects": [{"change_targets": {"of": {"target": 0}, "to": "this", "one": true}}]
        }}}]}),
    );
    let both = card(
        "Both",
        json!({"types": ["instant"], "spell": {
            "targets": [{"what": a_creature()}, {"what": {"permanent": "any"}}],
            "effects": [
                {"damage": {"to": {"target": 0}, "amount": 1}},
                {"put_counters": {"on": {"target": 1}, "kind": "shell"}}
            ]
        }}),
    );
    for first in [true, false] {
        let mut t = game(vec![kite.clone(), both.clone(), creature("Bear", 2, 2)])
            .field(A, &["Bear"])
            .field(B, &["Kite"])
            .hand(A, &["Both"])
            .start();
        let (bear, kite) = (t.target("Bear"), t.target("Kite"));
        t.cast(A, "Both", &[bear, bear]);
        let spell = Target::Object(t.game.stack()[0].id);
        t.activate(B, "Kite", &[spell]);
        t.until(|t| t.asked() == "new_target");
        assert_eq!(t.options(), [bear, kite].map(Choice::Target));
        t.submit(Choice::Target(if first { kite } else { bear }));
        // With the first one changed the second has to stay, and otherwise it changes.
        t.resolve_all();
        let hurt = [t.object("Kite").damage, t.object("Bear").damage];
        let shell = ["Kite", "Bear"].map(|n| t.object(n).counters.contains_key("shell"));
        if first {
            assert_eq!((hurt, shell), ([1, 0], [false, true]));
        } else {
            assert_eq!((hurt, shell), ([0, 1], [true, false]));
        }
    }
}

/// Each new target leaves enough for the others: the only other creature with
/// flying has to be the second one.
#[test]
fn it_looks_ahead() {
    let both = card(
        "Both",
        json!({"types": ["instant"], "spell": {
            "targets": [
                {"what": a_creature()},
                {"what": {"permanent": {"all": [{"type": "creature"}, {"keyword": "flying"}]}}, "another": true}
            ],
            "effects": [{"destroy": {"target": 0}}, {"return_to_hand": {"target": 1}}]
        }}),
    );
    let force = instant(
        "Force",
        &[json!({"spell": "any"})],
        json!([{"change_targets": {"of": {"target": 0}}}]),
    );
    let mut t = game(vec![
        both,
        force,
        creature("Bear", 2, 2),
        keywords(creature("Bat", 1, 1), &["flying"]),
        keywords(creature("Owl", 1, 1), &["flying"]),
    ])
    .field(A, &["Bear", "Bat", "Owl"])
    .hand(A, &["Both", "Force"])
    .start();
    let (bear, bat) = (t.target("Bear"), t.target("Bat"));
    t.cast(A, "Both", &[bear, bat]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Force", &[spell]);
    t.resolve();
    // The bat is the only one that can go first, so nobody is asked.
    t.resolve_all();
    assert!(t.lives("Bear") && t.in_graveyard(A, "Bat"));
    t.in_hand(A, "Owl");
}
