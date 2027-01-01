//! Cards of middling popularity: what shares a type with what was exiled,
//! losing that is replaced, groups that change sides, and single odd ones.

use crate::by_hand_more::*;
use crate::gone_by_then::convoke;
use crate::more_of_12000::{activate, aim, all_tapped, graveyard};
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

/// One of the four goes to an opponent, but only for the smaller cost.
#[test]
fn verdant_mastery() {
    for (way, theirs) in [("other cost", 1), ("", 0)] {
        let mut t = setup((&[], &["Verdant Mastery"]), (&[], &[]));
        t = t.on_top(A, &["Forest", "Plains", "Island", "Swamp", "Mountain"]);
        let mut t = t.start();
        let lands = t.game.battlefield().len();
        match way {
            "" => t.cast(A, "Verdant Mastery", &[]),
            _ => t.cast_by(A, "Verdant Mastery", way),
        }
        finish(&mut t, true);
        let owner = |id: &&ObjectId| t.game.controller(**id) == Some(B);
        assert_eq!(t.game.battlefield().len() - lands, 2 + theirs);
        assert_eq!(t.game.battlefield().iter().filter(owner).count(), lands / 2 + theirs);
        assert_eq!(t.hand_size(A), 2 - theirs);
    }
}

/// What comes back for you can't cost more than what came back for them.
#[test]
fn jailbreak() {
    let mut s = setup_and(
        (&[], &["Jailbreak"]),
        (&[], &[]),
        &["Hill Giant", "Craw Wurm", "Grizzly Bears"],
    );
    s.seat(A).graveyard = vec!["Craw Wurm".into(), "Grizzly Bears".into()];
    s.seat(B).graveyard = vec!["Hill Giant".into()];
    let mut t = s.start();
    let giant = dead(&t, B, "Hill Giant");
    t.cast(A, "Jailbreak", &[giant]);
    t.resolve();
    assert_eq!((mine(&t, B, "Hill Giant"), t.asked().as_str()), (1, "choose_target"));
    let bears = dead(&t, A, "Grizzly Bears");
    assert_eq!(t.options(), [Choice::Target(bears), Choice::Done]);
    aim(&mut t, &[bears]);
    t.resolve_all();
    assert!(t.lives("Grizzly Bears") && !t.lives("Craw Wurm"));
}

/// The cost is the mana value of the card, and nothing comes without one.
#[test]
fn soul_foundry() {
    let mut t = duel((&[], &["Soul Foundry", "Grizzly Bears"]), (&[], &[]));
    t.cast_and_resolve(A, "Soul Foundry", &[]);
    finish(&mut t, true);
    assert!(t.in_exile("Grizzly Bears"));
    let before = all_tapped(&t, A);
    activate(&mut t, "Soul Foundry", 0, &[]);
    assert_eq!(all_tapped(&t, A) - before, 3);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Grizzly Bears"), 1);
}

/// What did the damage counts as it was then: a spell that is gone, or a Giant.
#[test]
fn aegar() {
    let mut t = duel(
        (
            &["Aegar, the Freezing Flame", "Prodigal Sorcerer"],
            &["Shock", "Shock", "Lightning Bolt"],
        ),
        (&["Grizzly Bears", "Savannah Lions", "Hill Giant"], &["Shock"]),
    );
    let (bears, lions, giant) = (
        t.target("Grizzly Bears"),
        t.target("Savannah Lions"),
        t.target("Hill Giant"),
    );
    t.cast_and_resolve(A, "Shock", &[bears]);
    assert_eq!(t.hand_size(A), 2);
    t.cast_and_resolve(A, "Shock", &[lions]);
    assert_eq!(t.hand_size(A), 2);
    t.activate(A, "Prodigal Sorcerer", &[giant]);
    t.resolve_all();
    t.cast(A, "Lightning Bolt", &[giant]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), 2);
}

#[test]
fn helm_of_kaldra() {
    let all = ["Helm of Kaldra", "Sword of Kaldra", "Shield of Kaldra"];
    for (n, size) in [(2, None), (3, Some((9, 9)))] {
        let mut t = duel((&all[..n], &[]), (&[], &[]));
        activate(&mut t, "Helm of Kaldra", 0, &[]);
        t.resolve_all();
        let there = t.lives("Kaldra").then(|| t.pt("Kaldra"));
        assert_eq!(there, size);
    }
}

#[test]
fn prismatic_strands_and_reckless_blaze() {
    let mut t = duel(
        (&["Hill Giant", "Colossal Dreadmaw"], &["Reckless Blaze"]),
        (&["Savannah Lions", "Grizzly Bears"], &["Prismatic Strands"]),
    );
    t.cast(A, "Reckless Blaze", &[]);
    t.pass();
    t.cast(B, "Prismatic Strands", &[]);
    t.resolve();
    t.submit(Choice::Color(Color::R));
    t.resolve_all();
    assert!(t.lives("Hill Giant") && t.lives("Savannah Lions"));
    let mut t = duel(
        (&["Hill Giant", "Colossal Dreadmaw"], &["Reckless Blaze"]),
        (&["Savannah Lions", "Grizzly Bears"], &[]),
    );
    t.cast_and_resolve(A, "Reckless Blaze", &[]);
    assert!(!t.lives("Hill Giant") && !t.lives("Savannah Lions") && t.lives("Colossal Dreadmaw"));
    assert_eq!(t.game.player(A).mana.total(), 1);
}

/// Its mana doesn't use the stack, and the next spell finds a smaller one.
#[test]
fn codie() {
    let mut t = setup_and(
        (&["Codie, Vociferous Codex"], &["Lava Axe"]),
        (&[], &[]),
        &["Fireball", "Shock", "Lava Axe", "Hill Giant"],
    );
    t = t.on_top(A, &["Hill Giant", "Lava Axe", "Shock", "Plains"]);
    let mut t = t.start();
    activate(&mut t, "Codie, Vociferous Codex", 0, &[]);
    assert_eq!((t.game.stack().len(), t.game.player(A).mana.total()), (0, 5));
    t.cast(A, "Lava Axe", &[Target::Player(B)]);
    t.resolve();
    assert!(t.in_exile("Shock") && !t.in_exile("Hill Giant"));
    assert!(open(&t, "Shock"));
    cast_from_anywhere(&mut t, "Shock");
    aim(&mut t, &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(t.life(B), 13);
}

#[test]
fn wisecrack_and_lifeline() {
    let mut t = duel(
        (&["Hill Giant", "Lifeline"], &["Wisecrack"]),
        (&["Grizzly Bears"], &["Wisecrack"]),
    );
    let (giant, bears) = (t.target("Hill Giant"), t.target("Grizzly Bears"));
    t.cast_and_resolve(A, "Wisecrack", &[bears]);
    assert_eq!((t.life(B), t.lives("Grizzly Bears")), (20, false));
    t.attack(&["Hill Giant"]);
    t.pass();
    t.cast_and_resolve(B, "Wisecrack", &[giant]);
    assert_eq!((t.life(A), t.lives("Hill Giant")), (18, false));
    t.to(Step::End);
    t.resolve_all();
    // Nobody else was there when the Giant died.
    assert_eq!((t.lives("Grizzly Bears"), t.lives("Hill Giant")), (true, false));
}

/// It is a copy only for as long as this is attached to it.
#[test]
fn blade_of_shared_souls() {
    let mut t = duel(
        (&["Craw Wurm", "Grizzly Bears"], &["Blade of Shared Souls"]),
        (&[], &[]),
    );
    let (wurm, bears) = (t.target("Craw Wurm"), t.target("Grizzly Bears"));
    t.cast(A, "Blade of Shared Souls", &[]);
    while !t.game.stack().is_empty() || !t.has_priority() {
        match t.asked().as_str() {
            "choose_target" => t.submit(Choice::Target(wurm)),
            _ if t.has_priority() => t.resolve(),
            _ => t.yes(),
        }
    }
    assert_eq!(t.all_on_field("Craw Wurm").len(), 2);
    activate(&mut t, "Blade of Shared Souls", 0, &[bears]);
    while !t.game.stack().is_empty() || !t.has_priority() {
        match t.asked().as_str() {
            "choose_target" => t.submit(Choice::Target(wurm)),
            _ if t.has_priority() => t.resolve(),
            _ => t.no(),
        }
    }
    assert_eq!(t.all_on_field("Craw Wurm").len(), 1);
    assert_eq!((t.pt("Rebel"), t.pt("Grizzly Bears")), ((2, 2), (2, 2)));
}

/// Two counters are left after the fight, so it turns over and keeps them.
#[test]
fn garruk_relentless() {
    let mut t = duel(
        (&["Garruk Relentless"], &[]),
        (&["Savannah Lions", "Goblin Piker"], &[]),
    );
    let piker = t.target("Goblin Piker");
    activate(&mut t, "Garruk Relentless", 0, &[piker]);
    t.resolve_all();
    assert!(!t.lives("Goblin Piker") && t.lives("Garruk, the Veil-Cursed"));
    assert_eq!(counters(&t, "Garruk, the Veil-Cursed", "loyalty"), 1);
}

#[test]
fn city_of_solitude() {
    let mut t = duel(
        (&["City of Solitude"], &["Shock"]),
        (&["Prodigal Sorcerer"], &["Shock"]),
    );
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.pass();
    assert!(!t.castable("Shock") && t.activations("Prodigal Sorcerer").is_empty());
    let land = *t
        .game
        .battlefield()
        .iter()
        .find(|id| t.game.controller(**id) == Some(B))
        .unwrap();
    assert!(t.activations_of(land).is_empty());
    t.pass();
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.castable("Shock") && !t.activations("Prodigal Sorcerer").is_empty());
}

/// Either the land stays in the hand, or it is put onto the battlefield.
#[test]
fn caravan_vigil() {
    for (dies, yes) in [(false, true), (true, true), (true, false)] {
        let t = setup((&["Grizzly Bears"], &["Caravan Vigil", "Shock"]), (&[], &[]));
        let mut t = t.on_top(A, &["Forest"]).start();
        if dies {
            let bears = t.target("Grizzly Bears");
            t.cast_and_resolve(A, "Shock", &[bears]);
        }
        let (lands, hand) = (t.game.battlefield().len(), t.hand_size(A));
        t.cast(A, "Caravan Vigil", &[]);
        t.resolve();
        while !t.has_priority() {
            let n = if t.options().contains(&Choice::No) && !yes {
                1
            } else {
                0
            };
            let one = t.options()[n].clone();
            t.submit(one);
        }
        let n = (t.game.battlefield().len() - lands, t.hand_size(A) + 1 - hand);
        assert_eq!(n, if dies && yes { (1, 0) } else { (0, 1) });
    }
}

/// Two creatures helped to cast it, so what it finds costs two or less.
#[test]
fn knight_errant_of_eos() {
    let mut t = setup_and(
        (&["Savannah Lions", "Hill Giant"], &["Knight-Errant of Eos"]),
        (&[], &[]),
        &["Grizzly Bears", "Goblin Piker", "Craw Wurm"],
    );
    t = t.on_top(A, &["Grizzly Bears", "Craw Wurm", "Goblin Piker"]);
    let mut t = t.start();
    convoke(&mut t, "Knight-Errant of Eos", &[], &["Savannah Lions", "Hill Giant"]);
    t.resolve();
    finish(&mut t, true);
    assert!(t.holds(A, "Grizzly Bears") && !t.holds(A, "Craw Wurm"));
}

/// As many targets as it was kicked, and one more.
#[test]
fn strength_of_the_tajuru() {
    let mut t = duel(
        (&["Hill Giant", "Grizzly Bears"], &["Strength of the Tajuru"]),
        (&["Savannah Lions"], &[]),
    );
    let all = [t.target("Hill Giant"), t.target("Grizzly Bears")];
    t.cast(A, "Strength of the Tajuru", &[]);
    let mut targets = all.iter();
    let mut kicks = 2;
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => Choice::Target(*targets.next().unwrap()),
            "choose_x" => Choice::Number(3),
            _ if t.options().contains(&Choice::Number(1)) => Choice::Number(kicks),
            _ if t.options().contains(&Choice::Yes) => {
                kicks -= 1;
                [Choice::No, Choice::Yes][(kicks == 1) as usize].clone()
            }
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!((t.pt("Hill Giant"), t.pt("Grizzly Bears")), ((6, 6), (5, 5)));
}

/// It goes on for as long as two cards of one type are milled, and the copies cost mana.
#[test]
fn the_tale_of_tamiyo() {
    let name = "The Tale of Tamiyo";
    let top = [
        "Shock",
        "Shock",
        "Hill Giant",
        "Craw Wurm",
        "Shock",
        "Forest",
        "Plains",
        "Plains",
        "Plains",
    ];
    let t = setup_and((&[], &[name]), (&[], &[]), &["Shock", "Hill Giant", "Craw Wurm"]);
    let mut t = t.on_top(A, &top).start();
    t.cast_and_resolve(A, name, &[]);
    finish(&mut t, true);
    // Each time it goes on, a card is drawn in between.
    assert_eq!((graveyard(&t, A).len(), t.hand_size(A)), (4, 1));
    assert!(t.holds(A, "Hill Giant"));
}

/// Only what came from the library of this player, and only this turn.
#[test]
fn cruel_calculations() {
    let mut t = duel(
        (&[], &["Cruel Calculations", "Mind Sculpt", "Shock"]),
        (&["Grizzly Bears"], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Shock", &[bears]);
    t.cast_and_resolve(A, "Mind Sculpt", &[Target::Player(B)]);
    t.cast_and_resolve(A, "Cruel Calculations", &[Target::Player(B)]);
    assert_eq!(t.hand_size(A), 7);
}

/// The card is exiled before it enters, and the copy is a Vehicle as well.
#[test]
fn dermotaxi() {
    let mut s = setup_and(
        (&["Savannah Lions", "Grizzly Bears"], &["Dermotaxi"]),
        (&[], &[]),
        &["Serra Angel"],
    );
    s.seat(B).graveyard = vec!["Serra Angel".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Dermotaxi", &[]);
    finish(&mut t, true);
    assert!(t.in_exile("Serra Angel"));
    activate(&mut t, "Dermotaxi", 0, &[]);
    t.resolve_all();
    assert_eq!(t.pt("Serra Angel"), (4, 4));
    let now = t.now("Serra Angel");
    assert!(now.types.contains(&CardType::Artifact) && now.subtypes.iter().any(|s| s == "Vehicle"));
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.lives("Dermotaxi"));
}

/// The second target depends on the player, or on who controls the planeswalker.
#[test]
fn chandra_pyromaster() {
    let mut t = duel(
        (&["Chandra, Pyromaster", "Hill Giant"], &[]),
        (&["Jiang Yanggu", "Savannah Lions", "Goblin Piker"], &[]),
    );
    let one = t.activations("Chandra, Pyromaster")[0].clone();
    t.submit(one);
    let yanggu = t.target("Jiang Yanggu");
    t.submit(Choice::Target(yanggu));
    let (giant, lions) = (t.target("Hill Giant"), t.target("Savannah Lions"));
    assert!(!t.options().contains(&Choice::Target(giant)));
    aim(&mut t, &[lions]);
    t.resolve_all();
    assert_eq!(
        (t.lives("Savannah Lions"), counters(&t, "Jiang Yanggu", "loyalty")),
        (false, 3)
    );
    t.go_to_turn(3, Step::PrecombatMain);
    let one = t.activations("Chandra, Pyromaster")[0].clone();
    t.submit(one);
    t.submit(at(B));
    let piker = t.target("Goblin Piker");
    assert!(t.options().contains(&Choice::Target(piker)) && !t.options().contains(&Choice::Target(giant)));
}

/// Who has no creature loses half of their life, rounded up.
#[test]
fn skull_storm() {
    for (field, life) in [(&["Hill Giant"][..], 19), (&[], 9)] {
        let mut t = setup((&[], &["Skull Storm"]), (field, &[])).life(B, 19).start();
        t.cast(A, "Skull Storm", &[]);
        finish(&mut t, true);
        assert_eq!((t.life(B), t.life(A), t.lives("Hill Giant")), (life, 20, false));
    }
}

#[test]
fn undead_sprinter() {
    let mut s = setup(
        (
            &["Grizzly Bears", "Scathe Zombies"],
            &["Undead Sprinter", "Shock", "Shock"],
        ),
        (&[], &[]),
    );
    s.seat(A).graveyard = vec!["Undead Sprinter".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Undead Sprinter", &[]);
    assert_eq!(t.pt("Undead Sprinter"), (2, 2));
    let sprinter = t.target("Undead Sprinter");
    t.cast_and_resolve(A, "Shock", &[sprinter]);
    assert!(!t.castable("Undead Sprinter"));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Shock", &[bears]);
    cast_from_anywhere(&mut t, "Undead Sprinter");
    aim(&mut t, &[]);
    t.resolve_all();
    assert_eq!(t.pt("Undead Sprinter"), (3, 3));
}

/// A card on top that shares a type with the spell copies it.
#[test]
fn gandalf_westward_voyager() {
    for (top, size) in [("Hill Giant", (2, 1)), ("Shock", (1, 0))] {
        let t = setup_and(
            (&["Gandalf, Westward Voyager"], &["Craw Wurm"]),
            (&[], &[]),
            &["Hill Giant", "Shock"],
        );
        let mut t = t.on_top(B, &[top]).start();
        t.cast(A, "Craw Wurm", &[]);
        finish(&mut t, true);
        assert_eq!((t.all_on_field("Craw Wurm").len(), t.hand_size(B)), size);
        assert_eq!(t.hand_size(A), 1 - size.1);
    }
}

/// One ability for each card that was drawn.
#[test]
fn explosion_of_riches() {
    for yes in [true, false] {
        let mut t = duel((&[], &["Explosion of Riches"]), (&[], &[]));
        t.cast(A, "Explosion of Riches", &[]);
        t.resolve();
        match yes {
            true => t.yes(),
            false => t.no(),
        }
        assert_eq!((t.hand_size(A), t.hand_size(B)), (1, yes as usize));
        finish(&mut t, true);
        assert_eq!(t.life(B), 15 - 5 * yes as i32);
    }
}

/// Four cards of one player, who draws in the next upkeep.
#[test]
fn lodestone_bauble() {
    let mut s = setup((&["Lodestone Bauble"], &[]), (&[], &[]));
    s.seat(B).graveyard = vec!["Forest".into(), "Island".into()];
    s.seat(A).graveyard = vec!["Swamp".into()];
    let mut t = s.start();
    let (forest, island, swamp) = (dead(&t, B, "Forest"), dead(&t, B, "Island"), dead(&t, A, "Swamp"));
    let one = t.activations("Lodestone Bauble")[0].clone();
    t.submit(one);
    t.submit(Choice::Target(forest));
    assert!(!t.options().contains(&Choice::Target(swamp)));
    aim(&mut t, &[island]);
    finish(&mut t, true);
    assert!(graveyard(&t, B).is_empty() && graveyard(&t, A).len() == 2);
    t.go_to_turn(2, Step::Upkeep);
    finish(&mut t, true);
    assert_eq!(t.hand_size(B), 1);
}
