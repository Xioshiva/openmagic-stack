//! More than two players (rule 800).

use crate::table::*;
use rules_core::*;
use serde_json::json;

/// Rule 800.4a: what a player owns leaves the game with them, and what they
/// controlled goes back. The others play on in turn order.
#[test]
fn a_player_leaves_and_the_others_go_on() {
    let steal = instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let mut t = game(vec![creature("Bear", 2, 2), creature("Wolf", 3, 3), steal])
        .players(4)
        .field(B, &["Bear"])
        .field(C, &["Wolf"])
        .hand(B, &["Steal"])
        .start();
    t.cast_and_resolve(B, "Steal", &[t.target("Wolf")]);
    assert_eq!(t.now("Wolf").controller, B);
    t.game.concede(B).unwrap();
    assert!(!t.lives("Bear"));
    assert_eq!(t.now("Wolf").controller, C);
    assert_eq!(t.game.result(), None);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.game.active_player(), C);
    t.go_to_turn(4, Step::Upkeep);
    assert_eq!(t.game.active_player(), A);
    t.game.concede(C).unwrap();
    t.game.concede(D).unwrap();
    assert_eq!(t.game.result(), Some(GameResult::Won(A)));
}

/// Rule 800.4a: a card of somebody else that they put onto the battlefield is exiled.
#[test]
fn borrowed_cards_are_exiled_when_the_player_leaves() {
    let raise = instant(
        "Raise",
        &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
        json!([{"put_onto_battlefield": {"what": {"target": 0}, "yours": true}}]),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![creature("Bear", 2, 2), raise, kill])
        .players(3)
        .field(A, &["Bear"])
        .hand(B, &["Raise", "Kill"])
        .start();
    t.cast_and_resolve(B, "Kill", &[t.target("Bear")]);
    let bear = Target::Object(t.game.player(A).graveyard[0]);
    t.cast_and_resolve(B, "Raise", &[bear]);
    assert_eq!(t.now("Bear").controller, B);
    t.game.concede(B).unwrap();
    assert!(!t.lives("Bear") && t.in_exile("Bear"));
}

/// Somebody who gives up while another player decides does not disturb that
/// decision, and makes no more choices.
#[test]
fn leaving_in_the_middle_of_something() {
    let mut t = game(vec![creature("Bear", 2, 2), creature("Wall", 0, 4)])
        .players(3)
        .field(A, &["Bear"])
        .field(B, &["Wall"])
        .field(C, &["Wall"])
        .start();
    t.attack_what(Target::Player(C), &["Bear"]);
    t.go_to_blockers();
    assert_eq!(t.player_to_act(), C);
    t.game.concede(C).unwrap();
    assert!(t.game.player(C).lost && !t.game.player(B).lost);
    assert_eq!((t.player_to_act(), t.game.step()), (A, Step::DeclareBlockers));
    // The attacker has nobody to hit any more.
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.life(A), t.life(B)), (20, 20));
    assert_eq!(t.game.active_player(), B);
}

/// Rule 800.4a: only the players who are left have to pass.
#[test]
fn leaving_after_passing() {
    let mut t = game(vec![]).players(4).start();
    t.pass();
    t.pass();
    t.game.concede(B).unwrap();
    assert_eq!((t.player_to_act(), t.game.step()), (C, Step::PrecombatMain));
    t.pass();
    assert_eq!((t.player_to_act(), t.game.step()), (D, Step::PrecombatMain));
    t.pass();
    assert_ne!(t.game.step(), Step::PrecombatMain);
}

/// Rule 103.5c: the first mulligan is free with more than two players.
#[test]
fn free_first_mulligan() {
    for (players, bottom) in [(2, true), (3, false)] {
        let mut db = CardDb::new();
        db.add(serde_json::from_value(json!({"name": "Pebble", "types": ["land"]})).unwrap())
            .unwrap();
        let decks = vec![vec![("Pebble".to_string(), 40)]; players];
        let mut g = Game::new(db.into(), GameConfig::default(), &decks, 1).unwrap();
        g.submit(&Choice::Mulligan).unwrap();
        for _ in 0..players {
            g.submit(&Choice::Keep).unwrap();
        }
        let asked = g.decision().is_some_and(|d| d.kind == DecisionKind::ToBottom);
        assert_eq!(asked, bottom, "{players} players");
    }
}

/// Rule 802: each attacker may attack a different player, and each player
/// blocks what attacks them.
#[test]
fn attacking_several_players() {
    let mut t = game(vec![
        creature("Bear", 2, 2),
        creature("Wolf", 3, 3),
        creature("Wall", 0, 5),
    ])
    .players(3)
    .field(A, &["Bear", "Wolf"])
    .field(B, &["Wall"])
    .start();
    t.go_to_attackers();
    for (n, p) in [("Bear", B), ("Wolf", C)] {
        let attacker = t.on_field(n);
        t.submit(Choice::Attack {
            attacker,
            defender: Target::Player(p),
        });
    }
    t.go_to_blockers();
    let (blocker, attacker) = (t.on_field("Wall"), t.on_field("Bear"));
    assert_eq!(t.options(), [Choice::Done, Choice::Block { blocker, attacker }]);
    t.to(Step::EndCombat);
    assert_eq!((t.life(B), t.life(C)), (18, 17));
}
