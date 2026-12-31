//! Limits on how many creatures attack and block (rules 508.1c, 509.1b) together with
//! creatures that must, costs, creatures that block several, and several players.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn given(c: Json, gives: Json) -> Json {
    with(
        c,
        json!({"abilities": [{"static": {"affects": "this", "gives": gives}}]}),
    )
}
fn must_attack(name: &str) -> Json {
    given(creature(name, 2, 2), json!([{"rule": "must_attack"}]))
}
/// "All creatures able to block this creature do so."
fn lure(name: &str) -> Json {
    given(creature(name, 1, 1), json!([{"combat": {"lures": "any"}}]))
}
/// It can block one more creature.
fn giant() -> Json {
    given(creature("Giant", 0, 9), json!([{"block_more": 1}]))
}
/// Something that holds for the players this describes.
fn law(name: &str, who: &str, rule: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"rules_for": {"who": who, "rules": [rule]}}]}),
    )
}
/// "Creatures can't block unless their controller pays {1} for each."
fn heat() -> Json {
    law("Heat", "each_player", json!({"block_cost": {"cost": "{1}"}}))
}
fn attack(t: &Table, name: &str, defender: Target) -> Choice {
    let attacker = t.on_field(name);
    Choice::Attack { attacker, defender }
}
fn block(t: &Table, blocker: &str, attacker: &str) -> Choice {
    Choice::Block {
        blocker: t.on_field(blocker),
        attacker: t.on_field(attacker),
    }
}
/// The same options in any order.
fn offers(t: &Table, all: &[Choice]) -> bool {
    t.options().len() == all.len() && all.iter().all(|c| t.options().contains(c))
}
const TO_B: Target = Target::Player(B);
const TO_C: Target = Target::Player(C);

/// Rules 508.1d, 701.15b: of two creatures that B goaded only one can attack C, so the other
/// one has to attack B.
#[test]
fn goaded_with_little_room() {
    let goad = instant(
        "Goad",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"combat": "goaded"}], "until": "your_next_turn"}}]),
    );
    let lone = law("Lone", "you", json!({"max_attackers": 1}));
    let mut t = game(vec![goad, lone, creature("Bull", 2, 2), creature("Ox", 3, 3)])
        .players(3)
        .field(A, &["Bull", "Ox"])
        .field(C, &["Lone"])
        .hand(B, &["Goad", "Goad"])
        .start();
    for name in ["Bull", "Ox"] {
        let it = t.target(name);
        t.cast_and_resolve(B, "Goad", &[it]);
    }
    t.go_to_attackers();
    let first: Vec<Choice> = ["Bull", "Ox"]
        .iter()
        .flat_map(|n| [attack(&t, n, TO_B), attack(&t, n, TO_C)])
        .collect();
    assert!(offers(&t, &first), "{:?}", t.options());
    t.submit(attack(&t, "Ox", TO_B));
    assert!(offers(&t, &[attack(&t, "Bull", TO_C)]), "{:?}", t.options());
}

/// Rule 508.1d: the limit is only for attacks on the player, so the second one that must attack
/// goes for the planeswalker.
#[test]
fn the_planeswalker_instead() {
    let sage = card(
        "Sage",
        json!({"types": ["planeswalker"], "loyalty": 5, "abilities": [
            {"activated": {"cost": [{"loyalty": 1}], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]}),
    );
    let lone = law("Lone", "you", json!({"max_attackers": 1}));
    let mut t = game(vec![
        sage,
        lone,
        must_attack("Bull"),
        must_attack("Ox"),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Bull", "Ox", "Bear"])
    .field(B, &["Lone", "Sage"])
    .start();
    let sage = t.target("Sage");
    t.go_to_attackers();
    t.submit(attack(&t, "Bull", TO_B));
    let next = [attack(&t, "Ox", sage), attack(&t, "Bear", sage)];
    assert!(offers(&t, &next), "{:?}", t.options());
    t.submit(next[1].clone());
    assert!(offers(&t, &next[..1]), "{:?}", t.options());
}

/// Rule 508.1c: who can't attack alone can't attack where there is room for only one, so
/// nobody has to.
#[test]
fn no_room_for_company() {
    let shy = given(
        creature("Shy", 2, 2),
        json!([{"rule": "must_attack"}, {"combat": {"attacks_only_with": {}}}]),
    );
    let calm = law("Calm", "each_player", json!({"attacks_with_at_most": 1}));
    for (limit, options) in [(true, 2), (false, 2)] {
        let field: &[&str] = if limit {
            &["Shy", "Bear", "Calm"]
        } else {
            &["Shy", "Bear"]
        };
        let mut t = game(vec![shy.clone(), calm.clone(), creature("Bear", 2, 2)])
            .field(A, field)
            .start();
        t.go_to_attackers();
        assert_eq!(t.options().len(), options, "{:?}", t.options());
        assert_eq!(t.options().contains(&Choice::Done), limit);
        assert!(t.options().contains(&attack(&t, "Bear", TO_B)));
        assert_ne!(t.options().contains(&attack(&t, "Shy", TO_B)), limit);
    }
}

/// Rule 509.1c: with room for one blocker it has to block the creature with the lure.
#[test]
fn one_blocker_for_the_lure() {
    let calm = law("Calm", "each_player", json!({"blocks_with_at_most": 1}));
    let mut t = game(vec![
        lure("Flute"),
        calm,
        creature("Bear", 2, 2),
        creature("Wall", 0, 4),
        creature("Post", 0, 5),
    ])
    .field(A, &["Flute", "Bear", "Calm"])
    .field(B, &["Wall", "Post"])
    .start();
    t.attack(&["Flute", "Bear"]);
    t.go_to_blockers();
    let all = [block(&t, "Wall", "Flute"), block(&t, "Post", "Flute")];
    assert!(offers(&t, &all), "{:?}", t.options());
    t.submit(all[0].clone());
    if !t.has_priority() {
        assert!(offers(&t, &[Choice::Done]), "{:?}", t.options());
    }
}

/// Rule 509.1c: one that can block both lures meets two requirements, and any other only one.
#[test]
#[ignore = "engine: a blocker that is counted already can't block its second creature"]
fn one_blocker_for_two_lures() {
    let calm = law("Calm", "each_player", json!({"blocks_in_all": 1}));
    let mut t = game(vec![lure("Flute"), lure("Harp"), calm, giant(), creature("Wall", 0, 4)])
        .field(A, &["Flute", "Harp", "Calm"])
        .field(B, &["Wall", "Giant"])
        .start();
    t.attack(&["Flute", "Harp"]);
    t.go_to_blockers();
    let all = [block(&t, "Giant", "Flute"), block(&t, "Giant", "Harp")];
    assert!(offers(&t, &all), "{:?}", t.options());
    t.submit(all[0].clone());
    assert!(offers(&t, &all[1..]), "{:?}", t.options());
}

/// Rule 509.1b: nobody has to block what two would have to block where only one can.
#[test]
fn nobody_can_so_nobody_must() {
    let calm = law("Calm", "each_player", json!({"blocks_with_at_most": 1}));
    let thief = given(
        creature("Thief", 2, 2),
        json!([{"add_keyword": "menace"}, {"combat": {"must_be_blocked": "any"}}]),
    );
    let mut t = game(vec![thief, calm, creature("Wall", 0, 4), creature("Post", 0, 5)])
        .field(A, &["Thief", "Calm"])
        .field(B, &["Wall", "Post"])
        .start();
    t.attack(&["Thief"]);
    t.until(|t| *t.kind() == DecisionKind::DeclareBlockers || t.game.step() > Step::DeclareBlockers);
    if *t.kind() == DecisionKind::DeclareBlockers {
        assert!(offers(&t, &[Choice::Done]), "{:?}", t.options());
    }
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 18);
}

/// Rule 509.1d: the cost is for each blocking creature, not for each creature that it blocks.
#[test]
#[ignore = "engine: it wants the cost again for the second creature"]
fn one_payment_for_two_blocks() {
    let mut t = game(vec![
        giant(),
        heat(),
        creature("Bear", 2, 2),
        creature("Ox", 3, 3),
        mana_rock("Rock", "{C}"),
    ])
    .field(A, &["Bear", "Ox", "Heat"])
    .field(B, &["Giant", "Rock"])
    .start();
    t.attack(&["Bear", "Ox"]);
    t.go_to_blockers();
    t.submit(block(&t, "Giant", "Bear"));
    assert!(t.options().contains(&block(&t, "Giant", "Ox")), "{:?}", t.options());
    t.submit(block(&t, "Giant", "Ox"));
    t.whatever();
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 20);
}

/// Rules 509.1b, 509.1d: with menace two have to block, and both have to be paid for. The one
/// that costs more leaves nothing for another one.
#[test]
#[ignore = "engine: the dear one can block, and then it is alone"]
fn too_expensive_for_two() {
    let proud = given(
        creature("Proud", 0, 6),
        json!([{"combat": {"block_cost": {"cost": "{2}"}}}]),
    );
    let thief = given(creature("Thief", 2, 2), json!([{"add_keyword": "menace"}]));
    let mut t = game(vec![
        proud,
        thief,
        heat(),
        creature("Wall", 0, 4),
        creature("Post", 0, 5),
        mana_rock("Rock", "{C}{C}{C}"),
    ])
    .field(A, &["Thief", "Heat"])
    .field(B, &["Wall", "Post", "Proud", "Rock"])
    .start();
    t.attack(&["Thief"]);
    t.go_to_blockers();
    let all = [Choice::Done, block(&t, "Wall", "Thief"), block(&t, "Post", "Thief")];
    assert!(offers(&t, &all), "{:?}", t.options());
}

/// "No more than one creature can block" is for all players together, "you can block with no
/// more than one" for each of them.
#[test]
fn limits_for_two_defenders() {
    for (rule, also) in [("blocks_in_all", false), ("blocks_with_at_most", true)] {
        let calm = law("Calm", "each_player", json!({rule: 1}));
        let mut t = game(vec![
            calm,
            creature("Bear", 2, 2),
            creature("Ox", 3, 3),
            creature("Wall", 0, 4),
        ])
        .players(3)
        .field(A, &["Bear", "Ox", "Calm"])
        .field(B, &["Wall"])
        .field(C, &["Wall"])
        .start();
        t.go_to_attackers();
        t.submit(attack(&t, "Bear", TO_B));
        t.submit(attack(&t, "Ox", TO_C));
        if !t.has_priority() {
            t.submit(Choice::Done);
        }
        t.go_to_blockers();
        assert_eq!((t.player_to_act(), t.options().len()), (B, 2));
        let first = t.options().iter().find(|c| **c != Choice::Done).unwrap().clone();
        t.submit(first);
        t.until(|t| *t.kind() == DecisionKind::DeclareBlockers && t.player_to_act() == C || t.has_priority());
        let asked = !t.has_priority() && t.options().len() == 2;
        assert_eq!(asked, also, "{rule}: {:?}", t.options());
    }
}

/// Rule 508.1c: the limit doesn't care about creatures that enter attacking.
#[test]
fn more_than_the_limit() {
    let calm = law("Calm", "each_player", json!({"attacks_with_at_most": 1}));
    let call = instant(
        "Call",
        &[],
        json!([{"create_token": {"token": "Cub", "attacking": true, "tapped": true}}]),
    );
    let cub = with(
        creature("Cub", 1, 1),
        json!({"token": true, "cost": null, "colors": []}),
    );
    let mut t = game(vec![calm, call, cub, creature("Bear", 2, 2), creature("Ox", 3, 3)])
        .field(A, &["Bear", "Ox", "Calm"])
        .hand(A, &["Call"])
        .start();
    t.go_to_attackers();
    t.submit(attack(&t, "Bear", TO_B));
    if !t.has_priority() {
        assert!(offers(&t, &[Choice::Done]), "{:?}", t.options());
        t.submit(Choice::Done);
    }
    t.cast_and_resolve(A, "Call", &[]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 17);
}
