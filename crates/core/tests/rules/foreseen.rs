//! What a player is told about the end of a fight, see `Game::foresee_fight`.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn plan(t: &Table, pairs: &[(&str, Target)]) -> Vec<(ObjectId, Target)> {
    pairs.iter().map(|(who, whom)| (t.on_field(who), *whom)).collect()
}
fn player(f: &Foreseen, p: PlayerId) -> (u32, i32, bool) {
    let one = f
        .players
        .iter()
        .find(|x| x.player == p)
        .expect("nothing happens to them");
    (one.damage, one.life, one.lost)
}

/// Rule 510.1b. Nothing of it happens in the real game.
#[test]
fn an_attack_that_nobody_blocks() {
    let mut t = game(vec![creature("Bear", 2, 2), creature("Giant", 5, 5)])
        .field(A, &["Bear", "Giant"])
        .life(B, 7)
        .start();
    t.go_to_attackers();
    let b = Target::Player(B);
    let f = t.game.foresee_fight(A, &plan(&t, &[("Bear", b)])).unwrap();
    assert_eq!((player(&f, B), f.unsure), ((2, 5, false), false));
    let f = t
        .game
        .foresee_fight(A, &plan(&t, &[("Bear", b), ("Giant", b)]))
        .unwrap();
    assert_eq!((player(&f, B), &f.gone[..]), ((7, 0, true), &[][..]));
    assert_eq!((t.life(B), t.game.combat().unwrap().attackers.len()), (7, 0));
    // It cannot attack itself.
    let wrong = plan(&t, &[("Bear", t.target("Giant"))]);
    assert_eq!(t.game.foresee_fight(A, &wrong), None);
}

/// Attackers that one creature could block and kill, rules 702.7b and 702.111b.
#[test]
fn attackers_at_risk() {
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Giant", 5, 5),
        keywords(creature("Duelist", 3, 1), &["first_strike"]),
        keywords(creature("Brute", 2, 2), &["menace"]),
        keywords(creature("Bird", 1, 1), &["flying"]),
        creature("Guard", 3, 3),
    ])
    .field(A, &["Bear", "Giant", "Duelist", "Brute", "Bird"])
    .field(B, &["Guard"])
    .start();
    t.go_to_attackers();
    let all = ["Bear", "Giant", "Duelist", "Brute", "Bird"].map(|n| (n, Target::Player(B)));
    let f = t.game.foresee_fight(A, &plan(&t, &all)).unwrap();
    assert_eq!(f.at_risk, [t.on_field("Bear")]);
}

/// Who dies with these blocks: rules 702.7b, 702.2b, 702.19b, 702.15b and 702.12b.
#[test]
fn blocks_in_mind() {
    let mut t = game(vec![
        keywords(creature("Boar", 5, 4), &["trample"]),
        keywords(creature("Asp", 1, 1), &["deathtouch"]),
        keywords(creature("Duelist", 2, 2), &["first_strike"]),
        creature("Bear", 2, 2),
        keywords(creature("Rock", 0, 1), &["indestructible"]),
        keywords(creature("Cleric", 3, 3), &["lifelink"]),
    ])
    .field(A, &["Boar", "Duelist", "Cleric"])
    .field(B, &["Asp", "Bear", "Rock"])
    .start();
    t.attack(&["Boar", "Duelist", "Cleric"]);
    t.go_to_blockers();
    let on = |who: &'static str, whom: &str| (who, t.target(whom));
    let all = plan(&t, &[on("Asp", "Boar"), on("Bear", "Duelist"), on("Rock", "Cleric")]);
    let f = t.game.foresee_fight(B, &all).unwrap();
    let mut dead = vec![t.on_field("Boar"), t.on_field("Asp"), t.on_field("Bear")];
    dead.sort();
    let mut gone = f.gone.clone();
    gone.sort();
    assert_eq!(gone, dead);
    assert_eq!((player(&f, B), player(&f, A)), ((4, 16, false), (0, 23, false)));
    assert_eq!((f.unsure, f.at_risk.len(), f.may_go.len()), (false, 0, 0));
    // Two of them stop the duelist, and it doesn't matter in what order they are named.
    let mixed = [on("Asp", "Duelist"), on("Rock", "Cleric"), on("Bear", "Duelist")];
    assert!(t
        .game
        .foresee_fight(B, &plan(&t, &mixed))
        .unwrap()
        .gone
        .contains(&t.on_field("Duelist")));
    // A plan is only for whoever is asked, and the others see the fight as it stands.
    let f = t.game.foresee_fight(A, &[]).unwrap();
    assert_eq!(player(&f, B), (10, 10, false));
}

/// Rule 510.1c: the attacker chooses whom of them it kills.
#[test]
fn divided_damage_is_open() {
    let mut t = game(vec![
        creature("Giant", 5, 9),
        creature("Left", 3, 3),
        creature("Right", 3, 3),
        creature("Tower", 0, 8),
        creature("Mouse", 1, 1),
    ])
    .field(A, &["Giant"])
    .field(B, &["Left", "Right", "Tower", "Mouse"])
    .start();
    t.attack(&["Giant"]);
    t.go_to_blockers();
    let giant = t.target("Giant");
    let f = |names: &[&str]| {
        let pairs: Vec<_> = names.iter().map(|n| (*n, giant)).collect();
        t.game.foresee_fight(B, &plan(&t, &pairs)).unwrap()
    };
    let both = f(&["Left", "Right"]);
    assert_eq!((both.gone.len(), both.may_go.len()), (0, 2));
    // It has enough for these, and can't kill the big one.
    let all = f(&["Left", "Mouse"]);
    assert_eq!((all.gone.len(), all.may_go.len()), (2, 0));
    let some = f(&["Left", "Tower"]);
    assert_eq!((some.gone, some.may_go.len()), (vec![t.on_field("Left")], 0));
}

/// Triggers count if nobody has to choose anything, rules 702.45a and 702.25a.
#[test]
fn triggers_that_ask_nothing_count() {
    let grow = trigger(
        json!({"blocks": "this"}),
        json!([{"modify": {"what": "this", "gives": [{"add_pt": [2, 2]}]}}]),
    );
    let mut t = game(vec![
        creature("Giant", 4, 4),
        with(creature("Samurai", 2, 3), json!({"abilities": [grow]})),
    ])
    .field(A, &["Giant"])
    .field(B, &["Samurai"])
    .start();
    t.attack(&["Giant"]);
    t.go_to_blockers();
    let f = t
        .game
        .foresee_fight(B, &plan(&t, &[("Samurai", t.target("Giant"))]))
        .unwrap();
    assert_eq!((f.gone, f.unsure), (vec![t.on_field("Giant")], false));
}

/// What somebody has to choose, or a card that nobody knows, is left out and said.
#[test]
fn triggers_with_a_choice_are_left_out() {
    let attacks = json!({"attacks": "this"});
    let may = trigger(
        attacks.clone(),
        json!([{"may": {"do": [{"modify": {"what": "this", "gives": [{"add_pt": [3, 0]}]}}]}}]),
    );
    let mill = trigger(attacks, json!([{"mill": {"count": 1}}]));
    for (name, ability) in [("Chooser", may), ("Miller", mill)] {
        let mut t = game(vec![with(creature(name, 2, 2), json!({"abilities": [ability]}))])
            .field(A, &[name])
            .start();
        t.go_to_attackers();
        let f = t
            .game
            .foresee_fight(A, &plan(&t, &[(name, Target::Player(B))]))
            .unwrap();
        assert_eq!((player(&f, B), f.unsure), ((2, 18, false), true), "{name}");
    }
}

/// Rule 508.4: a token that comes attacking counts, but nobody knows its number before.
#[test]
fn tokens_that_come_later_have_no_number() {
    let call = trigger(
        json!({"attacks": "this"}),
        json!([{"create_token": {"token": "Imp", "attacking": true}}]),
    );
    let mut t = game(vec![
        with(creature("Caller", 2, 2), json!({"abilities": [call]})),
        with(creature("Imp", 1, 1), json!({"token": true})),
        creature("Giant", 5, 5),
    ])
    .field(A, &["Caller"])
    .field(B, &["Giant"])
    .start();
    t.go_to_attackers();
    let f = t
        .game
        .foresee_fight(A, &plan(&t, &[("Caller", Target::Player(B))]))
        .unwrap();
    assert_eq!((player(&f, B), f.unsure), ((3, 17, false), false));
    assert_eq!(f.at_risk, [t.on_field("Caller")]);
}

/// Rule 603.3b: the fight can be asked for while somebody puts their triggers in order.
#[test]
fn while_triggers_are_put_in_order() {
    let attacks = json!({"attacks": "this"});
    let grow = json!({"modify": {"what": "this", "gives": [{"add_pt": [3, 0]}]}});
    let simple = trigger(attacks.clone(), json!([grow.clone()]));
    let asks = trigger(attacks.clone(), json!([{"may": {"do": [grow]}}]));
    let gain = trigger(attacks, json!([{"gain_life": {"amount": 1}}]));
    // With a choice in it, the fight is told without triggers.
    for (first, damage, life, unsure) in [(simple, 5, 15, false), (asks, 2, 18, true)] {
        let abilities = json!({"abilities": [first, gain, gain]});
        let mut t = game(vec![with(creature("Leader", 2, 2), abilities)])
            .field(A, &["Leader"])
            .start();
        t.go_to_attackers();
        t.submit(Choice::Attack {
            attacker: t.on_field("Leader"),
            defender: Target::Player(B),
        });
        let mut asked = 0;
        while t.game.decision().unwrap().kind == DecisionKind::OrderTriggers {
            for viewer in [A, B] {
                let f = t.game.foresee_fight(viewer, &[]).unwrap();
                assert_eq!((player(&f, B), f.unsure), ((damage, life, false), unsure));
                assert_eq!(f.players.len(), if unsure { 1 } else { 2 });
            }
            t.game.choose(0).unwrap();
            asked += 1;
        }
        assert!(asked > 0);
    }
}

/// A card that makes everybody else lose 3 life as it dies.
fn bomb() -> Json {
    let dies = trigger(
        json!({"dies": "this"}),
        json!([{"lose_life": {"who": "each_opponent", "amount": 3}}]),
    );
    with(creature("Bomb", 1, 1), json!({"abilities": [dies]}))
}

/// The answer is the same whatever the others hold.
#[test]
fn hands_do_not_show() {
    let trick = instant("Trick", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let told = |b: &str, c: &str| {
        let mut t = game(vec![
            bomb(),
            trick.clone(),
            creature("Bear", 2, 2),
            creature("Imp", 1, 1),
        ])
        .players(3)
        .field(A, &["Bear"])
        .field(B, &["Imp"])
        .hand(B, &[b])
        .hand(C, &[c])
        .start();
        t.go_to_attackers();
        t.game
            .foresee_fight(A, &plan(&t, &[("Bear", Target::Player(B))]))
            .unwrap()
    };
    let one = told("Trick", "Bomb");
    assert_eq!((player(&one, B), one.unsure), ((2, 18, false), false));
    assert_eq!(one, told("Bomb", "Trick"));
}

/// Nor does it tell what a face-down creature is, rule 708.5: only that it is gone.
#[test]
fn face_down_cards_do_not_show() {
    let hide = instant(
        "Hide",
        &[],
        json!([{"manifest": {"what": {"top_cards": {"who": "you", "count": 1}}, "cloak": false}}]),
    );
    let told = |top: &str, viewer: PlayerId| {
        let mut t = game(vec![
            bomb(),
            hide.clone(),
            creature("Bear", 2, 2),
            creature("Giant", 5, 5),
        ])
        .field(A, &["Giant"])
        .hand(B, &["Hide"])
        .on_top(B, &[top])
        .start();
        t.cast_and_resolve(B, "Hide", &[]);
        t.attack(&["Giant"]);
        t.go_to_blockers();
        let down = |id: &&ObjectId| t.game.object(**id).unwrap().face_down.is_some();
        let hidden = *t.game.battlefield().iter().find(down).unwrap();
        t.submit(Choice::Block {
            blocker: hidden,
            attacker: t.on_field("Giant"),
        });
        let f = t.game.foresee_fight(viewer, &[]).unwrap();
        assert_eq!(f.gone, [hidden]);
        f
    };
    let one = told("Bomb", A);
    assert_eq!((one.unsure, one.players.len()), (true, 0));
    assert_eq!(one, told("Bear", A));
    // Its controller may look at it.
    let own = told("Bomb", B);
    assert_eq!((own.unsure, own.players.len()), (false, 0));
}
