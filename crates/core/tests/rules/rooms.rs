//! Rooms: enchantments with two doors that are unlocked one at a time (rule 709.5).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn door(name: &str, cost: &str, when: Json, life: i32) -> Json {
    json!({"name": name, "types": ["enchantment"], "subtypes": ["Room"], "cost": cost, "text": format!("Gain {life}."),
        "abilities": [{"triggered": {"when": when, "do": {"effects": [{"gain_life": {"amount": life}}]}}}]})
}
fn this_door() -> Json {
    json!({"unlocks": {"what": "this_door"}})
}
/// "When you unlock this door, you gain 1 life" and 10 life for the other one.
fn suite() -> Json {
    json!({"name": "Bath // Attic", "layout": "room",
        "faces": [door("Bath", "{1}{W}", this_door(), 1), door("Attic", "{2}{B}", this_door(), 10)]})
}
/// "Whenever an enchantment you control enters and whenever you fully unlock a Room."
fn eerie() -> Json {
    let when = json!({"any_of": [{"enters": {"all": [{"type": "enchantment"}, {"controller": "you"}]}}, {"unlocks": {"what": "whole_room"}}]});
    let gain = json!({"triggered": {"when": when, "do": {"effects": [{"gain_life": {"amount": 100}}]}}});
    with(creature("Ghost", 1, 1), json!({"abilities": [gain]}))
}
fn change(name: &str, how: &str) -> Json {
    let room = json!({"permanent": {"subtype": "Room"}});
    instant(
        name,
        &[room],
        json!([{"change_door": {"what": {"target": 0}, "how": how}}]),
    )
}
fn setup(cards: Vec<Json>) -> Setup {
    let all = vec![
        suite(),
        eerie(),
        change("Open", "unlock"),
        change("Close", "lock"),
        change("Turn", "either"),
        mana_rock("Rock", "{W}{B}{C}{C}{C}"),
    ];
    game([all, cards].concat()).field(A, &["Rock", "Rock", "Rock", "Rock"])
}
fn room(t: &Table) -> ObjectId {
    let is = |id: &&ObjectId| t.game.characteristics(**id).unwrap().subtypes.contains("Room");
    *t.game.battlefield().iter().find(is).expect("there is a Room")
}
fn name(t: &Table) -> String {
    t.game.characteristics(room(t)).unwrap().name.clone()
}
fn unlocks(t: &Table) -> Vec<Choice> {
    let is = |c: &&Choice| {
        matches!(
            c,
            Choice::Special {
                action: SpecialAction::Unlock(_),
                ..
            }
        )
    };
    t.options().iter().filter(is).cloned().collect()
}

/// Rules 709.5d, 709.5e and 709.5h.
#[test]
fn one_door_after_the_other() {
    let mut t = setup(vec![])
        .field(A, &["Rock", "Rock", "Rock", "Rock", "Ghost"])
        .hand(A, &["Bath // Attic"])
        .start();
    t.to(Step::PrecombatMain);
    let ways: Vec<String> = t.ways("Bath // Attic").into_iter().map(|w| w.0).collect();
    assert_eq!(ways, ["Bath", "Attic"]);
    t.cast_by(A, "Attic", "");
    let spell = t.game.stack()[0].id;
    let c = t.game.characteristics(spell).unwrap();
    assert_eq!((c.name.as_str(), c.mana_value), ("Attic", 3));
    assert!(c.colors.contains(&Color::B) && !c.colors.contains(&Color::W));
    t.resolve_all();
    // The door and the enchantment that entered.
    assert_eq!(t.life(A), 20 + 10 + 100);
    let c = t.game.characteristics(room(&t)).unwrap();
    assert_eq!((c.name.as_str(), c.mana_value, c.abilities.len()), ("Attic", 3, 1));

    let open = unlocks(&t);
    assert_eq!(open.len(), 1);
    assert!(t.game.describe(&open[0]).contains("Unlock Bath"));
    t.submit(open[0].clone());
    t.whatever();
    // It uses no stack, but the abilities do.
    assert_eq!(t.game.stack().len(), 2);
    t.resolve_all();
    assert_eq!(t.life(A), 130 + 1 + 100);
    let c = t.game.characteristics(room(&t)).unwrap();
    assert_eq!((c.name.as_str(), c.mana_value), ("Bath // Attic", 5));
    assert!(c.colors.contains(&Color::B) && c.colors.contains(&Color::W) && c.abilities.len() == 2);
    assert!(unlocks(&t).is_empty());
}

/// Only when a sorcery could be cast (rule 709.5e).
#[test]
fn not_in_combat_and_not_for_others() {
    let mut t = setup(vec![])
        .field(A, &["Rock", "Rock", "Rock", "Rock", "Ghost"])
        .field(B, &["Rock"])
        .hand(A, &["Bath // Attic"])
        .start();
    t.to(Step::PrecombatMain);
    t.cast_by(A, "Bath", "");
    t.give_priority(A);
    assert!(unlocks(&t).is_empty());
    t.resolve_all();
    assert_eq!(unlocks(&t).len(), 1);
    t.to(Step::BeginCombat);
    assert!(unlocks(&t).is_empty());
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(unlocks(&t).is_empty());
}

/// If it was not cast, both doors are locked: it has no name, no colour and no abilities.
#[test]
fn it_was_put_there() {
    let back =
        json!([{"put_onto_battlefield": {"what": {"cards_in": {"zone": "graveyard", "who": "you", "filter": "any"}}}}]);
    let mut s = setup(vec![instant("Back", &[], back)])
        .field(A, &["Rock", "Rock", "Rock", "Rock", "Ghost"])
        .hand(A, &["Back", "Open", "Open", "Open"]);
    s.seat(A).graveyard = vec!["Bath // Attic".into()];
    let mut t = s.start();
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Back", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 120);
    let c = t.game.characteristics(room(&t)).unwrap();
    assert!(c.name.is_empty() && c.colors.is_empty() && c.abilities.is_empty() && c.mana_value == 0);
    assert!(c.types.contains(&CardType::Enchantment) && c.subtypes.contains("Room"));
    assert_eq!(t.game.name(room(&t)), "Bath // Attic (locked)");
    let view = t.game.view(B);
    let doors: Vec<_> = view
        .card(room(&t))
        .unwrap()
        .doors
        .iter()
        .map(|d| (d.name.as_str(), d.unlocked))
        .collect();
    assert_eq!(doors, [("Bath", false), ("Attic", false)]);
    assert_eq!(unlocks(&t).len(), 2);

    // An effect lets its controller choose.
    let it = Target::Object(room(&t));
    t.cast_and_resolve(A, "Open", &[it]);
    assert_eq!(t.asked(), "choose_door");
    let second = t.options()[1].clone();
    assert_eq!(t.game.describe(&second), "Unlock Attic");
    t.submit(second);
    t.resolve_all();
    assert_eq!((name(&t).as_str(), t.life(A)), ("Attic", 130));
    // Only one is left, and then none (ruling).
    t.cast_and_resolve(A, "Open", &[it]);
    t.resolve_all();
    assert_eq!((name(&t).as_str(), t.life(A)), ("Bath // Attic", 231));
    t.cast_and_resolve(A, "Open", &[it]);
    t.resolve_all();
    assert_eq!(t.life(A), 231);
}

/// Rule 709.5g: a door that is locked again can be unlocked again.
#[test]
fn locking() {
    let mut t = setup(vec![])
        .hand(A, &["Bath // Attic", "Close", "Close", "Turn", "Turn"])
        .start();
    t.to(Step::PrecombatMain);
    t.cast_by(A, "Bath", "");
    t.resolve_all();
    let it = Target::Object(room(&t));
    t.cast_and_resolve(A, "Close", &[it]);
    assert_eq!((name(&t).as_str(), t.life(A)), ("", 21));
    t.cast_and_resolve(A, "Close", &[it]);
    assert_eq!(t.asked(), "priority");
    for (option, now, life) in [("Unlock Bath", "Bath", 22), ("Lock Bath", "", 22)] {
        t.cast_and_resolve(A, "Turn", &[it]);
        let c = t
            .options()
            .iter()
            .find(|c| t.game.describe(c) == option)
            .unwrap()
            .clone();
        t.submit(c);
        t.resolve_all();
        assert_eq!((name(&t).as_str(), t.life(A)), (now, life));
    }
}

/// Anywhere else it is one card with both names and the sum of the costs.
#[test]
fn in_other_zones() {
    let by_name =
        |n: &str| json!({"count_sel": {"cards_in": {"zone": "graveyard", "who": "you", "filter": {"named": n}}}});
    let count = instant(
        "Count",
        &[],
        json!([{"gain_life": {"amount": by_name("Attic")}}, {"gain_life": {"amount": by_name("Bath")}}]),
    );
    let mut s = setup(vec![count]).hand(A, &["Count"]);
    s.seat(A).graveyard = vec!["Bath // Attic".into()];
    let mut t = s.start();
    let card = t.game.player(A).graveyard[0];
    assert_eq!(t.game.characteristics(card).unwrap().mana_value, 5);
    t.cast_and_resolve(A, "Count", &[]);
    assert_eq!(t.life(A), 22);
}

/// Rulings: a copy of the spell unlocks the same door, and a copy of the permanent
/// has both of them locked.
#[test]
fn copies() {
    let spell = json!({"spell": "any"});
    let fork = instant("Fork", &[spell], json!([{"copy_spell": {"what": {"target": 0}}}]));
    let what = json!({"permanent": {"type": "enchantment"}});
    let twin = instant(
        "Twin",
        std::slice::from_ref(&what),
        json!([{"create_copy": {"of": {"target": 0}}}]),
    );
    let turn =
        json!([{"become_copy": {"what": {"each": {"named": "Sign"}}, "of": {"target": 0}, "until": "end_of_turn"}}]);
    let cards = vec![
        fork,
        twin,
        instant("Mimic", &[what], turn),
        card("Sign", json!({"types": ["enchantment"], "cost": "{0}"})),
    ];
    let mut t = setup(cards)
        .field(A, &["Rock", "Rock", "Rock", "Rock", "Sign"])
        .hand(A, &["Bath // Attic", "Fork", "Twin", "Mimic", "Open"])
        .start();
    t.to(Step::PrecombatMain);
    t.cast_by(A, "Attic", "");
    let it = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(A, "Fork", &[it]);
    t.resolve_all();
    assert_eq!(t.life(A), 40);
    assert_eq!(t.all_on_field("Attic").len(), 2);

    let it = Target::Object(t.all_on_field("Attic")[0]);
    t.cast_and_resolve(A, "Twin", &[it]);
    t.resolve_all();
    assert_eq!((t.life(A), t.all_on_field("Attic").len()), (40, 2));
    let new = *t.game.battlefield().last().unwrap();
    assert_eq!(t.game.view(A).card(new).unwrap().doors.len(), 2);
    assert_eq!(t.game.characteristics(new).unwrap().name, "");
    assert!(unlocks(&t)
        .iter()
        .any(|c| matches!(c, Choice::Special { object, .. } if *object == new)));

    let sign = t.on_field("Sign");
    t.cast_and_resolve(A, "Mimic", &[it]);
    assert_eq!(t.game.characteristics(sign).unwrap().name, "");
    t.cast_and_resolve(A, "Open", &[Target::Object(sign)]);
    let first = t.options()[0].clone();
    t.submit(first);
    t.resolve_all();
    assert_eq!(
        (t.game.characteristics(sign).unwrap().name.as_str(), t.life(A)),
        ("Bath", 41)
    );
    // It is a Room no more, whatever was unlocked.
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.game.characteristics(sign).unwrap().name, "Sign");
}

/// "Spend this mana only to unlock doors", and values about them.
#[test]
fn mana_and_numbers() {
    let mana = json!([{"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{W}{B}{C}{C}{C}"], "rule": {"only": "unlock"}}}]}}}]);
    let key = card("Key", json!({"types": ["artifact"], "cost": "{0}", "abilities": mana}));
    let count = json!([
        {"gain_life": {"amount": {"unlocked_doors": {"controller": "you"}}}},
        {"gain_life": {"amount": {"times": [10, {"kinds": {"of": {"each": {"subtype": "Room"}}, "what": "name"}}]}}}
    ]);
    let mut t = game(vec![
        suite(),
        key,
        instant("Count", &[], count),
        mana_rock("Rock", "{W}{C}"),
    ])
    .field(A, &["Rock", "Key"])
    .hand(A, &["Bath // Attic", "Bath // Attic", "Count"])
    .start();
    t.to(Step::PrecombatMain);
    t.cast_by(A, "Bath", "");
    t.resolve_all();
    assert!(!t.castable("Bath // Attic"));
    let c = unlocks(&t)[0].clone();
    t.submit(c);
    t.whatever();
    t.resolve_all();
    let before = t.life(A);
    t.cast_and_resolve(A, "Count", &[]);
    assert_eq!(t.life(A), before + 2 + 20);
}
