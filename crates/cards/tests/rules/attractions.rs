//! Real Attractions, and cards that care about them.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// A game that starts with a roll which visits something, or with one that
/// doesn't. All of the real ones have the 6 lit up.
fn visited(yes: bool, setup: impl Fn() -> Setup) -> Table {
    let mut games = (0..100).map(|seed| setup().start_with(seed));
    // The visit is on the stack, or asks for its targets.
    let fits = |t: &Table| (t.game.stack().is_empty() && t.has_priority()) != yes;
    games.find(fits).expect("a die like that")
}
fn object(t: &mut Table, name: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{name} is not among {:?}", t.options())));
}

/// "After the first combat phase this turn, there's an additional combat phase. At the
/// beginning of that combat, untap all creatures that attacked this turn."
#[test]
fn swinging_ship() {
    let mut t = visited(true, || {
        setup((&["Swinging Ship", "Grizzly Bears", "Hill Giant"], &[]), (&[], &[]))
    });
    t.resolve_all();
    t.attack(&["Grizzly Bears"]);
    t.until(|t| t.game.step() == Step::EndCombat);
    assert_eq!(t.life(B), 18);
    assert!(t.object("Grizzly Bears").tapped);
    t.until(|t| t.game.step() == Step::BeginCombat);
    t.resolve_all();
    assert!(!t.object("Grizzly Bears").tapped);
    t.attack(&["Grizzly Bears", "Hill Giant"]);
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert_eq!((t.life(B), t.game.turn()), (13, 1));
}

/// "Choose an opponent. They choose a creature they control, then you choose a creature you
/// control. You may exile the chosen creatures ... Otherwise, the chosen creatures fight."
#[test]
fn tunnel_of_love() {
    let table = || {
        let mut t = visited(true, || {
            setup(
                (&["Tunnel of Love", "Hill Giant", "Grizzly Bears"], &[]),
                (&["Trained Armodon", "Air Elemental"], &[]),
            )
        });
        t.resolve();
        assert_eq!(t.asked_player(), B);
        object(&mut t, "Trained Armodon");
        assert_eq!(t.asked_player(), A);
        object(&mut t, "Hill Giant");
        t
    };
    let mut t = table();
    t.yes();
    assert!(!t.lives("Trained Armodon") && !t.lives("Hill Giant"));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.game.object(t.on_field("Trained Armodon")).unwrap().owner, B);
    assert!(t.lives("Hill Giant"));

    let mut t = table();
    t.no();
    // Three damage to each of them.
    assert!(t.in_graveyard(A, "Hill Giant") && t.in_graveyard(B, "Trained Armodon"));
}

/// "Exile the top X cards of your library, where X is the number of Attractions you've visited
/// this turn. You may play those cards this turn. At the beginning of the next end step, if any
/// of those cards remain exiled, put them on the bottom of your library in any order."
#[test]
fn storybook_ride() {
    let mut t = visited(true, || {
        let s = setup_and((&["Storybook Ride"], &[]), (&[], &[]), &["Raging Goblin", "Shock"]);
        s.on_top(A, &["Raging Goblin", "Shock"])
    });
    let left = t.game.player(A).library.len();
    t.resolve();
    assert_eq!(t.game.player(A).library.len(), left - 1);
    assert!(t.in_exile("Raging Goblin") && !t.in_exile("Shock"));
    let id = t.game.exile()[0];
    t.submit(Choice::Cast(id));
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve();
    t.go_to_turn(2, Step::Upkeep);
    // It was played, so it stays.
    assert!(t.lives("Raging Goblin"));
    assert_eq!(t.game.player(A).library.len(), left - 1);
}

#[test]
fn storybook_ride_without_playing() {
    let mut t = visited(true, || {
        setup_and((&["Storybook Ride"], &[]), (&[], &[]), &["Shock"]).on_top(A, &["Shock"])
    });
    t.resolve();
    assert!(t.in_exile("Shock"));
    t.go_to_turn(2, Step::Upkeep);
    let bottom = t.game.player(A).library[0];
    assert_eq!(t.game.name(bottom), "Shock");
}

/// "Put a midway counter on it. For as long as that Attraction is on the battlefield, whenever
/// you visit it, copy the exiled card. You may cast the copy without paying its mana cost."
#[test]
fn myra_the_magnificent() {
    let mut seen = [false; 2];
    for seed in 0..12 {
        let mut s = setup_and(
            (&["Myra the Magnificent", "Information Booth"], &[]),
            (&[], &[]),
            &["Lava Spike", "Divination"],
        );
        s.seat(A).graveyard = vec!["Lava Spike".into(), "Divination".into()];
        let mut t = s.library_size(A, 9).start_with(seed);
        t.resolve_all();
        let c = t.activations("Myra the Magnificent")[0].clone();
        t.submit(c);
        t.submit(Choice::Number(1));
        // Divination has mana value 3.
        while !t.has_priority() {
            assert_eq!(t.options().len(), 1);
            t.whatever();
        }
        t.resolve();
        assert_eq!(counters(&t, "Information Booth", "midway"), 1);
        assert!(t.in_exile("Lava Spike"));
        assert!(t.activations("Myra the Magnificent").is_empty());
        t.go_to_turn(3, Step::PrecombatMain);
        let lit = !t.game.stack().is_empty();
        seen[lit as usize] = true;
        while !(t.has_priority() && t.game.stack().is_empty()) {
            match t.asked().as_str() {
                "priority" => t.resolve(),
                "choose_target" => t.submit(Choice::Target(Target::Player(B))),
                _ => {
                    let c = t
                        .options()
                        .iter()
                        .find(|c| !matches!(c, Choice::No | Choice::Done | Choice::Pass));
                    let c = c.unwrap().clone();
                    t.submit(c);
                }
            }
        }
        assert_eq!(t.life(B), if lit { 17 } else { 20 });
        assert!(t.in_exile("Lava Spike"));
    }
    assert_eq!(seen, [true; 2]);
}

/// "Has indestructible as long as you've visited an Attraction this turn."
#[test]
fn soul_swindler() {
    for yes in [false, true] {
        let mut t = visited(yes, || {
            setup((&["Soul Swindler", "Information Booth"], &["Murder"]), (&[], &[]))
        });
        let it = t.target("Soul Swindler");
        t.cast_and_resolve(A, "Murder", &[it]);
        assert_eq!(t.lives("Soul Swindler"), yes);
    }
}

/// "Destroy target creature. Destroy up to one other target creature for each Attraction you've
/// visited this turn."
#[test]
fn black_hole() {
    for yes in [false, true] {
        let mut t = visited(yes, || {
            setup(
                (&["Information Booth"], &["Black Hole"]),
                (&["Hill Giant", "Grizzly Bears"], &[]),
            )
        });
        t.resolve_all();
        let (a, b) = (t.target("Hill Giant"), t.target("Grizzly Bears"));
        let targets = [a, b];
        t.cast(A, "Black Hole", &targets[..1 + yes as usize]);
        t.resolve();
        assert_eq!((t.lives("Hill Giant"), t.lives("Grizzly Bears")), (false, !yes));
    }
}

/// "Target creature you control ... each other creature you control becomes a copy of it until
/// end of turn", and lets go of it later.
#[test]
fn hall_of_mirrors() {
    let mut t = visited(true, || {
        setup(
            (&["Hall of Mirrors", "Air Elemental", "Grizzly Bears"], &[]),
            (&[], &[]),
        )
    });
    let it = t.target("Air Elemental");
    while !t.has_priority() {
        t.submit(Choice::Target(it));
    }
    t.resolve_all();
    assert_eq!(t.all_on_field("Air Elemental").len(), 2);
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.lives("Grizzly Bears"));
}
