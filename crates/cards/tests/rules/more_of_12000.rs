//! The second half of the cards of middling popularity: copies for each,
//! cards that come back later, what happens at odd moments, and robots.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Answers all questions until somebody has priority: these targets, and
/// the first option whenever something else is asked.
pub fn aim(t: &mut Table, targets: &[Target]) {
    let mut targets = targets.iter();
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => targets.next().map_or(Choice::Done, |x| Choice::Target(*x)),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
}
/// Activates one of several abilities.
pub fn activate(t: &mut Table, name: &str, nth: usize, targets: &[Target]) {
    let one = t.activations(name)[nth].clone();
    t.submit(one);
    aim(t, targets);
}
pub fn all_tapped(t: &Table, p: PlayerId) -> usize {
    let all = t.game.battlefield().iter().map(|id| t.game.object(*id).unwrap());
    all.filter(|o| o.tapped && t.game.controller(o.id) == Some(p)).count()
}
pub fn names(t: &Table, all: &[ObjectId]) -> Vec<String> {
    let mut all: Vec<String> = all.iter().map(|id| t.game.name(*id).to_string()).collect();
    all.sort();
    all
}
pub fn graveyard(t: &Table, p: PlayerId) -> Vec<String> {
    names(t, &t.game.player(p).graveyard)
}
pub fn hand(t: &Table, p: PlayerId) -> Vec<String> {
    names(t, &t.game.player(p).hand)
}

#[test]
fn precursor_golem() {
    let mut t = duel((&[], &["Precursor Golem", "Giant Growth"]), (&["Grizzly Bears"], &[]));
    t.cast_and_resolve(A, "Precursor Golem", &[]);
    let golem = t.target("Precursor Golem");
    t.cast_and_resolve(A, "Giant Growth", &[golem]);
    finish(&mut t, true);
    assert_eq!((t.pt("Precursor Golem"), t.pt("Grizzly Bears")), ((6, 6), (2, 2)));
    let sizes = t
        .all_on_field("Golem")
        .into_iter()
        .map(|id| t.game.characteristics(id).unwrap().power);
    assert_eq!(sizes.collect::<Vec<_>>(), [Some(6), Some(6)]);
}

/// Only each other creature of yours is hit as well.
#[test]
fn agrus_kos() {
    let mut t = duel(
        (
            &["Agrus Kos, Eternal Soldier", "Prodigal Sorcerer", "Llanowar Elves"],
            &[],
        ),
        (&["Savannah Lions"], &[]),
    );
    let kos = t.target("Agrus Kos, Eternal Soldier");
    t.activate(A, "Prodigal Sorcerer", &[kos]);
    finish(&mut t, true);
    assert!(!t.lives("Prodigal Sorcerer") && !t.lives("Llanowar Elves") && t.lives("Savannah Lions"));
    assert_eq!(t.object("Agrus Kos, Eternal Soldier").damage, 1);
}

#[test]
fn seal_of_the_guildpact() {
    let mut t = duel(
        (
            &[],
            &["Seal of the Guildpact", "Bloodbraid Elf", "Hill Giant", "Storm Crow"],
        ),
        (&[], &[]),
    );
    t.cast(A, "Seal of the Guildpact", &[]);
    t.resolve();
    t.submit(Choice::Word("red".into()));
    t.submit(Choice::Word("green".into()));
    t.whatever();
    for (name, n) in [("Bloodbraid Elf", 2), ("Hill Giant", 3), ("Storm Crow", 2)] {
        let before = all_tapped(&t, A);
        t.cast(A, name, &[]);
        assert_eq!(all_tapped(&t, A) - before, n, "{name}");
        finish(&mut t, false);
    }
}

#[test]
fn sinister_waltz() {
    let mut t = setup_and(
        (&[], &["Sinister Waltz"]),
        (&[], &[]),
        &["Hill Giant", "Storm Crow", "Grizzly Bears"],
    );
    t.seat(A).graveyard = vec!["Hill Giant".into(), "Storm Crow".into(), "Grizzly Bears".into()];
    let mut t = t.start();
    let all = [
        dead(&t, A, "Hill Giant"),
        dead(&t, A, "Storm Crow"),
        dead(&t, A, "Grizzly Bears"),
    ];
    t.cast_and_resolve(A, "Sinister Waltz", &all);
    let back = ["Hill Giant", "Storm Crow", "Grizzly Bears"]
        .into_iter()
        .filter(|n| t.lives(n))
        .count();
    assert_eq!((back, graveyard(&t, A)), (2, vec!["Sinister Waltz".to_string()]));
    let last = *t.game.player(A).library.first().unwrap();
    let last = t.game.name(last).to_string();
    assert!(!t.lives(&last) && ["Hill Giant", "Storm Crow", "Grizzly Bears"].contains(&last.as_str()));
}

/// The life is paid when it resolves, and the cards that weren't taken are exiled.
#[test]
fn plunge_into_darkness() {
    let t = setup_and(
        (&["Grizzly Bears", "Storm Crow"], &["Plunge into Darkness"]),
        (&[], &[]),
        &["Hill Giant", "Shock"],
    );
    let mut t = t.on_top(A, &["Shock", "Shock", "Hill Giant", "Shock"]).start();
    let card = t.in_hand(A, "Plunge into Darkness");
    t.submit(Choice::Cast(card));
    while !t.has_priority() {
        let all = t.options();
        let wanted = |c: &&Choice| matches!(c, Choice::Mode(1) | Choice::AutoPay | Choice::No);
        let c = all.iter().find(wanted).unwrap_or(&all[0]).clone();
        t.submit(c);
    }
    assert_eq!(t.life(A), 20);
    t.resolve();
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_x" => Choice::Number(3),
            "pick" => named(&t, "Hill Giant"),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    assert_eq!(
        (t.life(A), hand(&t, A), t.in_exile("Shock")),
        (17, vec!["Hill Giant".to_string()], true)
    );
}

/// Just one spell comes back, and both give life.
#[test]
fn soulfire_grand_master() {
    let mut t = duel((&["Soulfire Grand Master"], &["Shock", "Lava Axe"]), (&[], &[]));
    t.activate(A, "Soulfire Grand Master", &[]);
    t.resolve_all();
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    t.cast_and_resolve(A, "Lava Axe", &[Target::Player(B)]);
    assert_eq!((t.life(A), t.life(B)), (27, 13));
    assert_eq!(
        (hand(&t, A), graveyard(&t, A)),
        (vec!["Shock".to_string()], vec!["Lava Axe".to_string()])
    );
}

/// As many as were destroyed, each in its controller's library.
#[test]
fn from_the_ashes_and_wave_of_vitriol() {
    for (spell, tapped) in [("From the Ashes", 0), ("Wave of Vitriol", 2)] {
        let t = setup_and(
            (&["Azorius Guildgate"], &[spell]),
            (&["Azorius Guildgate", "Azorius Guildgate", "Ornithopter"], &[]),
            &["Forest"],
        );
        let mut t = t
            .on_top(A, &["Forest", "Forest"])
            .on_top(B, &["Forest", "Forest", "Forest"])
            .start();
        t.cast_and_resolve(A, spell, &[]);
        finish(&mut t, true);
        assert_eq!(
            (
                mine(&t, A, "Forest"),
                mine(&t, B, "Forest"),
                t.lives("Azorius Guildgate")
            ),
            (9, 10, false)
        );
        assert_eq!((all_tapped(&t, B), t.lives("Ornithopter")), (tapped, tapped == 0));
    }
}

/// Cards from exile for a turn, and later red ones from two places with mana for them.
#[test]
fn chandra_heart_of_fire() {
    let name = "Chandra, Heart of Fire";
    let mut t = setup_and(
        (&[name], &["Hill Giant"]),
        (&[], &[]),
        &["Lava Axe", "Shock", "Divination"],
    );
    t.seat(A).graveyard = vec!["Lava Axe".into(), "Divination".into()];
    let mut t = t.on_top(A, &["Shock", "Shock", "Forest"]).start();
    activate(&mut t, name, 0, &[]);
    t.resolve_all();
    assert_eq!((graveyard(&t, A).len(), t.hand_size(A)), (3, 0));
    let shock = |t: &mut Table| {
        cast_from_anywhere(t, "Shock");
        aim(t, &[Target::Player(B)]);
        t.resolve_all();
    };
    shock(&mut t);
    cast_from_anywhere(&mut t, "Forest");
    assert_eq!((t.life(B), mine(&t, A, "Forest")), (18, 9));
    for turn in [3, 5, 7] {
        t.go_to_turn(turn, Step::PrecombatMain);
        assert!(!open(&t, "Shock"));
        activate(&mut t, name, 1, &[Target::Player(B)]);
        t.resolve_all();
    }
    t.go_to_turn(9, Step::PrecombatMain);
    let last = t.activations(name).last().unwrap().clone();
    t.submit(last);
    t.resolve();
    while !t.has_priority() {
        let all = t.options();
        let c = all.iter().find(|c| !matches!(c, Choice::Done)).unwrap().clone();
        t.submit(c);
    }
    assert_eq!((t.life(B), t.game.player(A).mana.total()), (12, 6));
    assert!(open(&t, "Lava Axe") && open(&t, "Shock") && !open(&t, "Divination"));
}

/// Mills one card at a time, and stops with the first creature.
#[test]
fn helm_of_obedience() {
    for (x, rest, milled, mine_now, helm) in [(5, false, 2, 1, false), (2, false, 2, 0, true), (1, true, 0, 0, true)] {
        let field: &[&str] = if rest {
            &["Helm of Obedience", "Rest in Peace"]
        } else {
            &["Helm of Obedience"]
        };
        let t = setup_and((field, &[]), (&[], &[]), &["Shock", "Hill Giant"]);
        let mut t = t.on_top(B, &["Shock", "Shock", "Hill Giant", "Shock"]).start();
        let one = t.activations("Helm of Obedience")[0].clone();
        t.submit(one);
        while !t.has_priority() {
            let c = match t.asked().as_str() {
                "choose_number" | "choose_x" => {
                    assert!(!t.options().contains(&Choice::Number(0)));
                    Choice::Number(x)
                }
                "choose_target" => at(B),
                _ => t.options()[0].clone(),
            };
            t.submit(c);
        }
        finish(&mut t, true);
        assert_eq!(
            (
                graveyard(&t, B).len(),
                mine(&t, A, "Hill Giant"),
                t.lives("Helm of Obedience")
            ),
            (milled, mine_now, helm)
        );
        assert_eq!(t.game.player(B).library.is_empty(), rest);
    }
}

/// What is small enough is cast, and anything else is drawn.
#[test]
fn ziatoras_envoy() {
    for (top, there) in [("Hill Giant", true), ("Craw Wurm", false), ("Forest", true)] {
        let t = setup_and((&["Ziatora's Envoy"], &[]), (&[], &[]), &["Hill Giant", "Craw Wurm"]).on_top(A, &[top]);
        let mut t = t.start();
        t.attack(&["Ziatora's Envoy"]);
        t.to(Step::CombatDamage);
        let before = mine(&t, A, top);
        finish(&mut t, true);
        assert_eq!((mine(&t, A, top) > before, t.holds(A, top)), (there, !there), "{top}");
    }
}

#[test]
fn fervent_mastery() {
    for (by, theirs) in [("", 2), ("other", 2)] {
        let mut t = duel((&[], &["Fervent Mastery"]), (&[], &["Shock", "Shock"]));
        let ways = t.ways("Fervent Mastery");
        assert_eq!(ways.len(), 2);
        let way = if by.is_empty() { &ways[0].1 } else { &ways[1].1 };
        t.cast_by_at(A, "Fervent Mastery", way, &[]);
        finish(&mut t, true);
        assert_eq!((t.hand_size(A), graveyard(&t, A).len(), t.hand_size(B)), (0, 4, theirs));
    }
}

/// It goes to an opponent, who draws and pays for it.
#[test]
fn vislor_turlough() {
    let mut t = duel((&[], &["Vislor Turlough"]), (&[], &["Shock", "Shock"]));
    t.cast_and_resolve(A, "Vislor Turlough", &[]);
    finish(&mut t, true);
    assert_eq!(mine(&t, B, "Vislor Turlough"), 1);
    t.go_to_turn(2, Step::PrecombatMain);
    t.go_to_attackers();
    assert!(!t.options().contains(&Choice::Done));
    t.submit(t.options()[0].clone());
    t.to(Step::End);
    finish(&mut t, true);
    assert_eq!((t.life(A), t.life(B), t.hand_size(B)), (18, 16, 4));
}

/// It stays tapped, whatever would untap it, and gets no counters.
#[test]
fn blossombind_and_frozen_in_ice() {
    for aura in ["Blossombind", "Frozen in Ice"] {
        let mut t = duel((&[], &[aura, "Twiddle", "Battlegrowth"]), (&["Serra Angel"], &[]));
        let angel = t.target("Serra Angel");
        t.cast_and_resolve(A, aura, &[angel]);
        assert!(t.object("Serra Angel").tapped);
        t.cast_and_resolve(A, "Twiddle", &[angel]);
        finish(&mut t, true);
        assert!(t.object("Serra Angel").tapped);
        t.cast_and_resolve(A, "Battlegrowth", &[angel]);
        let small = aura == "Blossombind";
        assert_eq!(counters(&t, "Serra Angel", "+1/+1"), !small as u32);
        assert_eq!(t.now("Serra Angel").has(&Keyword::Flying), small);
        t.go_to_turn(2, Step::Upkeep);
        assert!(t.object("Serra Angel").tapped);
    }
}

/// The target and the sacrificed one come back at the same time.
#[test]
fn rescue_from_the_underworld() {
    let mut t = setup_and(
        (&["Hill Giant"], &["Rescue from the Underworld"]),
        (&[], &[]),
        &["Grizzly Bears"],
    );
    t.seat(A).graveyard = vec!["Grizzly Bears".into()];
    let mut t = t.start();
    let card = t.in_hand(A, "Rescue from the Underworld");
    t.submit(Choice::Cast(card));
    let bears = dead(&t, A, "Grizzly Bears");
    aim(&mut t, &[bears]);
    t.resolve_all();
    assert!(!t.lives("Hill Giant") && t.in_exile("Rescue from the Underworld"));
    t.go_to_turn(2, Step::End);
    assert!(!t.lives("Hill Giant") && !t.lives("Grizzly Bears"));
    t.go_to_turn(3, Step::Upkeep);
    finish(&mut t, true);
    assert!(t.lives("Hill Giant") && t.lives("Grizzly Bears"));
}

#[test]
fn kaya_orzhov_usurper() {
    let mut t = setup_and(
        (&["Kaya, Orzhov Usurper", "Storm Crow"], &[]),
        (&["Mind Stone"], &[]),
        &["Hill Giant", "Shock"],
    );
    t.seat(B).graveyard = vec!["Hill Giant".into(), "Shock".into()];
    t.seat(A).graveyard = vec!["Shock".into()];
    let mut t = t.start();
    let (giant, shock) = (dead(&t, B, "Hill Giant"), dead(&t, B, "Shock"));
    activate(&mut t, "Kaya, Orzhov Usurper", 0, &[giant, shock]);
    t.resolve_all();
    assert_eq!((t.life(A), graveyard(&t, B).len()), (22, 0));
}

#[test]
fn resplendent_marshal() {
    let mut t = setup_and(
        (&["Angelic Page", "Hill Giant"], &["Resplendent Marshal"]),
        (&["Serra Angel"], &[]),
        &["Serra Angel"],
    );
    t.seat(A).graveyard = vec!["Serra Angel".into()];
    let mut t = t.start();
    t.cast_and_resolve(A, "Resplendent Marshal", &[]);
    finish(&mut t, true);
    let n = |name| counters(&t, name, "+1/+1");
    assert_eq!(
        (
            n("Angelic Page"),
            n("Hill Giant"),
            n("Resplendent Marshal"),
            n("Serra Angel")
        ),
        (1, 0, 0, 0)
    );
}

/// It has no mana cost, and a discard is needed first.
#[test]
fn asmoranomardicadaistinaculdacar() {
    let name = "Asmoranomardicadaistinaculdacar";
    let t = setup_and(
        (
            &["The Underworld Cookbook", "The Underworld Cookbook"],
            &[name, "Shock", "Shock"],
        ),
        (&["Hill Giant"], &[]),
        &[],
    );
    let mut t = t.on_top(A, &["The Underworld Cookbook"]).start();
    assert!(!t.castable(name));
    for id in t.all_on_field("The Underworld Cookbook") {
        let one = t.activations_of(id)[0].clone();
        t.submit(one);
        while !t.has_priority() {
            let of = |c: &&Choice| matches!(c, Choice::Object(o) if t.game.name(*o) == "Shock");
            let c = t.options().iter().find(of).unwrap_or(&t.options()[0]).clone();
            t.submit(c);
        }
        t.resolve_all();
    }
    assert_eq!(mine(&t, A, "Food"), 2);
    let way = t.ways(name)[0].1.clone();
    t.cast_by_at(A, name, &way, &[]);
    finish(&mut t, true);
    assert!(t.holds(A, "The Underworld Cookbook"));
    let giant = t.target("Hill Giant");
    activate(&mut t, name, 0, &[giant]);
    t.resolve_all();
    assert!(!t.lives("Hill Giant") && mine(&t, A, "Food") == 0);
}

/// Each comes back on the side of its owner.
#[test]
fn dawnbreak_reclaimer() {
    let mut t = setup_and(
        (&["Dawnbreak Reclaimer"], &[]),
        (&[], &[]),
        &["Hill Giant", "Grizzly Bears", "Storm Crow"],
    );
    t.seat(A).graveyard = vec!["Grizzly Bears".into(), "Storm Crow".into()];
    t.seat(B).graveyard = vec!["Hill Giant".into()];
    let mut t = t.start();
    t.to(Step::End);
    t.resolve();
    while !t.has_priority() {
        if t.asked() == "pick" && t.asked_player() == B {
            choose(&mut t, "Storm Crow");
        } else {
            t.submit(t.options()[0].clone());
        }
    }
    assert_eq!(
        (
            mine(&t, A, "Storm Crow"),
            mine(&t, B, "Hill Giant"),
            t.lives("Grizzly Bears")
        ),
        (1, 1, false)
    );
}

#[test]
fn misfortune_teller() {
    for (card, rogues, treasures, life) in [("Hill Giant", 1, 0, 20), ("Forest", 0, 1, 20), ("Shock", 0, 0, 23)] {
        let mut t = setup_and((&[], &["Misfortune Teller"]), (&[], &[]), &["Hill Giant", "Shock"]);
        t.seat(B).graveyard = vec![card.into()];
        let mut t = t.start();
        t.cast(A, "Misfortune Teller", &[]);
        t.resolve();
        finish(&mut t, true);
        let found = (mine(&t, A, "Rogue"), mine(&t, A, "Treasure"), t.life(A));
        assert_eq!(
            (found, graveyard(&t, B).len()),
            ((rogues, treasures, life), 0),
            "{card}"
        );
    }
}

/// The owner says where it goes: the last card is the one at the top.
#[test]
fn temporal_cleansing() {
    for (word, place) in [(0, 8), (1, 0)] {
        let t = setup((&[], &["Temporal Cleansing"]), (&["Hill Giant"], &[])).library_size(B, 9);
        let mut t = t.start();
        let giant = t.target("Hill Giant");
        t.cast(A, "Temporal Cleansing", &[giant]);
        t.whatever();
        t.resolve();
        assert_eq!(t.asked_player(), B);
        t.submit(t.options()[word].clone());
        finish(&mut t, true);
        let library = &t.game.player(B).library;
        assert_eq!(
            library.iter().position(|id| t.game.name(*id) == "Hill Giant"),
            Some(place)
        );
    }
}

/// The copy attacks at once.
#[test]
fn ghired() {
    let mut t = duel((&[], &["Ghired, Conclave Exile"]), (&[], &[]));
    t.cast_and_resolve(A, "Ghired, Conclave Exile", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Ghired, Conclave Exile"]);
    finish(&mut t, true);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), mine(&t, A, "Rhino")), (14, 2));
}

#[test]
fn catastrophe() {
    for (word, lands, giants) in [("lands", false, true), ("creatures", true, false)] {
        let mut t = duel((&[], &["Catastrophe"]), (&["Hill Giant"], &[]));
        t.cast(A, "Catastrophe", &[]);
        t.resolve();
        t.submit(Choice::Word(word.into()));
        t.whatever();
        assert_eq!((t.lives("Forest"), t.lives("Hill Giant")), (lands, giants));
    }
}

/// The Gates are copies for a turn.
#[test]
fn march_from_velis_vel() {
    let mut t = duel(
        (
            &["Hill Giant", "Azorius Guildgate", "Azorius Guildgate"],
            &["March from Velis Vel"],
        ),
        (&[], &[]),
    );
    let giant = t.target("Hill Giant");
    t.cast(A, "March from Velis Vel", &[giant]);
    t.resolve();
    assert!(!t.options().contains(&Choice::Word("Forest".into())));
    t.submit(Choice::Word("Gate".into()));
    t.whatever();
    assert_eq!((mine(&t, A, "Hill Giant"), mine(&t, A, "Azorius Guildgate")), (3, 0));
    let hasty = t
        .all_on_field("Hill Giant")
        .into_iter()
        .filter(|id| t.game.characteristics(*id).unwrap().has(&Keyword::Haste));
    assert_eq!(hasty.count(), 2);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((mine(&t, A, "Hill Giant"), mine(&t, A, "Azorius Guildgate")), (1, 2));
}

#[test]
fn thawing_glaciers() {
    let t = setup_and((&["Thawing Glaciers"], &[]), (&[], &[]), &["Hill Giant"]).on_top(A, &["Hill Giant", "Forest"]);
    let mut t = t.start();
    t.go_to_turn(3, Step::PrecombatMain);
    t.activate(A, "Thawing Glaciers", &[]);
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Forest"), t.lives("Thawing Glaciers")), (9, true));
    t.go_to_turn(4, Step::Upkeep);
    assert!(t.holds(A, "Thawing Glaciers"));
}
