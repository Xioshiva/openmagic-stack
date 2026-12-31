//! More on coins, dice, modes for different players and loyalty abilities: what is sure, what
//! never happened, and who has already used something this turn.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn flips(t: &Table) -> Vec<bool> {
    let flip = |e: &Event| match e {
        Event::CoinFlipped { won, .. } => Some(*won),
        _ => None,
    };
    t.log.iter().filter_map(flip).collect()
}
fn sure() -> Json {
    card(
        "Sure",
        json!({"types": ["artifact"], "abilities": [{"rules_for": {"rules": ["wins_first_flips"]}}]}),
    )
}

/// "The first time you flip one or more coins each turn": of "flip a coin until you lose a
/// flip", that is only the first coin.
#[test]
#[ignore = "engine: never stops flipping"]
fn sure_coins_until_one_is_lost() {
    let toss = instant("Toss", &[], json!([{"flip_coins": {"until_lose": true}}]));
    let mut longest = 0;
    for seed in 0..8 {
        let mut t = game(vec![sure(), toss.clone()])
            .field(A, &["Sure"])
            .hand(A, &["Toss"])
            .start_with(seed);
        t.cast_and_resolve(A, "Toss", &[]);
        let all = flips(&t);
        assert!(all[0] && !all.last().unwrap(), "{all:?}");
        longest = longest.max(all.len());
    }
    assert!(longest > 2);
}

/// Rule 705.3: "This can cause a player to win a flip that couldn't otherwise be won."
#[test]
#[ignore = "engine: coins that nobody calls are never won"]
fn a_sure_flip_that_nobody_calls() {
    let toss = instant("Toss", &[], json!([{"flip_coins": {"count": 2, "uncalled": true}}]));
    let glad = watcher("Glad", json!({"flips_coin": {"won": true}}));
    let mut t = game(vec![sure(), toss, glad])
        .field(A, &["Sure", "Glad"])
        .hand(A, &["Toss"; 2])
        .start();
    t.cast_and_resolve(A, "Toss", &[]);
    assert_eq!((flips(&t), t.life(A)), (vec![true; 2], 22));
    t.cast_and_resolve(A, "Toss", &[]);
    assert_eq!(t.life(A), 22, "only the first time");
}

/// The planar die can be rolled again like any other. What needs a number does nothing with it
/// (rule 706.7).
#[test]
#[ignore = "engine: nothing can roll the planar die again"]
fn the_planar_die_again() {
    let changer = |name: &str, how: &str| {
        let fields =
            json!({"abilities": [{"change_rolls": {"cost": [{"pay_life": 1}], "how": how, "once_each_turn": true}}]});
        with(creature(name, 2, 3), fields)
    };
    let toss = instant("Toss", &[], json!([{"roll_dice": {"sides": 6, "planar": true}}]));
    let mut t = game(vec![changer("Again", "reroll"), changer("Shift", "by_one"), toss])
        .field(A, &["Again", "Shift"])
        .hand(A, &["Toss"])
        .start();
    t.cast(A, "Toss", &[]);
    t.resolve();
    assert_eq!(t.asked(), "change_roll");
    let again = |c: &&Choice| matches!(c, Choice::Roll { to: RollTo::Again, .. });
    let c = t.options().iter().find(again).unwrap().clone();
    t.submit(c);
    t.whatever();
    assert_eq!(t.life(A), 19);
    let dice = t.log.iter().filter(|e| matches!(e, Event::DiceRolled { .. }));
    assert_eq!(dice.count(), 1);
}

/// An additional die is one of those that can be ignored, and an ignored one can't be changed.
#[test]
fn an_ignored_die_is_not_changed() {
    let shift = with(
        creature("Shift", 2, 3),
        json!({"abilities": [{"change_rolls": {"cost": [{"pay_life": 1}], "how": "by_one"}}]}),
    );
    let lucky = card(
        "Lucky",
        json!({"types": ["artifact"], "abilities": [{"roll_extra": "dice"}]}),
    );
    let toss = instant("Toss", &[], json!([{"roll_dice": {"sides": 1000, "count": 2}}]));
    let mut t = game(vec![shift, lucky, toss])
        .field(A, &["Shift", "Lucky", "Lucky", "Lucky"])
        .hand(A, &["Toss"])
        .start();
    t.cast(A, "Toss", &[]);
    t.resolve();
    let DecisionKind::ChangeRoll { rolls, .. } = t.kind() else {
        panic!("{:?}", t.kind())
    };
    assert_eq!(rolls.len(), 2);
    assert_eq!(t.options().len(), 1 + 2 * 2, "one more or less for each");
}

/// A mode without a legal target can't be chosen (rule 700.2b), so with "each mode must target
/// a different player" there aren't more modes than players to target.
#[test]
#[ignore = "engine: offers them, and the first ones do nothing"]
fn not_more_modes_than_players() {
    let at = |e: Json| json!({"effects": [e], "targets": [{"what": {"player": "opponent"}, "apart": true}]});
    let modes = json!([
        at(json!({"lose_life": {"who": {"target": 0}, "amount": 1}})),
        at(json!({"lose_life": {"who": {"target": 0}, "amount": 2}})),
        at(json!({"lose_life": {"who": {"target": 0}, "amount": 4}})),
    ]);
    let body = json!({"modes": modes, "choose": 3, "at_least": 1});
    let demon = with(
        creature("Demon", 5, 5),
        json!({"abilities": [{"triggered": {"when": {"enters": "this"}, "do": body}}]}),
    );
    let spell = card("Spell", json!({"types": ["instant"], "spell": body}));
    for name in ["Demon", "Spell"] {
        for players in 2..=3 {
            let mut t = game(vec![demon.clone(), spell.clone()])
                .players(players)
                .hand(A, &[name])
                .start();
            t.cast(A, name, &[]);
            if name == "Demon" {
                t.resolve();
            }
            let mut modes = 0;
            while !t.has_priority() {
                let mode = t.options().iter().find(|c| matches!(c, Choice::Mode(_)));
                modes += usize::from(mode.is_some());
                let c = mode.unwrap_or(&t.options()[0]).clone();
                t.submit(c);
            }
            assert_eq!(modes, players - 1, "{name}");
            t.resolve_all();
            let lost: i32 = (1..players).map(|p| 20 - t.life(PlayerId(p as u8))).sum();
            assert_eq!(lost, (1 << modes) - 1, "{name}");
        }
    }
}

/// Rule 606.3: only "if no player has previously activated a loyalty ability of that permanent
/// that turn". Another player who gets it in the same turn can't use it either.
#[test]
fn used_by_another_player_this_turn() {
    let ann = card(
        "Ann",
        json!({"types": ["planeswalker"], "loyalty": 3, "abilities": [
            {"activated": {"cost": [{"loyalty": 1}], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]}),
    );
    let quick = card(
        "Quick",
        json!({"types": ["enchantment"], "abilities": [
            {"rules_for": {"who": "each_player", "rules": [{"activates_as_instant": {"called": "loyalty"}}]}}]}),
    );
    let take = instant(
        "Take",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let blink = instant(
        "Blink",
        &[json!({"permanent": "any"})],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let mut t = game(vec![ann, quick, take, blink])
        .field(A, &["Ann", "Quick"])
        .hand(B, &["Take", "Take", "Blink"])
        .start();
    let use_it = |t: &mut Table, p: PlayerId| {
        t.give_priority(p);
        let c = t.activations("Ann")[0].clone();
        t.submit(c);
        t.resolve_all();
    };
    use_it(&mut t, A);
    let ann = t.target("Ann");
    t.cast_and_resolve(B, "Take", &[ann]);
    t.give_priority(B);
    assert_eq!(t.now("Ann").controller, B);
    assert!(t.activations("Ann").is_empty(), "used this turn");
    // As a new object it has not been used, and belongs to its owner again.
    t.cast_and_resolve(B, "Blink", &[ann]);
    let ann = t.target("Ann");
    t.cast_and_resolve(B, "Take", &[ann]);
    use_it(&mut t, B);
    assert_eq!((t.life(A), t.life(B)), (21, 21));
    t.give_priority(B);
    assert!(t.activations("Ann").is_empty());
    t.go_to_turn(2, Step::Upkeep);
    use_it(&mut t, B);
    assert_eq!(t.life(B), 22);
}
