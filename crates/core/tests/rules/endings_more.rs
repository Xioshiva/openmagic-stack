//! Ending the turn or the combat phase (rule 725), detain (701.35), provoke (702.39) and
//! effects that last until somebody pays, together with older rules.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: i32) -> Json {
    json!({"gain_life": {"amount": n}})
}
fn has(name: &str, p: i32, t: i32, keywords: Json) -> Json {
    with(creature(name, p, t), json!({"keywords": keywords}))
}
fn bear() -> Json {
    creature("Bear", 2, 2)
}
fn on(name: &str, when: Json, effects: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [trigger(when, effects)]}),
    )
}
fn free(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
/// "End the turn."
fn halt() -> Json {
    free("Halt", json!([{"end": "turn"}]))
}
/// "End the combat phase."
fn peace() -> Json {
    free("Peace", json!([{"end": "combat"}]))
}
fn kill() -> Json {
    instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]))
}
fn each(step: &str) -> Json {
    json!({"step_begins": {"step": step, "whose": "any"}})
}

// ---- The turn ends ----

/// In the upkeep: no card is drawn and nothing of the turn is left.
#[test]
fn in_the_upkeep() {
    let mut t = game(vec![halt(), on("Bell", each("draw"), json!([gain(1)]))])
        .field(A, &["Bell"])
        .hand(A, &["Halt"])
        .start();
    t.go_to_turn(2, Step::Upkeep);
    let cards = t.hand_size(B);
    t.cast(A, "Halt", &[]);
    t.resolve();
    t.until(|t| t.has_priority());
    assert_eq!((t.game.turn(), t.game.step(), t.hand_size(B)), (3, Step::Upkeep, cards));
    assert_eq!(t.life(A), 20);
}

/// In the cleanup step another cleanup step follows (rule 725.1d): there is priority only
/// because something was discarded.
#[test]
fn in_the_cleanup_step() {
    let sorry = on("Sorry", json!({"discards": "you"}), json!([gain(1)]));
    let hand = [vec!["Pebble"; 8], vec!["Halt"]].concat();
    let mut t = game(vec![halt(), sorry]).field(A, &["Sorry"]).hand(A, &hand).start();
    t.until(|t| t.asked() == "discard");
    while t.asked() == "discard" {
        let some = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == "Pebble");
        let one = t.options().iter().find(some).cloned().unwrap();
        t.submit(one);
    }
    while !t.has_priority() {
        t.whatever();
    }
    assert_eq!((t.game.step(), t.has_priority()), (Step::Cleanup, true));
    t.cast(A, "Halt", &[]);
    t.resolve();
    // What triggered is gone, nobody gets priority in the next cleanup step.
    assert_eq!((t.game.turn(), t.game.step(), t.life(A)), (2, Step::Upkeep, 20));
}

/// Extra combat phases are over with the turn, extra turns are not.
#[test]
fn what_was_still_to_come() {
    let more = free(
        "More",
        json!([{"extra_phases": ["combat", "main"]}, {"extra_turn": "you"}]),
    );
    let mut t = game(vec![halt(), more, bear()])
        .field(A, &["Bear"])
        .hand(A, &["Halt", "More"])
        .start();
    t.cast_and_resolve(A, "More", &[]);
    t.cast_and_resolve(A, "Halt", &[]);
    t.until(|t| t.has_priority());
    assert_eq!((t.game.turn(), t.game.active_player()), (2, A));
    t.to(Step::End);
    t.until(|t| t.game.turn() == 3);
    assert_eq!(t.game.active_player(), B);
}

/// What was to happen at the next end step happens in the next turn (a ruling), what was to
/// happen at the end of combat never does, and effects of this turn are over.
#[test]
fn what_was_to_happen_later() {
    let later = |step: &str, until: Json, n: i32| {
        let mut l = json!({"when": each(step), "do": [gain(n)]});
        if !until.is_null() {
            l["until"] = until;
        }
        json!({"later": l})
    };
    let plan = free(
        "Plan",
        json!([
            later("end", json!(null), 1),
            later("end_combat", json!("end_of_turn"), 10),
            {"modify": {"what": {"each": {"type": "creature"}}, "gives": [{"add_pt": [3, 3]}]}}
        ]),
    );
    let mut t = game(vec![halt(), plan, bear()])
        .field(A, &["Bear"])
        .hand(A, &["Halt", "Plan"])
        .start();
    t.attack(&["Bear"]);
    t.cast_and_resolve(A, "Plan", &[]);
    assert_eq!(t.pt("Bear"), (5, 5));
    t.cast(A, "Halt", &[]);
    t.resolve();
    t.until(|t| t.has_priority());
    assert_eq!((t.game.turn(), t.life(A), t.life(B)), (2, 20, 20));
    assert_eq!((t.pt("Bear"), t.object("Bear").tapped), ((2, 2), true));
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.life(A), 21);
}

/// A creature that dies as the turn ends (rule 725.1c) has its "dies" trigger put on the
/// stack in the cleanup step (725.1f), and something that is true all the time triggers again.
#[test]
fn it_dies_on_the_way() {
    let last = instant(
        "Last",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [-3, -3]}]}}, {"end": "turn"}]),
    );
    let grave = on("Grave", json!({"dies": "any"}), json!([gain(1)]));
    let mut t = game(vec![last, grave, bear()])
        .field(A, &["Bear", "Grave"])
        .hand(A, &["Last"])
        .start();
    let it = t.target("Bear");
    t.cast(A, "Last", &[it]);
    t.resolve();
    assert_eq!((t.game.step(), t.game.stack().len()), (Step::Cleanup, 1));
    t.resolve_all();
    assert_eq!((t.life(A), t.game.turn()), (21, 1));
}

/// "When there are no creatures": 1 life and a Cat.
fn alone() -> [Json; 2] {
    let alone = json!({"state": {"not": {"at_least": [{"count": {"type": "creature"}}, 1]}}});
    let alone = on("Alone", alone, json!([gain(1), {"create_token": {"token": "Cat"}}]));
    [
        with(alone, json!({"cost": "{0}"})),
        with(creature("Cat", 1, 1), json!({"token": true})),
    ]
}

/// What triggers because something is true has left the stack without doing anything, so it
/// triggers again (rule 603.8), once.
#[test]
#[ignore = "engine: it triggers twice"]
fn it_is_still_true() {
    let mut t = game([&alone()[..], &[halt()]].concat())
        .field(A, &["Alone"])
        .hand(A, &["Halt"])
        .start();
    t.until(|t| !t.game.stack().is_empty());
    t.cast(A, "Halt", &[]);
    t.resolve();
    assert_eq!((t.game.step(), t.life(A)), (Step::Cleanup, 20));
    t.resolve_all();
    assert_eq!((t.life(A), t.all_on_field("Cat").len()), (21, 1));
}

/// The same if it becomes true in the cleanup step, as effects wear off.
#[test]
#[ignore = "engine: it triggers twice"]
fn it_becomes_true_as_effects_wear_off() {
    let wall = card(
        "Wall",
        json!({"types": ["artifact"], "abilities": [{"activated": {"cost": [{"mana": "{0}"}], "do": {
            "effects": [{"modify": {"what": "this", "gives": [{"add_type": "creature"}, {"set_pt": [2, 2]}]}}]
        }}}]}),
    );
    let mut t = game([&alone()[..], &[wall]].concat())
        .field(A, &["Wall"])
        .hand(A, &["Alone"])
        .start();
    t.activate(A, "Wall", &[]);
    t.resolve_all();
    t.cast_and_resolve(A, "Alone", &[]);
    t.to(Step::Cleanup);
    assert_eq!((t.life(A), t.has_priority()), (20, true));
    t.resolve_all();
    assert_eq!((t.life(A), t.all_on_field("Cat").len()), (21, 1));
}

/// The spell is already exiled when rebound or buyback would do something with it, and an
/// Adventure that was only on the stack can't be followed by its creature.
#[test]
fn what_the_spell_becomes() {
    let again = with(halt(), json!({"keywords": ["rebound"]}));
    let mut t = game(vec![again]).hand(A, &["Halt"]).start();
    t.cast_and_resolve(A, "Halt", &[]);
    t.until(|t| t.asked() != "priority" || t.game.turn() == 4);
    assert_eq!((t.game.turn(), t.game.exile().len()), (4, 1));

    let back = with(
        halt(),
        json!({"optional_costs": [{"name": "buyback", "cost": {"pay_life": 3}}]}),
    );
    let mut t = game(vec![back]).hand(A, &["Halt"]).start();
    let id = t.in_hand(A, "Halt");
    t.submit(Choice::Cast(id));
    while !t.has_priority() {
        t.yes();
    }
    assert_eq!(t.life(A), 17);
    t.resolve_all();
    assert!(t.in_exile("Halt"));

    let quest = json!({"name": "Quest", "cost": "{0}", "types": ["instant"], "spell": {"effects": [gain(1)]}});
    let knight = with(
        bear(),
        json!({"name": "Knight", "cost": "{0}", "layout": "adventure", "faces": [quest]}),
    );
    let mut t = game(vec![halt(), knight]).hand(A, &["Halt", "Knight"]).start();
    t.cast_by(A, "Quest", "");
    t.cast(A, "Halt", &[]);
    t.resolve();
    assert!(t.in_exile("Knight"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!t.castable("Knight"));
}

/// A commander that was exiled from the stack can go back to the command zone (903.9a).
#[test]
fn a_commander_on_the_stack() {
    let boss = with(
        bear(),
        json!({"name": "Boss", "supertypes": ["legendary"], "cost": "{0}"}),
    );
    let mut t = game(vec![halt(), boss])
        .commanders(A, &["Boss"])
        .hand(B, &["Halt"])
        .start();
    t.cast_commander(A, "Boss");
    t.cast(B, "Halt", &[]);
    t.resolve();
    assert_ne!(t.asked(), "priority", "a question about the commander");
    t.yes();
    t.until(|t| t.has_priority());
    assert!(t.in_command(A, "Boss").is_some());
    assert_eq!(t.game.turn(), 2);
}

/// A copy ends the turn as well, and is gone.
#[test]
fn a_copy_of_it() {
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let mut t = game(vec![halt(), echo]).hand(A, &["Halt"]).hand(B, &["Echo"]).start();
    t.cast(A, "Halt", &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Echo", &[spell]);
    t.resolve_all();
    t.until(|t| t.has_priority());
    assert_eq!(t.game.turn(), 2);
    let gone: Vec<String> = t.game.exile().iter().map(|id| t.game.name(*id)).collect();
    assert_eq!(gone, ["Halt"]);
}

// ---- The combat ends ----

/// An extra combat phase comes next, and what lasts until the end of combat is over, the
/// mana from firebending too.
#[test]
fn another_combat_follows() {
    let more = free("More", json!([{"extra_phases": ["combat"]}]));
    let fox = has("Fox", 2, 2, json!([{"firebending": 2}, "vigilance"]));
    let mut t = game(vec![peace(), more, fox])
        .field(A, &["Fox"])
        .hand(A, &["Peace", "More"])
        .start();
    t.attack(&["Fox"]);
    t.resolve_all();
    assert_eq!(t.game.player(A).mana.total(), 2);
    t.cast_and_resolve(A, "More", &[]);
    t.cast_and_resolve(A, "Peace", &[]);
    assert_eq!(t.game.player(A).mana.total(), 0);
    t.until(|t| t.asked() == "declare_attackers");
    assert_eq!((t.game.turn(), t.life(B)), (1, 20));
    t.attack(&["Fox"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.game.turn(), t.life(B)), (1, 18));
}

/// No "at end of combat" trigger (rule 725.2e). A creature that dies as it ends is put on the
/// stack in the main phase (725.2f), and what attacked has attacked.
#[test]
fn a_peaceful_main_phase() {
    let sad = instant(
        "Sad",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [-3, -3]}]}}, {"end": "combat"}]),
    );
    let raid = json!({"at_least": [{"happened": {"attack_with": {}}}, 1]});
    let loot = free("Loot", json!([{"if": {"is": raid, "then": [gain(100)]}}]));
    let mut t = game(vec![
        sad,
        loot,
        bear(),
        on("Grave", json!({"dies": "any"}), json!([gain(1)])),
        on("Horn", each("end_combat"), json!([gain(10)])),
    ])
    .field(A, &["Bear", "Grave", "Horn"])
    .hand(A, &["Sad", "Loot"])
    .start();
    t.attack(&["Bear"]);
    let it = t.target("Bear");
    t.cast(A, "Sad", &[it]);
    t.resolve();
    assert_eq!((t.game.step(), t.game.stack().len()), (Step::PostcombatMain, 1));
    t.resolve_all();
    t.cast_and_resolve(A, "Loot", &[]);
    assert_eq!(t.life(A), 121);
}

// ---- Detain ----

fn arrest() -> Json {
    instant(
        "Arrest",
        &[json!({"permanent": "any"})],
        json!([{"action": {"detain": {"target": 0}}}]),
    )
}

/// A land that is detained makes no mana, for nobody who counts what can be paid either.
#[test]
fn a_detained_land() {
    let dear = with(free("Dear", json!([gain(1)])), json!({"cost": "{1}"}));
    let mut t = game(vec![arrest(), dear, mana_rock("Rock", "{C}")])
        .field(B, &["Rock"])
        .hand(A, &["Arrest"])
        .hand(B, &["Dear"])
        .start();
    t.give_priority(B);
    assert!(t.castable("Dear"));
    let rock = t.target("Rock");
    t.pass();
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Arrest", &[rock]);
    t.give_priority(B);
    assert!(!t.castable("Dear") && t.activations("Rock").is_empty());
    t.go_to_turn(3, Step::Upkeep);
    t.give_priority(B);
    assert!(t.castable("Dear"));
}

/// Something that already attacks goes on (a ruling), what turns into a creature later can't
/// attack, and a detained creature can still crew.
#[test]
fn attackers_and_vehicles() {
    let mut t = game(vec![arrest(), bear()])
        .field(A, &["Bear"])
        .hand(B, &["Arrest"])
        .start();
    t.attack(&["Bear"]);
    let it = t.target("Bear");
    t.cast_and_resolve(B, "Arrest", &[it]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 18);

    let cart = |name: &str| {
        let cart = json!({"types": ["artifact"], "subtypes": ["Vehicle"], "power": 3, "toughness": 3, "keywords": [{"crew": 1}]});
        card(name, cart)
    };
    let mut t = game(vec![arrest(), bear(), cart("Cart"), cart("Car")])
        .field(B, &["Bear", "Cart", "Car"])
        .hand(A, &["Arrest", "Arrest"])
        .start();
    for name in ["Bear", "Cart"] {
        let it = t.target(name);
        t.cast_and_resolve(A, "Arrest", &[it]);
    }
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.activations("Cart").is_empty());
    t.activate(B, "Car", &[]);
    t.whatever();
    t.resolve_all();
    assert!(t.object("Bear").tapped);
    t.go_to_attackers();
    let car = t.on_field("Car");
    let attacks: Vec<&Choice> = t
        .options()
        .iter()
        .filter(|c| matches!(c, Choice::Attack { .. }))
        .collect();
    assert!(attacks
        .iter()
        .all(|c| matches!(c, Choice::Attack { attacker, .. } if *attacker == car)));
    assert_eq!(attacks.len(), 1);
}

/// It lasts until the next turn of the player who did it: an extra turn counts, and if the
/// player leaves, until that turn would have begun (rule 800.4m).
#[test]
fn until_whose_turn() {
    let more = free("More", json!([{"extra_turn": "you"}]));
    let monk = with(
        creature("Monk", 1, 1),
        json!({"abilities": [{"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [gain(1)]}}}]}),
    );
    let c = PlayerId(2);
    let table = || {
        game(vec![arrest(), more.clone(), monk.clone()])
            .players(3)
            .field(c, &["Monk"])
            .hand(A, &["Arrest", "More"])
            .start()
    };
    let can = |t: &mut Table| {
        t.give_priority(c);
        !t.activations("Monk").is_empty()
    };
    let mut t = table();
    let it = t.target("Monk");
    t.cast_and_resolve(A, "Arrest", &[it]);
    t.cast_and_resolve(A, "More", &[]);
    assert!(!can(&mut t));
    t.go_to_turn(2, Step::Upkeep);
    assert!(can(&mut t));

    let mut t = table();
    let it = t.target("Monk");
    t.cast_and_resolve(A, "Arrest", &[it]);
    t.leave(A);
    t.go_to_turn(3, Step::Upkeep);
    assert!(!can(&mut t), "still detained in the turn of its controller");
    t.go_to_turn(4, Step::Upkeep);
    assert!(can(&mut t));
}

// ---- Provoke ----

fn ram(more: &[&str]) -> Json {
    has("Ram", 5, 3, json!([&["provoke"], more].concat()))
}
/// Attacks with the Ram, which provokes this creature. The defending player blocks next.
fn provoke(t: &mut Table, name: &str) {
    t.attack(&["Ram"]);
    let it = t.target(name);
    while !t.has_priority() {
        let target = t.asked() == "choose_target";
        t.submit(if target {
            Choice::Target(it)
        } else {
            t.options()[0].clone()
        });
    }
    t.resolve();
    if t.asked() == "may" {
        t.yes();
    }
}
/// What the defending player can do first.
fn first_answers(t: &mut Table) -> (Vec<String>, bool) {
    t.until(|t| t.asked() == "declare_blockers" || t.game.step() == Step::PostcombatMain);
    let name = |c: &Choice| match c {
        Choice::Block { blocker, .. } => Some(t.game.name(*blocker)),
        _ => None,
    };
    let mut names: Vec<String> = t.options().iter().filter_map(name).collect();
    names.sort();
    // Who can't block at all is not asked.
    (
        names,
        t.options().contains(&Choice::Done) || t.asked() != "declare_blockers",
    )
}

/// A tapped creature is untapped for it. One that can't block what provoked it has to do
/// nothing.
#[test]
fn who_is_provoked() {
    let lazy = with(
        bear(),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"rule": "cant_block"}]}}]}),
    );
    for (more, bear, has_to) in [
        (vec![], bear(), true),
        (vec!["flying"], bear(), false),
        (vec!["menace"], bear(), false),
        (vec![], lazy, false),
    ] {
        let tap = instant("Tap", &[a_creature()], json!([{"tap": {"target": 0}}]));
        let mut t = game(vec![ram(&more), bear, tap])
            .field(A, &["Ram"])
            .field(B, &["Bear"])
            .hand(A, &["Tap"])
            .start();
        let it = t.target("Bear");
        t.cast_and_resolve(A, "Tap", &[it]);
        provoke(&mut t, "Bear");
        assert!(!t.object("Bear").tapped);
        let (who, done) = first_answers(&mut t);
        assert_eq!((who == ["Bear"], !done), (has_to, has_to), "{more:?}");
    }
}

/// With menace the other creature has to help, because that is how the most creatures that
/// have to block do it (rule 509.1c).
#[test]
fn provoked_by_menace() {
    let mut t = game(vec![ram(&["menace"]), bear(), creature("Ox", 3, 4)])
        .field(A, &["Ram"])
        .field(B, &["Bear", "Ox"])
        .start();
    provoke(&mut t, "Bear");
    let (_, done) = first_answers(&mut t);
    assert!(!done);
    t.block(&[("Bear", "Ram"), ("Ox", "Ram")]);
    t.to(Step::PostcombatMain);
    assert!(!t.lives("Ram"));
}

/// It is only about this combat.
#[test]
fn provoked_once() {
    let more = free(
        "More",
        json!([{"extra_phases": ["combat"]}, {"untap": {"each": {"named": "Ram"}}}]),
    );
    let mut t = game(vec![ram(&["flying"]), creature("Hawk", 1, 9), more])
        .field(A, &["Ram"])
        .field(B, &["Hawk"])
        .hand(A, &["More"])
        .start();
    provoke(&mut t, "Hawk");
    t.cast_and_resolve(A, "More", &[]);
    t.until(|t| t.asked() == "declare_attackers");
    t.attack(&["Ram"]);
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve();
    t.no();
    let (_, done) = first_answers(&mut t);
    assert!(done);
}

// ---- Until somebody pays ----

/// "{0}, {T}: This loses this ability and becomes an Aura enchantment with enchant creature.
/// Attach it to target creature. You may pay {0} to end this effect."
fn leech() -> Json {
    let gives = json!(["lose_this_ability", {"set_types": ["enchantment"]}, {"add_subtype": "Aura"}, {"enchants": {"type": "creature"}}]);
    let turn = json!({"cost": [{"mana": "{0}"}, "tap"], "do": {
        "targets": [{"what": a_creature()}],
        "effects": [
            {"modify": {"what": "this", "gives": gives, "until": {"until_paid": "{0}"}}},
            {"attach": {"what": "this", "to": {"target": 0}}}
        ]
    }});
    let more = json!({"static": {"affects": "host", "gives": [{"add_pt": [2, 2]}]}});
    with(
        creature("Leech", 1, 1),
        json!({"abilities": [{"activated": turn}, more]}),
    )
}
fn end_it(t: &Table) -> Option<Choice> {
    let end = |c: &&Choice| {
        matches!(
            c,
            Choice::Special {
                action: SpecialAction::EndEffect,
                ..
            }
        )
    };
    t.options().iter().find(end).cloned()
}

/// It can't be attached to itself: then it is an Aura on nothing and dies.
#[test]
fn a_leech_on_itself() {
    let mut t = game(vec![leech()]).field(A, &["Leech"]).start();
    let it = t.target("Leech");
    t.activate(A, "Leech", &[it]);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Leech"));
}

/// The one who activated it pays, whoever controls the Leech by then. It keeps its counters,
/// and it can attack again at once if it was there all the time.
#[test]
fn who_pays_for_the_leech() {
    let steal = instant(
        "Steal",
        &[json!({"permanent": {"type": "enchantment"}})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let grow = instant(
        "Grow",
        &[a_creature()],
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
    );
    let mut t = game(vec![leech(), steal, grow, bear()])
        .field(A, &["Leech", "Bear"])
        .hand(A, &["Grow"])
        .hand(B, &["Steal"])
        .start();
    let (it, host) = (t.target("Leech"), t.target("Bear"));
    t.cast_and_resolve(A, "Grow", &[it]);
    t.activate(A, "Leech", &[host]);
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (4, 4));
    t.cast_and_resolve(B, "Steal", &[it]);
    assert_eq!((t.now("Leech").controller, t.pt("Bear")), (B, (4, 4)));
    t.give_priority(B);
    assert_eq!(end_it(&t), None);
    t.to(Step::End);
    t.give_priority(A);
    let end = end_it(&t).expect("the one who activated it can end it");
    t.submit(end);
    t.until(|t| t.has_priority());
    assert_eq!(
        (t.now("Leech").controller, t.pt("Leech"), t.pt("Bear")),
        (B, (2, 2), (2, 2))
    );
}

/// Each activation is an effect of its own, and to pay for one leaves the other.
#[test]
#[ignore = "engine: the first payment ends both"]
fn a_leech_twice() {
    let wake = instant("Wake", &[a_creature()], json!([{"untap": {"target": 0}}]));
    let mut t = game(vec![leech(), wake, bear(), creature("Ox", 3, 4)])
        .field(A, &["Leech", "Bear", "Ox"])
        .hand(A, &["Wake"])
        .start();
    let (it, bear, ox) = (t.target("Leech"), t.target("Bear"), t.target("Ox"));
    t.activate(A, "Leech", &[bear]);
    t.cast(A, "Wake", &[it]);
    t.resolve();
    t.activate(A, "Leech", &[ox]);
    t.resolve_all();
    assert_eq!((t.object("Leech").attached_to, t.pt("Bear")), (bear.object(), (4, 4)));
    t.submit(end_it(&t).unwrap());
    t.until(|t| t.has_priority());
    assert!(!t.now("Leech").is_creature() && end_it(&t).is_some());
    t.submit(end_it(&t).unwrap());
    t.until(|t| t.has_priority());
    assert!(t.now("Leech").is_creature());
}

/// A copy of the Aura is the creature that it was (rule 707.2).
#[test]
fn a_copy_of_the_leech() {
    let twin = instant(
        "Twin",
        &[json!({"permanent": "any"})],
        json!([{"create_copy": {"of": {"target": 0}}}]),
    );
    let mut t = game(vec![leech(), twin, bear()])
        .field(A, &["Leech", "Bear"])
        .hand(A, &["Twin"])
        .start();
    let (it, bear) = (t.target("Leech"), t.target("Bear"));
    t.activate(A, "Leech", &[bear]);
    t.resolve_all();
    t.cast_and_resolve(A, "Twin", &[it]);
    let kinds = t.all_on_field("Leech").into_iter();
    let kinds: Vec<bool> = kinds
        .map(|id| t.game.characteristics(id).unwrap().is_creature())
        .collect();
    assert_eq!(kinds, [false, true]);
}

/// If what it is on stops being a creature or is protected from it, it goes to the graveyard;
/// if the effect has ended before, it stays.
#[test]
fn the_leech_loses_its_host() {
    let ward = |name: &str, gives: Json| {
        instant(
            name,
            &[a_creature()],
            json!([{"modify": {"what": {"target": 0}, "gives": gives}}]),
        )
    };
    let stone = ward("Stone", json!([{"set_types": ["artifact"]}]));
    let shield = ward(
        "Shield",
        json!([{"add_keyword": {"protection": {"type": "enchantment"}}}]),
    );
    for (spell, first) in [("Stone", false), ("Shield", false), ("Shield", true), ("Kill", true)] {
        let mut t = game(vec![leech(), stone.clone(), shield.clone(), kill(), bear()])
            .field(A, &["Leech", "Bear"])
            .hand(A, &[spell])
            .start();
        let bear = t.target("Bear");
        t.activate(A, "Leech", &[bear]);
        t.resolve_all();
        t.cast(A, spell, &[bear]);
        if first {
            t.submit(end_it(&t).unwrap());
        }
        t.resolve_all();
        assert_eq!(t.lives("Leech"), first, "{spell}");
    }
}
