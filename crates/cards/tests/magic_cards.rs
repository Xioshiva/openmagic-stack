//! Plays real cards: at least one for every kind of text that the converter
//! in `tools/cardgen` understands and that is easy to get wrong.
#![cfg(feature = "magic")]

use rules_core::*;
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

mod table;
use table::*;

fn db() -> Arc<CardDb> {
    static DB: OnceLock<Arc<CardDb>> = OnceLock::new();
    DB.get_or_init(rules_cards::full_db).clone()
}
fn table(hand: &[&str], mine: &[&str], theirs: &[&str]) -> Table {
    table_with(db(), hand, mine, theirs, &[])
}

const BEAR: &str = "Grizzly Bears"; // 2/2

#[test]
fn damage_and_removal() {
    let mut t = table(
        &["Lightning Bolt", "Doom Blade", "Swords to Plowshares"],
        &[],
        &[BEAR, "Serra Angel"],
    );
    t.cast("Lightning Bolt", &[Player(FOE)]);
    assert_eq!(t.life(), (20, 17));
    t.cast("Doom Blade", &[Theirs(BEAR)]);
    assert_eq!(t.count(FOE, BEAR), 0);
    // Its controller gains life equal to its power, read as it left.
    t.cast("Swords to Plowshares", &[Theirs("Serra Angel")]);
    assert_eq!((t.life(), t.g.exile().len()), ((20, 21), 1));

    let mut t = table(&["Arc Lightning"], &[], &[BEAR]);
    t.cast("Arc Lightning", &[Theirs(BEAR), Player(FOE), Done, X(2)]);
    assert_eq!((t.count(FOE, BEAR), t.life()), (0, (20, 19)));

    let mut t = table(&["Smash to Smithereens"], &[], &["Howling Mine"]);
    t.cast("Smash to Smithereens", &[Theirs("Howling Mine")]);
    assert_eq!(t.life(), (20, 17));
}

#[test]
fn kicked_spells_replace_a_part() {
    for (kicked, life) in [(No, 17), (Yes, 15)] {
        let mut t = table(&["Roil Eruption"], &[], &[]);
        t.cast("Roil Eruption", &[kicked, Player(FOE)]);
        assert_eq!(t.life(), (20, life));
    }
}

#[test]
fn control_until_end_of_turn() {
    let mut t = table(&["Act of Treason"], &[], &["Serra Angel"]);
    t.cast("Act of Treason", &[Theirs("Serra Angel")]);
    assert!(t.has(ME, "Serra Angel", Keyword::Haste));
    t.attack(&["Serra Angel"]);
    t.until(Step::PostcombatMain);
    assert_eq!(t.life(), (20, 16));
    t.until(Step::Upkeep);
    assert_eq!(t.count(FOE, "Serra Angel"), 1);
}

#[test]
fn tokens_and_lords() {
    let mut t = table(&["Goblin Chieftain"], &["Krenko, Mob Boss", "Goblin Piker"], &[]);
    // X is counted as the ability resolves.
    t.activate("Krenko, Mob Boss", 0, &[]);
    assert_eq!(t.count(ME, "Goblin"), 2);
    t.cast("Goblin Chieftain", &[]);
    assert_eq!((t.size(ME, "Goblin"), t.size(ME, "Goblin Chieftain")), ((2, 2), (2, 2)));
    assert!(t.has(ME, "Goblin", Keyword::Haste));
}

#[test]
fn if_you_do_needs_the_first_part() {
    // Yuyan Archers: you may discard a card. If you do, draw a card. Without a
    // card nobody is asked (rule 608.2d).
    let mut t = table(&["Yuyan Archers"], &[], &[]);
    t.cast("Yuyan Archers", &[]);
    assert_eq!(t.hand(ME), 0);
    let mut t = table(&["Yuyan Archers", BEAR], &[], &[]);
    t.cast("Yuyan Archers", &[Yes]);
    assert_eq!(t.hand(ME), 1);
    assert!(t.in_graveyard(ME, BEAR));
}

#[test]
fn leaving_and_coming_back() {
    // Obzedat exiles itself at the end step and returns with haste in the next upkeep.
    let mut t = table(&[], &["Obzedat, Ghost Council"], &[]);
    t.advance(Step::End, &[Yes]);
    assert_eq!(t.count(ME, "Obzedat, Ghost Council"), 0);
    t.until(Step::Upkeep); // the opponent's
    assert_eq!(t.count(ME, "Obzedat, Ghost Council"), 0);
    t.until(Step::Draw);
    t.advance(Step::Upkeep, &[Player(FOE)]);
    assert!(t.has(ME, "Obzedat, Ghost Council", Keyword::Haste));

    let mut t = table(&["Zombify"], &[], &[]);
    assert!(!t.castable("Zombify"));
    t = table_with(db(), &["Zombify"], &[], &[], &["Shivan Dragon"]);
    t.cast("Zombify", &[Mine("Shivan Dragon")]);
    assert_eq!(t.size(ME, "Shivan Dragon"), (5, 5));
}

#[test]
fn enchantments_and_equipment() {
    let mut t = table(&["Pacifism", "Control Magic"], &[], &[BEAR, "Serra Angel"]);
    t.cast("Control Magic", &[Theirs("Serra Angel")]);
    assert_eq!(t.count(ME, "Serra Angel"), 1);
    t.cast("Pacifism", &[Theirs(BEAR)]);
    let c = t.g.characteristics(t.find(FOE, BEAR)).unwrap();
    assert!(c.restricted(Restriction::CantAttack) && c.restricted(Restriction::CantBlock));

    let mut t = table(&["Maul of the Skyclaves"], &[BEAR], &[]);
    t.cast("Maul of the Skyclaves", &[Mine(BEAR)]);
    assert_eq!(t.size(ME, BEAR), (4, 4));
}

#[test]
fn it_means_the_right_object() {
    // "As long as enchanted creature is blue, it gets +1/+1": the creature, not the Aura.
    let mut t = table(&["Clout of the Dominus"], &["Air Elemental"], &[]);
    t.cast("Clout of the Dominus", &[Mine("Air Elemental")]);
    assert_eq!(t.size(ME, "Air Elemental"), (5, 5));
    assert!(t.has(ME, "Air Elemental", Keyword::Shroud) && !t.has(ME, "Air Elemental", Keyword::Haste));

    // "X damage to any target and X damage to itself".
    let mut t = table_with(db(), &[], &["Sunflare Shaman"], &[], &["Air Elemental"]);
    t.activate("Sunflare Shaman", 0, &[Player(FOE)]);
    assert_eq!((t.life(), t.count(ME, "Sunflare Shaman")), ((20, 19), 0));
}

#[test]
fn counting_and_conditions() {
    // Six Forests and six Mountains are on the table.
    let mut t = table(&["Flinthoof Boar"], &[], &[]);
    t.cast("Flinthoof Boar", &[]);
    assert_eq!(t.size(ME, "Flinthoof Boar"), (3, 3));

    let mut t = table(&["Crusader of Odric"], &[BEAR], &[BEAR]);
    t.cast("Crusader of Odric", &[]);
    assert_eq!(t.size(ME, "Crusader of Odric"), (2, 2));

    // The dies trigger still knows the counters (modular).
    let mut t = table(&["Shock", "Arcbound Worker", "Arcbound Stinger"], &[], &[]);
    t.cast("Arcbound Worker", &[]);
    t.cast("Arcbound Stinger", &[]);
    t.cast("Shock", &[Mine("Arcbound Worker"), Mine("Arcbound Stinger"), Yes]);
    assert_eq!(
        (t.count(ME, "Arcbound Worker"), t.size(ME, "Arcbound Stinger")),
        (0, (2, 2))
    );
}

#[test]
fn a_starter_card_and_a_real_one_share_basic_lands() {
    let db = db();
    assert!(db.find("Timber Bear").is_some() && db.find(BEAR).is_some());
    assert_eq!(db.names().filter(|(_, n)| *n == "Forest").count(), 1);
}

#[test]
fn undying_works_once() {
    let mut t = table(&["Murder", "Murder"], &["Young Wolf"], &[]);
    t.cast("Murder", &[Mine("Young Wolf")]);
    t.resolve();
    assert_eq!(t.size(ME, "Young Wolf"), (2, 2));
    t.cast("Murder", &[Mine("Young Wolf")]);
    t.resolve();
    assert_eq!((t.count(ME, "Young Wolf"), t.in_graveyard(ME, "Young Wolf")), (0, true));
}

#[test]
fn artifacts_and_lands_can_go_to_the_graveyard_too() {
    let mut t = table(&["Shatter"], &["Molder Beast", "Shambling Suit"], &["Howling Mine"]);
    // Shambling Suit counts itself.
    assert_eq!(t.size(ME, "Shambling Suit"), (1, 3));
    t.cast("Shatter", &[Theirs("Howling Mine")]);
    t.resolve();
    assert_eq!(t.size(ME, "Molder Beast"), (7, 3));
}

#[test]
fn blocking_triggers_know_the_other_creature() {
    let mut t = table(&[], &["Kolaghan Aspirant"], &[BEAR, "Serra Angel"]);
    t.attack(&["Kolaghan Aspirant"]);
    t.block("Serra Angel", "Kolaghan Aspirant");
    t.until(Step::PostcombatMain);
    let angel = t.find(FOE, "Serra Angel");
    // 1 from the trigger and 2 in combat.
    assert_eq!(t.g.object(angel).unwrap().damage, 3);
}

#[test]
fn cards_with_several_faces() {
    // An adventure sends the card to exile, from where the creature can be cast.
    let mut t = table(&["Curious Pair"], &[], &[]);
    t.cast_as("Treats to Share", "", &[]);
    assert_eq!((t.count(ME, "Food"), t.g.exile().len()), (1, 1));
    t.cast("Curious Pair", &[]);
    assert_eq!(t.size(ME, "Curious Pair"), (1, 3));

    let mut t = table(&["Fire // Ice"], &[], &[BEAR]);
    t.cast_as("Fire", "", &[Theirs(BEAR), Player(FOE)]);
    assert_eq!((t.life(), t.in_graveyard(ME, "Fire // Ice")), ((20, 19), true));

    let mut t = table(&[], &["Smoldering Werewolf"], &[]);
    t.activate("Smoldering Werewolf", 1, &[]);
    assert_eq!(t.size(ME, "Erupting Dreadwolf"), (6, 4));

    let mut t = table(&["Exalted Angel"], &[], &[]);
    t.cast_as("Exalted Angel", "morph", &[]);
    let hidden = *t.g.battlefield().last().unwrap();
    let c = t.g.characteristics(hidden).unwrap();
    assert_eq!((c.pow(), c.tough(), c.keywords.len()), (2, 2, 0));
}

#[test]
fn sagas_and_vehicles() {
    let mut t = table(&["The Triumph of Anax"], &[BEAR], &[]);
    t.cast("The Triumph of Anax", &[Mine(BEAR)]);
    assert_eq!(t.size(ME, BEAR), (3, 2));
    assert!(t.has(ME, BEAR, Keyword::Trample));

    let mut t = table(&[], &["Smuggler's Copter", BEAR], &[]);
    t.activate("Smuggler's Copter", 2, &[Mine(BEAR)]);
    assert!(t.tapped(ME, BEAR));
    t.attack_with(&["Smuggler's Copter"], &[No]);
    t.until(Step::PostcombatMain);
    assert_eq!(t.life(), (20, 17));
}

#[test]
fn limits_of_boast_and_exhaust() {
    let mut t = table(&[], &["Usher of the Fallen"], &[]);
    assert!(!t.can_activate("Usher of the Fallen", 0));
    t.attack(&["Usher of the Fallen"]);
    t.until(Step::PostcombatMain);
    t.activate("Usher of the Fallen", 0, &[]);
    assert_eq!(t.count(ME, "Human Warrior"), 1);
    assert!(!t.can_activate("Usher of the Fallen", 0));

    let mut t = table(&[], &["Camera Launcher"], &[]);
    t.activate("Camera Launcher", 0, &[]);
    assert_eq!((t.size(ME, "Camera Launcher"), t.count(ME, "Thopter")), ((3, 3), 1));
    t.until(Step::End);
    assert!(!t.can_activate("Camera Launcher", 0));
}

#[test]
fn paying_or_not() {
    // "Sacrifice it unless you return a non-Lair land you control."
    for (answers, left) in [(vec![Yes, Mine("Plains")], 1), (vec![No], 0)] {
        let mut t = table(&["Rith's Grove"], &[], &[]);
        let grove = t.g.player(ME).hand[0];
        t.g.submit(&Choice::PlayLand(grove)).unwrap();
        t.answers.extend(answers);
        t.resolve();
        assert_eq!((t.count(ME, "Rith's Grove"), t.hand(ME)), (left, left));
    }

    // Noncreature spells cost {1} more, also those of its controller.
    let mut t = table(&["Shock", BEAR], &["Thalia, Guardian of Thraben"], &[]);
    let free = |t: &Table| {
        t.g.battlefield()
            .iter()
            .filter(|id| t.g.controller(**id) == Some(ME) && !t.g.object(**id).unwrap().tapped)
            .count()
    };
    let before = free(&t);
    t.cast("Shock", &[Player(FOE)]);
    assert_eq!(before - free(&t), 2);
    t.cast(BEAR, &[]);
    assert_eq!(before - free(&t), 3); // The bear itself is new and untapped.
}

#[test]
fn the_same_mode_more_than_once() {
    let mut t = table(&["Mystic Confluence"], &[], &[BEAR]);
    t.cast("Mystic Confluence", &[Mode(1), Mode(2), Mode(2), Theirs(BEAR)]);
    assert_eq!((t.count(FOE, BEAR), t.hand(FOE), t.hand(ME)), (0, 1, 2));
}

#[test]
fn becoming_something_else() {
    let mut t = table(&["Murder", "Shock"], &["Cemetery Puca"], &["Serra Angel"]);
    t.cast("Murder", &[Theirs("Serra Angel"), Yes]);
    assert_eq!((t.count(ME, "Cemetery Puca"), t.size(ME, "Serra Angel")), (0, (4, 4)));

    // It stays an artifact and a Vehicle, but only as long as it says.
    let mut t = table(&[], &["Atarka Monument"], &[]);
    t.activate("Atarka Monument", 1, &[]);
    let c = t.g.characteristics(t.find(ME, "Atarka Monument")).unwrap().clone();
    assert!(c.types.contains(&CardType::Artifact) && c.subtypes.contains("Dragon"));
    assert_eq!((t.size(ME, "Atarka Monument"), c.colors.len()), ((4, 4), 2));
}

fn exiled(t: &Table, name: &str) -> bool {
    t.g.exile().iter().any(|id| t.g.name(*id) == name)
}

#[test]
fn cards_that_come_back_once() {
    // Unearth: hasty, and gone at the end of the turn or whenever it leaves.
    for bounced in [false, true] {
        let mut t = table_with(db(), &["Unsummon"], &[], &[BEAR], &["Shambling Remains"]);
        t.activate_in_graveyard("Shambling Remains", &[]);
        assert!(t.has(ME, "Shambling Remains", Keyword::Haste));
        if bounced {
            t.cast("Unsummon", &[Mine("Shambling Remains")]);
        } else {
            t.until(Step::End);
            t.resolve();
        }
        assert_eq!(
            (t.count(ME, "Shambling Remains"), t.hand(ME)),
            (0, usize::from(!bounced))
        );
        assert!(exiled(&t, "Shambling Remains"));
    }

    // Disturb: the back face, here an Aura, that never goes to the graveyard.
    let mut t = table_with(db(), &["Disenchant"], &[BEAR], &[], &["Drogskol Infantry"]);
    t.cast_as("Drogskol Armaments", "disturb", &[Mine(BEAR)]);
    assert_eq!(t.size(ME, BEAR), (4, 4));
    t.cast("Disenchant", &[Mine("Drogskol Armaments")]);
    assert!(exiled(&t, "Drogskol Infantry"));
}

#[test]
fn exile_instead_of_the_graveyard() {
    let mut t = table(&["Shock", "Assert Authority"], &[], &[]);
    t.start("Shock", &[Player(FOE)]);
    t.cast("Assert Authority", &[Mine("Shock")]);
    assert_eq!((t.life(), exiled(&t, "Shock")), ((20, 20), true));
    assert!(t.in_graveyard(ME, "Assert Authority"));

    // Undying needs the creature to die.
    let mut t = table(&["Murder"], &["Young Wolf", "Rest in Peace"], &[]);
    t.cast("Murder", &[Mine("Young Wolf")]);
    assert!(exiled(&t, "Young Wolf") && exiled(&t, "Murder"));
}

#[test]
fn tapped_for_longer() {
    let mut t = table(
        &["Frost Breath", "Tranquilize"],
        &["Linvala, Keeper of Silence"],
        &[BEAR, "Prodigal Sorcerer"],
    );
    t.cast("Frost Breath", &[Theirs(BEAR), Done]);
    t.cast("Tranquilize", &[Theirs("Prodigal Sorcerer")]);
    let turn = t.g.turn();
    while t.g.turn() < turn + 1 {
        t.until(Step::End);
        t.until(Step::Upkeep);
    }
    assert!(t.tapped(FOE, BEAR) && t.tapped(FOE, "Prodigal Sorcerer"));
    let stunned = t.g.object(t.find(FOE, "Prodigal Sorcerer")).unwrap().counters["stun"];
    assert_eq!(stunned, 2);
}

#[test]
fn abilities_that_cannot_be_activated() {
    let mut t = table(&[], &["Prodigal Sorcerer", "Llanowar Elves"], &[]);
    assert!(t.can_activate("Prodigal Sorcerer", 0));
    for (stopper, elves) in [("Cursed Totem", false), ("Damping Matrix", true)] {
        t = table(&[], &["Prodigal Sorcerer", "Llanowar Elves", stopper], &[]);
        assert!(!t.can_activate("Prodigal Sorcerer", 0));
        let object = t.find(ME, "Llanowar Elves");
        let options = &t.g.decision().unwrap().options;
        let mana = |c: &Choice| matches!(c, Choice::TapForMana { object: o, .. } if *o == object);
        assert_eq!(options.iter().any(mana), elves);
    }
}

/// Plays a land from my hand.
fn play_land(t: &mut Table, name: &str, answers: &[A]) {
    let id = *t.g.player(ME).hand.iter().find(|id| t.g.name(**id) == name).unwrap();
    t.answers.extend(answers.iter().cloned());
    t.g.submit(&Choice::PlayLand(id)).unwrap();
    t.resolve();
}
/// What tapping my permanent could make now.
fn makes(t: &Table, name: &str) -> String {
    let id = t.find(ME, name);
    let options = t.g.decision().unwrap().options.iter().filter_map(|c| match c {
        Choice::TapForMana { object, mana, .. } if *object == id => Some(mana.to_string()),
        _ => None,
    });
    options.collect::<Vec<_>>().join(" ")
}

#[test]
fn lands_that_ask_as_they_enter() {
    for (answer, life, tapped) in [(Yes, 18, false), (No, 20, true)] {
        let mut t = table(&["Sacred Foundry"], &[], &[]);
        play_land(&mut t, "Sacred Foundry", &[answer]);
        assert_eq!((t.life().0, t.tapped(ME, "Sacred Foundry")), (life, tapped));
    }

    // "Add {W} or one mana of the chosen color."
    let mut t = table(&["Thriving Heath"], &[], &[]);
    play_land(&mut t, "Thriving Heath", &[Say("red")]);
    let turn = t.g.turn();
    while t.g.turn() < turn + 2 {
        t.until(Step::End);
        t.until(Step::Upkeep);
    }
    assert_eq!(makes(&t, "Thriving Heath"), "{W} {R}");
}

/// Mana that changes the spell that it is spent on.
#[test]
fn mana_with_a_purpose() {
    for (creature, lives) in [("Goblin Piker", 1), (BEAR, 0)] {
        let mut t = table(&["Cavern of Souls", creature, "Counterspell"], &[], &[]);
        play_land(&mut t, "Cavern of Souls", &[Say("Goblin")]);
        assert_eq!(makes(&t, "Cavern of Souls"), "{C} {W} {U} {B} {R} {G}");
        let id = t.find(ME, "Cavern of Souls");
        let red = |c: &&Choice| matches!(c, Choice::TapForMana { object, mana, .. } if *object == id && mana.to_string() == "{R}");
        let tap = t.g.decision().unwrap().options.iter().find(red).unwrap().clone();
        t.g.submit(&tap).unwrap();
        t.start(creature, &[]);
        t.cast("Counterspell", &[Mine(creature)]);
        assert_eq!(t.count(ME, creature), lives);
    }
}

#[test]
fn a_word_that_stands_for_an_ability() {
    // Khans: "At the beginning of combat on your turn, put two +1/+1 counters
    // on target creature you control." Dragons is about other players' turns.
    let mut t = table(&["Citadel Siege"], &[BEAR], &["Serra Angel"]);
    t.cast("Citadel Siege", &[Say("Khans")]);
    t.advance(Step::BeginCombat, &[Mine(BEAR)]);
    assert_eq!(t.size(ME, BEAR), (4, 4));

    let mut t = table(&["Citadel Siege"], &[BEAR], &["Serra Angel"]);
    t.cast("Citadel Siege", &[Say("Dragons")]);
    t.until(Step::End);
    assert_eq!(t.size(ME, BEAR), (2, 2));
    t.advance(Step::BeginCombat, &[Theirs("Serra Angel")]);
    assert!(t.tapped(FOE, "Serra Angel"));
}

#[test]
fn for_as_long_as() {
    // "Gain control of target creature for as long as ~ remains on the battlefield."
    let mut t = table(&["Sower of Temptation", "Murder"], &[], &["Serra Angel"]);
    t.cast("Sower of Temptation", &[Theirs("Serra Angel")]);
    assert_eq!(t.count(ME, "Serra Angel"), 1);
    t.cast("Murder", &[Mine("Sower of Temptation")]);
    assert_eq!(t.count(FOE, "Serra Angel"), 1);
}

#[test]
fn a_color_of_your_choice() {
    let mut t = table(&["Gods Willing", "Lightning Bolt"], &["Serra Angel"], &[]);
    t.cast("Gods Willing", &[Mine("Serra Angel"), Say("red"), Done]);
    t.start("Lightning Bolt", &[Player(FOE)]);
    t.resolve();
    assert_eq!(t.life(), (20, 17));
}

#[test]
fn playing_exiled_cards() {
    // The card stays exiled for its owner once it was countered.
    let mut t = table(&[BEAR, "Spelljack"], &[], &[]);
    t.start(BEAR, &[]);
    t.cast("Spelljack", &[Mine(BEAR)]);
    assert!(exiled(&t, BEAR));
    t.cast(BEAR, &[]);
    assert_eq!(t.count(ME, BEAR), 1);
}

fn counters(t: &Table, p: PlayerId, name: &str, kind: &str) -> u32 {
    let o = t.g.object(t.find(p, name)).unwrap();
    o.counters.get(kind).copied().unwrap_or(0)
}
fn energy(t: &Table) -> u32 {
    t.g.player(ME).counters.get("energy").copied().unwrap_or(0)
}
/// The same step of my next turn.
fn next_turn(t: &mut Table, step: Step) {
    let turn = t.g.turn();
    while t.g.turn() < turn + 2 {
        t.until(Step::End);
        t.until(Step::Upkeep);
    }
    t.until(step);
}

#[test]
fn paying_with_energy() {
    // Three {E} on entering, and three for a Thopter.
    let mut t = table(&["Whirler Virtuoso"], &[], &[]);
    t.cast("Whirler Virtuoso", &[]);
    assert_eq!(energy(&t), 3);
    t.activate("Whirler Virtuoso", 1, &[]);
    assert_eq!((energy(&t), t.count(ME, "Thopter")), (0, 1));
    assert!(!t.can_activate("Whirler Virtuoso", 1));

    // "You get X {E}, then you may pay any amount of {E}. Destroy each ...
    // with mana value less than or equal to the amount of {E} paid this way."
    let cases: [(&[A], u32, [usize; 2]); 3] = [
        (&[X(2), Yes, X(2)], 0, [0, 1]),
        (&[X(2), Yes, X(1)], 1, [1, 1]),
        (&[X(2), No], 2, [1, 1]),
    ];
    for (answers, left, lives) in cases {
        let mut t = table(&["Wrath of the Skies"], &[], &[BEAR, "Serra Angel"]);
        t.cast("Wrath of the Skies", answers);
        assert_eq!(energy(&t), left);
        assert_eq!([t.count(FOE, BEAR), t.count(FOE, "Serra Angel")], lives);
    }
}

#[test]
fn storing_mana() {
    // "{1}, {T}: Put a storage counter on this land."
    // "{T}, Remove any number of storage counters: Add {C} for each."
    let mut t = table(&[], &["Mage-Ring Network"], &[]);
    for n in 1..4 {
        t.activate("Mage-Ring Network", 1, &[]);
        assert_eq!(counters(&t, ME, "Mage-Ring Network", "storage"), n);
        next_turn(&mut t, Step::PrecombatMain);
    }
    t.activate("Mage-Ring Network", 2, &[X(2)]);
    assert_eq!(counters(&t, ME, "Mage-Ring Network", "storage"), 1);
    assert_eq!(t.g.player(ME).mana.total(), 2);
}

#[test]
fn coins_and_dice() {
    // "If you win the flip, target Orc creature gets +2/+0. If you lose the flip, it gets -0/-2."
    let (mut won, mut lost) = (0, 0);
    let mut t = table(&[], &["Orcish Captain"], &[]);
    while t.count(ME, "Orcish Captain") == 1 && won + lost < 4 {
        t.activate("Orcish Captain", 0, &[Mine("Orcish Captain")]);
        if t.count(ME, "Orcish Captain") == 0 {
            lost += 1;
            break;
        }
        let now = t.size(ME, "Orcish Captain");
        match now {
            (p, 1) if p == 1 + 2 * (won + 1) => won += 1,
            other => panic!("{other:?}"),
        }
    }
    assert!(won + lost > 0);

    // 1 to 9: two Soldiers, 10 to 19: two Knights, 20: three Knights.
    let mut t = table(&["Recruitment Drive"; 2], &[], &[]);
    for _ in 0..2 {
        let before = (t.count(ME, "Soldier"), t.count(ME, "Knight"));
        t.cast("Recruitment Drive", &[]);
        let made = (t.count(ME, "Soldier") - before.0, t.count(ME, "Knight") - before.1);
        assert!([(2, 0), (0, 2), (0, 3)].contains(&made), "{made:?}");
    }
}

#[test]
fn counters_that_move() {
    // "Distribute two +1/+1 counters among one or two target creatures you control."
    let mut t = table(&["Armament Corps"], &[BEAR, "Serra Angel"], &[]);
    t.cast("Armament Corps", &[Mine(BEAR), Mine("Serra Angel")]);
    assert_eq!((t.size(ME, BEAR), t.size(ME, "Serra Angel")), ((3, 3), (5, 5)));

    // The Ozolith keeps the counters of what leaves, and hands them on.
    let mut t = table(
        &["Armament Corps", "Murder"],
        &[BEAR, "Serra Angel", "The Ozolith", "Fain, the Broker"],
        &[],
    );
    t.cast("Armament Corps", &[Mine(BEAR), Done]);
    assert_eq!(t.size(ME, BEAR), (4, 4));
    // "Remove a counter from a creature you control: Create a Treasure token."
    t.activate("Fain, the Broker", 1, &[Mine(BEAR)]);
    assert_eq!((t.size(ME, BEAR), t.count(ME, "Treasure")), ((3, 3), 1));
    t.cast("Murder", &[Mine(BEAR)]);
    assert_eq!(counters(&t, ME, "The Ozolith", "+1/+1"), 1);
    t.advance(Step::BeginCombat, &[Mine("Serra Angel"), Yes]);
    assert_eq!(counters(&t, ME, "The Ozolith", "+1/+1"), 0);
    assert_eq!(t.size(ME, "Serra Angel"), (5, 5));
}

#[test]
fn who_put_the_counters() {
    // "Whenever you put one or more -1/-1 counters on a creature, create that
    // many 1/1 Insects": one by the spell, one by proliferating.
    let mut t = table(&["Grim Affliction"], &["Nest of Scarabs"], &["Serra Angel"]);
    t.cast("Grim Affliction", &[Theirs("Serra Angel"), Theirs("Serra Angel")]);
    assert_eq!((t.size(FOE, "Serra Angel"), t.count(ME, "Insect")), ((2, 2), 2));
}

#[test]
fn a_counter_as_a_price() {
    // It enters with two -1/-1 counters. "At the beginning of your end step, you
    // may remove a counter from this creature. When you do, return ..."
    let dead = [BEAR, "Goblin Piker", "Llanowar Elves"];
    let mut t = table_with(db(), &["Slumbering Walker"], &[], &[], &dead);
    t.cast("Slumbering Walker", &[]);
    for (n, name) in dead.iter().enumerate() {
        match n {
            2 => t.until(Step::End),
            _ => t.advance(Step::End, &[Yes, Mine(name)]),
        }
        assert_eq!(t.count(ME, name), (n < 2) as usize);
        next_turn(&mut t, Step::PrecombatMain);
    }
    assert_eq!(t.size(ME, "Slumbering Walker"), (4, 7));
}

#[test]
fn exiled_until_it_leaves() {
    let mut t = table(&["Banishing Light", "Disenchant"], &[], &["Serra Angel"]);
    t.cast("Banishing Light", &[Theirs("Serra Angel")]);
    assert!(exiled(&t, "Serra Angel"));
    t.cast("Disenchant", &[Mine("Banishing Light")]);
    assert_eq!(t.count(FOE, "Serra Angel"), 1);

    // Gone before the ability resolves: nothing is exiled (rule 610.3b).
    let mut t = table(&["Banishing Light", "Disenchant"], &[], &["Serra Angel"]);
    t.start("Banishing Light", &[]);
    t.answers.extend([Theirs("Serra Angel")]);
    while t.count(ME, "Banishing Light") == 0 || t.g.stack().is_empty() {
        if t.g.decision().unwrap().kind == DecisionKind::Priority {
            t.g.submit(&Choice::Pass).unwrap();
        } else {
            t.answer();
        }
    }
    t.cast("Disenchant", &[Mine("Banishing Light")]);
    assert_eq!(t.count(FOE, "Serra Angel"), 1);

    // Safe Haven brings back what it exiled, after it was sacrificed for that.
    let mut t = table(&[], &["Safe Haven", BEAR], &[]);
    t.activate("Safe Haven", 0, &[Mine(BEAR)]);
    assert!(exiled(&t, BEAR));
    t.until(Step::Upkeep);
    t.until(Step::End);
    t.advance(Step::Upkeep, &[Yes]);
    assert_eq!((t.count(ME, BEAR), t.count(ME, "Safe Haven")), (1, 0));
}

#[test]
fn rules_for_players() {
    // "You can't lose the game and your opponents can't win the game."
    let mut t = table(
        &["Lava Axe", "Lava Axe", "Lava Axe", "Lava Axe", "Murder"],
        &["Platinum Angel"],
        &[],
    );
    for _ in 0..4 {
        t.cast("Lava Axe", &[Player(ME)]);
    }
    assert_eq!((t.life(), t.g.result().is_some()), ((0, 20), false));
    t.cast("Murder", &[Mine("Platinum Angel")]);
    assert!(t.g.result().is_some());

    // "Damage that would reduce your life total to less than 1 reduces it to 1 instead."
    let mut t = table(&["Lava Axe"; 4], &["Fortune Thief"], &[]);
    for _ in 0..4 {
        t.cast("Lava Axe", &[Player(ME)]);
    }
    assert_eq!(t.life(), (1, 20));

    // One spell each turn, and a land more.
    let mut t = table(
        &["Rule of Law", BEAR, "Forest", "Forest", "Forest"],
        &["Exploration"],
        &[],
    );
    t.cast("Rule of Law", &[]);
    assert!(!t.castable(BEAR));
    let lands = t.count(ME, "Forest");
    for _ in 0..2 {
        let d = t.g.decision().unwrap();
        let land = d
            .options
            .iter()
            .find(|c| matches!(c, Choice::PlayLand(_)))
            .unwrap()
            .clone();
        t.g.submit(&land).unwrap();
    }
    assert_eq!(t.count(ME, "Forest"), lands + 2);
    let d = t.g.decision().unwrap();
    assert!(!d.options.iter().any(|c| matches!(c, Choice::PlayLand(_))));

    // Silence, and spells that can't be countered.
    let mut t = table(&["Silence", BEAR, "Counterspell"], &["Gaea's Herald"], &[]);
    t.cast("Silence", &[]);
    t.start(BEAR, &[]);
    t.cast("Counterspell", &[Mine(BEAR)]);
    assert_eq!(t.count(ME, BEAR), 1);
}

#[test]
fn emblems_and_life_totals() {
    // "+2: Each opponent gets an emblem with 'At the beginning of your upkeep, this emblem deals 1 damage to you.'"
    let mut t = table(&["Chandra, Awakened Inferno", "Mirror Universe"], &[], &[]);
    t.cast("Chandra, Awakened Inferno", &[]);
    t.activate("Chandra, Awakened Inferno", 1, &[]);
    next_turn(&mut t, Step::PrecombatMain);
    assert_eq!(t.life(), (20, 19));
    t.activate("Chandra, Awakened Inferno", 1, &[]);
    t.cast("Mirror Universe", &[]);
    next_turn(&mut t, Step::Upkeep);
    assert_eq!(t.life(), (20, 17));
    t.activate("Mirror Universe", 0, &[Player(FOE)]);
    assert_eq!(t.life(), (17, 20));
}

#[test]
fn hand_sizes_and_skipped_steps() {
    // Seven cards less for the opponent, who drew one: it is discarded.
    let mut t = table(&["Jin-Gitaxias, Core Augur"], &["Reliquary Tower"], &[]);
    t.cast("Jin-Gitaxias, Core Augur", &[]);
    t.until(Step::Upkeep);
    assert_eq!((t.hand(ME), t.hand(FOE)), (7, 0));
    t.until(Step::End);
    assert_eq!(t.hand(FOE), 1);
    t.until(Step::Upkeep);
    assert_eq!(t.hand(FOE), 0);

    // "Draw four cards. You skip your next turn."
    let mut t = table(&["Meditate"], &[], &[]);
    t.cast("Meditate", &[]);
    assert_eq!(t.hand(ME), 4);
    for _ in 0..2 {
        t.until(Step::Upkeep);
        assert_eq!(t.g.active_player(), FOE);
        t.until(Step::End);
    }
    t.until(Step::Upkeep);
    assert_eq!(t.g.active_player(), ME);
}

#[test]
fn another_combat() {
    // Untapped and attacking again.
    let mut t = table(&["Relentless Assault"], &["Serra Angel", BEAR], &[]);
    t.attack(&[BEAR]);
    t.until(Step::PostcombatMain);
    assert_eq!(t.life(), (20, 18));
    t.cast("Relentless Assault", &[]);
    t.attack(&[BEAR, "Serra Angel"]);
    t.until(Step::PostcombatMain);
    assert_eq!(t.life(), (20, 12));
}

#[test]
fn abilities_in_the_graveyard() {
    let t = table_with(db(), &[], &[BEAR], &[BEAR], &["Anger"]);
    assert!(t.has(ME, BEAR, Keyword::Haste) && !t.has(FOE, BEAR, Keyword::Haste));
    let mut t = table_with(db(), &["Rest in Peace"], &[BEAR], &[], &["Anger"]);
    t.cast("Rest in Peace", &[]);
    assert!(!t.has(ME, BEAR, Keyword::Haste));
}

/// Puts these cards from the hand on top of the library, the first one highest.
fn brainstorm(t: &mut Table, first: &'static str, second: &'static str) {
    t.cast("Brainstorm", &[Mine(first), Mine(second), Mine(second)]);
}

#[test]
fn choosing_from_the_library() {
    // "Look at the top six cards of your library. Put up to two creature cards
    // with mana value 3 or less from among them onto the battlefield."
    let mut t = table(&["Brainstorm", BEAR, "Serra Angel", "Collected Company"], &[], &[]);
    brainstorm(&mut t, "Serra Angel", BEAR);
    t.cast("Collected Company", &[Mine(BEAR), Done]);
    assert_eq!((t.count(ME, BEAR), t.count(ME, "Serra Angel"), t.hand(ME)), (1, 0, 3));

    // "Reveal cards from the top of your library until you reveal a nonland card."
    let mut t = table(&["Brainstorm", BEAR, "Treasure Hunt"], &[], &[]);
    brainstorm(&mut t, "Forest", BEAR);
    assert_eq!(t.hand(ME), 3);
    t.cast("Treasure Hunt", &[]);
    assert_eq!(t.hand(ME), 4);

    // An opponent makes the piles.
    let mut t = table(&["Brainstorm", BEAR, "Serra Angel", "Fact or Fiction"], &[], &[]);
    brainstorm(&mut t, "Serra Angel", BEAR);
    t.cast(
        "Fact or Fiction",
        &[Mine("Serra Angel"), Mine(BEAR), Done, Say("the first pile")],
    );
    assert_eq!((t.hand(ME), t.g.player(ME).graveyard.len()), (3 + 2, 3 + 2));
}

#[test]
fn choosing_from_a_hand() {
    let mine = ["Boomerang", "Boomerang", "Duress", "Oildeep Gearhulk"];
    let mut t = table(&mine, &[], &["Howling Mine", BEAR]);
    t.cast("Boomerang", &[Theirs("Howling Mine")]);
    t.cast("Boomerang", &[Theirs(BEAR)]);
    // "You choose a noncreature, nonland card from it."
    t.cast("Duress", &[Player(FOE)]);
    assert!(t.in_graveyard(FOE, "Howling Mine") && t.hand(FOE) == 1);
    // "You may choose a card from it. If you do, that player discards that card, then draws a card."
    t.cast("Oildeep Gearhulk", &[Player(FOE), Done]);
    assert_eq!((t.hand(FOE), t.in_graveyard(FOE, BEAR)), (1, false));
}

#[test]
fn choosing_permanents() {
    // Each player keeps three permanents.
    let mut t = table(&["Razia's Purification"], &[BEAR], &["Serra Angel"]);
    let keep = [
        Mine(BEAR),
        Mine("Island"),
        Mine("Swamp"),
        Theirs("Serra Angel"),
        Theirs("Forest"),
        Theirs("Plains"),
    ];
    t.cast("Razia's Purification", &keep);
    assert_eq!(t.g.battlefield().len(), 6);
    assert_eq!((t.count(ME, BEAR), t.count(FOE, "Serra Angel")), (1, 1));

    // "Return a creature you control to its owner's hand, then destroy all creatures."
    let mut t = table(&["Time Wipe"], &[BEAR, "Serra Angel"], &[BEAR]);
    t.cast("Time Wipe", &[Mine("Serra Angel")]);
    assert_eq!((t.hand(ME), t.count(ME, BEAR), t.count(FOE, BEAR)), (1, 0, 0));
}

#[test]
fn which_other_creatures() {
    // "It deals damage equal to its power to each other creature and each opponent."
    let mut t = table(&["Chandra's Ignition"], &["Serra Angel", BEAR], &[BEAR]);
    t.cast("Chandra's Ignition", &[Mine("Serra Angel")]);
    assert_eq!(
        (t.count(ME, "Serra Angel"), t.count(ME, BEAR), t.count(FOE, BEAR)),
        (1, 0, 0)
    );
    assert_eq!(t.life(), (20, 16));
    // "Enchanted creature gets +1/+1 for each other creature you control."
    let mut t = table(&["Bravado"], &["Serra Angel", BEAR, BEAR], &[BEAR]);
    t.cast("Bravado", &[Mine("Serra Angel")]);
    assert_eq!(t.size(ME, "Serra Angel"), (6, 6));
}

#[test]
fn equipment_that_gives_an_ability_about_itself() {
    let mut t = table(&[], &["Blazing Torch", BEAR], &[]);
    t.activate("Blazing Torch", 2, &[Mine(BEAR)]);
    t.activate(BEAR, 0, &[Player(FOE), Mine("Blazing Torch")]);
    assert_eq!((t.life(), t.count(ME, BEAR)), ((20, 18), 1));
    assert!(t.in_graveyard(ME, "Blazing Torch"));
}

#[test]
fn every_keyword_of_a_card_is_explained() {
    let db = db();
    let mut missing = BTreeSet::new();
    for (id, _) in db.names() {
        for (face, _) in db.faces(id).unwrap() {
            for k in &face.keywords {
                let json = serde_json::to_value(k).unwrap();
                let name = json.as_str().or_else(|| json.as_object()?.keys().next().map(|k| &**k));
                let name = name.unwrap().replace('_', " ");
                if !terms_in(&name).iter().any(|t| t.name == name) {
                    missing.insert(name);
                }
            }
        }
    }
    assert!(missing.is_empty(), "{missing:?}");
}
