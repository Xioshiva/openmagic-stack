//! What a sentence is about, and for how long: found by comparing how real
//! cards are written with how they are defined (rules 113.7a, 608.2h, 611.2c,
//! 701.19c).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn cheap(name: &str) -> Json {
    with(creature(name, 2, 2), json!({"cost": "{0}", "keywords": ["flash"]}))
}

/// "Destroy all creatures. They can't be regenerated": that is only about what
/// is destroyed then (rule 701.19c). A creature that enters later in the turn
/// can be regenerated. `each` in the first effect would mean every creature for
/// the rest of the turn (rule 611.2c), so the creatures are picked first.
#[test]
fn they_cannot_be_regenerated() {
    let doom = instant(
        "Doom",
        &[],
        json!([
            {"pick": {"from": {"each": {"type": "creature"}}, "all": true}},
            {"modify": {"what": "picked", "gives": [{"rule": "cant_be_regenerated"}]}},
            {"destroy": "picked"}
        ]),
    );
    let mend = instant("Mend", &[a_creature()], json!([{"regenerate": {"target": 0}}]));
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![creature("Bear", 2, 2), cheap("Late"), doom, mend, kill])
        .field(B, &["Bear"])
        .hand(A, &["Mend", "Doom", "Late", "Mend", "Kill"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Mend", &[bear]);
    t.cast_and_resolve(A, "Doom", &[]);
    assert!(t.in_graveyard(B, "Bear"));
    t.cast_and_resolve(A, "Late", &[]);
    let late = t.target("Late");
    t.cast_and_resolve(A, "Mend", &[late]);
    t.cast_and_resolve(A, "Kill", &[late]);
    assert!(t.lives("Late"));
}

/// Rule 608.2h: "gain control of all artifacts your opponents control. Untap them.
/// They gain haste": once you control them, "them" are still the same ones.
#[test]
fn them_after_they_changed_sides() {
    let theirs = json!({"each": {"all": [{"type": "artifact"}, {"controller": "opponent"}]}});
    let haste = json!([{"add_keyword": "haste"}]);
    let raid = instant(
        "Raid",
        &[],
        json!([
            {"pick": {"from": theirs, "all": true}},
            {"modify": {"what": "picked", "gives": ["gain_control"]}},
            {"untap": "picked"},
            {"modify": {"what": "picked", "gives": haste}}
        ]),
    );
    let bend = instant("Bend", &[], json!([{"tap": {"each": {"type": "artifact"}}}]));
    let robot = |name| with(creature(name, 2, 2), json!({"types": ["artifact", "creature"]}));
    let mut t = game(vec![raid, bend, robot("Robot"), robot("Mine")])
        .field(A, &["Mine"])
        .field(B, &["Robot"])
        .hand(A, &["Bend", "Raid"])
        .start();
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Bend", &[]);
    t.cast_and_resolve(A, "Raid", &[]);
    assert_eq!((t.object("Robot").tapped, t.object("Mine").tapped), (false, true));
    assert!(t.now("Robot").has(&Keyword::Haste) && !t.now("Mine").has(&Keyword::Haste));
    t.attack(&["Robot"]);
}

/// "Exile another creature card from your graveyard: return this card": it does
/// not pay for itself, neither as an ability nor as a way to cast it.
#[test]
fn another_card_from_the_graveyard() {
    let cost = json!([{"mana": "{0}"}, {"exile": {"what": {"type": "creature"}, "from": "graveyard"}}]);
    let back = json!({"effects": [{"put_onto_battlefield": {"what": "this"}}]});
    let hound = with(
        creature("Hound", 2, 2),
        json!({"abilities": [{"activated": {"cost": cost, "from": "graveyard", "do": back}}]}),
    );
    let brute = with(
        creature("Brute", 2, 2),
        json!({"ways": [{"name": "again", "cost": cost, "from": "graveyard"}]}),
    );
    for more in [false, true] {
        for name in ["Hound", "Brute"] {
            let mut s = game(vec![hound.clone(), brute.clone(), creature("Bear", 2, 2)]);
            s.seat(A).graveyard = vec![name.into()];
            if more {
                s.seat(A).graveyard.push("Bear".into());
            }
            let mut t = s.start();
            t.to(Step::PrecombatMain);
            t.give_priority(A);
            let id = t.game.player(A).graveyard[0];
            let offered = t.castable(name) || !t.activations_of(id).is_empty();
            assert_eq!(offered, more, "{name}");
            if more {
                match name {
                    "Hound" => t.submit(t.activations_of(t.game.player(A).graveyard[0])[0].clone()),
                    _ => t.cast_by(A, name, "again"),
                }
                t.whatever();
                t.resolve_all();
                assert!(t.lives(name) && t.in_exile("Bear"));
            }
        }
    }
}

/// Rules 113.7a, 608.2h, 608.2b: "sacrifice this: gain control of target creature
/// with power up to the number of counters on it" uses the counters it had,
/// as the target is chosen and as it is checked again.
#[test]
fn a_target_measured_by_what_was_sacrificed() {
    let power = json!({"power_at_most": {"counters_on": {"on": "this", "kind": "charge"}}});
    let lure = card(
        "Lure",
        json!({"types": ["enchantment"], "abilities": [
            {"enters_with": {"counters": [["charge", 2]]}},
            {"activated": {"cost": ["sacrifice_this"], "do": {
                "targets": [{"what": {"permanent": {"all": [{"type": "creature"}, power]}}}],
                "effects": [{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]}}}
        ]}),
    );
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [1, 1]}]}}]),
    );
    for grown in [false, true] {
        let mut t = game(vec![
            with(lure.clone(), json!({"cost": "{0}", "keywords": ["flash"]})),
            grow.clone(),
            creature("Bear", 2, 2),
            creature("Ox", 3, 3),
        ])
        .field(B, &["Bear", "Ox"])
        .hand(A, &["Lure"])
        .hand(B, &["Grow"])
        .start();
        t.cast_and_resolve(A, "Lure", &[]);
        t.give_priority(A);
        let bear = t.target("Bear");
        t.activate(A, "Lure", &[bear]);
        assert!(!t.lives("Lure"));
        if grown {
            t.cast(B, "Grow", &[bear]);
        }
        t.resolve_all();
        let owner = t.game.controller(t.on_field("Bear"));
        assert_eq!(owner, Some(if grown { B } else { A }));
    }
}

/// Rule 611.2c: "creatures without flying can't block this turn" follows what
/// each creature is at the moment, for the whole turn.
#[test]
fn without_flying_right_now() {
    let shake = instant(
        "Shake",
        &[],
        json!([{"modify": {"what": {"each": {"all": [{"type": "creature"}, {"not": {"keyword": "flying"}}]}},
            "gives": [{"rule": "cant_block"}]}}]),
    );
    let lift = instant(
        "Lift",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_keyword": "flying"}]}}]),
    );
    let ground = instant(
        "Ground",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"remove_keyword": "flying"}]}}]),
    );
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Ox", 3, 3),
        keywords(creature("Bird", 1, 1), &["flying"]),
        shake,
        lift,
        ground,
    ])
    .field(A, &["Bear"])
    .field(B, &["Ox", "Bird"])
    .hand(A, &["Shake", "Lift", "Ground"])
    .start();
    let (ox, bird) = (t.target("Ox"), t.target("Bird"));
    t.cast_and_resolve(A, "Shake", &[]);
    t.cast_and_resolve(A, "Lift", &[ox]);
    t.cast_and_resolve(A, "Ground", &[bird]);
    t.attack(&["Bear"]);
    t.go_to_blockers();
    let (ox, bird) = (t.on_field("Ox"), t.on_field("Bird"));
    let blocks = |id: ObjectId| {
        t.options()
            .iter()
            .any(|c| matches!(c, Choice::Block { blocker, .. } if *blocker == id))
    };
    assert_eq!((blocks(ox), blocks(bird)), (true, false));
}

/// Rule 611.2c: "until your next turn, creatures your opponents control attack
/// if able" is a rule for creatures that come later too, and no longer for one
/// that changes sides.
#[test]
fn creatures_that_opponents_control_later() {
    let rage = does_to_opponents();
    let mut t = game(vec![
        rage,
        with(cheap("Late"), json!({"keywords": ["haste"]})),
        creature("Bear", 2, 2),
    ])
    .field(B, &["Bear"])
    .hand(A, &["Rage"])
    .hand(B, &["Late"])
    .start();
    t.cast_and_resolve(A, "Rage", &[]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Late", &[]);
    t.go_to_attackers();
    assert_eq!(t.player_to_act(), B);
    // Both have to attack before the declaration can end.
    let mut declared = 0;
    while *t.kind() == DecisionKind::DeclareAttackers {
        assert!(!t.options().contains(&Choice::Done), "{declared} attack");
        t.submit(t.options()[0].clone());
        declared += 1;
    }
    assert_eq!(declared, 2);
}
fn does_to_opponents() -> Json {
    instant(
        "Rage",
        &[],
        json!([{"modify": {"what": {"each": {"all": [{"type": "creature"}, {"controller": "opponent"}]}},
            "gives": [{"rule": "must_attack"}], "until": "your_next_turn"}}]),
    )
}

/// Rules 614.12, 113.10: "creatures your opponents control enter tapped" and
/// "creatures you control enter with an additional +1/+1 counter" are effects of
/// what says so. The creatures have no ability that they could lose.
#[test]
#[ignore = "engine: a creature that loses its abilities does not enter tapped"]
fn entering_is_no_ability_of_the_creature() {
    let slow = card(
        "Slow",
        json!({"types": ["enchantment"], "abilities": [{"static": {
            "affects": {"all": [{"type": "creature"}, {"controller": "opponent"}]},
            "gives": [{"add_ability": {"enters_with": {"tapped": true}}}]}}]}),
    );
    let school = card(
        "School",
        json!({"types": ["enchantment"], "abilities": [{"static": {
            "affects": {"all": [{"type": "creature"}, {"controller": "you"}]},
            "gives": [{"add_ability": {"enters_with": {"counters": [["+1/+1", 1]]}}}]}}]}),
    );
    let blank = card(
        "Blank",
        json!({"types": ["enchantment"], "abilities": [{"static": {
            "affects": {"type": "creature"}, "gives": ["lose_all_abilities"]}}]}),
    );
    let cards = vec![slow, school, blank, cheap("Late")];
    for (first, second) in [("Blank", "Slow"), ("Slow", "Blank")] {
        let mut t = game(cards.clone())
            .field(A, &[first, second])
            .field(B, &["School"])
            .hand(B, &["Late"])
            .start();
        t.cast_and_resolve(B, "Late", &[]);
        assert_eq!((t.object("Late").tapped, t.pt("Late")), (true, (3, 3)), "{first} first");
    }
    let mut t = game(cards)
        .field(A, &["Blank"])
        .field(B, &["School"])
        .hand(B, &["Late"])
        .start();
    t.cast_and_resolve(B, "Late", &[]);
    assert_eq!(t.pt("Late"), (3, 3));
}

/// Rules 113.7a, 608.2h: "{0}: enchanted creature gets +1/+1" works after the Aura
/// is gone, for the creature that it was on.
#[test]
fn an_aura_that_is_gone_knows_its_creature() {
    let armor = card(
        "Armor",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"}, "abilities": [
            {"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [
                {"modify": {"what": "host", "gives": [{"add_pt": [1, 1]}]}}]}}}
        ]}),
    );
    let tear = instant(
        "Tear",
        &[json!({"permanent": {"type": "enchantment"}})],
        json!([{"destroy": {"target": 0}}]),
    );
    let moves = instant(
        "Move",
        &[json!({"permanent": {"type": "enchantment"}}), a_creature()],
        json!([{"attach": {"what": {"target": 0}, "to": {"target": 1}}}]),
    );
    for (spell, bear, ox) in [("Tear", (3, 3), (3, 3)), ("Move", (2, 2), (4, 4))] {
        let mut t = game(vec![
            armor.clone(),
            tear.clone(),
            moves.clone(),
            creature("Bear", 2, 2),
            creature("Ox", 3, 3),
        ])
        .field(B, &["Bear", "Ox"])
        .hand(A, &["Armor", spell])
        .start();
        t.to(Step::PrecombatMain);
        let creature = t.target("Bear");
        t.cast_and_resolve(A, "Armor", &[creature]);
        t.activate(A, "Armor", &[]);
        let armor = t.target("Armor");
        match spell {
            "Tear" => t.cast(A, "Tear", &[armor]),
            _ => t.cast(A, "Move", &[armor, t.target("Ox")]),
        }
        t.resolve_all();
        assert_eq!((t.pt("Bear"), t.pt("Ox")), (bear, ox), "{spell}");
    }
}

/// Rules 603.10a, 613.1f: a creature with "+1/+1 counter: has lifelink" and the like
/// loses it with the last counter, also in the middle of the same turn, and
/// damage dealt before that counts for the creature as it was (rule 608.2h).
#[test]
fn as_long_as_it_has_a_counter() {
    let priest = with(
        creature("Priest", 1, 1),
        json!({"abilities": [{"static": {
            "affects": {"all": [{"type": "creature"}, {"controller": "you"}, {"has_counter": "+1/+1"}]},
            "gives": [{"add_keyword": "lifelink"}]}}]}),
    );
    let sting = with(
        creature("Imp", 0, 1),
        json!({"abilities": [
            {"enters_with": {"counters": [["+1/+1", 1]]}},
            {"activated": {"cost": [{"remove_counters": {"kind": "+1/+1", "count": 1}}], "do": {
                "targets": [{"what": "any_target"}],
                "effects": [{"damage": {"amount": 1, "to": {"target": 0}}}]}}}
        ], "cost": "{0}"}),
    );
    let mut t = game(vec![priest, sting])
        .field(A, &["Priest"])
        .hand(A, &["Imp"])
        .start();
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Imp", &[]);
    assert!(t.now("Imp").has(&Keyword::Lifelink));
    t.activate(A, "Imp", &[Target::Player(B)]);
    t.resolve_all();
    // The counter was the cost, so the creature has no lifelink as it deals damage.
    assert_eq!((t.life(A), t.life(B)), (20, 19));
}
