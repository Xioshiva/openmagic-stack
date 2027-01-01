//! The rest of the cards whose definitions were written from their text alone.

use crate::by_hand_more::*;
use crate::by_text_alone::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Answers with what `f` picks, or else with the first option, until the stack is empty.
pub fn play(t: &mut Table, mut f: impl FnMut(&Table) -> Option<Choice>) {
    for _ in 0..300 {
        if t.has_priority() && t.game.stack().is_empty() {
            return;
        }
        let c = match f(t) {
            _ if t.has_priority() => Choice::Pass,
            Some(c) => c,
            None if t.asked() == "pay_mana" => Choice::AutoPay,
            None => t.options()[0].clone(),
        };
        t.submit(c);
    }
    panic!("no end: {:?}", t.kind());
}

/// The option with this text, if there is one.
pub fn with(t: &Table, text: &str) -> Option<Choice> {
    let at = offered(t).iter().position(|o| o.contains(text))?;
    Some(t.options()[at].clone())
}

/// Two of the same name find two cards.
#[test]
fn clarion_ultimatum() {
    let mut t = setup_and(
        (
            &["Grizzly Bears", "Grizzly Bears", "Hill Giant"],
            &["Clarion Ultimatum"],
        ),
        (&[], &[]),
        &["Craw Wurm"],
    )
    .on_top(
        A,
        &[
            "Grizzly Bears",
            "Grizzly Bears",
            "Grizzly Bears",
            "Hill Giant",
            "Craw Wurm",
        ],
    )
    .start();
    t.cast(A, "Clarion Ultimatum", &[]);
    answer(&mut t, &["Grizzly Bears", "Hill Giant", "Forest"]);
    assert_eq!((mine(&t, A, "Grizzly Bears"), mine(&t, A, "Hill Giant")), (4, 2));
    assert!(!t.lives("Craw Wurm"));
}

/// Vanishing 3, unless the creature that it copies has vanishing itself.
#[test]
fn flesh_duplicate() {
    for (of, time) in [("Hill Giant", 3), ("Keldon Marauders", 2)] {
        let mut t = duel((&[], &["Flesh Duplicate"]), (&[of], &[]));
        t.cast(A, "Flesh Duplicate", &[]);
        answer(&mut t, &[of, "Yes"]);
        let mut all = t.all_on_field(of);
        all.retain(|id| t.game.controller(*id) == Some(A));
        let n: u32 = t.game.object(all[0]).unwrap().counters.values().sum();
        assert_eq!(n, time, "{of}");
    }
}

/// Exactly two are spared from the legend rule, never three.
#[test]
fn brothers_yamazaki() {
    let name = "Brothers Yamazaki";
    let mut t = duel((&[name], &[name, name]), (&[], &[]));
    t.cast_and_resolve(A, name, &[]);
    assert_eq!(mine(&t, A, name), 2);
    for id in t.all_on_field(name) {
        assert_eq!(t.game.characteristics(id).unwrap().power, Some(4));
    }
    t.cast(A, name, &[]);
    answer(&mut t, &[name]);
    assert_eq!((mine(&t, A, name), t.pt(name)), (1, (2, 1)));
}

/// Two players have to be attacked, one by each of them.
#[test]
fn canal_courier() {
    for (other, free) in [(B, false), (C, true)] {
        let mut t = setup((&["Canal Courier", "Grizzly Bears"], &[]), (&["Hill Giant"], &[]))
            .players(3)
            .start();
        t.go_to_attackers();
        for (name, p) in [("Canal Courier", B), ("Grizzly Bears", other)] {
            let (attacker, defender) = (t.on_field(name), Target::Player(p));
            t.submit(Choice::Attack { attacker, defender });
        }
        t.until(|t| *t.kind() == DecisionKind::DeclareBlockers || t.game.step() == Step::EndCombat);
        let (attacker, blocker) = (t.on_field("Canal Courier"), t.all_on_field("Hill Giant"));
        let blocks = |blocker| t.options().contains(&Choice::Block { blocker, attacker });
        assert_eq!(blocker.into_iter().any(blocks), !free, "{other:?}");
    }
}

/// Lands, then artifacts, then creatures: an artifact creature that phased out
/// no longer counts as a creature (ruling).
#[test]
fn equipoise() {
    let mut t = setup((&["Equipoise"], &[]), (&["Ornithopter", "Hill Giant"], &[])).start();
    t.until(|t| t.game.turn() == 3 && t.asked() == "choose_target");
    t.submit(Choice::Target(Target::Player(B)));
    answer(&mut t, &["Ornithopter", "Hill Giant"]);
    assert!(!t.lives("Ornithopter") && !t.lives("Hill Giant"));
}

#[test]
fn giant_oyster() {
    let mut t = duel((&["Giant Oyster"], &[]), (&["Craw Wurm"], &[]));
    t.go_to_turn(2, Step::BeginCombat);
    t.attack_what(Target::Player(A), &["Craw Wurm"]);
    t.go_to_turn(3, Step::Upkeep);
    let wurm = t.target("Craw Wurm");
    t.activate(A, "Giant Oyster", &[wurm]);
    t.resolve_all();
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.pt("Craw Wurm"), (5, 3));
    t.until(|t| t.game.turn() == 5 && (t.asked() != "priority" || t.game.step() == Step::Upkeep));
    assert!(t.game.object(t.on_field("Craw Wurm")).unwrap().tapped);
    pick(&mut t, "Giant Oyster");
    t.to(Step::PrecombatMain);
}

/// Whatever the creature would do as it enters, it enters as Essence of the Wild.
#[test]
fn essence_of_the_wild() {
    let name = "Essence of the Wild";
    let mut t = duel(
        (&[name, "Hill Giant"], &["Triskelion", "Clone", "Elvish Visionary"]),
        (&["Craw Wurm"], &[]),
    );
    for (card, n) in [("Triskelion", 2), ("Clone", 3), ("Elvish Visionary", 4)] {
        let hand = t.hand_size(A);
        t.cast(A, card, &[]);
        answer(&mut t, &["Craw Wurm", "Yes"]);
        assert_eq!((mine(&t, A, name), t.hand_size(A)), (n, hand - 1), "{card}");
    }
    for id in t.all_on_field(name) {
        assert!(t.game.object(id).unwrap().counters.is_empty());
    }
}

/// All of them go to one creature that they can all be attached to, also to one
/// of an opponent (ruling).
#[test]
fn fumble() {
    let mut t = duel(
        (&[], &["Fumble"]),
        (&["Hill Giant", "Craw Wurm", "Bonesplitter"], &["Holy Strength"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    let (giant, wurm) = (t.target("Hill Giant"), t.on_field("Craw Wurm"));
    t.activate(B, "Bonesplitter", &[giant]);
    t.resolve_all();
    t.cast_and_resolve(B, "Holy Strength", &[giant]);
    t.cast(A, "Fumble", &[giant]);
    answer(&mut t, &["Craw Wurm"]);
    for name in ["Bonesplitter", "Holy Strength"] {
        let id = t.on_field(name);
        assert_eq!(t.game.controller(id), Some(A), "{name}");
        assert_eq!(t.game.object(id).unwrap().attached_to, Some(wurm), "{name}");
    }
    assert!(t.holds(B, "Hill Giant"));
    assert_eq!(t.pt("Craw Wurm"), (9, 6));
}

/// It can be refused and comes again with the next loss, until a card was cast.
#[test]
fn emet_selch() {
    let mut t = setup(
        (&["Emet-Selch of the Third Seat"], &["Shock", "Shock", "Shock"]),
        (&[], &[]),
    )
    .start();
    let me = Choice::Target(Target::Player(B));
    for (yes, life, exiled) in [(false, 18, 0), (true, 14, 1)] {
        t.cast(A, "Shock", &[Target::Player(B)]);
        play(&mut t, |t| {
            let aimed = Some(me.clone()).filter(|c| t.options().contains(c));
            aimed.or_else(|| with(t, if yes { "Yes" } else { "No" }))
        });
        assert_eq!((t.life(B), t.game.exile().len()), (life, exiled));
    }
}

/// What the dead creature's controller has in the graveyard, the creature too.
#[test]
fn burn_away() {
    let mut t = setup_and((&[], &["Burn Away"]), (&["Hill Giant"], &[]), &["Craw Wurm"]);
    t.seat(B).graveyard = vec!["Craw Wurm".into()];
    let mut t = t.start();
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Burn Away", &[giant]);
    t.resolve_all();
    assert!(t.game.player(B).graveyard.is_empty() && t.in_exile("Hill Giant") && t.in_exile("Craw Wurm"));
    assert!(t.in_graveyard(A, "Burn Away"));
}

/// Everybody pays first, then all Squirrels come.
#[test]
fn liege_of_the_hollows() {
    let mut t = duel((&["Liege of the Hollows"], &["Murder"]), (&[], &[]));
    let liege = t.target("Liege of the Hollows");
    t.cast(A, "Murder", &[liege]);
    t.resolve();
    play(&mut t, |t| {
        let x = if t.asked_player() == A { 2 } else { 5 };
        (t.asked() == "choose_x").then_some(Choice::Number(x))
    });
    assert_eq!((mine(&t, A, "Squirrel"), mine(&t, B, "Squirrel")), (2, 5));
}

#[test]
fn lightform() {
    let mut t = duel((&[], &["Lightform"]), (&[], &["Disenchant"]));
    t.cast(A, "Lightform", &[]);
    t.resolve_all();
    let form = t.on_field("Lightform");
    let host = t.game.object(form).unwrap().attached_to;
    let Some(host) = host else { panic!() };
    let c = t.game.characteristics(host).unwrap();
    assert!(c.has(&Keyword::Flying) && c.has(&Keyword::Lifelink));
    assert_eq!((c.power, c.toughness), (Some(2), Some(2)));
}

/// One creature spell, for no mana.
#[test]
fn idol_of_endurance() {
    let mut t = setup_and(
        (&[], &["Idol of Endurance", "Disenchant"]),
        (&[], &[]),
        &["Grizzly Bears", "Gray Ogre", "Craw Wurm"],
    );
    t.seat(A).graveyard = vec!["Grizzly Bears".into(), "Gray Ogre".into(), "Craw Wurm".into()];
    let mut t = t.start();
    t.cast_and_resolve(A, "Idol of Endurance", &[]);
    t.resolve_all();
    assert_eq!(
        (names_in(&t, A), t.game.exile().len()),
        (vec!["Craw Wurm".to_string()], 2)
    );
    assert!(!t.castable("Gray Ogre"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.activate(A, "Idol of Endurance", &[]);
    t.resolve_all();
    let free = untapped(&t, A);
    cast_from_anywhere(&mut t, "Gray Ogre");
    play(&mut t, |_| None);
    assert_eq!((t.lives("Gray Ogre"), untapped(&t, A)), (true, free));
    assert!(!t.castable("Grizzly Bears"), "only one");
}

/// X is twice the counters minus 2, so what was last paid (ruling).
#[test]
fn heart_of_bogardan() {
    let mut t = duel((&["Heart of Bogardan"], &[]), (&["Hill Giant", "Gray Ogre"], &[]));
    t.go_to_turn(3, Step::Upkeep);
    answer(&mut t, &["Yes"]);
    assert!(t.lives("Heart of Bogardan"));
    t.go_to_turn(5, Step::Upkeep);
    play(&mut t, |t| {
        let first = [Choice::No, Choice::Target(Target::Player(B))];
        first.into_iter().find(|c| t.options().contains(c))
    });
    assert!(!t.lives("Heart of Bogardan") && !t.lives("Gray Ogre") && t.lives("Hill Giant"));
    assert_eq!(t.life(B), 18);
}

/// With one card left the opponent has no choice: it goes to the hand.
#[test]
fn wake_to_slaughter() {
    for two in [false, true] {
        let mut t = setup_and((&[], &["Wake to Slaughter"]), (&[], &[]), &["Hill Giant", "Craw Wurm"]);
        t.seat(A).graveyard = vec!["Hill Giant".into(), "Craw Wurm".into()];
        let mut t = t.start();
        let (giant, wurm) = (dead(&t, A, "Hill Giant"), dead(&t, A, "Craw Wurm"));
        let targets: &[Target] = if two { &[giant, wurm] } else { &[giant] };
        t.cast(A, "Wake to Slaughter", targets);
        t.resolve();
        if two {
            assert_eq!(t.asked_player(), B);
            pick(&mut t, "Hill Giant");
            assert!(
                t.lives("Craw Wurm")
                    && t.game
                        .characteristics(t.on_field("Craw Wurm"))
                        .unwrap()
                        .has(&Keyword::Haste)
            );
            t.to(Step::End);
            t.resolve_all();
            assert!(t.in_exile("Craw Wurm"));
        }
        assert!(t.holds(A, "Hill Giant"));
    }
}

/// It also triggers if {0} is paid because of another card (ruling).
#[test]
fn shah_of_naar_isle() {
    for goblin in [false, true] {
        let mut t = duel(
            (
                if goblin { &["Thick-Skinned Goblin"] } else { &[] },
                &["Shah of Naar Isle"],
            ),
            (&[], &[]),
        );
        t.cast_and_resolve(A, "Shah of Naar Isle", &[]);
        t.go_to_turn(3, Step::Upkeep);
        let hand = t.hand_size(B);
        play(&mut t, |t| {
            (t.asked_player() == B).then(|| t.options().last().unwrap().clone())
        });
        assert!(t.lives("Shah of Naar Isle"));
        assert_eq!(t.hand_size(B), hand + 3, "{goblin}");
    }
}

/// It enters under the opponent's control, and not first under its owner's.
#[test]
fn sol_kanar() {
    let mut t = duel((&["Sol'Kanar the Tainted"], &[]), (&["Ajani's Welcome"], &[]));
    t.until(|t| t.game.step() == Step::End && !t.has_priority());
    while !t.has_priority() {
        let c = t.options().last().unwrap().clone();
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!(t.game.controller(t.on_field("Sol'Kanar the Tainted")), Some(B));
    assert_eq!(t.life(B), 21, "it entered under B's control");
}

/// First the cards that are left, then counters for the other draws (ruling).
#[test]
fn ormos() {
    let mut t = setup_and(
        (&["Ormos, Archive Keeper"], &["Shock", "Hill Giant", "Gray Ogre"]),
        (&[], &[]),
        &["Craw Wurm"],
    );
    t.seat(A).library = vec!["Craw Wurm".into(), "Craw Wurm".into()];
    let mut t = t.start();
    t.activate(A, "Ormos, Archive Keeper", &[]);
    play(&mut t, |_| None);
    assert_eq!((t.hand_size(A), t.pt("Ormos, Archive Keeper")), (2, (20, 20)));
}

/// X is the power that the exiled creature had (ruling).
#[test]
fn yannik() {
    let name = "Yannik, Scavenging Sentinel";
    let mut t = duel(
        (&["Hill Giant", "Craw Wurm"], &[name, "Giant Growth", "Shock"]),
        (&[], &[]),
    );
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Giant Growth", &[giant]);
    t.cast(A, name, &[]);
    t.resolve();
    play(&mut t, |t| {
        let one = with(t, "Hill Giant").or(with(t, "Craw Wurm"));
        one.or_else(|| t.options().last().cloned())
    });
    assert!(t.in_exile("Hill Giant"));
    assert_eq!(t.pt("Craw Wurm").0 + t.pt(name).0, 6 + 3 + 6);
}

/// It comes back at the end, also if Koya is gone, unless {3}{B} is paid.
#[test]
fn koya() {
    let name = "Koya, Death from Above";
    for pays in [false, true] {
        let mut t = duel((&[], &[name, "Shock"]), (&["Hill Giant"], &[]));
        t.cast(A, name, &[]);
        answer(&mut t, &["Hill Giant"]);
        assert!(t.in_exile("Hill Giant"));
        let koya = t.target(name);
        t.cast_and_resolve(A, "Shock", &[koya]);
        t.go_to_turn(1, Step::End);
        answer(&mut t, if pays { &["Yes"] } else { &["No"] });
        assert_eq!(t.lives("Hill Giant"), !pays);
        t.go_to_turn(2, Step::End);
        assert_eq!(t.lives("Hill Giant"), !pays);
    }
}

/// Only what an effect discards can go on the library (ruling).
#[test]
fn library_of_leng() {
    let mut t = duel(
        (&["Library of Leng", "Patchwork Gnomes"], &["Hill Giant", "Craw Wurm"]),
        (&[], &["Mind Rot"]),
    );
    pick(&mut t, "Patchwork Gnomes");
    while !t.has_priority() {
        let at = offered(&t).iter().position(|o| o.contains("Hill Giant")).unwrap_or(0);
        t.submit(t.options()[at].clone());
    }
    assert!(t.in_graveyard(A, "Hill Giant"));
    t.resolve_all();
    let library = t.game.player(A).library.len();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Mind Rot", &[Target::Player(A)]);
    play(&mut t, |_| None);
    assert!(!t.in_graveyard(A, "Craw Wurm") && !t.holds(A, "Craw Wurm"));
    assert_eq!(t.game.player(A).library.len(), library + 1);
}

/// A Ninja keeps it; from anybody else the creature's controller gets it.
#[test]
fn shuriken() {
    for (who, goes) in [("Hill Giant", B), ("Ninja of the Deep Hours", A)] {
        let mut t = duel((&["Shuriken", who], &[]), (&["Grizzly Bears"], &[]));
        let (host, bear) = (t.target(who), t.target("Grizzly Bears"));
        t.activate(A, "Shuriken", &[host]);
        t.resolve_all();
        t.activate(A, who, &[bear]);
        t.whatever();
        t.resolve_all();
        let it = t.on_field("Shuriken");
        assert!(t.game.object(it).unwrap().attached_to.is_none() && !t.lives("Grizzly Bears"));
        assert_eq!(t.game.controller(it), Some(goes), "{who}");
    }
}

/// Its type is also the token's name (rule 111.4).
#[test]
fn riptide_replicator() {
    let mut t = duel((&["Sol Ring"], &["Riptide Replicator"]), (&[], &[]));
    cast_x(&mut t, "Riptide Replicator", 3, &[]);
    t.resolve();
    while !t.has_priority() {
        let at = offered(&t)
            .iter()
            .position(|o| o.contains("red") || o.contains("Goblin"))
            .unwrap_or(0);
        t.submit(t.options()[at].clone());
    }
    t.go_to_turn(3, Step::PrecombatMain);
    t.activate(A, "Riptide Replicator", &[]);
    t.resolve_all();
    let token = t
        .game
        .battlefield()
        .iter()
        .copied()
        .find(|id| t.game.characteristics(*id).unwrap().is(CardType::Creature))
        .unwrap();
    let c = t.game.characteristics(token).unwrap();
    assert_eq!(
        (t.game.name(token).as_str(), c.power, c.toughness),
        ("Goblin", Some(3), Some(3))
    );
}

/// Only who attacked you in their last turn.
#[test]
fn weathered_sentinels() {
    for attacked in [false, true] {
        let mut t = duel((&["Weathered Sentinels"], &[]), (&["Grizzly Bears"], &[]));
        t.go_to_turn(2, Step::BeginCombat);
        if attacked {
            t.attack_what(Target::Player(A), &["Grizzly Bears"]);
        }
        t.go_to_turn(3, Step::BeginCombat);
        t.until(|t| {
            t.asked() != "priority" || t.game.step() == Step::EndCombat || t.game.step() == Step::PostcombatMain
        });
        assert_eq!(says(&t, "Weathered Sentinels"), attacked);
    }
}

#[test]
fn knollspine_invocation() {
    let mut t = duel(
        (&["Knollspine Invocation"], &["Grizzly Bears", "Craw Wurm"]),
        (&[], &[]),
    );
    pick(&mut t, "Knollspine Invocation");
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_x" => Choice::Number(2),
            "choose_target" => Choice::Target(Target::Player(B)),
            "pay_mana" => Choice::AutoPay,
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    t.resolve_all();
    assert!(t.in_graveyard(A, "Grizzly Bears") && t.holds(A, "Craw Wurm"));
    assert_eq!(t.life(B), 18);
}

#[test]
#[ignore = "engine: what was chosen as an additional cost is forgotten"]
fn liquid_fire() {
    let mut t = duel((&[], &["Liquid Fire"]), (&["Craw Wurm"], &[]));
    let giant = t.target("Craw Wurm");
    t.submit(Choice::Cast(t.in_hand(A, "Liquid Fire")));
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => Choice::Target(giant),
            "pay_mana" => Choice::AutoPay,
            _ => Choice::Number(2),
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!(
        (t.life(B), t.game.object(t.on_field("Craw Wurm")).unwrap().damage),
        (17, 2)
    );
}

/// A copy comes even if the spell was countered, and a permanent gets twice the X.
#[test]
fn unbound_flourishing() {
    let mut t = duel(
        (&["Unbound Flourishing"], &["Blaze", "Endless One", "Walking Ballista"]),
        (&[], &["Cancel"]),
    );
    cast_x(&mut t, "Blaze", 2, &[Target::Player(B)]);
    let blaze = t.game.stack()[0].id;
    t.cast(B, "Cancel", &[Target::Object(blaze)]);
    play(&mut t, |_| None);
    assert_eq!((t.life(B), t.in_graveyard(A, "Blaze")), (18, true), "only the copy");
    cast_x(&mut t, "Endless One", 2, &[]);
    play(&mut t, |_| None);
    assert_eq!(t.pt("Endless One"), (4, 4));
    cast_x(&mut t, "Walking Ballista", 3, &[]);
    play(&mut t, |_| None);
    assert_eq!(t.pt("Walking Ballista"), (6, 6));
}

/// It knows with what mana this cost was paid.
#[test]
fn protective_sphere() {
    let mut t = duel(
        (&["Protective Sphere"], &[]),
        (&["Hill Giant", "Grizzly Bears", "Ornithopter"], &[]),
    );
    t.go_to_turn(2, Step::BeginCombat);
    t.give_priority(A);
    pick(&mut t, "Protective Sphere");
    while !t.has_priority() {
        let c = with(&t, "Mountain")
            .or(with(&t, "Hill Giant"))
            .unwrap_or(t.options()[0].clone());
        t.submit(c);
    }
    play(&mut t, |t| {
        assert!(!says(t, "Grizzly Bears") && !says(t, "Ornithopter"), "{:?}", offered(t));
        with(t, "Hill Giant")
    });
    t.attack_what(Target::Player(A), &["Hill Giant", "Grizzly Bears"]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(A), 20 - 1 - 2);
}

/// Each of them is another player; with two players nobody gets the Treasures.
#[test]
fn gluntch() {
    for n in [2, 3] {
        let mut t = setup((&["Gluntch, the Bestower"], &[]), (&["Hill Giant"], &[]));
        if n == 3 {
            t = t.players(3);
        }
        let mut t = t.start();
        let hand = t.hand_size(A);
        t.until(|t| t.game.step() == Step::End && !t.has_priority());
        let mut i = 0;
        play(&mut t, |t| {
            if !t.asked().contains("choose") || t.asked() == "choose_object" || !says(t, "Player") {
                return None;
            }
            i += 1;
            let want = [B, A, C][i.min(3) - 1];
            t.options().iter().find(|c| **c == Choice::Player(want)).cloned()
        });
        let power = |id: &ObjectId| t.game.characteristics(*id).unwrap().power;
        assert!(t.all_on_field("Hill Giant").iter().any(|id| power(id) == Some(5)));
        assert_eq!(t.hand_size(A), hand + 1);
        assert_eq!(t.all_on_field("Treasure").len(), if n == 3 { 2 } else { 0 });
    }
}

/// The second target is of the damaged player's cards, chosen as the evidence
/// has been collected.
#[test]
fn memory_vampire() {
    let mut t = setup_and(
        (&["Memory Vampire"], &[]),
        (&[], &[]),
        &["Craw Wurm", "Hill Giant", "Forest", "Gray Ogre"],
    );
    t.seat(A).graveyard = vec!["Craw Wurm".into(), "Craw Wurm".into()];
    t.seat(B).graveyard = vec!["Hill Giant".into(), "Forest".into()];
    let mut t = t.start();
    t.attack(&["Memory Vampire"]);
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(Target::Player(B)));
    play(&mut t, |t| {
        with(t, "Yes").or(with(t, "Hill Giant")).or(with(t, "Craw Wurm"))
    });
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
    assert_eq!((t.life(B), t.game.player(B).graveyard.len()), (16, 5));
}

/// The creature's last power counts if the Aura, or the creature, is gone (ruling).
#[test]
fn bind_the_monster() {
    for answer in ["", "Disenchant", "Unsummon"] {
        let mut t = duel(
            (&[], &["Bind the Monster"]),
            (&["Craw Wurm"], &["Disenchant", "Unsummon"]),
        );
        let wurm = t.target("Craw Wurm");
        t.cast(A, "Bind the Monster", &[wurm]);
        t.resolve();
        if !answer.is_empty() {
            let to = if answer == "Unsummon" {
                wurm
            } else {
                t.target("Bind the Monster")
            };
            t.cast(B, answer, &[to]);
        }
        t.resolve_all();
        assert_eq!(t.life(A), 14, "{answer}");
    }
}

/// So many counters as it had, of both kinds together.
#[test]
#[ignore = "card: no counters come"]
fn dismantle() {
    let mut t = duel((&["Ornithopter"], &["Dismantle"]), (&[], &["Triskelion"]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Triskelion", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    let it = t.target("Triskelion");
    t.cast(A, "Dismantle", &[it]);
    play(&mut t, |t| with(t, "+1/+1"));
    assert_eq!((t.pt("Ornithopter"), t.lives("Triskelion")), ((3, 5), false));
}

/// It has the numbers and types of the last creature card, which are counted in exile.
#[test]
fn duplicant() {
    let mut t = duel(
        (&["Forest"], &["Duplicant", "Shock"]),
        (&["Hill Giant", "Grizzly Bears", "Keldon Warlord"], &[]),
    );
    t.cast(A, "Duplicant", &[]);
    play(&mut t, |t| with(t, "Keldon Warlord").or(with(t, "Yes")));
    let c = t.game.characteristics(t.on_field("Duplicant")).unwrap().clone();
    assert!(["Shapeshifter", "Barbarian"].iter().all(|w| c.subtypes.contains(*w)));
    assert_eq!(t.pt("Duplicant"), (2, 2), "what B controls now");
    let bear = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Shock", &[bear]);
    assert_eq!(t.pt("Duplicant"), (1, 1));
}

/// The commander tax is paid although the mana cost is not (ruling).
#[test]
fn geode_golem() {
    let name = "Isamaru, Hound of Konda";
    let mut t = setup_and((&["Geode Golem"], &[]), (&[], &["Shock", "Shock"]), &[name])
        .commanders(A, &[name])
        .start();
    t.cast_commander(A, name);
    t.resolve_all();
    let dog = t.target(name);
    t.cast(B, "Shock", &[dog]);
    play(&mut t, |t| with(t, "Yes"));
    assert!(t.in_command(A, name).is_some());
    t.attack(&["Geode Golem"]);
    let free = untapped(&t, A);
    t.until(|t| t.life(B) == 15);
    play(&mut t, |t| with(t, name).or(with(t, "Yes")));
    assert_eq!((t.lives(name), free - untapped(&t, A)), (true, 2));
}

/// How many lands this player could still tap.
pub fn untapped(t: &Table, p: PlayerId) -> usize {
    let is_land = |id: ObjectId| t.game.characteristics(id).unwrap().is(CardType::Land);
    let all = t.game.battlefield().iter().copied();
    let mine = all.filter(|id| t.game.controller(*id) == Some(p) && is_land(*id));
    mine.filter(|id| !t.game.object(*id).unwrap().tapped).count()
}

/// An exchange that can't be completed does nothing (rule 702.65b).
#[test]
#[ignore = "card: it enters although there is nothing to exchange it with"]
fn arcanum_wings() {
    for gone in [false, true] {
        let mut t = duel(
            (&["Hill Giant"], &["Arcanum Wings", "Holy Strength"]),
            (&[], &["Disenchant"]),
        );
        let giant = t.target("Hill Giant");
        t.cast_and_resolve(A, "Arcanum Wings", &[giant]);
        t.activate(A, "Arcanum Wings", &[]);
        if gone {
            let wings = t.target("Arcanum Wings");
            t.cast(B, "Disenchant", &[wings]);
        }
        play(&mut t, |t| with(t, "Holy Strength").or(with(t, "Yes")));
        assert_eq!(
            (t.lives("Holy Strength"), t.holds(A, "Arcanum Wings")),
            (!gone, !gone),
            "{gone}"
        );
        assert_eq!(t.pt("Hill Giant"), if gone { (3, 3) } else { (4, 5) });
    }
}

/// What blocked it goes too, even if it has left already (ruling).
#[test]
fn vortex_elemental() {
    for gone in [false, true] {
        let mut t = duel((&["Vortex Elemental"], &[]), (&["Hill Giant", "Craw Wurm"], &["Shock"]));
        t.attack(&["Vortex Elemental"]);
        t.block(&[("Hill Giant", "Vortex Elemental")]);
        let shuffle = t.activations("Vortex Elemental")[0].clone();
        t.submit(shuffle);
        while !t.has_priority() {
            t.submit(Choice::AutoPay);
        }
        if gone {
            let it = t.target("Vortex Elemental");
            t.cast(B, "Shock", &[it]);
        }
        t.resolve_all();
        assert!(!t.lives("Hill Giant") && !t.in_graveyard(B, "Hill Giant") && t.lives("Craw Wurm"));
        assert_eq!(t.in_graveyard(A, "Vortex Elemental"), gone);
    }
}

/// If both die at once the other one is exiled (ruling).
#[test]
fn void_maw() {
    let mut t = duel(
        (&["Void Maw"], &["Shock"]),
        (&["Hill Giant", "Grizzly Bears"], &["Damnation"]),
    );
    let bear = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Shock", &[bear]);
    assert!(t.in_exile("Grizzly Bears"));
    t.activate(A, "Void Maw", &[]);
    play(&mut t, |t| with(t, "Grizzly Bears"));
    assert!(t.in_graveyard(B, "Grizzly Bears"));
    assert_eq!(t.pt("Void Maw"), (6, 7));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Damnation", &[]);
    assert!(t.in_exile("Hill Giant") && t.in_graveyard(A, "Void Maw"));
}

/// The second target gains it although the first one no longer has it (ruling).
#[test]
fn phyrexian_splicer() {
    let mut t = duel(
        (&["Phyrexian Splicer", "Hill Giant"], &["Shock"]),
        (&["Wind Drake"], &[]),
    );
    let (drake, giant) = (t.target("Wind Drake"), t.target("Hill Giant"));
    pick(&mut t, "Phyrexian Splicer");
    let mut next = [drake, giant].into_iter();
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => Choice::Target(next.next().unwrap()),
            "pay_mana" => Choice::AutoPay,
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    t.cast(A, "Shock", &[drake]);
    t.resolve_all();
    let c = t.game.characteristics(t.on_field("Hill Giant")).unwrap();
    assert!(c.has(&Keyword::Flying) && !t.lives("Wind Drake"));
}

/// The copy's counter goes to the creature tapped for the first one (ruling).
#[test]
fn swallow_whole() {
    let mut t = duel(
        (&["Hill Giant"], &["Swallow Whole", "Twincast"]),
        (&["Craw Wurm", "Grizzly Bears"], &[]),
    );
    t.go_to_turn(2, Step::BeginCombat);
    t.attack_what(Target::Player(A), &["Craw Wurm", "Grizzly Bears"]);
    t.go_to_turn(3, Step::PrecombatMain);
    let wurm = t.target("Craw Wurm");
    t.cast(A, "Swallow Whole", &[wurm]);
    while !t.has_priority() {
        t.whatever();
    }
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Twincast", &[spell]);
    play(&mut t, |t| with(t, "Yes").or(with(t, "Grizzly Bears")));
    assert!(t.in_exile("Craw Wurm") && t.in_exile("Grizzly Bears"));
    assert_eq!(t.pt("Hill Giant"), (5, 5));
}

/// A single target moves to the creature, if that is a legal one.
#[test]
fn captured_by_the_consulate() {
    let mut t = duel(
        (&["Sol Ring"], &["Captured by the Consulate"]),
        (&["Hill Giant"], &["Shock", "Naturalize"]),
    );
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Captured by the Consulate", &[giant]);
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.resolve_all();
    assert_eq!(
        (t.life(A), t.game.object(t.on_field("Hill Giant")).unwrap().damage),
        (20, 2)
    );
    let ring = t.target("Sol Ring");
    t.cast(B, "Naturalize", &[ring]);
    t.resolve_all();
    assert!(!t.lives("Sol Ring") && t.lives("Captured by the Consulate"));
}

/// Only morph costs rise, not the cost to cast it or to turn up a manifested one.
#[test]
fn exiled_doomsayer() {
    let mut t = setup_and(
        (&["Exiled Doomsayer"], &["Exalted Angel", "Lightform"]),
        (&[], &[]),
        &["Grizzly Bears"],
    )
    .on_top(A, &["Grizzly Bears"])
    .start();
    let free = untapped(&t, A);
    t.cast_by(A, "Exalted Angel", "morph");
    t.resolve_all();
    assert_eq!(free - untapped(&t, A), 3);
    t.cast(A, "Lightform", &[]);
    t.resolve_all();
    t.go_to_turn(3, Step::PrecombatMain);
    for (name, cost) in [("Exalted Angel", 6), ("Grizzly Bears", 2)] {
        let free = untapped(&t, A);
        let id = t
            .game
            .battlefield()
            .iter()
            .copied()
            .find(|id| t.game.db().card(t.game.object(*id).unwrap().card).name == name)
            .unwrap();
        let up = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::Special { object: o, .. } if *o == id))
            .unwrap()
            .clone();
        t.submit(up);
        play(&mut t, |_| None);
        assert_eq!(free - untapped(&t, A), cost, "{name}");
    }
}

/// Each owner plots it and can cast it later.
#[test]
fn mohiam() {
    let mut t = setup_and(
        (&["Mohiam, Imperial Truthsayer"], &[]),
        (&[], &[]),
        &["Craw Wurm", "Hill Giant", "Forest"],
    )
    .on_top(A, &["Craw Wurm", "Craw Wurm"])
    .on_top(B, &["Hill Giant", "Forest"])
    .start();
    t.until(|t| t.game.step() == Step::End && !t.has_priority());
    play(&mut t, |t| with(t, "Yes"));
    assert_eq!((t.life(A), t.life(B)), (14, 16));
    t.go_to_turn(2, Step::PrecombatMain);
    cast_from_anywhere(&mut t, "Hill Giant");
    t.resolve_all();
    assert_eq!(mine(&t, B, "Hill Giant"), 1);
}

/// All mana values together that were exiled to craft it.
#[test]
#[ignore = "engine: the card used to craft it is not known"]
fn jade_seedstones() {
    let mut t = duel((&["Jade Seedstones", "Hill Giant"], &[]), (&[], &[]));
    pick(&mut t, "Jade Seedstones");
    while !t.has_priority() {
        let c = if t.asked() == "pay_mana" {
            Choice::AutoPay
        } else {
            with(&t, "Hill Giant").unwrap_or(t.options()[0].clone())
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!((t.life(A), t.lives("Jadeheart Attendant")), (24, true));
}

/// One card each turn, for which nothing is paid.
#[test]
fn planetarium() {
    let name = "Planetarium of Wan Shi Tong";
    let mut t = setup_and(
        (&[name, "Viscera Seer", "Ornithopter"], &[]),
        (&[], &[]),
        &["Craw Wurm"],
    )
    .on_top(A, &["Craw Wurm", "Craw Wurm", "Craw Wurm"])
    .start();
    t.activate(A, name, &[]);
    play(&mut t, |t| with(t, "Top").or(with(t, "Yes")).or(with(t, "Cast")));
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
    pick(&mut t, "Viscera Seer");
    while !t.has_priority() {
        let c = with(&t, "Ornithopter").unwrap_or(t.options()[0].clone());
        t.submit(c);
    }
    play(&mut t, |t| with(t, "Top").or(with(t, "Yes")).or(with(t, "Cast")));
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
}

/// It turns over before the spell resolves (ruling).
#[test]
fn voltaic_visionary() {
    let mut t = setup_and((&["Voltaic Visionary"], &[]), (&[], &[]), &["Hill Giant"])
        .on_top(A, &["Hill Giant"])
        .start();
    t.activate(A, "Voltaic Visionary", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 18);
    cast_from_anywhere(&mut t, "Hill Giant");
    while !t.has_priority() {
        t.submit(Choice::AutoPay);
    }
    t.resolve();
    assert!(t.lives("Volt-Charged Berserker") && !t.lives("Hill Giant"));
}

/// The Aura goes instead of the land, also for lethal damage (ruling).
#[test]
fn harmonious_emergence() {
    for with in ["Lightning Blast", "Stone Rain"] {
        let mut t = duel((&[], &["Harmonious Emergence"]), (&[], &[with, with, "Stone Rain"]));
        let land = Target::Object(t.all_on_field("Forest")[0]);
        t.cast_and_resolve(A, "Harmonious Emergence", &[land]);
        t.go_to_turn(2, Step::PrecombatMain);
        let lands = t.all_on_field("Forest").len();
        t.cast_and_resolve(B, with, &[land]);
        if with == "Lightning Blast" {
            assert!(t.lives("Harmonious Emergence"));
            t.cast_and_resolve(B, with, &[land]);
        }
        assert!(t.in_graveyard(A, "Harmonious Emergence"), "{with}");
        assert_eq!(t.all_on_field("Forest").len(), lands, "{with}");
        t.cast_and_resolve(B, "Stone Rain", &[land]);
        assert_eq!(t.all_on_field("Forest").len(), lands, "indestructible this turn");
    }
}

/// Without the stack, whenever its controller has priority (ruling).
#[test]
fn lost_in_thought() {
    let mut t = setup_and((&[], &["Lost in Thought"]), (&["Prodigal Sorcerer"], &[]), &["Shock"]);
    t.seat(B).graveyard = vec!["Shock".into(); 4];
    let mut t = t.start();
    let tim = t.target("Prodigal Sorcerer");
    t.cast_and_resolve(A, "Lost in Thought", &[tim]);
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.activations("Prodigal Sorcerer").is_empty());
    let out = with(&t, "Lost in Thought").unwrap();
    t.submit(out);
    while !t.has_priority() {
        t.whatever();
    }
    assert_eq!((t.game.player(B).graveyard.len(), t.game.stack().len()), (1, 0));
    t.activate(B, "Prodigal Sorcerer", &[Target::Player(A)]);
    t.resolve_all();
    assert_eq!(t.life(A), 19);
    t.go_to_turn(4, Step::PrecombatMain);
    assert!(t.activations("Prodigal Sorcerer").is_empty());
}

/// Two turns, also for what comes later; triggered abilities still find targets.
#[test]
fn peace_talks() {
    let mut t = duel(
        (&["Hill Giant"], &["Peace Talks", "Shock"]),
        (&[], &["Raging Goblin", "Flametongue Kavu", "Shock"]),
    );
    t.cast_and_resolve(A, "Peace Talks", &[]);
    assert!(!t.castable("Shock"));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Raging Goblin", &[]);
    assert!(!t.castable("Shock"));
    t.cast(B, "Flametongue Kavu", &[]);
    play(&mut t, |t| with(t, "Hill Giant"));
    assert!(!t.lives("Hill Giant"));
    t.to(Step::BeginCombat);
    t.until(|t| *t.kind() == DecisionKind::DeclareAttackers || t.game.turn() == 3);
    assert!(t.game.turn() == 3 || !says(&t, "Raging Goblin"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.castable("Shock"));
}

/// What was chosen as it was cast is known on the battlefield.
#[test]
#[ignore = "engine: what was chosen as an additional cost is forgotten"]
fn caller_of_the_hunt() {
    let mut t = duel(
        (&["Grizzly Bears", "Runeclaw Bear"], &["Caller of the Hunt"]),
        (&["Ashcoat Bear", "Hill Giant"], &[]),
    );
    t.cast(A, "Caller of the Hunt", &[]);
    while !t.has_priority() {
        pick(&mut t, "Bear");
    }
    t.resolve_all();
    assert_eq!(t.pt("Caller of the Hunt"), (3, 3));
}

/// Each creature has its own amount.
#[test]
#[ignore = "engine: \"whom\" in a condition of an amount is nobody"]
fn kaerveks_hex_and_tropical_storm() {
    for (card, field, left) in [
        (
            "Kaervek's Hex",
            ["Eager Cadet", "Grizzly Bears", "Craw Wurm", "Drudge Skeletons"],
            [false, false, true, true],
        ),
        (
            "Tropical Storm",
            [
                "Eager Cadet",
                "Wind Drake",
                "Merfolk of the Pearl Trident",
                "Suntail Hawk",
            ],
            [true, false, false, false],
        ),
    ] {
        let mut t = duel((&[], &[card]), (&field, &[]));
        if card == "Tropical Storm" {
            cast_x(&mut t, card, 1, &[]);
        } else {
            t.cast(A, card, &[]);
        }
        t.resolve_all();
        for (name, left) in field.iter().zip(left) {
            assert_eq!(t.lives(name), left, "{card}: {name}");
        }
        if card == "Kaervek's Hex" {
            assert_eq!(t.game.object(t.on_field("Craw Wurm")).unwrap().damage, 2);
        }
    }
}
