//! The cards of `much_played` once more, where their rulings say something
//! about other rules.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn offered(t: &Table) -> Vec<String> {
    t.options().iter().map(|c| t.game.describe(c)).collect()
}

/// Casts it with this X and these targets.
fn cast_x(t: &mut Table, p: PlayerId, name: &str, x: u32, targets: &[Target]) {
    let id = t.in_hand(p, name);
    t.submit(Choice::Cast(id));
    settle(t, x, targets);
}

fn settle(t: &mut Table, x: u32, targets: &[Target]) {
    let mut targets = targets.iter();
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_x" => Choice::Number(x),
            "choose_target" => targets.next().map_or(Choice::Done, |t| Choice::Target(*t)),
            "pay_mana" => Choice::AutoPay,
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
}

fn of(t: &Table, p: PlayerId, name: &str) -> Target {
    let mut all = t.all_on_field(name).into_iter();
    Target::Object(all.find(|id| t.game.controller(*id) == Some(p)).expect(name))
}

fn taps(t: &Table, name: &str) -> bool {
    let of = |c: &Choice| matches!(c, Choice::TapForMana { object, .. } if t.game.name(*object) == name);
    t.options().iter().any(of)
}

/// The copy can have a new target.
#[test]
fn echoes_of_eternity_and_targets() {
    let mut t = duel(
        (&["Echoes of Eternity", "Wastes"], &["Spatial Contortion"]),
        (&["Hill Giant", "Gray Ogre"], &[]),
    );
    let giant = t.target("Hill Giant");
    t.cast(A, "Spatial Contortion", &[giant]);
    t.resolve();
    while !t.has_priority() {
        if t.options().contains(&Choice::Yes) {
            t.yes();
        } else {
            choose(&mut t, "Gray Ogre");
        }
    }
    t.resolve_all();
    assert!(!t.lives("Hill Giant") && !t.lives("Gray Ogre"));
}

/// Each makes the other trigger once more: four copies.
#[test]
fn two_echoes_of_eternity() {
    let mut t = duel(
        (&["Echoes of Eternity", "Echoes of Eternity"], &["Ornithopter"]),
        (&[], &[]),
    );
    t.cast(A, "Ornithopter", &[]);
    while !t.has_priority() {
        t.whatever();
    }
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Ornithopter"), 5);
}

/// "Under its owner's control", whoever turns it over.
#[test]
fn stolen_praetors() {
    let mut t = setup(
        (
            &[],
            &[
                "Act of Treason",
                "Hill Giant",
                "Hill Giant",
                "Hill Giant",
                "Hill Giant",
                "Hill Giant",
                "Hill Giant",
                "Hill Giant",
            ],
        ),
        (&["Jin-Gitaxias"], &[]),
    )
    .start();
    let jin = t.target("Jin-Gitaxias");
    t.cast(A, "Act of Treason", &[jin]);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Jin-Gitaxias"), 1);
    t.activate(A, "Jin-Gitaxias", &[]);
    t.resolve();
    assert_eq!(mine(&t, B, "The Great Synthesis"), 1);
    assert_eq!(t.asked_player(), A);
}

/// All of it is cast before the Saga leaves, and then it is a creature again.
#[test]
fn the_end_of_the_great_synthesis() {
    let mut t = setup(
        (&["Jin-Gitaxias", "Grizzly Bears"], &["Hill Giant"; 7]),
        (&["Gray Ogre"], &[]),
    )
    .library_size(A, 40)
    .start();
    t.activate(A, "Jin-Gitaxias", &[]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), 14);
    t.go_to_turn(3, Step::PrecombatMain);
    t.resolve_all();
    assert!(!t.lives("Grizzly Bears") && !t.lives("Gray Ogre"));
    t.go_to_turn(5, Step::PrecombatMain);
    t.resolve();
    for _ in 0..2 {
        let one = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::Cast(o) if t.game.name(*o) == "Hill Giant"));
        let one = one.unwrap_or_else(|| panic!("{} {:?}", t.asked(), offered(&t))).clone();
        t.submit(one);
    }
    while !t.has_priority() {
        t.submit(if t.options().contains(&Choice::Done) {
            Choice::Done
        } else {
            Choice::No
        });
    }
    assert!(t.lives("Jin-Gitaxias") && !t.lives("The Great Synthesis"));
    assert_eq!(t.game.stack().len(), 2);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Hill Giant"), 2);
}

/// Each time by two less, but never by the last mana.
#[test]
fn two_biomancers_familiars() {
    let abilities = |n: usize| {
        let all = [
            "Growth-Chamber Guardian",
            "Biomancer's Familiar",
            "Biomancer's Familiar",
        ];
        let t = real(&["Growth-Chamber Guardian", "Biomancer's Familiar"])
            .field(A, &[&all[..=n], &["Forest"]].concat())
            .start();
        !t.activations("Growth-Chamber Guardian").is_empty()
    };
    assert_eq!([0, 1, 2].map(abilities), [false, true, true]);
}

/// The mana value with X, and only what was cast.
#[test]
fn call_forth_the_tempest_and_x() {
    for (x, dies) in [(1, false), (2, true)] {
        let mut t = duel(
            (&[], &["Call Forth the Tempest", "Blaze"]),
            (&["Grizzly Bears", "Yargle, Glutton of Urborg"], &[]),
        );
        cast_x(&mut t, A, "Blaze", x, &[Target::Player(B)]);
        t.resolve_all();
        t.go_to_turn(1, Step::PostcombatMain);
        t.cast(A, "Call Forth the Tempest", &[]);
        finish(&mut t, true);
        assert!(!t.lives("Grizzly Bears"));
        assert_eq!(!t.lives("Yargle, Glutton of Urborg"), dies, "{x}");
    }
}

/// Auras that go at the same time count, and so does what happens to the
/// Spirit itself. An opponent's Aura doesn't.
fn eidolon(what: &str) -> usize {
    let mut t = duel(
        (
            &["Hateful Eidolon", "Grizzly Bears"],
            &["Holy Strength", "Holy Strength", "Holy Strength", what],
        ),
        (&["Hill Giant"], &["Holy Strength"]),
    );
    let (eidolon, bears) = (t.target("Hateful Eidolon"), t.target("Grizzly Bears"));
    t.cast_and_resolve(A, "Holy Strength", &[eidolon]);
    t.cast_and_resolve(A, "Holy Strength", &[bears]);
    t.cast_and_resolve(A, "Holy Strength", &[bears]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Holy Strength", &[bears]);
    t.go_to_turn(3, Step::PrecombatMain);
    let hand = t.hand_size(A);
    t.cast_and_resolve(A, what, &[]);
    finish(&mut t, true);
    assert!(!t.lives("Hateful Eidolon") && !t.lives("Holy Strength"));
    t.hand_size(A) + 1 - hand
}

#[test]
fn hateful_eidolon_that_dies_too() {
    assert_eq!(eidolon("Day of Judgment"), 3);
}

#[test]
#[ignore = "engine: an Aura that leaves together with the creature was not attached to it"]
fn hateful_eidolon_and_auras_that_go_at_the_same_time() {
    assert_eq!(eidolon("Akroma's Vengeance"), 3);
}

/// Only the last type counts.
#[test]
fn jeweled_amulet_once_more() {
    let mut t = real(&["Jeweled Amulet", "Wastes", "Forest", "Mountain"])
        .field(A, &["Jeweled Amulet", "Forest", "Mountain", "Wastes"])
        .start();
    let tap = |t: &mut Table, name: &str| {
        let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if t.game.name(*object) == name);
        let one = t.options().iter().find(of).unwrap_or_else(|| panic!("{name}")).clone();
        t.submit(one);
    };
    let kinds = [
        ("Wastes", ManaType::C),
        ("Mountain", ManaType::R),
        ("Wastes", ManaType::C),
        ("Forest", ManaType::G),
    ];
    for (n, (land, kind)) in kinds.into_iter().enumerate() {
        t.go_to_turn(4 * n as u32 + 1, Step::PrecombatMain);
        tap(&mut t, land);
        t.activate(A, "Jeweled Amulet", &[]);
        t.resolve_all();
        t.go_to_turn(4 * n as u32 + 3, Step::PrecombatMain);
        tap(&mut t, "Jeweled Amulet");
        assert_eq!(t.game.player(A).mana.0[kind as usize], 1, "{land}");
        assert_eq!(t.game.player(A).mana.0.iter().sum::<u32>(), 1, "{land}");
    }
}

/// A charge counter from elsewhere, and no type was noted yet.
#[test]
fn a_charge_without_a_note() {
    let mut t = duel((&["Jeweled Amulet", "Energy Chamber"], &[]), (&[], &[]));
    t.go_to_turn(3, Step::PrecombatMain);
    finish(&mut t, true);
    assert_eq!(counters(&t, "Jeweled Amulet", "charge"), 1);
    assert!(t.activations("Jeweled Amulet").is_empty());
    if taps(&t, "Jeweled Amulet") {
        let of =
            |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if t.game.name(*object) == "Jeweled Amulet");
        let one = t.options().iter().find(of).unwrap().clone();
        t.submit(one);
        assert_eq!(t.game.player(A).mana.0.iter().sum::<u32>(), 0);
    }
}

/// What was meant for a target that is gone is lost, and life gained later
/// changes nothing.
#[test]
fn lathiel_and_targets_that_leave() {
    let mut t = duel(
        (
            &["Lathiel, the Bounteous Dawn", "Grizzly Bears", "Hill Giant"],
            &["Angel's Mercy", "Angel's Mercy"],
        ),
        (&[], &["Murder"]),
    );
    t.cast_and_resolve(A, "Angel's Mercy", &[]);
    t.until(|t| t.asked() == "choose_target");
    choose(&mut t, "Grizzly Bears");
    choose(&mut t, "Hill Giant");
    t.submit(Choice::Number(4));
    t.submit(Choice::Number(3));
    t.cast(A, "Angel's Mercy", &[]);
    t.resolve();
    let giant = t.target("Hill Giant");
    t.cast(B, "Murder", &[giant]);
    t.resolve_all();
    assert_eq!(t.pt("Grizzly Bears"), (6, 6));
}

fn is(t: &Table, id: ObjectId, name: &str) -> bool {
    t.game.name(id) == name
}

/// The names of what can be chosen now.
fn choices(t: &Table) -> Vec<String> {
    let name = |c: &Choice| match c {
        Choice::Object(o) | Choice::Target(Target::Object(o)) => Some(t.game.name(*o).to_string()),
        _ => None,
    };
    let mut all: Vec<String> = t.options().iter().filter_map(name).collect();
    all.sort();
    all.dedup();
    all
}

/// Whether this can be a target, without casting it for good.
fn aims_at(t: &mut Table, p: PlayerId, name: &str, what: Target) -> bool {
    t.give_priority(p);
    if !t.castable(name) {
        return false;
    }
    let id = t.in_hand(p, name);
    let mut game = t.game.clone();
    game.submit(&Choice::Cast(id)).unwrap();
    game.decision()
        .is_some_and(|d| d.options.contains(&Choice::Target(what)))
}

/// What is discarded as a cost can't go to the library.
#[test]
fn library_of_leng_and_costs() {
    let mut t = duel(
        (&["Library of Leng"], &["Cathartic Reunion", "Hill Giant", "Hill Giant"]),
        (&["Megrim"], &[]),
    );
    t.cast(A, "Cathartic Reunion", &[]);
    while !t.has_priority() {
        t.whatever();
    }
    assert_eq!(t.game.player(A).graveyard.len(), 2);
}

/// It is a discard all the same, and what was discarded at random can be
/// looked at before.
#[test]
fn library_of_leng_and_hymn_to_tourach() {
    let mut t = duel(
        (&["Library of Leng"], &["Hill Giant", "Craw Wurm"]),
        (&["Megrim"], &["Hymn to Tourach"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Hymn to Tourach", &[Target::Player(A)]);
    t.resolve();
    assert_eq!(t.asked_player(), A);
    assert_eq!(choices(&t), ["Craw Wurm", "Hill Giant"]);
    choose(&mut t, "Hill Giant");
    choose(&mut t, "Craw Wurm");
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    assert_eq!(
        (t.game.player(A).graveyard.len(), t.hand_size(A), t.life(A)),
        (0, 0, 16)
    );
    let top = *t.game.player(A).library.last().unwrap();
    assert!(is(&t, top, "Craw Wurm"));
}

/// Either of them can be taken, never both.
#[test]
fn library_of_leng_and_madness() {
    for keeps in [true, false] {
        let mut t = duel(
            (
                &["Library of Leng"],
                &["Faithless Looting", "Fiery Temper", "Hill Giant"],
            ),
            (&[], &[]),
        );
        t.cast(A, "Faithless Looting", &[]);
        t.resolve();
        choose(&mut t, "Fiery Temper");
        choose(&mut t, "Hill Giant");
        while !t.has_priority() {
            match choices(&t).contains(&"Fiery Temper".into()) && keeps {
                true => choose(&mut t, "Fiery Temper"),
                _ if t.options().contains(&Choice::Done) => t.submit(Choice::Done),
                _ => t.whatever(),
            }
        }
        let top = *t.game.player(A).library.last().unwrap();
        assert_eq!(is(&t, top, "Fiery Temper"), keeps);
        assert_eq!(t.in_exile("Fiery Temper"), !keeps);
    }
}

/// At the end of the turn no effect makes anybody discard. Which of the two
/// about the size of the hand came later decides.
#[test]
fn library_of_leng_at_the_end_of_the_turn() {
    for (field, left) in [
        (["Library of Leng", "Null Profusion"], 2),
        (["Null Profusion", "Library of Leng"], 5),
    ] {
        let mut t = setup((&field, &["Hill Giant"; 5]), (&[], &[])).start();
        t.to(Step::End);
        while t.game.turn() == 1 {
            if t.has_priority() {
                t.pass();
            } else {
                t.whatever();
            }
        }
        assert_eq!(t.hand_size(A), left);
        assert_eq!(t.game.player(A).graveyard.len(), 5 - left);
    }
}

/// Its power as the creature enters, tokens too, and nothing that comes with
/// it at the same time.
#[test]
#[ignore = "engine: 'its power' is that of the creature that enters"]
fn master_biomancer_and_others() {
    let mut t = duel(
        (
            &["Master Biomancer"],
            &["Giant Growth", "Raise the Alarm", "Hill Giant", "Cloudshift"],
        ),
        (&[], &[]),
    );
    let biomancer = t.target("Master Biomancer");
    t.cast_and_resolve(A, "Giant Growth", &[biomancer]);
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    let soldier = t.all_on_field("Soldier")[0];
    let size = |t: &Table, id: ObjectId| {
        let c = t.game.characteristics(id).unwrap();
        (c.power.unwrap(), c.toughness.unwrap())
    };
    assert_eq!(size(&t, soldier), (6, 6));
    assert!(t.game.characteristics(soldier).unwrap().subtypes.contains("Mutant"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Hill Giant", &[]);
    assert_eq!(t.pt("Hill Giant"), (5, 5));
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Cloudshift", &[biomancer]);
    assert_eq!((t.pt("Master Biomancer"), t.pt("Hill Giant")), ((2, 4), (5, 5)));
    assert_eq!(t.target("Hill Giant"), giant);
}

#[test]
fn master_biomancer_comes_with_others() {
    let mut t = setup_and(
        (&[], &["Living Death"]),
        (&[], &[]),
        &["Master Biomancer", "Hill Giant"],
    );
    t.seat(A).graveyard = vec!["Master Biomancer".into(), "Hill Giant".into()];
    let mut t = t.start();
    t.cast_and_resolve(A, "Living Death", &[]);
    assert!(t.lives("Master Biomancer"));
    assert_eq!(t.pt("Hill Giant"), (3, 3));
    assert!(!t.now("Hill Giant").subtypes.contains("Mutant"));
}

/// Every land is an artifact then, and an artifact without a mana value is a
/// creature with no toughness.
#[test]
fn mycosynth_lattice_and_march_of_the_machines() {
    let t = duel(
        (&["Mycosynth Lattice", "March of the Machines", "Propaganda"], &[]),
        (&[], &[]),
    );
    assert_eq!((mine(&t, A, "Forest"), mine(&t, B, "Forest")), (0, 0));
    assert_eq!((t.pt("Mycosynth Lattice"), t.pt("Propaganda")), ((6, 6), (3, 3)));
}

/// Lands can't be tapped for mana, because that is an activated ability.
#[test]
fn mycosynth_lattice_and_null_rod() {
    let t = duel((&["Mycosynth Lattice", "Null Rod"], &[]), (&[], &[]));
    assert!(!taps(&t, "Forest"));
}

/// Colorless is no color.
#[test]
fn mycosynth_lattice_and_colorless_costs() {
    let t = duel((&["Mycosynth Lattice"], &["Spatial Contortion", "Shock"]), (&[], &[]));
    assert!(t.castable("Shock") && !t.castable("Spatial Contortion"));
}

/// Which came last decides: nothing has a color, or everything has one.
#[test]
fn mycosynth_lattice_and_painters_servant() {
    for lattice_first in [true, false] {
        let (there, comes) = if lattice_first {
            ("Mycosynth Lattice", "Painter's Servant")
        } else {
            ("Painter's Servant", "Mycosynth Lattice")
        };
        let mut t = duel((&["Hill Giant"], &[there, comes, "Shock"]), (&[], &[]));
        for name in [there, comes] {
            t.cast(A, name, &[]);
            t.resolve();
            while !t.has_priority() {
                t.submit(Choice::Color(Color::U));
            }
            t.go_to_turn(t.game.turn() + 2, Step::PrecombatMain);
        }
        let shock = t.in_hand(A, "Shock");
        let giant = t.on_field("Hill Giant");
        for id in [shock, giant] {
            let colors = &t.game.characteristics(id).unwrap().colors;
            let all: Vec<Color> = colors.iter().copied().collect();
            assert_eq!(all, if lattice_first { vec![Color::U] } else { vec![] });
        }
    }
}

/// Counters the spell or destroys the permanent.
fn blast(t: &mut Table, p: PlayerId, counters: bool, what: Target) {
    t.give_priority(p);
    let id = t.in_hand(p, "Red Elemental Blast");
    t.submit(Choice::Cast(id));
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_mode" if counters => t.options()[0].clone(),
            "choose_mode" => t.options().last().unwrap().clone(),
            "choose_target" => Choice::Target(what),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
}

/// A land and any spell are blue, until something else says what color it is.
#[test]
fn painters_servant_and_blue() {
    let mut t = duel(
        (&[], &["Painter's Servant", "Red Elemental Blast", "Hill Giant"]),
        (&["Grizzly Bears"], &["Red Elemental Blast", "Cerulean Wisps"]),
    );
    t.cast(A, "Painter's Servant", &[]);
    t.resolve();
    t.submit(Choice::Color(Color::U));
    let forest = of(&t, B, "Forest");
    blast(&mut t, A, false, forest);
    t.resolve_all();
    assert_eq!(mine(&t, B, "Forest"), 7);
    t.cast(A, "Hill Giant", &[]);
    let giant = Target::Object(t.game.stack().last().unwrap().id);
    blast(&mut t, B, true, giant);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Hill Giant"));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(B, "Cerulean Wisps", &[bears]);
    assert!(t.now("Grizzly Bears").colors.iter().eq([&Color::U]));
}

/// Anybody can aim at the creatures of its controller's opponents, but not at
/// those of its controller. Without it the target is no longer legal.
#[test]
fn nowhere_to_run_for_three() {
    let mut t = setup(
        (&["Nowhere to Run", "Gladecover Scout"], &[]),
        (&["Gladecover Scout"], &["Shock", "Naturalize"]),
    )
    .players(3)
    .hand(C, &["Shock"])
    .start();
    let (own, theirs) = (of(&t, A, "Gladecover Scout"), of(&t, B, "Gladecover Scout"));
    assert!(!aims_at(&mut t, B, "Shock", own) && !aims_at(&mut t, C, "Shock", own));
    assert!(aims_at(&mut t, C, "Shock", theirs));
    t.cast(C, "Shock", &[theirs]);
    let nowhere = t.target("Nowhere to Run");
    t.cast(B, "Naturalize", &[nowhere]);
    t.resolve_all();
    assert!(!t.lives("Nowhere to Run"));
    assert_eq!(mine(&t, B, "Gladecover Scout"), 1);
}

/// Two cards are there, and five counters for each of the other three.
#[test]
fn ormos_and_the_last_cards() {
    let mut t = setup(
        (&["Ormos, Archive Keeper"], &["Shock", "Hill Giant", "Craw Wurm"]),
        (&[], &[]),
    )
    .library_size(A, 2)
    .start();
    t.activate(A, "Ormos, Archive Keeper", &[]);
    finish(&mut t, true);
    assert_eq!((t.hand_size(A), t.pt("Ormos, Archive Keeper")), (2, (20, 20)));
    assert_eq!(t.life(A), 20);
}

/// The creature of A attacks B, and B sends it on to C. It can't go back to
/// A, and only C can block then.
fn sent_on(attacker: &str) -> Table {
    let mut t = setup_and(
        (&[attacker], &[]),
        (&["Grizzly Bears"], &["Portal Mage"]),
        &["Hill Giant"],
    )
    .players(3)
    .field(C, &["Hill Giant", "Forest", "Forest"])
    .start();
    t.go_to_attackers();
    t.attack_what(Target::Player(B), &[attacker]);
    t.cast(B, "Portal Mage", &[]);
    t.resolve();
    choose(&mut t, attacker);
    t.resolve();
    t.yes();
    let to = |c: &Choice| match c {
        Choice::Attack { defender, .. } => Some(*defender),
        _ => None,
    };
    if !t.has_priority() {
        let all: Vec<Target> = t.options().iter().filter_map(to).collect();
        assert_eq!(all, [B, C].map(Target::Player));
        t.submit(t.options()[1].clone());
    }
    t
}

#[test]
fn portal_mage_and_who_can_block() {
    let mut t = sent_on("Craw Wurm");
    t.go_to_blockers();
    assert_eq!(t.asked_player(), C);
    assert!(t.options().iter().any(|c| matches!(c, Choice::Block { .. })));
    t.submit(Choice::Done);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.life(C)), (20, 14));
}

/// The defending player is the one that it attacks as the ability resolves.
#[test]
#[ignore = "engine: the player that it attacked first sacrifices"]
fn portal_mage_and_the_defending_player() {
    let mut t = sent_on("Ulamog's Crusher");
    t.resolve();
    assert_eq!(t.asked_player(), C);
}

/// Its own death counts, and so does a token that dies. Something that is
/// sacrificed triggers once, and so does what goes back to a hand.
#[test]
fn the_masamune_and_what_happens_at_a_death() {
    let equipped = |bearer: &str, others: &[&str], hand: &[&str]| {
        let mut t = setup_and(
            (&[&["The Masamune", bearer], others].concat(), hand),
            (&[], &[]),
            &["Doomed Traveler"],
        )
        .start();
        let it = t.target(bearer);
        t.activate(A, "The Masamune", &[it]);
        t.resolve_all();
        t
    };
    let mut t = equipped("Doomed Traveler", &[], &["Murder"]);
    let it = t.target("Doomed Traveler");
    t.cast_and_resolve(A, "Murder", &[it]);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Spirit"), 2);

    let mut t = equipped("Mayhem Devil", &["Sakura-Tribe Elder"], &[]);
    let act = t.activations("Sakura-Tribe Elder")[0].clone();
    t.submit(act);
    while !t.has_priority() {
        t.submit(at(B));
    }
    assert_eq!(t.game.stack().len(), 2);

    for (spell, life) in [("Shock", 18), ("Unsummon", 19)] {
        let mut t = equipped("Nadier's Nightblade", &[], &["Raise the Alarm", spell]);
        t.cast_and_resolve(A, "Raise the Alarm", &[]);
        let soldier = Target::Object(t.all_on_field("Soldier")[0]);
        t.cast_and_resolve(A, spell, &[soldier]);
        t.resolve_all();
        assert_eq!(t.life(B), life, "{spell}");
    }
}

/// Only triggered abilities of its controller, and only tokens, are held off.
#[test]
fn the_master_multiplied_and_sacrifices() {
    let mut t = duel(
        (
            &["The Master, Multiplied", "Abyssal Gatekeeper"],
            &["Raise the Alarm", "Murder"],
        ),
        (&["Abyssal Gatekeeper", "Hill Giant"], &["Murder"]),
    );
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    let own = of(&t, A, "Abyssal Gatekeeper");
    t.cast(A, "Murder", &[own]);
    t.resolve();
    t.resolve();
    while !t.has_priority() {
        if t.asked_player() == A {
            assert_eq!(choices(&t), ["The Master, Multiplied"]);
        }
        t.whatever();
    }
    assert!(!t.lives("The Master, Multiplied"));
    assert_eq!(mine(&t, A, "Soldier"), 2);
}

#[test]
fn the_master_multiplied_and_nothing_else() {
    let mut t = duel(
        (
            &["The Master, Multiplied", "Abyssal Gatekeeper"],
            &["Raise the Alarm", "Murder", "Murder"],
        ),
        (&["Abyssal Gatekeeper"], &["Murder"]),
    );
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    let theirs = of(&t, B, "Abyssal Gatekeeper");
    t.cast(B, "Murder", &[theirs]);
    t.resolve();
    t.resolve();
    assert_eq!(t.asked_player(), A);
    assert_eq!(choices(&t), ["Abyssal Gatekeeper", "Soldier", "The Master, Multiplied"]);
    choose(&mut t, "Soldier");
    assert_eq!(mine(&t, A, "Soldier"), 1);
}

/// The token stays, because it is an ability of its own controller that
/// would have it sacrificed.
#[test]
#[ignore = "engine: an ability that was set up to trigger later still can"]
fn the_master_multiplied_and_kiki_jiki() {
    for (master, left) in [(true, 2), (false, 1)] {
        let field: &[&str] = match master {
            true => &["Kiki-Jiki, Mirror Breaker", "Hill Giant", "The Master, Multiplied"],
            false => &["Kiki-Jiki, Mirror Breaker", "Hill Giant", "Gray Ogre"],
        };
        let mut t = setup((field, &[]), (&[], &[])).start();
        let giant = t.target("Hill Giant");
        t.activate(A, "Kiki-Jiki, Mirror Breaker", &[giant]);
        t.resolve_all();
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!(mine(&t, A, "Hill Giant"), left);
    }
}

/// The copy comes even if the spell is countered before, and it is the same X.
#[test]
fn unbound_flourishing_and_a_countered_spell() {
    let mut t = duel((&["Unbound Flourishing"], &["Blaze"]), (&[], &["Counterspell"]));
    cast_x(&mut t, A, "Blaze", 3, &[Target::Player(B)]);
    let blaze = t.game.stack().iter().find(|i| t.game.name(i.id) == "Blaze").unwrap().id;
    t.cast(B, "Counterspell", &[Target::Object(blaze)]);
    t.resolve();
    assert!(t.in_graveyard(A, "Blaze"));
    finish(&mut t, false);
    assert_eq!(t.life(B), 17);
}

/// Two of them make it four times as much. What triggers as it is cast sees
/// what X is as it resolves.
#[test]
fn unbound_flourishing_and_permanents() {
    let mut t = setup(
        (
            &["Unbound Flourishing", "Unbound Flourishing"],
            &["Walking Ballista", "Hydroid Krasis"],
        ),
        (&[], &[]),
    )
    .library_size(A, 30)
    .start();
    cast_x(&mut t, A, "Walking Ballista", 1, &[]);
    t.resolve_all();
    assert_eq!(counters(&t, "Walking Ballista", "+1/+1"), 4);
    t.go_to_turn(3, Step::PrecombatMain);
    let hand = t.hand_size(A);
    cast_x(&mut t, A, "Hydroid Krasis", 2, &[]);
    finish(&mut t, true);
    assert_eq!(t.pt("Hydroid Krasis"), (8, 8));
    let (life, cards) = (t.life(A) - 20, t.hand_size(A) + 1 - hand);
    assert!([1, 2, 4].contains(&life) && cards == life as usize, "{life} {cards}");
}

/// -X is no {X}.
#[test]
fn unbound_flourishing_and_loyalty() {
    let mut t = duel(
        (&["Unbound Flourishing", "Ugin, the Spirit Dragon"], &[]),
        (&["Hill Giant"], &[]),
    );
    let act = t.activations("Ugin, the Spirit Dragon")[1].clone();
    t.submit(act);
    settle(&mut t, 4, &[]);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert!(!t.lives("Hill Giant"));
}

/// It comes under an opponent's control, because what it copies does.
#[test]
fn a_clone_of_xantcha() {
    let mut t = setup((&["Xantcha, Sleeper Agent"], &["Clone"]), (&[], &[]))
        .players(3)
        .start();
    t.cast(A, "Clone", &[]);
    t.resolve();
    while !t.has_priority() {
        if choices(&t).contains(&"Xantcha, Sleeper Agent".into()) {
            choose(&mut t, "Xantcha, Sleeper Agent");
        } else if t.options().contains(&Choice::Player(C)) {
            t.submit(Choice::Player(C));
        } else {
            t.whatever();
        }
    }
    assert!(mine(&t, C, "Xantcha, Sleeper Agent") >= 1);
    assert_eq!(mine(&t, B, "Xantcha, Sleeper Agent"), 0);
}

/// All of them go to one creature that each of them can be attached to. If
/// there is none, they stay where they are, and the Aura is lost.
#[test]
#[ignore = "card: a creature can be chosen that the Aura can't enchant"]
fn fumble_and_protection() {
    for bears in [true, false] {
        let field: &[&str] = if bears {
            &["Black Knight", "Grizzly Bears"]
        } else {
            &["Black Knight"]
        };
        let mut t = duel(
            (field, &["Fumble"]),
            (&["Hill Giant", "Bonesplitter"], &["Holy Strength"]),
        );
        t.go_to_turn(2, Step::PrecombatMain);
        let giant = t.target("Hill Giant");
        t.cast_and_resolve(B, "Holy Strength", &[giant]);
        t.activate(B, "Bonesplitter", &[giant]);
        t.resolve_all();
        t.cast(A, "Fumble", &[giant]);
        t.resolve();
        if !t.has_priority() && bears {
            assert_eq!(choices(&t), ["Grizzly Bears"]);
            choose(&mut t, "Grizzly Bears");
        }
        while !t.has_priority() {
            t.whatever();
        }
        assert_eq!(mine(&t, A, "Bonesplitter"), 1);
        if bears {
            assert_eq!((t.pt("Grizzly Bears"), mine(&t, A, "Holy Strength")), ((5, 4), 1));
        } else {
            assert!(t.in_graveyard(B, "Holy Strength"));
            assert_eq!(t.object("Bonesplitter").attached_to, None);
        }
    }
}

/// What defines its size counts in exile, for its owner.
#[test]
fn duplicant_and_a_size_that_is_counted() {
    let mut t = duel(
        (&["Hill Giant"], &["Duplicant", "Holy Strength"]),
        (
            &["Crusader of Odric", "Grizzly Bears", "Gray Ogre"],
            &["Raise the Alarm"],
        ),
    );
    t.cast(A, "Duplicant", &[]);
    t.resolve();
    choose(&mut t, "Crusader of Odric");
    finish(&mut t, true);
    assert_eq!(t.pt("Duplicant"), (2, 2));
    t.cast_and_resolve(B, "Raise the Alarm", &[]);
    assert_eq!(t.pt("Duplicant"), (4, 4));
    t.go_to_turn(3, Step::PrecombatMain);
    let duplicant = t.target("Duplicant");
    t.cast_and_resolve(A, "Holy Strength", &[duplicant]);
    assert_eq!(t.pt("Duplicant"), (5, 6));
}

/// Without its mana cost, but not without the tax.
#[test]
#[ignore = "engine: no commander tax is asked for"]
fn geode_golem_and_the_tax() {
    let mut t = setup_and(
        (&["Geode Golem"], &["Murder"]),
        (&[], &[]),
        &["Yargle, Glutton of Urborg"],
    )
    .commanders(A, &["Yargle, Glutton of Urborg"])
    .start();
    let tapped = |t: &Table| {
        let all = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
        let all = all.iter().flat_map(|n| t.all_on_field(n));
        all.filter(|id| t.game.controller(*id) == Some(A) && t.game.object(*id).unwrap().tapped)
            .count()
    };
    for (turn, tax) in [(1, 0), (3, 2)] {
        t.go_to_turn(turn, Step::BeginCombat);
        t.attack(&["Geode Golem"]);
        t.until(|t| t.life(B) < 20 - 5 * (turn as i32 / 2));
        let before = tapped(&t);
        while !t.has_priority() || !t.game.stack().is_empty() {
            if t.has_priority() {
                t.pass();
            } else {
                t.submit(t.options()[0].clone());
            }
        }
        assert!(t.lives("Yargle, Glutton of Urborg"));
        assert_eq!(tapped(&t) - before, tax);
        if turn == 1 {
            let yargle = t.target("Yargle, Glutton of Urborg");
            t.cast(A, "Murder", &[yargle]);
            finish(&mut t, true);
            assert!(t.in_command(A, "Yargle, Glutton of Urborg").is_some());
        }
    }
}

/// A commander that somebody else controls is still on the battlefield.
#[test]
fn stinging_study_and_a_stolen_commander() {
    let mut t = setup_and(
        (&[], &["Stinging Study"]),
        (&[], &["Control Magic"]),
        &["Derevi, Empyrial Tactician"],
    )
    .commanders(A, &["Derevi, Empyrial Tactician"])
    .library_size(A, 20)
    .start();
    t.cast_commander(A, "Derevi, Empyrial Tactician");
    finish(&mut t, true);
    t.go_to_turn(2, Step::PrecombatMain);
    let derevi = t.target("Derevi, Empyrial Tactician");
    t.cast_and_resolve(B, "Control Magic", &[derevi]);
    assert_eq!(mine(&t, B, "Derevi, Empyrial Tactician"), 1);
    let hand = t.hand_size(A);
    t.cast(A, "Stinging Study", &[]);
    finish(&mut t, true);
    assert_eq!((t.hand_size(A), t.life(A)), (hand - 1 + 3, 17));
}

/// An artifact creature can be cast as the artifact or as the creature, and
/// that is a choice, because then the other one is left.
#[test]
fn aminatous_augury_and_two_types() {
    let left = [0, 1].map(|way| {
        let mut t = setup_and(
            (&[], &["Aminatou's Augury"]),
            (&[], &[]),
            &["Ornithopter", "Sol Ring", "Grizzly Bears", "Shock"],
        )
        .on_top(A, &["Ornithopter", "Sol Ring", "Grizzly Bears", "Shock", "Forest"])
        .start();
        t.cast(A, "Aminatou's Augury", &[]);
        finish(&mut t, false);
        let of = |c: &&Choice| match c {
            Choice::Cast(o) | Choice::CastAs { object: o, .. } => is(&t, *o, "Ornithopter"),
            _ => false,
        };
        let ways: Vec<Choice> = t.options().iter().filter(of).cloned().collect();
        assert_eq!(ways.len(), 2);
        t.submit(ways[way].clone());
        while !t.has_priority() {
            t.whatever();
        }
        t.resolve_all();
        assert!(t.lives("Ornithopter") && open(&t, "Shock"));
        ["Sol Ring", "Grizzly Bears"].map(|n| open(&t, n))
    });
    assert!(left == [[true, false], [false, true]] || left == [[false, true], [true, false]]);
}

/// Only once it was cast is that all for the turn.
#[test]
fn planetarium_twice() {
    let mut t = setup_and(
        (&["Planetarium of Wan Shi Tong"], &["Opt", "Opt", "Opt"]),
        (&[], &[]),
        &["Hill Giant"],
    )
    .on_top(A, &["Hill Giant"; 8])
    .start();
    let mut there = vec![];
    for cast in [false, true, true] {
        t.cast(A, "Opt", &[]);
        t.resolve();
        t.submit(Choice::Done);
        while !t.has_priority() || !t.game.stack().is_empty() {
            match t.options().contains(&Choice::No) {
                _ if t.has_priority() => t.pass(),
                true if !cast => t.no(),
                _ => t.submit(t.options()[0].clone()),
            }
        }
        there.push(mine(&t, A, "Hill Giant"));
    }
    assert_eq!(there, [0, 1, 1]);
}

/// Back to the hand is not into the graveyard.
#[test]
fn emet_selch_and_remand() {
    let mut t = setup_and(
        (&["Emet-Selch of the Third Seat"], &["Shock"]),
        (&[], &["Remand"]),
        &["Divination"],
    );
    t.seat(A).graveyard = vec!["Divination".into()];
    let mut t = t.start();
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.resolve();
    choose(&mut t, "Divination");
    t.resolve();
    while !t.has_priority() {
        t.whatever();
    }
    let spell = Target::Object(t.game.stack().last().unwrap().id);
    t.cast(B, "Remand", &[spell]);
    t.resolve();
    assert!(t.holds(A, "Divination") && !t.in_exile("Divination"));
}

/// Once for all opponents who lose life at the same time.
#[test]
fn emet_selch_and_all_opponents() {
    let mut t = setup_and(
        (&["Emet-Selch of the Third Seat"], &["Syphon Soul"]),
        (&[], &[]),
        &["Divination"],
    )
    .players(3);
    t.seat(A).graveyard = vec!["Divination".into()];
    let mut t = t.start();
    t.cast(A, "Syphon Soul", &[]);
    t.resolve();
    choose(&mut t, "Divination");
    assert!(t.has_priority());
    assert_eq!(t.game.stack().len(), 1);
}

/// Spells that were cast, on your own turn, and no copies.
#[test]
fn arclight_phoenix_and_copies() {
    for (spells, back) in [
        (["Shock", "Shock", "Shock"], true),
        (["Shock", "Twincast", "Hill Giant"], false),
    ] {
        let mut t = setup_and((&[], &spells), (&[], &[]), &["Arclight Phoenix"]);
        t.seat(A).graveyard = vec!["Arclight Phoenix".into(), "Arclight Phoenix".into()];
        let mut t = t.start();
        for name in spells {
            if name == "Twincast" {
                t.cast(A, "Shock", &[Target::Player(B)]);
                let shock = Target::Object(t.game.stack()[0].id);
                t.cast(A, name, &[shock]);
                finish(&mut t, true);
            } else if name == "Shock" && back {
                t.cast_and_resolve(A, name, &[Target::Player(B)]);
            } else if name == "Hill Giant" {
                t.cast_and_resolve(A, name, &[]);
            }
        }
        t.to(Step::BeginCombat);
        t.resolve_all();
        assert_eq!(mine(&t, A, "Arclight Phoenix"), if back { 2 } else { 0 });
    }
}

/// Once it was on the battlefield, it is not the card that was discarded.
#[test]
fn oscorp_industries_once_more() {
    let mut t = duel(
        (
            &["Exploration", "Zuran Orb"],
            &["Oscorp Industries", "Faithless Looting", "Hill Giant"],
        ),
        (&[], &[]),
    );
    t.cast(A, "Faithless Looting", &[]);
    t.resolve();
    choose(&mut t, "Oscorp Industries");
    choose(&mut t, "Hill Giant");
    let land = dead(&t, A, "Oscorp Industries").object().unwrap();
    t.submit(Choice::PlayLand(land));
    t.resolve_all();
    let act = t.activations("Zuran Orb")[0].clone();
    t.submit(act);
    choose(&mut t, "Oscorp Industries");
    t.resolve_all();
    let land = dead(&t, A, "Oscorp Industries").object().unwrap();
    assert!(!t.options().contains(&Choice::PlayLand(land)));
}

/// A creature that attacks a planeswalker attacks no player.
#[test]
#[ignore = "card: the planeswalker's controller can activate it"]
fn capricopian_and_a_planeswalker() {
    for walker in [true, false] {
        let mut t = setup((&["Glorious Anthem", "Capricopian"], &[]), (&["Jace Beleren"], &[])).start();
        t.go_to_attackers();
        let to = if walker {
            t.target("Jace Beleren")
        } else {
            Target::Player(B)
        };
        t.attack_what(to, &["Capricopian"]);
        t.give_priority(B);
        assert_eq!(t.activations("Capricopian").is_empty(), walker);
    }
}

/// It remembers what was chosen. Its controller chooses, and that player's
/// opponents get the Zombies.
#[test]
fn captive_audience() {
    let mut t = setup((&[], &["Captive Audience"]), (&[], &["Hill Giant"]))
        .players(3)
        .start();
    t.cast(A, "Captive Audience", &[]);
    t.resolve();
    t.submit(Choice::Player(B));
    let mut modes = vec![];
    for turn in [2, 5, 8, 11] {
        t.until(|t| t.asked() == "choose_mode" || (t.game.turn() == turn && t.game.step() == Step::Draw));
        if t.asked() == "choose_mode" {
            assert_eq!(t.asked_player(), B);
            modes.push(t.options().len());
            t.submit(t.options().last().unwrap().clone());
        }
        t.resolve_all();
    }
    assert_eq!(modes, [3, 2, 1]);
    assert_eq!(
        ["Zombie"].map(|z| (mine(&t, A, z), mine(&t, B, z), mine(&t, C, z))),
        [(5, 0, 5)]
    );
    assert_eq!(t.life(B), 4);
}

/// Vanishing belongs to what it copies out again.
#[test]
fn a_clone_of_flesh_duplicate() {
    let mut t = duel((&[], &["Flesh Duplicate", "Clone"]), (&["Hill Giant"], &["Murder"]));
    t.cast(A, "Flesh Duplicate", &[]);
    t.resolve();
    choose(&mut t, "Hill Giant");
    let giant = of(&t, B, "Hill Giant");
    t.cast_and_resolve(B, "Murder", &[giant]);
    t.cast(A, "Clone", &[]);
    t.resolve();
    while !t.has_priority() {
        t.whatever();
    }
    let all = t.all_on_field("Hill Giant");
    assert_eq!(all.len(), 2);
    assert!(all
        .iter()
        .all(|id| t.game.object(*id).unwrap().counters.get("time") == Some(&3)));
}

/// The copy can have another target. Abilities of others that see the
/// creature enter are not its own.
#[test]
fn aboleth_spawn_and_whose_ability_it_is() {
    let mut t = duel(
        (&["Aboleth Spawn", "Hill Giant"], &[]),
        (&["Soul Warden", "Gray Ogre"], &["Ravenous Chupacabra", "Grizzly Bears"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Grizzly Bears", &[]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert_eq!(t.life(B), 21);
    t.cast(B, "Ravenous Chupacabra", &[]);
    t.resolve();
    while !t.has_priority() {
        if choices(&t).contains(&"Hill Giant".into()) {
            choose(&mut t, "Hill Giant");
        } else {
            t.submit(t.options()[0].clone());
        }
    }
    while !t.has_priority() || !t.game.stack().is_empty() {
        let new = t.asked_player() == A && choices(&t).contains(&"Gray Ogre".into());
        match () {
            _ if new => choose(&mut t, "Gray Ogre"),
            _ if t.options().contains(&Choice::Yes) => t.yes(),
            _ if t.has_priority() => t.pass(),
            _ => t.whatever(),
        }
    }
    assert!(!t.lives("Hill Giant") && !t.lives("Gray Ogre"));
}

/// Who attacked only a planeswalker did not attack its controller.
#[test]
fn weathered_sentinels_and_a_planeswalker() {
    for (walker, can) in [(true, false), (false, true)] {
        let mut t = setup(
            (&["Weathered Sentinels", "Jace Beleren"], &[]),
            (&["Grizzly Bears"], &[]),
        )
        .start();
        t.go_to_turn(2, Step::BeginCombat);
        t.go_to_attackers();
        let to = if walker {
            t.target("Jace Beleren")
        } else {
            Target::Player(A)
        };
        t.attack_what(to, &["Grizzly Bears"]);
        t.go_to_turn(3, Step::BeginCombat);
        t.go_to_attackers();
        let it = t.all_on_field("Weathered Sentinels")[0];
        let attacks = |c: &Choice| matches!(c, Choice::Attack { attacker, .. } if *attacker == it);
        assert_eq!(t.options().iter().any(attacks), can);
    }
}
