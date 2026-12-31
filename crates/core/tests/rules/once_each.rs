//! Modes that were not chosen yet, abilities that wait for something to be true (603.8) and
//! one more step, with older rules: copies, stealing, countering, phasing and turns.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

const C: PlayerId = PlayerId(2);

fn on_it(name: &str, effect: Json) -> Json {
    instant(name, &[json!({"permanent": "any"})], json!([effect]))
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn upkeep(whose: &str) -> Json {
    json!({"step_begins": {"step": "upkeep", "whose": whose}})
}
/// In your upkeep choose one that hasn't been chosen: 1 life, 10 life, or destroy a creature.
fn pact(unchosen: &str) -> Json {
    let modes = json!([
        {"effects": [{"gain_life": {"amount": 1}}]},
        {"effects": [{"gain_life": {"amount": 10}}]},
        {"targets": [{"what": a_creature()}], "effects": [{"destroy": {"target": 0}}]}
    ]);
    let ability = json!({"triggered": {"when": upkeep("you"), "do": {"modes": modes, "unchosen": unchosen}}});
    enchantment("Pact", json!([ability]))
}
fn modes(t: &Table) -> Vec<usize> {
    let mode = |c: &Choice| match c {
        Choice::Mode(n) => Some(*n),
        _ => None,
    };
    t.options().iter().filter_map(mode).collect()
}
fn steal() -> Json {
    on_it(
        "Steal",
        json!({"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}),
    )
}

/// Goes on until somebody chooses a mode in this turn.
fn asked_in(t: &mut Table, turn: u32) {
    t.until(|t| t.game.turn() == turn && !modes(t).is_empty());
    assert_eq!(t.game.turn(), turn);
}

/// The modes belong to the permanent, whoever controls it, also if the ability was countered
/// (rulings on such cards). A copy and one that comes back start again.
#[test]
fn which_modes_are_left() {
    let stop = instant(
        "Stop",
        &[json!({"ability": "any"})],
        json!([{"counter": {"target": 0}}]),
    );
    let twin = on_it("Twin", json!({"create_copy": {"of": {"target": 0}}}));
    let mut t = game(vec![pact("ever"), steal(), stop, twin, creature("Bear", 2, 2)])
        .field(A, &["Pact", "Bear"])
        .hand(B, &["Steal", "Stop"])
        .hand(A, &["Twin"])
        .start();
    asked_in(&mut t, 3);
    assert_eq!(modes(&t), [0, 1, 2]);
    t.submit(Choice::Mode(1));
    let on_stack = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Stop", &[on_stack]);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    t.to(Step::PrecombatMain);
    let it = t.target("Pact");
    t.cast_and_resolve(A, "Twin", &[it]);
    t.cast_and_resolve(B, "Steal", &[it]);
    asked_in(&mut t, 4);
    assert_eq!((t.player_to_act(), modes(&t)), (B, vec![0, 2]));
    t.submit(Choice::Mode(0));
    t.resolve_all();
    assert_eq!(t.life(B), 21);
    asked_in(&mut t, 5);
    assert_eq!((t.player_to_act(), modes(&t)), (A, vec![0, 1, 2]));
}

/// Without a target the last mode can't be chosen, and the ability is gone (700.2b).
#[test]
fn no_mode_is_left() {
    let mut t = game(vec![pact("ever"), creature("Bear", 2, 2)])
        .field(A, &["Pact"])
        .hand(B, &["Bear"])
        .start();
    asked_in(&mut t, 3);
    assert_eq!(modes(&t), [0, 1]);
    t.submit(Choice::Mode(0));
    t.resolve_all();
    // Only one is left, so that nobody is asked.
    t.go_to_turn(5, Step::Upkeep);
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    assert_eq!(t.life(A), 31);
    t.go_to_turn(7, Step::Upkeep);
    assert!(t.has_priority() && t.game.stack().is_empty());
    t.go_to_turn(8, Step::PrecombatMain);
    t.cast_and_resolve(B, "Bear", &[]);
    t.go_to_turn(9, Step::Upkeep);
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    assert!(!t.lives("Bear"));
    t.go_to_turn(11, Step::Upkeep);
    assert!(t.has_priority() && t.game.stack().is_empty());
}

/// "This turn" begins again with every turn, not with every phase or step.
#[test]
fn this_turn_only() {
    let when = json!({"casts_spell": {"who": "you"}});
    let modes_of = json!([{"effects": [{"gain_life": {"amount": 1}}]}, {"effects": [{"gain_life": {"amount": 10}}]}]);
    let bell = enchantment(
        "Bell",
        json!([{"triggered": {"when": when, "do": {"modes": modes_of, "unchosen": "this_turn"}}}]),
    );
    let puff = instant("Puff", &[], json!([{"gain_life": {"amount": 100}}]));
    let mut t = game(vec![bell, puff]).field(A, &["Bell"]).hand(A, &["Puff"; 6]).start();
    let cast = |t: &mut Table| {
        let before = t.life(A);
        t.cast(A, "Puff", &[]);
        let n = modes(t).len();
        while !t.has_priority() {
            t.whatever();
        }
        t.resolve_all();
        (n, t.life(A) - before)
    };
    assert_eq!(cast(&mut t), (2, 101));
    t.to(Step::PostcombatMain);
    assert_eq!(cast(&mut t).1, 110);
    assert_eq!(cast(&mut t), (0, 100));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(cast(&mut t), (2, 101));
}

// ---- State triggers ----

fn none_of(what: Json) -> Json {
    json!({"not": {"at_least": [{"count": {"all": [what, {"controller": "you"}]}}, 1]}})
}
/// Its controller loses it when they control no artifact.
fn dragon() -> Json {
    with(
        creature("Dragon", 6, 5),
        json!({"abilities": [trigger(json!({"state": none_of(json!({"type": "artifact"}))}), json!([{"sacrifice_objects": "this"}]))]}),
    )
}

/// It triggers although it was true only for a moment in the middle of a spell (ruling on
/// such a Dragon).
#[test]
fn only_for_a_moment() {
    let blink = instant(
        "Blink",
        &[json!({"permanent": "any"})],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let mut t = game(vec![dragon(), mana_rock("Rock", "{C}"), blink])
        .field(A, &["Dragon", "Rock"])
        .hand(A, &["Blink"])
        .start();
    let rock = t.target("Rock");
    t.cast_and_resolve(A, "Blink", &[rock]);
    assert!(t.lives("Rock"));
    assert!(!t.lives("Dragon"));
}

/// If the ability is countered, it triggers again at once (603.8). A copy of the creature
/// has it, too, and one without abilities hasn't.
#[test]
fn countered_and_copied() {
    let stop = instant(
        "Stop",
        &[json!({"ability": "any"})],
        json!([{"counter": {"target": 0}}]),
    );
    let kill = on_it("Kill", json!({"destroy": {"target": 0}}));
    let hush = on_it(
        "Hush",
        json!({"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"]}}),
    );
    let twin = on_it("Twin", json!({"create_copy": {"of": {"target": 0}}}));
    let mut t = game(vec![dragon(), mana_rock("Rock", "{C}"), stop, kill, hush, twin])
        .field(A, &["Dragon", "Rock"])
        .hand(A, &["Kill", "Stop", "Hush", "Twin"])
        .start();
    let (rock, it) = (t.target("Rock"), t.target("Dragon"));
    t.cast_and_resolve(A, "Twin", &[it]);
    t.cast_and_resolve(A, "Hush", &[it]);
    t.cast(A, "Kill", &[rock]);
    t.resolve();
    // Only the copy.
    assert_eq!(t.game.stack().len(), 1);
    let on_stack = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Stop", &[on_stack]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 1, "again");
    t.resolve_all();
    assert_eq!(t.all_on_field("Dragon").len(), 1);
    // The other one has its ability again as the turn ends, and players get priority (514.3a).
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.lives("Dragon"));
}

/// Each of them triggers, in the order of the players (603.3b), and one that has changed
/// its controller looks at the artifacts of the new one.
#[test]
fn for_everybody() {
    let wreck = instant("Wreck", &[], json!([{"destroy": {"each": {"type": "artifact"}}}]));
    let mut t = game(vec![dragon(), mana_rock("Rock", "{C}"), wreck, steal()])
        .players(3)
        .field(A, &["Dragon", "Rock"])
        .field(B, &["Dragon", "Rock"])
        .hand(A, &["Wreck"])
        .hand(C, &["Steal"])
        .start();
    let first = Target::Object(t.all_on_field("Dragon")[0]);
    t.cast(C, "Steal", &[first]);
    t.resolve();
    let who = |t: &Table| -> Vec<PlayerId> { t.game.stack().iter().map(|s| s.controller).collect() };
    assert_eq!(who(&t), [C]);
    t.resolve_all();
    assert_eq!(t.all_on_field("Dragon").len(), 1);
    t.cast(A, "Wreck", &[]);
    t.resolve();
    assert_eq!(who(&t), [B]);
    t.resolve_all();
    assert!(!t.lives("Dragon"));
}

/// What is phased out isn't there (702.26b): neither the artifact nor the Dragon.
#[test]
fn phased_out() {
    let mist = on_it("Mist", json!({"phase_out": {"what": {"target": 0}}}));
    let kill = on_it("Kill", json!({"destroy": {"target": 0}}));
    let cards = vec![dragon(), mana_rock("Rock", "{C}"), mist, kill];
    let mut t = game(cards.clone())
        .field(A, &["Dragon", "Rock"])
        .hand(A, &["Mist"])
        .start();
    let rock = t.target("Rock");
    t.cast_and_resolve(A, "Mist", &[rock]);
    assert!(!t.lives("Dragon"));

    let mut t = game(cards)
        .field(A, &["Dragon", "Rock"])
        .hand(A, &["Mist", "Kill"])
        .start();
    let (it, rock) = (t.target("Dragon"), t.target("Rock"));
    t.cast_and_resolve(A, "Mist", &[it]);
    t.cast_and_resolve(A, "Kill", &[rock]);
    assert!(t.game.stack().is_empty());
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Dragon"));
}

/// "If you control no artifact" of an animated land counts after all effects: a card that is
/// an artifact only until end of turn.
#[test]
fn until_end_of_turn() {
    let gild = on_it(
        "Gild",
        json!({"modify": {"what": {"target": 0}, "gives": [{"add_type": "artifact"}]}}),
    );
    let kill = on_it("Kill", json!({"destroy": {"target": 0}}));
    let mut t = game(vec![dragon(), mana_rock("Rock", "{C}"), gild, kill])
        .field(A, &["Dragon", "Rock"])
        .hand(A, &["Gild", "Kill"])
        .start();
    let (it, rock) = (t.target("Dragon"), t.target("Rock"));
    t.cast_and_resolve(A, "Gild", &[it]);
    t.cast_and_resolve(A, "Kill", &[rock]);
    assert!(t.game.stack().is_empty() && t.lives("Dragon"));
    t.to(Step::End);
    assert!(t.lives("Dragon"));
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.lives("Dragon"));
}

// ---- One more step ----

/// What was said for "the next upkeep" happens once, and what happens in every upkeep twice.
#[test]
fn one_more_upkeep() {
    let bell = enchantment(
        "Bell",
        json!([trigger(upkeep("any"), json!([{"gain_life": {"amount": 1}}]))]),
    );
    let again = instant("Again", &[], json!([{"extra_steps": {"step": "upkeep"}}]));
    let plan = instant(
        "Plan",
        &[],
        json!([{"later": {"when": upkeep("any"), "do": [{"gain_life": {"amount": 100}}]}}]),
    );
    let mut t = game(vec![bell, again, plan])
        .field(A, &["Bell"])
        .hand(A, &["Again", "Again", "Plan"])
        .start();
    t.cast_and_resolve(A, "Plan", &[]);
    t.go_to_turn(2, Step::Upkeep);
    // In the turn of somebody else, too: it doesn't say "you get".
    t.cast_and_resolve(A, "Again", &[]);
    t.cast_and_resolve(A, "Again", &[]);
    assert_eq!(t.life(A), 121);
    t.to(Step::Draw);
    let steps = t.steps();
    let turn: Vec<_> = steps.iter().rev().take(5).rev().copied().collect();
    assert_eq!(
        turn,
        [Step::Untap, Step::Upkeep, Step::Upkeep, Step::Upkeep, Step::Draw]
    );
    assert_eq!(t.life(A), 123);
}

/// A step that is skipped is skipped once for each effect (614.10a), and one more step can be
/// skipped as well.
#[test]
fn skipped_and_once_more() {
    let again = instant("Again", &[], json!([{"extra_steps": {"step": "draw"}}]));
    let skip = instant("Skip", &[], json!([{"skip_step": {"who": "you", "step": "draw"}}]));
    let mut t = game(vec![again, skip])
        .hand(A, &["Again", "Again", "Skip"])
        .library_size(A, 20)
        .start();
    t.go_to_turn(3, Step::Draw);
    let hand = t.hand_size(A);
    t.cast_and_resolve(A, "Again", &[]);
    t.cast_and_resolve(A, "Again", &[]);
    t.cast_and_resolve(A, "Skip", &[]);
    t.to(Step::PrecombatMain);
    assert_eq!(t.hand_size(A), hand - 3 + 1);
    let steps = t.steps();
    let turn: Vec<_> = steps.iter().rev().take(4).rev().copied().collect();
    assert_eq!(turn, [Step::Upkeep, Step::Draw, Step::Draw, Step::PrecombatMain]);
}

/// Two end steps: "at the beginning of the next end step" happens in the first, and "until
/// end of turn" lasts until the only cleanup step.
#[test]
fn two_end_steps() {
    let again = instant("Again", &[], json!([{"extra_steps": {"step": "end"}}]));
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [3, 3]}]}},
            {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"gain_life": {"amount": 1}}]}}]),
    );
    let mut t = game(vec![again, grow, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Again", "Grow"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Grow", &[bear]);
    t.to(Step::End);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
    t.cast_and_resolve(A, "Again", &[]);
    t.pass();
    t.pass();
    assert_eq!((t.game.step(), t.game.turn()), (Step::End, 1));
    t.resolve_all();
    assert_eq!((t.life(A), t.pt("Bear")), (21, (5, 5)));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.pt("Bear"), (2, 2));
}
