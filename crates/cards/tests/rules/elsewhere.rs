//! Real cards with madness, suspend, rebound, bestow, foretell, plot and
//! blitz next to cards that forbid, copy or change something. Where a rule
//! leaves a question open, the test follows the rulings for the cards.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn special(t: &Table, name: &str) -> Vec<Choice> {
    let is = |c: &&Choice| matches!(c, Choice::Special { object, .. } if t.game.name(*object) == name);
    t.options().iter().filter(is).cloned().collect()
}
fn act(t: &mut Table, p: PlayerId, name: &str) {
    t.give_priority(p);
    let all = special(t, name);
    assert_eq!(all.len(), 1, "special actions with {name}");
    t.submit(all[0].clone());
    t.whatever();
}
/// Cards in both libraries, so that turns can pass.
fn long(a: (&[&str], &[&str]), b: (&[&str], &[&str])) -> Table {
    setup(a, b).library_size(A, 20).library_size(B, 20).start()
}
fn top(t: &Table) -> Target {
    Target::Object(t.game.stack().last().unwrap().id)
}
fn asked_to_cast(t: &Table) -> bool {
    t.asked() == "may_cast"
}
fn take(t: &mut Table, name: &str) {
    let is = |c: &&Choice| match c {
        Choice::Object(id) | Choice::Cast(id) => t.game.name(*id) == name,
        _ => false,
    };
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("no {name} in {:?}", t.options())));
}

/// Teferi, Mage of Zhalfir: an opponent can't cast a suspended card, because
/// the ability that lets them is still there. It stays in exile.
#[test]
fn a_suspended_card_and_teferi() {
    let mut t = long((&[], &["Rift Bolt"]), (&["Teferi, Mage of Zhalfir"], &[]));
    act(&mut t, A, "Rift Bolt");
    t.until(|t| asked_to_cast(t) || t.game.turn() == 3 && t.game.step() == Step::Draw);
    assert_eq!((t.asked().as_str(), t.life(B)), ("priority", 20));
    assert!(t.in_exile("Rift Bolt"));
}

/// Teferi, Mage of Zhalfir: creature cards with suspend can be suspended at any
/// time, but not while Sudden Shock is on the stack.
#[test]
fn suspending_with_teferi() {
    let cards = &["Benalish Commander"];
    let mut t = long((&["Teferi, Mage of Zhalfir"], cards), (&[], &["Sudden Shock"]));
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert_eq!(special(&t, "Benalish Commander").len(), 1);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Sudden Shock", &[Target::Player(A)]);
    t.give_priority(A);
    assert!(special(&t, "Benalish Commander").is_empty());
}

/// Drannith Magistrate: a foretold card waits until the Magistrate is gone.
#[test]
fn a_foretold_card_and_the_magistrate() {
    let mut t = long(
        (&[], &["Behold the Multiverse", "Murder"]),
        (&["Drannith Magistrate"], &[]),
    );
    act(&mut t, A, "Behold the Multiverse");
    t.go_to_turn(3, Step::PrecombatMain);
    let ways = |t: &Table| t.game.view(A).casting.iter().filter(|w| w.by == "foretell").count();
    t.give_priority(A);
    assert_eq!(ways(&t), 0);
    let it = t.target("Drannith Magistrate");
    t.cast_and_resolve(A, "Murder", &[it]);
    t.give_priority(A);
    assert_eq!(ways(&t), 1);
}

/// Cast Through Time gives rebound to a spell from the hand. Later the same
/// card is cast with flashback and exiled for good.
#[test]
fn looting_through_time() {
    let mut t = long((&["Cast Through Time"], &["Faithless Looting"]), (&[], &[]));
    let discards = |t: &Table| t.game.player(A).graveyard.len();
    t.cast(A, "Faithless Looting", &[]);
    t.until(|t| t.asked() == "priority" && t.game.stack().is_empty());
    assert!(t.in_exile("Faithless Looting"));
    assert_eq!(discards(&t), 2);
    t.until(asked_to_cast);
    assert_eq!((t.game.turn(), t.game.step()), (3, Step::Upkeep));
    take(&mut t, "Faithless Looting");
    t.until(|t| t.asked() == "priority" && t.game.stack().is_empty());
    assert!(t.in_graveyard(A, "Faithless Looting"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_by(A, "Faithless Looting", "flashback");
    t.until(|t| t.asked() == "priority" && t.game.stack().is_empty());
    assert!(t.in_exile("Faithless Looting"));
    t.go_to_turn(5, Step::Draw);
    assert!(t.in_exile("Faithless Looting"));
}

/// Rule 202.3b: Living End has no mana cost, so its mana value is 0 and the
/// cascade of Violent Outburst finds it.
#[test]
fn an_outburst_brings_the_living_end() {
    let mut t = setup(
        (&["Grizzly Bears"], &["Violent Outburst", "Murder"]),
        (&["Serra Angel"], &["Living End"]),
    )
    .on_top(A, &["Living End"])
    .start();
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Murder", &[bears]);
    t.cast(A, "Violent Outburst", &[]);
    t.until(asked_to_cast);
    take(&mut t, "Living End");
    t.resolve_all();
    assert!(t.lives("Grizzly Bears") && t.in_graveyard(B, "Serra Angel"));
    assert!(t.in_graveyard(A, "Living End"));
}

/// Rules 702.61b, 603.3: a creature can be turned face up while Sudden Shock is
/// on the stack, and what triggers then can counter it.
#[test]
fn a_morph_against_split_second() {
    let mut t = long((&[], &["Kheru Spellsnatcher"]), (&[], &["Sudden Shock"]));
    t.give_priority(A);
    t.cast_by(A, "Kheru Spellsnatcher", "morph");
    t.resolve_all();
    let hidden = *t.game.battlefield().last().unwrap();
    t.cast(B, "Sudden Shock", &[Target::Object(hidden)]);
    let shock = top(&t);
    t.give_priority(A);
    let up = |c: &&Choice| {
        matches!(
            c,
            Choice::Special {
                action: SpecialAction::TurnFaceUp,
                ..
            }
        )
    };
    let up = t.options().iter().find(up).cloned().unwrap();
    t.submit(up);
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(shock));
    t.until(|t| t.asked() == "priority");
    t.resolve_all();
    assert!(t.lives("Kheru Spellsnatcher") && t.in_exile("Sudden Shock"));
    t.give_priority(A);
    assert_eq!(t.ways("Sudden Shock").len(), 1);
}

/// Hypnotic Siren: the Aura keeps the creature of an opponent, and is a
/// creature itself when that one dies.
#[test]
fn a_bestowed_siren() {
    let mut t = long((&[], &["Hypnotic Siren", "Murder"]), (&["Serra Angel"], &[]));
    let angel = t.target("Serra Angel");
    t.give_priority(A);
    t.cast_by_at(A, "Hypnotic Siren", "bestow", &[angel]);
    t.resolve_all();
    assert_eq!((t.now("Serra Angel").controller, t.pt("Serra Angel")), (A, (5, 5)));
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Murder", &[angel]);
    assert!(t.in_graveyard(B, "Serra Angel"));
    assert_eq!(t.pt("Hypnotic Siren"), (1, 1));
    t.attack(&["Hypnotic Siren"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 19);
}

/// Aven Interrupter: the exiled spell can be cast on a later turn, for {2} as
/// long as the Interrupter is there. A copy of a spell is just gone.
#[test]
fn an_interrupted_spell() {
    let mut t = long((&[], &["Divination"]), (&[], &["Aven Interrupter"]));
    t.cast(A, "Divination", &[]);
    let it = top(&t);
    t.cast(B, "Aven Interrupter", &[]);
    t.resolve();
    t.until(|t| t.asked() != "priority" || t.game.stack().len() < 2);
    if t.asked() == "choose_target" {
        t.submit(Choice::Target(it));
    }
    t.resolve_all();
    assert!(t.in_exile("Divination"));
    t.give_priority(A);
    assert!(!t.castable("Divination"));
    t.go_to_turn(3, Step::PrecombatMain);
    let view = t.game.view(A);
    let way = view
        .casting
        .iter()
        .find(|w| t.game.name(w.object) == "Divination")
        .unwrap();
    assert_eq!((way.by.as_str(), way.price.as_str()), ("plot", "{2}"));
    let hand = t.hand_size(A);
    t.cast_by(A, "Divination", "plot");
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand + 2);
}

/// Anje Falkenrath untaps, and the card with madness is cast before she draws.
#[test]
fn anje_and_a_rootwalla() {
    let mut t = long((&["Anje Falkenrath"], &["Basking Rootwalla"]), (&[], &[]));
    t.activate(A, "Anje Falkenrath", &[]);
    t.whatever();
    t.until(asked_to_cast);
    assert_eq!(t.hand_size(A), 0, "not drawn yet");
    take(&mut t, "Basking Rootwalla");
    t.until(|t| t.asked() == "priority" && t.game.stack().is_empty() || t.asked() == "order_triggers");
    t.resolve_all();
    assert!(t.lives("Basking Rootwalla"));
    assert!(!t.object("Anje Falkenrath").tapped);
    assert_eq!(t.hand_size(A), 1);
}

/// Epochrasite dies, waits for three turns and comes back with counters and
/// haste (rules 702.62a, 400.7).
#[test]
fn epochrasite_returns() {
    let mut t = long((&["Epochrasite"], &["Murder"]), (&[], &[]));
    let it = t.target("Epochrasite");
    t.cast_and_resolve(A, "Murder", &[it]);
    assert!(t.in_exile("Epochrasite"));
    t.until(asked_to_cast);
    assert_eq!((t.game.turn(), t.game.step()), (7, Step::Upkeep));
    take(&mut t, "Epochrasite");
    t.resolve_all();
    assert_eq!(t.pt("Epochrasite"), (4, 4));
    assert!(t.now("Epochrasite").has(&Keyword::Haste));
}

/// Rule 118.6: Ancestral Vision has no mana cost, so there is nothing to pay
/// for flashback or escape that uses it.
#[test]
fn a_vision_in_the_graveyard() {
    let mut t = setup(
        (
            &["Underworld Breach"],
            &["Snapcaster Mage", "Faithless Looting", "Ancestral Vision", "Divination"],
        ),
        (&[], &[]),
    )
    .library_size(A, 0)
    .on_top(A, &["Divination", "Divination", "Divination"])
    .start();
    t.cast(A, "Faithless Looting", &[]);
    t.until(|t| t.asked() != "priority");
    take(&mut t, "Ancestral Vision");
    take(&mut t, "Divination");
    t.until(|t| t.asked() == "priority");
    t.cast(A, "Snapcaster Mage", &[]);
    t.resolve();
    let vision = *t
        .game
        .player(A)
        .graveyard
        .iter()
        .find(|id| t.game.name(**id) == "Ancestral Vision")
        .unwrap();
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(Target::Object(vision)));
    t.until(|t| t.asked() == "priority");
    t.resolve_all();
    t.give_priority(A);
    assert!(!t.castable("Ancestral Vision"));
}

/// Lier: also an adventure can be cast with flashback, for its own cost, but
/// not the creature (from the rulings).
#[test]
#[ignore = "engine: only the creature is looked at, so the adventure has no flashback"]
fn lier_and_an_adventure() {
    let mut t = setup(
        (&["Lier, Disciple of the Drowned"], &["Brazen Borrower", "Murder"]),
        (&["Grizzly Bears"], &[]),
    )
    .start();
    t.cast_and_resolve(A, "Brazen Borrower", &[]);
    let it = t.target("Brazen Borrower");
    t.cast_and_resolve(A, "Murder", &[it]);
    t.give_priority(A);
    let ways = t.ways("Brazen Borrower");
    assert_eq!(ways, [("Petty Theft".to_string(), "flashback".to_string())]);
}

/// Falkenrath Gorger: a Vampire card gets madness for its mana cost, and the
/// Gorger does not have to be there any more when it is cast.
#[test]
fn a_gorger_that_is_gone() {
    let mut t = long(
        (
            &["Falkenrath Gorger"],
            &["Faithless Looting", "Vampire Nighthawk", "Murder"],
        ),
        (&[], &["Murder"]),
    );
    t.cast(A, "Faithless Looting", &[]);
    t.until(|t| t.asked() != "priority");
    take(&mut t, "Vampire Nighthawk");
    take(&mut t, "Murder");
    t.until(|t| t.asked() == "priority");
    let it = t.target("Falkenrath Gorger");
    t.cast(B, "Murder", &[it]);
    t.resolve();
    assert!(!t.lives("Falkenrath Gorger"));
    t.until(asked_to_cast);
    take(&mut t, "Vampire Nighthawk");
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Vampire Nighthawk"));
}

/// Henzie: a creature spell for its blitz cost has haste, is sacrificed at the
/// end of the turn and draws a card, although Henzie is gone by then.
#[test]
fn a_blitz_for_a_dreadmaw() {
    let henzie = "Henzie \"Toolbox\" Torre";
    let mut t = long((&[henzie], &["Colossal Dreadmaw"]), (&[], &["Murder"]));
    t.give_priority(A);
    t.cast_by(A, "Colossal Dreadmaw", "blitz");
    t.resolve_all();
    let it = t.target(henzie);
    t.cast_and_resolve(B, "Murder", &[it]);
    assert!(t.now("Colossal Dreadmaw").has(&Keyword::Haste));
    t.attack(&["Colossal Dreadmaw"]);
    t.to(Step::End);
    let hand = t.hand_size(A);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Colossal Dreadmaw"));
    assert_eq!((t.life(B), t.hand_size(A)), (14, hand + 1));
}

/// Rest in Peace: a card with madness can still be cast. If it is not, it does
/// not get into the graveyard either.
#[test]
fn a_rootwalla_and_rest_in_peace() {
    for cast in [true, false] {
        let mut t = long(
            (&[], &["Faithless Looting", "Basking Rootwalla", "Murder"]),
            (&["Rest in Peace"], &[]),
        );
        t.cast(A, "Faithless Looting", &[]);
        t.until(|t| t.asked() != "priority");
        take(&mut t, "Murder");
        take(&mut t, "Basking Rootwalla");
        t.until(asked_to_cast);
        if cast {
            take(&mut t, "Basking Rootwalla");
            t.whatever();
        } else {
            t.no();
        }
        t.resolve_all();
        assert_eq!(
            (t.lives("Basking Rootwalla"), t.in_exile("Basking Rootwalla")),
            (cast, !cast)
        );
    }
}

/// Tannuk: a card with warp from the hand is exiled at the end of the turn,
/// although Tannuk is gone by then, and can be cast on a later turn.
#[test]
fn a_warped_dragon() {
    let tannuk = "Tannuk, Steadfast Second";
    let mut t = long((&[tannuk], &["Shivan Dragon", "Murder"]), (&[], &[]));
    t.give_priority(A);
    t.cast_by(A, "Shivan Dragon", "warp");
    t.resolve_all();
    let it = t.target(tannuk);
    t.cast_and_resolve(A, "Murder", &[it]);
    assert!(t.lives("Shivan Dragon"));
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.in_exile("Shivan Dragon"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.give_priority(A);
    assert_eq!(t.ways("Shivan Dragon").len(), 1);
}
