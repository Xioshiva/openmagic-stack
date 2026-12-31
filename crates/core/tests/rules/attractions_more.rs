//! Attractions (rules 701.51, 701.52, 718) with thieves, blinking, phasing, dice,
//! controlled players and players who leave.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn attraction(name: &str, lights: Json, abilities: Json) -> Json {
    card(
        name,
        json!({"types": ["artifact"], "subtypes": ["Attraction"], "cost": null, "colors": [],
            "lights": lights, "abilities": abilities}),
    )
}
/// "Visit: you gain this much life."
fn pays(name: &str, lights: Json, life: i32) -> Json {
    let when = json!({"does": {"who": "you", "word": "visits an Attraction", "what": "this"}});
    attraction(
        name,
        lights,
        json!([trigger(when, json!([{"gain_life": {"amount": life}}]))]),
    )
}
fn on_artifact(name: &str, effects: Json) -> Json {
    instant(name, &[json!({"permanent": {"type": "artifact"}})], effects)
}
fn whenever(name: &str, when: Json, effects: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [trigger(when, effects)]}),
    )
}
fn gain(n: i32) -> Json {
    json!([{"gain_life": {"amount": n}}])
}
/// These games start in A's main phase, when A has visited everything.
fn table(more: Vec<Json>) -> Setup {
    let mut cards = vec![
        pays("Booth", json!([[1, 2, 3, 4, 5, 6]]), 1),
        pays("Stall", json!([[1, 2, 3], [4, 5, 6]]), 100),
        attraction("Ruin", json!([[1]]), json!([])),
        creature("Bear", 2, 2),
        instant("Roll", &[], json!([{"roll_dice": {"sides": 6, "visit": true}}])),
        instant("Open", &[], json!([{"open_attraction": {"count": 1}}])),
        on_artifact("Smash", json!([{"destroy": {"target": 0}}])),
    ];
    cards.extend(more);
    game(cards)
}
fn park(mut s: Setup, p: PlayerId, deck: &[&str]) -> Setup {
    s.seat(p).attractions = deck.iter().map(|n| n.to_string()).collect();
    s
}
fn dice(t: &Table) -> usize {
    t.log.iter().filter(|e| matches!(e, Event::DiceRolled { .. })).count()
}
fn command(t: &Table, p: PlayerId) -> Vec<String> {
    let all = t.game.player(p).command.iter();
    all.map(|id| t.game.name(*id)).collect()
}

/// Rules 701.52a, 718.6: whoever controls it visits it, and it goes to the command
/// zone of its owner.
#[test]
fn a_stolen_one() {
    let steal = on_artifact(
        "Steal",
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let mut t = table(vec![steal])
        .field(A, &["Booth"])
        .hand(B, &["Steal", "Smash"])
        .start();
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    let booth = t.target("Booth");
    t.cast_and_resolve(B, "Steal", &[booth]);
    t.go_to_turn(2, Step::BeginCombat);
    assert_eq!((t.life(A), t.life(B)), (21, 21));
    t.go_to_turn(3, Step::BeginCombat);
    assert_eq!((t.life(A), t.life(B)), (21, 21));
    t.cast_and_resolve(B, "Smash", &[booth]);
    assert_eq!((command(&t, A), command(&t, B).len()), (vec!["Booth".to_string()], 0));
}

/// The same card has the same numbers lit up after it was in exile.
#[test]
fn blinked() {
    let blink = on_artifact(
        "Blink",
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    for lights in [[1, 2, 3], [4, 5, 6]] {
        let deck = format!("Stall ({}, {}, {})", lights[0], lights[1], lights[2]);
        let s = table(vec![blink.clone()]).hand(A, &["Open", "Blink", "Blink"]);
        let mut t = park(s, A, &[&deck]).start();
        t.cast_and_resolve(A, "Open", &[]);
        for _ in 0..2 {
            let it = t.target("Stall");
            t.cast_and_resolve(A, "Blink", &[it]);
            assert_eq!(t.object("Stall").lights(), lights);
        }
    }
}

/// Rule 702.26b: one that is phased out isn't visited, and if it is the only one
/// nobody rolls a die in the main phase.
#[test]
fn phased_out() {
    let fade = on_artifact("Fade", json!([{"phase_out": {"what": {"target": 0}}}]));
    let mut t = table(vec![fade]).field(B, &["Booth"]).hand(A, &["Fade"]).start();
    t.go_to_turn(2, Step::BeginCombat);
    assert_eq!((t.life(B), dice(&t)), (21, 1));
    // It phases in again in the untap step, before the main phase.
    t.go_to_turn(3, Step::PrecombatMain);
    let booth = t.target("Booth");
    t.cast_and_resolve(A, "Fade", &[booth]);
    t.go_to_turn(4, Step::BeginCombat);
    assert_eq!((t.life(B), dice(&t)), (22, 2));
    let mut t = table(vec![on_artifact(
        "Fade",
        json!([{"phase_out": {"what": {"target": 0}}}]),
    )])
    .field(A, &["Booth", "Booth"])
    .hand(A, &["Fade", "Roll"])
    .start();
    t.resolve_all();
    let one = Target::Object(t.all_on_field("Booth")[0]);
    t.cast_and_resolve(A, "Fade", &[one]);
    let before = t.life(A);
    t.cast_and_resolve(A, "Roll", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), before + 1);
}

/// Rule 701.52a: an effect rolls the die also for somebody without Attractions,
/// and that is a die like any other.
#[test]
fn rolling_without_any() {
    let lucky = whenever("Lucky", json!({"rolls_dice": {"who": "you"}}), gain(5));
    let mut t = table(vec![lucky]).field(A, &["Lucky"]).hand(A, &["Roll"]).start();
    assert_eq!(dice(&t), 0);
    t.cast_and_resolve(A, "Roll", &[]);
    t.resolve_all();
    assert_eq!((dice(&t), t.life(A)), (1, 25));
}

/// Rule 706.6: "roll that many dice plus one and ignore the lowest roll". Only the
/// other one counts for the visit.
#[test]
fn one_more_die() {
    let high = card(
        "High",
        json!({"types": ["enchantment"], "abilities": [{"roll_extra": "dice"}]}),
    );
    for seed in 0..12 {
        let s = table(vec![high.clone()]).field(A, &["High"]).hand(A, &["Open", "Roll"]);
        let mut t = park(s, A, &["Stall (4, 5, 6)"]).start_with(seed);
        t.cast_and_resolve(A, "Open", &[]);
        t.cast_and_resolve(A, "Roll", &[]);
        t.resolve_all();
        let kept = |e: &Event| match e {
            Event::DiceRolled {
                result, visit: true, ..
            } => Some(*result),
            _ => None,
        };
        let kept: Vec<u32> = t.log.iter().filter_map(kept).collect();
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert_eq!(t.life(A), if kept[0] >= 4 { 120 } else { 20 });
    }
}

/// Rule 701.51c: if something else happens instead of entering, nobody opened an
/// Attraction, but the card has left the deck.
#[test]
fn exiled_instead() {
    let wall = card(
        "Wall",
        json!({"types": ["enchantment"], "abilities": [
            {"rules_for": {"who": "each_player", "rules": [{"exiled_unless_cast": {"type": "artifact"}}]}}
        ]}),
    );
    let fan = whenever(
        "Fan",
        json!({"does": {"who": "you", "word": "opens an Attraction"}}),
        gain(1),
    );
    let s = table(vec![wall, fan])
        .field(A, &["Fan"])
        .field(B, &["Wall"])
        .hand(A, &["Open"]);
    let mut t = park(s, A, &["Booth", "Ruin"]).start();
    t.cast_and_resolve(A, "Open", &[]);
    t.resolve_all();
    assert_eq!((t.in_exile("Booth"), t.life(A)), (true, 20));
    assert_eq!(t.game.view(A).players[0].attractions_left, 1);
}

/// Rules 701.21a, 718.6: it is sacrificed although it goes to the command zone, and
/// a creature that is an Attraction doesn't die.
#[test]
fn sacrificed_and_animated() {
    let wake = on_artifact(
        "Wake",
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_type": "creature"}, {"set_pt": [3, 3]}], "until": "forever"}}]),
    );
    let offer = instant("Offer", &[], json!([{"sacrifice": {"what": {"type": "artifact"}}}]));
    let watch = card(
        "Watch",
        json!({"types": ["enchantment"], "abilities": [
            trigger(json!({"dies": {"type": "creature"}}), gain(100)),
            trigger(json!({"sacrifices": {"who": "you", "what": "any"}}), gain(10)),
            trigger(json!({"leaves": {"type": "artifact"}}), gain(1000))
        ]}),
    );
    let mut t = table(vec![wake, offer, watch])
        .field(A, &["Watch", "Ruin"])
        .hand(A, &["Wake", "Offer"])
        .start();
    let ruin = t.target("Ruin");
    t.cast_and_resolve(A, "Wake", &[ruin]);
    assert_eq!(t.pt("Ruin"), (3, 3));
    t.cast(A, "Offer", &[]);
    t.resolve();
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), command(&t, A).len()), (1030, 1));
}

/// Rule 703.4f-g: first the Sagas go on, then the die is rolled, and what triggered
/// goes onto the stack together.
#[test]
fn after_the_sagas() {
    let saga = card(
        "Saga",
        json!({"types": ["enchantment"], "subtypes": ["Saga"], "abilities": [
            trigger(json!({"chapter": [1]}), gain(10)),
            trigger(json!({"chapter": [2]}), gain(20)),
            trigger(json!({"chapter": [3]}), gain(30))
        ]}),
    );
    let mut t = table(vec![saga]).field(B, &["Saga", "Booth"]).start();
    t.go_to_turn(2, Step::Draw);
    t.until(|t| t.game.step() == Step::PrecombatMain);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("order_triggers", B));
    assert_eq!(t.options().len(), 2);
}

/// Rule 800.4a: with its owner, an Attraction leaves the game, and with a player
/// their Attraction deck too. A stolen one doesn't stay either.
#[test]
fn when_somebody_leaves() {
    let steal = on_artifact(
        "Steal",
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let s = table(vec![steal])
        .players(3)
        .field(B, &["Booth"])
        .hand(A, &["Steal", "Open"]);
    let mut t = park(s, B, &["Ruin", "Stall"]).start();
    let booth = t.target("Booth");
    t.cast_and_resolve(A, "Steal", &[booth]);
    t.leave(B);
    assert!(!t.lives("Booth"));
    t.give_priority(A);
    t.cast_and_resolve(A, "Open", &[]);
    assert!(!t.lives("Ruin") && !t.lives("Stall"));
}

/// Rule 723.5: another player decides for the player, but the Attractions are
/// visited by whoever controls them.
#[test]
fn for_a_controlled_player() {
    let rule = with(
        instant(
            "Rule",
            &[json!({"player": "any"})],
            json!([{"control_player": {"who": {"target": 0}, "during": "next_turn"}}]),
        ),
        json!({"types": ["sorcery"]}),
    );
    let mut t = table(vec![rule]).field(B, &["Booth"]).hand(A, &["Rule"]).start();
    t.cast_and_resolve(A, "Rule", &[Target::Player(B)]);
    t.go_to_turn(2, Step::BeginCombat);
    assert_eq!((t.life(A), t.life(B)), (20, 21));
}

/// Rule 603.10: the visit was triggered, so it still happens when the Attraction is
/// gone, for the player who controlled it then.
#[test]
fn gone_before_it_resolves() {
    let mut t = table(vec![]).field(B, &["Booth"]).hand(A, &["Smash"]).start();
    t.go_to_turn(2, Step::Draw);
    t.until(|t| t.game.step() == Step::PrecombatMain && !t.game.stack().is_empty());
    let booth = t.target("Booth");
    t.cast(A, "Smash", &[booth]);
    t.resolve();
    assert!(!t.lives("Booth") && !t.game.stack().is_empty());
    t.resolve_all();
    assert_eq!(t.life(B), 21);
}
