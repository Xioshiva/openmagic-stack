//! Controlling another player (rule 724).

use crate::picking::{cards, choose, names};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn does(name: &str, targets: &[Json], effects: Json) -> Json {
    instant(name, targets, effects)
}
fn control(who: Json) -> Json {
    json!([{"control_player": {"who": who, "during": "next_turn"}}])
}
/// "You control target player during that player's next turn."
fn mind(name: &str) -> Json {
    does(name, &[json!({"player": "any"})], control(json!({"target": 0})))
}
fn all() -> Vec<Json> {
    let mut all = cards();
    all.extend([
        mind("Mind"),
        mind("Second Mind"),
        does("Draw", &[], json!([{"draw": {"amount": 1}}])),
        does("Gain", &[], json!([{"gain_life": {"amount": 1}}])),
        does(
            "Burn",
            &[json!({"player": "any"})],
            json!([{"damage": {"to": {"target": 0}, "amount": 1}}]),
        ),
        does("Again", &[], json!([{"extra_turn": "you"}])),
        does(
            "Skip",
            &[json!({"player": "any"})],
            json!([{"skip_turn": {"target": 0}}]),
        ),
    ]);
    all
}
/// Who makes the decisions of this player.
fn master(t: &Table, p: PlayerId) -> PlayerId {
    t.game.master_of(p)
}
/// Whose decision it is, and who makes it.
fn both_of(t: &Table) -> (PlayerId, PlayerId) {
    (t.player_to_act(), t.asked_player())
}
fn hand_seen_by(t: &Table, viewer: PlayerId, owner: PlayerId) -> Vec<String> {
    let view = t.game.view(viewer);
    let theirs = view
        .looking_at
        .iter()
        .filter(|c| c.zone == Zone::Hand && c.owner == owner);
    let mut all: Vec<String> = theirs.map(|c| c.now.name.clone()).collect();
    all.sort();
    all
}

/// Rule 724.1: the whole turn, and only that turn. 724.5: every choice, with the
/// cards of the player who is controlled.
#[test]
fn the_next_turn_of_another_player() {
    let mut t = game(all())
        .hand(A, &["Mind", "Gain"])
        .hand(B, &["Burn", "Bear"])
        .field(B, &["Ox"])
        .start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    assert_eq!(master(&t, B), B, "their next turn has not begun");
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((master(&t, B), master(&t, A)), (A, A));
    assert_eq!(t.game.active_player(), B, "B is still the active player");
    assert_eq!(both_of(&t), (B, A));
    let d = t.game.decision().unwrap();
    assert_eq!(t.game.question(d), "For Player 2: What do you do?");
    t.to(Step::PrecombatMain);
    // A lets them burn themselves, and answers it with an own spell.
    t.cast(B, "Burn", &[Target::Player(B)]);
    assert_eq!(t.life(B), 20);
    t.cast(A, "Gain", &[]);
    t.resolve();
    assert_eq!((t.life(A), t.life(B)), (21, 20));
    t.resolve();
    assert_eq!((t.life(A), t.life(B)), (21, 19));
    // The Bear costs mana that B doesn't have. A's lands would be no help.
    assert!(!t.castable("Bear"));
    t.attack_what(Target::Player(A), &["Ox"]);
    assert_eq!(t.life(A), 21);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.life(A), 18);
    assert_eq!(master(&t, B), B);
    t.give_priority(B);
    assert_eq!(both_of(&t), (B, B));
    t.go_to_turn(4, Step::Upkeep);
    assert_eq!(master(&t, B), B);
}

/// Rule 724.4: what the controlled player sees, and nothing from outside the game.
#[test]
fn their_cards_are_visible() {
    let mut s = game(all()).hand(A, &["Mind"]).hand(B, &["Bear", "Cow"]);
    s.seat(B).sideboard = vec!["Ghost".into()];
    let mut t = s.players(3).start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    assert!(hand_seen_by(&t, A, B).is_empty());
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(hand_seen_by(&t, A, B), ["Bear", "Cow"]);
    assert!(hand_seen_by(&t, C, B).is_empty());
    assert!(hand_seen_by(&t, B, A).is_empty(), "it works in one direction");
    let summary = |t: &Table, p: PlayerId| t.game.view(C).players[p.0 as usize].controlled_by;
    assert_eq!((summary(&t, B), summary(&t, A)), (Some(A), None));
    assert!(t.game.view(A).looking_at.iter().all(|c| c.now.name != "Ghost"));
    t.go_to_turn(3, Step::Upkeep);
    assert!(hand_seen_by(&t, A, B).is_empty());
    assert_eq!(summary(&t, B), None);
}

/// Rule 724.4: a wish made for somebody else finds nothing.
#[test]
fn nothing_from_outside_the_game() {
    let wish = does(
        "Wish",
        &[],
        json!([
            {"pick": {"from": {"cards_in": {"zone": "outside", "who": "you", "filter": "any"}}, "up_to": true, "reveal": true}},
            {"return_to_hand": "picked"}
        ]),
    );
    for controlled in [false, true] {
        let mut s = game([all(), vec![wish.clone()]].concat())
            .hand(A, &["Mind"])
            .hand(B, &["Wish"]);
        s.seat(B).sideboard = vec!["Ghost".into()];
        let mut t = s.start();
        if controlled {
            t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
        }
        t.go_to_turn(2, Step::Upkeep);
        t.cast(B, "Wish", &[]);
        t.resolve();
        assert_eq!(t.has_priority(), controlled);
        if !controlled {
            choose(&mut t, "Ghost");
        }
        assert_eq!(t.holds(B, "Ghost"), !controlled);
    }
}

/// Rule 724.1a: the last one that was created works.
#[test]
fn the_last_one_overwrites_the_others() {
    for (first, last) in [(A, C), (C, A)] {
        let mut t = game(all())
            .players(3)
            .hand(A, &["Mind"])
            .hand(C, &["Second Mind"])
            .start();
        let card = |p: PlayerId| if p == A { "Mind" } else { "Second Mind" };
        for p in [first, last] {
            t.cast(p, card(p), &[Target::Player(B)]);
            t.resolve();
        }
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!(master(&t, B), last);
        t.go_to_turn(3, Step::Upkeep);
        assert_eq!(master(&t, B), B, "the other one is gone as well");
    }
}

/// Rule 724.1b: it waits if the turn is skipped.
#[test]
fn a_skipped_turn_does_not_count() {
    let mut t = game(all()).hand(A, &["Mind", "Skip"]).start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    t.cast_and_resolve(A, "Skip", &[Target::Player(B)]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.game.active_player(), master(&t, B)), (A, B));
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!((t.game.active_player(), master(&t, B)), (B, A));
}

/// An extra turn is a next turn too.
#[test]
fn an_extra_turn_is_the_next_one() {
    let mut t = game(all()).hand(A, &["Mind"]).hand(B, &["Again"]).start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    t.cast(B, "Again", &[]);
    t.resolve();
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.game.active_player(), master(&t, B)), (B, A));
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!((t.game.active_player(), master(&t, B)), (B, B));
}

/// "After that turn, that player takes an extra turn."
#[test]
fn they_get_a_turn_of_their_own_after_it() {
    let effects = json!([{"control_player": {"who": {"target": 0}, "during": "next_turn", "extra_turn": true}}]);
    let mut t = game([all(), vec![does("End", &[json!({"player": "any"})], effects)]].concat())
        .hand(A, &["End"])
        .start();
    t.cast_and_resolve(A, "End", &[Target::Player(B)]);
    for (turn, active, by) in [(2, B, A), (3, B, B), (4, A, B)] {
        t.go_to_turn(turn, Step::Upkeep);
        assert_eq!((t.game.active_player(), master(&t, B)), (active, by), "turn {turn}");
    }
}

/// Only while they are in combat.
#[test]
fn only_one_combat_phase() {
    let effects = json!([{"control_player": {"who": {"target": 0}, "during": "next_combat"}}]);
    let mut t = game([all(), vec![does("Charge", &[json!({"player": "any"})], effects)]].concat())
        .hand(A, &["Charge"])
        .field(B, &["Ox"])
        .start();
    t.cast_and_resolve(A, "Charge", &[Target::Player(B)]);
    t.to(Step::BeginCombat);
    assert_eq!(master(&t, B), B, "it is the combat phase of A");
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(master(&t, B), B);
    t.go_to_attackers();
    assert_eq!(both_of(&t), (B, A));
    t.submit(Choice::Done);
    t.to(Step::PostcombatMain);
    assert_eq!(master(&t, B), B);
    t.go_to_turn(4, Step::BeginCombat);
    assert_eq!(master(&t, B), B);
}

/// The one who controls you makes the decisions that you make for others. Two
/// players who control each other would decide for themselves again.
#[test]
fn one_after_the_other() {
    // B's turn is controlled by C. During it, A controls C.
    let now = |name: &str| {
        does(
            name,
            &[json!({"player": "any"})],
            json!([{"control_player": {"who": {"target": 0}, "during": "next_combat"}}]),
        )
    };
    let mut t = game([all(), vec![now("Now")]].concat())
        .players(3)
        .hand(C, &["Mind"])
        .hand(A, &["Now", "Mind"])
        .start();
    t.cast(C, "Mind", &[Target::Player(B)]);
    t.resolve();
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((master(&t, B), t.asked_player()), (C, C));
    assert_eq!(hand_seen_by(&t, C, B).len(), t.hand_size(B));
    // A player's own next turn works the same way.
    t.cast(A, "Mind", &[Target::Player(A)]);
    t.resolve();
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!((master(&t, B), master(&t, C)), (B, C));
    t.go_to_turn(4, Step::Upkeep);
    assert_eq!((t.game.active_player(), master(&t, A)), (A, A), "rule 724.9");
}

/// Rule 724.6: only the player themselves can concede. Without the one who
/// controls them, everybody decides for themselves again.
#[test]
fn whoever_controls_them_leaves() {
    let mut t = game(all()).players(3).hand(A, &["Mind"]).start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(both_of(&t), (B, A));
    t.leave(A);
    assert_eq!(master(&t, B), B);
    assert_eq!(both_of(&t), (B, B));
    t.leave(B);
    assert_eq!(t.game.result(), Some(GameResult::Won(C)));
}

/// A game that is saved in between goes on the same way.
#[test]
fn it_is_saved() {
    let mut t = game(all()).hand(A, &["Mind"]).field(B, &["Ox"]).start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    t.go_to_turn(2, Step::PrecombatMain);
    let text = serde_json::to_string(&t.game).unwrap();
    let mut again: Game = serde_json::from_str(&text).unwrap();
    again.attach_db(t.game.db().clone()).unwrap();
    assert_eq!(again.master_of(B), A);
}

/// "You control your opponents while they're searching their libraries. While an
/// opponent is searching their library, they exile each card they find. You may
/// play those cards for as long as they remain exiled, and you may spend mana as
/// though it were mana of any color to cast them."
fn agent(name: &str) -> Json {
    let rules = json!(["controlled_while_searching", "exiles_what_they_find"]);
    let own = json!({"rules_for": {"who": "each_opponent", "rules": rules}});
    with(creature(name, 3, 2), json!({"abilities": [own]}))
}
fn tutor() -> Json {
    let search = json!({"search": {"what": {"type": "creature"}, "to": "hand"}});
    does("Tutor", &[], json!([search]))
}

#[test]
fn while_they_search() {
    let mut t = game([all(), vec![agent("Agent"), tutor(), mana_rock("Ruby", "{R}")]].concat())
        .field(A, &["Agent", "Ruby"])
        .hand(B, &["Tutor"])
        .on_top(B, &["Pebble", "Cow", "Ox"])
        .start();
    t.cast(B, "Tutor", &[]);
    assert_eq!(both_of(&t).1, both_of(&t).0);
    t.resolve();
    assert_eq!(t.asked(), "search");
    assert_eq!(both_of(&t), (B, A));
    assert_eq!(names(&t), ["Cow", "Ox"]);
    choose(&mut t, "Cow");
    assert!(t.in_exile("Cow") && !t.holds(B, "Cow"));
    assert_eq!(master(&t, B), B, "only while they search");
    // It costs {1}, or any color of mana.
    t.give_priority(A);
    assert!(t.castable("Cow"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.give_priority(A);
    t.cast_by(A, "Cow", "");
    t.resolve_all();
    let cow = t.object("Cow");
    assert_eq!(
        (cow.owner, cow.zone, t.now("Cow").controller),
        (B, Zone::Battlefield, A)
    );
}

/// Nobody has to find something, and it is only about their own library.
#[test]
fn other_searches() {
    let theirs = json!({"search": {"who": {"target": 0}, "what": {"type": "creature"}, "to": "hand"}});
    let both = does("Both", &[json!({"player": "any"})], json!([theirs]));
    let mut t = game([all(), vec![agent("Agent"), tutor(), both]].concat())
        .field(A, &["Agent"])
        .hand(B, &["Tutor", "Both"])
        .hand(A, &["Tutor"])
        .on_top(A, &["Cow"])
        .on_top(B, &["Ox", "Bear"])
        .start();
    t.cast(B, "Tutor", &[]);
    t.resolve();
    t.submit(Choice::Done);
    assert!(t.has_priority() && t.hand_size(B) == 1);
    t.cast(A, "Tutor", &[]);
    t.resolve();
    assert_eq!(both_of(&t), (A, A));
    choose(&mut t, "Cow");
    assert!(t.holds(A, "Cow"));
    // Whoever has to search their library: here B again.
    t.cast(B, "Both", &[Target::Player(B)]);
    t.resolve();
    assert_eq!(both_of(&t), (B, A));
    choose(&mut t, "Ox");
    assert!(t.in_exile("Ox"));
}

/// With two of them the later one decides, and takes it.
#[test]
fn two_agents() {
    let mut t = game([all(), vec![agent("Agent"), agent("Spy"), tutor()]].concat())
        .players(3)
        .field(A, &["Agent"])
        .hand(C, &["Spy"])
        .hand(B, &["Tutor"])
        .on_top(B, &["Pebble", "Cow"])
        .start();
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast(C, "Spy", &[]);
    t.resolve();
    t.cast(B, "Tutor", &[]);
    t.resolve();
    assert_eq!(both_of(&t), (B, C));
    choose(&mut t, "Cow");
    let exile = &t.game.view(A).exile;
    let cow = exile.iter().find(|c| c.now.name == "Cow").unwrap().id;
    let can = |t: &Table, p: PlayerId| t.game.view(p).may_play.iter().any(|(id, _)| *id == cow);
    assert_eq!([A, B, C].map(|p| can(&t, p)), [false, false, true]);
}
