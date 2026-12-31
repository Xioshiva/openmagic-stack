//! Cards that give keywords to other cards and to spells.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn in_grave(t: &Table, p: PlayerId, name: &str) -> Target {
    let grave = &t.game.player(p).graveyard;
    Target::Object(*grave.iter().find(|id| t.game.name(**id) == name).unwrap())
}
fn counters_on(t: &Table, name: &str) -> u32 {
    counters(t, name, "+1/+1")
}

/// Snapcaster Mage: the card is cast from the graveyard and exiled then.
#[test]
fn a_mage_remembers_a_spell() {
    let mut t = duel((&[], &["Snapcaster Mage", "Think Twice", "Lightning Bolt"]), (&[], &[]));
    t.cast_and_resolve(A, "Lightning Bolt", &[Target::Player(B)]);
    t.cast(A, "Snapcaster Mage", &[]);
    t.resolve();
    let bolt = in_grave(&t, A, "Lightning Bolt");
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(bolt));
    t.resolve_all();
    t.give_priority(A);
    t.cast_by_at(A, "Lightning Bolt", "flashback", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(t.life(B), 14);
    assert!(t.in_exile("Lightning Bolt"));
}

/// Underworld Breach: three other cards are exiled each time.
#[test]
fn escape_for_everything() {
    let mut t = duel(
        (
            &["Underworld Breach"],
            &["Lightning Bolt", "Shock", "Opt", "Think Twice"],
        ),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Lightning Bolt", &[Target::Player(B)]);
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    t.cast_and_resolve(A, "Think Twice", &[]);
    t.give_priority(A);
    assert!(t.ways("Lightning Bolt").is_empty());
    t.cast(A, "Opt", &[]);
    t.whatever();
    t.resolve_all();
    t.whatever();
    t.give_priority(A);
    t.cast_by_at(A, "Lightning Bolt", "escape", &[Target::Player(B)]);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(B), 20 - 3 - 2 - 3);
    assert_eq!(t.game.player(A).graveyard.len(), 1);
}

/// Bloodlord of Vaasgoth: a spell that gains bloodthirst enters with counters.
#[test]
fn bloodthirst_for_a_spell() {
    let mut t = duel(
        (
            &["Bloodlord of Vaasgoth"],
            &["Lightning Bolt", "Vampire Nighthawk", "Vampire Nighthawk"],
        ),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Vampire Nighthawk", &[]);
    assert_eq!(counters_on(&t, "Vampire Nighthawk"), 0);
    let first = t.on_field("Vampire Nighthawk");
    t.cast_and_resolve(A, "Lightning Bolt", &[Target::Player(B)]);
    t.cast_and_resolve(A, "Vampire Nighthawk", &[]);
    let all = t.all_on_field("Vampire Nighthawk");
    let new = all.iter().find(|id| **id != first).unwrap();
    assert_eq!(t.game.object(*new).unwrap().counters["+1/+1"], 3);
}

/// Varolz: scavenge for the mana cost of the card.
#[test]
fn scavenge_for_its_mana_cost() {
    let mut t = duel(
        (&["Varolz, the Scar-Striped", "Grizzly Bears"], &["Lightning Bolt"]),
        (&[], &[]),
    );
    let bear = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Lightning Bolt", &[bear]);
    t.give_priority(A);
    let it = in_grave(&t, A, "Grizzly Bears").object().unwrap();
    let all = t.activations_of(it);
    assert_eq!(all.len(), 1);
    t.submit(all[0].clone());
    let troll = t.target("Varolz, the Scar-Striped");
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(troll));
    t.whatever();
    t.resolve_all();
    assert_eq!(counters_on(&t, "Varolz, the Scar-Striped"), 2);
    assert!(t.in_exile("Grizzly Bears"));
}

/// Maelstrom Nexus: only the first spell of the turn.
#[test]
fn cascade_for_the_first_spell() {
    let mut t = setup(
        (&["Maelstrom Nexus"], &["Divination", "Divination"]),
        (&[], &["Lightning Bolt"]),
    )
    .library_size(A, 12)
    .on_top(A, &["Lightning Bolt"])
    .start();
    t.cast(A, "Divination", &[]);
    t.until(|t| t.asked() == "may_cast");
    t.no();
    t.resolve_all();
    t.cast(A, "Divination", &[]);
    t.resolve();
    assert_eq!(t.asked(), "priority");
    assert!(t.game.stack().is_empty());
}

/// Kethis: "you may play this card from your graveyard".
#[test]
fn legends_from_the_graveyard() {
    let hand = [
        "Isamaru, Hound of Konda",
        "Isamaru, Hound of Konda",
        "Isamaru, Hound of Konda",
        "Isamaru, Hound of Konda",
    ];
    let mut t = duel((&["Kethis, the Hidden Hand"], &hand), (&[], &[]));
    for _ in 0..4 {
        t.cast_and_resolve(A, "Isamaru, Hound of Konda", &[]);
        t.whatever();
    }
    assert_eq!(t.game.player(A).graveyard.len(), 3);
    t.give_priority(A);
    assert!(!t.castable("Isamaru, Hound of Konda"));
    t.activate(A, "Kethis, the Hidden Hand", &[]);
    t.whatever();
    t.resolve_all();
    t.give_priority(A);
    assert!(t.castable("Isamaru, Hound of Konda"));
}

/// Judith: "That spell gains deathtouch and lifelink."
#[test]
fn lifelink_for_a_spell() {
    let mut t = duel(
        (&["Judith, Carnage Connoisseur"], &["Lightning Bolt"]),
        (&["Colossal Dreadmaw"], &[]),
    );
    let it = t.target("Colossal Dreadmaw");
    t.cast(A, "Lightning Bolt", &[it]);
    t.until(|t| t.asked() == "choose_mode");
    t.submit(Choice::Mode(0));
    t.resolve_all();
    assert!(!t.lives("Colossal Dreadmaw"));
    assert_eq!(t.life(A), 23);
}
