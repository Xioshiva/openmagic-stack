//! Real cards that say "this way": what they did is remembered, also when the
//! next sentence does something else first (rules 608.2c, 608.2h), and what a
//! resolved spell changes for the rest of the turn (rule 611.2).

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn take(t: &mut Table, name: &str) {
    let is = |c: &&Choice| match c {
        Choice::Object(id) | Choice::Cast(id) => t.game.name(*id) == name,
        Choice::Target(Target::Object(id)) => t.game.name(*id) == name,
        _ => false,
    };
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("no {name} in {:?}", t.options())));
}
fn quiet(t: &Table) -> bool {
    t.asked() == "priority" && t.game.stack().is_empty()
}

/// Fiery Encore: the discarded card counts, not the one that is drawn after it.
#[test]
fn an_encore_after_a_draw() {
    for (discard, draw, damage) in [
        ("Colossal Dreadmaw", "Forest", true),
        ("Forest", "Colossal Dreadmaw", false),
    ] {
        let mut t = setup(
            (&[], &["Fiery Encore", discard]),
            (&["Serra Angel"], &["Colossal Dreadmaw"]),
        )
        .on_top(A, &[draw])
        .start();
        t.cast(A, "Fiery Encore", &[]);
        t.until(|t| quiet(t) || t.asked() == "choose_target");
        assert_eq!(t.asked() == "choose_target", damage, "{discard}");
        if damage {
            t.whatever();
        }
        t.resolve_all();
        assert_eq!(t.lives("Serra Angel"), !damage);
        assert!(t.holds(A, draw));
    }
}

/// Lord Windgrace: only a land that was discarded brings the second card.
#[test]
fn a_land_for_windgrace() {
    for (discard, draw, cards) in [("Forest", "Divination", 2), ("Divination", "Forest", 1)] {
        let mut t = setup((&["Lord Windgrace"], &[discard]), (&[], &["Divination"]))
            .on_top(A, &[draw, draw])
            .start();
        t.give_priority(A);
        let c = t.activations("Lord Windgrace")[0].clone();
        t.submit(c);
        t.until(quiet);
        assert_eq!(t.hand_size(A), cards);
    }
}

/// Siren's Ruse: a token that was a Pirate brings a card although it does not
/// return (from the rulings).
#[test]
fn a_ruse_with_a_token() {
    let mut t = duel((&[], &["Siren's Ruse", "Corpses of the Lost"]), (&[], &[]));
    t.cast_and_resolve(A, "Corpses of the Lost", &[]);
    let crew = t.target("Skeleton Pirate");
    let before = t.hand_size(A);
    t.cast_and_resolve(A, "Siren's Ruse", &[crew]);
    assert!(!t.lives("Skeleton Pirate"));
    assert_eq!(t.hand_size(A), before, "a card for the Pirate");
}

/// Song of Blood: the bonus is about the four cards, whatever happens to the
/// graveyard before the attack.
#[test]
fn a_song_and_an_empty_graveyard() {
    let mut t = setup(
        (&["Grizzly Bears", "Serra Angel"], &["Song of Blood"]),
        (&["Relic of Progenitus"], &["Colossal Dreadmaw"]),
    )
    .on_top(A, &["Colossal Dreadmaw", "Forest", "Colossal Dreadmaw", "Forest"])
    .start();
    t.cast_and_resolve(A, "Song of Blood", &[]);
    t.give_priority(B);
    let all = t.activations("Relic of Progenitus");
    t.submit(all.last().unwrap().clone());
    t.whatever();
    t.resolve_all();
    assert!(t.game.player(A).graveyard.is_empty());
    t.attack(&["Grizzly Bears", "Serra Angel"]);
    t.resolve_all();
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Serra Angel")), ((4, 2), (6, 4)));
}

/// Rotisserie Elemental: its counters are counted as they were when it was
/// sacrificed.
#[test]
fn a_skewered_elemental() {
    let mut t = setup((&["Rotisserie Elemental"], &[]), (&[], &[]))
        .library_size(A, 20)
        .library_size(B, 20)
        .start();
    t.attack(&["Rotisserie Elemental"]);
    t.until(|t| t.asked() == "may_pay" || t.asked() == "may");
    t.no();
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(counters(&t, "Rotisserie Elemental", "skewer"), 1);
    t.attack(&["Rotisserie Elemental"]);
    t.until(|t| t.asked() == "may_pay" || t.asked() == "may");
    let before = t.game.exile().len();
    t.yes();
    assert_eq!(t.game.exile().len(), before + 2);
}

/// Cry of the Carnarium: the smaller size is for the creatures that are there,
/// but every creature that would die this turn is exiled (rule 611.2c).
#[test]
fn a_cry_and_a_later_creature() {
    let mut t = duel(
        (&["Serra Angel"], &["Cry of the Carnarium", "Raging Goblin", "Murder"]),
        (&["Grizzly Bears"], &[]),
    );
    t.cast_and_resolve(A, "Cry of the Carnarium", &[]);
    assert!(t.in_exile("Grizzly Bears"));
    t.cast_and_resolve(A, "Raging Goblin", &[]);
    assert_eq!((t.pt("Raging Goblin"), t.pt("Serra Angel")), ((1, 1), (2, 2)));
    let it = t.target("Raging Goblin");
    t.cast_and_resolve(A, "Murder", &[it]);
    assert!(t.in_exile("Raging Goblin"));
}

/// Chronomantic Escape: also a creature that comes later can't attack you (from
/// the rulings, rule 611.2c).
#[test]
fn an_escape_from_a_later_creature() {
    let mut t = setup((&[], &["Chronomantic Escape"]), (&[], &["Raging Goblin"]))
        .library_size(A, 20)
        .library_size(B, 20)
        .start();
    t.cast_and_resolve(A, "Chronomantic Escape", &[]);
    assert!(t.in_exile("Chronomantic Escape"));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Raging Goblin", &[]);
    t.until(|t| t.game.turn() > 2 || t.asked() == "declare_attackers");
    let can = t.game.turn() == 2 && t.options().len() > 1;
    assert!(!can, "{:?}", t.options());
}

/// Ashling: whether to pay for the token is asked at the end step.
#[test]
#[ignore = "card: asks for the mana when the token comes, not at the next end step"]
fn ashling_asks_at_the_end() {
    let mut t = duel((&["Ashling, the Limitless"], &["Mulldrifter"]), (&[], &[]));
    t.give_priority(A);
    t.cast_by(A, "Mulldrifter", "evoke");
    t.until(quiet);
    assert_eq!(t.all_on_field("Mulldrifter").len(), 1);
    assert_eq!((t.game.turn(), t.game.step()), (1, Step::PrecombatMain));
    t.until(|t| t.asked() == "may_pay" || t.game.turn() == 2);
    assert_eq!((t.game.turn(), t.game.step()), (1, Step::End));
}

/// Test of Talents: the cards of the one whose spell was countered, the spell
/// itself among them, and a card is drawn for those from the hand.
#[test]
fn a_test_with_three_copies() {
    let looting = "Faithless Looting";
    let mut t = setup((&[], &[looting, looting, "Forest"]), (&[], &["Test of Talents"]))
        .on_top(A, &["Forest", looting])
        .start();
    t.cast(A, looting, &[]);
    let it = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Test of Talents", &[it]);
    t.resolve();
    for _ in 0..3 {
        assert_eq!(t.player_to_act(), B);
        take(&mut t, looting);
    }
    t.whatever();
    t.until(quiet);
    let gone = t.game.exile().iter().filter(|id| t.game.name(**id) == looting).count();
    assert_eq!((gone, t.hand_size(A)), (3, 2));
}

/// Kynaios and Tiro: who put a land onto the battlefield draws nothing, the
/// other opponent does.
#[test]
fn a_land_or_a_card() {
    let mut t = setup((&["Kynaios and Tiro of Meletis"], &["Forest"]), (&[], &["Forest"]))
        .players(3)
        .hand(C, &["Forest"])
        .library_size(A, 20)
        .library_size(B, 20)
        .library_size(C, 20)
        .start();
    t.to(Step::End);
    let before = (t.hand_size(A), t.hand_size(B), t.hand_size(C));
    assert_eq!(before, (1, 1, 1));
    t.until(|t| t.asked() != "priority");
    for land in [true, true, false] {
        if land {
            take(&mut t, "Forest");
        } else {
            t.submit(Choice::Done);
        }
    }
    t.until(quiet);
    // A drew one card at the start of the ability and put a land.
    assert_eq!((t.hand_size(A), t.hand_size(B), t.hand_size(C)), (1, 0, 2));
}

/// Steal the Show: the target player chooses what to discard, and draws as many
/// cards.
#[test]
fn a_stolen_show() {
    let mut t = duel((&[], &["Steal the Show"]), (&[], &["Forest", "Divination", "Murder"]));
    t.cast(A, "Steal the Show", &[]);
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(Target::Player(B)));
    t.whatever();
    t.until(|t| t.asked() != "priority");
    assert_eq!(t.player_to_act(), B);
    take(&mut t, "Forest");
    take(&mut t, "Murder");
    t.submit(Choice::Done);
    t.until(quiet);
    assert_eq!((t.hand_size(B), t.game.player(B).graveyard.len()), (3, 2));
    assert!(t.holds(B, "Divination"));
}

/// Stampede Surfer: a token for each opponent, attacking that one, whoever the
/// Surfer itself attacks (rule 508.4).
#[test]
fn a_boar_for_each_opponent() {
    let mut t = setup((&["Stampede Surfer"], &[]), (&[], &[])).players(3).start();
    t.attack(&["Stampede Surfer"]);
    t.to(Step::PostcombatMain);
    let mut life = [t.life(B), t.life(C)];
    life.sort();
    assert_eq!(life, [14, 18]);
    assert_eq!(t.all_on_field("Boar").len(), 2);
}

/// Sibylline Soothsayer: the card that was found stays in exile with its
/// counters and suspend, the others go to the bottom of the library.
#[test]
fn a_soothsayer_finds_an_angel() {
    let mut t = setup(
        (&[], &["Sibylline Soothsayer"]),
        (&[], &["Grizzly Bears", "Serra Angel"]),
    )
    .library_size(A, 20)
    .library_size(B, 20)
    .on_top(A, &["Forest", "Grizzly Bears", "Serra Angel"])
    .start();
    t.cast_and_resolve(A, "Sibylline Soothsayer", &[]);
    let gone: Vec<String> = t.game.exile().iter().map(|id| t.game.name(*id)).collect();
    assert_eq!(gone, ["Serra Angel"]);
    t.until(|t| t.asked() == "may_cast");
    assert_eq!((t.game.turn(), t.game.step()), (7, Step::Upkeep));
    take(&mut t, "Serra Angel");
    t.resolve_all();
    assert!(t.now("Serra Angel").has(&Keyword::Haste));
}
