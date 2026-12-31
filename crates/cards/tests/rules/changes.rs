//! What happens instead: damage, tokens, counters, life and mana that change on
//! the way, abilities that trigger once more, and abilities that are lost.

use crate::real::*;
use crate::searching::choose;
use crate::table::*;
use rules_core::*;

fn me() -> Target {
    Target::Player(A)
}
fn you() -> Target {
    Target::Player(B)
}

/// Another combat trigger for each attacker, but nothing for the opponent.
#[test]
fn isshin() {
    let mut t = duel(
        (&["Isshin, Two Heavens as One", "Audacious Thief"], &[]),
        (&["Goblin Guide"], &[]),
    );
    t.attack(&["Audacious Thief"]);
    t.resolve_all();
    assert_eq!((t.hand_size(A), t.life(A)), (2, 18));
    t.go_to_turn(2, Step::BeginCombat);
    t.attack_what(me(), &["Goblin Guide"]);
    assert_eq!(t.game.stack().len(), 1);
}

/// Things that enter trigger twice, or not at all. If both are there, there is
/// nothing that could trigger again.
#[test]
fn panharmonicon_and_torpor_orb() {
    let drawn = |field: &[&str]| {
        let mut t = duel((field, &["Elvish Visionary"]), (&[], &[]));
        t.cast_and_resolve(A, "Elvish Visionary", &[]);
        t.hand_size(A)
    };
    assert_eq!(drawn(&[]), 1);
    assert_eq!(drawn(&["Panharmonicon"]), 2);
    assert_eq!(drawn(&["Torpor Orb"]), 0);
    assert_eq!(drawn(&["Panharmonicon", "Torpor Orb"]), 0);
}

/// It doubles what effects say: the counters that a planeswalker enters with
/// and tokens, but not the loyalty cost [+1] (rule 606.4).
#[test]
fn doubling_season() {
    let hand = ["Nissa, Voice of Zendikar", "Raise the Alarm", "Battlegrowth"];
    let mut t = duel((&["Doubling Season", "Grizzly Bears"], &hand), (&[], &[]));
    t.cast_and_resolve(A, "Nissa, Voice of Zendikar", &[]);
    assert_eq!(counters(&t, "Nissa, Voice of Zendikar", "loyalty"), 6);
    let plus = t.activations("Nissa, Voice of Zendikar")[0].clone();
    t.submit(plus);
    t.resolve_all();
    assert_eq!(counters(&t, "Nissa, Voice of Zendikar", "loyalty"), 7);
    assert_eq!(t.all_on_field("Plant").len(), 2);
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    assert_eq!(t.all_on_field("Soldier").len(), 4);
    t.cast_and_resolve(A, "Battlegrowth", &[t.target("Grizzly Bears")]);
    assert_eq!(t.pt("Grizzly Bears"), (4, 4));
}

/// The player who controls the creature chooses the order (rule 616.1): one
/// more and then twice as many, or the other way round.
#[test]
fn hardened_scales_and_doubling_season() {
    let field = ["Doubling Season", "Hardened Scales", "Grizzly Bears"];
    let mut t = duel((&field, &["Battlegrowth"]), (&[], &[]));
    t.cast(A, "Battlegrowth", &[t.target("Grizzly Bears")]);
    t.resolve();
    let mut seen = vec![t.pt("Grizzly Bears")];
    if t.asked() == "order_replacements" {
        assert_eq!(t.options().len(), 2);
        t.submit(t.options()[0].clone());
        seen.push(t.pt("Grizzly Bears"));
    }
    let last = *seen.last().unwrap();
    assert!(last == (6, 6) || last == (5, 5), "{seen:?}");
}

/// One of each for each token there would be, and only for those three.
#[test]
fn academy_manufactor() {
    let mut t = duel(
        (&["Academy Manufactor"], &["Strike It Rich", "Raise the Alarm"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Strike It Rich", &[]);
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    let made = ["Clue", "Food", "Treasure", "Soldier"].map(|n| t.all_on_field(n).len());
    assert_eq!(made, [1, 1, 1, 2]);
}

/// The source is chosen as the ability resolves, and can be a spell (609.7).
#[test]
fn circle_of_protection() {
    let red = ["Lightning Bolt", "Lightning Bolt"];
    let mut t = duel(
        (&["Circle of Protection: Red"], &[]),
        (&["Mogg Fanatic", "Grizzly Bears"], &red),
    );
    t.cast(B, "Lightning Bolt", &[me()]);
    t.activate(A, "Circle of Protection: Red", &[]);
    t.resolve();
    assert_eq!(t.options().len(), 2, "the spell and the red creature");
    choose(&mut t, "Lightning Bolt");
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    t.cast_and_resolve(B, "Lightning Bolt", &[me()]);
    assert_eq!(t.life(A), 17);
}

/// It doesn't leave combat, but deals and is dealt no combat damage.
#[test]
fn maze_of_ith() {
    let mut t = duel((&["Craw Wurm"], &[]), (&["Maze of Ith", "Grizzly Bears"], &[]));
    t.attack(&["Craw Wurm"]);
    t.block(&[("Grizzly Bears", "Craw Wurm")]);
    t.activate(B, "Maze of Ith", &[t.target("Craw Wurm")]);
    t.resolve_all();
    t.to(Step::PostcombatMain);
    assert!(t.lives("Grizzly Bears") && !t.object("Craw Wurm").tapped);
    assert_eq!(t.object("Craw Wurm").damage, 0);
}

/// The damage is prevented, and Deflecting Palm deals as much.
#[test]
fn deflecting_palm() {
    let mut t = duel((&[], &["Deflecting Palm"]), (&[], &["Lightning Bolt", "Shock"]));
    t.cast(B, "Lightning Bolt", &[me()]);
    t.cast(A, "Deflecting Palm", &[]);
    t.resolve();
    choose(&mut t, "Lightning Bolt");
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 17));
    t.cast_and_resolve(B, "Shock", &[me()]);
    assert_eq!((t.life(A), t.life(B)), (18, 17));
}

/// 1 damage for each time that it was paid.
#[test]
fn nomads_en_kor() {
    let mut t = duel((&["Nomads en-Kor", "Craw Wurm"], &[]), (&[], &["Lightning Bolt"]));
    let wurm = t.target("Craw Wurm");
    for _ in 0..3 {
        t.activate(A, "Nomads en-Kor", &[wurm]);
        t.resolve_all();
    }
    t.cast(B, "Lightning Bolt", &[t.target("Nomads en-Kor")]);
    t.resolve();
    t.whatever();
    assert_eq!((t.object("Nomads en-Kor").damage, t.object("Craw Wurm").damage), (0, 3));
}

/// Damage to the player is dealt to the enchanted creature, whoever controls it.
#[test]
fn pariah() {
    let mut t = duel(
        (&[], &["Pariah"]),
        (&["Craw Wurm"], &["Lightning Bolt", "Lightning Bolt"]),
    );
    t.cast_and_resolve(A, "Pariah", &[t.target("Craw Wurm")]);
    t.cast_and_resolve(B, "Lightning Bolt", &[me()]);
    assert_eq!((t.life(A), t.object("Craw Wurm").damage), (20, 3));
    t.cast_and_resolve(B, "Lightning Bolt", &[me()]);
    assert!(!t.lives("Craw Wurm") && !t.lives("Pariah"));
    assert_eq!(t.life(A), 20);
}

/// The target has to be another one, and the damage above X stays.
#[test]
fn captains_maneuver() {
    let mut t = duel((&["Craw Wurm"], &["Captain's Maneuver"]), (&[], &["Lightning Bolt"]));
    let maneuver = t.game.player(A).hand[0];
    t.give_priority(A);
    t.submit(Choice::Cast(maneuver));
    t.submit(Choice::Number(2));
    t.submit(Choice::Target(me()));
    assert!(!t.options().contains(&Choice::Target(me())));
    t.submit(Choice::Target(you()));
    t.whatever();
    t.resolve();
    t.cast_and_resolve(B, "Lightning Bolt", &[me()]);
    assert_eq!((t.life(A), t.life(B)), (19, 18));
}

/// Triggered mana abilities add their mana at once (rule 605.4a), and
/// Contamination only changes what the land itself gives.
#[test]
fn lands_that_give_more() {
    let forest = |field: &[&str]| {
        let mut t = real(&[field, &["Forest", "Wild Growth", "Llanowar Elves"]].concat())
            .field(A, &[field, &["Forest", "Forest", "Llanowar Elves"]].concat())
            .hand(A, &["Wild Growth"])
            .start();
        let tap = |t: &mut Table, land: ObjectId| {
            let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == land);
            let c = t.options().iter().find(of).unwrap().clone();
            t.submit(c);
        };
        let elves = t.on_field("Llanowar Elves");
        tap(&mut t, elves);
        let forests = t.all_on_field("Forest");
        t.cast_and_resolve(A, "Wild Growth", &[Target::Object(forests[0])]);
        for land in forests {
            tap(&mut t, land);
        }
        t.game.player(A).mana.to_string()
    };
    assert_eq!(forest(&[]), "{G}{G}{G}");
    // One of the six was left from the Elves.
    assert_eq!(forest(&["Mana Reflection"]), "{G}{G}{G}{G}{G}{G}");
    assert_eq!(forest(&["Contamination"]), "{B}{B}{G}");
}

/// More life, no life but less, and twice the loss in your own turn.
#[test]
fn life_that_changes() {
    let life = |a: &[&str], b: &[&str]| {
        let mut t = duel((a, &["Lightning Helix"]), (b, &[]));
        t.cast_and_resolve(A, "Lightning Helix", &[you()]);
        (t.life(A), t.life(B))
    };
    assert_eq!(life(&["Rhox Faithmender"], &[]), (26, 17));
    assert_eq!(life(&["Rhox Faithmender"], &["Tainted Remedy"]).1, 17);
    assert_eq!(life(&[], &["Tainted Remedy"]), (17, 17));
    assert_eq!(life(&["Bloodletter of Aclazotz"], &[]), (23, 14));
    assert_eq!(life(&["Sulfuric Vortex"], &[]), (20, 17));
}

/// Fog stops other creatures, but not Questing Beast and its friends (615.12).
#[test]
fn questing_beast() {
    let mut t = duel((&["Questing Beast", "Craw Wurm"], &[]), (&["Craw Wurm"], &["Fog"]));
    t.attack(&["Questing Beast"]);
    t.cast_and_resolve(B, "Fog", &[]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 16);
    t.go_to_turn(2, Step::BeginCombat);
    assert_eq!(t.life(B), 16);
}

/// Each combat, also that of the opponent, and only until the end of the turn.
#[test]
fn unnatural_growth() {
    let mut t = duel((&["Unnatural Growth", "Craw Wurm"], &[]), (&["Grizzly Bears"], &[]));
    t.to(Step::BeginCombat);
    t.resolve_all();
    assert_eq!((t.pt("Craw Wurm"), t.pt("Grizzly Bears")), ((12, 8), (2, 2)));
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.pt("Craw Wurm"), (6, 4));
    t.to(Step::BeginCombat);
    t.resolve_all();
    assert_eq!(t.pt("Craw Wurm"), (12, 8));
}

/// Rule 113.11: it can't have flying, whatever gives it that.
#[test]
fn archetype_of_imagination() {
    let mut t = duel(
        (&["Archetype of Imagination", "Grizzly Bears"], &["Murder"]),
        (&["Wind Drake"], &["Jump"]),
    );
    let flies = |t: &Table, n: &str| t.now(n).has(&Keyword::Flying);
    assert!(flies(&t, "Grizzly Bears") && !flies(&t, "Wind Drake"));
    t.cast_and_resolve(B, "Jump", &[t.target("Wind Drake")]);
    assert!(!flies(&t, "Wind Drake"));
    t.cast_and_resolve(A, "Murder", &[t.target("Archetype of Imagination")]);
    assert!(flies(&t, "Wind Drake") && !flies(&t, "Grizzly Bears"));
}

/// What comes back has haste and nothing else, so that it dies for good.
#[test]
fn hellcat_returns_once() {
    let mut t = duel((&["Hellcat, Undying Vigilante"], &["Murder", "Murder"]), (&[], &[]));
    let hellcat = "Hellcat, Undying Vigilante";
    let (power, _) = t.pt(hellcat);
    t.cast_and_resolve(A, "Murder", &[t.target(hellcat)]);
    assert_eq!(t.pt(hellcat).0, power + 1);
    assert!(t.now(hellcat).has(&Keyword::Haste) && t.now(hellcat).abilities.is_empty());
    t.cast_and_resolve(A, "Murder", &[t.target(hellcat)]);
    assert!(t.in_graveyard(A, hellcat));
}

/// A creature that died blocking it (rule 603.10a).
#[test]
fn baneclaw_marauder() {
    let mut t = duel((&["Baneblade Scoundrel"], &[]), (&["Elvish Visionary"], &[]));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.all_on_field("Baneclaw Marauder").len(), 1, "it is night");
    t.attack(&["Baneclaw Marauder"]);
    t.block(&[("Elvish Visionary", "Baneclaw Marauder")]);
    t.resolve_all();
    assert!(!t.lives("Elvish Visionary"));
    assert_eq!(t.life(B), 19);
}
