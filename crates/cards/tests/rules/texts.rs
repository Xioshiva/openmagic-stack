//! Real cards that change the text of others: a word becomes another one, or
//! two creatures exchange their text boxes (rule 612).

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn word(t: &mut Table, w: &str) {
    t.submit(Choice::Word(w.into()));
}
fn color(t: &mut Table, c: Color) {
    t.submit(Choice::Color(c));
}
/// Whether this player could aim the spell at it.
fn can_aim(t: &Table, p: PlayerId, spell: &str, at: &str) -> bool {
    let mut then = t.game.clone();
    while then.decision().unwrap().player != p {
        then.submit(&Choice::Pass).unwrap();
    }
    if then.submit(&Choice::Cast(t.in_hand(p, spell))).is_err() {
        return false;
    }
    let to = Choice::Target(t.target(at));
    then.decision().is_some_and(|d| d.options.contains(&to))
}
fn land_of(t: &Table, p: PlayerId, name: &str) -> Target {
    let mut all = t.all_on_field(name).into_iter();
    Target::Object(all.find(|id| t.game.controller(*id) == Some(p)).expect(name))
}

#[test]
fn a_colour_word_becomes_another_one() {
    let mut t = duel(
        (&["White Knight"], &["Sleight of Mind"]),
        (&[], &["Terror", "Lightning Bolt"]),
    );
    assert!(can_aim(&t, B, "Lightning Bolt", "White Knight"));
    assert!(!can_aim(&t, B, "Terror", "White Knight"));
    let knight = t.target("White Knight");
    t.cast(A, "Sleight of Mind", &[knight]);
    t.resolve();
    // The words that are there come first. Only colours can be chosen.
    assert_eq!(t.options()[0], Choice::Color(Color::B));
    assert_eq!(t.options().len(), 5);
    color(&mut t, Color::B);
    assert_eq!(t.options().len(), 4, "another word");
    color(&mut t, Color::R);
    assert!(can_aim(&t, B, "Terror", "White Knight"));
    assert!(!can_aim(&t, B, "Lightning Bolt", "White Knight"));
    // Its own colour is no word.
    assert!(t.now("White Knight").colors.contains(&Color::W));
}

#[test]
fn a_basic_land_with_another_type() {
    let mut t = duel((&[], &["Magical Hack"]), (&["Goblin King", "Goblin Piker"], &[]));
    let forest = land_of(&t, A, "Forest");
    t.cast(A, "Magical Hack", &[forest]);
    t.resolve();
    word(&mut t, "Forest");
    word(&mut t, "Island");
    let land = t.game.characteristics(forest.object().unwrap()).unwrap();
    assert_eq!(land.name, "Forest");
    assert!(land.subtypes.contains("Island") && !land.subtypes.contains("Forest"));
    assert_eq!(land.abilities.len(), 1);
}

#[test]
fn another_creature_type_in_all_of_a_text() {
    let names = ["Goblin King", "Goblin Piker", "Llanowar Elves"];
    let mut t = duel((&names, &["Artificial Evolution"]), (&[], &[]));
    assert_eq!((t.pt("Goblin Piker"), t.pt("Llanowar Elves")), ((3, 2), (1, 1)));
    let king = t.target("Goblin King");
    t.cast(A, "Artificial Evolution", &[king]);
    t.resolve();
    word(&mut t, "Goblin");
    assert!(!t.options().contains(&Choice::Word("Wall".into())));
    word(&mut t, "Elf");
    assert_eq!((t.pt("Goblin Piker"), t.pt("Llanowar Elves")), ((2, 1), (2, 2)));
    let king = t.now("Goblin King");
    assert!(king.subtypes.contains("Elf") && !king.subtypes.contains("Goblin"));
}

#[test]
fn tokens_of_another_type_have_another_name() {
    let mut t = duel(
        (&[], &["Dragon Fodder", "Artificial Evolution", "Twincast"]),
        (&[], &[]),
    );
    t.cast(A, "Dragon Fodder", &[]);
    let fodder = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Artificial Evolution", &[fodder]);
    t.resolve();
    assert_eq!(t.options()[0], Choice::Word("Goblin".into()));
    word(&mut t, "Goblin");
    word(&mut t, "Elf");
    // A copy has the text that is printed on the card.
    t.cast(A, "Twincast", &[fodder]);
    t.resolve();
    t.resolve();
    assert_eq!((t.all_on_field("Goblin").len(), t.all_on_field("Elf").len()), (2, 0));
    t.resolve();
    assert_eq!((t.all_on_field("Goblin").len(), t.all_on_field("Elf").len()), (2, 2));
    let elf = t.game.characteristics(t.all_on_field("Elf")[0]).unwrap();
    assert!(elf.subtypes.contains("Elf") && !elf.subtypes.contains("Goblin"));
}

#[test]
fn tokens_of_another_colour() {
    let mut t = duel((&[], &["Dragon Fodder", "Sleight of Mind"]), (&[], &[]));
    t.cast(A, "Dragon Fodder", &[]);
    let fodder = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Sleight of Mind", &[fodder]);
    t.resolve();
    color(&mut t, Color::R);
    color(&mut t, Color::U);
    t.resolve();
    let goblin = t.all_on_field("Goblin")[0];
    let colors = &t.game.characteristics(goblin).unwrap().colors;
    assert_eq!(colors.iter().collect::<Vec<_>>(), [&Color::U]);
}

#[test]
fn a_target_that_the_new_text_does_not_allow() {
    let mut t = duel((&["Savannah Lions"], &["Crystal Spray"]), (&[], &["Doom Blade"]));
    let lions = t.target("Savannah Lions");
    t.give_priority(B);
    t.cast(B, "Doom Blade", &[lions]);
    let blade = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Crystal Spray", &[blade]);
    t.resolve();
    color(&mut t, Color::B);
    color(&mut t, Color::W);
    t.resolve();
    assert!(t.lives("Savannah Lions"));
    assert!(t.in_graveyard(B, "Doom Blade"));
}

#[test]
fn a_new_text_until_the_turn_ends() {
    let mut t = duel((&["Goblin King", "Goblin Piker"], &["Crystal Spray"]), (&[], &[]));
    let king = t.target("Goblin King");
    t.cast(A, "Crystal Spray", &[king]);
    t.resolve();
    // Colour words and land types.
    assert_eq!(t.options().len(), 10);
    assert_eq!(t.options()[0], Choice::Word("Mountain".into()));
    word(&mut t, "Mountain");
    assert_eq!(t.options().len(), 4, "another word of the same kind");
    word(&mut t, "Swamp");
    let walks = |t: &Table, land: &str| {
        let all = format!("{:?}", t.now("Goblin Piker").keywords);
        all.contains(land)
    };
    assert!(walks(&t, "Swamp") && !walks(&t, "Mountain"));
    t.go_to_turn(2, Step::Upkeep);
    assert!(walks(&t, "Mountain") && !walks(&t, "Swamp"));
}

#[test]
fn what_something_else_gave_is_not_its_text() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Black Ward", "Sleight of Mind", "Glamerdye"]),
        (&[], &["Terror", "Lightning Bolt"]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Black Ward", &[bears]);
    t.resolve();
    t.cast(A, "Sleight of Mind", &[bears]);
    t.resolve();
    color(&mut t, Color::B);
    color(&mut t, Color::R);
    assert!(!can_aim(&t, B, "Terror", "Grizzly Bears"));
    let ward = t.target("Black Ward");
    t.cast(A, "Glamerdye", &[ward]);
    t.resolve();
    color(&mut t, Color::B);
    color(&mut t, Color::R);
    assert!(can_aim(&t, B, "Terror", "Grizzly Bears"));
    assert!(!can_aim(&t, B, "Lightning Bolt", "Grizzly Bears"));
}

#[test]
fn an_aura_that_enchants_other_lands() {
    let mut t = duel(
        (&["Hill Giant"], &["Chained to the Rocks", "Magical Hack"]),
        (&["Serra Angel"], &[]),
    );
    let (mountain, angel) = (land_of(&t, A, "Mountain"), t.target("Serra Angel"));
    t.cast(A, "Chained to the Rocks", &[mountain]);
    t.resolve();
    if !t.has_priority() {
        t.submit(Choice::Target(angel));
    }
    t.resolve();
    assert!(t.in_exile("Serra Angel"));
    let chained = t.target("Chained to the Rocks");
    t.cast(A, "Magical Hack", &[chained]);
    t.resolve();
    word(&mut t, "Mountain");
    word(&mut t, "Plains");
    assert!(t.in_graveyard(A, "Chained to the Rocks"));
    assert!(t.lives("Serra Angel"));
}

#[test]
fn every_creature_type_word_becomes_vampire() {
    let mut t = duel(
        (&["Vampire Nighthawk"], &["New Blood"]),
        (&["Goblin King", "Goblin Piker"], &[]),
    );
    let king = t.target("Goblin King");
    t.cast(A, "New Blood", &[king]);
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve();
    assert!(!t.options().contains(&Choice::Word("Vampire".into())));
    word(&mut t, "Goblin");
    assert_eq!(t.now("Goblin King").controller, A);
    assert!(t.now("Goblin King").subtypes.contains("Vampire"));
    assert_eq!((t.pt("Vampire Nighthawk"), t.pt("Goblin Piker")), ((3, 4), (2, 1)));
}

#[test]
fn a_white_enchantment_with_upkeep() {
    let mut t = duel((&["Balduvian Shaman", "Crusade", "Black Knight"], &[]), (&[], &[]));
    assert_eq!(t.pt("Black Knight"), (2, 2));
    let crusade = t.target("Crusade");
    t.activate(A, "Balduvian Shaman", &[crusade]);
    t.resolve();
    color(&mut t, Color::W);
    color(&mut t, Color::B);
    assert_eq!(t.pt("Black Knight"), (3, 3));
    let has = |k: &Keyword| k.name() == "cumulative_upkeep";
    assert!(t.now("Crusade").keywords.iter().any(has));
}

#[test]
fn two_creatures_exchange_their_text_boxes() {
    let names = ["Serra Angel", "Grizzly Bears"];
    let mut t = duel((&names, &["Exchange of Words"]), (&[], &["Disenchant"]));
    t.cast(A, "Exchange of Words", &[]);
    t.resolve();
    for name in names {
        let one = t.target(name);
        t.submit(Choice::Target(one));
    }
    t.resolve();
    assert!(t.now("Serra Angel").keywords.is_empty());
    assert_eq!(t.now("Grizzly Bears").keywords, [Keyword::Flying, Keyword::Vigilance]);
    assert_eq!((t.pt("Serra Angel"), t.pt("Grizzly Bears")), ((4, 4), (2, 2)));
    let words = t.target("Exchange of Words");
    t.give_priority(B);
    t.cast(B, "Disenchant", &[words]);
    t.resolve();
    assert!(t.now("Grizzly Bears").keywords.is_empty());
    assert_eq!(t.now("Serra Angel").keywords, [Keyword::Flying, Keyword::Vigilance]);
}

#[test]
fn it_enters_with_the_text_of_another_creature() {
    let mut t = duel((&[], &["Deadpool, Trading Card"]), (&["Wall of Omens"], &[]));
    t.cast(A, "Deadpool, Trading Card", &[]);
    t.resolve();
    t.yes();
    if !t.has_priority() {
        choose(&mut t, "Wall of Omens");
    }
    // Entering, it has the other text already.
    let cards = t.hand_size(A);
    t.resolve();
    assert_eq!(t.hand_size(A), cards + 1);
    assert_eq!(t.now("Deadpool, Trading Card").keywords, [Keyword::Defender]);
    assert!(t.now("Wall of Omens").keywords.is_empty());
    let life = (t.life(A), t.life(B));
    t.go_to_turn(2, Step::Upkeep);
    t.resolve();
    assert_eq!((t.life(A), t.life(B)), (life.0, life.1 - 3));
}
