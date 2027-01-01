//! More cards of popularity rank 14,000 to 20,000.

use crate::by_hand_more::*;
use crate::hand_written::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

/// It comes back flipped.
#[test]
fn homura() {
    let mut t = duel(
        (
            &["Homura, Human Ascendant", "Grizzly Bears"],
            &["Lava Spike", "Shock", "Shock"],
        ),
        (&[], &[]),
    );
    for _ in 0..2 {
        let homura = t.target("Homura, Human Ascendant");
        t.cast(A, "Shock", &[homura]);
    }
    t.resolve_all();
    assert!(t.lives("Homura's Essence") && !t.in_graveyard(A, "Homura, Human Ascendant"));
    assert_eq!(t.pt("Grizzly Bears"), (4, 4));
}

/// Creatures with two activated abilities make mana of their colours.
#[test]
fn tazri_stalwart_survivor() {
    let top = ["Prodigal Sorcerer", "Llanowar Elves", "Shock", "Sol Ring", "Hill Giant"];
    let s = setup_and(
        (&["Tazri, Stalwart Survivor", "Grizzly Bears", "Spikeshot Goblin"], &[]),
        (&[], &[]),
        &top,
    );
    let mut t = s.on_top(A, &top).start();
    let taps = |t: &Table, name: &str| {
        let id = t.on_field(name);
        let mana = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == id);
        t.options().iter().filter(mana).count()
    };
    // Tazri has two abilities with the one that she gives herself.
    assert_eq!(taps(&t, "Grizzly Bears"), 0);
    assert_eq!(taps(&t, "Tazri, Stalwart Survivor"), 1);
    t.activate(A, "Tazri, Stalwart Survivor", &[]);
    t.resolve_all();
    assert!(t.holds(A, "Prodigal Sorcerer") && t.in_graveyard(A, "Llanowar Elves"));
    assert!(t.in_graveyard(A, "Sol Ring") && t.in_graveyard(A, "Hill Giant"));
}

/// Two counters on each, and then one more of any kind for each permanent.
#[test]
fn caves_of_androzani() {
    let mut t = duel(
        (
            &["Tarfire", "Everflowing Chalice"],
            &["The Caves of Androzani", "Spike Weaver"],
        ),
        (&["Craw Wurm"], &[]),
    );
    t.cast_and_resolve(A, "Spike Weaver", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast(A, "The Caves of Androzani", &[]);
    answer(&mut t, &[]);
    t.until(|t| t.game.turn() == 5 && !t.game.stack().is_empty());
    answer(&mut t, &["Yes"]);
    assert_eq!(counters(&t, "Spike Weaver", "+1/+1"), 4);
    assert_eq!(counters(&t, "The Caves of Androzani", "lore"), 2);
}

/// The exiled card says how many counters go, or how much smaller a creature gets.
#[test]
fn cemetery_desecrator() {
    let mut s = setup_and(
        (&[], &["Cemetery Desecrator"]),
        (&["Hill Giant", "Spike Weaver"], &[]),
        &["Craw Wurm"],
    );
    s.seat(A).graveyard = vec!["Hill Giant".into(), "Craw Wurm".into()];
    let mut t = s.start();
    t.cast(A, "Cemetery Desecrator", &[]);
    t.resolve();
    t.resolve();
    choose(&mut t, "Hill Giant");
    answer(&mut t, &["Mode 2", "Hill Giant"]);
    assert!(!t.lives("Hill Giant") && t.in_exile("Hill Giant"));
    assert!(t.in_graveyard(B, "Hill Giant") && t.in_graveyard(A, "Craw Wurm"));
}

/// Both say the same number: it opens.
#[test]
fn expert_level_safe() {
    for (theirs, open) in [(2, true), (3, false)] {
        let s = setup((&[], &["Expert-Level Safe"]), (&[], &[]));
        let mut t = s.start();
        t.cast_and_resolve(A, "Expert-Level Safe", &[]);
        let before = t.hand_size(A);
        t.go_to_turn(3, Step::PrecombatMain);
        let drawn = t.hand_size(A) - before;
        t.activate(A, "Expert-Level Safe", &[Target::Player(B)]);
        t.resolve();
        while !t.has_priority() {
            let n = if t.player_to_act() == A { 2 } else { theirs };
            let c = t.options().iter().find(|c| **c == Choice::Number(n)).cloned();
            t.submit(c.unwrap_or_else(|| t.options()[0].clone()));
        }
        t.resolve_all();
        assert_eq!(!t.lives("Expert-Level Safe"), open);
        assert_eq!(t.hand_size(A), before + drawn + if open { 2 } else { 0 });
    }
}

/// One of the two, until it leaves.
#[test]
fn cloak_and_dagger() {
    let mut t = duel(
        (&[], &["Cloak and Dagger, Entwined", "Murder"]),
        (&["Hill Giant"], &["Sol Ring", "Shock"]),
    );
    t.cast(A, "Cloak and Dagger, Entwined", &[]);
    t.resolve();
    t.submit(at(B));
    if !t.has_priority() {
        choose_target(&mut t, "Hill Giant");
    }
    t.resolve();
    let all = offered(&t);
    assert!(
        ["Hill Giant", "Sol Ring", "Shock"]
            .iter()
            .all(|n| all.iter().any(|o| o.contains(n))),
        "{all:?}"
    );
    choose(&mut t, "Hill Giant");
    t.resolve_all();
    assert!(!t.lives("Hill Giant") && t.hand_size(B) == 2);
    let it = t.target("Cloak and Dagger, Entwined");
    t.cast_and_resolve(A, "Murder", &[it]);
    assert!(t.lives("Hill Giant"));
}

fn choose_target(t: &mut Table, name: &str) {
    let all = offered(t);
    let at = all.iter().position(|o| o.contains(name)).unwrap();
    t.submit(t.options()[at].clone());
}

/// Healed and without its counters, but there.
#[test]
fn dr_mccoy() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Dr. McCoy, Surly Surgeon", "Murder", "Murder"]),
        (&[], &[]),
    );
    t.cast(A, "Dr. McCoy, Surly Surgeon", &[]);
    answer(&mut t, &["Grizzly Bears"]);
    assert_eq!(counters(&t, "Grizzly Bears", "+1/+1"), 1);
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Murder", &[bears]);
    assert!(t.lives("Grizzly Bears") && counters(&t, "Grizzly Bears", "+1/+1") == 0);
    t.cast_and_resolve(A, "Murder", &[bears]);
    assert!(!t.lives("Grizzly Bears"));
}

/// The life comes when it dies this turn, whatever kills it.
#[test]
fn devouring_tendrils() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Devouring Tendrils", "Shock"]),
        (&["Hill Giant"], &[]),
    );
    let (bears, giant) = (t.target("Grizzly Bears"), t.target("Hill Giant"));
    t.cast_and_resolve(A, "Devouring Tendrils", &[bears, giant]);
    assert_eq!((t.life(A), t.object("Hill Giant").damage), (20, 2));
    t.cast_and_resolve(A, "Shock", &[giant]);
    assert_eq!(t.life(A), 22);
}

/// They may cast something for free, and you get a copy, or else a card.
#[test]
fn cmdr_troi() {
    for cast in [true, false] {
        let mut t = duel((&["Cmdr. Troi, Outgoing Empath"], &[]), (&[], &["Lava Spike"]));
        assert!(t.activations("Cmdr. Troi, Outgoing Empath").is_empty());
        t.go_to_turn(2, Step::PrecombatMain);
        let hand = t.hand_size(A);
        t.activate(A, "Cmdr. Troi, Outgoing Empath", &[Target::Player(B)]);
        t.resolve();
        assert_eq!(t.player_to_act(), B);
        match cast {
            true => {
                while t.game.stack().len() < 2 {
                    let c = t.options()[0].clone();
                    t.submit(if t.options().contains(&at(A)) { at(A) } else { c });
                }
                while !t.has_priority() {
                    let c = t.options()[0].clone();
                    t.submit(if t.options().contains(&at(B)) { at(B) } else { c });
                }
                t.resolve_all();
                assert_eq!((t.life(A), t.life(B), t.hand_size(A)), (17, 17, hand));
            }
            false => {
                answer(&mut t, &["No"]);
                assert_eq!((t.life(A), t.life(B), t.hand_size(A)), (20, 20, hand + 1));
            }
        }
    }
}

/// Without anything to give it turns on you.
#[test]
fn xathrid_demon() {
    let mut t = duel((&["Xathrid Demon", "Hill Giant"], &[]), (&[], &[]));
    t.go_to_turn(3, Step::Upkeep);
    answer(&mut t, &["Hill Giant"]);
    assert_eq!(
        (t.life(A), t.life(B), t.object("Xathrid Demon").tapped),
        (20, 17, false)
    );
    t.go_to_turn(5, Step::Upkeep);
    answer(&mut t, &[]);
    assert_eq!((t.life(A), t.life(B), t.object("Xathrid Demon").tapped), (13, 17, true));
}

/// Generic mana for a Samurai spell.
#[test]
fn kentaro() {
    let mut s = real(&[
        "Kentaro, the Smiling Cat",
        "Nagao, Bound by Honor",
        "Mountain",
        "Hill Giant",
    ]);
    s = s.field(
        A,
        &[
            "Kentaro, the Smiling Cat",
            "Mountain",
            "Mountain",
            "Mountain",
            "Mountain",
        ],
    );
    let mut t = s.hand(A, &["Nagao, Bound by Honor"]).start();
    assert!(t.castable("Nagao, Bound by Honor"));
    cast_from_anywhere(&mut t, "Nagao, Bound by Honor");
    answer(&mut t, &[]);
    assert!(t.lives("Nagao, Bound by Honor"));
    assert_eq!(
        t.all_on_field("Mountain")
            .iter()
            .filter(|m| t.game.object(**m).unwrap().tapped)
            .count(),
        4
    );
}

/// Only the last spell counts, and only this turn.
#[test]
fn mana_maze() {
    let mut t = duel((&["Mana Maze"], &["Shock", "Shock", "Opt", "Sol Ring"]), (&[], &[]));
    assert!(t.castable("Shock"));
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    assert!(!t.castable("Shock") && t.castable("Opt"));
    t.cast_and_resolve(A, "Sol Ring", &[]);
    assert!(t.castable("Shock"));
}

/// Who did nothing in their last turn is safe.
#[test]
fn arboria() {
    let mut t = duel((&["Arboria", "Hill Giant"], &[]), (&["Craw Wurm"], &["Sol Ring"]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Sol Ring", &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Hill Giant"]);
    t.go_to_turn(4, Step::PrecombatMain);
    // A did nothing in turn 3.
    t.to(Step::DeclareAttackers);
    assert!(!offered(&t).iter().any(|o| o.contains("Craw Wurm")));
}

/// A third creature waits in exile for as long as it stands.
#[test]
fn portcullis() {
    let mut t = duel(
        (
            &["Portcullis", "Grizzly Bears"],
            &["Hill Giant", "Gray Ogre", "Shatter"],
        ),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Hill Giant", &[]);
    t.cast_and_resolve(A, "Gray Ogre", &[]);
    assert!(t.lives("Hill Giant") && t.in_exile("Gray Ogre"));
    let it = t.target("Portcullis");
    t.cast_and_resolve(A, "Shatter", &[it]);
    assert!(t.lives("Gray Ogre"));
}

/// A land now instead of the draw, this turn only.
#[test]
fn elfhame_sanctuary() {
    let s = setup_and((&["Elfhame Sanctuary"], &[]), (&[], &[]), &["Hill Giant", "Forest"]);
    let mut t = s.on_top(A, &["Hill Giant", "Forest"]).start();
    let hand = t.hand_size(A);
    t.go_to_turn(3, Step::Upkeep);
    answer(&mut t, &["Yes", "Forest"]);
    assert!(t.holds(A, "Forest"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.hand_size(A), hand + 1);
    t.go_to_turn(5, Step::Upkeep);
    answer(&mut t, &["No"]);
    t.go_to_turn(5, Step::PrecombatMain);
    assert_eq!(t.hand_size(A), hand + 2);
}

/// As many cards as the power of what you gave.
#[test]
fn kylox() {
    let top = ["Shock", "Lava Spike", "Sol Ring", "Opt"];
    let s = setup_and(
        (&["Kylox, Visionary Inventor", "Hill Giant", "Grizzly Bears"], &[]),
        (&[], &[]),
        &top,
    );
    let mut t = s.on_top(A, &top).start();
    t.attack(&["Kylox, Visionary Inventor"]);
    t.resolve();
    choose(&mut t, "Hill Giant");
    t.submit(Choice::Done);
    for _ in 0..30 {
        if t.has_priority() && t.game.stack().is_empty() {
            break;
        }
        let c = match t.options() {
            all if all.contains(&at(B)) => at(B),
            _ if t.has_priority() => Choice::Pass,
            all => all[0].clone(),
        };
        t.submit(c);
    }
    assert_eq!(t.life(B), 15);
    assert!(t.in_exile("Sol Ring") && t.lives("Grizzly Bears"));
}

/// Whoever gives a card may look for a land.
#[test]
fn borderland_explorer() {
    let s = setup_and(
        (&[], &["Borderland Explorer", "Shock"]),
        (&[], &["Opt"]),
        &["Forest", "Island"],
    );
    let mut t = s.on_top(A, &["Forest"]).on_top(B, &["Island"]).start();
    t.cast(A, "Borderland Explorer", &[]);
    t.resolve();
    t.resolve();
    assert_eq!(t.player_to_act(), A);
    choose(&mut t, "Shock");
    assert_eq!(t.player_to_act(), B);
    t.submit(Choice::Done);
    answer(&mut t, &["Yes", "Forest", "Island"]);
    assert!(t.holds(A, "Forest") && t.in_graveyard(A, "Shock"));
    assert!(t.holds(B, "Opt") && !t.holds(B, "Island"));
}

/// The blade is a dragon until that dies.
#[test]
fn tatsumasa() {
    let mut t = duel((&["Tatsumasa, the Dragon's Fang"], &["Murder"]), (&[], &[]));
    t.activate(A, "Tatsumasa, the Dragon's Fang", &[]);
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Dragon Spirit") && !t.lives("Tatsumasa, the Dragon's Fang"));
    let it = t.target("Dragon Spirit");
    t.cast_and_resolve(A, "Murder", &[it]);
    assert!(t.lives("Tatsumasa, the Dragon's Fang"));
}

/// One copy for each other creature that the spell could be aimed at.
#[test]
fn ink_treader_nephilim() {
    let mut t = duel(
        (&["Ink-Treader Nephilim", "Grizzly Bears"], &["Giant Growth"]),
        (&["Hill Giant", "Silhana Ledgewalker"], &[]),
    );
    let it = t.target("Ink-Treader Nephilim");
    t.cast(A, "Giant Growth", &[it]);
    answer(&mut t, &[]);
    assert_eq!((t.pt("Ink-Treader Nephilim"), t.pt("Grizzly Bears")), ((6, 6), (5, 5)));
    assert_eq!((t.pt("Hill Giant"), t.pt("Silhana Ledgewalker")), ((6, 6), (1, 1)));
}

/// What you take away with the new counter can be a player's poison.
#[test]
fn etched_slith() {
    let mut t = duel(
        (&["Etched Slith", "Spike Weaver"], &[]),
        (&["Everflowing Chalice"], &[]),
    );
    t.attack(&["Etched Slith"]);
    t.until(|t| t.asked() == "choose_target");
    let all = offered(&t);
    assert!(!all.iter().any(|o| o.contains("Etched Slith")), "{all:?}");
    answer(&mut t, &["Spike Weaver", "Yes"]);
    assert_eq!(counters(&t, "Etched Slith", "+1/+1"), 1);
}

/// Each side gets what its player chose.
#[test]
fn archangel_of_strife() {
    let mut t = duel((&["Grizzly Bears"], &["Archangel of Strife"]), (&["Hill Giant"], &[]));
    t.cast(A, "Archangel of Strife", &[]);
    t.resolve();
    while !t.has_priority() {
        let word = if t.player_to_act() == A { "war" } else { "peace" };
        t.submit(Choice::Word(word.into()));
    }
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Hill Giant")), ((5, 2), (3, 6)));
    assert_eq!(t.pt("Archangel of Strife"), (9, 6));
}

/// Safe from everything but one mana value.
#[test]
fn haktos() {
    let of_value = [("Shock", 1), ("Doom Blade", 2), ("Murder", 3), ("Vraska's Contempt", 4)];
    let hits = of_value.into_iter().filter(|(name, _)| {
        let mut t = duel((&[], &["Haktos the Unscarred"]), (&["Memnite"], &[name]));
        t.cast_and_resolve(A, "Haktos the Unscarred", &[]);
        let it = t.target("Haktos the Unscarred");
        t.give_priority(B);
        let id = t.in_hand(B, name);
        t.submit(Choice::Cast(id));
        t.options().contains(&Choice::Target(it))
    });
    let hits: Vec<u32> = hits.map(|(_, value)| value).collect();
    assert!(hits.len() == 1 && hits[0] >= 2, "{hits:?}");
}

/// A spell that was found comes back at random.
#[test]
fn skyship_weatherlight() {
    let top = ["Sol Ring", "Shock", "Hill Giant"];
    let s = setup_and((&[], &["Skyship Weatherlight"]), (&[], &[]), &top);
    let mut t = s.on_top(A, &top).start();
    t.cast(A, "Skyship Weatherlight", &[]);
    t.resolve();
    t.resolve();
    assert!(!offered(&t).iter().any(|o| o.contains("Shock")));
    choose(&mut t, "Sol Ring");
    choose(&mut t, "Hill Giant");
    finish(&mut t, false);
    assert!(t.in_exile("Sol Ring") && t.in_exile("Hill Giant"));
    t.activate(A, "Skyship Weatherlight", &[]);
    t.resolve_all();
    assert!(t.holds(A, "Sol Ring") != t.holds(A, "Hill Giant"));
}

/// Dinosaurs at any time, and they fight.
#[test]
fn cherished_hatchling() {
    let mut t = duel(
        (&["Cherished Hatchling"], &["Shock", "Colossal Dreadmaw"]),
        (&["Hill Giant"], &[]),
    );
    t.to(Step::DeclareAttackers);
    t.give_priority(A);
    assert!(!t.castable("Colossal Dreadmaw"));
    let it = t.target("Cherished Hatchling");
    t.cast_and_resolve(A, "Shock", &[it]);
    t.give_priority(A);
    assert!(t.castable("Colossal Dreadmaw"));
    t.cast(A, "Colossal Dreadmaw", &[]);
    answer(&mut t, &["Hill Giant", "Yes"]);
    assert!(!t.lives("Hill Giant") && t.object("Colossal Dreadmaw").damage == 3);
}

/// Each colour of mana counts once.
#[test]
fn magmablood_archaic() {
    let mut t = duel((&["Magmablood Archaic", "Grizzly Bears"], &["Electrolyze"]), (&[], &[]));
    t.cast(A, "Electrolyze", &[Target::Player(B)]);
    t.resolve();
    let (p, _) = t.pt("Grizzly Bears");
    assert!((4..=5).contains(&p));
}

/// It fights who found it.
#[test]
fn hans_eriksson() {
    for (top, fights) in [("Craw Wurm", true), ("Sol Ring", false)] {
        let s = setup_and((&["Hans Eriksson"], &[]), (&[], &[]), &[top]);
        let mut t = s.on_top(A, &[top]).start();
        t.attack(&["Hans Eriksson"]);
        t.resolve_all();
        while !t.has_priority() {
            t.submit(t.options()[0].clone());
        }
        t.resolve_all();
        assert_eq!(t.lives("Hans Eriksson"), !fights);
        assert_eq!((t.lives(top), t.holds(A, top)), (fights, !fights));
    }
}

/// The last counter says who won.
#[test]
fn celestial_convergence() {
    for (life, winner) in [
        (25, GameResult::Won(A)),
        (20, GameResult::Draw),
        (15, GameResult::Won(B)),
    ] {
        let s = setup((&[], &["Celestial Convergence"]), (&[], &[]));
        let mut t = s.life(A, life).start();
        t.cast_and_resolve(A, "Celestial Convergence", &[]);
        t.until(|t| t.game.turn() == 13);
        assert!(t.game.result().is_none());
        t.until(|t| t.game.result().is_some());
        assert_eq!((t.game.result(), t.game.turn()), (Some(winner), 15));
    }
}

/// The price is its mana value.
#[test]
fn soul_tithe() {
    for pays in [true, false] {
        let mut t = duel((&[], &["Soul Tithe"]), (&["Hill Giant"], &[]));
        let giant = t.target("Hill Giant");
        t.cast_and_resolve(A, "Soul Tithe", &[giant]);
        t.go_to_turn(2, Step::Upkeep);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("may_pay", B));
        finish(&mut t, pays);
        assert_eq!(t.lives("Hill Giant"), pays);
    }
}

/// It does what the exiled card could do.
#[test]
fn territory_forge() {
    let mut t = duel(
        (&[], &["Territory Forge"]),
        (&["Prophetic Prism", "Mishra's Factory"], &[]),
    );
    t.cast(A, "Territory Forge", &[]);
    answer(&mut t, &["Mishra's Factory"]);
    assert!(!t.lives("Mishra's Factory"));
    assert_eq!(t.activations("Territory Forge").len(), 1);
}

/// Small enough to sneak in, for one turn.
#[test]
fn meek_attack() {
    let mut t = duel(
        (&["Meek Attack"], &["Grizzly Bears", "Hill Giant", "Gray Ogre"]),
        (&[], &[]),
    );
    t.activate(A, "Meek Attack", &[]);
    t.resolve();
    t.yes();
    // Three and three are too much.
    assert!(!offered(&t).iter().any(|o| o.contains("Hill Giant")));
    answer(&mut t, &["Grizzly Bears"]);
    t.attack(&["Grizzly Bears"]);
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.in_graveyard(A, "Grizzly Bears") && t.life(B) == 18);
}

/// A card from the hand, or else one that they own in exile.
#[test]
fn binding_negotiation() {
    let mut t = duel(
        (&[], &["Binding Negotiation", "Swords to Plowshares"]),
        (&["Hill Giant"], &["Opt"]),
    );
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Swords to Plowshares", &[giant]);
    t.cast(A, "Binding Negotiation", &[Target::Player(B)]);
    t.resolve();
    t.submit(Choice::Done);
    answer(&mut t, &["Hill Giant"]);
    assert!(t.in_graveyard(B, "Hill Giant") && t.holds(B, "Opt"));
}

/// Once each turn, for another permanent.
#[test]
fn shredders_armor() {
    let mut t = duel(
        (&["Shredder's Armor", "Grizzly Bears", "Sol Ring", "Mind Stone"], &[]),
        (&[], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.activate(A, "Shredder's Armor", &[bears]);
    answer(&mut t, &["Sol Ring"]);
    assert_eq!(t.pt("Grizzly Bears"), (4, 3));
    assert!(t.in_graveyard(A, "Sol Ring") && t.activations("Shredder's Armor").is_empty());
}

/// Whatever the equipped creature hurt this turn can become a Zombie.
#[test]
fn unscythe() {
    let mut t = duel(
        (&["Unscythe, Killer of Kings", "Grizzly Bears"], &["Shock"]),
        (&["Colossal Dreadmaw"], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.activate(A, "Unscythe, Killer of Kings", &[bears]);
    t.resolve_all();
    assert_eq!(t.pt("Grizzly Bears"), (5, 5));
    t.attack(&["Grizzly Bears"]);
    t.block(&[("Colossal Dreadmaw", "Grizzly Bears")]);
    t.until(|t| t.object("Colossal Dreadmaw").damage == 5);
    let wurm = t.target("Colossal Dreadmaw");
    t.give_priority(A);
    t.cast(A, "Shock", &[wurm]);
    answer(&mut t, &["Yes"]);
    assert!(t.in_exile("Colossal Dreadmaw") && t.lives("Zombie"));
}

/// Nobody suspects it any more, and nobody will.
#[test]
fn airtight_alibi() {
    let mut t = duel((&[], &["Airtight Alibi", "Person of Interest"]), (&[], &[]));
    t.cast_and_resolve(A, "Person of Interest", &[]);
    let has = |t: &Table| t.now("Person of Interest").has(&Keyword::Menace);
    assert!(has(&t));
    let it = t.target("Person of Interest");
    t.cast_and_resolve(A, "Airtight Alibi", &[it]);
    assert!(!has(&t));
    assert_eq!(t.pt("Person of Interest"), (4, 4));
}

/// Only Spiders.
#[test]
fn spider_slayer() {
    for (name, dies) in [("Giant Spider", true), ("Craw Wurm", false)] {
        let mut t = duel((&["Spider-Slayer, Hatred Honed"], &[]), (&[name], &[]));
        t.attack(&["Spider-Slayer, Hatred Honed"]);
        t.block(&[(name, "Spider-Slayer, Hatred Honed")]);
        t.until(|t| t.game.step() == Step::PostcombatMain);
        assert_eq!(t.lives(name), !dies);
    }
}

/// From the graveyard for two life and a creature.
#[test]
fn wickerfolk_indomitable() {
    let mut s = setup_and((&["Grizzly Bears"], &[]), (&[], &[]), &["Wickerfolk Indomitable"]);
    s.seat(A).graveyard = vec!["Wickerfolk Indomitable".into()];
    let mut t = s.start();
    cast_from_anywhere(&mut t, "Wickerfolk Indomitable");
    answer(&mut t, &["Grizzly Bears"]);
    assert!(t.lives("Wickerfolk Indomitable") && t.in_graveyard(A, "Grizzly Bears"));
    assert_eq!(t.life(A), 18);
}

/// A counter on, a counter off and four damage.
#[test]
fn immard() {
    let mut t = duel((&[], &["Immard, the Stormcleaver"]), (&["Hill Giant"], &[]));
    t.cast(A, "Immard, the Stormcleaver", &[]);
    answer(&mut t, &["put a counter"]);
    assert_eq!(counters(&t, "Immard, the Stormcleaver", "charge"), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Immard, the Stormcleaver"]);
    answer(&mut t, &["remove a counter", "Mode 1", "Hill Giant"]);
    assert_eq!(counters(&t, "Immard, the Stormcleaver", "charge"), 0);
    assert!(!t.lives("Hill Giant"));
}

/// With everything that enchants it.
#[test]
fn portal_of_sanctuary() {
    let mut t = duel(
        (&["Portal of Sanctuary", "Grizzly Bears"], &["Rancor", "Holy Strength"]),
        (&[], &[]),
    );
    let bears = t.target("Grizzly Bears");
    for name in ["Rancor", "Holy Strength"] {
        t.cast_and_resolve(A, name, &[bears]);
    }
    t.activate(A, "Portal of Sanctuary", &[bears]);
    t.resolve_all();
    assert!(["Grizzly Bears", "Rancor", "Holy Strength"]
        .iter()
        .all(|n| t.holds(A, n)));
}

/// Only what died this turn.
#[test]
fn sudden_salvation() {
    let mut s = setup_and(
        (&["Grizzly Bears"], &["Sudden Salvation", "Shock", "Shock"]),
        (&["Goblin Piker"], &[]),
        &["Hill Giant"],
    );
    s.seat(A).graveyard = vec!["Hill Giant".into()];
    let mut t = s.start();
    for name in ["Grizzly Bears", "Goblin Piker"] {
        let it = t.target(name);
        t.cast_and_resolve(A, "Shock", &[it]);
    }
    let hand = t.hand_size(A);
    let (bears, piker) = (dead(&t, A, "Grizzly Bears"), dead(&t, B, "Goblin Piker"));
    let giant = dead(&t, A, "Hill Giant");
    let id = t.in_hand(A, "Sudden Salvation");
    t.submit(Choice::Cast(id));
    assert!(!t.options().contains(&Choice::Target(giant)));
    t.submit(Choice::Target(bears));
    t.submit(Choice::Target(piker));
    t.whatever();
    t.resolve_all();
    assert_eq!((mine(&t, A, "Grizzly Bears"), mine(&t, B, "Goblin Piker")), (1, 1));
    assert!(t.object("Goblin Piker").tapped);
    assert_eq!(t.hand_size(A), hand);
}

/// Three ways out, for its controller to choose.
#[test]
fn torment_of_venom() {
    let mut t = duel((&[], &["Torment of Venom"]), (&["Craw Wurm", "Sol Ring"], &[]));
    let wurm = t.target("Craw Wurm");
    t.cast(A, "Torment of Venom", &[wurm]);
    t.resolve();
    assert_eq!(t.player_to_act(), B);
    answer(&mut t, &["Yes", "Sol Ring"]);
    assert!(t.in_graveyard(B, "Sol Ring") && t.life(B) == 20);
    assert_eq!(t.pt("Craw Wurm"), (3, 1));
}

/// Mutants for the dead, and Fenric to fight them.
#[test]
fn curse_of_fenric() {
    let mut t = duel(
        (&["Grizzly Bears"], &["The Curse of Fenric"]),
        (&["Hill Giant", "Craw Wurm"], &[]),
    );
    t.cast(A, "The Curse of Fenric", &[]);
    t.resolve();
    for name in ["Grizzly Bears", "Hill Giant"] {
        choose_target(&mut t, name);
    }
    t.whatever();
    t.resolve_all();
    assert_eq!((mine(&t, A, "Mutant"), mine(&t, B, "Mutant")), (1, 1));
    t.until(|t| t.game.turn() == 3 && t.asked() == "choose_target");
    answer(&mut t, &["Craw Wurm"]);
    assert_eq!((t.pt("Fenric"), t.now("Fenric").name.as_str()), ((6, 6), "Fenric"));
    t.until(|t| t.game.turn() == 5 && t.asked() == "choose_target");
    answer(&mut t, &["Mutant", "Fenric"]);
    assert!(!t.lives("Fenric"));
}

/// Food first.
#[test]
fn insatiable_appetite() {
    for food in [true, false] {
        let mut t = duel((&["Grizzly Bears", "Golden Egg"], &["Insatiable Appetite"]), (&[], &[]));
        let bears = t.target("Grizzly Bears");
        t.cast(A, "Insatiable Appetite", &[bears]);
        t.resolve();
        finish(&mut t, food);
        assert_eq!(t.pt("Grizzly Bears"), if food { (7, 7) } else { (5, 5) });
        assert_eq!(t.lives("Golden Egg"), !food);
    }
}

/// Two that attack strike first, and grow if they hit.
#[test]
fn love_on_the_battlefield() {
    let mut t = duel(
        (&["Love on the Battlefield", "Hill Giant", "Gray Ogre", "Memnite"], &[]),
        (&[], &[]),
    );
    let hand = t.hand_size(A);
    t.attack(&["Hill Giant", "Gray Ogre"]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand + 1);
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert_eq!((t.pt("Hill Giant"), t.pt("Gray Ogre")), ((4, 4), (3, 3)));
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Hill Giant", "Gray Ogre", "Memnite"]);
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert_eq!((t.pt("Hill Giant"), t.pt("Gray Ogre")), ((4, 4), (3, 3)));
}

/// Something that is a Cleric, a Rogue, a Warrior, a Wizard or an Elf.
#[test]
fn tajuru_paragon() {
    let top = [
        "Hill Giant",
        "Prodigal Sorcerer",
        "Shock",
        "Grizzly Bears",
        "Sol Ring",
        "Opt",
    ];
    let s = setup_and((&[], &["Tajuru Paragon"]), (&[], &[]), &top);
    let mut t = s.on_top(A, &top).start();
    cast_from_anywhere(&mut t, "Tajuru Paragon");
    while !t.has_priority() {
        let yes = t.options().iter().find(|c| matches!(c, Choice::Yes)).cloned();
        t.submit(yes.unwrap_or_else(|| t.options()[0].clone()));
    }
    t.resolve();
    t.resolve();
    let all = offered(&t);
    assert!(
        all.iter().any(|o| o.contains("Prodigal Sorcerer")) && !all.iter().any(|o| o.contains("Hill Giant")),
        "{all:?}"
    );
    choose(&mut t, "Prodigal Sorcerer");
    finish(&mut t, false);
    assert!(t.holds(A, "Prodigal Sorcerer"));
}

/// One dies and another one rises, for its owner.
#[test]
fn reincarnation() {
    let mut s = setup_and(
        (&[], &["Reincarnation", "Murder"]),
        (&["Hill Giant"], &[]),
        &["Craw Wurm"],
    );
    s.seat(B).graveyard = vec!["Craw Wurm".into()];
    let mut t = s.start();
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Reincarnation", &[giant]);
    t.cast(A, "Murder", &[giant]);
    t.resolve_all();
    choose(&mut t, "Craw Wurm");
    finish(&mut t, true);
    assert_eq!(mine(&t, B, "Craw Wurm"), 1);
}

/// The evidence has to be worth as much as the targets.
#[test]
fn urgent_necropsy() {
    for (grave, can) in [("Craw Wurm", true), ("Sol Ring", false)] {
        let mut s = setup_and(
            (&[], &["Urgent Necropsy"]),
            (&["Hill Giant", "Mind Stone"], &[]),
            &[grave],
        );
        s.seat(A).graveyard = vec![grave.into()];
        let mut t = s.start();
        let id = t.in_hand(A, "Urgent Necropsy");
        t.submit(Choice::Cast(id));
        let (stone, giant) = (
            Choice::Target(t.target("Mind Stone")),
            Choice::Target(t.target("Hill Giant")),
        );
        let mut chosen = vec![];
        while !t.has_priority() {
            let next = [&stone, &giant]
                .into_iter()
                .find(|c| t.options().contains(c) && !chosen.contains(c));
            let c = match next {
                Some(c) => {
                    chosen.push(c);
                    c.clone()
                }
                None => t
                    .options()
                    .iter()
                    .find(|c| **c == Choice::Done)
                    .unwrap_or(&t.options()[0])
                    .clone(),
            };
            t.submit(c);
        }
        answer(&mut t, &[]);
        // Four and two, for a card with mana value six.
        assert_eq!((t.lives("Hill Giant"), t.lives("Mind Stone")), (!can, !can), "{grave}");
        assert_eq!(t.in_exile(grave), can);
    }
}

/// Two of their cards from exile make it bigger.
#[test]
fn ulamogs_despoiler() {
    let mut t = duel(
        (
            &[],
            &["Ulamog's Despoiler", "Swords to Plowshares", "Swords to Plowshares"],
        ),
        (&["Hill Giant", "Craw Wurm"], &[]),
    );
    for name in ["Hill Giant", "Craw Wurm"] {
        let it = t.target(name);
        t.cast_and_resolve(A, "Swords to Plowshares", &[it]);
    }
    t.cast(A, "Ulamog's Despoiler", &[]);
    t.resolve();
    finish(&mut t, true);
    assert_eq!(t.pt("Ulamog's Despoiler"), (9, 9));
    assert!(t.in_graveyard(B, "Hill Giant") && t.in_graveyard(B, "Craw Wurm"));
}

/// One more for creatures, and from the graveyard with loyalty counters.
#[test]
fn light_up_the_night() {
    let mut s = setup_and(
        (&["Jace Beleren"], &[]),
        (&["Hill Giant"], &[]),
        &["Light Up the Night"],
    );
    s.seat(A).graveyard = vec!["Light Up the Night".into()];
    let mut t = s.start();
    cast_from_anywhere(&mut t, "Light Up the Night");
    let giant = Choice::Target(t.target("Hill Giant"));
    while !t.has_priority() {
        let c = [Choice::Number(2), giant.clone()]
            .into_iter()
            .find(|c| t.options().contains(c));
        assert!(!t.options().contains(&Choice::Number(0)));
        t.submit(c.unwrap_or_else(|| t.options()[0].clone()));
    }
    t.resolve_all();
    assert!(!t.lives("Hill Giant") && t.in_exile("Light Up the Night"));
    assert_eq!(counters(&t, "Jace Beleren", "loyalty"), 1);
}

/// All go into their libraries.
#[test]
fn gomazoa() {
    let mut t = duel((&["Gomazoa"], &[]), (&["Hill Giant"], &[]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Hill Giant"]);
    t.block(&[("Gomazoa", "Hill Giant")]);
    t.activate(A, "Gomazoa", &[]);
    t.resolve_all();
    assert!(!t.lives("Gomazoa") && !t.lives("Hill Giant"));
    let holds = |p: PlayerId, n: &str| t.game.player(p).library.iter().any(|id| t.game.name(*id) == n);
    assert!(holds(A, "Gomazoa") && holds(B, "Hill Giant"));
}

/// Played or exiled.
#[test]
fn djinn_of_wishes() {
    for (top, yes) in [("Hill Giant", true), ("Grizzly Bears", false)] {
        let mut s = setup_and((&[], &["Djinn of Wishes"]), (&[], &[]), &[top]);
        s = s.on_top(A, &[top]);
        let mut t = s.start();
        t.cast_and_resolve(A, "Djinn of Wishes", &[]);
        assert_eq!(counters(&t, "Djinn of Wishes", "wish"), 3);
        t.activate(A, "Djinn of Wishes", &[]);
        t.resolve();
        finish(&mut t, yes);
        assert_eq!((t.lives(top), t.in_exile(top)), (yes, !yes));
        assert_eq!(counters(&t, "Djinn of Wishes", "wish"), 2);
    }
}

/// From exile to the library, also after it was cast from there.
#[test]
fn dont_blink() {
    let mut t = duel(
        (&["Hill Giant"], &["Don't Blink", "Cloudshift", "Grizzly Bears"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Don't Blink", &[]);
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert!(t.lives("Grizzly Bears"));
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Cloudshift", &[giant]);
    assert!(!t.lives("Hill Giant") && !t.in_exile("Hill Giant"));
    let library = &t.game.player(A).library;
    assert!(library.iter().any(|id| t.game.name(*id) == "Hill Giant"));
}

/// Alone against a player, even next to others that attack somebody else.
#[test]
fn jiang_yanggu() {
    for (both, grows) in [(false, true), (true, false)] {
        let mut t = duel((&["Jiang Yanggu, Alone", "Hill Giant"], &["Shock"]), (&[], &[]));
        let who = ["Hill Giant", "Jiang Yanggu, Alone"];
        t.attack(&who[..1 + usize::from(both)]);
        finish(&mut t, true);
        assert_eq!(counters(&t, "Hill Giant", "+1/+1"), u32::from(grows));
        assert_eq!(t.in_graveyard(A, "Shock"), grows);
    }
}

/// What you held is dead, what was dead is in your hand.
#[test]
fn harness_infinity() {
    let mut s = setup_and(
        (&[], &["Harness Infinity", "Shock"]),
        (&[], &[]),
        &["Hill Giant", "Opt"],
    );
    s.seat(A).graveyard = vec!["Hill Giant".into(), "Opt".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Harness Infinity", &[]);
    assert!(t.holds(A, "Hill Giant") && t.holds(A, "Opt") && !t.holds(A, "Shock"));
    assert!(t.in_graveyard(A, "Shock") && t.in_exile("Harness Infinity") && !t.in_graveyard(A, "Opt"));
}

/// It rises for the evidence, which it can't be a part of.
#[test]
fn lamplight_phoenix() {
    for (evidence, rises) in [("Craw Wurm", true), ("Forest", false)] {
        let mut s = setup_and((&["Lamplight Phoenix"], &["Murder"]), (&[], &[]), &[evidence]);
        s.seat(A).graveyard = vec![evidence.into()];
        let mut t = s.start();
        let it = t.target("Lamplight Phoenix");
        t.cast(A, "Murder", &[it]);
        answer(&mut t, &["Yes", evidence]);
        assert_eq!(t.lives("Lamplight Phoenix"), rises);
        assert!(!rises || t.object("Lamplight Phoenix").tapped && t.in_exile(evidence));
    }
}

/// One of each power stays.
#[test]
fn celestial_judgment() {
    let mut t = duel(
        (&["Grizzly Bears", "Runeclaw Bear"], &["Celestial Judgment"]),
        (&["Hill Giant", "Craw Wurm", "Gray Ogre"], &[]),
    );
    t.cast(A, "Celestial Judgment", &[]);
    t.resolve();
    let mut picked = vec![];
    while !t.has_priority() {
        let all = offered(&t);
        let c = t.options()[0].clone();
        picked.push(all[0].clone());
        t.submit(c);
    }
    let names = ["Grizzly Bears", "Runeclaw Bear", "Hill Giant", "Craw Wurm", "Gray Ogre"];
    let left: Vec<&str> = names.into_iter().filter(|n| t.lives(n)).collect();
    assert_eq!(left.len(), 3, "{left:?} {picked:?}");
    assert!(t.lives("Hill Giant") && t.lives("Craw Wurm"));
}

/// Only your own spells and abilities turn against you.
#[test]
fn rain_of_gore() {
    let mut t = duel(
        (
            &["Rain of Gore", "Ajani's Pridemate"],
            &["Healing Salve", "Healing Salve"],
        ),
        (&[], &[]),
    );
    let id = t.in_hand(A, "Healing Salve");
    t.submit(Choice::Cast(id));
    while !t.has_priority() {
        let c = [at(A)].into_iter().find(|c| t.options().contains(c));
        t.submit(c.unwrap_or_else(|| t.options()[0].clone()));
    }
    t.resolve_all();
    assert_eq!(t.life(A), 17);
    let id = t.in_hand(A, "Healing Salve");
    t.submit(Choice::Cast(id));
    while !t.has_priority() {
        let c = [at(B)].into_iter().find(|c| t.options().contains(c));
        t.submit(c.unwrap_or_else(|| t.options()[0].clone()));
    }
    t.resolve_all();
    assert_eq!(t.life(B), 23);
}

/// All of your creatures at once.
#[test]
fn soulblast() {
    let mut t = duel((&["Hill Giant", "Grizzly Bears"], &["Soulblast"]), (&[], &[]));
    t.cast(A, "Soulblast", &[Target::Player(B)]);
    t.whatever();
    t.resolve_all();
    assert_eq!(
        (t.life(B), t.lives("Hill Giant") || t.lives("Grizzly Bears")),
        (15, false)
    );
}

/// The counters go at the end of the turn.
#[test]
fn bounty_of_the_hunt() {
    let mut t = duel((&["Hill Giant", "Grizzly Bears"], &["Bounty of the Hunt"]), (&[], &[]));
    let (giant, bears) = (t.target("Hill Giant"), t.target("Grizzly Bears"));
    let id = t.in_hand(A, "Bounty of the Hunt");
    t.submit(Choice::Cast(id));
    for c in [giant, bears] {
        t.submit(Choice::Target(c));
    }
    while !t.has_priority() {
        let done = t.options().iter().find(|c| **c == Choice::Done).cloned();
        t.submit(done.unwrap_or_else(|| t.options()[0].clone()));
    }
    t.resolve_all();
    let all = counters(&t, "Hill Giant", "+1/+1") + counters(&t, "Grizzly Bears", "+1/+1");
    assert_eq!(all, 3);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.pt("Hill Giant"), t.pt("Grizzly Bears")), ((3, 3), (2, 2)));
}

/// One of the cards with that name, with any mana.
#[test]
fn kotose() {
    let mut s = setup((&[], &["Kotose, the Silent Spider"]), (&[], &["Counterspell", "Opt"]));
    s.seat(B).graveyard = vec!["Counterspell".into()];
    let mut t = s.on_top(B, &["Counterspell"]).start();
    t.cast(A, "Kotose, the Silent Spider", &[]);
    answer(&mut t, &["Counterspell"]);
    let exiled = t.game.exile().len();
    assert_eq!(exiled, 3);
    assert!(t.holds(B, "Opt") && !t.holds(B, "Counterspell"));
}

/// The copy of what was exiled goes with the artisan.
#[test]
fn arcane_artisan() {
    let mut t = duel((&["Arcane Artisan"], &["Hill Giant", "Murder"]), (&[], &[]));
    t.activate(A, "Arcane Artisan", &[Target::Player(A)]);
    answer(&mut t, &["Hill Giant"]);
    assert!(t.in_exile("Hill Giant") && mine(&t, A, "Hill Giant") == 1);
    let it = t.target("Arcane Artisan");
    t.cast_and_resolve(A, "Murder", &[it]);
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(mine(&t, A, "Hill Giant"), 0);
}

/// What is left over decides what else goes.
#[test]
fn unleash_the_inferno() {
    let mut t = duel(
        (&[], &["Unleash the Inferno"]),
        (
            &["Hill Giant", "Mind Stone", "Nevinyrral's Disk", "Aladdin's Ring"],
            &[],
        ),
    );
    let giant = t.target("Hill Giant");
    t.cast(A, "Unleash the Inferno", &[giant]);
    t.resolve();
    // Seven against three toughness: four too many.
    let all = offered(&t);
    assert!(
        all.iter().any(|o| o.contains("Nevinyrral's Disk")) && !all.iter().any(|o| o.contains("Aladdin's Ring")),
        "{all:?}"
    );
    answer(&mut t, &["Nevinyrral's Disk"]);
    assert!(!t.lives("Nevinyrral's Disk") && t.lives("Mind Stone"));
}

/// The tokens shrink with every counter that it loses, and die with it.
#[test]
fn saproling_burst() {
    let mut t = duel((&[], &["Saproling Burst", "Naturalize"]), (&[], &[]));
    t.cast_and_resolve(A, "Saproling Burst", &[]);
    t.activate(A, "Saproling Burst", &[]);
    t.resolve_all();
    assert_eq!(t.pt("Saproling"), (6, 6));
    t.activate(A, "Saproling Burst", &[]);
    t.resolve_all();
    let all = t.all_on_field("Saproling");
    assert!(
        all.len() == 2
            && all
                .iter()
                .all(|id| t.game.characteristics(*id).unwrap().power == Some(5))
    );
    let it = t.target("Saproling Burst");
    t.cast_and_resolve(A, "Naturalize", &[it]);
    assert!(t.all_on_field("Saproling").is_empty());
}

/// All attackers count, yours pay for it.
#[test]
fn tears_of_rage() {
    let mut t = duel(
        (&["Hill Giant", "Grizzly Bears", "Memnite"], &["Tears of Rage"]),
        (&[], &[]),
    );
    assert!(!t.castable("Tears of Rage"));
    t.attack(&["Hill Giant", "Grizzly Bears"]);
    t.give_priority(A);
    t.cast_and_resolve(A, "Tears of Rage", &[]);
    assert_eq!((t.pt("Hill Giant"), t.pt("Grizzly Bears")), ((5, 3), (4, 2)));
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.lives("Hill Giant") && !t.lives("Grizzly Bears") && t.lives("Memnite"));
}

/// Four Merfolk bring it back.
#[test]
fn summon_the_school() {
    let mut s = setup((&[], &["Summon the School", "Summon the School"]), (&[], &[]));
    s = s.life(A, 20);
    let mut t = s.start();
    for _ in 0..2 {
        t.cast_and_resolve(A, "Summon the School", &[]);
    }
    assert_eq!(t.all_on_field("Merfolk Wizard").len(), 4);
    let card = dead(&t, A, "Summon the School").object().unwrap();
    let c = t.activations_of(card)[0].clone();
    t.submit(c);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.hand_size(A), 1);
}
