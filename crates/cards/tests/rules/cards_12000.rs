//! Cards of middling popularity: what shares a type with what was exiled,
//! losing that is replaced, groups that change sides, and single odd ones.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn number(t: &mut Table, n: u32) {
    t.submit(Choice::Number(n));
}
fn hand(t: &Table, p: PlayerId) -> Vec<String> {
    let mut all: Vec<String> = t
        .game
        .player(p)
        .hand
        .iter()
        .map(|id| t.game.name(*id).to_string())
        .collect();
    all.sort();
    all
}
/// Has this permanent this keyword?
fn has(t: &Table, name: &str, k: Keyword) -> bool {
    t.now(name).has(&k)
}

/// Each of them is replaced by what shares a type, and nothing else goes away.
#[test]
fn chaotic_transformation() {
    let t = setup_and(
        (&["Millstone"], &["Chaotic Transformation"]),
        (&["Grizzly Bears"], &[]),
        &["Shock", "Hill Giant", "Darksteel Ingot"],
    );
    let t = t
        .on_top(A, &["Hill Giant", "Darksteel Ingot"])
        .on_top(B, &["Shock", "Hill Giant"]);
    let mut t = t.start();
    let (stone, bears) = (t.target("Millstone"), t.target("Grizzly Bears"));
    t.cast(A, "Chaotic Transformation", &[stone, bears]);
    finish(&mut t, true);
    assert!(t.in_exile("Millstone") && t.in_exile("Grizzly Bears"));
    assert_eq!(
        (
            mine(&t, A, "Darksteel Ingot"),
            mine(&t, B, "Hill Giant"),
            mine(&t, A, "Hill Giant")
        ),
        (1, 1, 0)
    );
    assert!(!t.in_graveyard(B, "Shock"));
}

/// Nine lands are no prime number, and eleven are one.
#[test]
fn zimone_all_questioning() {
    for (more, size) in [(0, 41), (1, 0)] {
        let mut field = vec!["Zimone, All-Questioning"];
        field.extend(vec!["Forest"; more]);
        let mut t = duel((&field, &["Forest"]), (&[], &[]));
        let land = t.in_hand(A, "Forest");
        t.submit(Choice::PlayLand(land));
        t.to(Step::End);
        t.resolve_all();
        let found = t
            .all_on_field("Primo, the Indivisible")
            .first()
            .map_or(0, |id| t.game.object(*id).unwrap().counters["+1/+1"]);
        assert_eq!(found, size);
        t.go_to_turn(3, Step::Upkeep);
    }
}

#[test]
fn hollow_marauder() {
    let mut t = setup_and((&[], &["Hollow Marauder"]), (&[], &["Craw Wurm"]), &["Shock"]).players(4);
    t.seat(PlayerId(2)).hand = vec!["Shock".into()];
    t.seat(PlayerId(3)).hand.clear();
    let mut t = t.start();
    t.cast(A, "Hollow Marauder", &[]);
    t.resolve();
    for p in 1..4 {
        t.submit(at(PlayerId(p)));
    }
    finish(&mut t, true);
    assert_eq!(t.hand_size(A), 2);
}

/// Yours and the one that is the greatest at that moment.
#[test]
fn rekindling_phoenix() {
    let mut t = duel((&["Rekindling Phoenix"], &["Murder", "Murder"]), (&[], &[]));
    let bird = t.target("Rekindling Phoenix");
    t.cast_and_resolve(A, "Murder", &[bird]);
    assert_eq!(t.pt("Elemental"), (0, 1));
    t.go_to_turn(3, Step::Upkeep);
    finish(&mut t, true);
    assert!(t.lives("Rekindling Phoenix") && !t.lives("Elemental") && has(&t, "Rekindling Phoenix", Keyword::Haste));
}

/// Two with a big creature, one without.
#[test]
fn see_the_unwritten() {
    for (field, n) in [(&["Craw Wurm"][..], 2), (&[], 1)] {
        let t = setup_and((field, &["See the Unwritten"]), (&[], &[]), &["Hill Giant", "Shock"]);
        let mut t = t
            .on_top(A, &["Hill Giant", "Shock", "Hill Giant", "Hill Giant"])
            .start();
        t.cast(A, "See the Unwritten", &[]);
        finish(&mut t, true);
        assert_eq!(mine(&t, A, "Hill Giant"), n);
        assert_eq!(t.game.player(A).graveyard.len(), 9 - n);
    }
}

/// Only the chosen creature still deals combat damage.
#[test]
fn terrifying_presence() {
    let mut t = duel((&["Hill Giant", "Grizzly Bears"], &["Terrifying Presence"]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Terrifying Presence", &[bears]);
    t.attack(&["Hill Giant", "Grizzly Bears"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);
}

/// The attached Auras are counted, whoever controls them.
#[test]
fn timber_paladin_and_face_of_divinity() {
    let mut t = duel(
        (
            &["Timber Paladin"],
            &["Face of Divinity", "Holy Strength", "Unholy Strength"],
        ),
        (&[], &[]),
    );
    let knight = t.target("Timber Paladin");
    t.cast_and_resolve(A, "Face of Divinity", &[knight]);
    assert_eq!(t.pt("Timber Paladin"), (5, 5));
    assert!(!has(&t, "Timber Paladin", Keyword::Lifelink));
    t.cast_and_resolve(A, "Holy Strength", &[knight]);
    assert_eq!(t.pt("Timber Paladin"), (8, 9));
    assert!(has(&t, "Timber Paladin", Keyword::Lifelink) && has(&t, "Timber Paladin", Keyword::Vigilance));
    t.cast_and_resolve(A, "Unholy Strength", &[knight]);
    assert_eq!(t.pt("Timber Paladin"), (15, 15));
}

/// Tokens count as well, and what was exiled instead does not.
#[test]
fn mogg_infestation() {
    let mut t = duel(
        (&[], &["Mogg Infestation"]),
        (&["Grizzly Bears", "Hill Giant", "Darksteel Myr"], &[]),
    );
    t.cast_and_resolve(A, "Mogg Infestation", &[Target::Player(B)]);
    assert_eq!((mine(&t, B, "Goblin"), t.lives("Darksteel Myr")), (4, true));
}

/// The name of the second Forest is changed for good.
#[test]
fn awakening_of_vitu_ghazi() {
    let mut t = duel((&[], &["Awakening of Vitu-Ghazi"]), (&[], &[]));
    let land = t.game.object(t.all_on_field("Forest")[0]).unwrap().id;
    t.cast_and_resolve(A, "Awakening of Vitu-Ghazi", &[Target::Object(land)]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.pt("Vitu-Ghazi"), (9, 9));
    assert!(t.now("Vitu-Ghazi").is(CardType::Land) && t.now("Vitu-Ghazi").subtypes.contains("Forest"));
}

/// Cards that were exiled to cast it are the ones that come back.
#[test]
fn gorex_the_tombshell() {
    let mut t = setup_and(
        (&[], &["Gorex, the Tombshell", "Murder"]),
        (&[], &[]),
        &["Hill Giant", "Grizzly Bears"],
    );
    t.seat(A).graveyard = vec!["Hill Giant".into(), "Grizzly Bears".into()];
    let mut t = t.start();
    let card = t.in_hand(A, "Gorex, the Tombshell");
    t.submit(Choice::Cast(card));
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "pay_extra" => t.options().last().unwrap().clone(),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    t.resolve_all();
    let exiled = t.game.player(A).graveyard.len();
    let gorex = t.target("Gorex, the Tombshell");
    t.cast_and_resolve(A, "Murder", &[gorex]);
    assert_eq!((exiled, t.hand_size(A)), (0, 1));
}

/// The opponent sees what was found, and the chosen ones are shuffled in.
#[test]
fn ecological_appreciation() {
    let mut t = setup_and(
        (&[], &["Ecological Appreciation"]),
        (&[], &[]),
        &["Hill Giant", "Grizzly Bears", "Craw Wurm", "Storm Crow"],
    );
    t.seat(A).graveyard = vec!["Storm Crow".into()];
    let mut t = t.on_top(A, &["Hill Giant", "Grizzly Bears", "Craw Wurm"]).start();
    let card = t.in_hand(A, "Ecological Appreciation");
    t.submit(Choice::Cast(card));
    number(&mut t, 4);
    t.whatever();
    t.resolve();
    for n in ["Hill Giant", "Grizzly Bears", "Storm Crow"] {
        choose(&mut t, n);
    }
    assert_eq!(t.asked_player(), B);
    choose(&mut t, "Hill Giant");
    choose(&mut t, "Storm Crow");
    finish(&mut t, true);
    assert!(t.lives("Grizzly Bears") && !t.lives("Hill Giant") && !t.in_graveyard(A, "Storm Crow"));
    assert!(t.in_exile("Ecological Appreciation"));
}

#[test]
fn dovescape() {
    let mut t = duel((&["Dovescape"], &["Mind Stone", "Hill Giant"]), (&[], &[]));
    t.cast_and_resolve(A, "Mind Stone", &[]);
    assert_eq!((mine(&t, A, "Bird"), t.in_graveyard(A, "Mind Stone")), (2, true));
    t.cast_and_resolve(A, "Hill Giant", &[]);
    assert!(t.lives("Hill Giant"));
}

/// Whoever had more draws more, and tokens are counted.
#[test]
fn the_great_aurora() {
    let mut t = setup_and(
        (&[], &["The Great Aurora", "Raise the Alarm", "Shock"]),
        (&[], &[]),
        &["Hill Giant"],
    );
    t.seat(A).library = vec!["Forest".into(); 30];
    t.seat(B).library = vec!["Hill Giant".into(); 30];
    let mut t = t.start();
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    t.cast(A, "The Great Aurora", &[]);
    t.resolve();
    assert_eq!((t.hand_size(A), t.hand_size(B)), (43, 40));
    t.submit(t.options()[0].clone());
    t.submit(Choice::Done);
    t.submit(Choice::Done);
    let a: Vec<_> = t.game.battlefield().to_vec();
    assert_eq!((a.len(), t.in_exile("The Great Aurora")), (1, true));
}

/// A mana ability, and something that can be responded to.
#[test]
fn rubble_rouser() {
    let mut t = setup_and((&["Rubble Rouser"], &[]), (&[], &[]), &["Shock"]);
    t.seat(A).graveyard = vec!["Shock".into()];
    let mut t = t.start();
    let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if t.game.name(*object) == "Rubble Rouser");
    let one = t.options().iter().find(of).unwrap().clone();
    t.submit(one);
    t.whatever();
    assert_eq!((t.game.stack().len(), t.life(B)), (1, 20));
    t.resolve_all();
    assert_eq!((t.life(B), t.in_exile("Shock")), (19, true));
}

/// Three of them, and the third time it goes off. The fourth time it doesn't.
#[test]
fn ashling_the_pilgrim() {
    let mut t = duel(
        (&["Ashling the Pilgrim", "Mana Flare"], &["Giant Growth"]),
        (&["Hill Giant"], &[]),
    );
    let ashling = t.target("Ashling the Pilgrim");
    t.cast_and_resolve(A, "Giant Growth", &[ashling]);
    for life in [20, 20, 17, 17] {
        t.activate(A, "Ashling the Pilgrim", &[]);
        t.resolve_all();
        assert_eq!((t.life(A), t.life(B)), (life, life));
    }
    assert_eq!(
        (counters(&t, "Ashling the Pilgrim", "+1/+1"), t.lives("Hill Giant")),
        (1, false)
    );
}

/// One of each, or just one of them.
#[test]
fn invert_and_invent() {
    let t = setup_and(
        (&["Giant Spider"], &["Invert // Invent", "Invert // Invent"]),
        (&[], &[]),
        &["Shock", "Divination"],
    );
    let mut t = t.on_top(A, &["Shock", "Divination"]).start();
    let spider = t.target("Giant Spider");
    t.cast_by_at(A, "Invert", "", &[spider]);
    t.resolve_all();
    assert_eq!(t.pt("Giant Spider"), (4, 2));
    t.cast_by_at(A, "Invent", "", &[]);
    finish(&mut t, true);
    assert_eq!(hand(&t, A), ["Divination", "Shock"]);
}

/// Losing life, decking and a spell that says so. Giving up is something else.
#[test]
fn exquisite_archangel() {
    let mut t = setup((&["Exquisite Archangel"], &[]), (&[], &["Lava Axe"]))
        .life(A, 3)
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Lava Axe", &[Target::Player(A)]);
    assert_eq!(
        (t.life(A), t.in_exile("Exquisite Archangel"), t.game.result().is_none()),
        (20, true, true)
    );
}

#[test]
fn lichs_mirror() {
    let mut t = setup(
        (&["Lich's Mirror", "Hill Giant"], &["Shock", "Shock"]),
        (&[], &["Lava Axe"]),
    )
    .life(A, 3)
    .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Lava Axe", &[Target::Player(A)]);
    assert_eq!((t.life(A), t.hand_size(A), t.lives("Hill Giant")), (20, 7, false));
    assert!(t.game.battlefield().iter().all(|id| t.game.controller(*id) == Some(B)));
}

/// Damage stops at 7, but paying and losing life does not.
#[test]
fn elderscale_wurm() {
    let mut t = setup(
        (&["Elderscale Wurm"], &[]),
        (&["Hill Giant"], &["Lava Axe", "Lava Axe"]),
    )
    .life(A, 9)
    .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Lava Axe", &[Target::Player(A)]);
    t.cast_and_resolve(B, "Lava Axe", &[Target::Player(A)]);
    assert_eq!(t.life(A), 7);
}

/// The counters it has already are not put there again.
#[test]
fn super_adaptoid() {
    let mut t = duel((&["Super-Adaptoid"], &[]), (&["Serra Angel"], &[]));
    for _ in 0..2 {
        t.attack(&["Super-Adaptoid"]);
        let angel = t.target("Serra Angel");
        t.submit(Choice::Target(angel));
        t.resolve_all();
        let n = |k| counters(&t, "Super-Adaptoid", k);
        assert_eq!((n("flying"), n("vigilance"), n("haste")), (1, 1, 0));
        t.go_to_turn(t.game.turn() + 2, Step::PrecombatMain);
    }
}

/// The opponent names a number, and you say what it is for.
#[test]
fn choice_of_damnations() {
    for (yes, life, left) in [(true, 17, 41), (false, 20, 3)] {
        let mut t = duel((&[], &["Choice of Damnations"]), (&["Hill Giant"], &[]));
        t.cast(A, "Choice of Damnations", &[Target::Player(B)]);
        t.resolve();
        assert_eq!(t.asked_player(), B);
        number(&mut t, 3);
        assert_eq!(t.asked_player(), A);
        if yes {
            t.yes()
        } else {
            t.no()
        }
        t.whatever();
        let theirs = t
            .game
            .battlefield()
            .iter()
            .filter(|id| t.game.controller(**id) == Some(B))
            .count();
        assert_eq!((t.life(B), theirs), (life, left));
    }
}

/// As many of one player as of the other, at most as many as both have.
#[test]
fn cultural_exchange() {
    let mut t = duel(
        (&["Grizzly Bears", "Storm Crow"], &["Cultural Exchange"]),
        (&["Hill Giant", "Craw Wurm", "Serra Angel"], &[]),
    );
    t.cast(A, "Cultural Exchange", &[Target::Player(A), Target::Player(B)]);
    t.resolve();
    choose(&mut t, "Grizzly Bears");
    choose(&mut t, "Storm Crow");
    choose(&mut t, "Craw Wurm");
    choose(&mut t, "Serra Angel");
    finish(&mut t, true);
    for (name, p) in [
        ("Grizzly Bears", B),
        ("Storm Crow", B),
        ("Craw Wurm", A),
        ("Serra Angel", A),
        ("Hill Giant", B),
    ] {
        assert_eq!(mine(&t, p, name), 1, "{name}");
    }
}

#[test]
fn heaven_sent() {
    let mut t = setup((&[], &["Heaven Sent"]), (&[], &[])).start();
    t.cast_and_resolve(A, "Heaven Sent", &[]);
    t.go_to_turn(5, Step::PrecombatMain);
    finish(&mut t, true);
    assert_eq!(
        (t.life(B), t.in_exile("Heaven Sent"), t.castable("Heaven Sent")),
        (19, true, true)
    );
}

/// Its own line is about spells of another name.
#[test]
fn diligent_farmhand() {
    let mut t = setup_and(
        (&["Grizzly Bears"], &["Muscle Burst"]),
        (&[], &[]),
        &["Diligent Farmhand"],
    );
    t.seat(B).graveyard = vec!["Diligent Farmhand".into(); 2];
    let mut t = t.start();
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Muscle Burst", &[bears]);
    assert_eq!(t.pt("Grizzly Bears"), (7, 7));
}
