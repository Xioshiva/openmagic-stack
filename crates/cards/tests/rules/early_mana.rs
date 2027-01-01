//! Real cards that are tapped for mana before it is needed: which of that can
//! be taken back, and how much of the mana stays.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn save(t: &Table) -> String {
    serde_json::to_string(&t.game).unwrap()
}
/// Uses a mana ability of this card. The option's text has this in it.
fn tap(t: &mut Table, name: &str, what: &str) {
    let of = |c: &&Choice| match c {
        Choice::TapForMana { object, .. } => t.game.name(*object) == name && t.game.describe(c).contains(what),
        _ => false,
    };
    let c = t.options().iter().find(of).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{name} {what}: {:?}", t.options())));
}

/// Everything comes back: the mana, what was paid, sacrificed or exiled, and
/// life. Only not if something triggered, or if somebody saw a card.
#[test]
fn what_can_be_taken_back() {
    type Case<'a> = (&'a [&'a str], &'a [&'a str], (&'a str, &'a str), u32, bool);
    let cases: &[Case] = &[
        (&["Birds of Paradise"], &[], ("Birds of Paradise", "{U}"), 1, true),
        (&["City of Brass"], &[], ("City of Brass", "{U}"), 1, false),
        (
            &["Ashnod's Altar", "Grizzly Bears"],
            &[],
            ("Ashnod's Altar", ""),
            2,
            true,
        ),
        (
            &["Ashnod's Altar", "Blood Artist"],
            &[],
            ("Ashnod's Altar", ""),
            2,
            false,
        ),
        (&["Lotus Petal"], &[], ("Lotus Petal", "{R}"), 1, true),
        (&["Underground River"], &[], ("Underground River", "{U}"), 1, true),
        (
            &["Underground River", "Vilis, Broker of Blood"],
            &[],
            ("Underground River", "{U}"),
            1,
            false,
        ),
        (
            &["Birds of Paradise", "Kinnan, Bonder Prodigy"],
            &[],
            ("Birds of Paradise", "{U}"),
            2,
            true,
        ),
        (&["Mirari's Wake"], &[], ("Forest", ""), 2, true),
        (
            &["Springleaf Drum", "Grizzly Bears"],
            &[],
            ("Springleaf Drum", "{W}"),
            1,
            true,
        ),
        (
            &["Food Chain", "Grizzly Bears"],
            &[],
            ("Food Chain", "{R}{R}{R}"),
            3,
            true,
        ),
        (&["Skirge Familiar"], &["Shock"], ("Skirge Familiar", ""), 1, false),
    ];
    for (field, hand, (name, what), mana, back) in cases {
        let mut t = setup((field, hand), (&[], &[])).library_size(A, 9).start();
        let before = save(&t);
        tap(&mut t, name, what);
        while !t.has_priority() {
            let first = t.options()[0].clone();
            t.submit(first);
        }
        assert_eq!(t.game.player(A).mana.total(), *mana, "{name}");
        assert_eq!(t.game.can_take_back(), *back, "{name} {field:?}");
        if *back {
            t.game.take_back().unwrap();
            assert_eq!(save(&t), before, "{name}");
        }
    }
}

/// "Exile this card from your hand", "Reveal this card from your hand", "Put
/// this card from your graveyard on the bottom": not with the permanent.
#[test]
#[ignore = "card: they work on the battlefield and not where they should"]
fn abilities_of_a_card_elsewhere() {
    let uses = |t: &Table, name: &str| {
        let of = |c: &&Choice| match c {
            Choice::TapForMana { object, .. } | Choice::Activate { object, .. } => t.game.name(*object) == name,
            _ => false,
        };
        t.options().iter().filter(of).count()
    };
    let all = [
        "Simian Spirit Guide",
        "Elvish Spirit Guide",
        "Tetzimoc, Primal Death",
        "Daniels, Temporal Agent",
    ];
    for (i, name) in all.into_iter().enumerate() {
        let t = duel((&[name], &[]), (&["Grizzly Bears"], &[]));
        assert_eq!(uses(&t, name), 0, "{name}");
        let mut s = setup_and((&[], &[]), (&["Grizzly Bears"], &[]), &[name]);
        if i < 3 {
            s.seat(A).hand = vec![name.into()];
        } else {
            s.seat(A).graveyard = vec![name.into()];
        }
        let mut t = s.start();
        assert_eq!(uses(&t, name), 1, "{name}");
        if i < 2 {
            // Everybody has seen the card then.
            tap(&mut t, name, "");
            assert!(t.in_exile(name) && !t.game.can_take_back());
        }
    }
}

/// What an enchanted land gives on top is a mana ability as well (rule 605.1b),
/// so it goes with the rest.
#[test]
fn enchanted_lands() {
    let mut t = setup((&["Mirari's Wake"], &["Wild Growth", "Overgrowth"]), (&[], &[]))
        .library_size(A, 9)
        .library_size(B, 9)
        .start();
    let forest = t.all_on_field("Forest")[0];
    for name in ["Wild Growth", "Overgrowth"] {
        t.cast_and_resolve(A, name, &[Target::Object(forest)]);
    }
    t.go_to_turn(3, Step::PrecombatMain);
    let before = save(&t);
    let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == forest);
    let c = t.options().iter().find(of).unwrap().clone();
    t.submit(c);
    while !t.has_priority() {
        let first = t.options()[0].clone();
        t.submit(first);
    }
    assert_eq!(t.game.player(A).mana.total(), 5);
    t.game.take_back().unwrap();
    assert_eq!(save(&t), before);
}

/// B is only still there because of A's Demon. Once it is sacrificed, B has
/// lost (rule 704.5a) and left the game, and that can't be taken back.
#[test]
#[ignore = "engine: a tap can be taken back after somebody has lost by it"]
fn somebody_lost_the_game() {
    let mut t = setup((&["Ashnod's Altar", "Abyssal Persecutor"], &[]), (&[], &[]))
        .players(3)
        .life(B, 0)
        .start();
    tap(&mut t, "Ashnod's Altar", "");
    assert!(t.game.player(B).lost && t.has_priority());
    assert!(!t.game.can_take_back());
}
