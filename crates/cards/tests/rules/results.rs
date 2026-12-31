//! What an effect did, whole graveyards and hands, and effects that are not
//! the same for each player.

use crate::real::*;
use crate::searching::{can_choose, choose};
use crate::table::*;
use rules_core::*;

/// Tokens count, and what is indestructible stays.
#[test]
fn fumigate() {
    let mut t = setup(
        (&["Grizzly Bears", "Darksteel Myr"], &["Raise the Alarm", "Fumigate"]),
        (&["Craw Wurm"], &[]),
    )
    .start();
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    t.cast_and_resolve(A, "Fumigate", &[]);
    assert!(t.lives("Darksteel Myr") && !t.lives("Craw Wurm"));
    assert_eq!(t.life(A), 24);
}

/// "Each other player discards a card. You draw a card for each card discarded
/// this way."
#[test]
fn syphon_mind() {
    let mut t = real(&["Syphon Mind", "Grizzly Bears"])
        .players(4)
        .field(A, &lands_and(&[]))
        .hand(A, &["Syphon Mind"])
        .hand(B, &["Grizzly Bears"])
        .hand(D, &["Grizzly Bears", "Grizzly Bears"])
        .start();
    t.cast(A, "Syphon Mind", &[]);
    t.resolve();
    while !matches!(t.kind(), DecisionKind::Priority) {
        t.submit(t.options()[0].clone());
    }
    assert_eq!([A, B, C, D].map(|p| t.hand_size(p)), [2, 0, 0, 1]);
}

/// The controllers of the exiled creatures get the Boars, and tokens count.
#[test]
fn curse_of_the_swine() {
    let mut t = setup(
        (&["Grizzly Bears"], &["Raise the Alarm", "Curse of the Swine"]),
        (&["Craw Wurm"], &[]),
    )
    .start();
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    let soldier = t.all_on_field("Soldier")[0];
    let targets = [
        t.target("Grizzly Bears"),
        t.target("Craw Wurm"),
        Target::Object(soldier),
    ];
    let curse = t.game.player(A).hand[0];
    t.submit(Choice::Cast(curse));
    t.submit(Choice::Number(3));
    for target in targets {
        t.submit(Choice::Target(target));
    }
    t.submit(Choice::AutoPay);
    t.resolve_all();
    let boars = t.all_on_field("Boar");
    let mine = boars
        .iter()
        .filter(|id| t.game.characteristics(**id).unwrap().controller == A);
    assert_eq!((boars.len(), mine.count()), (3, 2));
}

/// "The life lost this way", with three opponents.
#[test]
fn gray_merchant() {
    let mut t = real(&["Gray Merchant of Asphodel", "Bile Blight"])
        .players(4)
        .field(A, &lands_and(&[]))
        .hand(A, &["Gray Merchant of Asphodel"])
        .start();
    t.cast(A, "Gray Merchant of Asphodel", &[]);
    t.resolve_all();
    assert_eq!([A, B, C, D].map(|p| t.life(p)), [26, 18, 18, 18]);
}

/// Everybody gets as many as they discarded, not as many as somebody else did.
#[test]
fn as_many_as_they_discarded() {
    for name in ["Awaken the Erstwhile", "Dark Deal"] {
        let bear = "Grizzly Bears";
        let mut t = real(&[name, bear])
            .field(A, &lands_and(&[]))
            .hand(A, &[name, bear])
            .hand(B, &[bear, bear, bear])
            .start();
        t.cast_and_resolve(A, name, &[]);
        assert_eq!(t.game.player(B).graveyard.len(), 3);
        if name == "Dark Deal" {
            assert_eq!((t.hand_size(A), t.hand_size(B)), (0, 2));
            continue;
        }
        let all = t.all_on_field("Zombie");
        let mine = all
            .iter()
            .filter(|id| t.game.characteristics(**id).unwrap().controller == A);
        assert_eq!((all.len(), mine.count()), (4, 1));
    }
}

/// The creatures in the graveyards and on the battlefield change places. A
/// token is gone.
#[test]
fn living_death() {
    let mut t = setup(
        (&["Grizzly Bears"], &["Raise the Alarm", "Murder", "Living Death"]),
        (&["Craw Wurm", "Air Elemental"], &[]),
    )
    .start();
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    t.cast_and_resolve(A, "Murder", &[t.target("Air Elemental")]);
    t.cast_and_resolve(A, "Living Death", &[]);
    assert!(t.lives("Air Elemental"));
    assert_eq!(t.now("Air Elemental").controller, B);
    assert!(t.in_graveyard(A, "Grizzly Bears") && t.in_graveyard(B, "Craw Wurm"));
    assert!(t.all_on_field("Soldier").is_empty());
}

/// Only what was put there from the battlefield this turn.
#[test]
fn faiths_reward() {
    let mut t = setup(
        (
            &["Grizzly Bears", "Air Elemental"],
            &["Murder", "Tolarian Winds", "Faith's Reward", "Craw Wurm"],
        ),
        (&[], &[]),
    )
    .start();
    t.cast_and_resolve(A, "Murder", &[t.target("Grizzly Bears")]);
    t.cast_and_resolve(A, "Faith's Reward", &[]);
    assert!(t.lives("Grizzly Bears"));
    // The next one comes too late for what died on the turn before.
    let mut t = setup(
        (
            &["Grizzly Bears", "Air Elemental"],
            &["Murder", "Murder", "Faith's Reward"],
        ),
        (&[], &[]),
    )
    .start();
    t.cast_and_resolve(A, "Murder", &[t.target("Grizzly Bears")]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Murder", &[t.target("Air Elemental")]);
    t.cast_and_resolve(A, "Faith's Reward", &[]);
    assert!(t.lives("Air Elemental") && !t.lives("Grizzly Bears"));
}

/// "Each player may put a land card from their hand onto the battlefield, then
/// each opponent who didn't draws a card."
#[test]
fn kynaios_and_tiro() {
    let name = "Kynaios and Tiro of Meletis";
    let mut t = real(&[name])
        .players(4)
        .field(A, &[name])
        .hand(B, &["Forest"])
        .hand(C, &["Forest"])
        .start();
    t.to(Step::End);
    t.resolve();
    while t.player_to_act() == A {
        t.submit(Choice::Done);
    }
    choose(&mut t, "Forest");
    assert_eq!(t.player_to_act(), C);
    t.submit(Choice::Done);
    assert_eq!([A, B, C, D].map(|p| t.hand_size(p)), [1, 0, 2, 1]);
    assert!(t.lives("Forest"));
}

/// The discarded card's mana value, not that of the creature itself.
#[test]
fn the_ancient_one() {
    let mut t = setup((&["The Ancient One"], &["Craw Wurm"]), (&[], &[])).start();
    t.activate(A, "The Ancient One", &[]);
    t.resolve();
    choose(&mut t, "Craw Wurm");
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert_eq!(t.game.player(B).graveyard.len(), 6);
}

/// "If no opponent has more life than that player": not for one who has less
/// than another opponent.
#[test]
fn guild_artisan() {
    for (life, tokens) in [(20, 2), (21, 0)] {
        let mut t = real(&["Guild Artisan", "Isamaru, Hound of Konda"])
            .players(3)
            .commanders(A, &["Isamaru, Hound of Konda"])
            .field(A, &lands_and(&["Guild Artisan"]))
            .life(C, life)
            .start();
        t.cast_commander(A, "Isamaru, Hound of Konda");
        t.resolve_all();
        t.go_to_turn(4, Step::PrecombatMain);
        t.attack_what(Target::Player(B), &["Isamaru, Hound of Konda"]);
        t.resolve_all();
        assert_eq!(t.all_on_field("Treasure").len(), tokens);
    }
}

/// "Discard any number of cards, then draw that many cards."
#[test]
fn colossus_of_the_blood_age() {
    let hand = ["Murder", "Craw Wurm", "Air Elemental"];
    let mut t = setup((&["Colossus of the Blood Age"], &hand), (&[], &[])).start();
    t.cast(A, "Murder", &[t.target("Colossus of the Blood Age")]);
    t.resolve();
    t.resolve();
    choose(&mut t, "Craw Wurm");
    assert!(can_choose(&t, "Air Elemental"));
    t.submit(Choice::Done);
    assert_eq!(t.hand_size(A), 3);
    assert!(t.in_graveyard(A, "Craw Wurm") && t.holds(A, "Air Elemental"));
}
