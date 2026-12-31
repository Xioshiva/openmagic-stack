//! "Whenever one or more ..." (rule 603.2c): once for what happens at the same time, and again
//! for what happens later.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: impl Into<Json>) -> Json {
    json!({"gain_life": {"amount": n.into()}})
}
/// Whenever this happens to one or more: 1 life.
fn whenever(name: &str, when: Json) -> Json {
    let ability = json!({"triggered": {"when": when, "one_or_more": true, "do": {"effects": [gain(1)]}}});
    card(name, json!({"types": ["enchantment"], "abilities": [ability]}))
}
fn tapped() -> Json {
    whenever(
        "Lull",
        json!({"becomes_tapped": {"all": [{"type": "creature"}, {"controller": "you"}]}}),
    )
}
/// A creature with "{T}: Add {C}."
fn elf(name: &str) -> Json {
    with(
        creature(name, 1, 1),
        json!({"abilities": [{"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{C}"]}}]}}}]}),
    )
}
/// A creature with "{T}: Target player loses 0 life."
fn monk(name: &str) -> Json {
    with(
        creature(name, 1, 1),
        json!({"abilities": [{"activated": {"cost": ["tap"], "do": {"effects": [{"draw": {}}]}}}]}),
    )
}

/// Two abilities that are activated one after the other are two times, also if nothing has
/// resolved in between.
#[test]
fn one_after_the_other() {
    let mut t = game(vec![tapped(), monk("Monk"), monk("Nun")])
        .field(A, &["Lull", "Monk", "Nun"])
        .start();
    t.activate(A, "Monk", &[]);
    t.activate(A, "Nun", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 22);
}

fn mana(t: &mut Table, name: &str) {
    let id = t.on_field(name);
    let this = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == id);
    let c = t.options().iter().find(this).unwrap().clone();
    t.submit(c);
}

/// The same with mana abilities.
#[test]
fn for_mana() {
    let mut t = game(vec![tapped(), elf("Elf"), elf("Druid")])
        .field(A, &["Lull", "Elf", "Druid"])
        .start();
    mana(&mut t, "Elf");
    mana(&mut t, "Druid");
    t.resolve_all();
    assert_eq!(t.life(A), 22);
}

/// Also while a spell is paid for (605.3a). It makes no difference if the game is saved and
/// loaded in between.
#[test]
#[ignore = "engine: mana abilities for one payment count as one time, if the game is not loaded"]
fn while_it_is_paid_for() {
    let spell = with(instant("Glow", &[], json!([gain(10)])), json!({"cost": "{2}"}));
    let mut t = game(vec![tapped(), elf("Elf"), elf("Druid"), spell])
        .field(A, &["Lull", "Elf", "Druid"])
        .hand(A, &["Glow"])
        .start();
    let id = t.in_hand(A, "Glow");
    t.submit(Choice::Cast(id));
    mana(&mut t, "Elf");
    mana(&mut t, "Druid");
    t.resolve_all();
    assert_eq!(t.life(A), 32);
}

/// Two spells are two times. "Tap all" is one.
#[test]
fn by_effects() {
    let one = instant("One", &[a_creature()], json!([{"tap": {"target": 0}}]));
    let all = instant("All", &[], json!([{"tap": {"each": {"type": "creature"}}}]));
    let cards = vec![tapped(), creature("Bear", 2, 2), creature("Wolf", 2, 2), one, all];
    let field = ["Lull", "Bear", "Wolf"];
    let mut t = game(cards.clone()).field(A, &field).hand(A, &["All"]).start();
    t.cast_and_resolve(A, "All", &[]);
    assert_eq!(t.life(A), 21);

    let mut t = game(cards).field(A, &field).hand(A, &["One", "One"]).start();
    let (bear, wolf) = (t.target("Bear"), t.target("Wolf"));
    t.cast(A, "One", &[bear]);
    t.cast(A, "One", &[wolf]);
    t.resolve_all();
    assert_eq!(t.life(A), 22);
}

/// Two sentences of one spell are two times as well (608.2c), as for creatures that are
/// destroyed one after the other.
#[test]
#[ignore = "engine: what one spell taps one after the other counts as one time"]
fn in_one_spell() {
    let two = |name: &str, effect: fn(Json) -> Json| {
        let effects = json!([effect(json!({"target": 0})), effect(json!({"target": 1}))]);
        instant(name, &[a_creature(), a_creature()], effects)
    };
    let cards = vec![
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
        tapped(),
        whenever("Counters", json!({"gets_counters": {"what": {"type": "creature"}}})),
        whenever("Deaths", json!({"dies": {"type": "creature"}})),
        two("Press", |t| json!({ "tap": t })),
        two("Grow", |t| json!({"put_counters": {"on": t, "kind": "+1/+1"}})),
        two("Shove", |t| json!({ "destroy": t })),
    ];
    for (field, spell) in [("Deaths", "Shove"), ("Counters", "Grow"), ("Lull", "Press")] {
        let mut t = game(cards.clone())
            .field(A, &[field, "Bear", "Wolf"])
            .hand(A, &[spell])
            .start();
        let (bear, wolf) = (t.target("Bear"), t.target("Wolf"));
        t.cast_and_resolve(A, spell, &[bear, wolf]);
        assert_eq!(t.life(A), 22, "{spell}");
    }
}

/// Attackers become tapped at the same time (508.1f), and what is tapped later in that step
/// is another time.
#[test]
fn as_they_attack() {
    let cards = vec![
        tapped(),
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
        monk("Monk"),
        monk("Nun"),
    ];
    let mut t = game(cards).field(A, &["Lull", "Bear", "Wolf", "Monk", "Nun"]).start();
    t.attack(&["Bear", "Wolf"]);
    t.activate(A, "Monk", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    t.activate(A, "Nun", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 23);
}

/// Everything that an ability has as its cost is one time: this and two others are tapped
/// for it.
#[test]
fn for_one_cost() {
    let cost = json!(["tap", {"tap_others": {"what": {"type": "creature"}, "count": 2}}]);
    let choir = json!([{"activated": {"cost": cost, "do": {"effects": [{"draw": {}}]}}}]);
    let choir = with(creature("Choir", 1, 1), json!({ "abilities": choir }));
    let mut t = game(vec![tapped(), choir, creature("Bear", 2, 2), creature("Wolf", 2, 2)])
        .field(A, &["Lull", "Choir", "Bear", "Wolf"])
        .start();
    let c = t.activations("Choir")[0].clone();
    t.submit(c);
    t.whatever();
    t.resolve_all();
    let tapped = ["Choir", "Bear", "Wolf"].map(|n| t.object(n).tapped);
    assert_eq!((t.life(A), tapped), (21, [true; 3]));
}

/// The same for counters, life, targets and discarded cards: two spells are two times.
#[test]
fn other_things_that_happen() {
    let bear = json!({"named": "Bear"});
    let grow = json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]);
    let cards = vec![
        creature("Bear", 2, 2),
        whenever("Counters", json!({"gets_counters": {"what": bear}})),
        whenever("Targets", json!({"becomes_target": {"what": bear, "by": "any"}})),
        whenever("Untaps", json!({"becomes_untapped": bear})),
        whenever("Discards", json!({"discards": "you"})),
        instant("Grow", &[a_creature()], grow),
        instant("Wake", &[], json!([{"tap": {"each": bear}}, {"untap": {"each": bear}}])),
        instant("Toss", &[], json!([{"discard": {"count": 1}}])),
    ];
    for (name, spell, times) in [
        ("Counters", "Grow", 2),
        ("Targets", "Grow", 2),
        ("Untaps", "Wake", 2),
        ("Discards", "Toss", 2),
    ] {
        let mut t = game(cards.clone())
            .field(A, &["Bear", name])
            .hand(A, &[spell, spell, "Bear", "Bear"])
            .start();
        let bear = t.target("Bear");
        let targets: &[Target] = if spell == "Grow" { &[bear] } else { &[] };
        for _ in 0..2 {
            t.cast(A, spell, targets);
            t.until(|t| t.has_priority());
        }
        while !t.game.stack().is_empty() || !t.has_priority() {
            let c = if t.has_priority() {
                Choice::Pass
            } else {
                t.options()[0].clone()
            };
            t.submit(c);
        }
        assert_eq!(t.life(A), 20 + times, "{name}");
    }
}
