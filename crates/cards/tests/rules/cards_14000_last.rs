//! The last cards of popularity rank 14,000 to 20,000, with the rules that were
//! new for them.

use crate::by_hand_more::*;
use crate::hand_written::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Whoever a creature would enter for, it enters for you, but only this turn.
#[test]
fn gather_specimens() {
    let mut t = duel(
        (&[], &["Gather Specimens"]),
        (&[], &["Grizzly Bears", "Hill Giant", "Sol Ring"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(A, "Gather Specimens", &[]);
    t.cast_and_resolve(B, "Grizzly Bears", &[]);
    t.cast_and_resolve(B, "Sol Ring", &[]);
    assert_eq!((mine(&t, A, "Grizzly Bears"), mine(&t, B, "Sol Ring")), (1, 1));
    t.go_to_turn(4, Step::PrecombatMain);
    t.cast_and_resolve(B, "Hill Giant", &[]);
    assert_eq!(mine(&t, B, "Hill Giant"), 1);
}

/// Echo for your whole life, and as much damage as you like to both.
#[test]
fn volcano_hellion() {
    let mut t = duel((&[], &["Volcano Hellion"]), (&["Craw Wurm"], &[]));
    t.cast(A, "Volcano Hellion", &[]);
    t.resolve();
    choose(&mut t, "Craw Wurm");
    t.resolve();
    t.submit(Choice::Number(4));
    t.resolve_all();
    assert_eq!((t.life(A), t.lives("Craw Wurm")), (16, false));
    t.go_to_turn(3, Step::Upkeep);
    t.resolve();
    assert_eq!(t.asked(), "may_pay");
    t.yes();
    finish(&mut t, true);
    assert!(t.lives("Volcano Hellion"));
    t.go_to_turn(5, Step::PrecombatMain);
    assert!(t.lives("Volcano Hellion"));
}

/// A spell of yours becomes one of theirs that costs one more.
#[test]
fn synthesis_pod() {
    let top = ["Sol Ring", "Hill Giant", "Craw Wurm"];
    let s = setup_and((&["Synthesis Pod"], &["Gray Ogre"]), (&[], &[]), &top);
    let mut t = s.on_top(B, &top).start();
    t.cast(A, "Gray Ogre", &[]);
    assert_eq!(t.activations("Synthesis Pod").len(), 1);
    t.submit(t.activations("Synthesis Pod")[0].clone());
    while t.game.stack().len() > 1 || !t.has_priority() {
        t.submit(t.options()[0].clone());
        if t.game.stack().len() == 1 && t.has_priority() {
            break;
        }
    }
    assert!(t.in_exile("Gray Ogre"));
    t.resolve();
    answer(&mut t, &["Yes"]);
    assert!(!t.lives("Hill Giant"));
    finish(&mut t, true);
    assert!(!t.lives("Gray Ogre"));
}

/// Only if one of them has the chosen number.
#[test]
fn squall_gunblade_duelist() {
    for (number, life) in [(2, 20 - 2 - 2 - 3), (4, 20 - 2 - 2)] {
        let mut t = duel(
            (&["Grizzly Bears", "Memnite"], &["Squall, Gunblade Duelist"]),
            (&[], &[]),
        );
        t.cast(A, "Squall, Gunblade Duelist", &[]);
        t.resolve();
        t.submit(Choice::Number(number));
        t.go_to_turn(3, Step::PrecombatMain);
        t.attack(&["Grizzly Bears", "Memnite"]);
        t.until(|t| t.game.step() == Step::PostcombatMain);
        // 2 and 1 from combat.
        assert_eq!(t.life(B), life + 1, "{number}");
    }
}

/// The controller of the Alchemist may prevent some of it, for any player.
#[test]
fn battletide_alchemist() {
    for yes in [true, false] {
        let mut t = duel((&["Battletide Alchemist"], &["Shock"]), (&[], &["Lightning Bolt"]));
        t.cast(B, "Lightning Bolt", &[Target::Player(A)]);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("may", A));
        t.submit(if yes { Choice::Yes } else { Choice::No });
        t.resolve_all();
        assert_eq!(t.life(A), if yes { 18 } else { 17 });
        t.cast(A, "Shock", &[Target::Player(B)]);
        t.resolve();
        assert_eq!(t.asked(), "may");
        t.no();
        assert_eq!(t.life(B), 18);
    }
}

/// On your turns, tapping artifacts and creatures helps to pay for it.
#[test]
fn hama_the_bloodbender() {
    let s = setup_and(
        (&["Memnite"], &["Hama, the Bloodbender"]),
        (&[], &[]),
        &["Divination", "Grizzly Bears", "Sol Ring"],
    );
    let mut t = s.on_top(B, &["Divination", "Grizzly Bears", "Sol Ring"]).start();
    t.cast(A, "Hama, the Bloodbender", &[]);
    t.resolve();
    finish_choosing(&mut t, "Divination");
    t.resolve_all();
    assert!(t.in_exile("Divination") && t.in_graveyard(B, "Grizzly Bears"));
    assert!(open(&t, "Divination"));
    let before = t.hand_size(A);
    cast_from_anywhere(&mut t, "Divination");
    t.whatever();
    t.resolve_all();
    assert_eq!(t.hand_size(A), before + 2);
}

/// Answers with the option of this name as soon as there is one.
fn finish_choosing(t: &mut Table, name: &str) {
    while !t.options().iter().any(|c| t.game.describe(c).contains(name)) {
        if t.has_priority() {
            t.resolve();
        } else {
            t.submit(t.options()[0].clone());
        }
    }
    pick(t, name);
}

#[test]
fn april_oneil_hacktivist() {
    let hand = ["Memnite", "Shock", "Lightning Bolt"];
    let mut t = duel((&["April O'Neil, Hacktivist"], &hand), (&[], &[]));
    t.cast_and_resolve(A, "Memnite", &[]);
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    t.cast_and_resolve(A, "Lightning Bolt", &[Target::Player(B)]);
    t.go_to_turn(2, Step::Upkeep);
    // An artifact, a creature and an instant.
    assert_eq!(t.hand_size(A), 3);
}

/// Exhaust once more, but only as the first such ability of your turn.
#[test]
fn elvish_refueler() {
    let mut t = duel((&["Elvish Refueler"], &[]), (&[], &[]));
    t.activate(A, "Elvish Refueler", &[]);
    t.resolve_all();
    assert!(t.activations("Elvish Refueler").is_empty());
    t.go_to_turn(3, Step::PrecombatMain);
    t.activate(A, "Elvish Refueler", &[]);
    t.resolve_all();
    assert_eq!(counters(&t, "Elvish Refueler", "+1/+1"), 2);
    assert!(t.activations("Elvish Refueler").is_empty());
}

#[test]
fn wonder_man_hollywood_hero() {
    let mut t = duel((&["Wonder Man, Hollywood Hero"], &[]), (&[], &[]));
    for n in [2, 4] {
        t.activate(A, "Wonder Man, Hollywood Hero", &[]);
        t.resolve_all();
        assert_eq!(counters(&t, "Wonder Man, Hollywood Hero", "+1/+1"), n);
    }
    assert!(t.activations("Wonder Man, Hollywood Hero").is_empty());
}

/// One goes when the other does.
#[test]
fn dance_of_many() {
    for disenchant in [true, false] {
        let mut t = duel(
            (&["Hill Giant"], &["Dance of Many", "Disenchant", "Shock", "Shock"]),
            (&[], &[]),
        );
        t.cast(A, "Dance of Many", &[]);
        t.resolve();
        choose(&mut t, "Hill Giant");
        t.resolve_all();
        assert_eq!(mine(&t, A, "Hill Giant"), 2);
        if disenchant {
            let it = t.target("Dance of Many");
            t.cast_and_resolve(A, "Disenchant", &[it]);
            assert_eq!(mine(&t, A, "Hill Giant"), 1);
        } else {
            let token = t
                .all_on_field("Hill Giant")
                .into_iter()
                .find(|o| t.game.object(*o).unwrap().token);
            for _ in 0..2 {
                t.cast_and_resolve(A, "Shock", &[Target::Object(token.unwrap())]);
            }
            assert!(!t.lives("Dance of Many"));
        }
    }
}

/// It goes on until the end of the turn in which it leaves.
#[test]
fn titanias_song() {
    let mut t = duel((&["Titania's Song", "Sol Ring"], &["Disenchant"]), (&[], &[]));
    assert_eq!(t.pt("Sol Ring"), (1, 1));
    let song = t.target("Titania's Song");
    t.cast_and_resolve(A, "Disenchant", &[song]);
    assert!(!t.lives("Titania's Song"));
    assert!(t.now("Sol Ring").types.contains(&CardType::Creature) && t.now("Sol Ring").abilities.is_empty());
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.now("Sol Ring").types.contains(&CardType::Creature));
}

/// Creatures of one sector block those of the same one.
#[test]
fn space_beleren() {
    let mut t = duel(
        (&["Space Beleren", "Hill Giant"], &[]),
        (&["Craw Wurm", "Grizzly Bears"], &[]),
    );
    while !t.has_priority() {
        assert_eq!(t.options().len(), 3);
        let first = t.player_to_act() == A;
        t.submit(t.options()[usize::from(!first)].clone());
    }
    t.go_to_turn(3, Step::PrecombatMain);
    let up = t.activations("Space Beleren")[0].clone();
    t.submit(up);
    t.resolve_all();
    t.attack(&["Hill Giant"]);
    assert!(t.asked() != "declare_blockers");
}

/// Each one's creature goes to the one before.
#[test]
fn order_of_succession() {
    for (way, giant) in [("left", PlayerId(0)), ("right", PlayerId(2))] {
        let (a, b) = ((&["Memnite"], &["Order of Succession"]), (&["Hill Giant"], &[]));
        let s = setup_and((a.0, a.1), (b.0, b.1), &["Craw Wurm"]);
        let mut t = s.players(3).field(PlayerId(2), &["Craw Wurm"]).start();
        t.cast(A, "Order of Succession", &[]);
        t.resolve();
        pick(&mut t, way);
        t.whatever();
        t.resolve_all();
        assert_eq!(mine(&t, giant, "Hill Giant"), 1, "{way}");
        assert_eq!(mine(&t, A, "Memnite"), 0);
    }
}

/// Suspend cards for what suspending them costs.
#[test]
fn the_face_of_boe() {
    let mut t = duel((&["The Face of Boe"], &["Ancestral Vision"]), (&[], &[]));
    t.activate(A, "The Face of Boe", &[]);
    t.resolve();
    choose(&mut t, "Ancestral Vision");
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => at(A),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!(t.hand_size(A), 3);
}

/// Two more counters on the next ones only.
#[test]
fn storyweave() {
    let hand = ["Storyweave", "Courser of Kruphix", "Nyxborn Colossus"];
    let mut t = duel((&["Elspeth Conquers Death"], &hand), (&[], &[]));
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    t.cast(A, "Storyweave", &[]);
    while !t.has_priority() {
        let all = offered(&t);
        let saga = all.iter().position(|s| s.contains("Saga") || s.contains("Elspeth"));
        t.submit(t.options()[saga.unwrap_or(0)].clone());
    }
    t.resolve_all();
    t.whatever();
    t.resolve_all();
    t.cast_and_resolve(A, "Courser of Kruphix", &[]);
    t.cast_and_resolve(A, "Nyxborn Colossus", &[]);
    assert_eq!(counters(&t, "Courser of Kruphix", "+1/+1"), 2);
    assert_eq!(counters(&t, "Nyxborn Colossus", "+1/+1"), 0);
}

/// It goes back in your next untap step, and not again after that.
#[test]
fn undiscovered_paradise() {
    let mut t = duel((&["Undiscovered Paradise"], &[]), (&[], &[]));
    let land = t.on_field("Undiscovered Paradise");
    let tap = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::TapForMana { object, .. } if *object == land))
        .unwrap();
    t.submit(tap.clone());
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.lives("Undiscovered Paradise"));
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.holds(A, "Undiscovered Paradise"));
}

/// The next combat phase of this turn, and no later one.
#[test]
fn moment_of_silence() {
    let mut t = duel((&["Hill Giant"], &[]), (&[], &["Moment of Silence"]));
    t.cast_and_resolve(B, "Moment of Silence", &[Target::Player(A)]);
    t.until(|t| t.game.step() == Step::PostcombatMain || t.asked() == "declare_attackers");
    assert_eq!(t.game.step(), Step::PostcombatMain);
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Hill Giant"]);
}

/// The drawn card is another one than the one that cycling would give.
#[test]
fn unpredictable_cyclone() {
    let top = ["Sol Ring", "Craw Wurm", "Shock"];
    let s = setup_and(
        (&["Unpredictable Cyclone"], &["Striped Bears", "Street Wraith"]),
        (&[], &[]),
        &top,
    );
    let mut t = s.on_top(A, &top).start();
    let wraith = t.in_hand(A, "Street Wraith");
    let cycle = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Activate { object, .. } if *object == wraith))
        .unwrap()
        .clone();
    t.submit(cycle);
    t.whatever();
    t.resolve();
    // A creature card again: past the Ring.
    answer(&mut t, &["Cast Craw Wurm"]);
    finish(&mut t, true);
    assert!(t.lives("Craw Wurm") && t.holds(A, "Striped Bears") && !t.holds(A, "Sol Ring"));
}

/// A land with an ability that isn't for mana, or a fight.
#[test]
fn ravager_wurm() {
    let mut t = duel(
        (&["Hill Giant"], &["Ravager Wurm"]),
        (&["Mishra's Factory", "Grizzly Bears"], &[]),
    );
    t.cast(A, "Ravager Wurm", &[]);
    t.resolve();
    while !t.lives("Ravager Wurm") || !t.has_priority() {
        let all = offered(&t);
        let land = all
            .iter()
            .position(|s| s.starts_with("Mode 2") || s.contains("Factory"));
        t.submit(t.options()[land.unwrap_or(0)].clone());
    }
    t.resolve_all();
    assert!(!t.lives("Mishra's Factory") && t.lives("Grizzly Bears"));
}

#[test]
fn bound_by_moonsilver() {
    let mut t = duel(
        (&["Memnite"], &["Bound by Moonsilver"]),
        (&["Delver of Secrets", "Hill Giant"], &[]),
    );
    let delver = t.target("Delver of Secrets");
    t.cast_and_resolve(A, "Bound by Moonsilver", &[delver]);
    assert!(t.now("Delver of Secrets").restricted(Restriction::CantTransform));
    let giant = t.target("Hill Giant");
    t.give_priority(A);
    let its = t.activations("Bound by Moonsilver")[0].clone();
    t.submit(its);
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => Choice::Target(giant),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    t.resolve_all();
    assert!(!t.now("Delver of Secrets").restricted(Restriction::CantTransform));
    assert!(t.now("Hill Giant").restricted(Restriction::CantAttack));
}

/// One poison counter, and then none for the rest of the turn, even without
/// her.
#[test]
fn melira_the_living_cure() {
    let mut t = duel(
        (&["Melira, the Living Cure", "Hill Giant"], &["Doom Blade"]),
        (&["Glistener Elf", "Blightsteel Colossus"], &[]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Glistener Elf", "Blightsteel Colossus"]);
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert_eq!(t.game.player(A).poison(), 1);
    let giant = t.target("Hill Giant");
    t.activate(A, "Melira, the Living Cure", &[giant]);
    t.resolve_all();
    t.cast_and_resolve(A, "Doom Blade", &[giant]);
    t.resolve_all();
    assert!(t.lives("Hill Giant") && t.in_exile("Melira, the Living Cure"));
}

#[test]
fn selective_adaptation() {
    let top = [
        "Serra Angel",
        "Bloodthorn Taunter",
        "Craw Wurm",
        "Shock",
        "Typhoid Rats",
        "Storm Crow",
        "Sol Ring",
    ];
    let s = setup_and((&[], &["Selective Adaptation"]), (&[], &[]), &top);
    let mut t = s.on_top(A, &top).start();
    t.cast(A, "Selective Adaptation", &[]);
    t.resolve();
    // Flying: the Crow or the Angel. Then vigilance only the Angel.
    while !t.has_priority() {
        let all = offered(&t);
        let crow = all.iter().position(|s| s.contains("Storm Crow"));
        let angel = all.iter().position(|s| s.contains("Serra Angel"));
        let last = all.len() == 4;
        let at = if last { angel } else { crow.or(angel) };
        t.submit(t.options()[at.unwrap_or(0)].clone());
    }
    assert!(t.lives("Serra Angel"));
    for name in ["Storm Crow", "Typhoid Rats", "Bloodthorn Taunter"] {
        assert!(t.holds(A, name), "{name}");
    }
    for name in ["Craw Wurm", "Shock", "Sol Ring"] {
        assert!(t.in_graveyard(A, name), "{name}");
    }
}

#[test]
fn phyrexian_furnace() {
    let mut s = setup_and((&["Phyrexian Furnace"], &[]), (&[], &[]), &["Shock", "Sol Ring"]);
    s.seat(B).graveyard = vec!["Shock".into(), "Sol Ring".into()];
    let mut t = s.start();
    let bottom = t.game.name(t.game.player(B).graveyard[0]).to_string();
    let first = t.activations("Phyrexian Furnace")[0].clone();
    t.submit(first);
    t.submit(at(B));
    t.whatever();
    t.resolve_all();
    assert!(t.in_exile(&bottom) && t.game.player(B).graveyard.len() == 1);
}

/// Only what went to exile while it was there.
#[test]
fn bell_borca_spectral_sergeant() {
    let s = setup_and(
        (
            &[],
            &[
                "Bell Borca, Spectral Sergeant",
                "Swords to Plowshares",
                "Swords to Plowshares",
            ],
        ),
        (&["Craw Wurm", "Hill Giant"], &[]),
        &["Sol Ring"],
    );
    let mut t = s.on_top(A, &["Sol Ring", "Sol Ring", "Sol Ring"]).start();
    let (wurm, giant) = (t.target("Craw Wurm"), t.target("Hill Giant"));
    t.cast_and_resolve(A, "Swords to Plowshares", &[wurm]);
    t.cast_and_resolve(A, "Bell Borca, Spectral Sergeant", &[]);
    assert_eq!(t.pt("Bell Borca, Spectral Sergeant"), (0, 5));
    t.cast_and_resolve(A, "Swords to Plowshares", &[giant]);
    assert_eq!(t.pt("Bell Borca, Spectral Sergeant"), (4, 5));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.pt("Bell Borca, Spectral Sergeant"), (1, 5));
    assert!(open(&t, "Sol Ring"));
}

#[test]
fn takeno_samurai_general() {
    let mut t = duel(
        (
            &["Takeno, Samurai General", "Devoted Retainer", "Konda, Lord of Eiganjo"],
            &[],
        ),
        (&[], &[]),
    );
    t.whatever();
    // Bushido 1 and bushido 5.
    assert_eq!(
        (t.pt("Devoted Retainer"), t.pt("Konda, Lord of Eiganjo")),
        ((2, 2), (8, 8))
    );
    assert_eq!(t.pt("Takeno, Samurai General"), (3, 3));
}

#[test]
fn infinite_reflection() {
    let mut t = duel(
        (
            &["Hill Giant", "Memnite"],
            &["Infinite Reflection", "Grizzly Bears", "Sol Ring"],
        ),
        (&["Serra Angel"], &[]),
    );
    let angel = t.target("Serra Angel");
    t.cast_and_resolve(A, "Infinite Reflection", &[angel]);
    assert_eq!((mine(&t, A, "Serra Angel"), mine(&t, B, "Serra Angel")), (2, 1));
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    t.cast_and_resolve(A, "Sol Ring", &[]);
    assert_eq!((mine(&t, A, "Serra Angel"), mine(&t, A, "Sol Ring")), (3, 1));
}

#[test]
fn sphinx_of_the_chimes() {
    for (hand, usable) in [(["Shock", "Shock"], true), (["Shock", "Lightning Bolt"], false)] {
        let mut t = duel((&["Sphinx of the Chimes"], &hand), (&[], &[]));
        assert_eq!(!t.activations("Sphinx of the Chimes").is_empty(), usable);
        if usable {
            t.activate(A, "Sphinx of the Chimes", &[]);
            t.whatever();
            t.resolve_all();
            assert_eq!(t.hand_size(A), 4);
        }
    }
}

/// It may go to you, each time.
#[test]
fn blood_of_the_martyr() {
    let mut t = duel(
        (&["Memnite", "Hill Giant"], &["Blood of the Martyr"]),
        (&[], &["Shock", "Lightning Bolt"]),
    );
    t.cast_and_resolve(A, "Blood of the Martyr", &[]);
    let (memnite, giant) = (t.target("Memnite"), t.target("Hill Giant"));
    t.cast(B, "Shock", &[memnite]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("may", A));
    t.yes();
    assert_eq!((t.life(A), t.lives("Memnite")), (18, true));
    t.cast(B, "Lightning Bolt", &[giant]);
    t.resolve();
    t.no();
    assert_eq!((t.life(A), t.lives("Hill Giant")), (18, false));
}

/// Only if it dies in combat, and only what it blocked.
#[test]
fn cathedral_membrane() {
    let mut t = duel((&["Craw Wurm", "Hill Giant"], &[]), (&["Cathedral Membrane"], &[]));
    t.attack(&["Craw Wurm", "Hill Giant"]);
    t.block(&[("Cathedral Membrane", "Craw Wurm")]);
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert!(!t.lives("Craw Wurm") && t.lives("Hill Giant") && !t.lives("Cathedral Membrane"));
}

#[test]
fn charisma() {
    let mut t = duel(
        (&["Prodigal Sorcerer"], &["Charisma", "Disenchant"]),
        (&["Hill Giant"], &[]),
    );
    let (tim, giant) = (t.target("Prodigal Sorcerer"), t.target("Hill Giant"));
    t.cast_and_resolve(A, "Charisma", &[tim]);
    t.activate(A, "Prodigal Sorcerer", &[giant]);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
    let aura = t.target("Charisma");
    t.cast_and_resolve(A, "Disenchant", &[aura]);
    assert_eq!(mine(&t, B, "Hill Giant"), 1);
}

/// So many creatures and planeswalkers at most as cards were discarded.
#[test]
fn nahiris_wrath() {
    let mut t = duel(
        (&[], &["Nahiri's Wrath", "Hill Giant", "Shock"]),
        (&["Craw Wurm", "Serra Angel", "Grizzly Bears"], &[]),
    );
    let (wurm, angel) = (t.target("Craw Wurm"), t.target("Serra Angel"));
    let it = t.in_hand(A, "Nahiri's Wrath");
    t.submit(Choice::Cast(it));
    let mut targets = vec![wurm, angel];
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => targets.pop().map_or(Choice::Done, Choice::Target),
            "choose_x" => Choice::Number(2),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    t.resolve_all();
    // 4 and 1.
    assert_eq!(t.hand_size(A), 0);
    assert!(!t.lives("Serra Angel") && !t.lives("Craw Wurm") && t.lives("Grizzly Bears"));
}

#[test]
fn nemesis_phoenix() {
    for (n, usable) in [(2, true), (1, false)] {
        let s = setup_and(
            (&["Hill Giant", "Grizzly Bears"], &[]),
            (&[], &[]),
            &["Nemesis Phoenix"],
        );
        let mut s = s.players(3);
        s.seat(A).graveyard = vec!["Nemesis Phoenix".into()];
        let mut t = s.start();
        t.go_to_attackers();
        let mut to = [PlayerId(1), PlayerId(2)].into_iter().take(n);
        for name in ["Hill Giant", "Grizzly Bears"] {
            let id = t.on_field(name);
            let to = Target::Player(to.next().unwrap_or(PlayerId(1)));
            let find =
                |c: &&Choice| matches!(c, Choice::Attack { attacker, defender } if *attacker == id && *defender == to);
            let c = t.options().iter().find(find).unwrap().clone();
            t.submit(c);
        }
        if t.asked() == "declare_attackers" {
            t.submit(Choice::Done);
        }
        let dead = dead(&t, A, "Nemesis Phoenix").object().unwrap();
        assert_eq!(!t.activations_of(dead).is_empty(), usable);
    }
}

#[test]
fn blinding_powder() {
    let mut t = duel((&["Blinding Powder", "Grizzly Bears"], &[]), (&["Craw Wurm"], &[]));
    let bears = t.target("Grizzly Bears");
    t.activate(A, "Blinding Powder", &[bears]);
    t.resolve_all();
    t.attack(&["Grizzly Bears"]);
    t.block(&[("Craw Wurm", "Grizzly Bears")]);
    t.activate(A, "Grizzly Bears", &[]);
    t.whatever();
    assert_eq!(t.object("Blinding Powder").attached_to, None);
    t.resolve_all();
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert!(t.lives("Grizzly Bears"));
    assert_eq!(t.object("Craw Wurm").damage, 2);
}

#[test]
fn vhati_il_dal() {
    for (way, pt) in [("power 1", (1, 4)), ("toughness 1", (6, 1))] {
        let mut t = duel((&["Vhati il-Dal"], &[]), (&["Craw Wurm"], &[]));
        let wurm = t.target("Craw Wurm");
        t.activate(A, "Vhati il-Dal", &[wurm]);
        t.resolve();
        pick(&mut t, way);
        t.resolve_all();
        assert_eq!(t.pt("Craw Wurm"), pt);
    }
}

/// The spell is copied, and both count for each other.
#[test]
fn starfleet_communicator() {
    let mut t = duel(
        (&["Grizzly Bears", "Hill Giant"], &["Starfleet Communicator"]),
        (&[], &[]),
    );
    t.cast(A, "Starfleet Communicator", &[]);
    t.resolve_all();
    let both = t.all_on_field("Starfleet Communicator");
    assert_eq!(both.len(), 2);
    for (it, on) in both.iter().zip(["Grizzly Bears", "Hill Giant"]) {
        let to = t.target(on);
        let equip = t.activations_of(*it)[0].clone();
        t.submit(equip);
        t.submit(Choice::Target(to));
        t.whatever();
        t.resolve_all();
    }
    t.attack(&["Hill Giant"]);
    t.resolve_all();
    // It drew one card, a land that it may put onto the battlefield.
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("pick", 1));
    t.submit(t.options()[0].clone());
    assert_eq!(t.hand_size(A), 0);
}

#[test]
fn mind_bomb() {
    let mut t = duel(
        (&[], &["Mind Bomb", "Shock"]),
        (&[], &["Sol Ring", "Memnite", "Ornithopter", "Hill Giant"]),
    );
    t.cast(A, "Mind Bomb", &[]);
    t.resolve();
    while !t.has_priority() {
        let me = t.player_to_act() == A;
        let done = t.options().contains(&Choice::Done);
        t.submit(if me && done {
            Choice::Done
        } else {
            t.options()[0].clone()
        });
    }
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (17, 20));
    assert_eq!((t.hand_size(A), t.hand_size(B)), (1, 1));
}

#[test]
fn barren_glory() {
    let mut s = setup((&["Barren Glory"], &[]), (&[], &[]));
    s.seat(A).battlefield = vec!["Barren Glory".into()];
    let mut t = s.start_with(1);
    while t.game.result().is_none() && t.game.turn() < 4 {
        t.submit(t.options()[0].clone());
    }
    assert_eq!(t.game.result(), Some(GameResult::Won(A)));
}

/// Two for each Goblin among them.
#[test]
fn voracious_dragon() {
    let mut t = duel(
        (
            &["Raging Goblin", "Mons's Goblin Raiders", "Memnite"],
            &["Voracious Dragon"],
        ),
        (&[], &[]),
    );
    t.cast(A, "Voracious Dragon", &[]);
    t.resolve();
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => at(B),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!(counters(&t, "Voracious Dragon", "+1/+1"), 3);
    assert_eq!(t.life(B), 16);
}

/// Nobody wins.
#[test]
fn divine_intervention() {
    let mut t = duel((&["Divine Intervention"], &[]), (&[], &[]));
    while t.game.result().is_none() && t.game.turn() < 9 {
        t.submit(t.options()[0].clone());
    }
    assert_eq!((t.game.result(), t.game.turn()), (Some(GameResult::Draw), 5));
}

/// They choose, and you get it.
#[test]
fn visions_of_dread() {
    let mut s = setup_and((&[], &["Visions of Dread"]), (&[], &[]), &["Craw Wurm", "Memnite"]);
    s.seat(B).graveyard = vec!["Craw Wurm".into(), "Memnite".into()];
    let mut t = s.start();
    t.cast(A, "Visions of Dread", &[Target::Player(B)]);
    t.resolve();
    assert_eq!(t.player_to_act(), B);
    choose(&mut t, "Memnite");
    t.resolve_all();
    assert_eq!(mine(&t, A, "Memnite"), 1);
}

#[test]
fn gift_of_the_deity() {
    let mut t = duel(
        (&["Craw Wurm"], &["Gift of the Deity"]),
        (&["Grizzly Bears", "Hill Giant"], &[]),
    );
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Gift of the Deity", &[wurm]);
    assert_eq!(t.pt("Craw Wurm"), (7, 5));
    t.attack(&["Craw Wurm"]);
    assert!(!t.options().contains(&Choice::Done));
}
