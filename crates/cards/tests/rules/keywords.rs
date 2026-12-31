//! Keyword abilities of creatures and other permanents (rule 702), each with
//! a card that has it.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Rules 702.83a, 702.83b: each instance of exalted counts, but only for a
/// creature that attacks alone.
#[test]
fn exalted() {
    let start = || {
        let mut t = duel(
            (&["Akrasan Squire", "Sigiled Behemoth", "Grizzly Bears"], &[]),
            (&[], &[]),
        );
        t.go_to_attackers();
        t
    };
    let mut t = start();
    t.attack(&["Grizzly Bears"]);
    t.resolve_all();
    assert_eq!(t.pt("Grizzly Bears"), (4, 4));
    let mut t = start();
    t.attack(&["Grizzly Bears", "Akrasan Squire"]);
    t.resolve_all();
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Akrasan Squire")), ((2, 2), (1, 1)));
}

/// Rules 702.45a, 509.3c: bushido counts once, whatever the number of blockers.
#[test]
fn bushido() {
    let mut t = duel((&["Nezumi Ronin"], &[]), (&["Grizzly Bears", "Memnite"], &[]));
    t.go_to_attackers();
    t.attack(&["Nezumi Ronin"]);
    t.go_to_blockers();
    t.block(&[("Grizzly Bears", "Nezumi Ronin"), ("Memnite", "Nezumi Ronin")]);
    t.resolve_all();
    assert_eq!(t.pt("Nezumi Ronin"), (4, 2));
}

/// Rule 702.93a: it comes back once, to its owner.
#[test]
fn undying() {
    let mut t = duel(
        (&["Young Wolf"], &["Shock"]),
        (&[], &["Threads of Disloyalty", "Shock"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Threads of Disloyalty", &[t.target("Young Wolf")]);
    assert_eq!(t.now("Young Wolf").controller, B);
    t.cast_and_resolve(A, "Shock", &[t.target("Young Wolf")]);
    assert_eq!(t.now("Young Wolf").controller, A);
    assert_eq!(t.pt("Young Wolf"), (2, 2));
    t.cast_and_resolve(B, "Shock", &[t.target("Young Wolf")]);
    assert!(t.in_graveyard(A, "Young Wolf"));
}

/// Rules 603.6a, 614.12, 702.93a: it returns with the counter, so other
/// abilities see a 2/2 enter.
#[test]
#[ignore = "engine: the counter comes a moment later"]
fn undying_brings_the_counter_along() {
    let mut t = duel((&["Young Wolf", "Cloudfin Raptor"], &["Shock", "Memnite"]), (&[], &[]));
    t.cast_and_resolve(A, "Memnite", &[]);
    assert_eq!(t.pt("Cloudfin Raptor"), (1, 2));
    t.cast_and_resolve(A, "Shock", &[t.target("Young Wolf")]);
    assert_eq!((t.pt("Young Wolf"), t.pt("Cloudfin Raptor")), ((2, 2), (2, 3)));
}

/// Rules 702.79a, 704.5q: a +1/+1 counter takes away the -1/-1 counter, and
/// then persist works again.
#[test]
fn persist() {
    let mut t = duel(
        (&["Kitchen Finks"], &["Lightning Bolt", "Mosquito Guard"]),
        (&[], &["Shock", "Shock"]),
    );
    t.cast_and_resolve(A, "Lightning Bolt", &[t.target("Kitchen Finks")]);
    assert_eq!((t.pt("Kitchen Finks"), t.life(A)), ((2, 1), 22));
    let guard = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Activate { .. }))
        .unwrap();
    t.submit(guard.clone());
    let finks = t.target("Kitchen Finks");
    t.submit(Choice::Target(finks));
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!(
        (t.pt("Kitchen Finks"), t.object("Kitchen Finks").counters.len()),
        ((3, 2), 0)
    );
    t.cast_and_resolve(B, "Shock", &[finks]);
    assert_eq!((t.pt("Kitchen Finks"), t.life(A)), ((2, 1), 24));
    t.cast_and_resolve(B, "Shock", &[t.target("Kitchen Finks")]);
    assert!(t.in_graveyard(A, "Kitchen Finks"));
}

/// Rules 702.32a, 702.63a: vanishing ends with the last counter, fading when
/// there is no counter left to remove.
#[test]
fn vanishing_and_fading() {
    let mut t = duel((&[], &["Waning Wurm", "Skyshroud Ridgeback"]), (&[], &[]));
    t.cast_and_resolve(A, "Waning Wurm", &[]);
    t.cast_and_resolve(A, "Skyshroud Ridgeback", &[]);
    let lives = |t: &Table| (t.lives("Waning Wurm"), t.lives("Skyshroud Ridgeback"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(counters(&t, "Waning Wurm", "time"), 1);
    assert_eq!(counters(&t, "Skyshroud Ridgeback", "fade"), 1);
    t.go_to_turn(5, Step::PrecombatMain);
    assert_eq!(lives(&t), (false, true));
    assert_eq!(counters(&t, "Skyshroud Ridgeback", "fade"), 0);
    t.go_to_turn(7, Step::PrecombatMain);
    assert_eq!(lives(&t), (false, false));
}

/// Rule 702.24a: the cost is paid for each age counter.
#[test]
fn cumulative_upkeep() {
    let mut t = duel((&["Uktabi Efreet"], &[]), (&[], &[]));
    for (turn, cost) in [(3, "{G}"), (5, "{G}{G}")] {
        t.until(|t| t.asked() == "may_pay");
        assert_eq!(t.game.turn(), turn);
        match t.kind() {
            DecisionKind::MayPay { cost: c, .. } => assert_eq!(c, cost),
            _ => unreachable!(),
        }
        if turn == 3 {
            t.yes();
            t.submit(Choice::AutoPay);
        }
    }
    t.no();
    assert!(t.in_graveyard(A, "Uktabi Efreet"));
}

/// Rules 603.10a, 702.43a, 704.3: it dies in the same check that removes its
/// counters, so it still had them.
#[test]
fn modular() {
    let mut t = duel(
        (&["Phyrexian Hulk"], &["Arcbound Bruiser", "Black Sun's Zenith"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Arcbound Bruiser", &[]);
    assert_eq!(t.pt("Arcbound Bruiser"), (3, 3));
    t.give_priority(A);
    let zenith = t
        .options()
        .iter()
        .find(|c| t.game.describe(c).contains("Zenith"))
        .unwrap();
    t.submit(zenith.clone());
    t.submit(Choice::Number(3));
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!(t.asked(), "choose_target");
    t.submit(Choice::Target(t.target("Phyrexian Hulk")));
    t.resolve_all();
    t.yes();
    assert_eq!(t.pt("Phyrexian Hulk"), (5, 4));
}

/// Rules 122.5, 702.58a: a counter moves only from a creature that is still
/// there and has one.
#[test]
#[ignore = "card: moves a counter from a creature that is gone"]
fn graft() {
    let mut t = duel((&[], &["Simic Initiate", "Raise the Alarm"]), (&[], &["Shock"]));
    t.cast_and_resolve(A, "Simic Initiate", &[]);
    t.cast(A, "Raise the Alarm", &[]);
    t.resolve();
    t.resolve_all();
    assert_eq!(t.asked(), "may");
    t.yes();
    t.resolve_all();
    if t.asked() == "may" {
        t.yes();
    }
    let sizes = |t: &Table| {
        let all = t
            .game
            .battlefield()
            .iter()
            .map(|id| t.game.characteristics(*id).unwrap());
        let mut n: Vec<_> = all.filter_map(|c| c.power).collect();
        n.sort();
        n
    };
    assert_eq!(sizes(&t), [1, 2]);

    let mut t = duel((&[], &["Simic Initiate", "Raise the Alarm"]), (&[], &["Shock"]));
    t.cast_and_resolve(A, "Simic Initiate", &[]);
    t.cast(A, "Raise the Alarm", &[]);
    t.resolve();
    t.whatever();
    t.cast(B, "Shock", &[t.target("Simic Initiate")]);
    t.resolve();
    t.resolve_all();
    if t.asked() == "may" {
        t.yes();
        t.resolve_all();
    }
    if t.asked() == "may" {
        t.yes();
    }
    assert_eq!(sizes(&t), [1, 1]);
}

/// Rules 603.4, 702.100a: it is compared again as the ability resolves.
#[test]
fn evolve() {
    let mut t = duel((&["Cloudfin Raptor"], &["Raise the Alarm", "Hill Giant"]), (&[], &[]));
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    assert_eq!(t.pt("Cloudfin Raptor"), (1, 2));
    t.cast_and_resolve(A, "Hill Giant", &[]);
    assert_eq!(t.pt("Cloudfin Raptor"), (2, 3));
}

/// Rule 702.101a: the life that all opponents lose together.
#[test]
fn extort() {
    let mut t = real(&["Syndic of Tithes", "Ornithopter"])
        .players(4)
        .field(A, &lands_and(&["Syndic of Tithes"]))
        .hand(A, &["Ornithopter"])
        .start();
    t.cast(A, "Ornithopter", &[]);
    t.resolve();
    assert_eq!(t.asked(), "may_pay");
    t.yes();
    t.submit(Choice::AutoPay);
    let life: Vec<i32> = t.game.players().iter().map(|p| p.life).collect();
    assert_eq!(life, [23, 19, 19, 19]);
}

/// Rules 508.5, 702.86a, 702.130a: the defending player is the one who
/// controls the planeswalker that is attacked.
#[test]
fn annihilator_and_afflict() {
    let mut t = real(&[
        "Ulamog's Crusher",
        "Khenra Eternal",
        "Jace Beleren",
        "Memnite",
        "Grizzly Bears",
    ])
    .players(3)
    .field(A, &["Ulamog's Crusher", "Khenra Eternal"])
    .field(B, &["Memnite", "Memnite"])
    .field(C, &["Jace Beleren", "Memnite", "Memnite", "Grizzly Bears"])
    .start();
    t.go_to_attackers();
    let jace = t.target("Jace Beleren");
    t.attack_what(jace, &["Ulamog's Crusher", "Khenra Eternal"]);
    t.resolve_all();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("sacrifice", C));
    for _ in 0..2 {
        let memnite = t
            .options()
            .iter()
            .find(|c| t.game.describe(c).contains("Memnite"))
            .unwrap();
        t.submit(memnite.clone());
    }
    t.go_to_blockers();
    t.block(&[("Grizzly Bears", "Khenra Eternal")]);
    t.resolve_all();
    let life: Vec<i32> = t.game.players().iter().map(|p| p.life).collect();
    assert_eq!(life, [20, 20, 19]);
    assert_eq!(t.all_on_field("Memnite").len(), 2, "those of the other player");
}

/// Rules 702.44a, 106.10: one counter for each colour that was spent.
#[test]
fn sunburst() {
    let mut t = real(&["Suntouched Myr"])
        .field(A, &["Island", "Swamp", "Mountain"])
        .hand(A, &["Suntouched Myr"])
        .start();
    t.cast_and_resolve(A, "Suntouched Myr", &[]);
    assert_eq!(t.pt("Suntouched Myr"), (3, 3));
    let mut t = real(&["Suntouched Myr"])
        .field(A, &["Island", "Island", "Mountain"])
        .hand(A, &["Suntouched Myr"])
        .start();
    t.cast_and_resolve(A, "Suntouched Myr", &[]);
    assert_eq!(t.pt("Suntouched Myr"), (2, 2));
}

/// Rules 702.92a, 702.163a, 704.5f: the token gets the Equipment before anybody
/// checks its toughness, and a Germ dies when the Equipment moves away.
#[test]
fn equipment_that_brings_a_creature() {
    let mut t = duel((&["Memnite"], &["Flayer Husk", "Barbed Batterfist"]), (&[], &[]));
    t.cast_and_resolve(A, "Flayer Husk", &[]);
    t.cast_and_resolve(A, "Barbed Batterfist", &[]);
    assert_eq!((t.pt("Phyrexian Germ"), t.pt("Rebel")), ((1, 1), (3, 1)));
    t.activate(A, "Flayer Husk", &[t.target("Memnite")]);
    t.resolve_all();
    assert_eq!(t.pt("Memnite"), (2, 2));
    assert!(t.all_on_field("Phyrexian Germ").is_empty());
}

/// Rule 702.91a: each other attacking creature.
#[test]
fn battle_cry() {
    let mut t = duel((&["Accorder Paladin", "Goblin Wardriver", "Memnite"], &[]), (&[], &[]));
    t.go_to_attackers();
    t.attack(&["Accorder Paladin", "Goblin Wardriver"]);
    t.resolve_all();
    let all = ["Accorder Paladin", "Goblin Wardriver", "Memnite"].map(|n| t.pt(n));
    assert_eq!(all, [(4, 1), (3, 2), (1, 1)]);
}

/// Rules 702.134a, 702.149a: a creature with less power, and a creature with
/// more power. The comparison with "less" is made again on resolution.
#[test]
fn mentor_and_training() {
    let start = || {
        let mut t = duel(
            (&["Blade Instructor", "Gryff Rider", "Hill Giant"], &["Mosquito Guard"]),
            (&[], &[]),
        );
        t.go_to_attackers();
        t
    };
    let mut t = start();
    t.attack(&["Blade Instructor", "Gryff Rider", "Hill Giant"]);
    t.whatever();
    t.resolve_all();
    // The first trigger to resolve made the Rider a 3/2, too big for a mentor.
    let sizes = ["Blade Instructor", "Gryff Rider", "Hill Giant"].map(|n| t.pt(n));
    assert_eq!((sizes[0], sizes[2]), ((3, 1), (3, 3)));
    assert!([(3, 2), (4, 3)].contains(&sizes[1]), "{sizes:?}");

    let mut t = start();
    t.attack(&["Hill Giant", "Blade Instructor"]);
    assert!(t.game.stack().is_empty(), "nobody has less power");
}

/// Rules 707.2, 707.9b, 702.128a, 702.129a: what embalm and eternalize change
/// can be copied.
#[test]
fn embalm_and_eternalize() {
    let mut t = duel(
        (
            &["Proven Combatant", "Tah-Crop Skirmisher"],
            &["Murder", "Murder", "Clone"],
        ),
        (&[], &[]),
    );
    for name in ["Proven Combatant", "Tah-Crop Skirmisher"] {
        t.cast_and_resolve(A, "Murder", &[t.target(name)]);
        let way = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::Activate { .. }))
            .unwrap();
        t.submit(way.clone());
        t.submit(Choice::AutoPay);
        t.resolve_all();
        assert!(t.in_exile(name));
        assert_eq!(t.now(name).mana_value, 0);
        assert!(t.now(name).subtypes.contains("Zombie") && t.now(name).subtypes.contains("Warrior"));
    }
    assert_eq!(t.now("Tah-Crop Skirmisher").colors, [Color::W].into());
    let combatant = t.on_field("Proven Combatant");
    t.cast(A, "Clone", &[]);
    t.resolve();
    t.submit(Choice::Object(combatant));
    for id in t.all_on_field("Proven Combatant") {
        let c = t.game.characteristics(id).unwrap();
        assert_eq!((c.power, c.toughness, c.mana_value), (Some(4), Some(4), 0));
        assert_eq!(c.colors, [Color::B].into());
    }
    assert_eq!(t.all_on_field("Proven Combatant").len(), 2);
}

/// Rules 702.54a: only damage to an opponent counts.
#[test]
fn bloodthirst() {
    for (hit, size) in [(A, (3, 1)), (B, (4, 2))] {
        let mut t = duel((&[], &["Shock", "Bloodrage Vampire"]), (&[], &[]));
        t.cast_and_resolve(A, "Shock", &[Target::Player(hit)]);
        t.cast_and_resolve(A, "Bloodrage Vampire", &[]);
        assert_eq!(t.pt("Bloodrage Vampire"), size);
    }
}

/// Rules 604.3, 702.46a, 702.73a: a changeling in a graveyard is a Spirit.
#[test]
fn soulshift_finds_a_changeling() {
    let mut t = duel(
        (
            &["Nightsoil Kami", "Woodland Changeling", "Grizzly Bears"],
            &["Languish"],
        ),
        (&[], &["Murder"]),
    );
    t.cast_and_resolve(A, "Languish", &[]);
    assert_eq!(t.asked(), "choose_target");
    assert_eq!(t.options().len(), 1, "{:?}", t.options());
    t.whatever();
    t.resolve_all();
    t.yes();
    assert!(t.holds(A, "Woodland Changeling"));
}

/// Rules 508.4, 508.4a, 702.181a: the tokens may attack somebody else, and they
/// go at the next end step.
#[test]
fn mobilize() {
    let mut t = real(&["Dalkovan Packbeasts"])
        .players(3)
        .field(A, &["Dalkovan Packbeasts"])
        .start();
    t.go_to_attackers();
    t.attack_what(Target::Player(B), &["Dalkovan Packbeasts"]);
    t.resolve_all();
    while t.asked() == "attack_what" {
        let at_c = |c: &&Choice| {
            matches!(
                c,
                Choice::Attack {
                    defender: Target::Player(C),
                    ..
                }
            )
        };
        t.submit(t.options().iter().find(at_c).unwrap().clone());
    }
    let tokens = t.all_on_field("Warrior");
    assert_eq!(tokens.len(), 3);
    assert!(tokens.iter().all(|id| t.game.object(*id).unwrap().tapped));
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.life(C)), (20, 17));
    t.to(Step::End);
    t.resolve_all();
    assert!(t.all_on_field("Warrior").is_empty());
}

/// Rules 702.115a, 702.135a: ingest is about combat damage, and afterlife
/// about dying.
#[test]
fn ingest_and_afterlife() {
    let mut t = duel((&["Culling Drone", "Debtors' Transport"], &["Murder"]), (&[], &[]));
    let cards = t.game.player(B).library.len();
    t.go_to_attackers();
    t.attack(&["Culling Drone"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.game.exile().len(), t.game.player(B).library.len()), (1, cards - 1));
    t.cast_and_resolve(A, "Murder", &[t.target("Debtors' Transport")]);
    let spirits = t.all_on_field("Spirit");
    assert_eq!(spirits.len(), 2);
    let c = t.game.characteristics(spirits[0]).unwrap();
    assert!(c.keywords.contains(&Keyword::Flying) && c.colors.len() == 2);
}

/// Rules 302.6, 602.5d, 702.107a: only as a sorcery, and not in the turn it came.
#[test]
fn outlast() {
    let mut t = duel((&["Salt Road Patrol"], &["Salt Road Patrol", "Murder"]), (&[], &[]));
    let usable = |t: &Table| {
        let all = t.options().iter();
        all.filter(|c| matches!(c, Choice::Activate { .. })).count()
    };
    assert_eq!(usable(&t), 1);
    t.cast(A, "Salt Road Patrol", &[]);
    assert_eq!(usable(&t), 0);
    t.resolve();
    assert_eq!(usable(&t), 1, "the new one is too young");
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(usable(&t), 2);
}
