//! Real cards that copy spells, abilities and permanents, or counter abilities.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Cards in both libraries, so that turns can pass.
fn long(a: (&[&str], &[&str]), b: (&[&str], &[&str])) -> Table {
    setup(a, b).library_size(A, 20).library_size(B, 20).start()
}
/// Chooses the object with this name for whatever is asked now.
fn pick(t: &mut Table, name: &str) {
    let id = t.on_field(name);
    let is = |c: &&Choice| matches!(c, Choice::Object(o) if *o == id);
    let c = t.options().iter().find(is).unwrap().clone();
    t.submit(c);
}
/// Everybody passes until something is asked or the stack is empty.
fn until_asked(t: &mut Table, kind: &str) {
    t.until(|t| t.asked() == kind);
}
fn tokens(t: &Table, name: &str) -> Vec<ObjectId> {
    let token = |id: &ObjectId| t.game.object(*id).unwrap().token;
    t.all_on_field(name).into_iter().filter(token).collect()
}

/// Spark Double enters with a counter that depends on what it is then, and is
/// not legendary.
#[test]
fn spark_double() {
    let mut t = duel((&["Kiki-Jiki, Mirror Breaker"], &["Spark Double"]), (&[], &[]));
    t.cast(A, "Spark Double", &[]);
    until_asked(&mut t, "choose_copy");
    pick(&mut t, "Kiki-Jiki, Mirror Breaker");
    t.resolve_all();
    let all = t.all_on_field("Kiki-Jiki, Mirror Breaker");
    assert_eq!(all.len(), 2);
    let count = |id: &ObjectId, kind: &str| t.game.object(*id).unwrap().counters.get(kind).copied().unwrap_or(0);
    assert_eq!((count(&all[0], "+1/+1"), count(&all[1], "+1/+1")), (0, 1));
    assert_eq!(count(&all[1], "loyalty"), 0);
}

/// The same with a planeswalker: a loyalty counter more than it says there.
#[test]
fn spark_double_as_a_planeswalker() {
    let mut t = duel((&["Saheeli Rai"], &["Spark Double"]), (&[], &[]));
    t.cast(A, "Spark Double", &[]);
    until_asked(&mut t, "choose_copy");
    pick(&mut t, "Saheeli Rai");
    t.resolve_all();
    let all = t.all_on_field("Saheeli Rai");
    let count = |id: &ObjectId, kind: &str| t.game.object(*id).unwrap().counters.get(kind).copied().unwrap_or(0);
    assert_eq!((count(&all[1], "loyalty"), count(&all[1], "+1/+1")), (4, 0));
}

/// A shield counter only for a copy of your own creature.
#[test]
fn undercover_operative() {
    for (mine, shields) in [(true, 1), (false, 0)] {
        let (a, b): (&[&str], &[&str]) = if mine {
            (&["Hill Giant"], &[])
        } else {
            (&[], &["Hill Giant"])
        };
        let mut t = duel((a, &["Undercover Operative"]), (b, &[]));
        t.cast(A, "Undercover Operative", &[]);
        until_asked(&mut t, "choose_copy");
        pick(&mut t, "Hill Giant");
        t.resolve_all();
        let new = *t.all_on_field("Hill Giant").iter().max().unwrap();
        let o = t.game.object(new).unwrap();
        assert_eq!(o.counters.get("shield").copied().unwrap_or(0), shields);
    }
}

/// Vesuva enters tapped, but only as a copy.
#[test]
fn vesuva() {
    let mut t = duel((&["Reliquary Tower"], &["Vesuva"]), (&[], &[]));
    t.give_priority(A);
    let is = |c: &&Choice| matches!(c, Choice::PlayLand { .. });
    let land = t.options().iter().find(is).unwrap().clone();
    t.submit(land);
    pick(&mut t, "Reliquary Tower");
    let new = *t.all_on_field("Reliquary Tower").iter().max().unwrap();
    assert!(t.game.object(new).unwrap().tapped);
}

/// Stifle for the trigger of Elvish Visionary.
#[test]
fn stifle() {
    let mut t = duel((&[], &["Elvish Visionary"]), (&[], &["Stifle"]));
    let before = t.hand_size(A);
    t.cast(A, "Elvish Visionary", &[]);
    t.resolve();
    let ability = t.game.stack()[0].id;
    t.cast(B, "Stifle", &[Target::Object(ability)]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), before - 1);
}

/// "If a permanent's ability is countered this way, destroy that permanent."
#[test]
fn green_slime() {
    let mut t = duel((&["Staff of Nin"], &[]), (&[], &["Green Slime"]));
    t.activate(A, "Staff of Nin", &[Target::Player(B)]);
    t.whatever();
    let ability = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Green Slime", &[]);
    until_asked(&mut t, "choose_target");
    t.submit(Choice::Target(ability));
    t.resolve_all();
    assert!(!t.lives("Staff of Nin"));
    assert_eq!(t.life(B), 20);
}

/// Siren Stormtamer counters only what targets you or a creature of yours.
#[test]
fn siren_stormtamer() {
    let mut t = duel((&["Hill Giant"], &["Shock", "Shock"]), (&["Siren Stormtamer"], &[]));
    let giant = t.target("Hill Giant");
    t.cast(A, "Shock", &[giant]);
    t.give_priority(B);
    assert!(t.activations("Siren Stormtamer").is_empty());
    t.resolve_all();
    t.cast(A, "Shock", &[Target::Player(B)]);
    let shock = t.game.stack()[0].id;
    t.activate(B, "Siren Stormtamer", &[Target::Object(shock)]);
    t.resolve_all();
    assert_eq!(t.life(B), 20);
}

/// The spell targets the creature, and Loki takes that one.
#[test]
fn loki_god_of_lies() {
    let mut t = duel((&["Loki, God of Lies"], &["Giant Growth"]), (&["Hill Giant"], &[]));
    let giant = t.target("Hill Giant");
    t.cast(A, "Giant Growth", &[giant]);
    t.resolve_all();
    assert_eq!(t.game.controller(t.on_field("Hill Giant")), Some(A));
    assert!(t.now("Hill Giant").has(&Keyword::Haste));
}

/// "Each other player copies that spell", also when an opponent casts it.
#[test]
fn hive_mind() {
    let mut t = long((&["Hive Mind"], &[]), (&[], &["Lava Spike"]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Lava Spike", &[Target::Player(A)]);
    until_asked(&mut t, "new_target");
    assert_eq!(t.player_to_act(), A);
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (17, 17));
}

/// The kicked Rite of Replication creates five tokens instead of one.
#[test]
fn rite_of_replication() {
    let mut t = real(&["Rite of Replication", "Hill Giant", "Island"])
        .field(A, &["Island"; 9])
        .field(B, &["Hill Giant"])
        .hand(A, &["Rite of Replication"])
        .start();
    let giant = t.target("Hill Giant");
    t.give_priority(A);
    assert!(t.castable("Rite of Replication"));
    t.cast(A, "Rite of Replication", &[]);
    t.yes();
    t.submit(Choice::Target(giant));
    t.whatever();
    t.resolve_all();
    assert_eq!(tokens(&t, "Hill Giant").len(), 5);
}

/// The copies attack too, and all of them are gone after combat.
#[test]
fn mirror_style_master() {
    let mut t = duel(
        (
            &[
                "Mirror-Style Master",
                "Hill Giant",
                "Grizzly Bears",
                "Bonesplitter",
                "Leonin Scimitar",
            ],
            &[],
        ),
        (&[], &[]),
    );
    t.to(Step::PrecombatMain);
    for (name, on) in [("Hill Giant", "Bonesplitter"), ("Grizzly Bears", "Leonin Scimitar")] {
        let to = t.target(name);
        t.activate(A, on, &[to]);
        t.whatever();
        t.resolve_all();
    }
    t.go_to_attackers();
    t.attack(&["Mirror-Style Master", "Hill Giant", "Grizzly Bears"]);
    t.resolve_all();
    let all = [tokens(&t, "Hill Giant"), tokens(&t, "Grizzly Bears")].concat();
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|id| t.game.object(*id).unwrap().tapped));
    t.to(Step::PostcombatMain);
    assert!(tokens(&t, "Hill Giant").is_empty() && tokens(&t, "Grizzly Bears").is_empty());
}

/// "That creature" as it was on the battlefield: the token copies the Hill Giant
/// that the Clone was, not the Clone in exile.
#[test]
fn nightmare_shepherd() {
    let mut t = duel(
        (&["Nightmare Shepherd"], &["Clone", "Shock", "Shock"]),
        (&["Hill Giant"], &[]),
    );
    t.cast(A, "Clone", &[]);
    until_asked(&mut t, "choose_copy");
    pick(&mut t, "Hill Giant");
    t.resolve_all();
    let clone = *t.all_on_field("Hill Giant").iter().max().unwrap();
    t.cast_and_resolve(A, "Shock", &[Target::Object(clone)]);
    t.cast(A, "Shock", &[Target::Object(clone)]);
    t.until(|t| t.asked() == "may");
    t.yes();
    t.resolve_all();
    let new = tokens(&t, "Hill Giant");
    assert_eq!(new.len(), 1);
    assert_eq!(t.game.characteristics(new[0]).unwrap().power, Some(1));
}

/// The new target has to be another one that is legal, and there is only one.
#[test]
fn deflection() {
    let mut t = long((&[], &["Deflection"]), (&[], &["Shock"]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Shock", &[Target::Player(A)]);
    let shock = t.game.stack()[0].id;
    t.cast(A, "Deflection", &[Target::Object(shock)]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 18));
}
