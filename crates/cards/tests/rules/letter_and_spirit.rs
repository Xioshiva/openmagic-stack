//! Cards that were added last, against their official rulings: what counts as
//! first or second, as whose, as what, and as the same card.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

/// It is still the first instant if there was an answer to the trigger
/// (603.4).
#[test]
#[ignore = "card: counts the instants again as it resolves"]
fn alania_and_a_quick_answer() {
    let mut t = duel((&["Alania, Divergent Storm"], &["Lightning Bolt", "Shock"]), (&[], &[]));
    t.cast(A, "Lightning Bolt", &[Target::Player(B); 2]);
    assert_eq!(t.game.stack().len(), 2);
    let hand = t.hand_size(B);
    t.cast(A, "Shock", &[Target::Player(B)]);
    assert_eq!(t.game.stack().len(), 3);
    finish(&mut t, true);
    assert_eq!((t.life(B), t.hand_size(B)), (20 - 2 - 3 - 3, hand + 1));
}

/// "Affects any spells and creatures you happen to control at any point during
/// the rest of the turn."
#[test]
fn autumns_veil_covers_what_comes_later() {
    let mut t = duel(
        (&["Craw Wurm"], &["Autumn's Veil", "Grizzly Bears"]),
        (&[], &["Murder"]),
    );
    t.cast_and_resolve(A, "Autumn's Veil", &[]);
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    t.give_priority(B);
    assert!(!t.castable("Murder"));
}

/// "They don't enter as noncreature permanents and then become creatures."
#[test]
#[ignore = "card: they become creatures after they have entered"]
fn dance_of_the_manse_and_who_is_watching() {
    for (x, life) in [(5, 20), (6, 22)] {
        let mut s = setup_and(
            (&["Soul Warden"], &["Dance of the Manse"]),
            (&[], &[]),
            &["Sol Ring", "Icy Manipulator"],
        );
        s.seat(A).graveyard = vec!["Sol Ring".into(), "Icy Manipulator".into()];
        let mut t = s.start();
        let (ring, icy) = (dead(&t, A, "Sol Ring"), dead(&t, A, "Icy Manipulator"));
        let id = t.in_hand(A, "Dance of the Manse");
        t.submit(Choice::Cast(id));
        t.submit(Choice::Number(x));
        t.submit(Choice::Target(ring));
        t.submit(Choice::Target(icy));
        while !t.has_priority() {
            match t.asked().as_str() {
                "pay_mana" => t.submit(Choice::AutoPay),
                _ => t.submit(Choice::Done),
            }
        }
        finish(&mut t, true);
        assert_eq!(t.now("Icy Manipulator").is_creature(), x == 6);
        assert_eq!(t.life(A), life, "X is {x}");
    }
}

/// "Becomes a 1/1 white Human creature": it is nothing else any more (205.1a).
#[test]
#[ignore = "card: it stays an artifact too"]
fn hunted_by_the_family_and_an_artifact() {
    let mut t = duel((&[], &["Hunted by The Family"]), (&["Ornithopter"], &[]));
    let bird = t.target("Ornithopter");
    t.cast(A, "Hunted by The Family", &[bird]);
    finish(&mut t, true);
    let now = t.now("Ornithopter");
    assert_eq!(t.pt("Ornithopter"), (1, 1));
    assert!(now.is_creature() && now.subtypes.iter().any(|s| s == "Human"));
    assert!(!now.types.contains(&CardType::Artifact));
}

/// What it is after it has returned is what counts, and a token doesn't return.
#[test]
#[ignore = "card: looks at the creature that was exiled"]
fn splash_portal_and_a_clone() {
    for (first, then, cards) in [
        ("Grizzly Bears", "Typhoid Rats", 1),
        ("Typhoid Rats", "Grizzly Bears", 0),
    ] {
        let mut t = duel(
            (&["Grizzly Bears"], &["Clone", "Splash Portal"]),
            (&["Typhoid Rats"], &[]),
        );
        t.cast(A, "Clone", &[]);
        t.resolve();
        choose(&mut t, first);
        let (hand, copy) = (t.hand_size(A) - 1, newest(&t, first));
        t.cast(A, "Splash Portal", &[copy]);
        t.resolve();
        choose(&mut t, then);
        finish(&mut t, true);
        assert_eq!(t.hand_size(A), hand + cards, "{first}, then {then}");
    }
    let mut t = duel((&[], &["Splash Portal", "Rat Out"]), (&[], &[]));
    t.cast_and_resolve(A, "Rat Out", &[]);
    let hand = t.hand_size(A) - 1;
    t.cast_and_resolve(A, "Splash Portal", &[t.target("Rat")]);
    assert_eq!((t.all_on_field("Rat").len(), t.hand_size(A)), (0, hand));
}

/// The permanent with this name that came last.
fn newest(t: &Table, name: &str) -> Target {
    Target::Object(t.all_on_field(name).into_iter().max().unwrap())
}

/// The two spells have to have the same mana value, not the card.
#[test]
#[ignore = "card: compares the mana value of the card"]
fn powerbalance_and_the_other_half() {
    for (theirs, giant, stomp) in [
        ("Grizzly Bears", false, true),
        ("Gray Ogre", true, false),
        ("Hill Giant", false, false),
    ] {
        let mut t = setup_and((&["Powerbalance"], &[]), (&[], &[theirs]), &["Bonecrusher Giant"])
            .on_top(A, &["Bonecrusher Giant"])
            .start();
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(B, theirs, &[]);
        t.resolve();
        if t.asked() == "may" {
            t.yes();
        }
        let ways = t.game.view(A).casting;
        let could = |face: &str| t.asked() == "may_cast" && ways.iter().any(|w| w.name == face);
        assert_eq!((could("Bonecrusher Giant"), could("Stomp")), (giant, stomp), "{theirs}");
    }
}

/// The card in the graveyard isn't called Stomp, but it is called Fire.
#[test]
fn quash_and_two_names() {
    for (card, face, gone) in [("Bonecrusher Giant", "Stomp", 0), ("Fire // Ice", "Fire", 3)] {
        let s = setup_and((&[], &["Quash"]), (&[], &[card, card]), &["Shock"]);
        let mut t = s.on_top(B, &["Shock", "Forest", card]).start();
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast_by_at(B, face, "", &[Target::Player(A)]);
        let spell = Target::Object(t.game.stack()[0].id);
        t.cast(A, "Quash", &[spell]);
        finish(&mut t, true);
        let exiled = t.game.exile().len();
        assert_eq!(exiled, gone, "{card}");
    }
}

/// There is nothing to choose in the hand, so nothing has the same name.
#[test]
fn only_lands_in_hand() {
    let mut t = duel((&[], &["Lobotomy"]), (&[], &["Forest", "Island"]));
    let lib = t.game.player(B).library.len();
    t.cast(A, "Lobotomy", &[Target::Player(B)]);
    finish(&mut t, true);
    assert_eq!((t.hand_size(B), t.game.player(B).library.len()), (2, lib));

    let mut t = duel((&["Shimian Specter"], &[]), (&[], &["Forest", "Island"]));
    let lib = t.game.player(B).library.len();
    t.attack(&["Shimian Specter"]);
    t.until(|t| t.life(B) < 20);
    finish(&mut t, true);
    assert_eq!((t.hand_size(B), t.game.player(B).library.len()), (2, lib));
}

/// With nothing found, the sacrificed artifact stays where it is.
#[test]
fn transmute_artifact_finds_nothing() {
    let mut t = duel((&["Icy Manipulator"], &["Transmute Artifact"]), (&[], &[]));
    t.cast(A, "Transmute Artifact", &[]);
    finish(&mut t, false);
    assert!(t.in_graveyard(A, "Icy Manipulator") && !t.lives("Icy Manipulator"));
}

/// Dion, turned over, when the third chapter goes on the stack.
fn third_chapter(theirs: &[&str]) -> Table {
    let mut t = duel((&["Dion, Bahamut's Dominant"], &[]), (&["Craw Wurm"], theirs));
    t.activate(A, "Dion, Bahamut's Dominant", &[]);
    t.resolve_all();
    assert!(t.lives("Bahamut, Warden of Light"));
    t.until(|t| t.game.turn() == 5 && t.asked() == "choose_target");
    t
}

/// "Exile Bahamut, then return it": what is dead already stays there, and the
/// destroyed permanent isn't what comes back.
#[test]
fn bahamut_dies_first() {
    let mut t = third_chapter(&["Murder"]);
    t.submit(Choice::Target(t.target("Craw Wurm")));
    t.cast(B, "Murder", &[t.target("Bahamut, Warden of Light")]);
    finish(&mut t, true);
    assert!(t.in_graveyard(B, "Craw Wurm") && !t.lives("Craw Wurm"));
    assert!(t.in_graveyard(A, "Dion, Bahamut's Dominant"));
}

/// If it destroys itself, the rest of the effect still finds it (400.7j).
#[test]
#[ignore = "engine: this is not found after the same effect has destroyed it"]
fn bahamut_destroys_itself() {
    let mut t = third_chapter(&[]);
    t.submit(Choice::Target(t.target("Bahamut, Warden of Light")));
    finish(&mut t, true);
    assert!(t.lives("Dion, Bahamut's Dominant") && t.lives("Craw Wurm"));
}

/// Nothing of the creature's types is left, also once it has a crew.
#[test]
fn imposter_mech_is_no_bear() {
    let mut t = duel((&["Craw Wurm"], &["Imposter Mech"]), (&["Grizzly Bears"], &[]));
    t.cast(A, "Imposter Mech", &[]);
    t.resolve();
    choose(&mut t, "Grizzly Bears");
    finish(&mut t, true);
    let copy = mine_named(&t, A, "Grizzly Bears");
    let is = |t: &Table, what: &str| t.game.characteristics(copy).unwrap().subtypes.iter().any(|s| s == what);
    assert!(is(&t, "Vehicle") && !is(&t, "Bear"));
    let crew = t.activations_of(copy);
    assert_eq!(crew.len(), 1);
    t.submit(crew[0].clone());
    while !t.has_priority() {
        t.whatever();
    }
    finish(&mut t, true);
    let now = t.game.characteristics(copy).unwrap();
    assert!(now.is_creature() && !is(&t, "Bear"));
    assert_eq!((now.power, now.toughness), (Some(2), Some(2)));
}

fn mine_named(t: &Table, p: PlayerId, name: &str) -> ObjectId {
    let all = t.all_on_field(name).into_iter();
    all.filter(|id| t.game.controller(*id) == Some(p)).max().unwrap()
}

/// One card for each player that equipped creatures attack.
#[test]
fn akiri_and_two_players() {
    for (second, cards) in [(B, 1), (C, 2)] {
        let s = real(&[
            "Akiri, Fearless Voyager",
            "Grizzly Bears",
            "Craw Wurm",
            "Bonesplitter",
            "Leonin Scimitar",
        ]);
        let mut t = s
            .players(3)
            .field(
                A,
                &lands_and(&[
                    "Akiri, Fearless Voyager",
                    "Grizzly Bears",
                    "Craw Wurm",
                    "Bonesplitter",
                    "Leonin Scimitar",
                ]),
            )
            .start();
        t.activate(A, "Bonesplitter", &[t.target("Grizzly Bears")]);
        t.resolve_all();
        t.activate(A, "Leonin Scimitar", &[t.target("Craw Wurm")]);
        t.resolve_all();
        let hand = t.hand_size(A);
        t.go_to_attackers();
        for (who, whom) in [("Grizzly Bears", B), ("Craw Wurm", second)] {
            let attacker = t.on_field(who);
            t.submit(Choice::Attack {
                attacker,
                defender: Target::Player(whom),
            });
        }
        t.submit(Choice::Done);
        finish(&mut t, true);
        assert_eq!(t.hand_size(A), hand + cards);
    }
}

/// Two cards that go on top together: their owner likes one of the orders
/// (401.4).
#[test]
#[ignore = "card: moves them one by one"]
fn aetherspouts_in_which_order() {
    let mut tops = std::collections::BTreeSet::new();
    for first in [0, 1] {
        let mut t = duel((&["Grizzly Bears", "Craw Wurm"], &[]), (&[], &["Aetherspouts"]));
        t.attack(&["Grizzly Bears", "Craw Wurm"]);
        t.cast(B, "Aetherspouts", &[]);
        t.resolve();
        while !t.has_priority() {
            assert_eq!(t.player_to_act(), A);
            let i = if t.asked() == "order_top" { first } else { 0 };
            let c = t.options()[i.min(t.options().len() - 1)].clone();
            t.submit(c);
        }
        let library = &t.game.player(A).library;
        tops.insert(t.game.name(*library.last().unwrap()).to_string());
    }
    assert_eq!(tops.len(), 2, "always {tops:?}");
}

/// "As it last existed", not as the card in the graveyard.
#[test]
fn heirloom_blade_and_a_clone() {
    let mut t = setup_and(
        (&["Heirloom Blade", "Grizzly Bears"], &["Clone", "Murder"]),
        (&[], &[]),
        &["Clone", "Balduvian Bears", "Craw Wurm"],
    )
    .on_top(A, &["Clone", "Craw Wurm", "Balduvian Bears"])
    .start();
    t.cast(A, "Clone", &[]);
    t.resolve();
    choose(&mut t, "Grizzly Bears");
    let copy = newest(&t, "Grizzly Bears");
    t.activate(A, "Heirloom Blade", &[copy]);
    t.resolve_all();
    t.cast(A, "Murder", &[copy]);
    finish(&mut t, true);
    assert!(t.in_graveyard(A, "Clone") && t.holds(A, "Balduvian Bears") && !t.holds(A, "Clone"));
}

/// Tokens "for each card put into your graveyard this way".
#[test]
#[ignore = "card: counts cards that went to exile again too"]
fn glimpse_the_impossible_without_a_graveyard() {
    for (rest, tokens) in [(false, 3), (true, 0)] {
        let field: &[&str] = if rest { &["Rest in Peace"] } else { &[] };
        let mut t = duel((field, &["Glimpse the Impossible"]), (&[], &[]));
        t.cast_and_resolve(A, "Glimpse the Impossible", &[]);
        t.to(Step::End);
        finish(&mut t, true);
        assert_eq!(t.all_on_field("Eldrazi Spawn").len(), tokens, "Rest in Peace: {rest}");
    }
}

/// Eight, seven, six.
#[test]
fn nine_lives_familiar() {
    let mut t = duel((&[], &["Nine-Lives Familiar", "Murder", "Murder"]), (&[], &[]));
    t.cast_and_resolve(A, "Nine-Lives Familiar", &[]);
    for (turn, left) in [(1, 8), (1, 7)] {
        assert_eq!(counters(&t, "Nine-Lives Familiar", "revival"), left);
        t.cast_and_resolve(A, "Murder", &[t.target("Nine-Lives Familiar")]);
        assert!(!t.lives("Nine-Lives Familiar"));
        if left == 8 {
            t.go_to_turn(turn, Step::End);
        } else {
            t.go_to_turn(turn + 1, Step::End);
        }
        t.resolve_all();
    }
    assert_eq!(counters(&t, "Nine-Lives Familiar", "revival"), 6);
}

/// Only the life that was lost brings cards.
#[test]
fn mister_negative_both_ways() {
    for (mine, theirs, cards) in [(20, 13, 7), (13, 20, 0)] {
        let s = setup((&[], &["Mister Negative"]), (&[], &[]));
        let mut t = s.life(A, mine).life(B, theirs).start();
        t.cast(A, "Mister Negative", &[]);
        t.resolve();
        t.submit(at(B));
        finish(&mut t, true);
        assert_eq!((t.life(A), t.life(B), t.hand_size(A)), (theirs, mine, cards));
    }
}

/// Whether this card can be cast from this zone now, by whoever has priority.
fn castable_from(t: &Table, zone: Zone, name: &str) -> bool {
    let there = |o: &ObjectId| t.game.name(*o) == name && t.game.object(*o).unwrap().zone == zone;
    let mut all = t.options().iter();
    all.any(|c| matches!(c, Choice::Cast(o) | Choice::CastAs { object: o, .. } if there(o)))
}

/// "You may cast creature spells as though they had flash" and "the first
/// creature spell ... can be cast as though it had flash" are about spells from
/// anywhere.
#[test]
fn flash_from_other_zones() {
    for helper in ["Vivien, Champion of the Wilds", "Radagast of Rhosgobel"] {
        let mut t = setup_and(
            (&[helper, "Vizier of the Menagerie"], &["Craw Wurm"]),
            (&[], &[]),
            &["Grizzly Bears", "Isamaru, Hound of Konda"],
        )
        .on_top(A, &["Grizzly Bears"])
        .commanders(A, &["Isamaru, Hound of Konda"])
        .start();
        t.go_to_turn(2, Step::Upkeep);
        t.give_priority(A);
        assert!(castable_from(&t, Zone::Hand, "Craw Wurm"), "{helper}");
        assert!(castable_from(&t, Zone::Library, "Grizzly Bears"), "{helper}");
        assert!(castable_from(&t, Zone::Command, "Isamaru, Hound of Konda"), "{helper}");
    }
}

/// "Any creature spell, not just creature spells that you cast from the top of
/// your library."
#[test]
fn vizier_of_the_menagerie_and_forests() {
    let names = [
        "Vizier of the Menagerie",
        "Goblin Piker",
        "Isamaru, Hound of Konda",
        "Shock",
        "Glory Seeker",
        "Forest",
    ];
    let field = [&["Vizier of the Menagerie"][..], &["Forest"; 6]].concat();
    let s = real(&names).field(A, &field).hand(A, &["Goblin Piker", "Shock"]);
    let s = s
        .on_top(A, &["Glory Seeker"])
        .commanders(A, &["Isamaru, Hound of Konda"]);
    let mut t = s.start();
    assert!(castable_from(&t, Zone::Hand, "Goblin Piker") && !t.castable("Shock"));
    assert!(castable_from(&t, Zone::Library, "Glory Seeker"));
    assert!(castable_from(&t, Zone::Command, "Isamaru, Hound of Konda"));
    cast_from_anywhere(&mut t, "Glory Seeker");
    while !t.has_priority() {
        t.submit(Choice::AutoPay);
    }
    t.resolve_all();
    assert!(t.lives("Glory Seeker"));
}

/// Main phases are counted, and there is only one second one (505.1b).
#[test]
#[ignore = "card: triggers in each postcombat main phase"]
fn the_second_main_phase_and_no_other() {
    // In the second main phase it adds a third one.
    let mut t = setup((&["Lost Monarch of Ifnir"], &["Relentless Assault"]), (&[], &[]))
        .library_size(A, 40)
        .start();
    let milled = |t: &Table| t.game.player(A).graveyard.len();
    t.attack(&["Lost Monarch of Ifnir"]);
    t.to(Step::PostcombatMain);
    finish(&mut t, false);
    assert_eq!(milled(&t), 3);
    t.cast_and_resolve(A, "Relentless Assault", &[]);
    t.to(Step::End);
    finish(&mut t, false);
    assert_eq!(milled(&t), 4, "the third main phase isn't the second one");
}

/// It is always the first of the additional ones, too.
#[test]
#[ignore = "card: triggers in each postcombat main phase"]
fn the_second_main_phase_can_be_an_extra_one() {
    let mut t = setup((&["Lost Monarch of Ifnir"], &["Relentless Assault"]), (&[], &[]))
        .library_size(A, 40)
        .start();
    let milled = |t: &Table| t.game.player(A).graveyard.len();
    t.cast_and_resolve(A, "Relentless Assault", &[]);
    t.attack(&["Lost Monarch of Ifnir"]);
    t.to(Step::PostcombatMain);
    finish(&mut t, false);
    assert_eq!(milled(&t), 4);
    t.to(Step::End);
    finish(&mut t, false);
    assert_eq!(milled(&t), 4);
}

/// "Copies of spells are never cast from a player's hand."
#[test]
fn wash_away_and_a_copy() {
    let mut t = duel((&[], &["Lightning Bolt", "Twincast"]), (&[], &["Wash Away"]));
    t.cast(A, "Lightning Bolt", &[Target::Player(B)]);
    let bolt = t.game.stack()[0].id;
    t.cast(A, "Twincast", &[Target::Object(bolt)]);
    t.resolve();
    while !t.has_priority() {
        t.whatever();
    }
    let copy = t.game.stack().last().unwrap().id;
    assert_ne!(copy, bolt);
    t.give_priority(B);
    let id = t.in_hand(B, "Wash Away");
    t.submit(Choice::Cast(id));
    assert_eq!(t.options(), &[Choice::Target(Target::Object(copy))]);
}

/// "Opponents you attacked this turn that left the game later in the turn are
/// still counted."
#[test]
fn own_the_day_after_somebody_left() {
    let names = ["Own the Day", "Grizzly Bears", "Craw Wurm", "Mountain"];
    let field = [&["Grizzly Bears", "Craw Wurm"][..], &["Mountain"; 4]].concat();
    let s = real(&names).players(3).field(A, &field).hand(A, &["Own the Day"]);
    let mut t = s.start();
    assert!(!t.castable("Own the Day"));
    t.go_to_attackers();
    for (who, whom) in [("Grizzly Bears", B), ("Craw Wurm", C)] {
        let attacker = t.on_field(who);
        t.submit(Choice::Attack {
            attacker,
            defender: Target::Player(whom),
        });
    }
    t.to(Step::PostcombatMain);
    assert!(t.castable("Own the Day"), "four lands are enough");
    t.leave(B);
    t.give_priority(A);
    assert!(t.castable("Own the Day"), "still, with B gone");
}

/// Attacking you and your planeswalkers, but not the battles you protect.
#[test]
fn mangara_and_a_battle() {
    for (at_battle, cards) in [(true, 0), (false, 1)] {
        let mut t = duel(
            (&["Grizzly Bears", "Craw Wurm", "Invasion of Dominaria"], &[]),
            (&["Mangara, the Diplomat"], &[]),
        );
        let hand = t.hand_size(B);
        t.go_to_attackers();
        let battle = t.target("Invasion of Dominaria");
        for (who, whom) in [
            ("Grizzly Bears", Target::Player(B)),
            ("Craw Wurm", if at_battle { battle } else { Target::Player(B) }),
        ] {
            let attacker = t.on_field(who);
            t.submit(Choice::Attack {
                attacker,
                defender: whom,
            });
        }
        finish(&mut t, true);
        assert_eq!(t.hand_size(B), hand + cards);
    }
}

/// "It stays in your library and does not enter the battlefield."
#[test]
fn light_paws_finds_wild_growth() {
    let mut t = setup_and(
        (&["Light-Paws, Emperor's Voice"], &["Ethereal Armor"]),
        (&[], &[]),
        &["Wild Growth"],
    )
    .on_top(A, &["Wild Growth"])
    .start();
    let library = t.game.player(A).library.len();
    t.cast(A, "Ethereal Armor", &[t.target("Light-Paws, Emperor's Voice")]);
    finish(&mut t, true);
    assert!(!t.lives("Wild Growth"));
    assert_eq!(t.game.player(A).library.len(), library);
}

/// "If the attacking Cat's power is negative at that time, X is 0."
#[test]
fn arahbo_and_a_weak_cat() {
    let mut t = duel(
        (&["Arahbo, Roar of the World", "Savannah Lions"], &[]),
        (&[], &["Shrink"]),
    );
    t.go_to_attackers();
    let attacker = t.on_field("Savannah Lions");
    let before = t.pt("Savannah Lions");
    t.submit(Choice::Attack {
        attacker,
        defender: Target::Player(B),
    });
    while !t.has_priority() {
        t.submit(Choice::Done);
    }
    t.cast(B, "Shrink", &[Target::Object(attacker)]);
    t.resolve();
    finish(&mut t, true);
    assert_eq!(t.pt("Savannah Lions"), (before.0 - 5, before.1));
}

/// A permanent that is gone can't be tapped any more.
#[test]
#[ignore = "card: tapping what is gone counts as done"]
fn charismatic_conqueror_and_a_dead_elf() {
    let mut t = duel((&["Charismatic Conqueror"], &["Shock"]), (&[], &["Llanowar Elves"]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Llanowar Elves", &[]);
    t.resolve();
    t.cast(A, "Shock", &[t.target("Llanowar Elves")]);
    t.resolve();
    finish(&mut t, true);
    assert_eq!(t.all_on_field("Vampire").len(), 1);
}

/// Who has no card can't discard one.
#[test]
fn the_death_of_gwen_stacy() {
    for played in [false, true] {
        let mut t = setup_and((&["Craw Wurm"], &["The Death of Gwen Stacy"]), (&[], &[]), &[])
            .on_top(B, &["Forest"])
            .start();
        t.cast(A, "The Death of Gwen Stacy", &[]);
        t.resolve();
        finish(&mut t, true);
        assert!(t.in_graveyard(A, "Craw Wurm"));
        t.go_to_turn(2, Step::PrecombatMain);
        t.give_priority(B);
        if played {
            t.submit(Choice::PlayLand(t.in_hand(B, "Forest")));
        }
        t.go_to_turn(3, Step::PrecombatMain);
        finish(&mut t, true);
        assert_eq!((t.hand_size(A), t.hand_size(B)), (0, 0));
        assert_eq!((t.life(A), t.life(B)), (20, if played { 17 } else { 20 }));
    }
}

/// The first one paid for with a Treasure, not the first one (and only that).
#[test]
#[ignore = "card: each spell has cascade until one was paid for with a Treasure"]
fn rain_of_riches() {
    let mut t = duel(
        (&[], &["Rain of Riches", "Grizzly Bears", "Craw Wurm", "Hill Giant"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Rain of Riches", &[]);
    for (name, treasure, cascades) in [
        ("Grizzly Bears", false, false),
        ("Craw Wurm", true, true),
        ("Hill Giant", true, false),
    ] {
        if treasure {
            let id = t.all_on_field("Treasure")[0];
            let taps = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == id);
            let c = t.options().iter().find(taps).unwrap().clone();
            t.submit(c);
            while !t.has_priority() {
                t.whatever();
            }
        }
        t.cast(A, name, &[]);
        assert_eq!(t.game.stack().len(), 1 + cascades as usize, "{name}");
        finish(&mut t, false);
    }
    assert!(!t.lives("Treasure"));
}

/// One damage from deathtouch is lethal, and the rest is excess damage.
#[test]
fn the_last_agni_kai_with_deathtouch() {
    let mut t = duel((&["Vampire Nighthawk"], &["The Last Agni Kai"]), (&["Craw Wurm"], &[]));
    let both = [t.target("Vampire Nighthawk"), t.target("Craw Wurm")];
    t.cast_and_resolve(A, "The Last Agni Kai", &both);
    assert!(!t.lives("Craw Wurm"));
    t.to(Step::End);
    assert_eq!(t.game.player(A).mana.to_string(), "{R}");
}

/// It isn't a God that enters or attacks if there are fewer than eight cards.
#[test]
fn the_warring_triad() {
    for cards in [7, 8] {
        let s = setup_and(
            (&["Soul Warden"], &["The Warring Triad"]),
            (&["Tormod's Crypt"], &[]),
            &["Grizzly Bears"],
        );
        let mut s = s;
        s.seat(A).graveyard = vec!["Grizzly Bears".into(); cards];
        let mut t = s.start();
        t.cast_and_resolve(A, "The Warring Triad", &[]);
        let whole = cards == 8;
        assert_eq!(t.life(A), 20 + whole as i32);
        let now = t.now("The Warring Triad");
        let is = (now.types.contains(&CardType::Creature), now.subtypes.contains("God"));
        assert_eq!(is, (whole, whole));
        if whole {
            t.attack(&["The Warring Triad"]);
            t.activate(B, "Tormod's Crypt", &[Target::Player(A)]);
            t.to(Step::PostcombatMain);
            assert_eq!(t.life(B), 20, "it was removed from combat");
            assert!(t.lives("The Warring Triad"));
        }
    }
}

/// What an ability has begun to do in one layer goes on in the later ones
/// (613.6).
#[test]
fn bello_without_abilities() {
    let mut t = duel(
        (&["Bello, Bard of the Brambles", "Rain of Riches"], &["Dress Down"]),
        (&[], &[]),
    );
    assert!(t.now("Rain of Riches").has(&Keyword::Haste));
    t.cast_and_resolve(A, "Dress Down", &[]);
    let now = t.now("Rain of Riches");
    assert!(now.types.contains(&CardType::Creature) && now.subtypes.contains("Elemental"));
    assert_eq!(t.pt("Rain of Riches"), (4, 4));
    assert!(!now.has(&Keyword::Haste) && !now.has(&Keyword::Indestructible));
    assert!(
        !t.now("Dress Down").types.contains(&CardType::Creature),
        "its mana value is 2"
    );
}

/// All lands stay Islands, but everybody can attack again.
#[test]
fn stormtide_leviathan_without_abilities() {
    let mut t = duel((&["Stormtide Leviathan", "Grizzly Bears"], &["Dress Down"]), (&[], &[]));
    let forest = t.all_on_field("Forest")[0];
    let island = |t: &Table| t.game.characteristics(forest).unwrap().subtypes.contains("Island");
    assert!(island(&t));
    t.cast_and_resolve(A, "Dress Down", &[]);
    assert!(island(&t));
    t.attack(&["Grizzly Bears", "Stormtide Leviathan"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 10);
}

/// If it dies in your end step, the next one is a turn later.
#[test]
fn unlucky_witness_in_the_end_step() {
    let mut t = setup_and(
        (&["Unlucky Witness"], &["Shock"]),
        (&[], &[]),
        &["Grizzly Bears", "Hill Giant"],
    )
    .on_top(A, &["Grizzly Bears", "Hill Giant"])
    .start();
    t.to(Step::End);
    t.cast_and_resolve(A, "Shock", &[t.target("Unlucky Witness")]);
    assert!(t.in_exile("Grizzly Bears") && t.in_exile("Hill Giant"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.castable("Grizzly Bears") && t.castable("Hill Giant"));
    cast_from_anywhere(&mut t, "Hill Giant");
    finish(&mut t, true);
    assert!(t.lives("Hill Giant") && !t.castable("Grizzly Bears"));
}

/// One and one more, then two and one more.
#[test]
fn fangs_of_kalonia_and_hardened_scales() {
    for overloaded in [false, true] {
        let mut t = duel(
            (
                &["Hardened Scales", "Grizzly Bears", "Craw Wurm"],
                &["Fangs of Kalonia"],
            ),
            (&["Hill Giant"], &[]),
        );
        let bears = t.target("Grizzly Bears");
        match overloaded {
            true => t.cast_by(A, "Fangs of Kalonia", "overload"),
            false => t.cast_by_at(A, "Fangs of Kalonia", "", &[bears]),
        }
        t.resolve_all();
        let all = ["Grizzly Bears", "Craw Wurm", "Hill Giant"].map(|n| counters(&t, n, "+1/+1"));
        assert_eq!(all, [5, if overloaded { 5 } else { 0 }, 0]);
    }
}

/// It has to be yours as the spell is cast, but any permanent is a legal
/// target.
#[test]
#[ignore = "engine: a target that allowed the flash has to be yours on resolution too"]
fn flash_photography_and_a_thief() {
    let mut t = duel((&["Craw Wurm"], &["Flash Photography"]), (&[], &["Act of Aggression"]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(A);
    let wurm = t.target("Craw Wurm");
    t.cast_by_at(A, "Flash Photography", "flash", &[wurm]);
    t.cast(B, "Act of Aggression", &[wurm]);
    t.resolve();
    assert_eq!(mine(&t, B, "Craw Wurm"), 1);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
}

/// The greatest mana value among theirs, whatever you have.
#[test]
fn riveteers_charm() {
    let mut t = duel(
        (&["Stormtide Leviathan"], &["Riveteers Charm"]),
        (&["Grizzly Bears", "Craw Wurm", "Rain of Riches"], &[]),
    );
    t.cast(A, "Riveteers Charm", &[]);
    t.submit(Choice::Mode(0));
    t.whatever();
    finish(&mut t, true);
    assert!(t.in_graveyard(B, "Craw Wurm") && t.lives("Grizzly Bears") && t.lives("Stormtide Leviathan"));
}

/// Base power is what a characteristic-defining ability or an effect says.
#[test]
fn sovereign_okinec_ahau() {
    let mut s = setup(
        (
            &[
                "Sovereign Okinec Ahau",
                "Grizzly Bears",
                "Tarmogoyf",
                "Bonesplitter",
                "Craw Wurm",
            ],
            &["Turn to Frog"],
        ),
        (&[], &[]),
    );
    s.seat(A).graveyard = vec!["Bonesplitter".into()];
    let mut t = s.start();
    t.activate(A, "Bonesplitter", &[t.target("Grizzly Bears")]);
    t.resolve_all();
    t.cast_and_resolve(A, "Turn to Frog", &[t.target("Craw Wurm")]);
    t.attack(&["Sovereign Okinec Ahau"]);
    t.resolve_all();
    let all = ["Grizzly Bears", "Tarmogoyf", "Craw Wurm", "Sovereign Okinec Ahau"];
    assert_eq!(all.map(|n| counters(&t, n, "+1/+1")), [2, 0, 0, 0]);
    assert_eq!(t.pt("Grizzly Bears"), (6, 4));
}

/// The card has to be in the graveyard to be exiled from there.
#[test]
fn tinybones_and_rest_in_peace() {
    for (rest, found) in [(false, true), (true, false)] {
        let field: &[&str] = if rest { &["Rest in Peace"] } else { &[] };
        let mut t = duel(
            (&["Tinybones, Bauble Burglar"], &["Mind Rot"]),
            (field, &["Lightning Bolt"]),
        );
        t.cast(A, "Mind Rot", &[Target::Player(B)]);
        finish(&mut t, true);
        assert!(t.in_exile("Lightning Bolt"));
        t.give_priority(A);
        assert_eq!(t.castable("Lightning Bolt"), found);
        t.go_to_turn(2, Step::PrecombatMain);
        t.give_priority(A);
        assert!(!t.castable("Lightning Bolt"));
    }
}

/// Those sacrificed before and those sacrificed for it, each once.
#[test]
fn dargo_and_what_was_sacrificed() {
    let names = ["Dargo, the Shipwrecker", "Ornithopter", "Mogg Fanatic", "Mountain"];
    for (thopters, before, possible) in [(2, true, true), (1, true, false), (3, false, true), (2, false, false)] {
        let mut field = vec!["Ornithopter"; thopters];
        field.extend(before.then_some("Mogg Fanatic"));
        field.push("Mountain");
        let s = real(&names).field(A, &field).hand(A, &["Dargo, the Shipwrecker"]);
        let mut t = s.start();
        if before {
            t.activate(A, "Mogg Fanatic", &[Target::Player(B)]);
            t.resolve_all();
        }
        assert_eq!(t.castable("Dargo, the Shipwrecker"), possible, "{thopters} {before}");
    }
}

/// Four energy are enough for a mana value of four and not for one of six.
#[test]
fn volatile_stormdrake() {
    for (theirs, kept, energy) in [("Hill Giant", true, 0), ("Craw Wurm", false, 4)] {
        let mut t = duel((&[], &["Volatile Stormdrake"]), (&[theirs], &[]));
        t.cast(A, "Volatile Stormdrake", &[]);
        finish(&mut t, true);
        assert_eq!(mine(&t, A, theirs), kept as usize);
        assert_eq!(t.in_graveyard(B, theirs), !kept);
        assert_eq!(mine(&t, B, "Volatile Stormdrake"), 1);
        assert_eq!(t.game.player(A).counters.get("energy").copied().unwrap_or(0), energy);
    }
    // There is nothing to exchange, so nothing happens.
    let mut t = duel((&[], &["Volatile Stormdrake"]), (&["Hill Giant"], &["Shock"]));
    t.cast(A, "Volatile Stormdrake", &[]);
    t.resolve();
    t.whatever();
    t.cast(B, "Shock", &[t.target("Volatile Stormdrake")]);
    finish(&mut t, true);
    assert_eq!(mine(&t, B, "Hill Giant"), 1);
    assert_eq!(t.game.player(A).counters.get("energy").copied().unwrap_or(0), 0);
}

/// The opponent picks one, and the lands on the way don't count.
#[test]
fn plargg_and_nassari() {
    let s = setup_and(
        (&["Plargg and Nassari"], &[]),
        (&[], &[]),
        &["Hill Giant", "Craw Wurm", "Forest"],
    );
    let s = s.on_top(A, &["Island", "Forest", "Forest", "Hill Giant"]);
    let mut t = s.on_top(B, &["Forest", "Forest", "Craw Wurm"]).start();
    t.until(|t| t.game.turn() == 3 && t.asked() == "pick");
    assert_eq!(t.asked_player(), B);
    assert_eq!(t.options().len(), 2, "{:?}", t.options());
    choose(&mut t, "Craw Wurm");
    assert_eq!((t.asked().as_str(), t.asked_player()), ("may_cast", A));
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
    assert!(t.in_exile("Craw Wurm"));
}

/// The extra turn of the other player comes before "your next turn".
#[test]
fn perch_protection_with_the_gift() {
    for gift in [false, true] {
        let mut t = duel(
            (&["Craw Wurm"], &["Perch Protection"]),
            (&["Hill Giant"], &["Lightning Bolt"]),
        );
        let way = t.game.view(A).casting;
        assert_eq!(way.len(), 1);
        let id = t.in_hand(A, "Perch Protection");
        t.submit(Choice::Cast(id));
        while !t.has_priority() {
            let c = t.options().to_vec();
            let c = match t.asked().as_str() {
                "pay_mana" => Choice::AutoPay,
                _ if gift => c[0].clone(),
                _ => c.last().unwrap().clone(),
            };
            t.submit(c);
        }
        t.resolve_all();
        assert!(t.in_exile("Perch Protection"));
        assert_eq!(
            (mine(&t, A, "Bird"), t.lives("Craw Wurm")),
            if gift { (0, false) } else { (4, true) }
        );
        t.give_priority(B);
        let id = t.in_hand(B, "Lightning Bolt");
        t.submit(Choice::Cast(id));
        assert_eq!(t.options().contains(&at(A)), !gift);
        if !gift {
            continue;
        }
        t.submit(at(B));
        while !t.has_priority() {
            t.submit(Choice::AutoPay);
        }
        t.resolve_all();
        for turn in [2, 3] {
            t.go_to_turn(turn, Step::PrecombatMain);
            assert_eq!(t.game.active_player(), B);
            t.attack_what(Target::Player(A), &["Hill Giant"]);
            t.to(Step::PostcombatMain);
            assert_eq!((t.life(A), t.lives("Craw Wurm")), (20, false));
        }
        t.go_to_turn(4, Step::Upkeep);
        assert_eq!((t.game.active_player(), mine(&t, A, "Bird")), (A, 4));
        assert!(t.lives("Craw Wurm"));
    }
}

/// Damage "for each card put into its owner's graveyard".
#[test]
#[ignore = "card: counts cards that stay in exile too"]
fn valakut_exploration_without_a_graveyard() {
    for (rest, life) in [(false, 19), (true, 20)] {
        let field: &[&str] = match rest {
            true => &["Valakut Exploration", "Rest in Peace"],
            false => &["Valakut Exploration"],
        };
        let mut t = duel((field, &["Forest"]), (&[], &[]));
        t.submit(Choice::PlayLand(t.in_hand(A, "Forest")));
        t.resolve_all();
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!(t.life(B), life);
    }
}
