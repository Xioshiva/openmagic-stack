//! Real cards that end the turn or the fight, band, provoke, detain, or
//! block without a declaration.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn blockers(t: &Table, name: &str) -> Vec<String> {
    let id = t.on_field(name);
    let a = t.game.combat().unwrap().attackers.iter().find(|a| a.id == id).unwrap();
    a.blockers.iter().map(|b| t.game.name(*b)).collect()
}

fn band(t: &mut Table, creature: &str, with: &str) {
    let (creature, with) = (t.on_field(creature), t.on_field(with));
    t.submit(Choice::Band { creature, with });
}

#[test]
fn time_stop() {
    let mut t = duel((&[], &["Lava Spike"]), (&[], &["Time Stop"]));
    t.cast(A, "Lava Spike", &[Target::Player(B)]);
    t.cast(B, "Time Stop", &[]);
    t.resolve();
    t.until(|t| t.has_priority());
    assert_eq!((t.game.turn(), t.life(B)), (2, 20));
    assert!(t.in_exile("Lava Spike") && t.in_exile("Time Stop"));
}

/// Everything is drawn before the turn ends.
#[test]
fn days_undoing() {
    let mut t = duel((&[], &["Day's Undoing", "Shock"]), (&[], &["Shock"]));
    t.cast(A, "Day's Undoing", &[]);
    t.resolve();
    t.until(|t| t.has_priority());
    assert_eq!(
        (t.game.turn(), t.game.player(A).hand.len(), t.game.player(B).hand.len()),
        (2, 7, 7)
    );
    assert!(t.in_exile("Day's Undoing"));
}

/// An opponent's turn does not end, one's own does.
#[test]
fn obeka() {
    let mut t = duel(
        (&["Obeka, Brute Chronologist"], &[]),
        (&["Obeka, Brute Chronologist"], &[]),
    );
    for who in [B, A] {
        let of = |id: &ObjectId| t.game.object(*id).is_some_and(|o| o.owner == who);
        let id = t
            .all_on_field("Obeka, Brute Chronologist")
            .into_iter()
            .find(of)
            .unwrap();
        t.give_priority(who);
        let c = t.activations_of(id).remove(0);
        t.submit(c);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("may", A));
        match who == B {
            true => t.no(),
            false => t.yes(),
        }
    }
    t.until(|t| t.has_priority());
    assert_eq!(t.game.turn(), 2);
}

#[test]
fn corrupting_licid() {
    let mut t = duel((&["Corrupting Licid", "Grizzly Bears"], &[]), (&[], &[]));
    let bear = t.target("Grizzly Bears");
    t.activate(A, "Corrupting Licid", &[bear]);
    t.resolve_all();
    assert!(!t.now("Corrupting Licid").is_creature());
    assert!(t.now("Grizzly Bears").has_named("fear"));
    let end = |c: &&Choice| {
        matches!(
            c,
            Choice::Special {
                action: SpecialAction::EndEffect,
                ..
            }
        )
    };
    let end = t.options().iter().find(end).cloned().unwrap();
    t.submit(end);
    t.until(|t| t.has_priority());
    assert!(t.now("Corrupting Licid").is_creature());
    assert!(!t.now("Grizzly Bears").has_named("fear"));
}

#[test]
fn lavinia_of_the_tenth() {
    let mut t = duel(
        (&[], &["Lavinia of the Tenth"]),
        (&["Prodigal Sorcerer", "Serra Angel"], &[]),
    );
    t.cast(A, "Lavinia of the Tenth", &[]);
    t.resolve_all();
    t.give_priority(B);
    assert_eq!(t.activations("Prodigal Sorcerer").len(), 0);
    t.go_to_turn(3, Step::Upkeep);
    t.give_priority(B);
    assert_eq!(t.activations("Prodigal Sorcerer").len(), 1);
}

#[test]
fn benalish_hero_and_urzas_engine() {
    let mut t = duel(
        (&["Benalish Hero", "Urza's Engine", "Serra Angel"], &[]),
        (&["Grizzly Bears", "Giant Spider"], &[]),
    );
    t.attack(&["Benalish Hero", "Serra Angel"]);
    band(&mut t, "Serra Angel", "Benalish Hero");
    t.block(&[("Grizzly Bears", "Benalish Hero")]);
    assert_eq!(blockers(&t, "Serra Angel"), ["Grizzly Bears"]);
    t.go_to_damage_choice();
    assert_eq!(t.player_to_act(), A);
    // The Bears' two damage goes to the Angel.
    t.until(|t| !matches!(t.kind(), DecisionKind::AssignDamage { .. }) || t.options().contains(&Choice::Number(0)));
    while matches!(t.kind(), DecisionKind::AssignDamage { .. }) {
        t.submit(Choice::Number(0));
    }
    t.to(Step::PostcombatMain);
    assert!(t.lives("Benalish Hero") && !t.lives("Grizzly Bears"));
}

#[test]
fn master_of_the_hunt() {
    let mut t = duel((&["Master of the Hunt", "Llanowar Elves"], &[]), (&[], &[]));
    for _ in 0..2 {
        t.activate(A, "Master of the Hunt", &[]);
        t.resolve_all();
    }
    t.go_to_turn(3, Step::PrecombatMain);
    let wolves = t.all_on_field("Wolves of the Hunt");
    assert_eq!(wolves.len(), 2);
    t.go_to_attackers();
    let elves = t.on_field("Llanowar Elves");
    for attacker in [elves, wolves[0], wolves[1]] {
        let defender = Target::Player(B);
        t.submit(Choice::Attack { attacker, defender });
    }
    if t.asked() == "declare_attackers" {
        t.submit(Choice::Done);
    }
    let bands: Vec<_> = t
        .options()
        .iter()
        .filter(|c| matches!(c, Choice::Band { .. }))
        .collect();
    let (creature, with) = (wolves[1], wolves[0]);
    assert_eq!(bands, [&Choice::Band { creature, with }]);
}

#[test]
fn brimaz_blocks() {
    let mut t = duel((&["Hill Giant"], &[]), (&["Brimaz, King of Oreskos"], &[]));
    t.attack(&["Hill Giant"]);
    t.block(&[("Brimaz, King of Oreskos", "Hill Giant")]);
    t.resolve_all();
    assert_eq!(blockers(&t, "Hill Giant"), ["Brimaz, King of Oreskos", "Cat Soldier"]);
}

#[test]
fn mirror_match() {
    let mut t = duel((&["Hill Giant", "Craw Wurm"], &[]), (&[], &["Mirror Match"]));
    t.attack(&["Hill Giant", "Craw Wurm"]);
    t.to(Step::DeclareBlockers);
    t.cast_and_resolve(B, "Mirror Match", &[]);
    for name in ["Hill Giant", "Craw Wurm"] {
        let both = t.all_on_field(name);
        let (token, real) = match t.game.object(both[0]).unwrap().token {
            true => (both[0], both[1]),
            false => (both[1], both[0]),
        };
        let combat = t.game.combat().unwrap();
        let attack = combat.attackers.iter().find(|a| a.id == real).unwrap();
        assert_eq!(attack.blockers, [token]);
    }
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 20);
    assert_eq!(
        t.game
            .battlefield()
            .iter()
            .filter(|id| t.game.object(**id).unwrap().token)
            .count(),
        0
    );
}

#[test]
fn dazzling_beauty() {
    let mut t = duel((&["Craw Wurm"], &[]), (&[], &["Dazzling Beauty"]));
    t.attack(&["Craw Wurm"]);
    t.to(Step::DeclareBlockers);
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(B, "Dazzling Beauty", &[wurm]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 20);
}

/// It never gets more than four counters.
#[test]
fn clockwork_avian() {
    let mut t = duel((&[], &["Clockwork Avian"]), (&[], &[]));
    t.cast_and_resolve(A, "Clockwork Avian", &[]);
    assert_eq!(counters(&t, "Clockwork Avian", "+1/+0"), 4);
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Clockwork Avian"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), counters(&t, "Clockwork Avian", "+1/+0")), (16, 3));
    t.go_to_turn(5, Step::Upkeep);
    let c = t.activations("Clockwork Avian").remove(0);
    t.submit(c);
    t.submit(Choice::Number(3));
    while t.asked() == "pay_mana" {
        t.submit(Choice::AutoPay);
    }
    t.resolve();
    assert_eq!(t.options(), [Choice::Number(0), Choice::Number(1)]);
    t.submit(Choice::Number(1));
    assert_eq!(counters(&t, "Clockwork Avian", "+1/+0"), 4);
}

/// What it gives lasts.
#[test]
fn natures_blessing() {
    let mut t = duel((&["Nature's Blessing", "Grizzly Bears"], &["Shock"]), (&[], &[]));
    let bear = t.target("Grizzly Bears");
    t.activate(A, "Nature's Blessing", &[bear]);
    t.until(|t| t.asked() == "choose");
    t.submit(Choice::Word("banding".into()));
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.now("Grizzly Bears").has(&Keyword::Banding));
}

#[test]
fn deftblade_elite_provokes() {
    let mut t = duel((&["Deftblade Elite"], &[]), (&["Grizzly Bears"], &[]));
    t.attack(&["Deftblade Elite"]);
    t.whatever();
    t.until(|t| t.asked() == "may");
    t.yes();
    t.until(|t| t.asked() == "declare_blockers");
    assert!(!t.options().contains(&Choice::Done));
}
