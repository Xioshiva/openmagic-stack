//! Votes (rule 701.38) with older rules: copies, controlled players, sources that are gone,
//! extra votes in votes for permanents, and votes on the turn of somebody else.

use crate::picking::{choose, names};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn word(w: &str) -> Choice {
    Choice::Word(w.into())
}
/// One life for each vote for "life", one card for each other vote.
fn effects() -> Json {
    json!([
        {"vote": {"for": {"words": ["life", "card"]}}},
        {"gain_life": {"amount": {"votes": "life"}}},
        {"draw": {"count": {"votes": "card"}}}
    ])
}
fn law(name: &str, rules: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"rules_for": {"rules": rules}}]}),
    )
}
/// Who votes now, and who says how.
fn voter(t: &Table) -> (PlayerId, PlayerId) {
    match t.kind() {
        DecisionKind::Vote { player, .. } => (*player, t.asked_player()),
        k => panic!("{k:?}"),
    }
}
fn all_say(t: &mut Table, w: &str) -> Vec<PlayerId> {
    let mut who = vec![];
    while t.asked() == "vote" {
        who.push(voter(t).0);
        t.submit(word(w));
    }
    who
}

/// The controller votes first, whoever's turn it is, but "each player sacrifices" begins with
/// the active player (rules 701.38a and 101.4).
#[test]
fn starting_with_you_is_not_the_active_player() {
    let edict = json!([{"sacrifice": {"what": {"type": "creature"}, "who": "each_player"}}]);
    let cards = vec![
        instant("Vote", &[], effects()),
        instant("Edict", &[], edict),
        creature("Bear", 2, 2),
        creature("Ox", 2, 4),
    ];
    let mut t = game(cards)
        .players(4)
        .field(A, &["Bear", "Ox"])
        .field(B, &["Bear", "Ox"])
        .hand(C, &["Vote", "Edict"])
        .start();
    t.cast(C, "Vote", &[]);
    t.resolve();
    assert_eq!(all_say(&mut t, "life"), [C, D, A, B]);
    assert_eq!(t.life(C), 24);
    t.cast(C, "Edict", &[]);
    t.resolve();
    assert_eq!(t.asked_player(), A);
}

/// A copy has a vote of its own, and the votes of the first are not counted again.
#[test]
fn a_copy_votes_again() {
    let twice = json!([{"copy_spell": {"what": {"target": 0}}}]);
    let cards = vec![
        instant("Vote", &[], effects()),
        instant("Twice", &[json!({"spell": "any"})], twice),
    ];
    let mut t = game(cards).hand(A, &["Vote"]).hand(B, &["Twice"]).start();
    t.cast(A, "Vote", &[]);
    let vote = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Twice", &[vote]);
    t.resolve();
    // The copy is B's, so B votes first.
    t.resolve();
    assert_eq!(all_say(&mut t, "life"), [B, A]);
    assert_eq!((t.life(A), t.life(B)), (20, 22));
    t.resolve();
    assert_eq!(all_say(&mut t, "card"), [A, B]);
    assert_eq!((t.life(A), t.hand_size(A)), (20, 2));
}

/// Two votes in one spell: what the later one is about doesn't mix with the first.
#[test]
fn two_votes_in_one_spell() {
    let all = |what: &str| json!({"vote": {"for": {"objects": {"each": {"type": what}}}}});
    let spell = json!([all("creature"), {"exile": "most_voted"}, all("artifact"), {"exile": "most_voted"}]);
    let cards = vec![
        instant("Judge", &[], spell),
        creature("Bear", 2, 2),
        creature("Ox", 2, 4),
        card("Cup", json!({"types": ["artifact"]})),
        card("Bell", json!({"types": ["artifact"]})),
    ];
    let mut t = game(cards)
        .field(B, &["Bear", "Ox", "Cup", "Bell"])
        .hand(A, &["Judge"])
        .start();
    t.cast(A, "Judge", &[]);
    t.resolve();
    choose(&mut t, "Bear");
    choose(&mut t, "Bear");
    assert!(t.in_exile("Bear"));
    assert_eq!(names(&t), ["Bell", "Cup"]);
    choose(&mut t, "Cup");
    choose(&mut t, "Bell");
    assert!(t.in_exile("Cup") && t.in_exile("Bell") && t.lives("Ox"));
}

/// With one more vote a single player can make a tie, and the same thing can get both votes.
#[test]
fn one_more_vote_for_permanents() {
    let judge = json!([{"vote": {"for": {"objects": {"each": {"type": "creature"}}}}}, {"exile": "most_voted"}]);
    let cards = || {
        vec![
            instant("Judge", &[], judge.clone()),
            law("Two", json!([{"extra_vote": {}}])),
            creature("Bear", 2, 2),
            creature("Ox", 2, 4),
        ]
    };
    let run = |votes: [&str; 3]| {
        let mut t = game(cards())
            .field(A, &["Two", "Ox"])
            .field(B, &["Bear"])
            .hand(A, &["Judge"])
            .start();
        t.cast(A, "Judge", &[]);
        t.resolve();
        for v in votes {
            choose(&mut t, v);
        }
        (t.in_exile("Bear"), t.in_exile("Ox"))
    };
    assert_eq!(run(["Bear", "Bear", "Ox"]), (true, false));
    assert_eq!(run(["Bear", "Ox", "Ox"]), (false, true));

    // With only one creature there is nothing to ask.
    let mut t = game(cards()).field(B, &["Bear"]).hand(A, &["Judge"]).start();
    t.cast_and_resolve(A, "Judge", &[]);
    assert!(t.in_exile("Bear") && t.has_priority());
}

/// The creature that brings the vote can be gone: everybody votes all the same (ruling on
/// Capital Punishment and its kind), and only counters on it do nothing.
#[test]
fn the_source_is_gone() {
    let vote = json!([
        {"vote": {"for": {"words": ["grow", "card"]}}},
        {"put_counters": {"on": "this", "kind": "+1/+1", "count": {"votes": "grow"}}},
        {"draw": {"count": {"votes": "card"}}}
    ]);
    let cards = vec![
        with(
            creature("Envoy", 1, 1),
            json!({"abilities": [trigger(json!({"enters": "this"}), vote)]}),
        ),
        instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}])),
    ];
    let mut t = game(cards).hand(A, &["Envoy"]).hand(B, &["Kill"]).start();
    t.cast(A, "Envoy", &[]);
    t.resolve();
    let envoy = t.target("Envoy");
    t.cast(B, "Kill", &[envoy]);
    t.resolve();
    t.resolve();
    assert_eq!((voter(&t).0, t.options().len()), (A, 2));
    t.submit(word("grow"));
    t.submit(word("card"));
    assert!(t.in_graveyard(A, "Envoy"));
    assert_eq!(t.hand_size(A), 1);
}

/// Who controls a player votes for them (rule 724.3), but it is still that player's vote. With
/// "you choose how each player votes" the player who chooses can be a controlled one too.
#[test]
fn votes_of_a_controlled_player() {
    let mind = json!([{"control_player": {"who": {"target": 0}, "during": "next_turn"}}]);
    let trick =
        json!([{"rules_for": {"who": "each_player", "rules": ["votes_chosen_by_you"], "until": "end_of_turn"}}]);
    let each = json!([{"vote": {"for": {"words": ["life", "none"]}}}, {"gain_life": {"who": {"voters": "life"}, "amount": 1}}]);
    let cards = vec![
        instant("Mind", &[json!({"player": "any"})], mind),
        instant("Trick", &[], trick),
        instant("Vote", &[], each),
    ];
    let mut t = game(cards)
        .players(3)
        .hand(A, &["Mind"])
        .hand(B, &["Trick", "Vote", "Vote"])
        .start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    t.go_to_turn(2, Step::PrecombatMain);
    let cast = |t: &mut Table, name: &str| {
        t.give_priority(B);
        let id = t.in_hand(B, name);
        t.submit(Choice::Cast(id));
        t.resolve();
    };
    cast(&mut t, "Vote");
    assert_eq!(voter(&t), (B, A));
    t.submit(word("life"));
    assert_eq!(voter(&t), (C, C));
    t.submit(word("none"));
    assert_eq!(voter(&t), (A, A));
    t.submit(word("none"));
    assert_eq!([A, B, C].map(|p| t.life(p)), [20, 21, 20]);

    cast(&mut t, "Trick");
    cast(&mut t, "Vote");
    for p in [B, C, A] {
        assert_eq!(voter(&t), (p, A));
        t.submit(word("life"));
    }
    assert_eq!([A, B, C].map(|p| t.life(p)), [21, 22, 21]);
}

/// "For each vote": who votes twice for the same thing gets it twice, also as an extra turn.
#[test]
fn once_for_each_vote() {
    let deal = json!([
        {"vote": {"for": {"words": ["time", "coin"]}}},
        {"repeat": {"times": {"votes": "time"}, "do": [{"extra_turn": "you"}]}},
        {"for_each": {"of": {"voters": "coin"}, "do": [{"create_token": {"token": "Coin", "who": "that_player"}}]}}
    ]);
    let cards = vec![
        instant("Deal", &[], deal),
        law("Two", json!([{"extra_vote": {}}])),
        card("Coin", json!({"types": ["artifact"], "token": true})),
    ];
    let mut t = game(cards).players(3).field(B, &["Two"]).hand(A, &["Deal"]).start();
    t.cast(A, "Deal", &[]);
    t.resolve();
    for w in ["time", "coin", "coin", "time"] {
        t.submit(word(w));
    }
    let coins = t.all_on_field("Coin");
    assert_eq!(
        coins.iter().map(|c| t.game.controller(*c)).collect::<Vec<_>>(),
        [Some(B); 2]
    );
    let mut whose = vec![];
    for turn in 2..=4 {
        t.go_to_turn(turn, Step::Upkeep);
        whose.push(t.game.active_player());
    }
    assert_eq!(whose, [A, A, B]);
}

/// "Whenever players finish voting" waits until the spell with the vote has resolved, and it
/// triggers for each vote. A spell that is countered has none.
#[test]
fn after_the_vote() {
    let keeper = trigger(
        json!("players_finish_voting"),
        json!([{"gain_life": {"amount": {"votes": "card"}}}]),
    );
    let cards = vec![
        instant("Vote", &[], effects()),
        instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}])),
        card("Clerk", json!({"types": ["enchantment"], "abilities": [keeper]})),
    ];
    let mut t = game(cards)
        .field(B, &["Clerk", "Clerk"])
        .hand(A, &["Vote", "Vote"])
        .hand(B, &["No"])
        .start();
    t.cast(A, "Vote", &[]);
    t.resolve();
    t.submit(word("card"));
    t.submit(word("card"));
    assert_eq!((t.hand_size(A), t.life(B), t.game.stack().len()), (3, 20, 2));
    t.resolve_all();
    assert_eq!(t.life(B), 24);
    t.cast(A, "Vote", &[]);
    let vote = Target::Object(t.game.stack()[0].id);
    t.cast(B, "No", &[vote]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 24));
}

/// Cards in a graveyard can be voted for as well, and a player who has lost votes no more.
#[test]
fn cards_and_players_that_are_there() {
    let pile = json!({"cards_in": {"zone": "graveyard", "who": "you", "filter": {"type": "creature"}}});
    let back = json!([{"vote": {"for": {"objects": pile}}}, {"return_to_hand": "most_voted"}]);
    let mob = json!([{"vote": {"for": "players"}}, {"lose_life": {"who": "voted", "amount": 1}}]);
    let cards = vec![
        instant("Back", &[], back),
        instant("Mob", &[], mob),
        creature("Bear", 2, 2),
        creature("Ox", 2, 4),
    ];
    let mut s = game(cards).players(4).hand(A, &["Back", "Mob"]);
    s.seat(A).graveyard = vec!["Bear".into(), "Ox".into(), "Mob".into()];
    let mut t = s.start();
    t.leave(C);
    t.cast(A, "Back", &[]);
    t.resolve();
    for name in ["Ox", "Bear", "Ox"] {
        assert_eq!(names(&t), ["Bear", "Ox"]);
        choose(&mut t, name);
    }
    assert!(t.holds(A, "Ox") && t.in_graveyard(A, "Bear"));
    t.cast(A, "Mob", &[]);
    t.resolve();
    assert_eq!(t.options(), [A, B, D].map(Choice::Player));
    for p in [B, B, D] {
        t.submit(Choice::Player(p));
    }
    // Everybody who got a vote, however many there were.
    assert_eq!([A, B, D].map(|p| t.life(p)), [20, 19, 19]);
}
