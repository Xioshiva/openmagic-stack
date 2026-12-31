//! The most played cards that were written by hand last, with what makes each
//! of them special.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn pow(t: &Table, name: &str) -> i32 {
    t.pt(name).0
}

/// The exchange, and the sacrifice if there is none, even if the target is
/// not there any more.
#[test]
fn gilded_drake() {
    let new = || duel((&[], &["Gilded Drake"]), (&["Craw Wurm"], &["Unsummon"]));
    let mut t = new();
    t.cast(A, "Gilded Drake", &[]);
    t.resolve();
    let wurm = t.target("Craw Wurm");
    choose(&mut t, "Craw Wurm");
    assert!(matches!(wurm, Target::Object(_)));
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Craw Wurm"), mine(&t, B, "Gilded Drake")), (1, 1));

    let mut t = new();
    t.cast(A, "Gilded Drake", &[]);
    t.resolve();
    choose(&mut t, "Craw Wurm");
    t.pass();
    let wurm = t.target("Craw Wurm");
    t.cast(B, "Unsummon", &[wurm]);
    finish(&mut t, true);
    assert!(t.holds(B, "Craw Wurm") && t.in_graveyard(A, "Gilded Drake"));
}

/// As many basic lands as creatures were exiled.
#[test]
fn settle_the_wreckage() {
    let mut t = setup_and(
        (&["Craw Wurm", "Grizzly Bears", "Hill Giant"], &[]),
        (&[], &["Settle the Wreckage"]),
        &[],
    )
    .on_top(A, &["Island", "Swamp", "Forest"])
    .start();
    t.go_to_attackers();
    t.attack(&["Craw Wurm", "Grizzly Bears"]);
    let before = t.game.battlefield().len();
    t.cast(B, "Settle the Wreckage", &[Target::Player(A)]);
    finish(&mut t, true);
    assert!(t.in_exile("Craw Wurm") && t.in_exile("Grizzly Bears") && t.lives("Hill Giant"));
    assert_eq!(t.game.battlefield().len(), before);
}

/// What is countered pays for something at the next main phase.
#[test]
fn mana_sculpt() {
    let mut t = duel((&[], &["Craw Wurm"]), (&["Fugitive Wizard"], &["Mana Sculpt"]));
    t.cast(A, "Craw Wurm", &[]);
    let wurm = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Mana Sculpt", &[wurm]);
    finish(&mut t, true);
    assert!(t.in_graveyard(A, "Craw Wurm"));
    t.until(|t| t.game.active_player() == B && t.game.step() == Step::PrecombatMain && t.game.stack().is_empty());
    assert_eq!(t.game.player(B).mana.total(), 6);
}

/// The countered ability, and what its permanent loses for as long as the
/// Tidebinder is there.
#[test]
fn tishanas_tidebinder() {
    let mut t = duel((&["Prodigal Sorcerer"], &["Murder"]), (&[], &["Tishana's Tidebinder"]));
    t.activate(A, "Prodigal Sorcerer", &[Target::Player(B)]);
    t.pass();
    t.cast(B, "Tishana's Tidebinder", &[]);
    t.resolve();
    let ability = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Target(_)))
        .unwrap()
        .clone();
    t.submit(ability);
    finish(&mut t, true);
    assert_eq!(t.life(B), 20);
    assert!(t.now("Prodigal Sorcerer").abilities.is_empty());
    let binder = t.target("Tishana's Tidebinder");
    t.cast_and_resolve(A, "Murder", &[binder]);
    assert!(!t.now("Prodigal Sorcerer").abilities.is_empty());
}

/// Only what is searched because of the other players' own cards.
#[test]
fn ashiok_dream_render() {
    let mut t = setup_and(
        (&["Ashiok, Dream Render"], &[]),
        (&["Evolving Wilds"], &["Path to Exile"]),
        &["Grizzly Bears"],
    );
    t.seat(A).battlefield.push("Grizzly Bears".into());
    let mut t = t.on_top(B, &["Forest"]).on_top(A, &["Forest"]).start();
    let lands = |t: &Table, p: PlayerId| mine(t, p, "Forest");
    t.give_priority(B);
    t.activate(B, "Evolving Wilds", &[]);
    finish(&mut t, true);
    assert_eq!(lands(&t, B), 8);
    // Path is an opponent's spell for A, but not for B, whom Ashiok is about.
    let bears = t.target("Grizzly Bears");
    t.cast(B, "Path to Exile", &[bears]);
    finish(&mut t, true);
    assert_eq!(lands(&t, A), 9);
}

/// "That dealt combat damage to you this turn", and once for all of them.
#[test]
fn witch_king_of_angmar() {
    let mut t = duel(
        (&["Craw Wurm", "Grizzly Bears", "Hill Giant"], &[]),
        (&["Witch-king of Angmar"], &[]),
    );
    t.go_to_attackers();
    t.attack(&["Craw Wurm", "Grizzly Bears"]);
    t.block(&[]);
    t.until(|t| t.asked() == "sacrifice" || t.game.step() == Step::PostcombatMain);
    let names: Vec<String> = (t.options().iter())
        .filter_map(|c| match c {
            Choice::Object(o) => Some(t.game.name(*o)),
            _ => None,
        })
        .collect();
    assert_eq!(names.len(), 2);
    assert!(!names.contains(&"Hill Giant".to_string()));
}

/// The first spell of each player each turn, at another player.
#[test]
fn the_lord_of_pain() {
    let mut t = duel(
        (&["The Lord of Pain"], &["Craw Wurm", "Shock", "Healing Salve"]),
        (&[], &["Healing Salve"]),
    );
    // The target is the one of the triggered ability.
    t.cast(A, "Craw Wurm", &[Target::Player(B)]);
    finish(&mut t, true);
    assert_eq!((t.life(A), t.life(B)), (20, 14));
    t.cast(A, "Shock", &[Target::Player(B)]);
    finish(&mut t, true);
    assert_eq!((t.life(A), t.life(B)), (20, 12));
}

/// Until the next turn, whoever controls those creatures.
#[test]
fn tamiyo_field_researcher() {
    let mut t = duel(
        (&["Tamiyo, Field Researcher", "Grizzly Bears"], &[]),
        (&["Craw Wurm"], &[]),
    );
    let both = [t.target("Grizzly Bears"), t.target("Craw Wurm")];
    let hand = t.hand_size(A);
    let plus = t.activations("Tamiyo, Field Researcher")[0].clone();
    t.submit(plus);
    for one in both {
        t.submit(Choice::Target(one));
    }
    finish(&mut t, true);
    t.go_to_attackers();
    t.attack(&["Grizzly Bears"]);
    t.block(&[]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.hand_size(A), hand + 1);
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Craw Wurm"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.hand_size(A), hand + 2);
}

/// "An activated ability with {T} in its cost."
#[test]
fn magewrights_stone() {
    let mut t = duel(
        (&["Magewright's Stone", "Prodigal Sorcerer", "Grizzly Bears"], &[]),
        (&[], &[]),
    );
    t.activate(A, "Prodigal Sorcerer", &[Target::Player(B)]);
    finish(&mut t, true);
    let sorcerer = t.target("Prodigal Sorcerer");
    t.activate(A, "Magewright's Stone", &[sorcerer]);
    finish(&mut t, true);
    t.activate(A, "Prodigal Sorcerer", &[Target::Player(B)]);
    finish(&mut t, true);
    assert_eq!(t.life(B), 18);
}

/// The lands of the one who casts count, and mana that was not spent.
#[test]
fn lavinia_azorius_renegade() {
    let mut t = real(&[
        "Lavinia, Azorius Renegade",
        "Counsel of the Soratami",
        "Shock",
        "Memnite",
        "Divination",
    ])
    .field(A, &["Lavinia, Azorius Renegade"])
    .field(B, &["Island", "Island", "Mountain", "Mountain"])
    .hand(B, &["Counsel of the Soratami", "Memnite", "Shock"])
    .start();
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.castable("Counsel of the Soratami"));
    t.cast(B, "Memnite", &[]);
    finish(&mut t, true);
    assert!(t.in_graveyard(B, "Memnite"));
}

/// Its spell or land gets an ability, also a land.
#[test]
fn serra_paragon() {
    let mut t = setup_and((&["Serra Paragon"], &["Stone Rain"]), (&[], &[]), &["Evolving Wilds"]);
    t.seat(A).graveyard = vec!["Evolving Wilds".into()];
    let mut t = t.start();
    cast_from_anywhere(&mut t, "Evolving Wilds");
    finish(&mut t, true);
    let wilds = t.target("Evolving Wilds");
    t.cast(A, "Stone Rain", &[wilds]);
    finish(&mut t, true);
    assert!(t.in_exile("Evolving Wilds"));
    assert_eq!(t.life(A), 22);
}

/// Only the two creatures can attack in the extra combat phase.
#[test]
fn last_night_together() {
    let mut t = duel(
        (&["Craw Wurm", "Grizzly Bears", "Hill Giant"], &["Last Night Together"]),
        (&[], &[]),
    );
    let two = [t.target("Grizzly Bears"), t.target("Craw Wurm")];
    t.cast(A, "Last Night Together", &two);
    finish(&mut t, true);
    t.go_to_attackers();
    let can = |t: &Table, name: &str| {
        let one = t.on_field(name);
        t.options()
            .iter()
            .any(|c| matches!(c, Choice::Attack { attacker, .. } if *attacker == one))
    };
    assert!(can(&t, "Grizzly Bears") && can(&t, "Craw Wurm") && !can(&t, "Hill Giant"));
    t.attack(&["Grizzly Bears"]);
    // The usual combat phase comes after it.
    t.until(|t| *t.kind() == DecisionKind::DeclareAttackers && can(t, "Hill Giant"));
}

/// Four counters are enough, and it is about the turns of the others.
#[test]
fn quest_for_renewal() {
    let mut t = duel(
        (
            &[
                "Quest for Renewal",
                "Craw Wurm",
                "Grizzly Bears",
                "Hill Giant",
                "Prodigal Sorcerer",
            ],
            &[],
        ),
        (&[], &[]),
    );
    t.activate(A, "Prodigal Sorcerer", &[Target::Player(B)]);
    finish(&mut t, true);
    t.go_to_attackers();
    t.attack(&["Craw Wurm", "Grizzly Bears", "Hill Giant"]);
    finish(&mut t, true);
    assert_eq!(counters(&t, "Quest for Renewal", "quest"), 4);
    t.until(|t| t.game.active_player() == B && t.game.step() == Step::Upkeep);
    assert!(!t.object("Craw Wurm").tapped && !t.object("Prodigal Sorcerer").tapped);
}

/// Three counters turn it over, on whatever turn that is.
#[test]
fn treasure_map() {
    let mut t = duel((&["Treasure Map"], &["Voltaic Key", "Voltaic Key"]), (&[], &[]));
    for turn in [1, 3, 5] {
        t.go_to_turn(turn, Step::PrecombatMain);
        t.activate(A, "Treasure Map", &[]);
        finish(&mut t, true);
    }
    assert!(t.lives("Treasure Cove"));
    assert_eq!(t.all_on_field("Treasure").len(), 3);
}

/// Once for all the Pirates, and once for each opponent they hit.
#[test]
fn malcolm_keen_eyed_navigator() {
    let mut t = real(&["Malcolm, Keen-Eyed Navigator", "Kitesail Freebooter", "Grizzly Bears"])
        .players(3)
        .field(
            A,
            &["Malcolm, Keen-Eyed Navigator", "Kitesail Freebooter", "Grizzly Bears"],
        )
        .start();
    t.go_to_attackers();
    let (one, two) = (
        t.on_field("Malcolm, Keen-Eyed Navigator"),
        t.on_field("Kitesail Freebooter"),
    );
    for (attacker, p) in [(one, B), (two, C)] {
        t.submit(Choice::Attack {
            attacker,
            defender: Target::Player(p),
        });
    }
    t.submit(Choice::Done);
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert_eq!(t.all_on_field("Treasure").len(), 2);
}

/// An attacked player can't cast noncreature spells for a turn cycle.
#[test]
fn hope_of_ghirapur() {
    let mut t = duel((&["Hope of Ghirapur"], &[]), (&[], &["Shock", "Grizzly Bears"]));
    assert!(t.activations("Hope of Ghirapur").is_empty());
    t.go_to_attackers();
    t.attack(&["Hope of Ghirapur"]);
    t.to(Step::PostcombatMain);
    t.activate(A, "Hope of Ghirapur", &[Target::Player(B)]);
    finish(&mut t, true);
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(!t.castable("Shock") && t.castable("Grizzly Bears"));
}

/// An Aura that you cast finds another one, with another name.
#[test]
fn light_paws_emperors_voice() {
    let mut t = setup_and(
        (&["Light-Paws, Emperor's Voice"], &["Ethereal Armor", "Pacifism"]),
        (&["Craw Wurm"], &[]),
        &["Holy Strength", "Unholy Strength"],
    )
    .on_top(A, &["Ethereal Armor", "Holy Strength", "Pacifism"])
    .start();
    let paws = t.target("Light-Paws, Emperor's Voice");
    t.cast(A, "Ethereal Armor", &[paws]);
    finish(&mut t, true);
    assert!(t.lives("Holy Strength"));
    let host = t.object("Holy Strength").attached_to;
    assert_eq!(host.map(Target::Object), Some(paws));
    assert_eq!(t.all_on_field("Ethereal Armor").len(), 1);
}

/// "Put there this turn", and only the newest token stays.
#[test]
fn abyssal_harvester() {
    let mut t = setup_and(
        (&["Abyssal Harvester", "Grizzly Bears"], &["Murder"]),
        (&[], &[]),
        &["Craw Wurm"],
    );
    t.seat(B).graveyard = vec!["Craw Wurm".into()];
    let mut t = t.start();
    let bears = t.target("Grizzly Bears");
    assert!(t.activations("Abyssal Harvester").is_empty());
    t.cast_and_resolve(A, "Murder", &[bears]);
    let bears = dead(&t, A, "Grizzly Bears");
    t.activate(A, "Abyssal Harvester", &[bears]);
    finish(&mut t, true);
    assert!(t.now("Grizzly Bears").subtypes.contains("Nightmare"));
}

/// A villainous choice can also be what does nothing.
#[test]
fn sycorax_commander() {
    let mut t = duel(
        (&[], &["Sycorax Commander"]),
        (&[], &["Shock", "Craw Wurm", "Grizzly Bears"]),
    );
    t.cast(A, "Sycorax Commander", &[]);
    finish(&mut t, true);
    assert_eq!((t.hand_size(B), t.life(B)), (2, 20));

    let mut t = duel(
        (&[], &["Sycorax Commander"]),
        (&[], &["Shock", "Craw Wurm", "Grizzly Bears"]),
    );
    t.cast(A, "Sycorax Commander", &[]);
    finish(&mut t, false);
    assert_eq!((t.hand_size(B), t.life(B)), (3, 17));
}

/// "They sacrifice a creature" even without one.
#[test]
fn the_dalek_emperor() {
    let mut t = duel((&["The Dalek Emperor"], &[]), (&[], &[]));
    t.until(|t| t.game.step() == Step::BeginCombat && t.options().contains(&Choice::Yes));
    t.yes();
    finish(&mut t, true);
    assert!(!t.lives("Dalek"));
}

/// The choice is about the player with the most life, and the token about the
/// card.
#[test]
fn the_master_gallifreys_end() {
    let mut t = duel((&["The Master, Gallifrey's End", "Memnite"], &["Shock"]), (&[], &[]));
    let memnite = t.target("Memnite");
    t.cast(A, "Shock", &[memnite]);
    t.resolve_all();
    t.yes();
    t.no();
    finish(&mut t, true);
    assert!(t.lives("Memnite") && t.life(B) == 20);
}

/// The tokens attack, and are gone at the end of the turn.
#[test]
fn dalkovan_encampment() {
    let mut t = duel((&["Grizzly Bears"], &["Dalkovan Encampment"]), (&[], &[]));
    cast_from_anywhere(&mut t, "Dalkovan Encampment");
    t.activate(A, "Dalkovan Encampment", &[]);
    finish(&mut t, true);
    t.go_to_attackers();
    t.attack(&["Grizzly Bears"]);
    finish(&mut t, true);
    assert_eq!(t.all_on_field("Warrior").len(), 2);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.all_on_field("Warrior").len(), 0);
    assert_eq!(t.life(B), 16);
}

/// It costs less for what is sacrificed, and each counter asks once more.
#[test]
fn rottenmouth_viper() {
    let mut t = duel((&["Memnite", "Ornithopter"], &["Rottenmouth Viper"]), (&[], &["Shock"]));
    t.cast(A, "Rottenmouth Viper", &[]);
    finish(&mut t, false);
    assert_eq!(counters(&t, "Rottenmouth Viper", "blight"), 1);
    assert_eq!((t.life(B), t.hand_size(B)), (16, 1));
}

/// Everything on the stack is safe, and all damage is dealt.
#[test]
fn spider_punk() {
    let mut t = duel(
        (&["Spider-Punk", "Prodigal Sorcerer"], &[]),
        (&[], &["Stifle", "Counterspell", "Shock"]),
    );
    t.activate(A, "Prodigal Sorcerer", &[Target::Player(B)]);
    t.pass();
    let ability = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Stifle", &[ability]);
    finish(&mut t, true);
    assert_eq!(t.life(B), 19);
}

/// Only blue and black spells don't work.
#[test]
fn autumns_veil() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Autumn's Veil", "Craw Wurm"]),
        (&[], &["Counterspell", "Murder", "Shock"]),
    );
    t.cast_and_resolve(A, "Autumn's Veil", &[]);
    t.cast(A, "Craw Wurm", &[]);
    let wurm = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Counterspell", &[wurm]);
    finish(&mut t, true);
    assert!(t.lives("Craw Wurm"));
    t.give_priority(B);
    assert!(!t.castable("Murder") && t.castable("Shock"));
}

/// None of the creatures was cast, or nothing was paid for them.
#[test]
fn satoru_the_infiltrator() {
    let mut t = duel(
        (&["Satoru, the Infiltrator"], &["Memnite", "Grizzly Bears"]),
        (&[], &[]),
    );
    let hand = t.hand_size(A);
    t.cast(A, "Memnite", &[]);
    finish(&mut t, true);
    assert_eq!(t.hand_size(A), hand);
    t.cast(A, "Grizzly Bears", &[]);
    finish(&mut t, true);
    assert_eq!(t.hand_size(A), hand - 1);
}

/// As many as it had, of whatever kind.
#[test]
fn yuna_grand_summoner() {
    let mut t = duel(
        (&["Yuna, Grand Summoner"], &["Grizzly Bears", "Murder", "Craw Wurm"]),
        (&[], &[]),
    );
    let yuna = t.on_field("Yuna, Grand Summoner");
    let mana = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == yuna);
    let mana = t.options().iter().find(mana).unwrap().clone();
    t.submit(mana);
    finish(&mut t, true);
    t.cast(A, "Grizzly Bears", &[]);
    finish(&mut t, true);
    assert_eq!(pow(&t, "Grizzly Bears"), 4);
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Murder", &[bears]);
    finish(&mut t, true);
    assert_eq!(t.pt("Yuna, Grand Summoner"), (3, 7));
}

/// Both lose what the other one's card says, and get their own.
#[test]
fn keen_duelist() {
    let mut t = setup_and((&["Keen Duelist"], &[]), (&[], &[]), &["Craw Wurm", "Shock"])
        .on_top(A, &["Craw Wurm"])
        .on_top(B, &["Shock", "Shock"])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.until(|t| t.game.active_player() == A && t.game.step() == Step::Upkeep && !t.game.stack().is_empty());
    finish(&mut t, true);
    assert!(t.holds(B, "Shock"));
    assert_eq!(t.life(A), 19);
}

/// Only the first time each turn, and once for all the lands.
#[test]
fn crawling_sensation() {
    let mut t = setup_and(
        (&["Crawling Sensation"], &["Glimpse the Unthinkable", "Tome Scour"]),
        (&[], &[]),
        &[],
    )
    .on_top(A, &["Forest"; 16])
    .start();
    t.cast(A, "Tome Scour", &[Target::Player(A)]);
    finish(&mut t, true);
    assert_eq!(t.all_on_field("Insect").len(), 1);
    t.cast(A, "Glimpse the Unthinkable", &[Target::Player(A)]);
    finish(&mut t, true);
    assert_eq!(t.all_on_field("Insect").len(), 1);
}

/// The abilities of a Goblin on top of the library.
#[test]
fn conspicuous_snoop() {
    let mut t = setup_and(
        (&["Conspicuous Snoop"], &[]),
        (&[], &[]),
        &["Goblin Fireslinger", "Prodigal Sorcerer"],
    )
    .on_top(A, &["Goblin Fireslinger"])
    .start();
    t.activate(A, "Conspicuous Snoop", &[Target::Player(B)]);
    finish(&mut t, true);
    assert_eq!(t.life(B), 19);
}

/// The same cards are found in the graveyard, whether they want to or not.
#[test]
fn extirpate() {
    let mut t = setup_and((&[], &["Extirpate"]), (&[], &["Shock"]), &["Shock"]);
    t.seat(B).graveyard = vec!["Shock".into(), "Shock".into()];
    let mut t = t.start();
    let shock = dead(&t, B, "Shock");
    t.cast(A, "Extirpate", &[shock]);
    t.resolve_all();
    while !t.has_priority() {
        match t.options().contains(&Choice::Done) {
            true => t.submit(Choice::Done),
            false => t.whatever(),
        }
    }
    assert!(!t.in_graveyard(B, "Shock") && t.holds(B, "Shock"));
}
