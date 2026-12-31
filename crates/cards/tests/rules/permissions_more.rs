//! Real cards that let players cast from unusual places or for unusual costs,
//! several of them at once and with morph, X, split cards and copies. Most of
//! this is in the rulings for these cards.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn buried(mut s: Setup, p: PlayerId, names: &[&str]) -> Setup {
    s.seat(p).graveyard = names.iter().map(|n| n.to_string()).collect();
    s
}
fn untapped(t: &Table, p: PlayerId) -> usize {
    let mine = t.game.battlefield().iter().map(|id| t.game.object(*id).unwrap());
    mine.filter(|o| o.owner == p && !o.tapped).count()
}
/// What has to be paid for each way to cast this card.
fn prices(t: &Table, name: &str) -> Vec<String> {
    let view = t.game.view(t.player_to_act());
    let ways = view.casting.iter().filter(|w| t.game.name(w.object) == name);
    ways.map(|w| w.price.clone()).collect()
}
/// Passes, and answers everything else with the first option, until then.
fn go_on(t: &mut Table, stop: impl Fn(&Table) -> bool) {
    while !stop(t) {
        match t.asked().as_str() {
            "priority" => t.pass(),
            _ => t.submit(t.options()[0].clone()),
        }
    }
}
/// Casts it for this price.
fn cast_for(t: &mut Table, name: &str, price: &str) {
    let view = t.game.view(t.player_to_act());
    let mut ways = view.casting.iter().filter(|w| t.game.name(w.object) == name);
    let way = ways.find(|w| w.price == price);
    let (id, by) = way
        .map(|w| (w.object, w.way))
        .unwrap_or_else(|| panic!("{:?}", prices(t, name)));
    let is = |c: &&Choice| match c {
        Choice::Cast(x) => (*x, 0) == (id, by),
        Choice::CastAs { object, way, .. } => (*object, *way) == (id, by),
        _ => false,
    };
    let c = t.options().iter().find(is).unwrap().clone();
    t.submit(c);
    t.whatever();
}
fn x_values(t: &Table) -> Vec<u32> {
    assert_eq!(t.asked(), "choose_x");
    let x = |c: &Choice| match c {
        Choice::Number(n) => *n,
        _ => panic!("{c:?}"),
    };
    let mut all: Vec<_> = t.options().iter().map(x).collect();
    all.sort();
    all
}

/// Gisa and Geralf allow one Zombie each turn, whatever is paid for it.
#[test]
#[ignore = "engine: with another cost the rule is not used up, so it works again and again"]
fn a_rooftop_storm_and_the_graveyard() {
    let s = setup((&["Gisa and Geralf", "Rooftop Storm"], &[]), (&[], &["Diregraf Ghoul"]));
    let mut t = buried(s, A, &["Diregraf Ghoul", "Diregraf Ghoul"]).start();
    t.to(Step::PrecombatMain);
    cast_for(&mut t, "Diregraf Ghoul", "{0}");
    t.resolve_all();
    assert!(t.lives("Diregraf Ghoul"));
    assert!(!t.castable("Diregraf Ghoul"));
}

/// Three life and {W}{U}{B}{R}{G}, and the finality counter.
#[test]
#[ignore = "engine: no other cost can be paid if the rule has one in addition"]
fn noctis_and_jodah() {
    let s = setup(
        (&["Noctis, Prince of Lucis", "Jodah, Archmage Eternal"], &[]),
        (&[], &["Stonecoil Serpent", "Sol Ring"]),
    );
    let mut t = buried(s, A, &["Sol Ring"]).start();
    t.to(Step::PrecombatMain);
    let before = untapped(&t, A);
    assert_eq!(prices(&t, "Sol Ring").len(), 2, "{:?}", prices(&t, "Sol Ring"));
    let last = prices(&t, "Sol Ring").pop().unwrap();
    cast_for(&mut t, "Sol Ring", &last);
    t.resolve_all();
    assert_eq!((t.life(A), before + 1 - untapped(&t, A)), (17, 5));
    assert_eq!(counters(&t, "Sol Ring", "finality"), 1);
}

/// Free spells from the hand, and creatures as though they had flash.
#[test]
#[ignore = "engine: flash is lost with another cost"]
fn omniscience_and_vernal_equinox() {
    for field in [["Omniscience", "Vernal Equinox"], ["Vernal Equinox", "Omniscience"]] {
        let mut t = real(&["Omniscience", "Vernal Equinox", "Grave Titan"])
            .field(A, &field)
            .hand(A, &["Grave Titan"])
            .start();
        t.go_to_turn(2, Step::Upkeep);
        t.give_priority(A);
        assert!(t.castable("Grave Titan"), "{field:?}");
    }
}

/// The top card can be cast at any time, also for another cost.
#[test]
#[ignore = "engine: flash is lost with another cost"]
fn elsha_and_jodah() {
    let mut t = real(&["Elsha of the Infinite", "Fist of Suns", "Omniscience"])
        .field(A, &lands_and(&["Elsha of the Infinite", "Fist of Suns"]))
        .on_top(A, &["Omniscience", "Omniscience"])
        .start();
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert_eq!(prices(&t, "Omniscience"), ["{7}{U}{U}{U}", "{W}{U}{B}{R}{G}"]);
}

/// The monarch can cast the card that was just exiled for free this turn, and
/// without that for its cost later.
#[test]
#[ignore = "engine: a card that an effect lets them play is not looked for in the rules"]
fn court_of_locthwain() {
    let mut t = real(&["Court of Locthwain", "Grave Titan"])
        .field(A, &lands_and(&[]))
        .hand(A, &["Court of Locthwain"])
        .on_top(B, &["Swamp", "Grave Titan"])
        .start();
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Court of Locthwain", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.in_exile("Grave Titan"));
    assert_eq!(prices(&t, "Grave Titan").len(), 2, "{:?}", prices(&t, "Grave Titan"));
    let before = untapped(&t, A);
    cast_for(&mut t, "Grave Titan", "{0}");
    t.resolve_all();
    assert_eq!(untapped(&t, A), before + 3);
}

/// Nothing says what has to be paid, so it can be {W}{U}{B}{R}{G}.
#[test]
#[ignore = "engine: only the costs of the card itself are offered while something resolves"]
fn harness_the_storm_and_jodah() {
    let field = ["Jodah, Archmage Eternal", "Harness the Storm"];
    let s = setup((&field, &["Divination"]), (&[], &[]));
    let mut t = buried(s, A, &["Divination"]).start();
    t.to(Step::PrecombatMain);
    let old = t.game.player(A).graveyard[0];
    let usual = prices(&t, "Divination")[0].clone();
    cast_for(&mut t, "Divination", &usual);
    go_on(&mut t, |t| t.asked() == "may_cast");
    assert!(t.options().iter().any(|c| matches!(c, Choice::Cast(id) if *id == old)));
    assert_eq!(t.options().len(), 3);
}

/// A ruling: a card with morph can be cast face down, whatever its power is.
#[test]
#[ignore = "engine: a card with morph is not looked at as a face-down spell"]
fn assemble_the_players_and_morph() {
    let mut t = real(&["Assemble the Players", "Exalted Angel"])
        .field(A, &lands_and(&["Assemble the Players"]))
        .library_size(A, 0)
        .on_top(A, &["Forest", "Exalted Angel", "Forest"])
        .start();
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(prices(&t, "Exalted Angel").contains(&"{3}".to_string()));
}

/// A ruling: X has to make the mana value 4 or more.
#[test]
#[ignore = "engine: only X = 0 is looked at"]
fn glarb_and_blaze() {
    let field = ["Glarb, Calamity's Augur", "Blaze"];
    let mut t = real(&field)
        .field(A, &lands_and(&field[..1]))
        .on_top(A, &["Blaze", "Blaze"])
        .start();
    t.to(Step::PrecombatMain);
    assert!(t.castable("Blaze"));
    t.cast_by(A, "Blaze", "");
    assert_eq!(x_values(&t)[0], 3);
}

/// With two quest counters, X can only be 1 for a card that costs {X}{X}.
#[test]
#[ignore = "engine: only X = 0 is looked at, and any X can be chosen then"]
fn arcade_gannon_and_hangarback_walker() {
    let s = setup((&["Arcade Gannon"], &[]), (&[], &["Hangarback Walker"]));
    let mut t = buried(s, A, &["Hangarback Walker"]).start();
    for turn in [3, 5] {
        t.go_to_turn(turn, Step::Upkeep);
        t.give_priority(A);
        t.activate(A, "Arcade Gannon", &[]);
        t.until(|t| t.game.stack().is_empty());
    }
    t.go_to_turn(5, Step::PrecombatMain);
    assert_eq!(counters(&t, "Arcade Gannon", "quest"), 2);
    t.cast_by(A, "Hangarback Walker", "");
    assert_eq!(x_values(&t), [0, 1]);
}

/// Jump-start and retrace cost something in addition to the mana cost, or to
/// what is paid instead of it.
#[test]
#[ignore = "engine: retrace and jump-start are only there for the mana cost"]
fn jump_start_and_retrace_with_jodah() {
    for name in ["Radical Idea", "Flame Jab"] {
        let s = setup((&["Jodah, Archmage Eternal"], &["Forest"]), (&[], &[name]));
        let mut t = buried(s, A, &[name]).start();
        t.to(Step::PrecombatMain);
        assert_eq!(prices(&t, name).len(), 2, "{:?}", prices(&t, name));
    }
}

/// Each time it is used it allows one more creature spell.
#[test]
#[ignore = "engine: once is counted for the permanent, not for the effect"]
fn serpents_soul_jar_twice() {
    let elf = "Llanowar Elves";
    let mut t = duel(
        (
            &["Serpent's Soul-Jar", "Voltaic Key", elf, elf],
            &["Doom Blade", "Doom Blade"],
        ),
        (&[], &[]),
    );
    t.to(Step::PrecombatMain);
    for _ in 0..2 {
        let victim = Target::Object(t.all_on_field(elf)[0]);
        t.cast_and_resolve(A, "Doom Blade", &[victim]);
    }
    assert!(!t.lives(elf));
    t.activate(A, "Serpent's Soul-Jar", &[]);
    t.resolve_all();
    t.cast_by(A, elf, "");
    t.resolve_all();
    assert!(t.lives(elf) && !t.castable(elf));
    let jar = t.target("Serpent's Soul-Jar");
    t.activate(A, "Voltaic Key", &[jar]);
    t.resolve_all();
    t.activate(A, "Serpent's Soul-Jar", &[]);
    t.resolve_all();
    t.give_priority(A);
    assert!(t.castable(elf));
}

/// A ruling: when Fire ripples into another Fire // Ice, Ice can be cast too.
#[test]
fn thrumming_stone_and_fire_ice() {
    let mut t = real(&["Thrumming Stone", "Fire // Ice", "Hill Giant"])
        .field(A, &lands_and(&["Thrumming Stone"]))
        .field(B, &["Hill Giant"])
        .hand(A, &["Fire // Ice"])
        .on_top(A, &["Hill Giant", "Fire // Ice"])
        .start();
    t.to(Step::PrecombatMain);
    let giant = t.target("Hill Giant");
    t.cast_by_at(A, "Fire", "", &[giant]);
    t.whatever();
    go_on(&mut t, |t| t.asked() == "may_cast");
    assert_eq!(t.options().len(), 3);
}

/// Rulings: the last ability exiles it, and a spell that destroys it is put
/// into the graveyard, because it is gone by then.
#[test]
fn festival_of_embers() {
    let field = ["Festival of Embers"];
    let mut t = duel((&field, &["Naturalize"]), (&[], &[]));
    t.activate(A, field[0], &[]);
    t.resolve_all();
    assert!(t.in_exile(field[0]));
    let mut t = duel((&field, &["Naturalize", "Doom Blade"]), (&["Hill Giant"], &[]));
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Doom Blade", &[giant]);
    assert!(t.in_exile("Doom Blade") && t.in_graveyard(B, "Hill Giant"));
    let festival = t.target(field[0]);
    t.cast_and_resolve(A, "Naturalize", &[festival]);
    assert!(t.in_exile(field[0]) && t.in_graveyard(A, "Naturalize"));
}

/// A ruling: the Adventure is exiled in its own way, so the creature can be
/// cast from exile.
#[test]
fn maestros_ascendancy_and_an_adventure() {
    let s = setup(
        (&["Maestros Ascendancy", "Hill Giant"], &[]),
        (&["Serra Angel"], &["Murderous Rider"]),
    );
    let mut t = buried(s, A, &["Murderous Rider"]).start();
    t.to(Step::PrecombatMain);
    let angel = t.target("Serra Angel");
    t.cast_by_at(A, "Swift End", "", &[angel]);
    t.whatever();
    assert!(!t.lives("Hill Giant"));
    t.resolve_all();
    assert!(!t.lives("Serra Angel") && t.in_exile("Murderous Rider"));
    t.give_priority(A);
    t.cast_by(A, "Murderous Rider", "");
    t.resolve_all();
    assert!(t.lives("Murderous Rider"));
}

/// Rulings: the card that is cast from the graveyard cannot be exiled to pay
/// for itself, and paying like this is collecting evidence.
#[test]
fn conspiracy_unraveler() {
    let field = ["Conspiracy Unraveler", "Kess, Dissident Mage", "Evidence Examiner"];
    for (more, ways) in [(vec!["Hill Giant", "Doom Blade"], 1), (vec!["Omniscience"], 2)] {
        let cards = ["Divination", "Omniscience", "Hill Giant", "Doom Blade"];
        let all = [&["Divination"], &more[..]].concat();
        let mut t = buried(setup((&field, &[]), (&[], &cards)), A, &all).start();
        t.to(Step::PrecombatMain);
        assert_eq!(prices(&t, "Divination").len(), ways, "{:?}", prices(&t, "Divination"));
        if ways == 2 {
            let last = prices(&t, "Divination").pop().unwrap();
            cast_for(&mut t, "Divination", &last);
            t.resolve_all();
            assert!(t.in_exile("Omniscience") && t.lives("Clue"));
        }
    }
}

/// Two of them allow two spells, also those without a mana cost. X is 0.
#[test]
fn as_foretold_twice() {
    let cards = ["As Foretold", "Ancestral Vision", "Blaze"];
    let mut t = real(&cards)
        .field(A, &["As Foretold", "As Foretold"])
        .hand(
            A,
            &["Ancestral Vision", "Ancestral Vision", "Ancestral Vision", "Blaze"],
        )
        .start();
    t.to(Step::PrecombatMain);
    assert!(!t.castable("Blaze"));
    for hand in [6, 8] {
        t.cast(A, "Ancestral Vision", &[Target::Player(A)]);
        t.resolve_all();
        assert_eq!(t.hand_size(A), hand);
        t.give_priority(A);
    }
    assert!(!t.castable("Ancestral Vision"));
}

/// A ruling: no third spell, not even while something resolves.
#[test]
fn fires_of_invention() {
    let mut t = duel(
        (&["Fires of Invention"], &["Divination", "Electrodominance", "Sol Ring"]),
        (&[], &[]),
    );
    t.to(Step::PrecombatMain);
    assert_eq!(prices(&t, "Divination").len(), 2);
    cast_for(&mut t, "Divination", "{0}");
    t.resolve_all();
    let last = prices(&t, "Electrodominance")[0].clone();
    cast_for(&mut t, "Electrodominance", &last);
    t.until(|t| t.game.stack().is_empty());
    assert!(!t.lives("Sol Ring"));
    t.give_priority(A);
    assert!(!t.castable("Sol Ring"));
}

/// Taxes are paid with mana, and half a card costs half of the life.
#[test]
fn citadel_and_thalia() {
    let field = ["Bolas's Citadel", "Thalia, Guardian of Thraben"];
    let mut t = real(&[
        "Bolas's Citadel",
        "Thalia, Guardian of Thraben",
        "Fire // Ice",
        "Hill Giant",
    ])
    .field(A, &lands_and(&field))
    .field(B, &["Hill Giant"])
    .on_top(A, &["Fire // Ice", "Fire // Ice"])
    .start();
    t.to(Step::PrecombatMain);
    let before = untapped(&t, A);
    let giant = t.target("Hill Giant");
    t.cast_by_at(A, "Ice", "", &[giant]);
    t.whatever();
    assert_eq!((t.life(A), before - untapped(&t, A)), (18, 1));
}

/// A creature with power 3 pays for X, too.
#[test]
fn natures_rhythm() {
    let s = setup((&["Hill Giant"], &[]), (&[], &["Nature's Rhythm", "Grave Titan"]));
    let mut t = buried(s, A, &["Nature's Rhythm"]).start();
    t.to(Step::PrecombatMain);
    let ways = prices(&t, "Nature's Rhythm");
    assert_eq!(ways.len(), 2);
    let with = t
        .options()
        .iter()
        .rfind(|c| matches!(c, Choice::CastAs { .. }))
        .unwrap()
        .clone();
    t.submit(with);
    go_on(&mut t, |t| t.asked() == "choose_x");
    let lands = untapped(&t, A) as u32 - 1;
    assert_eq!(x_values(&t).last(), Some(&(lands - 4 + 3)));
}

/// Two tokens of a legendary card can stay, because the legend rule is not for
/// Slivers then.
#[test]
fn sliver_gravemother() {
    let s = setup((&["Sliver Gravemother"], &[]), (&[], &["Sliver Hivelord"])).players(3);
    let mut t = buried(s, A, &["Sliver Hivelord"]).start();
    t.to(Step::PrecombatMain);
    let encore =
        |c: &&Choice| matches!(c, Choice::Activate { object, .. } if t.game.name(*object) == "Sliver Hivelord");
    let encore = t.options().iter().find(encore).unwrap().clone();
    t.submit(encore);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.all_on_field("Sliver Hivelord").len(), 2);
    go_on(&mut t, |t| t.game.turn() == 2);
    assert!(!t.lives("Sliver Hivelord"));
}

/// A ruling: with flash only for free, and for its cost only as usual.
#[test]
fn aluren_at_another_time() {
    let mut t = duel((&["Aluren"], &["Llanowar Elves"]), (&[], &[]));
    t.to(Step::PrecombatMain);
    assert_eq!(prices(&t, "Llanowar Elves").len(), 2);
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert_eq!(prices(&t, "Llanowar Elves"), ["{0}"]);
}
