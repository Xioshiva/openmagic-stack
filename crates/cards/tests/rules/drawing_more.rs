//! Real cards with dredge, miracle and "instead of drawing" next to each other,
//! mostly the cases from the rulings for these cards.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn choose(t: &mut Table, name: &str) {
    let is = |c: &&Choice| match c {
        Choice::Object(id) | Choice::Cast(id) => t.game.name(*id) == name,
        _ => false,
    };
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("no {name} for {} among {:?}", t.asked(), t.options())));
}
fn library(t: &Table, p: PlayerId) -> usize {
    t.game.player(p).library.len()
}
fn quiet(t: &Table) -> bool {
    t.asked() == "priority" && t.game.stack().is_empty()
}
fn begin(t: &mut Table, p: PlayerId, name: &str, targets: &[Target]) {
    t.cast(p, name, targets);
    t.resolve();
}
fn buried(mut s: Setup, p: PlayerId, names: &[&str]) -> Setup {
    s.seat(p).graveyard = names.iter().map(|n| n.to_string()).collect();
    s
}
fn big(s: Setup) -> Setup {
    s.library_size(A, 30).library_size(B, 30)
}

/// Notion Thief: the cards of both players from a Windfall.
#[test]
fn a_stolen_windfall() {
    let mut t = big(setup(
        (&["Notion Thief"], &["Windfall", "Opt"]),
        (&[], &["Opt", "Opt", "Opt"]),
    ))
    .start();
    t.cast_and_resolve(A, "Windfall", &[]);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (6, 0));
}

/// Alms Collector is used before Thought Reflection and only once: Divination
/// brings its caster two cards (from the rulings). In the draw step there are two
/// cards only after the Reflection, and then the Collector is used (rule 616.2).
#[test]
fn alms_and_a_reflection() {
    let mut t = big(setup(
        (&["Alms Collector"], &[]),
        (&["Thought Reflection"], &["Divination"]),
    ))
    .start();
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (1, 2));
    t.cast_and_resolve(B, "Divination", &[]);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (2, 3));
}

/// Quantum Riddler makes three cards out of two, and Thought Reflection doubles
/// each of them.
#[test]
fn a_riddler_and_a_reflection() {
    let mut t = big(setup(
        (&["Quantum Riddler", "Thought Reflection"], &["Divination"]),
        (&[], &[]),
    ))
    .start();
    t.cast_and_resolve(A, "Divination", &[]);
    assert_eq!(t.hand_size(A), 6);
}

/// Two players who plagiarize each other draw their own cards.
#[test]
fn plagiarized_twice() {
    let mut t = big(setup(
        (&[], &["Plagiarize", "Divination"]),
        (&[], &["Plagiarize", "Opt"]),
    ))
    .start();
    t.cast_and_resolve(A, "Plagiarize", &[Target::Player(B)]);
    t.cast_and_resolve(B, "Plagiarize", &[Target::Player(A)]);
    t.cast_and_resolve(A, "Divination", &[]);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (2, 1));
}

/// Words of War and Words of Wilding: which one is used up is up to the player.
#[test]
fn two_words() {
    for (name, life, bears) in [("Words of War", 18, 0), ("Words of Wilding", 20, 1)] {
        let mut t = big(setup((&["Words of War", "Words of Wilding"], &["Opt"]), (&[], &[]))).start();
        t.activate(A, "Words of War", &[Target::Player(B)]);
        t.resolve();
        t.activate(A, "Words of Wilding", &[]);
        t.resolve();
        begin(&mut t, A, "Opt", &[]);
        t.until(|t| t.asked() == "instead_of_draw");
        choose(&mut t, name);
        t.whatever();
        assert_eq!((t.life(B), t.all_on_field("Bear").len()), (life, bears));
    }
}

/// Primitive Etchings, twice: both show the same creature and bring a card each.
#[test]
fn two_etchings() {
    let names = &["Primitive Etchings", "Primitive Etchings"];
    let mut t = big(setup((names, &["Opt"]), (&["Grizzly Bears"], &[])))
        .on_top(A, &["Grizzly Bears", "Grizzly Bears", "Grizzly Bears", "Grizzly Bears"])
        .start();
    begin(&mut t, A, "Opt", &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.hand_size(A), 3);
}

/// Bazaar of Baghdad: two cards dredged, and then three discarded.
#[test]
fn a_bazaar_with_dredge() {
    let s = big(setup(
        (&["Bazaar of Baghdad"], &["Murder"]),
        (&[], &["Golgari Grave-Troll", "Life from the Loam"]),
    ));
    let mut t = buried(s, A, &["Golgari Grave-Troll", "Life from the Loam"]).start();
    t.activate(A, "Bazaar of Baghdad", &[]);
    t.resolve();
    choose(&mut t, "Golgari Grave-Troll");
    choose(&mut t, "Life from the Loam");
    t.whatever();
    assert_eq!((t.hand_size(A), library(&t, A)), (0, 21));
    assert_eq!(t.game.player(A).graveyard.len(), 9 + 3);
}

/// The Gitrog Monster draws for lands that were milled, and this card can be
/// dredged again.
#[test]
fn the_monster_and_the_loam() {
    let s = big(setup(
        (&["The Gitrog Monster"], &["Opt"]),
        (&[], &["Life from the Loam", "Murder"]),
    ))
    .on_top(A, &["Forest", "Forest", "Murder", "Murder", "Murder", "Murder"]);
    let mut t = buried(s, A, &["Life from the Loam"]).start();
    begin(&mut t, A, "Opt", &[]);
    t.until(|t| t.asked() == "instead_of_draw");
    choose(&mut t, "Life from the Loam");
    assert!(t.holds(A, "Life from the Loam"));
    // Both lands together bring one card.
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert_eq!((t.hand_size(A), library(&t, A)), (2, 36 - 4));
}

/// Chains of Mephistopheles, twice: two cards are discarded for each one that is
/// drawn, and without a card to discard one is milled instead.
#[test]
fn two_chains() {
    let chains = &["Chains of Mephistopheles", "Chains of Mephistopheles"];
    for (hand, left) in [(5, 2), (3, 0), (1, 0), (0, 0)] {
        let cards = [vec!["Ancestral Recall"], vec!["Murder"; hand]].concat();
        let mut t = big(setup((chains, &cards), (&[], &["Murder"]))).start();
        begin(&mut t, A, "Ancestral Recall", &[Target::Player(A)]);
        t.whatever();
        assert_eq!((t.asked().as_str(), t.hand_size(A)), ("priority", left), "{hand}");
        // One card of the library for each of the three, drawn or milled.
        assert_eq!(library(&t, A), 27, "{hand}");
        assert_eq!(t.game.player(A).graveyard.len(), 1 + hand + 3 - left, "{hand}");
    }
}

/// Kwain: who dredges instead has not drawn a card this way.
#[test]
#[ignore = "engine: what was drawn in an offer is not known after it, so the card asks who took the offer"]
fn a_card_from_kwain() {
    let kwain = "Kwain, Itinerant Meddler";
    let s = big(setup((&[kwain], &[]), (&[], &["Life from the Loam"])));
    let mut t = buried(s, A, &["Life from the Loam"]).start();
    t.activate(A, kwain, &[]);
    t.resolve();
    t.yes();
    choose(&mut t, "Life from the Loam");
    t.yes();
    assert_eq!((t.asked().as_str(), t.life(A), t.life(B)), ("priority", 20, 21));
}

/// Malignant Growth counts all cards, also those that Thought Reflection adds.
#[test]
#[ignore = "engine: cards that another effect added are not counted"]
fn a_growth_and_a_reflection() {
    let mut t = big(setup((&["Malignant Growth"], &[]), (&["Thought Reflection"], &[]))).start();
    t.go_to_turn(3, Step::PrecombatMain);
    let growth = counters(&t, "Malignant Growth", "growth");
    assert_eq!(growth, 1);
    t.go_to_turn(4, Step::PrecombatMain);
    assert_eq!(t.life(B), 20 - 2);
}

/// Narset, from her rulings: a player who may draw two cards can't choose to,
/// although one card would be allowed.
#[test]
#[ignore = "engine: the offer can be taken, and one card is drawn"]
fn a_sphinx_and_narset() {
    let mut t = big(setup(
        (&["Consecrated Sphinx"], &[]),
        (&["Narset, Parter of Veils"], &[]),
    ))
    .start();
    t.until(|t| t.asked() == "may" || t.game.turn() == 2 && t.game.step() == Step::PrecombatMain);
    if t.asked() == "may" {
        t.yes();
    }
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.hand_size(A), 0);
}

/// Underrealm Lich and Living Conundrum: an empty library is no danger. With two
/// cards left, one of them goes to the hand.
#[test]
fn an_empty_library() {
    for (name, cards) in [
        ("Underrealm Lich", 0),
        ("Underrealm Lich", 2),
        ("Living Conundrum", 0),
        ("Abundance", 0),
    ] {
        let mut t = setup((&[name], &["Opt"]), (&[], &[])).library_size(A, cards).start();
        begin(&mut t, A, "Opt", &[]);
        t.until(|t| quiet(t) || t.asked() == "instead_of_draw");
        if t.asked() == "instead_of_draw" {
            choose(&mut t, name);
        }
        t.until(quiet);
        assert_eq!(
            (t.game.result(), t.hand_size(A)),
            (None, cards.min(1)),
            "{name} {cards}"
        );
    }
}

/// Laboratory Maniac against Platinum Angel: no victory, but no loss either, even
/// when the Angel is gone (from the rulings).
#[test]
fn a_maniac_and_an_angel() {
    let mut t = setup(
        (&["Laboratory Maniac"], &["Divination", "Murder"]),
        (&["Platinum Angel"], &[]),
    )
    .library_size(A, 1)
    .start();
    t.cast_and_resolve(A, "Divination", &[]);
    assert_eq!(t.game.result(), None);
    let angel = t.target("Platinum Angel");
    t.cast_and_resolve(A, "Murder", &[angel]);
    assert_eq!(t.game.result(), None);
    assert!(!t.game.player(A).lost);
}

/// Forbidden Crypt: each card comes from the graveyard, and the game is lost when
/// there is none.
#[test]
fn a_crypt_that_runs_out() {
    for (cards, lost) in [(2, false), (1, true)] {
        let s = big(setup((&["Forbidden Crypt"], &["Divination"]), (&["Murder"], &[])).field(B, &[]));
        let mut t = buried(s, A, &["Murder", "Murder"][..cards]).start();
        begin(&mut t, A, "Divination", &[]);
        while t.game.result().is_none() && t.asked() != "priority" {
            t.submit(t.options()[0].clone());
        }
        assert_eq!(t.game.player(A).lost, lost);
        if !lost {
            assert_eq!(t.hand_size(A), 2);
            assert!(t.in_exile("Divination"));
        }
    }
}

/// Reforge the Soul for its miracle cost in the draw step: the first of the seven
/// cards can be a miracle of the other player.
#[test]
fn a_miracle_brings_a_miracle() {
    let mut t = big(setup(
        (&[], &["Murder"]),
        (&[], &["Reforge the Soul", "Thunderous Wrath"]),
    ))
    .on_top(A, &["Reforge the Soul"])
    .on_top(B, &["Murder", "Thunderous Wrath"])
    .start();
    // The other player draws a card in turn 2, and A the miracle in turn 3.
    t.until(|t| t.asked() == "may");
    assert_eq!((t.game.turn(), t.game.step(), t.player_to_act()), (3, Step::Draw, A));
    t.yes();
    t.until(|t| t.asked() == "may_cast");
    choose(&mut t, "Reforge the Soul");
    t.whatever();
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("may", B));
    assert_eq!((t.hand_size(A), t.hand_size(B)), (7, 1));
    t.yes();
    assert_eq!(t.hand_size(B), 7);
    t.until(|t| t.asked() == "may_cast");
    choose(&mut t, "Thunderous Wrath");
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(Target::Player(A)));
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 15);
}

/// Aminatou: an enchantment card with miracle for {4} less than its mana cost.
#[test]
fn a_miracle_from_aminatou() {
    let mut t = big(setup(
        (&["Aminatou, Veil Piercer"], &["Divination"]),
        (&[], &["Cast Through Time"]),
    ))
    .on_top(A, &["Cast Through Time"])
    .start();
    begin(&mut t, A, "Divination", &[]);
    assert_eq!(t.asked(), "may");
    t.yes();
    t.until(|t| t.asked() == "may_cast");
    choose(&mut t, "Cast Through Time");
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Cast Through Time"));
    let used = t
        .game
        .battlefield()
        .iter()
        .filter(|id| t.game.object(**id).unwrap().tapped);
    // {U}{U}{R}, and as many for the Divination.
    assert_eq!(used.count(), 6);
}
