//! Cards that ask about this turn, the last one, this combat, how a spell was paid
//! for and what was true as it was cast.

use crate::real::*;
use crate::searching::choose;
use crate::table::*;
use rules_core::*;

fn mine(t: &Table, name: &str) -> usize {
    let all = t.all_on_field(name).into_iter();
    all.filter(|id| t.game.characteristics(*id).unwrap().controller == A)
        .count()
}

/// "If no mana was spent to cast it": a free spell, but not one that costs mana.
#[test]
fn vexing_bauble() {
    let mut t = duel(
        (&["Vexing Bauble"], &["Ornithopter", "Grizzly Bears"]),
        (&[], &["Memnite"]),
    );
    t.cast_and_resolve(A, "Ornithopter", &[]);
    assert!(!t.lives("Ornithopter") && t.in_graveyard(A, "Ornithopter"));
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert!(t.lives("Grizzly Bears"));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Memnite", &[]);
    assert!(t.in_graveyard(B, "Memnite"));
}

/// The spell is gone when the question comes: how much mana was spent to cast it?
#[test]
fn unravel() {
    for (spell, draws) in [("Divination", 0), ("Gush", 1)] {
        let mut t = duel((&["Island"], &[spell]), (&[], &["Unravel"]));
        t.give_priority(A);
        t.to(Step::PrecombatMain);
        if spell == "Gush" {
            t.cast_by(A, "Gush", "other cost");
            t.whatever();
        } else {
            t.cast(A, spell, &[]);
        }
        let it = t.game.stack()[0].id;
        t.cast(B, "Unravel", &[Target::Object(it)]);
        t.resolve_all();
        assert!(t.in_graveyard(A, spell));
        assert_eq!(t.hand_size(B), draws, "{spell}");
    }
}

/// "If it's the first combat phase of the turn": there are two of them, not more.
#[test]
fn genji_glove() {
    let mut t = duel((&["Genji Glove", "Grizzly Bears"], &[]), (&[], &[]));
    t.to(Step::PrecombatMain);
    let bears = t.target("Grizzly Bears");
    t.activate(A, "Genji Glove", &[bears]);
    t.whatever();
    t.resolve_all();
    t.attack(&["Grizzly Bears"]);
    t.resolve_all();
    assert!(!t.object("Grizzly Bears").tapped);
    t.until(|t| t.asked() == "declare_attackers");
    t.attack(&["Grizzly Bears"]);
    t.resolve_all();
    assert!(t.object("Grizzly Bears").tapped);
    t.to(Step::End);
    assert_eq!(t.life(B), 12);
    assert_eq!(t.steps().iter().filter(|s| **s == Step::BeginCombat).count(), 2);
}

/// "If you don't put the card onto the battlefield, put it into your hand": also when
/// it is no land.
#[test]
fn risen_reef() {
    for (top, puts) in [("Island", true), ("Island", false), ("Murder", false)] {
        let mut t = setup((&[], &["Risen Reef"]), (&[], &["Murder"]))
            .on_top(A, &[top])
            .start();
        t.cast_and_resolve(A, "Risen Reef", &[]);
        t.until(|t| t.asked() != "priority" || t.game.stack().is_empty());
        if matches!(t.kind(), DecisionKind::Look { .. }) {
            t.submit(Choice::Done);
        }
        if top == "Island" {
            t.submit(if puts { Choice::Yes } else { Choice::No });
        }
        t.resolve_all();
        assert_eq!(t.holds(A, top), !puts, "{top}");
        assert_eq!(mine(&t, "Island"), if puts { 9 } else { 8 });
    }
}

/// A Dragon that was revealed, or that was there as the spell was cast. It doesn't
/// matter whether it still is.
#[test]
fn silumgars_scorn() {
    let dragon = "Shivan Dragon";
    for (field, hand, reveals, countered) in [
        (&[][..], &["Silumgar's Scorn"][..], false, false),
        (&[dragon], &["Silumgar's Scorn"], false, true),
        (&[], &["Silumgar's Scorn", dragon], true, true),
        (&[], &["Silumgar's Scorn", dragon], false, false),
    ] {
        let mut t = duel((field, hand), (&[], &["Divination", "Murder"]));
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(B, "Divination", &[]);
        let it = t.game.stack()[0].id;
        t.give_priority(A);
        let scorn = t.game.player(A).hand[0];
        t.submit(Choice::Cast(scorn));
        while t.asked() != "priority" {
            let c = match t.options() {
                all if all.contains(&Choice::Yes) => [Choice::No, Choice::Yes][reveals as usize].clone(),
                all if all.contains(&Choice::Target(Target::Object(it))) => Choice::Target(Target::Object(it)),
                all => all[0].clone(),
            };
            t.submit(c);
        }
        if !field.is_empty() {
            let dragon = t.target(dragon);
            t.cast(B, "Murder", &[dragon]);
        }
        t.until(|t| t.game.stack().is_empty() || t.asked() != "priority");
        // The controller can pay for it, unless it is countered.
        assert_eq!(t.game.stack().is_empty(), countered, "{field:?} {hand:?} {reveals}");
    }
}

/// "At the beginning of each opponent's end step, if you didn't lose life this turn."
#[test]
fn luminarch_ascension() {
    let mut t = duel((&["Luminarch Ascension"], &[]), (&["Memnite"], &[]));
    let quests = |t: &Table| counters(t, "Luminarch Ascension", "quest");
    t.go_to_turn(2, Step::End);
    t.resolve();
    t.yes();
    assert_eq!(quests(&t), 1);
    t.go_to_turn(3, Step::End);
    assert!(t.game.stack().is_empty(), "it is not the end step of an opponent");
    t.go_to_turn(4, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Memnite"]);
    t.to(Step::End);
    assert!(t.game.stack().is_empty());
    assert_eq!((quests(&t), t.life(A)), (1, 19));
}

/// Pack tactics: the total power of the creatures as they attacked.
#[test]
fn battle_cry_goblin() {
    for (friend, goblins) in [("Hill Giant", 0), ("Serra Angel", 1)] {
        let mut t = duel((&["Battle Cry Goblin", friend], &[]), (&[], &[]));
        t.attack(&["Battle Cry Goblin", friend]);
        t.resolve_all();
        assert_eq!(t.all_on_field("Goblin").len(), goblins);
    }
}

/// "If you had another creature enter the battlefield under your control last turn":
/// a creature that is gone by then counts as well, one of an opponent doesn't.
#[test]
fn ephara() {
    let mut t = duel(
        (&["Ephara, God of the Polis"], &["Memnite", "Shock"]),
        (&[], &["Ornithopter"]),
    );
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Memnite", &[]);
    let memnite = t.target("Memnite");
    t.cast_and_resolve(A, "Shock", &[memnite]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert_eq!(t.hand_size(A), 1);
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(B, "Ornithopter", &[]);
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.game.stack().is_empty());
}

/// "Four or more nontoken permanents you control": who controlled them before counts.
#[test]
fn flood_of_tears() {
    for (more, puts) in [("Ornithopter", true), ("", false)] {
        let field: Vec<&str> = ["Memnite", "Grizzly Bears", "Hill Giant", more]
            .into_iter()
            .filter(|n| !n.is_empty())
            .collect();
        let mut t = duel(
            (&field, &["Flood of Tears", "Raise the Alarm", "Serra Angel"]),
            (&["Craw Wurm", "Air Elemental"], &[]),
        );
        t.to(Step::PrecombatMain);
        t.cast_and_resolve(A, "Raise the Alarm", &[]);
        t.cast_and_resolve(A, "Flood of Tears", &[]);
        assert_eq!(t.asked() != "priority", puts);
        if puts {
            choose(&mut t, "Serra Angel");
            t.whatever();
        }
        t.resolve_all();
        assert_eq!(t.lives("Serra Angel"), puts);
        assert!(!t.lives("Craw Wurm"));
    }
}

/// "If you controlled that permanent": before it left.
#[test]
fn geistwave() {
    for (whose, draws) in [("Grizzly Bears", 1), ("Craw Wurm", 0)] {
        let mut t = duel((&["Grizzly Bears"], &["Geistwave"]), (&["Craw Wurm"], &[]));
        let it = t.target(whose);
        t.cast_and_resolve(A, "Geistwave", &[it]);
        assert_eq!(t.hand_size(A), draws + usize::from(whose == "Grizzly Bears"));
    }
}

/// A Werewolf: "if no spells were cast last turn", "if a player cast two or more spells
/// last turn" - two spells of two players are not enough.
#[test]
fn reckless_waif() {
    let mut t = duel((&["Reckless Waif"], &["Shock", "Shock", "Shock"]), (&[], &["Shock"]));
    let shock = |t: &mut Table, p| {
        t.cast_and_resolve(p, "Shock", &[Target::Player(B)]);
    };
    shock(&mut t, A);
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.pt("Reckless Waif"), (1, 1));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.pt("Merciless Predator"), (3, 2));
    shock(&mut t, A);
    shock(&mut t, B);
    t.go_to_turn(4, Step::PrecombatMain);
    assert_eq!(t.pt("Merciless Predator"), (3, 2));
    t.go_to_turn(5, Step::PrecombatMain);
    assert_eq!(t.pt("Merciless Predator"), (3, 2));
}

/// "A creature an opponent controlled was dealt excess damage this turn."
#[test]
fn rith() {
    for (spell, dragons) in [("Shock", 0), ("Lightning Bolt", 1)] {
        let mut t = duel((&["Rith, Liberated Primeval"], &[spell]), (&["Grizzly Bears"], &[]));
        let bears = t.target("Grizzly Bears");
        t.cast_and_resolve(A, spell, &[bears]);
        t.to(Step::End);
        t.resolve_all();
        assert_eq!(t.all_on_field("Dragon").len(), dragons, "{spell}");
    }
}

/// "The first time this ability has resolved this turn", the second and the third.
#[test]
fn omnath() {
    let hand = ["Island", "Harrow"];
    let mut t = setup((&["Omnath, Locus of Creation"], &hand), (&[], &["Swamp", "Forest"]))
        .on_top(A, &["Swamp", "Forest"])
        .start();
    t.to(Step::PrecombatMain);
    let play = |c: &&Choice| matches!(c, Choice::PlayLand(_));
    let play = t.options().iter().find(play).unwrap().clone();
    t.submit(play);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (24, 20));
    // Two lands at once: the second and the third time.
    t.cast(A, "Harrow", &[]);
    while t.asked() != "priority" || !t.game.stack().is_empty() {
        match t.asked().as_str() {
            "priority" => t.resolve(),
            _ => t.submit(t.options()[0].clone()),
        }
    }
    assert_eq!((t.life(A), t.life(B)), (24, 16));
}
