//! Sticker cards and cards that come back by themselves, in the cases that their rulings name.

use crate::real::*;
use crate::stickers::{art, object};
use crate::table::*;
use rules_core::*;

type Side<'a> = (&'a [&'a str], &'a [&'a str]);

/// Two players, with these cards in the graveyard of A, and with sheets of stickers.
fn with(a: Side, b: Side, grave: &[&str]) -> Table {
    let mut s = setup_and(a, b, grave);
    s.seat(A).graveyard = grave.iter().map(|n| n.to_string()).collect();
    s.seat(A).stickers = vec![
        "Eldrazi Guacamole Tightrope".into(),
        "Ancestral Hot Dog Minotaur".into(),
    ];
    s.start()
}
/// A card in a graveyard, as a target.
fn buried(t: &Table, p: PlayerId, name: &str) -> Target {
    let named = |id: &&ObjectId| t.game.name(**id) == name;
    Target::Object(*t.game.player(p).graveyard.iter().find(named).expect("it is there"))
}

/// "Whenever you put an art sticker on a creature": a creature is on the battlefield, unlike
/// creature spells and creature cards (rule 109.2).
#[test]
#[ignore = "card: triggers on creature spells and creature cards too"]
fn unlawful_entry() {
    let a: Side = (&["Wicker Picker"], &["Grizzly Bears", "Scampire", "Glitterflitter"]);
    let mut t = with(a, (&[], &[]), &["Unlawful Entry", "Hill Giant"]);
    t.cast(A, "Grizzly Bears", &[]);
    t.yes();
    t.submit(Choice::AutoPay);
    art(&mut t);
    assert_eq!(t.game.stack().len(), 1, "a creature spell");
    t.resolve_all();

    t.cast(A, "Scampire", &[]);
    t.no();
    t.submit(Choice::AutoPay);
    t.resolve();
    t.resolve();
    art(&mut t);
    if t.asked() != "priority" {
        object(&mut t, "Hill Giant");
    }
    assert!(t.game.stack().is_empty(), "a creature card");

    t.cast(A, "Glitterflitter", &[]);
    t.no();
    t.submit(Choice::AutoPay);
    t.resolve();
    t.resolve();
    art(&mut t);
    object(&mut t, "Grizzly Bears");
    t.resolve();
    t.yes();
    assert!(t.holds(A, "Unlawful Entry"));
}

/// The sticker comes with the cost, so what triggers on it resolves before the spell does.
#[test]
fn treasures_before_the_spell() {
    let a: Side = (&["Wicker Picker", "Goblin Airbrusher"], &["Grizzly Bears"]);
    let mut t = with(a, (&[], &[]), &[]);
    t.cast(A, "Grizzly Bears", &[]);
    t.yes();
    t.submit(Choice::AutoPay);
    art(&mut t);
    t.resolve();
    assert_eq!(t.all_on_field("Treasure").len(), 2);
    assert!(!t.lives("Grizzly Bears"));
    t.resolve();
    assert!(t.lives("Grizzly Bears"));
}

/// Two stickers are placed one after the other, so there are two triggers.
#[test]
fn two_stickers_two_treasures_each() {
    let a: Side = (
        &["Goblin Airbrusher", "Wee Champion"],
        &["Roxi, Publicist to the Stars"],
    );
    let mut t = with(a, (&[], &[]), &[]);
    t.cast(A, "Roxi, Publicist to the Stars", &[]);
    t.resolve();
    t.resolve();
    for _ in 0..2 {
        art(&mut t);
        object(&mut t, "Wee Champion");
    }
    t.resolve_all();
    assert_eq!(t.all_on_field("Treasure").len(), 4);
    assert_eq!(t.pt("Wee Champion"), (2, 3));
    assert_eq!(t.pt("Roxi, Publicist to the Stars").0, 1, "one permanent, two stickers");
}

/// "If the Aura can't become attached to the creature, it is put into the graveyard", and the
/// creature stays.
#[test]
fn last_voyage_with_a_knight() {
    let voyage = "Last Voyage of the _____";
    for grave in [&["White Knight"][..], &[]] {
        let mut t = with((&["Hill Giant"], &[voyage]), (&[], &[]), grave);
        t.cast(A, voyage, &[]);
        t.resolve();
        t.resolve();
        t.submit(Choice::Done);
        t.resolve_all();
        assert!(t.in_graveyard(A, voyage), "{grave:?}");
        assert!(t.lives("Hill Giant"));
        assert_eq!(t.lives("White Knight"), !grave.is_empty());
    }
}

/// "If The Master of Keys is no longer on the battlefield, you'll still mill twice X cards."
#[test]
fn the_master_of_keys() {
    let keys = "The Master of Keys";
    let a: Side = (&[], &[keys]);
    let grave = ["Pacifism", "Urza's Saga", "Hill Giant", "Opt", "Opt"];
    let mut t = with(a, (&["Hill Giant"], &["Murder"]), &grave);
    t.give_priority(A);
    let id = t.in_hand(A, keys);
    t.submit(Choice::Cast(id));
    t.submit(Choice::Number(1));
    t.submit(Choice::AutoPay);
    t.resolve();
    assert_eq!(t.pt(keys), (3, 3));
    // A land can't be cast, whatever its other types are.
    assert!(!t.castable("Urza's Saga"));
    let (master, library) = (t.target(keys), t.game.player(A).library.len());
    t.cast(B, "Murder", &[master]);
    t.resolve_all();
    assert_eq!(t.game.player(A).library.len(), library - 2);
    // Nothing gives escape any more.
    t.give_priority(A);
    assert!(!t.castable("Pacifism"));
}

/// "The escape cost is equal to the card's mana cost plus exile three other cards."
#[test]
fn escape_from_the_master() {
    let grave = ["Pacifism", "Urza's Saga", "Hill Giant", "Opt"];
    let mut t = with((&["The Master of Keys"], &[]), (&["Hill Giant"], &[]), &grave);
    t.give_priority(A);
    assert!(t.castable("Pacifism"));
    assert!(!t.castable("Urza's Saga"));
    let giant = t.target("Hill Giant");
    t.cast_by_at(A, "Pacifism", "escape", &[giant]);
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Pacifism"));
    assert!(t.game.player(A).graveyard.is_empty());
}

/// "You may exile this card from your graveyard. When you do, …": not if it is gone.
#[test]
fn ugins_binding() {
    let (binding, devastator) = ("Ugin's Binding", "Eldrazi Devastator");
    for in_time in [true, false] {
        let mut t = with((&[], &[devastator]), (&["Hill Giant"], &["Cremate"]), &[binding]);
        t.cast(A, devastator, &[]);
        if in_time {
            let card = buried(&t, A, binding);
            t.cast(B, "Cremate", &[card]);
            t.resolve();
        }
        t.resolve();
        if t.asked() == "may" {
            t.yes();
        }
        assert_eq!(t.game.stack().len(), 1 + usize::from(!in_time));
        t.resolve_all();
        assert_eq!(t.lives("Hill Giant"), in_time);
        assert!(t.lives(devastator));
    }
}

/// A card with madness is discarded into exile, and it is still the card that was discarded
/// (rules 702.35a, 701.9c).
#[test]
fn vohar_discards_a_temper() {
    let vohar = "Vohar, Vodalian Desecrator";
    for (card, lost) in [("Fiery Temper", 1), ("Opt", 1), ("Grizzly Bears", 0)] {
        let mut t = with((&[vohar], &[card, "Hill Giant"]), (&[], &[]), &[]);
        t.go_to_turn(3, Step::PrecombatMain);
        t.activate(A, vohar, &[]);
        t.resolve();
        assert_eq!(t.asked(), "discard");
        object(&mut t, card);
        assert_eq!((t.life(A), t.life(B)), (20 + lost, 20 - lost), "{card}");
    }
}

/// "You'll need to already have five other cards in your graveyard to satisfy the condition"
/// if you discard a card with madness.
#[test]
fn jace_and_madness() {
    let jace = "Jace, Vryn's Prodigy";
    for (card, turned) in [("Fiery Temper", false), ("Hill Giant", true)] {
        let mut t = with((&[jace], &[card]), (&[], &[]), &["Opt"; 4]);
        t.go_to_turn(3, Step::PrecombatMain);
        t.activate(A, jace, &[]);
        t.resolve();
        object(&mut t, card);
        t.whatever();
        assert_eq!(t.lives("Jace, Telepath Unbound"), turned, "{card}");
        assert_eq!(t.lives(jace), !turned);
    }
}

/// An ability that exiles Jace doesn't find the card that Jace became (rule 400.7), and a
/// borrowed Jace returns "under his owner's control".
#[test]
fn jace_leaves() {
    let (jace, telepath) = ("Jace, Vryn's Prodigy", "Jace, Telepath Unbound");
    let mut t = with((&[jace], &["Opt"]), (&[], &["Lightning Bolt"]), &["Opt"; 5]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.activate(A, jace, &[]);
    let him = t.target(jace);
    t.cast(B, "Lightning Bolt", &[him]);
    t.resolve_all();
    t.whatever();
    assert!(!t.lives(telepath));
    assert!(t.in_graveyard(A, jace));

    let mut t = with((&[], &["Act of Treason", "Opt"]), (&[jace], &[]), &["Opt"; 5]);
    let him = t.target(jace);
    t.cast_and_resolve(A, "Act of Treason", &[him]);
    t.activate(A, jace, &[]);
    t.resolve();
    t.whatever();
    assert_eq!(t.now(telepath).controller, B);
}

/// "You gain 2 life, and you return this card at the beginning of the next end step", and only
/// if a spell of an opponent does it.
#[test]
fn mangaras_blessing() {
    let blessing = "Mangara's Blessing";
    let mut t = with((&[], &[blessing]), (&[], &["Mind Rot"]), &[]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Mind Rot", &[Target::Player(A)]);
    t.resolve();
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    assert!(t.in_graveyard(A, blessing));
    t.go_to_turn(3, Step::Upkeep);
    assert!(t.holds(A, blessing));

    let mut t = with((&["Vohar, Vodalian Desecrator"], &[blessing]), (&[], &[]), &[]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.activate(A, "Vohar, Vodalian Desecrator", &[]);
    t.resolve();
    object(&mut t, blessing);
    assert!(t.game.stack().is_empty(), "their own ability");
}

/// "If the damage can't be prevented, you'll still mill twice that many cards" (rule 615.12).
#[test]
#[ignore = "engine: what follows a prevention can only count what was prevented"]
fn angel_of_suffering_and_a_skull() {
    let mut t = with((&[], &["Skullcrack"]), (&["Angel of Suffering"], &[]), &[]);
    let library = t.game.player(B).library.len();
    t.cast_and_resolve(A, "Skullcrack", &[Target::Player(B)]);
    assert_eq!(t.life(B), 17);
    assert_eq!(t.game.player(B).library.len(), library.saturating_sub(6));
}

/// Each one of them adds a counter, and a spell of somebody else gets none.
#[test]
fn two_dark_intimations() {
    let bolas = "Nicol Bolas, Planeswalker";
    let mut t = with((&[], &[bolas]), (&[], &[]), &["Dark Intimations"; 2]);
    t.cast(A, bolas, &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!(counters(&t, bolas, "loyalty"), 7);
    let mut t = with((&[], &[]), (&[], &[bolas]), &["Dark Intimations"]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, bolas, &[]);
    assert_eq!(counters(&t, bolas, "loyalty"), 5);
}

/// "Whenever one or more creatures you control deal combat damage to a player": one trigger for
/// each player that was dealt damage.
#[test]
fn killians_confidence() {
    let a: Side = (&["Grizzly Bears", "Hill Giant", "Serra Angel"], &[]);
    let mut s = setup_and(a, (&[], &[]), &["Killian's Confidence"]);
    s.seat(A).graveyard = vec!["Killian's Confidence".into()];
    let mut t = s.players(3).start();
    t.go_to_attackers();
    let at = |t: &Table, name: &str, p| Choice::Attack {
        attacker: t.on_field(name),
        defender: Target::Player(p),
    };
    for c in [
        at(&t, "Grizzly Bears", B),
        at(&t, "Hill Giant", B),
        at(&t, "Serra Angel", C),
    ] {
        t.submit(c);
    }
    t.until(|t| !t.game.stack().is_empty() || t.game.step() == Step::PostcombatMain);
    assert_eq!(t.game.stack().len(), 2);
}

/// "At the beginning of your upkeep, if an opponent has no cards in hand": also as it resolves.
#[test]
fn rekindled_flame() {
    let (flame, tome) = ("Rekindled Flame", "Jayemdae Tome");
    for (hand, draws) in [(&[][..], false), (&[], true), (&["Opt"], false)] {
        // Necropotence skips the draw step.
        let mut t = with((&[], &[]), (&["Necropotence", tome], hand), &[flame]);
        t.go_to_turn(3, Step::Upkeep);
        assert_eq!(t.game.stack().len(), 1 - hand.len());
        if draws {
            t.activate(B, tome, &[]);
            t.resolve();
        }
        if hand.is_empty() {
            t.resolve();
        }
        if t.asked() == "may" {
            t.yes();
        }
        assert_eq!(t.holds(A, flame), hand.is_empty() && !draws, "{hand:?} {draws}");
    }
}

/// "You may gain 1 life for each creature card in your graveyard. If you do, exile this card": the
/// Spider still counts.
#[test]
fn skyfisher_spider() {
    let spider = "Skyfisher Spider";
    for in_time in [true, false] {
        let mut t = with((&[spider], &["Murder"]), (&[], &["Cremate"]), &["Grizzly Bears"]);
        let it = t.target(spider);
        t.cast(A, "Murder", &[it]);
        t.resolve();
        if in_time {
            let card = buried(&t, A, spider);
            t.cast(B, "Cremate", &[card]);
            t.resolve();
        }
        t.resolve();
        t.yes();
        assert_eq!(t.life(A), 22 - i32::from(in_time));
        assert!(t.in_exile(spider));
    }
}

/// "Exile it at the beginning of the next end step".
#[test]
fn scampire() {
    let mut t = with((&[], &["Scampire"]), (&[], &[]), &["Hill Giant", "Grizzly Bears"]);
    t.cast(A, "Scampire", &[]);
    t.resolve();
    t.resolve();
    art(&mut t);
    object(&mut t, "Hill Giant");
    // Only the card with the sticker is a target.
    t.go_to_turn(3, Step::PrecombatMain);
    let giant = buried(&t, A, "Hill Giant");
    t.activate(A, "Scampire", &[giant]);
    t.resolve_all();
    assert!(t.lives("Hill Giant"));
    t.attack(&["Hill Giant"]);
    t.go_to_turn(4, Step::Upkeep);
    assert!(t.in_exile("Hill Giant"));
}
