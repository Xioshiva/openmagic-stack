//! Rooms together with older rules: copies, control, being face down, costs, permissions
//! and bans, effects that change them, and what is known about one that is gone
//! (rules 709.3 to 709.5, 116.2m, and rulings).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: impl Into<Json>) -> Json {
    json!({"gain_life": {"amount": n.into()}})
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
/// A door with "when you unlock this door, you gain so much life".
fn door(name: &str, cost: &str, life: i32) -> Json {
    json!({"name": name, "types": ["enchantment"], "subtypes": ["Room"], "cost": cost, "abilities": [
        {"triggered": {"when": {"unlocks": {"what": "this_door"}}, "do": {"effects": [gain(life)]}}}
    ]})
}
fn room(left: Json, right: Json) -> Json {
    let name = |d: &Json| d["name"].as_str().unwrap().to_string();
    json!({"name": format!("{} // {}", name(&left), name(&right)), "layout": "room", "faces": [left, right]})
}
const SUITE: &str = "Bath // Attic";
/// {1}{W} for 1 life, and {2}{B} for 10 life.
fn suite() -> Json {
    room(door("Bath", "{1}{W}", 1), door("Attic", "{2}{B}", 10))
}
/// {U} for 100 life, and {4}{U} for 1000 life.
fn flat() -> Json {
    room(door("Hall", "{U}", 100), door("Loft", "{4}{U}", 1000))
}
fn a_room() -> Json {
    json!({"permanent": {"subtype": "Room"}})
}
fn with_target(name: &str, target: Json, effects: Json) -> Json {
    instant(name, &[target], effects)
}
fn change(name: &str, how: &str) -> Json {
    with_target(
        name,
        a_room(),
        json!([{"change_door": {"what": {"target": 0}, "how": how}}]),
    )
}
/// Both Rooms, and Rocks that make a lot of mana.
fn setup(cards: Vec<Json>) -> Setup {
    let all = vec![
        suite(),
        flat(),
        change("Open", "unlock"),
        mana_rock("Rock", "{W}{U}{B}{C}{C}"),
    ];
    game([all, cards].concat())
}
fn main_phase(s: Setup) -> Table {
    let mut t = s.start();
    t.to(Step::PrecombatMain);
    t
}
fn rooms(t: &Table) -> Vec<ObjectId> {
    let is = |id: &ObjectId| t.game.characteristics(*id).unwrap().is_a("Room");
    t.game.battlefield().iter().copied().filter(is).collect()
}
fn name(t: &Table, id: ObjectId) -> String {
    t.game.characteristics(id).unwrap().name.clone()
}
/// The names of the doors that can be unlocked now.
fn locked(t: &Table) -> Vec<String> {
    let is = |c: &&Choice| {
        matches!(
            c,
            Choice::Special {
                action: SpecialAction::Unlock(_),
                ..
            }
        )
    };
    let name = |c: &Choice| t.game.describe(c).split(' ').nth(1).unwrap().to_string();
    t.options().iter().filter(is).map(name).collect()
}
fn unlock(t: &mut Table, door: &str) {
    let says = |c: &&Choice| t.game.describe(c).starts_with(&format!("Unlock {door} "));
    let c = t
        .options()
        .iter()
        .find(says)
        .unwrap_or_else(|| panic!("no {door}: {:?}", t.options()))
        .clone();
    t.submit(c);
    t.whatever();
    t.resolve_all();
}
fn cast(t: &mut Table, door: &str) -> ObjectId {
    t.cast_by(A, door, "");
    t.whatever();
    t.resolve_all();
    *rooms(t).iter().max().unwrap()
}
fn at(id: ObjectId) -> Target {
    Target::Object(id)
}

/// Rules 709.4b, 709.5: devotion, colours and mana value are those of the unlocked doors,
/// and all of that in a hand or graveyard.
#[test]
fn what_it_costs() {
    let count = instant(
        "Count",
        &[],
        json!([
            gain(json!({"devotion": ["W"]})),
            gain(json!({"times": [10, {"devotion": ["B"]}]})),
            gain(json!({"times": [100, {"mana_value_of": {"each": {"subtype": "Room"}}}]}))
        ]),
    );
    let quiet =
        |name: &str, cost: &str| json!({"name": name, "types": ["enchantment"], "subtypes": ["Room"], "cost": cost});
    let den = room(quiet("Den", "{1}{W}"), quiet("Nook", "{B}{B}"));
    let mut t = main_phase(
        setup(vec![den, count])
            .field(A, &["Rock", "Rock"])
            .hand(A, &["Den // Nook", "Count", "Count"]),
    );
    let card = t
        .game
        .player(A)
        .hand
        .iter()
        .copied()
        .find(|id| t.game.name(*id) == "Den // Nook")
        .unwrap();
    assert_eq!(t.game.characteristics(card).unwrap().mana_value, 4);
    cast(&mut t, "Den");
    t.cast_and_resolve(A, "Count", &[]);
    assert_eq!(t.life(A), 20 + 1 + 200);
    unlock(&mut t, "Nook");
    t.cast_and_resolve(A, "Count", &[]);
    assert_eq!(t.life(A), 221 + 1 + 20 + 400);
}

/// Unlocking is not casting: no bans, no taxes and no reductions for spells, and nothing
/// that waits for a spell.
#[test]
fn it_is_no_spell() {
    let rules = enchantment(
        "Law",
        json!([
            {"rules_for": {"who": "each_player", "rules": [{"cant_cast": {"what": {"named": "Attic"}}}]}},
            {"change_cost": {"spells": {"type": "enchantment"}, "by": 1}},
            trigger(json!({"casts_spell": {}}), json!([gain(1000)]))
        ]),
    );
    let mut t = main_phase(
        setup(vec![rules, mana_rock("Gem", "{B}")])
            .field(A, &["Rock", "Law", "Gem"])
            .hand(A, &[SUITE]),
    );
    let ways: Vec<String> = t.ways(SUITE).into_iter().map(|w| w.0).collect();
    assert_eq!(ways, ["Bath"]);
    cast(&mut t, "Bath");
    assert_eq!(t.life(A), 20 + 1000 + 1);
    // Six mana are enough for {2}{W} and {2}{B}.
    assert_eq!(locked(&t), ["Attic"]);
    unlock(&mut t, "Attic");
    assert_eq!(t.life(A), 1021 + 10);
}

/// Rule 709.3a: only the half that is cast counts for a permission.
#[test]
fn permissions() {
    let crypt = enchantment(
        "Crypt",
        json!([{"rules_for": {"rules": [
            {"may_play": {"from": "graveyard", "what": {"all": [{"type": "enchantment"}, {"mana_value_at_most": 2}]}}}
        ]}}]),
    );
    let mut s = setup(vec![crypt]).field(A, &["Rock", "Rock", "Crypt"]);
    s.seat(A).graveyard = vec![SUITE.into(), "Hall // Loft".into()];
    let mut t = main_phase(s);
    let face = |t: &Table, n: &str| t.ways(n).into_iter().map(|w| w.0).collect::<Vec<_>>();
    assert_eq!(face(&t, SUITE), ["Bath"]);
    assert_eq!(face(&t, "Hall // Loft"), ["Hall"]);
    let id = cast(&mut t, "Hall");
    assert_eq!((name(&t, id).as_str(), t.life(A)), ("Hall", 120));
    assert_eq!(locked(&t), ["Loft"], "whatever it costs");
}

/// A free Room, and the copy of a Room card that is cast (rule 707.12): one half is
/// chosen, and that door is unlocked.
#[test]
fn free_ones_and_copies_of_the_card() {
    for copy in [false, true] {
        let first = if copy {
            json!([{"exile": {"target": 0}}, {"copy_cards": {"what": "last"}}, {"cast": {"what": "last"}}])
        } else {
            json!([{"cast": {"what": {"target": 0}}}])
        };
        let gift = with_target(
            "Gift",
            json!({"card_in": {"zone": "graveyard", "filter": "any"}}),
            first,
        );
        let mut s = setup(vec![gift]).hand(A, &["Gift"]);
        s.seat(A).graveyard = vec![SUITE.into()];
        let mut t = main_phase(s);
        let it = at(t.game.player(A).graveyard[0]);
        t.cast_and_resolve(A, "Gift", &[it]);
        assert_eq!(t.asked(), "may_cast");
        let attic = |c: &&Choice| matches!(c, Choice::CastAs { name, .. } if name == "Attic");
        let c = t.options().iter().find(attic).unwrap().clone();
        t.submit(c);
        t.resolve_all();
        let id = rooms(&t)[0];
        assert_eq!((name(&t, id).as_str(), t.life(A)), ("Attic", 30));
        assert_eq!(t.game.object(id).unwrap().token, copy);
    }
}

/// It leaves and comes back: another object, with both doors locked.
#[test]
fn it_comes_back() {
    let blink = with_target(
        "Blink",
        a_room(),
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let mut t = main_phase(
        setup(vec![blink])
            .field(A, &["Rock", "Rock"])
            .hand(A, &[SUITE, "Blink"]),
    );
    let id = cast(&mut t, "Bath");
    t.cast_and_resolve(A, "Blink", &[at(id)]);
    let new = rooms(&t)[0];
    assert_ne!(new, id);
    assert_eq!((name(&t, new).as_str(), t.life(A)), ("", 21));
    assert_eq!(locked(&t), ["Bath", "Attic"]);
}

/// Whoever controls it now can unlock doors, and it is that player who unlocked them.
#[test]
fn under_another_control() {
    let steal = with_target(
        "Steal",
        a_room(),
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let ghost = enchantment(
        "Ghost",
        json!([trigger(json!({"unlocks": {"what": "whole_room"}}), json!([gain(100)]))]),
    );
    let mut t = main_phase(
        setup(vec![steal, ghost])
            .field(A, &["Rock", "Ghost"])
            .field(B, &["Rock", "Ghost"])
            .hand(A, &[SUITE])
            .hand(B, &["Steal"])
            .library_size(A, 20),
    );
    let id = cast(&mut t, "Bath");
    t.cast_and_resolve(B, "Steal", &[at(id)]);
    t.give_priority(A);
    assert!(locked(&t).is_empty());
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(locked(&t), ["Attic"]);
    unlock(&mut t, "Attic");
    assert_eq!((t.life(A), t.life(B)), (21, 20 + 10 + 100));
}

/// Effects that take abilities away don't change that it has doors. The one that is
/// unlocked then has no ability that could trigger.
#[test]
fn without_abilities() {
    let hush = enchantment(
        "Hush",
        json!([{"static": {"affects": {"subtype": "Room"}, "gives": ["lose_all_abilities"]}}]),
    );
    let mut t = main_phase(setup(vec![hush]).field(A, &["Rock", "Rock", "Hush"]).hand(A, &[SUITE]));
    let id = cast(&mut t, "Bath");
    assert_eq!((name(&t, id).as_str(), t.life(A)), ("Bath", 20));
    assert_eq!(locked(&t), ["Attic"]);
    unlock(&mut t, "Attic");
    let c = t.game.characteristics(id).unwrap();
    assert_eq!((c.name.as_str(), c.mana_value, c.abilities.len()), (SUITE, 5, 0));
    assert_eq!(t.life(A), 20);
}

/// "Each enchantment is also a creature with power and toughness equal to its mana value":
/// it grows with the second door, and one with no unlocked door dies.
#[test]
fn as_a_creature() {
    let mv = json!({"mana_value_of": "that"});
    let dream = card(
        "Dream",
        json!({"types": ["artifact"], "abilities": [
            {"static": {"affects": {"subtype": "Room"}, "gives": [{"add_type": "creature"}, {"set_pt": [mv, mv]}]}}
        ]}),
    );
    let shut = change("Shut", "lock");
    let mut t = main_phase(
        setup(vec![dream, shut])
            .field(A, &["Rock", "Rock", "Dream"])
            .hand(A, &[SUITE, "Shut", "Shut"]),
    );
    let id = cast(&mut t, "Bath");
    let pt = |t: &Table| t.game.characteristics(id).map(|c| (c.power, c.toughness));
    assert_eq!(pt(&t), Some((Some(2), Some(2))));
    unlock(&mut t, "Attic");
    assert_eq!(pt(&t), Some((Some(5), Some(5))));
    t.cast_and_resolve(A, "Shut", &[at(id)]);
    let bath = t.options()[0].clone();
    t.submit(bath);
    assert_eq!(pt(&t), Some((Some(3), Some(3))));
    t.cast_and_resolve(A, "Shut", &[at(id)]);
    assert!(rooms(&t).is_empty());
}

/// Rule 709.5c: being unlocked belongs to the permanent. As a copy of another Room it is
/// the door on the same side that is unlocked, and nothing triggers.
#[test]
fn a_copy_of_another_room() {
    let mimic = card(
        "Mimic",
        json!({"types": ["instant"], "spell": {"targets": [{"what": a_room()}, {"what": a_room()}], "effects": [
            {"become_copy": {"what": {"target": 0}, "of": {"target": 1}, "until": "end_of_turn"}}
        ]}}),
    );
    let mut t = main_phase(
        setup(vec![mimic])
            .field(A, &["Rock", "Rock", "Rock"])
            .hand(A, &[SUITE, "Hall // Loft", "Mimic"]),
    );
    let bath = cast(&mut t, "Bath");
    let hall = cast(&mut t, "Hall");
    assert_eq!(t.life(A), 121);
    unlock(&mut t, "Loft");
    assert_eq!(t.life(A), 1121);
    t.cast_and_resolve(A, "Mimic", &[at(bath), at(hall)]);
    assert_eq!((name(&t, bath).as_str(), t.life(A)), ("Hall", 1121));
    assert_eq!(locked(&t), ["Loft"]);
    unlock(&mut t, "Loft");
    assert_eq!((name(&t, bath).as_str(), t.life(A)), ("Hall // Loft", 2121));
    // The other door is unlocked for good, but not because of its own ability.
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((name(&t, bath).as_str(), t.life(A)), (SUITE, 2121));
}

/// What enters as a copy of a Room was not cast as one of its halves (rule 709.5d).
#[test]
fn entering_as_a_copy() {
    let double = enchantment("Double", json!([{"enters_as_copy": {"type": "enchantment"}}]));
    let mut t = main_phase(
        setup(vec![double])
            .field(A, &["Rock", "Rock"])
            .hand(A, &[SUITE, "Double"]),
    );
    let id = cast(&mut t, "Bath");
    t.cast(A, "Double", &[]);
    t.resolve();
    assert_eq!(t.asked(), "choose_copy");
    t.submit(Choice::Object(id));
    t.resolve_all();
    let new = *rooms(&t).iter().max().unwrap();
    assert_eq!((name(&t, new).as_str(), t.life(A)), ("", 21));
    assert_eq!(locked(&t), ["Attic", "Bath", "Attic"]);
}

/// A Room that is manifested has no doors while it is face down. It is no creature card,
/// but an effect can turn it up. Then both doors are locked.
#[test]
fn face_down() {
    let show = instant(
        "Show",
        &[json!({"permanent": "face_down"})],
        json!([{"turn_face_up": {"target": 0}}]),
    );
    let hide = instant(
        "Hide",
        &[],
        json!([{"manifest": {"what": {"top_cards": {"count": 1}}}}]),
    );
    let mut t = main_phase(
        setup(vec![show, hide])
            .field(A, &["Rock", "Rock"])
            .on_top(A, &[SUITE])
            .hand(A, &["Show", "Hide"]),
    );
    t.cast_and_resolve(A, "Hide", &[]);
    let id = *t.game.battlefield().last().unwrap();
    assert_eq!(t.game.characteristics(id).unwrap().power, Some(2));
    assert!(locked(&t).is_empty());
    let up = |c: &Choice| matches!(c, Choice::Special { .. });
    assert!(!t.options().iter().any(up));
    t.cast_and_resolve(A, "Show", &[at(id)]);
    assert_eq!((rooms(&t), name(&t, id).as_str(), t.life(A)), (vec![id], "", 20));
    assert_eq!(locked(&t), ["Bath", "Attic"]);
    unlock(&mut t, "Attic");
    assert_eq!((name(&t, id).as_str(), t.life(A)), ("Attic", 30));
}

/// Turned face down and up again it is still the same permanent (rule 708.8), so the door
/// stays unlocked. Meanwhile there is none.
#[test]
fn face_down_for_a_while() {
    let turn = |name: &str, what: Json, how: &str| {
        instant(name, &[json!({ "permanent": what })], json!([{how: {"target": 0}}]))
    };
    let mut t = main_phase(
        setup(vec![
            turn("Hide", json!({"subtype": "Room"}), "turn_face_down"),
            turn("Show", json!("face_down"), "turn_face_up"),
        ])
        .field(A, &["Rock", "Rock"])
        .hand(A, &[SUITE, "Hide", "Show"]),
    );
    let id = cast(&mut t, "Bath");
    t.cast_and_resolve(A, "Hide", &[at(id)]);
    let c = t.game.characteristics(id).unwrap();
    assert_eq!((c.name.as_str(), c.power, c.is_a("Room")), ("", Some(2), false));
    assert!(locked(&t).is_empty());
    t.cast_and_resolve(A, "Show", &[at(id)]);
    assert_eq!((name(&t, id).as_str(), t.life(A)), ("Bath", 21));
    assert_eq!(locked(&t), ["Attic"]);
}

/// What is known about a Room that is gone: the doors that were unlocked (rule 608.2h).
/// In the graveyard it is the whole card again.
#[test]
fn last_known_information() {
    let doom = with_target(
        "Doom",
        a_room(),
        json!([{"destroy": {"target": 0}}, gain(json!({"times": [100, {"mana_value_of": {"target": 0}}]}))]),
    );
    let mut t = main_phase(setup(vec![doom]).field(A, &["Rock", "Rock"]).hand(A, &[SUITE, "Doom"]));
    let id = cast(&mut t, "Attic");
    t.cast_and_resolve(A, "Doom", &[at(id)]);
    assert_eq!(t.life(A), 20 + 10 + 300);
    let dead = t
        .game
        .player(A)
        .graveyard
        .iter()
        .copied()
        .find(|id| t.game.name(*id) == SUITE)
        .unwrap();
    assert_eq!(t.game.characteristics(dead).unwrap().mana_value, 5);
}

/// Abilities of an unlocked door that leaves see what leaves at the same time, those of a
/// locked one don't (rule 603.10a and a ruling).
#[test]
fn leaving_together() {
    let watch = |name: &str, n: i32| {
        json!({"name": name, "types": ["enchantment"], "subtypes": ["Room"], "cost": "{0}", "abilities": [
            trigger(json!({"dies": {"type": "creature"}}), json!([gain(n)]))
        ]})
    };
    let end = instant(
        "End",
        &[],
        json!([{"destroy": {"each": {"not": {"type": "artifact"}}}}]),
    );
    for (door, life) in [("Nave", 21), ("Apse", 30)] {
        let church = room(watch("Nave", 1), watch("Apse", 10));
        let mut t = main_phase(
            setup(vec![church, end.clone(), creature("Bear", 2, 2)])
                .field(A, &["Bear"])
                .hand(A, &["Nave // Apse", "End"]),
        );
        cast(&mut t, door);
        t.cast_and_resolve(A, "End", &[]);
        assert_eq!(t.life(A), life);
    }
}

/// Two names: any of them is enough to have the same name as something, and a locked door
/// has none (ruling).
#[test]
fn names() {
    let find = instant(
        "Find",
        &[],
        json!([{"search": {"what": {"all": [{"subtype": "Room"}, {"not": {"shares": {"what": "name", "with": {"each": {"subtype": "Room"}}}}}]}, "to": "hand"}}]),
    );
    let other = room(door("Attic", "{B}", 5), door("Cellar", "{B}", 6));
    let start = |doors: &[&str]| {
        let mut t = main_phase(
            setup(vec![find.clone(), other.clone()])
                .field(A, &["Rock", "Rock"])
                .on_top(A, &["Attic // Cellar", SUITE, "Hall // Loft"])
                .hand(A, &[SUITE, "Find"]),
        );
        cast(&mut t, doors[0]);
        for d in &doors[1..] {
            unlock(&mut t, d);
        }
        t.cast_and_resolve(A, "Find", &[]);
        assert_eq!(t.asked(), "search");
        let name = |c: &Choice| match c {
            Choice::Object(id) => Some(t.game.name(*id).to_string()),
            _ => None,
        };
        let mut all: Vec<String> = t.options().iter().filter_map(name).collect();
        all.sort();
        all
    };
    assert_eq!(start(&["Bath"]), ["Attic // Cellar", "Hall // Loft"]);
    assert_eq!(start(&["Attic"]), ["Hall // Loft"]);
    assert_eq!(start(&["Bath", "Attic"]), ["Hall // Loft"]);
}

/// A door that has just been unlocked twice, by the action and again after an effect
/// locked it, triggers each time. "Fully unlock" is about the second one.
#[test]
fn again_and_again() {
    let shut = change("Shut", "lock");
    let ghost = enchantment(
        "Ghost",
        json!([trigger(json!({"unlocks": {"what": "whole_room"}}), json!([gain(100)]))]),
    );
    let mut t = main_phase(
        setup(vec![shut, ghost])
            .field(A, &["Rock", "Rock", "Rock", "Ghost"])
            .hand(A, &[SUITE, "Shut"]),
    );
    let id = cast(&mut t, "Bath");
    unlock(&mut t, "Attic");
    assert_eq!(t.life(A), 20 + 1 + 10 + 100);
    t.cast_and_resolve(A, "Shut", &[at(id)]);
    let bath = t.options()[0].clone();
    t.submit(bath);
    assert_eq!((name(&t, id).as_str(), locked(&t)), ("Attic", vec!["Bath".to_string()]));
    unlock(&mut t, "Bath");
    assert_eq!(t.life(A), 131 + 1 + 100);
}

/// Unlocking can be taken back while it is being paid (rule 734.1), and mana abilities
/// that were used for it, too.
#[test]
fn taken_back() {
    let gem = mana_rock("Gem", "{B}");
    let mut t = main_phase(
        setup(vec![gem, mana_rock("Sun", "{W}")])
            .field(A, &["Sun", "Gem", "Gem", "Gem", "Gem"])
            .hand(A, &[SUITE]),
    );
    let id = cast(&mut t, "Bath");
    let before = t.options().to_vec();
    let c = before
        .iter()
        .find(|c| matches!(c, Choice::Special { .. }))
        .unwrap()
        .clone();
    t.submit(c);
    assert_eq!(t.asked(), "pay_mana");
    let tap = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::TapForMana { .. }))
        .unwrap()
        .clone();
    t.submit(tap);
    assert_eq!(t.game.player(A).mana.total(), 1);
    t.game.take_back().unwrap();
    assert_eq!(t.game.player(A).mana.total(), 0);
    assert_eq!((name(&t, id).as_str(), t.options()), ("Bath", &before[..]));
}

/// Doors in another player's turn, and with something on the stack: only through effects.
#[test]
fn at_instant_speed() {
    let mut t = main_phase(
        setup(vec![])
            .field(A, &["Rock", "Rock"])
            .hand(A, &[SUITE, "Open", "Open"])
            .library_size(A, 20),
    );
    let id = cast(&mut t, "Bath");
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert!(locked(&t).is_empty());
    t.cast_and_resolve(A, "Open", &[at(id)]);
    assert_eq!((name(&t, id).as_str(), t.life(A)), (SUITE, 31));
    // A Room without a locked door is a legal target. Nothing happens (ruling).
    t.cast_and_resolve(A, "Open", &[at(id)]);
    assert_eq!(t.life(A), 31);
}

/// Rules 201.4b, 709.4a: who names a card with two halves names one of them, not both.
#[test]
#[ignore = "engine: both names together can be chosen, which then forbids nothing"]
fn one_of_two_names() {
    let mage = with(
        creature("Mage", 2, 2),
        json!({"abilities": [
            {"as_enters": [{"choose": {"what": {"name": "any"}}}]},
            {"rules_for": {"who": "each_player", "rules": [{"cant_cast": {"what": {"chosen": "name"}}}]}}
        ]}),
    );
    let half = |name: &str| json!({"name": name, "types": ["instant"], "cost": "{0}", "spell": {"effects": [gain(1)]}});
    let split = json!({"name": "Fire // Ice", "layout": "split", "faces": [half("Fire"), half("Ice")]});
    let mut t = main_phase(setup(vec![mage, split]).hand(A, &["Mage", "Fire // Ice", SUITE]));
    t.cast(A, "Mage", &[]);
    t.resolve();
    let word = |c: &Choice| match c {
        Choice::Word(w) => w.clone(),
        c => panic!("{c:?}"),
    };
    let names: Vec<String> = t.options().iter().map(word).collect();
    for n in ["Bath", "Attic", "Fire", "Ice"] {
        assert!(names.iter().any(|x| x == n), "{n}: {names:?}");
    }
    assert!(!names.iter().any(|n| n.contains("//")), "{names:?}");
}

/// Rules 704.5j, 201.2: one name in common is enough for the legend rule, and Rooms with
/// both doors locked have none.
#[test]
#[ignore = "engine: only the whole name is compared"]
fn legendary_rooms() {
    let honor = enchantment(
        "Honor",
        json!([{"static": {"affects": {"subtype": "Room"}, "gives": [{"add_supertype": "legendary"}]}}]),
    );
    let twin = with_target("Twin", a_room(), json!([{"create_copy": {"of": {"target": 0}}}]));
    let mut t = main_phase(
        setup(vec![honor, twin])
            .field(A, &["Rock", "Rock", "Rock", "Honor"])
            .hand(A, &[SUITE, "Twin", "Twin", SUITE]),
    );
    let id = cast(&mut t, "Bath");
    unlock(&mut t, "Attic");
    t.cast_and_resolve(A, "Twin", &[at(id)]);
    t.cast_and_resolve(A, "Twin", &[at(id)]);
    assert_eq!((rooms(&t).len(), t.asked().as_str()), (3, "priority"));
    t.cast_by(A, "Attic", "");
    t.until(|t| t.asked() == "keep_legend" || t.game.stack().is_empty());
    assert_eq!(t.asked(), "keep_legend");
    t.submit(Choice::Object(id));
    t.resolve_all();
    assert_eq!((rooms(&t).len(), t.in_graveyard(A, SUITE)), (3, true));
}

/// "You may spend mana as though it were mana of any color" is about doors, too, but not
/// if it is only for spells.
#[test]
fn mana_of_any_color() {
    for (what, can) in [
        (json!({"any": "color"}), true),
        (json!({"any": "color", "on": {"spell": "any"}}), false),
    ] {
        let prism = card(
            "Prism",
            json!({"types": ["artifact"], "abilities": [{"any_mana": what}]}),
        );
        let mut t = main_phase(
            setup(vec![prism, mana_rock("Sun", "{W}"), mana_rock("Ore", "{C}")])
                .field(A, &["Sun", "Ore", "Ore", "Ore", "Ore", "Prism"])
                .hand(A, &[SUITE]),
        );
        cast(&mut t, "Bath");
        assert_eq!(locked(&t) == ["Attic"], can);
    }
}

/// Mana abilities are used while it is being paid. What is given up for one doesn't see the
/// door any more.
#[test]
fn an_enchantment_for_a_door() {
    let mill = card(
        "Mill",
        json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": [{"sacrifice": {"what": {"type": "enchantment"}}}], "do": {"effects": [{"add_mana": {"mana": ["{B}{B}{B}"]}}]}}}
        ]}),
    );
    let ghost = enchantment(
        "Ghost",
        json!([trigger(json!({"unlocks": {"what": "whole_room"}}), json!([gain(100)]))]),
    );
    for by_hand in [true, false] {
        let mut t = main_phase(
            setup(vec![
                mill.clone(),
                ghost.clone(),
                mana_rock("Sun", "{W}{W}"),
                mana_rock("Ore", "{B}{B}{B}"),
            ])
            .field(A, &["Sun", "Mill", "Ore", "Ghost"])
            .hand(A, &[SUITE]),
        );
        let id = cast(&mut t, "Bath");
        let c = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::Special { .. }))
            .unwrap()
            .clone();
        t.submit(c);
        assert_eq!(t.asked(), "pay_mana");
        if by_hand {
            let give = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if t.game.name(*object) == "Mill");
            let give = t.options().iter().find(give).unwrap().clone();
            t.submit(give);
        }
        t.whatever();
        t.resolve_all();
        assert_eq!(name(&t, id), SUITE);
        let life = if by_hand { 31 } else { 131 };
        assert_eq!((t.life(A), t.in_graveyard(A, "Ghost")), (life, by_hand));
        assert_eq!(t.game.object(t.on_field("Ore")).unwrap().tapped, !by_hand);
    }
}
