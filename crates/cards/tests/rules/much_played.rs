//! Cards that are played a lot and brought new rules: abilities that trigger
//! because another one did, secret numbers, what something was attached to,
//! mana that is watched, attackers that attack something else.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn number(t: &mut Table, n: u32) {
    t.submit(Choice::Number(n));
}
fn word(t: &mut Table, w: &str) {
    t.submit(Choice::Word(w.into()));
}
fn graveyard(t: &Table, p: PlayerId) -> usize {
    t.game.player(p).graveyard.len()
}
fn tap(t: &mut Table, name: &str) {
    let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if t.game.name(*object) == name);
    let one = t.options().iter().find(of).unwrap_or_else(|| panic!("{name}")).clone();
    t.submit(one);
}
fn colors(t: &Table, id: ObjectId) -> Vec<Color> {
    t.game.characteristics(id).unwrap().colors.iter().copied().collect()
}
fn playable(t: &Table, name: &str) -> bool {
    let of = |c: &Choice| match c {
        Choice::PlayLand(o) | Choice::Cast(o) | Choice::CastAs { object: o, .. } => t.game.name(*o) == name,
        _ => false,
    };
    t.options().iter().any(of)
}

/// Pays what is left to pay, with the first of what there is to choose.
fn pay(t: &mut Table) {
    while !t.has_priority() {
        let auto = t.options().contains(&Choice::AutoPay);
        let c = if auto { Choice::AutoPay } else { t.options()[0].clone() };
        t.submit(c);
    }
}

/// Casts it, and everything that asks for a target gets this one.
fn cast_at(t: &mut Table, p: PlayerId, name: &str, whom: PlayerId) {
    t.give_priority(p);
    let card = t.in_hand(p, name);
    t.submit(Choice::Cast(card));
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => at(whom),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
}
/// A permanent of this player.
fn of(t: &Table, p: PlayerId, name: &str) -> Target {
    let mut all = t.all_on_field(name).into_iter();
    Target::Object(all.find(|id| t.game.controller(*id) == Some(p)).expect(name))
}
fn attack_with(t: &mut Table, name: &str, whom: PlayerId) {
    t.go_to_attackers();
    for attacker in t.all_on_field(name) {
        t.submit(Choice::Attack {
            attacker,
            defender: Target::Player(whom),
        });
    }
    if !t.has_priority() {
        t.submit(Choice::Done);
    }
}

/// Both choose before anybody knows. The highest number hurts, and the lowest
/// keeps the hand.
#[test]
fn wheel_of_misfortune() {
    for (mine, theirs, life, hands) in [
        (3, 5, (20, 15), (1, 7)),
        (4, 4, (16, 16), (1, 2)),
        (9, 0, (11, 20), (7, 2)),
    ] {
        let mut t = duel(
            (&[], &["Wheel of Misfortune", "Craw Wurm"]),
            (&[], &["Hill Giant", "Craw Wurm"]),
        );
        t.cast(A, "Wheel of Misfortune", &[]);
        t.resolve();
        assert_eq!(t.asked_player(), A);
        number(&mut t, mine);
        assert_eq!(t.asked_player(), B);
        number(&mut t, theirs);
        assert_eq!((t.life(A), t.life(B)), life);
        assert_eq!((t.hand_size(A), t.hand_size(B)), hands);
    }
}

#[test]
fn menacing_ogre() {
    for (mine, theirs, life, size) in [(2, 1, (18, 20), 5), (2, 2, (18, 18), 5), (0, 6, (20, 14), 3)] {
        let mut t = duel((&[], &["Menacing Ogre"]), (&[], &[]));
        t.cast(A, "Menacing Ogre", &[]);
        t.resolve();
        t.resolve();
        number(&mut t, mine);
        number(&mut t, theirs);
        assert_eq!((t.life(A), t.life(B)), life);
        assert_eq!(t.pt("Menacing Ogre"), (size, size));
    }
}

/// Abilities of colorless spells and permanents, and a copy of each spell.
#[test]
fn echoes_of_eternity() {
    let mut t = duel(
        (
            &["Echoes of Eternity"],
            &["Filigree Familiar", "Ulamog, the Ceaseless Hunger", "Arashin Cleric"],
        ),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Arashin Cleric", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 23);
    t.cast(A, "Filigree Familiar", &[]);
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Filigree Familiar"), t.life(A)), (2, 31));
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast(A, "Ulamog, the Ceaseless Hunger", &[]);
    while !t.has_priority() {
        t.whatever();
    }
    assert_eq!(t.game.stack().len(), 4);
}

/// What the other spells of the turn cost together.
#[test]
fn call_forth_the_tempest() {
    let mut t = duel(
        (&[], &["Call Forth the Tempest", "Craw Wurm"]),
        (&["Colossal Dreadmaw", "Enormous Baloth"], &[]),
    );
    t.cast_and_resolve(A, "Craw Wurm", &[]);
    t.cast(A, "Call Forth the Tempest", &[]);
    finish(&mut t, true);
    assert!(!t.lives("Colossal Dreadmaw") && t.lives("Enormous Baloth") && t.lives("Craw Wurm"));
}

/// Three spells turn it over, and its last chapter is about all graveyards.
#[test]
fn the_great_work() {
    let mut t = setup_and(
        (&["Urabrask"], &["Shock", "Shock", "Shock"]),
        (&["Grizzly Bears"], &[]),
        &["Divination", "Opt"],
    );
    t.seat(B).graveyard = vec!["Divination".into()];
    let mut t = t.start();
    assert!(t.activations("Urabrask").is_empty());
    for _ in 0..3 {
        cast_at(&mut t, A, "Shock", B);
        finish(&mut t, true);
    }
    assert_eq!(t.life(B), 11);
    t.activate(A, "Urabrask", &[]);
    finish(&mut t, true);
    assert!(t.lives("The Great Work") && !t.lives("Grizzly Bears"));
    assert_eq!(t.life(B), 8);
    t.go_to_turn(3, Step::PrecombatMain);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Treasure"), 3);
    assert!(!t.castable("Divination"));
    t.go_to_turn(5, Step::PrecombatMain);
    finish(&mut t, true);
    assert!(t.lives("Urabrask"));
    cast_from_anywhere(&mut t, "Divination");
    finish(&mut t, true);
    assert!(t.in_exile("Divination"));
    cast_from_anywhere(&mut t, "Shock");
    t.submit(at(B));
    finish(&mut t, true);
    assert!(t.in_exile("Shock") && graveyard(&t, A) == 2);
}

/// Everything is colorless, and mana has any color for everybody.
#[test]
fn mycosynth_lattice() {
    let mut t = real(&["Mycosynth Lattice", "Grizzly Bears", "Air Elemental", "Hill Giant"])
        .field(A, &["Mycosynth Lattice", "Air Elemental"])
        .field(B, &["Mountain", "Mountain"])
        .hand(B, &["Grizzly Bears"])
        .hand(A, &["Hill Giant"])
        .start();
    let air = t.on_field("Air Elemental");
    assert!(colors(&t, air).is_empty() && t.now("Air Elemental").types.contains(&CardType::Artifact));
    let giant = t.in_hand(A, "Hill Giant");
    assert!(
        colors(&t, giant).is_empty()
            && !t
                .game
                .characteristics(giant)
                .unwrap()
                .types
                .contains(&CardType::Artifact)
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Grizzly Bears", &[]);
    let spell = t.game.stack().last().unwrap().id;
    assert!(colors(&t, spell).is_empty());
    t.resolve();
    assert!(t.lives("Grizzly Bears"));
}

/// Its color comes to what there is everywhere.
#[test]
fn painters_servant() {
    let mut t = duel(
        (&["Hill Giant"], &["Painter's Servant", "Grizzly Bears"]),
        (&[], &["Shock"]),
    );
    t.cast(A, "Painter's Servant", &[]);
    t.resolve();
    t.submit(Choice::Color(Color::U));
    let giant = t.on_field("Hill Giant");
    let (bears, shock) = (t.in_hand(A, "Grizzly Bears"), t.in_hand(B, "Shock"));
    for (id, n) in [(giant, 2), (bears, 2), (shock, 2), (t.on_field("Painter's Servant"), 1)] {
        let all = colors(&t, id);
        assert!(all.contains(&Color::U) && all.len() == n, "{all:?}");
    }
    t.cast(A, "Grizzly Bears", &[]);
    let spell = t.game.stack().last().unwrap().id;
    assert_eq!(colors(&t, spell).len(), 2);
}

/// Only what its own mana was spent on.
#[test]
fn barracks_of_the_thousand() {
    let mut t = duel(
        (
            &[
                "Thousand Moons Smithy",
                "Ornithopter",
                "Ornithopter",
                "Ornithopter",
                "Ornithopter",
                "Ornithopter",
            ],
            &["Savannah Lions", "Savannah Lions"],
        ),
        (&[], &[]),
    );
    t.go_to_turn(3, Step::PrecombatMain);
    finish(&mut t, true);
    assert!(t.lives("Barracks of the Thousand"));
    t.cast(A, "Savannah Lions", &[]);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve();
    tap(&mut t, "Barracks of the Thousand");
    t.cast(A, "Savannah Lions", &[]);
    assert_eq!(t.game.stack().len(), 2);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Gnome Soldier"), 1);
}

/// An ability of the creature that attacks, and from the fourth on a copy.
#[test]
fn firebender_ascension() {
    let mut t = duel(
        (
            &[
                "Firebender Ascension",
                "Audacious Thief",
                "Audacious Thief",
                "Audacious Thief",
                "Audacious Thief",
                "Hellrider",
                "Grizzly Bears",
            ],
            &[],
        ),
        (&[], &[]),
    );
    attack_with(&mut t, "Audacious Thief", B);
    finish(&mut t, true);
    assert_eq!(counters(&t, "Firebender Ascension", "quest"), 4);
    assert_eq!((t.hand_size(A), t.life(A)), (5, 15));
}

/// Not for an ability of something else that sees the creature attack.
#[test]
fn firebender_ascension_and_others() {
    let mut t = duel(
        (&["Firebender Ascension", "Hellrider", "Grizzly Bears"], &[]),
        (&[], &[]),
    );
    t.attack(&["Grizzly Bears"]);
    finish(&mut t, true);
    assert_eq!((counters(&t, "Firebender Ascension", "quest"), t.life(B)), (0, 19));
}

/// The opponent's creature comes, and its ability is copied.
#[test]
fn aboleth_spawn() {
    let mut t = duel(
        (&["Aboleth Spawn"], &["Filigree Familiar"]),
        (&[], &["Filigree Familiar"]),
    );
    t.cast(A, "Filigree Familiar", &[]);
    finish(&mut t, true);
    assert_eq!((t.life(A), t.life(B)), (22, 20));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Filigree Familiar", &[]);
    finish(&mut t, true);
    assert_eq!((t.life(A), t.life(B)), (24, 22));
}

/// One spell for each card type.
#[test]
fn aminatous_augury() {
    let all = [
        "Forest",
        "Grizzly Bears",
        "Hill Giant",
        "Divination",
        "Shock",
        "Opt",
        "Pacifism",
        "Sol Ring",
    ];
    let mut t = setup_and((&[], &["Aminatou's Augury"]), (&[], &[]), &all)
        .on_top(A, &all)
        .start();
    t.cast(A, "Aminatou's Augury", &[]);
    t.resolve();
    choose(&mut t, "Forest");
    assert_eq!(mine(&t, A, "Forest"), 9);
    cast_from_anywhere(&mut t, "Grizzly Bears");
    t.resolve();
    assert!(!playable(&t, "Hill Giant"));
    cast_from_anywhere(&mut t, "Shock");
    t.submit(at(B));
    t.resolve();
    assert!(!playable(&t, "Opt"));
    for n in ["Divination", "Pacifism", "Sol Ring"] {
        assert!(playable(&t, n), "{n}");
    }
}

/// With two types it is for the player to say which of the two it counts as.
#[test]
fn a_card_with_two_types_in_an_augury() {
    let all = [
        "Memnite",
        "Ornithopter",
        "Sol Ring",
        "Hill Giant",
        "Opt",
        "Shock",
        "Forest",
        "Forest",
    ];
    let mut t = setup_and((&[], &["Aminatou's Augury"]), (&[], &[]), &all)
        .on_top(A, &all)
        .start();
    t.cast(A, "Aminatou's Augury", &[]);
    t.resolve();
    choose(&mut t, "Forest");
    let of = |t: &Table| {
        let all = crate::hand_written::offered(t).into_iter();
        all.filter(|o| o.starts_with("Cast Memnite")).collect::<Vec<_>>()
    };
    let ways = of(&t);
    assert_eq!(ways.len(), 2, "{ways:?}");
    assert!(
        ways[0].ends_with("(as the artifact)") && ways[1].ends_with("(as the creature)"),
        "{ways:?}"
    );
    let at = crate::hand_written::offered(&t)
        .iter()
        .position(|o| *o == ways[1])
        .unwrap();
    t.submit(t.options()[at].clone());
    t.whatever();
    t.resolve();
    // An artifact is still possible, a creature is not.
    assert!(t.lives("Memnite") && playable(&t, "Sol Ring") && !playable(&t, "Hill Giant"));
}

/// His counters and his sword go to somebody else.
#[test]
fn zack_fair() {
    let mut t = duel(
        (&["Bonesplitter", "Grizzly Bears", "Short Sword"], &["Zack Fair"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Zack Fair", &[]);
    let zack = t.target("Zack Fair");
    t.activate(A, "Bonesplitter", &[zack]);
    t.resolve_all();
    let bears = t.target("Grizzly Bears");
    t.activate(A, "Zack Fair", &[bears]);
    assert!(!t.lives("Zack Fair"));
    t.resolve();
    if !t.has_priority() {
        assert_eq!(t.options().len(), 1);
        choose(&mut t, "Bonesplitter");
    }
    assert_eq!(t.pt("Grizzly Bears"), (5, 3));
    assert!(t.now("Grizzly Bears").has(&Keyword::Indestructible));
    assert_eq!(t.object("Short Sword").attached_to, None);
}

/// The Auras that you controlled, even though they are gone by then.
#[test]
fn hateful_eidolon() {
    let mut t = duel(
        (
            &["Hateful Eidolon", "Grizzly Bears", "Hill Giant"],
            &["Holy Strength", "Holy Strength", "Murder", "Murder"],
        ),
        (&[], &["Unholy Strength"]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Holy Strength", &[bears]);
    t.cast_and_resolve(A, "Holy Strength", &[bears]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Unholy Strength", &[bears]);
    t.go_to_turn(3, Step::PrecombatMain);
    let hand = t.hand_size(A);
    let giant = t.target("Hill Giant");
    t.cast(A, "Murder", &[giant]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand - 1);
    t.cast(A, "Murder", &[bears]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand);
}

/// What was attached to it changes sides.
#[test]
fn fumble() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Fumble", "Holy Strength"]),
        (&["Hill Giant", "Bonesplitter"], &["Unholy Strength"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(B, "Unholy Strength", &[giant]);
    t.activate(B, "Bonesplitter", &[giant]);
    t.resolve_all();
    t.cast(A, "Fumble", &[giant]);
    finish(&mut t, true);
    assert!(t.holds(B, "Hill Giant"));
    assert_eq!((mine(&t, A, "Bonesplitter"), mine(&t, A, "Unholy Strength")), (1, 1));
    assert_eq!(t.pt("Grizzly Bears"), (6, 3));
}

#[test]
fn murderous_spoils() {
    let mut t = duel(
        (&[], &["Murderous Spoils"]),
        (&["Hill Giant", "Bonesplitter", "Short Sword"], &[]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    let giant = t.target("Hill Giant");
    t.activate(B, "Bonesplitter", &[giant]);
    t.resolve_all();
    t.cast(A, "Murderous Spoils", &[giant]);
    finish(&mut t, true);
    assert!(!t.lives("Hill Giant"));
    assert_eq!((mine(&t, A, "Bonesplitter"), mine(&t, B, "Short Sword")), (1, 1));
}

/// Twice X for permanents, and copies of everything else with X.
#[test]
fn unbound_flourishing() {
    let mut t = duel(
        (
            &["Unbound Flourishing", "Helix Pinnacle", "Rod of Ruin"],
            &["Endless One", "Blaze", "Shock"],
        ),
        (&[], &[]),
    );
    let x = |t: &mut Table, n: u32| {
        while !t.has_priority() {
            match t.asked().as_str() {
                "choose_x" => t.submit(Choice::Number(n)),
                "choose_target" => t.submit(at(B)),
                _ => t.submit(Choice::AutoPay),
            }
        }
    };
    let one = t.in_hand(A, "Endless One");
    t.submit(Choice::Cast(one));
    x(&mut t, 3);
    t.resolve_all();
    assert_eq!(t.pt("Endless One"), (6, 6));
    let blaze = t.in_hand(A, "Blaze");
    t.submit(Choice::Cast(blaze));
    x(&mut t, 2);
    finish(&mut t, true);
    assert_eq!(t.life(B), 16);
    let act = t.activations("Helix Pinnacle")[0].clone();
    t.submit(act);
    x(&mut t, 3);
    finish(&mut t, true);
    assert_eq!(counters(&t, "Helix Pinnacle", "tower"), 6);
    t.cast(A, "Shock", &[Target::Player(B)]);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    t.activate(A, "Rod of Ruin", &[Target::Player(B)]);
    assert_eq!(t.game.stack().len(), 1);
}

/// The creatures as it was cast, not as it resolves.
#[test]
fn lifestreams_blessing() {
    let mut t = duel(
        (&["Craw Wurm", "Grizzly Bears"], &["Lifestream's Blessing"]),
        (&[], &["Murder"]),
    );
    t.cast(A, "Lifestream's Blessing", &[]);
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(B, "Murder", &[wurm]);
    t.resolve_all();
    assert_eq!((t.hand_size(A), t.life(A)), (6, 20));
}

/// One card each turn, and only if it was cast.
#[test]
fn emet_selch() {
    let mut t = setup_and(
        (&["Emet-Selch of the Third Seat"], &["Shock", "Shock", "Shock"]),
        (&[], &[]),
        &["Divination"],
    );
    t.seat(A).graveyard = vec!["Divination".into()];
    let mut t = t.start();
    for (cast, hand) in [(false, 2), (true, 3), (true, 2)] {
        t.cast(A, "Shock", &[Target::Player(B)]);
        t.resolve();
        if t.asked() == "choose_target" {
            choose(&mut t, "Divination");
        }
        finish(&mut t, cast);
        assert_eq!(t.hand_size(A), hand);
    }
    assert!(t.in_exile("Divination") && graveyard(&t, A) == 3);
}

#[test]
fn planetarium_of_wan_shi_tong() {
    let mut t = setup_and(
        (&["Planetarium of Wan Shi Tong"], &["Opt"]),
        (&[], &[]),
        &["Divination", "Shock", "Forest"],
    )
    .on_top(
        A,
        &[
            "Divination",
            "Divination",
            "Forest",
            "Forest",
            "Divination",
            "Divination",
        ],
    )
    .start();
    t.activate(A, "Planetarium of Wan Shi Tong", &[]);
    t.resolve();
    t.submit(Choice::Done);
    // Which of the two comes first.
    t.whatever();
    t.resolve();
    finish(&mut t, true);
    // Two cards were drawn with the one from the top.
    assert!(t.in_graveyard(A, "Divination"));
    assert_eq!(t.hand_size(A), 3);
    t.cast(A, "Opt", &[]);
    t.resolve();
    while !t.has_priority() {
        t.whatever();
    }
    assert!(t.game.stack().is_empty());
}

/// Only who attacked you in their last turn.
#[test]
fn weathered_sentinels() {
    for attacked in [true, false] {
        let mut t = setup((&["Weathered Sentinels", "Hill Giant"], &[]), (&["Grizzly Bears"], &[])).start();
        t.go_to_turn(2, Step::BeginCombat);
        t.go_to_attackers();
        if attacked {
            attack_with(&mut t, "Grizzly Bears", A);
        }
        t.go_to_turn(3, Step::BeginCombat);
        t.go_to_attackers();
        let sentinels = t.on_field("Weathered Sentinels");
        let can = |c: &Choice| matches!(c, Choice::Attack { attacker, .. } if *attacker == sentinels);
        assert_eq!(t.options().iter().any(can), attacked);
    }
}

/// The size and the types of what was exiled, and still a Shapeshifter.
#[test]
fn duplicant() {
    let mut t = duel((&[], &["Duplicant"]), (&["Llanowar Elves", "Craw Wurm"], &[]));
    t.cast(A, "Duplicant", &[]);
    t.resolve();
    choose(&mut t, "Craw Wurm");
    finish(&mut t, true);
    assert!(t.in_exile("Craw Wurm"));
    assert_eq!(t.pt("Duplicant"), (6, 4));
    assert!(t.now("Duplicant").subtypes.iter().eq(["Shapeshifter", "Wurm"]));
}

/// From the player to a planeswalker, and only while attackers are declared.
#[test]
fn portal_mage() {
    let mut t = duel(
        (&["Grizzly Bears", "Hill Giant"], &[]),
        (&["Jace Beleren"], &["Portal Mage", "Portal Mage"]),
    );
    t.cast(B, "Portal Mage", &[]);
    t.resolve();
    assert!(t.has_priority() && t.game.stack().is_empty());
    t.go_to_attackers();
    t.attack(&["Grizzly Bears", "Hill Giant"]);
    t.cast(B, "Portal Mage", &[]);
    t.resolve();
    choose(&mut t, "Hill Giant");
    t.resolve();
    t.yes();
    let jace = t.on_field("Jace Beleren");
    if !t.has_priority() {
        let c = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::Attack { defender, .. } if *defender == Target::Object(jace)));
        let c = c.unwrap().clone();
        t.submit(c);
    }
    assert!(t.has_priority());
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);
    assert!(t.game.object(jace).is_none_or(|o| o.zone != Zone::Battlefield));
}

/// Who is attacked makes it grow and sends it on.
#[test]
fn capricopian() {
    let mut t = setup((&["Grizzly Bears"], &["Capricopian"]), (&[], &[]))
        .players(3)
        .start();
    let goat = t.in_hand(A, "Capricopian");
    t.submit(Choice::Cast(goat));
    number(&mut t, 2);
    t.submit(Choice::AutoPay);
    t.resolve();
    t.go_to_turn(4, Step::BeginCombat);
    t.go_to_attackers();
    t.attack_what(Target::Player(B), &["Capricopian"]);
    assert!(t.activations("Capricopian").is_empty());
    t.activate(B, "Capricopian", &[]);
    t.resolve();
    t.yes();
    if !t.has_priority() {
        let c = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::Attack { defender, .. } if *defender == Target::Player(C)));
        let c = c.unwrap().clone();
        t.submit(c);
    }
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.life(C)), (20, 17));
}

/// Adapting once more, as though there were no counters.
#[test]
fn biomancers_familiar() {
    let mut t = duel((&["Biomancer's Familiar", "Sharktocrab"], &[]), (&[], &[]));
    let crab = t.target("Sharktocrab");
    let size = t.pt("Sharktocrab").0;
    let adapt = |t: &mut Table| {
        t.activate(A, "Sharktocrab", &[]);
        finish(t, true);
        t.pt("Sharktocrab").0 - size
    };
    assert_eq!((adapt(&mut t), adapt(&mut t)), (1, 1));
    t.activate(A, "Biomancer's Familiar", &[crab]);
    t.resolve_all();
    assert_eq!((adapt(&mut t), adapt(&mut t)), (2, 2));
}

/// Straight from the command zone.
#[test]
fn derevi() {
    let mut t = setup_and((&["Hill Giant"], &[]), (&[], &[]), &["Derevi, Empyrial Tactician"])
        .commanders(A, &["Derevi, Empyrial Tactician"])
        .start();
    let derevi = t.in_command(A, "Derevi, Empyrial Tactician").unwrap();
    let act = t.activations_of(derevi)[0].clone();
    t.submit(act);
    t.whatever();
    t.resolve();
    assert!(t.lives("Derevi, Empyrial Tactician"));
}

#[test]
fn case_of_the_ransacked_lab() {
    let mut t = duel(
        (
            &["Case of the Ransacked Lab"],
            &["Shock", "Shock", "Shock", "Shock", "Shock"],
        ),
        (&[], &[]),
    );
    for _ in 0..4 {
        t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    }
    t.go_to_turn(2, Step::PrecombatMain);
    let hand = t.hand_size(A);
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand);
}

/// Not all of the counters have to go anywhere.
#[test]
fn lathiel() {
    let mut t = duel(
        (
            &["Lathiel, the Bounteous Dawn", "Grizzly Bears", "Hill Giant"],
            &["Angel's Mercy"],
        ),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Angel's Mercy", &[]);
    t.until(|t| t.asked() == "choose_target");
    choose(&mut t, "Grizzly Bears");
    choose(&mut t, "Hill Giant");
    assert!(t.options().contains(&Choice::Number(6)) && !t.options().contains(&Choice::Number(7)));
    number(&mut t, 2);
    assert!(t.options().contains(&Choice::Number(1)) && t.options().contains(&Choice::Number(5)));
    number(&mut t, 1);
    t.resolve_all();
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Hill Giant")), ((4, 4), (4, 4)));
}

/// She comes under an opponent's control and doesn't turn on her owner.
#[test]
fn xantcha() {
    let mut t = setup((&[], &["Xantcha, Sleeper Agent"]), (&[], &[])).players(3).start();
    t.cast(A, "Xantcha, Sleeper Agent", &[]);
    t.resolve();
    assert_eq!(t.options().len(), 2);
    t.submit(Choice::Player(B));
    assert_eq!(mine(&t, B, "Xantcha, Sleeper Agent"), 1);
    let hand = t.hand_size(C);
    t.activate(C, "Xantcha, Sleeper Agent", &[]);
    t.resolve();
    assert_eq!((t.life(B), t.hand_size(C)), (18, hand + 1));
    t.go_to_turn(2, Step::BeginCombat);
    t.go_to_attackers();
    let to = |c: &Choice| match c {
        Choice::Attack { defender, .. } => Some(*defender),
        Choice::Done => panic!("she has to attack"),
        _ => None,
    };
    let to: Vec<Target> = t.options().iter().filter_map(to).collect();
    assert_eq!(to, [Target::Player(C)]);
}

#[test]
fn pendant_of_prosperity() {
    let mut t = duel((&[], &["Pendant of Prosperity", "Forest"]), (&[], &["Island"]));
    t.cast_and_resolve(A, "Pendant of Prosperity", &[]);
    assert_eq!(mine(&t, B, "Pendant of Prosperity"), 1);
    t.go_to_turn(2, Step::PrecombatMain);
    let hands = (t.hand_size(A), t.hand_size(B));
    t.activate(B, "Pendant of Prosperity", &[]);
    t.resolve();
    choose(&mut t, "Island");
    choose(&mut t, "Forest");
    assert_eq!((mine(&t, B, "Island"), mine(&t, A, "Forest")), (9, 9));
    assert_eq!((t.hand_size(A), t.hand_size(B)), hands);
}

/// Three different players, one after the other.
#[test]
fn gluntch() {
    let mut t = setup((&["Gluntch, the Bestower"], &[]), (&["Grizzly Bears"], &[]))
        .players(3)
        .start();
    t.to(Step::End);
    let hand = t.hand_size(A);
    t.resolve();
    t.submit(Choice::Player(B));
    if !t.has_priority() && t.options().iter().any(|c| matches!(c, Choice::Object(_))) {
        choose(&mut t, "Grizzly Bears");
    }
    let bears = of(&t, B, "Grizzly Bears").object().unwrap();
    assert!(!t.options().contains(&Choice::Player(B)));
    t.submit(Choice::Player(A));
    if !t.has_priority() {
        t.submit(Choice::Player(C));
    }
    assert_eq!(t.game.object(bears).unwrap().counters.get("+1/+1"), Some(&2));
    assert_eq!((t.hand_size(A), mine(&t, C, "Treasure")), (hand + 1, 2));
}

#[test]
fn mutable_explorer() {
    let mut t = duel((&[], &["Mutable Explorer"]), (&[], &[]));
    t.cast(A, "Mutable Explorer", &[]);
    t.resolve_all();
    assert!(t.object("Mutavault").tapped);
    t.activate(A, "Mutavault", &[]);
    t.resolve_all();
    assert_eq!(t.pt("Mutavault"), (2, 2));
    assert!(t.now("Mutavault").types.contains(&CardType::Land));
}

/// From the graveyard, in the turn in which it was discarded.
#[test]
fn oscorp_industries() {
    let mut t = duel(
        (&[], &["Oscorp Industries", "Faithless Looting", "Hill Giant", "Shock"]),
        (&[], &[]),
    );
    t.cast(A, "Faithless Looting", &[]);
    t.resolve();
    choose(&mut t, "Oscorp Industries");
    choose(&mut t, "Hill Giant");
    assert!(playable(&t, "Oscorp Industries"));
    let land = dead(&t, A, "Oscorp Industries").object().unwrap();
    t.submit(Choice::PlayLand(land));
    t.resolve_all();
    assert!(t.lives("Oscorp Industries") && t.life(A) == 18);
    let mut t = setup_and((&[], &[]), (&[], &[]), &["Oscorp Industries"]);
    t.seat(A).graveyard = vec!["Oscorp Industries".into()];
    assert!(!playable(&t.start(), "Oscorp Industries"));
}

#[test]
fn geode_golem() {
    let mut t = setup_and((&["Geode Golem"], &[]), (&[], &[]), &["Ghalta, Primal Hunger"])
        .commanders(A, &["Ghalta, Primal Hunger"])
        .start();
    t.attack(&["Geode Golem"]);
    t.until(|t| t.life(B) == 15);
    finish(&mut t, true);
    assert!(t.lives("Ghalta, Primal Hunger"));
}

/// As many counters as its power, and a Mutant for as long as it stays.
#[test]
fn master_biomancer() {
    let mut t = duel(
        (&["Master Biomancer"], &["Grizzly Bears", "Murder", "Hill Giant"]),
        (&[], &["Grizzly Bears"]),
    );
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert_eq!(t.pt("Grizzly Bears"), (4, 4));
    let biomancer = t.target("Master Biomancer");
    t.cast_and_resolve(A, "Murder", &[biomancer]);
    assert!(t.now("Grizzly Bears").subtypes.iter().eq(["Bear", "Mutant"]));
    t.cast_and_resolve(A, "Hill Giant", &[]);
    assert_eq!(t.pt("Hill Giant"), (3, 3));
}

/// As many cards as the hand has, and no maximum for it.
#[test]
fn the_great_synthesis() {
    let mut t = setup((&["Jin-Gitaxias"], &["Craw Wurm"; 7]), (&[], &[]))
        .library_size(A, 20)
        .start();
    t.activate(A, "Jin-Gitaxias", &[]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), 14);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.hand_size(A), 14);
}

/// The mana that was spent comes back.
#[test]
fn jeweled_amulet() {
    for (land, kind) in [("Mountain", ManaType::R), ("Wastes", ManaType::C)] {
        let mut t = real(&["Jeweled Amulet", "Wastes"])
            .field(A, &["Jeweled Amulet", land, "Forest"])
            .start();
        tap(&mut t, land);
        t.activate(A, "Jeweled Amulet", &[]);
        t.resolve();
        t.go_to_turn(3, Step::PrecombatMain);
        assert!(t.activations("Jeweled Amulet").is_empty());
        tap(&mut t, "Jeweled Amulet");
        assert_eq!(t.game.player(A).mana.0[kind as usize], 1);
        assert_eq!(counters(&t, "Jeweled Amulet", "charge"), 0);
    }
}

/// Everybody keeps what is colorless or only of their color.
#[test]
fn selective_obliteration() {
    let mut t = duel(
        (
            &["Grizzly Bears", "Ornithopter", "Selesnya Evangel", "Sol Ring"],
            &["Selective Obliteration"],
        ),
        (&["Hill Giant", "Air Elemental"], &[]),
    );
    t.cast(A, "Selective Obliteration", &[]);
    t.resolve();
    word(&mut t, "green");
    word(&mut t, "blue");
    let left = [
        "Grizzly Bears",
        "Ornithopter",
        "Selesnya Evangel",
        "Hill Giant",
        "Air Elemental",
    ]
    .map(|n| t.lives(n));
    assert_eq!(left, [true, true, false, false, true]);
}

#[test]
fn stinging_study() {
    let mut t = setup_and(
        (&[], &["Stinging Study"]),
        (&[], &[]),
        &["Craw Wurm", "Derevi, Empyrial Tactician"],
    )
    .commanders(A, &["Derevi, Empyrial Tactician"])
    .start();
    t.cast(A, "Stinging Study", &[]);
    finish(&mut t, true);
    assert_eq!((t.hand_size(A), t.life(A)), (3, 17));
}

/// Three tokens, and no two with the same name.
#[test]
fn transmutation_font() {
    let mut t = setup_and(
        (&["Transmutation Font", "Clue", "Clue", "Food"], &[]),
        (&[], &[]),
        &["Ornithopter", "Blood"],
    )
    .on_top(A, &["Ornithopter"; 3])
    .start();
    assert_eq!(t.activations("Transmutation Font").len(), 1);
    t.activate(A, "Transmutation Font", &[]);
    t.resolve();
    while !t.has_priority() {
        let c = if t.options().contains(&Choice::Yes) {
            Choice::Yes
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    assert_eq!(mine(&t, A, "Blood"), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    let act = t.activations("Transmutation Font").last().unwrap().clone();
    t.submit(act);
    choose(&mut t, "Clue");
    let names = |t: &Table| {
        let name = |c: &Choice| matches!(c, Choice::Object(o) if t.game.name(*o) == "Clue");
        t.options().iter().any(name)
    };
    assert!(!names(&t));
    finish(&mut t, true);
    assert!(t.lives("Ornithopter") && mine(&t, A, "Clue") == 1);
}

/// Its own abilities trigger twice when a creature dies.
#[test]
fn the_masamune() {
    let mut t = duel(
        (&["The Masamune", "Blood Artist", "Zulaport Cutthroat"], &["Murder"]),
        (&["Hill Giant"], &[]),
    );
    let artist = t.target("Blood Artist");
    t.activate(A, "The Masamune", &[artist]);
    t.resolve_all();
    let giant = t.target("Hill Giant");
    t.cast(A, "Murder", &[giant]);
    t.resolve();
    while t.asked() == "choose_target" {
        t.submit(at(B));
    }
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (22, 18));
}

#[test]
fn prisoners_dilemma() {
    for (b, c, life) in [
        ("silence", "silence", (16, 16)),
        ("snitch", "snitch", (12, 12)),
        ("silence", "snitch", (8, 20)),
    ] {
        let mut t = setup((&[], &["Prisoner's Dilemma"]), (&[], &[])).players(3).start();
        t.cast(A, "Prisoner's Dilemma", &[]);
        t.resolve();
        assert_eq!(t.asked_player(), B);
        word(&mut t, b);
        word(&mut t, c);
        assert_eq!(((t.life(B), t.life(C)), t.life(A)), (life, 20));
    }
}

/// The token that myriad makes stays, because its ability can't exile it.
#[test]
fn the_master_multiplied() {
    let mut t = setup((&["The Master, Multiplied"], &[]), (&[], &[])).players(3).start();
    t.go_to_attackers();
    t.attack_what(Target::Player(B), &["The Master, Multiplied"]);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "The Master, Multiplied"), 2);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(mine(&t, A, "The Master, Multiplied"), 2);
}

/// What an effect makes you discard can go on top of the library.
#[test]
fn library_of_leng() {
    let mut t = duel(
        (&["Library of Leng"], &["Hill Giant", "Craw Wurm", "Grizzly Bears"]),
        (&[], &["Mind Rot"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    let hand = t.hand_size(A);
    t.cast(B, "Mind Rot", &[Target::Player(A)]);
    t.resolve();
    choose(&mut t, "Hill Giant");
    choose(&mut t, "Craw Wurm");
    choose(&mut t, "Hill Giant");
    t.submit(Choice::Done);
    assert_eq!((t.hand_size(A), graveyard(&t, A)), (hand - 2, 1));
}

/// Neither hexproof nor ward helps an opponent's creature.
#[test]
fn nowhere_to_run() {
    let mut t = duel(
        (&["Hill Giant"], &["Nowhere to Run", "Shock", "Shock"]),
        (&["Slippery Bogle", "Waterfall Aerialist"], &[]),
    );
    assert!(t.options().iter().any(|c| matches!(c, Choice::Cast(_))));
    t.cast(A, "Nowhere to Run", &[]);
    t.resolve();
    choose(&mut t, "Waterfall Aerialist");
    t.resolve_all();
    assert!(!t.lives("Waterfall Aerialist"));
    let bogle = t.target("Slippery Bogle");
    t.cast_and_resolve(A, "Shock", &[bogle]);
    assert!(!t.lives("Slippery Bogle"));
}

/// Vanishing 3, unless the creature has vanishing of its own.
#[test]
fn flesh_duplicate() {
    for (what, time) in [("Hill Giant", 3), ("Keldon Marauders", 2)] {
        let mut t = duel((&[], &["Flesh Duplicate"]), (&["Hill Giant", "Keldon Marauders"], &[]));
        t.cast(A, "Flesh Duplicate", &[]);
        t.resolve();
        choose(&mut t, what);
        let mut all = t.all_on_field(what).into_iter();
        let copy = all.find(|id| t.game.controller(*id) == Some(A)).expect(what);
        assert_eq!(t.game.object(copy).unwrap().counters.get("time"), Some(&time), "{what}");
    }
}

#[test]
fn ormos() {
    let mut t = duel(
        (&["Ormos, Archive Keeper"], &["Shock", "Shock", "Hill Giant"]),
        (&[], &[]),
    );
    assert!(t.activations("Ormos, Archive Keeper").is_empty());
    t.go_to_turn(3, Step::PrecombatMain);
    let act = t.activations("Ormos, Archive Keeper")[0].clone();
    t.submit(act);
    choose(&mut t, "Shock");
    assert!(!t
        .options()
        .iter()
        .any(|c| matches!(c, Choice::Object(o) if t.game.name(*o) == "Shock")));
    finish(&mut t, true);
    assert_eq!(t.hand_size(A), 6);
}

/// "Whenever you attack" is because of the creature that attacks, too.
#[test]
fn wulfgar_and_you() {
    let mut t = duel(
        (
            &["Wulfgar of Icewind Dale", "Bard, Heir of Girion", "Grizzly Bears"],
            &[],
        ),
        (&[], &[]),
    );
    t.attack(&["Grizzly Bears"]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), 2);
}

#[test]
fn another_vampire_spell_from_both_places() {
    for commander in [true, false] {
        let names = ["Edgar Markov", "Vampire Nighthawk", "Grizzly Bears"];
        let setup = real(&names).hand(A, &["Vampire Nighthawk", "Grizzly Bears"]);
        let mut t = match commander {
            true => setup.field(A, &lands_and(&[])).commanders(A, &["Edgar Markov"]).start(),
            false => setup.field(A, &lands_and(&["Edgar Markov"])).start(),
        };
        t.cast(A, "Grizzly Bears", &[]);
        t.resolve_all();
        assert!(t.all_on_field("Vampire").is_empty());
        t.cast(A, "Vampire Nighthawk", &[]);
        t.resolve_all();
        assert_eq!(t.all_on_field("Vampire").len(), 1, "{commander}");
    }
}

#[test]
fn only_the_worthy_lift_the_hammer() {
    let names = [
        "Mjölnir, Hammer of Thor",
        "Isamaru, Hound of Konda",
        "Savannah Lions",
        "Ezuri, Renegade Leader",
    ];
    let mut t = duel((&names, &["Mjölnir, Hammer of Thor"]), (&["Grizzly Bears"], &[]));
    let to = |t: &Table, name: &str| Choice::Target(t.target(name));
    let equip = t.activations("Mjölnir, Hammer of Thor")[0].clone();
    t.submit(equip);
    if t.asked() == "choose_target" {
        assert_eq!(t.options(), [to(&t, "Isamaru, Hound of Konda")]);
        let it = to(&t, "Isamaru, Hound of Konda");
        t.submit(it);
    }
    pay(&mut t);
    t.resolve();
    t.attack(&["Isamaru, Hound of Konda"]);
    let life = t.life(B);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), life - 4);
}

#[test]
fn no_more_power_than_the_revealed_card() {
    for (shown, dies) in [("Ornithopter", false), ("Darksteel Colossus", true)] {
        let mut t = duel((&[], &["Titan's Presence", shown]), (&["Hill Giant"], &[]));
        let giant = t.target("Hill Giant");
        t.cast(A, "Titan's Presence", &[giant]);
        pay(&mut t);
        t.resolve();
        assert_eq!(t.in_exile("Hill Giant"), dies, "{shown}");
        assert!(t.holds(A, shown));
    }
}

#[test]
fn one_life_left_and_no_damage() {
    let mut t = duel((&["Master of Cruelties"], &[]), (&["Grizzly Bears"], &[]));
    t.attack(&["Master of Cruelties"]);
    t.to(Step::DeclareBlockers);
    t.resolve_all();
    assert_eq!(t.life(B), 1);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 1);
}

#[test]
fn attackers_that_start_again_against_somebody_else() {
    let names = ["Illusionist's Gambit", "Hill Giant", "Savannah Lions"];
    let setup = real(&names).players(3).hand(B, &["Illusionist's Gambit"]);
    let mut t = setup
        .field(A, &["Hill Giant", "Savannah Lions"])
        .field(B, &lands_and(&[]))
        .start();
    t.attack_what(Target::Player(B), &["Hill Giant"]);
    t.to(Step::DeclareBlockers);
    t.cast(B, "Illusionist's Gambit", &[]);
    t.resolve();
    assert!(!t.object("Hill Giant").tapped);
    let life = t.life(B);
    t.until(|t| t.asked() == "declare_attackers");
    assert_eq!(t.life(B), life, "it was removed from combat");
    let giant = t.on_field("Hill Giant");
    let lions = t.on_field("Savannah Lions");
    let can = |t: &Table, attacker, p| {
        let defender = Target::Player(p);
        t.options().contains(&Choice::Attack { attacker, defender })
    };
    assert!(!can(&t, giant, B) && can(&t, giant, C));
    assert!(can(&t, lions, B));
}
