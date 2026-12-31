//! Real cards that came with processing, grandeur, eminence, naming, "attacks and isn't
//! blocked" and the last forms of paying as something resolves.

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
/// Resolves everything and says yes to each question, or takes the last answer.
fn eager(t: &mut Table) {
    while !t.game.stack().is_empty() || !t.has_priority() {
        t.resolve_all();
        while !t.has_priority() {
            let c = match t.asked().as_str() {
                _ if t.options().contains(&Choice::Yes) => Choice::Yes,
                "may_cast" => t.options()[0].clone(),
                _ => t.options().last().unwrap().clone(),
            };
            t.submit(c);
        }
    }
}
fn permanents(t: &Table, p: PlayerId) -> usize {
    let all = t.game.battlefield().iter();
    all.filter(|id| t.game.controller(**id) == Some(p)).count()
}

// ---- What a revealed card tells ----

/// Only a spell with the same mana value is countered.
#[test]
#[ignore = "card: counters every spell"]
fn counterbalance() {
    for (top, countered) in [("Hill Giant", false), ("Raging Goblin", true)] {
        let mut t = setup_and(
            (&["Counterbalance"], &[]),
            (&[], &["Shock"]),
            &["Hill Giant", "Raging Goblin"],
        )
        .on_top(A, &[top])
        .start();
        t.cast(B, "Shock", &[Target::Player(A)]);
        t.resolve();
        eager(&mut t);
        assert_eq!(t.life(A) == 20, countered, "{top}");
    }
}

/// It deals damage equal to the power the card had in the graveyard, and nothing if the card
/// left it. Without its other target the card can still be put on the library (rulings).
#[test]
fn dead_reckoning() {
    let table = || {
        let mut s = setup_and(
            (&[], &["Dead Reckoning"]),
            (&["Hill Giant", "Mogg Fanatic"], &["Shock"]),
            &["Tarmogoyf", "Lightning Bolt", "Divination"],
        );
        let cards = ["Tarmogoyf", "Lightning Bolt", "Divination"];
        s.seat(A).graveyard = cards.map(String::from).to_vec();
        s.start()
    };
    let goyf = |t: &Table| {
        let cards = &t.game.player(A).graveyard;
        let is = |id: &&ObjectId| t.game.name(**id) == "Tarmogoyf";
        Target::Object(*cards.iter().find(is).unwrap())
    };
    let mut t = table();
    t.cast(A, "Dead Reckoning", &[goyf(&t), t.target("Hill Giant")]);
    eager(&mut t);
    // A creature, an instant and a sorcery make three.
    assert!(!t.lives("Hill Giant") && !t.in_graveyard(A, "Tarmogoyf"));

    let mut t = table();
    t.cast(A, "Dead Reckoning", &[goyf(&t), t.target("Mogg Fanatic")]);
    t.cast(B, "Shock", &[t.target("Mogg Fanatic")]);
    t.resolve();
    eager(&mut t);
    assert!(!t.in_graveyard(A, "Tarmogoyf"));
}

/// Repeating it with an empty hand does nothing.
#[test]
fn kindle_the_carnage() {
    let mut t = duel((&[], &["Kindle the Carnage", "Hill Giant"]), (&["Wall of Stone"], &[]));
    t.cast(A, "Kindle the Carnage", &[]);
    t.resolve();
    for _ in 0..3 {
        if t.has_priority() {
            break;
        }
        t.yes();
    }
    if !t.has_priority() {
        t.no();
    }
    assert_eq!(t.object("Wall of Stone").damage, 4);
}

// ---- Eminence ----

/// "Sidar Jabari must be on the battlefield or in the command zone at the moment you attack
/// and also as the triggered ability tries to resolve" (ruling, rule 603.4).
#[test]
#[ignore = "card: the ability goes on without it"]
fn sidar_jabari() {
    for gone in [false, true] {
        let mut t = duel((&["Sidar Jabari of Zhalfir"], &["Hill Giant"]), (&[], &["Murder"]));
        t.attack(&["Sidar Jabari of Zhalfir"]);
        if gone {
            t.cast(B, "Murder", &[t.target("Sidar Jabari of Zhalfir")]);
            t.resolve();
        }
        t.resolve();
        assert_eq!(t.has_priority(), gone, "{:?}", t.kind());
        t.whatever();
        assert_eq!(t.hand_size(A), 1);
        assert_eq!(t.game.player(A).graveyard.len(), 1);
    }
}

/// The same for the bonus at the beginning of combat.
#[test]
#[ignore = "card: the ability goes on without it"]
fn arahbo_is_gone() {
    let mut t = duel(
        (&["Arahbo, Roar of the World", "Savannah Lions"], &[]),
        (&[], &["Murder"]),
    );
    t.to(Step::BeginCombat);
    t.cast(B, "Murder", &[t.target("Arahbo, Roar of the World")]);
    t.resolve();
    t.resolve();
    assert_eq!(t.pt("Savannah Lions"), (2, 1));
}

/// "If the attacking Cat's power is negative at that time, X is 0" (ruling, rule 107.1b).
#[test]
#[ignore = "engine: it gets -1/-1 instead of +0/+0"]
fn arahbo_and_negative_power() {
    let field = ["Arahbo, Roar of the World", "Savannah Lions", "Leonin Skyhunter"];
    let mut t = duel((&field, &["Sensory Deprivation"]), (&[], &[]));
    t.cast_and_resolve(A, "Sensory Deprivation", &[t.target("Savannah Lions")]);
    assert_eq!(t.pt("Savannah Lions"), (-1, 1));
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(t.target("Leonin Skyhunter")));
    t.resolve();
    t.attack(&["Savannah Lions"]);
    t.resolve();
    assert!(!t.has_priority());
    eager(&mut t);
    let lions = t.now("Savannah Lions");
    assert!(lions.has(&Keyword::Trample));
    assert_eq!(t.pt("Savannah Lions"), (-1, 1));
}

// ---- A source deals damage to it ----

/// Once for each source, and that source's controller mills (rule 603.2c).
#[test]
fn belltower_sphinx() {
    let mut t = duel(
        (&["Belltower Sphinx"], &["Shock"]),
        (&["Hill Giant", "Serra Angel"], &[]),
    );
    let cards = |t: &Table, p| t.game.player(p).library.len();
    let before = (cards(&t, A), cards(&t, B));
    t.cast(A, "Shock", &[t.target("Belltower Sphinx")]);
    t.resolve();
    t.resolve_all();
    assert_eq!((before.0 - cards(&t, A), before.1 - cards(&t, B)), (2, 0));
    t.go_to_turn(2, Step::PrecombatMain);
    t.go_to_turn(3, Step::PrecombatMain);
    let before = (cards(&t, A), cards(&t, B));
    // Serra Angel blocks it, and Hill Giant can't.
    t.attack(&["Belltower Sphinx"]);
    t.block(&[("Serra Angel", "Belltower Sphinx")]);
    t.to(Step::CombatDamage);
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert_eq!((before.0 - cards(&t, A), before.1 - cards(&t, B)), (0, 4));
}

/// Both blockers' controller sacrifices, after the blockers died (ruling).
#[test]
fn phyrexian_obliterator() {
    let mut t = duel(
        (&["Phyrexian Obliterator"], &[]),
        (&["Grizzly Bears", "Hill Giant"], &[]),
    );
    t.attack(&["Phyrexian Obliterator"]);
    let on = "Phyrexian Obliterator";
    t.block(&[("Grizzly Bears", on), ("Hill Giant", on)]);
    t.to(Step::CombatDamage);
    assert_eq!(t.game.stack().len(), 2);
    let before = permanents(&t, B);
    finish(&mut t);
    assert_eq!(before - permanents(&t, B), 5);
}

/// It was a creature as it left, so its last damage counts (ruling).
#[test]
fn phyrexian_totem() {
    let mut t = duel((&["Phyrexian Totem"], &[]), (&["Craw Wurm"], &[]));
    t.activate(A, "Phyrexian Totem", &[]);
    t.resolve();
    t.attack(&["Phyrexian Totem"]);
    t.block(&[("Craw Wurm", "Phyrexian Totem")]);
    t.to(Step::CombatDamage);
    assert!(t.in_graveyard(A, "Phyrexian Totem"));
    finish(&mut t);
    assert_eq!(permanents(&t, A), 34);
}

/// All damage to it is replaced, whoever deals it.
#[test]
fn dralnu() {
    let mut t = duel((&["Dralnu, Lich Lord"], &[]), (&["Grizzly Bears", "Hill Giant"], &[]));
    t.attack(&["Dralnu, Lich Lord"]);
    let on = "Dralnu, Lich Lord";
    t.block(&[("Grizzly Bears", on), ("Hill Giant", on)]);
    while !(t.has_priority() && t.game.step() == Step::CombatDamage) {
        let not = Choice::Object(t.on_field(on));
        let c = t.options().iter().find(|c| **c != not && **c != Choice::Pass);
        let c = c.unwrap_or(&Choice::Pass).clone();
        let land = t.asked() == "priority";
        t.submit(if land { Choice::Pass } else { c });
    }
    assert!(t.lives(on));
    assert_eq!(permanents(&t, A), 36);
}

// ---- "Attacks and isn't blocked" ----

/// The one who is attacked discards, and there is no combat damage.
#[test]
fn cloak_of_confusion() {
    let mut t = real(&["Cloak of Confusion", "Hill Giant", "Shock"])
        .players(3)
        .field(A, &lands_and(&["Hill Giant"]))
        .hand(A, &["Cloak of Confusion"])
        .hand(B, &["Shock"])
        .hand(C, &["Shock"])
        .start();
    t.cast_and_resolve(A, "Cloak of Confusion", &[t.target("Hill Giant")]);
    t.attack_what(Target::Player(C), &["Hill Giant"]);
    t.until(|t| t.asked() == "may");
    t.yes();
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(C), t.hand_size(B), t.hand_size(C)), (20, 1, 0));
}

/// Choosing to destroy the artifact is enough, whether or not it was regenerated (rule
/// 118.12: "regardless of what events actually occurred").
#[test]
#[ignore = "card: it still deals combat damage if the artifact was regenerated"]
fn floral_spuzzem() {
    for regenerates in [false, true] {
        let mut t = duel((&["Floral Spuzzem"], &[]), (&["Ornithopter", "Welding Jar"], &[]));
        t.attack(&["Floral Spuzzem"]);
        t.block(&[]);
        let target = Choice::Target(t.target("Ornithopter"));
        t.submit(target);
        if regenerates {
            t.activate(B, "Welding Jar", &[t.target("Ornithopter")]);
            t.resolve();
        }
        t.resolve();
        t.yes();
        assert_eq!(t.lives("Ornithopter"), regenerates);
        t.to(Step::PostcombatMain);
        assert_eq!(t.life(B), 20, "{regenerates}");
    }
}

/// The one it attacks is the one who may draw, or who sacrifices.
#[test]
fn the_defending_player() {
    let mut t = real(&["Harbor Guardian", "Kibo, Uktabi Prince", "Ornithopter"])
        .players(3)
        .field(A, &["Harbor Guardian", "Kibo, Uktabi Prince", "Ornithopter"])
        .field(B, &["Ornithopter"])
        .field(C, &["Ornithopter"])
        .start();
    let hands = |t: &Table| [A, B, C].map(|p| t.hand_size(p));
    let before = hands(&t);
    t.attack_what(Target::Player(C), &["Harbor Guardian", "Kibo, Uktabi Prince"]);
    let mut asked = vec![];
    while !t.game.stack().is_empty() || !t.has_priority() {
        if t.asked() == "may" {
            asked.push(t.asked_player());
            t.yes();
        } else if t.has_priority() {
            t.resolve();
        } else {
            t.submit(t.options()[0].clone());
        }
    }
    assert_eq!(asked, [C]);
    assert_eq!(hands(&t), [before[0], before[1], before[2] + 1]);
    assert_eq!(
        [A, B, C].map(|p| t.in_graveyard(p, "Ornithopter")),
        [false, false, true]
    );
}

/// The attacker's controller is asked for the mana, only if its controller is attacked.
#[test]
#[ignore = "card: nobody is asked to pay"]
fn kazuul() {
    for pays in [false, true] {
        let mut t = duel((&["Hill Giant"], &[]), (&["Kazuul, Tyrant of the Cliffs"], &[]));
        t.attack(&["Hill Giant"]);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.asked_player()), ("may_pay", A));
        if pays {
            t.yes();
        } else {
            t.no();
        }
        t.whatever();
        assert_eq!(t.lives("Ogre"), !pays);
    }
}

// ---- Paying as it resolves ----

/// The ability pays any number of times, and all copies can be cast (rulings).
#[test]
fn bloodthirsty_adversary() {
    let mut s = setup_and(
        (&[], &["Bloodthirsty Adversary"]),
        (&[], &[]),
        &["Shock", "Lightning Bolt", "Divination"],
    );
    s.seat(A).graveyard = ["Shock", "Lightning Bolt"].map(String::from).to_vec();
    let mut t = s.start();
    t.cast(A, "Bloodthirsty Adversary", &[]);
    t.resolve();
    t.resolve();
    let mut asked = vec![];
    while !t.game.stack().is_empty() || !t.has_priority() {
        let kind = t.asked();
        let c = match kind.as_str() {
            "priority" => Choice::Pass,
            "choose_x" => Choice::Number(2),
            "pay_mana" => Choice::AutoPay,
            "choose_target" if t.options().contains(&Choice::Target(Target::Player(B))) => {
                Choice::Target(Target::Player(B))
            }
            _ if t.options().contains(&Choice::Yes) => Choice::Yes,
            _ => t.options()[0].clone(),
        };
        asked.push((kind, c.clone()));
        t.submit(c);
    }
    assert_eq!(counters(&t, "Bloodthirsty Adversary", "+1/+1"), 2, "{asked:?}");
    assert_eq!(t.life(B), 15, "{asked:?}");
    assert!(t.in_exile("Shock") && t.in_exile("Lightning Bolt"));
}

/// It counts itself (ruling).
#[test]
#[ignore = "card: doesn't count itself"]
fn emrakuls_evangel() {
    let field = ["Emrakul's Evangel", "Grizzly Bears", "Hill Giant"];
    let mut t = duel((&field, &[]), (&[], &[]));
    let c = t.activations("Emrakul's Evangel")[0].clone();
    t.submit(c);
    while !t.has_priority() {
        let two = Choice::Number(2);
        let c = if t.options().contains(&two) {
            two
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    finish(&mut t);
    assert_eq!(t.all_on_field("Eldrazi Horror").len(), 3);
}

/// The creature that dealt the damage is gone, so it can't be sacrificed, and nothing is drawn.
#[test]
fn ogre_head_helm() {
    for gone in [false, true] {
        let mut t = duel((&["Ogre-Head Helm"], &["Hill Giant"]), (&[], &["Shock"]));
        t.attack(&["Ogre-Head Helm"]);
        t.to(Step::CombatDamage);
        if gone {
            t.cast(B, "Shock", &[t.target("Ogre-Head Helm")]);
            t.resolve();
        }
        t.resolve();
        eager(&mut t);
        assert_eq!(
            (t.hand_size(A), t.in_graveyard(A, "Hill Giant")),
            if gone { (1, false) } else { (3, true) }
        );
    }
}

/// "If you sacrifice Popular Egotist, its last ability will trigger" (ruling).
#[test]
fn popular_egotist() {
    let mut t = duel((&["Popular Egotist"], &["Fling"]), (&[], &[]));
    t.cast(A, "Fling", &[Target::Player(B)]);
    t.whatever();
    finish(&mut t);
    assert_eq!((t.life(A), t.life(B)), (21, 16));
}

/// The opponent chooses between your card and their life.
#[test]
fn tell_me_what_you_see() {
    for draws in [true, false] {
        let mut t = duel((&[], &["Tell Me What You See"]), (&[], &[]));
        t.cast(A, "Tell Me What You See", &[]);
        t.resolve();
        t.whatever();
        t.resolve();
        assert_eq!((t.asked().as_str(), t.asked_player()), ("may", B));
        if draws {
            t.yes();
        } else {
            t.no();
        }
        let surveils = !t.has_priority() && t.asked_player() == A;
        t.whatever();
        let after = (t.hand_size(A), t.life(B), surveils);
        assert_eq!(after, if draws { (1, 20, false) } else { (0, 16, true) });
    }
}

// ---- Others ----

/// The Scimitar gives its bonus before her power is used.
#[test]
fn amy_rose() {
    let mut t = duel((&["Amy Rose", "Hill Giant", "Leonin Scimitar"], &[]), (&[], &[]));
    t.attack(&["Amy Rose", "Hill Giant"]);
    t.submit(Choice::Target(t.target("Leonin Scimitar")));
    t.submit(Choice::Target(t.target("Hill Giant")));
    t.resolve();
    assert_eq!((t.pt("Amy Rose"), t.pt("Hill Giant")), ((4, 4), (7, 3)));
}

/// "Other" leaves out the one that says it.
#[test]
#[ignore = "card: she can choose herself"]
fn amy_rose_and_others() {
    let mut t = duel((&["Amy Rose", "Hill Giant", "Leonin Scimitar"], &[]), (&[], &[]));
    t.attack(&["Amy Rose", "Hill Giant"]);
    t.submit(Choice::Target(t.target("Leonin Scimitar")));
    assert_eq!(t.asked(), "choose_target");
    assert!(!t.options().contains(&Choice::Target(t.target("Amy Rose"))));
}

/// All damage by that spell this turn is prevented.
#[test]
fn hidden_retreat() {
    let mut t = duel((&["Hidden Retreat"], &["Hill Giant"]), (&[], &["Lightning Bolt"]));
    t.cast(B, "Lightning Bolt", &[Target::Player(A)]);
    let bolt = t.game.stack()[0].id;
    t.give_priority(A);
    let c = t.activations("Hidden Retreat")[0].clone();
    t.submit(c);
    while !t.has_priority() {
        let spell = t.options().iter().find(|c| matches!(c, Choice::Target(_)));
        let c = spell.unwrap_or(&t.options()[0]).clone();
        t.submit(c);
    }
    assert_eq!((t.hand_size(A), t.game.stack().len()), (0, 2));
    t.resolve_all();
    assert_eq!(t.life(A), 20, "{bolt:?}");
}

/// Put onto the battlefield tapped by something else, a land always enters untapped (ruling).
#[test]
fn horizon_explorer() {
    let mut t = setup_and((&["Horizon Explorer"], &["Rampant Growth"]), (&[], &[]), &[])
        .on_top(A, &["Forest", "Forest"])
        .start();
    let tapped = |t: &Table| {
        let all = t.all_on_field("Forest").into_iter();
        all.filter(|id| t.game.object(*id).unwrap().tapped).count()
    };
    t.cast(A, "Rampant Growth", &[]);
    let before = tapped(&t);
    finish(&mut t);
    assert_eq!((t.all_on_field("Forest").len(), tapped(&t) - before), (17, 0));
}

/// It loses its abilities for a player who pays, not for the turn after.
#[test]
fn nullhide_ferox() {
    let mut t = duel((&["Nullhide Ferox"], &["Shock"]), (&[], &["Shock"]));
    assert!(!t.castable("Shock"));
    t.activate(B, "Nullhide Ferox", &[]);
    t.resolve();
    t.give_priority(A);
    assert!(t.castable("Shock"));
    t.cast(B, "Shock", &[t.target("Nullhide Ferox")]);
    t.resolve();
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!t.castable("Shock"));
}

/// Whoever takes the counters can't attack its controller, "even creatures that weren't on the
/// battlefield as the ability resolved" (ruling).
#[test]
fn orzhov_advokist() {
    let mut t = duel((&["Orzhov Advokist"], &[]), (&["Grizzly Bears"], &["Raging Goblin"]));
    t.go_to_turn(3, Step::Upkeep);
    t.resolve();
    assert_eq!(t.asked_player(), A);
    t.no();
    assert_eq!(t.asked_player(), B);
    eager(&mut t);
    assert_eq!(t.pt("Grizzly Bears"), (4, 4));
    t.go_to_turn(4, Step::PrecombatMain);
    t.cast_and_resolve(B, "Raging Goblin", &[]);
    let attack = |t: &Table| t.options().iter().any(|c| matches!(c, Choice::Attack { .. }));
    t.until(|t| attack(t) || t.game.step() == Step::PostcombatMain);
    assert_eq!(t.game.step(), Step::PostcombatMain);
}

/// She enters with one counter as a commander that was cast once, and only what gets through to
/// the player is tripled (rulings).
#[test]
fn jeska() {
    let mut t = setup_and(
        (&["Craw Wurm"], &[]),
        (&["Grizzly Bears"], &[]),
        &["Jeska, Thrice Reborn"],
    )
    .commanders(A, &["Jeska, Thrice Reborn"])
    .life(B, 40)
    .start();
    t.cast_commander(A, "Jeska, Thrice Reborn");
    t.resolve_all();
    assert_eq!(counters(&t, "Jeska, Thrice Reborn", "loyalty"), 1);
    let zero = t.activations("Jeska, Thrice Reborn")[0].clone();
    t.submit(zero);
    t.submit(Choice::Target(t.target("Craw Wurm")));
    t.resolve();
    t.attack(&["Craw Wurm"]);
    t.block(&[]);
    t.to(Step::CombatDamage);
    assert_eq!(t.life(B), 22);
}

/// The Equipment can't attach to anything any more once it lost its reconfigure (ruling).
#[test]
fn tamiyos_compleation() {
    let field = ["Lizard Blades", "Grizzly Bears", "Brass Squire"];
    let mut t = duel((&field, &["Tamiyo's Compleation"]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    let c = t.activations("Lizard Blades")[0].clone();
    t.submit(c);
    while !t.has_priority() {
        let c = if t.options().contains(&Choice::Target(bears)) {
            Choice::Target(bears)
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    t.resolve();
    assert!(!t.now("Lizard Blades").is(CardType::Creature));
    t.cast(A, "Tamiyo's Compleation", &[t.target("Lizard Blades")]);
    t.resolve();
    // Still attached, still no creature, and it gives nothing.
    assert_eq!(t.object("Lizard Blades").attached_to, Some(t.on_field("Grizzly Bears")));
    assert!(!t.now("Lizard Blades").is(CardType::Creature));
    assert!(!t.now("Grizzly Bears").has(&Keyword::DoubleStrike));
    t.resolve();
    let blades = t.object("Lizard Blades");
    assert!(blades.attached_to.is_none() && blades.tapped);
    assert!(t.now("Lizard Blades").is(CardType::Creature));
    let c = t.activations("Brass Squire")[0].clone();
    t.submit(c);
    t.submit(Choice::Target(t.target("Lizard Blades")));
    t.submit(Choice::Target(bears));
    finish(&mut t);
    assert!(t.object("Lizard Blades").attached_to.is_none());
}

/// The Aura that came at instant speed goes at the end of that turn, and stays otherwise.
#[test]
fn grave_servitude() {
    for own_turn in [true, false] {
        let mut t = duel((&["Hill Giant"], &["Grave Servitude"]), (&[], &[]));
        if !own_turn {
            t.go_to_turn(2, Step::PrecombatMain);
        }
        t.give_priority(A);
        let giant = t.target("Hill Giant");
        let by = t.ways("Grave Servitude")[0].1.clone();
        t.cast_by_at(A, "Grave Servitude", &by, &[giant]);
        t.resolve();
        assert_eq!(t.pt("Hill Giant"), (6, 2));
        t.to(Step::End);
        assert!(t.lives("Grave Servitude"));
        t.go_to_turn(4, Step::Upkeep);
        assert_eq!(t.lives("Grave Servitude"), own_turn);
    }
}

/// It works from the command zone too, once.
#[test]
fn sidar_jabari_in_the_command_zone() {
    let mut t = setup_and(
        (&["Knight Errant"], &["Hill Giant"]),
        (&[], &[]),
        &["Sidar Jabari of Zhalfir"],
    )
    .commanders(A, &["Sidar Jabari of Zhalfir"])
    .start();
    t.attack(&["Knight Errant"]);
    assert_eq!(t.game.stack().len(), 1);
    finish(&mut t);
    assert_eq!((t.hand_size(A), t.game.player(A).graveyard.len()), (1, 1));
}

/// "After you tap creatures or not, the reflexive triggered ability triggers" (ruling).
#[test]
#[ignore = "card: does nothing if no creature was tapped"]
fn teferi_akosa() {
    for tapping in [0, 2] {
        let field = ["Craw Wurm", "Grizzly Bears", "Hill Giant", "Invasion of New Phyrexia"];
        let mut t = duel((&field, &[]), (&["Memnite", "Leonin Scimitar", "Mind Stone"], &[]));
        t.attack_what(t.target("Invasion of New Phyrexia"), &["Craw Wurm"]);
        t.block(&[]);
        t.until(|t| t.asked() == "may_cast");
        t.submit(t.options()[0].clone());
        t.resolve_all();
        t.to(Step::PostcombatMain);
        let three = t.activations("Teferi Akosa of Zhalfir").pop().unwrap();
        t.submit(three);
        t.resolve();
        for _ in 0..tapping {
            let c = t.options().iter().find(|c| matches!(c, Choice::Object(_)));
            let c = c.unwrap().clone();
            t.submit(c);
        }
        while !t.has_priority() && t.asked() != "choose_target" {
            t.submit(Choice::Done);
        }
        assert_eq!(t.asked(), "choose_target", "{tapping}");
        let mut names: Vec<String> = vec![];
        for c in t.options() {
            if let Choice::Target(Target::Object(id)) = c {
                names.push(t.game.name(*id).to_string());
            }
        }
        names.sort();
        let all: &[&str] = match tapping {
            0 => &["Memnite"],
            _ => &["Leonin Scimitar", "Memnite", "Mind Stone"],
        };
        assert_eq!(names, all);
    }
}

/// Their artifacts have no usable abilities, mana abilities included. Your own have.
#[test]
fn karn() {
    let mut t = duel(
        (&["Karn, the Great Creator", "Darksteel Ingot"], &[]),
        (&["Mind Stone"], &[]),
    );
    let makes_mana = |t: &Table, name: &str| {
        let id = t.on_field(name);
        let of = |c: &Choice| matches!(c, Choice::TapForMana { object, .. } if *object == id);
        t.options().iter().any(of)
    };
    assert!(makes_mana(&t, "Darksteel Ingot"));
    let one = t.activations("Karn, the Great Creator")[0].clone();
    t.submit(one);
    t.submit(Choice::Target(t.target("Mind Stone")));
    t.whatever();
    t.resolve();
    assert_eq!(t.pt("Mind Stone"), (2, 2));
    t.give_priority(B);
    assert!(!makes_mana(&t, "Mind Stone") && t.activations("Mind Stone").is_empty());
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.pt("Mind Stone"), (2, 2));
    t.go_to_turn(3, Step::Upkeep);
    assert!(!t.now("Mind Stone").is(CardType::Creature));
}

/// Mana abilities go on, and spells with that name cost more (rulings).
#[test]
fn disruptor_flute() {
    let mut t = duel((&[], &["Disruptor Flute"]), (&["Mind Stone"], &["Mind Stone"]));
    t.cast(A, "Disruptor Flute", &[]);
    t.resolve();
    t.submit(Choice::Word("Mind Stone".into()));
    t.go_to_turn(2, Step::PrecombatMain);
    let stone = t.on_field("Mind Stone");
    let taps = |c: &Choice| matches!(c, Choice::TapForMana { object, .. } if *object == stone);
    assert!(t.options().iter().any(taps) && t.activations("Mind Stone").is_empty());
    t.cast(B, "Mind Stone", &[]);
    let tapped = |id: &&ObjectId| t.game.object(**id).unwrap().tapped && t.game.controller(**id) == Some(B);
    assert_eq!(t.game.battlefield().iter().filter(tapped).count(), 5);
}

/// Creatures with exactly that much power live.
#[test]
fn localized_destruction() {
    let field = ["Raging Goblin", "Grizzly Bears", "Craw Wurm"];
    let mut t = duel((&field, &["Localized Destruction"]), (&["Raging Goblin"], &[]));
    t.cast(A, "Localized Destruction", &[]);
    t.resolve();
    eager(&mut t);
    let left = t.all_on_field("Raging Goblin");
    assert_eq!((left.len(), t.game.controller(left[0])), (1, Some(A)));
    assert!(!t.lives("Grizzly Bears") && !t.lives("Craw Wurm"));
}

/// Up to seven cards instead of the draw step.
#[test]
fn damia() {
    let mut t = duel((&["Damia, Sage of Stone"], &["Hill Giant", "Hill Giant"]), (&[], &[]));
    t.go_to_turn(3, Step::Upkeep);
    t.resolve();
    assert_eq!(t.hand_size(A), 7);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.hand_size(A), 7);
    // With seven cards it doesn't trigger (ruling).
    t.go_to_turn(5, Step::Upkeep);
    assert!(t.game.stack().is_empty());
}

/// Recover: half your life, rounded up, or it is exiled (rule 702.59a).
#[test]
fn garzas_assassin() {
    for pays in [false, true] {
        let mut s = setup_and((&["Hill Giant"], &[]), (&[], &["Murder"]), &["Garza's Assassin"]).life(A, 15);
        s.seat(A).graveyard = vec!["Garza's Assassin".into()];
        let mut t = s.start();
        t.cast(B, "Murder", &[t.target("Hill Giant")]);
        t.resolve();
        t.resolve();
        if pays {
            t.yes();
        } else {
            t.no();
        }
        assert_eq!(t.life(A), if pays { 7 } else { 15 });
        let where_it_is = (t.holds(A, "Garza's Assassin"), t.in_exile("Garza's Assassin"));
        assert_eq!(where_it_is, (pays, !pays));
    }
}

/// The Equipment stays when the creature goes back, on nothing.
#[test]
fn unexpected_request() {
    let mut t = duel((&["Leonin Scimitar"], &["Unexpected Request"]), (&["Hill Giant"], &[]));
    t.cast(A, "Unexpected Request", &[t.target("Hill Giant")]);
    t.resolve();
    let scimitar = t.on_field("Leonin Scimitar");
    t.submit(Choice::Object(scimitar));
    t.whatever();
    assert_eq!(t.pt("Hill Giant"), (4, 4));
    t.attack(&["Hill Giant"]);
    t.to(Step::End);
    t.resolve_all();
    assert!(t.object("Leonin Scimitar").attached_to.is_none());
    assert_eq!((t.pt("Hill Giant"), t.life(B)), ((3, 3), 16));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.game.controller(t.on_field("Hill Giant")), Some(B));
}

/// The copy is a 1/1 of more types, which gets the bonus for them.
#[test]
fn brenard() {
    let mut t = duel((&["Brenard, Ginger Sculptor", "Hill Giant"], &["Murder"]), (&[], &[]));
    t.cast(A, "Murder", &[t.target("Hill Giant")]);
    eager(&mut t);
    let copy = t.now("Hill Giant");
    assert!(copy.is(CardType::Artifact) && copy.is(CardType::Creature));
    assert_eq!(t.pt("Hill Giant"), (3, 3));
    assert!(t.in_exile("Hill Giant"));
    // It is a token, so it isn't copied again. As a creature it has to wait for its {T}.
    assert!(t.activations("Hill Giant").is_empty());
    t.go_to_turn(3, Step::PrecombatMain);
    let way = t.activations("Hill Giant")[0].clone();
    t.submit(way);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.lives("Hill Giant")), (23, false));
}

/// The size is set as it resolves (ruling).
#[test]
fn baru() {
    let baru = "Baru, Fist of Krosa";
    let mut t = duel((&[baru], &[baru, "Armageddon"]), (&[], &[]));
    t.activate(A, baru, &[]);
    t.whatever();
    t.resolve();
    assert_eq!(t.pt("Wurm"), (40, 40));
    t.cast_and_resolve(A, "Armageddon", &[]);
    assert_eq!(t.pt("Wurm"), (40, 40));
}

/// Only black cards count, and the top three of them are exiled.
#[test]
fn spinning_darkness() {
    let mut s = setup_and(
        (&[], &["Spinning Darkness"]),
        (&["Hill Giant"], &[]),
        &["Bog Imp", "Scathe Zombies", "Black Cat", "Drudge Skeletons", "Shock"],
    );
    // The last one is on top.
    let cards = ["Bog Imp", "Scathe Zombies", "Shock", "Black Cat", "Drudge Skeletons"];
    s.seat(A).graveyard = cards.map(String::from).to_vec();
    let mut t = s.start();
    let by = t.ways("Spinning Darkness").pop().unwrap().1;
    t.cast_by_at(A, "Spinning Darkness", &by, &[t.target("Hill Giant")]);
    t.whatever();
    let left = ["Bog Imp", "Shock"];
    for c in cards {
        assert_eq!(t.in_graveyard(A, c), left.contains(&c), "{c}");
    }
    finish(&mut t);
    assert_eq!((t.life(A), t.lives("Hill Giant")), (23, false));
}

/// "If a spell or ability an opponent controls causes you to discard this card", also next to
/// Leyline of the Void (ruling). Your own spells don't help.
#[test]
fn dodecapod() {
    for others in [&[][..], &["Leyline of the Void"]] {
        let mut t = duel((&[], &["Dodecapod"]), (others, &["Mind Rot"]));
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(B, "Mind Rot", &[Target::Player(A)]);
        finish(&mut t);
        assert_eq!(t.pt("Dodecapod"), (5, 5));
    }
    let mut t = duel((&[], &["Dodecapod", "Mind Rot"]), (&[], &[]));
    t.cast(A, "Mind Rot", &[Target::Player(A)]);
    finish(&mut t);
    assert!(t.in_graveyard(A, "Dodecapod"));
}

/// The first spell with X in its cost each turn is cheaper, no other one (rulings).
#[test]
fn zimone() {
    let mut t = duel((&["Zimone, Infinite Analyst"], &["Blaze"; 4]), (&[], &[]));
    let most = |t: &mut Table| {
        let spell = Choice::Cast(t.in_hand(A, "Blaze"));
        t.submit(spell);
        let mut most = 0;
        while !t.has_priority() {
            let c = match t.asked().as_str() {
                "choose_x" => {
                    let n = t.options().iter().filter_map(|c| match c {
                        Choice::Number(n) => Some(*n),
                        _ => None,
                    });
                    most = n.max().unwrap();
                    Choice::Number(0)
                }
                "choose_target" => Choice::Target(Target::Player(B)),
                "pay_mana" => Choice::AutoPay,
                _ => t.options()[0].clone(),
            };
            t.submit(c);
        }
        t.resolve_all();
        most
    };
    // 40 lands: one for {R}.
    assert_eq!(most(&mut t), 39);
    assert_eq!(counters(&t, "Zimone, Infinite Analyst", "+1/+1"), 2);
    assert_eq!(most(&mut t), 38);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(most(&mut t), 41);
    assert_eq!(most(&mut t), 38);
}

/// Damage by a source exiles a card of that source's controller, which her controller may use.
#[test]
fn rona() {
    for card in ["Hill Giant", "Forest"] {
        let rona = "Rona, Herald of Invasion";
        let mut t = duel((&[rona], &[]), (&[], &["Shock", card]));
        let turn = t.activations(rona).pop().unwrap();
        t.submit(turn);
        t.whatever();
        t.resolve();
        let rona = "Rona, Tolarian Obliterator";
        t.cast(B, "Shock", &[t.target(rona)]);
        t.resolve();
        let before = t.all_on_field(card).len();
        t.resolve();
        eager(&mut t);
        assert_eq!(t.hand_size(B), 0);
        let all = t.all_on_field(card);
        assert_eq!(all.len(), before + 1);
        assert_eq!(t.game.controller(*all.last().unwrap()), Some(A), "{card}");
    }
}
