//! Controlling another player (rule 724) with older rules: ended and skipped turns, copies,
//! costs, commanders, face-down cards, and choices that several players make.

use crate::commander::legend;
use crate::picking::{choose, names};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn control(name: &str, during: &str) -> Json {
    let how = json!({"who": {"target": 0}, "during": during});
    instant(name, &[json!({"player": "any"})], json!([{"control_player": how}]))
}
fn free(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn all() -> Vec<Json> {
    vec![
        control("Mind", "next_turn"),
        control("Other Mind", "next_turn"),
        control("Charge", "next_combat"),
        free("Halt", json!([{"end": "turn"}])),
        free("Peace", json!([{"end": "combat"}])),
        free("Gain", json!([{"gain_life": {"amount": 1}}])),
        free(
            "Edict",
            json!([{"sacrifice": {"what": {"type": "creature"}, "who": "each_player"}}]),
        ),
        instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}])),
        creature("Bear", 2, 2),
        creature("Ox", 3, 3),
        creature("Cow", 1, 1),
    ]
}
fn master(t: &Table, p: PlayerId) -> PlayerId {
    t.game.master_of(p)
}
/// Whose decision it is, and who makes it.
fn both_of(t: &Table) -> (PlayerId, PlayerId) {
    (t.player_to_act(), t.asked_player())
}

/// Rules 724.1a and 724.9: control over yourself overwrites that of another player.
#[test]
fn back_to_themselves() {
    for later in [false, true] {
        let mut t = game(all()).hand(A, &["Mind"]).hand(B, &["Other Mind"]).start();
        for p in if later { [A, B] } else { [B, A] } {
            t.cast(p, if p == A { "Mind" } else { "Other Mind" }, &[Target::Player(B)]);
            t.resolve();
        }
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!(both_of(&t), (B, if later { B } else { A }));
        t.go_to_turn(4, Step::Upkeep);
        assert_eq!(both_of(&t), (B, B));
    }
}

/// Rule 724.1: it lasts until the next turn begins, also if the turn ends early, and the
/// player discards what the other one chooses.
#[test]
fn until_the_next_turn_begins() {
    let many = ["Bear"; 8];
    let mut t = game(all()).hand(A, &["Mind", "Halt"]).hand(B, &many).start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    t.go_to_turn(2, Step::Upkeep);
    t.cast(A, "Halt", &[]);
    t.resolve();
    assert_eq!((t.asked().as_str(), both_of(&t)), ("discard", (B, A)));
    t.submit(t.options()[0].clone());
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!((master(&t, B), t.hand_size(B)), (B, 7));
}

/// "During their next combat phase": it is over with the phase, however that ends.
#[test]
fn a_combat_phase_that_ends_early() {
    for how in ["Halt", "Peace"] {
        let mut t = game(all()).hand(A, &["Charge", how]).field(B, &["Ox"]).start();
        t.cast_and_resolve(A, "Charge", &[Target::Player(B)]);
        t.go_to_turn(2, Step::BeginCombat);
        assert_eq!(both_of(&t), (B, A));
        t.cast(A, how, &[]);
        t.resolve();
        t.until(|t| t.has_priority());
        assert_eq!(master(&t, B), B, "{how}");
        t.go_to_turn(4, Step::BeginCombat);
        assert_eq!(master(&t, B), B, "{how}");
    }
}

/// A combat phase that is skipped is not the next one (ruling on Secret of Bloodbending),
/// and only the first of two phases counts.
#[test]
fn which_combat_phase() {
    let skip = instant(
        "Skip",
        &[json!({"player": "any"})],
        json!([{"skip_step": {"who": {"target": 0}, "step": "begin_combat"}}]),
    );
    let again = free("Again", json!([{"extra_phases": ["combat", "main"]}]));
    let mut t = game([all(), vec![skip, again]].concat())
        .hand(A, &["Charge", "Skip"])
        .hand(B, &["Again"])
        .field(B, &["Ox"])
        .start();
    t.cast_and_resolve(A, "Charge", &[Target::Player(B)]);
    t.cast_and_resolve(A, "Skip", &[Target::Player(B)]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.until(|t| t.game.step() != Step::PrecombatMain);
    assert_eq!(t.game.step(), Step::PostcombatMain);
    t.go_to_turn(4, Step::PrecombatMain);
    t.cast(B, "Again", &[]);
    t.resolve();
    for by in [A, B] {
        t.go_to_attackers();
        assert_eq!(both_of(&t), (B, by));
        t.submit(Choice::Done);
        t.until(|t| t.game.step() != Step::DeclareAttackers && t.game.step() != Step::EndCombat);
    }
}

/// Rule 724.8: with choices of several players, one makes both, first that of the active
/// player (rule 101.4).
#[test]
fn choices_of_everybody() {
    let mut t = game(all())
        .players(3)
        .hand(A, &["Mind", "Edict"])
        .field(A, &["Bear", "Cow"])
        .field(B, &["Ox", "Cow"])
        .field(C, &["Ox", "Bear"])
        .start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    t.go_to_turn(2, Step::Upkeep);
    t.cast(A, "Edict", &[]);
    t.resolve();
    for (whose, by, what) in [(B, A, "Ox"), (C, C, "Bear"), (A, A, "Cow")] {
        assert_eq!(both_of(&t), (whose, by));
        choose(&mut t, what);
    }
    assert!(t.has_priority());
    assert!(t.in_graveyard(B, "Ox") && t.in_graveyard(C, "Bear") && t.in_graveyard(A, "Cow"));
}

/// Rule 707.10: a copy of the spell resolves first, so the original is the last one.
#[test]
fn a_copied_spell() {
    let fork = instant(
        "Fork",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}, "new_targets": false}}]),
    );
    let mut t = game([all(), vec![fork]].concat())
        .players(3)
        .hand(A, &["Mind"])
        .hand(C, &["Fork"])
        .start();
    t.cast(A, "Mind", &[Target::Player(B)]);
    let mind = Target::Object(t.game.stack()[0].id);
    t.cast(C, "Fork", &[mind]);
    t.resolve_all();
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(master(&t, B), A);
}

/// Rule 724.5a: only the mana and the life of the player who is controlled.
#[test]
fn with_their_own_mana_and_life() {
    let paid = with(
        free("Paid", json!([{"draw": {"count": 1}}])),
        json!({"cost": "{1}{B/P}"}),
    );
    let mut t = game([all(), vec![paid, mana_rock("Rock", "{1}"), mana_rock("Jet", "{B}")]].concat())
        .hand(A, &["Mind"])
        .field(A, &["Jet", "Jet"])
        .hand(B, &["Paid"])
        .field(B, &["Rock"])
        .start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    t.go_to_turn(2, Step::Upkeep);
    let jet = t.all_on_field("Jet");
    let taps = |c: &Choice| matches!(c, Choice::TapForMana { object, .. } if jet.contains(object));
    assert!(!t.options().iter().any(taps), "A's own mana is not for B");
    t.cast(B, "Paid", &[]);
    t.resolve();
    assert_eq!((t.life(A), t.life(B)), (20, 18));
    t.give_priority(A);
    assert!(t.options().iter().any(taps));
}

/// The commander of the player who is controlled: whether it goes back is a choice of
/// theirs (rule 903.9a), so the other one makes it.
#[test]
fn their_commander() {
    let mut t = game([all(), vec![legend("Boss", 4, 4)]].concat())
        .commanders(B, &["Boss"])
        .hand(A, &["Mind", "Kill"])
        .start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_commander(B, "Boss");
    t.resolve_all();
    let boss = t.target("Boss");
    t.cast(A, "Kill", &[boss]);
    t.resolve();
    assert_eq!(both_of(&t), (B, A), "{}", t.asked());
    t.no();
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.in_graveyard(B, "Boss") && t.in_command(B, "Boss").is_none());
}

/// Rule 724.4: also the face-down permanents that B can look at, but only during the turn.
#[test]
fn what_lies_face_down() {
    let moth = with(
        creature("Moth", 4, 4),
        json!({"cost": "{7}", "keywords": [{"morph": "{0}"}]}),
    );
    let mut t = game([all(), vec![moth, mana_rock("Rock", "{3}")]].concat())
        .players(3)
        .hand(A, &["Mind"])
        .hand(B, &["Moth"])
        .field(B, &["Rock"])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_by(B, "Moth", "morph");
    t.resolve_all();
    t.cast(A, "Mind", &[Target::Player(B)]);
    t.resolve();
    let hidden = *t.game.battlefield().last().unwrap();
    let front = |t: &Table, p: PlayerId| {
        let view = t.game.view(p);
        view.card(hidden).unwrap().secret.is_some()
    };
    assert_eq!([A, B, C].map(|p| front(&t, p)), [false, true, false]);
    t.go_to_turn(5, Step::Upkeep);
    assert_eq!([A, B, C].map(|p| front(&t, p)), [true, true, false]);
    // A turns it up for them.
    let up = |c: &&Choice| matches!(c, Choice::Special { .. });
    t.give_priority(B);
    let up = t.options().iter().find(up).unwrap().clone();
    t.submit(up);
    t.whatever();
    assert!(t.lives("Moth"));
    assert_eq!(t.now("Moth").controller, B);
}

/// Everything that B's spells ask: A chooses for them, and so B can't name what they want.
#[test]
fn their_spells_and_triggers() {
    let find = free(
        "Find",
        json!([{"search": {"what": {"type": "creature"}, "to": "hand"}}]),
    );
    let bell = card(
        "Bell",
        json!({"types": ["enchantment"], "abilities": [trigger(
            json!({"step_begins": {"step": "upkeep"}}),
            json!([{"may": {"do": [{"gain_life": {"amount": 5}}]}}]))]}),
    );
    let mut t = game([all(), vec![find, bell]].concat())
        .hand(A, &["Mind"])
        .hand(B, &["Find"])
        .field(B, &["Bell"])
        .on_top(B, &["Pebble", "Pebble", "Cow", "Ox"])
        .start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    t.until(|t| t.game.turn() == 2 && t.asked() == "may");
    assert_eq!(both_of(&t), (B, A));
    t.no();
    t.to(Step::PrecombatMain);
    t.cast(B, "Find", &[]);
    t.resolve();
    assert_eq!(
        (both_of(&t), names(&t)),
        ((B, A), vec!["Cow".to_string(), "Ox".to_string()])
    );
    choose(&mut t, "Cow");
    assert!(t.holds(B, "Cow") && t.life(B) == 20);
}

/// Rule 724.3: everything else stays as it is. "An opponent" of B is still A, and A can
/// aim B's spells at B.
#[test]
fn opponents_stay_opponents() {
    let foe = instant(
        "Foe",
        &[json!({"player": "opponent"})],
        json!([{"lose_life": {"amount": 3, "who": {"target": 0}}}]),
    );
    let mut t = game([all(), vec![foe]].concat())
        .players(3)
        .hand(A, &["Mind"])
        .hand(B, &["Foe"])
        .start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(B);
    t.submit(Choice::Cast(t.in_hand(B, "Foe")));
    let targets = [C, A].map(|p| Choice::Target(Target::Player(p)));
    assert_eq!(t.options(), targets);
    t.submit(targets[0].clone());
    t.resolve();
    assert_eq!((t.life(A), t.life(C)), (20, 17));
}

/// Two players can be controlled at once, each in their own turn; and one who controls the
/// turn is controlled in their own.
#[test]
fn everybody_by_somebody() {
    let mut t = game(all())
        .players(3)
        .hand(A, &["Mind", "Other Mind"])
        .hand(B, &["Mind"])
        .start();
    t.cast_and_resolve(A, "Mind", &[Target::Player(B)]);
    t.cast_and_resolve(A, "Other Mind", &[Target::Player(C)]);
    t.cast(B, "Mind", &[Target::Player(A)]);
    t.resolve();
    for (turn, of, by) in [(2, B, A), (3, C, A), (4, A, B), (5, B, B)] {
        t.go_to_turn(turn, Step::Upkeep);
        assert_eq!((t.player_to_act(), master(&t, of)), (of, by), "turn {turn}");
        for p in [A, B, C].into_iter().filter(|p| *p != of) {
            assert_eq!(master(&t, p), p);
        }
    }
}

/// Extra turns are made last in, first out (rule 500.7), and only the first one is
/// controlled.
#[test]
fn with_extra_turns() {
    let more = free("More", json!([{"extra_turn": "you"}, {"extra_turn": "you"}]));
    let mut t = game([all(), vec![more]].concat())
        .hand(A, &["Mind"])
        .hand(B, &["More"])
        .start();
    t.cast(B, "More", &[]);
    t.resolve();
    t.cast(A, "Mind", &[Target::Player(B)]);
    t.resolve();
    for (turn, active, by) in [(2, B, A), (3, B, B), (4, B, B), (5, A, B)] {
        t.go_to_turn(turn, Step::Upkeep);
        assert_eq!((t.game.active_player(), master(&t, B)), (active, by), "turn {turn}");
    }
}

/// Rule 800.4a: control over a player ends when the one who has it leaves. A later effect
/// had overwritten an earlier one, and that one is not gone.
#[test]
fn without_the_last_one() {
    let mut t = game(all())
        .players(4)
        .hand(A, &["Mind"])
        .hand(C, &["Other Mind"])
        .start();
    t.cast(A, "Mind", &[Target::Player(B)]);
    t.resolve();
    t.cast(C, "Other Mind", &[Target::Player(B)]);
    t.resolve();
    t.leave(C);
    t.go_to_turn(2, Step::Upkeep);
    assert_ne!(master(&t, B), C);
}
