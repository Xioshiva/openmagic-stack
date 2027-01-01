//! Rule 612: words of a text that became others, and exchanged text boxes.

use crate::by_hand_more::*;
use crate::hand_written::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

const ME: Target = Target::Player(A);
const YOU: Target = Target::Player(B);

fn word(w: &str) -> Choice {
    Choice::Word(w.into())
}

/// A casts one of the spells that change words, for this and with these two.
fn change(t: &mut Table, tool: &str, what: Target, from: Choice, to: Choice) {
    t.cast(A, tool, &[what]);
    t.resolve();
    t.submit(from);
    t.submit(to);
}

fn hack(t: &mut Table, what: Target, from: &str, to: &str) {
    change(t, "Magical Hack", what, word(from), word(to));
}

fn sleight(t: &mut Table, what: Target, from: Color, to: Color) {
    change(t, "Sleight of Mind", what, Choice::Color(from), Choice::Color(to));
}

fn evolve(t: &mut Table, what: Target, from: &str, to: &str) {
    change(t, "Artificial Evolution", what, word(from), word(to));
}

/// Whether B's creature can block what attacks.
fn can_block(t: &mut Table, attacker: &str) -> bool {
    t.go_to_attackers();
    t.attack(&[attacker]);
    t.go_to_blockers();
    let can = t.game.decision().is_some() && t.options().iter().any(|c| matches!(c, Choice::Block { .. }));
    can
}

fn taps_for(t: &Table, name: &str) -> Vec<String> {
    let id = t.on_field(name);
    let taps = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == id);
    t.options().iter().filter(taps).map(|c| t.game.describe(c)).collect()
}

/// "Swampwalk" becomes "forestwalk" (rules 612.2, 702.14).
#[test]
fn another_landwalk() {
    for (land, other, blocked) in [
        ("Swamp", "Plains", true),
        ("Forest", "Plains", false),
        ("Plains", "Swamp", true),
    ] {
        let s = setup_and(
            (&["Bog Wraith"], &["Magical Hack"]),
            (&["Hill Giant"], &[]),
            &["Plains", "Forest"],
        );
        let mut t = s.field(B, &["Hill Giant", land]).start();
        let _ = other;
        let wraith = t.target("Bog Wraith");
        hack(&mut t, wraith, "Swamp", "Forest");
        assert_eq!(can_block(&mut t, "Bog Wraith"), blocked, "{land}");
    }
}

/// The type line of a basic land, and with it its mana ability (rule 305.6).
/// Its name stays.
#[test]
fn another_basic_land() {
    let lands = ["Swamp", "Island"];
    let mut t = setup((&[], &["Magical Hack"]), (&[], &[]))
        .field(A, &lands)
        .field(B, &[])
        .start();
    let swamp = t.target("Swamp");
    assert!(taps_for(&t, "Swamp").concat().contains("{B}"));
    hack(&mut t, swamp, "Swamp", "Forest");
    let c = t.now("Swamp");
    let taps = taps_for(&t, "Swamp").concat();
    assert!(taps.contains("{G}") && !taps.contains("{B}"), "{taps}");
    assert!(c.subtypes.contains("Forest") && !c.subtypes.contains("Swamp"));
    assert!(c.supertypes.contains(&Supertype::Basic));
}

/// The text of a spell on the stack, and a copy of it that has the old words
/// (rule 707.2).
#[test]
fn a_spell_and_its_copy() {
    let mut t = setup(
        (&[], &["Boil", "Magical Hack", "Twincast"]),
        (&["Mountain", "Island"], &[]),
    )
    .start();
    t.cast(A, "Boil", &[]);
    let boil = Target::Object(t.game.stack()[0].id);
    hack(&mut t, boil, "Island", "Mountain");
    t.cast(A, "Twincast", &[boil]);
    t.resolve();
    let count = |t: &Table, name: &str| t.all_on_field(name).len();
    t.resolve();
    assert_eq!((count(&t, "Island"), count(&t, "Mountain") > 0), (0, true));
    t.resolve();
    assert_eq!(count(&t, "Mountain"), 0);
}

/// "Protection from black" becomes "protection from red", and the red spell
/// has no legal target any more (rule 608.2b). The knight is still white.
#[test]
fn another_protection() {
    let mut t = duel(
        (&["White Knight"], &["Lightning Bolt", "Sleight of Mind", "Terror"]),
        (&[], &[]),
    );
    let knight = t.target("White Knight");
    t.cast(A, "Lightning Bolt", &[knight]);
    sleight(&mut t, knight, Color::B, Color::R);
    t.resolve_all();
    assert!(t.lives("White Knight"));
    assert_eq!(t.now("White Knight").colors, [Color::W].into());
    t.cast_and_resolve(A, "Terror", &[knight]);
    assert!(!t.lives("White Knight"));
}

/// Each later change sees the words of the one before (rule 613.7).
#[test]
fn one_change_after_the_other() {
    let mut t = duel(
        (
            &["White Knight"],
            &["Sleight of Mind", "Sleight of Mind", "Sleight of Mind"],
        ),
        (&[], &[]),
    );
    let knight = t.target("White Knight");
    let protected = |t: &Table| format!("{:?}", t.now("White Knight").keywords);
    sleight(&mut t, knight, Color::B, Color::R);
    sleight(&mut t, knight, Color::B, Color::G);
    assert!(protected(&t).contains("Color(R)"));
    sleight(&mut t, knight, Color::R, Color::U);
    assert!(protected(&t).contains("Color(U)"));
}

/// "White creatures get +1/+1" in an enchantment, not its own colour.
#[test]
fn another_crusade() {
    let mut t = duel(
        (&["Crusade", "White Knight", "Bog Wraith"], &["Sleight of Mind"]),
        (&[], &[]),
    );
    assert_eq!((t.pt("White Knight"), t.pt("Bog Wraith")), ((3, 3), (3, 3)));
    let crusade = t.target("Crusade");
    sleight(&mut t, crusade, Color::W, Color::B);
    assert_eq!((t.pt("White Knight"), t.pt("Bog Wraith")), ((2, 2), (4, 4)));
    assert_eq!(t.now("Crusade").colors, [Color::W].into());
}

/// "Nonblack" becomes "nongreen", and the target of the Terror is illegal.
#[test]
fn a_target_that_became_illegal() {
    let mut t = duel(
        (&[], &["Terror", "Sleight of Mind"]),
        (&["Grizzly Bears", "Bog Wraith"], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Terror", &[bears]);
    let terror = Target::Object(t.game.stack()[0].id);
    sleight(&mut t, terror, Color::B, Color::G);
    t.resolve_all();
    assert!(t.lives("Grizzly Bears"));
}

/// Rule 707.2: text-changing effects are not copied. What a copy effect gave
/// can be changed, though.
#[test]
fn a_clone_has_the_old_words() {
    let mut t = duel(
        (&["Bog Wraith"], &["Magical Hack", "Magical Hack", "Clone"]),
        (&[], &[]),
    );
    let wraith = t.target("Bog Wraith");
    hack(&mut t, wraith, "Swamp", "Forest");
    t.cast(A, "Clone", &[]);
    t.resolve();
    answer_with(&mut t, "Bog Wraith");
    let all = t.all_on_field("Bog Wraith");
    let walks = |t: &Table, id: ObjectId| format!("{:?}", t.game.characteristics(id).unwrap().keywords);
    let clone = *all.iter().find(|o| Target::Object(**o) != wraith).unwrap();
    assert!(walks(&t, clone).contains("Swamp"));
    hack(&mut t, Target::Object(clone), "Swamp", "Plains");
    assert!(walks(&t, clone).contains("Plains"));
}

fn answer_with(t: &mut Table, text: &str) {
    while !t.has_priority() {
        let c = match says(t, text) {
            true => return pick_all(t, text),
            false => t.options()[0].clone(),
        };
        t.submit(c);
    }
}

fn pick_all(t: &mut Table, text: &str) {
    pick(t, text);
    while !t.has_priority() {
        t.whatever();
    }
}

/// A permanent spell that was changed becomes a permanent with the new words
/// (rule 400.7a).
#[test]
fn a_permanent_spell() {
    let mut t = duel((&[], &["Bog Wraith", "Magical Hack"]), (&[], &[]));
    t.cast(A, "Bog Wraith", &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    hack(&mut t, spell, "Swamp", "Forest");
    t.resolve_all();
    let text = format!("{:?}", t.now("Bog Wraith").keywords);
    assert!(text.contains("Forest") && !text.contains("Swamp"), "{text}");
}

/// Rule 612.2a: the types of the tokens are their names as well.
#[test]
fn other_tokens() {
    let mut t = duel(
        (&[], &["Dragon Fodder", "Artificial Evolution", "Sleight of Mind"]),
        (&[], &[]),
    );
    t.cast(A, "Dragon Fodder", &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    evolve(&mut t, spell, "Goblin", "Elf");
    sleight(&mut t, spell, Color::R, Color::G);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Elf"), 2);
    let c = t.game.characteristics(t.all_on_field("Elf")[0]).unwrap();
    assert_eq!(
        (c.colors.clone(), c.subtypes.contains("Goblin")),
        ([Color::G].into(), false)
    );
}

/// Rule 612.2: a name that the text gives to the token is no creature type.
#[test]
#[ignore = "engine: a word in the name of the token is changed too"]
fn a_token_with_a_name() {
    let mut t = duel((&["Sliversmith"], &["Artificial Evolution", "Forest"]), (&[], &[]));
    let smith = t.target("Sliversmith");
    evolve(&mut t, smith, "Sliver", "Elf");
    t.activate(A, "Sliversmith", &[]);
    finish(&mut t, true);
    assert!(!t.lives("Metallic Elf"));
    let c = t.now("Metallic Sliver");
    assert!(c.subtypes.contains("Elf") && !c.subtypes.contains("Sliver"));
}

/// Rule 612.3: abilities that something gave it are not in its text. In the
/// text of what gives them, the words can be changed.
#[test]
fn what_others_gave() {
    let field = ["Zombie Master", "Walking Corpse"];
    let mut t = duel(
        (&field, &["Magical Hack", "Magical Hack", "Artificial Evolution"]),
        (&[], &[]),
    );
    let walks = |t: &Table| format!("{:?}", t.now("Walking Corpse").keywords);
    let (master, corpse) = (t.target("Zombie Master"), t.target("Walking Corpse"));
    hack(&mut t, corpse, "Swamp", "Forest");
    assert!(walks(&t).contains("Swamp") && !walks(&t).contains("Forest"));
    hack(&mut t, master, "Swamp", "Plains");
    assert!(walks(&t).contains("Plains") && !walks(&t).contains("Swamp"));
    evolve(&mut t, master, "Zombie", "Elf");
    assert!(!walks(&t).contains("Plains"));
    assert!(t.now("Zombie Master").subtypes.contains("Elf"));
}

/// "Enchant Forest" becomes "enchant Island": it is attached to something
/// that it can't enchant (rule 704.5m).
#[test]
fn another_enchant() {
    let s = setup((&[], &["Utopia Sprawl", "Magical Hack"]), (&[], &[]));
    let mut t = s.field(A, &["Forest", "Island", "Island"]).field(B, &[]).start();
    let forest = t.target("Forest");
    t.cast(A, "Utopia Sprawl", &[forest]);
    finish(&mut t, true);
    let sprawl = t.target("Utopia Sprawl");
    hack(&mut t, sprawl, "Forest", "Island");
    assert!(!t.lives("Utopia Sprawl"));
}

/// What an Aura says about a land (rule 305.7): its words are changed, and the
/// land's own don't matter.
#[test]
fn evil_presence() {
    let s = setup((&[], &["Evil Presence", "Magical Hack", "Magical Hack"]), (&[], &[]));
    let lands = ["Mountain", "Island", "Island", "Swamp"];
    let mut t = s.field(A, &lands).field(B, &[]).start();
    let mountain = t.target("Mountain");
    t.cast_and_resolve(A, "Evil Presence", &[mountain]);
    assert_eq!(t.now("Mountain").subtypes, ["Swamp".to_string()].into());
    hack(&mut t, mountain, "Swamp", "Plains");
    assert_eq!(t.now("Mountain").subtypes, ["Swamp".to_string()].into());
    let aura = t.target("Evil Presence");
    hack(&mut t, aura, "Swamp", "Forest");
    assert_eq!(t.now("Mountain").subtypes, ["Forest".to_string()].into());
    assert!(taps_for(&t, "Mountain").concat().contains("{G}"));
}

/// An ability on the stack is not its source (rule 113.7a): it still is about
/// red.
#[test]
fn an_ability_on_the_stack() {
    let mut t = duel(
        (&["Circle of Protection: Red"], &["Sleight of Mind", "Shock"]),
        (&[], &[]),
    );
    t.cast(A, "Shock", &[ME]);
    t.activate(A, "Circle of Protection: Red", &[]);
    let circle = t.target("Circle of Protection: Red");
    sleight(&mut t, circle, Color::R, Color::B);
    finish(&mut t, true);
    assert_eq!(t.life(A), 20);
}

/// The ability that is activated after the change is about the new colour.
#[test]
fn an_ability_after_the_change() {
    let mut t = duel(
        (&["Circle of Protection: Red"], &["Sleight of Mind", "Shock"]),
        (&[], &[]),
    );
    let circle = t.target("Circle of Protection: Red");
    sleight(&mut t, circle, Color::R, Color::B);
    t.cast(A, "Shock", &[ME]);
    t.activate(A, "Circle of Protection: Red", &[]);
    finish(&mut t, true);
    assert_eq!(t.life(A), 18);
}

/// Mana symbols and the word "fear" are no colour words (rule 612.2).
#[test]
#[ignore = "engine: what the keyword fear stands for is changed"]
fn no_colour_words() {
    let mut t = duel(
        (&["Dross Prowler", "Blood Pet"], &["Sleight of Mind", "Sleight of Mind"]),
        (&["Hill Giant", "Bog Wraith"], &[]),
    );
    let (prowler, pet) = (t.target("Dross Prowler"), t.target("Blood Pet"));
    sleight(&mut t, pet, Color::B, Color::G);
    sleight(&mut t, prowler, Color::B, Color::R);
    let taps = t
        .options()
        .iter()
        .map(|c| t.game.describe(c))
        .collect::<Vec<_>>()
        .concat();
    assert!(taps.contains("Use Blood Pet"), "{taps}");
    t.go_to_attackers();
    t.attack(&["Dross Prowler"]);
    t.go_to_blockers();
    let blocks = offered(&t).concat();
    assert!(
        !blocks.contains("Hill Giant") && blocks.contains("Bog Wraith"),
        "{blocks}"
    );
}

/// The colour that was chosen is not in the text.
#[test]
fn a_chosen_colour() {
    let mut t = duel(
        (&["White Knight"], &["Painter's Servant", "Sleight of Mind"]),
        (&[], &[]),
    );
    t.cast(A, "Painter's Servant", &[]);
    t.resolve();
    t.submit(Choice::Color(Color::B));
    let servant = t.target("Painter's Servant");
    sleight(&mut t, servant, Color::B, Color::G);
    assert!(t.now("White Knight").colors.contains(&Color::B));
}

/// "Three white mana was spent": a colour word, not a mana symbol.
#[test]
#[ignore = "engine: the colour of the mana that was spent isn't changed"]
fn adamant() {
    let mut t = duel((&[], &["Ardenvale Paladin", "Sleight of Mind"]), (&[], &[]));
    t.cast(A, "Ardenvale Paladin", &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    sleight(&mut t, spell, Color::W, Color::G);
    t.resolve_all();
    assert_eq!(counters(&t, "Ardenvale Paladin", "+1/+1"), 0);
}

/// "Multicolored" has no colour word in it.
#[test]
#[ignore = "engine: the five colours that the definition lists are changed"]
fn a_multicoloured_permanent() {
    let field = ["Bant Sureblade", "Merfolk of the Pearl Trident"];
    let mut t = duel((&field, &["Sleight of Mind"]), (&[], &[]));
    let blade = t.target("Bant Sureblade");
    sleight(&mut t, blade, Color::W, Color::U);
    assert_eq!(t.pt("Bant Sureblade"), (2, 1));
}

/// An outlaw is no creature type, but any of five (rule 700.12).
#[test]
#[ignore = "engine: the five types that the definition lists are changed"]
fn outlaws() {
    let field = ["Hellspur Posse Boss", "Raging Goblin", "Llanowar Elves"];
    let mut t = duel((&field, &["Artificial Evolution"]), (&[], &[]));
    let boss = t.target("Hellspur Posse Boss");
    evolve(&mut t, boss, "Assassin", "Elf");
    assert!(!t.now("Llanowar Elves").has(&Keyword::Haste));
}

/// The tokens that come in addition have the new words as well.
#[test]
#[ignore = "engine: the tokens that come in addition keep the old words"]
fn chatterfang() {
    let mut t = duel(
        (
            &["Chatterfang, Squirrel General"],
            &["Artificial Evolution", "Sleight of Mind", "Dragon Fodder"],
        ),
        (&[], &[]),
    );
    let chatterfang = t.target("Chatterfang, Squirrel General");
    evolve(&mut t, chatterfang, "Squirrel", "Elf");
    sleight(&mut t, chatterfang, Color::G, Color::U);
    t.cast_and_resolve(A, "Dragon Fodder", &[]);
    assert_eq!(
        (mine(&t, A, "Goblin"), mine(&t, A, "Elf"), mine(&t, A, "Squirrel")),
        (2, 2, 0)
    );
}

/// Until the end of the turn, and it draws a card.
#[test]
fn crystal_spray() {
    let mut t = duel((&["White Knight"], &["Crystal Spray"]), (&[], &[]));
    let knight = t.target("White Knight");
    change(
        &mut t,
        "Crystal Spray",
        knight,
        Choice::Color(Color::B),
        Choice::Color(Color::R),
    );
    assert_eq!(t.hand_size(A), 1);
    let protected = |t: &Table| format!("{:?}", t.now("White Knight").keywords);
    assert!(protected(&t).contains("Color(R)"));
    t.go_to_turn(2, Step::Upkeep);
    assert!(protected(&t).contains("Color(B)"));
}

/// The enchantment has cumulative upkeep from now on (rule 702.24).
#[test]
fn balduvian_shaman() {
    let mut t = duel(
        (&["Balduvian Shaman", "Circle of Protection: Red", "Crusade"], &[]),
        (&[], &[]),
    );
    let crusade = t.target("Crusade");
    t.activate(A, "Balduvian Shaman", &[crusade]);
    t.resolve();
    t.submit(Choice::Color(Color::W));
    t.submit(Choice::Color(Color::U));
    assert_eq!(t.pt("Balduvian Shaman"), (2, 2));
    t.go_to_turn(2, Step::PrecombatMain);
    t.until(|t| t.game.turn() == 3 && !t.has_priority());
    assert_eq!(counters(&t, "Crusade", "age"), 1);
    t.no();
    assert!(!t.lives("Crusade"));
}

/// What the Lynx gave to the Nishoba stays as it is, and the Lynx itself can
/// be changed (rulings).
#[test]
fn new_blood() {
    for (target, still) in [("Phantom Nishoba", "Rat"), ("Hungry Lynx", "Vampire")] {
        let mut t = duel(
            (&["Child of Night", "Hungry Lynx"], &["New Blood"]),
            (&["Phantom Nishoba"], &[]),
        );
        let what = t.target(target);
        t.cast(A, "New Blood", &[what]);
        while !t.has_priority() {
            t.whatever();
        }
        t.resolve();
        t.submit(word("Rat"));
        assert_eq!(t.game.controller(t.on_field(target)), Some(A));
        let cat = if target == "Hungry Lynx" {
            "Hungry Lynx"
        } else {
            "Phantom Nishoba"
        };
        let text = format!("{:?}", t.now(cat).keywords);
        assert!(text.contains(still), "{text}");
        assert!(t.game.object(t.on_field("Child of Night")).unwrap().tapped);
    }
}

/// A number that counts Swamps (rule 604.3), and lands that a static ability
/// makes into Mountains.
#[test]
fn numbers_and_types() {
    let mut t = setup(
        (&["Korlash, Heir to Blackblade"], &["Magical Hack", "Magical Hack"]),
        (&["Blood Moon", "Mutavault"], &[]),
    )
    .field(A, &["Korlash, Heir to Blackblade", "Swamp", "Island", "Island"])
    .field(B, &["Blood Moon", "Mutavault", "Mountain", "Mountain"])
    .start();
    assert_eq!(t.pt("Korlash, Heir to Blackblade"), (1, 1));
    let korlash = t.target("Korlash, Heir to Blackblade");
    hack(&mut t, korlash, "Swamp", "Island");
    assert_eq!(t.pt("Korlash, Heir to Blackblade"), (2, 2));
    let moon = t.target("Blood Moon");
    hack(&mut t, moon, "Mountain", "Forest");
    let c = t.now("Mutavault");
    assert!(c.subtypes.contains("Forest") && !c.subtypes.contains("Mountain"));
}

/// "Islandhome": a restriction of attacking, and a trigger that looks for lands.
#[test]
fn sea_serpent() {
    let s = setup((&["Sea Serpent"], &["Magical Hack"]), (&[], &[]));
    let mut t = s
        .field(A, &["Sea Serpent", "Island", "Forest"])
        .field(B, &["Forest"])
        .start();
    let serpent = t.target("Sea Serpent");
    hack(&mut t, serpent, "Island", "Forest");
    t.go_to_attackers();
    t.attack(&["Sea Serpent"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 15);
    assert!(t.lives("Sea Serpent"));
}

/// Face down it has no words, but the effect is still there when it is turned
/// face up (rule 708.8).
#[test]
fn face_down() {
    let mut t = duel((&[], &["Riptide Biologist", "Artificial Evolution"]), (&[], &[]));
    t.cast_by(A, "Riptide Biologist", "morph");
    t.resolve_all();
    let all = t.game.battlefield();
    let it = *all
        .iter()
        .find(|id| t.game.object(**id).unwrap().face_down.is_some())
        .unwrap();
    evolve(&mut t, Target::Object(it), "Beast", "Elf");
    let turn = |c: &&Choice| matches!(c, Choice::Special { object, .. } if *object == it);
    let c = t.options().iter().find(turn).unwrap().clone();
    t.submit(c);
    while !t.has_priority() {
        t.whatever();
    }
    let text = format!("{:?}", t.now("Riptide Biologist").keywords);
    assert!(text.contains("Elf") && !text.contains("Beast"), "{text}");
}

// ---- Exchange of Words (rules 612.5, 701.12h) ----

fn exchange(t: &mut Table, a: &str, b: &str) {
    let both = [t.target(a), t.target(b)];
    t.cast(A, "Exchange of Words", &[]);
    t.resolve();
    for it in both {
        t.submit(Choice::Target(it));
    }
    t.resolve_all();
}

/// Keywords and abilities go over, everything else stays, and only for as long
/// as the enchantment is there.
#[test]
fn exchange_of_words() {
    let mut t = duel(
        (&["Serra Angel", "Grizzly Bears"], &["Exchange of Words", "Disenchant"]),
        (&["Prodigal Sorcerer"], &[]),
    );
    exchange(&mut t, "Serra Angel", "Prodigal Sorcerer");
    let c = t.now("Prodigal Sorcerer");
    assert!(c.has(&Keyword::Flying) && c.has(&Keyword::Vigilance) && c.abilities.is_empty());
    assert_eq!((c.power, c.subtypes.contains("Wizard")), (Some(1), true));
    assert!(!t.now("Serra Angel").has(&Keyword::Flying));
    t.activate(A, "Serra Angel", &[YOU]);
    t.resolve_all();
    assert_eq!(t.life(B), 19);
    let words = t.target("Exchange of Words");
    t.cast_and_resolve(A, "Disenchant", &[words]);
    assert!(t.now("Serra Angel").has(&Keyword::Flying));
    assert!(!t.now("Prodigal Sorcerer").has(&Keyword::Flying));
}

/// One of them leaving changes nothing for the other (ruling).
#[test]
fn one_of_them_leaves() {
    let mut t = duel(
        (&["Serra Angel", "Grizzly Bears"], &["Exchange of Words", "Terror"]),
        (&[], &[]),
    );
    exchange(&mut t, "Serra Angel", "Grizzly Bears");
    let angel = t.target("Serra Angel");
    t.cast_and_resolve(A, "Terror", &[angel]);
    assert!(!t.lives("Serra Angel") && t.now("Grizzly Bears").has(&Keyword::Flying));
}

/// Words that were changed before go over, and later changes of one of them
/// leave the other one alone (ruling).
#[test]
fn changed_before_and_after() {
    let mut t = duel(
        (
            &["White Knight", "Grizzly Bears"],
            &["Exchange of Words", "Sleight of Mind", "Sleight of Mind"],
        ),
        (&[], &[]),
    );
    let (knight, bears) = (t.target("White Knight"), t.target("Grizzly Bears"));
    sleight(&mut t, knight, Color::B, Color::R);
    exchange(&mut t, "White Knight", "Grizzly Bears");
    let text = |t: &Table, name: &str| format!("{:?}", t.now(name).keywords);
    assert!(
        text(&t, "Grizzly Bears").contains("Color(R)"),
        "{}",
        text(&t, "Grizzly Bears")
    );
    assert_eq!(text(&t, "White Knight"), "[]");
    sleight(&mut t, knight, Color::R, Color::G);
    assert!(text(&t, "Grizzly Bears").contains("Color(R)"));
    let _ = bears;
}

/// An ability that says how large it is (rules 604.3, 208.2a): without it an
/// asterisk is 0.
#[test]
#[ignore = "card: its toughness is 0 and not 1"]
fn the_goyf_and_the_bears() {
    let mut t = duel(
        (&["Tarmogoyf", "Grizzly Bears"], &["Exchange of Words", "Shock"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Shock", &[YOU]);
    assert_eq!((t.pt("Tarmogoyf"), t.pt("Grizzly Bears")), ((1, 2), (2, 2)));
    exchange(&mut t, "Tarmogoyf", "Grizzly Bears");
    assert_eq!((t.pt("Tarmogoyf"), t.pt("Grizzly Bears")), ((0, 1), (1, 2)));
}

/// What others gave, and counters, stay where they are (rule 612.3).
#[test]
fn given_abilities_stay() {
    let field = ["Goblin King", "Raging Goblin", "Grizzly Bears", "Walking Corpse"];
    let mut t = duel((&field, &["Exchange of Words", "Jump"]), (&[], &[]));
    let goblin = t.target("Raging Goblin");
    t.cast_and_resolve(A, "Jump", &[goblin]);
    exchange(&mut t, "Raging Goblin", "Grizzly Bears");
    let has = |t: &Table, name: &str, k: Keyword| t.now(name).has(&k);
    assert!(has(&t, "Raging Goblin", Keyword::Flying) && !has(&t, "Grizzly Bears", Keyword::Flying));
    assert!(has(&t, "Grizzly Bears", Keyword::Haste) && !has(&t, "Raging Goblin", Keyword::Haste));
    assert!(format!("{:?}", t.now("Raging Goblin").keywords).contains("Mountain"));
}

/// The King's text box: "other Goblins" is then about the other Goblins of the
/// Bears.
#[test]
fn the_king_and_the_bears() {
    let field = ["Goblin King", "Raging Goblin", "Grizzly Bears"];
    let mut t = duel((&field, &["Exchange of Words"]), (&[], &[]));
    exchange(&mut t, "Goblin King", "Grizzly Bears");
    assert_eq!(
        (t.pt("Goblin King"), t.pt("Raging Goblin"), t.pt("Grizzly Bears")),
        ((3, 3), (2, 2), (2, 2))
    );
}

/// A copy has the text that is printed (rule 707.2), and a card that becomes a
/// copy later has the exchanged box all the same, because that comes after
/// layer 1.
#[test]
fn copies_and_the_exchange() {
    let mut t = duel(
        (
            &["Serra Angel", "Grizzly Bears", "Hill Giant"],
            &["Exchange of Words", "Clone", "Cytoshape"],
        ),
        (&[], &[]),
    );
    exchange(&mut t, "Serra Angel", "Grizzly Bears");
    t.cast(A, "Clone", &[]);
    t.resolve();
    choose(&mut t, "Serra Angel");
    let angels = t.all_on_field("Serra Angel");
    let flies = |t: &Table, id: ObjectId| t.game.characteristics(id).unwrap().has(&Keyword::Flying);
    assert_eq!((flies(&t, angels[0]), flies(&t, angels[1])), (false, true));
}

/// The box of the Bears stays with what becomes a copy of something else: text
/// changes come after copies (rule 613.1).
#[test]
fn a_copy_with_another_text_box() {
    let mut t = duel(
        (&["Serra Angel", "Grizzly Bears"], &["Exchange of Words", "Cytoshape"]),
        (&["Goblin Piker", "Raging Goblin"], &[]),
    );
    exchange(&mut t, "Serra Angel", "Grizzly Bears");
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Cytoshape", &[bears]);
    t.resolve();
    pick(&mut t, "Raging Goblin");
    let Target::Object(bears) = bears else { unreachable!() };
    let c = t.game.characteristics(bears).unwrap();
    assert!(c.name == "Raging Goblin" && c.has(&Keyword::Flying) && !c.has(&Keyword::Haste));
}

/// The Dress Down that an ability says how large something is: 1+* without it.
#[test]
#[ignore = "card: its toughness is 0 and not 1"]
fn dress_down() {
    let mut t = duel((&["Tarmogoyf"], &["Dress Down", "Shock"]), (&[], &[]));
    t.cast_and_resolve(A, "Shock", &[YOU]);
    t.cast_and_resolve(A, "Dress Down", &[]);
    assert_eq!(t.pt("Tarmogoyf"), (0, 1));
}

/// Rule 111.4: a token without a name of its own is called like its types.
#[test]
fn volraths_laboratory() {
    let mut t = duel((&[], &["Volrath's Laboratory"]), (&[], &[]));
    t.cast(A, "Volrath's Laboratory", &[]);
    t.resolve();
    t.submit(Choice::Color(Color::G));
    t.submit(word("Elf"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.activate(A, "Volrath's Laboratory", &[]);
    t.resolve_all();
    let c = t.now("Elf");
    assert_eq!((c.power, c.colors.clone()), (Some(2), [Color::G].into()));
}

/// Without two of them nothing happens (ruling).
#[test]
fn only_one_target_left() {
    let mut t = duel(
        (&["Serra Angel", "Grizzly Bears"], &["Exchange of Words", "Terror"]),
        (&[], &[]),
    );
    let (angel, bears) = (t.target("Serra Angel"), t.target("Grizzly Bears"));
    t.cast(A, "Exchange of Words", &[]);
    t.resolve();
    t.submit(Choice::Target(angel));
    t.submit(Choice::Target(bears));
    t.cast(A, "Terror", &[bears]);
    t.resolve_all();
    assert!(t.now("Serra Angel").has(&Keyword::Flying));
}

/// Gone before the ability resolves: no exchange (ruling).
#[test]
fn the_enchantment_is_gone() {
    let mut t = duel(
        (&["Serra Angel", "Grizzly Bears"], &["Exchange of Words", "Disenchant"]),
        (&[], &[]),
    );
    let (angel, bears) = (t.target("Serra Angel"), t.target("Grizzly Bears"));
    t.cast(A, "Exchange of Words", &[]);
    t.resolve();
    t.submit(Choice::Target(angel));
    t.submit(Choice::Target(bears));
    let words = t.target("Exchange of Words");
    t.cast(A, "Disenchant", &[words]);
    t.resolve_all();
    assert!(t.now("Serra Angel").has(&Keyword::Flying) && !t.now("Grizzly Bears").has(&Keyword::Flying));
}

/// Level symbols are in the text box (rule 711.2), and so are the numbers that
/// belong to them.
#[test]
fn a_leveler() {
    let mut t = duel(
        (&["Student of Warfare", "Grizzly Bears"], &["Exchange of Words"]),
        (&[], &[]),
    );
    exchange(&mut t, "Student of Warfare", "Grizzly Bears");
    for _ in 0..2 {
        t.activate(A, "Grizzly Bears", &[]);
        t.resolve_all();
    }
    assert_eq!(t.pt("Grizzly Bears"), (3, 3));
    assert!(t.now("Grizzly Bears").has(&Keyword::FirstStrike));
}

/// "As this enters" is over: the box of the Masticore brings its upkeep.
#[test]
fn deadpool() {
    let mut t = duel((&["Serra Angel"], &["Deadpool, Trading Card"]), (&[], &[]));
    t.cast(A, "Deadpool, Trading Card", &[]);
    t.resolve();
    t.yes();
    let c = t.now("Deadpool, Trading Card");
    assert!(c.has(&Keyword::Flying) && c.abilities.is_empty());
    assert!(!t.now("Serra Angel").has(&Keyword::Flying));
    t.go_to_turn(3, Step::Draw);
    assert_eq!(t.life(A), 17);
}

// ---- In all kinds of abilities ----

/// Chapters of a Saga (rule 714), and a token that is there already keeps its
/// name (rule 612.2).
#[test]
fn history_of_benalia() {
    let mut t = duel(
        (
            &[],
            &["History of Benalia", "Artificial Evolution", "Artificial Evolution"],
        ),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "History of Benalia", &[]);
    t.resolve_all();
    let (saga, knight) = (t.target("History of Benalia"), t.target("Knight"));
    evolve(&mut t, saga, "Knight", "Elf");
    evolve(&mut t, knight, "Knight", "Goblin");
    let c = t.now("Knight");
    assert!(c.subtypes.contains("Goblin") && !c.subtypes.contains("Knight"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.resolve_all();
    assert_eq!((mine(&t, A, "Elf"), mine(&t, A, "Knight")), (1, 1));
    t.go_to_turn(5, Step::PrecombatMain);
    t.resolve_all();
    assert_eq!((t.pt("Elf"), t.pt("Knight")), ((4, 3), (2, 2)));
}

/// What spells cost: "Goblin spells you cast cost {1} less to cast" (rule 601.2f).
#[test]
fn goblin_warchief() {
    for (land, name, castable) in [
        ("Forest", "Elvish Visionary", true),
        ("Mountain", "Goblin Piker", false),
    ] {
        let chief = ["Goblin Warchief", "Island", land];
        let s = setup((&chief, &["Artificial Evolution", name]), (&[], &[]));
        let mut t = s.field(A, &chief).field(B, &[]).start();
        let chief = t.target("Goblin Warchief");
        evolve(&mut t, chief, "Goblin", "Elf");
        assert_eq!(t.castable(name), castable, "{name}");
    }
}

/// A restriction for others, and an amount of damage that is another one.
#[test]
fn light_of_day_and_sulfuric_vapors() {
    let mut t = duel(
        (
            &["Light of Day", "Sulfuric Vapors", "White Knight", "Bog Wraith"],
            &[
                "Sleight of Mind",
                "Sleight of Mind",
                "Shock",
                "Tragic Slip",
                "Psionic Blast",
            ],
        ),
        (&[], &[]),
    );
    let (light, vapors) = (t.target("Light of Day"), t.target("Sulfuric Vapors"));
    sleight(&mut t, light, Color::B, Color::W);
    sleight(&mut t, vapors, Color::R, Color::U);
    t.cast_and_resolve(A, "Shock", &[YOU]);
    assert_eq!(t.life(B), 18);
    t.cast_and_resolve(A, "Psionic Blast", &[YOU]);
    assert_eq!(t.life(B), 13);
    t.go_to_attackers();
    let all = offered(&t).concat();
    assert!(all.contains("Bog Wraith") && !all.contains("White Knight"), "{all}");
}

/// Triggers about a land type, and a number of them.
#[test]
fn lifetap_and_karma() {
    let field = ["Lifetap", "Karma", "Island", "Island"];
    let s = setup((&field, &["Magical Hack", "Magical Hack"]), (&[], &["Shock"]));
    let mut t = s
        .field(A, &field)
        .field(B, &["Mountain", "Mountain", "Forest", "Swamp"])
        .start();
    let (tap, karma) = (t.target("Lifetap"), t.target("Karma"));
    hack(&mut t, tap, "Forest", "Mountain");
    hack(&mut t, karma, "Swamp", "Mountain");
    t.cast_and_resolve(B, "Shock", &[ME]);
    t.resolve_all();
    assert_eq!(t.life(A), 20 - 2 + 1);
    t.go_to_turn(2, Step::Draw);
    assert_eq!(t.life(B), 18);
}

/// Both modes on the same permanent (ruling), one after the other.
#[test]
fn spectral_shift() {
    let mut t = duel((&["Kormus Bell"], &["Spectral Shift"]), (&[], &[]));
    let bell = t.target("Kormus Bell");
    t.submit(Choice::Cast(t.in_hand(A, "Spectral Shift")));
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" => Choice::Target(bell),
            _ if t.options().contains(&Choice::Yes) => Choice::Yes,
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    t.resolve();
    for c in [
        word("Swamp"),
        word("Forest"),
        Choice::Color(Color::B),
        Choice::Color(Color::U),
    ] {
        t.submit(c);
    }
    let forest = t.all_on_field("Forest")[0];
    let c = t.game.characteristics(forest).unwrap();
    assert_eq!((c.power, c.colors.clone()), (Some(1), [Color::U].into()));
    let swamp = t.all_on_field("Swamp")[0];
    assert_eq!(t.game.characteristics(swamp).unwrap().power, None);
}

/// It can't be the same word again, and any of its kind can be the first one,
/// whether it is there or not (rulings).
#[test]
fn which_words() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Crystal Spray", "Artificial Evolution"]),
        (&[], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Crystal Spray", &[bears]);
    t.resolve();
    assert_eq!(t.options().len(), 10);
    t.submit(Choice::Color(Color::G));
    assert_eq!(t.options().len(), 4);
    assert!(!t.options().contains(&Choice::Color(Color::G)));
    t.submit(Choice::Color(Color::W));
    t.cast(A, "Artificial Evolution", &[bears]);
    t.resolve();
    assert_eq!(t.options()[0], word("Bear"), "what is there comes first");
    t.submit(word("Bear"));
    assert!(!t.options().contains(&word("Bear")) && !t.options().contains(&word("Wall")));
    t.submit(word("Elf"));
    assert_eq!(t.now("Grizzly Bears").subtypes, ["Elf".to_string()].into());
}

/// What sees its own death has the new words then, too (rule 603.10a).
#[test]
fn looking_back() {
    let mut t = duel((&["Doomed Traveler"], &["Artificial Evolution", "Shock"]), (&[], &[]));
    let traveler = t.target("Doomed Traveler");
    evolve(&mut t, traveler, "Spirit", "Elf");
    t.cast_and_resolve(A, "Shock", &[traveler]);
    t.resolve_all();
    assert_eq!((mine(&t, A, "Elf"), mine(&t, A, "Spirit")), (1, 0));
}
