//! More cards whose definitions were written by hand, and the rules that came
//! with them.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Whether it can be cast from exile.
pub fn open(t: &Table, name: &str) -> bool {
    let there = |o: &ObjectId| t.game.name(*o) == name && t.game.object(*o).unwrap().zone == Zone::Exile;
    let mut all = t.options().iter();
    all.any(|c| matches!(c, Choice::Cast(o) | Choice::CastAs { object: o, .. } if there(o)))
}

/// The option that is about something with this name.
pub fn named(t: &Table, name: &str) -> Choice {
    let of = |c: &&Choice| match c {
        Choice::Object(o) | Choice::Target(Target::Object(o)) => t.game.name(*o) == name,
        _ => false,
    };
    let found = t.options().iter().find(of);
    found.unwrap_or_else(|| panic!("{name}: {:?}", t.kind())).clone()
}

pub fn choose(t: &mut Table, name: &str) {
    let one = named(t, name);
    t.submit(one);
}

/// Resolves everything, with yes or no whenever that is the question, and the
/// first answer to any other.
pub fn finish(t: &mut Table, yes: bool) {
    while !t.game.stack().is_empty() || !t.has_priority() {
        t.resolve_all();
        match yes {
            false if t.options().contains(&Choice::No) => t.no(),
            false if t.options().contains(&Choice::Done) && !t.has_priority() => t.submit(Choice::Done),
            _ => t.whatever(),
        }
    }
}

pub fn mine(t: &Table, p: PlayerId, name: &str) -> usize {
    let all = t.all_on_field(name).into_iter();
    all.filter(|id| t.game.controller(*id) == Some(p)).count()
}

pub fn dead(t: &Table, p: PlayerId, name: &str) -> Target {
    let all = &t.game.player(p).graveyard;
    Target::Object(*all.iter().find(|id| t.game.name(**id) == name).unwrap())
}

pub fn at(p: PlayerId) -> Choice {
    Choice::Target(Target::Player(p))
}

/// Casts it from wherever that is possible.
pub fn cast_from_anywhere(t: &mut Table, name: &str) {
    let by = |c: &&Choice| match c {
        Choice::PlayLand(o) | Choice::Cast(o) | Choice::CastAs { object: o, .. } => t.game.name(*o) == name,
        _ => false,
    };
    let one = t.options().iter().find(by).unwrap_or_else(|| panic!("{name}")).clone();
    t.submit(one);
}

/// Neither creature cards nor spells from these zones.
#[test]
fn grafdiggers_cage() {
    let mut t = setup_and(
        (&["Grafdigger's Cage"], &["Reanimate"]),
        (&[], &[]),
        &["Craw Wurm", "Firebolt"],
    );
    t.seat(A).graveyard = vec!["Craw Wurm".into(), "Firebolt".into()];
    let mut t = t.start();
    let wurm = dead(&t, A, "Craw Wurm");
    assert!(!t.options().iter().any(|c| matches!(c, Choice::CastAs { .. })));
    t.cast_and_resolve(A, "Reanimate", &[wurm]);
    assert!(t.in_graveyard(A, "Craw Wurm") && !t.lives("Craw Wurm"));
}

/// The first equip ability each turn costs nothing, even where the cost is
/// not mana.
#[test]
fn bruenor_battlehammer() {
    let mut t = duel(
        (&["Bruenor Battlehammer", "Demonmail Hauberk", "Grizzly Bears"], &[]),
        (&[], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.activate(A, "Demonmail Hauberk", &[bears]);
    t.resolve_all();
    // +4/+2, and +2/+0 for the Equipment.
    assert_eq!((t.pt("Grizzly Bears"), t.lives("Bruenor Battlehammer")), ((8, 4), true));
    let equip = t.activations("Demonmail Hauberk")[0].clone();
    t.submit(equip);
    choose(&mut t, "Bruenor Battlehammer");
    assert_eq!(t.asked(), "sacrifice");
}

/// The first card each turn, whatever kind of cycling it is.
#[test]
fn gavi_nest_warden() {
    let mut t = setup_and(
        (&["Gavi, Nest Warden"], &["Ash Barrens", "Decree of Justice"]),
        (&[], &[]),
        &[],
    )
    .on_top(A, &["Forest", "Forest"])
    .start();
    let tapped = |t: &Table| {
        let all = t.game.battlefield().iter();
        all.filter(|id| t.game.object(**id).unwrap().tapped).count()
    };
    let cycle = |t: &mut Table, name: &str| {
        let card = t.in_hand(A, name);
        let one = t.activations_of(card)[0].clone();
        t.submit(one);
        t.whatever();
        finish(t, true);
    };
    cycle(&mut t, "Ash Barrens");
    assert_eq!(tapped(&t), 0);
    cycle(&mut t, "Decree of Justice");
    assert_eq!(tapped(&t), 3);
}

/// The imprinted card is exiled only if it was still there, and the one from
/// before goes back.
#[test]
fn mimic_vat() {
    let mut t = duel(
        (&["Mimic Vat", "Craw Wurm", "Grizzly Bears"], &["Shock", "Murder"]),
        (&[], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Shock", &[bears]);
    finish(&mut t, true);
    assert!(t.in_exile("Grizzly Bears"));
    let wurm = t.target("Craw Wurm");
    t.cast(A, "Murder", &[wurm]);
    finish(&mut t, true);
    assert!(t.in_exile("Craw Wurm") && t.in_graveyard(A, "Grizzly Bears"));
    t.activate(A, "Mimic Vat", &[]);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
    t.attack(&["Craw Wurm"]);
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!((t.life(B), mine(&t, A, "Craw Wurm")), (14, 0));
}

/// Two modes with two different players, or nothing.
#[test]
fn shadrix_silverquill() {
    for none in [true, false] {
        let mut t = duel((&["Shadrix Silverquill"], &[]), (&["Grizzly Bears"], &[]));
        t.until(|t| t.asked() == "choose_mode");
        if none {
            t.submit(Choice::Done);
            assert!(t.has_priority() && t.game.stack().is_empty());
            continue;
        }
        t.submit(Choice::Mode(0));
        assert!(!t.options().contains(&Choice::Done));
        t.submit(Choice::Mode(2));
        t.submit(at(A));
        if t.asked() == "choose_target" {
            assert_eq!(t.options(), [at(B)]);
            t.submit(at(B));
        }
        t.resolve_all();
        assert_eq!((mine(&t, A, "Inkling"), mine(&t, B, "Inkling")), (1, 0));
        assert_eq!(t.pt("Grizzly Bears"), (3, 3));
        assert_eq!(t.pt("Shadrix Silverquill"), (2, 5));
    }
}

#[test]
fn casey_and_raph() {
    let mut t = setup_and((&[], &["Casey & Raph, Hotheads"]), (&[], &[]), &["Craw Wurm"])
        .on_top(B, &["Forest", "Craw Wurm", "Forest"])
        .on_top(A, &["Craw Wurm"])
        .start();
    t.cast(A, "Casey & Raph, Hotheads", &[]);
    t.resolve();
    t.submit(Choice::Mode(0));
    t.submit(Choice::Mode(1));
    if t.asked() == "choose_target" {
        t.submit(at(A));
    }
    while t.asked() == "choose_target" {
        t.submit(at(B));
    }
    t.resolve_all();
    assert_eq!((mine(&t, A, "Treasure"), mine(&t, B, "Treasure")), (0, 2));
    let lands = |t: &Table| {
        let all = t.game.battlefield().iter();
        all.filter(|id| t.game.object(**id).unwrap().tapped).count()
    };
    let before = lands(&t);
    cast_from_anywhere(&mut t, "Craw Wurm");
    t.resolve_all();
    assert_eq!((mine(&t, A, "Craw Wurm"), lands(&t)), (1, before));
}

#[test]
fn exchanged_life() {
    // Its toughness is its power or toughness before all counters.
    let mut t = duel(
        (&["Tree of Perdition"], &["Profane Transfusion", "Psychic Transfer"]),
        (&[], &[]),
    );
    t.activate(A, "Tree of Perdition", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!((t.life(B), t.pt("Tree of Perdition")), (13, (0, 20)));
    // A difference of 7 is too much for this one.
    t.cast_and_resolve(A, "Psychic Transfer", &[Target::Player(B)]);
    assert_eq!((t.life(A), t.life(B)), (20, 13));
    t.cast_and_resolve(A, "Profane Transfusion", &[Target::Player(A), Target::Player(B)]);
    assert_eq!((t.life(A), t.life(B), t.pt("Horror")), (13, 20, (7, 7)));
    // Cards only for life that was lost.
    for (life, drawn) in [(20, 12), (4, 0)] {
        let mut t = setup((&[], &["Mister Negative"]), (&[], &[]))
            .life(A, life)
            .life(B, 8)
            .library_size(A, 40)
            .start();
        t.cast(A, "Mister Negative", &[]);
        finish(&mut t, true);
        assert_eq!((t.life(A), t.life(B), t.hand_size(A)), (8, life, drawn));
    }
}

/// Only what is still on the battlefield goes back to the command zone.
#[test]
fn hellkite_courser() {
    for murder in [false, true] {
        let hound = "Isamaru, Hound of Konda";
        let mut t = setup_and((&[], &["Hellkite Courser", "Murder"]), (&[], &[]), &[hound])
            .commanders(A, &[hound])
            .start();
        t.cast(A, "Hellkite Courser", &[]);
        finish(&mut t, true);
        let hound = t.target("Isamaru, Hound of Konda");
        if murder {
            t.cast(A, "Murder", &[hound]);
            while !t.has_priority() || !t.game.stack().is_empty() {
                t.resolve_all();
                if t.options().contains(&Choice::No) {
                    t.no();
                }
            }
            assert!(t.in_graveyard(A, "Isamaru, Hound of Konda"));
        }
        t.go_to_turn(2, Step::PrecombatMain);
        assert!(!t.lives("Isamaru, Hound of Konda"));
        assert_eq!(t.in_command(A, "Isamaru, Hound of Konda").is_some(), !murder);
    }
}

/// One of the two cards, which can be itself.
#[test]
fn flameskull() {
    for again in ["Flameskull", "Craw Wurm"] {
        let mut t = setup_and((&["Flameskull"], &["Shock"]), (&[], &[]), &["Craw Wurm"])
            .on_top(A, &["Craw Wurm", "Forest"])
            .start();
        let skull = t.target("Flameskull");
        t.cast(A, "Shock", &[skull]);
        finish(&mut t, true);
        assert!(open(&t, "Flameskull") && open(&t, "Craw Wurm"));
        cast_from_anywhere(&mut t, again);
        finish(&mut t, true);
        assert!(t.lives(again));
        assert!(!open(&t, "Flameskull") && !open(&t, "Craw Wurm"));
    }
}

/// What the found card falls short of 10, whether it is cast or not.
#[test]
fn hit_the_mother_lode() {
    for cast in [true, false] {
        let mut t = setup_and((&[], &["Hit the Mother Lode"]), (&[], &[]), &["Craw Wurm"])
            .on_top(A, &["Forest", "Craw Wurm"])
            .start();
        t.cast(A, "Hit the Mother Lode", &[]);
        finish(&mut t, cast);
        assert_eq!((t.lives("Craw Wurm"), t.holds(A, "Craw Wurm")), (cast, !cast));
        assert_eq!(mine(&t, A, "Treasure"), 4);
        let all = t.all_on_field("Treasure").into_iter();
        assert!(all.map(|id| t.game.object(id).unwrap()).all(|o| o.tapped));
    }
}

/// The controller of each creature decides between nothing, {1} and {2}.
#[test]
fn winters_chill() {
    for paid in 0..3 {
        let snow = ["Snow-Covered Island"; 2];
        let mut t = duel((&["Craw Wurm", "Hill Giant"], &[]), (&snow, &["Winter's Chill"]));
        t.attack(&["Craw Wurm", "Hill Giant"]);
        t.give_priority(B);
        t.cast(B, "Winter's Chill", &[]);
        let most = t.options().iter().filter_map(|c| match c {
            Choice::Number(n) => Some(*n),
            _ => None,
        });
        assert_eq!(most.max(), Some(2));
        t.submit(Choice::Number(1));
        choose(&mut t, "Craw Wurm");
        t.whatever();
        t.resolve();
        assert_eq!(t.asked_player(), A);
        // First about {2}, then about {1}.
        for n in [2, 1] {
            if t.options().contains(&Choice::Yes) {
                t.submit(if paid == n { Choice::Yes } else { Choice::No });
                if paid == n {
                    t.whatever();
                }
            }
        }
        t.go_to_turn(1, Step::PostcombatMain);
        // 6 and 3 damage.
        assert_eq!(t.life(B), if paid == 1 { 17 } else { 11 }, "{paid}");
        assert_eq!(t.lives("Craw Wurm"), paid > 0);
    }
}

/// As many as life was lost, by whatever.
#[test]
fn mortarion() {
    let mut t = duel(
        (&["Mortarion, Daemon Primarch"], &["Night's Whisper", "Night's Whisper"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Night's Whisper", &[]);
    t.until(|t| t.asked() == "may" || t.asked() == "choose_x");
    if t.asked() == "may" {
        t.yes();
    }
    let most = t.options().iter().filter_map(|c| match c {
        Choice::Number(n) => Some(*n),
        _ => None,
    });
    assert_eq!(most.max(), Some(2));
    t.submit(Choice::Number(2));
    t.whatever();
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Astartes Warrior"), 2);
}

/// Once more for each planeswalker, also with one that comes later.
#[test]
fn the_chain_veil() {
    let mut t = duel(
        (
            &["The Chain Veil", "Garruk Wildspeaker"],
            &["Nissa, Who Shakes the World"],
        ),
        (&[], &[]),
    );
    let plus = |t: &mut Table, name: &str| {
        let one = t.activations(name)[0].clone();
        t.submit(one);
        t.whatever();
        finish(t, true);
    };
    t.activate(A, "The Chain Veil", &[]);
    finish(&mut t, true);
    t.cast_and_resolve(A, "Nissa, Who Shakes the World", &[]);
    for name in ["Nissa, Who Shakes the World"; 2] {
        plus(&mut t, name);
    }
    assert!(t.activations("Nissa, Who Shakes the World").is_empty());
    assert_eq!(counters(&t, "Nissa, Who Shakes the World", "loyalty"), 7);
    // No loss of life: it was used.
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.life(A), 20);
    t.go_to_turn(4, Step::PrecombatMain);
    assert_eq!(t.life(A), 18);
}

/// Any number of others, but no Eldrazi.
#[test]
fn emrakuls_evangel() {
    let field = ["Emrakul's Evangel", "Grizzly Bears", "Hill Giant", "Kozilek's Predator"];
    let mut t = duel((&field, &[]), (&[], &[]));
    let act = t.activations("Emrakul's Evangel")[0].clone();
    t.submit(act);
    t.submit(Choice::Number(1));
    let names = |t: &Table| t.options().iter().filter(|c| matches!(c, Choice::Object(_))).count();
    assert_eq!(names(&t), 2);
    choose(&mut t, "Grizzly Bears");
    if t.options().contains(&Choice::Done) {
        t.submit(Choice::Done);
    }
    t.resolve_all();
    assert_eq!((mine(&t, A, "Eldrazi Horror"), t.lives("Hill Giant")), (2, true));
}

/// The cards of both players make you draw.
#[test]
fn kozilek_the_broken_reality() {
    let mut t = setup(
        (
            &["Sol Ring", "Sol Ring"],
            &["Kozilek, the Broken Reality", "Shock", "Forest"],
        ),
        (&[], &["Grizzly Bears"]),
    )
    .start();
    let card = t.in_hand(A, "Kozilek, the Broken Reality");
    t.submit(Choice::Cast(card));
    t.whatever();
    while t.asked() == "choose_target" {
        let next = t.options()[0].clone();
        t.submit(next);
    }
    assert_eq!(t.game.stack().len(), 2);
    t.resolve();
    while !t.has_priority() {
        let next = t.options()[0].clone();
        t.submit(next);
    }
    // Two of A and the only one of B.
    let down = t.game.battlefield().iter();
    let down = down
        .filter(|id| t.game.object(**id).unwrap().face_down.is_some())
        .count();
    assert_eq!((down, t.hand_size(A), t.hand_size(B)), (3, 3, 0));
}

/// X is the mana value of the discarded card.
#[test]
fn kozilek_the_great_distortion() {
    let mut t = duel(
        (&["Kozilek, the Great Distortion"], &["Shock", "Craw Wurm"]),
        (&[], &["Hill Giant", "Goblin Piker"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Hill Giant", &[]);
    t.give_priority(A);
    // Nothing in the hand costs 4.
    assert!(t.activations("Kozilek, the Great Distortion").is_empty());
    let mut t = duel(
        (
            &["Kozilek, the Great Distortion"],
            &["Shock", "Craw Wurm", "Hill Giant"],
        ),
        (&[], &["Hill Giant"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Hill Giant", &[]);
    t.give_priority(A);
    let act = t.activations("Kozilek, the Great Distortion")[0].clone();
    t.submit(act);
    t.whatever();
    t.resolve_all();
    assert!(t.in_graveyard(B, "Hill Giant") && t.in_graveyard(A, "Hill Giant"));
    assert!(t.holds(A, "Shock") && t.holds(A, "Craw Wurm"));
}

/// Free, but only as the ability resolves: no land in the turn of another
/// player, and what isn't played stays exiled.
#[test]
fn gix() {
    let mut t = setup_and(
        (&["Gix, Yawgmoth Praetor"], &["Shock", "Shock", "Shock"]),
        (&[], &[]),
        &["Craw Wurm", "Hill Giant"],
    )
    .on_top(B, &["Forest", "Craw Wurm", "Hill Giant", "Forest", "Forest"])
    .start();
    let act = t.activations("Gix, Yawgmoth Praetor")[0].clone();
    t.submit(act);
    while !t.has_priority() {
        match t.asked().as_str() {
            "choose_x" => t.submit(Choice::Number(3)),
            _ => t.whatever(),
        }
    }
    t.resolve();
    let lands = mine(&t, A, "Forest");
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Craw Wurm"), mine(&t, A, "Hill Giant")), (1, 1));
    assert_eq!(mine(&t, A, "Forest"), lands + 1);
}

/// Only for some targets, and then also from the graveyard.
#[test]
fn flash_if_it_targets() {
    let mut t = duel((&["Grizzly Bears"], &["Flash Photography"]), (&["Hill Giant"], &[]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(A);
    let one = t.options().iter();
    let one = one
        .filter(|c| matches!(c, Choice::CastAs { .. }))
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(one.len(), 1);
    t.submit(one[0].clone());
    let giant = t.target("Hill Giant");
    assert!(!t.options().contains(&Choice::Target(giant)));
    choose(&mut t, "Grizzly Bears");
    t.whatever();
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Grizzly Bears"), 2);
}

/// Not more than there are players, and only lands.
#[test]
fn open_the_way() {
    let mut t = setup_and((&[], &["Open the Way"]), (&[], &[]), &["Shock"])
        .on_top(A, &["Shock", "Island", "Shock", "Island", "Island"])
        .start();
    let islands = mine(&t, A, "Island");
    t.cast(A, "Open the Way", &[]);
    let most = t.options().iter().filter_map(|c| match c {
        Choice::Number(n) => Some(*n),
        _ => None,
    });
    assert_eq!(most.max(), Some(2));
    t.submit(Choice::Number(2));
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Island"), islands + 2);
}

/// The rules about X: a permanent with mana value 3 can be the target though
/// nothing has mana value 0.
#[test]
fn repeal() {
    let mut t = duel((&[], &["Repeal"]), (&["Hill Giant", "Craw Wurm"], &[]));
    t.cast(A, "Repeal", &[]);
    let numbers: Vec<_> = t.options().to_vec();
    assert_eq!(numbers, [Choice::Number(4), Choice::Number(6)]);
    t.submit(Choice::Number(4));
    choose(&mut t, "Hill Giant");
    finish(&mut t, true);
    assert!(t.holds(B, "Hill Giant"));
}
