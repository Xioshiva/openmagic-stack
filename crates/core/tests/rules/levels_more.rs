//! Classes (717), level up (711), Spacecraft (722) and Cases (720) with older rules: copies,
//! counters, lost abilities, blinking, phasing and other sizes.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: i32) -> Json {
    json!({"gain_life": {"amount": n}})
}
fn on_it(name: &str, effects: Json) -> Json {
    instant(name, &[json!({"permanent": "any"})], effects)
}
fn marked(word: &str) -> Json {
    json!({"matches": ["this", {"marked": word}]})
}
fn mark(word: &str) -> Json {
    json!({"modify": {"what": "this", "gives": [{"mark": word}], "until": "forever"}})
}
/// Level 2: creatures you control get +1/+0. Level 3: when it becomes that, 5 life.
fn class() -> Json {
    let level = |n: i32, only_if: Json| {
        json!({"activated": {"cost": [{"mana": "{0}"}], "called": "class_level", "sorcery_speed": true, "if": only_if,
            "do": {"effects": [mark(&format!("level {n}"))]}}})
    };
    let mine = json!({"all": [{"type": "creature"}, {"controller": "you"}]});
    card(
        "Class",
        json!({"cost": "{0}", "types": ["enchantment"], "subtypes": ["Class"], "abilities": [
            level(2, json!({"not": marked("level 2")})),
            {"static": {"affects": mine, "gives": [{"add_pt": [1, 0]}], "if": marked("level 2")}},
            level(3, json!({"all": [marked("level 2"), {"not": marked("level 3")}]})),
            trigger(json!({"becomes": {"what": "this", "word": "level 3"}}), json!([gain(5)])),
        ]}),
    )
}
/// Levels 1 and 2: 4/4 with flying. From level 3 on: 8/8 with trample.
fn student() -> Json {
    let level = |n: i32| json!({"at_least": [{"counters_on": {"on": "this", "kind": "level"}}, n]});
    let low = json!({"all": [level(1), {"not": level(3)}]});
    let gives = |g: Json, when: Json| json!({"static": {"affects": "this", "gives": g, "if": when}});
    with(
        creature("Student", 1, 1),
        json!({"cost": "{0}", "keywords": [{"level_up": "{0}"}], "abilities": [
            gives(json!([{"set_pt": [4, 4]}, {"add_keyword": "flying"}]), low),
            gives(json!([{"set_pt": [8, 8]}, {"add_keyword": "trample"}]), level(3)),
        ]}),
    )
}
/// With 5 or more counters it is a 6/6 creature with flying.
fn ship() -> Json {
    let ready = json!({"at_least": [{"counters_on": {"on": "this", "kind": "charge"}}, 5]});
    let gives = json!([{"add_type": "creature"}, {"set_pt": [6, 6]}, {"add_keyword": "flying"}]);
    card(
        "Ship",
        json!({"types": ["artifact"], "subtypes": ["Spacecraft"], "keywords": ["station"], "abilities": [
            {"static": {"affects": "this", "gives": gives, "if": ready}}
        ]}),
    )
}
fn twin() -> Json {
    on_it("Twin", json!([{"create_copy": {"of": {"target": 0}}}]))
}
/// Exiles it and brings it back.
fn blink() -> Json {
    on_it(
        "Blink",
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    )
}
fn level_up(t: &mut Table, name: &str, times: usize) {
    for _ in 0..times {
        t.activate(A, name, &[]);
        t.resolve_all();
    }
}
fn number(t: &Table, name: &str, kind: &str) -> u32 {
    t.object(name).counters.get(kind).copied().unwrap_or(0)
}

/// A level is not copied (717.2b), and a Class that comes back is a new one.
#[test]
fn a_new_class_starts_again() {
    let mut t = game(vec![class(), twin(), blink(), creature("Bear", 2, 2)])
        .field(A, &["Class", "Bear"])
        .hand(A, &["Twin", "Blink"])
        .start();
    level_up(&mut t, "Class", 2);
    assert_eq!((t.pt("Bear"), t.life(A)), ((3, 2), 25));
    assert!(t.activations("Class").is_empty());
    let (old, it) = (t.on_field("Class"), t.target("Class"));
    t.cast_and_resolve(A, "Twin", &[it]);
    assert_eq!(t.pt("Bear"), (3, 2));
    let new = *t.all_on_field("Class").iter().find(|id| **id != old).unwrap();
    assert_eq!((t.activations_of(old).len(), t.activations_of(new).len()), (0, 1));
    t.submit(t.activations_of(new)[0].clone());
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (4, 2));
    t.cast_and_resolve(A, "Blink", &[it]);
    assert_eq!((t.pt("Bear"), t.life(A)), ((3, 2), 25));
}

/// It keeps its level while it has no abilities (717.2b), while it is phased out, and if it
/// becomes a copy of something else for a while.
#[test]
fn a_class_keeps_its_level() {
    let hush = on_it(
        "Hush",
        json!([{"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"]}}]),
    );
    let mist = on_it("Mist", json!([{"phase_out": {"what": {"target": 0}}}]));
    let shift = instant(
        "Shift",
        &[json!({"permanent": "any"}), json!({"permanent": "any"})],
        json!([{"become_copy": {"what": {"target": 0}, "of": {"target": 1}, "until": "end_of_turn"}}]),
    );
    let mut t = game(vec![
        class(),
        hush,
        mist,
        shift,
        mana_rock("Rock", "{C}"),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Class", "Bear", "Rock"])
    .hand(A, &["Hush", "Mist", "Shift"])
    .start();
    level_up(&mut t, "Class", 1);
    let (it, rock) = (t.target("Class"), t.target("Rock"));
    t.cast_and_resolve(A, "Hush", &[it]);
    assert_eq!((t.pt("Bear"), t.activations("Class").len()), ((2, 2), 0));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.pt("Bear"), (3, 2));
    t.cast_and_resolve(A, "Shift", &[it, rock]);
    assert_eq!(t.pt("Bear"), (2, 2));
    t.go_to_turn(5, Step::PrecombatMain);
    assert_eq!(t.pt("Bear"), (3, 2));
    t.cast_and_resolve(A, "Mist", &[it]);
    assert_eq!(t.pt("Bear"), (2, 2));
    t.go_to_turn(7, Step::PrecombatMain);
    assert_eq!(t.pt("Bear"), (3, 2));
    level_up(&mut t, "Class", 1);
    assert_eq!(t.life(A), 25);
}

/// The size of a level has the time at which the creature came (613.7a): what sets another
/// size later wins, also over levels that it gets after that, and counters come on top.
#[test]
fn another_size() {
    let frog = instant(
        "Frog",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"set_pt": [1, 1]}]}}]),
    );
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
    );
    let mut t = game(vec![student(), frog, grow])
        .field(A, &["Student"])
        .hand(A, &["Frog", "Grow"])
        .start();
    level_up(&mut t, "Student", 1);
    let it = t.target("Student");
    assert_eq!(
        (t.pt("Student"), t.now("Student").has(&Keyword::Flying)),
        ((4, 4), true)
    );
    t.cast_and_resolve(A, "Frog", &[it]);
    assert_eq!(
        (t.pt("Student"), t.now("Student").has(&Keyword::Flying)),
        ((1, 1), true)
    );
    level_up(&mut t, "Student", 2);
    let now = t.now("Student");
    assert!(now.has(&Keyword::Trample) && !now.has(&Keyword::Flying));
    assert_eq!(t.pt("Student"), (1, 1));
    t.cast_and_resolve(A, "Grow", &[it]);
    assert_eq!(t.pt("Student"), (2, 2));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.pt("Student"), (9, 9));
}

/// Level counters are counters: they are doubled and can be moved or taken away, and a copy
/// has none of them.
#[test]
fn counters_are_levels() {
    let double = card(
        "Double",
        json!({"types": ["enchantment"], "abilities": [{"change_counters": {"on": {"controller": "you"}, "times": 2}}]}),
    );
    let less = on_it(
        "Less",
        json!([{"remove_counters": {"from": {"target": 0}, "kind": "level", "count": 1}}]),
    );
    let mut t = game(vec![student(), double, less, twin()])
        .field(A, &["Student", "Double"])
        .hand(A, &["Less", "Twin", "Less"])
        .start();
    level_up(&mut t, "Student", 2);
    assert_eq!((number(&t, "Student", "level"), t.pt("Student")), (4, (8, 8)));
    let it = t.target("Student");
    t.cast_and_resolve(A, "Less", &[it]);
    assert_eq!(t.pt("Student"), (8, 8));
    t.cast_and_resolve(A, "Less", &[it]);
    assert_eq!(t.pt("Student"), (4, 4));
    t.cast_and_resolve(A, "Twin", &[it]);
    let mut sizes: Vec<_> = t
        .all_on_field("Student")
        .iter()
        .map(|id| t.game.characteristics(*id).unwrap().power)
        .collect();
    sizes.sort();
    assert_eq!(sizes, [Some(1), Some(4)]);
}

/// Everything except the abilities of the level is gone in combat too: a flyer that loses
/// its level after blocks stays unblocked, and a creature with too much damage for its old
/// size dies.
#[test]
fn a_level_is_lost_in_combat() {
    let less = on_it(
        "Less",
        json!([{"remove_counters": {"from": {"target": 0}, "kind": "level", "count": 1}}]),
    );
    let bolt = instant(
        "Bolt",
        &[a_creature()],
        json!([{"damage": {"to": {"target": 0}, "amount": 3}}]),
    );
    let mut t = game(vec![student(), less, bolt])
        .field(A, &["Student"])
        .hand(B, &["Less", "Bolt"])
        .start();
    level_up(&mut t, "Student", 1);
    let it = t.target("Student");
    t.cast_and_resolve(B, "Bolt", &[it]);
    assert!(t.lives("Student"));
    t.cast_and_resolve(B, "Less", &[it]);
    assert!(t.in_graveyard(A, "Student"));
}

// ---- Spacecraft ----

/// A creature that has just come can help, one without power does nothing, and what helps
/// is tapped. It can't be done in response to anything (702.184a).
#[test]
fn who_stations_it() {
    let mut t = game(vec![
        ship(),
        with(creature("Ox", 5, 5), json!({"cost": "{0}"})),
        creature("Wall", 0, 4),
        creature("Imp", -1, 4),
    ])
    .field(A, &["Ship", "Wall", "Imp"])
    .hand(A, &["Ox"])
    .start();
    t.cast_and_resolve(A, "Ox", &[]);
    for (name, counters) in [("Wall", 0), ("Imp", 0), ("Ox", 5)] {
        t.activate(A, "Ship", &[]);
        while !t.has_priority() {
            let who = Choice::Object(t.on_field(name));
            t.submit(who);
        }
        assert!(t.object(name).tapped);
        assert!(t.activations("Ship").is_empty(), "only as a sorcery");
        t.resolve_all();
        assert_eq!(number(&t, "Ship", "charge"), counters, "{name}");
    }
    let now = t.now("Ship");
    assert!(now.is_creature() && now.types.contains(&CardType::Artifact) && now.has(&Keyword::Flying));
    assert_eq!(t.pt("Ship"), (6, 6));
    assert!(t.activations("Ship").is_empty(), "nobody is left to tap");
}

/// If the creature is gone before the ability resolves, the power that it had counts (608.2h).
#[test]
fn it_dies_after_it_was_tapped() {
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [3, 0]}]}}]),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![ship(), creature("Bear", 2, 2), grow, kill])
        .field(A, &["Ship", "Bear"])
        .hand(A, &["Grow", "Kill"])
        .start();
    let bear = t.target("Bear");
    t.activate(A, "Ship", &[]);
    while !t.has_priority() {
        t.whatever();
    }
    t.cast(A, "Grow", &[bear]);
    t.resolve();
    t.cast(A, "Kill", &[bear]);
    t.resolve();
    assert!(!t.lives("Bear"));
    t.resolve_all();
    assert_eq!((number(&t, "Ship", "charge"), t.pt("Ship")), (5, (6, 6)));
}

/// Without its counters it is no creature: it leaves combat, and an Aura for creatures goes.
#[test]
fn it_is_no_creature_any_more() {
    let less = on_it(
        "Less",
        json!([{"remove_counters": {"from": {"target": 0}, "kind": "charge", "count": 1}}]),
    );
    let coat = card(
        "Coat",
        json!({"cost": "{0}", "types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"},
            "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [1, 1]}]}}]}),
    );
    let mut t = game(vec![ship(), creature("Ox", 5, 5), less, coat])
        .field(A, &["Ship", "Ox"])
        .hand(A, &["Coat"])
        .hand(B, &["Less"])
        .start();
    t.activate(A, "Ship", &[]);
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    let it = t.target("Ship");
    t.cast_and_resolve(A, "Coat", &[it]);
    assert_eq!(t.pt("Ship"), (7, 7));
    t.attack(&["Ship"]);
    t.cast_and_resolve(B, "Less", &[it]);
    assert!(t.in_graveyard(A, "Coat") && !t.now("Ship").is_creature());
    assert!(t.game.combat().is_none_or(|c| c.attackers.is_empty()));
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 20);
}

// ---- Cases ----

/// To solve: you have 25 or more life. Solved: "{0}, {T}: 1 life".
fn case() -> Json {
    let rich = json!({"at_least": [{"life_of": "you"}, 25]});
    let solve = json!({"triggered": {"when": {"step_begins": {"step": "end", "whose": "you"}},
        "if": {"all": [{"not": marked("solved")}, rich]}, "do": {"effects": [mark("solved")]}}});
    let after =
        json!({"activated": {"cost": [{"mana": "{0}"}, "tap"], "if": marked("solved"), "do": {"effects": [gain(1)]}}});
    card(
        "Case",
        json!({"cost": "{0}", "types": ["enchantment"], "subtypes": ["Case"], "abilities": [solve, after]}),
    )
}

/// The condition has to be true as the step begins and as the ability resolves (720.3a). It
/// stays solved, but not as a copy or after it was away.
#[test]
fn a_case_is_solved() {
    let rich = instant("Rich", &[], json!([gain(5)]));
    let poor = instant("Poor", &[], json!([{"lose_life": {"amount": 5}}]));
    let mut t = game(vec![case(), rich, poor, twin(), blink()])
        .field(A, &["Case"])
        .hand(A, &["Rich", "Poor", "Rich", "Poor", "Twin", "Blink"])
        .start();
    t.cast_and_resolve(A, "Rich", &[]);
    t.to(Step::End);
    assert_eq!(t.game.stack().len(), 1);
    t.cast(A, "Poor", &[]);
    t.resolve_all();
    assert!(t.activations("Case").is_empty());
    t.go_to_turn(3, Step::End);
    // Too late for this end step.
    t.cast_and_resolve(A, "Rich", &[]);
    assert!(t.activations("Case").is_empty());
    t.go_to_turn(5, Step::End);
    t.resolve_all();
    assert_eq!(t.activations("Case").len(), 1);
    t.cast_and_resolve(A, "Poor", &[]);
    t.go_to_turn(7, Step::PrecombatMain);
    let (old, it) = (t.on_field("Case"), t.target("Case"));
    t.cast_and_resolve(A, "Twin", &[it]);
    let new = *t.all_on_field("Case").iter().find(|id| **id != old).unwrap();
    assert_eq!((t.activations_of(old).len(), t.activations_of(new).len()), (1, 0));
    t.cast_and_resolve(A, "Blink", &[it]);
    assert!(t.all_on_field("Case").iter().all(|id| t.activations_of(*id).is_empty()));
}
