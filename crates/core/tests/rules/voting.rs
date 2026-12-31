//! Votes (rule 701.38).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn word(w: &str) -> Choice {
    Choice::Word(w.into())
}
/// One life for each vote for "life", one damage to each opponent for the others.
fn council(name: &str, more: Json) -> Json {
    let mut vote = json!({"for": {"words": ["life", "death"]}});
    vote.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let effects = json!([
        { "vote": vote },
        {"gain_life": {"amount": {"votes": "life"}}},
        {"lose_life": {"who": "each_opponent", "amount": {"votes": "death"}}}
    ]);
    instant(name, &[], effects)
}
/// "Choose a creature by vote. Exile each that has the most votes or is tied."
fn judgment() -> Json {
    let all = json!({"each": {"type": "creature"}});
    instant(
        "Judge",
        &[],
        json!([{"vote": {"for": {"objects": all}}}, {"exile": "most_voted"}]),
    )
}
fn law(name: &str, rules: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"rules_for": {"rules": rules}}]}),
    )
}
fn begin(t: &mut Table, name: &str) {
    let by = [A, B, C].into_iter().find(|p| t.holds(*p, name)).unwrap();
    t.cast(by, name, &[]);
    t.resolve();
}
/// Who votes now, and who says how.
fn voter(t: &Table) -> (PlayerId, PlayerId) {
    match t.kind() {
        DecisionKind::Vote { player, .. } => (*player, t.asked_player()),
        k => panic!("{k:?}"),
    }
}
fn known(t: &Table) -> usize {
    match t.kind() {
        DecisionKind::Vote { votes, .. } => votes.len(),
        k => panic!("{k:?}"),
    }
}

/// Rule 701.38a: the controller votes first, then the others in turn order, and
/// everybody sees the votes so far.
#[test]
fn in_turn_order_from_the_controller() {
    let mut t = game(vec![council("Vote", json!({}))])
        .players(3)
        .hand(B, &["Vote"])
        .start();
    begin(&mut t, "Vote");
    for (i, (who, vote)) in [(B, "life"), (C, "death"), (A, "life")].into_iter().enumerate() {
        assert_eq!((voter(&t), known(&t)), ((who, who), i));
        assert_eq!(t.options(), [word("life"), word("death")]);
        t.submit(word(vote));
    }
    assert_eq!([A, B, C].map(|p| t.life(p)), [19, 22, 19]);
}

/// In a secret vote nobody knows what the others said.
#[test]
fn a_secret_vote() {
    let mut t = game(vec![council("Vote", json!({"secret": true}))])
        .players(3)
        .hand(A, &["Vote"])
        .start();
    begin(&mut t, "Vote");
    for _ in 0..3 {
        assert_eq!(known(&t), 0);
        let told = |e: &Event| matches!(e, Event::Voted { .. });
        assert!(!t.log.iter().any(told));
        t.submit(word("life"));
    }
    assert_eq!(t.life(A), 23);
    let told = t.log.iter().filter(|e| matches!(e, Event::Voted { .. })).count();
    assert_eq!(told, 3);
}

/// All that are tied for the most votes are chosen, and votes are no targets
/// (hexproof).
#[test]
fn most_votes_or_tied() {
    let cards = || {
        let shy = keywords(creature("Shy", 2, 2), &["hexproof"]);
        vec![judgment(), shy, creature("Bear", 2, 2), creature("Ox", 2, 2)]
    };
    let run = |votes: [&str; 3]| {
        let mut t = game(cards())
            .players(3)
            .field(B, &["Shy", "Bear", "Ox"])
            .hand(A, &["Judge"])
            .start();
        begin(&mut t, "Judge");
        for v in votes {
            let id = t.on_field(v);
            t.submit(Choice::Object(id));
        }
        let gone = ["Shy", "Bear", "Ox"].into_iter().filter(|n| t.in_exile(n));
        gone.collect::<Vec<_>>()
    };
    assert_eq!(run(["Shy", "Bear", "Shy"]), ["Shy"]);
    assert_eq!(run(["Shy", "Bear", "Ox"]), ["Shy", "Bear", "Ox"]);

    // Nothing to vote for.
    let mut t = game(cards()).players(3).hand(A, &["Judge"]).start();
    t.cast_and_resolve(A, "Judge", &[]);
    assert!(t.has_priority());
}

/// Rule 701.38b: more votes are all at the same time as the first one.
#[test]
fn more_votes() {
    let cards = vec![
        council("Vote", json!({})),
        law("Always", json!([{"extra_vote": {}}])),
        law("Maybe", json!([{"extra_vote": {"optional": true}}])),
    ];
    let mut t = game(cards)
        .players(3)
        .field(A, &["Maybe", "Maybe"])
        .field(B, &["Always"])
        .hand(A, &["Vote"])
        .start();
    begin(&mut t, "Vote");
    let mut order = vec![];
    while !t.has_priority() {
        let who = voter(&t).0;
        let can_stop = t.options().contains(&Choice::Done);
        order.push((who, can_stop));
        // A votes twice and leaves the third one out.
        let c = if order == [(A, false), (A, true), (A, true)] {
            Choice::Done
        } else {
            word("life")
        };
        t.submit(c);
    }
    let expected = [(A, false), (A, true), (A, true), (B, false), (B, false), (C, false)];
    assert_eq!(order, expected);
    assert_eq!(t.life(A), 25);
}

/// "You choose how each player votes this turn": the votes are still theirs.
#[test]
fn somebody_else_says_how() {
    let effects =
        json!([{"rules_for": {"who": "each_player", "rules": ["votes_chosen_by_you"], "until": "end_of_turn"}}]);
    let keeper = json!({"lose_life": {"amount": 2, "who": {"players_who": ["each_opponent", {"are_among": ["whom", "voted_differently"]}]}}});
    let keeper = card(
        "Keeper",
        json!({"types": ["enchantment"], "abilities": [trigger(json!("players_finish_voting"), json!([keeper]))]}),
    );
    let cards = vec![
        council("Vote", json!({})),
        instant("Trick", &[], effects),
        law("Maybe", json!([{"extra_vote": {"optional": true}}])),
        keeper,
    ];
    let mut t = game(cards)
        .players(3)
        .field(A, &["Keeper"])
        .field(C, &["Maybe"])
        .hand(B, &["Trick"])
        .hand(A, &["Vote"])
        .start();
    t.cast_and_resolve(B, "Trick", &[]);
    begin(&mut t, "Vote");
    assert_eq!(voter(&t), (A, B));
    t.submit(word("life"));
    assert_eq!(voter(&t), (B, B));
    t.submit(word("death"));
    assert_eq!(voter(&t), (C, B));
    t.submit(word("death"));
    // Whether C votes once more is up to C.
    assert_eq!((t.asked().as_str(), t.asked_player()), ("may", C));
    t.yes();
    assert_eq!(voter(&t), (C, B));
    t.submit(word("life"));
    // B and C lose 2 for the deaths, and 2 more because each of them voted for
    // what A did not vote for.
    t.resolve_all();
    assert_eq!([A, B, C].map(|p| t.life(p)), [22, 16, 16]);
}

/// Somebody who leaves votes no more, but the votes that are there count.
#[test]
fn leaving_in_the_middle() {
    let mut t = game(vec![council("Vote", json!({}))])
        .players(4)
        .hand(A, &["Vote"])
        .start();
    begin(&mut t, "Vote");
    t.submit(word("life"));
    t.submit(word("life"));
    t.leave(B);
    assert_eq!(voter(&t).0, C);
    t.leave(C);
    assert_eq!(voter(&t).0, D);
    t.submit(word("death"));
    assert_eq!((t.life(A), t.life(D)), (22, 19));
}

/// Votes for players, and what each of those gets.
#[test]
fn votes_for_players() {
    let hits = json!({"damage": {"amount": {"votes_for": "that_player"}, "to": "that_player"}});
    let effects =
        json!([{"vote": {"for": "other_players", "secret": true}}, {"for_each": {"of": "each_player", "do": [hits]}}]);
    let mut t = game(vec![instant("Mob", &[], effects)])
        .players(3)
        .hand(A, &["Mob"])
        .start();
    begin(&mut t, "Mob");
    assert_eq!(t.options(), [B, C].map(Choice::Player));
    t.submit(Choice::Player(C));
    assert_eq!(t.options(), [A, C].map(Choice::Player));
    t.submit(Choice::Player(C));
    t.submit(Choice::Player(A));
    assert_eq!([A, B, C].map(|p| t.life(p)), [19, 20, 18]);
}

/// "For up to one creature": no vote at all is possible, and then nothing has
/// the most votes.
#[test]
fn a_vote_for_nothing() {
    let all = json!({"each": {"type": "creature"}});
    let effects = json!([
        {"vote": {"for": {"objects": all}, "optional": true}},
        {"if": {"is": {"at_least": [{"count_sel": "voted"}, 1]}, "then": [{"destroy": "most_voted"}], "else": [{"draw": {}}]}}
    ]);
    let run = |vote: bool| {
        let mut t = game(vec![instant("Maybe", &[], effects.clone()), creature("Bear", 2, 2)])
            .field(B, &["Bear"])
            .hand(A, &["Maybe"])
            .start();
        begin(&mut t, "Maybe");
        t.submit(Choice::Done);
        assert_eq!(voter(&t).0, B);
        let bear = t.on_field("Bear");
        t.submit(if vote { Choice::Object(bear) } else { Choice::Done });
        (t.lives("Bear"), t.hand_size(A))
    };
    assert_eq!(run(true), (false, 0));
    assert_eq!(run(false), (true, 1));
}
