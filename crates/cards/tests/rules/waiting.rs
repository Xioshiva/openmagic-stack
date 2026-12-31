//! Real cards that wait in exile or are cast from there: suspend, rebound,
//! madness, foretell and plot. And bestow.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn time(t: &Table, name: &str) -> Option<u32> {
    let id = *t.game.exile().iter().find(|id| t.game.name(**id) == name)?;
    let o = t.game.object(id).unwrap();
    Some(o.counters.get("time").copied().unwrap_or(0))
}
fn special(t: &Table, name: &str) -> Choice {
    let is = |c: &&Choice| matches!(c, Choice::Special { object, .. } if t.game.name(*object) == name);
    t.options().iter().find(is).unwrap().clone()
}
/// Cards in both libraries, so that turns can pass.
fn long(a: (&[&str], &[&str]), b: (&[&str], &[&str])) -> Table {
    setup(a, b).library_size(A, 20).library_size(B, 20).start()
}

/// Rift Bolt, for one red mana on the next turn.
#[test]
fn suspended_bolt() {
    let mut t = long((&[], &["Rift Bolt"]), (&[], &[]));
    t.give_priority(A);
    t.submit(special(&t, "Rift Bolt"));
    t.whatever();
    assert_eq!(time(&t, "Rift Bolt"), Some(1));
    t.go_to_turn(3, Step::Upkeep);
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert_eq!(t.life(B), 17);
}

/// Aeon Chronicler: X is at least 1, and each counter draws a card.
#[test]
fn a_card_for_each_counter() {
    let mut t = long((&[], &["Aeon Chronicler"]), (&[], &[]));
    t.give_priority(A);
    t.submit(special(&t, "Aeon Chronicler"));
    assert_eq!(t.asked(), "choose_x");
    assert_eq!(t.options()[0], Choice::Number(1));
    t.submit(Choice::Number(2));
    t.whatever();
    assert_eq!(time(&t, "Aeon Chronicler"), Some(2));
    let before = t.hand_size(A);
    t.go_to_turn(3, Step::Upkeep);
    t.resolve_all();
    assert_eq!(time(&t, "Aeon Chronicler"), Some(1));
    assert_eq!(t.hand_size(A), before + 1);
}

/// Shivan Sand-Mage takes two counters away, and that is the last one too.
#[test]
fn two_counters_at_once() {
    let mut t = long((&[], &["Benalish Commander", "Shivan Sand-Mage"]), (&[], &[]));
    t.give_priority(A);
    t.submit(special(&t, "Benalish Commander"));
    t.submit(Choice::Number(2));
    t.whatever();
    t.cast(A, "Shivan Sand-Mage", &[]);
    t.resolve();
    t.until(|t| t.asked() == "choose_mode");
    t.submit(Choice::Mode(0));
    let it = *t.game.exile().first().unwrap();
    t.submit(Choice::Target(Target::Object(it)));
    t.until(|t| t.asked() == "may_cast");
    t.no();
    t.resolve_all();
    assert_eq!(t.all_on_field("Soldier").len(), 2);
}

/// Jhoira gives suspend to a card without it.
#[test]
fn suspend_for_a_dreadmaw() {
    let mut t = long((&["Jhoira of the Ghitu"], &["Colossal Dreadmaw"]), (&[], &[]));
    t.activate(A, "Jhoira of the Ghitu", &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!(time(&t, "Colossal Dreadmaw"), Some(4));
    t.go_to_turn(9, Step::Upkeep);
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.resolve_all();
    assert!(t.now("Colossal Dreadmaw").has(&Keyword::Haste));
}

/// Time travel: a counter more on a suspended card, one less on a permanent.
#[test]
fn time_travel() {
    let mut t = long((&[], &["Rotating Fireplace", "Lotus Bloom"]), (&[], &[]));
    t.cast_and_resolve(A, "Rotating Fireplace", &[]);
    t.give_priority(A);
    t.submit(special(&t, "Lotus Bloom"));
    t.whatever();
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(time(&t, "Lotus Bloom"), Some(2));
    assert_eq!(counters(&t, "Rotating Fireplace", "time"), 1);
    let is = |t: &Table| t.activations("Rotating Fireplace").first().cloned();
    t.give_priority(A);
    let it = is(&t).unwrap();
    t.submit(it);
    t.until(|t| t.asked() == "may");
    // Not one less, but one more.
    t.no();
    t.yes();
    t.yes();
    t.resolve_all();
    assert_eq!(time(&t, "Lotus Bloom"), Some(3));
    assert_eq!(counters(&t, "Rotating Fireplace", "time"), 0);
}

/// Arc Blade comes back after three turns.
#[test]
fn a_blade_that_returns() {
    let mut t = long((&[], &["Arc Blade"]), (&[], &[]));
    t.cast_and_resolve(A, "Arc Blade", &[Target::Player(B)]);
    assert_eq!(time(&t, "Arc Blade"), Some(3));
    t.go_to_turn(7, Step::Upkeep);
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert_eq!(t.life(B), 16);
    assert_eq!(time(&t, "Arc Blade"), Some(3));
}

/// Delay: the countered spell waits.
#[test]
fn a_delayed_spell() {
    let mut t = long((&[], &["Lightning Bolt"]), (&[], &["Delay"]));
    t.cast(A, "Lightning Bolt", &[Target::Player(B)]);
    let it = t.game.stack()[0].id;
    t.cast_and_resolve(B, "Delay", &[Target::Object(it)]);
    assert_eq!(time(&t, "Lightning Bolt"), Some(3));
    t.go_to_turn(7, Step::Upkeep);
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert_eq!(t.life(B), 17);
}

/// Fiery Temper, discarded to Faithless Looting.
#[test]
fn a_fiery_temper() {
    let mut t = long((&[], &["Faithless Looting", "Fiery Temper"]), (&[], &[]));
    t.cast(A, "Faithless Looting", &[]);
    t.until(|t| t.asked().starts_with("discard"));
    let it = t.options().iter().find(|c| t.game.describe(c).contains("Fiery Temper"));
    t.submit(it.unwrap().clone());
    t.whatever();
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.submit(Choice::Target(Target::Player(B)));
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(B), 17);
}

/// Boon Satyr: an Aura as long as the creature is there.
#[test]
fn a_bestowed_satyr() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Boon Satyr", "Lightning Bolt"]),
        (&[], &["Shock", "Shock"]),
    );
    let bear = t.target("Grizzly Bears");
    t.cast_by_at(A, "Boon Satyr", "bestow", &[bear]);
    t.resolve_all();
    assert_eq!(t.pt("Grizzly Bears"), (6, 4));
    assert!(!t.now("Boon Satyr").is_creature());
    t.cast_and_resolve(B, "Shock", &[bear]);
    t.cast_and_resolve(B, "Shock", &[bear]);
    assert!(!t.lives("Grizzly Bears"));
    assert_eq!(t.pt("Boon Satyr"), (4, 2));
}

/// Feather gives the spell back at the end of the turn.
#[test]
fn a_spell_returns_to_the_hand() {
    let mut t = long((&["Feather, the Redeemed"], &["Shock", "Lightning Bolt"]), (&[], &[]));
    let angel = t.target("Feather, the Redeemed");
    t.cast_and_resolve(A, "Shock", &[angel]);
    t.cast_and_resolve(A, "Lightning Bolt", &[Target::Player(B)]);
    assert!(t.in_exile("Shock"));
    assert!(t.in_graveyard(A, "Lightning Bolt"));
    t.to(Step::End);
    t.resolve_all();
    assert!(t.holds(A, "Shock"));
}

/// Lilah plots the spell instead of putting it into the graveyard.
#[test]
fn a_plotted_spell() {
    let mut t = long((&["Lilah, Undefeated Slickshot"], &["Lightning Helix"]), (&[], &[]));
    t.cast_and_resolve(A, "Lightning Helix", &[Target::Player(B)]);
    assert!(t.in_exile("Lightning Helix"));
    t.give_priority(A);
    assert!(!t.castable("Lightning Helix"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.give_priority(A);
    t.cast_by_at(A, "Lightning Helix", "plot", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(t.life(B), 14);
    // It was not cast from the hand this time.
    assert!(t.in_graveyard(A, "Lightning Helix"));
}

/// Aloe Alchemist sees that it is plotted itself.
#[test]
fn when_it_becomes_plotted() {
    let mut t = duel((&["Grizzly Bears"], &["Aloe Alchemist"]), (&[], &[]));
    t.give_priority(A);
    t.submit(special(&t, "Aloe Alchemist"));
    t.until(|t| t.asked() == "choose_target");
    let bear = t.target("Grizzly Bears");
    t.submit(Choice::Target(bear));
    t.resolve_all();
    assert_eq!(t.pt("Grizzly Bears"), (5, 4));
}

/// Dream Devourer: foretelling for the mana cost less {2}. Alrund counts it.
#[test]
fn foretelling_everything() {
    let mut t = long(
        (
            &["Dream Devourer", "Alrund, God of the Cosmos"],
            &["Colossal Dreadmaw", "Shock"],
        ),
        (&[], &[]),
    );
    assert_eq!(t.pt("Alrund, God of the Cosmos"), (3, 3));
    t.give_priority(A);
    t.submit(special(&t, "Colossal Dreadmaw"));
    t.whatever();
    t.resolve_all();
    assert_eq!(t.pt("Dream Devourer"), (2, 3));
    assert_eq!(t.pt("Alrund, God of the Cosmos"), (3, 3));
    assert_eq!(t.hand_size(A), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    t.give_priority(A);
    t.cast_by(A, "Colossal Dreadmaw", "foretell");
    t.resolve_all();
    assert!(t.lives("Colossal Dreadmaw"));
}

/// Fathom Mage: one card for each counter.
#[test]
fn a_card_for_each_plus_counter() {
    let mut t = long((&["Fathom Mage"], &["Might Beyond Reason"]), (&[], &[]));
    let it = t.target("Fathom Mage");
    t.cast(A, "Might Beyond Reason", &[it]);
    t.resolve();
    for _ in 0..2 {
        t.until(|t| t.asked() == "may");
        t.yes();
    }
    t.resolve_all();
    assert_eq!(t.hand_size(A), 2);
}

/// Molten Disaster: split second only with the kicker.
#[test]
fn split_second_if_kicked() {
    for kicked in [false, true] {
        let mut t = duel((&[], &["Molten Disaster"]), (&[], &["Shock"]));
        t.cast(A, "Molten Disaster", &[]);
        if kicked {
            t.yes();
        } else {
            t.no();
        }
        t.submit(Choice::Number(1));
        t.whatever();
        t.give_priority(B);
        assert_eq!(t.castable("Shock"), !kicked);
    }
}
