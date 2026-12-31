//! Things that leave or enter at the same time, and what is remembered about
//! them (rules 603.6, 603.10, 608.2h).

use crate::commander::{kill, mourner};
use crate::leaving::buried;
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn wipe() -> Json {
    instant("Wipe", &[], json!([{"destroy": {"each": {"type": "creature"}}}]))
}

/// Deals damage to each opponent when it dies.
fn bomb(name: &str, p: i32, t: i32, amount: Json) -> Json {
    with(
        creature(name, p, t),
        json!({"abilities": [trigger(
            json!({"dies": "this"}),
            json!([{"damage": {"amount": amount, "to": "each_opponent"}}]),
        )]}),
    )
}

fn steal() -> Json {
    instant(
        "Take",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    )
}

/// Rules 608.2h, 603.10a: power is what it was just before, with the bonus of
/// a creature that died at the same time, and with counters.
#[test]
fn power_of_creatures_that_died_together() {
    let chief = with(
        creature("Chief", 1, 1),
        json!({"abilities": [{"static": {"affects": "other", "gives": [{"add_pt": [2, 2]}]}}]}),
    );
    let seed = with(
        bomb("Seed", 1, 1, json!({"power_of": "this"})),
        json!({"abilities": [
            {"enters_with": {"counters": [["+1/+1", 1]]}},
            trigger(json!({"dies": "this"}), json!([{"damage": {"amount": {"power_of": "this"}, "to": "each_opponent"}}]))
        ]}),
    );
    for order in [["Chief", "Seed"], ["Seed", "Chief"]] {
        let mut t = game(vec![chief.clone(), seed.clone(), wipe()])
            .field(A, &order)
            .hand(A, &["Wipe"])
            .start();
        assert_eq!(t.pt("Seed"), (4, 4));
        t.cast_and_resolve(A, "Wipe", &[]);
        assert_eq!(t.life(B), 16, "{order:?}");
    }
}

/// Rule 603.10a: abilities given by a creature that dies at the same time
/// still trigger, once for each creature.
#[test]
fn granted_abilities_look_back() {
    let priest = with(
        creature("Priest", 1, 1),
        json!({"abilities": [{"static": {"affects": {"type": "creature"}, "gives": [
            {"add_ability": trigger(json!({"dies": "this"}), json!([{"gain_life": {"amount": 1}}]))}
        ]}}]}),
    );
    let mut t = game(vec![priest, creature("Bear", 2, 2), creature("Wolf", 3, 3), wipe()])
        .field(A, &["Bear", "Priest"])
        .field(B, &["Wolf"])
        .hand(A, &["Wipe"])
        .start();
    t.cast_and_resolve(A, "Wipe", &[]);
    assert_eq!((t.life(A), t.life(B)), (22, 21));
}

/// Rules 603.10a, 613.1f: a creature that had lost its abilities has none to
/// trigger, although its card in the graveyard has them again.
#[test]
fn silenced_creatures_do_not_trigger() {
    let hush = instant(
        "Hush",
        &[a_creature()],
        json!([
            {"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"]}}
        ]),
    );
    let mut t = game(vec![bomb("Bomb", 1, 1, json!(3)), hush, kill()])
        .field(A, &["Bomb"])
        .hand(A, &["Hush", "Kill"])
        .start();
    t.cast_and_resolve(A, "Hush", &[t.target("Bomb")]);
    t.cast_and_resolve(A, "Kill", &[t.target("Bomb")]);
    assert_eq!(t.life(B), 20);
}

/// Rules 603.3a, 108.4: a stolen creature triggers for the thief and goes to
/// its owner's graveyard. "A creature you control" means the thief as well.
#[test]
fn a_stolen_creature_dies() {
    let crypt = |name: &str| {
        watcher(
            name,
            json!({"dies": {"all": [{"type": "creature"}, {"controller": "you"}]}}),
        )
    };
    let mut t = game(vec![
        bomb("Bomb", 1, 1, json!(3)),
        crypt("Crypt"),
        crypt("Tomb"),
        creature("Bear", 2, 2),
        steal(),
        wipe(),
    ])
    .field(A, &["Bomb", "Crypt"])
    .field(B, &["Bear", "Tomb"])
    .hand(B, &["Take"])
    .hand(A, &["Wipe"])
    .start();
    t.cast_and_resolve(B, "Take", &[t.target("Bomb")]);
    t.cast_and_resolve(A, "Wipe", &[]);
    assert_eq!((t.life(A), t.life(B)), (17, 22));
    assert!(t.in_graveyard(A, "Bomb"));
}

/// Rule 608.2h: "its controller" after it was destroyed is who controlled it
/// last, not its owner.
#[test]
fn the_last_controller_gets_the_token() {
    let imp = with(creature("Imp", 1, 1), json!({"token": true, "cost": null}));
    let swap = instant(
        "Swap",
        &[a_creature()],
        json!([
            {"destroy": {"target": 0}},
            {"create_token": {"token": "Imp", "who": {"controller_of": {"target": 0}}}}
        ]),
    );
    let mut t = game(vec![imp, swap, steal(), creature("Bear", 2, 2)])
        .players(3)
        .field(C, &["Bear"])
        .hand(B, &["Take"])
        .hand(A, &["Swap"])
        .start();
    t.cast_and_resolve(B, "Take", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Swap", &[t.target("Bear")]);
    assert_eq!(t.now("Imp").controller, B);
    assert!(t.in_graveyard(C, "Bear"));
}

/// Rule 603.10a: an Equipment that leaves together with the creature sees it
/// die, and so does an Aura that is left behind.
#[test]
fn what_was_attached_sees_the_creature_die() {
    let on_death = trigger(json!({"dies": "host"}), json!([{"gain_life": {"amount": 1}}]));
    let axe = card(
        "Axe",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}], "abilities": [on_death]}),
    );
    let shroud = card(
        "Shroud",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"}, "abilities": [on_death]}),
    );
    let all = instant("All", &[], json!([{"destroy": {"each": "any"}}]));
    let mut t = game(vec![axe, shroud, all, wipe(), creature("Bear", 2, 2)])
        .field(A, &["Axe", "Bear"])
        .hand(A, &["Shroud", "Wipe"])
        .start();
    t.cast_and_resolve(A, "Shroud", &[t.target("Bear")]);
    t.activate(A, "Axe", &[t.target("Bear")]);
    t.resolve_all();
    t.cast_and_resolve(A, "Wipe", &[]);
    assert_eq!(t.life(A), 22);
    assert!(t.lives("Axe") && t.in_graveyard(A, "Shroud"));

    let mut t = game(vec![
        card(
            "Axe",
            json!({"types": ["artifact"], "subtypes": ["Equipment"],
            "keywords": [{"equip": "{0}"}], "abilities": [on_death]}),
        ),
        instant("All", &[], json!([{"destroy": {"each": "any"}}])),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Axe", "Bear"])
    .hand(A, &["All"])
    .start();
    t.activate(A, "Axe", &[t.target("Bear")]);
    t.resolve_all();
    t.cast_and_resolve(A, "All", &[]);
    assert!(!t.lives("Axe"));
    assert_eq!(t.life(A), 21);
}

/// Rules 614.6, 603.10a: a creature that exiles instead does so for everything
/// that would die with it, itself included.
#[test]
fn the_exiler_dies_too() {
    let void = with(
        creature("Void", 1, 1),
        json!({"abilities": [{"exile_instead_of_dying": "any"}]}),
    );
    for order in [["Void", "Bear"], ["Bear", "Void"]] {
        let mut t = game(vec![void.clone(), creature("Bear", 2, 2), mourner(), wipe()])
            .field(A, &order)
            .field(B, &["Mourner"])
            .hand(A, &["Wipe"])
            .start();
        t.cast_and_resolve(A, "Wipe", &[]);
        assert!(t.in_exile("Void") && t.in_exile("Bear"), "{order:?}");
        assert_eq!(t.life(B), 20);
    }
}

/// Rules 700.4, 603.10a: a land that is a creature right now dies. One that is
/// not a creature is only put into the graveyard.
#[test]
fn an_animated_land_dies() {
    let wake = instant(
        "Wake",
        &[json!({"permanent": {"type": "land"}})],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_type": "creature"}, {"set_pt": [2, 2]}]}}]),
    );
    let flood = instant("Flood", &[], json!([{"destroy": {"each": {"type": "land"}}}]));
    let toll = watcher("Toll", json!({"dies": {"type": "creature"}}));
    let mut t = game(vec![wake, flood, toll])
        .field(A, &["Pebble", "Pebble", "Toll"])
        .hand(A, &["Wake", "Flood"])
        .start();
    let first = Target::Object(t.all_on_field("Pebble")[0]);
    t.cast_and_resolve(A, "Wake", &[first]);
    t.cast_and_resolve(A, "Flood", &[]);
    assert!(!t.lives("Pebble"));
    assert_eq!(t.life(A), 21);
}

/// Rules 608.2h, 400.7: a creature that came back is a new object. What its
/// trigger remembers is the old one.
#[test]
fn a_trigger_remembers_the_object_that_died() {
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([
            {"put_counters": {"on": {"target": 0}, "kind": "+1/+1", "count": 3}}
        ]),
    );
    let raise = instant(
        "Raise",
        &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
        json!([{"put_onto_battlefield": {"what": {"target": 0}}}]),
    );
    let mut t = game(vec![
        bomb("Bomb", 1, 1, json!({"power_of": "this"})),
        grow,
        raise,
        kill(),
    ])
    .field(A, &["Bomb"])
    .hand(A, &["Grow", "Kill", "Raise"])
    .start();
    t.cast_and_resolve(A, "Grow", &[t.target("Bomb")]);
    t.cast(A, "Kill", &[t.target("Bomb")]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 1);
    let bomb = buried(&t, A, "Bomb");
    t.cast(A, "Raise", &[bomb]);
    t.resolve();
    assert_eq!(t.pt("Bomb"), (1, 1));
    t.resolve_all();
    assert_eq!(t.life(B), 16);
    assert!(t.lives("Bomb"));
}

/// Rules 603.6a, 603.6b: permanents that enter together see each other enter.
#[test]
fn creatures_that_enter_together() {
    let host = |name| {
        with(
            creature(name, 1, 1),
            json!({"abilities": [trigger(json!({"enters": "other"}), json!([{"gain_life": {"amount": 1}}]))]}),
        )
    };
    let reborn = instant(
        "Reborn",
        &[],
        json!([{"put_onto_battlefield": {
            "what": {"cards_in": {"zone": "graveyard", "who": "you", "filter": {"type": "creature"}}}
        }}]),
    );
    let mut t = game(vec![host("Ann"), host("Ben"), creature("Bear", 2, 2), wipe(), reborn])
        .field(A, &["Ann", "Ben", "Bear"])
        .hand(A, &["Wipe", "Reborn"])
        .start();
    t.cast_and_resolve(A, "Wipe", &[]);
    t.cast_and_resolve(A, "Reborn", &[]);
    assert_eq!(t.life(A), 24);
}

/// Rule 614.12: "enters with an additional counter" does not come from a
/// permanent that enters at the same time.
#[test]
fn counters_from_a_permanent_that_enters_too() {
    let tender = with(
        creature("Tender", 1, 1),
        json!({"abilities": [
            {"change_counters": {"on": {"controller": "you"}, "kind": "+1/+1", "plus": 1}},
            {"enters_with": {"counters": [["+1/+1", 1]]}}
        ]}),
    );
    let sprout = with(
        creature("Sprout", 1, 1),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", 1]]}}]}),
    );
    let reborn = instant(
        "Reborn",
        &[],
        json!([{"put_onto_battlefield": {
            "what": {"cards_in": {"zone": "graveyard", "who": "you", "filter": {"type": "creature"}}}
        }}]),
    );
    let mut t = game(vec![tender, sprout, wipe(), reborn])
        .field(A, &["Tender", "Sprout"])
        .hand(A, &["Wipe", "Reborn"])
        .start();
    t.cast_and_resolve(A, "Wipe", &[]);
    t.cast_and_resolve(A, "Reborn", &[]);
    assert_eq!((t.pt("Tender"), t.pt("Sprout")), ((2, 2), (2, 2)));
}

/// Rules 601.2h, 603.10a: two creatures sacrificed for one cost leave together
/// and see each other. The spell knows the power of both.
#[test]
fn sacrificing_two_at_once() {
    let ghoul = with(
        creature("Ghoul", 3, 3),
        json!({"abilities": [trigger(json!({"dies": "other"}), json!([{"gain_life": {"amount": 1}}]))]}),
    );
    let pyre = with(
        instant(
            "Pyre",
            &[],
            json!([{"damage": {"amount": {"power_of": "last"}, "to": "each_opponent"}}]),
        ),
        json!({"additional_costs": [{"sacrifice": {"what": {"type": "creature"}, "count": 2}}]}),
    );
    for order in [["Ghoul", "Bear"], ["Bear", "Ghoul"]] {
        let mut t = game(vec![ghoul.clone(), pyre.clone(), creature("Bear", 2, 2)])
            .field(A, &order)
            .hand(A, &["Pyre"])
            .start();
        t.cast(A, "Pyre", &[]);
        while t.asked() == "sacrifice" {
            t.submit(t.options()[0].clone());
        }
        t.resolve_all();
        assert_eq!((t.life(A), t.life(B)), (21, 15), "{order:?}");
    }
}

/// Rules 702.15b, 704.5g, 510.2: lifelink and triggers of creatures that kill
/// each other in combat.
#[test]
fn creatures_that_kill_each_other() {
    let vampire = keywords(bomb("Vampire", 3, 1, json!(1)), &["lifelink"]);
    let mut t = game(vec![vampire, bomb("Bear", 2, 2, json!(1))])
        .field(A, &["Vampire"])
        .field(B, &["Bear"])
        .start();
    t.attack(&["Vampire"]);
    t.block(&[("Bear", "Vampire")]);
    t.to(Step::EndCombat);
    assert!(!t.lives("Vampire") && !t.lives("Bear"));
    // The Vampire's last damage has lifelink, too (rule 702.15c).
    assert_eq!((t.life(A), t.life(B)), (20 + 3 + 1 - 1, 19));
}

/// Rule 509.3b, 509.3d: triggers for each creature that is blocked or blocks,
/// and "that creature" is the other one.
#[test]
fn a_trigger_for_every_blocked_creature() {
    let guard = with(
        creature("Guard", 0, 9),
        json!({"abilities": [
            {"static": {"affects": "this", "gives": [{"block_more": 1}]}},
            trigger(json!({"blocks_one": {"who": "this"}}), json!([{"damage": {"amount": 1, "to": "that"}}]))
        ]}),
    );
    let thorn = with(
        creature("Thorn", 0, 9),
        json!({"abilities": [
            trigger(json!({"blocked_by": {"who": "this"}}), json!([{"damage": {"amount": 1, "to": "that"}}]))
        ]}),
    );
    let mut t = game(vec![guard, thorn, creature("Bear", 0, 9), creature("Elk", 0, 9)])
        .field(A, &["Thorn", "Bear"])
        .field(B, &["Guard", "Elk"])
        .start();
    t.attack(&["Thorn", "Bear"]);
    t.block(&[("Guard", "Thorn"), ("Guard", "Bear"), ("Elk", "Thorn")]);
    t.resolve_all();
    let damage = |n| t.object(n).damage;
    assert_eq!(["Thorn", "Bear", "Guard", "Elk"].map(damage), [1, 1, 1, 1]);
}
