//! Cards that most Commander decks play, where a definition can be a little too simple.

use crate::gone_by_then::settle;
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn object(t: &mut Table, name: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{name} is not among {:?}", t.options())));
}
fn offers(t: &Table, name: &str) -> bool {
    let is = |c: &Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    t.options().iter().any(is)
}
/// A card in a graveyard, as a target.
fn buried(t: &Table, p: PlayerId, name: &str) -> Target {
    let named = |id: &&ObjectId| t.game.name(**id) == name;
    Target::Object(*t.game.player(p).graveyard.iter().find(named).expect("it is there"))
}

/// "The mana value of the card in your graveyard, not the creature once it's on the
/// battlefield": a Clone has mana value 4 there.
#[test]
#[ignore = "card: looks at the creature on the battlefield"]
fn reanimate_a_clone() {
    let mut s = setup_and((&[], &["Reanimate"]), (&["Ulamog's Crusher"], &[]), &["Clone"]);
    s.seat(A).graveyard = vec!["Clone".into()];
    let mut t = s.start();
    let clone = buried(&t, A, "Clone");
    t.cast(A, "Reanimate", &[clone]);
    t.resolve();
    object(&mut t, "Ulamog's Crusher");
    assert_eq!(t.all_on_field("Ulamog's Crusher").len(), 2);
    assert_eq!(t.life(A), 20 - 4);
}

/// "You gain life equal to its mana value": as the card was in the graveyard, too.
#[test]
#[ignore = "card: looks at the creature on the battlefield"]
fn others_that_reanimate() {
    for (name, life) in [("Phyrexian Delver", 20 - 4), ("Sister Hospitaller", 20 + 4)] {
        let mut s = setup_and((&[], &[name]), (&["Ulamog's Crusher"], &[]), &["Clone"]);
        s.seat(A).graveyard = vec!["Clone".into()];
        let mut t = s.start();
        t.cast(A, name, &[]);
        t.resolve();
        let clone = buried(&t, A, "Clone");
        t.submit(Choice::Target(clone));
        t.resolve();
        object(&mut t, "Ulamog's Crusher");
        assert_eq!(t.life(A), life, "{name}");
    }
}

/// "Target spell or nonland permanent an opponent controls" is about both.
#[test]
#[ignore = "card: can return the own spells too"]
fn sink_into_stupor() {
    let mut t = duel((&[], &["Grizzly Bears", "Sink into Stupor"]), (&["Hill Giant"], &[]));
    t.cast(A, "Grizzly Bears", &[]);
    t.give_priority(A);
    let id = t.in_hand(A, "Sink into Stupor");
    t.submit(Choice::Cast(id));
    let targets: Vec<Target> = t
        .options()
        .iter()
        .filter_map(|c| match c {
            Choice::Target(x) => Some(*x),
            _ => None,
        })
        .collect();
    assert_eq!(targets, [t.target("Hill Giant")]);
}

/// "If the total power of your creatures is 0 or less, Ghalta's cost remains {10}{G}{G}."
#[test]
fn ghalta_and_a_weak_friend() {
    let cost = |name: &str, friends: &[&str]| {
        let mut s = real(&[&[name, "Llanowar Elves"], friends].concat())
            .field(A, &[&["Forest"; 30], friends].concat())
            .hand(A, &[name]);
        s = s.field(B, &[]);
        let mut t = s.start();
        t.cast_and_resolve(A, name, &[]);
        t.all_on_field("Forest")
            .iter()
            .filter(|id| t.game.object(**id).unwrap().tapped)
            .count()
    };
    let ghalta = "Ghalta, Primal Hunger";
    assert_eq!(cost(ghalta, &[]), 12);
    assert_eq!(cost(ghalta, &["Grizzly Bears", "Char-Rumbler"]), 11);
    assert_eq!(cost(ghalta, &["Char-Rumbler"]), 12);
    assert_eq!(cost("The Great Henge", &["Char-Rumbler"]), 9);
    assert_eq!(cost("The Great Henge", &["Char-Rumbler", "Grizzly Bears"]), 7);
}

/// "Whenever you create a token": a copy of a permanent spell becomes a token, but nobody
/// created it (rules 111.13, 608.3f).
#[test]
#[ignore = "engine: no trigger for creating a token, only for entering"]
fn mirkwood_bats_and_a_copy() {
    let mut t = duel(
        (
            &["Mirkwood Bats"],
            &["Grizzly Bears", "Double Major", "Raise the Alarm"],
        ),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Raise the Alarm", &[]);
    assert_eq!(t.life(B), 18);
    t.cast(A, "Grizzly Bears", &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(A, "Double Major", &[spell]);
    t.resolve_all();
    assert_eq!(t.all_on_field("Grizzly Bears").len(), 2);
    assert_eq!(t.life(B), 18);
}

/// "Their first noncreature spell each turn": each opponent has a first one, and one that was
/// cast before counts.
#[test]
fn esper_sentinel() {
    let sentinel = "Esper Sentinel";
    let mut s = setup((&[], &[sentinel]), (&[], &["Opt", "Opt"])).players(3);
    s = s.hand(C, &["Opt"]);
    let mut t = s.start();
    t.cast_and_resolve(B, "Opt", &[]);
    t.whatever();
    t.cast_and_resolve(A, sentinel, &[]);
    t.cast(B, "Opt", &[]);
    assert_eq!(t.game.stack().len(), 1, "the second one of B");
    t.resolve();
    t.whatever();
    t.cast(C, "Opt", &[]);
    assert_eq!(t.game.stack().len(), 2, "the first one of C");
}

/// "Whenever a player casts their second spell each turn": two players with one spell each
/// don't make a second one.
#[test]
fn lotho() {
    let mut t = duel(
        (&["Lotho, Corrupt Shirriff"], &["Lightning Bolt", "Lightning Bolt"]),
        (&[], &["Lightning Bolt", "Lightning Bolt"]),
    );
    let target = [Target::Player(B)];
    t.cast_and_resolve(A, "Lightning Bolt", &target);
    t.cast_and_resolve(B, "Lightning Bolt", &target);
    assert_eq!(t.all_on_field("Treasure").len(), 0);
    t.cast_and_resolve(B, "Lightning Bolt", &target);
    assert_eq!(t.all_on_field("Treasure").len(), 1);
    t.cast_and_resolve(A, "Lightning Bolt", &target);
    assert_eq!(t.all_on_field("Treasure").len(), 2);
    assert!(t
        .all_on_field("Treasure")
        .iter()
        .all(|id| t.game.controller(*id) == Some(A)));
}

/// "Whenever an opponent draws their second card each turn", also if it wasn't there for the
/// first one.
#[test]
fn faerie_mastermind() {
    let mut s = setup((&[], &["Faerie Mastermind"]), (&[], &["Opt"; 3])).players(3);
    s = s.hand(C, &["Opt"; 2]);
    let mut t = s.start();
    let opt = |t: &mut Table, p| {
        t.cast(p, "Opt", &[]);
        t.resolve();
        t.whatever();
        t.game.stack().len()
    };
    assert_eq!(opt(&mut t, B), 0);
    t.cast_and_resolve(A, "Faerie Mastermind", &[]);
    assert_eq!(opt(&mut t, C), 0, "the first one of C");
    assert_eq!(opt(&mut t, B), 1, "the second one of B");
    t.resolve_all();
    assert_eq!(opt(&mut t, C), 1, "the second one of C");
    t.resolve_all();
    assert_eq!(opt(&mut t, B), 0, "the third one of B");
}

/// "Each opponent may sacrifice a permanent of their choice that shares a card type with it":
/// with what the player sacrificed, not with what the last opponent did.
#[test]
#[ignore = "engine: the opponents aren't asked"]
fn braids_asks_everybody() {
    let braids = "Braids, Arisen Nightmare";
    let mut s = setup((&[braids, "Grizzly Bears"], &[]), (&["Steel Wall", "Bone Saw"], &[]));
    s = s.players(3);
    let mut t = s.start();
    t.go_to_turn(1, Step::End);
    t.resolve();
    t.yes();
    object(&mut t, "Grizzly Bears");
    assert_eq!(t.asked_player(), B);
    t.yes();
    if t.asked() == "pick" {
        assert!(!offers(&t, "Bone Saw"));
        object(&mut t, "Steel Wall");
    }
    assert_eq!(t.asked_player(), C);
    t.yes();
    if t.asked() == "pick" {
        assert!(!offers(&t, "Bone Saw"), "a creature was sacrificed");
        object(&mut t, "Steel Wall");
    }
    t.resolve_all();
    assert_eq!(t.all_on_field("Bone Saw").len(), 2);
    assert_eq!((t.life(B), t.life(C)), (20, 20));
}

/// "For each opponent who doesn't, that player loses 2 life and you draw a card."
#[test]
#[ignore = "engine: the opponents aren't asked"]
fn braids_and_who_does_not() {
    let braids = "Braids, Arisen Nightmare";
    let field: &[&str] = &[braids, "Grizzly Bears"];
    let s = setup_and((field, &[]), (&["Hill Giant"], &[]), &["Bone Saw"]);
    let mut t = s.players(3).field(C, &["Bone Saw"]).start();
    t.go_to_turn(1, Step::End);
    t.resolve();
    t.yes();
    object(&mut t, "Grizzly Bears");
    t.yes();
    // C has no creature, whatever they say.
    if t.asked() == "may" {
        t.yes();
    }
    t.resolve_all();
    assert!(!t.lives("Hill Giant"));
    assert!(t.lives("Bone Saw"));
    assert_eq!((t.life(B), t.life(C), t.hand_size(A)), (20, 18, 1));
}

/// "You may sacrifice … If you do, …": all of the rest is about that.
#[test]
#[ignore = "card: the opponents lose life although nothing was sacrificed"]
fn braids_does_nothing() {
    let mut t = duel((&["Braids, Arisen Nightmare"], &[]), (&["Hill Giant"], &[]));
    t.go_to_turn(1, Step::End);
    t.resolve();
    t.no();
    t.resolve_all();
    assert_eq!((t.life(B), t.hand_size(A)), (20, 0));
}

/// "Each opponent sacrifices a permanent of their choice that shares a card type with it", and
/// "defending player sacrifices a creature blocking it".
#[test]
#[ignore = "engine: \"shares a type with it\" finds nothing in a sacrifice"]
fn sacrifices_that_look_at_something() {
    let mut t = duel(
        (&["Martyr's Bond", "Bone Saw"], &[]),
        (&["Hill Giant", "Steel Wall"], &["Disenchant"]),
    );
    let saw = t.target("Bone Saw");
    t.cast_and_resolve(B, "Disenchant", &[saw]);
    t.whatever();
    t.resolve_all();
    assert!(!t.lives("Steel Wall"), "their only artifact");
    assert!(t.lives("Hill Giant"));

    let mut t = duel(
        (&["Labyrinth Raptor"], &[]),
        (&["Hill Giant", "Grizzly Bears", "Air Elemental"], &[]),
    );
    t.attack(&["Labyrinth Raptor"]);
    t.block(&[
        ("Hill Giant", "Labyrinth Raptor"),
        ("Grizzly Bears", "Labyrinth Raptor"),
    ]);
    t.until(|t| !t.game.stack().is_empty());
    t.resolve();
    assert!(!offers(&t, "Air Elemental"), "it doesn't block");
    object(&mut t, "Hill Giant");
    assert!(!t.lives("Hill Giant"));
}

/// "If the equipped creature leaves the battlefield, no token is created. If Helm of the Host
/// leaves, a token will be created of the creature it last equipped", even if that is gone too.
#[test]
fn helm_of_the_host() {
    let helm = "Helm of the Host";
    for (gone, copies) in [(&["Hill Giant"][..], 0), (&[helm], 1), (&[helm, "Hill Giant"], 1)] {
        let mut t = duel(
            (&[helm, "Hill Giant"], &[]),
            (&[], &["Swords to Plowshares", "Disenchant"]),
        );
        let giant = t.target("Hill Giant");
        t.activate(A, helm, &[giant]);
        t.resolve_all();
        t.until(|t| !t.game.stack().is_empty());
        for name in gone {
            let at = t.target(name);
            let spell = if *name == helm {
                "Disenchant"
            } else {
                "Swords to Plowshares"
            };
            t.cast(B, spell, &[at]);
            t.resolve();
        }
        t.resolve();
        let giants = 1 - usize::from(gone.contains(&"Hill Giant")) + copies;
        assert_eq!(t.all_on_field("Hill Giant").len(), giants, "{gone:?}");
    }
}

/// "If the entering creature is put into your graveyard while the ability is on the stack, you
/// won't draw a card."
#[test]
fn guardian_project() {
    for in_time in [true, false] {
        let mut t = duel((&["Guardian Project"], &["Hill Giant"]), (&[], &["Murder"]));
        t.cast(A, "Hill Giant", &[]);
        t.resolve();
        assert_eq!(t.game.stack().len(), 1);
        if in_time {
            let giant = t.target("Hill Giant");
            t.cast(B, "Murder", &[giant]);
            t.resolve();
        }
        t.resolve();
        assert_eq!(t.hand_size(A), 1 - usize::from(in_time));
    }
}

/// "Exotic Orchard can't be tapped for colorless mana."
#[test]
fn exotic_orchard() {
    let made = |theirs: &str| {
        let s = real(&["Exotic Orchard", "Wastes", "Reflecting Pool"]);
        let mut t = s.field(A, &["Exotic Orchard"]).field(B, &[theirs]).start();
        let mut colors = vec![];
        for c in t.options() {
            if let Choice::TapForMana { mana, .. } = c {
                colors.push(mana.0);
            }
        }
        t.whatever();
        colors
    };
    let nothing: [[u32; 6]; 0] = [];
    assert_eq!(made("Wastes"), nothing);
    assert_eq!(made("Reflecting Pool"), nothing);
    assert_eq!(made("Forest"), [[0, 0, 0, 0, 1, 0]]);
}

/// "Put a burden counter on it, then draw a card for each": with the counters that it had when
/// it left.
#[test]
fn the_one_ring_leaves() {
    let ring = "The One Ring";
    let mut t = duel((&[ring], &[]), (&[], &["Boomerang"]));
    t.activate(A, ring, &[]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    let hand = t.hand_size(A);
    t.activate(A, ring, &[]);
    let at = t.target(ring);
    t.cast(B, "Boomerang", &[at]);
    t.resolve_all();
    // The ring is in the hand again.
    assert_eq!(t.hand_size(A), hand + 1 + 1);
    settle(&mut t);
}
