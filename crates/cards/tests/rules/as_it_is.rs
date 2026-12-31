//! What is true about real cards: states that make abilities trigger, combat
//! damage by toughness, base power, and what can't be a target.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn can_hit(t: &mut Table, p: PlayerId, spell: &str, at: Target) -> bool {
    t.give_priority(p);
    let cast = Choice::Cast(t.in_hand(p, spell));
    if !t.options().contains(&cast) {
        return false;
    }
    let mut game = t.game.clone();
    game.submit(&cast).unwrap();
    game.decision().unwrap().options.contains(&Choice::Target(at))
}

/// Rule 603.8: it triggers at once when the last Island is gone.
#[test]
fn dandan() {
    let mut t = real(&["Dandân", "Boomerang", "Mox Sapphire"])
        .field(A, &["Dandân", "Island", "Mox Sapphire", "Mox Sapphire"])
        .field(B, &["Island"])
        .hand(A, &["Boomerang"])
        .start();
    let mine = t.game.battlefield().iter().copied();
    let mine: Vec<_> = mine
        .filter(|id| t.game.object(*id).unwrap().owner == A && t.game.name(*id) == "Island")
        .collect();
    t.cast(A, "Boomerang", &[Target::Object(mine[0])]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 1);
    // The Island comes back too late.
    t.resolve_all();
    assert!(!t.lives("Dandân"));
}

/// Dark Depths loses its last counter in some other way than by paying for it.
#[test]
fn dark_depths() {
    let mut t = duel((&["Vampire Hexmage"], &["Dark Depths"]), (&[], &[]));
    let land = t.in_hand(A, "Dark Depths");
    t.submit(Choice::PlayLand(land));
    assert_eq!(counters(&t, "Dark Depths", "ice"), 10);
    let depths = t.target("Dark Depths");
    t.activate(A, "Vampire Hexmage", &[depths]);
    t.resolve_all();
    assert_eq!(t.pt("Marit Lage"), (20, 20));
}

/// "Exile it. If you do, you gain 4 life."
#[test]
fn mazemind_tome() {
    let mut t = duel((&["Mazemind Tome"], &[]), (&[], &[]));
    for n in 1..=4 {
        t.go_to_turn(2 * n - 1, Step::PrecombatMain);
        let all = t.activations("Mazemind Tome");
        t.submit(all[0].clone());
        while t.asked() != "priority" {
            let c = t.options().last().unwrap().clone();
            t.submit(c);
        }
        t.resolve_all();
        while t.asked() != "priority" {
            let c = t.options().last().unwrap().clone();
            t.submit(c);
        }
        t.resolve_all();
        assert_eq!(t.lives("Mazemind Tome"), n < 4);
    }
    assert_eq!(t.life(A), 24);
    assert!(t.in_exile("Mazemind Tome"));
}

/// Its toughness counts for the damage, and nothing else.
#[test]
fn doran_and_bark_of_doran() {
    let mut t = duel(
        (&["Doran, the Siege Tower", "Wall of Omens"], &[]),
        (&["Craw Wurm"], &[]),
    );
    t.attack(&["Doran, the Siege Tower"]);
    t.block(&[("Craw Wurm", "Doran, the Siege Tower")]);
    t.to(Step::EndCombat);
    // 5 damage does not kill a 6/4 that deals 4.
    assert!(t.lives("Doran, the Siege Tower") && !t.lives("Craw Wurm"));

    let mut t = duel((&["Bark of Doran", "Grizzly Bears", "Hill Giant"], &[]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    t.activate(A, "Bark of Doran", &[bears]);
    t.resolve_all();
    t.attack(&["Grizzly Bears"]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 17);
}

/// "Loses all abilities and becomes a blue Frog with base power and toughness
/// 1/1": counters still count (rule 613.4c).
#[test]
fn turn_to_frog() {
    let mut t = duel((&[], &["Turn to Frog", "Battlegrowth"]), (&["Serra Angel"], &[]));
    let angel = t.target("Serra Angel");
    t.cast_and_resolve(A, "Battlegrowth", &[angel]);
    t.cast_and_resolve(A, "Turn to Frog", &[angel]);
    let now = t.now("Serra Angel");
    assert!(
        !now.has(&Keyword::Flying) && now.colors == [Color::U].into() && now.subtypes == ["Frog".to_string()].into()
    );
    assert_eq!(t.pt("Serra Angel"), (2, 2));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.pt("Serra Angel"), (5, 5));
}

/// A land that is a creature with every type until the turn ends.
#[test]
fn mutavault() {
    let mut t = duel((&["Mutavault", "Goblin Chieftain"], &[]), (&[], &[]));
    t.activate(A, "Mutavault", &[]);
    t.resolve_all();
    assert_eq!(t.pt("Mutavault"), (3, 3));
    assert!(t.now("Mutavault").is(CardType::Land) && t.now("Mutavault").is_a("Goblin"));
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.now("Mutavault").is_creature());
}

/// "Power greater than its base power" (rule 208.4b): a counter does it.
#[test]
fn kutzil() {
    let mut t = duel(
        (
            &["Kutzil, Malamet Exemplar", "Grizzly Bears", "Hill Giant"],
            &["Battlegrowth"],
        ),
        (&[], &["Giant Growth"]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Battlegrowth", &[bears]);
    let hand = t.hand_size(A);
    t.attack(&["Grizzly Bears", "Hill Giant"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.hand_size(A), hand + 1);
    // No spells of the opponent on this turn.
    t.give_priority(B);
    let growth = t.in_hand(B, "Giant Growth");
    assert!(!t.options().contains(&Choice::Cast(growth)));
}

/// Also its controller can't target it with anything that isn't green.
#[test]
fn gaeas_revenge() {
    let mut t = duel(
        (&["Gaea's Revenge", "Bonesplitter"], &["Giant Growth", "Lightning Bolt"]),
        (&[], &["Giant Growth", "Lightning Bolt", "Damnation"]),
    );
    let it = t.target("Gaea's Revenge");
    assert!(t.activations("Bonesplitter").is_empty());
    for p in [A, B] {
        assert!(can_hit(&mut t, p, "Giant Growth", it));
        assert!(!can_hit(&mut t, p, "Lightning Bolt", it));
    }
}

/// Only blue or black spells of opponents, but any permanent that they target.
#[test]
fn display_of_dominance() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Display of Dominance", "Unsummon"]),
        (&[], &["Unsummon", "Lightning Bolt"]),
    );
    t.cast(A, "Display of Dominance", &[]);
    if t.asked() == "choose_mode" {
        t.submit(Choice::Mode(1));
        t.whatever();
    }
    t.resolve_all();
    let bears = t.target("Grizzly Bears");
    assert!(can_hit(&mut t, A, "Unsummon", bears));
    assert!(!can_hit(&mut t, B, "Unsummon", bears));
    assert!(can_hit(&mut t, B, "Lightning Bolt", bears));
}

/// "Protection from each of that creature's colors": as they were when it was
/// still there.
#[test]
fn eowyn() {
    let mut t = duel(
        (&["Isamaru, Hound of Konda"], &["Éowyn, Fearless Knight"]),
        (&["Craw Wurm", "Hill Giant"], &["Lightning Bolt", "Giant Growth"]),
    );
    t.cast(A, "Éowyn, Fearless Knight", &[]);
    t.resolve();
    // Craw Wurm is the only creature of the opponent with greater power.
    if t.asked() == "choose_target" {
        let wurm = t.target("Craw Wurm");
        t.submit(Choice::Target(wurm));
    }
    t.resolve_all();
    assert!(t.in_exile("Craw Wurm"));
    let dog = t.target("Isamaru, Hound of Konda");
    assert!(!can_hit(&mut t, B, "Giant Growth", dog) && can_hit(&mut t, B, "Lightning Bolt", dog));
}

/// A land that stays off the battlefield is put into the hand, as its ruling says.
#[test]
fn fecund_greenshell() {
    for enters in [true, false] {
        let mut t = setup((&["Fecund Greenshell"], &["Wall of Wood"]), (&[], &[]))
            .on_top(A, &["Forest"])
            .start();
        t.cast(A, "Wall of Wood", &[]);
        t.resolve();
        t.resolve();
        while t.asked() == "look" {
            let seen = t.options()[0].clone();
            t.submit(seen);
        }
        assert_eq!(t.asked(), "may");
        let hand = t.hand_size(A);
        if enters {
            t.yes();
        } else {
            t.no();
        }
        assert_eq!(t.hand_size(A), hand + usize::from(!enters));
    }
}
