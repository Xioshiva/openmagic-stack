//! Two piles (rule 700.3) with nothing in them, with copies, with controlled
//! players and with permanents that something happens to at the same time.

use crate::picking::choose;
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

const FIRST: &str = "the first pile";
const SECOND: &str = "the second pile";

fn word(t: &mut Table, w: &str) {
    t.submit(Choice::Word(w.into()));
}
/// "Reveal the top three cards. An opponent makes two piles. Put one into your
/// hand and the other into your graveyard."
fn fact() -> Json {
    instant(
        "Fact",
        &[],
        json!([
            {"reveal": {"top_cards": {"count": 3}}},
            {"pick": {"from": "last", "any_number": true, "who": "each_opponent"}},
            {"choose_pile": {}},
            {"return_to_hand": "last"},
            {"put_into_graveyard": "rest"}
        ]),
    )
}
/// "Separate all permanents target player controls into two piles. That player
/// sacrifices the pile of their choice."
fn parting() -> Json {
    let theirs = json!({"each": {"all": [{"type": "creature"}, {"controlled_by": {"target": 0}}]}});
    instant(
        "Parting",
        &[json!({"player": "any"})],
        json!([
            {"pick": {"from": theirs, "any_number": true}},
            {"choose_pile": {"who": {"target": 0}}},
            {"controller_sacrifices": "last"}
        ]),
    )
}
fn play(more: Vec<Json>) -> Setup {
    let mut all = vec![fact(), parting(), creature("Bear", 2, 2), creature("Wolf", 3, 3)];
    all.extend(more);
    game(all)
}

/// Rule 700.3c: a pile can have nothing in it, and can still be chosen.
#[test]
fn an_empty_pile() {
    for (pile, hand, buried) in [(FIRST, 0, 3), (SECOND, 3, 0)] {
        let mut t = play(vec![]).hand(A, &["Fact"]).start();
        t.cast(A, "Fact", &[]);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("pick", B));
        t.submit(Choice::Done);
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("choose_pile", A));
        word(&mut t, pile);
        assert_eq!((t.hand_size(A), t.game.player(A).graveyard.len()), (hand, buried + 1));
    }
}

/// Without any cards, both piles are empty and nothing happens (609.3).
#[test]
fn nothing_to_separate() {
    let mut t = play(vec![]).library_size(A, 0).hand(A, &["Fact", "Parting"]).start();
    t.cast(A, "Fact", &[]);
    t.resolve();
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    assert_eq!(t.hand_size(A), 1);
    t.cast(A, "Parting", &[Target::Player(B)]);
    t.resolve();
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    assert!(t.game.stack().is_empty());
}

/// A copy makes its own piles from what is left (rule 707.10).
#[test]
fn a_copy_of_it() {
    let twin = instant(
        "Twin",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = play(vec![twin]).hand(A, &["Fact", "Twin"]).start();
    t.cast(A, "Fact", &[]);
    let fact = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Twin", &[fact]);
    t.resolve();
    let library = t.game.player(A).library.len();
    for n in 1..=2 {
        t.resolve();
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("pick", B));
        let one = t.options().iter().find(|c| matches!(c, Choice::Object(_))).cloned();
        t.submit(one.unwrap());
        t.submit(Choice::Done);
        word(&mut t, SECOND);
        assert_eq!(
            (t.hand_size(A), t.game.player(A).library.len()),
            (2 * n, library - 3 * n)
        );
    }
}

/// Everything in the pile is sacrificed at the same time, and whatever can't be
/// sacrificed stays, although it was in the pile.
#[test]
fn all_at_once() {
    let mourner = with(
        creature("Mourner", 1, 1),
        json!({"abilities": [
            trigger(json!({"dies": {"all": [{"type": "creature"}, {"controller": "you"}]}}), json!([{"gain_life": {"amount": 1}}])),
            {"triggered": {
                "when": {"dies": {"all": [{"type": "creature"}, {"controller": "you"}]}},
                "one_or_more": true,
                "do": {"effects": [{"gain_life": {"amount": 10}}]}
            }}
        ]}),
    );
    let rock = with(
        creature("Stone", 0, 4),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"rule": "cant_be_sacrificed"}]}}]}),
    );
    let mut t = play(vec![mourner, rock])
        .field(B, &["Mourner", "Stone", "Bear", "Wolf"])
        .hand(A, &["Parting"])
        .start();
    t.cast(A, "Parting", &[Target::Player(B)]);
    t.resolve();
    for name in ["Mourner", "Stone", "Bear"] {
        choose(&mut t, name);
    }
    t.submit(Choice::Done);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("choose_pile", B));
    word(&mut t, FIRST);
    t.resolve_all();
    assert!(t.lives("Stone") && t.lives("Wolf") && !t.lives("Bear") && !t.lives("Mourner"));
    assert_eq!(t.life(B), 32);
}

/// Phased-out creatures aren't there (702.26b), and a creature that somebody
/// else controls now isn't "theirs".
#[test]
fn who_is_there() {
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
    let mut t = play(vec![fade, steal, creature("Cat", 1, 1)])
        .field(B, &["Bear", "Wolf", "Cat"])
        .hand(A, &["Fade", "Steal", "Parting"])
        .start();
    let (bear, wolf) = (t.target("Bear"), t.target("Wolf"));
    t.cast_and_resolve(A, "Fade", &[bear]);
    t.cast_and_resolve(A, "Steal", &[wolf]);
    t.cast(A, "Parting", &[Target::Player(B)]);
    t.resolve();
    assert_eq!(crate::picking::names(&t), ["Cat"]);
    choose(&mut t, "Cat");
    if t.asked() == "pick" {
        t.submit(Choice::Done);
    }
    word(&mut t, FIRST);
    assert!(t.lives("Wolf") && !t.lives("Cat"));
}

/// Rule 723.5: whoever controls the player makes and chooses the piles, and sees
/// what that player sees.
#[test]
fn for_somebody_else() {
    let rule = free_sorcery(
        "Rule",
        json!([{"control_player": {"who": {"target": 0}, "during": "next_turn"}}]),
    );
    let mut t = play(vec![rule]).hand(A, &["Rule"]).hand(B, &["Fact"]).start();
    t.cast_and_resolve(A, "Rule", &[Target::Player(B)]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.until(|t| t.player_to_act() == B && t.has_priority());
    t.cast(B, "Fact", &[]);
    t.resolve();
    // A makes the piles as the opponent, and chooses for B.
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("pick", A));
    t.submit(Choice::Done);
    let who = (t.player_to_act(), t.asked_player());
    assert_eq!((t.asked().as_str(), who), ("choose_pile", (B, A)));
    word(&mut t, FIRST);
    assert_eq!(t.game.player(B).graveyard.len(), 4);
}
fn free_sorcery(name: &str, effects: Json) -> Json {
    with(
        instant(name, &[json!({"player": "any"})], effects),
        json!({"types": ["sorcery"]}),
    )
}
