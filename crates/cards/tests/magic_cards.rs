//! Plays real cards: at least one for every kind of text that the converter
//! in `tools/cardgen` understands and that is easy to get wrong.
#![cfg(feature = "magic")]

use rules_core::*;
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
    // Yuyan Archers: you may discard a card. If you do, draw a card.
    let mut t = table(&["Yuyan Archers"], &[], &[]);
    t.cast("Yuyan Archers", &[Yes]);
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
