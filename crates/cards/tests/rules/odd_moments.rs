//! The rest of the cards of middling popularity: clashes, what comes back out
//! of exile, cards from the top of the library, and robots.

use crate::by_hand_more::*;
use crate::more_of_12000::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Becoming untapped is enough, and what it finds is an enchantment as well.
#[test]
fn arbiter_of_the_ideal() {
    let t =
        setup_and((&["Arbiter of the Ideal"], &["Twiddle"]), (&[], &[]), &["Hill Giant"]).on_top(A, &["Hill Giant"]);
    let mut t = t.start();
    t.attack(&["Arbiter of the Ideal"]);
    t.to(Step::PostcombatMain);
    let sphinx = t.target("Arbiter of the Ideal");
    t.cast_and_resolve(A, "Twiddle", &[sphinx]);
    finish(&mut t, true);
    assert_eq!(counters(&t, "Hill Giant", "manifestation"), 1);
    assert!(t.now("Hill Giant").is(CardType::Enchantment) && t.now("Hill Giant").is(CardType::Creature));
}

#[test]
fn haunt_the_network() {
    let mut t = duel((&["Ornithopter"], &["Haunt the Network"]), (&["Ornithopter"], &[]));
    t.cast_and_resolve(A, "Haunt the Network", &[Target::Player(B)]);
    assert_eq!((t.life(A), t.life(B), mine(&t, A, "Thopter")), (23, 17, 2));
}

/// The first other card, even if it was the second one that was cycled.
#[test]
fn valiant_rescuer() {
    let mut t = duel(
        (
            &["Valiant Rescuer"],
            &["Valiant Rescuer", "Renewed Faith", "Barkhide Mauler"],
        ),
        (&[], &[]),
    );
    for (name, n) in [("Renewed Faith", 1), ("Barkhide Mauler", 1)] {
        let card = t.in_hand(A, name);
        let one = t.activations_of(card)[0].clone();
        t.submit(one);
        t.whatever();
        finish(&mut t, true);
        assert_eq!(mine(&t, A, "Human Soldier"), n);
    }
}

/// One of each kind, and the milled ones count.
#[test]
fn druidic_ritual() {
    let t = setup_and((&[], &["Druidic Ritual"]), (&[], &[]), &["Hill Giant", "Shock"]);
    let mut t = t.on_top(A, &["Hill Giant", "Forest", "Hill Giant"]).start();
    t.cast(A, "Druidic Ritual", &[]);
    t.resolve();
    t.yes();
    choose(&mut t, "Hill Giant");
    assert!(t
        .options()
        .iter()
        .all(|c| !matches!(c, Choice::Object(o) if t.game.name(*o) == "Hill Giant")));
    choose(&mut t, "Forest");
    finish(&mut t, true);
    assert_eq!(hand(&t, A), ["Forest", "Hill Giant"]);
    // With two cards in the library there is nothing to decide.
    let t = setup((&[], &["Druidic Ritual"]), (&[], &[])).library_size(A, 2);
    let mut t = t.start();
    t.cast(A, "Druidic Ritual", &[]);
    t.resolve();
    assert!(t.has_priority());
    assert_eq!((t.game.player(A).library.len(), t.hand_size(A)), (2, 0));
}

#[test]
fn vraska_swarms_eminence() {
    let mut t = duel(
        (&["Vraska, Swarm's Eminence", "Typhoid Rats", "Hill Giant"], &[]),
        (&["Chandra, Heart of Fire"], &[]),
    );
    activate(&mut t, "Vraska, Swarm's Eminence", 0, &[]);
    t.resolve_all();
    t.attack(&["Typhoid Rats", "Hill Giant"]);
    t.to(Step::PostcombatMain);
    assert_eq!(
        (
            counters(&t, "Typhoid Rats", "+1/+1"),
            counters(&t, "Hill Giant", "+1/+1")
        ),
        (1, 0)
    );
    t.go_to_turn(3, Step::PrecombatMain);
    let chandra = t.target("Chandra, Heart of Fire");
    t.attack_what(chandra, &["Assassin"]);
    t.to(Step::PostcombatMain);
    assert!(!t.lives("Chandra, Heart of Fire") && counters(&t, "Assassin", "+1/+1") == 1);
}

/// Two in the graveyard: the spell itself isn't there yet.
#[test]
fn dark_dabbling() {
    for (cards, alive) in [(vec!["Shock", "Shock"], true), (vec!["Shock"], false)] {
        let mut t = setup_and(
            (&["Grizzly Bears", "Savannah Lions"], &["Dark Dabbling", "Pyroclasm"]),
            (&["Storm Crow"], &[]),
            &["Shock"],
        );
        t.seat(A).graveyard = cards.iter().map(|c| c.to_string()).collect();
        let mut t = t.start();
        let bears = t.target("Grizzly Bears");
        t.cast_and_resolve(A, "Dark Dabbling", &[bears]);
        t.cast_and_resolve(A, "Pyroclasm", &[]);
        assert_eq!(
            (
                t.lives("Grizzly Bears"),
                t.lives("Savannah Lions"),
                t.lives("Storm Crow")
            ),
            (true, alive, false)
        );
    }
}

/// Going to the hand counts, and dying doesn't.
#[test]
fn taeko() {
    let mut t = duel(
        (
            &["Taeko, the Patient Avalanche", "Hill Giant", "Storm Crow"],
            &["Unsummon", "Shock"],
        ),
        (&[], &[]),
    );
    let (giant, crow) = (t.target("Hill Giant"), t.target("Storm Crow"));
    t.cast_and_resolve(A, "Shock", &[crow]);
    finish(&mut t, true);
    assert_eq!(counters(&t, "Taeko, the Patient Avalanche", "+1/+1"), 0);
    t.cast_and_resolve(A, "Unsummon", &[giant]);
    finish(&mut t, true);
    assert_eq!(counters(&t, "Taeko, the Patient Avalanche", "+1/+1"), 1);
}

/// The difference is counted for each player.
#[test]
fn scholarship_sponsor() {
    let t = setup((&[], &["Scholarship Sponsor"]), (&["Forest", "Forest"], &[]));
    let mut t = t
        .on_top(A, &["Plains", "Plains", "Plains"])
        .on_top(B, &["Plains"])
        .start();
    t.cast(A, "Scholarship Sponsor", &[]);
    t.resolve();
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Plains"), mine(&t, B, "Plains")), (10, 8));
}

/// Without help only small creatures can be chosen.
#[test]
fn too_evil_to_stay_dead() {
    for help in [false, true] {
        let mut t = setup_and(
            (&["Craw Wurm"], &["Too Evil to Stay Dead"]),
            (&[], &[]),
            &["Serra Angel", "Hill Giant"],
        );
        t.seat(A).graveyard = vec!["Serra Angel".into(), "Hill Giant".into()];
        let mut t = t.start();
        let card = t.in_hand(A, "Too Evil to Stay Dead");
        t.submit(Choice::Cast(card));
        let angel = Choice::Target(dead(&t, A, "Serra Angel"));
        let mut seen = false;
        while !t.has_priority() {
            let all = t.options();
            if t.asked() == "choose_target" {
                seen = all.contains(&angel);
            }
            let not = Choice::No;
            let c = match (all.contains(&angel), all.contains(&not)) {
                (true, _) => angel.clone(),
                (_, true) if !help => not,
                _ => all[0].clone(),
            };
            t.submit(c);
        }
        t.resolve_all();
        assert_eq!(
            (seen, t.lives("Serra Angel"), t.lives("Hill Giant")),
            (help, help, !help)
        );
    }
}

/// Its mana ability is gone as well, until it untaps.
#[test]
fn braided_net() {
    let mut t = duel(
        (&["Ornithopter"], &["Braided Net"]),
        (&["Nantuko Husk", "Grizzly Bears"], &[]),
    );
    t.cast_and_resolve(A, "Braided Net", &[]);
    assert_eq!(counters(&t, "Braided Net", "net"), 3);
    let husk = t.target("Nantuko Husk");
    activate(&mut t, "Braided Net", 0, &[husk]);
    t.resolve_all();
    t.give_priority(B);
    assert!(t.activations("Nantuko Husk").is_empty() && t.object("Nantuko Husk").tapped);
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(B);
    assert_eq!(t.activations("Nantuko Husk").len(), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    let craft = t.activations("Braided Net").last().unwrap().clone();
    t.submit(craft);
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Braided Quipu") && !t.lives("Ornithopter"));
    t.activate(A, "Braided Quipu", &[]);
    let before = t.hand_size(A);
    t.resolve_all();
    let library = &t.game.player(A).library;
    let place = library
        .iter()
        .rev()
        .position(|id| t.game.name(*id).starts_with("Braided"));
    assert_eq!((t.hand_size(A) - before, place), (1, Some(2)));
}

/// What was put away stays there when it is gone.
#[test]
fn gelatinous_cube() {
    for melt in [true, false] {
        let mut t = duel((&[], &["Gelatinous Cube", "Murder"]), (&["Hill Giant"], &[]));
        t.cast_and_resolve(A, "Gelatinous Cube", &[]);
        finish(&mut t, true);
        assert!(t.in_exile("Hill Giant"));
        if melt {
            let one = t.activations("Gelatinous Cube")[0].clone();
            t.submit(one);
            while !t.has_priority() {
                let four = Choice::Number(4);
                let c = if t.options().contains(&four) {
                    four
                } else {
                    t.options()[0].clone()
                };
                t.submit(c);
            }
            t.resolve_all();
            assert!(t.in_graveyard(B, "Hill Giant"));
        }
        let cube = t.target("Gelatinous Cube");
        t.cast_and_resolve(A, "Murder", &[cube]);
        assert_eq!(t.lives("Hill Giant"), !melt);
    }
}

#[test]
fn firemines_foresight() {
    let t = setup_and(
        (&[], &["Firemind's Foresight"]),
        (&[], &[]),
        &["Shock", "Mana Leak", "Murder", "Divination"],
    );
    let mut t = t.on_top(A, &["Divination", "Shock", "Mana Leak", "Murder"]).start();
    t.cast_and_resolve(A, "Firemind's Foresight", &[]);
    finish(&mut t, true);
    assert_eq!(hand(&t, A), ["Mana Leak", "Murder", "Shock"]);
}

/// One of the two that paid for it comes back.
#[test]
fn coin_of_fate() {
    let mut t = setup_and((&["Coin of Fate"], &[]), (&[], &[]), &["Hill Giant", "Storm Crow"]);
    t.seat(A).graveyard = vec!["Hill Giant".into(), "Storm Crow".into()];
    let mut t = t.start();
    activate(&mut t, "Coin of Fate", 0, &[]);
    t.resolve();
    while !t.has_priority() {
        if t.asked_player() == B {
            choose(&mut t, "Storm Crow");
        } else {
            t.submit(t.options()[0].clone());
        }
    }
    assert!(t.lives("Hill Giant") && t.object("Hill Giant").tapped && !t.in_exile("Storm Crow"));
    let under = *t.game.player(A).library.first().unwrap();
    assert_eq!(
        (t.game.name(under), t.game.player(A).has_title(Title::Monarch)),
        ("Storm Crow".to_string(), true)
    );
}

#[test]
fn embermouth_sentinel() {
    for dragon in [false, true] {
        let field: &[&str] = if dragon { &["Shivan Dragon"] } else { &[] };
        let t = setup_and((field, &["Embermouth Sentinel"]), (&[], &[]), &["Shock"]);
        let mut t = t.on_top(A, &["Shock", "Forest", "Shock"]).start();
        t.cast(A, "Embermouth Sentinel", &[]);
        t.resolve();
        finish(&mut t, true);
        let top = *t.game.player(A).library.last().unwrap();
        assert_eq!(
            (mine(&t, A, "Forest"), t.game.name(top) == "Forest"),
            (8 + dragon as usize, !dragon)
        );
    }
}

/// On the top or on the bottom of the library of its owner.
#[test]
fn hinder_and_spell_crumple() {
    for (name, word) in [("Hinder", "top"), ("Hinder", "bottom"), ("Spell Crumple", "bottom")] {
        let mut t = duel((&[], &[name]), (&[], &["Hill Giant"]));
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(B, "Hill Giant", &[]);
        let spell = Target::Object(t.game.stack()[0].id);
        t.cast(A, name, &[spell]);
        t.resolve();
        while !t.has_priority() {
            let it = Choice::Word(word.into());
            let c = if t.options().contains(&it) {
                it
            } else {
                t.options()[0].clone()
            };
            t.submit(c);
        }
        let library = &t.game.player(B).library;
        let end = if word == "top" { library.last() } else { library.first() };
        assert_eq!(t.game.name(*end.unwrap()), "Hill Giant", "{name}");
        let own = *t.game.player(A).library.first().unwrap();
        assert_eq!(
            (t.in_graveyard(A, name), t.game.name(own) == name),
            (name == "Hinder", name != "Hinder")
        );
    }
}

/// You get what you countered, and only if it was a permanent.
#[test]
fn thranduils_decree() {
    let mut t = duel(
        (&[], &["Thranduil's Decree", "Thranduil's Decree"]),
        (&[], &["Hill Giant", "Divination"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    for name in ["Hill Giant", "Divination"] {
        t.cast(B, name, &[]);
        let spell = Target::Object(t.game.stack()[0].id);
        t.cast_and_resolve(A, "Thranduil's Decree", &[spell]);
    }
    assert!(t.in_exile("Hill Giant") && t.in_graveyard(B, "Divination"));
    t.go_to_turn(5, Step::PrecombatMain);
    cast_from_anywhere(&mut t, "Hill Giant");
    t.whatever();
    t.resolve_all();
    assert_eq!((mine(&t, A, "Hill Giant"), all_tapped(&t, A)), (1, 0));
}

/// Winning gives mana in the next main phase, which is the second one here.
#[test]
fn scattering_stroke() {
    for (top, mana) in [("Craw Wurm", 4), ("Forest", 0)] {
        let t = setup_and((&[], &["Scattering Stroke"]), (&[], &["Hill Giant"]), &["Craw Wurm"]);
        let mut t = t.on_top(A, &[top]).start();
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(B, "Hill Giant", &[]);
        let spell = Target::Object(t.game.stack()[0].id);
        t.cast(A, "Scattering Stroke", &[spell]);
        t.resolve();
        t.whatever();
        t.to(Step::PostcombatMain);
        assert_eq!(t.game.stack().len(), 0);
        t.go_to_turn(3, Step::PrecombatMain);
        t.resolve_all();
        t.whatever();
        assert_eq!(t.game.player(A).mana.total(), mana);
        t.to(Step::PostcombatMain);
        assert_eq!((t.game.stack().len(), t.game.player(A).mana.total()), (0, 0));
    }
}

#[test]
fn whirlpool_whelm() {
    for (top, there) in [("Craw Wurm", false), ("Forest", true)] {
        let t = setup_and((&[], &["Whirlpool Whelm"]), (&["Hill Giant"], &[]), &["Craw Wurm"]).on_top(A, &[top]);
        let mut t = t.start();
        let giant = t.target("Hill Giant");
        t.cast(A, "Whirlpool Whelm", &[giant]);
        t.resolve();
        finish(&mut t, true);
        assert_eq!((t.holds(B, "Hill Giant"), t.lives("Hill Giant")), (there, false));
    }
}

/// Rule 400.7j: an ability finds its source where its own cost has put it.
#[test]
fn crafting_and_discarding() {
    let mut t = duel(
        (
            &["Clay-Fired Bricks", "Ornithopter", "Hill Giant"],
            &["Kogla and Yidaro"],
        ),
        (&["Mind Stone"], &[]),
    );
    let craft = t.activations("Clay-Fired Bricks").last().unwrap().clone();
    t.submit(craft);
    t.whatever();
    finish(&mut t, true);
    assert_eq!(
        (mine(&t, A, "Gnome"), t.pt("Hill Giant"), t.in_exile("Ornithopter")),
        (2, (4, 4), true)
    );
    let ape = t.in_hand(A, "Kogla and Yidaro");
    let one = t.activations_of(ape)[0].clone();
    t.submit(one);
    let stone = t.target("Mind Stone");
    aim(&mut t, &[stone]);
    finish(&mut t, true);
    assert!(t.in_graveyard(B, "Mind Stone") && !t.in_graveyard(A, "Kogla and Yidaro"));
}

/// The one that deals the damage grows, not the one that is hit.
#[test]
fn quilled_greatwurm() {
    let mut t = duel(
        (&["Quilled Greatwurm", "Giant Spider"], &[]),
        (&["Craw Wurm", "Hill Giant"], &[]),
    );
    t.attack(&["Quilled Greatwurm", "Giant Spider"]);
    t.block(&[("Craw Wurm", "Quilled Greatwurm"), ("Hill Giant", "Giant Spider")]);
    while t.game.step() != Step::PostcombatMain || !t.has_priority() {
        if t.has_priority() {
            t.pass();
        } else {
            t.submit(t.options()[0].clone());
        }
    }
    let n = |name| counters(&t, name, "+1/+1");
    assert_eq!((n("Quilled Greatwurm"), n("Giant Spider"), n("Hill Giant")), (7, 2, 0));
}
