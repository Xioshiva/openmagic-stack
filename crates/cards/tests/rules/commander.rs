//! Commander (rule 903).

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// A 2/2 for {W} without abilities.
const DOG: &str = "Isamaru, Hound of Konda";

/// Whether somebody is asked about their commander, and who.
fn asked_about_commander(t: &Table) -> Option<(PlayerId, Zone)> {
    let d = t.game.decision()?;
    match d.kind {
        DecisionKind::CommandZone { to, .. } => Some((d.player, to)),
        _ => None,
    }
}

/// Rules 704.3, 903.9a: a commander that is back before anybody checks for
/// state-based actions was not in exile for long enough to be asked about.
/// One that stays there until the end step is, and then nothing brings it back
/// (rule 400.7).
#[test]
fn a_commander_that_leaves_for_a_moment() {
    let setup = || {
        real(&[DOG, "Cloudshift", "Flickerwisp"])
            .commanders(A, &[DOG])
            .hand(A, &["Cloudshift", "Flickerwisp"])
            .field(A, &lands_and(&[]))
            .start()
    };
    let mut t = setup();
    t.cast_commander(A, DOG);
    t.resolve_all();
    let before = t.on_field(DOG);
    t.cast_and_resolve(A, "Cloudshift", &[Target::Object(before)]);
    assert_eq!(asked_about_commander(&t), None);
    assert_ne!(t.on_field(DOG), before);
    assert!(t.object(DOG).commander.is_some());

    for stay in [true, false] {
        let mut t = setup();
        t.cast_commander(A, DOG);
        t.resolve_all();
        t.cast(A, "Flickerwisp", &[]);
        t.resolve();
        t.submit(Choice::Target(t.target(DOG)));
        t.resolve_all();
        assert_eq!(asked_about_commander(&t), Some((A, Zone::Exile)));
        t.submit(if stay { Choice::No } else { Choice::Yes });
        t.to(Step::End);
        t.resolve_all();
        assert_eq!((t.lives(DOG), t.in_command(A, DOG).is_some()), (stay, !stay));
    }
}

/// Rules 603.6c, 903.9b: a commander that goes to the command zone instead of
/// the hand has left the battlefield, but it did not die.
#[test]
fn going_to_the_command_zone_is_leaving() {
    let mut t = real(&["Momo, Playful Pet", "Unsummon", "Blood Artist"])
        .commanders(A, &["Momo, Playful Pet"])
        .field(A, &lands_and(&[]))
        .hand(B, &["Unsummon"])
        .field(B, &lands_and(&["Blood Artist"]))
        .start();
    t.cast_commander(A, "Momo, Playful Pet");
    t.resolve_all();
    t.cast(B, "Unsummon", &[t.target("Momo, Playful Pet")]);
    t.resolve();
    assert_eq!(asked_about_commander(&t), Some((A, Zone::Hand)));
    t.yes();
    assert!(t.in_command(A, "Momo, Playful Pet").is_some());
    assert_eq!(*t.kind(), DecisionKind::ChooseMode);
    t.submit(Choice::Mode(0));
    t.resolve_all();
    assert!(t.lives("Food"));
    assert_eq!((t.life(A), t.life(B)), (20, 20));
}

/// Rules 903.3, 903.9: the owner decides about a commander, whoever controls
/// it and whoever makes it leave.
#[test]
fn a_commander_taken_with_an_aura() {
    let mut t = real(&[DOG, "Control Magic", "Fleshbag Marauder"])
        .commanders(B, &[DOG])
        .field(A, &lands_and(&[]))
        .hand(A, &["Control Magic", "Fleshbag Marauder"])
        .field(B, &lands_and(&[]))
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_commander(B, DOG);
    t.resolve_all();
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Control Magic", &[t.target(DOG)]);
    assert_eq!(t.now(DOG).controller, A);
    t.cast_and_resolve(A, "Fleshbag Marauder", &[]);
    assert_eq!(t.player_to_act(), A);
    t.submit(Choice::Object(t.on_field(DOG)));
    assert_eq!(asked_about_commander(&t), Some((B, Zone::Graveyard)));
    // The Aura has nothing to enchant any more (rule 704.5m).
    t.yes();
    assert!(t.in_command(B, DOG).is_some() && t.in_graveyard(A, "Control Magic"));
}

/// Rules 400.7, 903.9a: what brings back a creature that died finds it in the
/// graveyard only, not in the command zone.
#[test]
fn only_what_stayed_in_the_graveyard_comes_back() {
    for (angel, back_to) in [
        ("Avacyn, Angel of Horror", Zone::Battlefield),
        ("Liesa, Forgotten Archangel", Zone::Hand),
    ] {
        for stay in [true, false] {
            let mut t = real(&[DOG, angel, "Murder"])
                .commanders(A, &[DOG])
                .field(A, &lands_and(&[angel]))
                .hand(A, &["Murder"])
                .start();
            t.cast_commander(A, DOG);
            t.resolve_all();
            t.cast(A, "Murder", &[t.target(DOG)]);
            t.resolve();
            assert_eq!(asked_about_commander(&t), Some((A, Zone::Graveyard)));
            t.submit(if stay { Choice::No } else { Choice::Yes });
            t.resolve_all();
            t.to(Step::End);
            t.resolve();
            if stay && back_to == Zone::Hand {
                // The hand is the next chance to put it there (rule 903.9b).
                assert_eq!(asked_about_commander(&t), Some((A, Zone::Hand)));
                t.no();
            }
            assert_eq!(asked_about_commander(&t), None);
            assert_eq!(t.lives(DOG), stay && back_to == Zone::Battlefield, "{angel}");
            assert_eq!(t.holds(A, DOG), stay && back_to == Zone::Hand, "{angel}");
            assert_eq!(t.in_command(A, DOG).is_some(), !stay, "{angel}");
        }
    }
}

/// Rule 903.9b: when commanders of several players would go to hands or
/// libraries at once, each owner decides about their own, and then all of
/// them leave together.
#[test]
fn commanders_that_are_swept_away_together() {
    const NAMES: [&str; 3] = [DOG, "Karlov of the Ghost Council", "Jirina, Dauntless General"];
    for (sweeper, zone) in [("Evacuation", Zone::Hand), ("Hallowed Burial", Zone::Library)] {
        let mut t = real(&[&NAMES[..], &[sweeper, "Super Shredder"]].concat())
            .players(3)
            .commanders(A, &[NAMES[0]])
            .commanders(B, &[NAMES[1]])
            .commanders(C, &[NAMES[2]])
            .field(A, &lands_and(&[]))
            .field(B, &lands_and(&[]))
            .field(C, &lands_and(&[]))
            .hand(A, &[sweeper])
            .start();
        for (turn, p, name) in [(1, A, NAMES[0]), (2, B, NAMES[1]), (3, C, NAMES[2])] {
            t.go_to_turn(turn, Step::PrecombatMain);
            t.cast_commander(p, name);
            t.resolve();
            t.whatever();
            t.resolve_all();
        }
        t.go_to_turn(4, Step::PrecombatMain);
        t.cast(A, sweeper, &[]);
        t.resolve();
        for (p, answer) in [(A, Choice::Yes), (B, Choice::No), (C, Choice::Yes)] {
            assert_eq!(asked_about_commander(&t), Some((p, zone)));
            assert!(NAMES.iter().all(|n| t.lives(n)), "nothing has moved yet");
            t.submit(answer);
        }
        let there: Vec<bool> = NAMES
            .iter()
            .zip([A, B, C])
            .map(|(n, p)| t.in_command(p, n).is_some())
            .collect();
        assert_eq!(there, [true, false, true]);
        assert_eq!(t.holds(B, NAMES[1]), zone == Zone::Hand);
    }
}

/// Rules 603.10a, 608.2h: Elenda dies together with two others. She sees both
/// die, but it is too late for counters: her own trigger counts her power as
/// she left, also when she is in the command zone by then.
#[test]
fn a_commander_that_counts_itself_after_death() {
    const ELENDA: &str = "Elenda, the Dusk Rose";
    let mut t = real(&[ELENDA, "Kitchen Finks", "Murder", "Day of Judgment", "Blood Artist"])
        .commanders(A, &[ELENDA])
        .field(A, &lands_and(&[]))
        .field(B, &["Blood Artist", "Kitchen Finks"])
        .hand(A, &["Day of Judgment", "Murder"])
        .start();
    t.cast_commander(A, ELENDA);
    t.resolve_all();
    t.cast(A, "Murder", &[t.target("Kitchen Finks")]);
    // Persist, Blood Artist and Elenda.
    t.resolve();
    t.until(|t| {
        !matches!(
            t.kind(),
            DecisionKind::ChooseTarget { .. } | DecisionKind::OrderTriggers
        )
    });
    t.resolve_all();
    assert_eq!(t.pt(ELENDA), (2, 2));
    t.cast(A, "Day of Judgment", &[]);
    t.resolve();
    assert_eq!(asked_about_commander(&t), Some((A, Zone::Graveyard)));
    t.yes();
    t.until(|t| t.game.stack().is_empty() && *t.kind() == DecisionKind::Priority);
    assert_eq!(t.all_on_field("Vampire").len(), 2);
    assert!(t.in_command(A, ELENDA).is_some());
}

/// Rules 707.2, 903.3, 903.10a: a copy of a commander is no commander. Its
/// damage does not count, and nobody asks when it dies.
#[test]
fn a_clone_of_a_commander() {
    const TITAN: &str = "Avacyn, Angel of Horror";
    let mut t = real(&[TITAN, "Clone", "Murder"])
        .commanders(A, &[TITAN])
        .field(A, &lands_and(&[]))
        .hand(B, &["Clone", "Murder"])
        .field(B, &lands_and(&[]))
        .life(A, 60)
        .start();
    t.cast_commander(A, TITAN);
    t.resolve_all();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Clone", &[]);
    t.resolve();
    t.submit(Choice::Object(t.on_field(TITAN)));
    let both = t.all_on_field(TITAN);
    assert_eq!(both.len(), 2, "each player may have one (rule 704.5j)");
    let copy = *both.iter().find(|id| t.game.controller(**id) == Some(B)).unwrap();
    assert_eq!(t.game.object(copy).unwrap().commander, None);
    t.go_to_turn(4, Step::PrecombatMain);
    t.go_to_attackers();
    t.submit(Choice::Attack {
        attacker: copy,
        defender: Target::Player(A),
    });
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(A), &t.game.commanders()[0].damage[..]), (52, &[0, 0][..]));
    t.cast(B, "Murder", &[Target::Object(copy)]);
    t.resolve();
    assert_eq!(asked_about_commander(&t), None);
    assert!(t.in_graveyard(B, "Clone"));
}

/// Rules 704.5j, 903.9a: with a copy of the own commander, one of them has to
/// go, and the commander may go to the command zone.
#[test]
fn a_clone_next_to_its_commander() {
    let mut t = real(&[DOG, "Clone"])
        .commanders(A, &[DOG])
        .field(A, &lands_and(&[]))
        .hand(A, &["Clone"])
        .start();
    t.cast_commander(A, DOG);
    t.resolve_all();
    let commander = t.on_field(DOG);
    t.cast(A, "Clone", &[]);
    t.resolve();
    t.submit(Choice::Object(commander));
    assert_eq!(*t.kind(), DecisionKind::KeepLegend);
    let copy = *t.all_on_field(DOG).iter().find(|id| **id != commander).unwrap();
    t.submit(Choice::Object(copy));
    assert_eq!(asked_about_commander(&t), Some((A, Zone::Graveyard)));
    t.yes();
    assert_eq!(t.on_field(DOG), copy);
    assert!(t.in_command(A, DOG).is_some());
}

/// Rules 602.2b, 903.9a, 111.1: exiled as a cost from the graveyard, the
/// commander may go to the command zone in the meantime. The token is a copy
/// of the card as it was, and no commander.
#[test]
fn a_token_copy_of_a_commander_in_the_command_zone() {
    const TASHA: &str = "Tasha Yar, Out of Time";
    let mut t = real(&[TASHA, "Murder"])
        .commanders(A, &[TASHA])
        .field(A, &lands_and(&[]))
        .hand(A, &["Murder"])
        .start();
    t.cast_commander(A, TASHA);
    t.resolve_all();
    t.cast(A, "Murder", &[t.target(TASHA)]);
    t.resolve();
    t.no();
    t.resolve_all();
    let card = *t
        .game
        .player(A)
        .graveyard
        .iter()
        .find(|id| t.game.name(**id) == TASHA)
        .unwrap();
    t.submit(Choice::Activate {
        object: card,
        ability: 1,
    });
    t.submit(Choice::AutoPay);
    assert_eq!(asked_about_commander(&t), Some((A, Zone::Exile)));
    t.yes();
    assert!(t.in_command(A, TASHA).is_some());
    t.resolve();
    assert!(t.object(TASHA).token && t.object(TASHA).commander.is_none());
    // The token goes at the end step, and nobody asks about it.
    t.to(Step::End);
    t.resolve();
    assert!(!t.lives(TASHA));
    assert_eq!(asked_about_commander(&t), None);
}

/// Rules 400.7, 903.9a: a commander that exiles itself for a while and goes to
/// the command zone from there does not come back by itself.
#[test]
fn a_commander_that_exiles_itself() {
    const OBZEDAT: &str = "Obzedat, Ghost Council";
    for stay in [true, false] {
        let mut t = real(&[OBZEDAT])
            .commanders(A, &[OBZEDAT])
            .field(A, &lands_and(&[]))
            .start();
        t.cast_commander(A, OBZEDAT);
        t.resolve();
        t.submit(Choice::Target(Target::Player(B)));
        t.resolve_all();
        t.to(Step::End);
        t.resolve();
        t.yes();
        assert_eq!(asked_about_commander(&t), Some((A, Zone::Exile)));
        t.submit(if stay { Choice::No } else { Choice::Yes });
        t.go_to_turn(2, Step::Upkeep);
        assert!(!t.lives(OBZEDAT), "it is not your upkeep");
        t.go_to_turn(3, Step::Upkeep);
        t.resolve();
        assert_eq!((t.lives(OBZEDAT), t.in_command(A, OBZEDAT).is_some()), (stay, !stay));
        if stay {
            assert_eq!(
                *t.kind(),
                DecisionKind::ChooseTarget {
                    source: t.on_field(OBZEDAT),
                    index: 0
                }
            );
            t.submit(Choice::Target(Target::Player(B)));
            t.resolve_all();
            assert_eq!((t.life(A), t.life(B)), (24, 16));
            assert!(t.now(OBZEDAT).has(&Keyword::Haste));
        }
    }
}

/// Rules 611.2b, 800.4a: a commander that is taken forever stays until the one
/// who took it leaves the game.
#[test]
fn a_commander_taken_forever() {
    const DRAGON: &str = "Keiga, the Tide Star";
    let mut t = real(&[DOG, DRAGON, "Murder"])
        .players(3)
        .commanders(A, &[DRAGON])
        .commanders(B, &[DOG])
        .field(A, &lands_and(&[]))
        .hand(A, &["Murder"])
        .field(B, &lands_and(&[]))
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_commander(B, DOG);
    t.resolve_all();
    t.go_to_turn(4, Step::PrecombatMain);
    t.cast_commander(A, DRAGON);
    t.resolve_all();
    t.cast(A, "Murder", &[t.target(DRAGON)]);
    t.resolve();
    // First the state-based action, then the trigger gets its target (rule 704.3).
    assert_eq!(asked_about_commander(&t), Some((A, Zone::Graveyard)));
    t.yes();
    t.submit(Choice::Target(t.target(DOG)));
    t.resolve_all();
    assert_eq!(t.now(DOG).controller, A);
    t.go_to_turn(5, Step::PrecombatMain);
    assert_eq!(t.now(DOG).controller, A);
    t.leave(A);
    assert_eq!(t.now(DOG).controller, B);
    assert!(t.object(DOG).commander.is_some());
}

/// Rule 903.8: only casting it from the command zone makes it cost more, and
/// the tax is not part of its mana value (rule 202.3).
#[test]
fn casting_a_commander_from_the_hand() {
    let mut t = real(&[DOG, "Unsummon"])
        .commanders(A, &[DOG])
        .field(A, &lands_and(&[]))
        .hand(A, &["Unsummon", "Unsummon"])
        .start();
    let mut costs = vec![];
    for keep in [true, false, false] {
        let id = t.in_command(A, DOG).or_else(|| {
            let hand = &t.game.player(A).hand;
            hand.iter().copied().find(|id| t.game.name(*id) == DOG)
        });
        t.submit(Choice::Cast(id.unwrap()));
        let DecisionKind::PayMana { cost, .. } = t.kind() else {
            panic!("{:?}", t.kind())
        };
        costs.push(cost.clone());
        t.submit(Choice::AutoPay);
        t.resolve_all();
        assert_eq!(t.now(DOG).mana_value, 1);
        if t.holds(A, "Unsummon") {
            t.cast(A, "Unsummon", &[t.target(DOG)]);
            t.resolve();
            t.submit(if keep { Choice::No } else { Choice::Yes });
        }
    }
    assert_eq!(costs, ["{W}", "{W}", "{2}{W}"]);
}

/// Rules 119.3, 608.2h, 903.9a: whoever controlled the commander gains life for the
/// power it had, before its owner decides where it goes.
#[test]
fn swords_to_plowshares_on_a_taken_commander() {
    let mut t = real(&[
        DOG,
        "Threads of Disloyalty",
        "Swords to Plowshares",
        "Elesh Norn, Grand Cenobite",
    ])
    .commanders(B, &[DOG])
    .field(A, &lands_and(&["Elesh Norn, Grand Cenobite"]))
    .hand(A, &["Threads of Disloyalty"])
    .field(B, &lands_and(&[]))
    .hand(B, &["Swords to Plowshares"])
    .start();
    t.go_to_turn(2, Step::PrecombatMain);
    // A 0/0 here, so it is gone before anybody can do anything (rule 704.3).
    t.cast_commander(B, DOG);
    t.resolve();
    assert_eq!(asked_about_commander(&t), Some((B, Zone::Graveyard)));
    t.yes();
    assert_eq!(t.game.view(B).players[1].commanders[0].casts, 1);

    let mut t = real(&[
        DOG,
        "Threads of Disloyalty",
        "Swords to Plowshares",
        "Elesh Norn, Grand Cenobite",
    ])
    .commanders(B, &[DOG])
    .field(A, &lands_and(&[]))
    .hand(A, &["Threads of Disloyalty", "Elesh Norn, Grand Cenobite"])
    .field(B, &lands_and(&[]))
    .hand(B, &["Swords to Plowshares"])
    .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_commander(B, DOG);
    t.resolve_all();
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Threads of Disloyalty", &[t.target(DOG)]);
    t.cast_and_resolve(A, "Elesh Norn, Grand Cenobite", &[]);
    assert_eq!(t.pt(DOG), (4, 4));
    t.cast(B, "Swords to Plowshares", &[t.target(DOG)]);
    t.resolve();
    assert_eq!((t.life(A), t.life(B)), (24, 20));
    assert_eq!(asked_about_commander(&t), Some((B, Zone::Exile)));
}

/// Rules 603.10a, 701.21a, 903.9a: each death sets off Grave Pact and Butcher
/// of Malakir, wherever the commander goes afterwards.
#[test]
fn a_sacrificed_commander_starts_a_chain() {
    const KARLOV: &str = "Karlov of the Ghost Council";
    let mut t = real(&[DOG, KARLOV, "Diabolic Edict", "Grave Pact", "Butcher of Malakir"])
        .commanders(A, &[DOG])
        .commanders(B, &[KARLOV])
        .field(A, &lands_and(&["Grave Pact"]))
        .hand(A, &["Diabolic Edict"])
        .field(B, &lands_and(&["Butcher of Malakir"]))
        .start();
    t.cast_commander(A, DOG);
    t.resolve_all();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_commander(B, KARLOV);
    t.resolve_all();
    t.cast(A, "Diabolic Edict", &[Target::Player(A)]);
    t.resolve();
    assert_eq!(asked_about_commander(&t), Some((A, Zone::Graveyard)));
    t.yes();
    // Grave Pact: B has two creatures and gives up the commander.
    t.resolve();
    assert_eq!((t.player_to_act(), t.kind()), (B, &DecisionKind::Sacrifice));
    t.submit(Choice::Object(t.on_field(KARLOV)));
    assert_eq!(asked_about_commander(&t), Some((B, Zone::Graveyard)));
    t.yes();
    // Butcher of Malakir: A has nothing left.
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert!(t.lives("Butcher of Malakir"));
    assert!(t.in_command(A, DOG).is_some() && t.in_command(B, KARLOV).is_some());
}

/// Rules 110.2a, 903.3, 903.9: a commander from the graveyard of somebody else
/// is still theirs, and costs life for its mana value without any tax.
#[test]
fn reanimating_a_commander_of_somebody_else() {
    const TITAN: &str = "Avacyn, Angel of Horror";
    let mut t = real(&[TITAN, "Murder", "Reanimate", "Unsummon"])
        .commanders(B, &[TITAN])
        .field(A, &lands_and(&[]))
        .hand(A, &["Murder", "Reanimate"])
        .field(B, &lands_and(&[]))
        .hand(B, &["Unsummon"])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_commander(B, TITAN);
    t.resolve_all();
    t.go_to_turn(3, Step::Upkeep);
    t.cast(A, "Murder", &[t.target(TITAN)]);
    t.resolve();
    t.no();
    t.to(Step::PrecombatMain);
    let card = *t.game.player(B).graveyard.last().unwrap();
    t.cast_and_resolve(A, "Reanimate", &[Target::Object(card)]);
    assert_eq!((t.now(TITAN).controller, t.life(A)), (A, 12));
    // Her own trigger looks for a card that is not there any more.
    t.to(Step::End);
    t.resolve_all();
    assert_eq!(t.now(TITAN).controller, A);
    t.go_to_turn(5, Step::PrecombatMain);
    t.attack_what(Target::Player(B), &[TITAN]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.game.commanders()[0].damage, [0, 8]);
    t.cast(B, "Unsummon", &[t.target(TITAN)]);
    t.resolve();
    assert_eq!(asked_about_commander(&t), Some((B, Zone::Hand)));
    t.no();
    assert!(t.holds(B, TITAN));
}

/// Rules 903.3, 903.10a: it is the same commander after it died and was cast again.
#[test]
fn damage_by_a_commander_that_died_in_between() {
    const TITAN: &str = "Avacyn, Angel of Horror";
    let mut t = real(&[TITAN, "Murder"])
        .commanders(A, &[TITAN])
        .field(A, &lands_and(&[]))
        .hand(A, &["Murder"])
        .life(B, 60)
        .start();
    t.cast_commander(A, TITAN);
    t.resolve_all();
    for turn in [3, 5] {
        t.go_to_turn(turn, Step::PrecombatMain);
        t.attack(&[TITAN]);
        t.to(Step::PostcombatMain);
    }
    t.cast(A, "Murder", &[t.target(TITAN)]);
    t.resolve();
    t.yes();
    t.resolve_all();
    t.go_to_turn(7, Step::PrecombatMain);
    t.cast_commander(A, TITAN);
    t.resolve_all();
    t.go_to_turn(9, Step::PrecombatMain);
    assert_eq!(t.life(B), 44);
    t.attack(&[TITAN]);
    t.until(|_| false);
    assert_eq!(t.game.result(), Some(GameResult::Won(A)));
}

/// Rules 603.6a, 704.3: a commander that dies as it enters still has an
/// "enters" trigger, but there is no time to use its abilities. It can be in
/// the command zone before the trigger gets a target.
#[test]
fn a_commander_that_dies_as_it_enters() {
    const JIRINA: &str = "Jirina, Dauntless General";
    let mut t = real(&[JIRINA, "Elesh Norn, Grand Cenobite"])
        .commanders(A, &[JIRINA])
        .field(A, &lands_and(&[]))
        .field(B, &["Elesh Norn, Grand Cenobite"])
        .start();
    t.cast_commander(A, JIRINA);
    t.resolve();
    assert_eq!(asked_about_commander(&t), Some((A, Zone::Graveyard)));
    t.no();
    assert_eq!(t.asked(), "choose_target");
    t.submit(Choice::Target(Target::Player(A)));
    t.resolve();
    // It exiles itself, and may still go to the command zone.
    assert_eq!(asked_about_commander(&t), Some((A, Zone::Exile)));
    t.yes();
    assert!(t.in_command(A, JIRINA).is_some());
}

/// Rules 603.6c, 608.2c: all creatures leave at once, so each one that watches
/// others leave sees all of them, also those that go to the command zone.
#[test]
fn watching_commanders_leave() {
    const KING: &str = "Rat King, Pale Piper";
    let mut t = real(&[KING, "Evacuation", "Kitchen Finks", "Murderous Redcap"])
        .commanders(A, &[KING])
        .field(A, &lands_and(&["Kitchen Finks", "Murderous Redcap"]))
        .hand(A, &["Evacuation"])
        .start();
    t.cast_commander(A, KING);
    t.resolve_all();
    t.cast(A, "Evacuation", &[]);
    t.resolve();
    t.yes();
    t.resolve_all();
    assert_eq!(t.all_on_field("Rat").len(), 3);
    assert!(t.in_command(A, KING).is_some());
}

/// Rules 303.4i, 400.7, 608.2c: Brago takes himself and everything else away
/// and back at once: he is out of combat, new to the battlefield and may not be
/// asked about, and permanents "enter" again.
#[test]
fn brago_blinks_himself() {
    const BRAGO: &str = "Brago, King Eternal";
    let mut t = real(&[BRAGO, "Kitchen Finks", "Control Magic", DOG])
        .commanders(A, &[BRAGO])
        .field(A, &lands_and(&["Kitchen Finks"]))
        .hand(A, &["Control Magic"])
        .field(B, &[DOG])
        .start();
    t.cast_commander(A, BRAGO);
    t.resolve_all();
    t.cast_and_resolve(A, "Control Magic", &[t.target(DOG)]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&[BRAGO]);
    t.until(|t| matches!(t.kind(), DecisionKind::ChooseTarget { .. }));
    for name in [BRAGO, "Kitchen Finks", "Control Magic", DOG] {
        t.submit(Choice::Target(t.target(name)));
    }
    if t.asked() == "choose_target" {
        t.submit(Choice::Done);
    }
    t.resolve();
    // The Aura enters together with the creatures, so it cannot enchant them.
    // Nothing else is there, and it stays in exile (rule 303.4g).
    assert_eq!(asked_about_commander(&t), None);
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    assert_eq!(t.now(DOG).controller, B, "its owner gets it back");
    assert!(t.in_exile("Control Magic"));
    assert!(t.object(BRAGO).sick && t.game.combat().is_none_or(|c| c.attackers.is_empty()));
}
