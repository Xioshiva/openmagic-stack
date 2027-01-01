//! What permanents are and have: protection and hexproof, abilities of other
//! cards, new types, tokens that come together, and permanents that change hands.

use crate::real::*;
use crate::searching::choose;
use crate::table::*;
use rules_core::*;

fn me() -> Target {
    Target::Player(A)
}
fn you() -> Target {
    Target::Player(B)
}
/// Whether this player could choose this target for a card in hand.
fn can_hit(t: &mut Table, p: PlayerId, spell: &str, what: Target) -> bool {
    t.give_priority(p);
    let hand = &t.game.player(p).hand;
    let id = *hand
        .iter()
        .find(|id| t.game.name(**id) == spell)
        .expect("it is in hand");
    let mut later = t.game.clone();
    later.submit(&Choice::Cast(id)).unwrap();
    later.decision().unwrap().options.contains(&Choice::Target(what))
}
fn controller(t: &Table, name: &str) -> PlayerId {
    t.now(name).controller
}

// ---- Protection and hexproof ----

/// Protection from everything until your next turn, and a burden each turn.
#[test]
fn the_one_ring() {
    let mut t = duel(
        (&[], &["The One Ring"]),
        (&["Craw Wurm"], &["Lightning Bolt", "Lightning Bolt"]),
    );
    t.cast_and_resolve(A, "The One Ring", &[]);
    t.resolve_all();
    t.activate(A, "The One Ring", &[]);
    t.resolve();
    assert_eq!(t.hand_size(A), 1);
    assert!(!can_hit(&mut t, B, "Lightning Bolt", me()));
    t.go_to_turn(2, Step::BeginCombat);
    t.attack_what(me(), &["Craw Wurm"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(A), 20);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.life(A), 19);
    assert!(can_hit(&mut t, B, "Lightning Bolt", me()));
}

/// Rule 702.16j: nothing that the chosen player controls can touch it.
#[test]
fn true_name_nemesis() {
    let mut t = duel(
        (&[], &["True-Name Nemesis", "Lightning Bolt"]),
        (&["Craw Wurm"], &["Lightning Bolt"]),
    );
    t.cast(A, "True-Name Nemesis", &[]);
    t.resolve();
    t.submit(Choice::Player(B));
    let nemesis = t.target("True-Name Nemesis");
    assert!(can_hit(&mut t, A, "Lightning Bolt", nemesis));
    assert!(!can_hit(&mut t, B, "Lightning Bolt", nemesis));
    t.go_to_turn(3, Step::BeginCombat);
    t.attack(&["True-Name Nemesis"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 17);
}

/// Hexproof from blue and black for a turn, and a card if an opponent was asking
/// for it.
#[test]
fn veil_of_summer() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Veil of Summer"]),
        (&[], &["Murder", "Lightning Bolt", "Counterspell"]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast(B, "Murder", &[bears]);
    t.cast(A, "Veil of Summer", &[]);
    t.resolve();
    assert_eq!(t.hand_size(A), 1);
    // The Murder has no legal target left.
    t.resolve();
    assert!(t.lives("Grizzly Bears"));
    assert!(can_hit(&mut t, B, "Lightning Bolt", bears));
}

/// Protection from the chosen colour, white too, doesn't remove the Ward. What
/// else is white goes.
#[test]
fn flickering_ward() {
    let mut t = duel((&["Grizzly Bears"], &["Holy Strength", "Flickering Ward"]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Holy Strength", &[bears]);
    assert_eq!(t.pt("Grizzly Bears"), (3, 4));
    t.cast(A, "Flickering Ward", &[bears]);
    t.resolve();
    t.submit(Choice::Color(Color::W));
    assert!(t.lives("Flickering Ward") && !t.lives("Holy Strength"));
}

/// Hexproof doesn't help against what ignores it.
#[test]
fn shadowspear_and_glaring_spotlight() {
    let hit = |field: &[&str]| {
        let mut t = duel((field, &["Murder"]), (&["Slippery Bogle", "Craw Wurm"], &[]));
        if field == ["Shadowspear"] {
            let c = t.activations("Shadowspear");
            t.submit(c.last().unwrap().clone());
            t.whatever();
            t.resolve_all();
        }
        let bogle = t.target("Slippery Bogle");
        can_hit(&mut t, A, "Murder", bogle)
    };
    assert!(!hit(&["Craw Wurm"]));
    assert!(hit(&["Shadowspear"]));
    assert!(hit(&["Glaring Spotlight"]));
}

// ---- Abilities of others ----

/// It has the abilities of all creature cards in graveyards, and uses them as its
/// own: the counter goes on the Ooze.
#[test]
fn necrotic_ooze() {
    let mut t = duel(
        (&["Necrotic Ooze", "Prodigal Sorcerer"], &["Murder"]),
        (&[], &["Lightning Bolt"]),
    );
    t.cast_and_resolve(A, "Murder", &[t.target("Prodigal Sorcerer")]);
    t.activate(A, "Necrotic Ooze", &[you()]);
    t.resolve_all();
    assert_eq!((t.life(B), t.object("Necrotic Ooze").tapped), (19, true));
}

/// Only creatures with a +1/+1 counter have the abilities.
#[test]
fn agathas_soul_cauldron() {
    let mut t = duel(
        (
            &["Agatha's Soul Cauldron", "Craw Wurm", "Prodigal Sorcerer"],
            &["Murder"],
        ),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Murder", &[t.target("Prodigal Sorcerer")]);
    let card = Target::Object(t.game.player(A).graveyard[0]);
    assert!(t.activations("Craw Wurm").is_empty());
    t.activate(A, "Agatha's Soul Cauldron", &[card]);
    t.resolve();
    t.submit(Choice::Target(t.target("Craw Wurm")));
    t.resolve_all();
    assert!(t.in_exile("Prodigal Sorcerer"));
    assert_eq!(counters(&t, "Craw Wurm", "+1/+1"), 1);
    t.activate(A, "Craw Wurm", &[you()]);
    t.resolve_all();
    assert_eq!((t.life(B), t.object("Craw Wurm").tapped), (19, true));
}

/// Everybody gets what one of them has.
#[test]
fn odric() {
    let mut t = duel(
        (
            &[
                "Odric, Lunarch Marshal",
                "Serra Angel",
                "Grizzly Bears",
                "Knight of Grace",
            ],
            &[],
        ),
        (&["Craw Wurm"], &[]),
    );
    t.to(Step::BeginCombat);
    t.resolve_all();
    let bears = t.now("Grizzly Bears");
    assert!(bears.has(&Keyword::Flying) && bears.has(&Keyword::Vigilance));
    assert!(!bears.has(&Keyword::DoubleStrike) && !t.now("Craw Wurm").has(&Keyword::Flying));
    // "Hexproof from black" is hexproof, too.
    assert!(!bears.has(&Keyword::Hexproof) && bears.has_named("hexproof_from"));
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(!t.now("Grizzly Bears").has(&Keyword::Flying));
}

/// Everything is an Elf, also the spell that is being cast and the cards.
#[test]
fn maskwood_nexus() {
    let mut t = duel(
        (
            &["Maskwood Nexus", "Elvish Archdruid", "Goblin Warchief"],
            &["Craw Wurm"],
        ),
        (&["Grizzly Bears"], &[]),
    );
    t.cast_and_resolve(A, "Craw Wurm", &[]);
    // {4}{G}{G} costs {1} less for a Goblin.
    let tapped = |id: &&ObjectId| t.game.object(**id).unwrap().tapped;
    assert_eq!(t.game.battlefield().iter().filter(tapped).count(), 5);
    assert_eq!((t.pt("Craw Wurm"), t.pt("Grizzly Bears")), ((7, 5), (2, 2)));
    assert!(t.now("Craw Wurm").has(&Keyword::Haste));
}

// ---- What permanents become ----

/// No abilities, and an Insect that is indestructible.
#[test]
fn darksteel_mutation() {
    let mut t = duel((&["Serra Angel"], &["Darksteel Mutation", "Murder"]), (&[], &[]));
    let angel = t.target("Serra Angel");
    t.cast_and_resolve(A, "Darksteel Mutation", &[angel]);
    let now = t.now("Serra Angel");
    assert!(!now.has(&Keyword::Flying) && now.has(&Keyword::Indestructible) && now.subtypes.contains("Insect"));
    assert!(!now.subtypes.contains("Angel") && now.types.contains(&CardType::Artifact));
    assert_eq!(t.pt("Serra Angel"), (0, 1));
    t.cast_and_resolve(A, "Murder", &[angel]);
    assert!(t.lives("Serra Angel"));
}

/// A planeswalker or creature that is only a land for {C}.
#[test]
fn imprisoned_in_the_moon() {
    let mut t = duel((&["Serra Angel"], &["Imprisoned in the Moon"]), (&[], &[]));
    t.cast_and_resolve(A, "Imprisoned in the Moon", &[t.target("Serra Angel")]);
    let now = t.now("Serra Angel");
    assert!(now.types.iter().eq([&CardType::Land]) && now.colors.is_empty() && now.subtypes.is_empty());
    let angel = t.on_field("Serra Angel");
    t.go_to_turn(3, Step::PrecombatMain);
    let gives = |c: &Choice| matches!(c, Choice::TapForMana { object, mana, .. } if *object == angel && mana.to_string() == "{C}");
    assert!(t.options().iter().any(gives));
}

/// Humility takes the ability that sets power and toughness, but not counters.
#[test]
fn humility() {
    let mut t = duel(
        (&["Tarmogoyf", "Serra Angel", "Glorious Anthem"], &["Humility"]),
        (&["Craw Wurm"], &[]),
    );
    t.cast_and_resolve(A, "Humility", &[]);
    assert_eq!(
        (t.pt("Tarmogoyf"), t.pt("Serra Angel"), t.pt("Craw Wurm")),
        ((2, 2), (2, 2), (1, 1))
    );
    assert!(!t.now("Serra Angel").has(&Keyword::Flying));
}

// ---- Tokens ----

/// Both Wurms come at the same time: Impact Tremors sees two, and each of
/// them has another ability.
#[test]
fn wurmcoil_engine() {
    let mut t = duel((&["Wurmcoil Engine", "Impact Tremors"], &["Murder"]), (&[], &[]));
    t.cast_and_resolve(A, "Murder", &[t.target("Wurmcoil Engine")]);
    t.resolve_all();
    assert_eq!(t.life(B), 18);
    let wurms = t.all_on_field("Phyrexian Wurm");
    let has = |k: Keyword| {
        wurms
            .iter()
            .filter(|id| t.game.characteristics(**id).unwrap().has(&k))
            .count()
    };
    assert_eq!(
        (wurms.len(), has(Keyword::Deathtouch), has(Keyword::Lifelink)),
        (2, 1, 1)
    );
}

/// Exiled instead of dying, with a Zombie for it. A token just dies.
#[test]
fn kalitas() {
    let mut t = duel(
        (&["Kalitas, Traitor of Ghet"], &["Murder", "Shock"]),
        (&["Craw Wurm", "Bitterblossom", "Grizzly Bears"], &[]),
    );
    t.cast_and_resolve(A, "Murder", &[t.target("Craw Wurm")]);
    assert!(t.in_exile("Craw Wurm"));
    assert_eq!(t.all_on_field("Zombie").len(), 1);
    // The same for what dies from damage.
    t.cast_and_resolve(A, "Shock", &[t.target("Grizzly Bears")]);
    assert!(t.in_exile("Grizzly Bears"));
    assert_eq!(t.all_on_field("Zombie").len(), 2);
}

/// The second Role replaces the first one.
#[test]
fn monstrous_rage() {
    let mut t = duel((&["Grizzly Bears"], &["Monstrous Rage", "Monstrous Rage"]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    for n in 1..=2 {
        t.cast_and_resolve(A, "Monstrous Rage", &[bears]);
        assert_eq!(
            (t.pt("Grizzly Bears"), t.all_on_field("Monster").len()),
            ((3 + 2 * n, 3), 1)
        );
    }
    assert!(t.now("Grizzly Bears").has(&Keyword::Trample));
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.pt("Grizzly Bears"), (3, 3));
}

/// As many lands as were sacrificed, and a token of either kind for each.
#[test]
fn scapeshift_and_provisioner() {
    let mut t = duel((&["Tireless Provisioner"], &["Scapeshift"]), (&[], &[]));
    t.cast(A, "Scapeshift", &[]);
    t.resolve();
    choose(&mut t, "Plains");
    choose(&mut t, "Plains");
    t.submit(Choice::Done);
    assert_eq!(
        t.all_on_field("Plains")
            .iter()
            .filter(|id| t.game.characteristics(**id).unwrap().controller == A)
            .count(),
        6
    );
    t.whatever();
    t.resolve();
    t.yes();
    t.resolve();
    t.no();
    assert_eq!((t.all_on_field("Food").len(), t.all_on_field("Treasure").len()), (1, 1));
}

// ---- Permanents that change hands ----

/// The opponent gets it, and Homeward Path brings it home.
#[test]
fn harmless_offering_and_homeward_path() {
    let mut t = duel(
        (&["Craw Wurm", "Homeward Path"], &["Harmless Offering"]),
        (&["Grizzly Bears"], &[]),
    );
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Harmless Offering", &[you(), wurm]);
    assert_eq!(controller(&t, "Craw Wurm"), B);
    t.activate(A, "Homeward Path", &[]);
    t.resolve();
    assert_eq!((controller(&t, "Craw Wurm"), controller(&t, "Grizzly Bears")), (A, B));
}

/// Cards, tapped Treasures and lost life for the damage, but only if the other
/// player really got Kain.
#[test]
fn kain() {
    let mut t = duel((&["Kain, Traitorous Dragoon"], &[]), (&[], &[]));
    let kain = "Kain, Traitorous Dragoon";
    t.attack(&[kain]);
    let power = t.pt(kain).0;
    t.to(Step::PostcombatMain);
    assert_eq!(controller(&t, kain), B);
    let got = power as usize;
    assert_eq!((t.hand_size(A), t.all_on_field("Treasure").len()), (got, got));
    assert_eq!((t.life(A), t.life(B)), (20 - power, 20 - power));
}

/// Everything of that kind which the damaged player controls.
#[test]
fn hellkite_tyrant() {
    let mut t = duel(
        (&["Hellkite Tyrant"], &[]),
        (&["Sol Ring", "Mind Stone", "Craw Wurm"], &[]),
    );
    t.attack(&["Hellkite Tyrant"]);
    t.to(Step::PostcombatMain);
    let who = ["Sol Ring", "Mind Stone", "Craw Wurm"].map(|n| controller(&t, n));
    assert_eq!(who, [A, A, B]);
}
