//! Targets that belong together, when one of them is gone, for copies, and when
//! the player can't be a target any more (rules 115.7, 601.2c, 608.2b).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn elf(name: &str, cost: &str) -> Json {
    with(creature(name, 2, 2), json!({ "cost": cost }))
}
fn spell(name: &str, targets: Json, effects: Json) -> Json {
    card(
        name,
        json!({"types": ["instant"], "spell": {"targets": targets, "effects": effects}}),
    )
}
/// "Exile two target creatures controlled by different players."
fn beam() -> Json {
    spell(
        "Beam",
        json!([{"what": a_creature(), "min": 2, "max": 2, "limit": {"different": "controller"}}]),
        json!([{"exile": {"target": 0}}]),
    )
}
fn table(more: Vec<Json>) -> Setup {
    let elves = [("Ash", "{1}"), ("Birch", "{2}"), ("Cedar", "{3}"), ("Date", "{4}")];
    game(elves.map(|(n, c)| elf(n, c)).into_iter().chain(more).collect())
        .field(A, &["Ash", "Birch"])
        .field(B, &["Cedar", "Date"])
}
fn names(t: &Table) -> Vec<String> {
    let name = |c: &Choice| match c {
        Choice::Target(Target::Object(id)) => t.game.name(*id),
        c => format!("{c:?}"),
    };
    let mut all: Vec<String> = t.options().iter().map(name).collect();
    all.sort();
    all
}

/// Rule 608.2b: if one of the two is gone, there is only one target left, and
/// nothing is wrong with it.
#[test]
fn one_of_two_is_gone() {
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = table(vec![beam(), kill]).hand(A, &["Beam"]).hand(B, &["Kill"]).start();
    let (ash, cedar) = (t.target("Ash"), t.target("Cedar"));
    t.cast(A, "Beam", &[ash, cedar]);
    t.cast(B, "Kill", &[cedar]);
    t.resolve_all();
    assert!(t.in_exile("Ash") && t.in_graveyard(B, "Cedar"));
}

/// Rules 115.7d, 707.10c: new targets for a copy have to go together as well.
#[test]
fn a_copy_with_new_targets() {
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}, "new_targets": true}}]),
    );
    let start = || {
        let mut t = table(vec![beam(), echo.clone()]).hand(A, &["Beam", "Echo"]).start();
        let (ash, cedar) = (t.target("Ash"), t.target("Cedar"));
        t.cast(A, "Beam", &[ash, cedar]);
        let it = Target::Object(t.game.stack()[0].id);
        t.cast(A, "Echo", &[it]);
        t.resolve();
        t
    };
    // Every way to answer leads to two creatures of different players.
    let mut open = vec![vec![]];
    let mut ends = 0;
    while let Some(way) = open.pop() {
        let mut t = start();
        way.iter().for_each(|i: &usize| t.submit(t.options()[*i].clone()));
        if t.asked() == "priority" {
            ends += 1;
            t.resolve();
            let alive = |n: &&str| t.lives(n);
            assert_eq!(["Ash", "Birch"].iter().filter(|n| alive(n)).count(), 1, "{way:?}");
            assert_eq!(["Cedar", "Date"].iter().filter(|n| alive(n)).count(), 1, "{way:?}");
        } else {
            assert!(way.len() < 4, "{} {:?}", t.asked(), names(&t));
            open.extend((0..t.options().len()).map(|i| [way.clone(), vec![i]].concat()));
        }
    }
    assert!(ends >= 4, "{ends}");
}

/// Rules 608.2b, 702.11d: "target player and target creature that player
/// controls". The player got hexproof, but the creature is still theirs. If it
/// changes sides, it is no target any more.
#[test]
fn a_target_that_depends_on_a_player() {
    let raid = spell(
        "Raid",
        json!([
            {"what": {"player": "any"}},
            {"what": {"permanent": {"all": [{"type": "creature"}, {"controlled_by": {"target": 0}}]}}}
        ]),
        json!([{"lose_life": {"who": {"target": 0}, "amount": 3}}, {"exile": {"target": 1}}]),
    );
    let hide = spell("Hide", json!([]), json!([{"rules_for": {"rules": ["hexproof"]}}]));
    let steal = instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    for (answer, life, exiled) in [("Hide", 20, true), ("Steal", 17, false)] {
        let mut t = table(vec![raid.clone(), hide.clone(), steal.clone()])
            .hand(A, &["Raid", "Steal"])
            .hand(B, &["Hide"])
            .start();
        let cedar = t.target("Cedar");
        t.cast(A, "Raid", &[Target::Player(B), cedar]);
        match answer {
            "Hide" => t.cast(B, "Hide", &[]),
            _ => t.cast(A, "Steal", &[cedar]),
        }
        t.resolve_all();
        assert_eq!((t.life(B), t.in_exile("Cedar")), (life, exiled), "{answer}");
    }
}

/// Rules 702.16c, 303.4g: "return this card to the battlefield attached to target
/// creature" doesn't work with protection from its colour.
#[test]
fn attached_to_a_protected_creature() {
    let wings = card(
        "Wings",
        json!({"cost": "{W}", "types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"},
            "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [1, 1]}]}}]}),
    );
    let safe = keywords(creature("Safe", 1, 1), &[]);
    let safe = with(safe, json!({"keywords": [{"protection": {"color": "W"}}]}));
    let back = instant(
        "Back",
        &[a_creature()],
        json!([{"put_onto_battlefield": {"attached_to": {"target": 0},
            "what": {"cards_in": {"zone": "graveyard", "who": "you", "filter": {"subtype": "Aura"}}}}}]),
    );
    for (host, there) in [("Safe", false), ("Ash", true)] {
        let mut s = table(vec![wings.clone(), safe.clone(), back.clone()])
            .field(B, &["Safe"])
            .hand(A, &["Back"]);
        s.seat(A).graveyard = vec!["Wings".into()];
        let mut t = s.start();
        let host = t.target(host);
        t.cast_and_resolve(A, "Back", &[host]);
        assert_eq!((t.lives("Wings"), t.in_graveyard(A, "Wings")), (there, !there));
    }
}

fn mountain() -> Json {
    card("Mountain", json!({"types": ["land"], "subtypes": ["Mountain"]}))
}
fn worth_x() -> Json {
    json!({"all": [{"type": "creature"}, {"mana_value_at_most": "x"}, {"mana_value_at_least": "x"}]})
}
fn numbers(t: &Table) -> Vec<u32> {
    let number = |c: &Choice| match c {
        Choice::Number(n) => *n,
        c => panic!("{c:?}"),
    };
    t.options().iter().map(number).collect()
}

/// Rules 601.2b-c: X is announced before the targets, so "target creature with mana value
/// X" can be cast as soon as some X that can be paid for has a target.
#[test]
fn x_that_only_the_target_needs() {
    let trap = with(
        spell(
            "Trap",
            json!([{"what": {"permanent": worth_x()}}]),
            json!([{"destroy": {"target": 0}}]),
        ),
        json!({"cost": "{X}{R}"}),
    );
    // Four mana are enough for the creatures that cost {1}, {2} and {3}, but not for {4}.
    let four = ["Mountain"; 4];
    let start = |lands: &[&str], other: &[&str]| {
        let mut t = table(vec![trap.clone(), mountain()])
            .field(A, lands)
            .field(B, other)
            .hand(A, &["Trap"])
            .start();
        t.give_priority(A);
        t
    };
    let mut t = start(&four, &["Ash", "Cedar", "Date"]);
    let id = t.in_hand(A, "Trap");
    t.submit(Choice::Cast(id));
    assert_eq!((t.asked().as_str(), numbers(&t)), ("choose_x", vec![1, 3]));
    t.submit(Choice::Number(3));
    assert_eq!(names(&t), ["Cedar"]);
    for (lands, other, yes) in [
        (4, "Cedar", true),
        (3, "Cedar", false),
        (4, "Date", false),
        (2, "Ash", true),
    ] {
        let t = start(&four[..lands], &[other]);
        let id = t.in_hand(A, "Trap");
        assert_eq!(t.options().contains(&Choice::Cast(id)), yes, "{lands} {other}");
    }
}

/// The same for a mode, for an ability, and if a cost asks for X too.
#[test]
fn x_for_targets_and_costs() {
    let pick = with(
        card(
            "Pick",
            json!({"types": ["instant"], "spell": {"choose": 1, "modes": [
            {"effects": [{"destroy": {"target": 0}}], "targets": [{"what": {"permanent": worth_x()}}]},
            {"effects": [{"gain_life": {"amount": "x"}}]}]}}),
        ),
        json!({"cost": "{X}{R}"}),
    );
    let forge = card(
        "Forge",
        json!({"types": ["artifact"], "abilities": [{"activated": {
            "cost": ["tap", {"sacrifice": {"what": worth_x()}}],
            "do": {"effects": [{"destroy": {"target": 0}}], "targets": [{"what": {"permanent": {
                "all": [{"type": "creature"}, {"controller": "opponent"},
                    {"mana_value_at_most": {"plus": ["x", 1]}}, {"mana_value_at_least": {"plus": ["x", 1]}}]}}}]}}}]}),
    );
    let all = || table(vec![pick.clone(), forge.clone(), mountain()]).hand(A, &["Pick"]);
    // The first mode needs three mana here.
    for (lands, modes) in [(3, 2), (2, 1)] {
        let mut t = all().field(A, &["Mountain"; 3][..lands]).field(B, &["Birch"]).start();
        t.give_priority(A);
        let id = t.in_hand(A, "Pick");
        t.submit(Choice::Cast(id));
        assert_eq!(t.options().len(), modes);
        if modes == 2 {
            assert_eq!(t.asked(), "choose_mode");
            t.submit(Choice::Mode(0));
            assert_eq!(numbers(&t), [2]);
        }
    }
    // {2} for {3}, but nothing for {1} or {4}.
    let mut t = all()
        .field(A, &["Forge", "Birch"])
        .field(B, &["Ash", "Cedar", "Date"])
        .start();
    t.give_priority(A);
    let use_it = t.activations("Forge")[0].clone();
    t.submit(use_it);
    assert_eq!(numbers(&t), [2]);
    t.submit(Choice::Number(2));
    assert_eq!(names(&t), ["Cedar"]);
    let mut t = all().field(A, &["Forge", "Birch"]).field(B, &["Ash", "Date"]).start();
    t.give_priority(A);
    assert!(t.activations("Forge").is_empty());
}
