//! Soulbond, two piles, and cards that name a card, a player or a type.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn word(t: &mut Table, w: &str) {
    t.submit(Choice::Word(w.into()));
}
/// Answers with the object of this name among the options.
fn object(t: &mut Table, name: &str) {
    let is =
        |c: &&Choice| matches!(c, Choice::Object(id) if t.game.object(*id).is_some_and(|_| t.game.name(*id) == name));
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{name} is not among {:?}", t.options())));
}
fn done(t: &mut Table) {
    t.submit(Choice::Done);
}
const FIRST: &str = "the first pile";
const SECOND: &str = "the second pile";

/// "~ and the creature it's paired with each have ..."
#[test]
fn deadeye_navigator() {
    let mut t = duel(
        (&["Wall of Omens"], &["Deadeye Navigator"]),
        (&["Hill Giant"], &["Doom Blade"]),
    );
    t.cast_and_resolve(A, "Deadeye Navigator", &[]);
    object(&mut t, "Wall of Omens");
    assert_eq!(t.activations("Wall of Omens").len(), 1);
    // It comes back as another object, and nothing pairs it with the wall again
    // except for the ability of the Navigator, which triggers for it.
    let hand = t.hand_size(A);
    t.activate(A, "Wall of Omens", &[]);
    t.resolve();
    assert_eq!(t.object("Wall of Omens").paired_with, None);
    t.resolve_all();
    t.whatever();
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand + 1);
    assert!(t.object("Wall of Omens").paired_with.is_some());
    // The other one dies.
    let wall = t.target("Wall of Omens");
    t.cast_and_resolve(B, "Doom Blade", &[wall]);
    assert_eq!(t.object("Deadeye Navigator").paired_with, None);
    assert!(t.activations("Deadeye Navigator").is_empty());
}

/// "Separate all creatures target player controls into two piles. Destroy all
/// creatures in the pile of that player's choice."
#[test]
fn do_or_die() {
    let mut t = duel(
        (&["Air Elemental"], &["Do or Die"]),
        (&["Hill Giant", "Grizzly Bears", "Trained Armodon"], &[]),
    );
    t.cast(A, "Do or Die", &[Target::Player(B)]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("pick", A));
    object(&mut t, "Hill Giant");
    done(&mut t);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("choose_pile", B));
    word(&mut t, SECOND);
    assert!(t.lives("Hill Giant") && t.lives("Air Elemental"));
    assert!(!t.lives("Grizzly Bears") && !t.lives("Trained Armodon"));
}

/// The opponent looks at the cards and makes the piles, and one of them is face
/// down for whoever chooses.
#[test]
fn fortunes_favor() {
    let top = ["Hill Giant", "Grizzly Bears", "Air Elemental", "Trained Armodon"];
    let mut t = setup_and((&[], &["Fortune's Favor"]), (&[], &[]), &top)
        .on_top(A, &top)
        .start();
    t.cast(A, "Fortune's Favor", &[Target::Player(B)]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("pick", B));
    object(&mut t, "Hill Giant");
    done(&mut t);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("choose_pile", A));
    let seen: Vec<String> = (t.game.view(A).looking_at.iter()).map(|c| c.now.name.clone()).collect();
    assert_eq!(seen, ["Hill Giant"]);
    word(&mut t, SECOND);
    assert_eq!(t.hand_size(A), 3);
    assert!(t.in_graveyard(A, "Hill Giant"));
}

/// "−6: Separate all permanents target player controls into two piles. That
/// player sacrifices all permanents in the pile of their choice."
#[test]
fn liliana() {
    let liliana = "Liliana of the Veil";
    let mut t = duel((&["Doubling Season"], &[liliana]), (&["Hill Giant"], &[]));
    t.cast_and_resolve(A, liliana, &[]);
    assert_eq!(counters(&t, liliana, "loyalty"), 6);
    let last = t.activations(liliana);
    assert_eq!(last.len(), 3, "{last:?}");
    t.submit(last[2].clone());
    while t.asked() == "choose_target" {
        t.submit(Choice::Target(Target::Player(B)));
    }
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("pick", A));
    object(&mut t, "Hill Giant");
    done(&mut t);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("choose_pile", B));
    word(&mut t, FIRST);
    assert!(!t.lives("Hill Giant"));
    let lands = t
        .game
        .battlefield()
        .iter()
        .filter(|id| t.game.object(**id).unwrap().owner == B);
    assert_eq!(lands.count(), 40);
}

/// "Exile it and the top card of your library in a face-down pile, shuffle that
/// pile, then manifest those cards."
#[test]
fn jeskai_infiltrator() {
    let mut t = setup_and((&["Jeskai Infiltrator"], &[]), (&[], &[]), &["Hill Giant"])
        .on_top(A, &["Forest", "Hill Giant"])
        .start();
    t.attack(&["Jeskai Infiltrator"]);
    t.until(|t| t.game.step() == Step::EndCombat);
    t.resolve_all();
    let hidden: Vec<ObjectId> = (t.game.battlefield().iter().copied())
        .filter(|id| t.game.object(*id).unwrap().face_down.is_some())
        .collect();
    assert_eq!(hidden.len(), 2);
    // B doesn't know which is which, and A may look at both.
    for id in &hidden {
        let sees = |p: PlayerId| t.game.view(p).card(*id).unwrap().secret.is_some();
        assert!(sees(A) && !sees(B));
    }
    let names: std::collections::BTreeSet<&str> = hidden
        .iter()
        .map(|id| t.game.db().card(t.game.object(*id).unwrap().card).name.as_str())
        .collect();
    assert!(names.contains("Jeskai Infiltrator"));
}

/// "Put it into your library with the top six cards, shuffled": it can be drawn
/// again soon, wherever it is.
#[test]
fn triumph_of_saint_katherine() {
    let mut t = duel((&["Triumph of Saint Katherine"], &[]), (&[], &["Doom Blade"]));
    let before = t.game.player(A).library.len();
    let it = t.target("Triumph of Saint Katherine");
    t.cast(B, "Doom Blade", &[it]);
    t.resolve_all();
    assert!(!t.in_graveyard(A, "Triumph of Saint Katherine"));
    let library = &t.game.player(A).library;
    assert_eq!(library.len(), before + 1);
    let top = &library[library.len() - 7..];
    let is = |id: &ObjectId| t.game.db().card(t.game.object(*id).unwrap().card).name == "Triumph of Saint Katherine";
    assert_eq!(top.iter().filter(|id| is(id)).count(), 1);
    assert!(top.iter().all(|id| t.game.object(*id).unwrap().face_down.is_none()));
}

/// "Exile one of those piles. Search the other pile for a card."
#[test]
fn phyrexian_portal() {
    let top = ["Hill Giant", "Grizzly Bears"];
    let mut t = setup_and((&["Phyrexian Portal"], &[]), (&[], &[]), &top)
        .on_top(A, &top)
        .start();
    let before = t.game.player(A).library.len();
    t.activate(A, "Phyrexian Portal", &[Target::Player(B)]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("pick", B));
    object(&mut t, "Hill Giant");
    object(&mut t, "Grizzly Bears");
    done(&mut t);
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("choose_pile", A));
    assert!(t.game.view(A).looking_at.is_empty());
    // The pile that is chosen goes away.
    word(&mut t, SECOND);
    assert_eq!((t.asked().as_str(), t.options().len()), ("pick", 2));
    object(&mut t, "Hill Giant");
    assert!(t.holds(A, "Hill Giant"));
    assert_eq!(t.game.player(A).library.len(), before - 9);
}

// ---- Names ----

#[test]
fn cabal_therapy() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Cabal Therapy"]),
        (&[], &["Hill Giant", "Hill Giant", "Trained Armodon"]),
    );
    t.cast(A, "Cabal Therapy", &[Target::Player(B)]);
    t.resolve();
    assert_eq!(t.asked(), "choose");
    assert!(
        !t.options().contains(&Choice::Word("Forest".into())),
        "a nonland card name"
    );
    word(&mut t, "Hill Giant");
    assert_eq!(t.hand_size(B), 1);
    t.cast_by_at(A, "Cabal Therapy", "flashback", &[Target::Player(B)]);
    t.whatever();
    t.resolve();
    word(&mut t, "Trained Armodon");
    assert_eq!(t.hand_size(B), 0);
    assert!(!t.lives("Grizzly Bears") && t.in_exile("Cabal Therapy"));
}

/// "If they can't, you draw a card."
#[test]
fn brain_pry() {
    for (name, draws) in [("Hill Giant", 0), ("Grizzly Bears", 1)] {
        let mut t = setup_and(
            (&[], &["Brain Pry"]),
            (&[], &["Hill Giant", "Hill Giant"]),
            &["Grizzly Bears"],
        )
        .start();
        t.cast(A, "Brain Pry", &[Target::Player(B)]);
        t.resolve();
        word(&mut t, name);
        t.whatever();
        assert_eq!((t.hand_size(A), t.hand_size(B)), (draws, 1 + draws));
    }
}

/// Both of them name a card, and nobody can cast or play either one.
#[test]
fn null_chamber() {
    let mut t = duel(
        (&[], &["Null Chamber", "Hill Giant", "Bojuka Bog"]),
        (&[], &["Grizzly Bears"]),
    );
    t.cast(A, "Null Chamber", &[]);
    t.resolve();
    // There is only one opponent.
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("choose", A));
    assert!(!t.options().contains(&Choice::Word("Forest".into())));
    word(&mut t, "Bojuka Bog");
    assert_eq!(t.player_to_act(), B);
    word(&mut t, "Hill Giant");
    assert!(t.lives("Null Chamber"));
    let bog = t.in_hand(A, "Bojuka Bog");
    assert!(!t.castable("Hill Giant") && !t.options().contains(&Choice::PlayLand(bog)));
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.castable("Grizzly Bears"));
}

/// Every chapter adds a name, and the names from before still count.
#[test]
fn day_of_the_moon() {
    let mut t = duel(
        (&[], &["Day of the Moon"]),
        (&["Hill Giant", "Grizzly Bears", "Trained Armodon"], &[]),
    );
    let goaded = |t: &Table, name: &str| {
        let mut left = t.game.clone();
        left.take_events();
        let now = t.now(name);
        format!("{now:?}").to_lowercase().contains("goaded")
    };
    t.cast(A, "Day of the Moon", &[]);
    t.resolve();
    t.resolve();
    word(&mut t, "Hill Giant");
    assert!(goaded(&t, "Hill Giant") && !goaded(&t, "Grizzly Bears"));
    // The goaded one has to attack, and no other one does.
    t.go_to_attackers();
    let attackers = t.options().len();
    assert_eq!(
        (t.player_to_act(), attackers),
        (B, 3),
        "not done yet: {:?}",
        t.options()
    );
    t.attack_what(Target::Player(A), &["Hill Giant"]);
    assert_eq!(t.asked(), "priority");
    t.until(|t| t.asked() == "choose");
    word(&mut t, "Grizzly Bears");
    assert!(goaded(&t, "Hill Giant") && goaded(&t, "Grizzly Bears"));
    assert!(!goaded(&t, "Trained Armodon"));
}

/// "If it is, that player puts the rest of the revealed cards into their
/// graveyard and puts the card with the chosen name on top."
#[test]
fn tunnel_vision() {
    let mut t = setup_and((&[], &["Tunnel Vision", "Tunnel Vision"]), (&[], &[]), &["Hill Giant"])
        .on_top(B, &["Forest", "Swamp", "Hill Giant", "Forest"])
        .start();
    let before = t.game.player(B).library.len();
    t.cast(A, "Tunnel Vision", &[Target::Player(B)]);
    t.resolve();
    word(&mut t, "Hill Giant");
    let library = &t.game.player(B).library;
    assert_eq!((library.len(), t.game.player(B).graveyard.len()), (before - 2, 2));
    assert_eq!(t.game.name(*library.last().unwrap()), "Hill Giant");
    // Without it the library is only shuffled.
    t.cast(A, "Tunnel Vision", &[Target::Player(B)]);
    t.resolve();
    word(&mut t, "Tunnel Vision");
    assert_eq!(t.game.player(B).library.len(), before - 2);
}

/// "Exile all other cards revealed this way, and you lose 1 life for each."
#[test]
fn spoils_of_the_vault() {
    let mut t = setup_and((&[], &["Spoils of the Vault"]), (&[], &[]), &["Hill Giant"])
        .on_top(A, &["Forest", "Swamp", "Hill Giant"])
        .start();
    t.cast(A, "Spoils of the Vault", &[]);
    t.resolve();
    word(&mut t, "Hill Giant");
    assert!(t.holds(A, "Hill Giant"));
    assert_eq!((t.life(A), t.game.exile().len()), (18, 2));
}

// ---- Conspiracies and sacrifices ----

/// An opponent's effect can't take permanents this way, and their offer can't be
/// taken either.
#[test]
fn sigarda() {
    let mut t = duel(
        (&["Hill Giant"], &["Diabolic Edict", "Diabolic Edict"]),
        (&["Sigarda, Host of Herons", "Grizzly Bears"], &["Altar's Reap"]),
    );
    t.cast_and_resolve(A, "Diabolic Edict", &[Target::Player(B)]);
    assert!(t.lives("Sigarda, Host of Herons") && t.lives("Grizzly Bears"));
    t.cast(B, "Altar's Reap", &[]);
    t.whatever();
    t.resolve();
    assert_eq!(t.hand_size(B), 2);
}
