//! Rules that one single card brings with it, together with other rules:
//! masks, mana of others, piles of blockers, changed words.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

const ME: Target = Target::Player(A);
const YOU: Target = Target::Player(B);

fn land_of(t: &Table, p: PlayerId, name: &str) -> ObjectId {
    let mut all = t.all_on_field(name).into_iter();
    let free = |id: &ObjectId| !t.game.object(*id).unwrap().tapped && t.game.controller(*id) == Some(p);
    all.rfind(free).unwrap()
}

fn tap_for(t: &mut Table, id: ObjectId) {
    let taps = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == id);
    let c = t.options().iter().find(taps).expect("it makes mana").clone();
    t.submit(c);
}

fn taps(t: &Table, id: ObjectId) -> bool {
    let of = |c: &Choice| matches!(c, Choice::TapForMana { object, .. } if *object == id);
    t.options().iter().any(of)
}

fn tapped(t: &Table, p: PlayerId) -> usize {
    let all = BASICS.iter().flat_map(|b| t.all_on_field(b));
    let of = |o: &Object| o.tapped && t.game.controller(o.id) == Some(p);
    all.filter(|id| t.game.object(*id).is_some_and(of)).count()
}

// ---- Illusionary Mask ----

/// Pays X with these lands and says which cards are offered.
fn wear_a_mask(t: &mut Table, lands: &[(&str, usize)]) -> Vec<String> {
    let mut x = 0;
    for (land, n) in lands {
        for _ in 0..*n {
            let id = land_of(t, A, land);
            tap_for(t, id);
            x += 1;
        }
    }
    t.activate(A, "Illusionary Mask", &[]);
    t.submit(Choice::Number(x));
    t.whatever();
    t.resolve();
    let name = |c: &Choice| match c {
        Choice::Cast(id) => Some(t.game.name(*id).to_string()),
        _ => None,
    };
    t.options().iter().filter_map(name).collect()
}

/// The creature that came out of it.
fn masked(t: &mut Table, lands: &[(&str, usize)], name: &str) -> ObjectId {
    assert!(wear_a_mask(t, lands).contains(&name.to_string()));
    let card = t.in_hand(A, name);
    t.submit(Choice::Cast(card));
    t.whatever();
    t.resolve();
    newest(t)
}

fn newest(t: &Table) -> ObjectId {
    *t.game.battlefield().last().unwrap()
}

fn hidden(t: &Table, id: ObjectId) -> bool {
    t.game.object(id).unwrap().face_down.is_some()
}

/// The kinds of mana count as well as how much it is, and only some of it may
/// be needed.
#[test]
fn what_mana_could_pay() {
    let cards = [
        "Merfolk Looter",  // {1}{U}
        "Ornithopter",     // {0}
        "Grizzly Bears",   // {1}{G}
        "Memnite",         // {0}
        "Bronze Sable",    // {2}
        "Trygon Predator", // {1}{G}{U}
        "Water Elemental", // {3}{U}{U}
        "Dryad Arbor",     // none
        "Counterspell",    // no creature
        "Ethersworn Canonist",
    ];
    for (lands, fits) in [
        (
            vec![("Island", 2)],
            vec!["Merfolk Looter", "Ornithopter", "Memnite", "Bronze Sable"],
        ),
        (
            vec![("Island", 2), ("Forest", 1)],
            vec![
                "Merfolk Looter",
                "Ornithopter",
                "Grizzly Bears",
                "Memnite",
                "Bronze Sable",
                "Trygon Predator",
            ],
        ),
        (vec![], vec!["Ornithopter", "Memnite"]),
    ] {
        let mut t = duel((&["Illusionary Mask"], &cards), (&[], &[]));
        let mut offered = wear_a_mask(&mut t, &lands);
        offered.sort();
        let mut fits = fits;
        fits.sort();
        assert_eq!(offered, fits);
    }
}

/// It was cast, without a mana value, and nothing of it is known.
#[test]
fn a_masked_spell() {
    let theirs = ["Chalice of the Void", "Essence Scatter"];
    let mut t = duel(
        (&["Illusionary Mask"], &["Hill Giant", "Serra Angel"]),
        (&["Chalice of the Void"], &["Essence Scatter"]),
    );
    // Without a charge counter the Chalice stops spells with mana value 0.
    assert_eq!(counters(&t, theirs[0], "charge"), 0);
    wear_a_mask(&mut t, &[("Mountain", 4)]);
    let giant = t.in_hand(A, "Hill Giant");
    t.submit(Choice::Cast(giant));
    t.whatever();
    t.resolve_all();
    assert!(t.in_graveyard(A, "Hill Giant"));

    let mut t = duel(
        (&["Illusionary Mask", "Sphere of Resistance"], &["Hill Giant"]),
        (&[], &["Essence Scatter"]),
    );
    let before = tapped(&t, A);
    wear_a_mask(&mut t, &[("Mountain", 4)]);
    let giant = t.in_hand(A, "Hill Giant");
    t.submit(Choice::Cast(giant));
    t.whatever();
    // The Sphere makes it cost {1} although there is no cost to pay.
    assert_eq!(tapped(&t, A) - before, 5);
    let spell = Target::Object(t.game.stack()[0].id);
    assert!(!format!("{:?}", t.game.view(B).stack).contains("Giant"));
    t.cast_and_resolve(B, "Essence Scatter", &[spell]);
    assert!(t.in_graveyard(A, "Hill Giant"));
}

/// The ability that triggers on entering was not there when it entered, and
/// it attacks with the power that it really has.
#[test]
fn attacking_with_a_mask() {
    let mut t = duel((&["Illusionary Mask"], &["Eater of Days"]), (&["Hill Giant"], &[]));
    let eater = masked(&mut t, &[("Swamp", 4)], "Eater of Days");
    assert!(hidden(&t, eater) && t.game.stack().is_empty());
    t.go_to_turn(3, Step::BeginCombat);
    t.go_to_attackers();
    t.submit(Choice::Attack {
        attacker: eater,
        defender: YOU,
    });
    if !t.has_priority() {
        t.submit(Choice::Done);
    }
    assert!(!hidden(&t, eater) && t.game.stack().is_empty());
    // It flies as blockers are declared.
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert_eq!(t.life(B), 11);
}

/// It doesn't tap as it blocks or attacks with vigilance, so it is a 2/2
/// creature until damage is dealt.
#[test]
fn blocking_with_a_mask() {
    let mut t = duel((&["Illusionary Mask"], &["Serra Angel"]), (&["Hill Giant"], &[]));
    let angel = masked(&mut t, &[("Plains", 5)], "Serra Angel");
    t.go_to_turn(2, Step::BeginCombat);
    t.attack_what(ME, &["Hill Giant"]);
    t.go_to_blockers();
    let giant = t.on_field("Hill Giant");
    t.submit(Choice::Block {
        blocker: angel,
        attacker: giant,
    });
    assert!(hidden(&t, angel));
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert!(!hidden(&t, angel) && !t.lives("Hill Giant"));
    assert_eq!(t.object("Serra Angel").damage, 3);
}

/// Rule 510.4: nobody has first strike as the first damage step would begin.
#[test]
fn first_strike_behind_a_mask() {
    let mut t = duel((&["Illusionary Mask"], &["White Knight"]), (&["Grizzly Bears"], &[]));
    let knight = masked(&mut t, &[("Plains", 2)], "White Knight");
    t.go_to_turn(2, Step::BeginCombat);
    t.attack_what(ME, &["Grizzly Bears"]);
    t.go_to_blockers();
    let bears = t.on_field("Grizzly Bears");
    t.submit(Choice::Block {
        blocker: knight,
        attacker: bears,
    });
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert!(!t.lives("White Knight") && !t.lives("Grizzly Bears"));
}

/// An opponent can tap it, too. That it is turned face up can trigger
/// something, and it needs no Mask any more.
#[test]
fn a_mask_falls() {
    let mut t = duel(
        (&["Illusionary Mask"], &["Skirk Marauder", "Hill Giant"]),
        (&["Icy Manipulator"], &["Shatter"]),
    );
    let marauder = masked(&mut t, &[("Mountain", 2)], "Skirk Marauder");
    let mask = t.target("Illusionary Mask");
    t.cast_and_resolve(B, "Shatter", &[mask]);
    t.activate(B, "Icy Manipulator", &[Target::Object(marauder)]);
    t.resolve();
    assert!(!hidden(&t, marauder) && t.game.object(marauder).unwrap().tapped);
    // "When this creature is turned face up, it deals 2 damage to any target."
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(YOU));
    t.resolve_all();
    assert_eq!(t.life(B), 18);
}

/// Rule 702.37e: with morph it can also be turned face up for that cost.
#[test]
fn morph_behind_a_mask() {
    let mut t = duel((&["Illusionary Mask"], &["Exalted Angel", "Serra Angel"]), (&[], &[]));
    let angel = masked(&mut t, &[("Plains", 6)], "Exalted Angel");
    let up = |id| move |c: &Choice| matches!(c, Choice::Special { object, .. } if *object == id);
    let c = t.options().iter().find(|c| up(angel)(c)).expect("it has morph").clone();
    t.submit(c);
    t.whatever();
    assert!(!hidden(&t, angel) && t.pt("Exalted Angel") == (4, 5));
    let mut t = duel((&["Illusionary Mask"], &["Serra Angel"]), (&[], &[]));
    let angel = masked(&mut t, &[("Plains", 5)], "Serra Angel");
    assert!(!t.options().iter().any(up(angel)));
}

/// A copy of it is just a 2/2 creature (rule 708.10), which doesn't wear a mask.
#[test]
fn a_copy_of_a_mask() {
    let mut t = duel((&["Illusionary Mask"], &["Serra Angel", "Clone"]), (&[], &["Shock"]));
    masked(&mut t, &[("Plains", 5)], "Serra Angel");
    t.cast(A, "Clone", &[]);
    t.resolve();
    t.submit(t.options()[0].clone());
    let copy = newest(&t);
    let c = t.game.characteristics(copy).unwrap();
    assert!(c.name.is_empty() && (c.pow(), c.tough()) == (2, 2));
    t.cast_and_resolve(B, "Shock", &[Target::Object(copy)]);
    assert!(t.in_graveyard(A, "Clone"));
}

/// Crewing and other costs tap it as well.
#[test]
fn costs_that_tap_a_mask() {
    let mut t = duel((&["Illusionary Mask", "Springleaf Drum"], &["Serra Angel"]), (&[], &[]));
    let angel = masked(&mut t, &[("Plains", 5)], "Serra Angel");
    let drum = t.on_field("Springleaf Drum");
    let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } | Choice::Activate { object, .. } if *object == drum);
    let c = t.options().iter().find(of).unwrap().clone();
    t.submit(c);
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    assert!(t.game.object(angel).unwrap().tapped && !hidden(&t, angel));
}

/// Only what was spent on X counts, not what a tax needs.
#[test]
#[ignore = "engine: mana that was spent on a tax counts for X"]
fn a_tax_on_the_mask() {
    let mut t = duel(
        (&["Illusionary Mask"], &["Bronze Sable", "Ornithopter"]),
        (&["Suppression Field"], &[]),
    );
    assert_eq!(wear_a_mask(&mut t, &[]), ["Ornithopter"]);
    assert_eq!(tapped(&t, A), 2);
}

// ---- Mana of others ----

/// What a land does besides happens to who controls it, and an Aura's mana is
/// unspent mana, too.
#[test]
fn draining_strange_lands() {
    let field = ["Ancient Tomb", "City of Brass", "Dryad Arbor", "Forest", "Maze of Ith"];
    let mut t = setup_and((&[], &["Drain Power", "Wild Growth"]), (&[], &[]), &field)
        .field(B, &field)
        .start();
    let forest = t.target("Dryad Arbor");
    t.cast_and_resolve(A, "Wild Growth", &[forest]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast(A, "Drain Power", &[YOU]);
    t.resolve();
    // Any colour for the City, which is up to them.
    while !t.has_priority() {
        assert_eq!(t.asked_player(), B);
        let red = |c: &&Choice| {
            matches!(c, Choice::TapForMana { mana, .. } if mana.0 == [0, 0, 0, 1, 0, 0])
                || **c == Choice::Color(Color::R)
        };
        let c = t.options().iter().find(red).unwrap_or(&t.options()[0]).clone();
        t.submit(c);
    }
    assert_eq!(t.game.player(A).mana.0, [0, 0, 0, 1, 3, 2]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 17));
    assert!(!t.object("Maze of Ith").tapped);
}

/// A creature that is a land can't be tapped for its own ability on its first
/// turn (rule 302.6), and what is tapped makes nothing.
#[test]
fn draining_sick_and_tapped_lands() {
    let mut t = setup((&["Icy Manipulator"], &["Drain Power"]), (&[], &["Dryad Arbor"]))
        .field(B, &["Plains", "Plains"])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    let arbor = t.in_hand(B, "Dryad Arbor");
    t.submit(Choice::PlayLand(arbor));
    t.give_priority(A);
    let plains = land_of(&t, B, "Plains");
    t.activate(A, "Icy Manipulator", &[Target::Object(plains)]);
    t.resolve();
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Drain Power", &[YOU]);
    assert_eq!(t.game.player(A).mana.0, [1, 0, 0, 0, 0, 0]);
}

/// Mana that becomes colourless instead isn't lost, so nobody gets it.
#[test]
#[ignore = "engine: mana that only becomes colourless counts as lost for Drain Power"]
fn mana_that_is_not_lost() {
    let mut t = duel((&[], &["Drain Power"]), (&["Horizon Stone"], &[]));
    t.cast_and_resolve(A, "Drain Power", &[YOU]);
    assert_eq!(t.game.player(B).mana.0, [0, 0, 0, 0, 0, 40]);
    assert_eq!(t.game.player(A).mana.0, [0; 6]);
}

/// The same for the Hippo.
#[test]
#[ignore = "engine: mana that only becomes colourless counts as lost for the Hippo"]
fn a_hippo_and_mana_that_is_not_lost() {
    let mut t = duel((&["Pygmy Hippo"], &[]), (&["Horizon Stone"], &[]));
    t.attack(&["Pygmy Hippo"]);
    t.until(|t| t.asked() == "may");
    t.yes();
    t.until(|t| t.game.step() == Step::PostcombatMain);
    t.resolve_all();
    assert_eq!(t.game.player(A).mana.total(), 0);
    assert_eq!(t.life(B), 20);
}

/// The mana ability is the one of who activates it: "you" is that player, and
/// a trigger of the land or of an Aura still belongs to its controller.
#[test]
#[ignore = "card: Wild Growth gives the mana to who taps the land, not to its controller"]
fn piracy_and_strange_lands() {
    let lands = ["Ancient Tomb", "City of Brass", "Forest"];
    let mut t = setup_and((&["Manabarbs"], &["Piracy", "Wild Growth"]), (&[], &[]), &lands)
        .field(B, &lands)
        .start();
    let forest = Target::Object(land_of(&t, B, "Forest"));
    t.cast_and_resolve(A, "Wild Growth", &[forest]);
    t.cast_and_resolve(A, "Piracy", &[]);
    assert_eq!((t.life(A), t.life(B)), (17, 20));
    let tomb = t.on_field("Ancient Tomb");
    tap_for(&mut t, tomb);
    t.resolve_all();
    // Two from the Tomb, and Manabarbs is about who taps it.
    assert_eq!((t.life(A), t.life(B)), (14, 20));
    let city = t.on_field("City of Brass");
    tap_for(&mut t, city);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (13, 19));
    tap_for(&mut t, forest.object().unwrap());
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (12, 19));
    assert_eq!(t.game.player(B).mana.0, [0, 0, 0, 0, 1, 0]);
}

/// Nobody can sacrifice what they don't control (rule 701.21a), so only the
/// other ability of the Vein is left.
#[test]
#[ignore = "engine: a player can sacrifice a land of another player for its mana ability"]
fn pirates_sacrifice_nothing() {
    let vein = "Crystal Vein";
    let mut t = setup_and((&[], &["Piracy"]), (&[], &[]), &[vein])
        .field(B, &[vein])
        .start();
    t.cast_and_resolve(A, "Piracy", &[]);
    let vein = t.on_field(vein);
    let all = t.options().iter().filter_map(|c| match c {
        Choice::TapForMana { object, mana, .. } if *object == vein => Some(mana.0),
        Choice::Activate { object, .. } if *object == vein => Some([0; 6]),
        _ => None,
    });
    assert_eq!(all.collect::<Vec<_>>(), [[0, 0, 0, 0, 0, 1]]);
}

/// The mana only pays for spells.
#[test]
fn what_pirates_pay_for() {
    let rest = ["Island", "Island", "Aladdin's Ring", "Pyrohemia"];
    let mut t = setup_and((&[], &["Piracy", "Hill Giant"]), (&[], &[]), &rest)
        .field(A, &rest)
        .start();
    t.cast_and_resolve(A, "Piracy", &[]);
    for _ in 0..8 {
        let id = land_of(&t, B, "Mountain");
        tap_for(&mut t, id);
    }
    assert!(t.activations("Aladdin's Ring").is_empty() && t.activations("Pyrohemia").is_empty());
    t.cast_and_resolve(A, "Hill Giant", &[]);
    assert!(t.lives("Hill Giant"));
    // And only lands of others that aren't tapped.
    let id = t
        .all_on_field("Mountain")
        .into_iter()
        .find(|id| t.game.object(*id).unwrap().tapped);
    assert!(!taps(&t, id.unwrap()));
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    let id = land_of(&t, B, "Swamp");
    assert!(!taps(&t, id));
}

// ---- Ice Cauldron ----

fn cauldron(t: &mut Table, lands: &[&str], card: Option<&str>) {
    for land in lands {
        let id = land_of(t, A, land);
        tap_for(t, id);
    }
    let c = t.activations("Ice Cauldron")[0].clone();
    t.submit(c);
    t.submit(Choice::Number(lands.len() as u32));
    t.whatever();
    t.resolve();
    match card {
        Some(card) => {
            t.yes();
            if !t.has_priority() {
                choose(t, card);
            }
        }
        None => t.no(),
    }
    t.whatever();
}

/// Two cards, and the mana is for the one that went there last. Any of them
/// can be cast, also when the Cauldron is gone.
#[test]
fn two_cards_in_the_cauldron() {
    let mut t = duel(
        (
            &["Ice Cauldron"],
            &["Hill Giant", "Kird Ape", "Divination", "Lightning Bolt"],
        ),
        (&[], &["Shatter"]),
    );
    cauldron(&mut t, &["Mountain"], Some("Hill Giant"));
    t.go_to_turn(3, Step::PrecombatMain);
    let id = t.on_field("Ice Cauldron");
    tap_for(&mut t, id);
    t.go_to_turn(5, Step::PrecombatMain);
    assert_eq!(counters(&t, "Ice Cauldron", "charge"), 0);
    cauldron(&mut t, &["Mountain", "Island"], Some("Divination"));
    t.go_to_turn(6, Step::PrecombatMain);
    t.give_priority(A);
    // A sorcery and a creature still need the right time.
    assert!(!open(&t, "Hill Giant") && !open(&t, "Divination"));
    t.go_to_turn(7, Step::PrecombatMain);
    tap_for(&mut t, id);
    assert_eq!(t.game.player(A).mana.0, [0, 1, 0, 1, 0, 0]);
    let mut u = t.clone();
    let before = tapped(&u, A);
    cast_from_anywhere(&mut u, "Hill Giant");
    u.whatever();
    assert_eq!(tapped(&u, A) - before, 4);
    let before = tapped(&t, A);
    cast_from_anywhere(&mut t, "Divination");
    t.whatever();
    t.resolve_all();
    assert_eq!(tapped(&t, A) - before, 1);
    let pot = t.target("Ice Cauldron");
    t.cast_and_resolve(B, "Shatter", &[pot]);
    assert!(open(&t, "Hill Giant"));
}

/// Without a card it still keeps the mana, but there is nothing to spend it on
/// (or only on the card from before).
#[test]
fn an_empty_cauldron() {
    let mut t = duel((&["Ice Cauldron"], &["Shock", "Shock"]), (&[], &[]));
    cauldron(&mut t, &["Mountain"], None);
    assert_eq!(counters(&t, "Ice Cauldron", "charge"), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    let id = t.on_field("Ice Cauldron");
    tap_for(&mut t, id);
    assert_eq!(t.game.player(A).mana.0[3], 1);
    let before = tapped(&t, A);
    t.cast(A, "Shock", &[YOU]);
    assert_eq!(tapped(&t, A) - before, 1);
}

/// A kicker is a cost of that spell, so the mana can pay for it.
#[test]
fn a_kicked_spell_from_the_cauldron() {
    let mut t = setup((&["Ice Cauldron"], &["Burst Lightning"]), (&[], &[]))
        .field(
            A,
            &[
                "Ice Cauldron",
                "Mountain",
                "Mountain",
                "Mountain",
                "Mountain",
                "Mountain",
            ],
        )
        .start();
    cauldron(
        &mut t,
        &["Mountain", "Mountain", "Mountain", "Mountain", "Mountain"],
        Some("Burst Lightning"),
    );
    t.go_to_turn(3, Step::PrecombatMain);
    let id = t.on_field("Ice Cauldron");
    tap_for(&mut t, id);
    cast_from_anywhere(&mut t, "Burst Lightning");
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => Choice::Target(YOU),
            "pay_mana" => Choice::AutoPay,
            _ => t
                .options()
                .iter()
                .find(|c| !matches!(c, Choice::No | Choice::Done))
                .unwrap()
                .clone(),
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!((t.life(B), tapped(&t, A)), (16, 0));
}
