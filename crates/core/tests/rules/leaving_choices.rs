//! Somebody leaves the game while they make a choice for a spell or ability of
//! another player (rule 800.4g), and votes that go on without them.

use crate::picking::{choose, names};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

const TOP: [&str; 3] = ["Cow", "Ghost", "Ox"];

fn top() -> Vec<Json> {
    TOP.iter().map(|n| creature(n, 1, 1)).collect()
}
fn opponent() -> Json {
    json!({"choose": {"what": {"player": "each_opponent"}}})
}
/// "Reveal the top three cards of your library. An opponent separates them into
/// two piles. Put one pile into your hand and the other into your graveyard."
fn facts() -> Json {
    let effects = json!([
        {"reveal": {"top_cards": {"count": 3}}},
        opponent(),
        {"pick": {"who": "chosen_player", "from": "last", "any_number": true}},
        {"choose_pile": {}},
        {"return_to_hand": "last"},
        {"put_into_graveyard": "rest"}
    ]);
    instant("Facts", &[], effects)
}
/// "Look at the top two cards of your library. An opponent looks at them and
/// chooses one. Put it into your graveyard and the other one into your hand."
fn secret() -> Json {
    let effects = json!([
        opponent(),
        {"pick": {"who": "chosen_player", "from": {"top_cards": {"count": 2}}}},
        {"put_into_graveyard": "last"},
        {"return_to_hand": "rest"}
    ]);
    instant("Secret", &[], effects)
}
/// Player A casts it, and B is the opponent who was chosen.
fn begin(name: &str, players: usize) -> Table {
    let mut t = game([top(), vec![facts(), secret(), creature("Mine", 2, 2)]].concat())
        .players(players)
        .on_top(A, &TOP)
        .hand(A, &[name])
        .hand(B, &["Mine"])
        .start();
    t.cast(A, name, &[]);
    t.resolve();
    if players > 2 {
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("choose", A));
        t.submit(Choice::Player(B));
    }
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("pick", B));
    t
}
fn players(t: &Table) -> Vec<PlayerId> {
    let player = |c: &Choice| match c {
        Choice::Player(p) => *p,
        c => panic!("{c:?}"),
    };
    t.options().iter().map(player).collect()
}
/// Saved, and opened again.
fn reopened(t: &mut Table) {
    let text = serde_json::to_string(&t.game).unwrap();
    let db = t.game.db().clone();
    t.game = serde_json::from_str(&text).unwrap();
    t.game.attach_db(db).unwrap();
    assert_eq!(serde_json::to_string(&t.game).unwrap(), text);
}

/// The controller of the spell says which other opponent chooses instead. That
/// player begins anew.
#[test]
fn another_opponent_is_chosen() {
    let mut t = begin("Facts", 4);
    choose(&mut t, "Ox");
    t.leave(B);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("choose", A));
    assert_eq!(players(&t), [C, D]);
    t.submit(Choice::Player(D));
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("pick", D));
    assert_eq!(names(&t), TOP);
    choose(&mut t, "Cow");
    t.submit(Choice::Done);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("choose_pile", A));
    t.submit(Choice::Word("the first pile".into()));
    t.resolve_all();
    assert!(t.holds(A, "Cow") && t.in_graveyard(A, "Ox") && t.in_graveyard(A, "Ghost"));
}

/// With one opponent left there is nothing to say.
#[test]
fn the_only_other_opponent_chooses() {
    let mut t = begin("Facts", 3);
    t.leave(B);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("pick", C));
    assert_eq!(names(&t), TOP);
}

/// The one who was to choose instead leaves too, before or after they are
/// chosen.
#[test]
fn several_players_leave() {
    let mut t = begin("Facts", 4);
    t.leave(B);
    assert_eq!(players(&t), [C, D]);
    t.leave(C);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("pick", D));

    let mut t = begin("Facts", 4);
    t.leave(B);
    t.submit(Choice::Player(C));
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("pick", C));
    t.leave(C);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("pick", D));
}

/// Rule 800.4a: the spell leaves the game with its controller, and nobody
/// chooses for it any more.
#[test]
fn the_controller_leaves() {
    for first in [None, Some(B)] {
        let mut t = begin("Facts", 4);
        if let Some(p) = first {
            t.leave(p);
        }
        t.leave(A);
        assert_eq!(t.asked(), "priority");
        assert!(t.game.stack().is_empty());
    }
}

/// Whoever chooses now sees the cards the choice is about, but nothing else
/// that the one who left could see.
#[test]
fn only_the_cards_it_is_about_are_shown() {
    let mut t = begin("Secret", 4);
    let seen = |t: &Table, p: PlayerId| {
        let of = |c: &CardView| c.now.name.clone();
        let mut all: Vec<String> = t.game.view(p).looking_at.iter().map(of).collect();
        all.sort();
        all
    };
    let two = ["Cow", "Ghost"];
    assert_eq!(seen(&t, B), two);
    t.leave(B);
    assert_eq!(players(&t), [C, D]);
    for p in [A, C, D] {
        assert_eq!(seen(&t, p), [""; 0], "{p}");
    }
    t.submit(Choice::Player(D));
    assert_eq!((t.player_to_act(), names(&t)), (D, two.map(String::from).to_vec()));
    assert_eq!(seen(&t, D), two);
    assert_eq!(seen(&t, A), [""; 0]);
    assert_eq!(seen(&t, C), [""; 0]);
    choose(&mut t, "Ghost");
    t.resolve_all();
    assert!(t.holds(A, "Cow") && t.in_graveyard(A, "Ghost"));
}

/// A game that is saved in the middle of it goes on in the same way.
#[test]
fn it_is_saved() {
    let mut t = begin("Facts", 4);
    t.leave(B);
    reopened(&mut t);
    assert_eq!((t.player_to_act(), players(&t)), (A, vec![C, D]));
    t.submit(Choice::Player(C));
    reopened(&mut t);
    assert_eq!((t.player_to_act(), names(&t).len()), (C, 3));
}

/// Where every opponent chooses something, nobody chooses twice because
/// another one left.
#[test]
fn nobody_chooses_for_one_of_many() {
    let pick = json!({"pick": {"who": "each_opponent", "from": {"top_cards": {"count": 3}}}});
    let each = json!({"for_each": {"of": "each_opponent", "do": [
        {"pick": {"who": "that_player", "from": {"top_cards": {"who": "you", "count": 3}}}}
    ]}});
    let color = json!({"choose": {"what": "color", "who": "each_opponent"}});
    for (first, then) in [(&pick, "pick"), (&each, "pick"), (&color, "choose")] {
        let effects = json!([first, {"draw": {}}]);
        let mut t = game([top(), vec![instant("Many", &[], effects)]].concat())
            .players(4)
            .on_top(A, &TOP)
            .hand(A, &["Many"])
            .start();
        t.cast(A, "Many", &[]);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.player_to_act()), (then, B));
        t.leave(B);
        for p in [C, D] {
            assert_eq!((t.asked().as_str(), t.player_to_act()), (then, p));
            t.submit(t.options()[0].clone());
        }
        assert_eq!((t.asked().as_str(), t.hand_size(A)), ("priority", 1));
    }
}

/// A player who left can't be chosen any more.
#[test]
fn nobody_chooses_a_player_who_left() {
    let hex = json!([opponent(), {"lose_life": {"who": "chosen_player", "amount": 3}}]);
    let begin = |players: usize| {
        let mut t = game(vec![instant("Hex", &[], hex.clone())])
            .players(players)
            .hand(A, &["Hex"])
            .start();
        t.cast(A, "Hex", &[]);
        t.resolve();
        t
    };
    let mut t = begin(4);
    assert_eq!(players(&t), [B, C, D]);
    t.leave(C);
    assert_eq!(players(&t), [B, D]);
    t.submit(Choice::Player(D));
    assert_eq!((t.life(B), t.life(D)), (20, 17));
}

/// Rule 101.4: the vote goes round in the order of the turns, whichever way
/// that is now.
#[test]
fn votes_go_round_the_other_way() {
    let turn = instant("Turn", &[], json!(["reverse_turn_order"]));
    let vote = instant(
        "Vote",
        &[],
        json!([
            {"vote": {"for": {"words": ["life", "death"]}}},
            {"gain_life": {"amount": {"votes": "life"}}}
        ]),
    );
    let mut t = game(vec![turn, vote]).players(4).hand(A, &["Turn", "Vote"]).start();
    t.cast_and_resolve(A, "Turn", &[]);
    t.cast(A, "Vote", &[]);
    t.resolve();
    for p in [A, D, C, B] {
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("vote", p));
        t.submit(Choice::Word("life".into()));
    }
    assert_eq!(t.life(A), 24);
}

/// Votes for a spell whose controller left are not made any more.
#[test]
fn no_vote_goes_on_without_its_spell() {
    let vote = instant("Vote", &[], json!([{"vote": {"for": {"words": ["life", "death"]}}}]));
    let mut t = game(vec![vote]).players(3).hand(A, &["Vote"]).start();
    t.cast(A, "Vote", &[]);
    t.resolve();
    t.submit(Choice::Word("life".into()));
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("vote", B));
    t.leave(A);
    assert_eq!(t.asked(), "priority");
}

/// "Two target creatures of an opponent's choice": who chose one already is
/// gone, so another opponent chooses both.
#[test]
fn another_opponent_chooses_the_targets() {
    let what = json!({"permanent": {"type": "creature"}});
    let fall = json!({"types": ["instant"], "spell": {
        "targets": [{"what": what, "min": 2, "max": 2, "chosen_by": "each_opponent"}],
        "effects": [{"destroy": {"target": 0}}]
    }});
    let cards = [top(), vec![card("Fall", fall)]].concat();
    for (seats, others) in [(4, vec![C, D]), (3, vec![C])] {
        let mut t = game(cards.clone())
            .players(seats)
            .field(A, &TOP)
            .hand(A, &["Fall"])
            .start();
        t.submit(Choice::Cast(t.in_hand(A, "Fall")));
        t.submit(Choice::Player(B));
        let aim = |t: &mut Table, who: PlayerId, name: &str| {
            assert_eq!((t.asked().as_str(), t.player_to_act()), ("choose_target", who));
            t.submit(Choice::Target(t.target(name)));
        };
        aim(&mut t, B, "Cow");
        t.leave(B);
        reopened(&mut t);
        if others.len() > 1 {
            assert_eq!((t.asked().as_str(), t.player_to_act()), ("choose", A));
            assert_eq!(players(&t), others);
            t.submit(Choice::Player(C));
        }
        aim(&mut t, C, "Ghost");
        aim(&mut t, C, "Ox");
        while !t.has_priority() {
            t.submit(t.options()[0].clone());
        }
        t.resolve();
        assert!(t.lives("Cow") && !t.lives("Ghost") && !t.lives("Ox"));
    }
}

/// The creature's controller chooses, and that is the one who left: then it is
/// up to another opponent, and without a target nothing happens.
#[test]
fn the_player_it_was_up_to_left() {
    let theirs = json!({"permanent": {"all": [{"type": "creature"}, {"controlled_by": "chosen_player"}]}});
    let fall = json!({"types": ["instant"], "spell": {
        "targets": [{"what": theirs, "chosen_by": "each_opponent"}],
        "effects": [{"destroy": {"target": 0}}]
    }});
    let mut t = game([top(), vec![card("Fall", fall)]].concat())
        .players(3)
        .field(B, &["Cow"])
        .hand(A, &["Fall"])
        .start();
    t.submit(Choice::Cast(t.in_hand(A, "Fall")));
    if t.asked() == "choose_target" {
        assert_eq!(t.player_to_act(), B);
    }
    t.leave(B);
    while !t.has_priority() {
        assert_ne!(t.player_to_act(), B);
        t.submit(t.options()[0].clone());
    }
}

/// Somebody who helps to pay leaves before or after they said how much. Then
/// it has to be paid without them, or with somebody else's help.
#[test]
fn a_helper_leaves() {
    let big = json!({"types": ["instant"], "cost": "{2}{R}", "keywords": ["assist"],
        "spell": {"effects": [{"gain_life": {"amount": 3}}]}});
    let cards = vec![mana_rock("Ruby", "{R}"), card("Big", big)];
    for says in [false, true] {
        let mut t = game(cards.clone())
            .players(3)
            .field(A, &["Ruby", "Ruby", "Ruby"])
            .field(B, &["Ruby", "Ruby", "Ruby"])
            .field(C, &["Ruby", "Ruby", "Ruby"])
            .hand(A, &["Big"])
            .start();
        t.submit(Choice::Cast(t.in_hand(A, "Big")));
        t.submit(Choice::Target(Target::Player(B)));
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("assist", B));
        if says {
            t.submit(Choice::Number(2));
            assert_eq!((t.asked().as_str(), t.player_to_act()), ("pay_mana", B));
        }
        t.leave(B);
        reopened(&mut t);
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("assist", A));
        assert_eq!(t.options(), [Choice::Done, Choice::Target(Target::Player(C))]);
        t.submit(Choice::Done);
        t.submit(Choice::AutoPay);
        let all = t.all_on_field("Ruby");
        let tapped = all.iter().filter(|id| t.game.object(**id).unwrap().tapped);
        assert_eq!(tapped.count(), 3, "all of it is paid");
        t.resolve();
        assert_eq!(t.life(A), 23);
    }
}
