//! What effects and permanents remember: which objects they are about, numbers, choices and
//! exiled cards.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn from_main(s: Setup) -> Table {
    let mut t = s.start();
    t.to(Step::PrecombatMain);
    t
}
/// Answers the target of an ability.
fn aim(t: &mut Table, at: Target) {
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(at));
}
/// 611.2c: the permanents are the ones that had counters as it resolved.
#[test]
fn mutational_advantage() {
    let mut t = from_main(setup(
        (
            &["Grizzly Bears", "Hill Giant"],
            &["Battlegrowth", "Battlegrowth", "Mutational Advantage"],
        ),
        (&[], &["Shock", "Shock"]),
    ));
    let (bears, giant) = (t.target("Grizzly Bears"), t.target("Hill Giant"));
    t.cast_and_resolve(A, "Battlegrowth", &[bears]);
    t.cast(A, "Mutational Advantage", &[]);
    t.resolve();
    t.whatever();
    t.cast_and_resolve(A, "Battlegrowth", &[giant]);
    assert!(t.now("Grizzly Bears").has(&Keyword::Hexproof));
    assert!(!t.now("Hill Giant").has(&Keyword::Hexproof));
    t.cast_and_resolve(B, "Shock", &[giant]);
    assert_eq!((t.object("Hill Giant").damage, t.pt("Hill Giant")), (2, (4, 4)));
}

/// 607.2d, 113.7a: an emblem knows the creature type that was chosen for it.
#[test]
#[ignore = "engine: the emblem doesn't know what was chosen"]
fn oko_lorwyn_liege() {
    let mut t = from_main(setup(
        (
            &["Doubling Season", "Grizzly Bears", "Hill Giant"],
            &["Oko, Lorwyn Liege"],
        ),
        (&[], &[]),
    ));
    t.cast_and_resolve(A, "Oko, Lorwyn Liege", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.until(|t| t.asked() == "may_pay");
    t.yes();
    t.until(|t| t.has_priority());
    let six = t.options().iter().find(|c| t.game.describe(c).contains("(-6)"));
    let six = six.unwrap().clone();
    t.submit(six);
    t.until(|t| t.asked() != "priority");
    let bear = t
        .options()
        .iter()
        .find(|c| t.game.describe(c).contains("Bear"))
        .unwrap()
        .clone();
    t.submit(bear);
    t.resolve_all();
    assert!(!t.lives("Oko, Shadowmoor Scion"));
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Hill Giant")), ((5, 5), (3, 3)));
    assert!(t.now("Grizzly Bears").has(&Keyword::Hexproof));
}

/// 201.5b: another planeswalker with her abilities is "this planeswalker" there, and pays
/// with its own loyalty.
#[test]
fn kasmina_enigma_sage() {
    let mut s = setup(
        (
            &["Doubling Season", "Kasmina, Enigma Sage"],
            &["Chandra, Torch of Defiance"],
        ),
        (&[], &[]),
    );
    s = s.on_top(A, &["Plains"]);
    let mut t = from_main(s);
    t.cast_and_resolve(A, "Chandra, Torch of Defiance", &[]);
    let kasmina = counters(&t, "Kasmina, Enigma Sage", "loyalty");
    let chandra = t.on_field("Chandra, Torch of Defiance");
    t.give_priority(A);
    let x = t.activations_of(chandra);
    let x = x.iter().find(|c| t.game.describe(c).contains("-X")).unwrap().clone();
    t.submit(x);
    t.submit(Choice::Number(3));
    t.whatever();
    t.resolve_all();
    assert_eq!(counters(&t, "Chandra, Torch of Defiance", "loyalty"), 5);
    assert_eq!(counters(&t, "Kasmina, Enigma Sage", "loyalty"), kasmina);
    // Only once for each planeswalker.
    assert!(t.activations_of(chandra).is_empty());
}

/// 104.3b, 702.26b: the emblem only helps while a Gideon planeswalker is there. A phased
/// out one isn't.
#[test]
fn gideon_of_the_trials() {
    let s = setup(
        (&[], &["Gideon of the Trials"]),
        (&[], &["Shock", "The Phasing of Zhalfir"]),
    );
    let mut t = from_main(s.life(A, 1));
    t.cast_and_resolve(A, "Gideon of the Trials", &[]);
    // The second of the abilities that cost 0.
    let mut zero = t.options().iter().filter(|c| t.game.describe(c).contains("(+0)"));
    let emblem = zero.next_back().unwrap().clone();
    t.submit(emblem);
    t.resolve_all();
    t.cast_and_resolve(B, "Shock", &[Target::Player(A)]);
    assert_eq!((t.life(A), t.game.result().is_some()), (-1, false));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "The Phasing of Zhalfir", &[]);
    t.resolve();
    t.submit(Choice::Number(1));
    let gideon = t.target("Gideon of the Trials");
    aim(&mut t, gideon);
    t.until(|t| t.game.stack().is_empty());
    assert!(t.game.result().is_some());
}

/// 702.26d, 607.2a: cards that were exiled with it belong to it again after it was phased
/// out. In between nobody has their abilities.
#[test]
fn agathas_soul_cauldron() {
    let mut s = setup_with(
        &["Prodigal Pyromancer"],
        (&["Agatha's Soul Cauldron", "Grizzly Bears"], &["Reality Ripple"]),
        (&[], &[]),
    );
    s.seat(B).graveyard = vec!["Prodigal Pyromancer".into()];
    let mut t = from_main(s);
    let card = Target::Object(t.game.player(B).graveyard[0]);
    t.activate(A, "Agatha's Soul Cauldron", &[card]);
    t.resolve();
    let bears = t.target("Grizzly Bears");
    aim(&mut t, bears);
    t.resolve_all();
    let usable = |t: &mut Table| {
        t.give_priority(A);
        t.activations("Grizzly Bears").len()
    };
    assert_eq!((t.pt("Grizzly Bears"), usable(&mut t)), ((3, 3), 1));
    let it = t.target("Agatha's Soul Cauldron");
    t.cast_and_resolve(A, "Reality Ripple", &[it]);
    assert_eq!(usable(&mut t), 0);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(usable(&mut t), 1);
    t.activate(A, "Grizzly Bears", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(t.life(B), 19);
}

/// The same with more cards for other zones.
fn setup_with(more: &[&str], a: (&[&str], &[&str]), b: (&[&str], &[&str])) -> Setup {
    real(&[a.0, a.1, b.0, b.1, more].concat())
        .field(A, &lands_and(a.0))
        .hand(A, a.1)
        .field(B, &lands_and(b.0))
        .hand(B, b.1)
}

/// 122.2, 603.7c: "whenever a counter is removed" triggers for each, and what they do
/// later finds the Hydra only if it is there.
#[test]
fn protean_hydra() {
    for away in [false, true] {
        let mut t = from_main(setup((&[], &["Protean Hydra", "Slip Out the Back"]), (&[], &["Shock"])));
        t.cast(A, "Protean Hydra", &[]);
        t.submit(Choice::Number(5));
        t.whatever();
        t.resolve_all();
        let hydra = t.target("Protean Hydra");
        t.cast_and_resolve(B, "Shock", &[hydra]);
        assert_eq!((t.pt("Protean Hydra"), t.object("Protean Hydra").damage), ((3, 3), 0));
        if away {
            t.cast_and_resolve(A, "Slip Out the Back", &[hydra]);
        }
        t.go_to_turn(3, Step::PrecombatMain);
        let now = if away { 4 } else { 7 };
        assert_eq!(t.pt("Protean Hydra"), (now, now));
    }
}

/// 702.16c, 702.16e: the next creature has the exiled card's protection, too, so a white
/// Aura falls off.
#[test]
fn eater_of_virtue() {
    let mut t = from_main(setup(
        (
            &["Eater of Virtue", "Black Knight", "Grizzly Bears"],
            &["Holy Strength"],
        ),
        (&[], &["Shock"]),
    ));
    let (knight, bears) = (t.target("Black Knight"), t.target("Grizzly Bears"));
    t.cast_and_resolve(A, "Holy Strength", &[bears]);
    t.activate(A, "Eater of Virtue", &[knight]);
    t.resolve_all();
    t.cast_and_resolve(B, "Shock", &[knight]);
    assert!(t.in_exile("Black Knight"));
    t.activate(A, "Eater of Virtue", &[bears]);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Holy Strength"));
    let now = t.now("Grizzly Bears");
    assert!(now.has(&Keyword::FirstStrike) && now.has_named("protection"));
    assert_eq!(t.pt("Grizzly Bears"), (4, 2));
}

/// Each of the three tokens gets its own Aura, from the hand or the graveyard.
#[test]
fn liberated_livestock() {
    let mut s = setup_with(
        &["Rancor"],
        (&["Liberated Livestock"], &["Holy Strength"]),
        (&[], &["Murder"]),
    );
    s.seat(A).graveyard = vec!["Rancor".into()];
    let mut t = from_main(s);
    let it = t.target("Liberated Livestock");
    t.cast(B, "Murder", &[it]);
    t.until(|t| t.asked() == "pick");
    // One question for each token: first Rancor, then Holy Strength, then nothing is left.
    let named = |t: &Table, n: &str| {
        let mut all = t.options().iter();
        all.find(|c| t.game.describe(c).contains(n)).cloned()
    };
    let rancor = named(&t, "Rancor").unwrap();
    t.submit(rancor);
    t.until(|t| t.asked() == "pick");
    assert!(named(&t, "Rancor").is_none());
    let strength = named(&t, "Holy Strength").unwrap();
    t.submit(strength);
    t.resolve_all();
    assert_eq!((t.pt("Cat"), t.pt("Bird"), t.pt("Ox")), ((3, 1), (2, 3), (2, 4)));
    assert!(t.now("Cat").has(&Keyword::Trample) && t.now("Cat").has(&Keyword::Lifelink));
}

/// The damage that got through counts, not the power.
#[test]
fn duelists_flame() {
    let s = setup_with(
        &["Craw Wurm", "Lightning Bolt"],
        (&["Grizzly Bears"], &["Duelist's Flame"]),
        (&["Hill Giant"], &[]),
    );
    let mut t = from_main(s.on_top(A, &["Craw Wurm", "Plains", "Lightning Bolt"]));
    t.attack(&["Grizzly Bears"]);
    t.block(&[("Hill Giant", "Grizzly Bears")]);
    let bears = t.target("Grizzly Bears");
    t.give_priority(A);
    t.cast(A, "Duelist's Flame", &[]);
    t.submit(Choice::Number(3));
    aim(&mut t, bears);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.pt("Grizzly Bears"), (5, 2));
    t.go_to_damage_choice();
    t.submit(Choice::Number(2));
    t.until(|t| t.asked() == "pick");
    // Two damage: the Wurm and the Plains, and not the Bolt.
    let names: Vec<String> = t.options().iter().map(|c| t.game.describe(c)).collect();
    assert_eq!(names.len(), 2, "the Wurm or none: {names:?}");
    t.submit(t.options()[0].clone());
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.resolve_all();
    assert!(t.lives("Craw Wurm"));
}

/// 301.5: a Clue that is Equipment can still be cracked while it is attached.
#[test]
fn armed_with_proof() {
    let mut t = from_main(setup((&["Grizzly Bears"], &["Armed with Proof"]), (&[], &[])));
    t.cast_and_resolve(A, "Armed with Proof", &[]);
    let clues = t.all_on_field("Clue");
    assert_eq!(clues.len(), 2);
    let bears = t.target("Grizzly Bears");
    for clue in &clues {
        t.give_priority(A);
        let all = t.activations_of(*clue);
        let equip = all.iter().find(|c| !t.game.describe(c).contains("sacrifice"));
        t.submit(equip.unwrap().clone());
        aim(&mut t, bears);
        t.whatever();
        t.resolve_all();
    }
    assert_eq!(t.pt("Grizzly Bears"), (6, 2));
    let cards = t.hand_size(A);
    let all = t.activations_of(clues[0]);
    let crack = all.iter().find(|c| t.game.describe(c).contains("sacrifice"));
    t.submit(crack.unwrap().clone());
    t.whatever();
    t.resolve_all();
    assert_eq!((t.pt("Grizzly Bears"), t.hand_size(A)), ((4, 2), cards + 1));
}
