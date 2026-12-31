//! Coins that somebody ignores, that nobody calls, or that are flipped for
//! several things at once (rules 705.2, 705.3).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn thumb() -> Json {
    card(
        "Thumb",
        json!({"types": ["artifact"], "abilities": [{"roll_extra": "coins"}]}),
    )
}
fn glad() -> Json {
    watcher("Glad", json!({"flips_coin": {"who": "any", "won": true}}))
}
fn word(w: &str) -> Choice {
    Choice::Word(w.into())
}
fn flips(t: &Table) -> Vec<(PlayerId, bool, bool)> {
    let flip = |e: &Event| match e {
        Event::CoinFlipped { player, won, uncalled } => Some((*player, *won, *uncalled)),
        _ => None,
    };
    t.log.iter().filter_map(flip).collect()
}

/// "If you would flip a coin, instead flip two coins and ignore one": the player can keep the
/// one that loses, and is not asked if both are the same.
#[test]
fn the_player_ignores_one() {
    let toss = instant(
        "Toss",
        &[],
        json!([{"flip_coins": {"win": [{"draw": {}}], "lose": [{"gain_life": {"amount": 1}}]}}]),
    );
    let (mut asked, mut same) = (0, 0);
    for seed in 0..12 {
        for keep in ["win", "lose"] {
            let mut t = game(vec![toss.clone(), thumb(), glad()])
                .field(A, &["Thumb", "Glad"])
                .hand(A, &["Toss"])
                .start_with(seed);
            t.cast(A, "Toss", &[]);
            t.resolve();
            if t.asked() == "choose" {
                assert_eq!(t.options(), [word("win"), word("lose")]);
                assert!(flips(&t).is_empty(), "nothing has seen it yet");
                t.submit(word(keep));
                assert_eq!(flips(&t), [(A, keep == "win", false)]);
                asked += 1;
            } else {
                same += 1;
            }
            assert_eq!(flips(&t).len(), 1, "the other one never happened");
        }
    }
    assert!(asked > 4 && same > 4, "{asked} {same}");
}

/// "Flip two coins. If both coins come up heads, ...": no player wins or loses that.
#[test]
fn only_heads_and_tails() {
    let toss = instant(
        "Toss",
        &[],
        json!([
            {"flip_coins": {"count": 2, "uncalled": true}},
            {"if": {"is": {"at_least": ["rolled", 2]}, "then": [{"draw": {"count": 5}}]}}
        ]),
    );
    let any = watcher("Any", json!({"flips_coin": {}}));
    let mut t = game(vec![toss, glad(), any, thumb()])
        .field(A, &["Glad", "Any", "Thumb"])
        .hand(A, &["Toss"; 8])
        .library_size(A, 60)
        .start();
    let mut both = 0;
    for n in 1..=8 {
        let hand = t.hand_size(A);
        t.cast(A, "Toss", &[]);
        t.resolve();
        while t.asked() == "choose" {
            assert_eq!(t.options(), [word("heads"), word("tails")]);
            t.submit(word("heads"));
        }
        t.resolve_all();
        let all = flips(&t);
        let good = all[2 * n - 2..].iter().all(|f| f.1);
        both += good as usize;
        assert!(all.iter().all(|f| f.2));
        assert_eq!(t.hand_size(A), hand - 1 + if good { 5 } else { 0 });
        assert_eq!(t.life(A), 20 + 2 * n as i32, "flipped, but not won");
    }
    assert!(both > 0);
}

/// "Flip a coin for each creature. Destroy each creature whose coin comes up tails", and "each
/// player flips a coin. Each player whose coin comes up tails loses 5 life".
#[test]
fn one_coin_for_each() {
    let show = instant(
        "Show",
        &[],
        json!([{"flip_coins": {"each": {"each": {"type": "creature"}}, "uncalled": true}}, {"destroy": "rest"}]),
    );
    let all = instant(
        "All",
        &[],
        json!([{"flip_coins": {"who": "each_player", "uncalled": true}}, {"lose_life": {"who": "rest", "amount": 5}}, {"gain_life": {"who": "picked", "amount": 5}}]),
    );
    let names = ["Ant", "Bee", "Cat", "Dog", "Elk", "Fox"];
    let mut cards: Vec<Json> = names.iter().map(|n| creature(n, 1, 1)).collect();
    cards.extend([show, all]);
    let mut t = game(cards)
        .field(A, &names[..3])
        .field(B, &names[3..])
        .hand(A, &["Show", "All"])
        .start();
    let there: Vec<ObjectId> = names.iter().map(|n| t.on_field(n)).collect();
    t.cast_and_resolve(A, "Show", &[]);
    let coins = flips(&t);
    assert_eq!(coins.len(), 6);
    assert!(coins.iter().all(|c| c.0 == A));
    let left = there.iter().filter(|id| t.game.object(**id).is_some()).count();
    assert_eq!(left, coins.iter().filter(|c| c.1).count());
    assert!(left > 0 && left < 6);
    t.cast_and_resolve(A, "All", &[]);
    for (p, heads, _) in &flips(&t)[6..] {
        assert_eq!(t.life(*p), if *heads { 25 } else { 15 });
    }
    assert_eq!(flips(&t).len(), 8);
}

/// "The first time you flip one or more coins each turn, those coins come up heads and you win
/// those flips" (rule 705.3).
#[test]
fn the_first_flips_are_sure() {
    let edgar = with(
        creature("Edgar", 4, 4),
        json!({"abilities": [{"rules_for": {"rules": ["wins_first_flips"]}}]}),
    );
    let toss = instant("Toss", &[], json!([{"flip_coins": {"count": 6}}]));
    let mut t = game(vec![edgar, toss])
        .field(A, &["Edgar"])
        .hand(A, &["Toss"; 3])
        .hand(B, &["Toss"])
        .start();
    let wins = |t: &Table, from: usize| flips(t)[from..from + 6].iter().filter(|f| f.1).count();
    t.cast_and_resolve(B, "Toss", &[]);
    assert!(wins(&t, 0) < 6, "only for its controller");
    t.cast_and_resolve(A, "Toss", &[]);
    assert_eq!(wins(&t, 6), 6);
    t.cast_and_resolve(A, "Toss", &[]);
    assert!(wins(&t, 12) < 6, "only the first time");
    t.go_to_turn(2, Step::Upkeep);
    t.cast_and_resolve(A, "Toss", &[]);
    assert_eq!(wins(&t, 18), 6, "each turn");
}
