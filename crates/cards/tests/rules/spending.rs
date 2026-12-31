//! Mana with something special about it, what happened this turn, and counters of
//! any kind, on real cards.

use crate::real::*;
use crate::table::*;
use rules_core::*;

const DOG: &str = "Isamaru, Hound of Konda";

/// Taps this for mana, the first time that it offers mana that fits.
fn tap(t: &mut Table, name: &str, fits: &str) {
    let ids = t.all_on_field(name);
    let of = |c: &&Choice| match c {
        Choice::TapForMana { object, mana, .. } => ids.contains(object) && mana.to_string() == fits,
        _ => false,
    };
    let c = t.options().iter().find(of).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{name} does not add {fits}: {:?}", t.options())));
}
fn pt(t: &Table, name: &str) -> (i32, i32) {
    t.pt(name)
}

/// The counters are for how often it was cast from the command zone, with the
/// time now, and only if the land paid for it.
#[test]
fn opal_palace() {
    let run = |palace: bool| {
        let mut t = real(&[DOG, "Opal Palace", "Unsummon", "Cloudshift"])
            .commanders(A, &[DOG])
            .field(A, &lands_and(&["Opal Palace"]))
            .hand(A, &["Cloudshift"])
            .start();
        if palace {
            // {1} for it, and {W} from it.
            tap(&mut t, "Island", "{U}");
            let c = t.activations("Opal Palace")[0].clone();
            t.submit(c);
            t.whatever();
            assert_eq!(t.game.player(A).mana.to_string(), "{W}");
        }
        t.cast_commander(A, DOG);
        t.resolve_all();
        t
    };
    let mut t = run(true);
    assert_eq!(pt(&t, DOG), (3, 3));
    // It was not cast this time.
    let dog = t.target(DOG);
    t.cast_and_resolve(A, "Cloudshift", &[dog]);
    assert_eq!(pt(&t, DOG), (2, 2));
    assert_eq!(pt(&run(false), DOG), (2, 2));
}

/// The spell is exiled only if the player wants it, and the artifact finds it.
#[test]
fn forgers_foundry() {
    let mut t = duel(
        (&["Forger's Foundry"], &["Lightning Bolt", "Lightning Bolt"]),
        (&[], &[]),
    );
    // The bolt needs {R}, so the blue mana cannot pay for it.
    tap(&mut t, "Forger's Foundry", "{U}");
    t.cast(A, "Lightning Bolt", &[Target::Player(B)]);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Lightning Bolt"));

    let mut t = duel((&["Forger's Foundry"], &["Divination"]), (&[], &[]));
    tap(&mut t, "Forger's Foundry", "{U}");
    t.cast(A, "Divination", &[]);
    assert_eq!(t.game.stack().len(), 2);
    t.resolve();
    t.yes();
    t.resolve_all();
    assert!(t.in_exile("Divination") && t.hand_size(A) == 2);
    t.go_to_turn(3, Step::PrecombatMain);
    let hand = t.hand_size(A);
    t.activate(A, "Forger's Foundry", &[]);
    t.resolve();
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand + 2);
}

/// Mana from a Treasure counts, other mana does not.
#[test]
fn kalain() {
    let mut t = duel(
        (&[], &["Kalain, Reclusive Painter", "Grizzly Bears", "Craw Wurm"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Kalain, Reclusive Painter", &[]);
    tap(&mut t, "Treasure", "{G}");
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert_eq!(pt(&t, "Grizzly Bears"), (3, 3));
    t.cast_and_resolve(A, "Craw Wurm", &[]);
    assert_eq!(pt(&t, "Craw Wurm"), (6, 4));
}

/// "For each Angel you already control": two that enter one after the other.
#[test]
fn giada() {
    let angel = "Serra Angel";
    let mut t = duel((&["Giada, Font of Hope"], &[angel, "Grizzly Bears"]), (&[], &[]));
    t.cast_and_resolve(A, angel, &[]);
    assert_eq!(pt(&t, angel), (5, 5));
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert_eq!(pt(&t, "Grizzly Bears"), (2, 2));
}

/// Creatures that died under your control this turn, tokens too. The counters are
/// only for creature cards that enter after that.
#[test]
fn gorma() {
    let mut t = duel(
        (
            &["Gorma, the Gullet", "Ornithopter", "Craw Wurm"],
            &["Doom Blade", "Doom Blade", "Grizzly Bears"],
        ),
        (&["Serra Angel"], &[]),
    );
    let angel = t.target("Serra Angel");
    t.cast_and_resolve(A, "Doom Blade", &[angel]);
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Doom Blade", &[wurm]);
    assert_eq!(counters(&t, "Gorma, the Gullet", "+1/+1"), 1);
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert_eq!(pt(&t, "Grizzly Bears"), (3, 3));
}

/// The number goes on changing, also for creatures that were there before.
#[test]
fn kinbinding() {
    let mut t = duel(
        (&["Kinbinding", "Craw Wurm"], &["Grizzly Bears", "Grizzly Bears"]),
        (&[], &[]),
    );
    assert_eq!(pt(&t, "Craw Wurm"), (6, 4));
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert_eq!((pt(&t, "Craw Wurm"), pt(&t, "Grizzly Bears")), ((7, 5), (3, 3)));
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert_eq!(pt(&t, "Craw Wurm"), (8, 6));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(pt(&t, "Craw Wurm"), (6, 4));
}

/// "For each spell you've cast before it this turn" is about the time it was
/// cast. "For each other spell you've cast this turn" counts later ones too.
#[test]
fn before_it_or_this_turn() {
    let field = ["Thousand-Year Storm"];
    let mut t = duel(
        (&field, &["Lightning Bolt", "Lightning Bolt", "Lightning Bolt"]),
        (&[], &[]),
    );
    let b = Target::Player(B);
    t.cast(A, "Lightning Bolt", &[b]);
    t.cast(A, "Lightning Bolt", &[b]);
    t.cast(A, "Lightning Bolt", &[b]);
    while !t.game.stack().is_empty() {
        t.resolve();
        while !t.has_priority() {
            // The copies keep their targets.
            let done = t.options().iter().find(|c| matches!(c, Choice::Done | Choice::No));
            let c = done.unwrap_or(&t.options()[0]).clone();
            t.submit(c);
        }
    }
    // Three bolts, and 0 + 1 + 2 copies.
    assert_eq!(t.life(B), 20 - 3 * 6);

    let mut t = duel(
        (
            &["Craw Wurm"],
            &["Show of Confidence", "Lightning Bolt", "Lightning Bolt"],
        ),
        (&[], &[]),
    );
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Lightning Bolt", &[b]);
    t.cast(A, "Show of Confidence", &[wurm]);
    t.cast(A, "Lightning Bolt", &[b]);
    t.whatever();
    t.resolve_all();
    while !t.game.stack().is_empty() || !t.has_priority() {
        if t.has_priority() {
            t.resolve();
        } else {
            let done = t.options().iter().find(|c| matches!(c, Choice::Done | Choice::No));
            let c = done.unwrap_or(&t.options()[0]).clone();
            t.submit(c);
        }
    }
    // The spell and two copies: for the bolt before it and the one after it.
    assert_eq!(counters(&t, "Craw Wurm", "+1/+1"), 3);
}

/// Only those that crewed this Vehicle, this turn.
#[test]
fn getaway_car() {
    let field = ["Getaway Car", "Golden Argosy", "Grizzly Bears", "Craw Wurm"];
    let mut t = duel((&field, &[]), (&[], &[]));
    for (car, crew) in [("Getaway Car", "Grizzly Bears"), ("Golden Argosy", "Craw Wurm")] {
        let c = t.activations(car)[0].clone();
        t.submit(c);
        while !t.has_priority() {
            let id = t.on_field(crew);
            let c = [Choice::Object(id), Choice::Done]
                .into_iter()
                .find(|c| t.options().contains(c));
            t.submit(c.unwrap());
        }
        t.resolve_all();
        assert!(t.object(crew).tapped);
    }
    t.attack(&["Getaway Car"]);
    t.until(|t| t.asked() == "choose_target" || t.has_priority());
    assert_eq!(t.asked(), "choose_target");
    let bears = t.target("Grizzly Bears");
    assert_eq!(t.options(), [Choice::Target(bears), Choice::Done]);
    t.submit(Choice::Target(bears));
    t.resolve_all();
    assert!(t.holds(A, "Grizzly Bears") && t.lives("Craw Wurm"));
}

/// Either of the two tokens gets each kind of counter, not always the same one.
#[test]
fn exotic_pets() {
    let hand = ["Exotic Pets", "Snakeskin Veil", "Avian Oddity"];
    let mut t = duel((&["Craw Wurm"], &hand), (&[], &[]));
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Snakeskin Veil", &[wurm]);
    let cycle = |c: &&Choice| matches!(c, Choice::Activate { .. });
    let cycle = t.options().iter().find(cycle).cloned().unwrap();
    t.submit(cycle);
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(wurm));
    t.resolve_all();
    assert_eq!(
        (counters(&t, "Craw Wurm", "+1/+1"), counters(&t, "Craw Wurm", "flying")),
        (1, 1)
    );
    t.cast(A, "Exotic Pets", &[]);
    t.resolve();
    let fish = t.all_on_field("Fish");
    for id in &fish {
        assert_eq!(t.options().len(), 2, "{:?}", t.options());
        t.submit(Choice::Object(*id));
    }
    assert!(t.has_priority());
    let has = |id: ObjectId| t.game.object(id).unwrap().counters.len();
    assert_eq!((has(fish[0]), has(fish[1])), (1, 1));
}
