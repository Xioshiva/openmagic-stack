//! Haunt, Flagbearers, special actions, regeneration that never ends and other
//! rules that only a few cards need, together with the rules that all cards need.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn law(name: &str, who: &str, rule: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"rules_for": {"who": who, "rules": [rule]}}]}),
    )
}
fn bolt() -> Json {
    instant(
        "Bolt",
        &[json!("any_target")],
        json!([{"damage": {"amount": 3, "to": {"target": 0}}}]),
    )
}
fn murder() -> Json {
    instant(
        "Murder",
        &[json!({"permanent": "any"})],
        json!([{"destroy": {"target": 0}}]),
    )
}
fn has(name: &str, power: i32, toughness: i32, abilities: Json) -> Json {
    with(creature(name, power, toughness), json!({"abilities": abilities}))
}
/// What happens as the creature that it haunts dies.
fn haunting(effects: Json) -> Json {
    json!({"triggered": {"when": {"dies": "host"}, "from": "exile", "do": {"effects": effects}}})
}
fn thrull() -> Json {
    with(
        creature("Thrull", 1, 1),
        json!({"keywords": ["haunt"], "abilities": [haunting(json!([{"gain_life": {"amount": 2}}]))]}),
    )
}
/// Casts it and passes until somebody is asked something.
fn go(t: &mut Table, p: PlayerId, name: &str, targets: &[Target]) {
    t.cast(p, name, targets);
    t.until(|t| !t.has_priority() || t.game.stack().is_empty());
}
fn targets(t: &Table) -> Vec<Target> {
    let one = |c: &Choice| match c {
        Choice::Target(t) => Some(*t),
        _ => None,
    };
    t.options().iter().filter_map(one).collect()
}
fn begin(t: &mut Table, p: PlayerId, name: &str) {
    t.give_priority(p);
    let id = t.in_hand(p, name);
    t.submit(Choice::Cast(id));
}
fn offer(t: &Table) -> Option<Choice> {
    let of = |c: &&Choice| matches!(c, Choice::Special { .. });
    t.options().iter().find(of).cloned()
}

/// Rule 702.55b: it still haunts what is no creature any more, but not what left
/// and came back.
#[test]
fn what_it_haunts() {
    let golem = with(
        card("Golem", json!({"types": ["artifact"]})),
        json!({"abilities": [{"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [
            {"modify": {"what": "this", "gives": [{"add_type": "creature"}, {"set_pt": [3, 3]}]}}]}}}]}),
    );
    let blink = instant(
        "Blink",
        &[json!({"permanent": "any"})],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    for (blinked, life) in [(false, 22), (true, 20)] {
        let mut t = game(vec![thrull(), golem.clone(), murder(), blink.clone()])
            .field(A, &["Thrull", "Golem"])
            .hand(A, &["Murder", "Murder", "Blink"])
            .start();
        t.activate(A, "Golem", &[]);
        t.resolve();
        let (thrull, golem) = (t.target("Thrull"), t.target("Golem"));
        go(&mut t, A, "Murder", &[thrull]);
        if !t.has_priority() {
            t.submit(Choice::Target(golem));
        }
        t.resolve_all();
        assert!(t.in_exile("Thrull"));
        if blinked {
            t.cast_and_resolve(A, "Blink", &[golem]);
        }
        t.go_to_turn(2, Step::PrecombatMain);
        assert!(!t.now("Golem").is_creature());
        let golem = t.target("Golem");
        go(&mut t, A, "Murder", &[golem]);
        t.resolve_all();
        assert!(!t.lives("Golem"));
        assert_eq!(t.life(A), life, "{blinked}");
    }
}

/// Whoever controlled it as it died chooses what it haunts. In exile the card
/// belongs to its owner again, and so does its other ability (rule 113.8).
#[test]
fn a_stolen_creature_that_haunts() {
    let steal = instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"]}}]),
    );
    let mut t = game(vec![thrull(), steal, murder(), creature("Bear", 2, 2)])
        .field(A, &["Thrull", "Bear"])
        .hand(B, &["Steal", "Murder", "Murder"])
        .start();
    let (it, bear) = (t.target("Thrull"), t.target("Bear"));
    t.cast_and_resolve(B, "Steal", &[it]);
    t.cast(B, "Murder", &[it]);
    t.resolve();
    if !t.has_priority() {
        assert_eq!(t.asked_player(), B);
        t.submit(Choice::Target(bear));
    }
    t.resolve_all();
    assert!(t.in_exile("Thrull"));
    t.cast(B, "Murder", &[bear]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (22, 20));
}

/// It haunts only if it gets to the graveyard: not a token, not with a rule that
/// exiles cards instead, and not a spell with flashback or a copy of one.
#[test]
fn nothing_to_haunt_with() {
    let rest = card(
        "Rest",
        json!({"types": ["enchantment"], "abilities": [{"instead_of_graveyard": {"what": "any", "to": "exile"}}]}),
    );
    let hymn = with(
        instant("Hymn", &[], json!([{"gain_life": {"amount": 1}}])),
        json!({"keywords": ["haunt"], "flashback": "{0}", "abilities": [haunting(json!([{"gain_life": {"amount": 5}}]))]}),
    );
    let twin = instant(
        "Twin",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let cards = || {
        vec![
            thrull(),
            rest.clone(),
            hymn.clone(),
            twin.clone(),
            murder(),
            bolt(),
            creature("Bear", 2, 2),
        ]
    };
    // A creature, and a spell.
    for there in [false, true] {
        let mut t = game(cards())
            .field(A, if there { &["Thrull", "Rest"] } else { &["Thrull"] })
            .field(B, &["Bear"])
            .hand(A, &["Murder", "Hymn", "Bolt"])
            .start();
        let it = t.target("Thrull");
        go(&mut t, A, "Murder", &[it]);
        t.whatever();
        t.resolve_all();
        go(&mut t, A, "Hymn", &[]);
        t.whatever();
        t.resolve_all();
        assert!(t.in_exile("Thrull") && t.in_exile("Hymn"));
        let bear = t.target("Bear");
        go(&mut t, A, "Bolt", &[bear]);
        t.resolve_all();
        assert_eq!(t.life(A), if there { 21 } else { 28 }, "{there}");
    }
    // With flashback it is exiled, and a copy ceases to exist.
    let mut t = game(cards())
        .field(B, &["Bear"])
        .hand(A, &["Hymn", "Twin", "Bolt"])
        .start();
    t.cast(A, "Hymn", &[]);
    let hymn = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Twin", &[hymn]);
    t.resolve();
    t.resolve();
    assert!(t.has_priority(), "the copy haunts nothing: {}", t.asked());
    assert_eq!(t.life(A), 21);
}

/// "Must choose at least one Flagbearer" is about spells that are cast and
/// abilities that are activated, not about triggers, copies or other targets.
#[test]
fn flagbearers_bind_only_what_is_cast_or_activated() {
    let banner = law(
        "Banner",
        "each_opponent",
        json!({"must_target": {"subtype": "Flagbearer"}}),
    );
    let bearer = |more: Json| {
        with(
            with(creature("Bearer", 1, 9), json!({"subtypes": ["Flagbearer"]})),
            more,
        )
    };
    let pinger = has(
        "Pinger",
        1,
        1,
        json!([
        {"activated": {"cost": [{"mana": "{0}"}], "once_per_turn": true, "do": {"targets": [{"what": "any_target"}], "effects": [{"damage": {"amount": 1, "to": {"target": 0}}}]}}},
        {"triggered": {"when": {"enters": "this"}, "do": {"targets": [{"what": "any_target"}], "effects": [{"damage": {"amount": 1, "to": {"target": 0}}}]}}}]),
    );
    let sword = card(
        "Sword",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}]}),
    );
    let twin = instant(
        "Twin",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}, "new_targets": true}}]),
    );
    let modes = card(
        "Modes",
        json!({"types": ["instant"], "cost": "{0}", "spell": {"modes": [
        {"targets": [{"what": "any_target"}], "effects": [{"damage": {"amount": 1, "to": {"target": 0}}}]},
        {"targets": [{"what": {"player": "any"}}], "effects": [{"lose_life": {"who": {"target": 0}, "amount": 1}}]}]}}),
    );
    let cards = |more: Json| {
        vec![
            banner.clone(),
            bearer(more),
            pinger.clone(),
            sword.clone(),
            twin.clone(),
            modes.clone(),
            bolt(),
            creature("Bear", 2, 2),
        ]
    };
    let mut t = game(cards(json!({})))
        .field(A, &["Sword", "Bear"])
        .hand(A, &["Pinger", "Bolt", "Twin", "Modes"])
        .field(B, &["Banner", "Bearer"])
        .start();
    let bearer = t.target("Bearer");
    // A trigger.
    go(&mut t, A, "Pinger", &[]);
    assert!(targets(&t).len() > 3);
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert_eq!(t.life(B), 19);
    // An activated ability, but not one that can't target it.
    let ping = t.activations("Pinger")[0].clone();
    t.submit(ping);
    assert_eq!(targets(&t), [bearer]);
    t.submit(Choice::Target(bearer));
    t.resolve_all();
    let equip = t.activations("Sword")[0].clone();
    t.submit(equip);
    assert_eq!(targets(&t).len(), 2);
    t.submit(Choice::Target(t.target("Bear")));
    t.resolve_all();
    // Another mode may have no such target.
    begin(&mut t, A, "Modes");
    assert_eq!(t.options().len(), 2);
    t.submit(t.options()[1].clone());
    assert_eq!(targets(&t).len(), 2);
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert_eq!(t.life(B), 18);
    // A copy.
    t.cast(A, "Bolt", &[bearer]);
    let it = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Twin", &[it]);
    t.resolve();
    while !t.has_priority() {
        let other = Choice::Target(Target::Player(B));
        let c = if t.options().contains(&other) {
            other
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!((t.life(B), t.object("Bearer").damage), (15, 4));
    // One that can't be the target doesn't have to be.
    let mut t = game(cards(json!({"keywords": ["hexproof"]})))
        .hand(A, &["Bolt"])
        .field(B, &["Banner", "Bearer"])
        .start();
    begin(&mut t, A, "Bolt");
    assert_eq!(targets(&t).len(), 2);
}

/// Rule 702.61b: special actions can be taken while a spell with split second is
/// on the stack, also those that an effect offers.
#[test]
fn offers_and_split_second() {
    let deal = law(
        "Deal",
        "each_player",
        json!({"may_do": {"cost": "{0}", "do": [{"gain_life": {"amount": 1}}]}}),
    );
    let fast = with(
        instant(
            "Fast",
            &[],
            json!([{"lose_life": {"who": "each_opponent", "amount": 1}}]),
        ),
        json!({"keywords": ["split_second"]}),
    );
    let mut t = game(vec![deal, fast, bolt()])
        .field(A, &["Deal"])
        .hand(A, &["Fast"])
        .hand(B, &["Bolt"])
        .start();
    t.cast(A, "Fast", &[]);
    t.give_priority(B);
    assert!(!t.castable("Bolt"));
    let it = offer(&t).expect("the offer");
    t.submit(it);
    t.whatever();
    assert_eq!((t.life(B), t.game.stack().len()), (21, 1));
    assert_eq!(t.player_to_act(), B);
    t.resolve_all();
    assert_eq!(t.life(B), 20);
}

/// Each time it happens there is something else to pay, and it stays when its
/// source has gone.
#[test]
fn two_things_to_pay_for() {
    let asp = has(
        "Asp",
        2,
        2,
        json!([trigger(
            json!({"deals_damage": {"source": "this", "to": "player"}}),
            json!([{"later": {
            "when": {"step_begins": {"step": "draw", "whose": "any"}},
            "if": {"turn_of": "that_player"},
            "do": [{"lose_life": {"who": "that_player", "amount": 2}}],
            "unless": {"who": "that_player", "cost": "{2}"}}}]),
        )]),
    );
    let twice = with(asp, json!({"keywords": ["double_strike"]}));
    for (rocks, pays, life) in [(0, 0, 12), (2, 1, 14), (4, 2, 16)] {
        let mut t = game(vec![twice.clone(), mana_rock("Rock", "{C}"), murder()])
            .field(A, &["Asp"])
            .field(B, &vec!["Rock"; rocks])
            .hand(A, &["Murder"])
            .start();
        t.attack(&["Asp"]);
        t.to(Step::PostcombatMain);
        assert_eq!(t.life(B), 16);
        let asp = t.target("Asp");
        t.cast_and_resolve(A, "Murder", &[asp]);
        for n in 0..pays {
            t.give_priority(B);
            let it = offer(&t).unwrap_or_else(|| panic!("offer {n} of {pays}"));
            t.submit(it);
            t.whatever();
        }
        t.go_to_turn(2, Step::PrecombatMain);
        assert_eq!(t.life(B), life, "{rocks}");
    }
}

/// Rule 701.19b: it is removed from combat and tapped each time, but nothing
/// that is not destruction is replaced.
#[test]
fn a_creature_that_always_regenerates() {
    let clergy = || {
        has(
            "Clergy",
            1,
            1,
            json!([{"static": {"affects": "this", "gives": [{"rule": "always_regenerates"}]}}]),
        )
    };
    let wrath = instant(
        "Wrath",
        &[],
        json!([
        {"modify": {"what": {"each": {"type": "creature"}}, "gives": [{"rule": "cant_be_regenerated"}]}},
        {"destroy": {"each": {"type": "creature"}}}]),
    );
    let shrink = instant(
        "Shrink",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [-1, -1]}]}}]),
    );
    let edict = instant(
        "Edict",
        &[],
        json!([{"sacrifice": {"who": "each_opponent", "what": {"type": "creature"}}}]),
    );
    for (spell, lives) in [
        ("Murder", true),
        ("Bolt", true),
        ("Wrath", false),
        ("Shrink", false),
        ("Edict", false),
    ] {
        let mut t = game(vec![
            clergy(),
            wrath.clone(),
            shrink.clone(),
            edict.clone(),
            murder(),
            bolt(),
        ])
        .field(B, &["Clergy"])
        .hand(A, &[spell, "Murder"])
        .start();
        let it = t.target("Clergy");
        let aimed = ["Murder", "Bolt", "Shrink"].contains(&spell);
        t.cast_and_resolve(A, spell, if aimed { std::slice::from_ref(&it) } else { &[] });
        assert_eq!(t.lives("Clergy"), lives, "{spell}");
        if lives {
            assert!(t.object("Clergy").tapped && t.object("Clergy").damage == 0);
            t.cast_and_resolve(A, "Murder", &[it]);
            assert!(t.lives("Clergy"));
        }
    }
    // With deathtouch and in combat.
    let snake = keywords(creature("Snake", 1, 1), &["deathtouch", "first_strike"]);
    let mut t = game(vec![clergy(), snake])
        .field(A, &["Clergy"])
        .field(B, &["Snake"])
        .start();
    t.attack(&["Clergy"]);
    t.go_to_blockers();
    t.block(&[("Snake", "Clergy")]);
    t.to(Step::PostcombatMain);
    assert!(t.lives("Clergy") && t.lives("Snake"));
    assert_eq!((t.object("Clergy").damage, t.object("Snake").damage), (0, 0));
}

/// It never dies then, so nothing that looks for that triggers.
#[test]
fn on_top_of_the_library_instead() {
    let zombie = with(
        has(
            "Zombie",
            3,
            2,
            json!([{"instead_of_graveyard": {"what": "this", "to": "library", "dying": true, "at": "top"}}]),
        ),
        json!({"supertypes": ["legendary"]}),
    );
    let bell = card(
        "Bell",
        json!({"types": ["enchantment"], "abilities": [trigger(json!({"dies": {"type": "creature"}}), json!([{"gain_life": {"amount": 1}}]))]}),
    );
    let copy = instant(
        "Copy",
        &[a_creature()],
        json!([{"create_copy": {"of": {"target": 0}, "except": [{"remove_supertype": "legendary"}]}}]),
    );
    let mut t = game(vec![zombie.clone(), bell, murder(), copy])
        .field(A, &["Zombie", "Bell"])
        .hand(A, &["Murder", "Murder", "Copy"])
        .start();
    let it = t.target("Zombie");
    t.cast_and_resolve(A, "Copy", &[it]);
    let n = t.game.player(A).library.len();
    let token = *t.all_on_field("Zombie").last().unwrap();
    for (one, more) in [(Target::Object(token), 0), (it, 1)] {
        t.cast_and_resolve(A, "Murder", &[one]);
        t.resolve_all();
        assert_eq!((t.life(A), t.game.player(A).library.len()), (20, n + more));
    }
    assert!(!t.lives("Zombie"));
}

/// Rule 903.9b is also about a commander that would die but goes to a library
/// instead.
#[test]
#[ignore = "engine: nobody is asked, and it is in the library"]
fn a_commander_that_goes_to_the_library_instead() {
    let back = json!({"instead_of_graveyard": {"what": "this", "to": "library", "dying": true, "at": "top"}});
    let zombie = with(has("Zombie", 3, 2, json!([back])), json!({"supertypes": ["legendary"]}));
    for back in [false, true] {
        let mut t = game(vec![zombie.clone(), murder()])
            .commanders(A, &["Zombie"])
            .hand(A, &["Murder"])
            .start();
        t.cast_commander(A, "Zombie");
        t.resolve_all();
        let it = t.target("Zombie");
        t.cast(A, "Murder", &[it]);
        t.until(|t| !t.has_priority());
        if back {
            t.yes();
        } else {
            t.no();
        }
        assert_eq!(t.in_command(A, "Zombie").is_some(), back);
        assert!(!t.in_graveyard(A, "Zombie"));
    }
}

/// An attacker that has become unblocked can go back for ninjutsu (rule 702.49a),
/// but nothing triggers that it "isn't blocked" (rule 509.3g).
#[test]
fn unblocked_and_then_ninjutsu() {
    let free = instant("Free", &[a_creature()], json!([{"stop_blocking": {"target": 0}}]));
    let bear = has(
        "Bear",
        2,
        2,
        json!([trigger(
            json!({"unblocked": "this"}),
            json!([{"gain_life": {"amount": 5}}])
        )]),
    );
    let ninja = with(
        creature("Ninja", 3, 3),
        json!({"cost": "{9}", "keywords": [{"ninjutsu": "{0}"}]}),
    );
    let mut t = game(vec![free, bear, ninja, creature("Wall", 0, 4)])
        .field(A, &["Bear"])
        .field(B, &["Wall"])
        .hand(A, &["Ninja"])
        .hand(B, &["Free"])
        .start();
    t.attack(&["Bear"]);
    t.go_to_blockers();
    t.block(&[("Wall", "Bear")]);
    t.give_priority(A);
    let ninja = t.in_hand(A, "Ninja");
    assert!(t.activations_of(ninja).is_empty());
    let wall = t.target("Wall");
    t.cast_and_resolve(B, "Free", &[wall]);
    t.give_priority(A);
    let it = t.activations_of(ninja)[0].clone();
    t.submit(it);
    t.whatever();
    t.resolve_all();
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(A), t.life(B)), (20, 17));
}

/// Nothing copies it: no storm, no replicate (rule 707.10).
#[test]
fn storm_without_copies() {
    for (safe, life) in [(false, 23), (true, 21)] {
        let mut hymn = with(
            instant("Hymn", &[], json!([{"gain_life": {"amount": 1}}])),
            json!({"keywords": ["storm"]}),
        );
        if safe {
            hymn["abilities"] = json!([{"static": {"affects": "this", "gives": [{"rule": "cant_be_copied"}]}}]);
        }
        let mut t = game(vec![hymn, bolt()]).hand(A, &["Hymn", "Bolt", "Bolt"]).start();
        for _ in 0..2 {
            t.cast_and_resolve(A, "Bolt", &[Target::Player(B)]);
        }
        t.cast(A, "Hymn", &[]);
        t.resolve_all();
        assert_eq!(t.life(A), life);
    }
}

/// The amount stays the same, and other permanents and triggers make what they
/// always make.
#[test]
fn what_lands_make_instead() {
    let flood = law(
        "Flood",
        "you",
        json!({"change_mana": {"what": {"all": [{"type": "land"}, {"controller": "you"}]}, "into": ["U"]}}),
    );
    let land = |name: &str, mana: &str| {
        card(
            name,
            json!({"types": ["land"], "abilities": [
        {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": [mana]}}]}}}]}),
        )
    };
    let growth = card(
        "Growth",
        json!({"types": ["enchantment"], "abilities": [
        {"triggered": {"when": {"taps_for_mana": {"what": {"type": "land"}}}, "do": {"effects": [{"add_mana": {"mana": ["{R}"]}}]}}}]}),
    );
    let fish = |cost: &str| with(creature("Fish", 1, 1), json!({"cost": cost}));
    for (field, cost, can) in [
        (&["Flood", "Vale"][..], "{U}{U}", true),
        (&["Flood", "Vale"], "{U}{U}{U}", false),
        (&["Flood", "Vale"], "{G}", false),
        (&["Flood", "Rock"], "{G}", true),
        (&["Flood", "Rock"], "{U}", false),
        (&["Vale"], "{G}{W}", true),
    ] {
        let mut t = game(vec![
            flood.clone(),
            land("Vale", "{G}{W}"),
            growth.clone(),
            mana_rock("Rock", "{G}"),
            fish(cost),
        ])
        .field(A, field)
        .hand(A, &["Fish"])
        .start();
        assert_eq!(t.castable("Fish"), can, "{field:?} {cost}");
        if can {
            t.cast_and_resolve(A, "Fish", &[]);
            assert!(t.lives("Fish"));
        }
    }
}

/// Echo is for whoever has it now, if it is new to them (rule 702.30a).
#[test]
fn echo_of_a_stolen_creature() {
    let ogre = with(creature("Ogre", 4, 2), json!({"keywords": [{"echo": "{2}"}]}));
    let steal = instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let mut t = game(vec![ogre, steal, mana_rock("Rock", "{C}")])
        .field(A, &["Rock", "Rock"])
        .hand(A, &["Ogre"])
        .hand(B, &["Steal"])
        .start();
    t.cast_and_resolve(A, "Ogre", &[]);
    t.go_to_turn(3, Step::Upkeep);
    t.until(|t| !t.has_priority());
    t.yes();
    t.whatever();
    t.go_to_turn(5, Step::PrecombatMain);
    assert!(t.lives("Ogre"));
    let it = t.target("Ogre");
    t.cast_and_resolve(B, "Steal", &[it]);
    // B can't pay for it.
    t.go_to_turn(6, Step::PrecombatMain);
    assert!(!t.lives("Ogre") && t.in_graveyard(A, "Ogre"));
}
