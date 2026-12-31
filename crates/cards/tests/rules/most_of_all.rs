//! Real cards that ask who has the most, that do something for each of several things or
//! players, or that change what enters later.

use crate::real::*;
use crate::table::*;
use rules_core::*;

const C: PlayerId = PlayerId(2);

/// Resolves everything, with the first answer to each question.
fn finish(t: &mut Table) {
    while !t.game.stack().is_empty() || !t.has_priority() {
        t.resolve_all();
        t.whatever();
    }
}
fn controller(t: &Table, name: &str) -> Option<PlayerId> {
    t.game.controller(t.on_field(name))
}

// ---- Who has the most ----

/// "If a player has more life than each other player, the player with the most life gains
/// control of this creature."
#[test]
#[ignore = "card: `whom` inside `whom` is one and the same player, so nobody gets it"]
fn ghazban_ogre() {
    let mut t = setup((&["Ghazbán Ogre"], &[]), (&[], &[])).life(B, 25).start();
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve();
    assert_eq!(controller(&t, "Ghazbán Ogre"), Some(B));
    // A tie: nothing triggers.
    let mut t = setup((&["Ghazbán Ogre"], &[]), (&[], &[])).start();
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.game.stack().is_empty());
}

/// Among three, and tied for the most as it resolves (ruling: then it does nothing).
#[test]
#[ignore = "card: `whom` inside `whom` is one and the same player, so nobody gets it"]
fn wild_dogs_and_three_players() {
    let table = || {
        real(&["Wild Dogs", "Shock"])
            .players(3)
            .field(A, &["Wild Dogs", "Mountain"])
            .hand(A, &["Shock"])
            .life(A, 19)
            .life(B, 22)
            .life(C, 20)
            .start()
    };
    let mut t = table();
    t.go_to_turn(4, Step::Upkeep);
    t.resolve();
    assert_eq!(controller(&t, "Wild Dogs"), Some(B));
    let mut t = table();
    t.go_to_turn(4, Step::Upkeep);
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 1);
    t.resolve();
    assert_eq!(controller(&t, "Wild Dogs"), Some(A));
}

/// The same with creatures, with Wizards and with cards in hand.
#[test]
#[ignore = "card: `whom` inside `whom` is one and the same player, so nobody gets it"]
fn others_with_the_most() {
    let cases: [(&str, &[&str], &[&str]); 3] = [
        ("Wild Mammoth", &["Grizzly Bears", "Hill Giant"], &[]),
        ("Thoughtbound Primoc", &["Prodigal Sorcerer"], &[]),
        (
            "Sokenzan Renegade",
            &[],
            &["Shock", "Shock", "Shock", "Shock", "Shock", "Shock", "Shock"],
        ),
    ];
    for (name, field, hand) in cases {
        let mut t = setup((&[name], &[]), (field, hand)).start();
        t.go_to_turn(3, Step::Upkeep);
        t.resolve();
        assert_eq!(controller(&t, name), Some(B), "{name}");
    }
}

// ---- What enters later this turn ----

/// It counts for creatures that enter after it resolved, not for those that are there, and
/// twice if it is used twice (rulings).
#[test]
fn zameck_guildmage() {
    let mut t = duel(
        (&["Zameck Guildmage"], &["Grizzly Bears", "Hill Giant"]),
        (&[], &["Grizzly Bears"]),
    );
    let first = |t: &mut Table| {
        let way = t.activations("Zameck Guildmage")[0].clone();
        t.give_priority(A);
        t.submit(way);
        finish(t);
    };
    first(&mut t);
    assert_eq!(counters(&t, "Zameck Guildmage", "+1/+1"), 0);
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert_eq!(counters(&t, "Grizzly Bears", "+1/+1"), 1);
    first(&mut t);
    t.cast_and_resolve(A, "Hill Giant", &[]);
    assert_eq!(counters(&t, "Hill Giant", "+1/+1"), 2);
}

#[test]
fn combine_guildmage() {
    let mut t = duel((&["Combine Guildmage"], &["Grizzly Bears", "Hill Giant"]), (&[], &[]));
    let way = t.activations("Combine Guildmage")[0].clone();
    t.submit(way);
    finish(&mut t);
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert_eq!(counters(&t, "Grizzly Bears", "+1/+1"), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Hill Giant", &[]);
    assert_eq!(counters(&t, "Hill Giant", "+1/+1"), 0);
}

// ---- Once for each ----

/// Two Cats come with Doubling Season, so the ability triggers twice (ruling).
#[test]
#[ignore = "card: triggers once for all the tokens"]
fn ajani_and_doubling_season() {
    let mut t = duel(
        (&["Doubling Season", "Hill Giant"], &["Ajani, Nacatl Pariah", "Shock"]),
        (&[], &[]),
    );
    t.cast(A, "Ajani, Nacatl Pariah", &[]);
    finish(&mut t);
    let cat = t.all_on_field("Cat Warrior")[0];
    t.cast(A, "Shock", &[Target::Object(cat)]);
    t.resolve();
    t.resolve();
    t.yes();
    let zero = t.activations("Ajani, Nacatl Avenger")[1].clone();
    t.submit(zero);
    t.resolve();
    let mut hits = 0;
    while !t.has_priority() {
        if t.asked() == "choose_target" {
            hits += 1;
            t.submit(Choice::Target(Target::Player(B)));
        } else {
            t.submit(t.options()[0].clone());
        }
    }
    assert_eq!((t.all_on_field("Cat Warrior").len(), hits), (3, 2));
}

/// "Whenever one or more +1/+1 counters are put on a permanent you control": once for each
/// permanent (ruling).
#[test]
fn animation_module() {
    let mut t = duel(
        (
            &[
                "Animation Module",
                "Leyline of Abundance",
                "Grizzly Bears",
                "Hill Giant",
            ],
            &[],
        ),
        (&[], &[]),
    );
    t.activate(A, "Leyline of Abundance", &[]);
    t.resolve();
    finish(&mut t);
    assert_eq!(t.all_on_field("Servo").len(), 2);
}

/// Every token leaves at the end of combat.
#[test]
fn mirror_style_master() {
    let field = [
        "Mirror-Style Master",
        "Grizzly Bears",
        "Hill Giant",
        "Leyline of Abundance",
    ];
    let mut t = setup((&field, &[]), (&[], &[])).life(B, 40).start();
    t.activate(A, "Leyline of Abundance", &[]);
    finish(&mut t);
    t.attack(&["Mirror-Style Master", "Grizzly Bears", "Hill Giant"]);
    finish(&mut t);
    let tokens = |t: &Table| {
        let all = t.game.battlefield().iter();
        all.filter(|id| t.game.object(**id).unwrap().token).count()
    };
    assert_eq!(tokens(&t), 3);
    t.go_to_turn(1, Step::PostcombatMain);
    assert_eq!(tokens(&t), 0);
}

/// "All of the tokens enter the battlefield at the same time" (ruling), so each of them sees
/// the others.
#[test]
fn mirror_style_master_and_arrivals() {
    let mut t = duel(
        (&["Soul Warden", "Mirror-Style Master", "Leyline of Abundance"], &[]),
        (&[], &[]),
    );
    t.activate(A, "Leyline of Abundance", &[]);
    finish(&mut t);
    t.attack(&["Mirror-Style Master", "Soul Warden"]);
    finish(&mut t);
    // The old Warden sees two, the new one the other token.
    assert_eq!(t.life(A), 23);
}

/// Red cards are counted among all the exiled ones, blue ones too, after cards were drawn.
#[test]
fn culmination_of_studies() {
    let mut t = setup_and(
        (&[], &["Culmination of Studies"]),
        (&[], &[]),
        &["Shock", "Counterspell", "Grizzly Bears", "Lightning Bolt"],
    )
    .on_top(
        A,
        &[
            "Shock",
            "Counterspell",
            "Island",
            "Lightning Bolt",
            "Grizzly Bears",
            "Grizzly Bears",
        ],
    )
    .start();
    t.cast(A, "Culmination of Studies", &[]);
    while !t.has_priority() {
        let four = Choice::Number(4);
        let c = if t.asked() == "choose_x" {
            four
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    let hand = t.hand_size(A);
    finish(&mut t);
    assert_eq!(
        (t.life(B), t.hand_size(A) - hand, t.all_on_field("Treasure").len()),
        (18, 1, 1)
    );
}

/// "If multiple red cards are exiled, all of the damage is dealt as a single event" (ruling).
#[test]
#[ignore = "card: deals the damage one after another"]
fn culmination_of_studies_once() {
    let mut t = setup_and(
        (&["Chandra's Spitfire"], &["Culmination of Studies"]),
        (&[], &[]),
        &["Shock", "Lightning Bolt"],
    )
    .on_top(A, &["Shock", "Lightning Bolt"])
    .start();
    t.cast(A, "Culmination of Studies", &[]);
    while !t.has_priority() {
        let two = Choice::Number(2);
        let c = if t.asked() == "choose_x" {
            two
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    finish(&mut t);
    assert_eq!((t.life(B), t.pt("Chandra's Spitfire")), (18, (4, 3)));
}

// ---- Each player ----

/// The greatest power is the one among that player's own creatures.
#[test]
fn consumed_by_greed() {
    let mut t = duel(
        (&["Craw Wurm"], &["Consumed by Greed"]),
        (&["Grizzly Bears", "Hill Giant"], &[]),
    );
    let spell = Choice::Cast(t.in_hand(A, "Consumed by Greed"));
    t.submit(spell);
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "pay_mana" => Choice::AutoPay,
            "choose_target" => Choice::Target(Target::Player(B)),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    finish(&mut t);
    assert!(!t.lives("Hill Giant") && t.lives("Grizzly Bears") && t.lives("Craw Wurm"));
}

/// "Each player chooses an artifact or enchantment you don't control": yours are never among them.
#[test]
fn druid_of_purification() {
    let mut t = duel(
        (&["Glorious Anthem"], &["Druid of Purification"]),
        (&["Millstone", "Crusade"], &[]),
    );
    t.cast(A, "Druid of Purification", &[]);
    t.resolve();
    t.resolve();
    let mine = Choice::Object(t.on_field("Glorious Anthem"));
    let mut asked = vec![];
    while !t.has_priority() {
        assert!(!t.options().contains(&mine));
        asked.push(t.asked_player());
        t.submit(t.options().last().unwrap().clone());
    }
    assert_eq!(asked, [A, B]);
    assert!(t.lives("Glorious Anthem"));
}

/// Blocking on an opponent's turn, still "starting with you".
#[test]
#[ignore = "card: starts with the active player as it blocks"]
fn mana_charged_dragon_blocks() {
    let mut t = duel((&["Grizzly Bears"], &[]), (&["Mana-Charged Dragon"], &[]));
    t.attack(&["Grizzly Bears"]);
    t.block(&[("Mana-Charged Dragon", "Grizzly Bears")]);
    t.resolve();
    assert_eq!(t.asked_player(), B);
}

/// "Each player who sacrificed a creature this way draws two cards": both of them.
#[test]
#[ignore = "card: only who sacrificed last draws"]
fn infernal_offering() {
    let mut t = duel((&["Grizzly Bears"], &["Infernal Offering"]), (&["Hill Giant"], &[]));
    t.cast(A, "Infernal Offering", &[]);
    let hands = (t.hand_size(A), t.hand_size(B));
    t.resolve();
    finish(&mut t);
    assert_eq!((t.hand_size(A) - hands.0, t.hand_size(B) - hands.1), (2, 2));
    assert!(t.lives("Grizzly Bears") && t.lives("Hill Giant"));
    let mut t = duel((&["Grizzly Bears"], &["Infernal Offering"]), (&[], &[]));
    t.cast(A, "Infernal Offering", &[]);
    let hands = (t.hand_size(A), t.hand_size(B));
    t.resolve();
    finish(&mut t);
    assert_eq!((t.hand_size(A) - hands.0, t.hand_size(B) - hands.1), (2, 0));
}

// ---- Others ----

/// Each of the two Fish can get each kind of counter.
#[test]
fn exotic_pets() {
    let mut t = duel((&["Quicksilver, Brash Blur"], &["Exotic Pets"]), (&[], &[]));
    t.activate(A, "Quicksilver, Brash Blur", &[]);
    finish(&mut t);
    t.cast(A, "Exotic Pets", &[]);
    t.resolve();
    let mut offered = vec![];
    while !t.has_priority() {
        offered.push(t.options().len());
        t.submit(t.options().last().unwrap().clone());
    }
    assert_eq!(offered, [2, 2]);
}

/// Kicked it needs targets, and the ten damage are divided among them (rule 601.2d).
#[test]
fn fight_with_fire() {
    let mut t = duel((&[], &["Fight with Fire"]), (&["Grizzly Bears", "Hill Giant"], &[]));
    t.cast(A, "Fight with Fire", &[]);
    let kick = t.options().last().unwrap().clone();
    t.submit(kick);
    assert_eq!(t.asked(), "choose_target");
    assert!(!t.options().contains(&Choice::Done), "ten damage need a target");
}

/// An indestructible permanent wasn't destroyed, so there is no Forest for it (ruling).
#[test]
fn sylvan_primordial() {
    for (what, forests) in [("Glorious Anthem", 9), ("Darksteel Ingot", 8)] {
        let mut t = setup((&[], &["Sylvan Primordial"]), (&[what], &[]))
            .on_top(A, &["Forest", "Forest"])
            .start();
        t.cast(A, "Sylvan Primordial", &[]);
        t.resolve();
        let hit = Choice::Target(t.target(what));
        t.submit(hit);
        t.resolve();
        t.whatever();
        assert_eq!(
            t.all_on_field("Forest")
                .iter()
                .filter(|id| t.game.controller(**id) == Some(A))
                .count(),
            forests
        );
    }
}

/// Every card that was exiled with it can be cast, one after another (ruling).
#[test]
fn forgers_foundry() {
    let mut t = duel((&["Forger's Foundry"], &["Opt", "Divination"]), (&[], &[]));
    for spell in ["Divination", "Opt"] {
        let turn = t.game.turn();
        t.give_priority(A);
        let foundry = t.on_field("Forger's Foundry");
        let tap = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == foundry);
        let tap = t.options().iter().find(tap).unwrap().clone();
        t.submit(tap);
        t.cast(A, spell, &[]);
        finish(&mut t);
        assert!(t.in_exile(spell), "{spell}");
        t.go_to_turn(turn + 2, Step::PrecombatMain);
    }
    t.activate(A, "Forger's Foundry", &[]);
    t.resolve();
    let mut cast = 0;
    while !t.has_priority() {
        cast += (t.asked() == "may_cast") as usize;
        t.submit(t.options()[0].clone());
    }
    assert_eq!((cast, t.game.stack().len()), (2, 2));
}
