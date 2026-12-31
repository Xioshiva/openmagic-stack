//! Banding (rule 702.22), attackers that become blocked by an effect, and creatures that
//! enter blocking (rule 509.4), together with older rules.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn has(name: &str, p: i32, t: i32, keywords: Json) -> Json {
    with(creature(name, p, t), json!({"keywords": keywords}))
}
fn hero() -> Json {
    has("Hero", 1, 1, json!(["banding"]))
}
fn bear() -> Json {
    creature("Bear", 2, 2)
}
fn ox() -> Json {
    creature("Ox", 3, 6)
}
/// Something of its own happens to this creature: so much life.
fn feels(c: Json, when: &str, life: i32) -> Json {
    let when = json!({when: "this"});
    with(
        c,
        json!({"abilities": [trigger(when, json!([{"gain_life": {"amount": life}}]))]}),
    )
}
fn does(name: &str, targets: &[Json], effects: Json) -> Json {
    instant(name, targets, effects)
}
fn kill() -> Json {
    does("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]))
}
/// "Target unblocked creature becomes blocked."
fn curtain() -> Json {
    does(
        "Curtain",
        &[json!({"permanent": "unblocked"})],
        json!([{"become_blocked": {"target": 0}}]),
    )
}
/// "Create a Cat that is blocking target attacking creature."
fn guard() -> [Json; 2] {
    let make = json!([{"create_token": {"token": "Cat", "attacking": {"blocking": {"target": 0}}}}]);
    let cat = with(creature("Cat", 1, 1), json!({"token": true}));
    [cat, does("Guard", &[json!({"permanent": "attacking"})], make)]
}

/// `creature` joins `with`, as a band.
fn band(t: &mut Table, creature: &str, with: &str) {
    let (creature, with) = (t.on_field(creature), t.on_field(with));
    t.submit(Choice::Band { creature, with });
    if t.asked() == "form_bands" {
        t.submit(Choice::Done);
    }
}
fn blockers(t: &Table, name: &str) -> Vec<String> {
    let id = t.on_field(name);
    let a = t.game.combat().unwrap().attackers.iter().find(|a| a.id == id).unwrap();
    a.blockers.iter().map(|b| t.game.name(*b)).collect()
}
fn blocked(t: &Table, name: &str) -> bool {
    let id = t.on_field(name);
    let mut all = t.game.combat().unwrap().attackers.iter();
    all.find(|a| a.id == id).unwrap().blocked
}
/// Who divides the first damage that has to be divided.
fn divides(t: &mut Table) -> PlayerId {
    t.until(|t| matches!(t.kind(), DecisionKind::AssignDamage { .. }) || t.game.step() == Step::PostcombatMain);
    assert_ne!(t.game.step(), Step::PostcombatMain, "nobody divides anything");
    t.player_to_act()
}

/// What can't be blocked, flies or needs two blockers is blocked with the rest of its band
/// (rule 702.22h), and does not count as unblocked.
#[test]
fn what_nobody_could_block() {
    let more = json!({"abilities": [{"static": {"affects": "this", "gives": [{"rule": "cant_be_blocked"}]}}]});
    for other in [
        with(has("Bird", 2, 2, json!([])), more),
        has("Bird", 2, 2, json!(["flying"])),
        has("Bird", 2, 2, json!(["menace"])),
        has("Bird", 2, 2, json!(["shadow"])),
    ] {
        let mut other = other;
        let blocked = trigger(
            json!({"becomes_blocked": "this"}),
            json!([{"gain_life": {"amount": 1}}]),
        );
        let not = trigger(json!({"unblocked": "this"}), json!([{"gain_life": {"amount": 10}}]));
        let mut all = other["abilities"].as_array().cloned().unwrap_or_default();
        all.extend([blocked, not]);
        other["abilities"] = json!(all);
        let mut t = game(vec![hero(), other, ox()])
            .field(A, &["Hero", "Bird"])
            .field(B, &["Ox"])
            .start();
        t.attack(&["Hero", "Bird"]);
        band(&mut t, "Bird", "Hero");
        t.block(&[("Ox", "Hero")]);
        t.resolve_all();
        assert_eq!((blockers(&t, "Bird"), t.life(A)), (vec!["Ox".to_string()], 21));
        t.to(Step::PostcombatMain);
        assert_eq!((t.life(B), t.object("Ox").damage), (20, 3));
    }
}

/// Everything that is able to has to block the Hero, and so the Bear is blocked by all.
#[test]
fn a_lure_in_a_band() {
    let lure = json!({"static": {"affects": "this", "gives": [{"combat": {"lures": "any"}}]}});
    let mut t = game(vec![
        with(hero(), json!({"abilities": [lure]})),
        bear(),
        ox(),
        creature("Elk", 1, 3),
    ])
    .field(A, &["Hero", "Bear"])
    .field(B, &["Ox", "Elk"])
    .start();
    t.attack(&["Hero", "Bear"]);
    band(&mut t, "Bear", "Hero");
    t.block(&[("Ox", "Hero"), ("Elk", "Hero")]);
    let mut all = blockers(&t, "Bear");
    all.sort();
    assert_eq!(all, ["Elk", "Ox"]);
    // Both blockers are divided by the attacking player, and so are the attackers.
    for _ in 0..3 {
        assert_eq!(divides(&mut t), A);
        t.submit(t.options()[0].clone());
    }
}

/// Who blocks two of a band blocks each of them only once.
#[test]
fn two_of_them_are_blocked() {
    let wide = json!({"abilities": [{"static": {"affects": "this", "gives": [{"block_more": 1}]}}]});
    let mut t = game(vec![hero(), bear(), with(ox(), wide)])
        .field(A, &["Hero", "Bear"])
        .field(B, &["Ox"])
        .start();
    t.attack(&["Hero", "Bear"]);
    band(&mut t, "Bear", "Hero");
    t.block(&[("Ox", "Hero"), ("Ox", "Bear")]);
    assert_eq!((blockers(&t, "Hero").len(), blockers(&t, "Bear").len()), (1, 1));
    t.to(Step::PostcombatMain);
    assert_eq!((t.object("Ox").damage, t.life(B)), (3, 20));
}

/// What leaves combat leaves the band (rule 702.22f): before the blocks it takes nobody
/// with it, and afterwards the others stay blocked.
#[test]
fn one_of_them_dies() {
    let table = || {
        let mut t = game(vec![hero(), bear(), ox(), kill()])
            .field(A, &["Hero", "Bear"])
            .field(B, &["Ox"])
            .hand(B, &["Kill"])
            .start();
        t.attack(&["Hero", "Bear"]);
        band(&mut t, "Bear", "Hero");
        t
    };
    let mut t = table();
    let hero = t.target("Hero");
    t.cast_and_resolve(B, "Kill", &[hero]);
    t.go_to_blockers();
    t.submit(Choice::Done);
    assert!(!blocked(&t, "Bear"));

    let mut t = table();
    let hero = t.target("Hero");
    t.block(&[("Ox", "Hero")]);
    t.cast_and_resolve(B, "Kill", &[hero]);
    assert!(blocked(&t, "Bear"));
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.object("Ox").damage, t.lives("Bear")), (20, 2, false));

    // If it is the blocker that dies, all of the band stays blocked (rule 509.1h).
    let mut t = table();
    let ox = t.target("Ox");
    t.block(&[("Ox", "Hero")]);
    t.cast_and_resolve(B, "Kill", &[ox]);
    assert!(blocked(&t, "Bear") && blocked(&t, "Hero"));
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 20);
}

/// Attackers in a band and blockers with banding: each player divides the damage that is
/// dealt to their own creatures (rules 702.22j, 702.22k).
#[test]
fn banding_on_both_sides() {
    let mut t = game(vec![hero(), bear(), has("Monk", 2, 6, json!(["banding"])), ox()])
        .field(A, &["Hero", "Bear"])
        .field(B, &["Monk", "Ox"])
        .start();
    t.attack(&["Hero", "Bear"]);
    band(&mut t, "Bear", "Hero");
    t.block(&[("Monk", "Hero"), ("Ox", "Hero")]);
    let mut seen = vec![];
    while t.game.step() != Step::PostcombatMain {
        if let DecisionKind::AssignDamage { attacker, .. } = t.kind() {
            seen.push((t.game.name(*attacker), t.player_to_act()));
            // Everything goes to the first one.
            t.submit(t.options().last().unwrap().clone());
        } else {
            t.pass();
        }
    }
    for (name, player) in &seen {
        let theirs = ["Hero", "Bear"].contains(&name.as_str());
        assert_eq!(*player, if theirs { B } else { A }, "{seen:?}");
    }
    assert!(
        seen.iter().any(|x| x.1 == A) && seen.iter().any(|x| x.1 == B),
        "{seen:?}"
    );
}

/// Two blockers of one kind, one of which "bands with others" of that kind, let the
/// defending player divide the damage (rule 702.22j). One alone does not.
#[test]
fn blockers_that_band_with_others() {
    let wolf = |name: &str, k: Json| with(has(name, 1, 3, k), json!({"subtypes": ["Wolf"]}));
    let pack = json!([{"bands_with_other": {"subtype": "Wolf"}}]);
    for (blocks, who) in [(["Alpha", "Beta"], B), (["Alpha", "Elk"], A), (["Beta", "Elk"], A)] {
        let cards = vec![
            creature("Bull", 4, 9),
            wolf("Alpha", pack.clone()),
            wolf("Beta", json!([])),
            creature("Elk", 1, 3),
        ];
        let mut t = game(cards).field(A, &["Bull"]).field(B, &blocks).start();
        t.attack(&["Bull"]);
        t.block(&blocks.map(|b| (b, "Bull")));
        assert_eq!(divides(&mut t), who, "{blocks:?}");
    }
}

/// Two that attack as a band are not alone.
#[test]
fn a_band_is_not_alone() {
    let exalted = has("Squire", 1, 1, json!(["exalted"]));
    let mut t = game(vec![hero(), bear(), exalted])
        .field(A, &["Hero", "Bear", "Squire"])
        .start();
    t.attack(&["Hero", "Bear"]);
    band(&mut t, "Bear", "Hero");
    t.resolve_all();
    assert_eq!((t.pt("Hero"), t.pt("Bear")), ((1, 1), (2, 2)));
}

/// Bushido and rampage count for each of the band, also if an effect blocks them.
#[test]
fn bushido_and_rampage() {
    let samurai = has("Samurai", 2, 5, json!([{"bushido": 1}, "banding"]));
    let beast = has("Beast", 3, 5, json!([{"rampage": 2}]));
    let cards = || vec![samurai.clone(), beast.clone(), ox(), creature("Elk", 1, 3), curtain()];
    let mut t = game(cards())
        .field(A, &["Samurai", "Beast"])
        .field(B, &["Ox", "Elk"])
        .start();
    t.attack(&["Samurai", "Beast"]);
    band(&mut t, "Beast", "Samurai");
    t.block(&[("Ox", "Samurai"), ("Elk", "Beast")]);
    t.resolve_all();
    assert_eq!((t.pt("Samurai"), t.pt("Beast")), ((3, 6), (5, 7)));

    let mut t = game(cards())
        .field(A, &["Samurai", "Beast"])
        .hand(B, &["Curtain"])
        .start();
    t.attack(&["Samurai", "Beast"]);
    band(&mut t, "Beast", "Samurai");
    t.to(Step::DeclareBlockers);
    let beast = t.target("Beast");
    t.cast_and_resolve(B, "Curtain", &[beast]);
    assert_eq!((t.pt("Samurai"), t.pt("Beast")), ((3, 6), (3, 5)));
}

/// Something that enters blocking one of a band blocks all of it, even what flies, and each
/// of them becomes blocked by a creature.
#[test]
fn a_guard_for_a_band() {
    let when = json!({"blocked_by": {"who": "any", "by": "any"}});
    let one = json!({"types": ["enchantment"], "abilities": [trigger(when, json!([{"gain_life": {"amount": 1}}]))]});
    let mut cards = vec![hero(), has("Bird", 2, 2, json!(["flying"])), card("One", one)];
    cards.extend(guard());
    let mut t = game(cards)
        .field(A, &["Hero", "Bird", "One"])
        .hand(B, &["Guard"])
        .start();
    t.attack(&["Hero", "Bird"]);
    band(&mut t, "Bird", "Hero");
    t.to(Step::DeclareBlockers);
    let bird = t.target("Bird");
    t.cast_and_resolve(B, "Guard", &[bird]);
    assert_eq!(
        (blockers(&t, "Hero"), blockers(&t, "Bird")),
        (vec!["Cat".to_string()], vec!["Cat".to_string()])
    );
    assert_eq!(t.life(A), 22);
    assert_eq!(divides(&mut t), A);
}

// ---- Blocked by nothing ----

/// Trample gets through, everything else does not (rules 510.1c, 702.19e, a ruling).
#[test]
fn trample_through_nothing() {
    for (name, keywords, left) in [
        ("Ram", json!(["trample"]), 16),
        ("Ram", json!([]), 20),
        ("Ram", json!(["double_strike", "trample"]), 12),
    ] {
        let mut t = game(vec![has(name, 4, 4, keywords.clone()), curtain()])
            .field(A, &[name])
            .hand(B, &["Curtain"])
            .start();
        t.attack(&[name]);
        t.to(Step::DeclareBlockers);
        let ram = t.target(name);
        t.cast_and_resolve(B, "Curtain", &[ram]);
        t.to(Step::PostcombatMain);
        assert_eq!(t.life(B), left, "{keywords}");
    }
}

/// It is not unblocked any more: no ninja takes its place, and a second Curtain has nothing
/// to do. What triggered as it was not blocked still happens.
#[test]
fn no_ninja() {
    let spy = feels(bear(), "unblocked", 5);
    let ninja = with(has("Ninja", 3, 3, json!([{"ninjutsu": "{0}"}])), json!({"cost": "{9}"}));
    for blocked in [false, true] {
        let mut t = game(vec![spy.clone(), ninja.clone(), curtain()])
            .field(A, &["Bear"])
            .hand(A, &["Ninja"])
            .hand(B, &["Curtain", "Curtain"])
            .start();
        t.attack(&["Bear"]);
        t.to(Step::DeclareBlockers);
        assert_eq!(t.game.stack().len(), 1);
        if blocked {
            let bear = t.target("Bear");
            t.cast(B, "Curtain", &[bear]);
            t.resolve();
        }
        let ninja = t.in_hand(A, "Ninja");
        assert_eq!(!t.activations_of(ninja).is_empty(), !blocked);
        t.give_priority(B);
        assert_eq!(t.castable("Curtain"), !blocked);
        t.resolve_all();
        assert_eq!(t.life(A), 25);
    }
}

// ---- Entering blocking ----

/// It comes after the first of two strikes, and stops the second one.
#[test]
fn between_two_strikes() {
    let mut cards = vec![has("Fox", 2, 2, json!(["double_strike"]))];
    cards.extend(guard());
    let mut t = game(cards).field(A, &["Fox"]).hand(B, &["Guard"]).start();
    t.attack(&["Fox"]);
    t.to(Step::FirstStrikeDamage);
    assert_eq!(t.life(B), 18);
    let fox = t.target("Fox");
    t.cast_and_resolve(B, "Guard", &[fox]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.object("Fox").damage), (18, 1));
    assert!(t.all_on_field("Cat").is_empty());
}

/// It blocks what attacks a planeswalker or a battle that its controller defends, and in a
/// game of three only what attacks its own side (rule 509.4a).
#[test]
fn whose_side_it_defends() {
    let walker = json!({"name": "Walker", "types": ["planeswalker"], "loyalty": 4, "cost": "{0}"});
    let mut cards = vec![bear(), walker.clone()];
    cards.extend(guard());
    let mut t = game(cards.clone())
        .field(A, &["Bear"])
        .field(B, &["Walker"])
        .hand(B, &["Guard"])
        .start();
    let walker = t.target("Walker");
    t.attack_what(walker, &["Bear"]);
    t.to(Step::DeclareBlockers);
    let bear = t.target("Bear");
    t.cast_and_resolve(B, "Guard", &[bear]);
    assert_eq!(blockers(&t, "Bear"), ["Cat"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.object("Walker").counters["loyalty"], 4);

    let c = PlayerId(2);
    let mut t = game(cards)
        .players(3)
        .field(A, &["Bear"])
        .hand(B, &["Guard"])
        .hand(c, &["Guard"])
        .start();
    t.attack_what(Target::Player(B), &["Bear"]);
    t.to(Step::DeclareBlockers);
    let bear = t.target("Bear");
    t.cast_and_resolve(c, "Guard", &[bear]);
    assert!(!blocked(&t, "Bear"));
    t.cast_and_resolve(B, "Guard", &[bear]);
    assert!(blocked(&t, "Bear"));
}
