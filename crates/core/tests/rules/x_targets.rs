//! X that the targets need (rules 107.3, 601.2b-c) together with cheaper and dearer
//! spells, creatures that help to pay, free spells, copies and several targets.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn elf(name: &str, cost: &str) -> Json {
    with(creature(name, 2, 2), json!({ "cost": cost }))
}
fn just_x(kind: &str) -> Json {
    json!({"permanent": {"all": [{"type": kind}, {"mana_value_at_most": "x"}, {"mana_value_at_least": "x"}]}})
}
fn at_most_x() -> Json {
    json!({"permanent": {"all": [{"type": "creature"}, {"mana_value_at_most": "x"}]}})
}
/// "Destroy these targets", for {X}{R}.
fn trap(targets: Vec<Json>, more: Json) -> Json {
    let effects: Vec<Json> = (0..targets.len()).map(|i| json!({"destroy": {"target": i}})).collect();
    let targets: Vec<Json> = targets
        .into_iter()
        .map(|t| {
            if t.get("what").is_some() {
                t
            } else {
                json!({ "what": t })
            }
        })
        .collect();
    let spell = card(
        "Trap",
        json!({"types": ["instant"], "cost": "{X}{R}", "spell": {"targets": targets, "effects": effects}}),
    );
    with(spell, more)
}
fn table(more: Vec<Json>) -> Setup {
    let elves = [
        ("Seed", "{0}"),
        ("Ash", "{1}"),
        ("Birch", "{2}"),
        ("Cedar", "{3}"),
        ("Date", "{4}"),
    ];
    let mut all: Vec<Json> = elves.iter().map(|(n, c)| elf(n, c)).collect();
    all.push(card("Mountain", json!({"types": ["land"], "subtypes": ["Mountain"]})));
    all.extend(more);
    game(all)
}
fn begin(s: Setup) -> Table {
    let mut t = s.hand(A, &["Trap"]).start();
    t.give_priority(A);
    t
}
/// The numbers for X, if it can be cast. Only one is not asked for.
fn numbers(t: &mut Table) -> Option<Vec<u32>> {
    let id = t.in_hand(A, "Trap");
    if !t.options().contains(&Choice::Cast(id)) {
        return None;
    }
    t.submit(Choice::Cast(id));
    let number = |c: &Choice| match c {
        Choice::Number(n) => *n,
        c => panic!("{c:?}"),
    };
    Some(t.options().iter().map(number).collect())
}
fn lands(n: usize) -> Vec<&'static str> {
    vec!["Mountain"; n]
}

/// Rule 601.2f: what makes the spell cheaper or dearer counts for X too.
#[test]
fn cheaper_and_dearer() {
    let change = |name: &str, by: i32| {
        card(
            name,
            json!({"types": ["enchantment"], "abilities": [{"change_cost": {"spells": "any", "who": "any", "by": by}}]}),
        )
    };
    for (field, all) in [
        (&[] as &[&str], Some(vec![1, 2])),
        (&["Cheap"], Some(vec![1, 2, 3])),
        (&["Dear"], Some(vec![1])),
        (&["Dear", "Dear"], None),
    ] {
        let s = table(vec![
            trap(vec![just_x("creature")], json!({})),
            change("Cheap", -1),
            change("Dear", 1),
        ]);
        let theirs = [&["Ash", "Birch", "Cedar"], field].concat();
        let mut t = begin(s.field(A, &lands(3)).field(B, &theirs));
        assert_eq!(numbers(&mut t), all, "{field:?}");
    }
}

/// Rule 702.51a: creatures that help to pay count as well.
#[test]
fn with_convoke() {
    let s = table(vec![
        trap(vec![just_x("creature")], json!({"keywords": ["convoke"]})),
        creature("Imp", 1, 1),
    ]);
    let mut t = begin(
        s.field(A, &[lands(1), vec!["Imp", "Imp", "Imp"]].concat())
            .field(B, &["Cedar", "Date"]),
    );
    // The Imps themselves are worth nothing.
    assert_eq!(numbers(&mut t), Some(vec![0, 3]));
    t.submit(Choice::Number(3));
    let cedar = t.target("Cedar");
    t.submit(Choice::Target(cedar));
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    t.resolve_all();
    assert!(!t.lives("Cedar") && t.lives("Date"));
}

/// Two targets need the same X. Without a pair of them it can't be cast.
#[test]
fn two_targets_with_one_x() {
    let clock = |name: &str, cost: &str| card(name, json!({"types": ["artifact"], "cost": cost}));
    let s = || {
        table(vec![
            trap(vec![just_x("creature"), just_x("artifact")], json!({})),
            clock("Clock", "{2}"),
            clock("Watch", "{3}"),
        ])
        .field(A, &lands(6))
    };
    let mut t = begin(s().field(B, &["Ash", "Birch", "Date", "Clock", "Watch"]));
    assert_eq!(numbers(&mut t), Some(vec![2]));
    let mut t = begin(s().field(B, &["Ash", "Date", "Clock", "Watch"]));
    assert_eq!(numbers(&mut t), None);
}

/// "Up to one target": there is always an X that is good enough. "X or less" is
/// possible from the smallest one on.
#[test]
fn up_to_one_and_x_or_less() {
    let s = |what: Json| table(vec![trap(vec![what], json!({}))]).field(A, &lands(5));
    let maybe = json!({"what": just_x("creature"), "min": 0});
    let mut t = begin(s(maybe).field(B, &["Birch"]));
    assert_eq!(numbers(&mut t), Some(vec![0, 1, 2, 3, 4]));
    let mut t = begin(s(at_most_x()).field(B, &["Birch", "Cedar"]));
    assert_eq!(numbers(&mut t), Some(vec![2, 3, 4]));
}

/// Rule 107.3b: for nothing, X is 0, so only a creature with mana value 0 is a
/// target. A token has that too (202.3b).
#[test]
fn without_paying_its_mana_cost() {
    let gate = card(
        "Gate",
        json!({"types": ["enchantment"], "abilities": [{"rules_for": {"rules": [
            {"may_play": {"what": {"type": "instant"}, "from": "hand", "free": true}}
        ]}}]}),
    );
    let imp = with(creature("Imp", 1, 1), json!({"token": true}));
    for (theirs, ways) in [(&["Birch"] as &[&str], 0), (&["Seed", "Birch"], 1), (&["Imp"], 1)] {
        let s = table(vec![
            trap(vec![just_x("creature")], json!({})),
            gate.clone(),
            imp.clone(),
        ]);
        let t = begin(s.field(A, &["Gate"]).field(B, theirs));
        assert_eq!(t.ways("Trap").len(), ways, "{theirs:?}");
    }
}

/// Rule 107.3a: X in an alternative cost is announced in the same way.
#[test]
fn x_in_flashback() {
    let mut s = table(vec![trap(
        vec![just_x("creature")],
        json!({"keywords": [{"flashback": "{X}{X}{R}"}]}),
    )])
    .field(A, &lands(5))
    .field(B, &["Ash", "Birch", "Cedar"]);
    s.seat(A).graveyard = vec!["Trap".into()];
    let mut t = s.start();
    t.give_priority(A);
    t.cast_by_at(A, "Trap", "flashback", &[]);
    let all = t.options().to_vec();
    assert_eq!(all, [Choice::Number(1), Choice::Number(2)]);
}

/// Rules 707.10, 707.10c: a copy has the same X, and its new target needs that
/// mana value too.
#[test]
fn a_copy_has_the_same_x() {
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}, "new_targets": true}}]),
    );
    let s = table(vec![
        trap(vec![just_x("creature")], json!({})),
        echo,
        elf("Beech", "{2}"),
    ])
    .field(A, &lands(5))
    .field(B, &["Birch", "Beech", "Cedar"])
    .hand(A, &["Trap", "Echo"]);
    let mut t = s.start();
    let id = t.in_hand(A, "Trap");
    t.submit(Choice::Cast(id));
    t.submit(Choice::Number(2));
    let birch = t.target("Birch");
    t.submit(Choice::Target(birch));
    t.submit(Choice::AutoPay);
    let it = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Echo", &[it]);
    t.resolve();
    let mut seen = vec![];
    while !t.has_priority() {
        let named = |c: &Choice| match c {
            Choice::Target(Target::Object(o)) => t.game.name(*o),
            c => format!("{c:?}"),
        };
        seen.extend(t.options().iter().map(named));
        let beech = Choice::Target(t.target("Beech"));
        let c = if t.options().contains(&beech) {
            beech
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    assert!(!seen.contains(&"Cedar".to_string()), "{seen:?}");
    t.resolve_all();
    assert!(!t.lives("Birch") && !t.lives("Beech") && t.lives("Cedar"));
}

/// Rule 608.2b: with another mana value it is no target any more when the spell
/// resolves.
#[test]
fn it_doesnt_fit_any_more() {
    let turn = instant(
        "Turn",
        &[a_creature()],
        json!([{"become_copy": {"what": {"target": 0}, "of": {"each": {"named": "Cedar"}}, "until": "forever"}}]),
    );
    let s = table(vec![trap(vec![just_x("creature")], json!({})), turn])
        .players(3)
        .field(A, &lands(3))
        .field(B, &["Birch"])
        .field(C, &["Cedar"])
        .hand(B, &["Turn"]);
    let mut t = begin(s);
    let id = t.in_hand(A, "Trap");
    t.submit(Choice::Cast(id));
    if t.asked() == "choose_x" {
        t.submit(Choice::Number(2));
    }
    let birch = t.target("Birch");
    if t.asked() == "choose_target" {
        t.submit(Choice::Target(birch));
    }
    if t.asked() == "pay_mana" {
        t.submit(Choice::AutoPay);
    }
    t.cast(B, "Turn", &[birch]);
    t.resolve_all();
    assert_eq!(t.all_on_field("Cedar").len(), 2);
}

/// Hexproof creatures are no targets, so they are no reason for an X.
#[test]
fn only_what_can_be_a_target() {
    let safe = with(elf("Safe", "{3}"), json!({"keywords": ["hexproof"]}));
    let s = table(vec![trap(vec![just_x("creature")], json!({})), safe]).field(A, &lands(5));
    let mut t = begin(s.field(B, &["Safe", "Ash"]));
    assert_eq!(numbers(&mut t), Some(vec![1]));
}

/// "This spell costs {1} more for each target": the cost depends on X and on the
/// targets.
#[test]
fn dearer_for_its_targets() {
    let ward = card(
        "Ward",
        json!({"types": ["enchantment"], "abilities": [{"change_cost": {
            "spells": "any", "who": "opponent", "by": 2, "targets": {"all": [{"type": "creature"}, {"mana_value_at_least": 2}]}}}]}),
    );
    let s = table(vec![trap(vec![just_x("creature")], json!({})), ward]).field(A, &lands(4));
    let mut t = begin(s.field(B, &["Ward", "Ash", "Birch", "Cedar"]));
    // Two and three would cost {2}{R} and {3}{R} and {2} more.
    assert_eq!(numbers(&mut t), Some(vec![1]));
}
