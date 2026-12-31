//! Real cards with mutate, cards that meld, and limits on when something can
//! be used.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn mutate(t: &mut Table, name: &str, onto: ObjectId, on_top: bool, targets: &[Target]) {
    t.cast_by_at(A, name, "mutate", &[Target::Object(onto)]);
    t.until(|t| ["merge_on_top", "discard"].contains(&t.asked().as_str()));
    if t.asked() == "discard" {
        let card = t.in_hand(A, "Pebble");
        t.submit(Choice::Object(card));
        t.until(|t| t.asked() == "merge_on_top");
    }
    if on_top {
        t.yes()
    } else {
        t.no()
    }
    let mut targets = targets.iter();
    t.until(|t| t.asked() == "choose_target" || t.has_priority());
    while t.asked() == "choose_target" {
        t.submit(targets.next().map_or(Choice::Done, |x| Choice::Target(*x)));
    }
    t.resolve_all();
}

/// Every trigger of the pile happens each time, and they count how often.
#[test]
fn a_pile_of_three() {
    let mut t = duel(
        (
            &["Grizzly Bears", "Pollywog Symbiote"],
            &["Insatiable Hemophage", "Cubwarden"],
        ),
        (&["Hill Giant"], &["Murder"]),
    );
    t.to(Step::PrecombatMain);
    let bears = t.on_field("Grizzly Bears");
    let hand = t.hand_size(A);
    mutate(&mut t, "Insatiable Hemophage", bears, true, &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (21, 19));
    assert_eq!(t.pt("Insatiable Hemophage"), (3, 3));
    mutate(&mut t, "Cubwarden", bears, false, &[]);
    t.whatever();
    t.resolve_all();
    // Two times mutated, and two cats of the new part.
    assert_eq!((t.life(A), t.life(B)), (23, 17));
    assert_eq!(t.all_on_field("Cat").len(), 2);
    let c = t.now("Insatiable Hemophage");
    assert!(c.has(&Keyword::Deathtouch) && c.has(&Keyword::Lifelink));
    // The Symbiote let them draw and discard for each of the spells.
    assert_eq!(t.hand_size(A), hand - 2);
    t.cast_and_resolve(B, "Murder", &[Target::Object(bears)]);
    for name in ["Grizzly Bears", "Insatiable Hemophage", "Cubwarden"] {
        assert!(t.in_graveyard(A, name), "{name}");
    }
}

/// "You may cast this from your graveyard using its mutate ability."
#[test]
fn brokkos_comes_back() {
    let brokkos = "Brokkos, Apex of Forever";
    let mut setup = real(&["Grizzly Bears", brokkos]).field(A, &lands_and(&["Grizzly Bears"]));
    setup.seat(A).graveyard = vec![brokkos.into()];
    let mut t = setup.start();
    t.to(Step::PrecombatMain);
    assert_eq!(t.ways(brokkos), [(brokkos.into(), "mutate".into())]);
    let bears = t.on_field("Grizzly Bears");
    mutate(&mut t, brokkos, bears, true, &[]);
    t.attack(&[brokkos]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 14);
}

/// Rule 713: Bruna and Gisela become Brisela at the end of the turn.
#[test]
fn brisela() {
    let mut t = duel(
        (
            &["Bruna, the Fading Light", "Gisela, the Broken Blade"],
            &["Day of Judgment"],
        ),
        (&[], &["Shock", "Murder"]),
    );
    t.to(Step::End);
    t.resolve_all();
    let brisela = "Brisela, Voice of Nightmares";
    assert_eq!(t.pt(brisela), (9, 10));
    assert_eq!(t.now(brisela).mana_value, 11);
    // "Your opponents can't cast spells with mana value 3 or less."
    t.give_priority(B);
    assert!(!t.castable("Shock") && !t.castable("Murder"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Day of Judgment", &[]);
    assert!(t.in_graveyard(A, "Bruna, the Fading Light") && t.in_graveyard(A, "Gisela, the Broken Blade"));
    t.give_priority(B);
    assert!(t.castable("Shock"));
}

/// Mishra melds in the middle of an attack and goes on attacking.
#[test]
fn mishra_attacks() {
    let mut t = duel(
        (&["Mishra, Claimed by Gix", "Phyrexian Dragon Engine"], &[]),
        (&[], &[]),
    );
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Mishra, Claimed by Gix", "Phyrexian Dragon Engine"]);
    t.until(|t| t.asked() == "choose_mode");
    assert_eq!((t.life(A), t.life(B)), (22, 18));
    for mode in 3..6 {
        t.submit(Choice::Mode(mode));
    }
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18 - 9);
    assert!(t.object("Mishra, Lost to Phyrexia").tapped);
    assert_eq!(t.all_on_field("Powerstone").len(), 2);
}

/// Loyalty abilities twice each turn.
#[test]
fn urza() {
    let mut t = duel(
        (&["Urza, Lord Protector", "The Mightstone and Weakstone"], &[]),
        (&["Hill Giant"], &[]),
    );
    t.to(Step::PrecombatMain);
    t.activate(A, "Urza, Lord Protector", &[]);
    t.resolve_all();
    let urza = t.on_field("Urza, Planeswalker");
    assert_eq!(t.object("Urza, Planeswalker").counters.get("loyalty"), Some(&7));
    for n in [2, 4] {
        let two = t.activations_of(urza)[2].clone();
        t.submit(two);
        t.resolve_all();
        assert_eq!(t.all_on_field("Soldier").len(), n);
    }
    assert!(t.activations_of(urza).is_empty());
}

/// "Cast this spell only during an opponent's turn after their upkeep step."
#[test]
fn only_at_some_times() {
    let mut t = duel(
        (&["Hill Giant"], &["Reset", "Berserk", "Illusory Angel"]),
        (&["Desert"], &[]),
    );
    t.to(Step::PrecombatMain);
    assert_eq!(
        [t.castable("Reset"), t.castable("Berserk"), t.castable("Illusory Angel")],
        [false, true, false]
    );
    t.attack(&["Hill Giant"]);
    t.to(Step::DeclareBlockers);
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Berserk", &[giant]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 14);
    t.give_priority(B);
    t.activate(B, "Desert", &[giant]);
    t.resolve_all();
    assert_eq!(t.object("Hill Giant").damage, 1);
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.lives("Hill Giant"));
    t.give_priority(A);
    assert!(!t.castable("Reset"));
    t.to(Step::Draw);
    t.give_priority(A);
    assert!(t.castable("Reset"));
}

/// "Any player may activate this ability", and what is paid with Lion's Eye
/// Diamond has to be on the stack before.
#[test]
fn anybodys_ability() {
    let mut t = duel((&["Oona's Prowler"], &[]), (&[], &["Shock"]));
    t.to(Step::PrecombatMain);
    t.give_priority(B);
    t.activate(B, "Oona's Prowler", &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.pt("Oona's Prowler"), t.hand_size(B)), ((1, 1), 0));
}
