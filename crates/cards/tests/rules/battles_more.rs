//! Real battles, cards that phase out and Sagas with read ahead, together with older cards.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn away(t: &Table) -> Vec<String> {
    let mut names: Vec<String> = t.game.view(A).phased_out.iter().map(|c| c.now.name.clone()).collect();
    names.sort();
    names
}
fn defense(t: &Table, name: &str) -> u32 {
    counters(t, name, "defense")
}
/// Plays on until the other side can be cast, and does that.
fn cast_it(t: &mut Table) {
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
}
/// Answers the target of an ability.
fn aim(t: &mut Table, at: Target) {
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(at));
}
fn duel_from_main(a: (&[&str], &[&str]), b: (&[&str], &[&str])) -> Table {
    let mut t = duel(a, b);
    t.to(Step::PrecombatMain);
    t
}

/// The same as [`setup`], with more cards for other zones.
fn setup_and(more: &[&str], a: (&[&str], &[&str]), b: (&[&str], &[&str])) -> Setup {
    real(&[a.0, a.1, b.0, b.1, more].concat())
        .field(A, &lands_and(a.0))
        .hand(A, a.1)
        .field(B, &lands_and(b.0))
        .hand(B, b.1)
}

// ---- Battles ----

/// The cards that were in the hand can be played, and not those that were drawn.
#[test]
fn invasion_of_kaldheim() {
    let mut t = setup_and(
        &["Craw Wurm", "Lightning Bolt"],
        (&[], &["Invasion of Kaldheim", "Grizzly Bears", "Hill Giant"]),
        (&[], &[]),
    )
    .on_top(A, &["Craw Wurm", "Lightning Bolt"])
    .start();
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Invasion of Kaldheim", &[]);
    assert!(t.in_exile("Grizzly Bears") && t.in_exile("Hill Giant"));
    assert!(t.holds(A, "Craw Wurm") && t.holds(A, "Lightning Bolt"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.castable("Grizzly Bears") && t.castable("Hill Giant"));
    t.go_to_turn(5, Step::PrecombatMain);
    assert!(!t.castable("Grizzly Bears"));
}

/// Its other side enters as a copy of a creature card in a graveyard, and is a 4/4 black
/// Zombie as well.
#[test]
fn invasion_of_amonkhet() {
    let mut s = setup_and(
        &["Serra Angel"],
        (&["Invasion of Amonkhet"], &["Vampire Hexmage"]),
        (&[], &[]),
    );
    s.seat(B).graveyard = vec!["Serra Angel".into()];
    let mut t = s.start();
    t.to(Step::PrecombatMain);
    let battle = t.target("Invasion of Amonkhet");
    t.cast_and_resolve(A, "Vampire Hexmage", &[]);
    t.activate(A, "Vampire Hexmage", &[battle]);
    cast_it(&mut t);
    t.resolve();
    let angel = t
        .options()
        .iter()
        .find(|c| t.game.describe(c).contains("Serra Angel"))
        .cloned();
    t.submit(angel.unwrap());
    t.resolve_all();
    let now = t.now("Serra Angel");
    assert!(now.is_a("Angel") && now.is_a("Zombie") && now.has(&Keyword::Flying));
    assert_eq!((t.pt("Serra Angel"), now.colors.len()), ((4, 4), 2));
}

/// "Search for a creature with mana value X or less", and the other side ignores blockers,
/// also when it attacks another battle. A Human doesn't.
#[test]
fn invasion_of_ikoria() {
    let mut t = setup_and(
        &["Craw Wurm", "Grizzly Bears"],
        (
            &["Invasion of Dominaria", "Vampire Hexmage"],
            &["Invasion of Ikoria", "Vampire Hexmage"],
        ),
        (&["Hill Giant"], &[]),
    )
    .on_top(A, &["Plains", "Craw Wurm", "Grizzly Bears"])
    .start();
    t.to(Step::PrecombatMain);
    t.cast(A, "Invasion of Ikoria", &[]);
    t.submit(Choice::Number(2));
    t.whatever();
    t.until(|t| t.asked() == "pick");
    let names: Vec<String> = t.options().iter().map(|c| t.game.describe(c)).collect();
    assert!(!names.iter().any(|n| n.contains("Craw Wurm")), "{names:?}");
    let bears = names.iter().position(|n| n.contains("Grizzly Bears")).unwrap();
    t.submit(t.options()[bears].clone());
    t.until(|t| t.has_priority());
    t.resolve_all();
    assert!(t.lives("Grizzly Bears"));
    let ikoria = t.target("Invasion of Ikoria");
    t.activate(A, "Vampire Hexmage", &[ikoria]);
    cast_it(&mut t);
    t.resolve_all();
    t.go_to_turn(3, Step::PrecombatMain);
    let other = t.target("Invasion of Dominaria");
    t.attack_what(other, &["Grizzly Bears"]);
    t.block(&[("Hill Giant", "Grizzly Bears")]);
    t.until(|t| t.asked() == "assign_damage" || t.game.step() == Step::PostcombatMain);
    assert_eq!(t.damage_choices(other), [0, 2]);
    t.submit(Choice::Number(2));
    t.to(Step::EndCombat);
    assert_eq!(defense(&t, "Invasion of Dominaria"), 3);
}

/// Proliferate and twice as many counters work for defense, too.
#[test]
fn more_defense() {
    let mut t = duel_from_main(
        (&["Doubling Season"], &["Invasion of Dominaria", "Tezzeret's Gambit"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Invasion of Dominaria", &[]);
    assert_eq!((defense(&t, "Invasion of Dominaria"), t.life(A)), (10, 24));
    t.cast(A, "Tezzeret's Gambit", &[]);
    t.resolve();
    let battle = t.target("Invasion of Dominaria");
    t.submit(Choice::Target(battle));
    t.until(|t| t.has_priority());
    t.resolve_all();
    assert_eq!(defense(&t, "Invasion of Dominaria"), 12);
}

/// Rule of Law counts the battle itself, so its other side has to wait for another turn.
#[test]
fn rule_of_law() {
    for same_turn in [true, false] {
        let mut t = duel_from_main(
            (&["Rule of Law", "Vampire Hexmage"], &["Invasion of Dominaria"]),
            (&[], &[]),
        );
        t.cast_and_resolve(A, "Invasion of Dominaria", &[]);
        if !same_turn {
            t.go_to_turn(2, Step::PrecombatMain);
        }
        let battle = t.target("Invasion of Dominaria");
        t.activate(A, "Vampire Hexmage", &[battle]);
        t.until(|t| t.asked() == "may_cast" || t.game.stack().is_empty());
        assert_eq!(t.asked() == "may_cast", !same_turn);
        assert!(t.in_exile("Invasion of Dominaria"));
    }
}

/// Other transformed permanents have trample and ward: the other sides of battles, but no
/// battle.
#[test]
fn invasion_of_pyrulea() {
    let mut t = duel_from_main(
        (
            &["Invasion of Pyrulea", "Invasion of Dominaria", "Invasion of Moag"],
            &["Vampire Hexmage", "Vampire Hexmage"],
        ),
        (&[], &[]),
    );
    for name in ["Invasion of Pyrulea", "Invasion of Dominaria"] {
        t.cast_and_resolve(A, "Vampire Hexmage", &[]);
        let it = t.target(name);
        t.activate(A, "Vampire Hexmage", &[it]);
        cast_it(&mut t);
        t.resolve_all();
    }
    assert!(t.now("Serra Faithkeeper").has(&Keyword::Trample));
    assert!(t.now("Serra Faithkeeper").has_named("ward"));
    assert!(!t.now("Invasion of Moag").has_named("ward"));
}

/// A battle card is a permanent card, so Invasion of Shandalar brings another one back.
#[test]
fn invasion_of_shandalar() {
    let mut s = setup((&[], &["Invasion of Shandalar"]), (&[], &[]));
    s = s.on_top(A, &["Forest"]);
    s.seat(A).graveyard = vec!["Invasion of Shandalar".into(), "Forest".into()];
    let mut t = s.start();
    t.to(Step::PrecombatMain);
    t.cast(A, "Invasion of Shandalar", &[]);
    t.until(|t| t.asked() == "choose_target");
    assert_eq!(t.options().len(), 3, "both cards, or none: {:?}", t.options());
    t.submit(t.options()[0].clone());
    t.submit(t.options()[0].clone());
    t.resolve_all();
    assert_eq!(t.hand_size(A), 2 + t.hand_size(B));
}

// ---- Phasing ----

/// Each activation flips a coin. Once it has phased out, it can't be sacrificed any more.
#[test]
fn frenetic_efreet() {
    let mut out = [0, 0];
    for n in 0..12 {
        let mut s = setup((&["Frenetic Efreet"], &[]), (&[], &[]));
        s = s.library_size(A, 20 + n);
        let mut t = s.start();
        t.to(Step::PrecombatMain);
        for _ in 0..6 {
            t.activate(A, "Frenetic Efreet", &[]);
        }
        t.resolve_all();
        let gone = !away(&t).is_empty();
        assert!(gone != t.in_graveyard(A, "Frenetic Efreet"));
        out[gone as usize] += 1;
    }
    assert_eq!(out[0] + out[1], 12);
}

/// Time and Tide lets the Imp come and the Drake go at the same time.
#[test]
fn time_and_tide() {
    let mut t = duel_from_main(
        (
            &["Teferi's Drake", "Teferi's Imp"],
            &["Time and Tide", "Reality Ripple", "Hill Giant"],
        ),
        (&[], &[]),
    );
    let imp = t.target("Teferi's Imp");
    t.cast(A, "Reality Ripple", &[imp]);
    t.resolve();
    // It phases out: discard a card.
    t.until(|t| t.asked() != "priority" || t.game.stack().is_empty());
    let giant = t.in_hand(A, "Hill Giant");
    t.submit(Choice::Object(giant));
    t.resolve_all();
    let before = t.hand_size(A);
    t.cast_and_resolve(A, "Time and Tide", &[]);
    assert_eq!(away(&t), ["Teferi's Drake"]);
    assert_eq!(t.hand_size(A), before, "one card cast and one drawn");
}

/// It is a creature as its ability resolves, so it phases out with all the others. Nothing
/// is left that could remove its counters (a ruling).
#[test]
fn out_of_time_and_opalescence() {
    let mut t = duel_from_main(
        (&["Opalescence", "Grizzly Bears"], &["Out of Time"]),
        (&["Craw Wurm"], &[]),
    );
    t.cast_and_resolve(A, "Out of Time", &[]);
    assert_eq!(away(&t), ["Craw Wurm", "Grizzly Bears", "Out of Time"]);
    t.go_to_turn(6, Step::Draw);
    assert_eq!(away(&t), ["Craw Wurm", "Grizzly Bears", "Out of Time"]);
}

/// One counter for each creature, and all of them come back when the last one is removed.
#[test]
fn out_of_time() {
    let mut t = duel_from_main((&["Grizzly Bears"], &["Out of Time"]), (&["Craw Wurm"], &[]));
    t.cast_and_resolve(A, "Out of Time", &[]);
    assert_eq!(counters(&t, "Out of Time", "time"), 2);
    t.go_to_turn(3, Step::Draw);
    assert_eq!(counters(&t, "Out of Time", "time"), 1);
    assert_eq!(away(&t), ["Craw Wurm", "Grizzly Bears"]);
    t.go_to_turn(5, Step::Draw);
    assert!(t.in_graveyard(A, "Out of Time") && away(&t).is_empty());
}

/// A spell that targets a Spirit lets it phase out, so the spell has no target. When it
/// is back, there is a new Spirit.
#[test]
fn king_of_the_oathbreakers() {
    let mut t = duel_from_main((&["King of the Oathbreakers"], &[]), (&[], &["Lightning Bolt"]));
    let king = t.target("King of the Oathbreakers");
    t.cast(B, "Lightning Bolt", &[king]);
    t.resolve_all();
    assert_eq!(away(&t), ["King of the Oathbreakers"]);
    assert!(t.in_graveyard(B, "Lightning Bolt"));
    t.go_to_turn(3, Step::Draw);
    assert_eq!(
        (
            t.target("King of the Oathbreakers"),
            t.object("King of the Oathbreakers").damage
        ),
        (king, 0)
    );
    let spirit = t.all_on_field("Spirit");
    assert_eq!(spirit.len(), 1);
    // It entered tapped after its player untapped.
    assert!(t.game.object(spirit[0]).unwrap().tapped);
}

/// What phased out for as long as the Saga is there phases in after it is gone, and not
/// earlier. With read ahead, "I, II" happens once if it starts at II.
#[test]
fn the_phasing_of_zhalfir() {
    let mut t = duel_from_main((&[], &["The Phasing of Zhalfir"]), (&["Craw Wurm", "Hill Giant"], &[]));
    t.cast(A, "The Phasing of Zhalfir", &[]);
    t.resolve();
    t.submit(Choice::Number(2));
    let wurm = t.target("Craw Wurm");
    aim(&mut t, wurm);
    t.resolve_all();
    assert_eq!(away(&t), ["Craw Wurm"]);
    t.go_to_turn(2, Step::Draw);
    assert_eq!(away(&t), ["Craw Wurm"]);
    // The last chapter destroys the Giant, and the Saga is over.
    t.go_to_turn(3, Step::BeginCombat);
    assert!(t.in_graveyard(A, "The Phasing of Zhalfir") && t.in_graveyard(B, "Hill Giant"));
    assert_eq!(t.all_on_field("Phyrexian").len(), 1);
    t.go_to_turn(4, Step::Draw);
    assert_eq!(t.target("Craw Wurm"), wurm);
}

/// Attackers phase out at end of combat, so they don't have to fear the next turn, and are
/// back in time to attack again.
#[test]
fn teferis_veil() {
    let mut t = duel_from_main((&["Teferi's Veil", "Craw Wurm"], &[]), (&["Hill Giant"], &[]));
    t.attack(&["Craw Wurm"]);
    t.to(Step::PostcombatMain);
    assert_eq!((away(&t), t.life(B)), (vec!["Craw Wurm".to_string()], 14));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!t.object("Craw Wurm").tapped);
}

/// Oubliette on a creature that is a copy: it is still that copy when it is back, tapped.
#[test]
fn oubliette_and_clone() {
    let mut t = duel_from_main((&["Craw Wurm"], &["Clone"]), (&[], &["Oubliette", "Disenchant"]));
    let wurm = t.on_field("Craw Wurm");
    t.cast(A, "Clone", &[]);
    t.resolve();
    t.submit(Choice::Object(wurm));
    let copy = *t.all_on_field("Craw Wurm").iter().find(|id| **id != wurm).unwrap();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Oubliette", &[]);
    aim(&mut t, Target::Object(copy));
    t.resolve_all();
    assert_eq!(away(&t), ["Craw Wurm"]);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(away(&t), ["Craw Wurm"]);
    let it = t.target("Oubliette");
    t.cast_and_resolve(B, "Disenchant", &[it]);
    let o = t.game.object(copy).unwrap();
    assert!(o.tapped);
    assert_eq!(t.game.characteristics(copy).unwrap().power, Some(6));
}

// ---- Read ahead ----

/// Barbara Wright gives read ahead to the other Sagas as well.
#[test]
fn barbara_wright() {
    let mut t = duel_from_main((&["Barbara Wright"], &["The Eldest Reborn"]), (&["Hill Giant"], &[]));
    t.cast(A, "The Eldest Reborn", &[]);
    t.resolve();
    assert_eq!(t.options().len(), 3);
    t.submit(Choice::Number(3));
    t.resolve_all();
    // Only the last chapter, and that finds no card.
    assert!(t.in_graveyard(A, "The Eldest Reborn") && t.lives("Hill Giant"));
}
