//! Things in common: targets that have to go together, targets that depend on
//! earlier ones, "shares a creature type with", "three with the same name",
//! and things that enter attached.

use crate::picking::{begin, choose};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn creatures() -> Vec<Json> {
    let of =
        |name: &str, p, types: Json, cost: &str| with(creature(name, p, 5), json!({"subtypes": types, "cost": cost}));
    vec![
        of("Elf", 1, json!(["Elf", "Druid"]), "{1}"),
        of("Archer", 2, json!(["Elf", "Archer"]), "{2}"),
        of("Druid", 3, json!(["Human", "Druid"]), "{3}"),
        of("Golem", 4, json!(["Golem"]), "{4}"),
    ]
}
/// An instant with these entries for `targets`.
fn spell(name: &str, targets: Json, effects: Json) -> Json {
    card(
        name,
        json!({"types": ["instant"], "spell": {"targets": targets, "effects": effects}}),
    )
}
fn table(more: Vec<Json>) -> Setup {
    let mut all = creatures();
    all.extend(more);
    game(all)
}
/// Starts casting it and gives the names of what it can target.
fn aim(t: &mut Table, name: &str) -> Vec<String> {
    let id = t
        .game
        .player(A)
        .hand
        .iter()
        .copied()
        .find(|id| t.game.name(*id) == name);
    t.give_priority(A);
    t.submit(Choice::Cast(id.unwrap()));
    aims(t)
}
fn aims(t: &Table) -> Vec<String> {
    let name = |c: &Choice| match c {
        Choice::Target(Target::Object(id)) => t.game.name(*id),
        Choice::Target(Target::Player(p)) => format!("player {}", p.0),
        c => format!("{c:?}"),
    };
    let mut all: Vec<String> = t.options().iter().map(name).collect();
    all.sort();
    all
}
fn aim_at(t: &mut Table, name: &str) -> Vec<String> {
    let c = Choice::Target(t.target(name));
    t.submit(c);
    aims(t)
}

/// "Exile up to three target creatures with total mana value 5 or less" and
/// "... that share a creature type", "... with different controllers" (rule
/// 601.2c: the targets are chosen so that all of them are legal together).
#[test]
fn targets_that_go_together() {
    let exile = |limit: Json| {
        let targets = json!([{"what": a_creature(), "min": 0, "max": 3, "limit": limit}]);
        spell("Beam", targets, json!([{"exile": {"target": 0}}]))
    };
    let start = |limit: Json| {
        table(vec![exile(limit)])
            .field(A, &["Elf", "Druid"])
            .field(B, &["Archer", "Golem"])
            .hand(A, &["Beam"])
            .start()
    };
    let mut t = start(json!({"total": {"of": "mana_value", "at_most": 5}}));
    assert_eq!(aim(&mut t, "Beam"), ["Archer", "Done", "Druid", "Elf", "Golem"]);
    assert_eq!(aim_at(&mut t, "Druid"), ["Archer", "Done", "Elf"]);
    // Nothing is left to choose, so the spell has been cast.
    aim_at(&mut t, "Archer");
    assert_eq!(*t.kind(), DecisionKind::Priority);

    let mut t = start(json!({"same": "creature_type"}));
    aim(&mut t, "Beam");
    assert_eq!(aim_at(&mut t, "Elf"), ["Archer", "Done", "Druid"]);
    // The third one needs something in common with both.
    aim_at(&mut t, "Archer");
    assert_eq!(*t.kind(), DecisionKind::Priority);

    let mut t = start(json!({"different": "controller"}));
    aim(&mut t, "Beam");
    assert_eq!(aim_at(&mut t, "Elf"), ["Archer", "Done", "Golem"]);
}

/// Rule 601.2c: with a fixed number, only what can still be completed is
/// offered, and the spell can't be cast at all if there is no such group.
#[test]
fn only_what_can_be_completed() {
    let two = spell(
        "Beam",
        json!([{"what": a_creature(), "min": 2, "max": 2, "limit": {"same": "creature_type"}}]),
        json!([{"exile": {"target": 0}}]),
    );
    let mut t = table(vec![two.clone()])
        .field(B, &["Elf", "Archer", "Golem"])
        .hand(A, &["Beam"])
        .start();
    assert_eq!(aim(&mut t, "Beam"), ["Archer", "Elf"]);
    let mut t = table(vec![two]).field(B, &["Elf", "Golem"]).hand(A, &["Beam"]).start();
    t.give_priority(A);
    assert!(!t.castable("Beam"));
}

/// Rule 608.2b: targets that don't go together any more are illegal, all of
/// them, so nothing happens.
#[test]
fn they_have_to_go_together_later_as_well() {
    let beam = spell(
        "Beam",
        json!([{"what": a_creature(), "min": 0, "max": 2, "limit": {"different": "controller"}}]),
        json!([{"exile": {"target": 0}}]),
    );
    let take = spell(
        "Take",
        json!([{"what": a_creature()}]),
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"]}}]),
    );
    let mut t = table(vec![beam, take])
        .field(A, &["Elf"])
        .field(B, &["Golem"])
        .hand(A, &["Beam"])
        .hand(B, &["Take"])
        .start();
    let (elf, golem) = (t.target("Elf"), t.target("Golem"));
    t.cast(A, "Beam", &[elf, golem]);
    t.cast(B, "Take", &[elf]);
    t.resolve_all();
    assert!(t.lives("Elf") && t.lives("Golem"), "both belong to one player now");
}

/// "Target player and target creature that player controls": the second one
/// depends on the first.
#[test]
fn what_that_player_controls() {
    let raid = spell(
        "Raid",
        json!([
            {"what": {"player": "any"}},
            {"what": {"permanent": {"all": [{"type": "creature"}, {"controlled_by": {"target": 0}}]}}}
        ]),
        json!([{"tap": {"target": 1}}]),
    );
    let mut t = table(vec![raid.clone()])
        .field(A, &["Elf"])
        .field(B, &["Archer", "Golem"])
        .hand(A, &["Raid"])
        .start();
    aim(&mut t, "Raid");
    t.submit(Choice::Target(Target::Player(B)));
    assert_eq!(aims(&t), ["Archer", "Golem"]);
    let mut t = table(vec![raid]).field(B, &["Archer"]).hand(A, &["Raid"]).start();
    // Nothing could be chosen for A.
    assert_eq!(aim(&mut t, "Raid"), ["player 1"]);
}

/// "Each creature gets +1/+1 for each other creature that shares a creature
/// type with it": the number is another one for each of them.
#[test]
fn a_number_for_each_of_them() {
    let shares = json!({"shares": {"what": "creature_type", "with": "that", "another": true}});
    let n = json!({"count": {"all": [{"type": "creature"}, shares]}});
    let coat = card(
        "Coat",
        json!({"types": ["artifact"], "abilities": [
            {"static": {"affects": {"type": "creature"}, "gives": [{"add_pt": [n, n]}]}}
        ]}),
    );
    let t = table(vec![coat])
        .field(A, &["Coat", "Elf", "Druid"])
        .field(B, &["Archer", "Golem"])
        .start();
    // The Elf Druid shares a type with both, those only with the Elf Druid.
    assert_eq!(t.pt("Elf"), (3, 7));
    assert_eq!((t.pt("Archer"), t.pt("Druid")), ((3, 6), (4, 6)));
    assert_eq!(t.pt("Golem"), (4, 5));
}

/// "If you control three or more creatures with the same name, you win."
#[test]
fn how_many_are_alike() {
    let same =
        json!({"alike": {"of": {"each": {"all": [{"type": "creature"}, {"controller": "you"}]}}, "what": "name"}});
    let vote = spell(
        "Vote",
        json!([]),
        json!([{"if": {"is": {"at_least": [same, 3]}, "then": [{"gain_life": {"amount": 5}}]}}]),
    );
    for (field, life) in [(["Elf", "Elf", "Golem"], 20), (["Elf", "Elf", "Elf"], 25)] {
        let mut t = table(vec![vote.clone()])
            .field(A, &field)
            .field(B, &["Elf"])
            .hand(A, &["Vote"])
            .start();
        t.cast_and_resolve(A, "Vote", &[]);
        assert_eq!(t.life(A), life);
    }
}

/// "Return this card from your graveyard to the battlefield attached to that
/// creature": it doesn't target, and an Aura that can't enchant it stays where
/// it is (rule 303.4g). Equipment enters on its own then (rule 301.5e).
#[test]
fn entering_attached() {
    let back = |what: Json| json!([{"put_onto_battlefield": {"what": {"cards_in": {"zone": "graveyard", "who": "you", "filter": what}}, "attached_to": {"target": 0}}}]);
    let aura = card(
        "Wings",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"all": [{"type": "creature"}, {"controller": "you"}]},
               "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [1, 1]}]}}]}),
    );
    let sword = card(
        "Sword",
        json!({"types": ["artifact"], "subtypes": ["Equipment"],
               "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [2, 0]}]}}]}),
    );
    let ward = with(creature("Ghost", 1, 1), json!({"keywords": ["shroud"]}));
    let any = json!([{"what": {"permanent": "any"}}]);
    let cards = vec![
        aura,
        sword,
        ward,
        card("Rock", json!({"types": ["artifact"]})),
        spell("Return", any, back(json!("any"))),
        spell("Drop", json!([]), json!([{"discard": {"count": 2}}])),
    ];
    for (host, pt, aura_there) in [
        ("Elf", Some((4, 6)), true),
        ("Archer", None, false),
        ("Rock", None, false),
    ] {
        let mut t = table(cards.clone())
            .field(A, &["Elf", "Rock"])
            .field(B, &["Archer"])
            .hand(A, &["Return", "Drop", "Wings", "Sword"])
            .start();
        begin(&mut t, "Drop", &[]);
        choose(&mut t, "Wings");
        choose(&mut t, "Sword");
        let host = t.target(host);
        t.cast_and_resolve(A, "Return", &[host]);
        assert_eq!(t.lives("Wings"), aura_there);
        assert_eq!(t.in_graveyard(A, "Wings"), !aura_there);
        assert!(t.lives("Sword"));
        if let Some(pt) = pt {
            assert_eq!(t.pt("Elf"), pt);
        }
    }
}

/// "Attach any number of target Equipment to it": all of them.
#[test]
fn several_at_once() {
    let sword = |n: &str| {
        card(
            n,
            json!({"types": ["artifact"], "subtypes": ["Equipment"],
                   "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [1, 0]}]}}]}),
        )
    };
    let arm = spell(
        "Arm",
        json!([{"what": {"permanent": {"subtype": "Equipment"}}, "min": 0, "max": 9}, {"what": a_creature()}]),
        json!([{"attach": {"what": {"target": 0}, "to": {"target": 1}}}]),
    );
    let mut t = table(vec![sword("Axe"), sword("Bow"), arm])
        .field(A, &["Elf", "Axe", "Bow"])
        .hand(A, &["Arm"])
        .start();
    let id = t
        .game
        .player(A)
        .hand
        .iter()
        .copied()
        .find(|id| t.game.name(*id) == "Arm");
    t.give_priority(A);
    t.submit(Choice::Cast(id.unwrap()));
    for c in [
        Choice::Target(t.target("Axe")),
        Choice::Target(t.target("Bow")),
        Choice::Done,
        Choice::Target(t.target("Elf")),
    ] {
        if t.options().contains(&c) {
            t.submit(c);
        }
    }
    t.resolve_all();
    assert_eq!(t.pt("Elf"), (3, 5));
}
