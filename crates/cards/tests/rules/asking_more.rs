//! More real cards that ask about this turn, the last one, how a spell was cast and what
//! it was paid with, together with copies, extra turns and more than two players, after
//! the rulings of these cards.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// A spell on the stack that is called this.
fn on_stack(t: &Table, name: &str) -> Target {
    let mut stack = t.game.stack().iter().rev();
    Target::Object(stack.find(|s| t.game.name(s.id) == name).expect(name).id)
}
fn choose_target(t: &mut Table, id: Target) {
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(id));
    t.whatever();
}

/// "If it was the second spell you cast this turn."
#[test]
fn codespell_cleric() {
    let spells = ["Ornithopter", "Codespell Cleric", "Codespell Cleric"];
    let mut t = duel((&[], &spells), (&[], &["Shock"]));
    t.to(Step::PrecombatMain);
    // A spell of the opponent doesn't count.
    t.cast_and_resolve(B, "Shock", &[Target::Player(A)]);
    t.cast_and_resolve(A, "Ornithopter", &[]);
    t.cast(A, "Codespell Cleric", &[]);
    let thopter = t.target("Ornithopter");
    choose_target(&mut t, thopter);
    t.resolve_all();
    assert_eq!(counters(&t, "Ornithopter", "+1/+1"), 1);
    t.cast(A, "Codespell Cleric", &[]);
    t.resolve_all();
    assert_eq!(counters(&t, "Ornithopter", "+1/+1"), 1, "it was the third one");

    // The first one is no second spell, even if there is another one in the meantime.
    let mut t = duel((&[], &["Codespell Cleric", "Shock"]), (&[], &[]));
    t.to(Step::PrecombatMain);
    t.cast(A, "Codespell Cleric", &[]);
    t.cast(A, "Shock", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(t.life(B), 18);
    assert_eq!(counters(&t, "Codespell Cleric", "+1/+1"), 0);
}

/// "Whenever this creature attacks for the first time each turn, if it's attacking the
/// player with the most life or tied for most life." The condition comes on top: a
/// second attack is not the first one, whatever the first one was like.
#[test]
fn scourge_of_the_throne() {
    let scourge = "Scourge of the Throne";
    let combats = |t: &mut Table| {
        t.to(Step::End);
        t.steps().iter().filter(|s| **s == Step::BeginCombat).count()
    };
    let attack_again = |t: &mut Table| {
        t.resolve_all();
        t.until(|t| t.asked() == "declare_attackers");
        t.attack(&[scourge]);
        t.resolve_all();
    };
    let mut t = duel((&[scourge], &[]), (&[], &[]));
    t.attack(&[scourge]);
    attack_again(&mut t);
    // Dethrone was too much for the second time: 20, then 14.
    assert_eq!((combats(&mut t), t.life(B)), (2, 8));
}

/// The same with a player who has the most life only for the second attack.
#[test]
fn scourge_of_the_throne_later() {
    let scourge = "Scourge of the Throne";
    let mut t = setup(
        (&[scourge, "Aggravated Assault"], &["Lava Axe", "Lava Axe"]),
        (&[], &[]),
    )
    .life(A, 25)
    .start();
    t.attack(&[scourge]);
    assert!(t.game.stack().is_empty(), "the player has less life");
    t.to(Step::PostcombatMain);
    t.activate(A, "Aggravated Assault", &[]);
    t.resolve_all();
    for _ in 0..2 {
        t.cast_and_resolve(A, "Lava Axe", &[Target::Player(A)]);
    }
    assert_eq!((t.life(A), t.life(B)), (15, 15));
    t.until(|t| t.asked() == "declare_attackers");
    t.attack(&[scourge]);
    // Only dethrone triggers.
    assert_eq!(t.game.stack().len(), 1);
}

/// "Whenever one or more creatures you control deal combat damage to one or more
/// players": once for all of them (rule 603.2c).
#[test]
#[ignore = "engine: it triggers once for each player, as for \"to a player\""]
fn the_destined_thief() {
    for (all, both) in [(false, false), (true, false), (true, true)] {
        let mut t = setup((&["The Destined Thief", "Storm Crow"], &[]), (&[], &[]))
            .players(3)
            .start();
        t.until(|t| t.asked() == "declare_attackers");
        let mut at = vec![("The Destined Thief", B)];
        if all {
            at.push(("Storm Crow", if both { C } else { B }));
        }
        for (name, p) in at {
            let attacker = t.on_field(name);
            let defender = Target::Player(p);
            t.submit(Choice::Attack { attacker, defender });
        }
        if t.asked() == "declare_attackers" {
            t.submit(Choice::Done);
        }
        t.until(|t| !t.game.stack().is_empty());
        assert_eq!(t.game.stack().len(), 1, "{all} {both}");
    }
}

/// Every opponent who lost 3 or more life faces the choice, one after the other, and
/// each of them only for themselves (rule 701.55d).
#[test]
#[ignore = "card: each player who refuses makes all of them discard"]
fn davros() {
    let davros = "Davros, Dalek Creator";
    let bolt = "Lightning Bolt";
    let mut t = setup((&[davros], &[bolt, bolt]), (&[], &["Storm Crow", "Storm Crow"]))
        .players(4)
        .hand(C, &["Storm Crow", "Storm Crow"])
        .hand(D, &["Storm Crow", "Storm Crow"])
        .start();
    t.to(Step::PrecombatMain);
    for p in [B, C] {
        t.cast_and_resolve(A, bolt, &[Target::Player(p)]);
    }
    t.to(Step::End);
    t.until(|t| t.asked() != "priority");
    let mut asked = vec![];
    while t.asked() != "priority" {
        let p = t.player_to_act();
        match t.asked().as_str() {
            // Both refuse to let the other player draw.
            _ if t.options().contains(&Choice::No) => {
                asked.push(p);
                t.no();
            }
            _ => t.submit(t.options()[0].clone()),
        }
    }
    assert_eq!(asked, [B, C]);
    assert_eq!(t.all_on_field("Dalek").len(), 1);
    let hands: Vec<_> = [A, B, C, D].iter().map(|p| t.hand_size(*p)).collect();
    assert_eq!(hands, [0, 1, 1, 2]);
}

/// A copy has the bonus if a Dragon was revealed, which was a cost, but not if one was
/// controlled: the copy was not cast.
#[test]
fn a_copy_of_silumgars_scorn() {
    let scorn = "Silumgar's Scorn";
    for reveals in [false, true] {
        let field: &[&str] = if reveals { &[] } else { &["Shivan Dragon"] };
        let mut t = duel(
            (field, &[scorn, "Shivan Dragon", "Twincast"]),
            (&[], &["Divination", "Concentrate"]),
        );
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(B, "Divination", &[]);
        let it = on_stack(&t, "Divination");
        t.give_priority(A);
        let spell = t.in_hand(A, scorn);
        t.submit(Choice::Cast(spell));
        while t.asked() != "priority" {
            let c = match t.options() {
                all if all.contains(&Choice::Yes) => [Choice::No, Choice::Yes][reveals as usize].clone(),
                all if all.contains(&Choice::Target(it)) => Choice::Target(it),
                all => all[0].clone(),
            };
            t.submit(c);
        }
        let first = on_stack(&t, scorn);
        t.cast(A, "Twincast", &[first]);
        t.resolve();
        t.until(|t| t.asked() == "priority" || t.asked() == "may_pay" || t.asked() == "pay");
        while t.asked() != "priority" {
            // The same target for the copy.
            t.submit(t.options()[0].clone());
        }
        assert_eq!(t.game.stack().len(), 3, "{reveals}");
        t.pass();
        t.pass();
        // The copy asks for {1}, or counters it at once.
        assert_eq!(t.asked() == "priority", reveals, "{}", t.asked());
    }
}

/// "If you cast this spell during your main phase": a copy was not cast.
#[test]
#[ignore = "card: a copy in the main phase deals 3 as well"]
fn a_copy_of_sulfurous_blast() {
    let blast = "Sulfurous Blast";
    let mut t = duel((&[], &[blast, "Reverberate"]), (&[], &[]));
    t.to(Step::PrecombatMain);
    t.cast(A, blast, &[]);
    let it = on_stack(&t, blast);
    t.cast(A, "Reverberate", &[it]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (15, 15));
}

/// Mana from a snow source counts, whatever it paid for, but not for a creature that
/// came back.
#[test]
fn berg_strider() {
    let (strider, snow) = ("Berg Strider", "Snow-Covered Island");
    for (snows, blinks) in [(0, false), (1, false), (6, false), (6, true)] {
        let lands: Vec<_> = (0..6).map(|i| if i < snows { snow } else { "Island" }).collect();
        let lands = if snows == 1 { &lands[..5] } else { &lands[..] };
        let mut t = real(&[strider, "Essence Flux", "Grizzly Bears", "Hill Giant", snow])
            .field(A, lands)
            .hand(A, &[strider, "Essence Flux"])
            .field(B, &["Grizzly Bears", "Hill Giant"])
            .start();
        t.to(Step::PrecombatMain);
        t.cast(A, strider, &[]);
        let bears = t.target("Grizzly Bears");
        choose_target(&mut t, bears);
        t.resolve_all();
        if blinks {
            let it = t.target(strider);
            t.cast(A, "Essence Flux", &[it]);
            let giant = t.target("Hill Giant");
            choose_target(&mut t, giant);
            t.resolve_all();
            assert!(t.object("Hill Giant").tapped);
        }
        assert!(t.object("Grizzly Bears").tapped);
        t.go_to_turn(2, Step::Upkeep);
        assert_eq!(t.object("Grizzly Bears").tapped, snows > 0, "{snows}");
        assert!(!t.object("Hill Giant").tapped);
    }
}

/// "If {W} was spent", "if {B} was spent": for anything in the cost, both can be true,
/// and nothing was spent on a copy.
#[test]
fn batwing_brume() {
    let brume = "Batwing Brume";
    for (lands, copies, life) in [
        (["Plains", "Plains"], false, (20, 20)),
        (["Swamp", "Swamp"], false, (17, 19)),
        (["Plains", "Swamp"], false, (20, 19)),
        (["Swamp", "Swamp"], true, (17, 19)),
    ] {
        let mut t = real(&[brume, "Reverberate", "Grizzly Bears", "Hill Giant"])
            .field(A, &[&lands[..], &["Mountain"; 2], &["Grizzly Bears"]].concat())
            .hand(A, &[brume, "Reverberate"])
            .field(B, &["Hill Giant"])
            .start();
        t.go_to_turn(2, Step::BeginCombat);
        t.go_to_attackers();
        t.attack_what(Target::Player(A), &["Hill Giant"]);
        t.cast(A, brume, &[]);
        if copies {
            let it = on_stack(&t, brume);
            t.cast(A, "Reverberate", &[it]);
        }
        t.resolve_all();
        t.to(Step::PostcombatMain);
        // One attacking creature: its controller loses 1 life.
        assert_eq!((t.life(A), t.life(B)), life, "{lands:?} {copies}");
    }
}

/// "If the amount of mana spent to cast it was less than its mana value": X counts, and
/// neither life nor a tapped creature is mana.
#[test]
fn tokka_and_rahzar() {
    let terrible = "Tokka & Rahzar, Terrible Twos";
    let hits = |spell: &str, field: &[&str], more: &[&str]| {
        let mut t = duel((field, &[spell]), (&[terrible], more));
        t.to(Step::PrecombatMain);
        t.give_priority(A);
        let it = t.in_hand(A, spell);
        t.submit(Choice::Cast(it));
        while t.asked() != "priority" {
            let c = match t.options() {
                all if all.contains(&Choice::Target(Target::Player(B))) => Choice::Target(Target::Player(B)),
                all if t.asked() == "choose_x" => all.iter().find(|c| **c == Choice::Number(3)).unwrap().clone(),
                all => all[0].clone(),
            };
            t.submit(c);
        }
        let triggers = t.game.stack().len() - 1;
        t.resolve_all();
        triggers
    };
    assert_eq!(hits("Blaze", &[], &[]), 0);
    assert_eq!(hits("Lava Axe", &[], &[]), 0);
    assert_eq!(hits("Lava Axe", &["Goblin Electromancer"], &[]), 1);
    // More mana than the mana value is no less.
    assert_eq!(hits("Lava Axe", &["Sphere of Resistance"], &[]), 0);
    assert_eq!(
        hits("Lava Axe", &["Sphere of Resistance", "Goblin Electromancer"], &[]),
        0
    );
    assert_eq!(hits("Ornithopter", &[], &[]), 0);
}

/// Vexing Bauble looks at the mana, not at the mana cost: a spell for {0} that costs
/// more is safe, one that was paid for with life is not.
#[test]
fn vexing_bauble_and_costs() {
    for (spell, field, safe) in [
        ("Lotus Petal", &[][..], false),
        ("Lotus Petal", &["Sphere of Resistance"], true),
        ("Gitaxian Probe", &[], true),
    ] {
        let mut t = duel((field, &[spell]), (&["Vexing Bauble"], &[]));
        t.to(Step::PrecombatMain);
        let targets = [Target::Player(B)];
        t.cast(A, spell, if spell == "Gitaxian Probe" { &targets } else { &[] });
        let triggers = t.game.stack().len() - 1;
        assert_eq!(triggers == 0, safe, "{spell} {field:?}");
    }
    let mut t = real(&["Gitaxian Probe", "Vexing Bauble"])
        .field(B, &["Vexing Bauble"])
        .hand(A, &["Gitaxian Probe"])
        .start();
    t.to(Step::PrecombatMain);
    t.cast(A, "Gitaxian Probe", &[Target::Player(B)]);
    assert_eq!((t.life(A), t.game.stack().len()), (18, 2));
    t.resolve_all();
    assert_eq!(t.hand_size(A), 0);
}

/// Hallar left before the ability resolves: no counter, but the counters that were there
/// count (rule 608.2h).
#[test]
fn hallar() {
    for dies in [false, true] {
        let mut t = duel(
            (&["Hallar, the Firefletcher"], &["Burst Lightning", "Burst Lightning"]),
            (&[], &["Murder"]),
        );
        t.to(Step::PrecombatMain);
        let kicked = |t: &mut Table| {
            t.give_priority(A);
            let it = t.in_hand(A, "Burst Lightning");
            t.submit(Choice::Cast(it));
            while t.asked() != "priority" {
                let c = match t.options() {
                    all if all.contains(&Choice::Yes) => Choice::Yes,
                    all if all.contains(&Choice::Target(Target::Player(B))) => Choice::Target(Target::Player(B)),
                    all => all[0].clone(),
                };
                t.submit(c);
            }
        };
        kicked(&mut t);
        t.resolve_all();
        assert_eq!(t.life(B), 20 - 4 - 1);
        kicked(&mut t);
        if dies {
            let it = t.target("Hallar, the Firefletcher");
            t.cast(B, "Murder", &[it]);
        }
        t.resolve_all();
        assert_eq!(t.life(B), 15 - 4 - if dies { 1 } else { 2 });
    }
}

/// "If that player attacked you during their last turn": they declared an attacker that
/// attacked you, not a planeswalker (ruling).
#[test]
fn o_kagachi() {
    let kami = "O-Kagachi, Vengeful Kami";
    for (at, exiles) in [("you", true), ("walker", false), ("nothing", false)] {
        let mut t = duel((&[kami, "Jace Beleren"], &[]), (&["Storm Crow", "Grizzly Bears"], &[]));
        t.go_to_turn(2, Step::BeginCombat);
        t.go_to_attackers();
        match at {
            "you" => t.attack_what(Target::Player(A), &["Storm Crow"]),
            "walker" => t.attack_what(t.target("Jace Beleren"), &["Storm Crow"]),
            _ => t.submit(Choice::Done),
        }
        t.go_to_turn(3, Step::PrecombatMain);
        t.attack(&[kami]);
        t.until(|t| t.asked() == "choose_target" || t.game.step() == Step::PostcombatMain);
        assert_eq!(t.asked() == "choose_target", exiles, "{at}");
    }
}

/// Two Jars: the hands come back at the end step, first the seven cards that the first
/// one gave, then the hands from the start.
#[test]
fn memory_jar_twice() {
    let mut t = setup(
        (&["Memory Jar", "Memory Jar"], &["Shock"]),
        (&[], &["Murder", "Murder"]),
    )
    .library_size(A, 30)
    .library_size(B, 30)
    .start();
    t.to(Step::PrecombatMain);
    for n in [2, 1] {
        let jars = t.all_on_field("Memory Jar");
        assert_eq!(jars.len(), n);
        let c = t.activations_of(jars[0])[0].clone();
        t.submit(c);
        t.whatever();
        t.resolve_all();
        assert_eq!((t.hand_size(A), t.hand_size(B)), (7, 7));
    }
    assert!(!t.holds(A, "Shock"));
    t.to(Step::End);
    assert_eq!(t.game.stack().len(), 2);
    t.whatever();
    t.resolve_all();
    // Whichever comes back first is discarded by the other one.
    let hands = (t.hand_size(A), t.hand_size(B));
    assert!(hands == (1, 2) || hands == (7, 7), "{hands:?}");
    assert_eq!(hands == (1, 2), t.holds(A, "Shock"));
    let grave = |p| t.game.player(p).graveyard.len();
    assert_eq!(grave(A) + t.hand_size(A), 2 + 1 + 14);
}

/// "If it attacked or blocked this combat", in two combats of a turn. A Dragster that is
/// gone gets no counter, and the ones that it had are too few or enough (rule 608.2h).
#[test]
fn daredevil_dragster() {
    let dragster = "Daredevil Dragster";
    for goes in [None, Some(0), Some(1)] {
        let mut t = duel(
            (&[dragster, "Craw Wurm", "Aggravated Assault"], &[]),
            (&[], &["Disenchant"]),
        );
        let attack = |t: &mut Table| {
            t.until(|t| t.game.step() == Step::BeginCombat && t.asked() == "priority");
            t.give_priority(A);
            let crew = t.activations(dragster)[0].clone();
            t.submit(crew);
            t.whatever();
            t.resolve();
            t.until(|t| t.asked() == "declare_attackers");
            t.attack(&[dragster]);
            t.until(|t| t.game.step() == Step::EndCombat && !t.game.stack().is_empty());
        };
        attack(&mut t);
        if goes == Some(0) {
            let it = t.target(dragster);
            t.cast(B, "Disenchant", &[it]);
        }
        t.resolve_all();
        if goes == Some(0) {
            assert_eq!(t.hand_size(A), 0);
            continue;
        }
        assert_eq!((counters(&t, dragster, "velocity"), t.hand_size(A)), (1, 0));
        t.to(Step::PostcombatMain);
        t.activate(A, "Aggravated Assault", &[]);
        t.resolve_all();
        attack(&mut t);
        if goes == Some(1) {
            let it = t.target(dragster);
            t.cast(B, "Disenchant", &[it]);
        }
        t.resolve_all();
        assert!(!t.lives(dragster));
        // The second counter never came, and one is not enough.
        assert_eq!(t.hand_size(A), if goes.is_none() { 2 } else { 0 });
    }
}

/// "If you've cast another blue spell this turn": not itself, and a Thief that was not
/// cast can count the one it was before.
#[test]
fn dream_thief() {
    let thief = "Dream Thief";
    for (first, draws) in [(None, 0), (Some("Shock"), 0), (Some("Opt"), 1)] {
        let mut t = setup((&[], &[thief, "Shock", "Opt", "Essence Flux"]), (&[], &["Opt"])).start();
        t.to(Step::PrecombatMain);
        t.cast_and_resolve(B, "Opt", &[]);
        t.whatever();
        t.resolve_all();
        if let Some(first) = first {
            let to = [Target::Player(B)];
            t.cast(A, first, if first == "Shock" { &to } else { &[] });
            t.resolve();
            t.whatever();
        }
        let before = t.hand_size(A);
        t.cast(A, thief, &[]);
        t.resolve_all();
        assert_eq!(t.hand_size(A), before - 1 + draws, "{first:?}");
        // Now there was a blue spell besides this Thief: the old one, and the Flux.
        let it = t.target(thief);
        let before = t.hand_size(A);
        t.cast(A, "Essence Flux", &[it]);
        t.resolve_all();
        assert_eq!(t.hand_size(A), before);
    }
}
