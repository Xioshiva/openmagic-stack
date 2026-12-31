//! Which player or object a trigger means: the one that attacked, that was attacked, that is
//! enchanted, and what is chosen by each player for itself.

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

fn named(t: &Table, p: PlayerId, name: &str) -> Vec<ObjectId> {
    let all = t.all_on_field(name).into_iter();
    all.filter(|id| t.game.controller(*id) == Some(p)).collect()
}

/// One creature phases out for each kicker that was paid.
#[test]
#[ignore = "card: it never counts as kicked"]
fn temporal_firestorm() {
    let bears = ["Grizzly Bears", "Grizzly Bears", "Grizzly Bears"];
    for paid in 0..=2 {
        let mut t = duel((&bears, &["Temporal Firestorm"]), (&["Colossal Dreadmaw"], &[]));
        let card = t.in_hand(A, "Temporal Firestorm");
        t.submit(Choice::Cast(card));
        for n in 0..2 {
            assert_eq!(t.asked(), "pay_extra");
            t.submit(if n < paid { Choice::Yes } else { Choice::No });
        }
        if t.asked() == "pay_mana" {
            t.submit(Choice::AutoPay);
        }
        t.resolve();
        while !t.has_priority() {
            let one = t.options().iter().find(|c| matches!(c, Choice::Object(_))).cloned();
            t.submit(one.unwrap_or(Choice::Done));
        }
        assert_eq!(t.object("Colossal Dreadmaw").damage, 5);
        t.go_to_turn(3, Step::PrecombatMain);
        assert_eq!(t.all_on_field("Grizzly Bears").len(), paid);
    }
}

/// All of the tokens are exiled at end of combat, and each blocks the one that it is.
#[test]
fn mirror_match() {
    let mut t = duel((&["Hill Giant", "Grizzly Bears"], &[]), (&[], &["Mirror Match"]));
    t.attack(&["Hill Giant", "Grizzly Bears"]);
    t.to(Step::DeclareBlockers);
    t.cast_and_resolve(B, "Mirror Match", &[]);
    for n in ["Hill Giant", "Grizzly Bears"] {
        assert_eq!(named(&t, B, n).len(), 1, "{n}");
    }
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 20);
    for n in ["Hill Giant", "Grizzly Bears"] {
        assert_eq!(named(&t, B, n).len(), 0, "{n}");
    }
}

/// Once for each planeswalker that is attacked (ruling).
#[test]
#[ignore = "engine: only once for all planeswalkers"]
fn oath_of_kaya() {
    let mine = ["Oath of Kaya", "Jace Beleren", "Ajani Goldmane"];
    let mut t = duel((&mine, &[]), (&["Hill Giant", "Grizzly Bears", "Craw Wurm"], &[]));
    t.until(|t| t.game.turn() == 2 && *t.kind() == DecisionKind::DeclareAttackers);
    let (jace, ajani) = (t.target("Jace Beleren"), t.target("Ajani Goldmane"));
    for (n, defender) in [("Hill Giant", jace), ("Grizzly Bears", jace), ("Craw Wurm", ajani)] {
        let attacker = t.on_field(n);
        t.submit(Choice::Attack { attacker, defender });
    }
    if *t.kind() == DecisionKind::DeclareAttackers {
        t.submit(Choice::Done);
    }
    finish(&mut t);
    assert_eq!((t.life(A), t.life(B)), (24, 16));
}

/// "That attacking player may create a Zombie", and only when the player is attacked.
#[test]
fn curse_of_shallow_graves() {
    let mut t = setup(
        (&["Hill Giant", "Grizzly Bears"], &["Curse of Shallow Graves"]),
        (&[], &[]),
    )
    .players(3)
    .start();
    t.cast_and_resolve(A, "Curse of Shallow Graves", &[Target::Player(B)]);
    t.attack(&["Hill Giant", "Grizzly Bears"]);
    t.resolve_all();
    assert_eq!((t.asked().as_str(), t.asked_player()), ("may", A));
    t.yes();
    finish(&mut t);
    assert_eq!((named(&t, A, "Zombie").len(), named(&t, B, "Zombie").len()), (1, 0));
    t.go_to_turn(4, Step::PrecombatMain);
    t.attack_what(Target::Player(C), &["Hill Giant"]);
    assert!(t.game.stack().is_empty());
}

/// It deals damage for the cards in the hand of the player who attacked.
#[test]
fn emberwilde_captain() {
    let mut t = duel(
        (&[], &["Emberwilde Captain"]),
        (&["Hill Giant"], &["Shock", "Shock", "Shock"]),
    );
    t.cast_and_resolve(A, "Emberwilde Captain", &[]);
    t.until(|t| t.game.turn() == 2 && *t.kind() == DecisionKind::DeclareAttackers);
    let hand = t.hand_size(B) as i32;
    let attacker = t.on_field("Hill Giant");
    t.submit(Choice::Attack {
        attacker,
        defender: Target::Player(A),
    });
    if *t.kind() == DecisionKind::DeclareAttackers {
        t.submit(Choice::Done);
    }
    t.resolve_all();
    assert_eq!((hand, t.life(B)), (4, 16));
}

/// The cards of the enchanted player, whoever's turn it is.
#[test]
#[ignore = "card: it counts the cards of the active player"]
fn fraying_sanity() {
    let mut t = duel((&[], &["Fraying Sanity", "Tome Scour"]), (&[], &[]));
    t.cast_and_resolve(A, "Fraying Sanity", &[Target::Player(B)]);
    t.cast_and_resolve(A, "Tome Scour", &[Target::Player(B)]);
    assert_eq!(t.game.player(B).graveyard.len(), 5);
    t.to(Step::End);
    t.resolve_all();
    assert_eq!(t.game.player(B).graveyard.len(), 10);
}

/// The creature isn't face down any more when it was turned face up.
#[test]
#[ignore = "card: it never triggers"]
fn sumala_sentry() {
    let mut t = duel((&["Sumala Sentry"], &["Battering Craghorn"]), (&[], &[]));
    t.cast_by(A, "Battering Craghorn", "morph");
    t.resolve_all();
    let up = |c: &&Choice| matches!(c, Choice::Special { .. });
    let up = t.options().iter().find(up).cloned().unwrap();
    t.submit(up);
    finish(&mut t);
    assert_eq!(counters(&t, "Sumala Sentry", "+1/+1"), 1);
    assert_eq!(counters(&t, "Battering Craghorn", "+1/+1"), 1);
}

/// "Its power is 4 or greater" is about the moment before it died, with its counters.
#[test]
fn syr_vondam() {
    for (might, killed) in [(false, false), (true, true)] {
        let name = "Syr Vondam, Sunstar Exemplar";
        let hand = ["Giant Growth", "Shock", "Shock", "Shock"];
        let mut t = duel((&[name], &hand), (&["Craw Wurm"], &[]));
        let at = t.target(name);
        let shocks = if might {
            t.cast_and_resolve(A, "Giant Growth", &[at]);
            3
        } else {
            1
        };
        for _ in 0..shocks {
            t.cast_and_resolve(A, "Shock", &[at]);
        }
        assert!(!t.lives(name));
        if t.asked() == "choose_target" {
            let wurm = t.target("Craw Wurm");
            t.submit(Choice::Target(wurm));
        }
        finish(&mut t);
        assert_eq!(!t.lives("Craw Wurm"), killed);
    }
}

/// Each opponent gives up the greatest of their own.
#[test]
fn soul_shatter() {
    let mut t = setup_and(
        (&["Colossal Dreadmaw"], &["Soul Shatter"]),
        (&["Hill Giant", "Grizzly Bears"], &[]),
        &["Serra Angel", "Craw Wurm"],
    )
    .players(3)
    .field(C, &["Serra Angel", "Craw Wurm", "Grizzly Bears"])
    .start();
    t.cast(A, "Soul Shatter", &[]);
    finish(&mut t);
    assert!(t.lives("Colossal Dreadmaw") && t.lives("Serra Angel"));
    assert!(!t.lives("Hill Giant") && !t.lives("Craw Wurm"));
    assert_eq!(t.all_on_field("Grizzly Bears").len(), 2);
}

/// It isn't for the creatures of others, and the life goes to the one with the Curse.
#[test]
fn trespassers_curse() {
    let mut t = duel(
        (&[], &["Trespasser's Curse", "Grizzly Bears"]),
        (&[], &["Dragon Fodder"]),
    );
    t.cast_and_resolve(A, "Trespasser's Curse", &[Target::Player(B)]);
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert_eq!((t.life(A), t.life(B)), (20, 20));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Dragon Fodder", &[]);
    finish(&mut t);
    assert_eq!((t.life(A), t.life(B)), (22, 18));
}

/// "Creatures you control can't be the targets" is a rule for the turn, so it is true also
/// for those that come later (ruling on Display of Dominance, rule 611.2c).
#[test]
fn later_ones_are_no_targets_either() {
    let mut t = duel(
        (&["Veilstone Amulet"], &["Giant Growth", "Ambush Viper"]),
        (&[], &["Doom Blade"]),
    );
    t.cast_and_resolve(A, "Ambush Viper", &[]);
    t.give_priority(B);
    assert!(!t.castable("Doom Blade"), "though it came after the trigger resolved");
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.castable("Doom Blade"));
}

/// Under the control of the player with Athreos; but a card that has left the graveyard
/// again by then stays where it is (ruling).
#[test]
fn athreos() {
    let name = "Athreos, Shroud-Veiled";
    for removed in [false, true] {
        let theirs = ["Grizzly Bears", "Tormod's Crypt"];
        let mut t = duel((&[name], &["Shock"]), (&theirs, &[]));
        t.until(|t| t.asked() == "choose_target");
        let bears = t.target("Grizzly Bears");
        t.submit(Choice::Target(bears));
        t.resolve_all();
        t.cast(A, "Shock", &[bears]);
        t.resolve();
        assert!(t.in_graveyard(B, "Grizzly Bears"));
        if removed {
            t.activate(B, "Tormod's Crypt", &[Target::Player(B)]);
        }
        t.resolve_all();
        assert_eq!(t.in_exile("Grizzly Bears"), removed);
        assert_eq!(named(&t, A, "Grizzly Bears").len(), !removed as usize);
    }
}

/// One counter for each creature that would have dealt damage (ruling on Nine Lives).
#[test]
#[ignore = "card: one counter for all creatures"]
fn ironscale_hydra() {
    let hydra = "Ironscale Hydra";
    let mut t = duel((&[hydra], &[]), (&["Hill Giant", "Grizzly Bears"], &[]));
    t.attack(&[hydra]);
    t.block(&[("Hill Giant", hydra), ("Grizzly Bears", hydra)]);
    t.to(Step::PostcombatMain);
    assert_eq!(counters(&t, hydra, "+1/+1"), 2);
}

/// One counter for each source (ruling).
#[test]
#[ignore = "card: one counter for all sources"]
fn nine_lives() {
    let mut t = duel((&["Nine Lives"], &[]), (&["Hill Giant", "Grizzly Bears"], &[]));
    t.until(|t| t.game.turn() == 2 && *t.kind() == DecisionKind::DeclareAttackers);
    for n in ["Hill Giant", "Grizzly Bears"] {
        let attacker = t.on_field(n);
        t.submit(Choice::Attack {
            attacker,
            defender: Target::Player(A),
        });
    }
    t.to(Step::CombatDamage);
    assert_eq!(counters(&t, "Nine Lives", "incarnation"), 2);
    assert_eq!(t.life(A), 20);
}

/// Two lands that come at once are each "another land" for the other (ruling).
#[test]
#[ignore = "engine: the first land does not see the second"]
fn tunnel_ignus() {
    let mut t = setup((&["Tunnel Ignus"], &[]), (&[], &["Explosive Vegetation"]))
        .on_top(B, &["Forest", "Forest", "Forest", "Forest"])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Explosive Vegetation", &[]);
    finish(&mut t);
    assert_eq!(t.life(B), 14);
}

/// Once for a player, and once for a planeswalker of the same player (ruling).
#[test]
#[ignore = "engine: a player and their planeswalkers count as one"]
fn rigo() {
    let mine = ["Rigo, Streetwise Mentor", "Memnite", "Llanowar Elves"];
    let mut t = duel((&mine, &[]), (&["Jace Beleren"], &[]));
    let jace = t.target("Jace Beleren");
    t.go_to_attackers();
    for (n, defender) in [("Memnite", Target::Player(B)), ("Llanowar Elves", jace)] {
        let attacker = t.on_field(n);
        t.submit(Choice::Attack { attacker, defender });
    }
    if *t.kind() == DecisionKind::DeclareAttackers {
        t.submit(Choice::Done);
    }
    finish(&mut t);
    assert_eq!(t.hand_size(A), 2);
}

/// "It deals that much damage" is the result of the die, not the damage that it dealt.
#[test]
#[ignore = "card: it deals the damage of the attack again"]
fn captain_rex_nebula() {
    let of_each = [
        "Sol Ring",
        "Arcane Signet",
        "Commander's Sphere",
        "Hedron Archive",
        "Gilded Lotus",
        "Dreamstone Hedron",
    ];
    let mut crashed = 0;
    for (n, mv) in of_each.iter().zip(1..) {
        let mut t = duel((&["Captain Rex Nebula", n], &["Giant Growth"]), (&[], &[]));
        t.until(|t| t.asked() == "choose_target");
        let it = t.target(n);
        t.submit(Choice::Target(it));
        t.resolve_all();
        let crew = t.activations(n).last().unwrap().clone();
        t.submit(crew);
        t.whatever();
        t.resolve_all();
        t.cast_and_resolve(A, "Giant Growth", &[it]);
        t.attack(&[n]);
        t.until(|t| t.asked() == "choose_target" || t.game.step() == Step::PostcombatMain);
        let before = t.life(B);
        assert_eq!(before, 20 - mv - 3, "{n}");
        if t.asked() == "choose_target" {
            t.submit(Choice::Target(Target::Player(B)));
            finish(&mut t);
        }
        if !t.lives(n) {
            crashed += 1;
            assert_eq!(before - t.life(B), mv);
        }
    }
    assert_eq!(crashed, 1);
}

/// It triggers for a creature that comes back under another player's control (ruling).
#[test]
fn flayer_of_the_hatebound() {
    let flayer = "Flayer of the Hatebound";
    let mut t = setup_and((&[flayer], &[]), (&[], &["Reanimate"]), &["Grizzly Bears"]);
    t.seat(A).graveyard = vec!["Grizzly Bears".into()];
    let mut t = t.start();
    t.go_to_turn(2, Step::PrecombatMain);
    let bears = t.game.player(A).graveyard[0];
    t.cast(B, "Reanimate", &[Target::Object(bears)]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.asked_player()), ("choose_target", A));
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert_eq!(t.life(B), 16, "2 for the Reanimate and 2 from the bears");
}
