//! Reconfigure, rarer costs, cards from outside the game and what depends on
//! the defending player, on real cards.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn hits(p: PlayerId) -> Target {
    Target::Player(p)
}
/// Chooses the object with this name.
fn choose(t: &mut Table, name: &str) {
    let is = |c: &&Choice| match c {
        Choice::Object(id) | Choice::Target(Target::Object(id)) => t.game.name(*id) == name,
        _ => false,
    };
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("no {name} in {:?}", t.options())));
}
fn finish(t: &mut Table) {
    t.whatever();
    t.resolve_all();
}
/// Uses the only ability of `name` (a mana ability doesn't count) and answers
/// everything about it with the first option.
fn use_it(t: &mut Table, p: PlayerId, name: &str, targets: &[Target]) {
    t.activate(p, name, targets);
    t.whatever();
    t.resolve_all();
}

#[test]
fn rabbit_battery() {
    let mut t = duel((&["Rabbit Battery", "Grizzly Bears"], &[]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    t.activate(A, "Rabbit Battery", &[bears]);
    t.resolve_all();
    assert_eq!(t.pt("Grizzly Bears"), (3, 3));
    assert!(!t.now("Rabbit Battery").is(CardType::Creature));
}

/// The Equipment comes off as a cost, so the ability works although it is gone.
#[test]
fn heartseeker() {
    let mut t = duel((&["Heartseeker", "Grizzly Bears"], &[]), (&["Craw Wurm"], &[]));
    let bears = t.target("Grizzly Bears");
    use_it(&mut t, A, "Heartseeker", &[bears]);
    assert_eq!(t.pt("Grizzly Bears"), (4, 3));
    let wurm = t.target("Craw Wurm");
    t.activate(A, "Grizzly Bears", &[wurm]);
    t.whatever();
    assert_eq!(t.object("Heartseeker").attached_to, None);
    t.resolve_all();
    assert!(!t.lives("Craw Wurm") && t.pt("Grizzly Bears") == (2, 2));
}

#[test]
fn razor_boomerang() {
    let mut t = duel((&["Razor Boomerang", "Grizzly Bears"], &[]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    use_it(&mut t, A, "Razor Boomerang", &[bears]);
    use_it(&mut t, A, "Grizzly Bears", &[hits(B)]);
    assert_eq!(t.life(B), 19);
    assert!(t.holds(A, "Razor Boomerang"));
}

/// Both creatures hit it at the same time: its controller's opponent sacrifices
/// for each of them (rule 603.2c says one trigger for each source here).
#[test]
fn phyrexian_obliterator() {
    let mut t = duel(
        (&["Phyrexian Obliterator"], &[]),
        (&["Grizzly Bears", "Hill Giant"], &[]),
    );
    t.attack(&["Phyrexian Obliterator"]);
    let lands = |t: &Table| BASIC.iter().map(|b| t.all_on_field(b).len()).sum::<usize>();
    let before = lands(&t);
    t.block(&[
        ("Grizzly Bears", "Phyrexian Obliterator"),
        ("Hill Giant", "Phyrexian Obliterator"),
    ]);
    // Everything it does goes to the blockers; both die.
    t.until(|t| t.asked() == "sacrifice" || t.game.step() == Step::End);
    let mut gone = 0;
    while t.asked() == "sacrifice" {
        assert_eq!(t.asked_player(), B);
        t.submit(t.options()[0].clone());
        gone += 1;
        if t.has_priority() {
            t.resolve_all();
        }
    }
    assert!(gone >= 2, "{gone}");
    assert_eq!(before - lands(&t), 5);
}
const BASIC: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// Put onto the battlefield instead of into the graveyard, but only for an
/// opponent's effect.
#[test]
fn dodecapod() {
    let mut t = duel((&[], &["Mind Rot"]), (&[], &["Dodecapod", "Grizzly Bears"]));
    t.cast(A, "Mind Rot", &[hits(B)]);
    t.resolve();
    finish(&mut t);
    assert_eq!(t.pt("Dodecapod"), (5, 5));
    assert!(t.in_graveyard(B, "Grizzly Bears"));
    let mut t = duel((&[], &["Mind Rot", "Dodecapod"]), (&[], &[]));
    t.cast(A, "Mind Rot", &[hits(A)]);
    t.resolve();
    finish(&mut t);
    assert!(t.in_graveyard(A, "Dodecapod"));
}

/// "Pay its mana cost" for the creature the Aura is on.
#[test]
fn pendrell_flux() {
    let cards = ["Pendrell Flux"];
    let mut t = duel((&[], &cards), (&["Grizzly Bears"], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Pendrell Flux", &[bears]);
    t.go_to_turn(2, Step::Upkeep);
    t.resolve_all();
    assert_eq!((t.asked_player(), t.asked()), (B, "may_pay".into()));
    t.yes();
    finish(&mut t);
    assert!(t.lives("Grizzly Bears"));
    t.go_to_turn(4, Step::Upkeep);
    t.resolve_all();
    t.no();
    finish(&mut t);
    assert!(!t.lives("Grizzly Bears") && t.in_graveyard(A, "Pendrell Flux"));
}

/// Cast on the other player's turn it stays only until the next cleanup step.
#[test]
fn armor_of_thorns() {
    let field = ["Grizzly Bears"];
    let mut t = duel((&[], &[]), (&field, &["Armor of Thorns"]));
    let bears = t.target("Grizzly Bears");
    t.cast_by_at(B, "Armor of Thorns", "flash", &[bears]);
    t.resolve_all();
    assert_eq!(t.pt("Grizzly Bears"), (4, 4));
    t.to(Step::End);
    assert_eq!(t.pt("Grizzly Bears"), (4, 4));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.pt("Grizzly Bears"), (2, 2));
    assert!(t.in_graveyard(B, "Armor of Thorns"));
}
/// At a time when a sorcery could be cast it stays, whichever way it is cast.
#[test]
fn armor_of_thorns_as_a_sorcery() {
    for by in ["", "flash"] {
        let mut t = duel((&["Grizzly Bears"], &["Armor of Thorns"]), (&[], &[]));
        let bears = t.target("Grizzly Bears");
        t.cast_by_at(A, "Armor of Thorns", by, &[bears]);
        t.resolve_all();
        t.go_to_turn(3, Step::Upkeep);
        assert_eq!(t.pt("Grizzly Bears"), (4, 4), "{by}");
    }
}

fn wish(t: &mut Setup, side: &[&str]) {
    t.seat(A).sideboard = side.iter().map(|n| n.to_string()).collect();
}

#[test]
fn burning_wish() {
    let mut s = setup_and((&[], &["Burning Wish"]), (&[], &[]), &["Mind Rot", "Grizzly Bears"]);
    wish(&mut s, &["Mind Rot", "Grizzly Bears"]);
    let mut t = s.start();
    t.cast(A, "Burning Wish", &[]);
    t.resolve();
    assert_eq!(t.asked(), "pick");
    let offered = t.options().iter().filter(|c| matches!(c, Choice::Object(_))).count();
    assert_eq!(offered, 1, "only the sorcery");
    choose(&mut t, "Mind Rot");
    finish(&mut t);
    assert!(t.holds(A, "Mind Rot") && t.in_exile("Burning Wish"));
    assert_eq!(t.game.player(A).outside.len(), 1);
}

/// From outside the game or out of exile, and nobody else's artifacts work.
#[test]
fn karn() {
    let mut s = setup_and(
        (&["Karn, the Great Creator", "Millstone"], &[]),
        (&["Millstone"], &[]),
        &["Sol Ring"],
    );
    wish(&mut s, &["Sol Ring"]);
    let mut t = s.start();
    let usable = |t: &Table| {
        let all = t.all_on_field("Millstone");
        all.iter().filter(|id| !t.activations_of(**id).is_empty()).count()
    };
    assert_eq!(usable(&t), 1);
    let c = t.activations("Karn, the Great Creator")[1].clone();
    t.submit(c);
    t.resolve();
    choose(&mut t, "Sol Ring");
    finish(&mut t);
    assert!(t.holds(A, "Sol Ring"));
    t.give_priority(B);
    assert_eq!(usable(&t), 0);
}

/// "~ can't be blocked as long as defending player controls an artifact."
#[test]
fn neurok_spy() {
    for (artifact, may_block) in [("Sol Ring", false), ("Grizzly Bears", true)] {
        let mut t = duel((&["Neurok Spy", "Sol Ring"], &[]), (&["Hill Giant", artifact], &[]));
        t.attack(&["Neurok Spy"]);
        t.until(|t| t.asked() == "declare_blockers" || t.game.step() > Step::DeclareBlockers);
        let blocks = t.asked() == "declare_blockers" && t.options().iter().any(|c| matches!(c, Choice::Block { .. }));
        assert_eq!(blocks, may_block, "{artifact}");
    }
}

/// "~ can't be blocked by creatures with power 2 or greater as long as ..."
#[test]
fn arctic_foxes() {
    let mut t = duel(
        (&["Arctic Foxes"], &[]),
        (&["Snow-Covered Forest", "Hill Giant", "Llanowar Elves"], &[]),
    );
    t.attack(&["Arctic Foxes"]);
    t.go_to_blockers();
    let elves = t.on_field("Llanowar Elves");
    let who = t.options().iter().filter_map(|c| match c {
        Choice::Block { blocker, .. } => Some(*blocker),
        _ => None,
    });
    assert_eq!(who.collect::<Vec<_>>(), [elves]);
}

/// X counts the lands of the player it attacks.
#[test]
fn elturel_survivors() {
    let mut t = duel((&["Elturel Survivors"], &[]), (&[], &[]));
    assert_eq!(t.pt("Elturel Survivors"), (0, 4));
    t.attack(&["Elturel Survivors"]);
    assert_eq!(t.pt("Elturel Survivors"), (40, 4));
}

/// The controller of what went into a library, and how big it was there.
#[test]
fn condemn() {
    let mut t = duel((&["Craw Wurm"], &[]), (&[], &["Condemn"]));
    t.attack(&["Craw Wurm"]);
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(B, "Condemn", &[wurm]);
    assert_eq!((t.life(A), t.lives("Craw Wurm")), (24, false));
}

/// "That player" is the owner of what was returned, not its controller.
#[test]
fn recoil() {
    let mut t = duel((&[], &["Recoil"]), (&["Grizzly Bears"], &["Craw Wurm"]));
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Recoil", &[bears]);
    t.resolve();
    assert_eq!((t.asked_player(), t.asked()), (B, "discard".into()));
    choose(&mut t, "Craw Wurm");
    finish(&mut t);
    assert!(t.holds(B, "Grizzly Bears") && t.in_graveyard(B, "Craw Wurm"));
}

#[test]
fn combustible_gearhulk() {
    let begin = || {
        let setup = setup_and(
            (&[], &["Combustible Gearhulk"]),
            (&[], &[]),
            &["Craw Wurm", "Sol Ring", "Hill Giant"],
        );
        let mut t = setup.on_top(A, &["Craw Wurm", "Sol Ring", "Hill Giant"]).start();
        t.cast(A, "Combustible Gearhulk", &[]);
        t.resolve();
        t.until(|t| t.asked() != "priority");
        if t.asked() == "choose_target" {
            t.submit(Choice::Target(hits(B)));
        }
        t.resolve();
        assert_eq!((t.asked_player(), t.asked()), (B, "may".into()));
        t
    };
    let mut t = begin();
    t.yes();
    finish(&mut t);
    assert_eq!((t.hand_size(A), t.hand_size(B), t.life(B)), (3, 0, 20));
    let mut t = begin();
    t.no();
    finish(&mut t);
    // 6 + 1 + 4
    assert_eq!((t.hand_size(A), t.life(B)), (0, 9));
    assert!(t.in_graveyard(A, "Craw Wurm"));
}

/// An opponent's card goes from exile into the graveyard to pay for it.
#[test]
fn cryptic_cruiser() {
    let mut t = duel(
        (&["Cryptic Cruiser"], &["Swords to Plowshares"]),
        (&["Craw Wurm", "Grizzly Bears"], &[]),
    );
    assert!(t.activations("Cryptic Cruiser").is_empty());
    let (wurm, bears) = (t.target("Craw Wurm"), t.target("Grizzly Bears"));
    t.cast_and_resolve(A, "Swords to Plowshares", &[bears]);
    use_it(&mut t, A, "Cryptic Cruiser", &[wurm]);
    assert!(t.object("Craw Wurm").tapped && t.in_graveyard(B, "Grizzly Bears"));
}

/// Untapping as a cost: it needs creatures that are tapped.
#[test]
fn halo_fountain() {
    let mut t = duel((&["Halo Fountain", "Grizzly Bears"], &[]), (&[], &[]));
    assert!(t.activations("Halo Fountain").is_empty());
    t.attack(&["Grizzly Bears"]);
    use_it(&mut t, A, "Halo Fountain", &[]);
    assert!(!t.object("Grizzly Bears").tapped && t.lives("Citizen"));
}

/// Eminence: from the command zone too, but only one of its two triggers.
#[test]
fn arahbo() {
    let cards = ["Arahbo, Roar of the World", "Savannah Lions"];
    let mut t = real(&cards)
        .commanders(A, &cards[..1])
        .field(A, &["Savannah Lions"])
        .start();
    t.until(|t| t.asked() == "choose_target" || t.game.step() == Step::DeclareAttackers);
    assert_eq!(t.asked(), "choose_target");
    choose(&mut t, "Savannah Lions");
    t.resolve_all();
    assert_eq!(t.pt("Savannah Lions"), (5, 4));
}

/// The counters are for how often its cost was paid.
#[test]
fn intrepid_adversary() {
    let mut t = duel((&["Grizzly Bears"], &["Intrepid Adversary"]), (&[], &[]));
    t.cast(A, "Intrepid Adversary", &[]);
    t.resolve();
    t.until(|t| t.asked() != "priority" || t.game.stack().is_empty());
    while !t.has_priority() || !t.game.stack().is_empty() {
        if t.asked() == "choose_x" {
            t.submit(Choice::Number(2));
        } else if t.has_priority() {
            t.resolve();
        } else {
            t.submit(t.options()[0].clone());
        }
    }
    assert_eq!(counters(&t, "Intrepid Adversary", "valor"), 2);
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Intrepid Adversary")), ((4, 4), (5, 3)));
}

/// Its controller loses life only for a creature card.
#[test]
fn carrion_locust() {
    let mut t = duel((&[], &["Lightning Bolt", "Carrion Locust"]), (&["Grizzly Bears"], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Lightning Bolt", &[bears]);
    t.cast(A, "Carrion Locust", &[]);
    t.resolve();
    t.until(|t| t.asked() == "choose_target");
    choose(&mut t, "Grizzly Bears");
    t.resolve_all();
    assert!(t.in_exile("Grizzly Bears"));
    assert_eq!((t.life(A), t.life(B)), (20, 19));
}
