//! What it costs to attack and to block (rules 508.1h, 509.1d) together with
//! creatures that have to, several tolls at once and creatures that pay for themselves.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn enchantment(name: &str, ability: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": [ability]}))
}
/// "Creatures can't attack you unless their controller pays this for each."
fn toll(name: &str, cost: &str) -> Json {
    enchantment(name, json!({"attack_cost": {"cost": cost}}))
}
/// "This can't attack unless you" do this.
fn price(c: Json, cost: Json) -> Json {
    given(c, json!({"combat": {"attack_cost": {"cost": cost}}}))
}
/// "Creatures can't block unless their controller pays this for each."
fn heat(cost: &str) -> Json {
    enchantment(
        "Heat",
        json!({"rules_for": {"who": "each_player", "rules": [{"block_cost": {"cost": cost}}]}}),
    )
}
fn given(c: Json, gives: Json) -> Json {
    with(
        c,
        json!({"abilities": [{"static": {"affects": "this", "gives": [gives]}}]}),
    )
}
/// A creature with "{T}: Add {C}."
fn elf(more: Json) -> Json {
    let mana = json!({"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{C}"]}}]}}});
    let mut elf = with(creature("Elf", 1, 1), more);
    match elf.get_mut("abilities").and_then(|a| a.as_array_mut()) {
        Some(all) => all.push(mana),
        None => elf["abilities"] = json!([mana]),
    }
    elf
}
fn attack(t: &Table, name: &str, p: PlayerId) -> Choice {
    Choice::Attack {
        attacker: t.on_field(name),
        defender: Target::Player(p),
    }
}
fn block(t: &Table, blocker: &str, attacker: &str) -> Choice {
    Choice::Block {
        blocker: t.on_field(blocker),
        attacker: t.on_field(attacker),
    }
}
fn payment(t: &Table) -> Option<&str> {
    match t.kind() {
        DecisionKind::PayMana { cost, .. } => Some(cost),
        _ => None,
    }
}
fn attacks(t: &Table) -> usize {
    t.game.combat().map_or(0, |c| c.attackers.len())
}

/// Rule 508.1d: nobody has to pay so that a creature attacks that must attack.
#[test]
fn it_must_attack_but_not_pay() {
    let bull = given(creature("Bull", 2, 2), json!({"rule": "must_attack"}));
    let mut t = game(vec![bull.clone(), toll("Toll", "{2}"), mana_rock("Rock", "{C}{C}")])
        .field(A, &["Bull", "Rock"])
        .field(B, &["Toll"])
        .start();
    t.go_to_attackers();
    assert!(t.options().contains(&Choice::Done));
    assert!(t.options().contains(&attack(&t, "Bull", B)));
    // Nor for its own price.
    let mut own = price(creature("Bull", 2, 2), json!("{2}"));
    own["abilities"]
        .as_array_mut()
        .unwrap()
        .push(bull["abilities"][0].clone());
    let mut t = game(vec![own, mana_rock("Rock", "{C}{C}")])
        .field(A, &["Bull", "Rock"])
        .start();
    t.go_to_attackers();
    assert!(t.options().contains(&Choice::Done));
}

/// Rule 701.15b: a goaded creature attacks somebody else if it can do that for free.
/// Whoever wants a toll isn't enough of a reason to stay at home.
#[test]
fn goaded_with_a_free_way() {
    let start = |field: &[&str]| {
        let goad = instant(
            "Goad",
            &[json!({"permanent": "any"})],
            json!([{"modify": {"what": {"target": 0}, "gives": [{"combat": "goaded"}], "until": "your_next_turn"}}]),
        );
        let mut t = game(vec![
            goad,
            creature("Bear", 2, 2),
            toll("Toll", "{1}"),
            mana_rock("Rock", "{C}"),
        ])
        .players(3)
        .field(A, &["Bear", "Rock"])
        .field(C, field)
        .hand(B, &["Goad"])
        .start();
        let bear = t.target("Bear");
        t.cast_and_resolve(B, "Goad", &[bear]);
        t.go_to_attackers();
        let (b, c) = (attack(&t, "Bear", B), attack(&t, "Bear", C));
        let all = t.options();
        (all.contains(&Choice::Done), all.contains(&b), all.contains(&c))
    };
    assert_eq!(start(&[]), (false, false, true));
    // C can only be attacked for {1}, so it may stay, and may attack B instead:
    // it still attacks if able.
    assert_eq!(start(&["Toll"]), (false, true, true));
}

/// Rule 509.1c: nobody has to pay to block a creature that must be blocked.
#[test]
fn lured_but_not_for_money() {
    let lure = given(creature("Lure", 2, 2), json!({"combat": {"lures": "any"}}));
    for (field, free) in [(&["Lure", "Heat"] as &[&str], true), (&["Lure"], false)] {
        let mut t = game(vec![
            lure.clone(),
            heat("{1}"),
            creature("Wall", 0, 4),
            mana_rock("Rock", "{C}"),
        ])
        .field(A, field)
        .field(B, &["Wall", "Rock"])
        .start();
        t.attack(&["Lure"]);
        t.go_to_blockers();
        assert_eq!(t.options().contains(&Choice::Done), free);
        assert!(t.options().contains(&block(&t, "Wall", "Lure")));
    }
}

/// Rule 508.1h: all of them together, for each creature.
#[test]
fn several_tolls() {
    let start = |rocks: usize| {
        let mut t = game(vec![
            toll("Toll", "{2}"),
            toll("Gate", "{1}"),
            price(creature("Bear", 2, 2), json!([{"mana": "{1}"}, {"pay_life": 2}])),
            creature("Wolf", 3, 3),
            mana_rock("Rock", "{C}"),
        ])
        .field(A, &[&["Bear", "Wolf"] as &[&str], &["Rock"; 9][..rocks]].concat())
        .field(B, &["Toll", "Gate"])
        .start();
        t.go_to_attackers();
        t
    };
    let mut t = start(7);
    t.submit(attack(&t, "Bear", B));
    t.submit(attack(&t, "Wolf", B));
    // The attackers are declared before anything is paid.
    assert_eq!(payment(&t), Some("{7}"));
    t.submit(Choice::AutoPay);
    t.to(Step::EndCombat);
    assert_eq!((t.life(A), t.life(B)), (18, 15));
    let t = start(3);
    assert_eq!(t.options(), [Choice::Done, attack(&t, "Wolf", B)]);
}

/// Rules 508.1f, 508.1i: an attacking creature that isn't tapped can still make
/// mana for its own toll.
#[test]
fn a_vigilant_creature_pays_for_itself() {
    for (more, possible) in [(json!({"keywords": ["vigilance"]}), true), (json!({}), false)] {
        let mut t = game(vec![elf(more), toll("Toll", "{1}")])
            .field(A, &["Elf"])
            .field(B, &["Toll"])
            .start();
        t.until(|t| *t.kind() == DecisionKind::DeclareAttackers || t.game.step() > Step::DeclareAttackers);
        let can = *t.kind() == DecisionKind::DeclareAttackers && t.options().contains(&attack(&t, "Elf", B));
        assert_eq!(can, possible);
        if possible {
            t.submit(attack(&t, "Elf", B));
            t.submit(Choice::AutoPay);
            t.to(Step::EndCombat);
            assert!(t.object("Elf").tapped);
            assert_eq!(t.life(B), 19);
        }
    }
}

/// Rule 509.1e: the same for a blocker, which doesn't tap to block.
#[test]
fn a_blocker_pays_for_itself() {
    let mut t = game(vec![elf(json!({})), heat("{1}"), creature("Bear", 2, 2)])
        .field(A, &["Bear", "Heat"])
        .field(B, &["Elf"])
        .start();
    t.attack(&["Bear"]);
    t.go_to_blockers();
    t.submit(block(&t, "Elf", "Bear"));
    t.submit(Choice::AutoPay);
    t.to(Step::EndCombat);
    assert_eq!((t.life(B), t.lives("Elf")), (20, false));
}

/// Rule 508.1k: whoever is sacrificed for it doesn't become an attacking creature.
#[test]
fn sacrificed_for_its_own_attack() {
    let wild = json!([{"sacrifice": {"what": {"type": "creature"}}}]);
    let mut beast = price(creature("Beast", 5, 5), wild);
    let gain = trigger(json!({"attacks": "this"}), json!([{"gain_life": {"amount": 1}}]));
    beast["abilities"].as_array_mut().unwrap().push(gain);
    let start = |field: &[&str]| {
        let mut t = game(vec![beast.clone(), creature("Bear", 2, 2)])
            .field(A, field)
            .start();
        t.go_to_attackers();
        t.submit(attack(&t, "Beast", B));
        t
    };
    let mut t = start(&["Beast"]);
    while t.game.step() == Step::DeclareAttackers && !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    assert!(!t.lives("Beast"));
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(A), t.life(B)), (20, 20));
    let mut t = start(&["Beast", "Bear"]);
    t.submit(Choice::Done);
    crate::picking::choose(&mut t, "Bear");
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(A), t.life(B)), (21, 15));
}

/// Rule 508.1k with several attackers: one that attacked already is the price for
/// the next one.
#[test]
fn one_attacker_for_another() {
    let wild = json!([{"sacrifice": {"what": {"all": [{"type": "creature"}, "other"]}}}]);
    let beast = price(creature("Beast", 5, 5), wild);
    let mut t = game(vec![beast, creature("Bear", 2, 2)])
        .field(A, &["Beast", "Bear"])
        .start();
    t.go_to_attackers();
    t.submit(attack(&t, "Bear", B));
    t.submit(attack(&t, "Beast", B));
    while *t.kind() != DecisionKind::DeclareAttackers && !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    t.to(Step::PostcombatMain);
    assert_eq!((t.lives("Bear"), t.life(B)), (false, 15));
}

/// Rule 508.1h: a toll that asks for players only, and one for planeswalkers and
/// battles too.
#[test]
fn what_it_protects() {
    let walker = card("Walker", json!({"types": ["planeswalker"], "loyalty": 4}));
    for (planeswalkers, free) in [(false, true), (true, false)] {
        let wide = enchantment(
            "Toll",
            json!({"attack_cost": {"cost": "{1}", "planeswalkers": planeswalkers}}),
        );
        let mut t = game(vec![
            wide,
            walker.clone(),
            creature("Bear", 2, 2),
            creature("Cat", 1, 1),
        ])
        .field(A, &["Bear"])
        .field(B, &["Toll", "Walker"])
        .start();
        t.until(|t| *t.kind() == DecisionKind::DeclareAttackers || t.game.step() > Step::DeclareAttackers);
        let at = Choice::Attack {
            attacker: t.on_field("Bear"),
            defender: t.target("Walker"),
        };
        assert_eq!(t.options().contains(&at), free);
    }
}

/// Rule 508.4: a creature that enters attacking was never declared, so nobody
/// pays for it, and no limit counts it out.
#[test]
fn entering_the_battlefield_attacking() {
    let ninja = with(creature("Ninja", 3, 3), json!({"keywords": [{"ninjutsu": "{0}"}]}));
    let one = enchantment("Lone", json!({"rules_for": {"rules": [{"max_attackers": 1}]}}));
    let raise = instant(
        "Raise",
        &[],
        json!([{"create_token": {"token": "Imp", "attacking": true, "tapped": true}}]),
    );
    let imp = with(creature("Imp", 1, 1), json!({"token": true}));
    let mut t = game(vec![
        ninja,
        one,
        raise,
        imp,
        toll("Toll", "{1}"),
        creature("Bear", 2, 2),
        mana_rock("Rock", "{C}"),
    ])
    .field(A, &["Bear", "Rock"])
    .field(B, &["Toll", "Lone"])
    .hand(A, &["Raise", "Raise"])
    .start();
    t.attack(&["Bear"]);
    if payment(&t).is_some() {
        t.submit(Choice::AutoPay);
    }
    t.until(|t| t.has_priority());
    assert_eq!(attacks(&t), 1);
    t.cast_and_resolve(A, "Raise", &[]);
    t.cast_and_resolve(A, "Raise", &[]);
    assert_eq!(attacks(&t), 3);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 16);
}

/// Rule 508.1h is about each declaration: another combat phase costs as much again.
#[test]
fn another_combat_phase() {
    let more = instant(
        "More",
        &[],
        json!([{"untap": {"each": {"type": "creature"}}}, {"extra_combat": {"begins": []}}]),
    );
    let mut t = game(vec![
        more,
        toll("Toll", "{1}"),
        creature("Bear", 2, 2),
        mana_rock("Rock", "{C}"),
    ])
    .field(A, &["Bear", "Rock"])
    .field(B, &["Toll"])
    .hand(A, &["More"])
    .start();
    t.go_to_attackers();
    t.submit(attack(&t, "Bear", B));
    t.submit(Choice::AutoPay);
    t.to(Step::PostcombatMain);
    t.cast_and_resolve(A, "More", &[]);
    assert_eq!(t.life(B), 18);
    // The Rock is tapped.
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.life(B), 18);
}

/// Rule 702.111b with 509.1d: with mana for one blocker only, a creature with
/// menace can't be blocked at all, and one blocker never stays alone.
#[test]
#[ignore = "engine: one creature can block, and then nobody pays for the second"]
fn menace_and_mana_for_one() {
    for (rocks, possible) in [(1, false), (2, true)] {
        let thief = with(creature("Thief", 2, 2), json!({"keywords": ["menace"]}));
        let mut t = game(vec![
            thief,
            heat("{1}"),
            creature("Wall", 0, 4),
            creature("Post", 0, 5),
            mana_rock("Rock", "{C}"),
        ])
        .field(A, &["Thief", "Heat"])
        .field(B, &[&["Wall", "Post"] as &[&str], &["Rock"; 2][..rocks]].concat())
        .start();
        t.attack(&["Thief"]);
        t.until(|t| *t.kind() == DecisionKind::DeclareBlockers || t.game.step() > Step::DeclareBlockers);
        let asked = *t.kind() == DecisionKind::DeclareBlockers;
        let can = asked && t.options().contains(&block(&t, "Wall", "Thief"));
        assert_eq!(can, possible, "{rocks} rocks");
        if possible {
            t.submit(block(&t, "Wall", "Thief"));
            assert_eq!(t.options(), [block(&t, "Post", "Thief")]);
            t.submit(block(&t, "Post", "Thief"));
            t.submit(Choice::AutoPay);
        }
        t.to(Step::EndCombat);
        assert_eq!(t.life(B), if possible { 20 } else { 18 });
    }
}

/// "No more than one creature can block": menace can't be blocked then, others can.
#[test]
fn menace_and_one_blocker_at_most() {
    let thief = with(creature("Thief", 2, 2), json!({"keywords": ["menace"]}));
    let lone = enchantment(
        "Lone",
        json!({"rules_for": {"who": "each_player", "rules": [{"blocks_in_all": 1}]}}),
    );
    let mut t = game(vec![
        thief,
        lone,
        creature("Bear", 2, 2),
        creature("Wall", 0, 4),
        creature("Post", 0, 5),
    ])
    .field(A, &["Thief", "Bear", "Lone"])
    .field(B, &["Wall", "Post"])
    .start();
    t.attack(&["Thief", "Bear"]);
    t.go_to_blockers();
    let all = [Choice::Done, block(&t, "Wall", "Bear"), block(&t, "Post", "Bear")];
    assert_eq!(t.options().len(), 3);
    assert!(all.iter().all(|c| t.options().contains(c)));
}

/// Rule 508.1d: as many as the limit allows attack, and which of them is up to
/// their controller.
#[test]
#[ignore = "engine: the Bear can attack instead of the two that must"]
fn two_that_must_and_one_that_may() {
    let bull = |name: &str| given(creature(name, 2, 2), json!({"rule": "must_attack"}));
    let lone = enchantment("Lone", json!({"rules_for": {"rules": [{"max_attackers": 1}]}}));
    let mut t = game(vec![bull("Bull"), bull("Ox"), creature("Bear", 2, 2), lone])
        .field(A, &["Bull", "Ox", "Bear"])
        .field(B, &["Lone"])
        .start();
    t.go_to_attackers();
    assert!(!t.options().contains(&Choice::Done));
    assert!(
        !t.options().contains(&attack(&t, "Bear", B)),
        "one that must would stay"
    );
    t.submit(attack(&t, "Ox", B));
    if *t.kind() == DecisionKind::DeclareAttackers {
        assert_eq!(t.options(), [Choice::Done]);
        t.submit(Choice::Done);
    }
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 18);
}

/// Rule 509.1c: the same for creatures that have to block.
#[test]
#[ignore = "engine: the Wall can block instead of the one that must"]
fn one_blocker_that_must() {
    let guard = given(creature("Guard", 0, 4), json!({"rule": "must_block"}));
    let lone = enchantment(
        "Lone",
        json!({"rules_for": {"who": "each_player", "rules": [{"blocks_with_at_most": 1}]}}),
    );
    let mut t = game(vec![guard, lone, creature("Bear", 2, 2), creature("Wall", 0, 4)])
        .field(A, &["Bear", "Lone"])
        .field(B, &["Guard", "Wall"])
        .start();
    t.attack(&["Bear"]);
    t.go_to_blockers();
    assert_eq!(t.options(), [block(&t, "Guard", "Bear")]);
}

/// Rule 702.26b: a phased-out toll asks for nothing, and one that was stolen
/// protects its new controller.
#[test]
fn a_toll_that_is_away() {
    let fade = instant(
        "Fade",
        &[json!({"permanent": "any"})],
        json!([{"phase_out": {"what": {"target": 0}}}]),
    );
    let steal = instant(
        "Steal",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"]}}]),
    );
    for (name, theirs, life) in [("Fade", true, 18), ("Steal", true, 18)] {
        let mut t = game(vec![
            fade.clone(),
            steal.clone(),
            toll("Toll", "{1}"),
            creature("Bear", 2, 2),
        ])
        .field(A, &["Bear"])
        .field(B, if theirs { &["Toll"] } else { &[] })
        .hand(A, &[name])
        .start();
        let it = t.target("Toll");
        t.cast_and_resolve(A, name, &[it]);
        t.attack(&["Bear"]);
        t.to(Step::EndCombat);
        assert_eq!(t.life(B), life);
    }
}
