//! Mana in any combination, devotion, sums and differences, and the card that
//! another ability exiled.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn you() -> Target {
    Target::Player(B)
}
fn pool(t: &Table) -> String {
    t.game.player(A).mana.to_string()
}
/// Takes the mana that is written this way.
fn take(t: &mut Table, mana: &str) {
    let of = |c: &&Choice| matches!(c, Choice::Mana(m) if m.to_string() == mana);
    let c = t.options().iter().find(of).expect("it can be that mana").clone();
    t.submit(c);
}
/// Taps it for exactly this mana.
fn tap(t: &mut Table, name: &str, given: &str) {
    let id = t.on_field(name);
    let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, mana, .. } if *object == id && mana.to_string() == given);
    let c = t.options().iter().find(of).expect("it can give that").clone();
    t.submit(c);
}
/// What tapping it for mana could give.
fn gives(t: &Table, name: &str) -> Vec<String> {
    let id = t.on_field(name);
    let all = t.options().iter().filter_map(|c| match c {
        Choice::TapForMana { object, mana, .. } if *object == id => Some(mana.to_string()),
        _ => None,
    });
    all.collect()
}

// ---- The exiled card ----

/// Rule 607.2a: the second ability is about the card that the first one exiled.
#[test]
fn oblivion_ring() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Oblivion Ring"]),
        (&["Craw Wurm", "Grizzly Bears"], &["Disenchant"]),
    );
    t.cast(A, "Oblivion Ring", &[]);
    t.resolve();
    let wurm = t.target("Craw Wurm");
    t.submit(Choice::Target(wurm));
    t.resolve();
    assert!(t.in_exile("Craw Wurm"));
    let ring = t.target("Oblivion Ring");
    t.cast_and_resolve(B, "Disenchant", &[ring]);
    t.resolve_all();
    assert!(t.lives("Craw Wurm"));
    assert_eq!(t.now("Craw Wurm").controller, B);
}

/// A Ring that leaves before its first ability resolves never gives it back.
#[test]
fn oblivion_ring_leaves_too_early() {
    let mut t = duel((&[], &["Oblivion Ring"]), (&["Craw Wurm"], &["Disenchant"]));
    t.cast(A, "Oblivion Ring", &[]);
    t.resolve();
    let wurm = t.target("Craw Wurm");
    if t.asked() != "priority" {
        t.submit(Choice::Target(wurm));
    }
    let ring = t.target("Oblivion Ring");
    t.cast(B, "Disenchant", &[ring]);
    t.resolve_all();
    assert!(t.in_exile("Craw Wurm"));
}

/// Its owner gets a token as large as the card's mana value, not the card.
#[test]
fn skyclave_apparition() {
    let mut t = duel(
        (&[], &["Skyclave Apparition"]),
        (&["Craw Wurm", "Kitchen Finks"], &["Murder"]),
    );
    t.cast(A, "Skyclave Apparition", &[]);
    t.resolve();
    let wurm = Choice::Target(t.target("Craw Wurm"));
    assert!(!t.options().contains(&wurm));
    let finks = t.target("Kitchen Finks");
    t.submit(Choice::Target(finks));
    t.resolve();
    assert!(t.in_exile("Kitchen Finks"));
    let spirit = t.target("Skyclave Apparition");
    t.cast_and_resolve(B, "Murder", &[spirit]);
    t.resolve_all();
    assert!(t.in_exile("Kitchen Finks"));
    assert_eq!(t.now("Illusion").controller, B);
    assert_eq!(t.pt("Illusion"), (3, 3));
}

/// The colours of the card that it exiled.
#[test]
fn chrome_mox() {
    let mut t = duel((&[], &["Chrome Mox", "Lightning Helix", "Sol Ring"]), (&[], &[]));
    t.cast(A, "Chrome Mox", &[]);
    t.resolve();
    t.resolve();
    // Not the artifact.
    let sol = Choice::Object(t.in_hand(A, "Sol Ring"));
    let helix = Choice::Object(t.in_hand(A, "Lightning Helix"));
    assert!(!t.options().contains(&sol));
    t.submit(helix);
    t.whatever();
    assert!(t.in_exile("Lightning Helix"));
    t.give_priority(A);
    assert_eq!(gives(&t, "Chrome Mox"), ["{W}", "{R}"]);
}

// ---- Mana ----

/// Rule 700.5: hybrid mana symbols count for both colours, once each.
#[test]
fn nykthos() {
    let mut t = duel(
        (&["Nykthos, Shrine to Nyx", "Boros Reckoner", "Nyx-Fleece Ram"], &[]),
        (&[], &[]),
    );
    // It costs two mana of its own.
    t.activate(A, "Nykthos, Shrine to Nyx", &[]);
    let what = |c: &Choice| match c {
        Choice::Mana(m) => m.to_string(),
        c => panic!("{c:?} is no mana"),
    };
    let all: Vec<_> = t.options().iter().map(what).collect();
    assert_eq!(all, ["{W}{W}{W}{W}", "{R}{R}{R}"]);
    take(&mut t, "{R}{R}{R}");
    assert_eq!(pool(&t), "{R}{R}{R}");
}

/// One mana of each colour, not of one of them.
#[test]
fn bloom_tender() {
    let mut t = duel((&["Bloom Tender", "Savage Knuckleblade"], &[]), (&[], &[]));
    assert_eq!(gives(&t, "Bloom Tender"), ["{U}{R}{G}"]);
    tap(&mut t, "Bloom Tender", "{U}{R}{G}");
    assert_eq!(pool(&t), "{U}{R}{G}");
}

/// The mana comes at the next main phase, also the second one of the same turn,
/// and the spell had its X (rule 202.3e).
#[test]
fn mana_drain() {
    let mut t = duel((&["Grizzly Bears"], &["Mana Drain"]), (&[], &["Blue Sun's Zenith"]));
    t.go_to_attackers();
    t.attack(&["Grizzly Bears"]);
    t.give_priority(B);
    let zenith = t.in_hand(B, "Blue Sun's Zenith");
    t.submit(Choice::Cast(zenith));
    while t.asked() != "priority" {
        let c = match t.asked().as_str() {
            "choose_x" => Choice::Number(3),
            "choose_target" => Choice::Target(you()),
            _ => Choice::AutoPay,
        };
        t.submit(c);
    }
    let zenith = t.game.stack().last().unwrap().id;
    t.cast(A, "Mana Drain", &[Target::Object(zenith)]);
    t.resolve();
    assert_eq!(pool(&t), "");
    t.to(Step::PostcombatMain);
    t.resolve_all();
    assert_eq!(pool(&t), "{C}".repeat(6));
}

/// Each mana can be black or green.
#[test]
fn culling_ritual() {
    let mut t = duel(
        (&["Grizzly Bears", "Sol Ring"], &["Culling Ritual"]),
        (&["Llanowar Elves", "Craw Wurm"], &[]),
    );
    t.cast(A, "Culling Ritual", &[]);
    t.resolve();
    while t.asked() != "priority" {
        let next = if pool(&t).is_empty() { "{G}" } else { "{B}" };
        let first = matches!(&t.options()[0], Choice::Mana(m) if m.to_string().len() > 3);
        if first {
            take(&mut t, "{B}{B}{G}");
        } else {
            take(&mut t, next);
        }
    }
    assert!(t.lives("Craw Wurm"));
    let all = pool(&t);
    assert_eq!(all.len(), 9, "{all}");
    assert!(all.contains("{G}") && all.contains("{B}"), "{all}");
}

/// Of a kind that the permanent gave, for permanents that aren't lands.
#[test]
fn kinnan() {
    let mut t = duel(
        (&["Kinnan, Bonder Prodigy", "Sol Ring", "Birds of Paradise"], &[]),
        (&[], &[]),
    );
    tap(&mut t, "Sol Ring", "{C}{C}{C}");
    assert_eq!(pool(&t), "{C}{C}{C}");
}

// ---- Numbers ----

/// Kess has three colours in its identity.
#[test]
fn war_room() {
    let mut t = real(&["War Room", "Kess, Dissident Mage"])
        .commanders(A, &["Kess, Dissident Mage"])
        .field(A, &lands_and(&["War Room"]))
        .start();
    let before = t.life(A);
    let draw = t
        .activations("War Room")
        .into_iter()
        .find(|c| matches!(c, Choice::Activate { .. }))
        .expect("it can draw");
    t.submit(draw);
    t.submit(Choice::AutoPay);
    assert_eq!(t.life(A), before - 3);
    let hand = t.hand_size(A);
    t.resolve();
    assert_eq!(t.hand_size(A), hand + 1);
}

/// As many cards as the opponent has more, counted without the spell itself.
#[test]
fn balance_of_power() {
    let four = ["Craw Wurm", "Craw Wurm", "Craw Wurm", "Craw Wurm"];
    let mut t = duel((&[], &["Balance of Power", "Craw Wurm"]), (&[], &four));
    t.cast_and_resolve(A, "Balance of Power", &[you()]);
    assert_eq!(t.hand_size(A), 4);
    // Not when you have more.
    let mut t = duel(
        (&[], &["Balance of Power", "Craw Wurm", "Craw Wurm"]),
        (&[], &["Craw Wurm"]),
    );
    t.cast_and_resolve(A, "Balance of Power", &[you()]);
    assert_eq!(t.hand_size(A), 2);
}

/// Rule 107.1b: seven minus eight cards is nothing, not a bonus.
#[test]
fn flunk() {
    let hand = |n: usize| vec!["Craw Wurm"; n];
    for (cards, size) in [(8, (6, 4)), (6, (5, 3)), (7, (6, 4))] {
        let mut t = duel((&[], &["Flunk"]), (&["Craw Wurm"], &hand(cards)));
        let wurm = t.target("Craw Wurm");
        t.cast_and_resolve(A, "Flunk", &[wurm]);
        assert_eq!(t.pt("Craw Wurm"), size, "{cards} cards");
    }
}

/// As much as was paid.
#[test]
fn harnessed_lightning() {
    let mut t = duel((&[], &["Harnessed Lightning"]), (&["Craw Wurm"], &[]));
    let wurm = t.target("Craw Wurm");
    t.cast(A, "Harnessed Lightning", &[wurm]);
    t.resolve();
    if t.options().contains(&Choice::Yes) {
        t.yes();
    }
    let two = Choice::Number(2);
    if t.options().contains(&two) {
        t.submit(two);
    }
    assert_eq!(t.object("Craw Wurm").damage, 2);
}

/// The library is as small as the devotion to blue, which is two.
#[test]
fn thassas_oracle() {
    for (cards, wins) in [(2, true), (3, false)] {
        let mut t = setup((&[], &["Thassa's Oracle"]), (&[], &[]))
            .library_size(A, cards)
            .start();
        t.cast(A, "Thassa's Oracle", &[]);
        t.resolve();
        t.pass();
        t.pass();
        while t.game.decision().is_some() && t.asked() != "priority" {
            t.submit(t.options()[0].clone());
        }
        assert_eq!(t.game.decision().is_none(), wins, "{cards} cards");
    }
}

/// Both only with a commander: red mana for each card in the opponent's hand,
/// and three cards to play.
#[test]
fn jeskas_will() {
    let mut t = real(&["Jeska's Will", "Kess, Dissident Mage", "Craw Wurm", "Sol Ring"])
        .commanders(A, &["Kess, Dissident Mage"])
        .field(A, &lands_and(&[]))
        .hand(A, &["Jeska's Will", "Jeska's Will"])
        .on_top(A, &["Sol Ring", "Craw Wurm", "Craw Wurm"])
        .hand(B, &["Craw Wurm", "Craw Wurm"])
        .start();
    t.give_priority(A);
    let will = t.in_hand(A, "Jeska's Will");
    t.submit(Choice::Cast(will));
    t.submit(Choice::Mode(0));
    assert_eq!(t.asked(), "choose_target");
    t.submit(Choice::Target(you()));
    t.submit(Choice::AutoPay);
    t.resolve();
    assert_eq!(pool(&t), "{R}{R}");
    assert!(!t.castable("Sol Ring"));

    t.cast_commander(A, "Kess, Dissident Mage");
    t.resolve();
    let will = t.in_hand(A, "Jeska's Will");
    t.submit(Choice::Cast(will));
    t.submit(Choice::Mode(0));
    t.submit(Choice::Mode(1));
    t.submit(Choice::Target(you()));
    t.submit(Choice::AutoPay);
    t.resolve();
    assert!(pool(&t).starts_with("{R}{R}"));
    t.give_priority(A);
    assert!(t.castable("Sol Ring"));
}
