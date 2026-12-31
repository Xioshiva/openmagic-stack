//! What it costs to attack and to block, how many creatures can, extra turns
//! that are different, and spells that cost something on top.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn enchantment(name: &str, ability: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": [ability]}))
}
fn rule(name: &str, who: &str, r: Json) -> Json {
    enchantment(name, json!({"rules_for": {"who": who, "rules": [r]}}))
}
fn payment(t: &Table) -> Option<&str> {
    match t.kind() {
        DecisionKind::PayMana { cost, .. } => Some(cost),
        _ => None,
    }
}
fn at(t: &Table, name: &str, p: PlayerId) -> Choice {
    Choice::Attack {
        attacker: t.on_field(name),
        defender: Target::Player(p),
    }
}

/// Rule 508.1h: how much it is can depend on the game, and is settled when
/// the attackers are declared.
#[test]
fn a_toll_for_each_enchantment() {
    let sphere = enchantment(
        "Sphere",
        json!({"attack_cost": {"cost": "{1}", "times": {"count": {"all": [{"type": "enchantment"}, {"controller": "you"}]}}, "planeswalkers": true}}),
    );
    let mut t = game(vec![
        sphere,
        enchantment("Charm", json!({"rules_for": {"rules": ["no_max_hand_size"]}})),
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        mana_rock("Rock", "{C}"),
    ])
    .field(A, &["Bear", "Wolf", "Rock", "Rock", "Rock"])
    .field(B, &["Sphere", "Charm"])
    .start();
    t.go_to_attackers();
    t.submit(at(&t, "Wolf", B));
    // Two for one creature, and a second one is too much.
    assert_eq!(payment(&t), Some("{2}"));
    t.submit(Choice::AutoPay);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 17);
}

/// Rules 118.3, 508.1h: life and sacrifices are paid too, and a creature that
/// attacks can't be tapped for mana.
#[test]
fn tolls_that_are_not_mana() {
    let blood = |cost: Json| {
        with(
            creature("Beast", 5, 5),
            json!({"abilities": [{"static": {"affects": "this", "gives": [{"combat": {"attack_cost": {"cost": cost}}}]}}]}),
        )
    };
    let mut t = game(vec![blood(json!([{"pay_life": 3}]))])
        .field(A, &["Beast"])
        .life(A, 5)
        .start();
    t.attack(&["Beast"]);
    t.to(Step::EndCombat);
    assert_eq!((t.life(A), t.life(B)), (2, 15));
    // With less life it can't attack.
    t.go_to_turn(3, Step::EndCombat);
    assert_eq!((t.life(A), t.life(B)), (2, 15));

    let land = card("Field", json!({"types": ["land"]}));
    let mut t = game(vec![blood(json!([{"sacrifice": {"what": {"type": "land"}}}])), land])
        .field(A, &["Beast", "Field", "Field"])
        .start();
    t.attack(&["Beast"]);
    let picked = t.options()[0].clone();
    assert!(matches!(picked, Choice::Object(_)));
    t.submit(picked);
    t.to(Step::EndCombat);
    assert_eq!((t.all_on_field("Field").len(), t.life(B)), (1, 15));

    let elf = with(
        creature("Elf", 1, 1),
        json!({"abilities": [{"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{G}"]}}]}}}]}),
    );
    let mut t = game(vec![elf, enchantment("Toll", json!({"attack_cost": {"cost": "{1}"}}))])
        .field(A, &["Elf", "Elf"])
        .field(B, &["Toll"])
        .start();
    t.go_to_attackers();
    let elves = t.all_on_field("Elf");
    t.submit(Choice::Attack {
        attacker: elves[0],
        defender: Target::Player(B),
    });
    if *t.kind() == DecisionKind::DeclareAttackers {
        assert_eq!(t.options(), [Choice::Done], "nobody is left to pay for the second");
        t.submit(Choice::Done);
    }
    t.submit(Choice::AutoPay);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 19);
    assert!(t.game.object(elves[1]).unwrap().tapped);
}

/// Rule 509.1d: the defending player pays for blockers, once for each.
#[test]
fn paying_to_block() {
    let heat = rule("Heat", "each_player", json!({"block_cost": {"cost": "{1}"}}));
    let mut t = game(vec![
        heat,
        creature("Bear", 2, 2),
        creature("Wall", 0, 4),
        creature("Post", 0, 5),
        mana_rock("Rock", "{C}"),
    ])
    .field(A, &["Bear", "Heat"])
    .field(B, &["Wall", "Post", "Rock"])
    .start();
    t.attack(&["Bear"]);
    t.go_to_blockers();
    let attacker = t.on_field("Bear");
    let blocker = t.on_field("Wall");
    t.submit(Choice::Block { blocker, attacker });
    // There is no mana for the second one.
    assert_eq!((t.player_to_act(), payment(&t)), (B, Some("{1}")));
    t.submit(Choice::AutoPay);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 20);
}

/// Rule 509.1d: a cost for blocking certain creatures only.
#[test]
fn paying_to_block_one_of_them() {
    let ghost = with(
        creature("Ghost", 1, 1),
        json!({"abilities": [{"static": {"affects": {"type": "creature"}, "gives": [{"combat": {"block_cost": {"cost": "{3}", "what": "this"}}}]}}]}),
    );
    let mut t = game(vec![ghost, creature("Bear", 2, 2), creature("Wall", 0, 4)])
        .field(A, &["Bear", "Ghost"])
        .field(B, &["Wall"])
        .start();
    t.attack(&["Bear", "Ghost"]);
    t.go_to_blockers();
    let (blocker, attacker) = (t.on_field("Wall"), t.on_field("Bear"));
    assert_eq!(t.options(), [Choice::Done, Choice::Block { blocker, attacker }]);
}

/// Rule 508.1c: no more than one creature can attack.
#[test]
fn limits_for_attackers() {
    let cards = |limit: Json| vec![limit, creature("Bear", 2, 2), creature("Wolf", 3, 3)];
    let one = rule("Bridge", "each_player", json!({"attacks_with_at_most": 1}));
    let mut t = game(cards(one))
        .players(3)
        .field(A, &["Bear", "Wolf"])
        .field(B, &["Bridge"])
        .start();
    t.go_to_attackers();
    t.submit(at(&t, "Bear", C));
    t.to(Step::EndCombat);
    assert_eq!((t.life(B), t.life(C)), (20, 18));
    // Only those who attack this player are counted.
    let narrow = rule("Pass", "you", json!({"max_attackers": 1}));
    let mut t = game(cards(narrow))
        .players(3)
        .field(A, &["Bear", "Wolf"])
        .field(B, &["Pass"])
        .start();
    t.go_to_attackers();
    t.submit(at(&t, "Bear", B));
    assert_eq!(t.options(), [Choice::Done, at(&t, "Wolf", C)]);
    t.submit(at(&t, "Wolf", C));
    t.to(Step::EndCombat);
    assert_eq!((t.life(B), t.life(C)), (18, 17));
}

/// Rule 509.1b: no more than one creature can block.
#[test]
fn limits_for_blockers() {
    let quiet = rule("Quiet", "each_player", json!({"blocks_in_all": 1}));
    let mut t = game(vec![
        quiet,
        creature("Bear", 2, 2),
        creature("Wall", 0, 4),
        creature("Post", 0, 5),
    ])
    .field(A, &["Bear", "Quiet"])
    .field(B, &["Wall", "Post"])
    .start();
    t.attack(&["Bear"]);
    t.go_to_blockers();
    let (blocker, attacker) = (t.on_field("Wall"), t.on_field("Bear"));
    t.submit(Choice::Block { blocker, attacker });
    assert_ne!(*t.kind(), DecisionKind::DeclareBlockers);
}

/// What attacks or blocks next, by name, and whether this may be all.
fn offered(t: &Table) -> (Vec<String>, bool) {
    let name = |c: &Choice| match c {
        Choice::Attack { attacker: id, .. } | Choice::Block { blocker: id, .. } => Some(t.game.name(*id).to_string()),
        _ => None,
    };
    let mut all: Vec<String> = t.options().iter().filter_map(name).collect();
    all.sort();
    (all, t.options().contains(&Choice::Done))
}
fn has_to(name: &str, what: &str) -> Json {
    let gives = json!([{ "rule": what }]);
    with(
        creature(name, 2, 2),
        json!({"abilities": [{"static": {"affects": "this", "gives": gives}}]}),
    )
}

/// Rule 508.1d: requirements are counted for what the restrictions leave possible, so a
/// creature that doesn't have to attack can't take the only place.
#[test]
fn limits_and_creatures_that_have_to_attack() {
    let limits = [
        rule("Limit", "each_player", json!({"attacks_with_at_most": 1})),
        rule("Limit", "you", json!({"max_attackers": 1})),
    ];
    for limit in limits {
        let mut t = game(vec![
            limit,
            has_to("Boar", "must_attack"),
            has_to("Ram", "must_attack"),
            creature("Bear", 2, 2),
        ])
        .field(A, &["Bear", "Boar", "Ram"])
        .field(B, &["Limit"])
        .start();
        t.go_to_attackers();
        assert_eq!(offered(&t), (vec!["Boar".into(), "Ram".into()], false));
        t.submit(at(&t, "Ram", B));
        assert_ne!(*t.kind(), DecisionKind::DeclareAttackers);
        t.to(Step::EndCombat);
        assert_eq!(t.life(B), 18);
    }
}

/// The same with one place at each of two players.
#[test]
fn a_place_at_every_player() {
    let narrow = rule("Pass", "each_player", json!({"max_attackers": 1}));
    let mut t = game(vec![
        narrow,
        has_to("Boar", "must_attack"),
        has_to("Ram", "must_attack"),
        creature("Bear", 2, 2),
    ])
    .players(3)
    .field(A, &["Bear", "Boar", "Ram"])
    .field(B, &["Pass"])
    .start();
    t.go_to_attackers();
    t.submit(at(&t, "Boar", C));
    assert_eq!(t.options(), [at(&t, "Ram", B)]);
    t.submit(at(&t, "Ram", B));
    t.to(Step::EndCombat);
    assert_eq!((t.life(B), t.life(C)), (18, 18));
}

/// Rule 509.1c, the same for blockers.
#[test]
fn limits_and_creatures_that_have_to_block() {
    let quiet = rule("Quiet", "each_player", json!({"blocks_with_at_most": 1}));
    let mut t = game(vec![
        quiet,
        creature("Ox", 1, 9),
        has_to("Guard", "must_block"),
        has_to("Post", "must_block"),
        creature("Wall", 0, 4),
    ])
    .field(A, &["Ox", "Quiet"])
    .field(B, &["Guard", "Post", "Wall"])
    .start();
    t.attack(&["Ox"]);
    t.go_to_blockers();
    assert_eq!(offered(&t), (vec!["Guard".into(), "Post".into()], false));
    let (blocker, attacker) = (t.on_field("Post"), t.on_field("Ox"));
    t.submit(Choice::Block { blocker, attacker });
    assert_ne!(*t.kind(), DecisionKind::DeclareBlockers);
}

/// Rules 509.1a and 702.111b: whoever can only pay for one blocker can't block a creature
/// with menace, and with mana for both of them they pay for both.
#[test]
fn paying_for_two_blockers() {
    let heat = rule("Heat", "each_player", json!({"block_cost": {"cost": "{1}"}}));
    let table = |rocks: usize| {
        let mut field = vec!["Wall", "Post"];
        field.resize(2 + rocks, "Rock");
        let mut t = game(vec![
            heat.clone(),
            keywords(creature("Brute", 2, 9), &["menace"]),
            creature("Wall", 0, 4),
            creature("Post", 0, 5),
            mana_rock("Rock", "{C}"),
        ])
        .field(A, &["Brute", "Heat"])
        .field(B, &field)
        .start();
        t.attack(&["Brute"]);
        t
    };
    let mut t = table(1);
    t.to(Step::EndCombat);
    assert!(t.log.iter().all(|e| !matches!(e, Event::Blocked { .. })));
    assert_eq!(t.life(B), 18);

    let mut t = table(2);
    t.go_to_blockers();
    let attacker = t.on_field("Brute");
    for (blocker, may_stop) in [("Wall", true), ("Post", false)] {
        assert_eq!(offered(&t).1, may_stop);
        let blocker = t.on_field(blocker);
        t.submit(Choice::Block { blocker, attacker });
    }
    assert_eq!(payment(&t), Some("{2}"));
    t.submit(Choice::AutoPay);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 20);
}

/// Rule 509.1c: nobody has to pay for a second blocker so that another creature can do what
/// it has to.
#[test]
fn a_requirement_that_somebody_else_pays_for() {
    let slow = with(
        creature("Slow", 0, 4),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"combat": {"block_cost": {"cost": "{1}"}}}]}}]}),
    );
    let mut t = game(vec![
        slow,
        keywords(creature("Brute", 2, 9), &["menace"]),
        has_to("Guard", "must_block"),
        mana_rock("Rock", "{C}"),
    ])
    .field(A, &["Brute"])
    .field(B, &["Guard", "Slow", "Rock"])
    .start();
    t.attack(&["Brute"]);
    t.go_to_blockers();
    assert_eq!(offered(&t), (vec!["Guard".into(), "Slow".into()], true));
}

/// Rule 506.4: what is removed from combat deals and is dealt no combat damage.
#[test]
fn removed_from_combat() {
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Wall", 0, 1),
        instant(
            "Retreat",
            &[a_creature()],
            json!([{"remove_from_combat": {"target": 0}}, {"untap": {"target": 0}}]),
        ),
    ])
    .field(A, &["Bear"])
    .field(B, &["Wall"])
    .hand(A, &["Retreat"])
    .start();
    t.attack(&["Bear"]);
    t.until(|t| t.game.step() == Step::DeclareAttackers && t.has_priority());
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Retreat", &[bear]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 20);
    assert!(!t.object("Bear").tapped);

    // A blocker that is gone leaves the attacker blocked (rule 509.1h).
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Wall", 0, 1),
        instant(
            "Retreat",
            &[a_creature()],
            json!([{"remove_from_combat": {"target": 0}}]),
        ),
    ])
    .field(A, &["Bear"])
    .field(B, &["Wall"])
    .hand(B, &["Retreat"])
    .start();
    t.attack(&["Bear"]);
    t.block(&[("Wall", "Bear")]);
    let wall = t.target("Wall");
    t.cast_and_resolve(B, "Retreat", &[wall]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 20);
    assert!(t.lives("Wall"));
}

/// Rule 500.7: what an extra turn is like, and who loses at its end.
#[test]
fn an_extra_turn_with_a_price() {
    let fortune = instant(
        "Fortune",
        &[],
        json!([{"extra_turn_with": {"begins": [
            {"skip_step": {"who": "you", "step": "untap"}},
            {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"lose_game": "you"}]}}
        ]}}]),
    );
    let mut t = game(vec![fortune, mana_rock("Rock", "{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Fortune"])
        .start();
    let rock = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::TapForMana { .. }))
        .cloned();
    t.submit(rock.unwrap());
    t.cast_and_resolve(A, "Fortune", &[]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.game.active_player(), A);
    assert!(t.object("Rock").tapped, "its untap step is skipped");
    assert!(t.game.result().is_none());
    t.until(|t| t.game.result().is_some());
    assert_eq!((t.game.turn(), t.game.step()), (2, Step::End));
}

/// "If an opponent would begin an extra turn, that player skips that turn
/// instead." What belongs to the turn doesn't happen either.
#[test]
fn skipped_extra_turns() {
    let more = instant("More", &[], json!([{"extra_turn": "you"}]));
    let hold = rule("Hold", "each_opponent", json!("skips_extra_turns"));
    for (field, active) in [(&["Hold"] as &[&str], B), (&[], A)] {
        let mut t = game(vec![more.clone(), hold.clone()])
            .field(B, field)
            .hand(A, &["More"])
            .start();
        t.cast_and_resolve(A, "More", &[]);
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!(t.game.active_player(), active);
    }
}

/// "As long as it's an extra turn": only such a turn counts.
#[test]
fn during_extra_turns() {
    let sage = with(
        creature("Sage", 4, 4),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"rule": "cant_attack"}], "if": "extra_turn"}}]}),
    );
    let more = instant("More", &[], json!([{"extra_turn": "you"}]));
    let mut t = game(vec![sage, more]).field(A, &["Sage"]).hand(A, &["More"]).start();
    t.cast_and_resolve(A, "More", &[]);
    t.attack(&["Sage"]);
    t.go_to_turn(2, Step::PostcombatMain);
    assert_eq!((t.game.active_player(), t.life(B)), (A, 16));
    t.go_to_turn(4, Step::BeginCombat);
    t.attack(&["Sage"]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 12);
}

/// Rule 614.1c, 614.12: a creature that isn't cast is exiled instead, and a
/// token goes nowhere.
#[test]
fn exiled_unless_cast() {
    let priest = rule(
        "Priest",
        "each_player",
        json!({"exiled_unless_cast": {"all": [{"type": "creature"}, {"not": "token"}]}}),
    );
    let raise = instant(
        "Raise",
        &[json!({"card_in": {"zone": "graveyard", "filter": {"type": "creature"}}})],
        json!([{"put_onto_battlefield": {"what": {"target": 0}}}, {"create_token": {"token": "Imp"}}]),
    );
    let bear = with(creature("Bear", 2, 2), json!({"cost": "{0}"}));
    let imp = with(creature("Imp", 1, 1), json!({"token": true}));
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![priest, raise, bear, imp, kill])
        .field(B, &["Priest"])
        .hand(A, &["Bear", "Raise", "Kill"])
        .start();
    t.cast_and_resolve(A, "Bear", &[]);
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Kill", &[bear]);
    let id = t
        .game
        .player(A)
        .graveyard
        .iter()
        .copied()
        .find(|id| t.game.name(*id) == "Bear")
        .unwrap();
    t.cast_and_resolve(A, "Raise", &[Target::Object(id)]);
    assert!(t.in_exile("Bear") && !t.lives("Bear"));
    assert!(t.lives("Imp"));
}

/// Mill twice as many cards, and then some.
#[test]
fn milling_more() {
    let double = rule("Double", "each_opponent", json!({"change_mill": {"times": 2}}));
    let four = rule("Four", "each_opponent", json!({"change_mill": {"plus": 4}}));
    let mill = instant("Mill", &[], json!([{"mill": {"count": 3, "who": "each_player"}}]));
    let mut t = game(vec![double, four, mill])
        .field(A, &["Double"])
        .hand(A, &["Mill", "Mill"])
        .library_size(A, 30)
        .library_size(B, 30)
        .start();
    t.cast_and_resolve(A, "Mill", &[]);
    assert_eq!(t.game.player(B).graveyard.len(), 6);
    assert_eq!(t.game.player(A).graveyard.len(), 4, "three cards and the spell");
}

/// Rule 701.34: proliferate twice instead; "this way" is about both.
#[test]
fn proliferating_twice() {
    let twice = rule("Twice", "you", json!("proliferates_twice"));
    let grow = instant(
        "Grow",
        &[],
        json!(["proliferate", {"put_counters": {"on": "last", "kind": "charge"}}]),
    );
    let bear = with(
        creature("Bear", 2, 2),
        json!({"abilities": [{"as_enters": [{"enter": {"counters": [["+1/+1", 1]]}}]}]}),
    );
    let mut t = game(vec![twice, grow, bear, creature("Wolf", 3, 3)])
        .field(A, &["Twice", "Bear", "Wolf"])
        .hand(A, &["Grow"])
        .start();
    let bear = t.on_field("Bear");
    let before = t.pt("Bear").0;
    t.cast(A, "Grow", &[]);
    t.resolve();
    while !t.has_priority() {
        let pick = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::Target(Target::Object(o)) | Choice::Object(o) if *o == bear))
            .cloned();
        t.submit(pick.unwrap_or(Choice::Done));
    }
    assert_eq!(t.pt("Bear").0, before + if before == 2 { 0 } else { 2 });
    assert_eq!(t.object("Wolf").counters.len(), 0);
}

/// Rules 120.4a, 120.10: excess damage is dealt to somebody else instead.
#[test]
fn excess_damage_goes_on() {
    let spill = instant(
        "Spill",
        &[a_creature()],
        json!([{"damage": {"amount": 5, "to": {"target": 0}, "excess": {"controller_of": "that"}}}]),
    );
    let mut t = game(vec![spill, creature("Bear", 2, 2), creature("Giant", 6, 6)])
        .field(B, &["Bear", "Giant"])
        .hand(A, &["Spill", "Spill"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Spill", &[bear]);
    assert_eq!((t.lives("Bear"), t.life(B)), (false, 17));
    let giant = t.target("Giant");
    t.cast_and_resolve(A, "Spill", &[giant]);
    assert_eq!((t.object("Giant").damage, t.life(B)), (5, 17));
}

/// Rule 707: a copy only until end of turn.
#[test]
fn a_copy_for_a_turn() {
    let mirror = card(
        "Mirror",
        json!({"types": ["artifact"], "cost": "{0}", "abilities": [
            {"enters_as_copy": {"of": {"type": "creature"}, "until": "end_of_turn", "except": [{"add_keyword": "haste"}]}}
        ]}),
    );
    let mut t = game(vec![mirror, creature("Bear", 2, 2)])
        .field(B, &["Bear"])
        .hand(A, &["Mirror"])
        .start();
    t.cast(A, "Mirror", &[]);
    t.resolve();
    if *t.kind() != DecisionKind::Priority {
        let pick = t
            .options()
            .iter()
            .find(|c| !matches!(c, Choice::Done | Choice::No))
            .cloned();
        t.submit(pick.unwrap());
    }
    assert_eq!(t.all_on_field("Bear").len(), 2);
    let copy = t
        .all_on_field("Bear")
        .into_iter()
        .find(|id| t.game.object(*id).unwrap().owner == A)
        .unwrap();
    t.go_to_attackers();
    t.submit(Choice::Attack {
        attacker: copy,
        defender: Target::Player(B),
    });
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.life(B), 18);
    assert!(t.lives("Mirror") && !t.now("Mirror").is_creature());
}

/// Something is exiled with a counter instead of going to a graveyard.
#[test]
fn exiled_with_a_counter() {
    let walker = with(
        creature("Walker", 3, 2),
        json!({"abilities": [
            {"instead_of_graveyard": {"what": {"all": [{"not": "token"}, {"owner": "opponent"}]}, "counters": {"void": 1}}}
        ]}),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![walker, kill, creature("Bear", 2, 2)])
        .field(A, &["Walker"])
        .field(B, &["Bear"])
        .hand(A, &["Kill"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Kill", &[bear]);
    assert!(t.in_exile("Bear") && t.in_graveyard(A, "Kill"));
    let bear = t.game.object(t.game.exile()[0]).unwrap();
    assert_eq!(bear.counters.get("void"), Some(&1));
}

/// Rules 118.7, 601.2f: something to pay on top of the mana, only if the spell
/// has that target.
#[test]
fn costs_on_top() {
    let dragon = with(
        creature("Dragon", 5, 4),
        json!({"abilities": [{"change_cost": {"spells": "any", "who": "opponent", "targets": "this", "plus": [{"pay_life": 3}]}}]}),
    );
    let bolt = instant(
        "Bolt",
        &[a_creature()],
        json!([{"damage": {"amount": 2, "to": {"target": 0}}}]),
    );
    let cards = || vec![dragon.clone(), bolt.clone(), creature("Bear", 2, 2)];
    let mut t = game(cards())
        .field(B, &["Dragon", "Bear"])
        .hand(A, &["Bolt", "Bolt"])
        .start();
    let dragon = t.target("Dragon");
    t.cast_and_resolve(A, "Bolt", &[dragon]);
    assert_eq!((t.life(A), t.object("Dragon").damage), (17, 2));
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Bolt", &[bear]);
    assert_eq!((t.life(A), t.lives("Bear")), (17, false));
    // Without the life the Dragon is no possible target.
    let mut t = game(cards())
        .field(B, &["Dragon"])
        .hand(A, &["Bolt"])
        .life(A, 2)
        .start();
    assert!(!t.castable("Bolt"));
    t.pass();
}

/// The same for abilities and for each of something.
#[test]
fn costs_on_top_for_abilities() {
    let drought = enchantment(
        "Drought",
        json!({"change_cost": {"abilities": "any", "who": "any", "plus": [{"sacrifice": {"what": {"type": "land"}}}]}}),
    );
    let pinger = card(
        "Pinger",
        json!({"types": ["artifact"], "abilities": [{"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [{"lose_life": {"who": "each_opponent", "amount": 1}}]}}}]}),
    );
    let mut t = game(vec![drought, pinger, card("Field", json!({"types": ["land"]}))])
        .field(A, &["Pinger", "Field"])
        .field(B, &["Drought"])
        .start();
    t.activate(A, "Pinger", &[]);
    t.whatever();
    t.resolve();
    assert_eq!((t.life(B), t.all_on_field("Field").len()), (19, 0));
    assert!(t.activations("Pinger").is_empty());
}
