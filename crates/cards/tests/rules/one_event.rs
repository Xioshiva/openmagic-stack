//! What counts as one event: damage from several creatures or to several of them, cards that
//! go together, attacks of one player (rules 603.2c, 510.2 and 608.2f).

use crate::real::*;
use crate::table::*;
use rules_core::*;

const C: PlayerId = PlayerId(2);

/// Resolves everything, with the first answer to each question.
fn finish(t: &mut Table) {
    while !t.game.stack().is_empty() || !t.has_priority() {
        t.resolve_all();
        t.whatever();
    }
}

/// Attacks and blocks like this, and goes on until the damage is dealt.
fn fight(t: &mut Table, attack: &[&str], block: &[(&str, &str)]) {
    t.attack(attack);
    if !block.is_empty() {
        t.block(block);
    }
    t.to(Step::CombatDamage);
}

/// Dealt damage by two blockers at once, enrage and the like trigger once (rulings on
/// Ripjaw Raptor and Boros Reckoner), and they see the total.
#[test]
#[ignore = "engine: once for each source"]
fn dealt_by_two_blockers() {
    let theirs = ["Hill Giant", "Craw Wurm"];
    let mut t = duel((&["Ripjaw Raptor"], &[]), (&theirs, &[]));
    fight(
        &mut t,
        &["Ripjaw Raptor"],
        &[("Hill Giant", "Ripjaw Raptor"), ("Craw Wurm", "Ripjaw Raptor")],
    );
    finish(&mut t);
    assert_eq!(t.hand_size(A), 1);

    let mut t = duel((&["Boros Reckoner"], &[]), (&theirs, &[]));
    t.attack(&["Boros Reckoner"]);
    t.block(&[("Hill Giant", "Boros Reckoner"), ("Craw Wurm", "Boros Reckoner")]);
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(Target::Player(B)));
    assert_eq!(t.asked(), "priority", "there is only one trigger");
    t.resolve_all();
    assert_eq!(t.life(B), 20 - 3 - 6);
}

/// One creature that hits several creatures and the player deals damage once: two counters
/// for the Jitte, and one for Five-Alarm Fire (its ruling), whatever it hits.
#[test]
#[ignore = "engine: once for each object and player that is hit"]
fn hitting_two_blockers() {
    let theirs = ["Hill Giant", "Grizzly Bears"];
    let both = [
        ("Hill Giant", "Colossal Dreadmaw"),
        ("Grizzly Bears", "Colossal Dreadmaw"),
    ];
    let mut t = duel((&["Colossal Dreadmaw", "Umezawa's Jitte"], &[]), (&theirs, &[]));
    let at = t.target("Colossal Dreadmaw");
    t.activate(A, "Umezawa's Jitte", &[at]);
    t.resolve_all();
    fight(&mut t, &["Colossal Dreadmaw"], &both);
    finish(&mut t);
    assert_eq!(counters(&t, "Umezawa's Jitte", "charge"), 2);

    let mut t = duel(
        (&["Colossal Dreadmaw", "Five-Alarm Fire", "Craw Wurm"], &[]),
        (&theirs, &[]),
    );
    fight(&mut t, &["Colossal Dreadmaw", "Craw Wurm"], &both);
    finish(&mut t);
    assert_eq!(counters(&t, "Five-Alarm Fire", "blaze"), 2);
}

/// Together it is 4 damage.
#[test]
fn spinneret_and_spiderling() {
    let name = "Spinneret and Spiderling";
    for (block, triggers) in [(false, true), (true, true)] {
        let mut t = duel((&[name], &["Colossal Might"]), (&["Memnite"], &[]));
        let it = t.target(name);
        t.cast_and_resolve(A, "Colossal Might", &[it]);
        let blocks: &[_] = if block { &[("Memnite", name)] } else { &[] };
        let library = t.game.player(A).library.len();
        fight(&mut t, &[name], blocks);
        finish(&mut t);
        assert_eq!(library - t.game.player(A).library.len(), triggers as usize, "{block}");
    }
}

/// "Triggers only once whenever enchanted player is dealt combat damage, no matter how many
/// creatures" (ruling).
#[test]
#[ignore = "card: once for each creature"]
fn grievous_wound() {
    let mut t = duel((&["Hill Giant", "Grizzly Bears"], &["Grievous Wound"]), (&[], &[]));
    t.cast_and_resolve(A, "Grievous Wound", &[Target::Player(B)]);
    fight(&mut t, &["Hill Giant", "Grizzly Bears"], &[]);
    finish(&mut t);
    assert_eq!(t.life(B), 7, "15, and half of it");
}

/// "Dies under your control": not a creature of an opponent.
#[test]
#[ignore = "card: also when it dies under another player's control"]
fn desperate_measures() {
    for mine in [true, false] {
        let bears = ["Grizzly Bears"];
        let field: (&[&str], &[&str]) = if mine { (&bears, &[]) } else { (&[], &bears) };
        let mut t = duel((field.0, &["Desperate Measures", "Shock"]), (field.1, &[]));
        let at = t.target("Grizzly Bears");
        t.cast_and_resolve(A, "Desperate Measures", &[at]);
        t.cast_and_resolve(A, "Shock", &[at]);
        assert!(!t.lives("Grizzly Bears"));
        assert_eq!(t.hand_size(A), if mine { 2 } else { 0 }, "{mine}");
    }
}

/// The power of a creature that wasn't destroyed counts too (ruling).
#[test]
#[ignore = "card: only the power of those that were destroyed"]
fn angrath_minotaur_pirate() {
    let name = "Angrath, Minotaur Pirate";
    let theirs = ["Craw Wurm", "Darksteel Gargoyle"];
    let mut t = duel((&[name], &[]), (&theirs, &[]));
    for turn in [1, 3, 5] {
        t.go_to_turn(turn, Step::PrecombatMain);
        let up = t.activations(name)[0].clone();
        t.submit(up);
        t.submit(Choice::Target(Target::Player(B)));
        finish(&mut t);
    }
    t.go_to_turn(7, Step::PrecombatMain);
    let life = t.life(B);
    let last = t.activations(name).last().unwrap().clone();
    t.submit(last);
    t.submit(Choice::Target(Target::Player(B)));
    finish(&mut t);
    assert!(t.lives("Darksteel Gargoyle") && !t.lives("Craw Wurm"));
    assert_eq!(life - t.life(B), 6 + 3);
}

/// "Lands you control don't untap": also those that come later in the turn (ruling).
#[test]
#[ignore = "card: only lands that are there as it resolves"]
fn hazorets_undying_fury() {
    let mut t = setup((&[], &["Hazoret's Undying Fury", "Adarkar Wastes"]), (&[], &[]))
        .on_top(A, &["Pebble", "Pebble", "Pebble", "Pebble"])
        .start();
    t.cast(A, "Hazoret's Undying Fury", &[]);
    finish(&mut t);
    let wastes = t.in_hand(A, "Adarkar Wastes");
    t.submit(Choice::PlayLand(wastes));
    let tap = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if t.game.name(*object) == "Adarkar Wastes");
    let tap = t.options().iter().find(tap).unwrap().clone();
    t.submit(tap);
    assert!(t.object("Adarkar Wastes").tapped);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.object("Adarkar Wastes").tapped);
    t.go_to_turn(5, Step::PrecombatMain);
    assert!(!t.object("Adarkar Wastes").tapped);
}

/// "The same player sacrifices each of the three permanents" (ruling): there is one target.
#[test]
#[ignore = "card: it has three targets"]
fn invoke_despair() {
    let mut t = setup((&[], &["Invoke Despair"]), (&["Grizzly Bears"], &[]))
        .players(3)
        .start();
    t.cast(A, "Invoke Despair", &[Target::Player(B)]);
    finish(&mut t);
    assert!(t.in_graveyard(B, "Grizzly Bears"));
    assert_eq!((t.life(B), t.life(C), t.hand_size(A)), (16, 20, 2));
}

/// If it goes to exile instead, it triggers and comes back from there (ruling).
#[test]
#[ignore = "engine: a trigger works from only one zone"]
fn quagnoth() {
    for replaced in [false, true] {
        let field: &[&str] = if replaced { &["Rest in Peace"] } else { &[] };
        let mut t = duel((field, &["Quagnoth"]), (&[], &["Mind Rot"]));
        t.go_to_turn(2, Step::PrecombatMain);
        let cards = t.hand_size(A);
        t.cast_and_resolve(B, "Mind Rot", &[Target::Player(A)]);
        finish(&mut t);
        assert!(t.holds(A, "Quagnoth") || cards > 2, "exiled: {replaced}");
    }
}

/// Without a card to discard, an opponent loses life (ruling).
#[test]
fn professor_onyx() {
    let name = "Professor Onyx";
    let mut t = setup((&[name], &[]), (&[], &[])).library_size(A, 40).start();
    for turn in [1, 3, 5] {
        t.go_to_turn(turn, Step::PrecombatMain);
        let up = t.activations(name)[0].clone();
        t.submit(up);
        finish(&mut t);
    }
    t.go_to_turn(7, Step::PrecombatMain);
    assert_eq!((t.hand_size(B), t.life(B)), (3, 20));
    let last = t.activations(name).last().unwrap().clone();
    t.submit(last);
    finish(&mut t);
    assert_eq!((t.hand_size(B), t.life(B)), (0, 20 - 4 * 3));
}

/// One creature with lifelink is one gain of life, however many it hits (ruling on
/// Wax-Wane Witness), and two of them are two.
#[test]
#[ignore = "engine: life is gained once for each object that is hit"]
fn lifelink_and_the_witness() {
    let theirs = ["Hill Giant", "Grizzly Bears"];
    let mut t = duel(
        (&["Wax-Wane Witness", "Colossal Dreadmaw", "True Conviction"], &[]),
        (&theirs, &[]),
    );
    let before = t.pt("Wax-Wane Witness");
    fight(
        &mut t,
        &["Colossal Dreadmaw"],
        &[
            ("Hill Giant", "Colossal Dreadmaw"),
            ("Grizzly Bears", "Colossal Dreadmaw"),
        ],
    );
    finish(&mut t);
    assert_eq!(t.pt("Wax-Wane Witness").0 - before.0, 2, "double strike");
}
