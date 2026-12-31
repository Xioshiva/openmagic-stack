//! Two rules at once: Commander, combat, damage and what replaces them.

use crate::commander::{kill, legend, mourner};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn steal() -> Json {
    instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    )
}

/// A creature that can block `more` creatures beyond the first.
fn guard(name: &str, p: i32, t: i32, more: u32) -> Json {
    with(
        creature(name, p, t),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"block_more": more}]}}]}),
    )
}

fn offers_block(t: &Table, blocker: &str, attacker: &str) -> bool {
    let (blocker, attacker) = (t.on_field(blocker), t.on_field(attacker));
    t.options().contains(&Choice::Block { blocker, attacker })
}

// ---- Commander ----

/// Rules 101.4, 903.9a: when commanders of several players die together, the
/// active player decides first.
#[test]
fn commanders_that_die_together() {
    let boss = |name| keywords(legend(name, 3, 3), &["flash"]);
    let wipe = instant("Wipe", &[], json!([{"destroy": {"each": {"type": "creature"}}}]));
    let mut t = game(vec![boss("Ada"), boss("Bob"), boss("Cid"), wipe])
        .players(3)
        .commanders(A, &["Ada"])
        .commanders(B, &["Bob"])
        .commanders(C, &["Cid"])
        .hand(A, &["Wipe"])
        .start();
    for (p, name) in [(A, "Ada"), (B, "Bob"), (C, "Cid")] {
        t.cast_commander(p, name);
        t.resolve_all();
    }
    t.cast(A, "Wipe", &[]);
    t.resolve();
    let mut order = vec![];
    while t.asked() == "command_zone" {
        order.push(t.player_to_act());
        t.yes();
    }
    assert_eq!(order, [A, B, C]);
}

/// Rules 101.4, 704.5j: the same for the legend rule.
#[test]
fn legend_rule_for_several_players() {
    let queen = with(legend("Queen", 2, 2), json!({"token": true, "cost": null}));
    let court = instant(
        "Court",
        &[],
        json!([{"create_token": {"token": "Queen", "count": 2, "who": "each_player"}}]),
    );
    let mut t = game(vec![queen, court]).hand(A, &["Court"]).start();
    t.cast(A, "Court", &[]);
    t.resolve();
    let mut order = vec![];
    while t.asked() == "keep_legend" {
        order.push(t.player_to_act());
        t.submit(t.options()[0].clone());
    }
    assert_eq!(order, [A, B]);
    assert_eq!(t.all_on_field("Queen").len(), 2);
}

/// Rules 903.3, 903.9a, 903.10a: a stolen commander can damage its own owner,
/// who decides what happens when it dies. The damage is remembered.
#[test]
fn a_stolen_commander() {
    let mut t = game(vec![legend("Boss", 11, 11), steal(), kill()])
        .commanders(A, &["Boss"])
        .life(A, 60)
        .hand(B, &["Steal", "Kill"])
        .start();
    t.cast_commander(A, "Boss");
    t.resolve_all();
    t.cast_and_resolve(B, "Steal", &[t.target("Boss")]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Boss"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.game.commanders()[0].damage, [11, 0]);
    t.cast(B, "Kill", &[t.target("Boss")]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("command_zone", A));
    t.yes();
    assert!(t.in_command(A, "Boss").is_some());
    assert_eq!(t.game.commanders()[0].damage, [11, 0]);
}

/// Rules 614.6, 903.9a: a commander that is exiled instead of dying did not
/// die, but may still go to the command zone.
#[test]
fn a_commander_exiled_instead_of_dying() {
    let void = card(
        "Void",
        json!({"types": ["enchantment"], "abilities": [{"exile_instead_of_dying": "any"}]}),
    );
    let mut t = game(vec![legend("Boss", 3, 3), void, kill(), mourner()])
        .commanders(A, &["Boss"])
        .field(B, &["Void", "Mourner"])
        .hand(B, &["Kill"])
        .start();
    t.cast_commander(A, "Boss");
    t.resolve_all();
    t.cast(B, "Kill", &[t.target("Boss")]);
    t.resolve();
    assert!(matches!(t.kind(), DecisionKind::CommandZone { to: Zone::Exile, .. }));
    t.yes();
    t.resolve_all();
    assert!(t.in_command(A, "Boss").is_some());
    assert_eq!(t.life(B), 20);
}

/// Rule 903.8: a commander spell that was countered was cast all the same, and
/// only casting it from the command zone costs more.
#[test]
fn countered_and_returned_commander_spells() {
    let boss = with(legend("Boss", 3, 3), json!({"cost": "{1}"}));
    let answer = |effect: &str| instant("Answer", &[json!({"spell": "any"})], json!([{ effect: {"target": 0} }]));
    for effect in ["counter", "return_to_hand"] {
        let mut t = game(vec![boss.clone(), answer(effect), mana_rock("Rock", "{C}")])
            .commanders(A, &["Boss"])
            .field(A, &["Rock"; 9])
            .hand(B, &["Answer", "Answer"])
            .start();
        t.cast_commander(A, "Boss");
        let spell = Target::Object(t.game.stack()[0].id);
        t.cast(B, "Answer", &[spell]);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("command_zone", A), "{effect}");
        t.yes();
        assert!(t.game.stack().is_empty() && !t.holds(A, "Boss"));
        let boss = t.in_command(A, "Boss").unwrap();
        t.submit(Choice::Cast(boss));
        assert_eq!(
            *t.kind(),
            DecisionKind::PayMana {
                cost: "{3}".into(),
                life: 0
            },
            "{effect}"
        );
        if effect == "counter" {
            continue;
        }
        // This time it goes to the hand, where the extra cost does not apply.
        t.submit(Choice::AutoPay);
        let spell = Target::Object(t.game.stack()[0].id);
        t.cast(B, "Answer", &[spell]);
        t.resolve();
        t.no();
        assert!(t.holds(A, "Boss"));
        let boss = t.game.player(A).hand[0];
        t.submit(Choice::Cast(boss));
        assert_eq!(
            *t.kind(),
            DecisionKind::PayMana {
                cost: "{1}".into(),
                life: 0
            }
        );
        t.submit(Choice::AutoPay);
        assert_eq!(t.game.commanders()[0].casts, 2);
    }
}

/// Rules 704.3, 903.9a: a commander that is exiled and comes back during one
/// resolution was never there when state-based actions were checked. If it
/// comes back later, its owner is asked, and a commander in the command zone
/// does not come back.
#[test]
fn a_commander_that_blinks() {
    let back = json!({"put_onto_battlefield": {"what": "last"}});
    let now = instant("Blink", &[a_creature()], json!([{"exile": {"target": 0}}, back]));
    let later = instant(
        "Blink",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"later": {
            "when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [back]
        }}]),
    );
    for (blink, answer) in [(now, None), (later.clone(), Some(true)), (later, Some(false))] {
        let mut t = game(vec![legend("Boss", 3, 3), blink])
            .commanders(A, &["Boss"])
            .hand(A, &["Blink"])
            .start();
        t.cast_commander(A, "Boss");
        t.resolve_all();
        t.cast(A, "Blink", &[t.target("Boss")]);
        t.resolve();
        assert_eq!(t.asked() == "command_zone", answer.is_some());
        match answer {
            Some(true) => t.yes(),
            Some(false) => t.no(),
            None => assert!(t.lives("Boss")),
        }
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!(t.lives("Boss"), answer != Some(true));
        assert_eq!(t.in_command(A, "Boss").is_some(), answer == Some(true));
    }
}

/// Rule 903.9a: a new move is a new question.
#[test]
fn a_commander_that_goes_from_graveyard_to_exile() {
    let bury = instant(
        "Bury",
        &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
        json!([{"exile": {"target": 0}}]),
    );
    let mut t = game(vec![legend("Boss", 3, 3), kill(), bury])
        .commanders(A, &["Boss"])
        .hand(B, &["Kill", "Bury"])
        .start();
    t.cast_commander(A, "Boss");
    t.resolve_all();
    t.cast(B, "Kill", &[t.target("Boss")]);
    t.resolve();
    t.no();
    let boss = Target::Object(t.game.player(A).graveyard[0]);
    t.cast(B, "Bury", &[boss]);
    t.resolve();
    assert!(matches!(t.kind(), DecisionKind::CommandZone { to: Zone::Exile, .. }));
    t.yes();
    assert!(t.in_command(A, "Boss").is_some());
}

/// Rules 120.3, 903.10a: combat damage of a commander counts after effects
/// changed it, also when infect turns it into poison.
#[test]
fn changed_commander_damage() {
    let fury = card(
        "Fury",
        json!({"types": ["enchantment"], "abilities": [
            {"change_damage": {"from": {"controller": "you"}, "to": "opponent", "times": 2}}
        ]}),
    );
    let boss = keywords(legend("Boss", 4, 4), &["haste", "infect", "lifelink"]);
    let mut t = game(vec![boss, fury])
        .commanders(A, &["Boss"])
        .field(A, &["Fury"])
        .start();
    t.cast_commander(A, "Boss");
    t.resolve_all();
    t.attack(&["Boss"]);
    t.to(Step::EndCombat);
    assert_eq!((t.life(A), t.life(B)), (28, 20));
    assert_eq!(t.game.player(B).poison(), 8);
    assert_eq!(t.game.commanders()[0].damage, [0, 8]);
}

/// Rule 903.10a: 21 damage has to come from one commander.
#[test]
fn damage_of_two_commanders_is_not_added() {
    let boss = |name| keywords(legend(name, 20, 20), &["haste"]);
    let mut t = game(vec![boss("Ada"), boss("Bob"), creature("Bear", 1, 1)])
        .commanders(A, &["Ada", "Bob"])
        .life(B, 60)
        .start();
    for name in ["Ada", "Bob"] {
        t.cast_commander(A, name);
        t.resolve_all();
    }
    t.attack(&["Ada", "Bob"]);
    t.to(Step::EndCombat);
    assert_eq!((t.game.result(), t.life(B)), (None, 20));
}

/// Rules 903.8, 903.9a: somebody else plays a commander from exile. Its owner
/// still decides about it, and pays no more for it later.
#[test]
fn playing_the_commander_of_another_player() {
    let rob = instant(
        "Rob",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"may_play": {"what": "last", "until": "end_of_your_next_turn"}}]),
    );
    let boss = with(legend("Boss", 3, 3), json!({"cost": "{1}"}));
    let mut t = game(vec![boss, rob, kill(), mana_rock("Rock", "{C}")])
        .commanders(A, &["Boss"])
        .field(A, &["Rock"; 9])
        .field(B, &["Rock"; 9])
        .hand(B, &["Rob"])
        .hand(A, &["Kill"])
        .start();
    t.cast_commander(A, "Boss");
    t.resolve_all();
    t.cast(B, "Rob", &[t.target("Boss")]);
    t.resolve();
    t.no();
    t.go_to_turn(2, Step::PrecombatMain);
    let boss = t.game.exile()[0];
    t.submit(Choice::Cast(boss));
    assert_eq!(
        *t.kind(),
        DecisionKind::PayMana {
            cost: "{1}".into(),
            life: 0
        }
    );
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!(t.now("Boss").controller, B);
    t.cast(A, "Kill", &[t.target("Boss")]);
    t.resolve();
    assert_eq!(t.player_to_act(), A);
    t.yes();
    t.go_to_turn(3, Step::PrecombatMain);
    let boss = t.in_command(A, "Boss").unwrap();
    t.submit(Choice::Cast(boss));
    assert_eq!(
        *t.kind(),
        DecisionKind::PayMana {
            cost: "{3}".into(),
            life: 0
        }
    );
}

/// Rule 903.9b: two commanders return at once, and each is asked about.
#[test]
fn several_commanders_return_to_hand() {
    let tide = instant("Tide", &[], json!([{"return_to_hand": {"each": {"type": "creature"}}}]));
    let boss = |name| keywords(legend(name, 3, 3), &["flash"]);
    let mut t = game(vec![boss("Ada"), boss("Bob"), creature("Bear", 2, 2), tide])
        .commanders(A, &["Ada"])
        .commanders(B, &["Bob"])
        .field(A, &["Bear"])
        .hand(A, &["Tide"])
        .start();
    t.cast_commander(A, "Ada");
    t.resolve_all();
    t.cast_commander(B, "Bob");
    t.resolve_all();
    t.cast(A, "Tide", &[]);
    t.resolve();
    assert_eq!(t.player_to_act(), A);
    t.yes();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("command_zone", B));
    assert!(t.lives("Ada") && t.lives("Bear"), "they all move together");
    t.no();
    assert!(t.in_command(A, "Ada").is_some() && t.holds(B, "Bob") && t.holds(A, "Bear"));
}

// ---- Combat ----

/// Rules 509.1b, 702.111b: two menace attackers. A creature that already
/// blocks one can only help against the other if it may block both.
#[test]
fn menace_twice_against_two_blockers() {
    let brute = |name| keywords(creature(name, 3, 3), &["menace"]);
    for (more, second) in [(0, false), (1, true)] {
        let mut t = game(vec![
            brute("Red"),
            brute("Blue"),
            guard("Guard", 1, 9, 1),
            guard("Wall", 1, 9, more),
        ])
        .field(A, &["Red", "Blue"])
        .field(B, &["Guard", "Wall"])
        .start();
        t.attack(&["Red", "Blue"]);
        t.go_to_blockers();
        let id = |t: &Table, n: &str| t.on_field(n);
        let c = Choice::Block {
            blocker: id(&t, "Guard"),
            attacker: id(&t, "Red"),
        };
        t.submit(c);
        assert_eq!(t.options().len(), 1, "the second blocker is required now");
        assert!(offers_block(&t, "Wall", "Red"));
        t.submit(t.options()[0].clone());
        if second {
            assert!(offers_block(&t, "Guard", "Blue") && offers_block(&t, "Wall", "Blue"));
            assert!(t.options().contains(&Choice::Done));
            let c = Choice::Block {
                blocker: id(&t, "Wall"),
                attacker: id(&t, "Blue"),
            };
            t.submit(c);
            assert!(!t.options().contains(&Choice::Done));
            assert!(offers_block(&t, "Guard", "Blue"));
            t.submit(t.options()[0].clone());
        } else if t.asked() == "declare_blockers" {
            assert_eq!(t.options(), [Choice::Done]);
        }
        t.to(Step::EndCombat);
        assert_eq!(t.life(B), if second { 20 } else { 17 });
    }
}

/// Rules 702.111b, 509.1b: a creature that may not block a menace attacker does
/// not count as the second blocker.
#[test]
fn menace_and_another_restriction() {
    let ghost = with(
        keywords(creature("Ghost", 3, 3), &["menace"]),
        json!({"abilities": [{"static": {"affects": "this", "gives": [
            {"blocked_only_by": {"color": "R"}}
        ]}}]}),
    );
    let red = |name| with(creature(name, 1, 1), json!({"colors": ["R"]}));
    for (field, may_block) in [(["Fox", "Bear"], false), (["Fox", "Imp"], true)] {
        let mut t = game(vec![ghost.clone(), red("Fox"), red("Imp"), creature("Bear", 2, 2)])
            .field(A, &["Ghost"])
            .field(B, &field)
            .start();
        t.attack(&["Ghost"]);
        t.until(|t| t.asked() == "declare_blockers" || t.game.step() == Step::EndCombat);
        assert_eq!(t.asked() == "declare_blockers", may_block);
    }
}

/// Rule 509.3a: "whenever this blocks" triggers once, however many creatures it blocks.
#[test]
fn blocking_two_creatures_is_one_block() {
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        guard("Guard", 1, 9, 1),
        watcher("Horn", json!({"blocks": "any"})),
        watcher("Drum", json!({"becomes_blocked": "any"})),
    ])
    .field(A, &["Bear", "Wolf", "Drum"])
    .field(B, &["Guard", "Horn"])
    .start();
    t.attack(&["Bear", "Wolf"]);
    t.block(&[("Guard", "Bear"), ("Guard", "Wolf")]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (22, 21));
}

/// Rule 702.19b: lethal damage counts what other attackers assign in the same
/// step, whichever of them was declared first.
#[test]
fn trample_counts_damage_of_other_attackers() {
    for order in [["Bear", "Ox"], ["Ox", "Bear"]] {
        let mut t = game(vec![
            creature("Bear", 4, 4),
            keywords(creature("Ox", 3, 3), &["trample"]),
            guard("Guard", 0, 4, 1),
        ])
        .field(A, &["Bear", "Ox"])
        .field(B, &["Guard"])
        .start();
        t.attack(&order);
        t.block(&[("Guard", "Bear"), ("Guard", "Ox")]);
        // The Bear alone deals four, so all of the Ox may trample over.
        t.until(|t| t.asked() == "assign_damage" || t.game.step() == Step::EndCombat);
        assert_eq!(t.asked(), "assign_damage", "{order:?}");
        assert_eq!(t.damage_choices(Target::Player(B)), [0, 1, 2, 3], "{order:?}");
        t.submit(Choice::Number(3));
        t.to(Step::EndCombat);
        assert_eq!(t.life(B), 17);
    }
}

/// Rule 702.19b: effects that change damage do not count for what is lethal.
#[test]
fn trample_ignores_damage_doubling() {
    let fury = card(
        "Fury",
        json!({"types": ["enchantment"], "abilities": [{"change_damage": {"to": "anything", "times": 2}}]}),
    );
    let mut t = game(vec![
        keywords(creature("Ox", 5, 5), &["trample"]),
        creature("Bear", 2, 3),
        fury,
    ])
    .field(A, &["Ox", "Fury"])
    .field(B, &["Bear"])
    .start();
    let bear = t.target("Bear");
    let ox = t.on_field("Ox");
    t.attack(&["Ox"]);
    t.block(&[("Bear", "Ox")]);
    t.go_to_damage_choice();
    assert_eq!(t.damage_choices(Target::Player(B)), [0, 1, 2]);
    t.submit(Choice::Number(2));
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 16);
    assert!(t.damage_by(ox).contains(&(bear, 6)));
}

/// Rule 510.1d: when one of two blocked attackers is gone, the blocker hits
/// the other with everything.
#[test]
fn one_of_two_blocked_attackers_dies() {
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        guard("Guard", 3, 9, 1),
        kill(),
    ])
    .field(A, &["Bear", "Wolf"])
    .field(B, &["Guard"])
    .hand(B, &["Kill"])
    .start();
    t.attack(&["Bear", "Wolf"]);
    t.block(&[("Guard", "Bear"), ("Guard", "Wolf")]);
    t.cast_and_resolve(B, "Kill", &[t.target("Bear")]);
    t.to(Step::EndCombat);
    assert!(!t.lives("Wolf"));
    assert_eq!((t.object("Guard").damage, t.life(B)), (3, 20));
}

/// Rules 508.1d, 802: a creature that must attack attacks the player who asks
/// nothing for it, or another one if its controller wants to pay.
#[test]
fn must_attack_with_one_free_opponent() {
    let bull = with(
        creature("Bull", 3, 3),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"rule": "must_attack"}]}}]}),
    );
    let toll = card(
        "Toll",
        json!({"types": ["enchantment"], "abilities": [{"attack_cost": {"cost": "{1}"}}]}),
    );
    for rocks in [0, 2] {
        let field = [vec!["Bull"], vec!["Rock"; rocks]].concat();
        let mut t = game(vec![bull.clone(), toll.clone(), mana_rock("Rock", "{C}")])
            .players(3)
            .field(A, &field)
            .field(B, &["Toll", "Toll"])
            .start();
        t.go_to_attackers();
        let attacker = t.on_field("Bull");
        let at = |p| Choice::Attack {
            attacker,
            defender: Target::Player(p),
        };
        assert!(!t.options().contains(&Choice::Done));
        assert!(t.options().contains(&at(C)));
        assert_eq!(t.options().contains(&at(B)), rocks == 2, "two tolls cost {{2}}");
        if rocks == 2 {
            t.submit(at(B));
            assert_eq!(
                *t.kind(),
                DecisionKind::PayMana {
                    cost: "{2}".into(),
                    life: 0
                }
            );
        }
    }
}

/// Rules 508.1h, 802: only the creatures that attack that player cost something.
#[test]
fn paying_for_one_of_two_attackers() {
    let toll = card(
        "Toll",
        json!({"types": ["enchantment"], "abilities": [{"attack_cost": {"cost": "{1}"}}]}),
    );
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        toll,
        mana_rock("Rock", "{C}"),
    ])
    .players(3)
    .field(A, &["Bear", "Wolf", "Rock", "Rock"])
    .field(B, &["Toll"])
    .start();
    t.go_to_attackers();
    for (name, p) in [("Bear", B), ("Wolf", C)] {
        let attacker = t.on_field(name);
        t.submit(Choice::Attack {
            attacker,
            defender: Target::Player(p),
        });
    }
    assert_eq!(
        *t.kind(),
        DecisionKind::PayMana {
            cost: "{1}".into(),
            life: 0
        }
    );
    t.submit(Choice::AutoPay);
    t.to(Step::EndCombat);
    assert_eq!((t.life(B), t.life(C)), (18, 17));
}

/// Rules 508.4d, 510.4: a creature that enters attacking after the first
/// combat damage step is unblocked and deals damage in the second.
#[test]
fn entering_attacking_between_the_damage_steps() {
    let imp = with(creature("Imp", 1, 1), json!({"token": true, "cost": null}));
    let captain = with(
        keywords(creature("Captain", 2, 2), &["first_strike"]),
        json!({"abilities": [trigger(
            json!({"deals_damage": {"source": "this", "to": "player", "combat_only": true}}),
            json!([{"create_token": {"token": "Imp", "tapped": true, "attacking": true}}]),
        )]}),
    );
    let mut t = game(vec![imp, captain, creature("Bear", 2, 2)])
        .field(A, &["Captain"])
        .field(B, &["Bear"])
        .start();
    t.attack(&["Captain"]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 17);
}

// ---- Damage, costs and state-based actions ----

/// Rule 701.19c: a permanent that can't be regenerated may have a shield, but
/// the shield is not used.
#[test]
fn destroyed_without_regeneration() {
    let mend = instant("Mend", &[a_creature()], json!([{"regenerate": {"target": 0}}]));
    let kill = |name: &str, effects: Json| instant(name, &[a_creature()], effects);
    let mut t = game(vec![
        creature("Bear", 2, 2),
        mend,
        kill("Kill", json!([{"destroy": {"target": 0}}])),
        kill(
            "Terror",
            json!([
                {"modify": {"what": {"target": 0}, "gives": [{"rule": "cant_be_regenerated"}]}},
                {"destroy": {"target": 0}}
            ]),
        ),
    ])
    .field(B, &["Bear"])
    .hand(A, &["Mend", "Mend", "Kill", "Terror"])
    .start();
    t.cast_and_resolve(A, "Mend", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Mend", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Kill", &[t.target("Bear")]);
    assert!(t.lives("Bear"));
    t.cast_and_resolve(A, "Terror", &[t.target("Bear")]);
    assert!(t.in_graveyard(B, "Bear"));
}

/// Rules 701.19a, 702.90c, 704.5: regeneration stops destruction by deathtouch
/// but takes no counters away, and it does not help against toughness 0.
#[test]
fn regeneration_and_infect() {
    let mend = instant("Mend", &[a_creature()], json!([{"regenerate": {"target": 0}}]));
    for (power, lives) in [(1, true), (3, false)] {
        let mut t = game(vec![
            keywords(creature("Viper", power, 4), &["infect", "deathtouch"]),
            creature("Bear", 3, 3),
            mend.clone(),
        ])
        .field(A, &["Viper"])
        .field(B, &["Bear"])
        .hand(B, &["Mend"])
        .start();
        t.attack(&["Viper"]);
        t.block(&[("Bear", "Viper")]);
        t.cast_and_resolve(B, "Mend", &[t.target("Bear")]);
        t.to(Step::EndCombat);
        assert_eq!(t.lives("Bear"), lives);
        if lives {
            assert_eq!(t.pt("Bear"), (2, 2));
            assert!(t.object("Bear").tapped);
        }
    }
}

/// Rule 702.164b: several toxic abilities add up, also equal ones.
#[test]
fn toxic_adds_up() {
    let tick = with(creature("Tick", 1, 1), json!({"keywords": [{"toxic": 1}]}));
    let brew = instant(
        "Brew",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_keyword": {"toxic": 1}}]}}]),
    );
    let mut t = game(vec![tick, brew])
        .field(A, &["Tick"])
        .hand(A, &["Brew", "Brew"])
        .start();
    t.cast_and_resolve(A, "Brew", &[t.target("Tick")]);
    t.cast_and_resolve(A, "Brew", &[t.target("Tick")]);
    t.attack(&["Tick"]);
    t.to(Step::EndCombat);
    assert_eq!((t.life(B), t.game.player(B).poison()), (19, 3));
}

/// Rules 601.2f, 118.9d: casting without paying the mana cost does not save
/// from what is added to it.
#[test]
fn free_spells_and_extra_costs() {
    let gift = instant(
        "Gift",
        &[],
        json!([{"cast": {"what": {"cards_in": {
            "zone": "hand", "who": "you", "filter": {"type": "sorcery"}
        }}, "free": true}}]),
    );
    let tax = card(
        "Tax",
        json!({"types": ["enchantment"], "abilities": [{"change_cost": {"spells": {"type": "sorcery"}, "by": 1}}]}),
    );
    let big = card(
        "Big",
        json!({"cost": "{7}", "types": ["sorcery"], "kicker": "{1}", "spell": {"effects": [
            {"if": {"is": "kicked", "then": [{"gain_life": {"amount": 5}}], "else": [{"gain_life": {"amount": 1}}]}}
        ]}}),
    );
    for (rocks, life) in [(0, 20), (1, 21), (2, 25)] {
        let mut t = game(vec![gift.clone(), tax.clone(), big.clone(), mana_rock("Rock", "{C}")])
            .field(A, &[vec!["Tax"], vec!["Rock"; rocks]].concat())
            .hand(A, &["Gift", "Big"])
            .start();
        t.cast(A, "Gift", &[]);
        t.resolve();
        assert_eq!(t.asked() == "may_cast", rocks > 0);
        // The first option casts, kicks and pays.
        while t.asked() != "priority" {
            t.submit(t.options()[0].clone());
        }
        t.resolve_all();
        assert_eq!(t.life(A), life, "{rocks} mana");
    }
}

/// Rule 603.12: "when you do" needs the thing to be done. Agreeing to
/// sacrifice a creature without having one is not enough.
#[test]
fn when_you_do_without_doing_it() {
    let altar = card(
        "Altar",
        json!({"types": ["sorcery"], "spell": {"effects": [{"may": {"do": [
            {"sacrifice": {"who": "you", "what": {"type": "creature"}}},
            {"when_you_do": {"effects": [{"damage": {"amount": 3, "to": "each_opponent"}}]}}
        ]}}]}}),
    );
    let mut t = game(vec![altar]).hand(A, &["Altar"]).start();
    t.cast(A, "Altar", &[]);
    t.resolve();
    if t.asked() == "may" {
        t.yes();
    }
    t.resolve_all();
    assert_eq!(t.life(B), 20);
}

/// Rules 704.3, 603.10a: state-based actions happen at the same time, so a
/// creature with lethal damage sees the legend rule put another one into the
/// graveyard.
#[test]
fn the_legend_rule_and_lethal_damage_together() {
    let ghoul = with(
        creature("Ghoul", 2, 2),
        json!({"abilities": [trigger(json!({"dies": "other"}), json!([{"gain_life": {"amount": 1}}]))]}),
    );
    let chaos = instant(
        "Chaos",
        &[a_creature(), a_creature()],
        json!([{"damage": {"amount": 2, "to": {"target": 0}}}, {"create_copy": {"of": {"target": 1}}}]),
    );
    let mut t = game(vec![ghoul, chaos, legend("Queen", 3, 3)])
        .field(A, &["Ghoul", "Queen"])
        .hand(A, &["Chaos"])
        .start();
    t.cast(A, "Chaos", &[t.target("Ghoul"), t.target("Queen")]);
    t.resolve();
    assert_eq!(t.asked(), "keep_legend");
    t.submit(t.options()[0].clone());
    t.resolve_all();
    assert!(!t.lives("Ghoul"));
    assert_eq!(t.life(A), 21);
}
