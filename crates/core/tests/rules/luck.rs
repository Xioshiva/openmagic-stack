//! Coins, dice, counters on players and proliferating (rules 705, 706, 122, 701.34).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn sorcery_like(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn gain(n: Json) -> Json {
    json!({"gain_life": {"amount": n}})
}
fn flips(t: &Table) -> Vec<bool> {
    let won = |e: &Event| match e {
        Event::CoinFlipped { won, .. } => Some(*won),
        _ => None,
    };
    t.log.iter().filter_map(won).collect()
}
fn rolls(t: &Table) -> Vec<(u32, u32)> {
    let roll = |e: &Event| match e {
        Event::DiceRolled { natural, result, .. } => Some((*natural, *result)),
        _ => None,
    };
    t.log.iter().filter_map(roll).collect()
}
fn counters(t: &Table, p: PlayerId, kind: &str) -> u32 {
    t.game.player(p).counter(kind)
}

/// Rule 705.2: what happens depends on whether the player who flips wins.
/// Everyone sees how each flip came out.
#[test]
fn flipping_coins() {
    let toss = sorcery_like(
        "Toss",
        json!([
            {"flip_coins": {"count": 3, "win": [gain(json!(1))], "lose": [{"lose_life": {"amount": 10}}]}},
            {"draw": {"count": "rolled"}}
        ]),
    );
    let glad = watcher("Glad", json!({"flips_coin": {"who": "any", "won": true}}));
    let mut t = game(vec![toss, glad])
        .field(A, &["Glad"])
        .hand(A, &["Toss"; 5])
        .life(A, 200)
        .library_size(A, 40)
        .start();
    let (mut wins, mut all) = (0, 0);
    for left in (0..5).rev() {
        let (life, before) = (t.life(A), wins);
        t.cast_and_resolve(A, "Toss", &[]);
        let f = flips(&t);
        assert_eq!(f.len(), all + 3);
        let won = f[all..].iter().filter(|w| **w).count() as i32;
        all += 3;
        wins += won;
        // One for the spell and one for the trigger, for each win.
        assert_eq!(t.life(A) - life, 2 * won - 10 * (3 - won));
        assert_eq!(t.hand_size(A) as i32, left + wins, "{before}");
    }
    assert!(wins > 0 && wins < 15, "it is a coin");
}

/// "Flip a coin until you lose a flip. Create a token for each flip you won."
#[test]
fn flipping_until_one_is_lost() {
    let run = sorcery_like(
        "Run",
        json!([{"flip_coins": {"until_lose": true}}, gain(json!("rolled"))]),
    );
    let mut t = game(vec![run]).hand(A, &["Run"; 6]).start();
    for _ in 0..6 {
        t.cast_and_resolve(A, "Run", &[]);
    }
    let f = flips(&t);
    assert_eq!(f.iter().filter(|won| !**won).count(), 6);
    assert_eq!(t.life(A) as usize, 20 + f.len() - 6);
}

/// Rule 706.3: the table says what happens, going by the result after changes.
#[test]
fn rolling_on_a_table() {
    let quest = sorcery_like(
        "Quest",
        json!([{"roll_dice": {"sides": 20, "plus": 5, "results": [
            {"from": 1, "to": 14, "do": [gain(json!(1))]},
            {"from": 15, "to": 24, "do": [gain(json!(100))]},
            {"from": 25, "do": [gain(json!(10000))]}
        ]}}]),
    );
    let mut t = game(vec![quest]).hand(A, &["Quest"; 7]).start();
    for _ in 0..7 {
        let life = t.life(A);
        t.cast_and_resolve(A, "Quest", &[]);
        let (natural, result) = *rolls(&t).last().unwrap();
        assert!((1..=20).contains(&natural) && result == natural + 5);
        let expected = match result {
            ..15 => 1,
            15..25 => 100,
            _ => 10000,
        };
        assert_eq!(t.life(A) - life, expected);
    }
}

/// Rules 706.2, 706.5: totals, the highest result, one more die of which the
/// lowest is ignored, and triggers for rolling.
#[test]
fn several_dice() {
    let throw = sorcery_like(
        "Throw",
        json!([{"roll_dice": {"sides": 6, "count": 2}}, gain(json!("rolled")), {"lose_life": {"amount": "highest_roll"}}]),
    );
    let lucky = card(
        "Lucky",
        json!({"types": ["artifact"], "abilities": [{"roll_extra": "dice"}]}),
    );
    let dungeon = card(
        "Dungeon",
        json!({"types": ["enchantment"], "abilities": [
            {"triggered": {"when": {"rolls_dice": {}}, "one_or_more": true, "do": {"effects": [{"draw": {"count": 1}}]}}},
            trigger(json!({"rolls_dice": {"highest": true}}), json!([{"get_counters": {"kind": "experience"}}]))
        ]}),
    );
    for luck in [false, true] {
        let field: &[&str] = if luck { &["Dungeon", "Lucky"] } else { &["Dungeon"] };
        let mut t = game(vec![throw.clone(), lucky.clone(), dungeon.clone()])
            .field(A, field)
            .hand(A, &["Throw"; 6])
            .start();
        for n in 1..=6 {
            let life = t.life(A);
            t.cast_and_resolve(A, "Throw", &[]);
            let all = rolls(&t);
            assert_eq!(all.len(), 2 * n, "the ignored die does not count");
            let last = &all[2 * n - 2..];
            assert_eq!(t.life(A) - life, last[0].0.min(last[1].0) as i32);
        }
        assert_eq!(t.hand_size(A), 6, "once for both dice");
        let sixes = rolls(&t).iter().filter(|r| r.0 == 6).count() as u32;
        assert_eq!(counters(&t, A, "experience"), sixes);
    }
}

/// "Roll two d8 and choose one result."
#[test]
fn choosing_a_result() {
    let pick = sorcery_like(
        "Pick",
        json!([{"roll_dice": {"sides": 8, "count": 2, "choose": true, "results": [{"from": 1, "do": [gain(json!("rolled"))]}]}},
            {"draw": {"count": "rolled"}}]),
    );
    let mut t = game(vec![pick]).hand(A, &["Pick"; 4]).library_size(A, 40).start();
    let mut chose = 0;
    for _ in 0..4 {
        let (life, hand) = (t.life(A), t.hand_size(A));
        t.cast(A, "Pick", &[]);
        t.resolve();
        let two = rolls(&t).iter().rev().take(2).map(|r| r.0).min().unwrap();
        if t.asked() == "choose" {
            chose += 1;
            assert_eq!(t.options()[0], Choice::Number(two));
            t.submit(Choice::Number(two));
        }
        assert_eq!(t.life(A) - life, two as i32);
        assert_eq!(t.hand_size(A) - (hand - 1), two as usize);
    }
    assert!(chose > 0);
}

/// Rules 107.14, 122.1: energy is a counter on a player and pays for costs.
#[test]
fn energy() {
    let source = with(
        creature("Source", 1, 1),
        json!({"abilities": [
            trigger(json!({"enters": "this"}), json!([{"get_counters": {"kind": "energy", "count": 3}}])),
            {"activated": {"cost": [{"pay_counters": {"kind": "energy", "count": 2}}], "do": {"effects": [gain(json!(5))]}}}
        ]}),
    );
    let more = card(
        "More",
        json!({"types": ["artifact"], "abilities": [{"change_player_counters": {"who": "you", "kind": "energy", "plus": 1}}]}),
    );
    let mut t = game(vec![source, more]).hand(A, &["Source", "Source", "More"]).start();
    t.cast_and_resolve(A, "Source", &[]);
    assert_eq!(counters(&t, A, "energy"), 3);
    t.activate(A, "Source", &[]);
    assert_eq!(counters(&t, A, "energy"), 1, "paid at once");
    assert!(t.activations("Source").is_empty(), "not enough for another one");
    t.resolve_all();
    assert_eq!(t.life(A), 25);
    t.cast_and_resolve(A, "More", &[]);
    t.cast_and_resolve(A, "Source", &[]);
    assert_eq!(counters(&t, A, "energy"), 5);
    assert_eq!(t.game.view(B).players[0].counters["energy"], 5, "everybody sees them");
}

/// "You may pay any amount of {E}" gives X a new meaning for the rest of the
/// spell, which is 0 for those who don't pay (rule 107.3i).
#[test]
fn paying_any_amount() {
    let surge = with(
        instant(
            "Surge",
            &[],
            json!([
                {"get_counters": {"kind": "energy", "count": "x"}},
                {"pay": {"cost": [{"pay_counters": {"kind": "energy", "count": "x"}}]}},
                gain(json!("x"))
            ]),
        ),
        json!({"cost": "{X}"}),
    );
    for paid in [None, Some(0), Some(2)] {
        let mut t = game(vec![surge.clone(), mana_rock("Rock", "{C}{C}{C}")])
            .field(A, &["Rock"])
            .hand(A, &["Surge"])
            .start();
        t.cast(A, "Surge", &[]);
        t.submit(Choice::Number(3));
        t.whatever();
        t.resolve();
        match paid {
            None => t.no(),
            Some(n) => {
                t.yes();
                t.submit(Choice::Number(n));
            }
        }
        t.resolve_all();
        let paid = paid.unwrap_or(0);
        assert_eq!((t.life(A), counters(&t, A, "energy")), (20 + paid as i32, 3 - paid));
    }
}

/// Rule 701.34a: any number of permanents and players, one more of each kind.
#[test]
fn proliferating() {
    let grow = sorcery_like("Grow", json!(["proliferate"]));
    let start = sorcery_like(
        "Start",
        json!([
            {"put_counters": {"on": {"each": {"type": "creature"}}, "kind": "+1/+1"}},
            {"put_counters": {"on": {"each": {"all": [{"type": "creature"}, {"controller": "you"}]}}, "kind": "charge", "count": 2}},
            {"poison": {"who": "each_opponent", "count": 9}},
            {"get_counters": {"kind": "energy"}}
        ]),
    );
    let glad = watcher("Glad", json!({"proliferates": "you"}));
    let mut t = game(vec![grow, start, glad, creature("Bear", 2, 2), creature("Ox", 2, 4)])
        .field(A, &["Bear", "Glad"])
        .field(B, &["Ox"])
        .hand(A, &["Start", "Grow", "Grow", "Grow"])
        .start();
    t.cast_and_resolve(A, "Grow", &[]);
    assert_eq!(t.life(A), 21, "without anything to choose it still happens");
    t.cast_and_resolve(A, "Start", &[]);
    t.cast(A, "Grow", &[]);
    t.resolve();
    assert_eq!(t.asked(), "proliferate");
    assert_eq!(t.options().len(), 5, "two creatures, two players and enough");
    let bear = t.target("Bear");
    t.submit(Choice::Target(bear));
    t.submit(Choice::Target(Target::Player(A)));
    t.submit(Choice::Done);
    t.resolve_all();
    assert_eq!((t.pt("Bear"), t.pt("Ox")), ((4, 4), (3, 5)));
    assert_eq!(t.object("Bear").counters["charge"], 3);
    assert_eq!((counters(&t, A, "energy"), counters(&t, B, "poison")), (2, 9));
    t.cast(A, "Grow", &[]);
    t.resolve();
    t.submit(Choice::Target(Target::Player(B)));
    t.submit(Choice::Done);
    assert_eq!(t.game.result(), Some(GameResult::Won(A)));
}

/// Rule 122.5: moving counters, and twice as many of them.
#[test]
fn moving_and_doubling_counters() {
    let put = instant(
        "Put",
        &[a_creature()],
        json!([
            {"put_counters": {"on": {"target": 0}, "kind": "+1/+1", "count": 3}},
            {"put_counters": {"on": {"target": 0}, "kind": "flying"}}
        ]),
    );
    let shift = |name: &str, what: Json| {
        let mut fields = json!({"from": {"target": 0}, "to": {"target": 1}});
        fields
            .as_object_mut()
            .unwrap()
            .extend(what.as_object().unwrap().clone());
        instant(
            name,
            &[a_creature(), a_creature()],
            json!([{ "move_counters": fields }]),
        )
    };
    let twice = instant(
        "Twice",
        &[a_creature()],
        json!([{"double_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
    );
    let mut t = game(vec![
        put,
        shift("One", json!({"kind": "+1/+1", "count": 1})),
        shift("All", json!({})),
        twice,
        creature("Bear", 2, 2),
        creature("Ox", 2, 4),
    ])
    .field(A, &["Bear", "Ox"])
    .hand(A, &["Put", "One", "All", "Twice"])
    .start();
    let (bear, ox) = (t.target("Bear"), t.target("Ox"));
    t.cast_and_resolve(A, "Put", &[bear]);
    t.cast_and_resolve(A, "One", &[bear, ox]);
    assert_eq!((t.pt("Bear"), t.pt("Ox")), ((4, 4), (3, 5)));
    t.cast_and_resolve(A, "All", &[bear, ox]);
    assert_eq!((t.pt("Bear"), t.pt("Ox")), ((2, 2), (5, 7)));
    assert!(t.now("Ox").has(&Keyword::Flying) && !t.now("Bear").has(&Keyword::Flying));
    t.cast_and_resolve(A, "Twice", &[ox]);
    assert_eq!(t.pt("Ox"), (8, 10));
}
