//! Cards whose definitions were written from their text alone, in games.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

pub fn offered(t: &Table) -> Vec<String> {
    t.options().iter().map(|c| t.game.describe(c)).collect()
}

pub fn says(t: &Table, text: &str) -> bool {
    offered(t).iter().any(|o| o.contains(text))
}

pub fn pick(t: &mut Table, text: &str) {
    let at = offered(t).iter().position(|o| o.contains(text));
    let at = at.unwrap_or_else(|| panic!("{text}: {} {:?}", t.asked(), offered(t)));
    t.submit(t.options()[at].clone());
}

/// Answers every question with the first of these texts that is offered, or
/// else with nothing at all, until the stack is empty.
pub fn answer(t: &mut Table, texts: &[&str]) {
    for _ in 0..300 {
        if t.has_priority() && t.game.stack().is_empty() {
            return;
        }
        let all = offered(t);
        let c = match texts.iter().find_map(|x| all.iter().position(|o| o.contains(x))) {
            _ if t.has_priority() => Choice::Pass,
            Some(at) => t.options()[at].clone(),
            None if t.options().contains(&Choice::Done) => Choice::Done,
            None if t.options().contains(&Choice::No) => Choice::No,
            None => t.options()[0].clone(),
        };
        t.submit(c);
    }
    panic!("no end: {:?}", t.kind());
}

pub fn cast_x(t: &mut Table, name: &str, x: u32, targets: &[Target]) {
    let mut targets = targets.iter();
    let id = t.in_hand(A, name);
    t.submit(Choice::Cast(id));
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_x" => Choice::Number(x),
            "choose_target" => targets.next().map_or(Choice::Done, |t| Choice::Target(*t)),
            "pay_mana" => Choice::AutoPay,
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
}

pub fn names_in(t: &Table, p: PlayerId) -> Vec<String> {
    t.game
        .player(p)
        .graveyard
        .iter()
        .map(|id| t.game.name(*id).to_string())
        .collect()
}

/// It spares what came this turn, haste or not.
#[test]
fn total_war() {
    let mut t = duel(
        (
            &["Total War", "Grizzly Bears", "Hill Giant", "Wall of Stone"],
            &["Raging Goblin", "Runeclaw Bear"],
        ),
        (&["Craw Wurm"], &[]),
    );
    t.cast_and_resolve(A, "Raging Goblin", &[]);
    t.cast_and_resolve(A, "Runeclaw Bear", &[]);
    t.attack(&["Grizzly Bears"]);
    t.resolve_all();
    assert!(!t.lives("Hill Giant"));
    for name in [
        "Raging Goblin",
        "Runeclaw Bear",
        "Wall of Stone",
        "Grizzly Bears",
        "Craw Wurm",
    ] {
        assert!(t.lives(name), "{name}");
    }
}

/// "That didn't attack": one that was removed from combat has attacked.
#[test]
#[ignore = "card: who left combat is destroyed too"]
fn total_war_and_one_that_left_combat() {
    let mut t = duel(
        (&["Total War", "Reconnaissance", "Grizzly Bears", "Hill Giant"], &[]),
        (&[], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.attack(&["Grizzly Bears"]);
    t.activate(A, "Reconnaissance", &[bears]);
    t.resolve_all();
    assert!(!t.lives("Hill Giant") && t.lives("Grizzly Bears"));
}

/// "The creature dealt damage can't be regenerated", and it is exiled, whatever
/// becomes of the Runesword.
#[test]
#[ignore = "card: the sword is gone before it exiles anything"]
fn runesword() {
    for gone in [false, true] {
        let mut t = duel(
            (&["Runesword", "Hill Giant"], &["Disenchant"]),
            (&["Drudge Skeletons"], &[]),
        );
        let (giant, sword) = (t.target("Hill Giant"), t.target("Runesword"));
        t.attack(&["Hill Giant"]);
        t.activate(A, "Runesword", &[giant]);
        t.resolve_all();
        assert_eq!(t.pt("Hill Giant"), (5, 3));
        if gone {
            t.cast_and_resolve(A, "Disenchant", &[sword]);
        }
        t.block(&[("Drudge Skeletons", "Hill Giant")]);
        t.activate(B, "Drudge Skeletons", &[]);
        t.resolve_all();
        t.to(Step::PostcombatMain);
        assert!(!t.lives("Drudge Skeletons"), "{gone}");
        assert!(t.in_exile("Drudge Skeletons"), "{gone}");
        assert_eq!(t.lives("Runesword"), !gone);
    }
}

/// They die together: it is sacrificed only afterwards.
#[test]
fn runesword_and_two_that_die() {
    let mut t = duel(
        (&["Runesword", "Hill Giant"], &[]),
        (&["Craw Wurm", "Ornithopter"], &[]),
    );
    let giant = t.target("Hill Giant");
    t.attack(&["Hill Giant"]);
    t.activate(A, "Runesword", &[giant]);
    t.resolve_all();
    t.block(&[("Craw Wurm", "Hill Giant")]);
    t.to(Step::PostcombatMain);
    assert!(t.in_graveyard(A, "Runesword") && t.in_graveyard(A, "Hill Giant"));
    assert!(t.in_exile("Craw Wurm"));
}

/// The cards of others are only as though they were in your own graveyard: it
/// takes something more to cast them from there.
#[test]
#[ignore = "engine: others' cards can be cast from there without flashback"]
fn shamans_trance() {
    for crucible in [false, true] {
        let field: &[&str] = if crucible { &["Crucible of Worlds"] } else { &[] };
        let mut s = setup_and(
            (field, &["Shaman's Trance"]),
            (&["Crucible of Worlds"], &[]),
            &["Lightning Bolt", "Think Twice", "Faithless Looting", "Taiga"],
        );
        s.seat(B).graveyard = ["Lightning Bolt", "Think Twice", "Taiga"].map(String::from).into();
        let mut t = s.start();
        t.cast_and_resolve(A, "Shaman's Trance", &[]);
        assert!(!says(&t, "Lightning Bolt"), "{:?}", offered(&t));
        assert_eq!(says(&t, "Taiga"), crucible, "{crucible}");
        assert!(says(&t, "Think Twice"), "{:?}", offered(&t));
        cast_from_anywhere(&mut t, "Think Twice");
        t.whatever();
        finish(&mut t, true);
        assert_eq!(t.hand_size(A), 1);
        assert!(t.in_exile("Think Twice"));
    }
}

/// Nobody else can use their own.
#[test]
fn shamans_trance_for_the_others() {
    let mut s = setup_and((&[], &["Shaman's Trance"]), (&[], &[]), &["Think Twice"]);
    s.seat(B).graveyard = vec!["Think Twice".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Shaman's Trance", &[]);
    t.give_priority(B);
    assert!(!says(&t, "Think Twice"));
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(B);
    assert!(says(&t, "Think Twice"));
}

/// All combat phases of that turn, and only of that one.
#[test]
fn false_peace() {
    let mut t = duel((&[], &["False Peace"]), (&["Grizzly Bears"], &["Relentless Assault"]));
    t.cast_and_resolve(A, "False Peace", &[Target::Player(B)]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(B);
    t.cast_and_resolve(B, "Relentless Assault", &[]);
    let attacks = |t: &Table| *t.kind() == DecisionKind::DeclareAttackers;
    t.until(|t| attacks(t) || t.game.turn() == 3);
    assert_eq!(t.game.turn(), 3);
    t.until(|t| attacks(t) && t.asked_player() == B);
    assert_eq!(t.game.turn(), 4);
}

/// Another combat of the same turn isn't one of the next turn.
#[test]
#[ignore = "card: another combat of this turn brings it back"]
fn meandering_towershell_and_another_combat() {
    let mut t = duel(
        (&["Meandering Towershell", "Grizzly Bears"], &["Relentless Assault"]),
        (&[], &[]),
    );
    t.attack(&["Meandering Towershell"]);
    t.resolve_all();
    assert!(t.in_exile("Meandering Towershell"));
    t.to(Step::PostcombatMain);
    t.cast_and_resolve(A, "Relentless Assault", &[]);
    t.attack(&["Grizzly Bears"]);
    t.resolve_all();
    assert!(t.in_exile("Meandering Towershell"));
}

/// It comes back although nothing was declared as an attacker, and then it
/// hasn't attacked.
#[test]
fn meandering_towershell_comes_back() {
    let mut t = duel((&["Meandering Towershell"], &[]), (&[], &[]));
    t.attack(&["Meandering Towershell"]);
    t.resolve_all();
    t.go_to_turn(3, Step::DeclareAttackers);
    finish(&mut t, true);
    assert!(t.lives("Meandering Towershell"));
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 15);
    assert!(t.lives("Meandering Towershell"));
}

/// Whoever attacked with it has it then.
#[test]
fn meandering_towershell_of_another_player() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Act of Treason"]),
        (&["Meandering Towershell"], &[]),
    );
    let it = t.target("Meandering Towershell");
    t.cast_and_resolve(A, "Act of Treason", &[it]);
    t.attack(&["Meandering Towershell"]);
    t.resolve_all();
    t.go_to_turn(3, Step::DeclareAttackers);
    finish(&mut t, true);
    t.to(Step::PostcombatMain);
    assert_eq!((mine(&t, A, "Meandering Towershell"), t.life(B)), (1, 15));
}

/// A land of each player has to be targeted.
#[test]
#[ignore = "card: a player can be left out"]
fn turf_war() {
    let mut t = duel((&["Grizzly Bears"], &["Turf War"]), (&["Hill Giant"], &[]));
    t.cast(A, "Turf War", &[]);
    t.resolve();
    assert_eq!(t.asked(), "choose_target");
    assert!(!t.options().contains(&Choice::Done));
    pick(&mut t, "Forest");
    assert!(!t.options().contains(&Choice::Done));
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    t.resolve_all();
    let lands = |t: &Table, p: PlayerId| {
        let all = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
        all.iter().map(|name| mine(t, p, name)).sum::<usize>()
    };
    let before = (lands(&t, A), lands(&t, B));
    t.attack(&["Grizzly Bears"]);
    t.until(|t| t.game.step() == Step::PostcombatMain);
    finish(&mut t, true);
    assert_eq!((lands(&t, A), lands(&t, B)), (before.0 + 1, before.1 - 1));
}

/// "Was exiled": it keeps them when the cards leave.
#[test]
#[ignore = "card: it asks for the cards that are still in exile"]
fn soulflayer() {
    let mut s = setup_and(
        (&["Clone"], &["Soulflayer", "Clone"]),
        (&["Oracle of Dust"], &[]),
        &["Serra Angel", "Battle Brawler", "Murder"],
    );
    s.seat(A).graveyard = ["Serra Angel", "Battle Brawler"].map(String::from).into();
    let mut t = s.start();
    let id = t.in_hand(A, "Soulflayer");
    t.submit(Choice::Cast(id));
    for name in ["Serra Angel", "Battle Brawler"] {
        let Target::Object(object) = dead(&t, A, name) else {
            panic!()
        };
        t.submit(Choice::Help {
            object,
            by: Help::Delve,
            color: None,
        });
    }
    t.submit(Choice::AutoPay);
    t.resolve_all();
    let has = |t: &Table, k: &Keyword| t.now("Soulflayer").keywords.contains(k);
    assert!(has(&t, &Keyword::Flying) && has(&t, &Keyword::Vigilance));
    assert!(!has(&t, &Keyword::FirstStrike));
    for _ in 0..2 {
        t.activate(B, "Oracle of Dust", &[]);
        t.whatever();
        finish(&mut t, true);
    }
    assert!(t.in_graveyard(A, "Serra Angel"), "{:?}", names_in(&t, A));
    assert!(has(&t, &Keyword::Flying) && has(&t, &Keyword::Vigilance));
}

/// A kind of hexproof counts as well, and a copy took nothing with it.
#[test]
#[ignore = "card: hexproof from a color is not counted"]
fn soulflayer_and_a_clone() {
    let mut s = setup_and(
        (&[], &["Soulflayer", "Clone"]),
        (&[], &["Murder", "Swords to Plowshares"]),
        &["Knight of Grace", "Wind Drake"],
    );
    s.seat(A).graveyard = ["Knight of Grace", "Wind Drake"].map(String::from).into();
    let mut t = s.start();
    t.cast_and_resolve(A, "Soulflayer", &[]);
    let original = t.on_field("Soulflayer");
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast(A, "Clone", &[]);
    answer(&mut t, &["Soulflayer"]);
    for id in t.all_on_field("Soulflayer") {
        let now = t.game.characteristics(id).unwrap();
        assert_eq!(now.keywords.contains(&Keyword::Flying), id == original);
        assert_eq!(now.keywords.contains(&Keyword::FirstStrike), id == original);
    }
    for (name, legal) in [("Murder", 1), ("Swords to Plowshares", 2)] {
        t.give_priority(B);
        let id = t.in_hand(B, name);
        t.submit(Choice::Cast(id));
        assert_eq!(
            (t.asked().as_str(), t.options().len()),
            ("choose_target", legal),
            "{name}"
        );
        t.submit(t.options().last().unwrap().clone());
        t.whatever();
    }
}

/// "Has controlled continuously since the beginning of the turn" is not about
/// haste.
#[test]
fn came_this_turn_with_haste() {
    let mut t = duel((&["Norritt", "Hill Giant"], &["Raging Goblin"]), (&[], &[]));
    t.cast_and_resolve(A, "Raging Goblin", &[]);
    let (giant, goblin) = (t.target("Hill Giant"), t.target("Raging Goblin"));
    t.submit(t.activations("Norritt")[0].clone());
    assert!(t.options().contains(&Choice::Target(giant)) && !t.options().contains(&Choice::Target(goblin)));

    let mut t = duel(
        (&["Hill Giant", "Wall of Stone"], &["Raging Goblin", "Pacifism"]),
        (&[], &["Siren's Call"]),
    );
    t.cast_and_resolve(A, "Pacifism", &[giant]);
    t.cast_and_resolve(B, "Siren's Call", &[]);
    t.to(Step::PostcombatMain);
    t.cast_and_resolve(A, "Raging Goblin", &[]);
    t.to(Step::End);
    t.resolve_all();
    assert!(t.lives("Raging Goblin") && t.lives("Wall of Stone") && !t.lives("Hill Giant"));
}

/// What replaces damage isn't prevention, and it goes on without counters.
#[test]
#[ignore = "card: the damage is prevented instead of replaced"]
fn soul_echo() {
    for field in [&["Soul Echo"][..], &["Soul Echo", "Leyline of Punishment"]] {
        let mut t = duel((&field[1..], &["Soul Echo", "Shock", "Shock"]), (&[], &[]));
        cast_x(&mut t, "Soul Echo", 3, &[]);
        t.resolve_all();
        t.go_to_turn(3, Step::Upkeep);
        answer(&mut t, &["Player 1", "Yes"]);
        for left in [1, 0] {
            t.cast_and_resolve(A, "Shock", &[Target::Player(A)]);
            assert_eq!((counters(&t, "Soul Echo", "echo"), t.life(A)), (left, 20), "{field:?}");
        }
        t.go_to_turn(5, Step::Draw);
        assert!(!t.lives("Soul Echo"));
    }
}

/// The opponent can also say no.
#[test]
fn soul_echo_and_no_life() {
    let mut t = setup((&[], &["Soul Echo", "Lava Axe", "Disenchant"]), (&[], &[]))
        .life(A, 3)
        .start();
    cast_x(&mut t, "Soul Echo", 2, &[]);
    t.resolve_all();
    t.go_to_turn(3, Step::Upkeep);
    answer(&mut t, &["Player 1", "No"]);
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Lava Axe", &[Target::Player(A)]);
    assert_eq!((t.life(A), counters(&t, "Soul Echo", "echo")), (-2, 2));
    assert!(t.game.decision().is_some());
    let echo = t.target("Soul Echo");
    t.cast(A, "Disenchant", &[echo]);
    t.pass();
    t.pass();
    assert!(t.game.decision().is_none());
}

/// Only the first of two triggers finds it.
#[test]
#[ignore = "card: the second trigger finds nothing any more"]
fn booby_trap() {
    for gone in [false, true] {
        let wurm = "Craw Wurm";
        let mut t = setup_and(
            (&[], &["Booby Trap", "Vision Skeins", "Disenchant"]),
            (&[], &[]),
            &[wurm],
        )
        .on_top(B, &[wurm, wurm])
        .start();
        t.cast(A, "Booby Trap", &[]);
        answer(&mut t, &[wurm]);
        t.cast(A, "Vision Skeins", &[]);
        t.resolve();
        t.submit(t.options()[0].clone());
        assert_eq!((t.game.stack().len(), t.hand_size(B)), (2, 2));
        let trap = t.target("Booby Trap");
        if gone {
            t.cast_and_resolve(A, "Disenchant", &[trap]);
        }
        t.resolve_all();
        assert_eq!((t.life(B), t.lives("Booby Trap")), (if gone { 20 } else { 10 }, false));
    }
}

/// The card that died can be the one that comes back, and so can the Evangel.
#[test]
fn dawn_evangel() {
    let mut t = duel(
        (&["Dawn Evangel", "Grizzly Bears"], &["Holy Strength", "Murder"]),
        (&[], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Holy Strength", &[bears]);
    t.cast(A, "Murder", &[bears]);
    t.resolve();
    answer(&mut t, &["Grizzly Bears"]);
    assert!(t.holds(A, "Grizzly Bears"));

    let mut t = duel(
        (&["Dawn Evangel", "Grizzly Bears"], &["Holy Strength", "Wrath of God"]),
        (&[], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Holy Strength", &[bears]);
    t.cast(A, "Wrath of God", &[]);
    t.resolve();
    answer(&mut t, &["Grizzly Bears"]);
    assert!(t.holds(A, "Grizzly Bears"));
}

/// The power that they last had; all of it is exiled.
#[test]
fn sword_of_the_ages() {
    let mut t = duel(
        (
            &["Sword of the Ages", "Craw Wurm", "Grizzly Bears", "Ornithopter"],
            &["Giant Growth"],
        ),
        (&[], &[]),
    );
    t.go_to_turn(3, Step::Upkeep);
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Giant Growth", &[wurm]);
    let c = t.activations("Sword of the Ages")[0].clone();
    t.submit(c);
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => Choice::Target(Target::Player(B)),
            "choose_x" => Choice::Number(2),
            "pay_mana" => Choice::AutoPay,
            _ if says(&t, "Craw Wurm") => named(&t, "Craw Wurm"),
            _ if says(&t, "Grizzly Bears") => named(&t, "Grizzly Bears"),
            _ => Choice::Done,
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!((t.life(B), t.lives("Ornithopter")), (20 - 11, true));
    for name in ["Sword of the Ages", "Craw Wurm", "Grizzly Bears"] {
        assert!(t.in_exile(name), "{name}");
    }
}

/// X is the mana value of the card, also for the mana value of the spell.
#[test]
fn nourishing_shoal() {
    let mut t = duel(
        (&[], &["Nourishing Shoal", "Craw Wurm", "Hill Giant", "Autochthon Wurm"]),
        (&[], &[]),
    );
    t.cast_by(A, "Nourishing Shoal", "other cost");
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_x" => Choice::Number(6),
            "pay_mana" => Choice::AutoPay,
            _ => named(&t, "Craw Wurm"),
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!((t.life(A), t.in_exile("Craw Wurm")), (26, true));
}

/// It counts all the damage to them and to their creatures together.
#[test]
fn shining_shoal() {
    for gone in [false, true] {
        let mut t = duel(
            (&["Craw Wurm"], &["Shining Shoal", "Murder"]),
            (&["Serra Angel"], &["Flamebreak"]),
        );
        let angel = t.target("Serra Angel");
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(B, "Flamebreak", &[]);
        t.give_priority(A);
        let id = t.in_hand(A, "Shining Shoal");
        t.submit(Choice::Cast(id));
        while !t.has_priority() {
            let c = match t.asked().as_str() {
                "choose_x" => Choice::Number(4),
                "choose_target" => Choice::Target(angel),
                "pay_mana" => Choice::AutoPay,
                _ => t.options()[0].clone(),
            };
            t.submit(c);
        }
        t.resolve();
        pick(&mut t, "Flamebreak");
        if gone {
            t.cast(A, "Murder", &[angel]);
            t.resolve();
        }
        t.resolve();
        for _ in 0..20 {
            if t.has_priority() {
                break;
            }
            t.submit(t.options()[0].clone());
        }
        let wounds = t.object("Craw Wurm").damage;
        let (left, hit) = (20 - t.life(A) + wounds as i32, t.lives("Serra Angel"));
        assert_eq!((left, hit), if gone { (6, false) } else { (2, false) }, "{gone}");
        assert_eq!(t.life(B), 17);
    }
}

/// The land can pay for the card, and has the ability until then.
#[test]
#[ignore = "card: the land has the ability only after the card is cast"]
fn sparas_adjudicators() {
    let field = [
        "Swamp", "Swamp", "Mountain", "Forest", "Plains", "Swamp", "Swamp", "Island",
    ];
    let mut s = setup((&[], &["Spara's Adjudicators"]), (&["Grizzly Bears"], &[])).field(A, &field);
    s.seat(B).battlefield = vec!["Grizzly Bears".into()];
    let mut t = s.start();
    let land = t.on_field("Mountain");
    let id = t.in_hand(A, "Spara's Adjudicators");
    pick(&mut t, "Tap Swamp");
    pick(&mut t, "Tap Swamp");
    let way = t.activations_of(id)[0].clone();
    t.submit(way);
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => Choice::Target(Target::Object(land)),
            _ => Choice::AutoPay,
        };
        t.submit(c);
    }
    t.resolve_all();
    assert!(open(&t, "Spara's Adjudicators"));
    cast_from_anywhere(&mut t, "Spara's Adjudicators");
    t.submit(Choice::AutoPay);
    assert_eq!(t.now("Mountain").abilities.len(), 1);
    finish(&mut t, true);
    assert!(t.lives("Spara's Adjudicators"));
}

/// Once for each two of that color.
#[test]
fn clay_champion() {
    let field = [
        "Forest",
        "Forest",
        "Forest",
        "Plains",
        "Plains",
        "Plains",
        "Plains",
        "Grizzly Bears",
        "Hill Giant",
    ];
    let mut t = setup_and((&[], &["Clay Champion"]), (&[], &[]), &["Grizzly Bears", "Hill Giant"])
        .field(A, &field)
        .start();
    let (bears, giant) = (t.target("Grizzly Bears"), t.target("Hill Giant"));
    cast_x(&mut t, "Clay Champion", 3, &[]);
    t.resolve();
    t.submit(Choice::Target(bears));
    t.submit(Choice::Target(giant));
    finish(&mut t, true);
    assert_eq!(t.pt("Clay Champion"), (5, 5));
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Hill Giant")), ((4, 4), (5, 5)));
}

/// Only black mana for X is for life, and not more than there was to lose.
#[test]
fn soul_burn() {
    let red = ["Swamp", "Forest", "Forest", "Mountain", "Mountain"];
    let black = ["Swamp", "Forest", "Forest", "Swamp", "Swamp"];
    for (lands, victim, life) in [
        (red, "", 20),
        (black, "", 22),
        (black, "Raging Goblin", 21),
        (black, "Hill Giant", 22),
    ] {
        let mut s = setup((&[], &["Soul Burn"]), (&["Raging Goblin", "Hill Giant"], &[]));
        s = s.field(A, &lands);
        let mut t = s.start();
        let to = if victim.is_empty() {
            Target::Player(B)
        } else {
            t.target(victim)
        };
        cast_x(&mut t, "Soul Burn", 2, &[to]);
        t.resolve_all();
        assert_eq!(t.life(A), life, "{lands:?} {victim}");
    }
}

/// A card that can't come back can't be chosen.
#[test]
#[ignore = "card: an Aura that cannot come back can be chosen"]
fn dimensional_breach() {
    let mut t = duel(
        (&["Ornithopter"], &["Pacifism", "Dimensional Breach"]),
        (&["Hill Giant"], &[]),
    );
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Pacifism", &[giant]);
    t.to(Step::PostcombatMain);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Dimensional Breach", &[]);
    assert!(t.game.battlefield().is_empty());
    t.until(|t| t.game.turn() == 4 && !t.has_priority());
    assert_eq!(
        (t.asked_player(), says(&t, "Hill Giant"), says(&t, "Pacifism")),
        (B, true, false)
    );
    pick(&mut t, "Forest");
    t.go_to_turn(5, Step::Upkeep);
    t.until(|t| !t.has_priority());
    assert_eq!(t.asked_player(), A);
    assert!(says(&t, "Ornithopter") && !says(&t, "Pacifism"), "{:?}", offered(&t));
    pick(&mut t, "Ornithopter");
    assert_eq!(t.game.battlefield().len(), 2);
}

/// What was exiled comes back to hands only after the others have entered.
#[test]
fn worlds_within_worlds() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Worlds Within Worlds", "Craw Wurm"]),
        (&["Hill Giant"], &["Serra Angel"]),
    );
    t.cast(A, "Worlds Within Worlds", &[]);
    answer(&mut t, &["Craw Wurm", "Serra Angel"]);
    assert_eq!((mine(&t, A, "Craw Wurm"), mine(&t, B, "Serra Angel")), (1, 1));
    assert!(t.holds(A, "Grizzly Bears") && t.holds(B, "Hill Giant"));
    assert!(t.in_exile("Worlds Within Worlds"));
}

/// One cast with flashback is exiled instead.
#[test]
fn sudden_setback() {
    for flashback in [false, true] {
        let mut s = setup_and((&[], &["Sudden Setback"]), (&[], &["Craw Wurm"]), &["Think Twice"]);
        s.seat(B).graveyard = vec!["Think Twice".into()];
        let mut t = s.start();
        t.go_to_turn(2, Step::PrecombatMain);
        t.give_priority(B);
        let name = if flashback { "Think Twice" } else { "Craw Wurm" };
        let size = t.hand_size(B);
        cast_from_anywhere(&mut t, name);
        t.whatever();
        let spell = Target::Object(t.game.stack()[0].id);
        t.cast(A, "Sudden Setback", &[spell]);
        t.resolve();
        assert_eq!(t.asked_player(), B);
        t.whatever();
        t.resolve_all();
        assert_eq!(t.hand_size(B), size - usize::from(!flashback));
        assert_eq!((t.in_exile(name), t.lives(name)), (flashback, false));
    }
}

/// It returns the creatures of both at the second upkeep.
#[test]
fn all_hallows_eve() {
    let mut s = setup_and(
        (&[], &["All Hallow's Eve"]),
        (&[], &[]),
        &["Craw Wurm", "Hill Giant", "Shock"],
    );
    s.seat(A).graveyard = ["Craw Wurm", "Shock"].map(String::from).into();
    s.seat(B).graveyard = vec!["Hill Giant".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "All Hallow's Eve", &[]);
    assert!(t.in_exile("All Hallow's Eve"));
    t.go_to_turn(3, Step::Draw);
    assert!(t.in_exile("All Hallow's Eve") && !t.lives("Craw Wurm"));
    t.go_to_turn(5, Step::Draw);
    assert_eq!((mine(&t, A, "Craw Wurm"), mine(&t, B, "Hill Giant")), (1, 1));
    assert!(t.in_graveyard(A, "All Hallow's Eve") && t.in_graveyard(A, "Shock"));
    t.go_to_turn(7, Step::Draw);
    assert!(t.in_graveyard(A, "All Hallow's Eve"));
}

/// Without cards in the pile a draw becomes nothing.
#[test]
fn mangaras_tome() {
    let mut t = setup((&[], &["Mangara's Tome", "Divination"]), (&[], &[]))
        .library_size(A, 6)
        .start();
    t.cast(A, "Mangara's Tome", &[]);
    finish(&mut t, true);
    let left = |t: &Table| (t.game.exile().len(), t.game.player(A).library.len(), t.hand_size(A));
    assert_eq!(left(&t), (5, 1, 1));
    t.go_to_turn(3, Step::Upkeep);
    for _ in 0..7 {
        t.activate(A, "Mangara's Tome", &[]);
        t.resolve_all();
    }
    t.to(Step::PrecombatMain);
    assert_eq!(left(&t), (4, 1, 2));
    t.cast_and_resolve(A, "Divination", &[]);
    assert_eq!(left(&t), (2, 1, 3));
}

/// Its controller draws for each time, also once it is gone.
#[test]
fn soul_ransom() {
    let mut t = duel(
        (&[], &["Soul Ransom"]),
        (&["Hill Giant"], &["Shock", "Shock", "Shock", "Shock"]),
    );
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Soul Ransom", &[giant]);
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
    assert_eq!(t.activations("Soul Ransom").len(), 0);
    for _ in 0..2 {
        t.give_priority(B);
        t.activate(B, "Soul Ransom", &[]);
        if !t.has_priority() {
            t.whatever();
        }
    }
    t.resolve_all();
    assert_eq!((t.hand_size(A), t.hand_size(B)), (4, 0));
    assert_eq!((mine(&t, B, "Hill Giant"), t.lives("Soul Ransom")), (1, false));
}

/// What a creature exploits isn't a token, and it can be itself.
#[test]
fn skull_skaab() {
    for name in ["Grizzly Bears", "Skull Skaab", "Goblin"] {
        let mut t = duel((&["Grizzly Bears"], &["Skull Skaab", "Dragon Fodder"]), (&[], &[]));
        t.cast_and_resolve(A, "Dragon Fodder", &[]);
        t.cast(A, "Skull Skaab", &[]);
        answer(&mut t, &["Yes", name]);
        assert_eq!(t.all_on_field("Zombie").len(), usize::from(name != "Goblin"), "{name}");
        assert_eq!(t.all_on_field("Goblin").len(), 2 - usize::from(name == "Goblin"));
    }
}

/// Two that were put there fight before anything else happens.
#[test]
fn guild_feud() {
    for both in [false, true] {
        let mut s = setup_and(
            (&["Guild Feud"], &[]),
            (&[], &[]),
            &["Craw Wurm", "Hill Giant", "Mulldrifter", "Shock"],
        );
        s = s.on_top(A, &["Shock", "Craw Wurm", "Shock"]);
        let top: &[&str] = if both {
            &["Mulldrifter", "Shock", "Hill Giant"]
        } else {
            &["Shock", "Shock", "Shock"]
        };
        let mut t = s.on_top(B, top).start();
        t.go_to_turn(2, Step::Upkeep);
        t.go_to_turn(3, Step::Upkeep);
        answer(&mut t, &["Player 1", "Mulldrifter", "Craw Wurm"]);
        assert!(t.lives("Craw Wurm"));
        assert!(!t.lives("Mulldrifter"));
    }
}

/// At the end of your own turn, and exiled if they leave before that.
#[test]
fn storm_herald() {
    for killed in [false, true] {
        let mut s = setup_and(
            (&["Vedalken Orrery", "Grizzly Bears"], &["Storm Herald", "Disenchant"]),
            (&["Hill Giant"], &[]),
            &["Holy Strength", "Pacifism", "Wild Growth"],
        );
        s.seat(A).graveyard = ["Holy Strength", "Pacifism", "Wild Growth"].map(String::from).into();
        let mut t = s.start();
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(A, "Storm Herald", &[]);
        t.resolve();
        t.resolve();
        let mut wild = false;
        for _ in 0..12 {
            if t.has_priority() {
                break;
            }
            wild |= says(&t, "Wild Growth") || says(&t, "Hill Giant");
            let c = ["Holy Strength", "Pacifism", "Grizzly Bears"]
                .iter()
                .find(|x| says(&t, x));
            match c {
                Some(x) => pick(&mut t, x),
                None => t.submit(Choice::Done),
            }
        }
        assert!(!wild && t.lives("Holy Strength") && t.lives("Pacifism"));
        assert!(t.in_graveyard(A, "Wild Growth"));
        if killed {
            let it = t.target("Holy Strength");
            t.cast_and_resolve(A, "Disenchant", &[it]);
            assert!(t.in_exile("Holy Strength"));
        }
        t.go_to_turn(3, Step::Upkeep);
        assert!(t.lives("Pacifism"));
        t.to(Step::End);
        t.resolve_all();
        assert!(t.in_exile("Holy Strength") && t.in_exile("Pacifism"));
    }
}

/// The colors that it last had on the battlefield.
#[test]
fn evolving_door() {
    let mut t = setup_and(
        (&["Evolving Door", "Watchwolf"], &["Cerulean Wisps"]),
        (&[], &[]),
        &["Woolly Thoctar", "Grizzly Bears", "Coiling Oracle"],
    )
    .on_top(A, &["Woolly Thoctar", "Grizzly Bears", "Watchwolf", "Coiling Oracle"])
    .start();
    let wolf = t.target("Watchwolf");
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Cerulean Wisps", &[wolf]);
    t.activate(A, "Evolving Door", &[]);
    t.whatever();
    t.resolve();
    assert!(says(&t, "Coiling Oracle"));
    assert!(!says(&t, "Woolly Thoctar") && !says(&t, "Grizzly Bears"));
    pick(&mut t, "Coiling Oracle");
    answer(&mut t, &["Yes", "Cast", "Coiling Oracle"]);
    assert!(t.lives("Coiling Oracle"));
}

/// They enter together and see each other.
#[test]
#[ignore = "card: they enter one after the other"]
fn doubling_chant() {
    let mut t = setup(
        (&["Grizzly Bears", "Soul Warden"], &["Doubling Chant"]),
        (&["Hill Giant"], &[]),
    )
    .on_top(A, &["Soul Warden", "Grizzly Bears", "Hill Giant", "Soul Warden"])
    .start();
    t.cast(A, "Doubling Chant", &[]);
    answer(&mut t, &["Grizzly Bears", "Soul Warden"]);
    assert_eq!(
        (
            t.all_on_field("Soul Warden").len(),
            t.all_on_field("Grizzly Bears").len()
        ),
        (2, 2)
    );
    assert_eq!((t.life(A), t.all_on_field("Hill Giant").len()), (23, 1));
}

fn kicked_pet(discarded: &str, copied: bool) -> Table {
    let mut t = duel((&[], &["Dralnu's Pet", discarded, "Double Major"]), (&[], &[]));
    let id = t.in_hand(A, "Dralnu's Pet");
    t.submit(Choice::Cast(id));
    t.yes();
    while !t.has_priority() {
        let auto = t.asked() == "pay_mana";
        t.submit(if auto { Choice::AutoPay } else { t.options()[0].clone() });
    }
    if copied {
        let spell = Target::Object(t.game.stack()[0].id);
        t.cast(A, "Double Major", &[spell]);
    }
    t.resolve_all();
    t
}

/// It is a flying creature from the start, with counters for what was discarded.
#[test]
#[ignore = "engine: a kicked one is a 2/2 without counters"]
fn dralnus_pet() {
    for (name, x) in [("Craw Wurm", 6), ("Ornithopter", 0)] {
        let t = kicked_pet(name, false);
        assert_eq!(t.pt("Dralnu's Pet"), (2 + x, 2 + x), "{name}");
        assert!(t.now("Dralnu's Pet").keywords.contains(&Keyword::Flying));
    }
}

/// The copy of a kicked spell is kicked, and the same card was discarded for it
/// (rule 707.10).
#[test]
#[ignore = "engine: a kicked one is a 2/2 without counters"]
fn dralnus_pet_twice() {
    let t = kicked_pet("Craw Wurm", true);
    let all = t.all_on_field("Dralnu's Pet");
    assert_eq!(all.len(), 2);
    for id in all {
        let now = t.game.characteristics(id).unwrap();
        assert_eq!((now.power, now.toughness), (Some(8), Some(8)));
        assert!(now.keywords.contains(&Keyword::Flying));
    }
}

/// With one of the two gone nothing happens to the Auras.
#[test]
#[ignore = "engine: its second target never fits"]
fn gauntlets_of_chaos() {
    for gone in [false, true] {
        let mut t = duel(
            (&["Gauntlets of Chaos", "Grizzly Bears"], &["Holy Strength", "Pacifism"]),
            (&["Hill Giant"], &["Murder"]),
        );
        let (bears, giant) = (t.target("Grizzly Bears"), t.target("Hill Giant"));
        t.cast_and_resolve(A, "Holy Strength", &[bears]);
        t.cast_and_resolve(A, "Pacifism", &[giant]);
        t.activate(A, "Gauntlets of Chaos", &[bears, giant]);
        if gone {
            t.cast(B, "Murder", &[bears]);
            t.resolve();
        }
        t.resolve_all();
        assert_eq!(t.lives("Pacifism"), gone);
        assert!(!t.lives("Holy Strength"));
        assert_eq!(mine(&t, if gone { B } else { A }, "Hill Giant"), 1);
        assert_eq!(mine(&t, B, "Grizzly Bears"), usize::from(!gone));
    }
}

/// With a single card the opponent says who gets it.
#[test]
fn dubious_challenge() {
    for (cards, taken) in [
        (&["Craw Wurm", "Hill Giant"][..], "Craw Wurm"),
        (&["Craw Wurm", "Hill Giant"], ""),
        (&["Craw Wurm"], "Craw Wurm"),
        (&["Craw Wurm"], ""),
    ] {
        let mut t = setup_and((&[], &["Dubious Challenge"]), (&[], &[]), &["Craw Wurm", "Hill Giant"])
            .on_top(A, cards)
            .start();
        t.cast(A, "Dubious Challenge", &[Target::Player(B)]);
        t.resolve();
        while t.options() == [Choice::Done] {
            t.submit(Choice::Done);
        }
        for name in cards {
            pick(&mut t, name);
        }
        for _ in 0..3 {
            if t.has_priority() {
                break;
            }
            match t.asked_player() == B && !taken.is_empty() && says(&t, taken) {
                true => pick(&mut t, taken),
                false => t.submit(Choice::Done),
            }
        }
        for name in cards {
            assert_eq!(
                mine(&t, if *name == taken { B } else { A }, name),
                1,
                "{cards:?} {taken}"
            );
        }
        assert_eq!(t.game.player(A).library.len(), 10);
    }
}

/// As many as it put there are taken away at the next end step.
#[test]
fn shambling_swarm() {
    let mut t = duel(
        (&["Shambling Swarm"], &["Murder"]),
        (&["Craw Wurm", "Giant Spider"], &[]),
    );
    let (swarm, wurm, spider) = (
        t.target("Shambling Swarm"),
        t.target("Craw Wurm"),
        t.target("Giant Spider"),
    );
    t.cast(A, "Murder", &[swarm]);
    t.resolve();
    t.submit(Choice::Target(wurm));
    t.submit(Choice::Target(spider));
    for _ in 0..4 {
        if t.has_priority() {
            break;
        }
        let c = if t.options().contains(&Choice::Done) {
            Choice::Done
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    t.resolve_all();
    let all = |t: &Table| counters(t, "Craw Wurm", "-1/-1") + counters(t, "Giant Spider", "-1/-1");
    assert_eq!(all(&t), 3);
    t.to(Step::End);
    t.resolve_all();
    assert_eq!(all(&t), 0);
}

/// The controller of the creature chooses, and has it from then on.
#[test]
fn traveling_plague() {
    let mut t = duel(
        (&["Craw Wurm", "Giant Spider"], &["Traveling Plague", "Giant Growth"]),
        (&["Grizzly Bears"], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Traveling Plague", &[bears]);
    t.go_to_turn(2, Step::Draw);
    assert_eq!(t.pt("Grizzly Bears"), (1, 1));
    t.until(|t| !t.has_priority() && says(t, "Craw Wurm"));
    assert_eq!((t.game.turn(), t.asked_player()), (3, B));
    pick(&mut t, "Craw Wurm");
    assert_eq!(
        (
            mine(&t, B, "Traveling Plague"),
            counters(&t, "Traveling Plague", "plague")
        ),
        (1, 0)
    );
    assert_eq!(t.pt("Craw Wurm"), (6, 4));
}

/// X is a number that is there, and no other.
#[test]
fn spoils_of_war() {
    let mut s = setup_and(
        (&["Grizzly Bears", "Hill Giant"], &["Spoils of War"]),
        (&[], &[]),
        &["Craw Wurm", "Shock", "Ornithopter", "Bonesplitter"],
    );
    s.seat(B).graveyard = ["Craw Wurm", "Shock", "Ornithopter", "Bonesplitter"]
        .map(String::from)
        .into();
    let mut t = s.start();
    let (bears, giant) = (t.target("Grizzly Bears"), t.target("Hill Giant"));
    let id = t.in_hand(A, "Spoils of War");
    t.submit(Choice::Cast(id));
    let mut targets = vec![giant, bears];
    for _ in 0..12 {
        if t.has_priority() {
            break;
        }
        let c = match t.asked().as_str() {
            "choose_target" => targets.pop().map_or(Choice::Done, Choice::Target),
            "pay_mana" => Choice::AutoPay,
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    t.resolve_all();
    let all = counters(&t, "Grizzly Bears", "+1/+1") + counters(&t, "Hill Giant", "+1/+1");
    assert_eq!(all, 3);
}

/// Once, and only this turn.
#[test]
fn pyramids() {
    let mut t = duel((&["Pyramids"], &["Stone Rain", "Stone Rain"]), (&[], &[]));
    let land = Target::Object(*t.all_on_field("Forest").last().unwrap());
    let way = |t: &mut Table| {
        let c = t.activations("Pyramids")[0].clone();
        t.submit(c);
        for _ in 0..4 {
            if t.has_priority() {
                break;
            }
            let c = match t.asked().as_str() {
                "choose_target" => Choice::Target(land),
                "pay_mana" => Choice::AutoPay,
                _ => t.options().last().unwrap().clone(),
            };
            t.submit(c);
        }
        t.resolve_all();
    };
    way(&mut t);
    let Target::Object(id) = land else { panic!() };
    for there in [true, false] {
        t.cast_and_resolve(A, "Stone Rain", &[land]);
        assert_eq!(t.game.battlefield().contains(&id), there);
        assert!(!there || !t.game.object(id).unwrap().tapped);
    }
}

/// Only as long as it stays tapped and under your control.
#[test]
fn seasinger() {
    let mut t = duel((&["Seasinger"], &["Shock"]), (&["Hill Giant"], &[]));
    let (giant, singer) = (t.target("Hill Giant"), t.target("Seasinger"));
    t.activate(A, "Seasinger", &[giant]);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
    t.cast_and_resolve(A, "Shock", &[singer]);
    assert_eq!(mine(&t, B, "Hill Giant"), 1);
}

/// All at once in each upkeep, and nothing untaps by itself.
#[test]
fn sands_of_time() {
    let mut t = duel(
        (&["Sands of Time", "Grizzly Bears", "Hill Giant"], &[]),
        (&["Craw Wurm"], &[]),
    );
    t.attack(&["Grizzly Bears"]);
    t.go_to_turn(2, Step::Draw);
    assert!(t.object("Craw Wurm").tapped && t.object("Grizzly Bears").tapped);
    t.go_to_turn(3, Step::Draw);
    assert!(!t.object("Grizzly Bears").tapped && t.object("Hill Giant").tapped);
    assert!(t.object("Sands of Time").tapped);
    t.go_to_turn(4, Step::Draw);
    assert!(!t.object("Craw Wurm").tapped);
}

/// What the second target can be depends on the first one.
#[test]
#[ignore = "engine: its second target never fits"]
fn glyph_of_delusion() {
    let mut t = duel(
        (&["Wall of Stone"], &["Glyph of Delusion"]),
        (&["Hill Giant", "Craw Wurm"], &[]),
    );
    t.go_to_turn(2, Step::BeginCombat);
    t.attack_what(Target::Player(A), &["Hill Giant", "Craw Wurm"]);
    t.block(&[("Wall of Stone", "Craw Wurm")]);
    let (wall, wurm) = (t.target("Wall of Stone"), t.target("Craw Wurm"));
    t.cast_and_resolve(A, "Glyph of Delusion", &[wall, wurm]);
    assert_eq!(counters(&t, "Craw Wurm", "glyph"), 6);
}
