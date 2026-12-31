//! Permanents that are tapped for mana (rule 106.12): triggered mana abilities,
//! other things that trigger, and effects that change the mana.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn land(name: &str, kind: &str, mana: &[&str]) -> Json {
    json!({"name": name, "types": ["land"], "subtypes": [kind],
           "abilities": [{"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": mana}}]}}}]})
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn when_tapped(what: Json, effects: Json) -> Json {
    json!([trigger(json!({"taps_for_mana": what}), effects)])
}
/// "That player adds one mana of any type that land produced."
fn flare() -> Json {
    let more = json!([{"add_mana": {"who": "that_player", "of": "produced"}}]);
    enchantment("Flare", when_tapped(json!({"what": {"type": "land"}}), more))
}
fn taps(t: &Table, name: &str) -> Vec<String> {
    let id = t.on_field(name);
    let all = t.options().iter().filter_map(|c| match c {
        Choice::TapForMana { object, mana, .. } if *object == id => Some(mana.to_string()),
        _ => None,
    });
    all.collect()
}
fn tap(t: &mut Table, name: &str, gives: &str) {
    let id = t.on_field(name);
    let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, mana, .. } if *object == id && mana.to_string() == gives);
    let c = t.options().iter().find(of).expect("it can be tapped for that").clone();
    t.submit(c);
}
fn pool(t: &Table, p: PlayerId) -> String {
    t.game.player(p).mana.to_string()
}
fn costs(name: &str, cost: &str) -> Json {
    with(creature(name, 1, 1), json!({"cost": cost}))
}

/// Rules 605.1b, 605.4a: the additional mana comes at once, without the stack,
/// and the engine counts on it when it works out what can be cast.
#[test]
fn more_mana_from_a_land() {
    let mut t = game(vec![
        flare(),
        land("Woods", "Desert", &["{G}"]),
        land("Isle", "Gate", &["{U}"]),
        costs("Elk", "{G}{G}"),
    ])
    .field(A, &["Flare", "Woods"])
    .field(B, &["Isle"])
    .hand(A, &["Elk"])
    .start();
    assert_eq!(taps(&t, "Woods"), ["{G}{G}"]);
    assert!(t.castable("Elk"));
    t.cast_and_resolve(A, "Elk", &[]);
    assert!(t.lives("Elk"));
    // It works for the other player too.
    t.give_priority(B);
    assert_eq!(taps(&t, "Isle"), ["{U}{U}"]);
}

/// A land with two colours gives another one of the same colour, and "one mana of
/// any color" leaves the choice open. The player says it as the land is tapped.
#[test]
fn which_mana_is_added() {
    let growth = json!([{"add_mana": {"who": "that_player", "mana": ["{W}", "{U}"]}}]);
    let cards = vec![
        flare(),
        enchantment("Growth", when_tapped(json!({"what": {"subtype": "Desert"}}), growth)),
        land("Grove", "Desert", &["{G}", "{B}"]),
        land("Isle", "Gate", &["{U}"]),
    ];
    let mut t = game(cards).field(A, &["Flare", "Growth", "Grove", "Isle"]).start();
    let mut all = taps(&t, "Grove");
    all.sort();
    assert_eq!(all, ["{U}{B}{B}", "{U}{G}{G}", "{W}{B}{B}", "{W}{G}{G}"]);
    assert_eq!(taps(&t, "Isle"), ["{U}{U}"]);
    tap(&mut t, "Grove", "{W}{B}{B}");
    assert_eq!(pool(&t, A), "{W}{B}{B}");
}

/// Without mana, it is an ordinary triggered ability that uses the stack.
#[test]
fn barbs() {
    let hurt = json!([{"damage": {"amount": 1, "to": "that_player"}}]);
    let mut t = game(vec![
        enchantment("Barbs", when_tapped(json!({"what": {"type": "land"}}), hurt)),
        land("Woods", "Desert", &["{G}"]),
        mana_rock("Rock", "{G}"),
    ])
    .field(A, &["Woods", "Rock"])
    .field(B, &["Barbs"])
    .start();
    let id = t.on_field("Rock");
    let rock = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::TapForMana { object, .. } if *object == id));
    t.submit(rock.unwrap().clone());
    assert!(t.game.stack().is_empty());
    tap(&mut t, "Woods", "{G}");
    assert_eq!((t.game.stack().len(), t.life(A)), (1, 20));
    t.resolve();
    assert_eq!((t.life(A), t.life(B)), (19, 20));
}

/// What else a triggered mana ability does happens at once as well.
#[test]
fn mana_and_more() {
    let both = json!([
        {"add_mana": {"who": "that_player", "of": "produced"}},
        {"damage": {"amount": 1, "to": "that_player"}},
    ]);
    let mut t = game(vec![
        enchantment("Plenty", when_tapped(json!({"what": {"type": "land"}}), both)),
        land("Woods", "Desert", &["{G}"]),
    ])
    .field(A, &["Woods", "Plenty"])
    .start();
    tap(&mut t, "Woods", "{G}{G}");
    assert_eq!((pool(&t, A), t.game.stack().len(), t.life(A)), ("{G}{G}".into(), 0, 19));
}

/// Rule 106.12b: "it produces three times as much instead" comes first, and what
/// triggers adds its mana to that.
#[test]
fn three_times_as_much() {
    let thrice = json!([{"change_mana": {"what": {"type": "land"}, "times": 3}}]);
    let t = game(vec![
        flare(),
        enchantment("Thrice", thrice),
        land("Woods", "Desert", &["{G}"]),
        land("Twins", "Desert", &["{G}{U}"]),
    ])
    .field(A, &["Thrice", "Thrice", "Woods", "Twins", "Flare"])
    .start();
    assert_eq!(taps(&t, "Woods"), ["{G}".repeat(10)]);
    let nine = |c: &str| c.repeat(9);
    assert_eq!(taps(&t, "Twins").len(), 2);
    assert!(taps(&t, "Twins").contains(&format!("{}{}", "{U}".repeat(10), nine("{G}"))));
}

/// "It produces {B} instead of any other type and amount."
#[test]
fn other_mana_instead() {
    let curse = |only_one: bool| {
        let how = json!({"who": "any", "what": {"type": "land"}, "into": ["B"], "only_one": only_one});
        enchantment("Curse", json!([{"change_mana": how}]))
    };
    let made = |only_one: bool| {
        let t = game(vec![curse(only_one), land("Woods", "Desert", &["{G}{G}", "{U}"])])
            .field(A, &["Woods"])
            .field(B, &["Curse"])
            .start();
        taps(&t, "Woods")
    };
    assert_eq!(made(true), ["{B}"]);
    assert_eq!(made(false), ["{B}{B}", "{B}"]);
}

/// Abilities that cost mana, too: they are activated like others, and the
/// additional mana comes with theirs. "For mana of the chosen kind" looks at what
/// the land itself produced.
#[test]
fn abilities_that_cost_mana() {
    let coffers = json!({"name": "Coffers", "types": ["land"], "abilities": [{"activated": {
        "cost": [{"mana": "{1}"}, "tap"],
        "do": {"effects": [{"add_mana": {"mana": ["{B}"], "times": 2}}]}
    }}]});
    let black = json!({"what": {"type": "land"}, "mana": {"type": "B"}});
    let cards = vec![
        coffers,
        enchantment("Dark", when_tapped(black, json!([{"add_mana": {"mana": ["{C}"]}}]))),
        land("Woods", "Desert", &["{G}"]),
    ];
    let mut t = game(cards).field(A, &["Dark", "Woods", "Coffers"]).start();
    assert_eq!(taps(&t, "Woods"), ["{G}"]);
    t.activate(A, "Coffers", &[]);
    assert_eq!((pool(&t, A), t.game.stack().len()), ("{B}{B}{C}".into(), 0));
}

/// "Until end of turn, whenever a player taps an Island for mana, that player adds
/// an additional {U}."
#[test]
fn for_a_turn() {
    let more = json!([{"add_mana": {"who": "that_player", "mana": ["{U}"]}}]);
    let island = json!({"taps_for_mana": {"what": {"subtype": "Gate"}}});
    let tide = instant(
        "Tide",
        &[],
        json!([{"later": {"when": island, "do": more, "every": true, "until": "end_of_turn"}}]),
    );
    let mut t = game(vec![tide, land("Isle", "Gate", &["{U}"])])
        .field(A, &["Isle"])
        .hand(A, &["Tide", "Tide"])
        .start();
    t.cast_and_resolve(A, "Tide", &[]);
    assert_eq!(taps(&t, "Isle"), ["{U}{U}"]);
    t.cast_and_resolve(A, "Tide", &[]);
    assert_eq!(taps(&t, "Isle"), ["{U}{U}{U}"]);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(taps(&t, "Isle"), ["{U}"]);
}
