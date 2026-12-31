//! "Cards in graveyards lose all abilities" (rules 113.6, 604.3, 613.1, 702.29c), with
//! the rulings for Yixlid Jailer.

use crate::real::*;
use crate::searching::{can_choose, choose};
use crate::table::*;
use rules_core::*;

const JAILER: &str = "Yixlid Jailer";

/// A has these permanents next to the lands and these cards in the graveyard and in the
/// hand. The Jailer is there or not.
fn jail(jailer: bool, field: &[&str], grave: &[&str], hand: &[&str]) -> Setup {
    let field = [field, if jailer { &[JAILER] } else { &[] }].concat();
    let mut s = real(&[&field, grave, hand, &[JAILER, "Serra Angel"]].concat())
        .field(A, &lands_and(&field))
        .field(B, &lands_and(&[]))
        .hand(A, hand)
        .library_size(A, 20);
    s.seat(A).graveyard = grave.iter().map(|n| n.to_string()).collect();
    s
}
fn in_grave(t: &Table, name: &str) -> Target {
    let grave = &t.game.player(A).graveyard;
    Target::Object(*grave.iter().find(|id| t.game.name(**id) == name).expect(name))
}
/// Whether this can be chosen as the target of this instant or sorcery.
fn can_target(t: &mut Table, spell: &str, name: &str) -> bool {
    t.to(Step::PrecombatMain);
    t.give_priority(A);
    let it = Choice::Target(in_grave(t, name));
    let spell = Choice::Cast(t.in_hand(A, spell));
    if !t.options().contains(&spell) {
        return false;
    }
    t.submit(spell);
    t.options().contains(&it)
}

/// Rule 604.3: "this is every creature type" and changeling define what the card is, in
/// every zone. They are applied before abilities are lost (rule 613.1d).
#[test]
fn it_still_has_all_creature_types() {
    for name in ["Woodland Changeling", "Mistform Ultimus"] {
        for jailer in [false, true] {
            let mut t = jail(jailer, &[], &[name], &["Boggart Birth Rite"]).start();
            assert!(can_target(&mut t, "Boggart Birth Rite", name), "{name} {jailer}");
        }
    }
}

/// Power and toughness come after abilities, so a card with * has 0 (ruling).
#[test]
#[ignore = "engine: a card in the graveyard still defines its own power"]
fn its_power_is_zero() {
    let bears = ["Mortivore", "Grizzly Bears", "Hill Giant", "Craw Wurm"];
    for jailer in [false, true] {
        let mut t = jail(jailer, &["Reveillark"], &bears, &["Murder"]).start();
        let it = t.target("Reveillark");
        t.cast(A, "Murder", &[it]);
        t.until(|t| t.asked() == "choose_target");
        let wants = |name: &str| t.options().contains(&Choice::Target(in_grave(&t, name)));
        assert!(wants("Grizzly Bears") && !wants("Hill Giant"));
        assert_eq!(wants("Mortivore"), jailer);
    }
}

/// Rule 613.7: what a card gets later stays, and what it got before is lost.
#[test]
fn flashback_from_a_mage() {
    for first in [JAILER, "Snapcaster Mage"] {
        let mut t = jail(false, &[], &["Lightning Bolt"], &["Snapcaster Mage", JAILER]).start();
        t.to(Step::PrecombatMain);
        let second = if first == JAILER { "Snapcaster Mage" } else { JAILER };
        for name in [first, second] {
            t.cast(A, name, &[]);
            t.until(|t| t.asked() == "choose_target" || t.game.stack().is_empty());
            if t.asked() == "choose_target" {
                let bolt = in_grave(&t, "Lightning Bolt");
                t.submit(Choice::Target(bolt));
                t.resolve_all();
            }
        }
        t.give_priority(A);
        assert_eq!(t.castable("Lightning Bolt"), first == JAILER);
    }
}

/// Rule 702.29c: "when you cycle this card" triggers in the graveyard. Cycling itself is
/// an ability of the card in the hand.
#[test]
fn cycling() {
    for jailer in [false, true] {
        let s = jail(jailer, &[], &[], &["Krosan Tusker"]);
        let mut t = s.on_top(A, &["Island", "Forest"]).start();
        t.to(Step::PrecombatMain);
        let tusker = t.in_hand(A, "Krosan Tusker");
        let c = t.activations_of(tusker)[0].clone();
        t.submit(c);
        t.whatever();
        assert_eq!(t.game.stack().len(), if jailer { 1 } else { 2 });
        t.until(|t| t.game.stack().is_empty() || t.asked() != "priority");
        if !jailer {
            t.yes();
            choose(&mut t, "Forest");
            t.whatever();
        }
        t.resolve_all();
        assert!(t.in_graveyard(A, "Krosan Tusker"));
        assert_eq!(t.hand_size(A), if jailer { 1 } else { 2 });
    }
}

/// Madness works in the hand and in exile (rule 702.35a).
#[test]
fn madness() {
    let mut t = jail(true, &["Merfolk Looter"], &[], &["Fiery Temper"]).start();
    t.to(Step::PrecombatMain);
    t.activate(A, "Merfolk Looter", &[]);
    t.until(|t| t.asked() != "priority");
    choose(&mut t, "Fiery Temper");
    t.until(|t| t.asked() != "priority");
    assert!(t.in_exile("Fiery Temper"));
    t.submit(t.options()[0].clone());
    t.whatever();
    t.resolve_all();
    assert!(t.in_graveyard(A, "Fiery Temper"));
    assert_eq!(t.life(A) + t.life(B), 37);
}

/// "Creatures you control have flying as long as this card is in your graveyard."
#[test]
fn incarnations() {
    let mut t = jail(
        false,
        &["Grizzly Bears"],
        &["Wonder", "Riftstone Portal"],
        &[JAILER, "Murder"],
    )
    .start();
    let flies = |t: &Table| t.now("Grizzly Bears").has(&Keyword::Flying);
    t.to(Step::PrecombatMain);
    assert!(flies(&t));
    t.cast_and_resolve(A, JAILER, &[]);
    assert!(!flies(&t));
    let it = t.target(JAILER);
    t.cast_and_resolve(A, "Murder", &[it]);
    assert!(flies(&t));
}

/// The card has its abilities again as it enters (ruling).
#[test]
fn it_enters_with_counters() {
    let mut t = jail(true, &[], &["Triskelion"], &["Zombify"]).start();
    t.to(Step::PrecombatMain);
    let it = in_grave(&t, "Triskelion");
    t.cast_and_resolve(A, "Zombify", &[it]);
    assert_eq!(counters(&t, "Triskelion", "+1/+1"), 3);
}

/// Another card may allow to cast it. On the stack it has its abilities, so it can be
/// kicked and can cost less (rule 113.6d and a ruling).
#[test]
fn another_card_allows_it() {
    let kess = "Kess, Dissident Mage";
    let artifacts = ["Memnite", "Ornithopter", "Sol Ring", "Mind Stone"];
    for jailer in [false, true] {
        let field = [&artifacts[..], &[kess]].concat();
        let mut t = jail(jailer, &field, &["Burst Lightning", "Thoughtcast"], &[]).start();
        t.to(Step::PrecombatMain);
        t.give_priority(A);
        let view = t.game.view(A);
        let price = |name: &str| {
            let is = |w: &&CastOption| t.game.name(w.object) == name;
            view.casting.iter().find(is).map(|w| w.price.clone())
        };
        assert_eq!(price("Thoughtcast").as_deref(), Some("{U}"), "{jailer}");
        let id = in_grave(&t, "Burst Lightning");
        let Target::Object(id) = id else { unreachable!() };
        let is = |c: &&Choice| match c {
            Choice::Cast(x) => *x == id,
            Choice::CastAs { object, .. } => *object == id,
            _ => false,
        };
        let c = t.options().iter().find(is).expect("it can be cast").clone();
        t.submit(c);
        while t.asked() != "priority" {
            let c = [Choice::Target(Target::Player(B)), Choice::Yes]
                .into_iter()
                .find(|c| t.options().contains(c));
            t.submit(c.unwrap_or(t.options()[0].clone()));
        }
        t.resolve_all();
        assert_eq!(t.life(B), 16, "{jailer}");
        assert!(t.in_exile("Burst Lightning"));
    }
}

/// Rule 603.10a: abilities that trigger when a permanent dies look back at it on the
/// battlefield (ruling).
#[test]
fn what_dies() {
    let field = ["Doomed Traveler", "Stitcher's Supplier"];
    let mut t = jail(true, &field, &[], &["Damnation", "Shock"]).start();
    t.to(Step::PrecombatMain);
    let it = t.target("Doomed Traveler");
    t.cast_and_resolve(A, "Shock", &[it]);
    t.resolve_all();
    assert_eq!(t.all_on_field("Spirit").len(), 1);
    t.cast_and_resolve(A, "Damnation", &[]);
    t.resolve_all();
    // Damnation, Shock, the Traveler, the Supplier, the Jailer, and three milled cards.
    assert_eq!(t.game.player(A).graveyard.len(), 5 + 3);
}

/// Dredge, unearth, "at the beginning of your upkeep, return it" are all gone. When the
/// Jailer has left they are back.
#[test]
fn everything_that_works_there() {
    let grave = [
        "Hell's Thunder",
        "Squee, Goblin Nabob",
        "Lingering Souls",
        "Golgari Thug",
    ];
    for jailer in [false, true] {
        let mut t = jail(jailer, &[], &grave, &["Murder"]).start();
        t.go_to_turn(3, Step::Upkeep);
        assert_eq!(t.game.stack().is_empty(), jailer);
        t.until(|t| t.asked() != "priority" || t.game.step() == Step::PrecombatMain);
        if !jailer {
            continue;
        }
        assert_eq!(t.asked(), "priority");
        let id = |t: &Table, name| match in_grave(t, name) {
            Target::Object(id) => id,
            _ => unreachable!(),
        };
        let thunder = id(&t, "Hell's Thunder");
        assert!(t.activations_of(thunder).is_empty() && !t.castable("Lingering Souls"));
        let it = t.target(JAILER);
        t.cast_and_resolve(A, "Murder", &[it]);
        t.give_priority(A);
        assert!(!t.activations_of(thunder).is_empty() && t.castable("Lingering Souls"));
        assert!(!can_choose(&t, "Golgari Thug"));
    }
}
