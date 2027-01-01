//! Rules that one single card brings with it: words that change everywhere,
//! creatures in piles, and mana of other players.

use crate::by_hand_more::*;
use crate::hand_written::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

const ME: Target = Target::Player(A);
const YOU: Target = Target::Player(B);

/// Colour words of permanents and of spells on the stack, for as long as it is
/// there.
#[test]
fn swirl_the_mists() {
    let theirs = ["Lightning Bolt", "Doom Blade", "Doom Blade", "Doom Blade", "Disenchant"];
    let mut t = duel(
        (&["White Knight", "Serra Angel", "Scathe Zombies"], &["Swirl the Mists"]),
        (&["Hill Giant", "Drudge Skeletons"], &theirs),
    );
    t.cast(A, "Swirl the Mists", &[]);
    answer(&mut t, &["red"]);
    let (knight, giant) = (t.target("White Knight"), t.target("Hill Giant"));
    let skeletons = t.target("Drudge Skeletons");
    let bolt = t.in_hand(B, "Lightning Bolt");
    t.give_priority(B);
    // Protection from red, and the other one destroys what isn't red.
    t.submit(Choice::Cast(bolt));
    assert!(!t.options().contains(&Choice::Target(knight)) && t.options().contains(&Choice::Target(giant)));
    t.submit(Choice::Target(giant));
    t.whatever();
    t.give_priority(B);
    let blade = t.in_hand(B, "Doom Blade");
    t.submit(Choice::Cast(blade));
    assert!(!t.options().contains(&Choice::Target(giant)) && t.options().contains(&Choice::Target(skeletons)));
    t.submit(Choice::Target(skeletons));
    t.whatever();
    t.resolve();
    assert!(!t.lives("Drudge Skeletons"));
    t.resolve_all();
    // Once it is gone, the spells say black again.
    let (angel, zombies) = (t.target("Serra Angel"), t.target("Scathe Zombies"));
    t.cast(B, "Doom Blade", &[angel]);
    t.cast(B, "Doom Blade", &[zombies]);
    let swirl = t.target("Swirl the Mists");
    t.cast(B, "Disenchant", &[swirl]);
    t.resolve_all();
    assert!(!t.lives("Swirl the Mists") && !t.lives("Serra Angel") && t.lives("Scathe Zombies"));
}

/// Its owner can't play it until their next turn, and everybody sees it.
#[test]
fn firestorm_phoenix() {
    let mut t = duel((&["Firestorm Phoenix"], &[]), (&[], &["Lightning Bolt"]));
    let phoenix = t.target("Firestorm Phoenix");
    t.cast_and_resolve(B, "Lightning Bolt", &[phoenix]);
    assert!(t.holds(A, "Firestorm Phoenix") && !t.castable("Firestorm Phoenix"));
    let seen = |t: &Table| {
        t.game
            .view(B)
            .looking_at
            .iter()
            .any(|c| c.now.name == "Firestorm Phoenix")
    };
    assert!(seen(&t));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.castable("Firestorm Phoenix") && !seen(&t));
}

#[test]
fn grifters_blade() {
    let mut t = duel(
        (&["Grizzly Bears", "Memnite"], &["Grifter's Blade"]),
        (&["Hill Giant"], &[]),
    );
    t.cast(A, "Grifter's Blade", &[]);
    while !t.has_priority() || !t.game.stack().is_empty() {
        if t.has_priority() {
            t.pass();
        } else {
            assert_eq!(t.options().len(), 2);
            pick(&mut t, "Bears");
        }
    }
    assert_eq!(t.pt("Grizzly Bears"), (3, 3));
}

/// The second one can't target what the first one is about.
#[test]
fn goblin_artisans() {
    let mut results = vec![];
    for seed in 0..20 {
        let all = ["Goblin Artisans", "Goblin Artisans"];
        let mut t = setup((&all, &["Ornithopter", "Shock"]), (&[], &[])).start_with(seed);
        t.cast(A, "Ornithopter", &[]);
        let spell = Target::Object(t.game.stack()[0].id);
        let goblins = t.all_on_field("Goblin Artisans");
        let one = t.activations_of(goblins[0])[0].clone();
        t.submit(one);
        t.submit(Choice::Target(spell));
        t.whatever();
        assert!(t.activations_of(goblins[1]).is_empty());
        let cards = t.hand_size(A);
        t.resolve_all();
        assert_eq!(t.hand_size(A) > cards, t.lives("Ornithopter"));
        results.push(t.lives("Ornithopter"));
    }
    assert!(results.contains(&true) && results.contains(&false));
}

/// Generic mana is colourless.
#[test]
fn elemental_resonance() {
    let mut t = duel((&["Hill Giant"], &["Elemental Resonance"]), (&[], &[]));
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Elemental Resonance", &[giant]);
    t.until(|t| t.game.turn() == 3 && t.game.step() == Step::PrecombatMain && t.game.stack().len() == 1);
    t.resolve_all();
    assert_eq!(t.game.player(A).mana.0, [0, 0, 0, 1, 0, 3]);
}

/// A spell can target such an artifact, but the Aura can't be put onto it.
/// Those that are there already stay.
#[test]
fn guardian_beast() {
    let field = ["Guardian Beast", "Howling Mine", "Mind Stone", "Ornithopter"];
    let theirs = [
        "Shatter",
        "Steal Artifact",
        "Steal Artifact",
        "Steal Artifact",
        "Warp Artifact",
    ];
    let mut t = duel((&field, &[]), (&["Icy Manipulator"], &theirs));
    let (mine_, stone) = (t.target("Howling Mine"), t.target("Mind Stone"));
    t.cast_and_resolve(B, "Shatter", &[mine_]);
    assert!(t.lives("Howling Mine"));
    t.go_to_turn(2, Step::PrecombatMain);
    let thopter = t.target("Ornithopter");
    t.cast_and_resolve(B, "Steal Artifact", &[thopter]);
    t.cast_and_resolve(B, "Steal Artifact", &[mine_]);
    assert_eq!(mine(&t, B, "Ornithopter"), 1);
    assert_eq!((mine(&t, B, "Howling Mine"), mine(&t, B, "Steal Artifact")), (0, 1));
    let beast = t.target("Guardian Beast");
    t.activate(B, "Icy Manipulator", &[beast]);
    t.resolve_all();
    t.cast_and_resolve(B, "Steal Artifact", &[mine_]);
    t.cast_and_resolve(B, "Warp Artifact", &[stone]);
    t.go_to_turn(4, Step::PrecombatMain);
    assert!(!t.object("Guardian Beast").tapped);
    assert_eq!(mine(&t, B, "Howling Mine"), 1);
    assert!(t.lives("Warp Artifact"));
}

/// Each of them only counts what was paid because of it.
#[test]
fn chorus_of_the_conclave() {
    for n in [1, 2] {
        let field = vec!["Chorus of the Conclave"; n];
        let mut t = duel((&field, &["Grizzly Bears"]), (&["Mirror Gallery"], &[]));
        let bears = t.in_hand(A, "Grizzly Bears");
        t.submit(Choice::Cast(bears));
        let mut left = [2, 1].into_iter();
        while !t.has_priority() {
            let c = match t.asked().as_str() {
                "pay_mana" => Choice::AutoPay,
                "pay_extra" => Choice::Number(if n == 1 { 3 } else { left.next().unwrap() }),
                _ => t
                    .options()
                    .iter()
                    .find(|c| matches!(c, Choice::No | Choice::Done))
                    .unwrap()
                    .clone(),
            };
            t.submit(c);
        }
        t.resolve_all();
        t.whatever();
        assert_eq!(counters(&t, "Grizzly Bears", "+1/+1"), 3, "{n}");
        assert_eq!(tapped(&t, A), 5);
    }
}

fn tap_for_mana(t: &mut Table, land: ObjectId) {
    let taps = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == land);
    let c = t.options().iter().find(taps).unwrap().clone();
    t.submit(c);
}

fn tapped(t: &Table, p: PlayerId) -> usize {
    let all = BASICS.iter().flat_map(|b| t.all_on_field(b));
    let of = |o: &Object| o.tapped && t.game.controller(o.id) == Some(p);
    all.filter(|id| t.game.object(*id).is_some_and(of)).count()
}

fn offered_yes(t: &Table) -> Choice {
    let yes = |c: &&Choice| !matches!(c, Choice::No | Choice::Done);
    t.options().iter().find(yes).unwrap().clone()
}

/// Only if it would destroy one of your lands.
#[test]
fn equinox() {
    let spells = ["Stone Rain", "Stone Rain", "Armageddon", "Shock", "Disenchant"];
    let mut t = duel((&["Darksteel Citadel"], &["Equinox"]), (&[], &spells));
    let plains = t.all_on_field("Plains")[0];
    t.cast_and_resolve(A, "Equinox", &[Target::Object(plains)]);
    t.go_to_turn(4, Step::PrecombatMain);
    let (mine, citadel) = (t.all_on_field("Island")[0], t.target("Darksteel Citadel"));
    let theirs = *t.all_on_field("Island").last().unwrap();
    for (spell, target, stopped) in [
        ("Stone Rain", Some(Target::Object(mine)), true),
        ("Stone Rain", Some(Target::Object(theirs)), false),
        ("Shock", Some(ME), false),
        ("Armageddon", None, true),
    ] {
        let mut t = t.clone();
        t.cast(B, spell, target.as_slice());
        t.give_priority(A);
        let ability = t.activations_of(plains)[0].clone();
        let id = t.game.stack()[0].id;
        t.submit(ability);
        t.submit(Choice::Target(Target::Object(id)));
        t.whatever();
        t.resolve();
        assert_eq!(t.game.stack().is_empty(), stopped, "{spell}");
    }
    t.cast(B, "Stone Rain", &[citadel]);
    t.give_priority(A);
    let (ability, id) = (t.activations_of(plains)[0].clone(), t.game.stack()[0].id);
    t.submit(ability);
    t.submit(Choice::Target(Target::Object(id)));
    t.whatever();
    t.resolve();
    assert_eq!(t.game.stack().len(), 1);
}

/// One mana of each colour at most.
#[test]
fn emblazoned_golem() {
    let mut t = duel((&[], &["Emblazoned Golem"]), (&[], &[]));
    let golem = t.in_hand(A, "Emblazoned Golem");
    t.submit(Choice::Cast(golem));
    let mut paid = 0;
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "pay_mana" => Choice::AutoPay,
            _ => {
                paid += 1;
                offered_yes(&t)
            }
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!((paid, t.pt("Emblazoned Golem"), tapped(&t, A)), (5, (6, 7), 7));
}

#[test]
fn the_best_of_both_worlds() {
    let mut t = duel(
        (&["Memnite"], &["The Best of Both Worlds"]),
        (&["Serra Angel", "Ornithopter"], &[]),
    );
    t.cast(A, "The Best of Both Worlds", &[]);
    t.until(|t| t.asked() == "choose_target");
    assert_eq!(t.options().len(), 1);
    choose(&mut t, "Serra Angel");
    t.resolve_all();
    let borg = t.now("Serra Angel");
    assert!(borg.is(CardType::Artifact) && borg.subtypes.iter().eq(["Borg"]) && t.pt("Serra Angel") == (5, 5));
    assert_eq!(mine(&t, A, "Serra Angel"), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    t.resolve_all();
    assert_eq!((t.pt("Serra Angel"), t.pt("Memnite")), ((7, 7), (3, 3)));
    t.go_to_turn(5, Step::PrecombatMain);
    t.resolve_all();
    assert!(!t.lives("The Best of Both Worlds") && mine(&t, B, "Serra Angel") == 1);
    assert_eq!((t.pt("Serra Angel"), t.pt("Memnite")), ((4, 4), (1, 1)));
}

/// A card that warp exiled counts as well as a creature, and it stays there.
#[test]
fn close_encounter() {
    let hand = ["Close Encounter", "Close Encounter", "Codecracker Hound"];
    let mut t = duel((&[], &hand), (&["Hill Giant", "Craw Wurm"], &[]));
    assert!(!t.castable("Close Encounter"));
    t.cast_by(A, "Codecracker Hound", "warp");
    finish(&mut t, true);
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(A);
    assert!(t.castable("Close Encounter") && !t.lives("Codecracker Hound"));
    let giant = t.target("Hill Giant");
    t.cast(A, "Close Encounter", &[giant]);
    assert_eq!(t.options().len(), 1);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.object("Hill Giant").damage, 2);
    assert!(t.in_exile("Codecracker Hound"));
}

/// It has everything that the card on top says, and its own ability.
#[test]
fn volraths_shapeshifter() {
    let mut s = setup(
        (&["Volrath's Shapeshifter"], &["Serra Angel", "Shock", "Mogg Fanatic"]),
        (&["Hill Giant"], &[]),
    );
    s.seat(A).graveyard = vec!["Hill Giant".into()];
    let mut t = s.start();
    let shifter = t
        .all_on_field("Hill Giant")
        .into_iter()
        .find(|id| t.game.controller(*id) == Some(A));
    let shifter = shifter.unwrap();
    let now = |t: &Table| t.game.characteristics(shifter).unwrap().clone();
    assert_eq!((now(&t).power, now(&t).toughness), (Some(3), Some(3)));
    assert_eq!(now(&t).colors, [Color::R].into());
    for (card, name) in [
        ("Serra Angel", "Serra Angel"),
        ("Shock", "Volrath's Shapeshifter"),
        ("Mogg Fanatic", "Mogg Fanatic"),
    ] {
        let discards = t.activations_of(shifter);
        assert_eq!(discards.len(), 1);
        t.submit(discards[0].clone());
        t.whatever();
        t.until(|t| t.game.stack().is_empty() || !t.has_priority());
        if !t.has_priority() {
            choose(&mut t, card);
        }
        assert_eq!(now(&t).name, name);
        assert_eq!(now(&t).has(&Keyword::Flying), name == "Serra Angel");
    }
    // It can be sacrificed like the card that it looks like.
    assert_eq!(t.activations_of(shifter).len(), 2);
}

/// Each pile goes to another attacker, by chance, and those that can't block it
/// don't.
#[test]
fn camouflage() {
    let mut first = vec![];
    for seed in 0..12 {
        let mine = ["Hill Giant", "Serra Angel", "Camouflage"];
        let s = setup((&mine[..2], &mine[2..]), (&["Craw Wurm", "Grizzly Bears"], &[]));
        let mut t = s.start_with(seed);
        assert!(!t.castable("Camouflage"));
        t.attack(&mine[..2]);
        t.cast_and_resolve(A, "Camouflage", &[]);
        for (blocker, pile) in [("Craw Wurm", 1), ("Grizzly Bears", 2)] {
            t.until(|t| !t.has_priority());
            assert_eq!((t.asked_player(), t.asked()), (B, "put_into_pile".into()));
            let id = t.on_field(blocker);
            assert!(matches!(t.kind(), DecisionKind::PutIntoPile { creature, piles: 2 } if *creature == id));
            t.submit(Choice::Number(pile));
        }
        let blocked = |t: &Table, name: &str| {
            let id = t.on_field(name);
            let all = t.game.combat().unwrap().attackers.iter().find(|a| a.id == id);
            all.unwrap().blockers.clone()
        };
        assert_eq!(blocked(&t, "Serra Angel"), vec![]);
        let giant = blocked(&t, "Hill Giant");
        assert_eq!(giant.len(), 1);
        first.push(t.game.name(giant[0]).to_string());
    }
    first.sort();
    first.dedup();
    assert_eq!(first.len(), 2);
}

/// The mana comes back at the next main phase, as colourless.
#[test]
fn pygmy_hippo() {
    for yes in [true, false] {
        let mut t = duel((&["Pygmy Hippo"], &[]), (&["Maze of Ith"], &["Shock"]));
        t.attack(&["Pygmy Hippo"]);
        t.until(|t| t.asked() == "may");
        if yes {
            t.yes()
        } else {
            t.no()
        }
        t.until(|t| t.game.step() == Step::PostcombatMain);
        t.resolve_all();
        assert_eq!(t.game.player(A).mana.0[5], if yes { 40 } else { 0 });
        assert_eq!(t.life(B), if yes { 20 } else { 18 });
        assert_eq!(tapped(&t, B), if yes { 40 } else { 0 });
    }
}

/// Somebody else's mana, with a choice for a land that could make two colours.
#[test]
fn drain_power() {
    let mut t = duel((&[], &["Drain Power"]), (&["Tundra", "Sol Ring"], &[]));
    let forest = *t.all_on_field("Forest").last().unwrap();
    t.go_to_turn(2, Step::PrecombatMain);
    tap_for_mana(&mut t, forest);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast(A, "Drain Power", &[YOU]);
    t.resolve_all();
    assert_eq!((t.asked(), t.asked_player()), ("use_mana_ability".to_string(), B));
    assert_eq!(t.options().len(), 2);
    t.submit(t.options()[1].clone());
    assert_eq!(t.game.player(A).mana.0, [8, 9, 8, 8, 7, 0]);
    assert_eq!(t.game.player(B).mana.total(), 0);
}

/// It remembers which mana it was, and the mana only pays for that card.
#[test]
fn ice_cauldron() {
    let mut t = duel(
        (&["Ice Cauldron"], &["Hill Giant", "Lightning Bolt", "Shock"]),
        (&[], &[]),
    );
    for _ in 0..2 {
        let mountains = t.all_on_field("Mountain");
        let free = |id: &ObjectId| !t.game.object(*id).unwrap().tapped;
        let object = mountains.into_iter().find(free).unwrap();
        tap_for_mana(&mut t, object);
    }
    let cauldron = t.activations("Ice Cauldron")[0].clone();
    t.submit(cauldron);
    t.submit(Choice::Number(2));
    answer(&mut t, &["Hill Giant", "Yes", "Pay auto"]);
    assert!(t.in_exile("Hill Giant") && open(&t, "Hill Giant"));
    assert_eq!(counters(&t, "Ice Cauldron", "charge"), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.activations("Ice Cauldron").is_empty());
    let cauldron = t.on_field("Ice Cauldron");
    tap_for_mana(&mut t, cauldron);
    assert_eq!(t.game.player(A).mana.0, [0, 0, 0, 2, 0, 0]);
    for (card, needs) in [("Lightning Bolt", 1), ("Hill Giant", 2)] {
        let mut t = t.clone();
        let before = tapped(&t, A);
        if card == "Hill Giant" {
            cast_from_anywhere(&mut t, card);
            t.whatever();
        } else {
            t.cast(A, card, &[YOU]);
        }
        assert_eq!(tapped(&t, A) - before, needs);
    }
}

/// Only who has as many lands as you gives one up, also with a land that an
/// effect puts there.
#[test]
fn land_equilibrium() {
    let mut s = setup(
        (&["Land Equilibrium"], &[]),
        (&[], &["Forest", "Rampant Growth", "Forest"]),
    );
    s.seat(B).library = vec!["Forest".into(); 20];
    let mut t = s.start();
    let lands = |t: &Table| BASICS.iter().map(|b| mine(t, B, b)).sum::<usize>();
    t.go_to_turn(2, Step::PrecombatMain);
    let forest = t.in_hand(B, "Forest");
    t.submit(Choice::PlayLand(forest));
    assert_eq!((t.asked_player(), t.options().len()), (B, 41));
    t.whatever();
    assert_eq!(lands(&t), 40);
    t.cast(B, "Rampant Growth", &[]);
    answer(&mut t, &["Forest"]);
    assert_eq!(lands(&t), 40);
    // With fewer lands than you they just stay.
    t.go_to_turn(3, Step::PrecombatMain);
    t.go_to_turn(4, Step::PrecombatMain);
}

/// Lands of others, only for spells, and only for this turn.
#[test]
fn piracy() {
    let mut t = duel(
        (&["Pyrohemia"], &["Piracy", "Black Lotus"]),
        (&["Darksteel Citadel"], &[]),
    );
    t.cast_and_resolve(A, "Piracy", &[]);
    let theirs = *t.all_on_field("Mountain").last().unwrap();
    assert_eq!(t.game.controller(theirs), Some(B));
    tap_for_mana(&mut t, theirs);
    assert!(t.game.object(theirs).unwrap().tapped);
    assert_eq!(t.game.player(A).mana.0[3], 1);
    for b in BASICS {
        for id in t.all_on_field(b) {
            let free = !t.game.object(id).unwrap().tapped;
            if free && t.game.controller(id) == Some(A) {
                tap_for_mana(&mut t, id);
            }
        }
    }
    t.go_to_turn(3, Step::PrecombatMain);
    let taps = |c: &Choice| matches!(c, Choice::TapForMana { object, .. } if *object == theirs);
    assert!(!t.options().iter().any(taps));
}

/// Once in a turn from one of the two places, and not once from each.
#[test]
fn the_holodeck() {
    let mut s = setup((&["The Holodeck"], &[]), (&[], &[]));
    s.seat(A).graveyard = vec!["Grizzly Bears".into(), "Shock".into()];
    s.seat(A).sideboard = vec!["Hill Giant".into(), "Divination".into()];
    let mut t = setup_and(
        (&["The Holodeck"], &[]),
        (&[], &[]),
        &["Grizzly Bears", "Shock", "Hill Giant", "Divination"],
    );
    *t.seat(A) = s.seat(A).clone();
    let mut t = t.start();
    for name in ["Grizzly Bears", "Hill Giant"] {
        assert!(t.castable("Grizzly Bears") && t.castable("Hill Giant"));
        assert!(!t.castable("Shock") && !t.castable("Divination"));
        let mut t = t.clone();
        cast_from_anywhere(&mut t, name);
        t.whatever();
        t.resolve_all();
        assert!(!t.castable("Grizzly Bears") && !t.castable("Hill Giant"));
    }
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(A);
    assert!(!t.castable("Grizzly Bears"));
}

/// Everybody can discard lands for it while it is on the stack.
#[test]
fn lightning_storm() {
    let mut t = duel((&[], &["Lightning Storm", "Wastes"]), (&[], &["Wastes", "Shock"]));
    t.cast(A, "Lightning Storm", &[YOU]);
    let storm = t.game.stack()[0].id;
    for (p, aim) in [(A, YOU), (B, ME)] {
        t.give_priority(p);
        let found = t.activations_of(storm);
        assert_eq!(found.len(), 1);
        t.submit(found[0].clone());
        t.whatever();
        t.give_priority(p);
        t.resolve();
        t.submit(Choice::Target(aim));
        assert!(!t.holds(p, "Wastes"));
    }
    assert_eq!((t.life(A), t.life(B)), (20, 20));
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (13, 20));
}

/// Its colour is chosen before the game, counts in every zone and for what the
/// deck may contain.
#[test]
fn the_prismatic_piper() {
    let piper = "The Prismatic Piper";
    let mut s = setup_and(
        (&["Command Tower"], &["Clone", "Unsummon", "Command Tower"]),
        (&[], &[]),
        &[piper, "Tymna the Weaver", "Llanowar Elves"],
    );
    for p in [A, B] {
        s.seat(p).commanders = vec![piper.into(), "Tymna the Weaver".into()];
    }
    let b = s.seat(B);
    (b.battlefield, b.library) = (vec!["Plains".into()], vec!["Llanowar Elves".into()]);
    let mut t = s.start();
    // Tymna is white and black, and one of the decks only needs green.
    let topic = |t: &Table| {
        matches!(
            t.kind(),
            DecisionKind::Choose {
                topic: Topic::Color,
                ..
            }
        )
    };
    assert!(topic(&t) && t.options().len() == 3);
    t.submit(Choice::Color(Color::R));
    assert!(topic(&t) && t.options() == [Choice::Color(Color::G)]);
    t.submit(Choice::Color(Color::G));
    let colors = |t: &Table, id| {
        t.game
            .characteristics(id)
            .unwrap()
            .colors
            .iter()
            .copied()
            .collect::<Vec<_>>()
    };
    let lead = |t: &Table, p: PlayerId| t.game.players()[p.0 as usize].command[0];
    assert_eq!(
        (colors(&t, lead(&t, A)), colors(&t, lead(&t, B))),
        (vec![Color::R], vec![Color::G])
    );
    let tower = t.target("Command Tower").object().unwrap();
    let mana = |t: &Table| {
        let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == tower);
        t.options().iter().filter(of).count()
    };
    assert_eq!(mana(&t), 3);
    // On the stack, on the battlefield and back in the hand.
    let id = lead(&t, A);
    t.submit(Choice::Cast(id));
    t.whatever();
    assert_eq!(colors(&t, t.game.stack()[0].id), [Color::R]);
    t.resolve_all();
    assert_eq!(colors(&t, t.target(piper).object().unwrap()), [Color::R]);
    t.cast(A, "Unsummon", &[t.target(piper)]);
    t.resolve();
    t.submit(Choice::No);
    assert_eq!(colors(&t, t.in_hand(A, piper)), [Color::R]);
}

/// A 2/2 creature until something happens to it.
#[test]
fn illusionary_mask() {
    let creatures = ["Serra Angel", "Grizzly Bears", "Hill Giant", "Exalted Angel", "Shock"];
    let mut t = duel(
        (&["Illusionary Mask"], &creatures),
        (&["Craw Wurm"], &["Shock", "Shock"]),
    );
    let floats = |t: &mut Table, land: &str, n: usize| {
        let lands = t.all_on_field(land);
        let mine = lands.iter().filter(|id| t.game.object(**id).unwrap().owner == A);
        let free: Vec<_> = mine
            .filter(|id| !t.game.object(**id).unwrap().tapped)
            .copied()
            .collect();
        free.iter().take(n).for_each(|id| tap_for_mana(t, *id));
    };
    let cast = |t: &mut Table, land: &str, n: usize, name: &str| {
        floats(t, land, n);
        t.activate(A, "Illusionary Mask", &[]);
        t.submit(Choice::Number(n as u32));
        t.whatever();
        t.resolve();
        // Only what this mana could pay.
        let card = t.in_hand(A, name);
        assert_eq!(t.options(), [Choice::Cast(card), Choice::No]);
        t.submit(Choice::Cast(card));
        t.whatever();
        t.resolve();
        let mut all = t.game.battlefield().iter().copied();
        let id = all.rfind(|id| t.game.object(*id).unwrap().face_down.is_some()).unwrap();
        let o = t.game.characteristics(id).unwrap();
        assert!((o.pow(), o.tough()) == (2, 2) && o.colors.is_empty());
        id
    };
    let angel = cast(&mut t, "Plains", 5, "Serra Angel");
    t.cast_and_resolve(B, "Shock", &[Target::Object(angel)]);
    assert!(t.lives("Serra Angel") && t.game.object(angel).unwrap().damage == 2);
    let bears = cast(&mut t, "Forest", 2, "Grizzly Bears");
    t.go_to_turn(3, Step::BeginCombat);
    t.go_to_attackers();
    t.submit(Choice::Attack {
        attacker: bears,
        defender: YOU,
    });
    t.submit(Choice::Done);
    assert!(t.lives("Grizzly Bears") && t.game.object(bears).unwrap().tapped);
}

/// Chance decides what is hit. It is never a token, and the card itself goes.
#[test]
fn chaos_orb() {
    let theirs = ["Serra Angel", "Hill Giant", "Craw Wurm"];
    let mut results = std::collections::BTreeSet::new();
    for seed in 0..60 {
        let mut t = setup((&["Chaos Orb"], &[]), (&theirs, &[])).start_with(seed);
        let giant = t.target("Hill Giant").object().unwrap();
        t.activate(A, "Chaos Orb", &[]);
        t.resolve();
        t.submit(Choice::Object(giant));
        assert!(!t.lives("Chaos Orb") && t.in_graveyard(A, "Chaos Orb"));
        let flipped = t.log.iter().find_map(|e| match e {
            Event::CardFlipped { turned, touched, .. } => Some((*turned, touched.len())),
            _ => None,
        });
        let gone: Vec<&str> = theirs.into_iter().filter(|n| !t.lives(n)).collect();
        let (turned, touched) = flipped.unwrap();
        assert!(gone.len() == touched && (turned || touched == 0));
        results.insert((turned, gone));
    }
    // Nothing because it didn't turn, nothing else, the giant, and neighbours.
    assert_eq!(results.len(), 7);
}

#[test]
fn falling_star() {
    let hits = (0..40).filter(|seed| {
        let s = setup((&[], &["Falling Star"]), (&["Serra Angel"], &[]));
        let mut t = s.start_with(*seed);
        t.cast(A, "Falling Star", &[]);
        t.resolve();
        t.whatever();
        let angel = t.target("Serra Angel").object().unwrap();
        let o = t.game.object(angel).unwrap();
        assert_eq!((o.damage, o.tapped), if o.tapped { (3, true) } else { (0, false) });
        o.tapped
    });
    let hits = hits.count();
    assert!((10..40).contains(&hits), "{hits}");
}
