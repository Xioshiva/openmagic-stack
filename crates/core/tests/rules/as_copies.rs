//! Permanents that enter as a copy with something extra: tapped, or with counters
//! (rules 614.12, 707.5, 707.9e, 707.9f).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: u32) -> Json {
    json!({"gain_life": {"amount": n}})
}
fn having(c: Json, abilities: Json) -> Json {
    with(c, json!({ "abilities": abilities }))
}
/// May enter as a copy of a creature, and then so.
fn shape(name: &str, more: Json) -> Json {
    let mut how = json!({"of": {"type": "creature"}});
    how.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    having(creature(name, 1, 1), json!([{"enters_as_copy": how}]))
}
/// With a counter of this kind and tapped.
fn marked(name: &str, kind: &str) -> Json {
    shape(name, json!({"with": [{"tapped": true, "counters": [[kind, 1]]}]}))
}
/// The same with a card in a graveyard.
fn digger() -> Json {
    shape(
        "Red",
        json!({"from": "graveyard", "with": [{"tapped": true, "counters": [["red", 1]]}]}),
    )
}
fn echo() -> Json {
    instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    )
}
/// Lets a spell resolve, and has it be a copy of these, one after the other. In the end
/// it isn't a copy of anything else.
fn as_copy_of(t: &mut Table, of: &[&str]) {
    if t.asked() == "priority" {
        t.resolve();
    }
    for name in of {
        assert_eq!(t.asked(), "choose_copy");
        let is = |c: &&Choice| match c {
            Choice::Object(id) => t.game.name(*id) == *name,
            _ => false,
        };
        let c = t
            .options()
            .iter()
            .find(is)
            .unwrap_or_else(|| panic!("{name}: {:?}", t.options()))
            .clone();
        t.submit(c);
    }
    if t.asked() == "choose_copy" {
        t.submit(Choice::Done);
    }
}
fn enter(t: &mut Table, p: PlayerId, name: &str, of: &[&str]) {
    t.cast(p, name, &[]);
    as_copy_of(t, of);
    t.resolve_all();
}
/// Counters of the newest permanent with this name, and whether it is tapped.
fn newest(t: &Table, name: &str) -> (Vec<(String, u32)>, bool) {
    let o = t.game.object(*t.all_on_field(name).iter().max().unwrap()).unwrap();
    let counters = o.counters.iter().map(|(k, n)| (k.to_string(), *n)).collect();
    (counters, o.tapped)
}
fn some(list: &[(&str, u32)]) -> Vec<(String, u32)> {
    list.iter().map(|(k, n)| (k.to_string(), *n)).collect()
}

/// Rule 707.5: what the original says about entering counts as well, and its triggers.
#[test]
fn on_top_of_the_original() {
    let ox = having(
        creature("Ox", 2, 4),
        json!([
            {"enters_with": {"counters": [["+1/+1", 2], ["horn", 1]]}},
            trigger(json!({"enters": "this"}), json!([gain(1)]))
        ]),
    );
    let mut t = game(vec![ox, marked("Shape", "+1/+1")])
        .field(B, &["Ox"])
        .hand(A, &["Shape"])
        .start();
    enter(&mut t, A, "Shape", &["Ox"]);
    assert_eq!(newest(&t, "Ox"), (some(&[("+1/+1", 3), ("horn", 1)]), true));
    assert_eq!(t.life(A), 21);
}

/// Without a copy there is nothing extra (rulings).
#[test]
fn no_copy() {
    let mut t = game(vec![creature("Ox", 2, 4), marked("Shape", "+1/+1")])
        .field(B, &["Ox"])
        .hand(A, &["Shape"])
        .start();
    enter(&mut t, A, "Shape", &[]);
    assert_eq!(newest(&t, "Shape"), (vec![], false));
    // Nor if there is nothing to copy.
    let mut t = game(vec![marked("Shape", "+1/+1")]).hand(A, &["Shape"]).start();
    t.cast_and_resolve(A, "Shape", &[]);
    assert_eq!(newest(&t, "Shape"), (vec![], false));
}

/// The extra is not copied (rule 707.2), exceptions are (rule 707.9b).
#[test]
fn a_copy_of_the_copy() {
    let ox = with(creature("Ox", 2, 4), json!({"supertypes": ["legendary"]}));
    let double = shape(
        "Double",
        json!({"except": [{"remove_supertype": "legendary"}], "with": [{"tapped": true, "counters": [["+1/+1", 1]]}]}),
    );
    let mut t = game(vec![ox, double, shape("Plain", json!({}))])
        .field(A, &["Ox"])
        .hand(A, &["Double", "Double", "Plain"])
        .start();
    enter(&mut t, A, "Double", &["Ox"]);
    let last = *t.all_on_field("Ox").iter().max().unwrap();
    for (name, extra) in [("Double", true), ("Plain", false)] {
        t.cast(A, name, &[]);
        t.resolve();
        t.submit(Choice::Object(last));
        t.resolve_all();
        let counters = if extra { some(&[("+1/+1", 1)]) } else { vec![] };
        assert_eq!(newest(&t, "Ox"), (counters, extra), "{name}");
    }
    assert_eq!(t.all_on_field("Ox").len(), 4, "only one of them is legendary");
}

/// Rule 707.9e: something that enters as a copy of a card that itself may enter as a copy
/// can go on. The extra of the first one is lost then.
#[test]
fn copied_again() {
    for red in [marked("Red", "red"), digger()] {
        for again in [false, true] {
            let blue = marked("Blue", "blue");
            let mut s = game(vec![creature("Ox", 2, 4), red.clone(), blue])
                .field(B, &["Ox", "Blue"])
                .hand(A, &["Red"]);
            s.seat(B).graveyard = vec!["Blue".into()];
            let mut t = s.start();
            let (of, name, kind) = match again {
                false => (&["Blue"][..], "Blue", "red"),
                true => (&["Blue", "Ox"][..], "Ox", "blue"),
            };
            enter(&mut t, A, "Red", of);
            assert_eq!(newest(&t, name), (some(&[(kind, 1)]), true));
        }
    }
}

/// Rule 707.9f: "if it's a creature" is about what enters. A land that is only a creature
/// for now is copied as a land.
#[test]
fn a_land_for_a_moment() {
    copy_of_a_hut(&["Hut"], &[]);
}

/// Rule 614.12: with an effect on all lands it enters as a creature.
#[test]
fn a_creature_from_the_start() {
    copy_of_a_hut(&["Hut", "Life"], &[("+1/+1", 1)]);
}

fn copy_of_a_hut(field: &[&str], counters: &[(&str, u32)]) {
    let hut = having(card("Hut", json!({"types": ["land"]})), json!([]));
    let wake = instant(
        "Wake",
        &[json!({"permanent": {"type": "land"}})],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_type": "creature"}, {"set_pt": [3, 3]}]}}]),
    );
    let double = shape(
        "Double",
        json!({"with": [
            {"counters": [["+1/+1", 1]], "if": {"matches": ["this", {"type": "creature"}]}},
            {"counters": [["loyalty", 1]], "if": {"matches": ["this", {"type": "planeswalker"}]}}
        ]}),
    );
    let life = card(
        "Life",
        json!({"types": ["enchantment"], "abilities": [
            {"static": {"affects": {"type": "land"}, "gives": [{"add_type": "creature"}, {"set_pt": [1, 1]}]}}
        ]}),
    );
    let mut t = game(vec![hut, wake, double, life])
        .field(A, field)
        .hand(A, &["Double", "Wake"])
        .start();
    let it = t.target("Hut");
    t.cast_and_resolve(A, "Wake", &[it]);
    enter(&mut t, A, "Double", &["Hut"]);
    assert_eq!(newest(&t, "Hut").0, some(counters));
}

/// "With X +1/+1 counters": the X that was paid for this. A copy of the spell has the same
/// one, and what is copied asks for it too (rule 107.3m).
#[test]
fn with_x_counters() {
    let ego = with(
        shape("Ego", json!({"with": [{"counters": [["+1/+1", "x"]]}]})),
        json!({"cost": "{X}"}),
    );
    let hydra = with(
        having(
            creature("Hydra", 1, 1),
            json!([{"enters_with": {"counters": [["head", "x"]]}}]),
        ),
        json!({"cost": "{X}"}),
    );
    let gem = mana_rock("Gem", "{R}");
    let start = |x: u32| {
        let mut t = game(vec![
            ego.clone(),
            hydra.clone(),
            creature("Ox", 2, 4),
            gem.clone(),
            echo(),
        ])
        .field(A, &["Gem", "Gem", "Hydra", "Ox"])
        .hand(A, &["Ego", "Echo"])
        .start();
        let id = t.in_hand(A, "Ego");
        t.submit(Choice::Cast(id));
        while t.asked() != "priority" {
            let c = match t.asked().as_str() {
                "choose_x" => Choice::Number(x as _),
                _ => Choice::AutoPay,
            };
            t.submit(c);
        }
        t
    };
    for x in 0..=2 {
        let list = |k: &str| if x > 0 { some(&[(k, x)]) } else { vec![] };
        let mut t = start(x);
        as_copy_of(&mut t, &["Ox"]);
        assert_eq!(newest(&t, "Ox").0, list("+1/+1"));
        let mut t = start(x);
        as_copy_of(&mut t, &["Hydra"]);
        assert_eq!(newest(&t, "Hydra").0, [list("+1/+1"), list("head")].concat());
        let mut t = start(x);
        let spell = Target::Object(t.game.stack()[0].id);
        t.cast(A, "Echo", &[spell]);
        t.resolve();
        as_copy_of(&mut t, &["Ox"]);
        assert_eq!(newest(&t, "Ox").0, list("+1/+1"));
        as_copy_of(&mut t, &["Hydra"]);
        assert_eq!(newest(&t, "Hydra").0, [list("+1/+1"), list("head")].concat());
    }
}

/// Effects that change how many counters are put on something are for these, too.
#[test]
fn more_counters() {
    let seed = card(
        "Seed",
        json!({"types": ["enchantment"], "abilities": [{"change_counters": {"on": {"type": "creature"}, "times": 2}}]}),
    );
    let ox = having(
        creature("Ox", 2, 4),
        json!([{"enters_with": {"counters": [["+1/+1", 2]]}}]),
    );
    let mut t = game(vec![seed, ox, marked("Shape", "+1/+1")])
        .field(A, &["Seed"])
        .field(B, &["Ox"])
        .hand(A, &["Shape"])
        .start();
    enter(&mut t, A, "Shape", &["Ox"]);
    assert_eq!(newest(&t, "Ox").0, some(&[("+1/+1", 6)]));
}

/// From a graveyard: the card there, with what it says about entering itself.
#[test]
fn a_card_in_a_graveyard() {
    let ox = having(
        creature("Ox", 2, 4),
        json!([{"enters_with": {"counters": [["horn", 1]]}}]),
    );
    let mut s = game(vec![digger(), ox, creature("Elk", 3, 3)])
        .field(B, &["Elk"])
        .hand(A, &["Red"]);
    s.seat(B).graveyard = vec!["Ox".into()];
    let mut t = s.start();
    t.cast(A, "Red", &[]);
    t.resolve();
    assert_eq!(t.options().len(), 2, "not the Elk");
    as_copy_of(&mut t, &["Ox"]);
    assert_eq!(newest(&t, "Ox"), (some(&[("horn", 1), ("red", 1)]), true));
}

/// An ability in the exceptions is copied, the way it enters is not.
#[test]
fn an_ability_as_an_exception() {
    let killer = shape(
        "Killer",
        json!({
            "except": [{"add_ability": {"triggered": {"when": {"enters": "this"}, "do": {
                "targets": [{"what": {"permanent": {"all": [{"type": "creature"}, "other", {"shares": {"what": "name", "with": "this"}}]}}, "min": 0}],
                "effects": [{"destroy": {"target": 0}}]
            }}}}],
            "with": [{"tapped": true}]
        }),
    );
    let ox = having(
        creature("Ox", 2, 4),
        json!([trigger(json!({"enters": "this"}), json!([gain(1)]))]),
    );
    let mut t = game(vec![killer, ox, shape("Plain", json!({})), creature("Elk", 2, 2)])
        .field(B, &["Ox", "Elk"])
        .hand(A, &["Killer", "Plain", "Killer"])
        .start();
    for (name, asked, left, tapped) in [("Killer", 1, 1, true), ("Plain", 1, 1, false)] {
        let victim = t.target("Ox");
        t.cast(A, name, &[]);
        as_copy_of(&mut t, &["Ox"]);
        let mut chosen = 0;
        while !t.game.stack().is_empty() || t.asked() != "priority" {
            match t.asked().as_str() {
                "choose_target" => {
                    chosen += 1;
                    t.submit(Choice::Target(victim));
                }
                "priority" => t.resolve(),
                _ => t.submit(t.options()[0].clone()),
            }
        }
        assert_eq!((chosen, t.all_on_field("Ox").len()), (asked, left), "{name}");
        assert_eq!(newest(&t, "Ox"), (vec![], tapped), "{name}");
    }
    assert_eq!(t.life(A), 22);
    // Not a copy: no such ability.
    enter(&mut t, A, "Killer", &[]);
    assert!(t.lives("Elk") && t.lives("Killer") && !newest(&t, "Killer").1);
}

/// An effect from somewhere else sees what it is going to be (rule 614.12).
#[test]
fn others_say_how_it_enters() {
    let frost = card(
        "Frost",
        json!({"types": ["enchantment"], "abilities": [
            {"static": {"affects": {"subtype": "Elk"}, "gives": [{"enters_with": {"tapped": true, "counters": [["ice", 1]]}}]}}
        ]}),
    );
    let elk = with(creature("Elk", 2, 2), json!({"subtypes": ["Elk"]}));
    let shape = shape("Shape", json!({"with": [{"counters": [["+1/+1", 1]]}]}));
    for (of, counters, tapped) in [
        ("Elk", some(&[("+1/+1", 1), ("ice", 1)]), true),
        ("Ox", some(&[("+1/+1", 1)]), false),
    ] {
        let mut t = game(vec![frost.clone(), elk.clone(), creature("Ox", 2, 2), shape.clone()])
            .field(B, &["Frost", "Elk", "Ox"])
            .hand(A, &["Shape"])
            .start();
        enter(&mut t, A, "Shape", &[of]);
        assert_eq!(newest(&t, of), (counters, tapped));
    }
}

/// Reanimated or made as a token it works in the same way: `X` is 0 then.
#[test]
fn not_cast() {
    let ego = with(
        shape(
            "Ego",
            json!({"with": [{"tapped": true, "counters": [["+1/+1", {"plus": ["x", 1]}]]}]}),
        ),
        json!({"cost": "{X}"}),
    );
    let raise = instant(
        "Raise",
        &[json!({"card_in": {"zone": "graveyard", "filter": {"type": "creature"}}})],
        json!([{"put_onto_battlefield": {"what": {"target": 0}}}]),
    );
    let twin = instant("Twin", &[a_creature()], json!([{"create_copy": {"of": {"target": 0}}}]));
    let mut s = game(vec![ego, raise, twin, creature("Ox", 2, 4)])
        .field(B, &["Ox", "Ego"])
        .hand(A, &["Raise", "Twin"]);
    s.seat(A).graveyard = vec!["Ego".into()];
    let mut t = s.start();
    let (dead, alive) = (Target::Object(t.game.player(A).graveyard[0]), t.target("Ego"));
    for (name, at) in [("Raise", dead), ("Twin", alive)] {
        t.cast(A, name, &[at]);
        as_copy_of(&mut t, &["Ox"]);
        assert_eq!(newest(&t, "Ox"), (some(&[("+1/+1", 1)]), true), "{name}");
    }
    assert!(
        t.game
            .object(*t.all_on_field("Ox").iter().max().unwrap())
            .unwrap()
            .token
    );
}

/// Rule 603.12: "when you do" is about the permanent, not about the spell that
/// it was while its player chose what to copy.
#[test]
fn for_as_long_as_the_copy_is_there() {
    let jailer = shape(
        "Jailer",
        json!({"when_you_do": {"effects": [
            {"tap": "that"},
            {"modify": {"what": "that", "gives": [{"rule": "doesnt_untap"}],
                "until": {"while_this": {"controller": "you"}}}}
        ]}}),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![jailer, creature("Ox", 2, 4), kill])
        .field(B, &["Ox"])
        .hand(A, &["Jailer", "Kill"])
        .start();
    let ox = t.on_field("Ox");
    let tapped = |t: &Table| t.game.object(ox).unwrap().tapped;
    t.cast(A, "Jailer", &[]);
    as_copy_of(&mut t, &["Ox"]);
    t.resolve_all();
    assert!(tapped(&t));
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(tapped(&t), "the Jailer is still there");
    t.go_to_turn(3, Step::PrecombatMain);
    let all = t.all_on_field("Ox");
    let copy = *all.iter().find(|id| **id != ox).unwrap();
    t.cast_and_resolve(A, "Kill", &[Target::Object(copy)]);
    t.go_to_turn(4, Step::PrecombatMain);
    assert!(!tapped(&t));
}
