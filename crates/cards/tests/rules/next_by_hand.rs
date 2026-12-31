//! Cards with rules of their own whose definitions were written by hand.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Answers everything with yes or the named things, and with the first option
/// if none of them is offered.
fn answer(t: &mut Table, names: &[&str]) {
    for _ in 0..200 {
        if t.game.decision().is_none() || t.has_priority() && t.game.stack().is_empty() {
            return;
        }
        let of = |c: &&Choice| match c {
            Choice::Object(o) | Choice::Target(Target::Object(o)) => names.contains(&t.game.name(*o).as_str()),
            _ => false,
        };
        let c = match t.options().iter().find(of) {
            Some(c) => c.clone(),
            None if t.has_priority() => Choice::Pass,
            None if t.options().contains(&Choice::Done) => Choice::Done,
            None => t.options()[0].clone(),
        };
        t.submit(c);
    }
    panic!("no end: {:?}", t.kind());
}

fn may_attack(t: &Table, name: &str) -> bool {
    let of = |c: &Choice| matches!(c, Choice::Attack { attacker, .. } if t.game.name(*attacker) == name);
    t.options().iter().any(of)
}

/// Goes to this turn's declaration of attackers.
fn attackers_of(t: &mut Table, turn: u32) {
    t.until(|t| t.game.turn() == turn && *t.kind() == DecisionKind::DeclareAttackers);
}

/// Only a creature with an Aura already, and only as long as it keeps one.
#[test]
fn daybreak_coronet() {
    let mut t = duel(
        (&["Grizzly Bears", "Craw Wurm"], &["Holy Strength", "Daybreak Coronet"]),
        (&[], &["Disenchant"]),
    );
    assert!(!t.castable("Daybreak Coronet"));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Holy Strength", &[bears]);
    t.cast(A, "Daybreak Coronet", &[bears]);
    t.resolve_all();
    assert_eq!(t.pt("Grizzly Bears"), (6, 7));
    let strength = t.target("Holy Strength");
    t.cast_and_resolve(B, "Disenchant", &[strength]);
    assert!(t.in_graveyard(A, "Daybreak Coronet") && t.pt("Grizzly Bears") == (2, 2));
}

/// The copies attack, and are gone at the end of the turn.
#[test]
fn mardu_siegebreaker() {
    let mut t = duel((&["Craw Wurm"], &["Mardu Siegebreaker"]), (&[], &[]));
    t.cast(A, "Mardu Siegebreaker", &[]);
    answer(&mut t, &["Craw Wurm"]);
    assert!(t.in_exile("Craw Wurm"));
    t.attack(&["Mardu Siegebreaker"]);
    t.resolve_all();
    assert!(t.object("Craw Wurm").tapped);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 20 - 4 - 6);
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.lives("Craw Wurm") && t.lives("Mardu Siegebreaker"));
}

/// Two blue cards, then two lands.
#[test]
fn sphinxs_tutelage() {
    let mut t = setup_and((&["Sphinx's Tutelage"], &["Island"]), (&[], &[]), &["Opt", "Craw Wurm"])
        .on_top(B, &["Opt", "Opt", "Craw Wurm", "Forest", "Opt", "Opt"])
        .start();
    t.activate(A, "Sphinx's Tutelage", &[]);
    answer(&mut t, &[]);
    assert_eq!(t.game.player(B).graveyard.len(), 4);
}

/// Who draws can't attack you in their next turn.
#[test]
fn the_second_doctor() {
    let mut t = duel((&["The Second Doctor"], &[]), (&["Grizzly Bears"], &[]));
    let (a, b) = (t.hand_size(A), t.hand_size(B));
    t.go_to_turn(1, Step::End);
    t.resolve_all();
    assert_eq!(t.asked_player(), A);
    t.no();
    assert_eq!(t.asked_player(), B);
    t.yes();
    assert_eq!((t.hand_size(A), t.hand_size(B)), (a, b + 1));
    t.until(|t| {
        t.game.turn() == 2 && (*t.kind() == DecisionKind::DeclareAttackers || t.game.step() > Step::DeclareAttackers)
    });
    assert!(!may_attack(&t, "Grizzly Bears"));
    t.go_to_turn(3, Step::End);
    t.resolve_all();
    t.no();
    t.no();
    attackers_of(&mut t, 4);
    assert!(may_attack(&t, "Grizzly Bears"));
}

/// What one of them is dealt at once, the other one loses once.
#[test]
fn sower_of_discord() {
    let mut t = duel(
        (&["Grizzly Bears", "Hill Giant"], &["Sower of Discord"]),
        (&[], &["Lightning Bolt"]),
    );
    t.cast(A, "Sower of Discord", &[]);
    answer(&mut t, &[]);
    t.cast(B, "Lightning Bolt", &[Target::Player(A)]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (17, 17));
    t.attack(&["Grizzly Bears", "Hill Giant"]);
    t.until(|t| t.life(B) < 17);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (12, 12));
}

/// The owner loses the mana value of what you cast.
#[test]
fn kefka_dancing_mad() {
    let mut t = setup_and((&["Kefka, Dancing Mad"], &[]), (&[], &[]), &["Lava Axe"]);
    t.seat(B).graveyard = vec!["Lava Axe".into()];
    let mut t = t.start();
    t.go_to_turn(1, Step::End);
    t.resolve();
    let mut asked = 0;
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => Choice::Target(Target::Player(B)),
            _ => t.options()[0].clone(),
        };
        asked += 1;
        assert!(asked < 9);
        t.submit(c);
    }
    assert_eq!((t.life(B), t.game.stack().len()), (15, 1));
    t.resolve_all();
    assert_eq!(t.life(B), 10);
}

/// Only something cheaper is cast, everything else comes into the hand.
#[test]
fn rashmi() {
    for (spell, cast) in [("Divination", true), ("Opt", false)] {
        let mut t = setup_and(
            (&["Rashmi, Eternities Crafter"], &[spell]),
            (&[], &[]),
            &["Grizzly Bears"],
        )
        .on_top(A, &["Grizzly Bears", "Island"])
        .start();
        t.cast(A, spell, &[]);
        t.resolve();
        finish(&mut t, true);
        assert_eq!((t.lives("Grizzly Bears"), t.holds(A, "Grizzly Bears")), (cast, !cast));
    }
}

/// Auras that can enchant a creature, and each one where it can be.
#[test]
fn retether() {
    let mut t = setup_and(
        (&["Grizzly Bears", "Craw Wurm"], &["Retether"]),
        (&[], &[]),
        &["Holy Strength", "Wild Growth", "Unholy Strength"],
    );
    t.seat(A).graveyard = ["Holy Strength", "Wild Growth", "Unholy Strength"]
        .map(String::from)
        .to_vec();
    let mut t = t.start();
    t.cast(A, "Retether", &[]);
    t.resolve();
    answer(&mut t, &["Craw Wurm"]);
    assert_eq!((t.pt("Craw Wurm"), t.pt("Grizzly Bears")), ((9, 7), (2, 2)));
    assert!(t.in_graveyard(A, "Wild Growth"));
}

/// Exactly 1 damage becomes 3, to players and creatures.
#[test]
fn ghyrson_starn() {
    let mut t = duel(
        (
            &["Ghyrson Starn, Kelermorph", "Prodigal Sorcerer", "Hill Giant"],
            &["Lightning Bolt"],
        ),
        (&["Giant Spider"], &[]),
    );
    t.activate(A, "Prodigal Sorcerer", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(t.life(B), 17);
    t.cast_and_resolve(A, "Lightning Bolt", &[Target::Player(B)]);
    assert_eq!(t.life(B), 14);
    t.go_to_turn(3, Step::PrecombatMain);
    let spider = t.target("Giant Spider");
    t.activate(A, "Prodigal Sorcerer", &[spider]);
    t.resolve_all();
    assert_eq!(t.object("Giant Spider").damage, 3);
}

/// The creature stays away until an opponent becomes the monarch, also if the
/// Jailer is gone.
#[test]
fn palace_jailer() {
    let mut t = duel(
        (&[], &["Palace Jailer"]),
        (&["Craw Wurm", "Grizzly Bears"], &["Murder"]),
    );
    t.cast(A, "Palace Jailer", &[]);
    answer(&mut t, &["Craw Wurm"]);
    assert!(t.in_exile("Craw Wurm"));
    let jailer = t.target("Palace Jailer");
    t.cast_and_resolve(B, "Murder", &[jailer]);
    assert!(t.in_exile("Craw Wurm"));
    attackers_of(&mut t, 2);
    t.attack_what(Target::Player(A), &["Grizzly Bears"]);
    t.until(|t| t.life(A) == 18);
    t.resolve_all();
    assert!(mine(&t, B, "Craw Wurm") == 1);
}

/// Protection from the opponents who did it.
#[test]
fn noble_heritage() {
    for yes in [true, false] {
        let mut t = setup_and(
            (&["Noble Heritage"], &[]),
            (&["Grizzly Bears"], &["Lightning Bolt"]),
            &["Isamaru, Hound of Konda"],
        )
        .commanders(A, &["Isamaru, Hound of Konda"])
        .start();
        t.cast_commander(A, "Isamaru, Hound of Konda");
        t.resolve();
        t.resolve();
        t.yes();
        while t.asked_player() == A && !t.has_priority() {
            t.submit(t.options()[0].clone());
        }
        assert_eq!(t.asked_player(), B);
        t.submit(if yes { Choice::Yes } else { Choice::No });
        while !t.has_priority() {
            t.submit(t.options()[0].clone());
        }
        assert_eq!(t.pt("Isamaru, Hound of Konda"), (4, 4));
        assert_eq!(t.pt("Grizzly Bears"), if yes { (4, 4) } else { (2, 2) });
        t.give_priority(B);
        let bolt = t.in_hand(B, "Lightning Bolt");
        t.submit(Choice::Cast(bolt));
        assert_eq!(!t.options().contains(&at(A)), yes);
    }
}

/// A commander is worth one more card, and in the end you get all of them.
#[test]
fn tevesh_szat() {
    let hound = "Isamaru, Hound of Konda";
    let mut t = setup_and((&["Tevesh Szat, Doom of Fools"], &[]), (&[], &[]), &[hound])
        .commanders(A, &[hound])
        .start();
    t.cast_commander(A, hound);
    t.resolve();
    let hand = t.hand_size(A);
    let all = t.activations("Tevesh Szat, Doom of Fools");
    t.submit(all[1].clone());
    finish(&mut t, true);
    assert_eq!(t.hand_size(A), hand + 3);
    for turn in [3, 5, 7] {
        t.go_to_turn(turn, Step::PrecombatMain);
        let all = t.activations("Tevesh Szat, Doom of Fools");
        t.submit(all[0].clone());
        t.resolve_all();
    }
    t.go_to_turn(9, Step::PrecombatMain);
    let all = t.activations("Tevesh Szat, Doom of Fools");
    t.submit(all.last().unwrap().clone());
    finish(&mut t, true);
    assert_eq!(mine(&t, A, hound), 1);
}

/// It is an Equipment with another name from then on.
#[test]
fn the_irencrag() {
    let mut t = duel((&["The Irencrag"], &["Isamaru, Hound of Konda"]), (&[], &[]));
    t.cast(A, "Isamaru, Hound of Konda", &[]);
    finish(&mut t, true);
    let new = "Everflame, Heroes' Legacy";
    assert!(t.now(new).subtypes.iter().eq(["Equipment"]));
    let hound = t.target("Isamaru, Hound of Konda");
    t.activate(A, new, &[hound]);
    t.resolve_all();
    assert_eq!(t.pt("Isamaru, Hound of Konda"), (5, 5));
}

/// Counters from other creatures, as many as you like.
#[test]
fn slippery_bogbonder() {
    let mut t = duel(
        (&["Craw Wurm"], &["Servant of the Scale", "Slippery Bogbonder"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Servant of the Scale", &[]);
    t.cast(A, "Slippery Bogbonder", &[]);
    t.resolve();
    choose(&mut t, "Craw Wurm");
    t.resolve();
    while !t.has_priority() {
        let c = match t.options().iter().rev().find(|c| matches!(c, Choice::Number(_))) {
            Some(n) => n.clone(),
            None => t.options()[0].clone(),
        };
        t.submit(c);
    }
    assert_eq!(
        (
            counters(&t, "Craw Wurm", "hexproof"),
            counters(&t, "Craw Wurm", "+1/+1")
        ),
        (1, 1)
    );
    assert!(!t.lives("Servant of the Scale"));
}

/// Protection from spells, and from permanents that were cast this turn.
#[test]
fn emrakul_the_world_anew() {
    let mut t = duel(
        (
            &["Emrakul, the World Anew", "Prodigal Sorcerer"],
            &["Rod of Ruin", "Lightning Bolt"],
        ),
        (&["Grizzly Bears"], &[]),
    );
    t.cast_and_resolve(A, "Rod of Ruin", &[]);
    let aims = |t: &mut Table, what: Choice| {
        t.submit(what);
        let emrakul = Choice::Target(t.target("Emrakul, the World Anew"));
        let can = t.options().contains(&emrakul);
        while !t.has_priority() {
            let c = if t.asked() == "choose_target" {
                at(B)
            } else {
                Choice::AutoPay
            };
            t.submit(c);
        }
        t.resolve_all();
        can
    };
    let bolt = Choice::Cast(t.in_hand(A, "Lightning Bolt"));
    assert!(!aims(&mut t, bolt));
    let rod = t.activations("Rod of Ruin")[0].clone();
    assert!(!aims(&mut t, rod));
    let sorcerer = t.activations("Prodigal Sorcerer")[0].clone();
    assert!(aims(&mut t, sorcerer));
    t.go_to_turn(3, Step::PrecombatMain);
    let rod = t.activations("Rod of Ruin")[0].clone();
    assert!(aims(&mut t, rod));
}

/// Two of three, after the sacrifice.
#[test]
fn caesar() {
    let mut t = duel((&["Caesar, Legion's Emperor", "Grizzly Bears"], &[]), (&[], &[]));
    t.attack(&["Caesar, Legion's Emperor"]);
    t.resolve();
    t.yes();
    while !t.has_priority() {
        let c = match t.options() {
            all if all.contains(&Choice::Mode(0)) => Choice::Mode(0),
            all if all.contains(&Choice::Mode(2)) => Choice::Mode(2),
            all if all.contains(&at(B)) => at(B),
            all => all[0].clone(),
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!(
        (mine(&t, A, "Soldier"), t.life(B), t.lives("Grizzly Bears")),
        (2, 18, false)
    );
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18 - 4 - 2);
}

/// Damage only for opponents who did it.
#[test]
fn snort() {
    for yes in [true, false] {
        let mut t = duel((&[], &["Snort", "Craw Wurm"]), (&[], &["Craw Wurm"]));
        t.cast(A, "Snort", &[]);
        t.resolve();
        t.yes();
        t.submit(if yes { Choice::Yes } else { Choice::No });
        t.resolve_all();
        assert_eq!((t.life(A), t.life(B)), (20, if yes { 15 } else { 20 }));
        assert_eq!((t.hand_size(A), t.in_graveyard(B, "Craw Wurm")), (5, yes));
    }
}

/// One card for each fight and each combat, however many creatures there are.
#[test]
fn neyith() {
    let mut t = duel(
        (
            &["Neyith of the Dire Hunt", "Grizzly Bears", "Craw Wurm"],
            &["Prey Upon"],
        ),
        (&["Giant Spider", "Hill Giant"], &[]),
    );
    let hand = t.hand_size(A);
    let (wurm, giant) = (t.target("Craw Wurm"), t.target("Hill Giant"));
    t.cast_and_resolve(A, "Prey Upon", &[wurm, giant]);
    assert_eq!(t.hand_size(A), hand);
    t.until(|t| t.game.step() == Step::BeginCombat && t.has_priority());
    finish(&mut t, false);
    t.attack(&["Grizzly Bears"]);
    t.block(&[("Giant Spider", "Grizzly Bears")]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand + 1);
}

/// It comes back from exile when a legendary creature isn't blocked.
#[test]
fn senu() {
    let mut t = duel(
        (&["Senu, Keen-Eyed Protector", "Isamaru, Hound of Konda"], &[]),
        (&[], &[]),
    );
    t.activate(A, "Senu, Keen-Eyed Protector", &[]);
    answer(&mut t, &[]);
    assert!(t.in_exile("Senu, Keen-Eyed Protector"));
    t.attack(&["Isamaru, Hound of Konda"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.lives("Senu, Keen-Eyed Protector")), (16, true));
}

/// One of the discarded cards, and only this turn.
#[test]
fn conspiracy_theorist() {
    let mut t = duel((&["Conspiracy Theorist"], &["Lightning Bolt", "Opt"]), (&[], &[]));
    t.attack(&["Conspiracy Theorist"]);
    t.resolve();
    t.yes();
    answer(&mut t, &["Lightning Bolt"]);
    assert!(open(&t, "Lightning Bolt"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!open(&t, "Lightning Bolt") && t.in_exile("Lightning Bolt"));
}

/// Humans turn over, and only Werewolves and Wolves deal combat damage.
#[test]
fn moonmist() {
    let mut t = duel((&["Village Ironsmith", "Grizzly Bears"], &["Moonmist"]), (&[], &[]));
    t.cast_and_resolve(A, "Moonmist", &[]);
    t.attack(&["Ironfang", "Grizzly Bears"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 17);
}

/// Any number of Equipment, and one of them on a Samurai at once.
#[test]
fn gilgamesh() {
    let mut t = setup_and(
        (&[], &["Gilgamesh, Master-at-Arms"]),
        (&[], &[]),
        &["Bonesplitter", "Vulshok Morningstar", "Opt"],
    )
    .on_top(A, &["Bonesplitter", "Vulshok Morningstar", "Opt"])
    .start();
    t.cast(A, "Gilgamesh, Master-at-Arms", &[]);
    t.resolve();
    t.resolve();
    choose(&mut t, "Bonesplitter");
    choose(&mut t, "Vulshok Morningstar");
    if !t.has_priority() {
        t.submit(Choice::Done);
    }
    assert!(t.lives("Bonesplitter") && t.lives("Vulshok Morningstar"));
    assert_eq!(t.pt("Gilgamesh, Master-at-Arms"), (6, 6));
    answer(&mut t, &["Vulshok Morningstar", "Gilgamesh, Master-at-Arms"]);
    assert_eq!(t.pt("Gilgamesh, Master-at-Arms"), (8, 8));
}

/// Creatures too with six enchantments.
#[test]
fn composer_of_spring() {
    for (others, creature) in [(4, false), (5, true)] {
        let field = [vec!["Composer of Spring"], vec!["Glorious Anthem"; others]].concat();
        let mut t = duel((&field, &["Honor of the Pure", "Craw Wurm", "Forest"]), (&[], &[]));
        t.cast(A, "Honor of the Pure", &[]);
        t.resolve();
        t.resolve();
        let wurm = Choice::Object(t.in_hand(A, "Craw Wurm"));
        assert_eq!(t.options().contains(&wurm), creature);
    }
}
