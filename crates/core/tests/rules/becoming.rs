//! Permanents that become something else in the middle of the game.

use crate::commander::kill;
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: i32) -> Json {
    json!([{"gain_life": {"amount": n}}])
}
/// An enchantment with one static ability.
fn law(name: &str, affects: Json, gives: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"static": {"affects": affects, "gives": gives}}]}),
    )
}
/// An instant that changes a permanent until end of turn.
fn change(name: &str, gives: Json) -> Json {
    instant(
        name,
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": gives}}]),
    )
}
/// "Until end of turn, target permanent becomes a creature in addition."
fn animate(n: i32) -> Json {
    change("Animate", json!([{"add_type": "creature"}, {"set_pt": [n, n]}]))
}
fn ping(n: i32) -> Json {
    instant(
        "Ping",
        &[json!("any_target")],
        json!([{"damage": {"amount": n, "to": {"target": 0}}}]),
    )
}
fn land(name: &str, subtypes: &[&str], abilities: Json) -> Json {
    json!({"name": name, "types": ["land"], "subtypes": subtypes, "abilities": abilities})
}
/// "Nonbasic lands are Mountains."
fn moon() -> Json {
    law(
        "Moon",
        json!({"all": [{"type": "land"}, {"not": {"supertype": "basic"}}]}),
        json!([{"set_land_types": ["Mountain"]}]),
    )
}
fn aura(name: &str, enchant: Json, gives: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": enchant,
               "abilities": [{"static": {"affects": "host", "gives": gives}}]}),
    )
}
fn sword() -> Json {
    card(
        "Sword",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}],
               "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [1, 1]}]}}]}),
    )
}
/// Costs one green mana. Whether it can be cast shows if there is any.
fn sprout() -> Json {
    with(instant("Sprout", &[], gain(1)), json!({"cost": "{G}"}))
}
fn play_land(t: &mut Table, name: &str) {
    let this = |c: &&Choice| matches!(c, Choice::PlayLand(id) if t.game.name(*id) == name);
    let choice = t.options().iter().find(this).expect("it can be played").clone();
    t.submit(choice);
}
fn attackers(t: &Table) -> Vec<String> {
    let combat = t.game.combat();
    let all = combat.iter().flat_map(|c| &c.attackers);
    all.map(|a| t.game.name(a.id).to_string()).collect()
}

// ---- Creatures for a while ----

/// Rule 302.6: a land that was played this turn and becomes a creature can
/// neither attack nor be tapped for mana. An older one can do both.
#[test]
fn an_animated_land_is_summoning_sick() {
    let mut t = game(vec![animate(3), sprout(), land("Wood", &["Forest"], json!([]))])
        .hand(A, &["Wood", "Animate", "Animate", "Sprout"])
        .start();
    play_land(&mut t, "Wood");
    assert!(t.castable("Sprout"));
    t.cast_and_resolve(A, "Animate", &[t.target("Wood")]);
    assert!(!t.castable("Sprout"));
    t.until(|t| *t.kind() == DecisionKind::DeclareAttackers || t.game.step() == Step::PostcombatMain);
    assert_eq!(t.game.step(), Step::PostcombatMain, "nothing can attack");
    // It is a normal land again as soon as the effect ends.
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert!(t.castable("Sprout"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Animate", &[t.target("Wood")]);
    assert!(t.castable("Sprout"));
    t.attack(&["Wood"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 17);
}

/// Rule 506.4: an attacker that stops being a creature leaves combat, and does
/// not return when it is a creature again. What it was blocked by stays.
#[test]
fn an_attacker_that_stops_being_a_creature() {
    let mut t = game(vec![
        change("Freeze", json!([{"remove_type": "creature"}])),
        animate(5),
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
    ])
    .field(A, &["Bear", "Wolf"])
    .hand(A, &["Freeze", "Animate"])
    .start();
    t.attack(&["Bear", "Wolf"]);
    t.cast_and_resolve(A, "Freeze", &[t.target("Bear")]);
    assert_eq!(attackers(&t), ["Wolf"]);
    t.cast_and_resolve(A, "Animate", &[t.target("Bear")]);
    assert_eq!(attackers(&t), ["Wolf"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 17);
}

/// Rules 506.4, 509.1h: a blocker that stops being a creature leaves combat,
/// but the attacker stays blocked.
#[test]
fn a_blocker_that_stops_being_a_creature() {
    let mut t = game(vec![
        change("Freeze", json!([{"set_types": ["land"]}])),
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
    ])
    .field(A, &["Bear"])
    .field(B, &["Wolf"])
    .hand(A, &["Freeze"])
    .start();
    t.attack(&["Bear"]);
    t.block(&[("Wolf", "Bear")]);
    t.cast_and_resolve(A, "Freeze", &[t.target("Wolf")]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 20);
    assert!(t.lives("Bear") && t.object("Wolf").damage == 0);
}

/// Rule 506.4c: if what is attacked stops being a planeswalker, the creature
/// goes on attacking nothing. If it also becomes a creature, nothing changes.
#[test]
fn an_attacked_planeswalker_that_becomes_something_else() {
    let ann = card("Ann", json!({"types": ["planeswalker"], "loyalty": 5, "abilities": []}));
    for (gives, loyalty) in [
        (json!([{"set_types": ["artifact"]}]), 5),
        (json!([{"add_type": "creature"}, {"set_pt": [4, 4]}]), 3),
    ] {
        let mut t = game(vec![ann.clone(), change("Turn", gives), creature("Bear", 2, 2)])
            .field(A, &["Bear"])
            .field(B, &["Ann"])
            .hand(B, &["Turn"])
            .start();
        t.attack_what(t.target("Ann"), &["Bear"]);
        t.cast_and_resolve(B, "Turn", &[t.target("Ann")]);
        assert_eq!(attackers(&t), ["Bear"]);
        t.to(Step::PostcombatMain);
        assert_eq!(t.object("Ann").counters.get("loyalty").copied(), Some(loyalty));
        assert_eq!(t.life(B), 20);
    }
}

/// Rules 120.3c, 120.3e: damage to a planeswalker that is a creature removes
/// loyalty and is marked. Either of them can be the end of it.
#[test]
fn a_planeswalker_that_is_a_creature() {
    let ann = |loyalty: u32| {
        card(
            "Ann",
            json!({"types": ["planeswalker"], "loyalty": loyalty, "abilities": []}),
        )
    };
    for (loyalty, size, lives) in [(5, 5, true), (5, 3, false), (3, 5, false)] {
        let mut t = game(vec![ann(loyalty), animate(size), ping(3)])
            .field(A, &["Ann"])
            .hand(A, &["Animate", "Ping"])
            .start();
        t.cast_and_resolve(A, "Animate", &[t.target("Ann")]);
        t.cast_and_resolve(A, "Ping", &[t.target("Ann")]);
        assert_eq!(t.lives("Ann"), lives, "{loyalty} loyalty, {size} toughness");
        if lives {
            assert_eq!(t.object("Ann").counters["loyalty"], loyalty - 3);
            assert_eq!(t.object("Ann").damage, 3);
        }
    }
}

/// Rule 205.1a: damage and counters stay on something that is not a creature
/// for a while, and count again when it is one.
#[test]
fn damage_waits_for_the_creature_to_return() {
    let mut t = game(vec![
        change("Freeze", json!([{"remove_type": "creature"}])),
        change("Thaw", json!([{"add_type": "creature"}])),
        change("Shrink", json!([{"add_pt": [0, -1]}])),
        instant(
            "Grow",
            &[a_creature()],
            json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
        ),
        ping(2),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Bear"])
    .hand(A, &["Grow", "Ping", "Freeze", "Shrink", "Thaw"])
    .start();
    let bear = t.target("Bear");
    for name in ["Grow", "Ping", "Freeze", "Shrink"] {
        t.cast_and_resolve(A, name, &[bear]);
        assert!(t.lives("Bear"), "after {name}");
    }
    t.cast_and_resolve(A, "Thaw", &[bear]);
    assert!(!t.lives("Bear"), "2 toughness and 2 damage");
}

// ---- Things that are attached ----

/// Rules 301.5c, 704.5p: Equipment that becomes a creature falls off and stays.
/// It can only be attached again when it is not a creature any more.
#[test]
fn equipment_that_becomes_a_creature() {
    let mut t = game(vec![sword(), animate(4), creature("Bear", 2, 2)])
        .field(A, &["Sword", "Bear"])
        .hand(A, &["Animate"])
        .start();
    t.activate(A, "Sword", &[t.target("Bear")]);
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (3, 3));
    t.cast_and_resolve(A, "Animate", &[t.target("Sword")]);
    assert_eq!((t.object("Sword").attached_to, t.pt("Bear")), (None, (2, 2)));
    t.activate(A, "Sword", &[t.target("Bear")]);
    t.resolve_all();
    assert_eq!((t.object("Sword").attached_to, t.pt("Bear")), (None, (2, 2)));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.object("Sword").attached_to, None);
    t.activate(A, "Sword", &[t.target("Bear")]);
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (3, 3));
}

/// Rule 303.4d: an Aura that becomes a creature is put into the graveyard.
#[test]
fn an_aura_that_becomes_a_creature() {
    let mut t = game(vec![
        aura("Halo", json!({"type": "creature"}), json!([{"add_pt": [2, 2]}])),
        animate(4),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Bear"])
    .hand(A, &["Halo", "Animate"])
    .start();
    t.cast_and_resolve(A, "Halo", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Animate", &[t.target("Halo")]);
    assert!(t.in_graveyard(A, "Halo"));
    assert_eq!(t.pt("Bear"), (2, 2));
}

/// Rules 303.4c, 514.3a: an Aura for creatures on a land that is a creature
/// until end of turn goes away in the cleanup step.
#[test]
fn an_aura_on_a_land_that_was_a_creature() {
    let mut t = game(vec![
        aura("Halo", json!({"type": "creature"}), json!([{"add_pt": [2, 2]}])),
        animate(1),
        land("Wood", &["Forest"], json!([])),
    ])
    .field(A, &["Wood"])
    .hand(A, &["Animate", "Halo"])
    .start();
    t.cast_and_resolve(A, "Animate", &[t.target("Wood")]);
    t.cast_and_resolve(A, "Halo", &[t.target("Wood")]);
    assert_eq!(t.pt("Wood"), (3, 3));
    t.to(Step::End);
    assert!(t.lives("Halo"));
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.in_graveyard(A, "Halo") && t.lives("Wood"));
}

/// Rules 305.7, 704.5m, 704.5n: "enchanted permanent is a colourless Forest
/// land" makes a creature lose what it had. Equipment falls off, Auras for
/// creatures go to the graveyard, and it leaves combat.
#[test]
fn a_creature_that_becomes_a_forest() {
    let song = with(
        aura(
            "Song",
            json!("any"),
            json!([{"set_types": ["land"]}, {"set_land_types": ["Forest"]}, {"set_colors": []}]),
        ),
        json!({"keywords": ["flash"]}),
    );
    let bird = with(
        creature("Bird", 2, 2),
        json!({"keywords": ["flying"], "colors": ["W"], "subtypes": ["Bird"],
               "abilities": [trigger(json!({"casts_spell": {}}), gain(1))]}),
    );
    let mut t = game(vec![
        song,
        bird,
        sword(),
        aura("Halo", json!({"type": "creature"}), json!([{"add_pt": [2, 2]}])),
        instant("Sip", &[], gain(0)),
    ])
    .field(A, &["Bird", "Sword"])
    .hand(A, &["Halo", "Song", "Sip"])
    .start();
    t.cast_and_resolve(A, "Halo", &[t.target("Bird")]);
    assert_eq!(t.life(A), 21);
    t.activate(A, "Sword", &[t.target("Bird")]);
    t.resolve_all();
    t.attack(&["Bird"]);
    t.cast_and_resolve(A, "Song", &[t.target("Bird")]);
    assert_eq!(t.life(A), 22);
    assert!(attackers(&t).is_empty());
    let c = t.now("Bird");
    assert!(c.is_a("Forest") && !c.is_a("Bird") && !c.is_creature());
    assert!(c.colors.is_empty() && c.keywords.is_empty());
    assert_eq!((t.object("Sword").attached_to, t.in_graveyard(A, "Halo")), (None, true));
    assert!(t.lives("Song"));
    t.cast_and_resolve(A, "Sip", &[]);
    assert_eq!(t.life(A), 22);
}

// ---- Entering ----

/// Rules 614.12, 305.7: what already changes the permanent counts before it
/// enters. A land that is a Mountain there has lost "enters tapped".
#[test]
fn a_tapland_that_enters_as_a_mountain() {
    let gate = land(
        "Gate",
        &[],
        json!([{"enters_with": {"tapped": true}}, trigger(json!({"enters": "this"}), gain(1))]),
    );
    let mut t = game(vec![gate.clone(), moon()]).hand(A, &["Gate"]).start();
    play_land(&mut t, "Gate");
    t.resolve_all();
    assert_eq!((t.object("Gate").tapped, t.life(A)), (true, 21));

    let mut t = game(vec![gate, moon()]).field(B, &["Moon"]).hand(A, &["Gate"]).start();
    play_land(&mut t, "Gate");
    t.resolve_all();
    assert_eq!((t.object("Gate").tapped, t.life(A)), (false, 20));
}

/// Rule 614.12: a creature that has no abilities on the battlefield does not
/// enter with counters, and nothing triggers.
#[test]
fn entering_without_abilities() {
    let beast = with(
        creature("Beast", 2, 2),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", 2]]}},
                             trigger(json!({"enters": "this"}), gain(1))]}),
    );
    let mut t = game(vec![
        beast,
        law("Hush", json!({"type": "creature"}), json!(["lose_all_abilities"])),
    ])
    .field(B, &["Hush"])
    .hand(A, &["Beast"])
    .start();
    t.cast_and_resolve(A, "Beast", &[]);
    assert_eq!((t.pt("Beast"), t.life(A)), ((2, 2), 20));
}

/// Rule 614.12: it also works the other way round. An ability that an effect
/// gives to all creatures counts for one that is about to enter.
#[test]
fn entering_with_a_given_ability() {
    let school = law(
        "School",
        json!({"type": "creature"}),
        json!([{"enters_with": {"counters": [["+1/+1", 1]]}}]),
    );
    let mut t = game(vec![school, creature("Bear", 2, 2)])
        .field(A, &["School"])
        .hand(A, &["Bear"])
        .start();
    t.cast_and_resolve(A, "Bear", &[]);
    assert_eq!(t.pt("Bear"), (3, 3));
}

/// Rule 614.12: only effects that exist already count. If the creature that
/// makes lands Mountains enters at the same time, the land enters tapped.
#[test]
fn entering_together_with_the_moon() {
    let gate = land("Gate", &[], json!([{"enters_with": {"tapped": true}}]));
    let magus = with(
        creature("Magus", 2, 2),
        json!({"abilities": [{"static": {"affects": {"type": "land"}, "gives": [{"set_land_types": ["Mountain"]}]}}]}),
    );
    let blink = instant(
        "Blink",
        &[],
        json!([{"exile": {"each": "any"}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    for order in [["Magus", "Gate"], ["Gate", "Magus"]] {
        let mut t = game(vec![gate.clone(), magus.clone(), blink.clone()])
            .field(A, &order)
            .hand(A, &["Blink"])
            .start();
        t.cast_and_resolve(A, "Blink", &[]);
        assert!(t.now("Gate").is_a("Mountain"));
        assert!(t.object("Gate").tapped, "{order:?}");
    }
}

/// Rule 603.6a: a land that is a creature as soon as it is there enters both
/// as a land and as a creature.
#[test]
fn a_land_that_enters_as_a_creature() {
    let mut t = game(vec![
        law(
            "Wild",
            json!({"type": "land"}),
            json!([{"add_type": "creature"}, {"set_pt": [1, 1]}]),
        ),
        watcher("Lands", json!({"enters": {"type": "land"}})),
        watcher("Creatures", json!({"enters": {"type": "creature"}})),
        land("Wood", &["Forest"], json!([])),
        sprout(),
    ])
    .field(A, &["Wild", "Lands", "Creatures"])
    .hand(A, &["Wood", "Sprout"])
    .start();
    play_land(&mut t, "Wood");
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    assert!(!t.castable("Sprout"), "summoning sick");
}

// ---- Layers ----

/// Rule 305.7: a land that becomes a Mountain only loses what its own text and
/// types gave. What other effects gave stays, older or newer.
#[test]
fn a_mountain_keeps_what_others_gave() {
    let tower = land(
        "Tower",
        &["Desert"],
        json!([{"activated": {"cost": [], "do": {"effects": gain(1)}}}]),
    );
    let school = aura(
        "School",
        json!({"type": "land"}),
        json!([{"add_type": "creature"}, {"set_pt": [3, 3]}, {"add_keyword": "flying"},
               {"add_ability": {"activated": {"cost": [], "do": {"effects": gain(10)}}}}]),
    );
    for order in [["School", "Moon"], ["Moon", "School"]] {
        let mut t = game(vec![tower.clone(), school.clone(), moon()])
            .field(A, &["Tower"])
            .hand(A, &["School", "Moon"])
            .start();
        for name in order {
            let target = [t.target("Tower")];
            t.cast_and_resolve(A, name, if name == "School" { &target } else { &[] });
        }
        let c = t.now("Tower");
        assert!(c.is_creature() && c.is_a("Mountain") && !c.is_a("Desert"));
        assert_eq!((t.pt("Tower"), c.has(&Keyword::Flying)), ((3, 3), true));
        assert_eq!(c.abilities.len(), 2, "mana and 10 life, {order:?}");
        t.activate(A, "Tower", &[]);
        t.resolve_all();
        assert_eq!(t.life(A), 30);
    }
}

/// Rules 305.6, 613.1f: a land that is a creature without abilities also
/// loses the mana ability of its land type.
#[test]
fn a_land_creature_without_abilities() {
    let dryad = with(
        land("Dryad", &["Forest", "Dryad"], json!([])),
        json!({"types": ["land", "creature"], "power": 1, "toughness": 1}),
    );
    let hush = law("Hush", json!({"type": "creature"}), json!(["lose_all_abilities"]));
    for (field, mana) in [(&["Dryad"][..], true), (&["Dryad", "Hush"][..], false)] {
        let t = game(vec![dryad.clone(), hush.clone(), sprout()])
            .field(A, field)
            .hand(A, &["Sprout"])
            .start();
        assert_eq!(t.castable("Sprout"), mana);
        assert!(t.now("Dryad").is_a("Forest"));
    }
}

/// Rule 205.3d: something that is not a creature cannot become a Zombie. If it
/// becomes a creature as well, it can (rule 613.8a), whatever came first.
#[test]
fn a_creature_type_needs_a_creature() {
    let zombies = law(
        "Plague",
        json!({"type": "artifact"}),
        json!([{"add_subtype": "Zombie"}]),
    );
    let march = law(
        "March",
        json!({"type": "artifact"}),
        json!([{"add_type": "creature"}, {"set_pt": [1, 1]}]),
    );
    let cards = || {
        vec![
            zombies.clone(),
            march.clone(),
            card("Relic", json!({"types": ["artifact"]})),
        ]
    };
    let t = game(cards()).field(A, &["Relic", "Plague"]).start();
    assert!(!t.now("Relic").is_a("Zombie"));
    for order in [["Plague", "March"], ["March", "Plague"]] {
        let mut t = game(cards()).field(A, &["Relic"]).hand(A, &order).start();
        for name in order {
            t.cast_and_resolve(A, name, &[]);
        }
        assert!(t.now("Relic").is_a("Zombie"), "{order:?}");
    }
}

/// Rules 613.6, 613.8c: "each noncreature artifact is a creature with this size"
/// goes on in layer 7b, although it is a creature by then. Of two such effects
/// only the older one finds a noncreature artifact.
#[test]
fn two_marching_effects() {
    let march = |name: &str, n: i32| {
        law(
            name,
            json!({"all": [{"type": "artifact"}, {"not": {"type": "creature"}}]}),
            json!([{"add_type": "creature"}, {"set_pt": [n, n]}]),
        )
    };
    for (order, size) in [(["Three", "Five"], 3), (["Five", "Three"], 5)] {
        let mut t = game(vec![
            march("Three", 3),
            march("Five", 5),
            card("Relic", json!({"types": ["artifact"]})),
        ])
        .field(A, &["Relic"])
        .hand(A, &order)
        .start();
        for name in order {
            t.cast_and_resolve(A, name, &[]);
        }
        assert_eq!(t.pt("Relic"), (size, size), "{order:?}");
    }
}

/// Rules 613.1, 613.6: control is settled before types and colours. "You
/// control all artifacts" does not find what only becomes one in layer 4.
#[test]
fn control_looks_at_nothing_that_comes_later() {
    let cards = vec![
        law(
            "Hoard",
            json!({"any_of": [{"type": "artifact"}, {"color": "R"}]}),
            json!(["gain_control"]),
        ),
        law("Rust", json!({"type": "creature"}), json!([{"add_type": "artifact"}])),
        law("Paint", json!({"type": "creature"}), json!([{"set_colors": ["R"]}])),
        creature("Bear", 2, 2),
        with(creature("Imp", 1, 1), json!({"colors": ["R"]})),
        card("Relic", json!({"types": ["artifact"]})),
    ];
    for others in [["Rust"], ["Paint"]] {
        let mut t = game(cards.clone())
            .field(A, &["Hoard"])
            .field(B, &["Bear", "Imp", "Relic"])
            .hand(A, &others)
            .start();
        t.cast_and_resolve(A, others[0], &[]);
        assert_eq!(t.now("Bear").controller, B, "{others:?}");
        assert_eq!((t.now("Imp").controller, t.now("Relic").controller), (A, A));
    }
}

/// Rules 613.1b, 613.1d, 613.8: two effects that each change control and type.
/// "Creatures you control are artifacts" follows the control of the creature.
#[test]
fn types_follow_control() {
    let forge = law(
        "Forge",
        json!({"all": [{"type": "creature"}, {"controller": "you"}]}),
        json!([{"add_type": "artifact"}, {"add_pt": [1, 0]}]),
    );
    let yoke = aura(
        "Yoke",
        json!({"type": "creature"}),
        json!(["gain_control", {"add_subtype": "Thrall"}]),
    );
    let give = instant(
        "Give",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"]}}]),
    );
    let mut t = game(vec![forge, yoke, give, creature("Bear", 2, 2)])
        .field(A, &["Forge"])
        .field(B, &["Bear"])
        .hand(A, &["Yoke"])
        .hand(B, &["Give"])
        .start();
    let state = |t: &Table| {
        let c = t.now("Bear");
        (
            c.controller,
            c.types.contains(&CardType::Artifact),
            c.is_a("Thrall"),
            t.pt("Bear").0,
        )
    };
    assert_eq!(state(&t), (B, false, false, 2));
    t.cast_and_resolve(A, "Yoke", &[t.target("Bear")]);
    assert_eq!(state(&t), (A, true, true, 3));
    // Whoever controls the Aura controls the creature, and whoever controls the
    // Forge decides whose creatures are artifacts.
    t.cast_and_resolve(B, "Give", &[t.target("Yoke")]);
    assert_eq!(state(&t), (B, false, true, 2));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(state(&t), (A, true, true, 3));
}

/// Rules 604.3, 613.3: "is every creature type" comes first in layer 4. It is
/// not undone by losing the ability in layer 6, but by setting creature types.
#[test]
fn a_shapeshifter_without_abilities() {
    let shifter = with(
        creature("Shifter", 2, 2),
        json!({"subtypes": ["Shapeshifter"],
               "abilities": [{"static": {"affects": "this", "gives": ["every_creature_type"]}}]}),
    );
    let mut t = game(vec![
        shifter,
        change("Dull", json!(["lose_all_abilities"])),
        change("Croak", json!([{"set_creature_types": ["Frog"]}])),
    ])
    .field(A, &["Shifter"])
    .hand(A, &["Dull", "Croak"])
    .start();
    t.cast_and_resolve(A, "Dull", &[t.target("Shifter")]);
    assert!(t.now("Shifter").is_a("Elf"));
    t.cast_and_resolve(A, "Croak", &[t.target("Shifter")]);
    let c = t.now("Shifter");
    assert!(c.is_a("Frog") && !c.is_a("Elf") && !c.is_a("Shapeshifter"));
}

/// Rule 704.5j: two permanents with the same name that become legendary, even
/// if they are no creatures. Each player keeps one.
#[test]
fn becoming_legendary() {
    let mut t = game(vec![
        law(
            "Fame",
            json!({"type": "artifact"}),
            json!([{"add_supertype": "legendary"}]),
        ),
        card("Relic", json!({"types": ["artifact"]})),
    ])
    .field(A, &["Relic", "Relic", "Relic"])
    .field(B, &["Relic"])
    .hand(A, &["Fame"])
    .start();
    let relics = t.all_on_field("Relic");
    t.cast(A, "Fame", &[]);
    t.resolve();
    assert_eq!(t.player_to_act(), A);
    t.submit(Choice::Object(relics[1]));
    t.resolve_all();
    assert_eq!(t.all_on_field("Relic"), [relics[1], relics[3]]);
}

/// Rules 613.7, 611.3a: a static ability that depends on the board follows it
/// at once, so a creature can die while something else resolves.
#[test]
fn losing_a_bonus_that_depended_on_a_type() {
    let banner = law(
        "Banner",
        json!({"all": [{"type": "creature"}, {"subtype": "Elf"}]}),
        json!([{"add_pt": [2, 2]}]),
    );
    let mut t = game(vec![
        banner,
        change("Croak", json!([{"set_creature_types": ["Frog"]}])),
        ping(3),
        with(creature("Elf", 2, 2), json!({"subtypes": ["Elf"]})),
        kill(),
    ])
    .field(A, &["Banner", "Elf"])
    .hand(A, &["Ping", "Croak"])
    .start();
    t.cast_and_resolve(A, "Ping", &[t.target("Elf")]);
    assert!(t.lives("Elf"));
    t.cast_and_resolve(A, "Croak", &[t.target("Elf")]);
    assert!(!t.lives("Elf"));
}

/// "{0}: This becomes a 2/2 creature until end of turn", and later a 5/5 from
/// something else: the last one counts, also when an earlier one is repeated.
#[test]
fn becoming_a_creature_again_and_again() {
    let mill = land(
        "Mill",
        &[],
        json!([{"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [
            {"modify": {"what": "this", "gives": [{"add_type": "creature"}, {"set_pt": [2, 2]}, {"add_keyword": "flying"}]}}]}}}]),
    );
    let mut t = game(vec![mill, animate(5)])
        .field(A, &["Mill"])
        .hand(A, &["Animate"])
        .start();
    for _ in 0..60 {
        t.activate(A, "Mill", &[]);
        t.resolve();
    }
    assert_eq!(t.pt("Mill"), (2, 2));
    let mill = t.target("Mill");
    t.cast_and_resolve(A, "Animate", &[mill]);
    assert_eq!(t.pt("Mill"), (5, 5));
    t.activate(A, "Mill", &[]);
    t.resolve();
    assert_eq!(t.pt("Mill"), (2, 2));
    assert!(t.now("Mill").has(&Keyword::Flying));
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.now("Mill").types.contains(&CardType::Creature));
    assert!(!t.now("Mill").has(&Keyword::Flying));
}
