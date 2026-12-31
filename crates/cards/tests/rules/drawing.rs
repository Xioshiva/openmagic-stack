//! Real cards that change what happens when a card is drawn: dredge, miracle,
//! and "if you would draw a card, ... instead".

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn choose(t: &mut Table, name: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("no {name} for {} among {:?}", t.asked(), t.options())));
}
fn library(t: &Table, p: PlayerId) -> usize {
    t.game.player(p).library.len()
}
fn begin(t: &mut Table, p: PlayerId, name: &str, targets: &[Target]) {
    t.cast(p, name, targets);
    t.resolve();
}
fn buried(mut s: Setup, p: PlayerId, names: &[&str]) -> Setup {
    s.seat(p).graveyard = names.iter().map(|n| n.to_string()).collect();
    s
}

/// Two draws and two cards with dredge: the second can be the one that was
/// milled for the first.
#[test]
fn dredging_twice() {
    let s = real(&["Divination", "Stinkweed Imp", "Life from the Loam"])
        .field(A, &lands_and(&[]))
        .hand(A, &["Divination"])
        .library_size(A, 20)
        .on_top(A, &["Life from the Loam"]);
    let mut t = buried(s, A, &["Stinkweed Imp"]).start();
    begin(&mut t, A, "Divination", &[]);
    choose(&mut t, "Stinkweed Imp");
    assert!(t.in_graveyard(A, "Life from the Loam"));
    choose(&mut t, "Life from the Loam");
    assert_eq!(
        (t.asked().as_str(), t.hand_size(A), library(&t, A)),
        ("priority", 2, 21 - 5 - 3)
    );
}

/// The Necrobloom gives dredge 2 to the lands in its controller's graveyard.
#[test]
fn a_land_that_was_given_dredge() {
    let s = real(&["Divination", "The Necrobloom"])
        .field(A, &lands_and(&["The Necrobloom"]))
        .hand(A, &["Divination"])
        .library_size(A, 20);
    let mut t = buried(s, A, &["Forest", "Divination"]).start();
    begin(&mut t, A, "Divination", &[]);
    assert_eq!(t.options().len(), 2);
    choose(&mut t, "Forest");
    t.whatever();
    assert!(t.holds(A, "Forest"));
}

/// Terminus for one mana in the draw step.
#[test]
fn a_miracle_in_the_draw_step() {
    let mut t = real(&["Terminus", "Grizzly Bears"])
        .field(A, &["Plains"])
        .field(B, &["Grizzly Bears"])
        .library_size(B, 9)
        .on_top(A, &["Terminus"])
        .start();
    t.until(|t| t.asked() == "may");
    assert_eq!((t.game.turn(), t.game.step()), (3, Step::Draw));
    t.yes();
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.whatever();
    t.resolve_all();
    assert!(!t.lives("Grizzly Bears"));
    assert!(t.object("Plains").tapped);
}

/// Entreat the Angels has an X in its miracle cost.
#[test]
fn a_miracle_with_x() {
    let mut t = real(&["Entreat the Angels", "Opt"])
        .field(A, &["Plains", "Plains", "Plains", "Plains", "Island"])
        .hand(A, &["Opt"])
        .library_size(A, 9)
        .on_top(A, &["Entreat the Angels"])
        .start();
    begin(&mut t, A, "Opt", &[]);
    t.until(|t| t.asked() == "may");
    t.yes();
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    assert_eq!(t.asked(), "choose_x");
    t.submit(Choice::Number(2));
    t.whatever();
    t.resolve_all();
    assert_eq!(t.all_on_field("Angel").len(), 2);
}

/// Lorehold, the Historian: a Lightning Bolt with miracle for two mana, but not
/// the second card of the turn.
#[test]
fn a_miracle_that_was_given() {
    let names = ["Lorehold, the Historian", "Divination", "Lightning Bolt"];
    let mut t = real(&names)
        .field(A, &lands_and(&["Lorehold, the Historian"]))
        .hand(A, &["Divination"])
        .library_size(A, 9)
        .on_top(A, &["Lightning Bolt", "Lightning Bolt"])
        .start();
    begin(&mut t, A, "Divination", &[]);
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("may", 1));
    t.yes();
    assert_eq!((t.asked().as_str(), t.hand_size(A)), ("priority", 2));
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(Target::Player(B)));
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(B), 17);
    let used = t.all_on_field("Mountain").len();
    assert_eq!(used, 8);
}

/// Notion Thief takes the cards of Ancestral Recall.
#[test]
fn stolen_cards() {
    let mut t = setup((&["Notion Thief"], &[]), (&[], &["Ancestral Recall"]))
        .library_size(A, 9)
        .library_size(B, 9)
        .start();
    t.cast_and_resolve(B, "Ancestral Recall", &[Target::Player(B)]);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (3, 0));
    t.go_to_turn(2, Step::Draw);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (3, 1));
}

#[test]
fn winning_with_an_empty_library() {
    let mut t = setup((&["Laboratory Maniac"], &["Divination"]), (&[], &[]))
        .library_size(A, 1)
        .start();
    begin(&mut t, A, "Divination", &[]);
    assert_eq!(t.game.result(), Some(GameResult::Won(A)));
}

/// Teferi's Ageless Insight doubles, and Underrealm Lich changes each of those.
#[test]
fn a_replaced_draw_is_replaced_again() {
    let mut t = setup((&["Teferi's Ageless Insight", "Underrealm Lich"], &["Opt"]), (&[], &[]))
        .library_size(A, 20)
        .start();
    begin(&mut t, A, "Opt", &[]);
    t.until(|t| t.asked() == "instead_of_draw");
    choose(&mut t, "Teferi's Ageless Insight");
    t.whatever();
    t.resolve_all();
    assert_eq!((t.hand_size(A), t.game.player(A).graveyard.len()), (2, 1 + 4));
}

/// Words of War: two mana for two times two damage in place of two cards.
#[test]
fn the_next_two_cards() {
    let mut t = setup((&["Words of War"], &["Divination"]), (&[], &[]))
        .library_size(A, 9)
        .start();
    for _ in 0..2 {
        t.activate(A, "Words of War", &[Target::Player(B)]);
        t.resolve();
    }
    begin(&mut t, A, "Divination", &[]);
    t.whatever();
    assert_eq!((t.life(B), t.hand_size(A)), (16, 0));
}

/// Chains of Mephistopheles: a discard for each card, or a mill without a hand.
#[test]
fn chained_draws() {
    let names = &["Divination", "Opt", "Plains"];
    let mut t = setup((&["Chains of Mephistopheles"], names), (&[], &[]))
        .library_size(A, 20)
        .start();
    t.cast(A, "Divination", &[]);
    t.resolve();
    choose(&mut t, "Plains");
    t.whatever();
    // Two cards drawn, two discarded.
    assert_eq!((t.hand_size(A), library(&t, A)), (2, 18));
    assert_eq!(t.game.player(A).graveyard.len(), 3);

    let mut t = setup((&["Chains of Mephistopheles"], &["Divination"]), (&[], &[]))
        .library_size(A, 20)
        .start();
    begin(&mut t, A, "Divination", &[]);
    assert_eq!((t.hand_size(A), library(&t, A)), (0, 18));
}

/// Abundance: "you may instead choose land or nonland".
#[test]
fn a_card_of_the_chosen_kind() {
    let mut t = setup((&["Abundance"], &["Opt"]), (&[], &["Divination"]))
        .library_size(A, 9)
        .on_top(A, &["Opt", "Divination", "Opt"])
        .start();
    t.cast(A, "Opt", &[]);
    t.resolve();
    t.until(|t| t.asked() == "instead_of_draw");
    choose(&mut t, "Abundance");
    assert_eq!(t.asked(), "choose");
    let land = t.options()[0].clone();
    assert_eq!(t.game.describe(&land), "land");
    t.submit(land);
    t.whatever();
    assert_eq!(t.hand_size(A), 1);
    let card = t.game.player(A).hand[0];
    assert!(t.game.characteristics(card).unwrap().is(CardType::Land));
}

/// Keranos: the first card on your turn is a land or three damage.
#[test]
fn keranos() {
    for (card, life, hand) in [("Opt", 17, 2), ("Plains", 20, 3)] {
        let mut t = setup((&["Keranos, God of Storms"], &["Divination"]), (&[], &["Opt"]))
            .library_size(A, 9)
            .on_top(A, &[card])
            .start();
        begin(&mut t, A, "Divination", &[]);
        if t.asked() == "choose_target" {
            t.submit(Choice::Target(Target::Player(B)));
        }
        t.resolve_all();
        assert_eq!((t.life(B), t.hand_size(A)), (life, hand), "{card}");
    }
}

/// Urabrask: the opponent may play the card that they exile, and draws the
/// next one.
#[test]
fn urabrask() {
    let mut t = real(&["Urabrask, Heretic Praetor", "Ancestral Recall", "Lightning Bolt"])
        .field(A, &["Urabrask, Heretic Praetor"])
        .field(B, &lands_and(&[]))
        .hand(B, &["Ancestral Recall"])
        .library_size(B, 9)
        .library_size(A, 9)
        .on_top(B, &["Lightning Bolt"])
        .start();
    t.go_to_turn(2, Step::Draw);
    assert_eq!((t.hand_size(B), t.in_exile("Lightning Bolt")), (1, true));
    t.give_priority(B);
    assert!(t.castable("Lightning Bolt"));
    t.cast_and_resolve(B, "Ancestral Recall", &[Target::Player(B)]);
    assert_eq!(t.hand_size(B), 3);
}
