//! Mana in any combination of colours, one mana of each of several colours, as
//! much as the devotion to one, and numbers of counters of any kind.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn rock(name: &str, mana: Json) -> Json {
    card(
        name,
        json!({"types": ["artifact"], "abilities": [{"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": mana}]}}}]}),
    )
}
/// What tapping it for mana could give.
fn gives(t: &Table, name: &str) -> Vec<String> {
    let id = t.on_field(name);
    let all = t.options().iter().filter_map(|c| match c {
        Choice::TapForMana { object, mana, .. } if *object == id => Some(mana.to_string()),
        _ => None,
    });
    all.collect()
}
fn pool(t: &Table) -> String {
    t.game.player(A).mana.to_string()
}
fn colored(name: &str, cost: &str) -> Json {
    with(creature(name, 1, 1), json!({"cost": cost}))
}
/// Takes the mana that is written this way.
fn take(t: &mut Table, mana: &str) {
    let of = |c: &&Choice| matches!(c, Choice::Mana(m) if m.to_string() == mana);
    let c = t.options().iter().find(of).expect("it can be that mana").clone();
    t.submit(c);
}

/// "Add two mana in any combination of {R} and/or {G}."
#[test]
fn small_amounts_are_listed() {
    let some = rock("Prism", json!({"mana": ["{R}", "{G}"], "times": 2, "mixed": true}));
    let one = rock("Ruby", json!({"mana": ["{R}", "{G}"], "times": 2}));
    let t = game(vec![some, one]).field(A, &["Prism", "Ruby"]).start();
    assert_eq!(gives(&t, "Prism"), ["{R}{R}", "{R}{G}", "{G}{G}"]);
    assert_eq!(gives(&t, "Ruby"), ["{R}{R}", "{G}{G}"]);
}

/// Larger ones are chosen one after the other, and what doubles them sees the
/// whole amount.
#[test]
fn large_amounts_are_chosen_one_by_one() {
    let mana =
        json!({"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"], "times": {"count": {"type": "artifact"}}, "mixed": true});
    let twice = card(
        "Mirror",
        json!({"types": ["enchantment"], "abilities": [{"change_mana": {"what": {"type": "artifact"}, "times": 2}}]}),
    );
    for doubled in [false, true] {
        let mut field = vec!["Prism", "Prism", "Prism", "Prism"];
        field.extend(doubled.then_some("Mirror"));
        let mut t = game(vec![rock("Prism", mana.clone()), twice.clone()])
            .field(A, &field)
            .start();
        let prism = t.all_on_field("Prism")[0];
        let c = t.activations_of(prism)[0].clone();
        t.submit(c);
        for one in ["{R}", "{G}", "{R}", "{W}"] {
            take(&mut t, one);
        }
        let all = if doubled {
            "{W}{W}{R}{R}{R}{R}{G}{G}"
        } else {
            "{W}{R}{R}{G}"
        };
        assert_eq!(pool(&t), all);
        assert_eq!(t.asked(), "priority");
    }
}

/// "For each color among permanents you control, add one mana of that color."
#[test]
fn one_of_each_color() {
    let bloom = rock(
        "Bloom",
        json!({"of": {"each_color_of": {"each": {"controller": "you"}}}}),
    );
    let cards = vec![
        bloom,
        colored("Elf", "{G}"),
        colored("Orc", "{B}{R}"),
        colored("Bear", "{G}"),
    ];
    let mut t = game(cards.clone())
        .field(A, &["Bloom", "Elf", "Bear"])
        .field(B, &["Orc"])
        .start();
    assert_eq!(gives(&t, "Bloom"), ["{G}"]);
    t = game(cards.clone()).field(A, &["Bloom", "Elf", "Bear", "Orc"]).start();
    assert_eq!(gives(&t, "Bloom"), ["{B}{R}{G}"]);
    t = game(cards).field(A, &["Bloom"]).start();
    assert!(gives(&t, "Bloom").is_empty());
}

/// "Choose a color. Add an amount of mana of that color equal to your devotion
/// to that color."
#[test]
fn as_much_as_the_devotion() {
    let shrine = rock("Shrine", json!({"of": "devotion"}));
    let cards = vec![shrine, colored("Elf", "{G}{G}"), colored("Orc", "{2}{B/G}")];
    let t = game(cards)
        .field(A, &["Shrine", "Elf", "Orc"])
        .field(B, &["Elf"])
        .start();
    assert_eq!(gives(&t, "Shrine"), ["{B}", "{G}{G}{G}"]);
}

/// "The number of counters on it", and "different kinds of counters among
/// permanents you control".
#[test]
fn counters_of_every_kind() {
    let put = |kind: &str, n: u32| json!({"put_counters": {"on": {"each": {"named": "Ox"}}, "kind": kind, "count": n}});
    let life = |v: Json| json!({"gain_life": {"amount": v}});
    let ox = json!({"each": {"named": "Ox"}});
    let feed = instant("Feed", &[], json!([put("+1/+1", 2), put("charge", 3)]));
    let count = instant("Count", &[], json!([life(json!({"counters_on": {"on": ox}}))]));
    let one = instant(
        "One",
        &[],
        json!([life(json!({"counters_on": {"on": ox, "kind": "charge"}}))]),
    );
    let kinds = instant(
        "Kinds",
        &[],
        json!([life(json!({"kinds": {"of": ox, "what": "counter"}}))]),
    );
    let mut t = game(vec![creature("Ox", 1, 1), feed, count, one, kinds])
        .field(A, &["Ox"])
        .hand(A, &["Feed", "Count", "One", "Kinds"])
        .start();
    t.cast_and_resolve(A, "Feed", &[]);
    for (name, life) in [("Count", 25), ("One", 28), ("Kinds", 30)] {
        t.cast_and_resolve(A, name, &[]);
        assert_eq!(t.life(A), life, "{name}");
    }
}
