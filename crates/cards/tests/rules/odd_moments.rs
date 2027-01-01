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

/// Short games for cards that do nothing unusual.
#[test]
fn a_dagger_and_a_mill() {
    let mut s = setup_and(
        (&[], &["Dagger Caster", "Dark Matter Manipulator"]),
        (&["Savannah Lions", "Hill Giant"], &[]),
        &["Shock"],
    );
    s.seat(A).graveyard = vec!["Shock".into(); 11];
    let mut t = s.start();
    t.cast_and_resolve(A, "Dagger Caster", &[]);
    assert_eq!((t.life(B), t.life(A)), (19, 20));
    assert!(!t.lives("Savannah Lions") && t.lives("Dagger Caster"));
    t.cast_and_resolve(A, "Dark Matter Manipulator", &[]);
    assert_eq!((graveyard(&t, A).len(), t.pt("Dark Matter Manipulator")), (14, (5, 2)));
}

#[test]
fn dragon_turtle_and_procrastinate() {
    let mut t = duel(
        (&[], &["Dragon Turtle", "Procrastinate"]),
        (&["Hill Giant", "Craw Wurm"], &[]),
    );
    let (giant, wurm) = (t.target("Hill Giant"), t.target("Craw Wurm"));
    t.cast_and_resolve(A, "Dragon Turtle", &[]);
    aim(&mut t, &[giant]);
    t.resolve_all();
    assert!(t.object("Hill Giant").tapped && t.object("Dragon Turtle").tapped);
    t.cast(A, "Procrastinate", &[]);
    while !t.has_priority() {
        match t.asked().as_str() {
            "choose_x" | "choose_number" => t.submit(Choice::Number(2)),
            "choose_target" => t.submit(Choice::Target(wurm)),
            _ => t.whatever(),
        }
    }
    t.resolve_all();
    assert_eq!(
        (t.object("Craw Wurm").tapped, counters(&t, "Craw Wurm", "stun")),
        (true, 4)
    );
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.object("Hill Giant").tapped && t.object("Craw Wurm").tapped);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.object("Dragon Turtle").tapped);
    t.go_to_turn(5, Step::PrecombatMain);
    assert!(!t.object("Dragon Turtle").tapped && !t.object("Hill Giant").tapped);
}

#[test]
fn jiang_yanggu_and_narfi() {
    let mut t = duel(
        (&["Jiang Yanggu", "Narfi, Betrayer King", "Scathe Zombies"], &[]),
        (&["Gravecrawler"], &[]),
    );
    assert_eq!((t.pt("Scathe Zombies"), t.pt("Gravecrawler")), ((3, 3), (2, 1)));
    activate(&mut t, "Jiang Yanggu", 1, &[]);
    t.resolve_all();
    assert_eq!((t.pt("Mowu"), counters(&t, "Jiang Yanggu", "loyalty")), ((3, 3), 3));
}

#[test]
fn ox_drover_and_rhino() {
    let mut t = duel((&["Ox Drover", "Rhino, Barreling Brute"], &["Craw Wurm"]), (&[], &[]));
    t.cast_and_resolve(A, "Craw Wurm", &[]);
    let hand = t.hand_size(A);
    t.attack(&["Ox Drover", "Rhino, Barreling Brute"]);
    finish(&mut t, true);
    assert_eq!((mine(&t, B, "Ox"), t.pt("Ox"), t.hand_size(A)), (1, (2, 4), hand + 2));
    assert!(!t.object("Ox Drover").tapped);
    t.go_to_blockers();
    let ox = t.on_field("Ox");
    let blocked: Vec<String> = t
        .options()
        .iter()
        .filter_map(|c| match c {
            Choice::Block { blocker, attacker } if *blocker == ox => Some(t.game.name(*attacker).to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(blocked, ["Rhino, Barreling Brute"]);
}

#[test]
fn park_heights_maverick_and_venser() {
    let mut t = duel(
        (&["Park Heights Maverick", "Venser, Corpse Puppet"], &["Shock"]),
        (&["Chandra, Heart of Fire"], &[]),
    );
    let maverick = t.target("Park Heights Maverick");
    let before = counters(&t, "Chandra, Heart of Fire", "loyalty");
    t.cast_and_resolve(A, "Shock", &[maverick]);
    finish(&mut t, true);
    assert_eq!(counters(&t, "Chandra, Heart of Fire", "loyalty"), before + 1);
    assert_eq!(t.pt("The Hollow Sentinel"), (3, 3));
}

#[test]
fn spy_network() {
    let mut t = setup_and((&[], &["Spy Network"]), (&[], &["Shock"]), &["Hill Giant", "Craw Wurm"])
        .on_top(A, &["Hill Giant", "Craw Wurm"])
        .start();
    t.cast_and_resolve(A, "Spy Network", &[Target::Player(B)]);
    finish(&mut t, true);
    let top: Vec<String> = names(
        &t,
        &t.game
            .player(A)
            .library
            .iter()
            .rev()
            .take(4)
            .copied()
            .collect::<Vec<_>>(),
    );
    assert!(top.contains(&"Hill Giant".to_string()) && top.contains(&"Craw Wurm".to_string()));
    assert_eq!(graveyard(&t, A), ["Spy Network"]);
}

/// Each of their creatures that is chosen goes where its owner says.
#[test]
fn tolarian_contempt() {
    let mut t = duel(
        (&["Hill Giant"], &["Tolarian Contempt"]),
        (&["Savannah Lions", "Craw Wurm"], &[]),
    );
    t.cast_and_resolve(A, "Tolarian Contempt", &[]);
    assert_eq!(
        (
            counters(&t, "Craw Wurm", "rejection"),
            counters(&t, "Hill Giant", "rejection")
        ),
        (1, 0)
    );
    t.until(|t| t.asked() == "choose_target");
    let wurm = t.target("Craw Wurm");
    aim(&mut t, &[wurm]);
    t.resolve();
    assert_eq!((t.asked_player(), t.options().len()), (B, 2));
    let bottom = t.options()[1].clone();
    t.submit(bottom);
    t.resolve_all();
    let under = *t.game.player(B).library.first().unwrap();
    assert!(t.lives("Savannah Lions") && t.game.name(under) == "Craw Wurm");
}

/// Only who returns a card gives you another one.
#[test]
fn tempt_with_immortality() {
    for (yes, n) in [(true, 2), (false, 1)] {
        let mut s = setup_and(
            (&[], &["Tempt with Immortality"]),
            (&[], &[]),
            &["Hill Giant", "Craw Wurm", "Grizzly Bears", "Savannah Lions"],
        );
        s.seat(A).graveyard = ["Hill Giant", "Craw Wurm", "Grizzly Bears"].map(String::from).to_vec();
        s.seat(B).graveyard = vec!["Savannah Lions".into()];
        let mut t = s.start();
        t.cast(A, "Tempt with Immortality", &[]);
        t.resolve();
        while !t.has_priority() {
            let first = t.options()[0].clone();
            let one = if t.asked_player() == B && !yes {
                Choice::Done
            } else {
                first
            };
            t.submit(one);
        }
        assert_eq!((t.lives("Savannah Lions"), graveyard(&t, A).len()), (yes, 4 - n));
    }
}

/// It needs a permanent of the same type, and is exiled when it leaves.
#[test]
fn spirit_sisters_call() {
    let mut s = setup_and(
        (&["Spirit-Sister's Call", "Grizzly Bears"], &["Shock"]),
        (&[], &[]),
        &["Savannah Lions"],
    );
    s.seat(A).graveyard = vec!["Savannah Lions".into()];
    let mut t = s.start();
    t.to(Step::End);
    let lions = dead(&t, A, "Savannah Lions");
    aim(&mut t, &[lions]);
    finish(&mut t, true);
    assert!(!t.lives("Grizzly Bears") && t.lives("Savannah Lions"));
    let lions = t.target("Savannah Lions");
    t.cast_and_resolve(A, "Shock", &[lions]);
    assert!(t.in_exile("Savannah Lions"));
}

/// Both choose without knowing what the other one chose.
#[test]
fn malik() {
    for (mine, theirs, left) in [(0, 1, 1), (0, 0, 2)] {
        let mut t = duel(
            (&[], &["Malik, Grim Manipulator"]),
            (&["Hill Giant", "Savannah Lions", "Craw Wurm"], &[]),
        );
        t.cast_and_resolve(A, "Malik, Grim Manipulator", &[]);
        aim(&mut t, &[Target::Player(B)]);
        t.resolve();
        for (p, nth) in [(A, mine), (B, theirs)] {
            assert_eq!((t.asked_player(), t.options().len()), (p, 3));
            let one = t.options()[nth].clone();
            t.submit(one);
        }
        t.resolve_all();
        let there = ["Hill Giant", "Savannah Lions", "Craw Wurm"]
            .iter()
            .filter(|n| t.lives(n))
            .count();
        assert_eq!((there, mine_of(&t)), (left, 3 - left));
    }
}
fn mine_of(t: &Table) -> usize {
    mine(t, A, "Treasure")
}

/// A card that was put there in this combat can't come back.
#[test]
fn storrev() {
    let mut s = setup_and(
        (&["Storrev, Devkarin Lich", "Grizzly Bears"], &["Shock"]),
        (&[], &[]),
        &["Savannah Lions"],
    );
    s.seat(A).graveyard = vec!["Savannah Lions".into()];
    let mut t = s.start();
    t.attack(&["Storrev, Devkarin Lich"]);
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Shock", &[bears]);
    t.until(|t| !t.game.stack().is_empty() || t.asked() == "choose_target");
    let lions = dead(&t, A, "Savannah Lions");
    assert_eq!(t.options(), [Choice::Target(lions)]);
    aim(&mut t, &[lions]);
    t.resolve_all();
    assert!(t.holds(A, "Savannah Lions"));
}

#[test]
fn suffer_the_past_and_spiteful_repossession() {
    let mut s = setup_and(
        (&[], &["Suffer the Past", "Spiteful Repossession"]),
        (&["Forest", "Forest", "Forest"], &[]),
        &["Shock"],
    );
    s.seat(B).graveyard = vec!["Shock".into(); 3];
    let mut t = s.start();
    t.cast(A, "Spiteful Repossession", &[]);
    t.resolve_all();
    assert_eq!((t.life(B), mine(&t, A, "Treasure")), (17, 3));
    t.cast(A, "Suffer the Past", &[]);
    while !t.has_priority() {
        match t.asked().as_str() {
            "choose_x" => t.submit(Choice::Number(2)),
            "choose_target" if t.options().contains(&at(B)) => t.submit(at(B)),
            _ => t.whatever(),
        }
    }
    t.resolve_all();
    assert_eq!((t.life(B), t.life(A), graveyard(&t, B).len()), (15, 22, 1));
}

/// Nothing but mana abilities in combat, and one attacker alone is faster.
#[test]
fn yuriko_blade_of_the_mighty() {
    let name = "Yuriko, Blade of the Mighty";
    for (attackers, life) in [(&["Hill Giant"][..], 14), (&["Hill Giant", "Grizzly Bears"], 15)] {
        let mut t = duel((&[name, "Hill Giant", "Grizzly Bears"], &["Shock"]), (&[], &["Shock"]));
        assert!(t.castable("Shock"));
        t.attack(attackers);
        assert!(!t.castable("Shock"));
        t.to(Step::PostcombatMain);
        assert_eq!((t.life(B), t.castable("Shock")), (life, true));
    }
}

/// Everything without a rope goes as soon as somebody doesn't pay.
#[test]
fn fraying_line() {
    let mut t = duel(
        (&["Grizzly Bears", "Hill Giant"], &["Fraying Line"]),
        (&["Craw Wurm"], &[]),
    );
    t.cast_and_resolve(A, "Fraying Line", &[]);
    let bears = t.target("Grizzly Bears");
    aim(&mut t, &[bears]);
    t.resolve_all();
    t.go_to_turn(2, Step::Upkeep);
    t.resolve();
    assert_eq!(t.asked_player(), B);
    finish(&mut t, true);
    assert_eq!(counters(&t, "Craw Wurm", "rope"), 1);
    t.go_to_turn(3, Step::Upkeep);
    t.resolve();
    assert_eq!(t.asked_player(), A);
    finish(&mut t, false);
    assert!(t.in_exile("Fraying Line") && t.in_exile("Hill Giant"));
    assert_eq!(
        (counters(&t, "Craw Wurm", "rope"), counters(&t, "Grizzly Bears", "rope")),
        (0, 0)
    );
}

/// As many cards as lands went away, and only artifacts and lands stay.
#[test]
fn hew_the_entwood() {
    let t = setup_and(
        (&[], &["Hew the Entwood"]),
        (&[], &[]),
        &["Sol Ring", "Shock", "Hill Giant"],
    );
    let mut t = t.on_top(A, &["Sol Ring", "Shock", "Forest", "Hill Giant"]).start();
    let lands = t.game.battlefield().len();
    t.cast(A, "Hew the Entwood", &[]);
    t.resolve();
    for _ in 0..3 {
        let one = t.options()[0].clone();
        t.submit(one);
    }
    t.submit(Choice::Done);
    while !t.has_priority() {
        t.whatever();
    }
    assert!(t.lives("Sol Ring") && !t.lives("Hill Giant") && !t.in_exile("Shock"));
    assert_eq!(t.game.battlefield().len(), lands - 3 + 2);
}

/// It stays for who it belonged to, suspected.
#[test]
fn presumed_dead() {
    let mut t = duel((&[], &["Presumed Dead", "Lightning Bolt"]), (&["Hill Giant"], &[]));
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Presumed Dead", &[giant]);
    assert_eq!(t.pt("Hill Giant"), (5, 3));
    t.cast_and_resolve(A, "Lightning Bolt", &[giant]);
    t.resolve_all();
    assert_eq!((mine(&t, B, "Hill Giant"), t.pt("Hill Giant")), (1, (3, 3)));
    assert!(t.now("Hill Giant").marks.iter().any(|m| m == "suspected"));
}

/// The copy fights only if both colours were spent.
#[test]
fn mythos_of_illuna() {
    let mut t = duel((&["Hill Giant"], &["Mythos of Illuna"]), (&["Savannah Lions"], &[]));
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Mythos of Illuna", &[giant]);
    assert_eq!((t.has_priority(), t.all_on_field("Hill Giant").len()), (true, 2));
    let mut t = duel((&["Hill Giant"], &["Savage Punch"]), (&["Goblin Piker"], &[]));
    let (giant, piker) = (t.target("Hill Giant"), t.target("Goblin Piker"));
    t.cast_and_resolve(A, "Savage Punch", &[giant, piker]);
    assert_eq!((t.lives("Goblin Piker"), t.pt("Hill Giant")), (false, (3, 3)));
}
