//! More of the cards of middling popularity, one by one: robots that turn
//! over, spells from unusual places, and what is counted when.

use crate::by_hand_more::*;
use crate::more_of_12000::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn has(t: &Table, name: &str, k: Keyword) -> bool {
    t.now(name).has(&k)
}
fn grown(t: &Table, name: &str) -> u32 {
    counters(t, name, "+1/+1")
}

#[test]
fn tadeas() {
    let mut t = duel(
        (&["Tadeas, Juniper Ascendant", "Giant Spider"], &[]),
        (&["Hill Giant", "Grizzly Bears"], &["Shock"]),
    );
    assert!(has(&t, "Tadeas, Juniper Ascendant", Keyword::Hexproof));
    t.attack(&["Tadeas, Juniper Ascendant", "Giant Spider"]);
    t.resolve_all();
    assert!(!has(&t, "Tadeas, Juniper Ascendant", Keyword::Hexproof));
    assert!(!t.object("Giant Spider").tapped);
    t.go_to_blockers();
    let (giant, bears) = (t.on_field("Hill Giant"), t.on_field("Grizzly Bears"));
    let (monk, spider) = (t.on_field("Tadeas, Juniper Ascendant"), t.on_field("Giant Spider"));
    let can = |a, b| {
        t.options().contains(&Choice::Block {
            blocker: b,
            attacker: a,
        })
    };
    assert!(!can(monk, giant) && !can(monk, bears) && !can(spider, giant) && can(spider, bears));
    let before = t.hand_size(A);
    t.submit(Choice::Done);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.hand_size(A) - before), (17, 1));
}

/// Everything they want to, lands as well.
#[test]
fn tempting_wurm() {
    let mut t = duel((&[], &["Tempting Wurm"]), (&[], &["Hill Giant", "Forest", "Shock"]));
    t.cast(A, "Tempting Wurm", &[]);
    t.resolve();
    t.resolve();
    assert_eq!(t.asked_player(), B);
    choose(&mut t, "Hill Giant");
    choose(&mut t, "Forest");
    finish(&mut t, true);
    assert_eq!(
        (mine(&t, B, "Hill Giant"), mine(&t, B, "Forest"), t.hand_size(B)),
        (1, 9, 1)
    );
}

/// A land from the graveyard is the land for the turn, and comes in tapped.
#[test]
fn kaldring() {
    let mut t = setup_and(
        (&[], &["Jorn, God of Winter"]),
        (&[], &[]),
        &["Snow-Covered Forest", "Boreal Druid"],
    );
    t.seat(A).graveyard = vec!["Snow-Covered Forest".into(), "Boreal Druid".into()];
    let mut t = t.start();
    t.cast_by_at(A, "Kaldring, the Rimestaff", "", &[]);
    t.resolve_all();
    for (turn, card) in [(1, "Boreal Druid"), (3, "Snow-Covered Forest")] {
        t.go_to_turn(turn, Step::PrecombatMain);
        assert!(!t.castable(card));
        let it = dead(&t, A, card);
        activate(&mut t, "Kaldring, the Rimestaff", 0, &[it]);
        t.resolve_all();
        cast_from_anywhere(&mut t, card);
        t.whatever();
        t.resolve_all();
        assert!(t.object(card).tapped, "{card}");
    }
}

/// From anybody's graveyard, and then it is gone.
#[test]
fn spectral_arcanist() {
    let mut t = setup_and((&[], &["Spectral Arcanist"]), (&[], &[]), &["Shock", "Divination"]);
    t.seat(B).graveyard = vec!["Shock".into(), "Divination".into()];
    let mut t = t.start();
    t.cast(A, "Spectral Arcanist", &[]);
    t.resolve();
    t.resolve();
    let can: Vec<String> = t
        .options()
        .iter()
        .filter_map(|c| match c {
            Choice::Cast(o) | Choice::Object(o) => Some(t.game.name(*o).to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(can, ["Shock"]);
    t.submit(t.options()[0].clone());
    aim(&mut t, &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!((t.life(B), t.in_exile("Shock")), (18, true));
}

/// It attaches itself only if it came from there.
#[test]
fn galea() {
    for top in [true, false] {
        let t = setup_and((&["Galea, Kindler of Hope"], &["Bonesplitter"]), (&[], &[]), &["Shock"]);
        let t = t.on_top(A, if top { &["Bonesplitter"] } else { &["Shock"] });
        let mut t = t.start();
        let of = |t: &Table, zone| {
            t.options()
                .iter()
                .find(|c| match c {
                    Choice::Cast(o) | Choice::CastAs { object: o, .. } => t.game.object(*o).unwrap().zone == zone,
                    _ => false,
                })
                .cloned()
        };
        assert_eq!(of(&t, Zone::Library).is_some(), top);
        let one = of(&t, if top { Zone::Library } else { Zone::Hand }).unwrap();
        t.submit(one);
        t.whatever();
        t.resolve_all();
        finish(&mut t, true);
        assert_eq!(t.pt("Galea, Kindler of Hope"), (if top { 6 } else { 4 }, 4));
    }
}

#[test]
fn lockjaw() {
    for cast in [true, false] {
        let name = "Lockjaw, Slobbering Teleporter";
        let mut t = duel((&[name, "Hill Giant"], &["Shock"]), (&["Serra Angel"], &[]));
        if cast {
            t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
        }
        t.to(Step::BeginCombat);
        t.resolve_all();
        let giant = t.target("Hill Giant");
        aim(&mut t, &[giant]);
        t.resolve_all();
        t.attack(&[name, "Hill Giant"]);
        assert_eq!(grown(&t, name), cast as u32);
        t.to(Step::PostcombatMain);
        assert_eq!(t.life(B), if cast { 13 } else { 16 });
    }
}

#[test]
fn zimones_experiment() {
    let t = setup_and((&[], &["Zimone's Experiment"]), (&[], &[]), &["Hill Giant", "Shock"]);
    let mut t = t
        .on_top(A, &["Shock", "Forest", "Hill Giant", "Shock", "Hill Giant"])
        .start();
    t.cast(A, "Zimone's Experiment", &[]);
    t.resolve();
    choose(&mut t, "Hill Giant");
    choose(&mut t, "Forest");
    finish(&mut t, true);
    assert_eq!(
        (hand(&t, A), mine(&t, A, "Forest")),
        (vec!["Hill Giant".to_string()], 9)
    );
    assert_eq!((all_tapped(&t, A), graveyard(&t, A).len()), (5, 1));
}

/// Without a Food there is no question.
#[test]
fn pippins_bravery_and_ents_fury() {
    let mut t = duel(
        (&["Grizzly Bears", "Giant Spider"], &["Pippin's Bravery", "Ent's Fury"]),
        (&["Hill Giant", "Craw Wurm"], &[]),
    );
    let (bears, giant) = (t.target("Grizzly Bears"), t.target("Hill Giant"));
    t.cast_and_resolve(A, "Pippin's Bravery", &[bears]);
    assert_eq!(t.pt("Grizzly Bears"), (4, 4));
    t.cast_and_resolve(A, "Ent's Fury", &[bears, giant]);
    assert_eq!(
        (t.pt("Grizzly Bears"), grown(&t, "Grizzly Bears"), t.lives("Hill Giant")),
        ((6, 6), 1, false)
    );
}

/// Flying creatures attack others but not you, and block others but not yours.
#[test]
fn storm_windrider() {
    let name = "Storm, Windrider";
    let mut t = duel(
        (&[name, "Hill Giant", "Grizzly Bears"], &["Giant Growth"]),
        (&["Serra Angel", "Storm Crow"], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Giant Growth", &[bears]);
    assert!(has(&t, "Grizzly Bears", Keyword::Flying) && !has(&t, "Hill Giant", Keyword::Flying));
    t.attack(&["Hill Giant"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 17);
    t.go_to_turn(2, Step::PrecombatMain);
    t.to(Step::PostcombatMain);
    assert!(!t.steps().is_empty() && t.life(A) == 20);
}

/// The top card is cast for nothing if it is such a spell.
#[test]
fn galvanoth() {
    for (top, life) in [("Lava Axe", 15), ("Hill Giant", 20)] {
        let t = setup_and((&["Galvanoth"], &[]), (&[], &[]), &["Lava Axe", "Hill Giant"]).on_top(A, &[top]);
        let mut t = t.start();
        t.go_to_turn(3, Step::Upkeep);
        t.resolve();
        aim(&mut t, &[Target::Player(B)]);
        t.resolve_all();
        let last = *t.game.player(A).library.last().unwrap();
        assert_eq!((t.life(B), t.game.name(last) == top), (life, life == 20));
    }
}

#[test]
fn volatile_arsonist() {
    let mut t = duel(
        (&["Volatile Arsonist"], &[]),
        (&["Savannah Lions", "Chandra, Heart of Fire"], &[]),
    );
    t.go_to_attackers();
    let arsonist = t.on_field("Volatile Arsonist");
    t.submit(Choice::Attack {
        attacker: arsonist,
        defender: Target::Player(B),
    });
    if *t.kind() == DecisionKind::DeclareAttackers {
        t.submit(Choice::Done);
    }
    let (lions, chandra) = (t.target("Savannah Lions"), t.target("Chandra, Heart of Fire"));
    aim(&mut t, &[lions, Target::Player(B), chandra]);
    t.resolve_all();
    assert_eq!((t.life(B), counters(&t, "Chandra, Heart of Fire", "loyalty")), (19, 4));
    assert_eq!(t.lives("Savannah Lions"), false);
}

/// Seven cards are needed, and the card that is cycled is one of them.
#[test]
fn new_perspectives() {
    for (n, free) in [(5, false), (6, true)] {
        let mut cards = vec!["Barkhide Mauler"];
        cards.extend(vec!["Shock"; n]);
        let mut t = duel((&["New Perspectives"], &cards), (&[], &[]));
        let card = t.in_hand(A, "Barkhide Mauler");
        let one = t.activations_of(card)[0].clone();
        t.submit(one);
        t.whatever();
        assert_eq!(all_tapped(&t, A) == 0, free, "{n}");
    }
}

/// Only with a Human next to it, and the second spell of anybody's turn.
#[test]
fn goldbug() {
    let mut t = duel(
        (&["Goldbug, Humanity's Ally", "Elite Vanguard"], &["Shock", "Shock"]),
        (&["Hill Giant"], &[]),
    );
    t.attack(&["Elite Vanguard"]);
    t.block(&[("Hill Giant", "Elite Vanguard")]);
    t.to(Step::PostcombatMain);
    assert!(t.lives("Elite Vanguard"));
    for _ in 0..2 {
        assert!(t.lives("Goldbug, Humanity's Ally"));
        t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    }
    assert!(t.lives("Goldbug, Scrappy Scout"));
    t.go_to_turn(3, Step::PrecombatMain);
    let before = t.hand_size(A);
    t.attack(&["Elite Vanguard", "Goldbug, Scrappy Scout"]);
    t.resolve_all();
    assert_eq!(
        (t.hand_size(A) - before, t.lives("Goldbug, Humanity's Ally")),
        (1, true)
    );
}

/// What it hides comes back at once.
#[test]
fn flamewar() {
    let t = setup_and(
        (&["Flamewar, Brash Veteran", "Ornithopter"], &["Shock"]),
        (&[], &[]),
        &["Hill Giant"],
    );
    let mut t = t.on_top(A, &["Hill Giant"; 6]).start();
    activate(&mut t, "Flamewar, Brash Veteran", 0, &[]);
    t.resolve_all();
    let back = "Flamewar, Streetwise Operative";
    assert_eq!((grown(&t, back), t.lives("Ornithopter")), (1, false));
    t.attack(&[back]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.lives("Flamewar, Brash Veteran")), (17, true));
    activate(&mut t, "Flamewar, Brash Veteran", 0, &[]);
    t.resolve_all();
    assert_eq!(hand(&t, A), ["Hill Giant"; 3]);
}

/// Mana from counters of several artifacts, and not for other spells.
#[test]
fn jetfire() {
    let mut t = duel(
        (
            &["Jetfire, Ingenious Scientist", "Ornithopter"],
            &["Battlegrowth", "Battlegrowth"],
        ),
        (&[], &[]),
    );
    let (jet, thopter) = (t.target("Jetfire, Ingenious Scientist"), t.target("Ornithopter"));
    t.cast_and_resolve(A, "Battlegrowth", &[jet]);
    t.cast_and_resolve(A, "Battlegrowth", &[thopter]);
    let one = t.activations("Jetfire, Ingenious Scientist")[0].clone();
    t.submit(one);
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_x" => t.options().last().unwrap().clone(),
            "choose_target" => at(A),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!((t.game.player(A).mana.total(), grown(&t, "Ornithopter")), (2, 0));
    let back = "Jetfire, Air Guardian";
    activate(&mut t, back, 0, &[]);
    t.resolve_all();
    assert_eq!(grown(&t, "Jetfire, Ingenious Scientist"), 3);
}

#[test]
fn arcee() {
    let mut t = duel(
        (&["Arcee, Sharpshooter"], &["Battlegrowth", "Giant Growth"]),
        (&["Savannah Lions"], &[]),
    );
    let arcee = t.target("Arcee, Sharpshooter");
    t.cast_and_resolve(A, "Battlegrowth", &[arcee]);
    let lions = t.target("Savannah Lions");
    activate(&mut t, "Arcee, Sharpshooter", 0, &[lions]);
    t.resolve_all();
    assert!(!t.lives("Savannah Lions"));
    let arcee = t.target("Arcee, Acrobatic Coupe");
    t.cast(A, "Giant Growth", &[arcee]);
    t.resolve();
    assert_eq!(grown(&t, "Arcee, Sharpshooter"), 1);
}

/// What was gained in the whole turn counts.
#[test]
fn ratchet() {
    let mut t = setup_and(
        (&["Ratchet, Field Medic"], &["Angel's Mercy"]),
        (&[], &[]),
        &["Mind Stone"],
    );
    t.seat(A).graveyard = vec!["Mind Stone".into()];
    let mut t = t.start();
    t.cast_and_resolve(A, "Angel's Mercy", &[]);
    finish(&mut t, true);
    assert!(t.lives("Ratchet, Rescue Racer") && t.object("Mind Stone").tapped);
}

#[test]
fn soundwave() {
    let mut t = setup_and(
        (&["Soundwave, Sonic Spy"], &["Raise the Alarm", "Shock", "Divination"]),
        (&[], &[]),
        &["Murder", "Mana Leak"],
    );
    t.seat(B).graveyard = vec!["Murder".into(), "Mana Leak".into(), "Divination".into()];
    let mut t = t.start();
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.go_to_attackers();
    for id in t.all_on_field("Soldier") {
        t.submit(Choice::Attack {
            attacker: id,
            defender: Target::Player(B),
        });
    }
    t.submit(Choice::Done);
    t.to(Step::CombatDamage);
    t.resolve();
    finish(&mut t, true);
    assert_eq!((t.life(B), t.in_exile("Mana Leak")), (18, true));
}

#[test]
fn starscream() {
    let mut t = duel((&["Starscream, Power Hungry"], &["Divination"]), (&["Hill Giant"], &[]));
    t.cast_and_resolve(A, "Divination", &[]);
    finish(&mut t, true);
    assert_eq!(t.life(B), 20);
    t.go_to_turn(2, Step::PrecombatMain);
    t.go_to_attackers();
    let giant = t.on_field("Hill Giant");
    t.submit(Choice::Attack {
        attacker: giant,
        defender: Target::Player(A),
    });
    if *t.kind() == DecisionKind::DeclareAttackers {
        t.submit(Choice::Done);
    }
    t.to(Step::PostcombatMain);
    assert!(t.lives("Starscream, Seeker Leader"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Starscream, Seeker Leader"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.game.player(B).has_title(Title::Monarch)), (18, true));
}

/// Mounts and Vehicles of this turn, and pilots that are better at it.
#[test]
fn cloudspire_coordinator() {
    let mut t = duel((&["Cloudspire Coordinator"], &["Smuggler's Copter"]), (&[], &[]));
    t.cast_and_resolve(A, "Smuggler's Copter", &[]);
    t.activate(A, "Cloudspire Coordinator", &[]);
    t.resolve_all();
    assert_eq!((mine(&t, A, "Pilot"), t.pt("Pilot")), (1, (1, 1)));
}

/// Only this turn's creatures.
#[test]
fn shaile() {
    let mut t = duel(
        (
            &["Shaile, Dean of Radiance", "Hill Giant"],
            &["Grizzly Bears", "Raise the Alarm"],
        ),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    t.activate(A, "Shaile, Dean of Radiance", &[]);
    t.resolve_all();
    let n = |name| grown(&t, name);
    assert_eq!(
        (n("Grizzly Bears"), n("Hill Giant"), n("Shaile, Dean of Radiance")),
        (1, 0, 0)
    );
    for id in t.all_on_field("Soldier") {
        assert_eq!(t.game.characteristics(id).unwrap().power, Some(2));
    }
}

/// It turns over when the last card is gone.
#[test]
fn nezumi_graverobber() {
    let mut t = setup_and((&["Nezumi Graverobber"], &[]), (&[], &[]), &["Hill Giant", "Shock"]);
    t.seat(B).graveyard = vec!["Hill Giant".into(), "Shock".into()];
    let mut t = t.start();
    for (card, robber) in [("Shock", true), ("Hill Giant", false)] {
        let it = dead(&t, B, card);
        activate(&mut t, "Nezumi Graverobber", 0, &[it]);
        t.resolve_all();
        assert_eq!(t.lives("Nezumi Graverobber"), robber);
    }
    assert!(t.lives("Nighteyes the Desecrator"));
}

/// Only what shares a type with what came.
#[test]
fn amareth() {
    for (top, n) in [("Grizzly Bears", 1), ("Shock", 0)] {
        let t = setup_and(
            (&["Amareth, the Lustrous"], &["Hill Giant"]),
            (&[], &[]),
            &["Grizzly Bears", "Shock"],
        );
        let mut t = t.on_top(A, &[top]).start();
        t.cast_and_resolve(A, "Hill Giant", &[]);
        finish(&mut t, true);
        assert_eq!(t.hand_size(A), n, "{top}");
    }
}

/// The card that is the biggest of all that were discarded.
#[test]
fn cait_cage_brawler() {
    for (ours, theirs, n) in [
        ("Craw Wurm", "Shock", 2),
        ("Shock", "Craw Wurm", 0),
        ("Shock", "Shock", 2),
    ] {
        let t = setup((&["Cait, Cage Brawler"], &[ours]), (&[], &[theirs]));
        let mut t = t.start();
        t.attack(&["Cait, Cage Brawler"]);
        t.resolve();
        while !t.has_priority() {
            let p = if t.asked_player() == A { ours } else { theirs };
            choose(&mut t, p);
        }
        assert_eq!(grown(&t, "Cait, Cage Brawler"), n, "{ours} {theirs}");
    }
}

#[test]
fn guided_passage() {
    let t = setup_and((&[], &["Guided Passage"]), (&[], &[]), &["Hill Giant", "Shock"]);
    let mut t = t.on_top(A, &["Hill Giant", "Forest", "Shock", "Hill Giant"]).start();
    t.cast(A, "Guided Passage", &[]);
    t.resolve();
    while !t.has_priority() {
        assert_eq!(t.asked_player(), B);
        t.submit(t.options()[0].clone());
    }
    assert_eq!(t.hand_size(A), 3);
    assert!(t.holds(A, "Hill Giant") && t.holds(A, "Shock"));
}

/// One step after the other.
#[test]
fn ascendant_spirit() {
    let mut t = setup_and((&["Ascendant Spirit"], &[]), (&[], &[]), &["Snow-Covered Forest"]);
    t.seat(A).battlefield.extend(vec!["Snow-Covered Forest".to_string(); 9]);
    let mut t = t.start();
    let name = "Ascendant Spirit";
    for (nth, pt) in [(0, (2, 3)), (1, (4, 4)), (2, (6, 6))] {
        activate(&mut t, name, nth, &[]);
        t.resolve_all();
        assert_eq!(t.pt(name), pt);
    }
    assert!(has(&t, name, Keyword::Flying) && t.now(name).subtypes.contains("Angel"));
}

/// The difference to whoever has the most.
#[test]
fn tales_of_the_ancestors_and_ingenious_mastery() {
    let mut t = duel(
        (&[], &["Tales of the Ancestors", "Ingenious Mastery"]),
        (&[], &["Shock", "Shock", "Shock"]),
    );
    t.cast_and_resolve(A, "Tales of the Ancestors", &[]);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (3, 3));
    let way = t
        .ways("Ingenious Mastery")
        .into_iter()
        .map(|w| w.1)
        .find(|w| !w.is_empty())
        .unwrap();
    t.cast_by_at(A, "Ingenious Mastery", &way, &[]);
    finish(&mut t, true);
    assert_eq!((t.hand_size(A), mine(&t, B, "Treasure")), (5, 2));
}

/// Once in each turn, whether life was won or lost.
#[test]
fn moonstone_harbinger() {
    let mut t = duel(
        (&["Moonstone Harbinger"], &["Angel's Mercy", "Angel's Mercy"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Angel's Mercy", &[]);
    t.cast_and_resolve(A, "Angel's Mercy", &[]);
    assert_eq!(t.pt("Moonstone Harbinger"), (2, 3));
}

/// As many as the damage, and only theirs.
#[test]
fn cephalid_constable() {
    let mut t = duel(
        (&["Cephalid Constable"], &["Giant Growth"]),
        (&["Hill Giant", "Storm Crow"], &[]),
    );
    let it = t.target("Cephalid Constable");
    t.cast_and_resolve(A, "Giant Growth", &[it]);
    t.attack(&["Cephalid Constable"]);
    t.until(|t| t.asked() == "choose_target");
    let (giant, crow) = (t.target("Hill Giant"), t.target("Storm Crow"));
    aim(&mut t, &[giant, crow]);
    t.resolve_all();
    assert_eq!(
        (t.life(B), hand(&t, B)),
        (16, vec!["Hill Giant".to_string(), "Storm Crow".to_string()])
    );
}

#[test]
fn sidequest_hunt_the_mark() {
    let t = duel((&["Mind Stone"], &["Sidequest: Hunt the Mark"]), (&["Hill Giant"], &[]));
    let mut t = t;
    t.cast(A, "Sidequest: Hunt the Mark", &[]);
    t.resolve();
    let giant = t.target("Hill Giant");
    aim(&mut t, &[giant]);
    t.resolve_all();
    assert!(!t.lives("Hill Giant"));
    t.to(Step::End);
    t.resolve_all();
    assert_eq!(
        (mine(&t, A, "Treasure"), t.lives("Sidequest: Hunt the Mark")),
        (1, true)
    );
}

/// As many cards as the damage, and only for that turn.
#[test]
fn dream_pillager() {
    let t = setup_and((&["Dream Pillager"], &[]), (&[], &[]), &["Shock", "Divination"]);
    let mut t = t
        .on_top(A, &["Shock", "Forest", "Divination", "Shock", "Shock"])
        .start();
    t.attack(&["Dream Pillager"]);
    t.to(Step::PostcombatMain);
    assert_eq!(
        (t.game.exile().len(), open(&t, "Shock"), open(&t, "Divination")),
        (4, true, true)
    );
    assert!(!t.options().iter().any(|c| matches!(c, Choice::PlayLand(_))));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!open(&t, "Shock"));
}

/// Shown from the hand or there already: then it comes in untapped.
#[test]
fn fortified_beachhead() {
    for (field, card, show, tapped) in [
        (None, "Savannah Lions", true, true),
        (None, "Elite Vanguard", true, false),
        (None, "Elite Vanguard", false, true),
        (Some("Elite Vanguard"), "Shock", true, false),
    ] {
        let field: Vec<&str> = field.into_iter().collect();
        let mut t = duel((&field, &["Fortified Beachhead", card]), (&[], &[]));
        let land = t.in_hand(A, "Fortified Beachhead");
        t.submit(Choice::PlayLand(land));
        while !t.has_priority() {
            let no = Choice::No;
            let c = if !show && t.options().contains(&no) {
                no
            } else {
                t.options()[0].clone()
            };
            t.submit(c);
        }
        assert_eq!(t.object("Fortified Beachhead").tapped, tapped, "{card}");
    }
}

/// The biggest other Dragon, here or in the graveyard.
#[test]
fn skanos_dragonheart() {
    let mut t = setup_and(
        (&["Skanos Dragonheart"], &[]),
        (&[], &[]),
        &["Shivan Dragon", "Craw Wurm"],
    );
    t.seat(A).graveyard = vec!["Shivan Dragon".into(), "Craw Wurm".into()];
    let mut t = t.start();
    t.attack(&["Skanos Dragonheart"]);
    t.resolve_all();
    assert_eq!(t.pt("Skanos Dragonheart"), (9, 9));
}

#[test]
fn decree_of_annihilation() {
    let mut t = setup_and(
        (&["Mind Stone", "Glorious Anthem"], &["Decree of Annihilation", "Shock"]),
        (&["Hill Giant"], &["Shock"]),
        &["Storm Crow"],
    );
    t.seat(B).graveyard = vec!["Storm Crow".into()];
    let mut t = t.start();
    t.cast_and_resolve(A, "Decree of Annihilation", &[]);
    assert_eq!((t.hand_size(A), t.hand_size(B), graveyard(&t, B).len()), (0, 0, 0));
    assert_eq!((t.game.battlefield().len(), t.lives("Glorious Anthem")), (1, true));
    assert_eq!(graveyard(&t, A), ["Decree of Annihilation"]);
}

/// The third chapter takes one of the biggest without targeting it.
#[test]
fn fall_of_the_impostor() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Fall of the Impostor"]),
        (&["Hill Giant", "Craw Wurm"], &[]),
    );
    t.cast(A, "Fall of the Impostor", &[]);
    t.resolve();
    let bears = t.target("Grizzly Bears");
    aim(&mut t, &[bears]);
    t.resolve_all();
    assert_eq!(grown(&t, "Grizzly Bears"), 1);
    t.go_to_turn(5, Step::PrecombatMain);
    finish(&mut t, true);
    assert!(t.in_exile("Craw Wurm") && t.lives("Hill Giant") && !t.lives("Fall of the Impostor"));
}

/// Each Vampire that was tapped for it grows.
#[test]
fn urge_to_feed() {
    let mut t = duel(
        (&["Vampire Nighthawk", "Grizzly Bears"], &["Urge to Feed"]),
        (&["Hill Giant"], &[]),
    );
    let giant = t.target("Hill Giant");
    t.cast(A, "Urge to Feed", &[giant]);
    t.resolve();
    choose(&mut t, "Vampire Nighthawk");
    finish(&mut t, false);
    assert!(!t.lives("Hill Giant") && t.object("Vampire Nighthawk").tapped);
    assert_eq!((grown(&t, "Vampire Nighthawk"), grown(&t, "Grizzly Bears")), (1, 0));
}

/// Two and two of different colors, and not for an instant.
#[test]
fn open_the_omenpaths() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Open the Omenpaths", "Open the Omenpaths"]),
        (&[], &[]),
    );
    for mode in [0, 1] {
        let card = t.in_hand(A, "Open the Omenpaths");
        t.submit(Choice::Cast(card));
        while !t.has_priority() {
            let it = Choice::Mode(mode);
            let c = if t.options().contains(&it) {
                it
            } else {
                t.options()[0].clone()
            };
            t.submit(c);
        }
        t.resolve();
        t.whatever();
    }
    assert_eq!((t.game.player(A).mana.total(), t.pt("Grizzly Bears")), (4, (3, 2)));
}

/// Nobody gets a second one while it is there.
#[test]
fn rufus_shinra() {
    let mut t = duel((&["Rufus Shinra"], &[]), (&[], &[]));
    for turn in [1, 3] {
        t.go_to_turn(turn, Step::PrecombatMain);
        t.attack(&["Rufus Shinra"]);
        t.resolve_all();
        assert_eq!(mine(&t, A, "Darkstar"), 1);
    }
}

/// The land is a hasty creature for a turn, and so it has trample.
#[test]
fn embodiment_of_fury() {
    let mut t = duel((&["Embodiment of Fury"], &["Forest"]), (&[], &[]));
    let land = t.in_hand(A, "Forest");
    t.submit(Choice::PlayLand(land));
    t.whatever();
    t.resolve();
    finish(&mut t, true);
    let big = |t: &Table| {
        let all = t
            .game
            .battlefield()
            .iter()
            .map(|id| t.game.characteristics(*id).unwrap());
        all.filter(|c| c.is(CardType::Land) && c.power == Some(3) && c.has(&Keyword::Trample) && c.has(&Keyword::Haste))
            .count()
    };
    assert_eq!(big(&t), 1);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(big(&t), 0);
}

/// With a commander of yours there, the other creature's death makes you the monarch.
#[test]
fn fight_for_the_throne() {
    for mine in [true, false] {
        let t = setup_and(
            (&["Serra Angel"], &["Fight for the Throne"]),
            (&["Hill Giant"], &[]),
            &["Rufus Shinra"],
        );
        let mut t = t.commanders(A, &["Rufus Shinra"]).start();
        if mine {
            t.cast_commander(A, "Rufus Shinra");
            t.resolve_all();
        }
        let (angel, giant) = (t.target("Serra Angel"), t.target("Hill Giant"));
        t.cast_and_resolve(A, "Fight for the Throne", &[angel, giant]);
        assert!(!t.lives("Hill Giant"));
        assert_eq!(t.game.player(A).has_title(Title::Monarch), mine);
    }
}

/// A spell that exiles itself isn't put into a graveyard, so it doesn't come back.
#[test]
fn soulfire_grand_master_and_a_spell_that_is_exiled() {
    let mut t = duel(
        (
            &["Soulfire Grand Master"],
            &["Ecological Appreciation", "Shock", "Counterspell"],
        ),
        (&[], &["Counterspell"]),
    );
    t.activate(A, "Soulfire Grand Master", &[]);
    t.resolve_all();
    t.cast(A, "Ecological Appreciation", &[]);
    t.whatever();
    t.resolve_all();
    finish(&mut t, true);
    assert!(t.in_exile("Ecological Appreciation") && !t.holds(A, "Ecological Appreciation"));
    // And one that doesn't resolve uses it up.
    t.activate(A, "Soulfire Grand Master", &[]);
    t.resolve_all();
    t.cast(A, "Shock", &[Target::Player(B)]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Counterspell", &[spell]);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Shock") && t.life(B) == 20);
}

/// Everything from two graveyards, and the city pays for one player only.
#[test]
fn turn_the_earth_and_kumenas_awakening() {
    let mut t = setup_and(
        (&["Kumena's Awakening"], &["Turn the Earth"]),
        (&[], &[]),
        &["Shock", "Hill Giant", "Storm Crow"],
    );
    t.seat(A).graveyard = vec!["Shock".into()];
    t.seat(B).graveyard = vec!["Hill Giant".into(), "Storm Crow".into()];
    let mut t = t.start();
    let all = [
        dead(&t, A, "Shock"),
        dead(&t, B, "Hill Giant"),
        dead(&t, B, "Storm Crow"),
    ];
    t.cast_and_resolve(A, "Turn the Earth", &all);
    assert_eq!(
        (t.life(A), graveyard(&t, A), graveyard(&t, B).len()),
        (22, vec!["Turn the Earth".to_string()], 0)
    );
    t.go_to_turn(3, Step::Draw);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (2, 1));
}

/// One for each of the party, and one more.
#[test]
fn concerted_defense() {
    for (field, pays) in [
        (vec!["Elite Vanguard"], true),
        (vec!["Goblin Piker", "Elite Vanguard", "Soulfire Grand Master"], true),
    ] {
        let mut t = duel((&field, &["Concerted Defense"]), (&[], &["Divination"]));
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(B, "Divination", &[]);
        let before = all_tapped(&t, B);
        let spell = Target::Object(t.game.stack()[0].id);
        t.cast(A, "Concerted Defense", &[spell]);
        t.resolve();
        assert_eq!(t.asked_player(), B);
        if pays {
            t.yes()
        } else {
            t.no()
        }
        t.whatever();
        let party = if field.len() == 1 { 0 } else { 1 };
        assert_eq!(all_tapped(&t, B) - before, 1 + party);
    }
}

/// Enough loyalty for the last ability: all cards that they own in exile.
#[test]
fn kayas_last_ability() {
    let name = "Kaya, Orzhov Usurper";
    let mut t = setup_and((&[name], &[]), (&[], &[]), &["Shock", "Divination"]);
    t.seat(B).graveyard = vec!["Shock".into(); 2];
    t.seat(A).graveyard = vec!["Divination".into()];
    let mut t = t.start();
    let two = [t.game.player(B).graveyard[0], t.game.player(B).graveyard[1]].map(Target::Object);
    activate(&mut t, name, 0, &two);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    t.go_to_turn(3, Step::PrecombatMain);
    let own = dead(&t, A, "Divination");
    activate(&mut t, name, 0, &[own]);
    t.resolve_all();
    t.go_to_turn(5, Step::PrecombatMain);
    let last = t.activations(name).last().unwrap().clone();
    t.submit(last);
    aim(&mut t, &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B), t.lives(name)), (22, 18, false));
}
