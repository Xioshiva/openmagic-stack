//! More cards whose definitions were written from their text alone, in games.

use crate::by_hand_more::*;
use crate::by_text_alone::*;
use crate::by_text_alone_rest::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

/// It is the creature that deals damage, not the cards that go under.
#[test]
#[ignore = "card: no creature deals damage"]
fn viviens_invocation() {
    for (top, left) in [("Craw Wurm", false), ("Plains", true)] {
        let mut t = setup_and((&[], &["Vivien's Invocation"]), (&["Hill Giant"], &[]), &[top])
            .on_top(A, &[top])
            .start();
        t.cast(A, "Vivien's Invocation", &[]);
        answer(&mut t, &["Craw Wurm", "Hill Giant"]);
        assert_eq!((t.lives("Craw Wurm"), t.lives("Hill Giant")), (!left, left), "{top}");
    }
}

/// The revealed card is cast, not the spell that was countered.
#[test]
#[ignore = "card: the countered spell is cast instead"]
fn swindlers_scheme() {
    let mut t = setup_and(
        (&["Swindler's Scheme"], &[]),
        (&[], &["Grizzly Bears", "Shock"]),
        &["Hill Giant"],
    )
    .on_top(A, &["Hill Giant"])
    .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Shock", &[Target::Player(A)]);
    answer(&mut t, &["Yes"]);
    assert_eq!((t.life(A), t.lives("Hill Giant")), (18, false));
    t.cast(B, "Grizzly Bears", &[]);
    play(&mut t, |_| None);
    assert!(t.in_graveyard(B, "Grizzly Bears") && !t.lives("Grizzly Bears"));
    assert_eq!(mine(&t, B, "Hill Giant"), 1);
}

/// Two that die together were not alone.
#[test]
#[ignore = "card: whoever dies last was never alone"]
fn thijarian_witness() {
    for two in [false, true] {
        let mut t = duel(
            (&["Hill Giant", "Gray Ogre"], &["Pyroclasm"]),
            (&["Thijarian Witness", "Craw Wurm"], &[]),
        );
        let names: &[&str] = if two {
            &["Hill Giant", "Gray Ogre"]
        } else {
            &["Hill Giant"]
        };
        t.attack(names);
        let blocks: &[(&str, &str)] = if two {
            &[("Craw Wurm", "Hill Giant"), ("Thijarian Witness", "Gray Ogre")]
        } else {
            &[("Craw Wurm", "Hill Giant")]
        };
        t.block(blocks);
        t.to(Step::EndCombat);
        t.resolve_all();
        assert_eq!(t.all_on_field("Clue").len(), usize::from(!two));
        assert_eq!(t.in_exile("Hill Giant"), !two);
    }
}

/// X counts itself, as it last was on the battlefield (ruling).
#[test]
fn kodama_of_the_center_tree() {
    for (dead_one, back) in [("Kami of Lunacy", false), ("Dripping-Tongue Zubera", true)] {
        let mut t = setup_and(
            (&["Kodama of the Center Tree", "Child of Thorns"], &["Murder"]),
            (&[], &[]),
            &[dead_one],
        );
        t.seat(A).graveyard = vec![dead_one.into()];
        let mut t = t.start();
        assert_eq!(t.pt("Kodama of the Center Tree"), (2, 2));
        let kodama = t.target("Kodama of the Center Tree");
        t.cast(A, "Murder", &[kodama]);
        answer(&mut t, &[dead_one, "Yes"]);
        assert_eq!(t.holds(A, dead_one), back, "{dead_one}");
    }
}

/// Auras that were on it count, also those that left with it (ruling).
#[test]
fn hateful_eidolon() {
    for spell in ["Murder", "Akroma's Vengeance"] {
        let mut t = duel(
            (
                &["Hateful Eidolon", "Hill Giant"],
                &["Holy Strength", "Unholy Strength", spell],
            ),
            (&["Plains"], &[]),
        );
        let giant = t.target("Hill Giant");
        t.cast_and_resolve(A, "Holy Strength", &[giant]);
        t.cast_and_resolve(A, "Unholy Strength", &[giant]);
        t.to(Step::End);
        t.go_to_turn(3, Step::PrecombatMain);
        let before = t.hand_size(A);
        let targets: &[Target] = if spell == "Murder" { &[giant] } else { &[] };
        t.cast(A, spell, targets);
        answer(&mut t, &[]);
        assert_eq!(t.hand_size(A), before - 1 + 2, "{spell}");
    }
}

/// The copy of the ability can go to another creature.
#[test]
#[ignore = "engine: no ability that triggers is known as a backup ability"]
fn mirror_shield_hoplite() {
    let mut t = duel(
        (&["Mirror-Shield Hoplite", "Hill Giant"], &["Streetwise Negotiator"]),
        (&[], &[]),
    );
    t.cast(A, "Streetwise Negotiator", &[]);
    t.resolve();
    while !t.has_priority() {
        let c = if says(&t, "Hill Giant") {
            named(&t, "Hill Giant")
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    answer(&mut t, &["Yes", "Hoplite"]);
    assert_eq!(
        counters(&t, "Hill Giant", "+1/+1") + counters(&t, "Mirror-Shield Hoplite", "+1/+1"),
        2
    );
}

/// X stays what it was as the ability resolved, and only the next spell
/// costs less.
#[test]
fn maelstrom_muse() {
    let mut t = duel(
        (&["Maelstrom Muse"], &["Giant Growth", "Opportunity", "Opportunity"]),
        (&[], &[]),
    );
    t.attack(&["Maelstrom Muse"]);
    t.resolve_all();
    let muse = t.target("Maelstrom Muse");
    let used = |t: &mut Table, name: &str, target| {
        let before = untapped(t, A);
        t.cast(A, name, &[target]);
        let n = before - untapped(t, A);
        t.resolve_all();
        n
    };
    assert_eq!(used(&mut t, "Giant Growth", muse), 1);
    assert_eq!(used(&mut t, "Opportunity", Target::Player(A)), 6, "only the next spell");
}

/// X is the power as the ability resolves, whatever it is later.
#[test]
fn maelstrom_muse_that_grows() {
    let mut t = duel(
        (&["Maelstrom Muse"], &["Giant Growth", "Opportunity"]),
        (&[], &["Giant Growth"]),
    );
    t.attack(&["Maelstrom Muse"]);
    t.resolve_all();
    let muse = t.target("Maelstrom Muse");
    t.cast(B, "Giant Growth", &[muse]);
    t.resolve_all();
    assert_eq!(t.pt("Maelstrom Muse"), (5, 7));
    let before = untapped(&t, A);
    t.cast(A, "Opportunity", &[Target::Player(A)]);
    assert_eq!(before - untapped(&t, A), 4);
}

/// A planeswalker takes the damage, not the player who controls it.
#[test]
fn kaboom() {
    let mut t = setup_and(
        (&[], &["Kaboom!"]),
        (&["Liliana Vess"], &[]),
        &["Grizzly Bears", "Hill Giant"],
    )
    .on_top(A, &["Grizzly Bears", "Hill Giant"])
    .start();
    let liliana = t.target("Liliana Vess");
    t.cast(A, "Kaboom!", &[liliana]);
    answer(&mut t, &[]);
    assert_eq!((t.life(B), counters(&t, "Liliana Vess", "loyalty")), (20, 3));
}

/// What was exiled face down has a name once it is turned up.
#[test]
#[ignore = "card: what was exiled face down has no name"]
fn grimoire_thief() {
    let mut t = setup_and(
        (&["Grimoire Thief"], &[]),
        (&[], &["Lightning Bolt", "Shock"]),
        &["Lightning Bolt"],
    )
    .on_top(B, &["Lightning Bolt"])
    .start();
    t.attack(&["Grimoire Thief"]);
    answer(&mut t, &["Player 2"]);
    t.give_priority(B);
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.cast(B, "Lightning Bolt", &[Target::Player(A)]);
    t.pass();
    t.activate(A, "Grimoire Thief", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 18);
}

/// The permanent whose ability it was can't be activated any more.
#[test]
fn interdict() {
    let mut t = duel((&["Prodigal Sorcerer"], &["Twiddle"]), (&[], &["Interdict"]));
    t.activate(A, "Prodigal Sorcerer", &[Target::Player(B)]);
    t.pass();
    let id = t.game.stack()[0].id;
    t.cast(B, "Interdict", &[Target::Object(id)]);
    t.resolve_all();
    assert_eq!(t.life(B), 20);
    let tim = t.target("Prodigal Sorcerer");
    t.cast(A, "Twiddle", &[tim]);
    t.resolve();
    t.resolve_all();
    answer(&mut t, &["Yes"]);
    assert!(t.activations("Prodigal Sorcerer").is_empty());
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert!(!t.activations("Prodigal Sorcerer").is_empty());
}

/// The type of mana that was spent, also colorless, and the last one counts.
#[test]
fn jeweled_amulet() {
    let mut t = duel((&["Jeweled Amulet", "Wastes"], &[]), (&[], &[]));
    for (turn, land, mana) in [
        (3, "Island", "{U}"),
        (7, "Wastes", "{C}"),
        (11, "Mountain", "{R}"),
        (15, "Island", "{U}"),
    ] {
        t.go_to_turn(turn, Step::PrecombatMain);
        t.submit(t.activations("Jeweled Amulet")[0].clone());
        pick(&mut t, land);
        while !t.has_priority() {
            t.whatever();
        }
        t.resolve_all();
        t.go_to_turn(turn + 2, Step::PrecombatMain);
        assert!(t.activations("Jeweled Amulet").is_empty());
        pick(&mut t, "Use Jeweled Amulet");
        assert_eq!(t.game.player(A).mana.to_string(), mana);
    }
}

/// Everything is cast before the Saga turns back.
#[test]
fn the_great_synthesis() {
    let mut t = duel(
        (
            &["Jin-Gitaxias"],
            &[
                "Craw Wurm",
                "Shock",
                "Plains",
                "Hill Giant",
                "Opportunity",
                "Island",
                "Swamp",
            ],
        ),
        (&[], &[]),
    );
    t.activate(A, "Jin-Gitaxias", &[]);
    t.resolve_all();
    assert!(t.lives("The Great Synthesis"));
    answer(&mut t, &[]);
    assert_eq!(t.hand_size(A), 14);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.hand_size(A), 14);
    t.go_to_turn(3, Step::PrecombatMain);
    answer(&mut t, &[]);
    t.go_to_turn(5, Step::PrecombatMain);
    answer(&mut t, &["Craw Wurm", "Hill Giant", "Shock", "Player 2"]);
    assert!(t.lives("Craw Wurm") && t.lives("Hill Giant") && t.lives("Jin-Gitaxias"));
    assert_eq!(t.life(B), 18);
}

/// Creatures first, then artifacts; nothing if one of them has none.
#[test]
fn juxtapose() {
    let mut t = duel(
        (&["Grizzly Bears", "Hill Giant", "Ornithopter"], &["Juxtapose"]),
        (&["Craw Wurm", "Gray Ogre"], &[]),
    );
    t.cast(A, "Juxtapose", &[Target::Player(B)]);
    answer(&mut t, &["Hill Giant", "Craw Wurm"]);
    assert_eq!((mine(&t, A, "Craw Wurm"), mine(&t, B, "Hill Giant")), (1, 1));
    assert_eq!((mine(&t, A, "Ornithopter"), mine(&t, B, "Gray Ogre")), (1, 1));

    let mut t = duel((&["Ornithopter"], &["Juxtapose"]), (&["Darksteel Ingot"], &[]));
    t.cast(A, "Juxtapose", &[Target::Player(B)]);
    answer(&mut t, &[]);
    assert_eq!((mine(&t, B, "Ornithopter"), mine(&t, A, "Darksteel Ingot")), (1, 1));
}

/// All of the damage is prevented, and as much is dealt as counters left.
#[test]
fn magma_pummeler() {
    for (spell, left, hit) in [("Shock", true, 2), ("Lava Axe", false, 3)] {
        let mut t = duel((&[], &["Magma Pummeler", "Shock", "Flame Javelin"]), (&[], &[]));
        cast_x(&mut t, "Magma Pummeler", 3, &[]);
        t.resolve_all();
        let one = t.target("Magma Pummeler");
        t.cast(A, if spell == "Shock" { "Shock" } else { "Flame Javelin" }, &[one]);
        t.resolve();
        answer(&mut t, &["Player 2"]);
        while !t.has_priority() {
            pick(&mut t, "Player 2");
        }
        t.resolve_all();
        assert_eq!((t.life(B), t.lives("Magma Pummeler")), (20 - hit, left), "{spell}");
    }
}

/// The card it was made of can be cast once it is gone.
#[test]
fn living_lore() {
    let mut t = setup_and((&[], &["Living Lore"]), (&[], &[]), &["Lava Axe"]);
    t.seat(A).graveyard = vec!["Lava Axe".into()];
    let mut t = t.start();
    t.cast(A, "Living Lore", &[]);
    answer(&mut t, &["Lava Axe"]);
    assert_eq!(t.pt("Living Lore"), (5, 5));
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Living Lore"]);
    t.to(Step::CombatDamage);
    answer(&mut t, &["Yes", "Lava Axe", "Player 2"]);
    assert_eq!(
        (t.life(B), t.lives("Living Lore"), t.in_graveyard(A, "Lava Axe")),
        (10, false, true)
    );
}

/// Damage takes permanents, all at once, and without enough the game is lost.
#[test]
fn lich() {
    let mut t = duel(
        (&["Forest"], &["Lich", "Stream of Life", "Shock", "Lightning Bolt"]),
        (&[], &[]),
    );
    t.cast(A, "Lich", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 0);
    let hand = t.hand_size(A);
    cast_x(&mut t, "Stream of Life", 3, &[Target::Player(A)]);
    t.resolve_all();
    assert_eq!((t.life(A), t.hand_size(A)), (0, hand - 1 + 3));
    t.cast(A, "Shock", &[Target::Player(A)]);
    t.resolve();
    answer(&mut t, &["Forest", "Island", "Plains"]);
    assert_eq!(t.life(A), -2);
    assert!(t.lives("Lich") && t.game.decision().is_some());
}

/// The one with lesser power, whichever side it is on.
#[test]
fn no_quarter() {
    for (attacker, blocker, dies) in [
        ("Hill Giant", "Grizzly Bears", Some("Grizzly Bears")),
        ("Grizzly Bears", "Hill Giant", Some("Grizzly Bears")),
        ("Gray Ogre", "Grizzly Bears", None),
    ] {
        let mut t = duel((&["No Quarter", attacker], &[]), (&[blocker], &[]));
        t.attack(&[attacker]);
        t.block(&[(blocker, attacker)]);
        t.resolve_all();
        let gone: Vec<&str> = [attacker, blocker].into_iter().filter(|n| !t.lives(n)).collect();
        assert_eq!(gone, dies.into_iter().collect::<Vec<_>>());
    }
}

/// Neither hexproof nor ward protects them from anybody's spells.
#[test]
fn nowhere_to_run() {
    let mut t = duel(
        (&[], &["Nowhere to Run", "Shock"]),
        (&["Gladecover Scout", "Adrix and Nev, Twincasters"], &[]),
    );
    let scout = t.target("Gladecover Scout");
    t.cast(A, "Nowhere to Run", &[]);
    t.resolve();
    assert!(t.options().contains(&Choice::Target(scout)));
    let nev = t.target("Adrix and Nev, Twincasters");
    t.submit(Choice::Target(scout));
    t.resolve_all();
    assert!(!t.lives("Gladecover Scout"));
    t.cast(A, "Shock", &[nev]);
    t.resolve_all();
    assert!(!t.lives("Adrix and Nev, Twincasters"));
}

/// Those that were not chosen can't attack, also if they come later.
#[test]
fn oracle_en_vec() {
    let mut t = duel(
        (&["Oracle en-Vec"], &[]),
        (&["Hill Giant", "Grizzly Bears", "Gray Ogre"], &["Raging Goblin"]),
    );
    t.activate(A, "Oracle en-Vec", &[Target::Player(B)]);
    t.resolve();
    while !t.has_priority() {
        let all = ["Hill Giant", "Gray Ogre"];
        let c = all.iter().find(|n| says(&t, n)).map(|n| named(&t, n));
        t.submit(c.unwrap_or(Choice::Done));
    }
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Raging Goblin", &[]);
    t.go_to_attackers();
    let bears = t.on_field("Grizzly Bears");
    let goblin = t.on_field("Raging Goblin");
    for id in [bears, goblin] {
        assert!(!t
            .options()
            .iter()
            .any(|c| matches!(c, Choice::Attack { attacker, .. } if *attacker == id)));
    }
    t.attack_what(Target::Player(A), &["Hill Giant", "Gray Ogre"]);
}

/// Cards from the hand go away, and the others come.
#[test]
#[ignore = "card: the cards just exiled come back"]
fn moonring_mirror() {
    let mut t = setup_and(
        (&["Moonring Mirror"], &["Shock", "Plains"]),
        (&[], &[]),
        &["Craw Wurm", "Hill Giant", "Gray Ogre", "Ornithopter"],
    )
    .on_top(A, &["Craw Wurm", "Hill Giant", "Gray Ogre", "Ornithopter"])
    .start();
    t.go_to_turn(3, Step::Upkeep);
    t.resolve();
    t.no();
    t.to(Step::Draw);
    t.resolve_all();
    assert!(t.holds(A, "Craw Wurm") && t.game.exile().len() == 1);
    t.go_to_turn(5, Step::Upkeep);
    t.resolve_all();
    answer(&mut t, &["Yes"]);
    let hand: Vec<String> = t.game.player(A).hand.iter().map(|id| t.game.name(*id)).collect();
    assert_eq!(hand, ["Hill Giant"]);
    assert_eq!(t.game.exile().len(), 3);
}

/// Its counters and an Equipment go on, though it was sacrificed as a cost.
#[test]
fn zack_fair() {
    let mut t = duel(
        (
            &["Hill Giant", "Short Sword", "Bonesplitter"],
            &["Zack Fair", "Sword of Vengeance"],
        ),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Zack Fair", &[]);
    let zack = t.target("Zack Fair");
    t.activate(A, "Short Sword", &[zack]);
    t.resolve_all();
    t.activate(A, "Bonesplitter", &[zack]);
    t.resolve_all();
    let giant = t.target("Hill Giant");
    t.activate(A, "Zack Fair", &[giant]);
    t.resolve();
    answer(&mut t, &["Short Sword"]);
    assert_eq!((t.pt("Hill Giant"), counters(&t, "Hill Giant", "+1/+1")), ((5, 5), 1));
}

/// Only what is in the pile that the defending player chose can block.
#[test]
fn stand_or_fall() {
    let mut t = duel(
        (&["Stand or Fall", "Craw Wurm"], &[]),
        (&["Hill Giant", "Gray Ogre", "Grizzly Bears"], &[]),
    );
    t.to(Step::BeginCombat);
    t.resolve();
    assert_eq!(t.asked_player(), A);
    choose(&mut t, "Hill Giant");
    t.submit(Choice::Done);
    assert_eq!(t.asked_player(), B);
    pick(&mut t, "the first pile");
    t.attack(&["Craw Wurm"]);
    t.go_to_blockers();
    let ids: Vec<ObjectId> = t
        .options()
        .iter()
        .filter_map(|c| match c {
            Choice::Block { blocker, .. } => Some(*blocker),
            _ => None,
        })
        .collect();
    assert_eq!(ids, [t.on_field("Hill Giant")]);
}

/// The chosen player gets the mana and says which color.
#[test]
fn stadium_vendors() {
    let mut t = duel((&[], &["Stadium Vendors"]), (&[], &[]));
    t.cast(A, "Stadium Vendors", &[]);
    t.resolve();
    t.resolve();
    pick(&mut t, "Player 2");
    assert_eq!(t.asked_player(), B);
    pick(&mut t, "{G}{G}");
    assert_eq!(
        (t.game.player(B).mana.to_string(), t.game.player(A).mana.total()),
        ("{G}{G}".into(), 0)
    );
}

/// Only if a spell or ability of their own makes them shuffle.
#[test]
fn widespread_panic() {
    let mut t = duel(
        (&["Widespread Panic"], &["Rampant Growth", "Shock"]),
        (&["Soldier of Fortune"], &["Craw Wurm"]),
    );
    t.cast(A, "Rampant Growth", &[]);
    t.resolve();
    answer(&mut t, &["Shock", "Plains", "Forest"]);
    assert!(!t.holds(A, "Shock"));
    t.go_to_turn(2, Step::PrecombatMain);
    let hand = t.hand_size(A);
    t.activate(B, "Soldier of Fortune", &[Target::Player(A)]);
    answer(&mut t, &[]);
    assert_eq!(t.hand_size(A), hand);
    t.go_to_turn(4, Step::PrecombatMain);
    t.activate(B, "Soldier of Fortune", &[Target::Player(B)]);
    let hand = t.hand_size(B);
    answer(&mut t, &[]);
    assert_eq!(t.hand_size(B), hand - 1);
}

/// It takes those with it that were tapped for it this turn.
#[test]
fn vodalian_war_machine() {
    let mut t = duel(
        (
            &[
                "Vodalian War Machine",
                "Merfolk of the Pearl Trident",
                "Coral Merfolk",
                "Vodalian Soldiers",
            ],
            &["Murder"],
        ),
        (&[], &[]),
    );
    let c = t.activations("Vodalian War Machine")[1].clone();
    t.submit(c);
    while !t.has_priority() {
        let c = if says(&t, "Coral Merfolk") {
            named(&t, "Coral Merfolk")
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!(t.pt("Vodalian War Machine"), (2, 5));
    let machine = t.target("Vodalian War Machine");
    t.cast_and_resolve(A, "Murder", &[machine]);
    t.resolve_all();
    assert!(!t.lives("Coral Merfolk") && t.lives("Merfolk of the Pearl Trident") && t.lives("Vodalian Soldiers"));
}

/// A planeswalker without loyalty is gone.
#[test]
fn price_of_betrayal() {
    let mut t = duel(
        (&["Liliana Vess"], &["Price of Betrayal", "Price of Betrayal"]),
        (&["Liliana Vess"], &[]),
    );
    let all = t.all_on_field("Liliana Vess");
    let theirs = *all.iter().find(|id| t.game.controller(**id) == Some(B)).unwrap();
    t.cast(A, "Price of Betrayal", &[Target::Object(theirs)]);
    t.resolve();
    while !t.has_priority() {
        let last = t.options().len() - 1;
        t.submit(t.options()[last].clone());
    }
    t.resolve_all();
    assert!(t
        .all_on_field("Liliana Vess")
        .iter()
        .all(|id| t.game.controller(*id) == Some(A)));
}

/// X is how many cards were exiled.
#[test]
fn specter_of_mortality() {
    let mut t = setup_and(
        (&["Craw Wurm"], &["Specter of Mortality"]),
        (&["Hill Giant", "Grizzly Bears"], &[]),
        &["Gray Ogre", "Ornithopter", "Shock"],
    );
    t.seat(A).graveyard = ["Gray Ogre", "Ornithopter", "Shock"].map(String::from).to_vec();
    let mut t = t.start();
    t.cast(A, "Specter of Mortality", &[]);
    answer(&mut t, &["Gray Ogre", "Ornithopter"]);
    assert!(!t.lives("Grizzly Bears"));
    assert_eq!(
        (t.pt("Specter of Mortality"), t.pt("Hill Giant"), t.pt("Craw Wurm")),
        ((3, 3), (1, 1), (4, 2))
    );
}

/// The back is a copy as it turns over, with a counter for each card.
#[test]
fn ludevic_necrogenius() {
    let mut t = setup_and(
        (&["Ludevic, Necrogenius"], &[]),
        (&[], &[]),
        &["Serra Angel", "Hill Giant", "Grizzly Bears"],
    );
    t.seat(A).graveyard = ["Serra Angel", "Hill Giant", "Grizzly Bears"]
        .map(String::from)
        .to_vec();
    let mut t = t.start();
    let ludevic = t.on_field("Ludevic, Necrogenius");
    t.submit(t.activations("Ludevic, Necrogenius")[0].clone());
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_x" => Choice::Number(2),
            "pay_mana" => Choice::AutoPay,
            _ if says(&t, "Serra Angel") => named(&t, "Serra Angel"),
            _ if says(&t, "Hill Giant") => named(&t, "Hill Giant"),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    answer(&mut t, &["Serra Angel"]);
    let c = t.game.characteristics(ludevic).unwrap();
    assert_eq!(
        (c.name.to_string(), t.pt("Olag, Ludevic's Hubris")),
        ("Olag, Ludevic's Hubris".into(), (6, 6))
    );
    assert!(["Angel", "Zombie"].iter().all(|w| c.subtypes.contains(*w)) && !c.subtypes.contains("Human"));
}

/// The damage is the mana value of the card that is on the bottom by then.
#[test]
fn calibrated_blast() {
    let mut t = setup_and((&[], &["Calibrated Blast"]), (&[], &[]), &["Craw Wurm"])
        .on_top(A, &["Plains", "Craw Wurm"])
        .start();
    t.cast(A, "Calibrated Blast", &[]);
    answer(&mut t, &["Player 2"]);
    while !t.has_priority() {
        pick(&mut t, "Player 2");
    }
    t.resolve_all();
    assert_eq!(t.life(B), 14);
}

/// The greatest of what was revealed, which is in their hands by then.
#[test]
fn alexander() {
    let mut t = setup_and(
        (&["Alexander, Ship's Fool"], &[]),
        (&[], &[]),
        &["Craw Wurm", "Hill Giant"],
    )
    .on_top(A, &["Hill Giant"])
    .on_top(B, &["Craw Wurm"])
    .start();
    t.activate(A, "Alexander, Ship's Fool", &[]);
    t.resolve_all();
    assert!(t.holds(A, "Hill Giant") && t.holds(B, "Craw Wurm"));
    assert_eq!((t.life(B), t.life(A)), (14, 20));
}

/// Only black and red mana counts.
#[test]
fn balduvian_fallen() {
    let mut t = duel((&["Balduvian Fallen"], &[]), (&[], &[]));
    t.go_to_turn(5, Step::Upkeep);
    t.until(|t| t.asked() != "priority" || t.game.step() != Step::Upkeep);
    while t.game.step() == Step::Upkeep && !(t.has_priority() && t.game.stack().is_empty()) {
        let c = if t.has_priority() {
            Choice::Pass
        } else {
            match ["Yes", "Tap Swamp", "Tap Mountain"].iter().find(|x| says(&t, x)) {
                Some(x) => t.options()[offered(&t).iter().position(|o| o.contains(x)).unwrap()].clone(),
                None => t.options()[0].clone(),
            }
        };
        t.submit(c);
    }
    assert_eq!(t.pt("Balduvian Fallen"), (3 + 2, 5));
}

/// Three sources, also spells; then one of three cards can be played.
#[test]
fn case_of_the_burning_masks() {
    let mut t = setup_and(
        (&["Case of the Burning Masks"], &["Shock", "Lightning Bolt", "Lava Axe"]),
        (&[], &[]),
        &["Raging Goblin", "Ornithopter", "Memnite"],
    )
    .start();
    for spell in ["Shock", "Lightning Bolt", "Lava Axe"] {
        t.cast_and_resolve(A, spell, &[Target::Player(B)]);
    }
    t.to(Step::End);
    t.resolve_all();
    t.go_to_turn(3, Step::PrecombatMain);
    t.activate(A, "Case of the Burning Masks", &[]);
    t.resolve();
    t.submit(t.options()[0].clone());
    let from_exile = t.options().iter().filter(|c| matches!(c, Choice::Cast(o) | Choice::CastAs { object: o, .. } | Choice::PlayLand(o) if t.game.object(*o).unwrap().zone == Zone::Exile));
    assert_eq!((t.game.exile().len(), from_exile.count()), (3, 1));
}

/// Spells of both cascades count, and only other ones.
#[test]
fn call_forth_the_tempest() {
    let mut t = setup_and(
        (&["Island", "Mountain"], &["Call Forth the Tempest"]),
        (&["Colossal Dreadmaw", "Darksteel Colossus"], &[]),
        &["Hill Giant", "Craw Wurm"],
    )
    .on_top(A, &["Hill Giant", "Craw Wurm"])
    .start();
    t.cast(A, "Call Forth the Tempest", &[]);
    play(&mut t, |_| None);
    assert!(t.lives("Hill Giant") && t.lives("Craw Wurm"));
    let hit: u32 = t.game.object(t.on_field("Darksteel Colossus")).unwrap().damage;
    assert_eq!((hit, t.lives("Colossal Dreadmaw")), (4 + 6, false));
}

/// One mana for a hybrid symbol, of either color (ruling).
#[test]
#[ignore = "engine: a hybrid symbol gives one mana of each of its colors"]
fn charmed_pendant() {
    for (card, most) in [("Boros Recruit", 1), ("Craw Wurm", 2), ("Figure of Destiny", 1)] {
        let mut t = setup_and((&["Charmed Pendant"], &[]), (&[], &[]), &[card])
            .on_top(A, &[card])
            .start();
        pick(&mut t, "Charmed Pendant");
        while !t.has_priority() {
            t.whatever();
        }
        assert_eq!(t.game.player(A).mana.total(), most, "{card}");
    }
}

/// It triggers only once, also if that did nothing (ruling).
#[test]
#[ignore = "engine: it triggers again if the first one was countered"]
fn acrobatic_cheerleader() {
    let mut t = duel((&["Acrobatic Cheerleader"], &["Stifle"]), (&[], &[]));
    t.attack(&["Acrobatic Cheerleader"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.game.stack().len(), 1);
    let id = t.game.stack()[0].id;
    t.cast(A, "Stifle", &[Target::Object(id)]);
    t.resolve_all();
    assert_eq!(counters(&t, "Acrobatic Cheerleader", "flying"), 0);
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Acrobatic Cheerleader"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.game.stack().len(), 0);
}

/// "You cast": not what an opponent cast.
#[test]
#[ignore = "engine: a creature that an opponent cast can be the target"]
fn cycle_of_life() {
    let mut t = duel((&["Cycle of Life"], &["Hill Giant"]), (&[], &["Ashcoat Bear"]));
    t.cast_and_resolve(A, "Hill Giant", &[]);
    t.cast_and_resolve(B, "Ashcoat Bear", &[]);
    t.give_priority(A);
    let c = t.activations("Cycle of Life")[0].clone();
    t.submit(c);
    let (giant, bear) = (t.target("Hill Giant"), t.target("Ashcoat Bear"));
    assert!(t.options().contains(&Choice::Target(giant)) && !t.options().contains(&Choice::Target(bear)));
    t.submit(Choice::Target(giant));
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    assert_eq!(t.pt("Hill Giant"), (0, 1));
    t.go_to_turn(3, Step::Upkeep);
    t.resolve_all();
    assert_eq!((t.pt("Hill Giant"), t.holds(A, "Cycle of Life")), ((4, 4), true));
}

/// Once for each permanent and player that is dealt damage (ruling).
#[test]
fn flameblade_angel() {
    let mut t = duel(
        (&["Flameblade Angel", "Hill Giant"], &[]),
        (&[], &["Earthquake", "Pyroclasm"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Pyroclasm", &[]);
    t.resolve();
    t.to(Step::PostcombatMain);
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    answer(&mut t, &["Yes"]);
    assert_eq!(t.life(B), 18);
}

/// Also if the land wasn't a creature.
#[test]
fn genju() {
    let mut t = duel((&["Gemstone Mine"], &["Genju of the Spires", "Stone Rain"]), (&[], &[]));
    let all = t.all_on_field("Mountain");
    let land = Target::Object(all[0]);
    t.cast_and_resolve(A, "Genju of the Spires", &[land]);
    t.cast(A, "Stone Rain", &[land]);
    answer(&mut t, &["Yes"]);
    assert!(t.holds(A, "Genju of the Spires"));
}
