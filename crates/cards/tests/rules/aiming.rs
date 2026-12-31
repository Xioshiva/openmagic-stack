//! Cards about becoming a target, paying later, entering untapped or as
//! something else, and going to a graveyard from anywhere.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn treasures(t: &Table) -> usize {
    t.all_on_field("Treasure").len()
}
/// Pays, or doesn't.
fn pay(t: &mut Table, yes: bool) {
    t.submit(if yes { Choice::Yes } else { Choice::No });
    if yes && t.options().contains(&Choice::AutoPay) {
        t.submit(Choice::AutoPay);
    }
}

// ---- Becoming a target ----

/// A spell of anyone's makes a Treasure, an ability doesn't.
#[test]
fn goldspan_dragon() {
    let mut t = duel(
        (&["Goldspan Dragon"], &["Giant Growth"]),
        (&["Prodigal Sorcerer"], &["Shock"]),
    );
    let dragon = t.target("Goldspan Dragon");
    t.cast(A, "Giant Growth", &[dragon]);
    t.resolve_all();
    assert_eq!(treasures(&t), 1);
    t.activate(B, "Prodigal Sorcerer", &[dragon]);
    t.resolve_all();
    assert_eq!(treasures(&t), 1);
    t.cast(B, "Shock", &[dragon]);
    t.resolve_all();
    assert_eq!(treasures(&t), 2);
    // They give two mana of one colour.
    let id = t.all_on_field("Treasure")[0];
    t.give_priority(A);
    let two = |c: &&Choice| matches!(c, Choice::TapForMana { object, mana, .. } if *object == id && mana.to_string() == "{R}{R}");
    assert!(t.options().iter().any(|c| two(&c)));
}

/// The first spell or ability each turn is countered, also the owner's.
#[test]
fn kira() {
    let mut t = duel(
        (&["Kira, Great Glass-Spinner", "Grizzly Bears"], &["Giant Growth"]),
        (&["Prodigal Sorcerer"], &["Shock", "Lightning Bolt"]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast(B, "Shock", &[bears]);
    t.resolve_all();
    assert!(t.lives("Grizzly Bears"));
    assert!(t.in_graveyard(B, "Shock"));
    t.cast(B, "Lightning Bolt", &[bears]);
    t.resolve_all();
    assert!(!t.lives("Grizzly Bears"));
    // Kira has not been the target yet, and abilities count as well.
    let kira = t.target("Kira, Great Glass-Spinner");
    t.activate(B, "Prodigal Sorcerer", &[kira]);
    t.resolve_all();
    assert_eq!(t.object("Kira, Great Glass-Spinner").damage, 0);
    t.cast(A, "Giant Growth", &[kira]);
    t.resolve_all();
    assert_eq!(t.pt("Kira, Great Glass-Spinner"), (5, 5));
}

/// What became the target dies, before the spell does anything.
#[test]
fn horobi() {
    let mut t = duel(
        (&["Horobi, Death's Wail", "Craw Wurm"], &["Giant Growth"]),
        (&["Grizzly Bears"], &[]),
    );
    let wurm = t.target("Craw Wurm");
    t.cast(A, "Giant Growth", &[wurm]);
    t.resolve_all();
    assert!(!t.lives("Craw Wurm"));
    assert!(t.lives("Horobi, Death's Wail") && t.lives("Grizzly Bears"));
}

/// Creature spells and cards in graveyards are no creatures.
#[test]
fn horobi_and_spells() {
    let mut t = duel(
        (&["Horobi, Death's Wail"], &["Craw Wurm", "Raise Dead"]),
        (&[], &["Counterspell", "Murder"]),
    );
    t.cast(A, "Craw Wurm", &[]);
    let wurm = t.game.stack().last().unwrap().id;
    t.cast(B, "Counterspell", &[Target::Object(wurm)]);
    assert_eq!(t.game.stack().len(), 2);
    t.resolve_all();
    let wurm = t.game.player(A).graveyard[0];
    t.cast(A, "Raise Dead", &[Target::Object(wurm)]);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert!(t.holds(A, "Craw Wurm"));
}

/// Only what an opponent does, and they may pay.
#[test]
fn frost_titan() {
    let mut t = duel(
        (&["Frost Titan"], &["Giant Growth"]),
        (&[], &["Lightning Bolt", "Shock"]),
    );
    let titan = t.target("Frost Titan");
    t.cast(A, "Giant Growth", &[titan]);
    t.resolve_all();
    assert_eq!(t.pt("Frost Titan"), (9, 9));
    for (spell, pays, damage) in [("Lightning Bolt", false, 0), ("Shock", true, 2)] {
        t.cast(B, spell, &[titan]);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("pay_to_save", B));
        pay(&mut t, pays);
        t.resolve_all();
        assert_eq!(t.object("Frost Titan").damage, damage);
    }
}

/// The creatures deal the damage themselves, each to its controller.
#[test]
fn rakdos_charm() {
    let mut t = duel(
        (&["Grizzly Bears", "Vampire Nighthawk"], &["Rakdos Charm"]),
        (&["Craw Wurm", "Grizzly Bears", "Grizzly Bears"], &[]),
    );
    t.give_priority(A);
    let charm = t.in_hand(A, "Rakdos Charm");
    t.submit(Choice::Cast(charm));
    let last = t
        .options()
        .iter()
        .rfind(|c| matches!(c, Choice::Mode(_)))
        .unwrap()
        .clone();
    t.submit(last);
    t.whatever();
    t.resolve_all();
    // Lifelink gives back what the Nighthawk took.
    assert_eq!((t.life(A), t.life(B)), (19, 17));
}

// ---- Paying ----

/// Only the player who cast the spell may pay, else its owner may draw.
#[test]
fn rhystic_study() {
    let mut t = duel(
        (&["Rhystic Study"], &["Giant Growth"]),
        (&["Craw Wurm"], &["Shock", "Lightning Bolt"]),
    );
    let wurm = t.target("Craw Wurm");
    t.cast(A, "Giant Growth", &[wurm]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), 0);
    t.cast(B, "Shock", &[wurm]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("may_pay", B));
    pay(&mut t, false);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("may", A));
    t.yes();
    assert_eq!(t.hand_size(A), 1);
    t.resolve_all();
    t.cast(B, "Lightning Bolt", &[wurm]);
    t.resolve();
    pay(&mut t, true);
    t.resolve_all();
    assert_eq!(t.hand_size(A), 1);
}

/// Who doesn't pay at the beginning of their next upkeep loses the game.
#[test]
fn pact_of_negation() {
    for pays in [false, true] {
        let mut t = duel((&[], &["Pact of Negation"]), (&[], &["Lightning Bolt"]));
        t.cast(B, "Lightning Bolt", &[Target::Player(A)]);
        let bolt = t.game.stack().last().unwrap().id;
        t.cast(A, "Pact of Negation", &[Target::Object(bolt)]);
        t.resolve_all();
        assert_eq!(t.life(A), 20);
        t.until(|t| t.asked() == "may_pay");
        assert_eq!((t.game.turn(), t.game.step(), t.player_to_act()), (3, Step::Upkeep, A));
        pay(&mut t, pays);
        assert_eq!(t.game.player(A).lost, !pays);
    }
}

/// Its own three lands, or others.
#[test]
fn frantic_search() {
    let mut t = duel((&[], &["Frantic Search", "Shock", "Shock"]), (&[], &[]));
    t.cast(A, "Frantic Search", &[]);
    let tapped = |t: &Table| {
        t.game
            .battlefield()
            .iter()
            .filter(|id| t.game.object(**id).unwrap().tapped)
            .count()
    };
    assert_eq!(tapped(&t), 3);
    t.resolve();
    t.until(|t| t.asked() != "discard");
    while t.asked() != "priority" {
        let of = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.object(*id).unwrap().tapped);
        let c = t.options().iter().find(of).unwrap().clone();
        t.submit(c);
    }
    assert_eq!((t.hand_size(A), tapped(&t)), (2, 0));
}

// ---- Entering ----

/// Lands enter untapped that would enter tapped, and only yours.
#[test]
fn spelunking() {
    let taps = |mine: &[&str]| {
        let mut t = duel((mine, &["Dismal Backwater"]), (&["Grizzly Bears"], &[]));
        let land = t.in_hand(A, "Dismal Backwater");
        t.submit(Choice::PlayLand(land));
        t.resolve_all();
        assert_eq!(t.life(A), 21);
        t.object("Dismal Backwater").tapped
    };
    assert!(taps(&[]));
    assert!(!taps(&["Spelunking"]));
}

/// It enters untapped with three other Islands, and only then it triggers.
#[test]
fn mystic_sanctuary() {
    let mut t = duel((&[], &["Mystic Sanctuary", "Shock"]), (&[], &[]));
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.resolve_all();
    let shock = t.game.player(A).graveyard[0];
    let land = t.in_hand(A, "Mystic Sanctuary");
    t.submit(Choice::PlayLand(land));
    t.submit(Choice::Target(Target::Object(shock)));
    t.resolve();
    t.yes();
    assert_eq!(t.game.name(*t.game.player(A).library.last().unwrap()), "Shock");
}

/// A creature that comes back is a black Zombie from the moment it enters.
#[test]
fn rise_from_the_grave() {
    let mut t = duel(
        (&["Undead Augur"], &["Rise from the Grave", "Murder"]),
        (&["Grizzly Bears"], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Murder", &[bears]);
    let bears = Target::Object(t.game.player(B).graveyard[0]);
    t.cast_and_resolve(A, "Rise from the Grave", &[bears]);
    let now = t.now("Grizzly Bears");
    assert_eq!(now.controller, A);
    assert!(["Zombie", "Bear"].iter().all(|x| now.subtypes.iter().any(|y| y == x)));
    assert_eq!(now.colors.len(), 2);
}

/// It comes back as an enchantment that is no creature, and stays away the
/// next time.
#[test]
fn enduring_vitality() {
    let mut t = duel((&["Enduring Vitality"], &["Disenchant"]), (&[], &["Murder"]));
    let it = t.target("Enduring Vitality");
    t.cast_and_resolve(B, "Murder", &[it]);
    let now = t.now("Enduring Vitality");
    assert_eq!(now.types.len(), 1);
    assert!(now.is(CardType::Enchantment) && now.subtypes.is_empty());
    let it = t.target("Enduring Vitality");
    t.cast_and_resolve(A, "Disenchant", &[it]);
    assert!(t.in_graveyard(A, "Enduring Vitality"));
}

// ---- Into a graveyard ----

/// "From anywhere" is also from the hand, and it sees itself arrive.
#[test]
fn kozilek_is_discarded() {
    let mut t = duel((&[], &["Kozilek, Butcher of Truth"]), (&[], &["Mind Rot"]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Mind Rot", &[Target::Player(A)]);
    t.resolve();
    t.until(|t| t.asked() == "priority");
    assert!(t.in_graveyard(A, "Kozilek, Butcher of Truth"));
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert!(t.game.player(A).graveyard.is_empty());
}

/// Another card of the same kind that is already there doesn't trigger again.
#[test]
fn emrakul_dies() {
    let mut t = duel((&["Emrakul, the Aeons Torn"], &["Mountain"]), (&[], &["Damnation"]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Damnation", &[]);
    t.resolve();
    assert!(t.in_graveyard(A, "Emrakul, the Aeons Torn"));
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert!(t.game.player(A).graveyard.is_empty());
}

/// Everything that would go to your graveyard is exiled, also the Will itself.
#[test]
fn yawgmoths_will() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Yawgmoth's Will", "Shock"]),
        (&["Grizzly Bears"], &[]),
    );
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    t.cast_and_resolve(A, "Yawgmoth's Will", &[]);
    assert!(t.in_exile("Yawgmoth's Will"));
    let shock = t.game.player(A).graveyard[0];
    t.submit(Choice::Cast(shock));
    t.submit(Choice::Target(Target::Player(B)));
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(B), 16);
    assert!(t.in_exile("Shock") && t.game.player(A).graveyard.is_empty());
}

/// A dying creature, a creature card that is milled, and one that leaves the
/// graveyard; a creature that dies counts once.
#[test]
fn syr_konrad() {
    let mut t = duel(
        (&["Syr Konrad, the Grim", "Grizzly Bears"], &["Murder", "Raise Dead"]),
        (&[], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Murder", &[bears]);
    assert_eq!(t.life(B), 19);
    let bears = t
        .game
        .player(A)
        .graveyard
        .iter()
        .find(|id| t.game.name(**id) == "Grizzly Bears");
    let bears = Target::Object(*bears.unwrap());
    t.cast_and_resolve(A, "Raise Dead", &[bears]);
    assert_eq!(t.life(B), 18);
}
