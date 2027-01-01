//! The newest cards together with older rules, above all where a ruling says
//! what happens.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Every option's text, to find the one that is meant.
fn option(t: &Table, text: &str) -> Choice {
    let all: Vec<String> = t.options().iter().map(|c| t.game.describe(c)).collect();
    let at = all.iter().position(|o| o.contains(text));
    t.options()[at.unwrap_or_else(|| panic!("{text}: {} {all:?}", t.asked()))].clone()
}
fn pick(t: &mut Table, text: &str) {
    let one = option(t, text);
    t.submit(one);
}

/// Nothing to choose if all the cards are lands.
#[test]
fn null_summoner() {
    let mut t = duel((&[], &["Null Summoner"]), (&[], &["Forest", "Island"]));
    t.cast(A, "Null Summoner", &[]);
    finish(&mut t, true);
    assert_eq!((t.hand_size(B), t.game.exile().len()), (2, 0));
}

/// Gone at the cleanup only if it was its own permission that let it be cast at
/// a time when a sorcery could not have been.
#[test]
#[ignore = "card: it is sacrificed although something else let it be cast"]
fn necromancy_at_other_times() {
    let cases = [
        ("plainly", "", true),
        ("at the time of a sorcery", "flash", true),
        ("with a spell waiting", "flash", false),
        ("in their turn", "flash", false),
        ("in their turn with the Orrery", "", true),
        ("in their turn with the Orrery", "flash", false),
    ];
    for (how, by, stays) in cases {
        let field: &[&str] = if how.contains("Orrery") {
            &["Vedalken Orrery"]
        } else {
            &[]
        };
        let mut s = setup_and((field, &["Necromancy", "Shock"]), (&[], &[]), &["Craw Wurm"]);
        s.seat(B).graveyard = vec!["Craw Wurm".into()];
        let mut t = s.library_size(A, 20).library_size(B, 20).start();
        if how.contains("their turn") {
            t.go_to_turn(2, Step::PrecombatMain);
        }
        if how.contains("waiting") {
            t.give_priority(A);
            t.cast(A, "Shock", &[Target::Player(B)]);
        }
        t.give_priority(A);
        t.cast_by(A, "Necromancy", by);
        finish(&mut t, true);
        assert!(t.lives("Craw Wurm"), "{how} {by}");
        let turn = t.game.turn();
        t.go_to_turn(turn + 1, Step::Upkeep);
        assert_eq!(t.lives("Necromancy"), stays, "{how} {by}");
        assert_eq!(t.lives("Craw Wurm"), stays, "{how} {by}");
    }
}

/// Rule 104.4b: a loop that somebody can end goes on as long as they like. Each
/// time the Dragon goes, Animate Dead comes back and can choose another card.
#[test]
fn worldgorger_dragon() {
    let mut s = setup_and(
        (&["Grizzly Bears"], &["Animate Dead"]),
        (&[], &[]),
        &["Craw Wurm", "Worldgorger Dragon"],
    );
    s.seat(A).graveyard = vec!["Worldgorger Dragon".into()];
    s.seat(B).graveyard = vec!["Craw Wurm".into()];
    let mut t = s.start();
    let dragon = dead(&t, A, "Worldgorger Dragon");
    t.cast(A, "Animate Dead", &[dragon]);
    let mut rounds = 0;
    while !(t.has_priority() && t.game.stack().is_empty()) {
        if t.has_priority() {
            t.pass();
        } else if t.options().iter().any(|c| t.game.describe(c).contains("Craw Wurm")) {
            rounds += 1;
            pick(&mut t, if rounds < 4 { "Worldgorger" } else { "Craw Wurm" });
        } else {
            let first = t.options()[0].clone();
            t.submit(first);
        }
    }
    assert_eq!(rounds, 4);
    assert!(t.lives("Craw Wurm") && t.lives("Animate Dead") && t.lives("Grizzly Bears"));
    assert!(t.in_graveyard(A, "Worldgorger Dragon"));
    assert_eq!((t.pt("Craw Wurm"), mine(&t, A, "Forest")), ((5, 4), 8));
}

/// Two of them, each with a creature of its own.
#[test]
fn two_animate_deads() {
    let mut s = setup_and(
        (&[], &["Animate Dead", "Animate Dead"]),
        (&[], &["Disenchant"]),
        &["Craw Wurm", "Grizzly Bears"],
    );
    s.seat(A).graveyard = vec!["Craw Wurm".into(), "Grizzly Bears".into()];
    let mut t = s.start();
    for name in ["Craw Wurm", "Grizzly Bears"] {
        let one = dead(&t, A, name);
        t.cast(A, "Animate Dead", &[one]);
        finish(&mut t, true);
    }
    assert_eq!((t.pt("Craw Wurm"), t.pt("Grizzly Bears")), ((5, 4), (1, 2)));
    let first = t.all_on_field("Animate Dead")[0];
    t.cast(B, "Disenchant", &[Target::Object(first)]);
    finish(&mut t, true);
    assert!(!t.lives("Craw Wurm") && t.lives("Grizzly Bears"));
}

/// Only its controller's own graveyard counts, and any card in exile.
#[test]
#[ignore = "card: cards in an opponent's graveyard cost less, too"]
fn doc_aurlock() {
    let mut s = setup_and(
        (&["Doc Aurlock, Grizzled Genius", "Tinybones, the Pickpocket"], &[]),
        (&[], &[]),
        &["Think Twice", "Hill Giant"],
    );
    s.seat(A).graveyard = vec!["Think Twice".into()];
    s.seat(B).graveyard = vec!["Hill Giant".into()];
    let mut t = s.library_size(A, 20).start();
    let untapped = |t: &Table| {
        let lands = BASICS.iter().flat_map(|b| t.all_on_field(b));
        lands
            .filter(|l| t.game.controller(*l) == Some(A) && !t.game.object(*l).unwrap().tapped)
            .count()
    };
    t.cast_by(A, "Think Twice", "flashback");
    t.resolve_all();
    assert_eq!(untapped(&t), 39);
    t.attack(&["Tinybones, the Pickpocket"]);
    finish_combat(&mut t);
    assert!(t.lives("Hill Giant"));
    assert_eq!(untapped(&t), 35);
}
fn finish_combat(t: &mut Table) {
    t.to(Step::CombatDamage);
    finish(t, true);
}

/// "Counters can't be put on that creature" stays true if it loses all its
/// abilities, and ends when Suncleanser leaves.
#[test]
#[ignore = "card: it needs a rule for the creature, which now is an ability that it can lose"]
fn suncleanser_and_lost_abilities() {
    let mut t = duel(
        (&["Hill Giant"], &["Battlegrowth", "Battlegrowth"]),
        (&[], &["Suncleanser", "Unable to Scream", "Murder"]),
    );
    let giant = t.target("Hill Giant");
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Suncleanser", &[]);
    answer_all(&mut t, &["remove all counters", "Hill Giant"]);
    t.cast_and_resolve(B, "Unable to Scream", &[giant]);
    t.cast_and_resolve(A, "Battlegrowth", &[giant]);
    assert_eq!(counters(&t, "Hill Giant", "+1/+1"), 0);
    let cleanser = t.target("Suncleanser");
    t.cast_and_resolve(B, "Murder", &[cleanser]);
    t.cast_and_resolve(A, "Battlegrowth", &[giant]);
    assert_eq!(counters(&t, "Hill Giant", "+1/+1"), 1);
}
/// Resolves everything, with these answers where they are offered.
fn answer_all(t: &mut Table, texts: &[&str]) {
    for _ in 0..300 {
        if t.has_priority() && t.game.stack().is_empty() {
            return;
        }
        let of = |c: &&Choice| texts.iter().any(|x| t.game.describe(c).contains(x));
        let c = match t.options().iter().find(of) {
            _ if t.has_priority() => Choice::Pass,
            Some(c) => c.clone(),
            None if t.options().contains(&Choice::Done) => Choice::Done,
            None => t.options()[0].clone(),
        };
        t.submit(c);
    }
    panic!("no end: {:?}", t.kind());
}

/// If it is gone before its ability resolves, nothing is kept from getting
/// counters, but those that are there are still removed.
#[test]
fn suncleanser_in_response() {
    let mut t = duel(
        (&["Hill Giant"], &["Battlegrowth", "Battlegrowth"]),
        (&[], &["Suncleanser", "Murder"]),
    );
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Battlegrowth", &[giant]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Suncleanser", &[]);
    while !(t.has_priority() && t.lives("Suncleanser")) {
        let c = match t.has_priority() {
            true => Choice::Pass,
            false => t
                .options()
                .iter()
                .find(|c| t.game.describe(c).contains("Hill Giant"))
                .unwrap_or(&t.options()[0])
                .clone(),
        };
        t.submit(c);
    }
    let cleanser = t.target("Suncleanser");
    t.cast(B, "Murder", &[cleanser]);
    t.resolve_all();
    assert_eq!(counters(&t, "Hill Giant", "+1/+1"), 0);
    t.cast_and_resolve(A, "Battlegrowth", &[giant]);
    assert_eq!(counters(&t, "Hill Giant", "+1/+1"), 1);
}

/// Without counters Dark Depths is a 20/20 at once, a cost that puts counters
/// can't be paid, and a Saga never gets to its first chapter. A suspended card
/// is not on the battlefield, so it still gets its time counters.
#[test]
fn solemnity_and_lands() {
    let mut t = setup(
        (
            &["Solemnity", "Devoted Druid"],
            &["Dark Depths", "History of Benalia", "Rift Bolt"],
        ),
        (&[], &[]),
    )
    .library_size(A, 20)
    .library_size(B, 20)
    .start();
    assert!(t.activations("Devoted Druid").is_empty());
    let depths = t.in_hand(A, "Dark Depths");
    t.submit(Choice::PlayLand(depths));
    finish(&mut t, true);
    assert!(t.lives("Marit Lage") && t.in_graveyard(A, "Dark Depths"));
    t.cast_and_resolve(A, "History of Benalia", &[]);
    assert!(t.has_priority() && t.game.stack().is_empty());
    assert_eq!(counters(&t, "History of Benalia", "lore"), 0);
    let bolt = t.in_hand(A, "Rift Bolt");
    let suspend = |c: &&Choice| matches!(c, Choice::Special { object, .. } if *object == bolt);
    let one = t.options().iter().find(suspend).unwrap().clone();
    t.submit(one);
    t.whatever();
    assert!(t.in_exile("Rift Bolt"));
    t.go_to_turn(3, Step::Upkeep);
    t.until(|t| t.options().contains(&at(B)));
    t.submit(at(B));
    finish(&mut t, true);
    assert_eq!(t.life(B), 17);
    t.to(Step::PrecombatMain);
    assert!(t.lives("History of Benalia") && t.all_on_field("Knight").is_empty());
}

/// "For each opponent": every one of the copies is sacrificed.
#[test]
fn mardu_siegebreaker_against_two() {
    let mut s = setup((&["Craw Wurm"], &["Mardu Siegebreaker"]), (&[], &[])).players(3);
    for p in [A, B, PlayerId(2)] {
        s = s.library_size(p, 20);
    }
    let mut t = s.start();
    t.cast(A, "Mardu Siegebreaker", &[]);
    answer_all(&mut t, &["Craw Wurm"]);
    assert!(t.in_exile("Craw Wurm"));
    t.attack(&["Mardu Siegebreaker"]);
    answer_all(&mut t, &[]);
    let copies = t.all_on_field("Craw Wurm");
    assert_eq!(copies.len(), 2);
    let whom = |id: ObjectId| {
        let of = |a: &(ObjectId, Target)| (a.0 == id).then_some(a.1);
        attacks(&t).iter().find_map(of).unwrap()
    };
    let mut who = [whom(copies[0]), whom(copies[1])];
    who.sort_by_key(|t| format!("{t:?}"));
    assert_eq!(who, [Target::Player(B), Target::Player(PlayerId(2))]);
    t.to(Step::CombatDamage);
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.lives("Craw Wurm") && t.lives("Mardu Siegebreaker"));
    assert_eq!((t.life(B), t.life(PlayerId(2))), (20 - 4 - 6, 14));
}
fn attacks(t: &Table) -> Vec<(ObjectId, Target)> {
    t.game.view(A).combat.iter().map(|a| (a.attacker, a.defender)).collect()
}

/// "The first activated ability of an artifact you activate each turn", and a
/// mana ability is one too.
#[test]
#[ignore = "engine: mana abilities are not remembered as activated this turn"]
fn tezzeret_and_mana_abilities() {
    let untapped = |t: &Table| {
        let lands = BASICS.iter().flat_map(|b| t.all_on_field(b));
        lands
            .filter(|l| t.game.controller(*l) == Some(A) && !t.game.object(*l).unwrap().tapped)
            .count()
    };
    for stone_first in [false, true] {
        let mut t = duel(
            (&["Tezzeret, Betrayer of Flesh", "Mind Stone", "Rod of Ruin"], &[]),
            (&[], &[]),
        );
        if stone_first {
            let id = t.on_field("Mind Stone");
            let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == id);
            let one = t.options().iter().find(of).unwrap().clone();
            t.submit(one);
        }
        t.activate(A, "Rod of Ruin", &[Target::Player(B)]);
        // Rod of Ruin costs {3}. The Stone's mana pays one of them.
        assert_eq!(untapped(&t), if stone_first { 38 } else { 39 }, "{stone_first}");
        t.resolve_all();
        assert_eq!(t.life(B), 19);
    }
}

/// It can be attached to any creature that a black Aura may enchant, and not to
/// itself.
#[test]
#[ignore = "card: it can be put on a creature with protection from black"]
fn gift_of_doom() {
    let mut t = duel(
        (&["Grizzly Bears", "Merfolk of the Pearl Trident"], &["Gift of Doom"]),
        (&["White Knight", "Invisible Stalker"], &[]),
    );
    t.cast_by(A, "Gift of Doom", "morph");
    t.resolve();
    let up = |c: &&Choice| t.game.describe(c).to_lowercase().contains("face up");
    let one = t.options().iter().find(up).unwrap().clone();
    t.submit(one);
    if t.options().iter().any(|c| t.game.describe(c).contains("Merfolk")) && t.options().len() == 2 {
        pick(&mut t, "Merfolk");
    }
    let offered: Vec<String> = t.options().iter().map(|c| t.game.describe(c)).collect();
    assert!(
        !offered
            .iter()
            .any(|o| o.contains("White Knight") || o.contains("Gift of Doom")),
        "{offered:?}"
    );
    assert!(offered.iter().any(|o| o.contains("Invisible Stalker")), "{offered:?}");
    pick(&mut t, "Invisible Stalker");
    let now = t.now("Invisible Stalker");
    assert!(now.has(&Keyword::Deathtouch) && now.has(&Keyword::Indestructible));
    assert!(t.has_priority());
}

/// The same if it is not attached to anything.
#[test]
fn gift_of_doom_for_nobody() {
    let mut t = duel((&["Grizzly Bears", "Hill Giant"], &["Gift of Doom"]), (&[], &[]));
    t.cast_by(A, "Gift of Doom", "morph");
    t.resolve();
    let up = |c: &&Choice| t.game.describe(c).to_lowercase().contains("face up");
    let one = t.options().iter().find(up).unwrap().clone();
    t.submit(one);
    while !t.has_priority() {
        let c = t
            .options()
            .iter()
            .find(|c| t.game.describe(c).contains("Grizzly Bears"));
        let c = match t.options().contains(&Choice::Done) {
            true => Choice::Done,
            false => c.unwrap_or(&t.options()[0]).clone(),
        };
        t.submit(c);
    }
    assert!(t.in_graveyard(A, "Gift of Doom") && t.lives("Hill Giant"));
}

/// "If you didn't activate a loyalty ability of a planeswalker this turn": one
/// without targets is one too.
#[test]
#[ignore = "engine: abilities without targets are not remembered as activated this turn"]
fn chain_veil_and_an_ability_without_targets() {
    let mut t = setup((&["The Chain Veil", "Tezzeret, Betrayer of Flesh"], &[]), (&[], &[]))
        .library_size(A, 20)
        .library_size(B, 20)
        .start();
    let draw = option(&t, "(+1)");
    t.submit(draw);
    finish(&mut t, true);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.life(A), 20);
    t.go_to_turn(4, Step::Upkeep);
    assert_eq!(t.life(A), 18);
}
/// Any ability of an artifact is the first one, also without a target.
#[test]
#[ignore = "engine: abilities without targets are not remembered as activated this turn"]
fn tezzeret_and_an_ability_without_targets() {
    let mut t = setup(
        (&["Tezzeret, Betrayer of Flesh", "Jayemdae Tome", "Rod of Ruin"], &[]),
        (&[], &[]),
    )
    .library_size(A, 20)
    .start();
    let untapped = |t: &Table| {
        let lands = BASICS.iter().flat_map(|b| t.all_on_field(b));
        lands
            .filter(|l| t.game.controller(*l) == Some(A) && !t.game.object(*l).unwrap().tapped)
            .count()
    };
    t.activate(A, "Jayemdae Tome", &[]);
    t.resolve_all();
    assert_eq!(untapped(&t), 38);
    t.activate(A, "Rod of Ruin", &[Target::Player(B)]);
    assert_eq!(untapped(&t), 35);
}

/// Whoever is dealt damage by it and dies later this turn counts, for whatever
/// reason, and nobody else.
#[test]
fn ghireds_belligerence() {
    let mut t = duel(
        (
            &["Grizzly Bears"],
            &["Battle Screech", "Ghired's Belligerence", "Shock", "Shock", "Murder"],
        ),
        (&["Craw Wurm", "Hill Giant", "Gray Ogre"], &[]),
    );
    t.cast_and_resolve(A, "Battle Screech", &[]);
    assert_eq!(t.all_on_field("Bird").len(), 2);
    let (wurm, giant, ogre) = (t.target("Craw Wurm"), t.target("Hill Giant"), t.target("Gray Ogre"));
    cast_x(&mut t, "Ghired's Belligerence", 4, &[wurm, giant], &[2]);
    finish(&mut t, true);
    assert_eq!(t.all_on_field("Bird").len(), 2);
    for (spell, whom, birds) in [("Shock", giant, 3), ("Shock", ogre, 3), ("Murder", wurm, 4)] {
        t.cast(A, spell, &[whom]);
        finish(&mut t, true);
        assert_eq!(t.all_on_field("Bird").len(), birds, "{spell}");
    }
}

/// Whoever controlled it gets it back, and it enchants a creature of theirs.
#[test]
#[ignore = "card: its owner gets it back"]
fn bronzehide_lion_stolen() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Act of Treason", "Murder"]),
        (&["Bronzehide Lion", "Hill Giant"], &[]),
    );
    let lion = t.target("Bronzehide Lion");
    t.cast_and_resolve(A, "Act of Treason", &[lion]);
    t.cast(A, "Murder", &[lion]);
    finish(&mut t, true);
    let (aura, bears) = (t.object("Bronzehide Lion"), t.on_field("Grizzly Bears"));
    assert_eq!((aura.attached_to, aura.owner), (Some(bears), B));
    assert_eq!(t.game.controller(t.on_field("Bronzehide Lion")), Some(A));
    t.activate(A, "Bronzehide Lion", &[]);
    t.resolve_all();
    assert!(t.now("Grizzly Bears").has(&Keyword::Indestructible));
}

/// Nothing to enchant, so it stays in the graveyard.
#[test]
fn bronzehide_lion_alone() {
    let mut t = duel((&["Bronzehide Lion", "Grizzly Bears"], &["Wrath of God"]), (&[], &[]));
    t.cast(A, "Wrath of God", &[]);
    finish(&mut t, true);
    assert!(t.in_graveyard(A, "Bronzehide Lion"));
}

/// A nontoken copy comes back as the Aura, with the two abilities alone. Clone
/// doesn't copy anything this time, because it has no such ability any more.
#[test]
#[ignore = "engine: a card that is put onto the battlefield without its abilities enters as they say"]
fn bronzehide_lion_and_a_clone() {
    let mut t = duel(
        (&["Bronzehide Lion", "Grizzly Bears"], &["Clone", "Murder"]),
        (&[], &[]),
    );
    t.cast(A, "Clone", &[]);
    answer_all(&mut t, &["Bronzehide Lion", "Yes"]);
    let clone = *t.all_on_field("Bronzehide Lion").last().unwrap();
    t.cast(A, "Murder", &[Target::Object(clone)]);
    while !(t.has_priority() && t.game.stack().is_empty()) {
        assert_ne!(t.asked(), "choose_copy", "it enters without that ability");
        let bears = t.options().iter().find(|c| t.game.describe(c).contains("Grizzly"));
        let c = bears.unwrap_or(&t.options()[0]).clone();
        t.submit(c);
    }
    assert_eq!(t.object("Clone").attached_to, Some(t.on_field("Grizzly Bears")));
    t.activate(A, "Clone", &[]);
    t.resolve_all();
    assert!(t.now("Grizzly Bears").has(&Keyword::Indestructible));
    let types: Vec<CardType> = t.now("Clone").types.iter().copied().collect();
    assert_eq!(types, [CardType::Enchantment]);
}

/// Whoever controlled them when they died puts them onto the battlefield.
#[test]
#[ignore = "card: their owner gets them back"]
fn others_that_come_back_to_a_thief() {
    for name in ["Harold and Bob, First Numens", "Nine-Lives Familiar"] {
        let mut t = setup((&[], &["Act of Treason", "Murder"]), (&[], &[name]))
            .library_size(A, 20)
            .library_size(B, 20)
            .start();
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast_and_resolve(B, name, &[]);
        t.go_to_turn(3, Step::PrecombatMain);
        let one = t.target(name);
        t.cast_and_resolve(A, "Act of Treason", &[one]);
        t.cast(A, "Murder", &[one]);
        finish(&mut t, true);
        t.go_to_turn(4, Step::Upkeep);
        assert_eq!(mine(&t, A, name), 1, "{name}");
    }
}

/// The same with the Forest. The lands and the abilities are the controller's.
#[test]
#[ignore = "card: its owner gets it back"]
fn old_growth_troll_stolen() {
    let mut t = duel((&[], &["Act of Treason", "Murder"]), (&["Old-Growth Troll"], &[]));
    let troll = t.target("Old-Growth Troll");
    t.cast_and_resolve(A, "Act of Treason", &[troll]);
    t.cast(A, "Murder", &[troll]);
    finish(&mut t, true);
    let host = t.object("Old-Growth Troll").attached_to.unwrap();
    assert_eq!(
        (t.game.name(host).as_str(), t.game.controller(host)),
        ("Forest", Some(A))
    );
    let make = t.activations_of(host)[0].clone();
    t.submit(make);
    t.whatever();
    t.resolve_all();
    assert_eq!(mine(&t, A, "Troll Warrior"), 1);
    assert!(t.in_graveyard(B, "Old-Growth Troll") && mine(&t, A, "Forest") == 7);
}

/// Casts a spell of A with this X, these targets and these shares.
fn cast_x(t: &mut Table, name: &str, x: u32, targets: &[Target], shares: &[u32]) {
    let (mut targets, mut shares) = (targets.iter(), shares.iter());
    let id = t.in_hand(A, name);
    t.submit(Choice::Cast(id));
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_x" => Choice::Number(x),
            "choose_target" => targets.next().map_or(Choice::Done, |t| Choice::Target(*t)),
            "divide" => Choice::Number(*shares.next().unwrap()),
            "pay_mana" => Choice::AutoPay,
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
}

/// "At the beginning of your second main phase" is not about the third one,
/// neither for a creature that was there before nor for one that came later.
#[test]
fn survival_and_a_third_main_phase() {
    let mut t = setup(
        (
            &["Cautious Survivor", "Icy Manipulator"],
            &["World at War", "Cautious Survivor"],
        ),
        (&[], &[]),
    )
    .library_size(A, 20)
    .start();
    t.cast_and_resolve(A, "World at War", &[]);
    t.attack(&["Cautious Survivor"]);
    t.to(Step::PostcombatMain);
    finish(&mut t, true);
    assert_eq!(t.life(A), 22);
    t.cast_and_resolve(A, "Cautious Survivor", &[]);
    let both = t.all_on_field("Cautious Survivor");
    t.go_to_attackers();
    assert!(both.iter().all(|id| !t.game.object(*id).unwrap().tapped));
    let one = Choice::Attack {
        attacker: both[0],
        defender: Target::Player(B),
    };
    t.submit(one);
    t.activate(A, "Icy Manipulator", &[Target::Object(both[1])]);
    t.resolve_all();
    assert!(both.iter().all(|id| t.game.object(*id).unwrap().tapped));
    t.to(Step::PostcombatMain);
    finish(&mut t, true);
    t.to(Step::End);
    assert_eq!(t.life(A), 22);
}

/// Each of them adds a combat phase, as long as the second main phase is not
/// over. In the third one it is too late.
#[test]
fn world_at_war_twice() {
    for late in [false, true] {
        let mut t = setup((&["Hill Giant"], &["World at War", "World at War"]), (&[], &[]))
            .library_size(A, 20)
            .start();
        t.cast_and_resolve(A, "World at War", &[]);
        t.attack(&["Hill Giant"]);
        t.to(Step::PostcombatMain);
        if !late {
            t.cast_and_resolve(A, "World at War", &[]);
        }
        t.attack(&["Hill Giant"]);
        t.to(Step::PostcombatMain);
        if late {
            t.cast_and_resolve(A, "World at War", &[]);
        } else {
            t.attack(&["Hill Giant"]);
            t.to(Step::PostcombatMain);
        }
        let before = t.steps().len();
        t.to(Step::End);
        assert_eq!(t.steps().len(), before + 1, "{late}");
        assert_eq!(t.life(B), if late { 14 } else { 11 });
    }
}

/// Each player decides, and only those who drew can't attack their way.
#[test]
fn the_second_doctor_with_three() {
    let c = PlayerId(2);
    let mut s = setup((&["The Second Doctor"], &[]), (&["Hill Giant"], &[])).players(3);
    for p in [A, B, c] {
        s = s.library_size(p, 20);
    }
    let mut t = s.start();
    t.to(Step::End);
    let mut asked = vec![];
    while !(t.has_priority() && t.game.stack().is_empty()) {
        if t.has_priority() {
            t.pass();
            continue;
        }
        let who = t.player_to_act();
        asked.push(who);
        if who == B {
            t.yes()
        } else {
            t.no()
        }
    }
    assert_eq!(asked, [A, B, c]);
    assert_eq!([A, B, c].map(|p| t.hand_size(p)), [0, 1, 0]);
    for (turn, p, whom) in [(2, B, vec![c]), (3, c, vec![A, B])] {
        t.until(|t| t.game.turn() == turn && *t.kind() == DecisionKind::DeclareAttackers);
        let giant = |id: ObjectId| t.game.controller(id) == Some(p);
        let mut able: Vec<PlayerId> = t
            .options()
            .iter()
            .filter_map(|o| match o {
                Choice::Attack {
                    attacker,
                    defender: Target::Player(d),
                } if giant(*attacker) => Some(*d),
                _ => None,
            })
            .collect();
        able.sort();
        assert_eq!(able, whom, "turn {turn}");
    }
}

/// Goes to the next player, has to attack somebody else, and comes back. Who
/// keeps it turns it over.
#[test]
fn slicer() {
    let c = PlayerId(2);
    let mut s = setup((&["Slicer, Hired Muscle"], &[]), (&["High Market"], &[])).players(3);
    for p in [A, B, c] {
        s = s.library_size(p, 20);
    }
    let mut t = s.start();
    t.until(|t| t.asked() == "may");
    assert_eq!((t.player_to_act(), t.game.turn()), (A, 2));
    t.yes();
    t.resolve_all();
    let slicer = t.on_field("Slicer, Hired Muscle");
    assert_eq!(t.game.controller(slicer), Some(B));
    t.to(Step::PrecombatMain);
    // It can't be sacrificed, and there is nothing else.
    let markets = t.all_on_field("High Market");
    assert!(markets.iter().all(|m| t.activations_of(*m).is_empty()));
    t.go_to_attackers();
    let all: Vec<Target> = t
        .options()
        .iter()
        .filter_map(|o| match o {
            Choice::Attack { attacker, defender } if *attacker == slicer => Some(*defender),
            _ => None,
        })
        .collect();
    assert_eq!(all, [Target::Player(c)]);
    assert!(!t.options().contains(&Choice::Done));
    t.attack_what(Target::Player(c), &["Slicer, Hired Muscle"]);
    t.to(Step::End);
    assert_eq!(t.life(c), 14);
    t.until(|t| t.asked() == "may");
    assert_eq!((t.player_to_act(), t.game.turn()), (A, 3));
    assert_eq!(t.game.controller(slicer), Some(A));
    t.no();
    t.resolve_all();
    assert!(t.lives("Slicer, High-Speed Antagonist"));
}

/// Eight damage for X targets: no more than there are, and no more than eight.
#[test]
#[ignore = "engine: X can be more than there is to divide"]
fn meteor_swarm() {
    for (others, most) in [(2, 2), (10, 8)] {
        let many = vec!["Grizzly Bears"; others];
        let mut t = duel((&[], &["Meteor Swarm"]), (&many, &[]));
        let id = t.in_hand(A, "Meteor Swarm");
        t.submit(Choice::Cast(id));
        assert_eq!(t.asked(), "choose_x");
        let offered = t.options().iter().filter_map(|c| match c {
            Choice::Number(n) => Some(*n),
            _ => None,
        });
        assert_eq!(offered.max(), Some(most), "{others}");
    }
}

/// Only what was destroyed counts, wherever it went instead.
#[test]
fn phyrexian_rebirth() {
    let mut t = duel(
        (
            &["Rest in Peace", "Darksteel Myr", "Grizzly Bears"],
            &["Battle Screech", "Phyrexian Rebirth"],
        ),
        (&["Craw Wurm"], &[]),
    );
    t.cast_and_resolve(A, "Battle Screech", &[]);
    t.cast(A, "Phyrexian Rebirth", &[]);
    finish(&mut t, true);
    assert!(t.lives("Darksteel Myr") && t.in_exile("Craw Wurm"));
    assert_eq!(t.pt("Phyrexian Horror"), (4, 4));
}

/// Three life, or it changes sides, and with a finality counter it is exiled
/// the next time.
#[test]
fn meathook_massacre_two() {
    let mut t = duel(
        (&["Meathook Massacre II"], &["Murder", "Murder", "Murder"]),
        (&["Craw Wurm", "Hill Giant"], &["Act of Treason"]),
    );
    let wurm = t.target("Craw Wurm");
    t.cast(A, "Murder", &[wurm]);
    t.until(|t| !t.has_priority());
    assert_eq!(t.player_to_act(), B);
    t.yes();
    t.resolve_all();
    assert!(t.life(B) == 17 && t.in_graveyard(B, "Craw Wurm"));
    let giant = t.target("Hill Giant");
    t.cast(A, "Murder", &[giant]);
    finish(&mut t, false);
    assert_eq!((t.life(B), mine(&t, A, "Hill Giant")), (17, 1));
    assert_eq!(counters(&t, "Hill Giant", "finality"), 1);
    let giant = t.target("Hill Giant");
    t.cast(A, "Murder", &[giant]);
    finish(&mut t, true);
    assert!(t.in_exile("Hill Giant") && t.life(A) == 20);
}

/// A token has no card to come back, so nobody gets anything.
#[test]
fn meathook_massacre_and_tokens() {
    let mut t = duel((&["Meathook Massacre II"], &["Battle Screech", "Shock"]), (&[], &[]));
    t.cast_and_resolve(A, "Battle Screech", &[]);
    let bird = t.all_on_field("Bird")[0];
    t.cast(A, "Shock", &[Target::Object(bird)]);
    finish(&mut t, true);
    assert_eq!(t.all_on_field("Bird").len(), 1);
}

/// Their creatures don't get +1/+1 counters, other counters and one's own do.
#[test]
fn blightbeetle() {
    let mut t = duel(
        (&["Blightbeetle", "Hill Giant"], &["Battlegrowth"]),
        (&["Gray Ogre"], &["Battlegrowth", "Triskelion", "Scar"]),
    );
    let (giant, ogre) = (t.target("Hill Giant"), t.target("Gray Ogre"));
    t.cast_and_resolve(A, "Battlegrowth", &[giant]);
    t.cast_and_resolve(B, "Battlegrowth", &[ogre]);
    t.cast_and_resolve(B, "Scar", &[giant]);
    assert_eq!((t.pt("Hill Giant"), t.pt("Gray Ogre")), ((3, 3), (2, 2)));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Triskelion", &[]);
    assert_eq!(t.pt("Triskelion"), (1, 1));
}

/// Its size is settled when it is made, with the counters after the cost.
#[test]
fn nissa_ascended_animist() {
    let mut t = duel(
        (&["Nissa, Ascended Animist"], &["Battlegrowth"]),
        (&["Short Sword"], &["Shock"]),
    );
    let plus = option(&t, "(+1)");
    t.submit(plus);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.pt("Phyrexian Horror"), (8, 8));
    let nissa = t.target("Nissa, Ascended Animist");
    t.cast_and_resolve(B, "Shock", &[nissa]);
    assert_eq!(counters(&t, "Nissa, Ascended Animist", "loyalty"), 6);
    assert_eq!(t.pt("Phyrexian Horror"), (8, 8));
}

/// Without any spell nobody loses life, and the cards stay in exile.
#[test]
fn kefka_casts_nothing() {
    let mut s = setup_and((&["Kefka, Dancing Mad"], &[]), (&[], &[]), &["Lava Axe"]);
    s.seat(B).graveyard = vec!["Lava Axe".into()];
    let mut t = s.start();
    t.go_to_turn(1, Step::End);
    finish(&mut t, false);
    assert!(t.in_exile("Lava Axe"));
    assert_eq!((t.life(A), t.life(B)), (20, 20));
}

/// A land is exiled as well, and that costs its owner nothing.
#[test]
fn kefka_and_two_graveyards() {
    let mut s = setup_and(
        (&["Kefka, Dancing Mad"], &[]),
        (&[], &[]),
        &["Hill Giant", "Darksteel Citadel"],
    )
    .players(3);
    s.seat(B).graveyard = vec!["Hill Giant".into()];
    s.seat(PlayerId(2)).graveyard = vec!["Darksteel Citadel".into()];
    let mut t = s.start();
    t.go_to_turn(1, Step::End);
    finish(&mut t, true);
    assert!(t.in_exile("Darksteel Citadel") && mine(&t, A, "Hill Giant") == 1);
    assert_eq!([A, B, PlayerId(2)].map(|p| t.life(p)), [20, 16, 20]);
}

/// After the combat there is another beginning phase, with everything that
/// belongs to it: untapping, an upkeep and a card.
#[test]
fn cyclonus() {
    let mut t = setup(
        (
            &["Cyclonus, the Saboteur", "Gray Ogre", "Honden of Seeing Winds"],
            &["Giant Growth"],
        ),
        (&[], &[]),
    )
    .library_size(A, 20)
    .library_size(B, 20)
    .start();
    let cyclonus = t.on_field("Cyclonus, the Saboteur");
    t.cast_and_resolve(A, "Giant Growth", &[Target::Object(cyclonus)]);
    t.attack(&["Cyclonus, the Saboteur"]);
    t.to(Step::CombatDamage);
    finish(&mut t, true);
    assert_eq!(t.game.name(cyclonus), "Cyclonus, Cybertronian Fighter");
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Cyclonus, Cybertronian Fighter", "Gray Ogre"]);
    t.to(Step::CombatDamage);
    finish(&mut t, true);
    assert_eq!(t.game.name(cyclonus), "Cyclonus, the Saboteur");
    let (hand, before) = (t.hand_size(A), t.steps().len());
    assert!(t.object("Gray Ogre").tapped);
    t.to(Step::PostcombatMain);
    assert_eq!(
        t.steps()[before..],
        [
            Step::EndCombat,
            Step::Untap,
            Step::Upkeep,
            Step::Draw,
            Step::PostcombatMain
        ]
    );
    assert!(!t.object("Gray Ogre").tapped);
    assert_eq!((t.hand_size(A), t.game.turn()), (hand + 2, 3));
}

/// Each owner decides for their own creatures, also for one that is stolen.
#[test]
fn aetherspouts() {
    let mut t = duel(
        (&["Hill Giant", "Gray Ogre"], &["Act of Treason"]),
        (&["Craw Wurm"], &["Aetherspouts"]),
    );
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Act of Treason", &[wurm]);
    t.attack(&["Hill Giant", "Gray Ogre", "Craw Wurm"]);
    t.cast(B, "Aetherspouts", &[]);
    let mut asked = vec![];
    while !(t.has_priority() && t.game.stack().is_empty()) {
        if t.has_priority() {
            t.pass();
            continue;
        }
        let texts: Vec<String> = t.options().iter().map(|c| t.game.describe(c)).collect();
        asked.push((t.player_to_act(), texts.iter().any(|x| x.contains("Craw Wurm"))));
        let giant = t.options().iter().find(|c| t.game.describe(c).contains("Hill Giant"));
        let c = giant.cloned().unwrap_or(Choice::Done);
        t.submit(c);
    }
    assert!(asked.iter().all(|(p, wurm)| (*p == B) == *wurm), "{asked:?}");
    let first_and_last = |p: PlayerId| {
        let cards = &t.game.player(p).library;
        [cards.last().unwrap(), &cards[0]].map(|c| t.game.name(*c))
    };
    assert_eq!(first_and_last(A), ["Hill Giant", "Gray Ogre"]);
    assert_eq!(first_and_last(B)[1], "Craw Wurm");
}

/// The card can be played on every turn with three attackers, and only then.
#[test]
fn boros_strike_captain() {
    let mut t = setup_and(
        (&["Boros Strike-Captain", "Hill Giant", "Gray Ogre"], &[]),
        (&[], &["Murder"]),
        &["Shock"],
    )
    .library_size(A, 20)
    .library_size(B, 20)
    .on_top(A, &["Shock"])
    .start();
    t.attack(&["Boros Strike-Captain", "Hill Giant", "Gray Ogre"]);
    let captain = t.target("Boros Strike-Captain");
    t.cast(B, "Murder", &[captain]);
    t.resolve_all();
    t.give_priority(A);
    assert!(open(&t, "Shock"));
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(A);
    assert!(!open(&t, "Shock"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.give_priority(A);
    assert!(!open(&t, "Shock"));
    t.attack(&["Hill Giant", "Gray Ogre"]);
    assert!(!open(&t, "Shock"));
}

/// "Can't untap more than one creature": one that wouldn't untap anyway is not
/// the one.
#[test]
fn smoke_and_a_creature_that_stays_tapped() {
    let mut t = setup(
        (&["Smoke"], &["Claustrophobia"]),
        (&["Craw Wurm", "Hill Giant", "Gray Ogre"], &[]),
    )
    .library_size(A, 20)
    .library_size(B, 20)
    .start();
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Claustrophobia", &[wurm]);
    t.resolve_all();
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Hill Giant", "Gray Ogre"]);
    t.until(|t| t.game.turn() == 4 && !t.has_priority());
    let offered: Vec<String> = t.options().iter().map(|c| t.game.describe(c)).collect();
    assert!(!offered.iter().any(|o| o.contains("Craw Wurm")), "{offered:?}");
    assert!(offered.iter().any(|o| o.contains("Hill Giant")), "{offered:?}");
    pick(&mut t, "Hill Giant");
    t.to(Step::Upkeep);
    assert!(t.object("Gray Ogre").tapped && t.object("Craw Wurm").tapped && !t.object("Hill Giant").tapped);
}

/// The copy is one of the card, which has its front face up.
#[test]
#[ignore = "card: it copies the creature and not the card"]
fn myrkul_and_a_transformed_creature() {
    let mut t = setup(
        (&["Myrkul, Lord of Bones", "Village Messenger"], &["Murder"]),
        (&[], &[]),
    )
    .library_size(A, 20)
    .library_size(B, 20)
    .start();
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.lives("Moonrise Intruder"));
    let intruder = t.target("Moonrise Intruder");
    t.cast(A, "Murder", &[intruder]);
    finish(&mut t, true);
    assert!(t.in_exile("Village Messenger") && t.lives("Village Messenger"));
    let types: Vec<CardType> = t.now("Village Messenger").types.iter().copied().collect();
    assert_eq!(types, [CardType::Enchantment]);
}

/// Each player sees and plays what they may, with mana of any type, and the
/// others don't see it.
#[test]
fn vulcan_mind_meld() {
    let mut t = setup_and(
        (&[], &["Vulcan Mind-Meld"]),
        (&[], &[]),
        &["Shock", "Lava Axe", "Grizzly Bears"],
    )
    .library_size(A, 20)
    .library_size(B, 20)
    .on_top(A, &["Shock"])
    .on_top(B, &["Lava Axe", "Grizzly Bears"])
    .start();
    t.cast(A, "Vulcan Mind-Meld", &[Target::Player(B)]);
    t.resolve_all();
    let seen = |t: &Table, p: PlayerId| {
        let view = serde_json::to_string(&t.game.view(p).exile).unwrap();
        ["Shock", "Lava Axe", "Grizzly Bears"].map(|n| view.contains(n))
    };
    assert_eq!((seen(&t, A), seen(&t, B)), ([false, true, true], [true, false, false]));
    // They are face down: A's own card, then the two of B.
    let hidden = t.game.exile().to_vec();
    let can = |t: &Table| [0, 1, 2].map(|i| t.options().contains(&Choice::Cast(hidden[i])));
    assert_eq!(can(&t), [false, true, true]);
    t.give_priority(B);
    assert_eq!(can(&t), [true, false, false]);
    t.submit(Choice::Cast(hidden[0]));
    t.submit(at(A));
    t.whatever();
    t.resolve_all();
    assert!(t.life(A) == 18 && t.in_graveyard(A, "Shock"));
}

/// Each of them is the other Aura that the other one needs (rule 704.5m), and
/// both fall off once the creature has no other Aura.
#[test]
fn two_daybreak_coronets() {
    let mut t = duel(
        (
            &["Grizzly Bears"],
            &["Holy Strength", "Daybreak Coronet", "Daybreak Coronet"],
        ),
        (&[], &["Disenchant", "Disenchant"]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Holy Strength", &[bears]);
    t.cast_and_resolve(A, "Daybreak Coronet", &[bears]);
    t.cast_and_resolve(A, "Daybreak Coronet", &[bears]);
    let strength = t.target("Holy Strength");
    t.cast_and_resolve(B, "Disenchant", &[strength]);
    assert_eq!(
        (t.all_on_field("Daybreak Coronet").len(), t.pt("Grizzly Bears")),
        (2, (8, 8))
    );
    let one = Target::Object(t.all_on_field("Daybreak Coronet")[0]);
    t.cast_and_resolve(B, "Disenchant", &[one]);
    assert_eq!(
        (t.all_on_field("Daybreak Coronet").len(), t.pt("Grizzly Bears")),
        (0, (2, 2))
    );
}

/// "Three mana of any one color."
#[test]
fn harold_and_bob() {
    let mut t = duel((&["Harold and Bob, First Numens"], &["Murder"]), (&[], &[]));
    let both = t.target("Harold and Bob, First Numens");
    t.cast(A, "Murder", &[both]);
    finish(&mut t, true);
    let host = t.object("Harold and Bob, First Numens").attached_to.unwrap();
    let offered = t.options().iter().filter_map(|c| match c {
        Choice::TapForMana { object, mana, .. } if *object == host => Some(mana.to_string()),
        _ => None,
    });
    let mut offered: Vec<String> = offered.collect();
    offered.sort();
    assert_eq!(
        offered,
        ["{B}{B}{B}", "{G}", "{G}{G}{G}", "{R}{R}{R}", "{U}{U}{U}", "{W}{W}{W}"]
    );
}

/// "Whenever damage from a creature is prevented this way" triggers, so a
/// commander that dies in the same combat is not there any more (rule 603.3).
#[test]
#[ignore = "card: the damage is dealt at once and not by a trigger"]
fn judgment_of_alexander_comes_too_late() {
    let mut t = setup(
        (&[], &["Judgment of Alexander", "Isamaru, Hound of Konda"]),
        (&["Craw Wurm", "Gray Ogre"], &[]),
    )
    .commanders(A, &["Isamaru, Hound of Konda"])
    .library_size(A, 20)
    .library_size(B, 20)
    .start();
    t.cast_commander(A, "Isamaru, Hound of Konda");
    t.resolve_all();
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Craw Wurm", "Gray Ogre"]);
    t.cast(A, "Judgment of Alexander", &[]);
    t.resolve_all();
    t.block(&[("Isamaru, Hound of Konda", "Craw Wurm")]);
    t.to(Step::EndCombat);
    finish(&mut t, true);
    assert_eq!(t.life(A), 20);
    assert!(!t.lives("Isamaru, Hound of Konda") && t.lives("Gray Ogre"));
}

/// Nontoken artifact creatures enter with a counter, and the first counter that
/// comes to Blaster from one of them turns it over.
#[test]
fn blaster_combat_dj() {
    let mut t = duel(
        (
            &["Blaster, Combat DJ"],
            &["Ornithopter", "Gray Ogre", "Murder", "Shatter"],
        ),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Ornithopter", &[]);
    t.cast_and_resolve(A, "Gray Ogre", &[]);
    assert_eq!((t.pt("Ornithopter"), t.pt("Gray Ogre")), ((1, 3), (2, 2)));
    let ornithopter = t.target("Ornithopter");
    t.cast(A, "Murder", &[ornithopter]);
    finish(&mut t, true);
    assert!(t.lives("Blaster, Morale Booster"));
    assert_eq!(counters(&t, "Blaster, Morale Booster", "+1/+1"), 1);
}

/// What Clone itself is, not what it had copied: the token can copy something
/// else, and then it is no enchantment.
#[test]
#[ignore = "card: it copies the creature and not the card"]
fn myrkul_and_a_clone() {
    let mut t = duel(
        (&["Myrkul, Lord of Bones", "Craw Wurm"], &["Clone", "Murder"]),
        (&["Hill Giant"], &[]),
    );
    t.cast(A, "Clone", &[]);
    answer_all(&mut t, &["Craw Wurm"]);
    let clone = *t.all_on_field("Craw Wurm").last().unwrap();
    t.cast(A, "Murder", &[Target::Object(clone)]);
    answer_all(&mut t, &["Hill Giant", "Yes"]);
    assert_eq!(t.all_on_field("Craw Wurm").len(), 1);
    assert!(t.in_exile("Clone"));
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
}

/// Half a million cards are no problem for the game, whoever draws them loses.
#[test]
fn mathemagics_with_a_large_x() {
    let mut t = setup((&["Upwelling"], &["Mathemagics"]), (&[], &[]))
        .library_size(B, 20)
        .start();
    let id = t.in_hand(A, "Mathemagics");
    t.submit(Choice::Cast(id));
    let most = t.options().iter().filter_map(|c| match c {
        Choice::Number(n) => Some(*n),
        _ => None,
    });
    let most = most.max().unwrap();
    t.submit(Choice::Number(most));
    t.submit(at(B));
    t.whatever();
    t.pass();
    t.pass();
    assert_eq!((most, t.game.result().is_some()), (19, true));
}

/// That the life comes back is a trigger, too, and too late for somebody who
/// loses the rest in the same combat.
#[test]
#[ignore = "card: the life comes at once and not by a trigger"]
fn samite_ministration_comes_too_late() {
    for (life, over) in [(6, true), (7, false)] {
        let mut t = setup((&[], &["Samite Ministration"]), (&["Craw Wurm", "Gray Ogre"], &[]))
            .library_size(A, 20)
            .library_size(B, 20)
            .life(A, life)
            .start();
        t.go_to_turn(2, Step::PrecombatMain);
        t.attack_what(Target::Player(A), &["Craw Wurm", "Gray Ogre"]);
        t.cast(A, "Samite Ministration", &[]);
        answer_all(&mut t, &["Gray Ogre"]);
        t.until(|t| t.game.step() == Step::CombatDamage);
        if !over {
            finish(&mut t, true);
            assert_eq!(t.life(A), 3);
        }
        assert_eq!(t.game.result().is_some(), over);
    }
}
