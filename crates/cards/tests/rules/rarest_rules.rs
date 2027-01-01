//! Rules that only one or two of the seldom played cards need: who assigns
//! which combat damage, blocks that are exchanged, and mana for a few costs.

use crate::by_hand_more::*;
use crate::hand_written::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

const ME: Target = Target::Player(A);
const YOU: Target = Target::Player(B);

fn tap_for_mana(t: &mut Table, land: ObjectId) {
    let taps = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == land);
    let c = t.options().iter().find(taps).unwrap().clone();
    t.submit(c);
}

fn mana(t: &Table, p: PlayerId) -> u32 {
    t.game.player(p).mana.total()
}

/// Only these permanents, without any other lands.
fn only(a: (&[&str], &[&str]), b: (&[&str], &[&str]), others: &[&str]) -> Setup {
    setup_and(a, b, others).field(A, a.0).field(B, b.0)
}

/// Rule 605.1a: it adds more mana if something is true, and is a mana ability
/// all the same.
#[test]
fn urzas_lands() {
    let all = ["Urza's Tower", "Urza's Mine", "Urza's Power Plant"];
    for n in [2, 3] {
        let mut t = only((&all[..n], &["Manalith"]), (&[], &[]), &[]).start();
        assert!(t.activations("Urza's Tower").is_empty());
        assert_eq!(t.castable("Manalith"), n == 3);
        let tower = t.on_field("Urza's Tower");
        tap_for_mana(&mut t, tower);
        assert_eq!(mana(&t, A), if n == 3 { 3 } else { 1 });
        assert!(t.game.stack().is_empty());
    }
}

/// Two small burns are not enough, one that is large enough by itself is.
#[test]
fn ogre_enforcer() {
    let spells = ["Shock", "Shock", "Shock", "Flame Slash"];
    let mut t = duel((&["Ogre Enforcer"], &spells), (&[], &[]));
    let ogre = t.target("Ogre Enforcer");
    for _ in 0..3 {
        t.cast_and_resolve(A, "Shock", &[ogre]);
    }
    assert!(t.lives("Ogre Enforcer") && t.object("Ogre Enforcer").damage == 6);
    t.cast_and_resolve(A, "Flame Slash", &[ogre]);
    assert!(!t.lives("Ogre Enforcer"));
}

#[test]
fn cunning_giant() {
    for hits in [true, false] {
        let mut t = duel((&["Cunning Giant"], &[]), (&["Hill Giant"], &[]));
        t.attack(&["Cunning Giant"]);
        t.go_to_damage_choice();
        assert_eq!(t.damage_choices(t.target("Hill Giant")), [0, 4]);
        t.submit(Choice::Number(if hits { 4 } else { 0 }));
        t.to(Step::PostcombatMain);
        assert_eq!((t.lives("Hill Giant"), t.life(B)), (!hits, if hits { 20 } else { 16 }));
    }
}

/// As it is blocked it deals damage as any other creature does.
#[test]
fn cunning_giant_that_is_blocked() {
    let mut t = duel((&["Cunning Giant"], &[]), (&["Hill Giant", "Grizzly Bears"], &[]));
    t.attack(&["Cunning Giant"]);
    t.block(&[("Grizzly Bears", "Cunning Giant")]);
    t.to(Step::PostcombatMain);
    assert!(t.lives("Hill Giant") && !t.lives("Grizzly Bears") && t.life(B) == 20);
}

/// The defending player and any number of creatures, whether it is blocked or not.
#[test]
fn butcher_orgg() {
    for blocked in [false, true] {
        let mut t = duel(
            (&["Butcher Orgg"], &[]),
            (&["Hill Giant", "Grizzly Bears", "Storm Crow"], &[]),
        );
        t.attack(&["Butcher Orgg"]);
        if blocked {
            t.block(&[("Storm Crow", "Butcher Orgg")]);
        }
        t.go_to_damage_choice();
        while let DecisionKind::AssignDamage { to, .. } = *t.kind() {
            let n = match to.object().map(|o| t.game.name(o).to_string()).as_deref() {
                Some("Hill Giant") => 3,
                Some("Grizzly Bears") => 2,
                _ => 0,
            };
            t.submit(Choice::Number(n));
        }
        t.to(Step::PostcombatMain);
        assert!(!t.lives("Hill Giant") && !t.lives("Grizzly Bears") && t.lives("Storm Crow"));
        assert_eq!(t.life(B), 19);
    }
}

/// Only damage of what targets it.
#[test]
fn silhouette() {
    let mut t = duel(
        (&["Hill Giant"], &["Silhouette"]),
        (&[], &["Lightning Bolt", "Pestilence"]),
    );
    let giant = t.target("Hill Giant");
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Pestilence", &[]);
    t.cast_and_resolve(A, "Silhouette", &[giant]);
    t.cast_and_resolve(B, "Lightning Bolt", &[giant]);
    assert_eq!(t.object("Hill Giant").damage, 0);
    t.activate(B, "Pestilence", &[]);
    t.resolve_all();
    assert_eq!(t.object("Hill Giant").damage, 1);
}

#[test]
fn suffocation() {
    let mut t = duel((&[], &["Suffocation"]), (&[], &["Lightning Bolt"]));
    assert!(!t.castable("Suffocation"));
    t.cast_and_resolve(B, "Lightning Bolt", &[ME]);
    let n = t.hand_size(A);
    t.cast_and_resolve(A, "Suffocation", &[]);
    assert_eq!((t.life(A), t.life(B)), (17, 16));
    t.go_to_turn(2, Step::Draw);
    assert_eq!(t.hand_size(A), n);
}

/// A red spell is no red source any more.
#[test]
fn ghostly_flame() {
    for flame in [false, true] {
        let field: &[&str] = if flame {
            &["Sphere of Law", "Ghostly Flame"]
        } else {
            &["Sphere of Law"]
        };
        let mut t = setup_and((field, &[]), (&[], &["Lightning Bolt"]), &["Ghostly Flame"]).start();
        t.cast_and_resolve(B, "Lightning Bolt", &[ME]);
        assert_eq!(t.life(A), if flame { 17 } else { 19 });
    }
}

#[test]
fn minamos_meddling() {
    let mut t = duel(
        (&[], &["Minamo's Meddling"]),
        (&[], &["Reach Through Mists", "Glacial Ray", "Hill Giant"]),
    );
    t.give_priority(B);
    let spell = t.in_hand(B, "Reach Through Mists");
    t.submit(Choice::Cast(spell));
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "splice" => t.options()[0].clone(),
            "choose_target" => at(A),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    assert!(t.holds(B, "Glacial Ray"));
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(A, "Minamo's Meddling", &[spell]);
    assert!(!t.holds(B, "Glacial Ray") && t.holds(B, "Hill Giant"));
    assert_eq!(t.life(A), 20);
}

/// Its mana is for cumulative upkeep, and for nothing else.
#[test]
fn adarkar_unicorn() {
    let mut t = only(
        (&["Adarkar Unicorn", "Mystic Remora"], &["Think Twice"]),
        (&[], &[]),
        &[],
    )
    .start();
    assert!(!t.castable("Think Twice"));
    t.go_to_turn(3, Step::Upkeep);
    answer(&mut t, &["Pay", "Yes"]);
    assert!(t.lives("Mystic Remora") && t.object("Adarkar Unicorn").tapped);
}

#[test]
fn snowfall() {
    let mut t = only((&["Snowfall", "Island"], &["Think Twice"]), (&[], &[]), &[]).start();
    assert!(!t.castable("Think Twice"));
    for turn in [3, 5] {
        t.go_to_turn(turn, Step::Upkeep);
        let island = t.on_field("Island");
        tap_for_mana(&mut t, island);
        t.yes();
        assert!(!t.castable("Think Twice") && t.game.stack().len() == 1);
        answer(&mut t, &["Pay", "Yes"]);
        assert!(t.lives("Snowfall"));
    }
    // Three are too much for one Island.
    t.go_to_turn(7, Step::Upkeep);
    answer(&mut t, &["Pay", "Yes"]);
    assert!(!t.lives("Snowfall"));
}

#[test]
fn jandors_ring() {
    let mut t = setup((&["Jandor's Ring"], &["Hill Giant"]), (&[], &[]))
        .on_top(A, &["Hill Giant", "Hill Giant"])
        .start();
    assert!(t.activations("Jandor's Ring").is_empty());
    t.go_to_turn(3, Step::PrecombatMain);
    let drawn = *t.game.player(A).hand.last().unwrap();
    t.activate(A, "Jandor's Ring", &[]);
    assert_eq!(offered(&t), [format!("Hill Giant #{}", drawn.0)]);
    t.whatever();
    t.resolve_all();
    assert!(!t.game.player(A).hand.contains(&drawn) && t.hand_size(A) == 2);
}

#[test]
fn backdraft() {
    let bears = ["Grizzly Bears", "Hill Giant", "Craw Wurm"];
    let mut t = duel((&bears, &["Backdraft"]), (&[], &["Pyroclasm"]));
    assert!(!t.castable("Backdraft") || t.life(B) == 20);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Pyroclasm", &[]);
    t.cast_and_resolve(A, "Backdraft", &[]);
    finish(&mut t, true);
    assert_eq!((t.life(A), t.life(B)), (20, 17));
}

/// A Swamp for each black mana symbol, of spells and of abilities.
#[test]
fn drought() {
    let mut t = duel(
        (&["Drought", "Drudge Skeletons", "Hill Giant"], &["Murder"]),
        (&[], &[]),
    );
    let swamps = |t: &Table| mine(t, A, "Swamp");
    let giant = t.target("Hill Giant");
    t.cast(A, "Murder", &[giant]);
    t.whatever();
    assert_eq!(swamps(&t), 6);
    t.resolve_all();
    t.activate(A, "Drudge Skeletons", &[]);
    t.whatever();
    assert_eq!(swamps(&t), 5);
}

#[test]
fn whippoorwill() {
    let mut t = duel(
        (&["Whippoorwill"], &["Lightning Bolt"]),
        (&["Hill Giant"], &["Healing Salve"]),
    );
    let giant = t.target("Hill Giant");
    t.activate(A, "Whippoorwill", &[giant]);
    t.resolve_all();
    t.give_priority(B);
    let salve = t.in_hand(B, "Healing Salve");
    t.submit(Choice::Cast(salve));
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => Choice::Target(giant),
            "pay_mana" => Choice::AutoPay,
            _ => t.options().last().unwrap().clone(),
        };
        t.submit(c);
    }
    t.resolve_all();
    t.cast_and_resolve(A, "Lightning Bolt", &[giant]);
    t.resolve_all();
    assert!(t.in_exile("Hill Giant"));
}

/// The blockers of two attackers are exchanged, or what two blockers block.
#[test]
fn exchanged_blocks() {
    for name in ["General Jarkeld", "Sorrow's Path"] {
        let mut t = duel(
            (&[name, "Hill Giant", "Craw Wurm"], &["Giant Growth"]),
            (&["Runeclaw Bear", "Wall of Stone"], &[]),
        );
        t.attack(&["Hill Giant", "Craw Wurm"]);
        t.block(&[("Runeclaw Bear", "Craw Wurm"), ("Wall of Stone", "Hill Giant")]);
        let what = match name {
            "General Jarkeld" => ["Hill Giant", "Craw Wurm"],
            _ => ["Runeclaw Bear", "Wall of Stone"],
        };
        let what = what.map(|n| t.target(n));
        t.activate(A, name, &what);
        t.resolve_all();
        t.to(Step::PostcombatMain);
        let wall = t.object("Wall of Stone").damage;
        let hurt = if name == "Sorrow's Path" { 2 } else { 0 };
        assert_eq!((t.lives("Hill Giant"), wall), (hurt == 0, 6), "{name}");
        assert_eq!(t.life(A), 20 - hurt);
        assert!(!t.lives("Runeclaw Bear"));
    }
}

#[test]
fn johan() {
    let mut t = duel((&["Johan", "Grizzly Bears"], &[]), (&[], &[]));
    t.until(|t| t.asked() == "may");
    t.yes();
    t.go_to_attackers();
    let johan = t.on_field("Johan");
    assert!(!t
        .options()
        .iter()
        .any(|c| matches!(c, Choice::Attack { attacker, .. } if *attacker == johan)));
    t.attack(&["Grizzly Bears"]);
    assert!(!t.object("Grizzly Bears").tapped);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);
}

#[test]
fn qarsi_deceiver() {
    let three = ["Qarsi Deceiver"; 3];
    let t = only((&three, &["Battering Craghorn", "Manalith"]), (&[], &[]), &[]).start();
    assert!(!t.castable("Manalith"));
    let card = t.in_hand(A, "Battering Craghorn");
    let ways = |c: &&Choice| matches!(c, Choice::Cast(o) | Choice::CastAs { object: o, .. } if *o == card);
    assert_eq!(t.options().iter().filter(ways).count(), 1);
}

/// Each other Dinosaur enters with a counter of each kind that is on it.
#[test]
fn blue_loyal_raptor() {
    let name = "Blue, Loyal Raptor";
    let mut t = duel((&[name], &["Battlegrowth", "Ripjaw Raptor", "Hill Giant"]), (&[], &[]));
    let blue = t.target(name);
    t.cast_and_resolve(A, "Battlegrowth", &[blue]);
    t.cast_and_resolve(A, "Ripjaw Raptor", &[]);
    t.cast_and_resolve(A, "Hill Giant", &[]);
    assert_eq!(counters(&t, "Ripjaw Raptor", "+1/+1"), 1);
    assert_eq!(counters(&t, "Hill Giant", "+1/+1"), 0);
}

/// It shares a name with whatever nonlegendary creature there is.
#[test]
fn spy_kit() {
    let mut t = duel(
        (
            &["Spy Kit", "Grizzly Bears", "Hill Giant", "Savannah Lions"],
            &["Echoing Courage"],
        ),
        (&[], &[]),
    );
    let (bears, lions) = (t.target("Grizzly Bears"), t.target("Savannah Lions"));
    t.activate(A, "Spy Kit", &[bears]);
    t.resolve_all();
    t.cast_and_resolve(A, "Echoing Courage", &[lions]);
    assert_eq!((t.pt("Savannah Lions"), t.pt("Hill Giant")), ((4, 3), (3, 3)));
    let it = bears.object().unwrap();
    let c = t.game.characteristics(it).unwrap();
    assert_eq!((c.power, c.toughness), (Some(5), Some(5)));
}

#[test]
fn beamsplitter_mage() {
    let mage = "Beamsplitter Mage";
    let mut t = duel(
        (&[mage, "Grizzly Bears", "Hill Giant", "Memnite"], &["Giant Growth"]),
        (&["Craw Wurm"], &[]),
    );
    let it = t.target(mage);
    t.cast(A, "Giant Growth", &[it]);
    t.until(|t| !t.has_priority());
    assert_eq!(t.options().len(), 3);
    pick(&mut t, "Hill Giant");
    t.resolve_all();
    assert_eq!(
        (t.pt(mage), t.pt("Hill Giant"), t.pt("Memnite")),
        ((5, 5), (6, 6), (1, 1))
    );
}

/// One for each creature that would deal it, however much it is divided.
#[test]
fn cover_of_winter() {
    let mut t = duel(
        (&["Cover of Winter", "Snow-Covered Plains", "Grizzly Bears"], &[]),
        (&["Hill Giant", "Craw Wurm"], &[]),
    );
    t.activate(A, "Cover of Winter", &[]);
    t.resolve_all();
    assert_eq!(counters(&t, "Cover of Winter", "age"), 1);
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(ME, &["Hill Giant", "Craw Wurm"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(A), 20 - 2 - 5);
}

#[test]
fn serene_sleuth() {
    let name = "Serene Sleuth";
    let mut t = duel((&[name, "Grizzly Bears"], &[]), (&[], &["Disrupt Decorum"]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Disrupt Decorum", &[]);
    t.go_to_turn(3, Step::BeginCombat);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Clue"), 2);
    t.go_to_attackers();
    assert!(t.options().contains(&Choice::Done));
}

/// Who is attacked says which blocker all the damage goes to.
#[test]
fn defensive_formation() {
    let mut t = duel(
        (&["Defensive Formation", "Hill Giant", "Wall of Stone"], &[]),
        (&["Craw Wurm"], &[]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(ME, &["Craw Wurm"]);
    t.block(&[("Hill Giant", "Craw Wurm"), ("Wall of Stone", "Craw Wurm")]);
    t.go_to_damage_choice();
    assert_eq!(t.asked_player(), A);
    while let DecisionKind::AssignDamage { to, .. } = *t.kind() {
        let n = if to == t.target("Wall of Stone") { 6 } else { 0 };
        t.submit(Choice::Number(n));
    }
    t.to(Step::PostcombatMain);
    assert!(t.lives("Hill Giant") && t.lives("Wall of Stone"));
    assert_eq!(t.object("Wall of Stone").damage, 6);
}

/// What could have attacked and didn't.
#[test]
fn season_of_the_witch() {
    let field = ["Season of the Witch", "Hill Giant", "Grizzly Bears", "Wall of Stone"];
    let mut t = duel((&field, &["Savannah Lions"]), (&["Craw Wurm"], &[]));
    t.attack(&["Grizzly Bears"]);
    t.to(Step::PostcombatMain);
    t.cast_and_resolve(A, "Savannah Lions", &[]);
    t.to(Step::End);
    t.resolve_all();
    let lives = [
        "Hill Giant",
        "Grizzly Bears",
        "Wall of Stone",
        "Savannah Lions",
        "Craw Wurm",
    ]
    .map(|n| t.lives(n));
    assert_eq!(lives, [false, true, true, true, true]);
}

#[test]
fn cultivator_drone() {
    let field = ["Cultivator Drone", "Cultivator Drone", "Forest", "Forest"];
    let t = only(
        (&field, &["Thought-Knot Seer", "Hill Giant", "Manalith"]),
        (&[], &[]),
        &[],
    )
    .start();
    assert!(t.castable("Thought-Knot Seer") && t.castable("Manalith"));
    assert!(!t.castable("Hill Giant"));
}

/// Abilities of lands that are not for mana: taken from one, given to the other.
#[test]
fn sharkey_tyrant_of_the_shire() {
    let name = "Sharkey, Tyrant of the Shire";
    let mut t = duel((&[name], &[]), (&["Strip Mine", "Craw Wurm"], &[]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(B);
    assert!(t.activations("Strip Mine").is_empty());
    let mine = t.target("Strip Mine");
    t.activate(A, name, &[mine]);
    t.resolve_all();
    assert!(!t.lives("Strip Mine") && !t.lives(name));
}

#[test]
fn keen_eared_sentry() {
    let two = ["Veteran Dungeoneer", "Veteran Dungeoneer"];
    for name in ["Keen-Eared Sentry", "Hill Giant"] {
        let mut t = duel((&[name], &[]), (&[], &two));
        t.go_to_turn(2, Step::PrecombatMain);
        for _ in two {
            t.cast(B, two[0], &[]);
            finish(&mut t, true);
        }
        let rooms = t.log.iter().filter(|e| matches!(e, Event::Ventured { .. })).count();
        assert_eq!(rooms, if name == "Hill Giant" { 2 } else { 1 });
    }
}

#[test]
fn cellar_door() {
    let mut s = setup((&["Cellar Door"], &[]), (&[], &["Hill Giant"]));
    s.seat(B).library.push("Hill Giant".into());
    let mut t = s.start();
    t.activate(A, "Cellar Door", &[YOU]);
    t.resolve_all();
    assert!(t.in_graveyard(B, "Hill Giant"));
    assert_eq!(mine(&t, A, "Zombie"), 1);
}

#[test]
fn loot_the_anomaly() {
    let mut t = duel((&["Loot, the Anomaly"], &[]), (&[], &[]));
    t.attack(&["Loot, the Anomaly"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);
}

#[test]
fn tsabos_web() {
    let lands = ["Strip Mine", "Forest", "Mishra's Factory"];
    let mut t = only((&["Tsabo's Web"], &[]), (&lands, &[]), &[]).start();
    t.give_priority(B);
    for n in lands {
        let it = t.on_field(n);
        tap_for_mana(&mut t, it);
    }
    t.go_to_turn(2, Step::Draw);
    assert_eq!(lands.map(|n| t.object(n).tapped), [true, false, true]);
}

/// Rule 605.3b: it doesn't use the stack, even though somebody can pay.
#[test]
fn rhystic_cave() {
    for pays in [false, true] {
        let mut t = duel((&["Rhystic Cave"], &[]), (&[], &[]));
        t.activate(A, "Rhystic Cave", &[]);
        assert!(t.game.stack().is_empty());
        while !t.has_priority() {
            let c = match t.asked_player() {
                B if pays => t.options().iter().find(|c| **c != Choice::No).unwrap().clone(),
                _ if t.options().contains(&Choice::No) => Choice::No,
                _ => t.options()[0].clone(),
            };
            t.submit(c);
        }
        assert_eq!(mana(&t, A), !pays as u32);
    }
}

/// The copy is of a spell that was countered.
#[test]
fn psychic_rebuttal() {
    let mut s = setup(
        (&["Hill Giant"], &["Psychic Rebuttal"]),
        (&[], &["Lightning Bolt", "Shock"]),
    );
    s.seat(A).graveyard = vec!["Shock".into(), "Shock".into()];
    let mut t = s.start();
    let giant = t.target("Hill Giant");
    t.cast(B, "Shock", &[giant]);
    t.give_priority(A);
    assert!(!t.castable("Psychic Rebuttal"));
    t.resolve_all();
    t.cast(B, "Lightning Bolt", &[ME]);
    let bolt = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Psychic Rebuttal", &[bolt]);
    while !(t.has_priority() && t.game.stack().is_empty()) {
        let c = match t.asked().as_str() {
            _ if t.has_priority() => Choice::Pass,
            "may" => Choice::Yes,
            _ if t.options().contains(&at(B)) => at(B),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    assert_eq!((t.life(A), t.life(B)), (20, 17));
}

/// Every way through the dungeons (rule 309), with everything that the rooms do.
#[test]
fn through_the_dungeons() {
    for (dungeon, seed) in [
        ("Lost Mine of Phandelver", 0),
        ("Lost Mine of Phandelver", 1),
        ("Dungeon of the Mad Mage", 0),
        ("Dungeon of the Mad Mage", 1),
        ("Tomb of Annihilation", 0),
        ("Tomb of Annihilation", 1),
    ] {
        let field = ["Planar Ally", "Memnite", "Hill Giant"];
        let s = setup((&field, &["Shock", "Forest"]), (&["Grizzly Bears"], &["Forest"]));
        let s = s.library_size(A, 60).library_size(B, 60);
        let mut t = s.life(A, 99).life(B, 99).start();
        let mut turns = (1..).step_by(2);
        while t.game.player(A).status.completed.is_empty() {
            t.go_to_turn(turns.next().unwrap(), Step::PrecombatMain);
            t.go_to_attackers();
            t.submit(attack_with(&t, "Planar Ally"));
            if t.asked() == "declare_attackers" {
                t.submit(Choice::Done);
            }
            while !(t.has_priority() && t.game.stack().is_empty()) {
                let all = offered(&t);
                let named = all.iter().position(|o| o.contains(dungeon));
                // Without the Ally there would be no next room.
                let mut others = (0..all.len()).filter(|i| !all[*i].contains("Planar Ally"));
                let other = if seed == 0 { others.next() } else { others.next_back() };
                let c = match named.or(other) {
                    _ if t.has_priority() => Choice::Pass,
                    Some(at) => t.options()[at].clone(),
                    None => t.options()[0].clone(),
                };
                t.submit(c);
            }
            assert!(t.game.turn() < 30, "{dungeon}");
        }
        let id = t.game.player(A).status.completed[0];
        assert_eq!(t.game.db().card(id).name, dungeon);
        if dungeon == "Tomb of Annihilation" {
            assert!(t.lives("The Atropal"));
        }
    }
}

fn attack_with(t: &Table, name: &str) -> Choice {
    Choice::Attack {
        attacker: t.on_field(name),
        defender: YOU,
    }
}

/// The initiative leads through the Undercity, down to its throne.
#[test]
fn the_undercity() {
    let mut s = setup((&["Hill Giant"], &["Aarakocra Sneak"]), (&[], &[]));
    s.seat(A).library = vec!["Hill Giant".into(); 30];
    let mut t = s.start();
    t.cast(A, "Aarakocra Sneak", &[]);
    for turn in [1, 3, 5, 7, 9] {
        t.go_to_turn(turn, Step::PrecombatMain);
        finish(&mut t, true);
    }
    let all = t.all_on_field("Hill Giant");
    let counters = |id: &ObjectId| t.game.object(*id).unwrap().counters.get("+1/+1").copied();
    assert_eq!(
        all.iter().filter(|id| counters(id) == Some(3)).count(),
        1,
        "{:?}",
        t.game.player(A).status
    );
}
