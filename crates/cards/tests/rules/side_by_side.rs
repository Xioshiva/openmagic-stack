//! Cards of popularity rank 14,000 to 20,000 next to older ones, against their
//! rulings.

use crate::by_hand_more::*;
use crate::hand_written::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn kinds(t: &Table, name: &str) -> Vec<String> {
    t.now(name).subtypes.iter().map(|s| s.to_string()).collect()
}

/// Assimilated cards come to the battlefield as Borg and nothing else, one
/// counter larger.
#[test]
fn assimilated_from_a_graveyard() {
    let mut s = setup_and((&["Death Is Irrelevant"], &[]), (&[], &[]), &["Hill Giant"]);
    s.seat(B).graveyard = vec!["Hill Giant".into()];
    let mut t = s.start();
    t.to(Step::End);
    t.resolve_all();
    assert_eq!((mine(&t, A, "Hill Giant"), t.pt("Hill Giant")), (1, (4, 4)));
    assert_eq!(kinds(&t, "Hill Giant"), ["Borg"]);
    assert!(t.now("Hill Giant").keywords.contains(&Keyword::Indestructible));
}

#[test]
fn assimilated_from_exile() {
    let mut s = setup_and((&[], &["Assimilation Assessor"]), (&[], &[]), &["Hill Giant"]);
    s.seat(B).graveyard = vec!["Hill Giant".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Assimilation Assessor", &[]);
    t.resolve_all();
    t.whatever();
    t.resolve_all();
    assert!(t.in_exile("Hill Giant"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Assimilation Assessor"]);
    t.resolve_all();
    assert_eq!((mine(&t, A, "Hill Giant"), t.pt("Hill Giant")), (1, (4, 4)));
    assert_eq!(kinds(&t, "Hill Giant"), ["Borg"]);
}

/// His size is set as the ability resolves, whatever happens to his counters.
#[test]
fn gideon_keeps_his_size() {
    let mut t = duel((&["Gideon, Champion of Justice"], &["Contentious Plan"]), (&[], &[]));
    pick(&mut t, "(+0)");
    t.resolve_all();
    assert_eq!(t.pt("Gideon, Champion of Justice"), (4, 4));
    t.cast(A, "Contentious Plan", &[]);
    t.resolve();
    answer(&mut t, &["Gideon"]);
    assert_eq!(counters(&t, "Gideon, Champion of Justice", "loyalty"), 5);
    assert_eq!(t.pt("Gideon, Champion of Justice"), (4, 4));
}

/// It always triggers, so there is time to do something about it.
#[test]
fn laboratory_drudge_waits() {
    let mut s = setup_and((&["Laboratory Drudge"], &[]), (&[], &[]), &["Seasoned Cryomancer"]);
    s.seat(A).graveyard = vec!["Seasoned Cryomancer".into()];
    let mut t = s.start();
    t.to(Step::End);
    assert_eq!(t.game.stack().len(), 1);
    pick(&mut t, "Seasoned Cryomancer");
    t.whatever();
    t.resolve_all();
    assert_eq!(t.hand_size(A), 3);
}

/// The greatest number of both, wherever it is.
#[test]
fn freelance_muscle_learns_from_walls() {
    let mut t = duel((&["Freelance Muscle", "Wall of Stone"], &[]), (&[], &[]));
    t.attack(&["Freelance Muscle"]);
    t.resolve_all();
    assert_eq!(t.pt("Freelance Muscle"), (12, 12));
}

/// It is all of these things everywhere.
#[test]
fn tajuru_paragon_in_hand() {
    let t = duel((&[], &["Tajuru Paragon"]), (&[], &[]));
    let id = t.in_hand(A, "Tajuru Paragon");
    let is = &t.game.characteristics(id).unwrap().subtypes;
    for kind in ["Elf", "Cleric", "Rogue", "Warrior", "Wizard"] {
        assert!(is.contains(kind), "{kind}");
    }
}

/// Twice as many counters are put on them, and all of them count.
#[test]
fn kathril_with_doubling_season() {
    let mut s = setup_and(
        (&["Doubling Season"], &["Kathril, Aspect Warper"]),
        (&[], &[]),
        &["Serra Angel"],
    );
    s.seat(A).graveyard = vec!["Serra Angel".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Kathril, Aspect Warper", &[]);
    finish(&mut t, true);
    let n = |kind| counters(&t, "Kathril, Aspect Warper", kind);
    assert_eq!((n("flying"), n("vigilance"), n("+1/+1")), (2, 2, 8));
}

/// The first of the turn, whoever casts it, and whether the Gargoyle saw it or not.
#[test]
fn nullstone_gargoyle_counts_everybody() {
    let mut t = duel(
        (&["Nullstone Gargoyle"], &["Shock", "Shock"]),
        (&[], &["Lightning Bolt"]),
    );
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(t.life(B), 20);
    t.cast(B, "Lightning Bolt", &[Target::Player(A)]);
    t.resolve_all();
    assert_eq!(t.life(A), 17);
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(t.life(B), 18);
}

/// Nothing was drawn, so nothing has to be paid for.
#[test]
fn breathstealers_crypt_and_dredge() {
    let mut s = setup_and(
        (&["Breathstealer's Crypt"], &["Divination"]),
        (&[], &[]),
        &["Stinkweed Imp", "Grizzly Bears", "Hill Giant"],
    );
    s.seat(A).graveyard = vec!["Stinkweed Imp".into()];
    let mut t = s.on_top(A, &["Hill Giant", "Grizzly Bears"]).start();
    t.cast(A, "Divination", &[]);
    t.resolve();
    // The first draw goes to the Crypt, and then dredge replaces that one.
    for _ in 0..12 {
        if t.has_priority() {
            break;
        }
        let all = offered(&t);
        let at = all.iter().position(|o| o.contains("Crypt"));
        let at = at.or(all.iter().position(|o| o.contains("Imp") || o == "Yes"));
        t.submit(t.options()[at.unwrap_or(0)].clone());
    }
    assert!(t.holds(A, "Stinkweed Imp"));
}

/// Only what was exiled this turn.
#[test]
fn sanar_forgets() {
    let mut s = setup_and(
        (&["Sanar, Innovative First-Year"], &[]),
        (&[], &[]),
        &["Shock", "Opt", "Divination", "Hill Giant", "Gray Ogre", "Counterspell"],
    );
    s.seat(A).library.clear();
    let s = s.on_top(
        A,
        &[
            "Hill Giant",
            "Gray Ogre",
            "Divination",
            "Counterspell",
            "Hill Giant",
            "Opt",
            "Opt",
            "Opt",
            "Opt",
            "Opt",
            "Opt",
            "Opt",
        ],
    );
    let mut t = s.start();
    t.go_to_turn(3, Step::Draw);
    let mut was = Vec::new();
    for turn in [3, 5] {
        t.go_to_turn(turn, Step::PrecombatMain);
        while !(t.has_priority() && t.game.stack().is_empty()) {
            if t.has_priority() {
                t.pass();
            } else {
                t.whatever();
            }
        }
        let now: Vec<ObjectId> = t.game.exile().to_vec();
        let can: Vec<ObjectId> = t
            .options()
            .iter()
            .filter_map(|c| match c {
                Choice::Cast(o) | Choice::CastAs { object: o, .. } if now.contains(o) => Some(*o),
                _ => None,
            })
            .collect();
        assert!(!can.is_empty() && !can.iter().any(|o| was.contains(o)), "{turn}");
        was = now;
    }
}

/// Once for all of them together.
#[test]
fn ravens_warning_with_two_birds() {
    let mut t = duel((&["Serra Angel", "Wind Drake"], &["The Raven's Warning"]), (&[], &[]));
    t.cast_and_resolve(A, "The Raven's Warning", &[]);
    t.resolve_all();
    t.go_to_turn(3, Step::PrecombatMain);
    t.resolve_all();
    let before = t.hand_size(A);
    t.attack(&["Serra Angel", "Wind Drake"]);
    t.to(Step::EndCombat);
    t.resolve_all();
    assert_eq!((t.life(B), t.hand_size(A)), (14, before + 1));
}

/// The ice only prevents its damage.
#[test]
fn woolly_razorback_without_prevention() {
    for (other, dies) in [("Leyline of Punishment", true), ("Bad Moon", false)] {
        let mut t = duel((&["Craw Wurm"], &[]), (&["Woolly Razorback", other], &[]));
        t.attack(&["Craw Wurm"]);
        t.block(&[("Woolly Razorback", "Craw Wurm")]);
        t.to(Step::PostcombatMain);
        assert_eq!(t.lives("Craw Wurm"), !dies, "{other}");
    }
}

/// A token can be shuffled into a library, and then nothing of that name is there.
#[test]
fn mirror_mad_phantasm_token() {
    let mut t = duel((&["Mirror-Mad Phantasm"], &["Cackling Counterpart"]), (&[], &[]));
    let it = t.target("Mirror-Mad Phantasm");
    t.cast_and_resolve(A, "Cackling Counterpart", &[it]);
    let token = *t.game.battlefield().last().unwrap();
    let c = t.activations_of(token)[0].clone();
    t.submit(c);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.game.player(A).library.len(), 0);
    assert_eq!(t.all_on_field("Mirror-Mad Phantasm").len(), 1);
}

/// Their planeswalkers can be attacked, and a token is not enough.
#[test]
fn arboria_and_planeswalkers() {
    let mut t = duel(
        (&["Arboria", "Hill Giant"], &[]),
        (&["Jace Beleren", "Bitterblossom"], &[]),
    );
    t.go_to_turn(3, Step::BeginCombat);
    t.until(|t| t.asked() == "declare_attackers");
    let all = offered(&t);
    assert!(all.iter().any(|o| o.contains("Jace")), "{all:?}");
    assert!(!all.iter().any(|o| o.contains("player")), "{all:?}");
}

/// Only an exiled card can be cast.
#[test]
fn feral_encounter_without_a_find() {
    let top = ["Grizzly Bears", "Llanowar Elves", "Shock", "Opt", "Memnite"];
    let s = setup_and((&["Hill Giant"], &["Feral Encounter"]), (&["Gray Ogre"], &[]), &top);
    let mut t = s.on_top(A, &top).start();
    t.cast(A, "Feral Encounter", &[]);
    t.resolve();
    // First the cards are only looked at.
    t.submit(Choice::Done);
    assert_eq!(t.asked(), "pick");
    t.submit(Choice::Done);
    assert!(t.game.exile().is_empty());
    assert!(
        !t.options().iter().any(|c| matches!(c, Choice::Cast(_))),
        "{:?}",
        offered(&t)
    );
    t.to(Step::BeginCombat);
    answer(&mut t, &["Gray Ogre"]);
    assert!(t.in_graveyard(B, "Gray Ogre"));
}

/// Each is chosen for one keyword. One of them enters, and the others go to hand.
#[test]
fn selective_adaptation_chooses() {
    let seven = [
        "Serra Angel",
        "Grizzly Bears",
        "Wind Drake",
        "Hill Giant",
        "Shock",
        "Gray Ogre",
        "Opt",
    ];
    let s = setup_and((&[], &["Selective Adaptation"]), (&[], &[]), &seven);
    let mut t = s.on_top(A, &seven).start();
    t.cast(A, "Selective Adaptation", &[]);
    t.resolve();
    // The Drake for flying, and then the Angel for vigilance.
    pick(&mut t, "Wind Drake");
    assert_eq!(offered(&t).len(), 2);
    pick(&mut t, "Wind Drake");
    assert!(t.has_priority() && t.lives("Wind Drake") && t.holds(A, "Serra Angel"));
    assert_eq!(t.game.player(A).graveyard.len(), 6);
}

/// Abilities that change how a land enters and that trigger then are gone, and
/// Urborg's stays, because types come before abilities (rule 613.1).
#[test]
fn blood_sun_and_lands() {
    let mut t = duel(
        (
            &["Blood Sun", "Urborg, Tomb of Yawgmoth", "Mishra's Factory"],
            &["Bojuka Bog", "Dimir Guildgate"],
        ),
        (&[], &["Grizzly Bears"]),
    );
    cast_from_anywhere(&mut t, "Bojuka Bog");
    assert!(t.has_priority() && t.game.stack().is_empty());
    assert!(!t.object("Bojuka Bog").tapped);
    assert!(t.now("Mishra's Factory").subtypes.iter().any(|x| **x == *"Swamp"));
    assert!(t.activations("Mishra's Factory").is_empty());
}

/// Life is paid from the library, as long as it is large enough, but only if the life is there, too.
#[test]
fn ashiok_pays_life() {
    let s = setup_and(
        (
            &["Ashiok, Wicked Manipulator"],
            &["Watery Grave", "Gitaxian Probe", "Bolas's Citadel"],
        ),
        (&[], &[]),
        &["Hill Giant"],
    );
    let mut t = s.start();
    let before = t.game.player(A).library.len();
    cast_from_anywhere(&mut t, "Watery Grave");
    t.yes();
    assert_eq!((t.life(A), before - t.game.player(A).library.len()), (20, 2));
    assert!(!t.object("Watery Grave").tapped);
}

/// Each way to kick it once, and the other cards find it as one with kicker.
#[test]
fn stronghold_arena_kicked_twice() {
    let mut t = duel((&[], &["Stronghold Arena"]), (&[], &[]));
    t.cast(A, "Stronghold Arena", &[]);
    while t.options().contains(&Choice::Yes) {
        t.yes();
    }
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 26);
}

/// Multikicker and "kicker {G} and/or {W}" are kicker, too (rule 702.33).
#[test]
fn cards_with_kicker() {
    let all = [
        "Everflowing Chalice",
        "Stronghold Arena",
        "Grizzly Bears",
        "Rite of Replication",
    ];
    let mut s = setup_and((&[], &["Murasa Sproutling", "Coralhelm Chronicler"]), (&[], &[]), &all);
    s.seat(A).graveyard = all.map(String::from).into();
    let mut t = s.on_top(A, &all).start();
    t.cast(A, "Murasa Sproutling", &[]);
    t.yes();
    t.whatever();
    t.resolve();
    assert_eq!(offered(&t).len(), 3, "{:?}", offered(&t));
    choose(&mut t, "Stronghold Arena");
    t.resolve_all();
    assert!(t.holds(A, "Stronghold Arena"));
    t.cast(A, "Coralhelm Chronicler", &[]);
    t.resolve_all();
    while !says(&t, "Everflowing Chalice") {
        t.submit(Choice::Done);
    }
    assert!(!says(&t, "Grizzly Bears"), "{:?}", offered(&t));
}

/// The same for awaken.
#[test]
fn cards_with_awaken() {
    let all = ["Clutch of Currents", "Grizzly Bears"];
    let mut s = setup_and((&[], &["Halimar Tidecaller"]), (&[], &[]), &all);
    s.seat(A).graveyard = all.map(String::from).into();
    let mut t = s.start();
    t.cast(A, "Halimar Tidecaller", &[]);
    finish(&mut t, true);
    assert!(t.holds(A, "Clutch of Currents"));
}

/// Only cards are noted, as they are in exile: no tokens, and nothing about one
/// that is face down.
#[test]
fn bell_borca_notes_cards() {
    let s = setup_and(
        (
            &["Bell Borca, Spectral Sergeant", "Serra Angel", "Necropotence"],
            &["Rite of Replication", "Swords to Plowshares", "Swords to Plowshares"],
        ),
        (&["Grizzly Bears"], &[]),
        &["Craw Wurm"],
    );
    let mut t = s.on_top(A, &["Craw Wurm"]).start();
    let (angel, old) = (t.target("Serra Angel"), t.on_field("Serra Angel"));
    t.cast(A, "Rite of Replication", &[]);
    t.no();
    t.submit(Choice::Target(angel));
    t.whatever();
    t.resolve_all();
    let token = *t.all_on_field("Serra Angel").iter().find(|o| **o != old).unwrap();
    t.cast(A, "Swords to Plowshares", &[Target::Object(token)]);
    t.resolve_all();
    assert_eq!(t.all_on_field("Serra Angel").len(), 1);
    assert_eq!(t.pt("Bell Borca, Spectral Sergeant"), (0, 5));
    t.activate(A, "Necropotence", &[]);
    t.resolve_all();
    assert_eq!(t.game.exile().len(), 1);
    assert_eq!(t.pt("Bell Borca, Spectral Sergeant"), (0, 5));
    t.cast(A, "Swords to Plowshares", &[angel]);
    t.resolve_all();
    assert_eq!(t.pt("Bell Borca, Spectral Sergeant"), (5, 5));
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.pt("Bell Borca, Spectral Sergeant"), (0, 5));
}

/// X counts for the spell, and the card that was found can be cast.
#[test]
fn lady_loki_and_x() {
    let s = setup_and(
        (&["Lady Loki, Agent of Chaos"], &["Blaze"]),
        (&[], &[]),
        &["Serra Angel"],
    );
    let mut t = s.on_top(A, &["Serra Angel"]).start();
    t.cast(A, "Blaze", &[]);
    for _ in 0..10 {
        if t.has_priority() {
            break;
        }
        let c = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::Number(1)))
            .or(t.options().iter().find(|c| **c == Choice::Target(Target::Player(B))))
            .unwrap_or(&t.options()[0])
            .clone();
        t.submit(c);
    }
    finish(&mut t, true);
    // Blaze for 1 is worth 2, the Angel 5.
    assert_eq!(
        (t.life(B), t.lives("Serra Angel"), t.in_exile("Blaze")),
        (17, true, true)
    );
}

/// Once for all attackers, and the attacking player does it.
#[test]
fn curse_of_chaos_once() {
    let mut t = duel(
        (&["Grizzly Bears", "Hill Giant"], &["Curse of Chaos", "Shock", "Opt"]),
        (&[], &["Gray Ogre"]),
    );
    t.cast_and_resolve(A, "Curse of Chaos", &[Target::Player(B)]);
    t.attack(&["Grizzly Bears", "Hill Giant"]);
    t.whatever();
    assert_eq!(t.game.stack().len(), 1);
    let hand = t.hand_size(A);
    finish(&mut t, true);
    assert_eq!(
        (t.hand_size(A), t.game.player(A).graveyard.len(), t.hand_size(B)),
        (hand, 1, 1)
    );
}

/// Tokens, creature cards and what would enter as a copy.
#[test]
fn gather_specimens_takes() {
    let mut t = duel(
        (&["Serra Angel"], &["Clone", "Raise the Alarm", "Grizzly Bears"]),
        (&["Hill Giant"], &["Gather Specimens", "Gather Specimens"]),
    );
    t.give_priority(B);
    t.cast_and_resolve(B, "Gather Specimens", &[]);
    t.give_priority(A);
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    assert_eq!((mine(&t, A, "Soldier"), mine(&t, B, "Soldier")), (0, 2));
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert_eq!(mine(&t, B, "Grizzly Bears"), 1);
    t.cast(A, "Clone", &[]);
    t.resolve();
    assert_eq!(t.asked_player(), B);
    finish(&mut t, true);
    let copies = (mine(&t, B, "Serra Angel"), mine(&t, B, "Hill Giant"));
    assert!(copies == (1, 1) || copies == (0, 2), "{copies:?}");
}

/// Both did it, so it comes back to the one who cast the creature.
#[test]
fn gather_specimens_twice() {
    let mut t = duel(
        (&[], &["Grizzly Bears", "Gather Specimens"]),
        (&[], &["Gather Specimens"]),
    );
    t.cast_and_resolve(A, "Gather Specimens", &[]);
    t.give_priority(B);
    t.cast_and_resolve(B, "Gather Specimens", &[]);
    t.give_priority(A);
    t.cast(A, "Grizzly Bears", &[]);
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Grizzly Bears"), mine(&t, B, "Grizzly Bears")), (1, 0));
}

/// Whatever Clone would be, it is the enchanted creature, and it is no token.
#[test]
fn infinite_reflection_and_clone() {
    let mut t = duel(
        (
            &["Hill Giant", "Endless One"],
            &["Infinite Reflection", "Clone", "Dragon Fodder", "Gray Ogre"],
        ),
        (&["Serra Angel", "Gray Ogre"], &[]),
    );
    let angel = t.target("Serra Angel");
    t.cast(A, "Infinite Reflection", &[angel]);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Serra Angel"), 1, "{:?}", t.lives("Hill Giant"));
    t.cast(A, "Gray Ogre", &[]);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Serra Angel"), 2);
    t.cast(A, "Clone", &[]);
    for _ in 0..10 {
        if t.has_priority() && t.game.stack().is_empty() {
            break;
        }
        if t.has_priority() {
            t.pass();
            continue;
        }
        let c = t.options().last().unwrap().clone();
        t.submit(c);
    }
    assert_eq!(mine(&t, A, "Serra Angel"), 3);
    t.cast(A, "Dragon Fodder", &[]);
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Serra Angel"), mine(&t, A, "Goblin")), (3, 2));
}

/// What flickers is shuffled away, and what was cast from exile, too.
#[test]
fn dont_blink_and_flicker() {
    let mut t = duel((&["Hill Giant"], &["Cloudshift"]), (&[], &["Don't Blink"]));
    t.give_priority(B);
    t.cast_and_resolve(B, "Don't Blink", &[]);
    t.give_priority(A);
    let before = t.game.player(A).library.len();
    let giant = t.target("Hill Giant");
    t.cast(A, "Cloudshift", &[giant]);
    finish(&mut t, true);
    assert!(!t.lives("Hill Giant") && !t.in_exile("Hill Giant"));
    assert_eq!(t.game.player(A).library.len(), before + 1);
}

#[test]
fn dont_blink_and_adventure() {
    let mut t = duel((&[], &["Bonecrusher Giant", "Don't Blink"]), (&[], &[]));
    t.cast_by_at(A, "Stomp", "", &[Target::Player(B)]);
    t.resolve_all();
    assert!(t.in_exile("Bonecrusher Giant"));
    t.cast_and_resolve(A, "Don't Blink", &[]);
    let before = t.game.player(A).library.len();
    cast_from_anywhere(&mut t, "Bonecrusher Giant");
    finish(&mut t, true);
    assert!(!t.lives("Bonecrusher Giant"));
    assert_eq!(t.game.player(A).library.len(), before + 1);
}

/// Counters that something enters with are put there by its controller (rule 122.6a).
#[test]
fn bold_plagiarist_copies_entering() {
    let mut t = duel(
        (
            &["Hill Giant"],
            &["Servant of the Scale", "Battlegrowth", "Battlegrowth"],
        ),
        (&["Bold Plagiarist", "Gray Ogre"], &["Battlegrowth"]),
    );
    t.cast_and_resolve(A, "Servant of the Scale", &[]);
    t.resolve_all();
    assert_eq!(t.pt("Bold Plagiarist"), (3, 3));
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Battlegrowth", &[giant]);
    t.resolve_all();
    assert_eq!(t.pt("Bold Plagiarist"), (4, 4));
    // Not on a creature of somebody else.
    let ogre = t.target("Gray Ogre");
    t.cast_and_resolve(A, "Battlegrowth", &[ogre]);
    t.resolve_all();
    assert_eq!(t.pt("Bold Plagiarist"), (4, 4));
}

/// The egg hatches turns later, without Xira.
#[test]
fn xira_hatches_later() {
    let mut t = duel(
        (&["Xira, the Golden Sting"], &["Murder", "Murder"]),
        (&["Hill Giant"], &[]),
    );
    t.attack(&["Xira, the Golden Sting"]);
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    assert_eq!(counters(&t, "Hill Giant", "egg"), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    let (xira, giant) = (t.target("Xira, the Golden Sting"), t.target("Hill Giant"));
    t.cast_and_resolve(A, "Murder", &[xira]);
    let hand = t.hand_size(A);
    t.cast_and_resolve(A, "Murder", &[giant]);
    t.resolve_all();
    assert_eq!((t.hand_size(A), mine(&t, A, "Insect")), (hand, 1));
}

/// It is a Doctor from the library with haste, only this turn.
#[test]
fn fourteenth_doctor_copies() {
    let s = setup_and(
        (&[], &["The Fourteenth Doctor"]),
        (&[], &[]),
        &["The Tenth Doctor", "Hill Giant"],
    );
    let mut t = s.on_top(A, &["Hill Giant", "The Tenth Doctor"]).start();
    t.cast(A, "The Fourteenth Doctor", &[]);
    t.resolve();
    while !t.has_priority() {
        t.whatever();
    }
    assert!(t.in_graveyard(A, "The Tenth Doctor"));
    t.resolve();
    finish(&mut t, true);
    assert!(t.now("The Tenth Doctor").keywords.contains(&Keyword::Haste));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!t.now("The Tenth Doctor").keywords.contains(&Keyword::Haste));
}

/// The first creature, also if the Aura lies on another one by then, and only once.
#[test]
fn infinite_reflection_moves() {
    let mut t = duel(
        (&["Hill Giant", "Gray Ogre"], &["Infinite Reflection"]),
        (&["Serra Angel"], &["Aura Graft"]),
    );
    let angel = t.target("Serra Angel");
    t.cast(A, "Infinite Reflection", &[angel]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 1);
    let aura = t.target("Infinite Reflection");
    t.give_priority(B);
    t.cast(B, "Aura Graft", &[aura]);
    t.resolve();
    pick(&mut t, "Hill Giant");
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert_eq!((mine(&t, A, "Serra Angel"), mine(&t, B, "Serra Angel")), (2, 1));
}

/// It is attached to a player as it turns over, before anything untaps (rule 502.2).
#[test]
fn curse_of_leeches_turns_back() {
    let mut t = duel((&["Wind Drake"], &["Curse of Leeches", "Shock", "Opt"]), (&[], &[]));
    t.cast_and_resolve(A, "Curse of Leeches", &[Target::Player(B)]);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!((t.pt("Leeching Lurker"), t.life(B)), ((4, 4), 19));
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    t.cast(A, "Opt", &[]);
    finish(&mut t, true);
    t.until(|t| t.asked() == "choose");
    assert_eq!((t.game.turn(), t.asked_player()), (4, A));
    pick(&mut t, "Player 2");
    t.go_to_turn(4, Step::Draw);
    assert!(t.lives("Curse of Leeches"));
    assert_eq!((t.life(A), t.life(B)), (22, 16));
}

/// The Aura still lies on the battlefield when what it enchants goes away.
#[test]
fn auras_that_come_back() {
    let mut t = duel(
        (
            &["Memnite"],
            &["Genju of the Realm", "Stone Rain", "Screams from Within"],
        ),
        (&["Elvish Mystic", "Hill Giant", "Dryad Arbor"], &[]),
    );
    let land = t.target("Dryad Arbor");
    t.cast_and_resolve(A, "Genju of the Realm", &[land]);
    t.cast_and_resolve(A, "Stone Rain", &[land]);
    finish(&mut t, true);
    assert!(t.holds(A, "Genju of the Realm"));
    let elf = t.target("Elvish Mystic");
    t.cast(A, "Screams from Within", &[elf]);
    t.resolve();
    t.resolve();
    pick(&mut t, "Hill Giant");
    assert_eq!((t.lives("Elvish Mystic"), t.pt("Hill Giant")), (false, (2, 2)));
}

/// Each opponent loses one that is as strong as any other.
#[test]
fn highcliff_felidar_finds_the_strongest() {
    let mut t = duel(
        (&["Craw Wurm"], &["Highcliff Felidar"]),
        (&["Hill Giant", "Gray Ogre", "Trained Armodon"], &[]),
    );
    t.cast(A, "Highcliff Felidar", &[]);
    finish(&mut t, true);
    let left = ["Hill Giant", "Trained Armodon", "Gray Ogre", "Craw Wurm"].map(|n| t.lives(n));
    assert!(left[0] != left[1] && left[2] && left[3], "{left:?}");
}

/// "Draws up to that many cards" is about the player whose turn it is to choose.
#[test]
fn up_to_so_many_cards_each() {
    let s = setup((&[], &["Diminishing Returns", "Opt"]), (&[], &["Shock"]));
    let mut t = s.library_size(A, 30).library_size(B, 30).start();
    t.cast(A, "Diminishing Returns", &[]);
    t.resolve();
    t.submit(Choice::Number(7));
    t.submit(Choice::Number(5));
    assert_eq!((t.hand_size(A), t.hand_size(B)), (7, 5));
    let mut t = duel((&[], &["Indentured Djinn"]), (&[], &[]));
    t.cast(A, "Indentured Djinn", &[]);
    t.resolve();
    t.resolve();
    t.submit(Choice::Number(3));
    assert_eq!(t.hand_size(B), 3);
}

/// Everybody says first what they do, and then it happens at the same time (rule 101.4).
#[test]
fn tariff_takes_them_together() {
    let mut t = duel((&["Blood Artist"], &["Tariff"]), (&["Serra Angel", "Hill Giant"], &[]));
    t.cast(A, "Tariff", &[]);
    t.resolve();
    t.no();
    assert!(t.lives("Blood Artist"));
    t.no();
    assert_eq!(t.asked(), "order_triggers");
    t.submit(t.options()[0].clone());
    t.submit(Choice::Target(Target::Player(B)));
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert!(!t.lives("Serra Angel") && !t.lives("Blood Artist") && t.lives("Hill Giant"));
    assert_eq!((t.life(A), t.life(B)), (22, 18));
}

/// Tokens come to the other side, too, and still belong to the one who made them.
#[test]
fn gather_specimens_and_tokens() {
    let mut t = duel(
        (&[], &["Raise the Alarm", "Brand"]),
        (&["Cathars' Crusade"], &["Gather Specimens"]),
    );
    t.give_priority(B);
    t.cast_and_resolve(B, "Gather Specimens", &[]);
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    t.resolve_all();
    assert_eq!(mine(&t, B, "Soldier"), 2);
    let first = t.game.characteristics(t.all_on_field("Soldier")[0]).unwrap();
    assert_eq!((first.power, first.toughness), (Some(3), Some(3)));
    t.cast_and_resolve(A, "Brand", &[]);
    assert_eq!(mine(&t, A, "Soldier"), 2);
}

/// "One or more Dragons attack an opponent" counts each opponent on their own,
/// and aims at a creature of theirs.
#[test]
fn firkraag_and_two_opponents() {
    let c = PlayerId(2);
    let mine = ["Firkraag, Cunning Instigator", "Shivan Dragon", "Furnace Whelp"];
    let mut t = setup_and((&mine, &[]), (&["Hill Giant"], &[]), &["Craw Wurm"])
        .players(3)
        .field(c, &["Craw Wurm"])
        .start();
    t.go_to_attackers();
    for (name, p) in [(mine[0], B), (mine[1], B), (mine[2], c)] {
        let (attacker, defender) = (t.on_field(name), Target::Player(p));
        t.submit(Choice::Attack { attacker, defender });
    }
    // The attack is over once nobody is left to attack; then the triggers are ordered and aimed.
    t.until(|t| t.has_priority());
    let mut aims: Vec<Target> = t
        .game
        .stack()
        .iter()
        .flat_map(|i| i.parts[0].targets.concat())
        .collect();
    aims.sort_by_key(|a| *a != t.target("Hill Giant"));
    assert_eq!(aims, [t.target("Hill Giant"), t.target("Craw Wurm")]);
}
