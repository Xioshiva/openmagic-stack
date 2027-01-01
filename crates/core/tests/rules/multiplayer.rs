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

/// Rule 903.12f: Brawl begins with 25 life for two players and 30 for more.
#[test]
fn starting_life_by_number_of_players() {
    for (players, life) in [(2, 25), (3, 30), (6, 30)] {
        let config = GameConfig {
            starting_life: 25,
            multiplayer_life: Some(30),
            ..GameConfig::default()
        };
        let deck = vec![("Pebble".to_string(), 40)];
        let g = Game::new(game(vec![]).db(), config, &vec![deck; players], 1).unwrap();
        assert!(g.players().iter().all(|p| p.life == life), "{players} players");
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

/// Rules 508.5, 509.3c: with several opponents, "defending player" is the one
/// that this creature attacks.
#[test]
fn the_defending_player_is_the_one_attacked() {
    let raider = |name: &str, when: &str| {
        with(
            creature(name, 2, 5),
            json!({"abilities": [trigger(
                json!({ when: "this" }),
                json!([{"lose_life": {"who": "that_player", "amount": 3}}]),
            )]}),
        )
    };
    for (raider, blocked) in [
        (raider("Raider", "attacks_alone"), false),
        (raider("Raider", "becomes_blocked"), true),
    ] {
        let mut t = game(vec![raider, creature("Wall", 0, 5)])
            .players(3)
            .field(A, &["Raider"])
            .field(C, &["Wall"])
            .start();
        t.attack_what(Target::Player(C), &["Raider"]);
        if blocked {
            t.block(&[("Wall", "Raider")]);
        }
        t.resolve_all();
        assert_eq!([A, B, C].map(|p| t.life(p)), [20, 20, 17]);
    }
}

/// Rules 109.5, 115.1: "creatures target player controls" and "target creature
/// that player controls" ask who controls it now, "owns" does not.
#[test]
fn permanents_of_one_player() {
    let steal = instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let weaken = |name: &str, by: &str| {
        let theirs = json!({"all": [{"type": "creature"}, { by: {"target": 0} }]});
        let gives = json!([{"add_pt": [-1, -1]}]);
        instant(
            name,
            &[json!({"player": "any"})],
            json!([{"modify": {"what": {"each": theirs}, "gives": gives}}]),
        )
    };
    let mut t = game(vec![
        creature("Bear", 3, 3),
        creature("Wolf", 3, 3),
        creature("Ox", 3, 3),
        steal,
        weaken("Mist", "controlled_by"),
        weaken("Curse", "owned_by"),
    ])
    .players(3)
    .field(A, &["Bear"])
    .field(B, &["Wolf"])
    .field(C, &["Ox"])
    .hand(A, &["Mist", "Curse"])
    .hand(B, &["Steal"])
    .start();
    t.cast_and_resolve(B, "Steal", &[t.target("Ox")]);
    t.cast_and_resolve(A, "Mist", &[Target::Player(B)]);
    assert_eq!(["Bear", "Wolf", "Ox"].map(|n| t.pt(n).0), [3, 2, 2]);
    t.cast_and_resolve(A, "Curse", &[Target::Player(C)]);
    assert_eq!(["Bear", "Wolf", "Ox"].map(|n| t.pt(n).0), [3, 2, 1]);

    let archer = with(
        creature("Archer", 1, 1),
        json!({"abilities": [{"triggered": {
            "when": {"deals_damage": {"source": "this", "to": "player", "combat_only": true}},
            "do": {
                "targets": [{"what": {"permanent": {"all": [{"type": "creature"}, {"controlled_by": "that_player"}]}}}],
                "effects": [{"destroy": {"target": 0}}]
            }
        }}]}),
    );
    let mut t = game(vec![
        archer,
        creature("Wolf", 3, 3),
        creature("Ox", 3, 3),
        creature("Cow", 3, 3),
    ])
    .players(3)
    .field(A, &["Archer"])
    .field(B, &["Wolf"])
    .field(C, &["Ox", "Cow"])
    .start();
    t.attack_what(Target::Player(C), &["Archer"]);
    t.until(|t| matches!(t.kind(), DecisionKind::ChooseTarget { .. }));
    let mut can = t.options().to_vec();
    can.sort_by_key(|c| format!("{c:?}"));
    let mut both = ["Ox", "Cow"].map(|n| Choice::Target(t.target(n)));
    both.sort_by_key(|c| format!("{c:?}"));
    assert_eq!(can, both);
}
