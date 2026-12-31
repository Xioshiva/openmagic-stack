//! Cards that return by themselves from the graveyard, spells that may be cast
//! from there once, and numbers made of two parts.

use crate::real::*;
use crate::table::*;
use rules_core::*;

type Side<'a> = (&'a [&'a str], &'a [&'a str]);

/// Two players, with these cards in their graveyards.
fn with(a: Side, b: Side, graves: [&[&str]; 2]) -> Setup {
    let mut s = setup_and(a, b, &graves.concat());
    for (p, cards) in [A, B].into_iter().zip(graves) {
        s.seat(p).graveyard = cards.iter().map(|n| n.to_string()).collect();
    }
    s
}

/// "Whenever an opponent gains life, you may pay {R}. If you do, return this card from your
/// graveyard to your hand."
#[test]
fn punishing_fire() {
    let mut t = with((&[], &["Sacred Nectar"]), (&[], &[]), [&["Punishing Fire"]; 2]).start();
    t.cast(A, "Sacred Nectar", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 24);
    t.yes();
    t.submit(Choice::AutoPay);
    // Only the one of the opponent.
    assert_eq!(t.asked(), "priority");
    assert!(t.holds(B, "Punishing Fire"));
    assert!(t.in_graveyard(A, "Punishing Fire"));
}

/// "Whenever you cast an Eldrazi creature spell with mana value 7 or greater, you may exile this
/// card from your graveyard. If you do, this card deals 5 damage to each creature."
#[test]
fn kozileks_return() {
    let cast = |name: &str| {
        let (a, b): (Side, Side) = ((&["Hill Giant"], &[name]), (&["Serra Angel"], &[]));
        let mut t = with(a, b, [&["Kozilek's Return"], &[]]).start();
        t.cast(A, name, &[]);
        t
    };
    let mut t = cast("Ulamog's Crusher");
    t.resolve();
    t.yes();
    assert!(!t.in_graveyard(A, "Kozilek's Return"));
    assert!(t.in_graveyard(A, "Hill Giant"));
    assert!(t.in_graveyard(B, "Serra Angel"));
    // The spell is still on the stack.
    assert!(!t.lives("Ulamog's Crusher"));
    t.resolve();
    assert!(t.lives("Ulamog's Crusher"));

    let mut t = cast("Eldrazi Devastator");
    assert_eq!(t.game.stack().len(), 2);
    t.resolve();
    t.no();
    assert!(t.lives("Hill Giant"));
    // An Eldrazi, but too small.
    let t = cast("Kozilek's Channeler");
    assert_eq!(t.game.stack().len(), 1);
}

/// "When you roll a natural 20, return this card from your graveyard to your hand." A 6 on a
/// die with six sides is no such thing.
#[test]
fn critical_hit() {
    let mut seen = [false, false];
    for seed in 0..60 {
        let (a, b): (Side, Side) = ((&[], &["Farideh's Fireball"]), (&["Hill Giant"], &[]));
        let mut t = with(a, b, [&["Critical Hit"], &[]]).start_with(seed);
        let giant = t.target("Hill Giant");
        t.cast_and_resolve(A, "Farideh's Fireball", &[giant]);
        t.resolve_all();
        let natural = |e: &Event| {
            matches!(
                e,
                Event::DiceRolled {
                    sides: 20,
                    natural: 20,
                    ..
                }
            )
        };
        let twenty = t.log.iter().any(natural);
        assert_eq!(t.holds(A, "Critical Hit"), twenty);
        seen[twenty as usize] = true;
    }
    assert_eq!(seen, [true, true]);
}

/// "You may cast target enchantment card from your graveyard this turn." It costs as much as
/// always, and it is gone after the turn.
#[test]
fn norika_yamazaki() {
    let norika = "Norika Yamazaki, the Poet";
    let ready = || {
        let graves: [&[&str]; 2] = [&["Glorious Anthem", "Hill Giant"], &[]];
        let mut t = with((&[norika], &[]), (&[], &[]), graves).start();
        t.attack(&[norika]);
        // The Hill Giant is no enchantment.
        assert_eq!((t.asked().as_str(), t.options().len()), ("choose_target", 1));
        t.whatever();
        t.resolve();
        t
    };
    let mut t = ready();
    t.go_to_turn(1, Step::PostcombatMain);
    let there = |c: &&Choice| matches!(c, Choice::Cast(id) if t.game.name(*id) == "Glorious Anthem");
    let c = t.options().iter().find(there).unwrap().clone();
    t.submit(c);
    t.submit(Choice::AutoPay);
    t.resolve();
    assert_eq!(t.pt(norika), (4, 3));

    let mut t = ready();
    t.go_to_turn(3, Step::PrecombatMain);
    let can = t.options().iter().any(|c| matches!(c, Choice::Cast { .. }));
    assert!(!can);
}

/// "Prevent that damage and mill twice that many cards."
#[test]
fn angel_of_suffering() {
    let mut t = duel((&[], &["Lightning Bolt"]), (&["Angel of Suffering"], &[]));
    let you = Target::Player(B);
    t.cast_and_resolve(A, "Lightning Bolt", &[you]);
    assert_eq!(t.life(B), 20);
    assert_eq!(t.game.player(B).library.len(), 4);
}

/// "The number of Elves you control plus the number of Elf cards in your graveyard."
#[test]
fn abomination_of_llanowar() {
    let abomination = "Abomination of Llanowar";
    let graves: [&[&str]; 2] = [&["Llanowar Elves", "Elvish Mystic", "Hill Giant"], &["Elvish Mystic"]];
    let field: &[&str] = &[abomination, "Llanowar Elves"];
    let t = with((field, &[]), (&["Llanowar Elves"], &[]), graves).start();
    // It is an Elf itself.
    assert_eq!(t.pt(abomination), (4, 4));
}

/// Dark Intimations: the planeswalker that was cast enters with one more counter.
#[test]
fn dark_intimations() {
    let bolas = "Nicol Bolas, Planeswalker";
    let mut t = with((&[], &[bolas]), (&[], &[]), [&["Dark Intimations"], &[]]).start();
    t.cast(A, bolas, &[]);
    t.resolve_all();
    assert!(!t.in_graveyard(A, "Dark Intimations"));
    assert_eq!(counters(&t, bolas, "loyalty"), 6);
}

/// "When you discard this card, you may pay {B}. When you do, return target creature card from
/// your graveyard to your hand."
#[test]
fn edgars_awakening() {
    let a: Side = (&["Olivia's Dragoon"], &["Edgar's Awakening"]);
    let mut t = with(a, (&[], &[]), [&["Hill Giant"], &[]]).start();
    t.activate(A, "Olivia's Dragoon", &[]);
    t.until(|t| t.asked() != "discard" && t.asked() != "mana");
    t.resolve();
    t.yes();
    t.submit(Choice::AutoPay);
    t.whatever();
    t.resolve_all();
    assert!(t.holds(A, "Hill Giant"));
}
