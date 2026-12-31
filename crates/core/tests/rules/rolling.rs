//! What changes a roll of dice before anything sees the results (rules 706.2,
//! 706.6 to 706.8), and what counts odd, equal or chosen results.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn throw(name: &str, dice: Json, then: Json) -> Json {
    let mut all = vec![json!({ "roll_dice": dice })];
    all.extend(then.as_array().unwrap().iter().cloned());
    instant(name, &[], json!(all))
}
fn changer(name: &str, change: Json) -> Json {
    with(creature(name, 2, 3), json!({"abilities": [{ "change_rolls": change }]}))
}
/// Gains as much life as each result.
fn glad() -> Json {
    let when = json!({"rolls_dice": {}});
    card(
        "Glad",
        json!({"types": ["enchantment"], "abilities": [
            trigger(when, json!([{"gain_life": {"amount": "that_much"}}]))
        ]}),
    )
}
/// The dice that the player is asked about.
fn seen(t: &Table) -> Vec<u32> {
    match t.kind() {
        DecisionKind::ChangeRoll { rolls, .. } => rolls.clone(),
        k => panic!("{k:?}"),
    }
}
fn change(t: &mut Table, die: u32, to: RollTo) {
    t.submit(Choice::Roll { die, to });
}
fn rolls(t: &Table) -> Vec<(u32, u32)> {
    let roll = |e: &Event| match e {
        Event::DiceRolled { natural, result, .. } => Some((*natural, *result)),
        _ => None,
    };
    t.log.iter().filter_map(roll).collect()
}

/// "After you roll a die, you may pay 1 life. If you do, increase or decrease the result by 1.
/// Do this only once each turn." Triggers only see the final result.
#[test]
fn one_more_or_less() {
    let shift = changer(
        "Shift",
        json!({"cost": [{"pay_life": 1}], "how": "by_one", "once_each_turn": true}),
    );
    let toss = throw("Toss", json!({"sides": 6}), json!([]));
    let mut t = game(vec![shift, toss, glad()])
        .field(A, &["Shift", "Glad"])
        .hand(A, &["Toss"; 3])
        .start();
    t.cast(A, "Toss", &[]);
    t.resolve();
    let n = seen(&t)[0];
    assert!(rolls(&t).is_empty(), "nothing has seen it yet");
    let numbers = [n + 1, n - 1].map(RollTo::Number).map(|to| Choice::Roll { die: n, to });
    assert_eq!(t.options(), [&[Choice::Done], &numbers[..]].concat());
    change(&mut t, n, RollTo::Number(n + 1));
    assert_eq!((rolls(&t), t.life(A)), (vec![(n, n + 1)], 19));
    t.resolve_all();
    assert_eq!(t.life(A), 19 + n as i32 + 1);
    // Only once this turn.
    t.cast_and_resolve(A, "Toss", &[]);
    let two = rolls(&t);
    assert_eq!((two.len(), two[1].0), (2, two[1].1));
    // In the next turn again, and nobody has to.
    t.go_to_turn(2, Step::Upkeep);
    let life = t.life(A);
    t.cast(A, "Toss", &[]);
    t.resolve();
    t.submit(Choice::Done);
    assert_eq!((rolls(&t).len(), t.life(A)), (3, life));
}

/// Without a limit it can be done for each of the dice, as long as the cost can be paid.
#[test]
fn a_change_for_each_die() {
    let cost = json!([{"remove_counters": {"kind": "+1/+1", "count": 1}}]);
    let mut squirrel = changer("Squirrel", json!({"cost": cost, "how": "by_one"}));
    let enters = json!({"enters_with": {"counters": [["+1/+1", 2]]}});
    squirrel["abilities"].as_array_mut().unwrap().push(enters);
    squirrel["cost"] = json!("{0}");
    let toss = throw(
        "Toss",
        json!({"sides": 6, "count": 3}),
        json!([{"gain_life": {"amount": "rolled"}}]),
    );
    let mut t = game(vec![squirrel, toss]).hand(A, &["Squirrel", "Toss"]).start();
    t.cast_and_resolve(A, "Squirrel", &[]);
    t.cast(A, "Toss", &[]);
    t.resolve();
    let before = seen(&t);
    for left in (0..2).rev() {
        let Choice::Roll { die, .. } = t.options()[1] else {
            panic!()
        };
        change(&mut t, die, RollTo::Number(die + 1));
        let has = t.object("Squirrel").counters.get("+1/+1").copied().unwrap_or(0);
        assert_eq!(has, left);
    }
    // No counter is left for the third one.
    assert!(t.has_priority());
    let sum = before.iter().sum::<u32>() as i32;
    assert_eq!(t.life(A), 20 + sum + 2);
    assert!(rolls(&t).iter().all(|(natural, result)| result - natural <= 1));
}

/// Rule 706.2b: "you may pay {1} to reroll one or more dice you rolled" comes before what adds
/// to the result.
#[test]
fn rolling_again() {
    let again = changer("Again", json!({"cost": "{1}", "how": "reroll", "once_each_turn": true}));
    let shift = changer(
        "Shift",
        json!({"cost": [{"pay_life": 1}], "how": "by_one", "once_each_turn": true}),
    );
    let toss = throw("Toss", json!({"sides": 1000, "count": 3}), json!([]));
    let mut t = game(vec![again, shift, toss, mana_rock("Rock", "{C}")])
        .field(A, &["Shift", "Again", "Rock"])
        .hand(A, &["Toss"; 2])
        .start();
    t.cast(A, "Toss", &[]);
    t.resolve();
    let first = seen(&t);
    let to = RollTo::Again;
    assert!(t.options().contains(&Choice::Roll { die: first[0], to }));
    change(&mut t, first[0], RollTo::Again);
    change(&mut t, first[2], RollTo::Again);
    assert_eq!(t.options(), [Choice::Done, Choice::Roll { die: first[1], to }]);
    t.submit(Choice::Done);
    assert_eq!(t.asked(), "pay_mana");
    t.submit(Choice::AutoPay);
    // Now it is about one more or less.
    let second = seen(&t);
    assert_eq!(second[1], first[1]);
    assert!(second[0] != first[0] && second[2] != first[2], "{first:?} {second:?}");
    change(&mut t, second[1], RollTo::Number(second[1] - 1));
    assert_eq!(rolls(&t)[1], (first[1], first[1] - 1));
    assert_eq!(rolls(&t).len(), 3, "the first ones never happened");
    // Both of them were used this turn.
    t.cast_and_resolve(A, "Toss", &[]);
    assert_eq!(rolls(&t).len(), 6);
}

/// Without mana nobody is asked about rolling again.
#[test]
fn nothing_to_pay_with() {
    let again = changer("Again", json!({"cost": "{1}", "how": "reroll"}));
    let toss = throw("Toss", json!({"sides": 6}), json!([]));
    let mut t = game(vec![again, toss]).field(A, &["Again"]).hand(A, &["Toss"]).start();
    t.cast_and_resolve(A, "Toss", &[]);
    assert_eq!(rolls(&t).len(), 1);
}

/// Rule 706.6: "The next time target player would roll one or more dice this turn, instead they
/// roll that many dice plus one and you choose one of those rolls to ignore."
#[test]
fn somebody_ignores_one_of_them() {
    let meddle = instant(
        "Meddle",
        &[json!({"player": "any"})],
        json!([{"extra_die": {"target": 0}}]),
    );
    let toss = throw("Toss", json!({"sides": 1000, "count": 2}), json!([]));
    let mut t = game(vec![meddle, toss, glad()])
        .field(A, &["Glad"])
        .hand(B, &["Meddle"])
        .hand(A, &["Toss"; 2])
        .start();
    t.cast_and_resolve(B, "Meddle", &[Target::Player(A)]);
    t.cast(A, "Toss", &[]);
    t.resolve();
    let all = seen(&t);
    assert_eq!((t.player_to_act(), all.len()), (B, 3));
    let most = *all.iter().max().unwrap();
    // The best one for B comes first.
    let to = RollTo::Ignored;
    assert_eq!(t.options()[0], Choice::Roll { die: most, to });
    assert!(!t.options().contains(&Choice::Done));
    change(&mut t, most, to);
    let left: Vec<u32> = all.into_iter().filter(|n| *n != most).collect();
    assert_eq!(rolls(&t).iter().map(|r| r.1).collect::<Vec<_>>(), left);
    t.resolve_all();
    assert_eq!(t.life(A) as u32, 20 + left.iter().sum::<u32>());
    // It was only for one roll.
    t.cast_and_resolve(A, "Toss", &[]);
    assert_eq!(rolls(&t).len(), 4);
}

/// "Instead roll them and you may exchange one result with this creature's base power or base
/// toughness", only for dice with six sides.
#[test]
fn exchanged_with_a_power() {
    let whacker = changer("Whacker", json!({"how": "exchange", "sides": 6}));
    let toss = throw("Toss", json!({"sides": 6}), json!([]));
    let big = throw("Big", json!({"sides": 20}), json!([]));
    let mut t = game(vec![whacker, toss, big])
        .field(A, &["Whacker"])
        .hand(A, &["Big", "Toss", "Toss"])
        .start();
    t.cast_and_resolve(A, "Big", &[]);
    assert_eq!(rolls(&t).len(), 1);
    t.cast(A, "Toss", &[]);
    t.resolve();
    let n = seen(&t)[0];
    let both = [RollTo::Power(2), RollTo::Toughness(3)].map(|to| Choice::Roll { die: n, to });
    assert_eq!(t.options(), [&[Choice::Done], &both[..]].concat());
    change(&mut t, n, RollTo::Power(2));
    assert_eq!((rolls(&t)[1], t.pt("Whacker")), ((n, 2), (n as i32, 3)));
    // It doesn't end with the turn, and it can happen again.
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.pt("Whacker"), (n as i32, 3));
    t.cast(A, "Toss", &[]);
    t.resolve();
    let m = seen(&t)[0];
    change(&mut t, m, RollTo::Toughness(3));
    assert_eq!(t.pt("Whacker"), (n as i32, m as i32));
}

/// "Whenever you roll one or more dice, ... If any of those results was 10 or higher, ..."
#[test]
fn the_results_of_all_dice() {
    let when = json!({"rolls_dice": {}});
    let high = json!({"if": {"is": {"at_least": ["highest_roll", 900]}, "then": [{"draw": {}}]}});
    let watch = card(
        "Watch",
        json!({"types": ["enchantment"], "abilities": [
            {"triggered": {"when": when, "one_or_more": true, "do": {"effects": [{"gain_life": {"amount": "rolled"}}, high]}}}
        ]}),
    );
    let toss = throw("Toss", json!({"sides": 1000, "count": 3}), json!([]));
    let mut t = game(vec![watch, toss])
        .field(A, &["Watch"])
        .hand(A, &["Toss"; 7])
        .start();
    let mut drawn = 0;
    for n in 0..7 {
        let life = t.life(A);
        t.cast_and_resolve(A, "Toss", &[]);
        let all: Vec<u32> = rolls(&t)[3 * n..].iter().map(|r| r.1).collect();
        assert_eq!(t.life(A) - life, all.iter().sum::<u32>() as i32);
        drawn += usize::from(all.iter().any(|n| *n >= 900));
        assert_eq!(t.hand_size(A), 6 - n + drawn);
    }
    assert!(drawn > 0 && drawn < 7);
}

/// Dice that are counted in other ways than by their sum.
#[test]
fn counting_results() {
    let toss = throw(
        "Toss",
        json!({"sides": 6, "count": 4}),
        json!([
            {"gain_life": {"amount": {"times": [100, "even_rolls"]}}},
            {"gain_life": {"amount": "odd_rolls"}},
            {"lose_life": {"amount": "different_rolls"}},
            {"get_counters": {"kind": "energy", "count": "alike_rolls"}},
            {"get_counters": {"kind": "experience", "count": {"rolls_of": 6}}}
        ]),
    );
    let mut t = game(vec![toss]).hand(A, &["Toss"; 7]).life(A, 1000).start();
    for n in 0..7 {
        let (life, had) = (t.life(A), t.game.player(A).counters.clone());
        t.cast_and_resolve(A, "Toss", &[]);
        let all: Vec<u32> = rolls(&t)[4 * n..].iter().map(|r| r.1).collect();
        let count = |f: &dyn Fn(u32) -> bool| all.iter().filter(|n| f(**n)).count() as i32;
        let different = (1..=6).filter(|n| all.contains(n)).count() as i32;
        let alike = (1..=6).map(|n| count(&|m| m == n)).max().unwrap();
        let even = count(&|n| n % 2 == 0);
        assert_eq!(t.life(A) - life, 100 * even + 4 - even - different, "{all:?}");
        let got = |k: &str| t.game.player(A).counter(k) as i32 - had.get(k).copied().unwrap_or(0) as i32;
        assert_eq!((got("energy"), got("experience")), (alike, count(&|n| n == 6)));
    }
}

/// "Roll two d20 and ignore the lower roll", and "roll two d6 and choose one result", where the
/// other one matters too.
#[test]
fn one_of_two() {
    let high = throw(
        "High",
        json!({"sides": 20, "count": 2, "keep": 1}),
        json!([{"gain_life": {"amount": "rolled"}}]),
    );
    let pick = throw(
        "Pick",
        json!({"sides": 1000, "count": 2, "choose": true}),
        json!([{"gain_life": {"amount": "rolled"}}, {"lose_life": {"amount": "other_roll"}}]),
    );
    let mut t = game(vec![high, pick]).hand(A, &["High", "Pick"]).life(A, 5000).start();
    t.cast_and_resolve(A, "High", &[]);
    assert_eq!(rolls(&t).len(), 1, "the other one never happened");
    let life = t.life(A);
    assert_eq!(life, 5000 + rolls(&t)[0].1 as i32);
    t.cast(A, "Pick", &[]);
    t.resolve();
    let both = [rolls(&t)[1].1, rolls(&t)[2].1];
    t.submit(Choice::Number(both[0]));
    assert_eq!(t.life(A), life + both[0] as i32 - both[1] as i32);
}

/// Rule 706.8: results that are stored on a permanent, and rolled again.
#[test]
fn stored_results() {
    let centaur = with(
        creature("Centaur", 3, 3),
        json!({"cost": "{0}", "abilities": [
            trigger(json!({"enters": "this"}), json!([{"roll_dice": {"sides": 6, "count": 5, "store": true}}])),
            trigger(json!({"step_begins": {"step": "begin_combat", "whose": "you"}}), json!([{"reroll_stored": "this"}])),
            {"static": {"affects": "this", "gives": [{"add_pt": [{"alike_stored": "this"}, {"alike_stored": "this"}]}]}}
        ]}),
    );
    let mut t = game(vec![centaur]).hand(A, &["Centaur"]).start();
    t.cast_and_resolve(A, "Centaur", &[]);
    let stored = |t: &Table| -> Vec<u32> { t.object("Centaur").stored.iter().map(|x| x.1).collect() };
    let size = |t: &Table| {
        let all = stored(t);
        let alike = (1..=6).map(|n| all.iter().filter(|m| **m == n).count()).max().unwrap() as i32;
        (3 + alike, 3 + alike)
    };
    let first = stored(&t);
    assert_eq!((first.len(), t.pt("Centaur")), (5, size(&t)));
    t.until(|t| t.asked() == "change_roll");
    assert_eq!(seen(&t), first);
    change(&mut t, first[1], RollTo::Again);
    let next = seen(&t)[0];
    change(&mut t, next, RollTo::Again);
    assert_eq!(seen(&t).len(), 3);
    t.submit(Choice::Done);
    assert_eq!((stored(&t).len(), rolls(&t).len()), (5, 7));
    assert_eq!(t.pt("Centaur"), size(&t));
}

/// Rule 706.7: the planar die counts as rolling dice, but it has no number.
#[test]
fn the_planar_die() {
    let toss = throw("Toss", json!({"sides": 6, "planar": true}), json!([]));
    let when = |t: Json| json!({"rolls_dice": t});
    let watch = card(
        "Watch",
        json!({"types": ["enchantment"], "abilities": [
            {"triggered": {"when": when(json!({})), "one_or_more": true, "do": {"effects": [{"gain_life": {"amount": 1}}]}}},
            trigger(when(json!({"at_most": 6})), json!([{"gain_life": {"amount": 100}}])),
            trigger(when(json!({"highest": true})), json!([{"gain_life": {"amount": 100}}])),
            trigger(when(json!({"natural": 6})), json!([{"gain_life": {"amount": 100}}]))
        ]}),
    );
    let mut t = game(vec![toss, watch])
        .field(A, &["Watch"])
        .hand(A, &["Toss"; 6])
        .start();
    for n in 1..=6 {
        t.cast_and_resolve(A, "Toss", &[]);
        assert_eq!(t.life(A), 20 + n);
    }
}

/// "Each player rolls a d20. If one or more opponents had the highest result, ..."
#[test]
fn whoever_rolled_the_most() {
    let all = throw(
        "All",
        json!({"who": "each_player", "sides": 20}),
        json!([{"lose_life": {"who": "last", "amount": 1}}]),
    );
    let mut t = game(vec![all]).players(3).hand(A, &["All"; 7]).start();
    let mut lost = [0; 3];
    for n in 0..7 {
        t.cast_and_resolve(A, "All", &[]);
        let now: Vec<u32> = rolls(&t)[3 * n..].iter().map(|r| r.1).collect();
        for p in 0..3 {
            lost[p] += i32::from(now.iter().max() == Some(&now[p]));
        }
        assert_eq!([A, B, C].map(|p| 20 - t.life(p)), lost);
    }
}

/// "As this creature enters, roll X d6. It enters with a number of +1/+1 counters on it equal to
/// the total of those results."
#[test]
fn counters_for_what_was_rolled() {
    let hydra = with(
        creature("Hydra", 0, 0),
        json!({"cost": "{0}", "abilities": [{"as_enters": [
            {"roll_dice": {"sides": 6, "count": 3}}, {"enter": {"counters": [["+1/+1", "rolled"]]}}
        ]}]}),
    );
    let shift = changer("Shift", json!({"cost": [{"pay_life": 1}], "how": "by_one"}));
    let mut t = game(vec![hydra, shift])
        .field(A, &["Shift"])
        .hand(A, &["Hydra"])
        .start();
    t.cast(A, "Hydra", &[]);
    t.resolve();
    let sum: u32 = seen(&t).iter().sum();
    let die = seen(&t)[0];
    change(&mut t, die, RollTo::Number(die + 1));
    t.submit(Choice::Done);
    assert_eq!(t.pt("Hydra"), (sum as i32 + 1, sum as i32 + 1));
}

/// "A natural 20" is a number on the die, whatever is added, and no 6 on a smaller one.
#[test]
fn a_natural_number() {
    let watch = card(
        "Watch",
        json!({"types": ["enchantment"], "abilities": [
            trigger(json!({"rolls_dice": {"natural": 6}}), json!([{"gain_life": {"amount": 1}}]))
        ]}),
    );
    let small = throw("Small", json!({"sides": 5, "count": 9, "plus": 1}), json!([]));
    let large = throw("Large", json!({"sides": 8, "count": 40, "plus": 2}), json!([]));
    let mut t = game(vec![watch, small, large])
        .field(A, &["Watch"])
        .hand(A, &["Small", "Large"])
        .start();
    t.cast_and_resolve(A, "Small", &[]);
    assert_eq!(t.life(A), 20);
    t.cast_and_resolve(A, "Large", &[]);
    let sixes = rolls(&t).iter().filter(|r| r.0 == 6).count() as i32;
    assert!(sixes > 0);
    assert_eq!(t.life(A), 20 + sixes);
}
