//! Cards that are played least, whose definitions were written by hand, against
//! their rulings.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn offered(t: &Table) -> Vec<String> {
    t.options().iter().map(|c| t.game.describe(c)).collect()
}

fn says(t: &Table, text: &str) -> bool {
    offered(t).iter().any(|o| o.contains(text))
}

fn pick(t: &mut Table, text: &str) {
    let at = offered(t).iter().position(|o| o.contains(text));
    let at = at.unwrap_or_else(|| panic!("{text}: {} {:?}", t.asked(), offered(t)));
    t.submit(t.options()[at].clone());
}

/// Answers every question with the first of these texts that is offered, or
/// else with nothing at all, until the stack is empty.
fn answer(t: &mut Table, texts: &[&str]) {
    for _ in 0..300 {
        if t.has_priority() && t.game.stack().is_empty() {
            return;
        }
        let all = offered(t);
        let c = match texts.iter().find_map(|x| all.iter().position(|o| o.contains(x))) {
            _ if t.has_priority() => Choice::Pass,
            Some(at) => t.options()[at].clone(),
            None if t.options().contains(&Choice::Done) => Choice::Done,
            None if t.options().contains(&Choice::No) => Choice::No,
            None => t.options()[0].clone(),
        };
        t.submit(c);
    }
    panic!("no end: {:?}", t.kind());
}

fn cast_x(t: &mut Table, name: &str, x: u32, targets: &[Target]) {
    let mut targets = targets.iter();
    let id = t.in_hand(A, name);
    t.submit(Choice::Cast(id));
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_x" => Choice::Number(x),
            "choose_target" => targets.next().map_or(Choice::Done, |t| Choice::Target(*t)),
            "pay_mana" => Choice::AutoPay,
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
}

/// What this creature could block now.
fn blockable(t: &mut Table, blocker: &str) -> Vec<String> {
    t.until(|t| t.asked() == "declare_blockers" || t.game.step() == Step::PostcombatMain);
    let it = t.on_field(blocker);
    let one = |c: &Choice| match c {
        Choice::Block { blocker, attacker } if *blocker == it => Some(t.game.name(*attacker).to_string()),
        _ => None,
    };
    let mut all: Vec<String> = t.options().iter().filter_map(one).collect();
    all.sort();
    all
}

/// As though it had shadow, and as though the other one had none: once the
/// blocker has shadow itself, these are no longer the same.
#[test]
#[ignore = "card: it blocks as if it had shadow, not as if the others had none"]
fn blocking_shadows_with_shadow() {
    let (bears, soldier) = ("Grizzly Bears", "Soltari Foot Soldier");
    let cases = [
        ("Heartwood Dryad", false, vec![bears, soldier]),
        ("Wall of Diffusion", true, vec![soldier]),
        ("Aetherflame Wall", false, vec![bears, soldier]),
        ("Aetherflame Wall", true, vec![]),
        ("Craw Wurm", false, vec![bears, soldier]),
        ("Craw Wurm", true, vec![]),
    ];
    for (blocker, shadow, expected) in cases {
        let mut t = duel((&[bears, soldier], &["Shadow Rift"]), (&[blocker], &["Aether Web"]));
        let it = t.target(blocker);
        if blocker == "Craw Wurm" {
            t.cast_and_resolve(B, "Aether Web", &[it]);
            t.give_priority(A);
        }
        if shadow {
            t.cast_and_resolve(A, "Shadow Rift", &[it]);
        }
        t.attack(&[bears, soldier]);
        assert_eq!(blockable(&mut t, blocker), expected, "{blocker} {shadow}");
    }
}

/// One that can't be destroyed is not one that they can destroy.
#[test]
#[ignore = "card: one that can't be destroyed can be chosen"]
fn the_least_power_and_an_indestructible_creature() {
    for name in ["Drop of Honey", "Porphyry Nodes"] {
        for alone in [false, true] {
            let mut field = vec![name, "Darksteel Myr", "Grizzly Bears"];
            if !alone {
                field.push("Ornithopter");
            }
            let mut t = setup((&field, &[]), (&[], &[])).start();
            t.go_to_turn(3, Step::Upkeep);
            finish(&mut t, true);
            assert!(!t.lives("Ornithopter") && t.lives("Darksteel Myr"), "{name}");
            assert!(t.lives("Grizzly Bears") && t.lives(name), "{name}");
        }
    }
}

#[test]
#[ignore = "card: they can be chosen"]
fn lands_that_cant_be_destroyed() {
    let mut s = setup((&[], &["Burning of Xinye"]), (&["Darksteel Citadel"], &[]));
    s.seat(B).battlefield = ["Darksteel Citadel", "Forest", "Forest", "Forest", "Forest"]
        .map(String::from)
        .into();
    let mut t = s.start();
    t.cast(A, "Burning of Xinye", &[Target::Player(B)]);
    finish(&mut t, true);
    assert_eq!((mine(&t, B, "Forest"), mine(&t, B, "Darksteel Citadel")), (0, 1));
}

#[test]
#[ignore = "card: one that can't be destroyed can be the random one"]
fn haphazard_bombardment() {
    for seed in 1..8 {
        let mut s = setup(
            (&[], &["Haphazard Bombardment"]),
            (&["Darksteel Citadel", "Darksteel Myr", "Ornithopter"], &[]),
        );
        s.seat(B).battlefield = ["Darksteel Citadel", "Darksteel Myr", "Ornithopter", "Forest"]
            .map(String::from)
            .into();
        let mut t = s.start_with(seed);
        t.cast(A, "Haphazard Bombardment", &[]);
        finish(&mut t, true);
        assert_eq!(counters(&t, "Darksteel Myr", "aim"), 1);
        t.to(Step::End);
        finish(&mut t, true);
        assert_eq!(mine(&t, B, "Ornithopter") + mine(&t, B, "Forest"), 1, "{seed}");
    }
}

/// It is 0/0 if no creature card turned up, and 1/1 again from its untap step on.
#[test]
fn amplifire() {
    let mut t = setup((&["Amplifire"], &[]), (&[], &[])).start();
    t.go_to_turn(3, Step::Upkeep);
    finish(&mut t, true);
    assert!(!t.lives("Amplifire"));
    assert_eq!(t.game.player(A).library.len(), 10);

    let s = setup_and((&["Amplifire"], &[]), (&[], &[]), &["Craw Wurm"]);
    let mut t = s.library_size(A, 20).on_top(A, &["Forest", "Craw Wurm"]).start();
    t.go_to_turn(3, Step::Upkeep);
    finish(&mut t, true);
    assert_eq!(t.pt("Amplifire"), (12, 8));
    t.go_to_turn(4, Step::End);
    assert_eq!(t.pt("Amplifire"), (12, 8));
    t.go_to_turn(5, Step::Upkeep);
    assert_eq!(t.pt("Amplifire"), (1, 1));
}

/// It is still in the hand or the graveyard while it enters, and is not one of
/// the "other" cards there.
#[test]
#[ignore = "card: it can reveal or exile itself"]
fn not_itself_as_it_enters() {
    let mut t = duel(
        (&[], &["Through the Breach", "Arsenal Thresher", "Ornithopter"]),
        (&[], &[]),
    );
    t.cast(A, "Through the Breach", &[]);
    answer(&mut t, &["Arsenal Thresher", "Ornithopter", "Yes"]);
    assert_eq!(counters(&t, "Arsenal Thresher", "+1/+1"), 1);

    let mut s = setup_and(
        (&[], &["Reanimate"]),
        (&[], &[]),
        &["Sutured Ghoul", "Craw Wurm", "Grizzly Bears"],
    );
    s.seat(A).graveyard = ["Grizzly Bears", "Sutured Ghoul", "Craw Wurm"].map(String::from).into();
    let mut t = s.start();
    let ghoul = dead(&t, A, "Sutured Ghoul");
    t.cast(A, "Reanimate", &[ghoul]);
    answer(&mut t, &["Sutured Ghoul", "Craw Wurm", "Grizzly Bears"]);
    assert_eq!(t.pt("Sutured Ghoul"), (8, 6));
}

/// If it is gone, the Aura must be able to enchant it as it last was.
#[test]
#[ignore = "engine: nothing could enchant what is no longer on the battlefield"]
fn auratouched_mage() {
    for gone in [false, true] {
        let s = setup_and(
            (&[], &["Auratouched Mage", "Murder"]),
            (&[], &[]),
            &["Rancor", "Spreading Seas"],
        );
        let mut t = s.on_top(A, &["Spreading Seas", "Rancor"]).start();
        t.cast(A, "Auratouched Mage", &[]);
        t.resolve();
        let it = t.target("Auratouched Mage");
        if gone {
            t.cast(A, "Murder", &[it]);
            t.resolve();
        }
        t.resolve();
        answer(&mut t, &["Spreading Seas", "Rancor"]);
        assert_eq!((t.holds(A, "Rancor"), t.lives("Rancor")), (gone, !gone));
    }
}

/// 3 damage to its controller and 3 damage to you, also if that is the same
/// player.
#[test]
#[ignore = "card: it deals damage only once if both are the same player"]
fn bellowing_fiend() {
    for (whose, lives) in [(A, (14, 20)), (B, (17, 17))] {
        let (a, b): (&[&str], &[&str]) = match whose == A {
            true => (&["Bellowing Fiend", "Ulvenwald Tracker", "Craw Wurm"], &[]),
            false => (&["Bellowing Fiend", "Ulvenwald Tracker"], &["Craw Wurm"]),
        };
        let mut t = duel((a, &[]), (b, &[]));
        let both = [t.target("Bellowing Fiend"), t.target("Craw Wurm")];
        t.activate(A, "Ulvenwald Tracker", &both);
        finish(&mut t, true);
        assert_eq!((t.life(A), t.life(B)), lives);
    }
}

/// Cards come back under their owner's control, or that of the player who is
/// told to put them there.
#[test]
fn back_to_their_owners() {
    let s = setup_and(
        (&[], &["Blessed Reincarnation"]),
        (&["Grizzly Bears"], &[]),
        &["Craw Wurm"],
    );
    let mut t = s.on_top(B, &["Forest", "Craw Wurm"]).start();
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Blessed Reincarnation", &[bears]);
    finish(&mut t, true);
    assert!(t.in_exile("Grizzly Bears") && mine(&t, B, "Craw Wurm") == 1);

    let mut s = setup_and(
        (&[], &["Pyrrhic Revival"]),
        (&[], &[]),
        &["Craw Wurm", "Hill Giant", "Savannah Lions"],
    );
    s.seat(A).graveyard = vec!["Craw Wurm".into()];
    s.seat(B).graveyard = vec!["Hill Giant".into(), "Savannah Lions".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Pyrrhic Revival", &[]);
    assert_eq!((mine(&t, A, "Craw Wurm"), mine(&t, B, "Hill Giant")), (1, 1));
    assert_eq!((t.pt("Craw Wurm"), t.pt("Hill Giant")), ((5, 3), (2, 2)));
    assert!(t.in_graveyard(B, "Savannah Lions"));

    let mut t = duel(
        (&["Magnanimous Magistrate"], &["Act of Treason", "Murder"]),
        (&["Grizzly Bears"], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Act of Treason", &[bears]);
    t.cast(A, "Murder", &[bears]);
    finish(&mut t, true);
    assert_eq!(mine(&t, B, "Grizzly Bears"), 1);
    assert_eq!(counters(&t, "Magnanimous Magistrate", "reprieve"), 3);

    for top in ["Hill Giant", "Forest"] {
        let s = setup_and((&["Game Preserve"], &[]), (&[], &[]), &["Craw Wurm", top]);
        let mut t = s.on_top(A, &["Craw Wurm"]).on_top(B, &["Pebble", top]).start();
        t.go_to_turn(3, Step::Upkeep);
        finish(&mut t, true);
        let both = usize::from(top != "Forest");
        assert_eq!((mine(&t, A, "Craw Wurm"), mine(&t, B, "Hill Giant")), (both, both));
    }
}

/// Each player sacrifices up to five permanents of their own, the same one never
/// for two types.
#[test]
#[ignore = "card: nobody but the caster sacrifices anything"]
fn release() {
    let field = ["Ornithopter", "Howling Mine", "Forest"];
    let mut s = setup((&["Craw Wurm", "Hill Giant"], &["Catch // Release"]), (&field, &[]));
    s.seat(B).battlefield = field.map(String::from).into();
    let mut t = s.start();
    t.cast_by(A, "Release", "");
    answer(&mut t, &["Howling Mine", "Hill Giant", "Plains"]);
    assert!(!t.lives("Ornithopter") && !t.lives("Howling Mine"));
    assert_eq!((mine(&t, A, "Plains"), mine(&t, B, "Forest")), (7, 0));
    assert!(t.lives("Craw Wurm") && !t.lives("Hill Giant"));
}

/// They have to choose as many as possible, and so can't take the artifact
/// creature as their artifact and then have no other creature.
#[test]
#[ignore = "engine: the types are chosen one after the other"]
fn as_many_as_possible() {
    let mut t = duel((&[], &["Catch // Release"]), (&["Ornithopter", "Howling Mine"], &[]));
    t.cast_by(A, "Release", "");
    answer(&mut t, &["Ornithopter"]);
    assert!(!t.lives("Ornithopter") && !t.lives("Howling Mine"));
}

/// One land can be the one chosen for two types.
#[test]
fn planar_overlay() {
    let mut s = setup((&[], &["Planar Overlay"]), (&["Tundra"], &[]));
    s.seat(B).battlefield = ["Tundra", "Plains", "Island"].map(String::from).into();
    let mut t = s.start();
    t.cast(A, "Planar Overlay", &[]);
    while !(t.has_priority() && t.game.stack().is_empty()) {
        if t.has_priority() {
            t.pass();
        } else if t.asked_player() == B && says(&t, "Tundra") {
            pick(&mut t, "Tundra");
        } else if t.options().contains(&Choice::Done) {
            t.submit(Choice::Done);
        } else {
            t.submit(t.options()[0].clone());
        }
    }
    assert_eq!((t.hand_size(B), mine(&t, B, "Tundra")), (1, 0));
}

/// A hand without cards can be exiled too.
#[test]
fn duplicity_with_an_empty_hand() {
    let mut t = setup((&[], &["Duplicity"]), (&[], &[])).library_size(A, 20).start();
    t.cast_and_resolve(A, "Duplicity", &[]);
    assert_eq!((t.game.exile().len(), t.hand_size(A)), (5, 0));
    t.go_to_turn(3, Step::Upkeep);
    finish(&mut t, true);
    assert_eq!((t.game.exile().len(), t.hand_size(A)), (0, 5));
}

/// Until the beginning of your next upkeep.
#[test]
fn elkin_bottle() {
    let s = setup_and((&["Elkin Bottle"], &[]), (&[], &[]), &["Shock"]);
    let mut t = s.on_top(A, &["Shock"]).start();
    t.activate(A, "Elkin Bottle", &[]);
    t.resolve_all();
    assert!(open(&t, "Shock"));
    t.go_to_turn(2, Step::End);
    t.give_priority(A);
    assert!(open(&t, "Shock"));
    t.go_to_turn(3, Step::Upkeep);
    t.give_priority(A);
    assert!(!open(&t, "Shock"));
}

/// "Unless it came under your control this turn" cares neither for haste nor for
/// where it came from.
#[test]
#[ignore = "card: a creature with haste counts as one that was there before; engine: changes of control are not remembered"]
fn came_under_your_control() {
    for (name, later) in [("Erg Raiders", 18), ("Mad Dog", 20)] {
        let mut t = duel((&["Fervor"], &[name]), (&[], &[]));
        t.cast_and_resolve(A, name, &[]);
        t.to(Step::End);
        finish(&mut t, true);
        assert_eq!((t.life(A), t.lives(name)), (20, true), "{name}");
        t.go_to_turn(3, Step::End);
        finish(&mut t, true);
        assert_eq!((t.life(A), t.lives(name)), (later, name != "Mad Dog"), "{name}");

        let mut t = duel((&[], &["Act of Treason"]), (&[name], &[]));
        let it = t.target(name);
        t.cast_and_resolve(A, "Act of Treason", &[it]);
        t.to(Step::End);
        finish(&mut t, true);
        assert_eq!((t.life(A), t.lives(name)), (20, true), "{name}");
    }
}

/// Landcycling is a kind of cycling.
#[test]
fn stabilizer() {
    for there in [false, true] {
        let field: &[&str] = if there { &["Stabilizer"] } else { &[] };
        let t = duel((field, &["Landscaper Colos", "Cloud of Faeries"]), (&[], &[]));
        for name in ["Landscaper Colos", "Cloud of Faeries"] {
            let ways = t.activations_of(t.in_hand(A, name)).len();
            assert_eq!(ways, usize::from(!there), "{name}");
        }
    }
}

/// Only creatures that fought this way.
#[test]
fn tpring() {
    for fight in [false, true] {
        let mut t = duel(
            (&["Grizzly Bears"], &["T'Pring, Never Parted", "Murder"]),
            (&["Runeclaw Bear"], &[]),
        );
        let (ours, theirs) = (t.target("Grizzly Bears"), t.target("Runeclaw Bear"));
        t.cast(A, "T'Pring, Never Parted", &[]);
        t.resolve();
        t.submit(Choice::Target(ours));
        t.submit(Choice::Target(theirs));
        finish(&mut t, fight);
        if !fight {
            t.cast_and_resolve(A, "Murder", &[ours]);
        }
        assert!(!t.lives("Grizzly Bears"));
        assert_eq!(t.hand_size(A), if fight { 3 } else { 0 });
    }
}

/// It lets you cast one card.
#[test]
#[ignore = "card: it lets you cast any number of them"]
fn twinning_glass() {
    let mut t = duel((&["Twinning Glass"], &["Shock", "Shock", "Shock"]), (&[], &[]));
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    t.activate(A, "Twinning Glass", &[]);
    finish(&mut t, true);
    assert_eq!(t.hand_size(A), 1);
}
/// Whoever controls a creature sacrifices it, not the caster of the spell.
#[test]
#[ignore = "card: nobody but the caster sacrifices anything"]
fn they_choose_and_sacrifice() {
    for name in ["Barrin's Spite", "Retribution"] {
        let mut t = duel((&[], &[name]), (&["Craw Wurm", "Hill Giant"], &[]));
        let both = [t.target("Craw Wurm"), t.target("Hill Giant")];
        t.cast(A, name, &both);
        t.until(|t| t.asked() == "pick" || t.asked() == "sacrifice");
        assert_eq!(t.asked_player(), B, "{name}");
        answer(&mut t, &["Hill Giant"]);
        assert!(t.in_graveyard(B, "Hill Giant"), "{name}");
        match name {
            "Retribution" => assert_eq!(t.pt("Craw Wurm"), (5, 3)),
            _ => assert!(t.holds(B, "Craw Wurm")),
        }
    }
    let mut t = duel(
        (&[], &["Perilous Predicament"]),
        (&["Craw Wurm", "Ornithopter", "Memnite"], &[]),
    );
    t.cast(A, "Perilous Predicament", &[]);
    answer(&mut t, &["Memnite"]);
    assert!(!t.lives("Craw Wurm") && !t.lives("Memnite") && t.lives("Ornithopter"));
}

#[test]
#[ignore = "card: nobody but the caster sacrifices anything"]
fn tariff() {
    for pays in [false, true] {
        let mut t = duel(
            (&["Craw Wurm", "Grizzly Bears"], &["Tariff"]),
            (&["Hill Giant", "Ornithopter"], &[]),
        );
        t.cast(A, "Tariff", &[]);
        finish(&mut t, pays);
        assert_eq!((t.lives("Craw Wurm"), t.lives("Hill Giant")), (pays, pays));
        assert!(t.lives("Grizzly Bears") && t.lives("Ornithopter"));
    }
}

/// Each player and you, also if that is you.
#[test]
#[ignore = "card: it deals damage only once if both are the same player"]
fn fire_and_brimstone() {
    let mut t = duel((&["Raging Goblin"], &["Fire and Brimstone"]), (&[], &[]));
    t.attack(&["Raging Goblin"]);
    t.to(Step::PostcombatMain);
    t.cast(A, "Fire and Brimstone", &[Target::Player(A)]);
    finish(&mut t, true);
    assert_eq!((t.life(A), t.life(B)), (12, 19));
}
#[test]
#[ignore = "card: any land type can be chosen, not only a basic one"]
fn giant_slug() {
    let mut t = duel((&["Giant Slug"], &[]), (&["Hill Giant"], &[]));
    t.activate(A, "Giant Slug", &[]);
    t.resolve_all();
    t.go_to_turn(3, Step::Upkeep);
    t.until(|t| !t.has_priority());
    assert_eq!(t.options().len(), 5, "{:?}", offered(&t));
    pick(&mut t, "Forest");
    t.attack(&["Giant Slug"]);
    assert!(blockable(&mut t, "Hill Giant").is_empty());
}

/// Who the defending player is does not depend on what is attacked, and is
/// known before anything attacks (rule 506.2).
#[test]
#[ignore = "card: the defending player is taken to be whoever was attacked directly"]
fn a_defending_player() {
    for snow in [false, true] {
        let land = if snow { "Snow-Covered Forest" } else { "Forest" };
        let mut t = duel(
            (&["Kjeldoran Guard", "Arcum's Sleigh", "Raging Goblin"], &[]),
            (&["Jace Beleren", "Grizzly Bears", land], &["Yare"]),
        );
        let can = |t: &Table, name: &str| !t.activations(name).is_empty();
        let both = |t: &Table| (can(t, "Kjeldoran Guard"), can(t, "Arcum's Sleigh"));
        assert_eq!(both(&t), (false, false));
        t.to(Step::BeginCombat);
        t.give_priority(A);
        assert_eq!(both(&t), (!snow, snow), "begin {snow}");
        let (jace, bears) = (t.target("Jace Beleren"), t.target("Grizzly Bears"));
        if snow {
            t.attack_what(jace, &["Raging Goblin"]);
            t.give_priority(A);
            assert_eq!(both(&t), (false, true), "attack {snow}");
        }
        t.cast_and_resolve(B, "Yare", &[bears]);
        assert_eq!(t.pt("Grizzly Bears"), (5, 2));
    }
}

/// All of the Auras have to be able to go there, or none does.
#[test]
#[ignore = "card: a permanent can be chosen that the Auras can't enchant"]
fn glamer_spinners() {
    for both in [false, true] {
        let mut t = duel(
            (
                &["Dryad Arbor", "Grizzly Bears"],
                &["Spreading Seas", "Rancor", "Glamer Spinners"],
            ),
            (&[], &[]),
        );
        let arbor = t.target("Dryad Arbor");
        t.cast_and_resolve(A, "Rancor", &[arbor]);
        if both {
            t.cast_and_resolve(A, "Spreading Seas", &[arbor]);
        }
        t.cast(A, "Glamer Spinners", &[]);
        t.until(|t| !t.has_priority());
        t.submit(Choice::Target(arbor));
        finish(&mut t, true);
        let bears = t.on_field("Grizzly Bears");
        let there = Target::Object(bears);
        let expected = if both { arbor } else { there };
        assert_eq!(t.object("Rancor").attached_to, expected.object(), "{both}");
    }
}

/// "That player" is the target of the first ability, even if it has not
/// resolved yet.
#[test]
#[ignore = "engine: the target of an ability that has not resolved can't be found"]
fn gone_before_it_took_anything() {
    for (name, n) in [("Laquatus's Champion", 6), ("Soul Scourge", 3)] {
        let mut t = duel((&[], &[name, "Murder"]), (&[], &[]));
        t.cast(A, name, &[]);
        t.until(|t| !t.has_priority());
        t.submit(Choice::Target(Target::Player(B)));
        let it = t.target(name);
        t.cast(A, "Murder", &[it]);
        t.resolve();
        t.resolve();
        assert_eq!(t.life(B), 20 + n, "{name}");
        t.resolve_all();
        assert_eq!(t.life(B), 20);
    }
}

/// The power of the tapped creature counts as the ability resolves.
#[test]
fn the_power_of_what_was_tapped() {
    for (name, p) in [("Impelled Giant", 3), ("Keldon Battlewagon", 0)] {
        let mut t = duel((&[name, "Hill Giant"], &["Giant Growth"]), (&[], &[]));
        let giant = t.target("Hill Giant");
        t.activate(A, name, &[]);
        if !t.has_priority() {
            pick(&mut t, "Hill Giant");
        }
        t.cast(A, "Giant Growth", &[giant]);
        t.resolve_all();
        assert_eq!(t.pt(name).0, p + 6, "{name}");
    }
}

/// One trigger for all the damage that a source deals at the same time.
#[test]
fn justice() {
    let mut t = duel(
        (&["Justice"], &[]),
        (&["Grizzly Bears", "Runeclaw Bear", "Memnite"], &["Pyroclasm"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Pyroclasm", &[]);
    t.resolve();
    assert_eq!(t.game.stack().len(), 1);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 14));
}

#[test]
fn genju_of_the_fields() {
    let mut t = duel((&["Tundra"], &["Genju of the Fields", "Murder"]), (&[], &[]));
    let tundra = t.target("Tundra");
    t.cast_and_resolve(A, "Genju of the Fields", &[tundra]);
    t.go_to_turn(3, Step::PrecombatMain);
    for _ in 0..2 {
        t.activate(A, "Genju of the Fields", &[]);
        t.resolve_all();
    }
    assert_eq!(t.pt("Tundra"), (2, 5));
    t.attack(&["Tundra"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(A), t.life(B)), (24, 18));
    t.cast(A, "Murder", &[tundra]);
    finish(&mut t, true);
    assert!(t.holds(A, "Genju of the Fields"));
}

/// It can only come back attached to a creature that it could enchant.
#[test]
#[ignore = "card: a creature can be chosen that it can't enchant"]
fn reins_of_the_vinesteed() {
    let mut t = duel(
        (
            &["Elite Vanguard", "Mirran Crusader", "Erg Raiders"],
            &["Reins of the Vinesteed", "Murder"],
        ),
        (&[], &[]),
    );
    let it = t.target("Elite Vanguard");
    t.cast_and_resolve(A, "Reins of the Vinesteed", &[it]);
    t.cast(A, "Murder", &[it]);
    answer(&mut t, &["Yes", "Mirran Crusader", "Erg Raiders"]);
    assert_eq!(t.pt("Erg Raiders"), (4, 5));
}

/// A card that is exiled face down has no name.
#[test]
fn hedron_alignment() {
    let name = "Hedron Alignment";
    for face_down in [false, true] {
        let mut s = setup_and((&[name, "Scavenging Ooze"], &[name, "Duplicity"]), (&[], &[]), &[name]);
        s.seat(A).graveyard = vec![name.into(), name.into()];
        let mut t = s.library_size(A, 20).on_top(A, &[name]).start();
        if face_down {
            t.cast_and_resolve(A, "Duplicity", &[]);
        } else {
            let one = dead(&t, A, name);
            t.activate(A, "Scavenging Ooze", &[one]);
            t.resolve_all();
        }
        assert_eq!(t.game.exile().len(), if face_down { 5 } else { 1 });
        t.go_to_turn(3, Step::Upkeep);
        while t.game.result().is_none() && !(t.has_priority() && t.game.stack().is_empty()) {
            // Not the swap that Duplicity offers.
            let c = if t.asked() == "may" {
                Choice::No
            } else {
                t.options()[0].clone()
            };
            t.submit(c);
        }
        assert_eq!(t.game.result().is_some(), !face_down);
    }
}

/// Creatures that enter together are not those that you "already control".
#[test]
fn faeries_that_enter_together() {
    let mut s = setup_and(
        (&["Jean-Luc, Mon Capitaine"], &["Return to the Ranks"]),
        (&[], &[]),
        &["Faerie Miscreant", "Grizzly Bears"],
    );
    s.seat(A).graveyard = vec!["Faerie Miscreant".into(), "Grizzly Bears".into()];
    let mut t = s.start();
    let both = ["Faerie Miscreant", "Grizzly Bears"].map(|n| dead(&t, A, n));
    cast_x(&mut t, "Return to the Ranks", 2, &both);
    t.resolve();
    answer(&mut t, &[]);
    assert!(t.lives("Grizzly Bears"));
    assert_eq!(counters(&t, "Faerie Miscreant", "+1/+1"), 2);
}

/// Its duration never begins if it is untapped by then (rule 611.2b).
#[test]
#[ignore = "card: the control lasts when the creature's power grows"]
fn old_man_of_the_sea() {
    let mut t = duel(
        (&["Old Man of the Sea"], &["Twiddle", "Giant Growth"]),
        (&["Grizzly Bears"], &[]),
    );
    let (man, bears) = (t.target("Old Man of the Sea"), t.target("Grizzly Bears"));
    t.activate(A, "Old Man of the Sea", &[bears]);
    t.cast(A, "Twiddle", &[man]);
    finish(&mut t, true);
    assert!(!t.object("Old Man of the Sea").tapped);
    assert_eq!(mine(&t, B, "Grizzly Bears"), 1);
    t.activate(A, "Old Man of the Sea", &[bears]);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Grizzly Bears"), 1);
    t.cast_and_resolve(A, "Giant Growth", &[bears]);
    assert_eq!(mine(&t, B, "Grizzly Bears"), 1);
}
/// If damage can't be prevented, these still lose their counters (rule 615.12).
#[test]
#[ignore = "card: Rock Hydra keeps its counters"]
fn hydras_and_damage_that_cant_be_prevented() {
    let (rock, protean, sekki) = ("Rock Hydra", "Protean Hydra", "Sekki, Seasons' Guide");
    for leyline in [false, true] {
        for name in [rock, protean, sekki] {
            let field: &[&str] = if leyline { &["Leyline of Punishment"] } else { &[] };
            let mut t = duel((field, &[name, "Pyroclasm"]), (&[], &[]));
            cast_x(&mut t, name, 5, &[]);
            t.resolve_all();
            let n = counters(&t, name, "+1/+1");
            t.cast_and_resolve(A, "Pyroclasm", &[]);
            assert_eq!(counters(&t, name, "+1/+1"), n - 2, "{name}");
            assert_eq!(t.object(name).damage, if leyline { 2 } else { 0 }, "{name}");
            t.to(Step::End);
            finish(&mut t, true);
            let more = if name == protean { 4 } else { 0 };
            assert_eq!(counters(&t, name, "+1/+1"), n - 2 + more, "{name}");
            assert_eq!(mine(&t, A, "Spirit"), if name == sekki { 2 } else { 0 });
        }
    }
}

/// Another permanent, not the target itself.
#[test]
#[ignore = "card: the target itself counts as another one with its name"]
fn winnow() {
    for twice in [false, true] {
        let field: &[&str] = if twice { &["Grizzly Bears"] } else { &["Hill Giant"] };
        let mut t = duel((field, &["Winnow"]), (&["Grizzly Bears"], &[]));
        let its = *t.all_on_field("Grizzly Bears").last().unwrap();
        t.cast_and_resolve(A, "Winnow", &[Target::Object(its)]);
        assert_eq!((t.in_graveyard(B, "Grizzly Bears"), t.hand_size(A)), (twice, 1));
    }
}

/// The counters are there before anyone looks at the damage that came through.
#[test]
fn counters_just_in_time() {
    for name in ["Temper", "Test of Faith"] {
        let mut t = duel((&["Elite Vanguard"], &[name]), (&["Craw Wurm"], &[]));
        t.go_to_turn(2, Step::PrecombatMain);
        t.attack_what(Target::Player(A), &["Craw Wurm"]);
        t.go_to_blockers();
        t.block(&[("Elite Vanguard", "Craw Wurm")]);
        t.give_priority(A);
        let it = t.target("Elite Vanguard");
        cast_x(&mut t, name, 3, &[it]);
        t.to(Step::PostcombatMain);
        assert_eq!(t.pt("Elite Vanguard"), (5, 4), "{name}");
        assert_eq!(t.object("Elite Vanguard").damage, 3, "{name}");
    }
}

/// The name that it had last.
#[test]
fn cylian_sunsinger() {
    let name = "Cylian Sunsinger";
    let mut t = duel((&[name, "Grizzly Bears"], &["Murder"]), (&[name], &[]));
    let [ours, theirs] = t.all_on_field(name)[..] else {
        panic!()
    };
    t.submit(t.activations_of(ours)[0].clone());
    t.until(|t| t.has_priority());
    t.cast(A, "Murder", &[Target::Object(ours)]);
    t.resolve_all();
    let pt = |id: ObjectId| {
        let c = t.game.characteristics(id).unwrap();
        (c.power, c.toughness)
    };
    assert_eq!(pt(theirs), (Some(5), Some(5)));
    assert_eq!(t.pt("Grizzly Bears"), (2, 2));
}

/// Two creatures, not one that deals damage twice.
#[test]
fn inferno_trap() {
    for (attackers, hit) in [(&["Fencing Ace"][..], false), (&["Raging Goblin", "Memnite"], true)] {
        let mut t = duel((attackers, &[]), (&["Hill Giant"], &["Inferno Trap"]));
        t.attack(attackers);
        t.to(Step::PostcombatMain);
        t.give_priority(B);
        assert_eq!(t.life(B), 18);
        assert_eq!(t.ways("Inferno Trap").len(), if hit { 2 } else { 1 });
    }
}

/// The Aura can leave after the ability triggered, and the creature still gets
/// its counter.
#[test]
fn infinite_authority() {
    for gone in [false, true] {
        let mut t = duel(
            (&["Horned Turtle"], &["Infinite Authority", "Disenchant"]),
            (&["Hill Giant"], &[]),
        );
        let turtle = t.target("Horned Turtle");
        t.cast_and_resolve(A, "Infinite Authority", &[turtle]);
        t.attack(&["Horned Turtle"]);
        t.go_to_blockers();
        t.block(&[("Hill Giant", "Horned Turtle")]);
        t.resolve();
        if gone {
            let aura = t.target("Infinite Authority");
            t.cast_and_resolve(A, "Disenchant", &[aura]);
        }
        t.to(Step::EndCombat);
        assert!(t.lives("Hill Giant"));
        t.resolve_all();
        assert!(t.in_graveyard(B, "Hill Giant") && t.lives("Horned Turtle"));
        t.to(Step::End);
        t.resolve_all();
        assert_eq!(counters(&t, "Horned Turtle", "+1/+1"), 1, "{gone}");
    }
}

/// Nobody has to find anything, and a land can have two of the types.
#[test]
#[ignore = "card: whatever is there has to be found"]
fn gaeas_balance() {
    let s = setup((&[], &["Gaea's Balance"]), (&["Tundra"], &[]));
    let mut t = s
        .library_size(A, 0)
        .on_top(A, &["Forest", "Tundra", "Plains", "Island"])
        .start();
    t.cast(A, "Gaea's Balance", &[]);
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    t.until(|t| !t.has_priority());
    assert!(t.options().contains(&Choice::Done), "{:?}", offered(&t));
    answer(&mut t, &["Tundra", "Plains", "Island", "Forest"]);
    // Two lands can't stand for the same type, and Tundra only for one of its two.
    assert_eq!(t.game.player(A).library.len(), 1);
    assert_eq!((mine(&t, A, "Tundra"), t.in_graveyard(A, "Gaea's Balance")), (1, true));
}

/// Its mana cost without {2}: only the generic part gets smaller, and X is 0.
#[test]
fn flash() {
    for (name, pays) in [
        ("Craw Wurm", 4),
        ("Memnite", 0),
        ("Protean Hydra", 1),
        ("Grizzly Bears", 1),
    ] {
        for yes in [false, true] {
            let mut t = duel((&["Glorious Anthem"], &["Flash", name]), (&[], &[]));
            t.cast(A, "Flash", &[]);
            t.until(|t| !t.has_priority());
            let open = |t: &Table| -> usize {
                let all = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
                let all = all
                    .iter()
                    .flat_map(|n| t.all_on_field(n))
                    .filter(|id| !t.game.object(*id).unwrap().tapped);
                all.filter(|id| t.game.controller(*id) == Some(A)).count()
            };
            let before = open(&t);
            pick(&mut t, name);
            finish(&mut t, yes);
            assert_eq!(t.lives(name), yes, "{name}");
            assert_eq!(before - open(&t), if yes { pays } else { 0 }, "{name}");
        }
    }
}

/// Nothing enters as a land, not even as a copy of one.
#[test]
#[ignore = "engine: a copy of a land enters"]
fn worms_of_the_earth() {
    let mut t = duel(
        (&["Worms of the Earth"], &["Clone", "Rampant Growth", "Forest"]),
        (&["Dryad Arbor"], &[]),
    );
    t.cast(A, "Clone", &[]);
    finish(&mut t, true);
    assert!(t.in_graveyard(A, "Clone"));
    let n = t.game.player(A).library.len();
    t.cast(A, "Rampant Growth", &[]);
    finish(&mut t, true);
    assert_eq!(t.game.player(A).library.len(), n);
    assert!(!open(&t, "Forest"));
    t.go_to_turn(2, Step::Upkeep);
    finish(&mut t, true);
    assert!(!t.lives("Worms of the Earth"));
}
/// Three different creatures, even if one of them has all of the colours.
#[test]
fn behemoths_herald() {
    for (field, can) in [
        (&["Behemoth's Herald", "Woolly Thoctar"][..], false),
        (&["Behemoth's Herald", "Woolly Thoctar", "Woolly Thoctar"], true),
        (&["Behemoth's Herald", "Hill Giant", "Woolly Thoctar"], true),
        (&["Behemoth's Herald", "Hill Giant", "Grizzly Bears"], false),
    ] {
        let t = duel((field, &[]), (&[], &[]));
        assert_eq!(!t.activations("Behemoth's Herald").is_empty(), can, "{field:?}");
    }
}

/// If something else happens instead of the draw, the rest does nothing, even if
/// that is another draw.
#[test]
#[ignore = "engine: the card that is drawn instead counts as the one drawn"]
fn a_draw_that_is_replaced() {
    for name in ["Sindbad", "Fa'adiyah Seer"] {
        for renewal in [false, true] {
            let field: &[&str] = if renewal { &[name, "Enduring Renewal"] } else { &[name] };
            let s = setup_and((field, &[]), (&[], &[]), &["Shock"]).library_size(A, 5);
            let mut t = s.on_top(A, &["Shock"]).start();
            t.activate(A, name, &[]);
            finish(&mut t, true);
            assert_eq!(t.holds(A, "Shock"), renewal, "{name}");
            assert_eq!(t.in_graveyard(A, "Shock"), !renewal, "{name}");
        }
    }
}

/// Creatures that came after it stay tapped too, and with `others` also those
/// that another player would untap in that step.
fn beamed(others: bool) {
    let mut t = duel(
        (&["Seedborn Muse", "Raging Goblin"], &["Blinding Beam"]),
        (&["Grizzly Bears", "Icy Manipulator"], &["Ambush Viper", "Twiddle"]),
    );
    t.attack(&["Raging Goblin"]);
    t.to(Step::PostcombatMain);
    let id = t.in_hand(A, "Blinding Beam");
    t.submit(Choice::Cast(id));
    t.no();
    t.submit(t.options()[1].clone());
    t.submit(Choice::Target(Target::Player(B)));
    t.until(|t| t.has_priority());
    t.resolve_all();
    let bears = t.target("Grizzly Bears");
    t.cast(B, "Twiddle", &[bears]);
    finish(&mut t, true);
    t.cast_and_resolve(B, "Ambush Viper", &[]);
    let viper = t.target("Ambush Viper");
    t.activate(B, "Icy Manipulator", &[viper]);
    t.resolve_all();
    let tapped = |t: &Table, n: &str| t.object(n).tapped;
    let theirs = ["Grizzly Bears", "Ambush Viper"];
    t.go_to_turn(2, Step::Upkeep);
    assert!(!tapped(&t, "Icy Manipulator"));
    assert!(theirs.iter().all(|n| tapped(&t, n)));
    if others {
        assert!(tapped(&t, "Raging Goblin"));
    }
    t.go_to_turn(3, Step::Upkeep);
    assert!(!tapped(&t, "Raging Goblin"));
    t.go_to_turn(4, Step::Upkeep);
    assert!(theirs.iter().all(|n| !tapped(&t, n)));
}

#[test]
fn blinding_beam() {
    beamed(false);
}

#[test]
#[ignore = "engine: only what that player controls stays tapped"]
fn blinding_beam_and_seedborn_muse() {
    beamed(true);
}

/// Each of them has to be paid.
#[test]
fn two_leonin_arbiters() {
    let s = setup(
        (
            &["Leonin Arbiter", "Leonin Arbiter"],
            &["Rampant Growth", "Rampant Growth"],
        ),
        (&[], &[]),
    );
    let mut t = s.on_top(A, &["Forest", "Forest"]).start();
    let pay = |t: &Table, c: &&Choice| t.game.describe(c).starts_with("Pay for Leonin Arbiter");
    let ways: Vec<Choice> = t.options().iter().filter(|c| pay(&t, c)).cloned().collect();
    assert_eq!(ways.len(), 2);
    for (way, found) in ways.into_iter().zip([12, 11]) {
        t.submit(way);
        t.until(|t| t.has_priority());
        t.cast(A, "Rampant Growth", &[]);
        finish(&mut t, true);
        assert_eq!(t.game.player(A).library.len(), found);
    }
}

/// An opponent gets it in the middle of what happens, and the cards are drawn
/// afterwards.
#[test]
fn kharn() {
    let name = "Khârn the Betrayer";
    for leyline in [false, true] {
        let field: &[&str] = if leyline {
            &[name, "Leyline of Punishment"]
        } else {
            &[name, "Grizzly Bears"]
        };
        let mut t = duel((field, &["Shock"]), (&[], &["Shock"]));
        let it = t.target(name);
        t.cast(A, "Shock", &[it]);
        finish(&mut t, true);
        if leyline {
            // The damage kills it under its new controller, who loses it then.
            assert_eq!((t.hand_size(A), t.hand_size(B)), (2, 3));
            assert!(t.in_graveyard(A, name));
            continue;
        }
        assert_eq!((mine(&t, B, name), t.hand_size(A)), (1, 2));
        t.cast(B, "Shock", &[it]);
        finish(&mut t, true);
        assert_eq!((mine(&t, A, name), t.hand_size(B)), (1, 2));
    }
}

/// The creature comes to whoever controlled the ability, and is sacrificed only
/// if the one that took it was still there to be lost.
#[test]
fn seraph() {
    for gone in [false, true] {
        let mut t = duel(
            (&["Seraph", "Ulvenwald Tracker"], &["Murder"]),
            (&["Grizzly Bears"], &[]),
        );
        let (seraph, bears) = (t.target("Seraph"), t.target("Grizzly Bears"));
        t.activate(A, "Ulvenwald Tracker", &[seraph, bears]);
        t.resolve_all();
        assert!(t.in_graveyard(B, "Grizzly Bears"));
        if gone {
            t.cast_and_resolve(A, "Murder", &[seraph]);
        }
        t.to(Step::End);
        finish(&mut t, true);
        assert_eq!(mine(&t, A, "Grizzly Bears"), 1, "{gone}");
        if !gone {
            t.cast(A, "Murder", &[seraph]);
            finish(&mut t, true);
            assert!(t.in_graveyard(B, "Grizzly Bears"));
        }
    }
}

#[test]
fn krovikan_vampire() {
    let mut t = duel(
        (
            &["Krovikan Vampire", "Ulvenwald Tracker"],
            &["Act of Treason", "Murder"],
        ),
        (&["Grizzly Bears", "Hill Giant"], &["Act of Treason"]),
    );
    let (vampire, bears) = (t.target("Krovikan Vampire"), t.target("Grizzly Bears"));
    t.activate(A, "Ulvenwald Tracker", &[vampire, bears]);
    t.resolve_all();
    // Another creature that died without its help.
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Murder", &[giant]);
    t.to(Step::End);
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Grizzly Bears"), mine(&t, A, "Hill Giant")), (1, 0));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Act of Treason", &[vampire]);
    finish(&mut t, true);
    assert!(t.in_graveyard(B, "Grizzly Bears"));
}

#[test]
fn coffin_queen() {
    for (spell, when, exiled) in [
        ("Twiddle", "after", true),
        ("Murder", "after", true),
        ("Murder", "before", false),
    ] {
        let mut s = setup_and((&["Coffin Queen"], &[spell]), (&[], &[]), &["Craw Wurm"]);
        s.seat(B).graveyard = vec!["Craw Wurm".into()];
        let mut t = s.start();
        let queen = t.target("Coffin Queen");
        let wurm = dead(&t, B, "Craw Wurm");
        t.activate(A, "Coffin Queen", &[wurm]);
        if when == "after" {
            t.resolve_all();
            assert_eq!(mine(&t, A, "Craw Wurm"), 1);
        }
        t.cast(A, spell, &[queen]);
        finish(&mut t, true);
        assert_eq!(t.in_exile("Craw Wurm"), exiled, "{spell} {when}");
        assert_eq!(mine(&t, A, "Craw Wurm"), usize::from(!exiled));
    }
}

/// It blocks another one now. What it blocked before is unblocked only if
/// nothing else has blocked it.
#[test]
fn another_attacker_to_block() {
    for name in ["Balduvian Warlord", "False Orders"] {
        for two in [false, true] {
            let mut t = duel(
                (&["Grizzly Bears", "Craw Wurm"], &[]),
                (&["Balduvian Warlord", "Hill Giant", "Memnite"], &["False Orders"]),
            );
            t.attack(&["Grizzly Bears", "Craw Wurm"]);
            t.go_to_blockers();
            let pairs = [("Hill Giant", "Grizzly Bears"), ("Memnite", "Grizzly Bears")];
            t.block(&pairs[..if two { 2 } else { 1 }]);
            let giant = t.target("Hill Giant");
            if name == "False Orders" {
                t.cast(B, name, &[giant]);
            } else {
                t.activate(B, name, &[giant]);
            }
            t.until(|t| !t.has_priority());
            answer(&mut t, &["Yes", "Craw Wurm"]);
            t.to(Step::PostcombatMain);
            assert!(!t.lives("Hill Giant") && t.lives("Craw Wurm"), "{name} {two}");
            assert_eq!(t.life(B), if two { 20 } else { 18 }, "{name}");
        }
    }
}

#[test]
fn ydwen_efreet() {
    let mut seen = [false; 2];
    for seed in 1..12 {
        let s = setup((&["Grizzly Bears"], &[]), (&["Ydwen Efreet"], &[]));
        let mut t = s.start_with(seed);
        t.attack(&["Grizzly Bears"]);
        t.go_to_blockers();
        t.block(&[("Ydwen Efreet", "Grizzly Bears")]);
        t.to(Step::PostcombatMain);
        let lost = t.lives("Grizzly Bears");
        assert_eq!(t.life(B), if lost { 18 } else { 20 });
        seen[usize::from(lost)] = true;
    }
    assert_eq!(seen, [true; 2]);
}

/// It protects the whole band from Deserts.
#[test]
fn camel() {
    for band in [false, true] {
        let mut t = duel((&["Camel", "Elite Vanguard"], &[]), (&["Desert"], &[]));
        t.until(|t| t.asked() == "declare_attackers");
        t.attack(&["Camel", "Elite Vanguard"]);
        if band {
            pick(&mut t, "in a band");
        }
        t.to(Step::EndCombat);
        let it = t.target("Elite Vanguard");
        t.activate(B, "Desert", &[it]);
        t.resolve_all();
        assert_eq!(t.lives("Elite Vanguard"), band);
    }
}

/// Until the beginning of their next turn, and then what is left is put away.
#[test]
fn three_wishes() {
    let s = setup_and((&[], &["Three Wishes"]), (&[], &[]), &["Shock", "Forest", "Memnite"]);
    let mut t = s.library_size(A, 20).on_top(A, &["Shock", "Forest", "Memnite"]).start();
    t.cast_and_resolve(A, "Three Wishes", &[]);
    // They have no names there, but the player may look at them.
    let all = t.game.exile().to_vec();
    let can = |t: &Table| -> Vec<bool> {
        let of = |c: &Choice, id: &ObjectId| matches!(c, Choice::PlayLand(o) | Choice::Cast(o) if o == id);
        let one = |id: &ObjectId| t.options().iter().any(|c| of(c, id));
        all.iter().map(one).collect()
    };
    assert_eq!(can(&t), [true; 3]);
    t.submit(Choice::Cast(all[2]));
    t.until(|t| t.has_priority());
    t.resolve_all();
    assert!(t.lives("Memnite"));
    t.go_to_turn(2, Step::End);
    t.give_priority(A);
    assert_eq!(can(&t), [true, false, false]);
    t.go_to_turn(3, Step::Upkeep);
    t.give_priority(A);
    assert_eq!(can(&t), [false; 3]);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Shock") && t.in_graveyard(A, "Forest"));
}

/// The cards come back in the end step of that player's next turn, which is not
/// this one.
#[test]
fn suppress() {
    for who in [A, B] {
        let mut t = setup((&[], &["Suppress", "Shock"]), (&[], &["Shock"]))
            .library_size(A, 20)
            .start();
        t.cast_and_resolve(A, "Suppress", &[Target::Player(who)]);
        assert!(!t.holds(who, "Shock"));
        t.to(Step::End);
        finish(&mut t, true);
        assert!(!t.holds(who, "Shock"));
        t.go_to_turn(if who == A { 3 } else { 2 }, Step::End);
        finish(&mut t, true);
        assert!(t.holds(who, "Shock"), "{who:?}");
    }
}

#[test]
fn psychic_theft() {
    for cast in [false, true] {
        let mut t = duel((&[], &["Psychic Theft"]), (&[], &["Shock", "Craw Wurm"]));
        t.cast_and_resolve(A, "Psychic Theft", &[Target::Player(B)]);
        assert!(t.in_exile("Shock"));
        t.to(Step::End);
        // In response to the trigger that gives it back.
        t.give_priority(A);
        if cast {
            cast_from_anywhere(&mut t, "Shock");
        }
        finish(&mut t, true);
        assert_eq!((t.holds(B, "Shock"), t.in_graveyard(B, "Shock")), (!cast, cast));
    }
}

/// It comes back to whoever activated the ability (rule 110.2a).
#[test]
#[ignore = "engine: an effect doesn't find the card that its cost exiled"]
fn a_stolen_shifty_doppelganger() {
    let name = "Shifty Doppelganger";
    for stolen in [false, true] {
        let (a, b): (&[&str], &[&str]) = if stolen { (&[], &[name]) } else { (&[name], &[]) };
        let mut t = duel((a, &["Act of Treason", "Craw Wurm"]), (b, &[]));
        let it = t.target(name);
        if stolen {
            t.cast_and_resolve(A, "Act of Treason", &[it]);
        }
        t.activate(A, name, &[]);
        finish(&mut t, true);
        assert!(t.lives("Craw Wurm") && !t.lives(name));
        t.to(Step::End);
        finish(&mut t, true);
        assert!(t.in_graveyard(A, "Craw Wurm"));
        assert_eq!(mine(&t, A, name), 1, "{stolen}");
    }
}

/// A token is named after its type, unless the effect says something else
/// (rule 111.4).
#[test]
#[ignore = "engine: the token keeps the name Shapeshifter"]
fn volraths_laboratory() {
    let mut t = duel((&[], &["Volrath's Laboratory"]), (&[], &[]));
    t.cast(A, "Volrath's Laboratory", &[]);
    t.until(|t| !t.has_priority());
    while !t.has_priority() {
        let c = if says(&t, "Bird") { "Bird" } else { "green" };
        pick(&mut t, c);
    }
    t.go_to_turn(3, Step::PrecombatMain);
    t.activate(A, "Volrath's Laboratory", &[]);
    t.resolve_all();
    assert_eq!(t.pt("Bird"), (2, 2));
    assert!(t.now("Bird").subtypes.iter().all(|s| s == "Bird"));
}
/// What a cost has exiled can be found by the effect, so it comes back with its
/// other side up (rules 400.7j, 702.167a).
#[test]
#[ignore = "engine: an effect doesn't find the card that its cost exiled"]
fn craft() {
    let name = "Clay-Fired Bricks";
    let mut s = setup((&[name, "Memnite", "Ornithopter"], &[]), (&[], &[]));
    s.seat(A).graveyard = vec!["Ornithopter".into()];
    let mut t = s.start();
    t.activate(A, name, &[]);
    answer(&mut t, &["Memnite"]);
    assert!(t.in_exile("Memnite") && !t.in_exile(name));
    assert_eq!(t.now("Cosmium Kiln").controller, A);
    assert_eq!(mine(&t, A, "Gnome"), 2);
}

/// The same for a card that was discarded as a cost.
#[test]
#[ignore = "engine: an effect doesn't find the card that its cost discarded"]
fn kogla_and_yidaro() {
    let name = "Kogla and Yidaro";
    let mut t = duel((&[], &[name]), (&["Ornithopter"], &[]));
    let n = t.game.player(A).library.len();
    t.submit(t.activations_of(t.in_hand(A, name))[0].clone());
    answer(&mut t, &["Target", "Ornithopter"]);
    assert!(!t.lives("Ornithopter") && !t.in_graveyard(A, name));
    assert_eq!((t.game.player(A).library.len(), t.hand_size(A)), (n, 1));
}

/// Only what unblocked creatures deal to the player, while it is untapped.
#[test]
fn weathered_bodyguards() {
    for tapped in [false, true] {
        let mut t = duel(
            (&["Grizzly Bears", "Colossal Dreadmaw"], &["Twiddle"]),
            (&["Weathered Bodyguards", "Memnite"], &[]),
        );
        let it = t.target("Weathered Bodyguards");
        if tapped {
            t.cast(A, "Twiddle", &[it]);
            finish(&mut t, true);
        }
        t.attack(&["Grizzly Bears", "Colossal Dreadmaw"]);
        t.go_to_blockers();
        t.block(&[("Memnite", "Colossal Dreadmaw")]);
        answer(&mut t, &[]);
        t.to(Step::PostcombatMain);
        // 5 of the trample damage come through in any case.
        assert_eq!(t.life(B), if tapped { 13 } else { 15 });
        assert_eq!(t.object("Weathered Bodyguards").damage, if tapped { 0 } else { 2 });
    }
}

/// A land that is put there face down is no land as it enters, and a creature
/// card in a library can't even be manifested with Grafdigger's Cage.
#[test]
#[ignore = "engine: a land can't even enter face down"]
fn manifesting_what_cant_enter() {
    for (law, top, comes) in [
        ("Worms of the Earth", "Forest", true),
        ("Worms of the Earth", "Hill Giant", true),
        ("Grafdigger's Cage", "Forest", true),
        ("Grafdigger's Cage", "Hill Giant", false),
    ] {
        let s = setup_and((&[law], &["Soul Summons"]), (&[], &[]), &[top]);
        let mut t = s.on_top(A, &[top]).start();
        let n = t.game.battlefield().len();
        t.cast_and_resolve(A, "Soul Summons", &[]);
        let more = t.game.battlefield().len() - n;
        assert_eq!(more, usize::from(comes), "{law} {top}");
    }
}

/// A card without a mana cost has one that can't be paid (rule 118.6).
#[test]
fn flash_and_a_land_creature() {
    let mut t = duel((&[], &["Flash", "Dryad Arbor"]), (&[], &[]));
    t.cast(A, "Flash", &[]);
    answer(&mut t, &["Dryad Arbor", "Yes"]);
    assert!(t.in_graveyard(A, "Dryad Arbor"));
}
