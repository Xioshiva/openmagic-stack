//! What a spell or ability causes (destroyed, countered, discarded, milled), attaching,
//! damage at once and the first card of a draw step, with older rules between them.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn caused(by: &str, event: Json) -> Json {
    json!({"caused": {"by": by, "event": event}})
}
fn on_it(name: &str, effect: Json) -> Json {
    instant(name, &[json!({"permanent": "any"})], json!([effect]))
}
fn kill() -> Json {
    on_it("Kill", json!({"destroy": {"target": 0}}))
}
fn coat(fields: Json) -> Json {
    let c = card(
        "Coat",
        json!({"cost": "{0}", "types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"}}),
    );
    with(c, fields)
}
fn blade() -> Json {
    card(
        "Blade",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}]}),
    )
}
/// How much life player B, who has the watching card, gains when A casts this.
fn gained(cards: &[Json], field: &[&str], spell: &str, at: &[&str]) -> i32 {
    let mut t = game(cards.to_vec()).field(B, field).hand(A, &[spell]).start();
    let at: Vec<_> = at.iter().map(|n| t.target(n)).collect();
    t.cast(A, spell, &at);
    while !t.game.stack().is_empty() || !t.has_priority() {
        if t.has_priority() {
            t.pass();
        } else {
            t.whatever();
        }
    }
    t.life(B) - 20
}

/// Only what the spell itself destroys: not lethal damage or no toughness, which the game
/// takes care of (704.5f, 704.5g), and nothing that is saved.
#[test]
fn destroyed_by_a_spell() {
    let justice = watcher(
        "Justice",
        caused("opponent", json!({"destroyed": {"controller": "you"}})),
    );
    let shield = json!([{"static": {"affects": "this", "gives": [{"add_keyword": "indestructible"}]}}]);
    let cards = [
        justice,
        creature("Bear", 2, 2),
        with(creature("Rock", 2, 2), json!({ "abilities": shield })),
        card(
            "Void",
            json!({"types": ["enchantment"], "abilities": [{"instead_of_graveyard": {"what": "any", "to": "exile"}}]}),
        ),
        kill(),
        on_it("Bolt", json!({"damage": {"to": {"target": 0}, "amount": 3}})),
        on_it(
            "Wither",
            json!({"modify": {"what": {"target": 0}, "gives": [{"add_pt": [-3, -3]}]}}),
        ),
        instant(
            "Edict",
            &[],
            json!([{"sacrifice": {"what": {"type": "creature"}, "who": "each_player"}}]),
        ),
        instant("Wrath", &[], json!([{"destroy": {"each": "any"}}])),
    ];
    let all = ["Justice", "Bear"];
    for (field, spell, at, much) in [
        (&all[..], "Kill", &["Bear"][..], 1),
        (&all, "Kill", &["Justice"], 1),
        (&all, "Bolt", &["Bear"], 0),
        (&all, "Wither", &["Bear"], 0),
        (&all, "Edict", &[], 0),
        (&all, "Wrath", &[], 2),
        (&["Justice", "Rock"], "Kill", &["Rock"], 0),
        (&["Justice", "Rock"], "Wrath", &[], 1),
        // Exiled instead, but destroyed.
        (&["Justice", "Bear", "Void"], "Kill", &["Bear"], 1),
    ] {
        assert_eq!(gained(&cards, field, spell, at), much, "{spell} {at:?} {field:?}");
    }
}

/// Regeneration replaces the destruction (rule 701.19a), and one's own spells don't count.
#[test]
fn not_destroyed_by_an_opponent() {
    let justice = watcher(
        "Justice",
        caused("opponent", json!({"destroyed": {"controller": "you"}})),
    );
    let mend = on_it("Mend", json!({"regenerate": {"target": 0}}));
    let mut t = game(vec![justice, creature("Bear", 2, 2), kill(), mend])
        .field(B, &["Justice", "Bear"])
        .hand(A, &["Kill"])
        .hand(B, &["Mend", "Kill"])
        .start();
    let bear = t.target("Bear");
    t.cast(A, "Kill", &[bear]);
    t.cast(B, "Mend", &[bear]);
    t.resolve_all();
    assert!(t.lives("Bear") && t.object("Bear").tapped);
    t.cast_and_resolve(B, "Kill", &[bear]);
    assert!(!t.lives("Bear"));
    assert_eq!(t.life(B), 20);
}

/// Only a spell that is really countered: not one that can't be, and not one whose target
/// is gone (608.2b). Ward counters as an ability of who controls the creature.
#[test]
fn countered_by_yours() {
    let spells = json!({"not": {"any_of": ["activated_ability", "triggered_ability"]}});
    let chief = watcher("Chief", caused("you", json!({ "countered": spells })));
    let bolt = instant(
        "Bolt",
        &[a_creature()],
        json!([{"damage": {"to": {"target": 0}, "amount": 1}}]),
    );
    let stop = instant("Stop", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let sure = with(
        with(bolt.clone(), json!({"name": "Sure"})),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"rule": "cant_be_countered"}]}}]}),
    );
    let ox = with(creature("Ox", 5, 5), json!({"keywords": [{"ward": "{5}"}]}));
    let cards = vec![chief, bolt, sure, stop, ox, creature("Bear", 2, 2), kill()];
    let play = |spell: &str, at: &str, answer: &str| {
        let mut t = game(cards.clone())
            .field(B, &["Chief", "Ox", "Bear"])
            .hand(A, &[spell])
            .hand(B, &["Stop", "Kill"])
            .start();
        let (at, bear) = (t.target(at), t.target("Bear"));
        t.cast(A, spell, &[at]);
        let on_stack = Target::Object(t.game.stack()[0].id);
        match answer {
            "Stop" => t.cast(B, "Stop", &[on_stack]),
            "Kill" => t.cast(B, "Kill", &[bear]),
            _ => (),
        }
        t.resolve_all();
        t.life(B) - 20
    };
    assert_eq!(play("Bolt", "Bear", "Stop"), 1);
    assert_eq!(play("Bolt", "Bear", "Kill"), 0);
    assert_eq!(play("Sure", "Bear", "Stop"), 0);
    assert_eq!(play("Bolt", "Ox", ""), 1);
}

/// A discard is one wherever the card goes (701.9c), and a cost is caused by nobody.
#[test]
fn discarded_into_exile() {
    // It triggers in the zone that it goes to.
    let when = caused("opponent", json!({"discards_one": {"what": "this"}}));
    let from = |zone: &str| json!({"triggered": {"when": when, "from": zone, "do": {"effects": [{"gain_life": {"amount": 1}}]}}});
    let golem = with(
        creature("Golem", 4, 4),
        json!({"abilities": [from("graveyard"), from("exile")]}),
    );
    let void = card(
        "Void",
        json!({"types": ["enchantment"], "abilities": [{"instead_of_graveyard": {"what": "any", "to": "exile"}}]}),
    );
    let peel = instant("Peel", &[], json!([{"discard": {"who": "each_player"}}]));
    let toss = with(
        peel.clone(),
        json!({"name": "Toss", "additional_costs": [{"discard": {}}], "spell": {"effects": [{"gain_life": {"amount": 0}}]}}),
    );
    for field in [&[][..], &["Void"]] {
        let mut t = game(vec![golem.clone(), void.clone(), peel.clone(), toss.clone()])
            .field(B, field)
            .hand(A, &["Peel"])
            .hand(B, &["Golem"])
            .start();
        t.cast(A, "Peel", &[]);
        t.resolve_all();
        while !t.has_priority() {
            t.whatever();
        }
        t.resolve_all();
        assert_eq!((t.life(B), t.in_exile("Golem")), (21, !field.is_empty()));
    }
    let mut t = game(vec![golem, toss]).hand(B, &["Toss", "Golem"]).start();
    t.cast(B, "Toss", &[]);
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    assert!(t.in_graveyard(B, "Golem"));
    assert_eq!(t.life(B), 20);
}

/// Milled cards are milled although they are exiled instead (701.17c), only as many as there are.
#[test]
fn milled_into_exile() {
    let mill = |who: &str| json!({"mills": {"who": who, "what": {"not": {"type": "land"}}}});
    let queen = watcher("Queen", mill("any"));
    let once = json!({"triggered": {"when": mill("any"), "one_or_more": true, "players_too": true, "do": {"effects": [{"gain_life": {"amount": 100}}]}}});
    let king = card("King", json!({"types": ["enchantment"], "abilities": [once]}));
    let void = card(
        "Void",
        json!({"types": ["enchantment"], "abilities": [{"instead_of_graveyard": {"what": "any", "to": "exile"}}]}),
    );
    let grind = instant("Grind", &[], json!([{"mill": {"who": "each_player", "count": 3}}]));
    for field in [&["Queen", "King"][..], &["Queen", "King", "Void"]] {
        let mut t = game(vec![
            queen.clone(),
            king.clone(),
            void.clone(),
            grind.clone(),
            creature("Bear", 2, 2),
        ])
        .field(A, field)
        .library_size(B, 0)
        .on_top(A, &["Bear"])
        .on_top(B, &["Bear", "Bear"])
        .hand(A, &["Grind"])
        .start();
        t.cast_and_resolve(A, "Grind", &[]);
        assert_eq!(t.life(A), 20 + 3 + 100, "{field:?}");
    }
}

/// Phasing in is not becoming attached (702.26j), attaching it where it is already does
/// nothing (701.3b), and who controls it does not matter.
#[test]
fn becomes_attached_or_not() {
    let on = watcher("On", json!({"becomes_attached": {"what": {"subtype": "Equipment"}}}));
    let off = json!({"triggered": {"when": {"becomes_unattached": {"what": {"subtype": "Equipment"}}}, "do": {"effects": [{"gain_life": {"amount": 100}}]}}});
    let off = card("Off", json!({"types": ["enchantment"], "abilities": [off]}));
    let mist = on_it("Mist", json!({"phase_out": {"what": {"target": 0}}}));
    let steal = on_it(
        "Steal",
        json!({"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}),
    );
    let mut t = game(vec![
        on,
        off,
        blade(),
        mist,
        steal,
        creature("Bear", 2, 2),
        creature("Elk", 3, 3),
    ])
    .field(A, &["On", "Off", "Blade", "Bear", "Elk"])
    .hand(A, &["Mist"])
    .hand(B, &["Steal", "Steal"])
    .start();
    let (bear, elk, it) = (t.target("Bear"), t.target("Elk"), t.target("Blade"));
    let now = |t: &mut Table, much: i32, why: &str| {
        t.resolve_all();
        assert_eq!(t.life(A), much, "{why}");
    };
    t.activate(A, "Blade", &[bear]);
    now(&mut t, 21, "attached");
    t.activate(A, "Blade", &[bear]);
    now(&mut t, 21, "the same creature");
    t.activate(A, "Blade", &[elk]);
    now(&mut t, 122, "another creature");
    t.cast(B, "Steal", &[it]);
    now(&mut t, 122, "stolen");
    t.cast(B, "Steal", &[elk]);
    now(&mut t, 122, "the creature, too");
    t.cast(A, "Mist", &[elk]);
    now(&mut t, 122, "phased out");
    t.go_to_turn(2, Step::Draw);
    assert!(t.object("Blade").attached_to.is_some());
    now(&mut t, 122, "phased in");
}

/// It looks back (603.10c): both leave together, or the creature is none any more. Then an
/// Aura goes to the graveyard, and Equipment stays.
#[test]
fn becomes_unattached() {
    let when = json!({"becomes_unattached": {"what": "this"}});
    let fall = json!([trigger(
        when,
        json!([{"gain_life": {"amount": 1}}, {"sacrifice_objects": "that"}])
    )]);
    let cards = [
        with(blade(), json!({ "abilities": fall })),
        coat(json!({ "abilities": fall })),
        creature("Bear", 2, 2),
        instant("Wrath", &[], json!([{"destroy": {"each": "any"}}])),
        kill(),
        on_it(
            "Stone",
            json!({"modify": {"what": {"target": 0}, "gives": [{"set_types": ["artifact"]}], "until": "forever"}}),
        ),
        on_it("Leave", json!({"return_to_hand": {"target": 0}})),
    ];
    for (thing, spell, at, bear_lives) in [
        ("Blade", "Wrath", None, false),
        ("Coat", "Wrath", None, false),
        ("Blade", "Kill", Some("Blade"), false),
        ("Coat", "Kill", Some("Coat"), false),
        ("Blade", "Kill", Some("Bear"), false),
        ("Blade", "Stone", Some("Bear"), false),
        ("Coat", "Stone", Some("Bear"), false),
        ("Coat", "Leave", Some("Coat"), false),
    ] {
        let mut t = game(cards.to_vec())
            .field(A, &["Bear"])
            .hand(A, &[thing, spell])
            .start();
        let bear = t.target("Bear");
        if thing == "Blade" {
            t.cast_and_resolve(A, thing, &[]);
            t.activate(A, thing, &[bear]);
            t.resolve_all();
        } else {
            t.cast_and_resolve(A, thing, &[bear]);
        }
        let at: Vec<_> = at.iter().map(|n| t.target(n)).collect();
        t.cast_and_resolve(A, spell, &at);
        let why = format!("{thing} {spell} {at:?}");
        assert_eq!((t.life(A), t.lives("Bear")), (21, bear_lives), "{why}");
    }
}

/// "Is dealt 3 or more damage": all that comes at the same time is one event (120.4,
/// 603.2c), but first strike and normal damage are two.
#[test]
#[ignore = "engine: it looks at each source on its own"]
fn damage_at_once() {
    let ox = with(
        creature("Ox", 1, 20),
        json!({"abilities": [trigger(json!({"is_dealt": {"what": "this", "at_least": 3}}), json!([{"gain_life": {"amount": 1}}]))]}),
    );
    let twice = |n: &str, p: i32| keywords(creature(n, p, 5), &["double_strike"]);
    let cards = vec![
        ox,
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
        creature("Elf", 1, 1),
        twice("Fox", 2),
        twice("Cat", 3),
    ];
    let fight = |by: &[&str]| {
        let mut t = game(cards.clone()).field(A, &["Ox"]).field(B, by).start();
        t.attack(&["Ox"]);
        let pairs: Vec<_> = by.iter().map(|b| (*b, "Ox")).collect();
        t.block(&pairs);
        t.to(Step::PostcombatMain);
        t.life(A) - 20
    };
    assert_eq!(fight(&["Bear"]), 0);
    assert_eq!(fight(&["Fox"]), 0, "2 and 2");
    assert_eq!(fight(&["Cat"]), 2);
    assert_eq!(fight(&["Fox", "Elf"]), 1, "2, and then 3");
    assert_eq!(fight(&["Bear", "Wolf"]), 1, "4 at once");
}

/// "Whenever this is dealt damage" triggers once, with the total, however many creatures
/// deal damage to it at the same time (603.2c, 510.2).
#[test]
#[ignore = "engine: once for each source"]
fn dealt_by_several() {
    let twice = |n: &str| keywords(creature(n, 2, 5), &["double_strike"]);
    let fight = |when: Json, by: &[&str]| {
        let effects = json!([{"gain_life": {"amount": {"plus": [10, "that_much"]}}}]);
        let ox = with(creature("Ox", 1, 30), json!({"abilities": [trigger(when, effects)]}));
        let cards = vec![ox, creature("Bear", 2, 2), creature("Wolf", 3, 3), twice("Fox")];
        let mut t = game(cards).field(A, &["Ox"]).field(B, by).start();
        t.attack(&["Ox"]);
        t.block(&by.iter().map(|b| (*b, "Ox")).collect::<Vec<_>>());
        t.to(Step::PostcombatMain);
        t.life(A) - 20
    };
    for when in [
        json!({"is_dealt_damage": "this"}),
        json!({"is_dealt": {"what": "this", "combat_only": true}}),
    ] {
        assert_eq!(fight(when.clone(), &["Bear"]), 12, "{when}");
        assert_eq!(fight(when.clone(), &["Bear", "Wolf"]), 15, "{when}");
        assert_eq!(fight(when.clone(), &["Bear", "Fox"]), 12 + 14, "{when}: 2, and then 4");
    }
}

/// "Whenever this deals damage" triggers once, with the total, however many creatures and
/// players it hits. "Whenever a creature you control deals damage" does so for each of them.
#[test]
#[ignore = "engine: once for each object and player that is hit"]
fn hitting_several() {
    let effects = json!([{"gain_life": {"amount": {"plus": [10, "that_much"]}}}]);
    let ability = |source: Json| json!({"abilities": [trigger(json!({"deals_damage": {"source": source, "to": "anything"}}), effects.clone())]});
    let ox = |n: &str| keywords(creature(n, 5, 9), &["trample"]);
    let fight = |cards: Vec<Json>, attack: &[&str], block: &[(&str, &str)]| {
        let mine: Vec<_> = cards.iter().map(|c| c["name"].as_str().unwrap().to_string()).collect();
        let mine: Vec<&str> = mine.iter().map(|n| &**n).collect();
        let others = vec![creature("Bear", 1, 2), creature("Wolf", 1, 2)];
        let mut t = game([cards.clone(), others].concat())
            .field(A, &mine)
            .field(B, &["Bear", "Wolf"])
            .start();
        t.attack(attack);
        t.block(block);
        t.to(Step::PostcombatMain);
        t.life(A) - 20
    };
    let this = vec![with(ox("Ox"), ability(json!("this")))];
    assert_eq!(fight(this.clone(), &["Ox"], &[]), 15, "a player");
    assert_eq!(
        fight(this.clone(), &["Ox"], &[("Bear", "Ox")]),
        15,
        "a creature and a player"
    );
    assert_eq!(fight(this, &["Ox"], &[("Bear", "Ox"), ("Wolf", "Ox")]), 15, "all three");
    let flag = with(
        card("Flag", json!({"types": ["enchantment"]})),
        ability(json!({"type": "creature"})),
    );
    let both = vec![ox("Ox"), ox("Yak"), flag];
    // The two that block deal 1 damage each.
    let life = fight(both, &["Ox", "Yak"], &[("Bear", "Ox"), ("Wolf", "Yak")]);
    assert_eq!(life, 2 * 15 + 2 * 11);
}

/// Prevented damage isn't dealt, and doubled damage is.
#[test]
fn damage_that_is_changed() {
    let ox = with(
        creature("Ox", 1, 20),
        json!({"abilities": [trigger(json!({"is_dealt": {"what": "this", "at_least": 3}}), json!([{"gain_life": {"amount": 1}}]))]}),
    );
    let hit = |name: &str, n: i32| on_it(name, json!({"damage": {"to": {"target": 0}, "amount": n}}));
    let less = on_it("Less", json!({"prevent_damage": {"to": {"target": 0}, "amount": 1}}));
    let more = card(
        "More",
        json!({"types": ["enchantment"], "abilities": [{"change_damage": {"times": 2}}]}),
    );
    let mut t = game(vec![ox, hit("Two", 2), hit("Three", 3), less, more])
        .field(A, &["Ox"])
        .hand(A, &["Two", "Three", "Three", "Less", "More", "Two"])
        .start();
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Two", &[ox]);
    assert_eq!(t.life(A), 20);
    t.cast_and_resolve(A, "Three", &[ox]);
    assert_eq!(t.life(A), 21);
    t.cast_and_resolve(A, "Less", &[ox]);
    t.cast_and_resolve(A, "Three", &[ox]);
    assert_eq!(t.life(A), 21);
    t.cast_and_resolve(A, "More", &[]);
    t.cast_and_resolve(A, "Two", &[ox]);
    assert_eq!(t.life(A), 22);
}

/// "Except the first one they draw in each of their draw steps": the draw step of somebody
/// else is not theirs, and one more draw step has a first card, too.
#[test]
fn the_first_card_of_a_draw_step() {
    let archer = watcher(
        "Archer",
        json!({"draws_card": {"who": "opponent", "first_of_draw_step": false}}),
    );
    let read = instant("Read", &[], json!([{"draw": {"count": 2}}]));
    let again = instant("Again", &[], json!([{"extra_steps": {"step": "draw"}}]));
    let mut t = game(vec![archer, read, again])
        .field(A, &["Archer"])
        .library_size(B, 30)
        .hand(B, &["Read", "Read", "Read", "Again"])
        .start();
    t.cast_and_resolve(B, "Read", &[]);
    assert_eq!(t.life(A), 22);
    t.go_to_turn(2, Step::Draw);
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    t.cast_and_resolve(B, "Read", &[]);
    assert_eq!(t.life(A), 24);
    t.cast_and_resolve(B, "Again", &[]);
    let hand = t.hand_size(B);
    t.pass();
    t.pass();
    t.resolve_all();
    assert_eq!((t.game.step(), t.hand_size(B), t.life(A)), (Step::Draw, hand + 1, 24));
    t.go_to_turn(3, Step::Draw);
    t.cast_and_resolve(B, "Read", &[]);
    assert_eq!(t.life(A), 26);
}

/// If something else happens instead of the first draw, the next card is the first one.
#[test]
fn nothing_was_drawn() {
    let archer = watcher(
        "Archer",
        json!({"draws_card": {"who": "opponent", "first_of_draw_step": false}}),
    );
    let fate = instant(
        "Fate",
        &[],
        json!([{"rules_for": {"rules": [{"instead_of_draw": {"once": true, "do": [{"gain_life": {"amount": 1}}]}}], "until": "end_of_turn"}}]),
    );
    let read = instant("Read", &[], json!([{"draw": {"count": 2}}]));
    let mut t = game(vec![archer, read, fate])
        .field(A, &["Archer"])
        .library_size(B, 30)
        .hand(B, &["Read", "Fate"])
        .start();
    t.go_to_turn(2, Step::Upkeep);
    t.cast_and_resolve(B, "Fate", &[]);
    t.to(Step::Draw);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 21));
    t.cast_and_resolve(B, "Read", &[]);
    assert_eq!(t.life(A), 21);
}

/// "With exactly two creatures" and "with creatures with total power 6": what is declared
/// counts, with whomever it attacks, and not what enters attacking (508.4).
#[test]
fn how_many_attack() {
    let two = watcher("Two", json!({"attack_with": {"at_least": 2, "exactly": true}}));
    let six = json!({"triggered": {"when": {"attack_with": {"total_power": 6}}, "do": {"effects": [{"gain_life": {"amount": 10}}]}}});
    let six = card("Six", json!({"types": ["enchantment"], "abilities": [six]}));
    let rally = json!({"static": {"affects": "attacking", "gives": [{"add_pt": [1, 0]}]}});
    let rally = card("Rally", json!({"types": ["enchantment"], "abilities": [rally]}));
    let call = json!([trigger(
        json!({"attacks": "this"}),
        json!([{"create_token": {"token": "Kid", "attacking": true}}])
    )]);
    let cards = vec![
        two,
        six,
        rally,
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
        creature("Elk", 2, 2),
        with(creature("Boss", 1, 1), json!({ "abilities": call })),
        with(creature("Kid", 5, 5), json!({"token": true})),
    ];
    let attack = |field: &[&str], with: &[&str]| {
        let mut t = game(cards.clone()).field(A, field).start();
        t.attack(with);
        t.resolve_all();
        t.life(A) - 20
    };
    assert_eq!(attack(&["Two", "Six", "Bear", "Wolf", "Elk"], &["Bear"]), 0);
    assert_eq!(attack(&["Two", "Six", "Bear", "Wolf", "Elk"], &["Bear", "Wolf"]), 1);
    assert_eq!(
        attack(&["Two", "Six", "Bear", "Wolf", "Elk"], &["Bear", "Wolf", "Elk"]),
        10
    );
    assert_eq!(attack(&["Two", "Six", "Bear", "Wolf", "Rally"], &["Bear", "Wolf"]), 11);
    assert_eq!(
        attack(&["Two", "Six", "Boss"], &["Boss"]),
        0,
        "the token was not declared"
    );
}
