//! The cards of the upload of January 1st in odd moments, by their rulings.

use crate::by_hand_more::*;
use crate::hand_written::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

const ME: Target = Target::Player(A);
const YOU: Target = Target::Player(B);

fn stack(t: &Table) -> usize {
    t.game.stack().len()
}

fn top(t: &Table) -> Target {
    Target::Object(t.game.stack().last().unwrap().id)
}

/// Answers for a spell or an ability that was just announced: this X, these
/// targets, and the first option of anything else.
fn announce(t: &mut Table, x: u32, targets: &[Target]) {
    let mut targets = targets.iter();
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

fn cast_for(t: &mut Table, p: PlayerId, name: &str, x: u32, targets: &[Target]) {
    t.give_priority(p);
    let card = t.in_hand(p, name);
    t.submit(Choice::Cast(card));
    announce(t, x, targets);
}

/// Activates the ability whose description has this text.
fn act(t: &mut Table, name: &str, text: &str, targets: &[Target]) {
    let all = t.activations(name);
    let one = all.iter().find(|c| t.game.describe(c).contains(text));
    let one = one.unwrap_or_else(|| panic!("{text}: {:?}", offered(t))).clone();
    t.submit(one);
    announce(t, 0, targets);
}

fn act_x(t: &mut Table, name: &str, x: u32, targets: &[Target]) {
    let one = t.activations(name)[0].clone();
    t.submit(one);
    announce(t, x, targets);
}

/// "If you don't control ..." is asked as it attacks: it doesn't trigger while
/// the Dog is there (rule 603.4).
#[test]
#[ignore = "card: it triggers, and asks only as it resolves"]
fn rufus_shinra_with_his_dog() {
    let mut t = duel((&["Rufus Shinra"], &[]), (&[], &[]));
    t.attack(&["Rufus Shinra"]);
    assert_eq!(stack(&t), 1);
    t.resolve_all();
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Rufus Shinra"]);
    assert_eq!((stack(&t), mine(&t, A, "Darkstar")), (0, 1));
}

/// Only a spell that was countered this way is copied.
#[test]
#[ignore = "card: the spell is copied all the same"]
fn psychic_rebuttal_cant_counter_it() {
    let mut s = setup_and((&[], &["Psychic Rebuttal"]), (&[], &["Exquisite Firecraft"]), &["Opt"]);
    for p in [A, B] {
        s.seat(p).graveyard = vec!["Opt".into(), "Opt".into()];
    }
    let mut t = s.start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Exquisite Firecraft", &[ME]);
    let spell = top(&t);
    t.cast(A, "Psychic Rebuttal", &[spell]);
    answer(&mut t, &["Yes", "player B", "Player 2"]);
    assert_eq!((t.life(A), t.life(B)), (16, 20));
}

/// It can be the creature that was sacrificed for it, and "another" is not the
/// one that came back.
#[test]
fn blood_for_bones() {
    for other in [true, false] {
        let mut s = setup_and((&["Hill Giant"], &["Blood for Bones"]), (&[], &[]), &["Storm Crow"]);
        if other {
            s.seat(A).graveyard = vec!["Storm Crow".into()];
        }
        let mut t = s.start();
        t.cast(A, "Blood for Bones", &[]);
        t.whatever();
        assert!(t.in_graveyard(A, "Hill Giant"));
        t.resolve();
        if !t.has_priority() {
            choose(&mut t, "Hill Giant");
        }
        finish(&mut t, true);
        assert!(t.lives("Hill Giant") && !t.holds(A, "Hill Giant"));
        assert_eq!(t.holds(A, "Storm Crow"), other);
    }
}

/// An opponent of your choice chooses the type, and it can stay tapped.
#[test]
fn callous_oppressor_of_three() {
    let mut t = setup_and((&[], &["Callous Oppressor"]), (&["Goblin Piker"], &[]), &["Hill Giant"])
        .players(3)
        .field(C, &["Hill Giant"])
        .start();
    t.cast(A, "Callous Oppressor", &[]);
    t.resolve();
    assert_eq!(t.asked_player(), A);
    t.submit(Choice::Player(C));
    assert_eq!(t.asked_player(), C);
    pick(&mut t, "Goblin");
    t.go_to_turn(4, Step::PrecombatMain);
    let (piker, giant) = (t.target("Goblin Piker"), t.target("Hill Giant"));
    let one = t.activations("Callous Oppressor").pop().unwrap();
    t.submit(one);
    assert!(!t.options().contains(&Choice::Target(piker)));
    if t.asked() == "choose_target" {
        t.submit(Choice::Target(giant));
    }
    t.resolve_all();
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
    t.until(|t| t.game.turn() == 7 && !t.has_priority());
    choose(&mut t, "Callous Oppressor");
    t.to(Step::PrecombatMain);
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
    t.until(|t| t.game.turn() == 10 && !t.has_priority());
    t.submit(Choice::Done);
    assert_eq!(mine(&t, C, "Hill Giant"), 1);
}

/// Lands that are exiled don't count, and with nothing else there is no second
/// ability.
#[test]
fn augusta_and_lands() {
    for (theirs, more) in [("Forest", 0), ("Opt", 1)] {
        let mut s = setup_and((&["Augusta, Order Returned"], &[]), (&[], &[]), &["Opt"]);
        s.seat(A).graveyard = vec!["Plains".into()];
        s.seat(B).graveyard = vec![theirs.into()];
        let mut t = s.start();
        t.attack(&["Augusta, Order Returned"]);
        t.resolve();
        t.whatever();
        assert_eq!(stack(&t), more);
        finish(&mut t, true);
        assert_eq!(t.pt("Augusta, Order Returned"), (1 + more as i32, 3 + more as i32));
    }
}

/// Copies for those that the ability could target: no black creature, and none
/// with protection from black.
#[test]
fn agrus_kos_and_nekrataal() {
    let mut t = duel(
        (
            &[
                "Agrus Kos, Eternal Soldier",
                "White Knight",
                "Black Knight",
                "Savannah Lions",
            ],
            &[],
        ),
        (&["Hill Giant"], &["Nekrataal"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Nekrataal", &[]);
    t.resolve();
    let kos = t.target("Agrus Kos, Eternal Soldier");
    t.submit(Choice::Target(kos));
    assert_eq!(stack(&t), 2);
    finish(&mut t, true);
    assert!(!t.lives("Agrus Kos, Eternal Soldier") && !t.lives("Savannah Lions"));
    assert!(t.lives("White Knight") && t.lives("Black Knight") && t.lives("Hill Giant"));
}

/// What can't be put there stays on the library, and what you don't want too.
#[test]
fn arbiter_of_the_ideal_without_a_permanent() {
    for card in ["Opt", "Hill Giant"] {
        let mut t = setup_and(
            (&["Arbiter of the Ideal"], &["Vitalize"]),
            (&[], &[]),
            &["Opt", "Hill Giant"],
        )
        .on_top(A, &[card])
        .start();
        t.attack(&["Arbiter of the Ideal"]);
        t.to(Step::PostcombatMain);
        t.cast(A, "Vitalize", &[]);
        answer(&mut t, &[]);
        assert!(!t.lives("Hill Giant"));
        let first = t.game.player(A).library.last().copied().unwrap();
        let other = t.game.player(A).library[0];
        let names = [t.game.name(first).to_string(), t.game.name(other).to_string()];
        assert!(names.contains(&card.to_string()), "{names:?}");
        assert_eq!(counters(&t, "Arbiter of the Ideal", "manifestation"), 0);
    }
}

/// Without your enchantment nothing is exiled, and as it leaves the other
/// thing is back at once.
#[test]
fn calix_without_the_enchantment() {
    for late in [false, true] {
        let mut t = duel(
            (&["Calix, Destiny's Hand", "Glorious Anthem"], &[]),
            (&["Hill Giant"], &["Disenchant"]),
        );
        let (giant, anthem) = (t.target("Hill Giant"), t.target("Glorious Anthem"));
        act(&mut t, "Calix, Destiny's Hand", "-3", &[giant, anthem]);
        if late {
            t.resolve();
            assert!(t.in_exile("Hill Giant"));
        }
        t.cast(B, "Disenchant", &[anthem]);
        t.resolve();
        assert!(t.lives("Hill Giant"));
        t.resolve_all();
        assert!(t.lives("Hill Giant"));
    }
}

/// One land and one spell each turn, from any graveyard, if they were milled
/// this turn.
#[test]
fn coram_once_each() {
    let cards = ["Hill Giant", "Opt", "Forest", "Forest", "Storm Crow", "Savannah Lions"];
    let mut s = setup_and((&["Coram, the Undertaker"], &["Mind Sculpt"]), (&[], &[]), &cards).on_top(B, &cards[..5]);
    s.seat(B).graveyard = vec!["Savannah Lions".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Mind Sculpt", &[YOU]);
    assert!(says(&t, "Cast Hill Giant") && !says(&t, "Savannah Lions"));
    assert!(says(&t, "Play Forest"));
    pick(&mut t, "Play Forest");
    assert!(!says(&t, "Play Forest") && says(&t, "Cast Hill Giant"));
    cast_from_anywhere(&mut t, "Hill Giant");
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
    assert!(!says(&t, "Cast Storm Crow") && !says(&t, "Cast Opt"));
}

/// The player who controlled it chooses, and the chosen one gets it out of its
/// owner's graveyard.
#[test]
fn endless_whispers_of_three() {
    let mut t = setup((&["Endless Whispers"], &["Threaten", "Murder"]), (&["Hill Giant"], &[]))
        .players(3)
        .field(C, &[])
        .start();
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Threaten", &[giant]);
    t.cast_and_resolve(A, "Murder", &[giant]);
    assert_eq!((t.asked_player(), t.options().len()), (A, 2));
    t.submit(at(C));
    t.resolve_all();
    assert!(t.in_graveyard(B, "Hill Giant"));
    t.to(Step::End);
    t.resolve_all();
    assert_eq!(mine(&t, C, "Hill Giant"), 1);
}

/// It waits for the end step of the chosen player, and is about that turn.
#[test]
fn faramir_of_three() {
    for (chosen, victim, soldiers) in [(C, A, 3), (C, B, 0), (B, A, 0)] {
        let mut t = setup_and((&["Faramir, Prince of Ithilien"], &[]), (&[], &[]), &["Hill Giant"])
            .players(3)
            .field(C, &["Hill Giant"])
            .start();
        t.to(Step::End);
        t.resolve();
        t.submit(Choice::Player(chosen));
        let hand = t.hand_size(A);
        t.go_to_turn(3, Step::Upkeep);
        let drawn = t.hand_size(A) - hand;
        assert_eq!((mine(&t, A, "Human Soldier"), drawn), (0, (chosen == B) as usize));
        t.go_to_turn(3, Step::PrecombatMain);
        t.attack_what(Target::Player(victim), &["Hill Giant"]);
        t.go_to_turn(4, Step::Upkeep);
        assert_eq!(mine(&t, A, "Human Soldier"), soldiers);
        assert_eq!(t.hand_size(A) - hand, (soldiers == 0) as usize);
    }
}

/// The same with the next upkeep of the targeted opponent.
#[test]
fn plague_reaver_of_three() {
    let mut t = setup((&["Plague Reaver"], &["Opt", "Opt"]), (&[], &[]))
        .players(3)
        .start();
    t.activate(A, "Plague Reaver", &[Target::Player(C)]);
    t.whatever();
    t.resolve_all();
    assert!(t.in_graveyard(A, "Plague Reaver"));
    t.go_to_turn(2, Step::Draw);
    assert!(!t.lives("Plague Reaver"));
    t.go_to_turn(3, Step::Draw);
    assert_eq!(mine(&t, C, "Plague Reaver"), 1);
}

/// An opponent chooses, and a kind that isn't there is left out.
#[test]
fn guided_passage_without_a_land() {
    let cards = ["Hill Giant", "Storm Crow", "Opt"];
    let mut s = setup_and((&[], &["Guided Passage"]), (&[], &[]), &cards).players(3);
    s.seat(A).library = cards.map(String::from).to_vec();
    let mut t = s.start();
    t.cast(A, "Guided Passage", &[]);
    t.resolve();
    assert_eq!(t.asked_player(), A);
    t.submit(Choice::Player(C));
    assert_eq!(t.asked_player(), C);
    choose(&mut t, "Storm Crow");
    finish(&mut t, true);
    assert!(t.holds(A, "Storm Crow") && t.holds(A, "Opt") && !t.holds(A, "Hill Giant"));
}

/// Cards with two faces can't be turned face down (rule 701.27b and ruling).
#[test]
fn ixidron_and_two_faces() {
    let mut t = duel(
        (&["Hill Giant", "Delver of Secrets"], &["Ixidron"]),
        (&["Storm Crow"], &[]),
    );
    t.cast_and_resolve(A, "Ixidron", &[]);
    assert!(t.lives("Delver of Secrets") && !t.lives("Hill Giant"));
    assert_eq!(t.pt("Ixidron"), (2, 2));
}

/// Only an artifact card that was exiled from the graveyard is copied.
#[test]
fn leonardo_da_vinci_discards() {
    for (card, rest, thopters) in [
        ("Hill Giant", false, 0),
        ("Juggernaut", false, 1),
        ("Juggernaut", true, 0),
    ] {
        let mut field = vec!["Leonardo da Vinci"];
        if rest {
            field.push("Rest in Peace");
        }
        let mut t = duel((&field, &[card]), (&[], &[]));
        act(&mut t, "Leonardo da Vinci", "{T}", &[]);
        t.resolve();
        choose(&mut t, card);
        finish(&mut t, true);
        assert_eq!(mine(&t, A, "Juggernaut"), thopters, "{card} {rest}");
        if thopters == 1 {
            assert_eq!(t.pt("Juggernaut"), (0, 2));
            assert!(t.in_exile("Juggernaut"));
        }
    }
}

/// Several targets are all right if they are all the same Golem.
#[test]
fn precursor_golem_and_three_targets() {
    let mut t = duel(
        (&[], &["Precursor Golem", "Seeds of Strength", "Seeds of Strength"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Precursor Golem", &[]);
    let golem = t.target("Precursor Golem");
    let token = Target::Object(t.all_on_field("Golem")[0]);
    t.cast(A, "Seeds of Strength", &[golem, golem, token]);
    assert_eq!(stack(&t), 1);
    t.resolve_all();
    assert_eq!(t.pt("Precursor Golem"), (5, 5));
    t.cast(A, "Seeds of Strength", &[golem, golem, golem]);
    assert_eq!(stack(&t), 2);
    finish(&mut t, true);
    assert_eq!(t.pt("Precursor Golem"), (8, 8));
    let power = |id: &ObjectId| t.game.characteristics(*id).unwrap().power.unwrap();
    let mut all: Vec<i32> = t.all_on_field("Golem").iter().map(power).collect();
    all.sort();
    assert_eq!(all, [6, 7]);
}

/// The power of the attacking creature counts, not that of Tadeas, and it is
/// asked as blockers are declared.
#[test]
fn tadeas_and_a_spider() {
    for growth in [false, true] {
        let mut t = duel(
            (&["Tadeas, Juniper Ascendant", "Giant Spider"], &["Giant Growth"]),
            (&["Hill Giant", "Grizzly Bears"], &[]),
        );
        t.attack(&["Giant Spider"]);
        t.resolve_all();
        let spider = t.target("Giant Spider");
        assert!(!t.object("Giant Spider").tapped);
        if growth {
            t.cast_and_resolve(A, "Giant Growth", &[spider]);
        }
        assert_eq!(blockable(&mut t, "Hill Giant").is_empty(), !growth);
        assert!(!blockable(&mut t, "Grizzly Bears").is_empty());
    }
}

/// The opponent may choose a pile without a card.
#[test]
fn truth_or_tale_and_an_empty_pile() {
    let cards = ["Hill Giant", "Opt", "Storm Crow", "Forest", "Island"];
    let mut t = setup_and((&[], &["Truth or Tale"]), (&[], &[]), &cards)
        .on_top(A, &cards)
        .start();
    t.cast(A, "Truth or Tale", &[]);
    t.resolve();
    assert_eq!(t.asked_player(), A);
    t.submit(Choice::Done);
    assert_eq!(t.asked_player(), B);
    let options = offered(&t);
    assert_eq!(options.len(), 2, "{options:?}");
    let hand = t.hand_size(A);
    let size = t.game.player(A).library.len();
    let empty = options.iter().position(|o| !o.contains("Hill Giant")).unwrap();
    t.submit(t.options()[empty].clone());
    finish(&mut t, true);
    assert_eq!((t.hand_size(A), t.game.player(A).library.len()), (hand, size));
}

/// A card that is neither cast nor put into the hand stays in exile (ruling).
#[test]
#[ignore = "card: it goes to the bottom of the library"]
fn invasion_of_alara_and_no_spell() {
    let cards = ["Forest", "Hill Giant", "Storm Crow", "Opt"];
    let mut t = setup_and((&[], &["Invasion of Alara"]), (&[], &[]), &cards)
        .on_top(A, &cards)
        .start();
    t.cast_and_resolve(A, "Invasion of Alara", &[]);
    assert!(
        says(&t, "Cast Hill Giant") && says(&t, "Cast Storm Crow"),
        "{:?}",
        offered(&t)
    );
    t.submit(Choice::No);
    t.whatever();
    assert!(!t.lives("Hill Giant"));
    let exiled = t.in_exile("Hill Giant") as u32 + t.in_exile("Storm Crow") as u32;
    let held = t.holds(A, "Hill Giant") as u32 + t.holds(A, "Storm Crow") as u32;
    assert_eq!((exiled, held), (1, 1));
    assert!(!t.in_exile("Forest"));
}

/// If it is gone before its first ability resolves, they never come back.
#[test]
fn detention_sphere_gone_early() {
    let mut t = duel(
        (&[], &["Detention Sphere"]),
        (&["Hill Giant", "Hill Giant"], &["Disenchant"]),
    );
    t.cast(A, "Detention Sphere", &[]);
    t.resolve();
    let giant = Target::Object(t.all_on_field("Hill Giant")[0]);
    t.submit(Choice::Target(giant));
    let sphere = t.target("Detention Sphere");
    t.cast(B, "Disenchant", &[sphere]);
    finish(&mut t, true);
    assert!(!t.lives("Detention Sphere") && !t.lives("Hill Giant"));
    assert!(t.in_exile("Hill Giant"));
}

/// Without its target it stays untapped, and if it never had one it taps.
#[test]
fn dragon_turtle() {
    for target in [Some(false), Some(true), None] {
        let mut t = duel((&[], &["Dragon Turtle"]), (&["Hill Giant"], &["Unsummon"]));
        let giant = t.target("Hill Giant");
        t.cast(A, "Dragon Turtle", &[]);
        t.resolve();
        t.submit(target.map_or(Choice::Done, |_| Choice::Target(giant)));
        if target == Some(true) {
            t.cast(B, "Unsummon", &[giant]);
        }
        t.resolve_all();
        let turtle = |t: &Table| t.object("Dragon Turtle").tapped;
        assert_eq!(turtle(&t), target != Some(true));
        t.go_to_turn(2, Step::PrecombatMain);
        if target != Some(true) {
            assert_eq!(t.object("Hill Giant").tapped, target.is_some());
            t.go_to_turn(3, Step::PrecombatMain);
            assert!(turtle(&t));
            t.go_to_turn(5, Step::PrecombatMain);
            assert!(!turtle(&t));
        }
    }
}

/// Every other nontoken permanent that leaves with Genku counts, and there are
/// only three kinds of tokens.
#[test]
fn genku_and_four_at_once() {
    let field = [
        "Genku, Future Shaper",
        "Hill Giant",
        "Storm Crow",
        "Memnite",
        "Savannah Lions",
    ];
    let mut t = duel((&field, &["Evacuation"]), (&["Grizzly Bears"], &[]));
    t.cast_and_resolve(A, "Evacuation", &[]);
    while !t.has_priority() || stack(&t) > 0 {
        t.resolve_all();
        t.whatever();
    }
    let made = ["Fox", "Moonfolk", "Rat"].map(|n| mine(&t, A, n));
    assert_eq!(made, [1, 1, 1]);
}

/// Both see each other if they arrive together, and what came before.
#[test]
fn geralf_and_two_zombies() {
    let mut t = duel(
        (
            &["Geralf, the Fleshwright"],
            &["Moan of the Unhallowed", "Moan of the Unhallowed"],
        ),
        (&[], &[]),
    );
    let sizes = |t: &Table, name: &str| {
        let mut all: Vec<_> = t
            .all_on_field(name)
            .iter()
            .map(|z| t.game.characteristics(*z).unwrap().power)
            .collect();
        all.sort();
        all
    };
    t.cast_and_resolve(A, "Moan of the Unhallowed", &[]);
    assert_eq!(sizes(&t, "Zombie"), [Some(3), Some(3)]);
    t.cast(A, "Moan of the Unhallowed", &[]);
    t.resolve();
    t.resolve();
    assert_eq!(sizes(&t, "Zombie Rogue"), [Some(4)]);
    t.resolve_all();
    assert_eq!(sizes(&t, "Zombie"), [Some(3), Some(3), Some(6), Some(6)]);
}

/// The power is compared after the first mode has exiled the biggest creature.
#[test]
fn getaway_glamer_with_both() {
    for both in [true, false] {
        let mut t = duel((&[], &["Getaway Glamer"]), (&["Craw Wurm", "Hill Giant"], &[]));
        let (wurm, giant) = (t.target("Craw Wurm"), t.target("Hill Giant"));
        let card = t.in_hand(A, "Getaway Glamer");
        t.submit(Choice::Cast(card));
        let mut targets = if both { vec![giant, wurm] } else { vec![giant] };
        while !t.has_priority() {
            let c = match t.asked().as_str() {
                "choose_target" => Choice::Target(targets.pop().unwrap()),
                "pay_mana" => Choice::AutoPay,
                "choose_mode" if t.options().contains(&Choice::Mode(0)) && both => Choice::Mode(0),
                "choose_mode" if t.options().contains(&Choice::Mode(1)) => Choice::Mode(1),
                _ => Choice::Done,
            };
            t.submit(c);
        }
        t.resolve_all();
        assert_eq!((t.lives("Craw Wurm"), t.lives("Hill Giant")), (!both, !both));
        t.to(Step::End);
        t.resolve_all();
        assert!(t.lives("Craw Wurm"));
    }
}

/// Damage of a red creature isn't stopped by protection from red, but it still
/// can't be the target of red spells.
#[test]
#[ignore = "card: nothing happens to permanents, only to spells"]
fn ghostly_flame_and_protection() {
    for flame in [false, true] {
        let field: &[&str] = if flame {
            &["Hill Giant", "Ghostly Flame"]
        } else {
            &["Hill Giant"]
        };
        let mut t = duel((field, &["Shock"]), (&["Silver Knight"], &[]));
        let knight = t.target("Silver Knight");
        let shock = t.in_hand(A, "Shock");
        t.submit(Choice::Cast(shock));
        assert!(!t.options().contains(&Choice::Target(knight)));
        t.submit(Choice::Target(YOU));
        t.whatever();
        t.resolve_all();
        t.attack(&["Hill Giant"]);
        t.block(&[("Silver Knight", "Hill Giant")]);
        t.to(Step::PostcombatMain);
        assert_eq!(t.lives("Silver Knight"), !flame);
    }
}

/// Its controller searches even if it can't be sacrificed (ruling).
#[test]
fn arcum_dagsson_and_sigarda() {
    let mut t = setup_and(
        (&["Arcum Dagsson"], &[]),
        (&["Ornithopter", "Sigarda, Host of Herons"], &[]),
        &["Sol Ring"],
    )
    .on_top(B, &["Pebble", "Sol Ring"])
    .start();
    let bird = t.target("Ornithopter");
    t.activate(A, "Arcum Dagsson", &[bird]);
    t.resolve();
    assert_eq!(t.asked_player(), B);
    finish(&mut t, true);
    assert!(t.lives("Ornithopter"));
    assert_eq!(mine(&t, B, "Sol Ring"), 1);
}

/// Its own replacement may be applied first, and then the other has nothing to
/// replace any more (ruling).
#[test]
#[ignore = "engine: whichever permanent is older exiles it, and its controller isn't asked"]
fn darigaaz_and_vren() {
    for (me, turn) in [(A, 7), (B, 8)] {
        let dragon = (&["Darigaaz Reincarnated"][..], &[][..]);
        let rat = (&["Vren, the Relentless"][..], &["Murder"][..]);
        let (mut t, you) = match me == A {
            true => (duel(dragon, rat), B),
            false => (duel(rat, dragon), A),
        };
        let dragon = t.target("Darigaaz Reincarnated");
        t.cast(you, "Murder", &[dragon]);
        t.resolve();
        t.whatever();
        t.go_to_turn(turn, Step::PrecombatMain);
        assert!(t.lives("Darigaaz Reincarnated"), "{me:?}");
    }
}

/// It has to be the same Edgar as the ability resolves.
#[test]
fn edgar_markov_goes_home() {
    for gone in [true, false] {
        let mut t = setup((&["Edgar Markov"], &["Vampire Nighthawk"]), (&[], &["Murder"]))
            .field(A, &[&["Edgar Markov"][..], &["Swamp"; 4]].concat())
            .start();
        t.cast(A, "Vampire Nighthawk", &[]);
        assert_eq!(stack(&t), 2);
        if gone {
            let edgar = t.target("Edgar Markov");
            t.cast(B, "Murder", &[edgar]);
            t.resolve();
        }
        finish(&mut t, true);
        assert_eq!(mine(&t, A, "Vampire"), !gone as usize);
    }
}

/// It dies of the same damage, and still saves its player (ruling).
#[test]
fn exquisite_archangel_dies_with_you() {
    let mut t = setup((&["Exquisite Archangel"], &[]), (&[], &["Hurricane"]))
        .life(A, 5)
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    cast_for(&mut t, B, "Hurricane", 6, &[]);
    t.resolve();
    t.whatever();
    assert!(!t.game.result().is_some());
    assert_eq!((t.life(A), t.life(B)), (20, 14));
    assert!(!t.lives("Exquisite Archangel"));
}

/// Who can't lose isn't saved.
#[test]
fn exquisite_archangel_has_nothing_to_do() {
    let mut t = setup(
        (&["Exquisite Archangel", "Platinum Angel"], &[]),
        (&[], &["Lightning Bolt"]),
    )
    .life(A, 2)
    .start();
    t.cast_and_resolve(B, "Lightning Bolt", &[ME]);
    assert_eq!(t.life(A), -1);
    assert!(t.lives("Exquisite Archangel"));
}

/// Ten damage to both of them: seven life are left, and no Wurm.
#[test]
fn elderscale_wurm_dies_with_it() {
    let mut t = setup((&["Elderscale Wurm"], &[]), (&[], &["Earthquake"]))
        .life(A, 10)
        .field(B, &["Mountain"; 12])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    cast_for(&mut t, B, "Earthquake", 10, &[]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (7, 10));
    assert!(!t.lives("Elderscale Wurm"));
}

/// Nothing gets into the graveyard, so it never stops. And the creature comes
/// even if the Helm is gone.
#[test]
fn helm_of_obedience() {
    let mut t = setup_and(
        (&["Helm of Obedience", "Leyline of the Void"], &[]),
        (&[], &[]),
        &["Hill Giant"],
    )
    .on_top(B, &["Pebble", "Hill Giant"])
    .start();
    act_x(&mut t, "Helm of Obedience", 1, &[YOU]);
    t.resolve_all();
    assert_eq!(t.game.player(B).library.len(), 0);
    assert!(t.in_exile("Hill Giant") && t.lives("Helm of Obedience"));

    let mut t = setup_and((&["Helm of Obedience"], &[]), (&[], &["Disenchant"]), &["Hill Giant"])
        .on_top(B, &["Pebble", "Hill Giant"])
        .start();
    act_x(&mut t, "Helm of Obedience", 3, &[YOU]);
    let helm = t.target("Helm of Obedience");
    t.cast(B, "Disenchant", &[helm]);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
}

/// From exile if that is where it went, and with the power that Grenzo had.
#[test]
fn grenzo_gone_or_with_a_leyline() {
    for (leyline, killed) in [(true, false), (false, true), (true, true)] {
        let field: &[&str] = if leyline { &["Leyline of the Void"] } else { &[] };
        let mut s = setup_and(
            (&[], &["Grenzo, Dungeon Warden"]),
            (field, &["Murder"]),
            &["Hill Giant"],
        );
        s.seat(A).library.push("Hill Giant".into());
        let mut t = s.start();
        cast_for(&mut t, A, "Grenzo, Dungeon Warden", 1, &[]);
        t.resolve_all();
        t.activate(A, "Grenzo, Dungeon Warden", &[]);
        if killed {
            let grenzo = t.target("Grenzo, Dungeon Warden");
            t.cast(B, "Murder", &[grenzo]);
        }
        t.resolve_all();
        assert_eq!(mine(&t, A, "Hill Giant"), 1, "{leyline} {killed}");
    }
}

/// Its toughness counts if that is what deals damage, and its real power for
/// anything else.
#[test]
fn loot_and_doran() {
    for (field, life, other) in [
        (&["Loot, the Anomaly"][..], 18, 18),
        (&["Loot, the Anomaly", "Doran, the Siege Tower"], 16, 16),
    ] {
        let mut t = duel((field, &["Fling"]), (&[], &[]));
        t.attack(&["Loot, the Anomaly"]);
        t.to(Step::PostcombatMain);
        assert_eq!(t.life(B), life);
        t.cast(A, "Fling", &[YOU]);
        if !t.has_priority() {
            choose(&mut t, "Loot, the Anomaly");
            t.whatever();
        }
        t.resolve_all();
        assert_eq!(t.life(B), other);
    }
}

/// A planeswalker is no player.
#[test]
fn master_of_cruelties_at_a_planeswalker() {
    let mut t = duel((&["Master of Cruelties"], &[]), (&["Jace Beleren"], &[]));
    let jace = t.target("Jace Beleren");
    t.attack_what(jace, &["Master of Cruelties"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), counters(&t, "Jace Beleren", "loyalty")), (20, 2));
}

/// Each time it was marked makes one Spirit, and the card comes back once.
#[test]
fn kaya_marks_it_twice() {
    let mut t = duel((&["Kaya the Inexorable", "Hill Giant"], &["Murder"]), (&[], &[]));
    let giant = t.target("Hill Giant");
    for turn in [1, 3] {
        t.go_to_turn(turn, Step::PrecombatMain);
        act(&mut t, "Kaya the Inexorable", "+1", &[giant]);
        t.resolve_all();
    }
    t.cast_and_resolve(A, "Murder", &[giant]);
    finish(&mut t, true);
    assert!(t.holds(A, "Hill Giant"));
    assert_eq!(mine(&t, A, "Spirit"), 2);
}

/// Grist that died in response doesn't come back.
#[test]
fn grist_gone_in_response() {
    for killed in [true, false] {
        let field = ["Grist, Voracious Larva", "Vengeful Dead"];
        let mut s = setup_and((&field, &[]), (&[], &["Shock"]), &["Gravecrawler"]);
        s.seat(A).graveyard = vec!["Gravecrawler".into()];
        let mut t = s.start();
        cast_from_anywhere(&mut t, "Gravecrawler");
        t.whatever();
        t.resolve();
        assert_eq!(stack(&t), 1);
        if killed {
            let grist = t.target("Grist, Voracious Larva");
            t.cast(B, "Shock", &[grist]);
        }
        finish(&mut t, true);
        assert_eq!(t.lives("Grist, the Plague Swarm"), !killed);
        assert_eq!(t.in_graveyard(A, "Grist, Voracious Larva"), killed);
    }
}

/// Another creature with the same name counts, whoever controls it.
#[test]
fn pirated_copy_of_their_creature() {
    let mut t = duel((&[], &["Pirated Copy"]), (&["Hill Giant"], &[]));
    let giant = t.on_field("Hill Giant");
    t.cast(A, "Pirated Copy", &[]);
    t.resolve();
    t.submit(Choice::Object(giant));
    t.whatever();
    t.resolve_all();
    t.go_to_turn(2, Step::PrecombatMain);
    let hand = t.hand_size(A);
    t.go_to_attackers();
    t.submit(Choice::Attack {
        attacker: giant,
        defender: ME,
    });
    if t.asked() == "declare_attackers" {
        t.submit(Choice::Done);
    }
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(A), t.hand_size(A)), (17, hand + 1));
}

/// Both things happen if you have as much life as the other player.
#[test]
fn preacher_of_the_schism_and_as_much_life() {
    for (mine_, theirs, token, card) in [(20, 20, 1, 1), (21, 20, 0, 1), (19, 20, 1, 0)] {
        let mut t = setup((&["Preacher of the Schism"], &[]), (&[], &[]))
            .life(A, mine_)
            .life(B, theirs)
            .start();
        let hand = t.hand_size(A);
        t.attack(&["Preacher of the Schism"]);
        t.resolve_all();
        assert_eq!((mine(&t, A, "Vampire"), t.hand_size(A) - hand), (token, card));
        assert_eq!(t.life(A), mine_ - card as i32);
    }
}

/// The sacrificed card comes from any graveyard, under your control.
#[test]
fn rescue_from_the_underworld_of_their_creature() {
    let mut s = setup_and(
        (&[], &["Threaten", "Rescue from the Underworld"]),
        (&["Hill Giant"], &[]),
        &["Storm Crow"],
    );
    s.seat(A).graveyard = vec!["Storm Crow".into()];
    let mut t = s.start();
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Threaten", &[giant]);
    let crow = dead(&t, A, "Storm Crow");
    t.cast(A, "Rescue from the Underworld", &[crow]);
    t.whatever();
    assert!(t.in_graveyard(B, "Hill Giant"));
    t.resolve_all();
    assert!(t.in_exile("Rescue from the Underworld"));
    t.go_to_turn(3, Step::Draw);
    assert_eq!((mine(&t, A, "Hill Giant"), mine(&t, A, "Storm Crow")), (1, 1));
}

/// Wither damage puts no counters on it, and it isn't marked either.
#[test]
fn blossombind_and_wither() {
    let mut t = duel(
        (&["Hill Giant"], &["Blossombind"]),
        (&["Boggart Ram-Gang"], &["Puncture Bolt"]),
    );
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Blossombind", &[giant]);
    t.cast_and_resolve(B, "Puncture Bolt", &[giant]);
    assert!(t.lives("Hill Giant"));
    assert_eq!(t.pt("Hill Giant"), (3, 3));
}

/// Twice as negative each time.
#[test]
#[ignore = "card: a power below zero isn't doubled"]
fn exponential_growth_below_zero() {
    let mut t = duel((&["Loot, the Anomaly"], &["Exponential Growth"]), (&[], &[]));
    let loot = t.target("Loot, the Anomaly");
    cast_for(&mut t, A, "Exponential Growth", 2, &[loot]);
    t.resolve_all();
    assert_eq!(t.pt("Loot, the Anomaly").0, -8);
}

/// An exiled token is no card, so it isn't the third one.
#[test]
fn etrata_and_a_token() {
    let mut t = duel(
        (&["Etrata, the Silencer"], &["Etrata, the Silencer"; 3]),
        (&["Hill Giant", "Storm Crow", "Grizzly Bears"], &["Raise the Alarm"]),
    );
    t.cast_and_resolve(B, "Raise the Alarm", &[]);
    for (turn, name) in [
        (1, "Hill Giant"),
        (3, "Storm Crow"),
        (5, "Soldier"),
        (7, "Grizzly Bears"),
    ] {
        assert!(!t.game.result().is_some());
        t.go_to_turn(turn, Step::PrecombatMain);
        t.attack(&["Etrata, the Silencer"]);
        t.until(|t| t.asked() == "choose_target" || t.game.result().is_some());
        choose(&mut t, name);
        t.resolve_all();
        if turn < 7 {
            assert!(!t.lives("Etrata, the Silencer"), "{turn}");
            t.to(Step::PostcombatMain);
            t.cast_and_resolve(A, "Etrata, the Silencer", &[]);
        }
    }
    assert!(t.game.result().is_some());
}

/// It was cast before it was there: the next spell is the second one.
#[test]
fn plan_for_all_outcomes_is_the_first() {
    let mut t = duel((&[], &["Plan for All Outcomes", "Opt", "Opt"]), (&[], &[]));
    t.cast(A, "Plan for All Outcomes", &[]);
    finish(&mut t, true);
    t.cast(A, "Opt", &[]);
    assert_eq!(stack(&t), 1);
    finish(&mut t, true);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(A, "Opt", &[]);
    assert_eq!(stack(&t), 2);
    finish(&mut t, true);
    assert_eq!(t.all_on_field("Jace").len(), 1);
}

/// A power that the card itself counts out is known on the stack, and counters
/// that it will enter with are not there yet.
#[test]
fn sarkhans_unsealing_and_other_powers() {
    let mut t = duel(
        (&["Sarkhan's Unsealing"], &["Maro", "Opt", "Opt", "Opt", "Endless One"]),
        (&[], &[]),
    );
    cast_for(&mut t, A, "Maro", 0, &[YOU]);
    assert_eq!(stack(&t), 2);
    t.resolve();
    assert_eq!(t.life(B), 16);
    t.resolve_all();
    cast_for(&mut t, A, "Endless One", 4, &[]);
    assert_eq!(stack(&t), 1);
}

/// The chosen player's graveyard is gone with that player, and so is it.
#[test]
fn sewer_nemesis_of_three() {
    let mut t = setup_and((&[], &["Sewer Nemesis"]), (&[], &[]), &["Opt"]).players(3);
    t.seat(C).graveyard = vec!["Opt".into(), "Opt".into(), "Opt".into()];
    t.seat(C).hand = vec!["Opt".into()];
    let mut t = t.start();
    t.cast(A, "Sewer Nemesis", &[]);
    t.resolve();
    t.submit(Choice::Player(C));
    assert_eq!(t.pt("Sewer Nemesis"), (3, 3));
    t.cast(C, "Opt", &[]);
    t.resolve();
    assert_eq!(t.pt("Sewer Nemesis"), (4, 4));
    finish(&mut t, true);
    assert_eq!(t.pt("Sewer Nemesis"), (5, 5));
    t.leave(C);
    assert!(!t.lives("Sewer Nemesis"));
}

/// Damage stops at one life while you have a creature, and nothing else does.
#[test]
fn serras_emblem() {
    for card in ["Searing Spear", "Bump in the Night"] {
        let mut t = setup(
            (&["Serra the Benevolent", "Memnite"], &[]),
            (&[], &[card, card, "Shock"]),
        )
        .life(A, 4)
        .start();
        for turn in [1, 3] {
            t.go_to_turn(turn, Step::PrecombatMain);
            act(&mut t, "Serra the Benevolent", "+2", &[]);
            t.resolve_all();
        }
        t.go_to_turn(5, Step::PrecombatMain);
        act(&mut t, "Serra the Benevolent", "-6", &[]);
        t.resolve_all();
        t.go_to_turn(6, Step::PrecombatMain);
        t.cast_and_resolve(B, card, &[ME]);
        assert_eq!(t.life(A), 1);
        t.cast_and_resolve(B, card, &[ME]);
        assert_eq!(t.game.result().is_some(), card == "Bump in the Night");
        if card == "Searing Spear" {
            let memnite = t.target("Memnite");
            t.cast_and_resolve(B, "Shock", &[memnite]);
            assert!(t.game.result().is_none());
        }
    }
}

/// It is about creatures of opponents, whoever attacks them.
#[test]
fn sidar_kondo_of_three() {
    let mut t = setup_and(
        (&["Sidar Kondo of Jamuraa"], &[]),
        (&["Hill Giant", "Giant Spider", "Storm Crow"], &[]),
        &["Grizzly Bears"],
    )
    .players(3)
    .field(C, &["Grizzly Bears"])
    .start();
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack_what(YOU, &["Grizzly Bears"]);
    t.go_to_blockers();
    let can: Vec<String> = offered(&t);
    let blocks = |name: &str| can.iter().any(|o| o.contains(name));
    assert!(
        !blocks("Hill Giant") && blocks("Giant Spider") && blocks("Storm Crow"),
        "{can:?}"
    );
}

/// Two of them are for the same next creature.
#[test]
fn savage_summoning_twice() {
    let mut t = duel(
        (
            &[],
            &["Savage Summoning", "Savage Summoning", "Hill Giant", "Storm Crow"],
        ),
        (&[], &["Cancel", "Cancel"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(A);
    assert!(!t.castable("Hill Giant"));
    t.cast(A, "Savage Summoning", &[]);
    let spell = top(&t);
    t.cast(B, "Cancel", &[spell]);
    t.resolve_all();
    t.cast_and_resolve(A, "Savage Summoning", &[]);
    t.cast(A, "Hill Giant", &[]);
    let spell = top(&t);
    t.cast(B, "Cancel", &[spell]);
    t.resolve_all();
    assert_eq!(t.pt("Hill Giant"), (5, 5));
    t.give_priority(A);
    assert!(!t.castable("Storm Crow"));
}

/// As another Dragon it doesn't have this ability any more.
#[test]
fn scion_of_the_ur_dragon() {
    let mut t = setup_and((&["Scion of the Ur-Dragon"], &[]), (&[], &[]), &["Shivan Dragon"])
        .on_top(A, &["Pebble", "Shivan Dragon"])
        .start();
    t.activate(A, "Scion of the Ur-Dragon", &[]);
    t.activate(A, "Scion of the Ur-Dragon", &[]);
    t.resolve();
    choose(&mut t, "Shivan Dragon");
    t.whatever();
    assert_eq!(t.pt("Shivan Dragon"), (5, 5));
    assert!(t.in_graveyard(A, "Shivan Dragon"));
    finish(&mut t, true);
    assert!(t.lives("Shivan Dragon"));
    assert_eq!(t.activations("Shivan Dragon").len(), 1);
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.lives("Scion of the Ur-Dragon"));
}

/// What arrives between the two damage steps hits in the second one, also with
/// first strike, and with double strike just once (rule 510.4 and ruling).
#[test]
fn shark_shredder_brings_a_knight() {
    for (name, life) in [("White Knight", 14), ("Boros Swiftblade", 15), ("Hill Giant", 13)] {
        let mut s = setup_and((&["Shark Shredder, Killer Clone"], &[]), (&[], &[]), &[name]);
        s.seat(B).graveyard = vec![name.into()];
        let mut t = s.start();
        t.attack(&["Shark Shredder, Killer Clone"]);
        t.until(|t| t.asked() == "choose_target");
        choose(&mut t, name);
        t.resolve_all();
        assert_eq!((t.life(B), mine(&t, A, name)), (16, 1));
        t.to(Step::PostcombatMain);
        assert_eq!(t.life(B), life, "{name}");
    }
}

/// It sees those that die together with it, and not the tokens.
#[test]
fn shelob_dies_with_them() {
    let mut t = duel(
        (&["Shelob, Dread Weaver", "Storm Crow"], &["Day of Judgment"]),
        (&["Hill Giant", "Savannah Lions"], &["Raise the Alarm"]),
    );
    t.cast_and_resolve(B, "Raise the Alarm", &[]);
    t.cast(A, "Day of Judgment", &[]);
    t.resolve();
    t.whatever();
    assert_eq!(stack(&t), 2);
    t.resolve_all();
    assert!(t.in_exile("Hill Giant") && t.in_exile("Savannah Lions"));
    assert!(t.in_graveyard(A, "Storm Crow") && t.in_graveyard(A, "Shelob, Dread Weaver"));
}

/// An Aura spell has a target, and its copy becomes a token.
#[test]
fn shiko_and_narset_and_an_aura() {
    for (second, tokens, drawn) in [("Pacifism", 2, 0), ("Hill Giant", 0, 1)] {
        let mut t = duel(
            (&["Shiko and Narset, Unified"], &["Opt", second]),
            (&["Storm Crow", "Grizzly Bears"], &[]),
        );
        t.cast(A, "Opt", &[]);
        finish(&mut t, true);
        let hand = t.hand_size(A);
        let (crow, bears) = (t.target("Storm Crow"), t.target("Grizzly Bears"));
        let targets: &[Target] = if tokens > 0 { &[crow] } else { &[] };
        t.cast(A, second, targets);
        t.resolve();
        while !t.has_priority() {
            let other = Choice::Target(bears);
            t.submit(if t.options().contains(&other) {
                other
            } else {
                t.options()[0].clone()
            });
        }
        t.resolve_all();
        assert_eq!(
            (t.all_on_field("Pacifism").len(), t.hand_size(A) + 1 - hand),
            (tokens, drawn)
        );
        if tokens > 0 {
            t.go_to_turn(2, Step::PrecombatMain);
            t.to(Step::PostcombatMain);
            assert_eq!(t.life(A), 20);
        }
    }
}

/// The spell is exiled for good if the Queller left before.
#[test]
fn spell_queller_gone_early() {
    for early in [true, false] {
        let mut t = duel((&[], &["Savannah Lions"]), (&[], &["Spell Queller", "Unsummon"]));
        t.cast(A, "Savannah Lions", &[]);
        let spell = top(&t);
        t.cast(B, "Spell Queller", &[]);
        t.resolve();
        t.submit(Choice::Target(spell));
        if !early {
            t.resolve();
            assert!(t.in_exile("Savannah Lions"));
        }
        let queller = t.target("Spell Queller");
        t.cast(B, "Unsummon", &[queller]);
        finish(&mut t, true);
        assert_eq!(
            (t.in_exile("Savannah Lions"), t.lives("Savannah Lions")),
            (early, !early)
        );
    }
}

/// What it is as it enters counts, with everything that is always true of it.
#[test]
fn sword_of_the_meek_and_sizes() {
    for (field, creature, found) in [
        (&[][..], "Llanowar Elves", true),
        (&["Glorious Anthem"][..], "Llanowar Elves", false),
        (&["Glorious Anthem"][..], "Endless One", false),
        (&[][..], "Endless One", true),
    ] {
        let mut s = setup_and((field, &[creature]), (&[], &["Shock"]), &["Sword of the Meek"]);
        s.seat(A).graveyard = vec!["Sword of the Meek".into()];
        let mut t = s.start();
        cast_for(&mut t, A, creature, 1, &[]);
        t.resolve();
        assert_eq!(stack(&t), found as usize, "{creature}");
        if found {
            let it = t.target(creature);
            if creature == "Endless One" {
                t.cast(B, "Shock", &[it]);
                t.resolve();
            }
            finish(&mut t, true);
            let on = t.object("Sword of the Meek").attached_to;
            assert_eq!(on.map(Target::Object), t.lives(creature).then_some(it));
        }
    }
}

/// Its power and toughness as they are now, and growth comes on top of it.
#[test]
fn tanazir_quandrix_has_grown() {
    let mut t = duel(
        (
            &["Tanazir Quandrix", "Storm Crow", "Savannah Lions"],
            &["Giant Growth", "Giant Growth"],
        ),
        (&[], &[]),
    );
    let (dragon, crow) = (t.target("Tanazir Quandrix"), t.target("Storm Crow"));
    t.cast_and_resolve(A, "Giant Growth", &[crow]);
    t.cast_and_resolve(A, "Giant Growth", &[dragon]);
    t.attack(&["Tanazir Quandrix"]);
    finish(&mut t, true);
    assert_eq!((t.pt("Storm Crow"), t.pt("Savannah Lions")), ((10, 10), (7, 7)));
}

/// It is no longer there as a target of its own ability, and another one comes
/// back just once.
#[test]
fn saffi_eriksdotter() {
    let mut t = duel(
        (&["Saffi Eriksdotter", "Hill Giant"], &["Murder", "Murder"]),
        (&[], &[]),
    );
    let giant = t.target("Hill Giant");
    t.activate(A, "Saffi Eriksdotter", &[giant]);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Saffi Eriksdotter"));
    for back in [true, false] {
        let giant = t.target("Hill Giant");
        t.cast_and_resolve(A, "Murder", &[giant]);
        assert_eq!(t.lives("Hill Giant"), back);
    }
    let mut t = duel((&["Saffi Eriksdotter"], &[]), (&[], &[]));
    let saffi = t.target("Saffi Eriksdotter");
    t.activate(A, "Saffi Eriksdotter", &[saffi]);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Saffi Eriksdotter"));
}

/// "When you do" waits until the spell is on the stack (rule 603.3).
#[test]
fn rubble_rouser_pays_for_a_spell() {
    let mut s = setup_and((&["Rubble Rouser"], &["Shock"]), (&[], &[]), &["Opt"]).field(A, &["Rubble Rouser"]);
    s.seat(A).graveyard = vec!["Opt".into()];
    let mut t = s.start();
    assert!(t.castable("Shock"));
    let shock = t.in_hand(A, "Shock");
    t.submit(Choice::Cast(shock));
    t.submit(Choice::Target(YOU));
    assert_eq!(t.asked(), "pay_mana");
    while !t.has_priority() {
        let auto = Choice::AutoPay;
        t.submit(if t.options().contains(&auto) {
            auto
        } else {
            t.options()[0].clone()
        });
    }
    assert_eq!((stack(&t), t.life(B)), (2, 20));
    t.resolve();
    assert_eq!(t.life(B), 19);
    t.resolve();
    assert_eq!(t.life(B), 17);
}

/// It asks whether it is tapped because it attacks, and not when that is.
#[test]
fn verity_circle() {
    let mut t = duel(
        (&["Verity Circle", "Icy Manipulator"], &[]),
        (&["Serra Angel", "Hill Giant"], &[]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(ME, &["Serra Angel", "Hill Giant"]);
    assert_eq!(stack(&t), 0);
    let hand = t.hand_size(A);
    for (name, more) in [("Serra Angel", 1), ("Hill Giant", 1)] {
        let it = t.target(name);
        if t.activations("Icy Manipulator").is_empty() {
            break;
        }
        t.activate(A, "Icy Manipulator", &[it]);
        finish(&mut t, true);
        assert_eq!(t.hand_size(A), hand + more);
    }
}

/// The Vehicle is bigger before it is even a creature.
#[test]
fn veteran_motorist() {
    let mut t = duel((&["Veteran Motorist", "Smuggler's Copter"], &[]), (&[], &[]));
    t.activate(A, "Smuggler's Copter", &[]);
    t.whatever();
    assert_eq!(stack(&t), 2);
    t.resolve();
    assert!(!t.now("Smuggler's Copter").is(CardType::Creature));
    t.resolve();
    assert_eq!(t.pt("Smuggler's Copter"), (4, 4));
}

/// A spell that was countered still counts with its X, and Vial Smasher itself
/// was the first spell.
#[test]
fn vial_smasher_and_a_countered_spell() {
    let mut t = duel(
        (&["Vial Smasher the Fierce"], &["Endless One", "Shock"]),
        (&[], &["Cancel"]),
    );
    cast_for(&mut t, A, "Endless One", 4, &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Cancel", &[spell]);
    t.resolve_all();
    assert_eq!(t.life(B), 16);
    t.cast(A, "Shock", &[YOU]);
    assert_eq!(stack(&t), 1);

    let mut t = duel((&[], &["Vial Smasher the Fierce", "Shock"]), (&[], &[]));
    t.cast_and_resolve(A, "Vial Smasher the Fierce", &[]);
    t.cast(A, "Shock", &[YOU]);
    assert_eq!(stack(&t), 1);
}

/// If it is gone, its last power and toughness are what counts.
#[test]
fn wild_pair_and_a_dead_creature() {
    let mut t = setup_and(
        (&["Wild Pair"], &["Grizzly Bears", "Giant Growth"]),
        (&[], &["Murder"]),
        &["Shivan Dragon", "Hill Giant", "Savannah Lions"],
    )
    .on_top(A, &["Shivan Dragon", "Hill Giant", "Savannah Lions"])
    .start();
    t.cast(A, "Grizzly Bears", &[]);
    t.resolve();
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Giant Growth", &[bears]);
    t.resolve();
    t.cast(B, "Murder", &[bears]);
    t.resolve();
    t.resolve();
    answer(&mut t, &["Yes", "Shivan Dragon"]);
    assert!(t.lives("Shivan Dragon"));
}

/// The first card of each opponent, if it isn't their turn.
#[test]
fn zurzoth_of_three() {
    let mut t = setup(
        (&["Zurzoth, Chaos Rider"], &["Vision Skeins", "Vision Skeins"]),
        (&[], &[]),
    )
    .players(3)
    .start();
    t.cast_and_resolve(A, "Vision Skeins", &[]);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Devil"), 2);
    t.cast_and_resolve(A, "Vision Skeins", &[]);
    finish(&mut t, true);
    assert_eq!(mine(&t, A, "Devil"), 2);
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(mine(&t, A, "Devil"), 2);
}

/// The counters that it had before it got smaller (ruling).
#[test]
fn vastwood_hydra_and_smaller_counters() {
    let mut t = duel(
        (&["Hill Giant"], &["Vastwood Hydra"]),
        (&[], &["Puncture Bolt", "Skinrender"]),
    );
    cast_for(&mut t, A, "Vastwood Hydra", 3, &[]);
    t.resolve_all();
    t.go_to_turn(2, Step::PrecombatMain);
    let hydra = t.target("Vastwood Hydra");
    t.cast(B, "Skinrender", &[]);
    t.resolve();
    t.submit(Choice::Target(hydra));
    finish(&mut t, true);
    assert!(!t.lives("Vastwood Hydra"));
    assert_eq!(t.pt("Hill Giant"), (6, 6));
}

/// A token doesn't come back, and a Vehicle has no toughness any more then.
#[test]
fn vanish_into_memory_of_others() {
    for (name, drawn, hand) in [("Soldier", 1, 1), ("Smuggler's Copter", 3, 3)] {
        let mut t = duel(
            (
                &["Smuggler's Copter", "Hill Giant"],
                &["Vanish into Memory", "Raise the Alarm"],
            ),
            (&[], &[]),
        );
        let it = if name == "Soldier" {
            t.cast_and_resolve(A, "Raise the Alarm", &[]);
            Target::Object(t.all_on_field("Soldier")[0])
        } else {
            t.activate(A, "Smuggler's Copter", &[]);
            t.whatever();
            t.resolve_all();
            t.target(name)
        };
        let before = t.hand_size(A);
        t.cast_and_resolve(A, "Vanish into Memory", &[it]);
        assert_eq!(t.hand_size(A) + 1 - before, drawn);
        t.go_to_turn(3, Step::Upkeep);
        t.resolve_all();
        assert_eq!(t.hand_size(A) + 1 - before, hand);
        assert!(t.lives("Smuggler's Copter"));
    }
}

/// For each age counter you choose anew.
#[test]
fn wall_of_shards_of_three() {
    let mut t = setup((&["Wall of Shards"], &[]), (&[], &[])).players(3).start();
    t.go_to_turn(4, Step::Upkeep);
    answer(&mut t, &["Yes", "player B", "Player 2", "Pay"]);
    assert!(t.lives("Wall of Shards"), "{:?}", t.game.step());
    assert_eq!(t.life(B) + t.life(C), 41);
    t.go_to_turn(7, Step::Upkeep);
    let mut next = [B, C].into_iter();
    while !t.has_priority() || stack(&t) > 0 {
        t.resolve_all();
        if t.has_priority() {
            break;
        }
        let c = match t.options()[0] {
            Choice::Player(_) => Choice::Player(next.next().unwrap()),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    assert!(t.lives("Wall of Shards"));
    assert_eq!((t.life(B) + t.life(C), (t.life(B) - t.life(C)).abs()), (43, 1));
}

/// Without a land to play this turn it goes to the hand.
#[test]
fn ziatoras_envoy_and_a_second_land() {
    for played in [false, true] {
        let mut t = setup((&["Ziatora's Envoy"], &["Island"]), (&[], &[]))
            .on_top(A, &["Forest"])
            .field(A, &["Ziatora's Envoy"])
            .start();
        if played {
            cast_from_anywhere(&mut t, "Island");
        }
        t.attack(&["Ziatora's Envoy"]);
        t.to(Step::CombatDamage);
        t.resolve_all();
        t.whatever();
        assert_eq!((mine(&t, A, "Forest") == 1, t.holds(A, "Forest")), (!played, played));
    }
}

/// The number of lands is asked again as it resolves.
#[test]
fn zimone_loses_a_land() {
    for (lands, destroyed, primo) in [(4, false, true), (4, true, false), (5, true, false)] {
        let field = [&["Zimone, All-Questioning"][..], &vec!["Forest"; lands]].concat();
        let mut t = setup((&["Zimone, All-Questioning"], &["Plains"]), (&[], &["Beast Within"]))
            .field(A, &field)
            .start();
        cast_from_anywhere(&mut t, "Plains");
        t.to(Step::End);
        assert_eq!(stack(&t), (lands == 4) as usize);
        if destroyed {
            let plains = Target::Object(
                *t.all_on_field("Plains")
                    .iter()
                    .find(|l| t.game.controller(**l) == Some(A))
                    .unwrap(),
            );
            t.cast(B, "Beast Within", &[plains]);
        }
        t.resolve_all();
        assert_eq!(t.lives("Primo, the Indivisible"), primo);
        if primo {
            assert_eq!(t.pt("Primo, the Indivisible"), (5, 5));
        }
    }
}

/// A land with cycling has an ability that isn't for mana, wherever that works.
#[test]
fn tsabos_web_and_other_lands() {
    let lands = ["Lonely Sandbar", "Wasteland", "Karplusan Forest", "Reliquary Tower"];
    let mut t = setup_and((&["Tsabo's Web"], &[]), (&[], &[]), &lands)
        .field(A, &[&["Tsabo's Web"][..], &lands].concat())
        .start();
    for l in lands {
        if !t.object(l).tapped {
            pick(&mut t, &format!("Tap {l}"));
        }
    }
    t.go_to_turn(3, Step::PrecombatMain);
    let tapped = lands.map(|l| t.object(l).tapped);
    assert_eq!(tapped, [true, true, false, false]);
}

/// Poison stays, so it saves you only for a moment.
#[test]
fn lichs_mirror_and_poison() {
    let mut t = setup(
        (&["Lich's Mirror", "Hill Giant"], &[]),
        (&["Blightsteel Colossus"], &["Lightning Bolt"]),
    )
    .life(A, 3)
    .library_size(A, 30)
    .start();
    t.cast_and_resolve(B, "Lightning Bolt", &[ME]);
    assert!(t.game.result().is_none());
    assert_eq!((t.life(A), t.hand_size(A)), (20, 7));
    assert!(!t.lives("Hill Giant"));
    let mut t = duel((&["Lich's Mirror"], &[]), (&["Blightsteel Colossus"], &[]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(ME, &["Blightsteel Colossus"]);
    t.until(|t| t.game.result().is_some() || t.game.turn() == 3);
    assert!(t.game.result().is_some());
}

/// The modes as often as they were chosen, and until the end of the next turn.
#[test]
fn season_of_the_bold() {
    let mut t = duel((&[], &["Season of the Bold", "Opt", "Opt"]), (&["Craw Wurm"], &[]));
    let card = t.in_hand(A, "Season of the Bold");
    t.submit(Choice::Cast(card));
    let mut modes = [2, 0, 0].into_iter();
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_mode" => modes.next().map_or(Choice::Done, Choice::Mode),
            "pay_mana" => Choice::AutoPay,
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!(mine(&t, A, "Treasure"), 2);
    let wurm = t.target("Craw Wurm");
    t.go_to_turn(3, Step::PrecombatMain);
    cast_for(&mut t, A, "Opt", 0, &[wurm]);
    assert_eq!(stack(&t), 2);
    t.resolve();
    assert_eq!(t.object("Craw Wurm").damage, 2);
    finish(&mut t, true);
    t.go_to_turn(4, Step::PrecombatMain);
    t.give_priority(A);
    t.cast(A, "Opt", &[]);
    assert_eq!(stack(&t), 1);
}

/// Each source is looked at alone, with the toughness as it is now, and one
/// damage of a creature with deathtouch is always lethal (rule 702.2c).
#[test]
fn ogre_enforcer_and_lethal_damage() {
    let mut t = duel((&["Ogre Enforcer"], &["Shock", "Shock", "Disfigure"]), (&[], &[]));
    let ogre = t.target("Ogre Enforcer");
    for (spell, lives) in [("Shock", true), ("Shock", true), ("Disfigure", false)] {
        t.cast_and_resolve(A, spell, &[ogre]);
        assert_eq!(t.lives("Ogre Enforcer"), lives);
    }
    let mut t = duel((&["Ogre Enforcer"], &[]), (&["Typhoid Rats"], &[]));
    t.attack(&["Ogre Enforcer"]);
    t.block(&[("Typhoid Rats", "Ogre Enforcer")]);
    t.to(Step::PostcombatMain);
    assert!(!t.lives("Ogre Enforcer"));
}

/// Both creatures are targets of the fight, so the damage to this one is
/// prevented and the other's isn't.
#[test]
fn silhouette_in_a_fight() {
    let mut t = duel(
        (&["Hill Giant"], &["Silhouette", "Prey Upon"]),
        (&["Grizzly Bears"], &[]),
    );
    let (giant, bears) = (t.target("Hill Giant"), t.target("Grizzly Bears"));
    t.cast_and_resolve(A, "Silhouette", &[giant]);
    t.cast_and_resolve(A, "Prey Upon", &[giant, bears]);
    assert_eq!(t.object("Hill Giant").damage, 0);
    assert!(!t.lives("Grizzly Bears"));
}

/// Protection prevents damage as well, and that can't be now.
#[test]
fn whippoorwill_and_protection() {
    let mut t = duel((&["Hill Giant", "Whippoorwill"], &[]), (&["Silver Knight"], &[]));
    let knight = t.target("Silver Knight");
    t.activate(A, "Whippoorwill", &[knight]);
    t.resolve_all();
    t.attack(&["Hill Giant"]);
    t.block(&[("Silver Knight", "Hill Giant")]);
    t.to(Step::PostcombatMain);
    assert!(t.in_exile("Silver Knight"));
}

/// Hybrid and Phyrexian symbols are black if one half of them is, however they
/// are paid for (ruling, rule 107.4).
#[test]
fn drought_and_other_black_symbols() {
    let mut t = duel(
        (&["Drought", "Hill Giant"], &["Deathrite Shaman", "Dismember"]),
        (&[], &[]),
    );
    let swamps = |t: &Table| mine(t, A, "Swamp");
    t.cast(A, "Deathrite Shaman", &[]);
    t.whatever();
    assert_eq!(swamps(&t), 7);
    t.resolve_all();
    let giant = t.target("Hill Giant");
    cast_for(&mut t, A, "Dismember", 0, &[giant]);
    assert_eq!(swamps(&t), 5);
}

/// With trample the same player decides how much gets through (ruling).
#[test]
fn defensive_formation_and_trample() {
    let mut t = duel(
        (&["Defensive Formation", "Savannah Lions"], &[]),
        (&["Colossal Dreadmaw"], &[]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(ME, &["Colossal Dreadmaw"]);
    t.block(&[("Savannah Lions", "Colossal Dreadmaw")]);
    t.until(|t| !t.has_priority() || t.game.step() == Step::PostcombatMain);
    while !t.has_priority() {
        assert_eq!(t.asked_player(), A);
        let c = match *t.kind() {
            DecisionKind::AssignDamage { to, .. } if to == ME => Choice::Number(0),
            _ => t.options().last().unwrap().clone(),
        };
        t.submit(c);
    }
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(A), 20);
}

/// It had no name as it was face down, and a copy had another one than the card.
#[test]
fn reflector_mage_and_other_names() {
    let mut t = duel((&[], &["Reflector Mage"]), (&[], &["Exalted Angel"]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_by(B, "Exalted Angel", "morph");
    t.whatever();
    t.resolve_all();
    t.go_to_turn(3, Step::PrecombatMain);
    let it = Target::Object(
        t.game
            .battlefield()
            .iter()
            .copied()
            .find(|o| t.game.object(*o).unwrap().face_down.is_some())
            .unwrap(),
    );
    t.cast(A, "Reflector Mage", &[]);
    t.resolve();
    if !t.has_priority() {
        t.submit(Choice::Target(it));
    }
    t.resolve_all();
    assert!(t.holds(B, "Exalted Angel"));
    t.go_to_turn(4, Step::PrecombatMain);
    assert!(t.castable("Exalted Angel"));

    let mut t = duel(
        (&["Hill Giant"], &["Reflector Mage"]),
        (&["Storm Crow"], &["Clone", "Storm Crow"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Clone", &[]);
    t.resolve();
    pick(&mut t, "Hill Giant");
    t.whatever();
    t.go_to_turn(3, Step::PrecombatMain);
    let clone = *t
        .all_on_field("Hill Giant")
        .iter()
        .find(|g| t.game.controller(**g) == Some(B))
        .unwrap();
    t.cast(A, "Reflector Mage", &[]);
    t.resolve();
    t.submit(Choice::Target(Target::Object(clone)));
    t.resolve_all();
    t.go_to_turn(4, Step::PrecombatMain);
    assert!(t.castable("Clone"));
}

/// One thing may be the artifact and the creature, and is replaced once.
#[test]
fn chaotic_transformation_of_one_thing() {
    let cards = ["Opt", "Hill Giant", "Sol Ring"];
    let mut t = setup_and((&[], &["Chaotic Transformation"]), (&["Ornithopter"], &[]), &cards)
        .on_top(B, &cards)
        .start();
    let bird = t.target("Ornithopter");
    cast_for(&mut t, A, "Chaotic Transformation", 0, &[bird, bird]);
    t.resolve_all();
    assert_eq!((mine(&t, B, "Hill Giant"), mine(&t, B, "Sol Ring")), (1, 0));
}

/// Turns are counted for each player, extra ones too, and the turns of other
/// players are not meant.
#[test]
fn serra_avenger_and_extra_turns() {
    let mut t = duel((&["Vedalken Orrery"], &["Serra Avenger", "Time Walk"]), (&[], &[]));
    t.cast_and_resolve(A, "Time Walk", &[]);
    assert!(!t.castable("Serra Avenger"));
    for (turn, can) in [(2, false), (3, true), (4, false), (5, true), (6, true)] {
        t.go_to_turn(turn, Step::PrecombatMain);
        t.give_priority(A);
        assert_eq!(t.castable("Serra Avenger"), can, "{turn}");
    }
}

/// Every commander that the player controls, also one that was stolen, and the
/// next cast costs more as before.
#[test]
fn leadership_vacuum_and_a_stolen_commander() {
    let mut t = setup_and(
        (&[], &["Leadership Vacuum"]),
        (&[], &["Control Magic"]),
        &["Isamaru, Hound of Konda"],
    )
    .commanders(A, &["Isamaru, Hound of Konda"])
    .start();
    t.cast_commander(A, "Isamaru, Hound of Konda");
    t.resolve_all();
    let dog = t.target("Isamaru, Hound of Konda");
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Control Magic", &[dog]);
    assert_eq!(mine(&t, B, "Isamaru, Hound of Konda"), 1);
    t.cast_and_resolve(A, "Leadership Vacuum", &[YOU]);
    assert!(t.in_command(A, "Isamaru, Hound of Konda").is_some());
    t.go_to_turn(3, Step::PrecombatMain);
    let free = |t: &Table| {
        t.game
            .battlefield()
            .iter()
            .filter(|o| t.game.controller(**o) == Some(A) && !t.game.object(**o).unwrap().tapped)
            .count()
    };
    let before = free(&t);
    t.cast_commander(A, "Isamaru, Hound of Konda");
    assert_eq!(before - free(&t), 3);
}

/// It is asked as they attack whether Johan is untapped.
#[test]
fn johan_gets_tapped() {
    for tapped in [false, true] {
        let mut t = duel((&["Johan", "Hill Giant"], &[]), (&["Icy Manipulator"], &[]));
        t.until(|t| t.asked() == "may");
        t.yes();
        if tapped {
            let johan = t.target("Johan");
            t.activate(B, "Icy Manipulator", &[johan]);
            t.resolve_all();
        }
        t.attack(&["Hill Giant"]);
        assert_eq!(t.object("Hill Giant").tapped, tapped);
    }
}

/// As if it wasn't blocked: the planeswalker that it attacks is hit, and what
/// blocks it still hits back.
#[test]
fn outmaneuver_at_a_planeswalker() {
    let mut t = duel(
        (&["Hill Giant"], &["Outmaneuver"]),
        (&["Jace Beleren", "Craw Wurm"], &[]),
    );
    let (jace, giant) = (t.target("Jace Beleren"), t.target("Hill Giant"));
    t.attack_what(jace, &["Hill Giant"]);
    t.block(&[("Craw Wurm", "Hill Giant")]);
    cast_for(&mut t, A, "Outmaneuver", 1, &[giant]);
    t.resolve_all();
    t.whatever();
    t.to(Step::PostcombatMain);
    assert_eq!((t.lives("Jace Beleren"), t.life(B)), (false, 20));
    assert!(!t.lives("Hill Giant") && t.object("Craw Wurm").damage == 0);
}

/// Sick, tapped or pacified creatures couldn't attack.
#[test]
fn season_of_the_witch_and_who_couldnt() {
    let mut t = duel(
        (
            &["Season of the Witch", "Hill Giant", "Serra Angel", "Storm Crow"],
            &["Pacifism", "Opt"],
        ),
        (&["Craw Wurm"], &["Raise the Alarm"]),
    );
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Pacifism", &[giant]);
    t.attack(&["Serra Angel"]);
    t.cast_and_resolve(B, "Raise the Alarm", &[]);
    t.to(Step::End);
    t.resolve_all();
    let lives = ["Hill Giant", "Serra Angel", "Storm Crow", "Craw Wurm"].map(|n| t.lives(n));
    assert_eq!(lives, [true, true, false, true]);
    assert_eq!(mine(&t, B, "Soldier"), 2);
}
