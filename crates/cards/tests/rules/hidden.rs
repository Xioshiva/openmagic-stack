//! Real cards that are exiled face down, and hideaway.

use crate::real::*;
use crate::table::*;
use rules_core::*;

type Side<'a> = (&'a [&'a str], &'a [&'a str]);

/// Like `duel`, with these cards on top of the library of `p`.
fn start(a: Side, b: Side, p: PlayerId, on_top: &[&str]) -> Table {
    let s = real(&[a.0, a.1, b.0, b.1, on_top].concat());
    let s = s
        .field(A, &lands_and(a.0))
        .hand(A, a.1)
        .field(B, &lands_and(b.0))
        .hand(B, b.1);
    s.library_size(p, 20).on_top(p, on_top).start()
}
/// The name printed on it, also if it is face down.
fn printed(t: &Table, id: ObjectId) -> &str {
    &t.game.db().card(t.game.object(id).unwrap().card).name
}
fn hand(t: &Table, p: PlayerId) -> Vec<String> {
    let mut all: Vec<_> = t
        .game
        .player(p)
        .hand
        .iter()
        .map(|id| t.game.name(*id).to_string())
        .collect();
    all.sort();
    all
}
fn exiled(t: &Table, name: &str) -> ObjectId {
    *t.game.exile().iter().find(|id| printed(t, **id) == name).unwrap()
}
/// Who may look at this card in exile.
fn who_sees(t: &Table, name: &str) -> Vec<PlayerId> {
    let id = exiled(t, name);
    let sees = |p: &PlayerId| t.game.view(*p).card(id).unwrap().secret.is_some();
    [A, B].into_iter().filter(sees).collect()
}
/// Starts to cast this card from wherever it may be cast.
fn cast_it(t: &mut Table, name: &str) {
    let is = |c: &&Choice| match c {
        Choice::Cast(x) => printed(t, *x) == name,
        Choice::CastAs { object, .. } => printed(t, *object) == name,
        _ => false,
    };
    let c = t.options().iter().find(is).unwrap().clone();
    t.submit(c);
}
fn choose(t: &mut Table, name: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).unwrap().clone();
    t.submit(c);
}

/// No player sees the card before it is in the hand. A discarded card goes to exile
/// face up.
#[test]
fn necropotence() {
    let mut t = start(
        (&["Necropotence"], &["Hill Giant"]),
        (&[], &["Mind Rot"]),
        A,
        &["Serra Angel"],
    );
    t.to(Step::PrecombatMain);
    t.activate(A, "Necropotence", &[]);
    t.resolve();
    assert_eq!((t.life(A), who_sees(&t, "Serra Angel")), (19, vec![]));
    let before = hand(&t, A);
    t.go_to_turn(1, Step::End);
    t.until(|t| hand(t, A).len() > before.len());
    assert!(hand(&t, A).contains(&"Serra Angel".to_string()));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Mind Rot", &[Target::Player(A)]);
    t.until(|t| t.asked() == "priority" && t.game.stack().is_empty());
    assert!(t.game.object(exiled(&t, "Hill Giant")).unwrap().face_down.is_none());
}

/// Each player gets their own hand back at the next end step, and discards the other.
#[test]
fn memory_jar() {
    let mut t = start((&["Memory Jar"], &["Hill Giant"]), (&[], &["Serra Angel"]), A, &[]);
    t.to(Step::PrecombatMain);
    let old = [hand(&t, A), hand(&t, B)];
    t.activate(A, "Memory Jar", &[]);
    t.resolve();
    assert!(who_sees(&t, "Hill Giant").is_empty() && who_sees(&t, "Serra Angel").is_empty());
    assert_eq!((hand(&t, A).len(), hand(&t, B).len()), (7, 7));
    t.go_to_turn(1, Step::End);
    t.until(|t| hand(t, A) == old[0] && hand(t, B) == old[1]);
    assert_eq!(t.game.player(A).graveyard.len(), 7 + 1);
    assert_eq!(t.game.player(B).graveyard.len(), 7);
}

/// As many cards come from the library as go there.
#[test]
fn scroll_rack() {
    let mut t = start(
        (&["Scroll Rack"], &["Hill Giant", "Shock", "Serra Angel"]),
        (&[], &[]),
        A,
        &["Divination", "Giant Growth", "Llanowar Elves"],
    );
    t.to(Step::PrecombatMain);
    t.activate(A, "Scroll Rack", &[]);
    t.until(|t| t.asked() != "priority");
    for name in ["Hill Giant", "Shock"] {
        choose(&mut t, name);
    }
    t.submit(Choice::Done);
    t.whatever();
    let mine = hand(&t, A);
    assert!(mine.contains(&"Divination".to_string()) && mine.contains(&"Giant Growth".to_string()));
    assert!(mine.contains(&"Serra Angel".to_string()) && !mine.contains(&"Shock".to_string()));
    let library = &t.game.player(A).library;
    let mut top: Vec<_> = library[library.len() - 3..].iter().map(|id| t.game.name(*id)).collect();
    top[1..].sort();
    assert_eq!(top, ["Llanowar Elves", "Hill Giant", "Shock"]);
}

/// The card stays in exile while its owner is too weak. The land is played as a land,
/// a spell without paying.
#[test]
fn mosswort_bridge() {
    for (big, hidden) in [(false, "Serra Angel"), (true, "Serra Angel"), (true, "Dryad Arbor")] {
        let field: &[&str] = if big {
            &["Colossal Dreadmaw", "Colossal Dreadmaw"]
        } else {
            &["Hill Giant"]
        };
        let mut t = start(
            (field, &["Mosswort Bridge", "Serra Angel", "Dryad Arbor"]),
            (&[], &[]),
            A,
            &["Shock", hidden, "Shock", "Shock"],
        );
        t.to(Step::PrecombatMain);
        let land = t.in_hand(A, "Mosswort Bridge");
        t.submit(Choice::PlayLand(land));
        t.resolve();
        choose(&mut t, hidden);
        assert_eq!(who_sees(&t, hidden), [A]);
        t.go_to_turn(3, Step::PrecombatMain);
        let c = t.activations("Mosswort Bridge").last().unwrap().clone();
        t.submit(c);
        t.whatever();
        t.resolve();
        t.whatever();
        t.resolve_all();
        assert_eq!(t.lives(hidden), big);
    }
}

/// The hideaway of old cards says that they enter tapped as well. The card goes to the
/// hand when the creature dies.
#[test]
fn watcher_for_tomorrow() {
    let mut t = start(
        (&[], &["Watcher for Tomorrow"]),
        (&[], &["Shock"]),
        A,
        &["Divination", "Hill Giant", "Serra Angel", "Giant Growth"],
    );
    t.to(Step::PrecombatMain);
    t.cast(A, "Watcher for Tomorrow", &[]);
    t.resolve();
    assert!(t.object("Watcher for Tomorrow").tapped);
    t.resolve();
    choose(&mut t, "Hill Giant");
    let it = t.target("Watcher for Tomorrow");
    t.cast_and_resolve(B, "Shock", &[it]);
    t.resolve_all();
    assert!(hand(&t, A).contains(&"Hill Giant".to_string()));
}

/// Somebody else's card, cast with any mana. Its owner never sees it before, and a land
/// can't be played.
#[test]
fn gonti() {
    for hidden in ["Serra Angel", "Island"] {
        let mut t = start(
            (&["Swamp"], &["Gonti, Lord of Luxury"]),
            (&[], &["Shock", "Serra Angel"]),
            B,
            &["Shock", hidden],
        );
        t.to(Step::PrecombatMain);
        t.cast(A, "Gonti, Lord of Luxury", &[]);
        t.resolve();
        t.until(|t| t.options().contains(&Choice::Target(Target::Player(B))) || t.asked() == "priority");
        if t.asked() != "priority" {
            t.submit(Choice::Target(Target::Player(B)));
        }
        t.resolve();
        choose(&mut t, hidden);
        t.whatever();
        assert_eq!(who_sees(&t, hidden), [A]);
        t.go_to_turn(3, Step::PrecombatMain);
        let id = exiled(&t, hidden);
        let mine = t.game.view(A).casting.iter().any(|w| w.object == id);
        assert_eq!(mine, hidden == "Serra Angel");
        assert!(!t.options().contains(&Choice::PlayLand(id)));
        if mine {
            cast_it(&mut t, hidden);
            t.whatever();
            t.resolve_all();
            assert_eq!(t.now(hidden).controller, A);
        }
    }
}

/// Without bargain, or if the card costs too much or isn't cast, it goes to the hand.
#[test]
fn beseech_the_mirror() {
    for (bargain, found, cast) in [
        (true, "Hill Giant", true),
        (true, "Colossal Dreadmaw", false),
        (false, "Hill Giant", false),
    ] {
        let hand_of_a: &[&str] = &["Beseech the Mirror", "Hill Giant", "Colossal Dreadmaw"];
        let mut t = start(
            (&["Memory Jar"], hand_of_a),
            (&[], &[]),
            A,
            &["Hill Giant", "Colossal Dreadmaw"],
        );
        t.to(Step::PrecombatMain);
        let before = hand(&t, A).len();
        t.give_priority(A);
        let id = t.in_hand(A, "Beseech the Mirror");
        t.submit(Choice::Cast(id));
        while t.asked() != "priority" {
            let jar = t
                .options()
                .iter()
                .find(|c| matches!(c, Choice::Object(id) if t.game.name(*id) == "Memory Jar"));
            let c = match jar.cloned() {
                Some(jar) if bargain => jar,
                _ if t.options().contains(&Choice::Yes) && !bargain => Choice::No,
                _ if t.options().contains(&Choice::Done) && !bargain => Choice::Done,
                _ => t.options()[0].clone(),
            };
            t.submit(c);
        }
        assert_eq!(t.lives("Memory Jar"), !bargain);
        t.resolve();
        choose(&mut t, found);
        t.whatever();
        t.resolve_all();
        assert_eq!(t.lives(found), cast, "{found}");
        assert_eq!(hand(&t, A).len(), before - 1 + usize::from(!cast));
        assert!(!t.game.exile().iter().any(|id| printed(&t, *id) == found));
    }
}

/// The cards go to the hand after the hand was discarded and the creature sacrificed.
#[test]
fn bomat_courier() {
    let mut t = start(
        (&["Bomat Courier"], &["Shock"]),
        (&[], &["Serra Angel"]),
        A,
        &["Serra Angel"],
    );
    t.attack(&["Bomat Courier"]);
    t.resolve();
    assert!(who_sees(&t, "Serra Angel").is_empty());
    t.activate(A, "Bomat Courier", &[]);
    t.whatever();
    t.resolve();
    assert_eq!(hand(&t, A), ["Serra Angel"]);
}

/// A creature enters when it dies. Another card stays in exile face up.
#[test]
fn clone_shell() {
    for hidden in ["Serra Angel", "Divination"] {
        let mut t = start(
            (&[], &["Clone Shell", "Serra Angel", "Divination"]),
            (&[], &["Shock"]),
            A,
            &["Shock", hidden],
        );
        t.to(Step::PrecombatMain);
        t.cast(A, "Clone Shell", &[]);
        t.resolve();
        t.resolve();
        choose(&mut t, hidden);
        t.whatever();
        assert_eq!(who_sees(&t, hidden), [A]);
        let it = t.target("Clone Shell");
        t.cast_and_resolve(B, "Shock", &[it]);
        t.resolve_all();
        match hidden {
            "Serra Angel" => assert!(t.lives(hidden)),
            _ => assert!(t.game.object(exiled(&t, hidden)).unwrap().face_down.is_none()),
        }
    }
}
