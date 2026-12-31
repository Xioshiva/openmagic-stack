//! Banding (rule 702.22), and attackers that become blocked without a
//! declaration.

use super::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn with_keyword(name: &str, p: i32, t: i32, k: Json) -> Json {
    with(creature(name, p, t), json!({"keywords": [k]}))
}

fn cat() -> Json {
    with(creature("Cat", 1, 1), json!({"token": true}))
}

fn hero() -> Json {
    with_keyword("Hero", 1, 1, json!("banding"))
}

/// `creature` joins `with`, as a band.
fn band(t: &mut Table, creature: &str, with: &str) {
    let (creature, with) = (t.on_field(creature), t.on_field(with));
    t.submit(Choice::Band { creature, with });
}

fn bands(t: &Table) -> Vec<Choice> {
    let is = |c: &&Choice| matches!(c, Choice::Band { .. });
    t.options().iter().filter(is).cloned().collect()
}

fn blockers(t: &Table, name: &str) -> Vec<String> {
    let id = t.on_field(name);
    let a = t.game.combat().unwrap().attackers.iter().find(|a| a.id == id).unwrap();
    a.blockers.iter().map(|b| t.game.name(*b)).collect()
}

/// Rules 702.22c, 702.22h, 702.22k: who blocks one of them blocks both, and
/// the attacking player divides the damage.
#[test]
fn a_band_attacks() {
    let mut t = game(vec![
        hero(),
        with_keyword("Bird", 2, 2, json!("flying")),
        creature("Ox", 3, 4),
    ])
    .field(A, &["Hero", "Bird"])
    .field(B, &["Ox"])
    .start();
    t.attack(&["Bird", "Hero"]);
    assert_eq!((t.asked().as_str(), t.options().len()), ("form_bands", 2));
    band(&mut t, "Hero", "Bird");
    assert!(t.has_priority());
    let view = t.game.view(B);
    assert!(view.combat.iter().all(|a| a.band == Some(1)));
    t.block(&[("Ox", "Hero")]);
    assert_eq!(
        (blockers(&t, "Bird"), blockers(&t, "Hero")),
        (vec!["Ox".to_string()], vec!["Ox".to_string()])
    );
    t.go_to_damage_choice();
    assert_eq!(t.player_to_act(), A);
    t.submit(Choice::Number(0));
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.object("Ox").damage), (20, 3));
    assert!(t.lives("Bird") != t.lives("Hero"), "one of them got all of the damage");
}

/// At most one creature without banding is in a band, and all of it attacks the same.
#[test]
fn who_can_band() {
    let walker = json!({"name": "Walker", "types": ["planeswalker"], "loyalty": 4, "cost": "{0}"});
    let mut t = game(vec![hero(), creature("Bear", 2, 2), creature("Ox", 3, 4), walker])
        .field(A, &["Hero", "Hero", "Bear", "Ox"])
        .field(B, &["Walker"])
        .start();
    let heroes = t.all_on_field("Hero");
    let (bear, ox, walker) = (t.on_field("Bear"), t.on_field("Ox"), t.target("Walker"));
    t.go_to_attackers();
    let b = Target::Player(B);
    for (attacker, defender) in [(bear, b), (ox, walker), (heroes[0], b), (heroes[1], walker)] {
        t.submit(Choice::Attack { attacker, defender });
    }
    let one = Choice::Band {
        creature: heroes[0],
        with: bear,
    };
    let two = Choice::Band {
        creature: heroes[1],
        with: ox,
    };
    assert_eq!(bands(&t), [one.clone(), two.clone()]);
    t.submit(one);
    assert_eq!(bands(&t), [two]);
    t.submit(Choice::Done);
    assert!(t.has_priority());

    let mut t = game(vec![hero(), creature("Bear", 2, 2), creature("Ox", 3, 4)])
        .field(A, &["Hero", "Bear", "Ox"])
        .start();
    t.attack(&["Hero", "Bear", "Ox"]);
    assert_eq!(bands(&t).len(), 2);
    band(&mut t, "Bear", "Hero");
    // The Ox would be the second one without banding.
    assert!(t.has_priority());
}

/// Without banding nobody is asked.
#[test]
fn nobody_bands() {
    let mut t = game(vec![creature("Bear", 2, 2), hero()])
        .field(A, &["Bear", "Bear", "Hero"])
        .start();
    let bears = t.all_on_field("Bear");
    t.go_to_attackers();
    for attacker in bears {
        let defender = Target::Player(B);
        t.submit(Choice::Attack { attacker, defender });
    }
    t.submit(Choice::Done);
    assert!(t.has_priority());
}

/// "Bands with other legendary creatures" (rule 702.22c).
#[test]
fn bands_with_others() {
    let legend = |name| with(creature(name, 2, 2), json!({"supertypes": ["legendary"]}));
    let hall = card(
        "Hall",
        json!({"types": ["land"], "abilities": [{"static": {
            "affects": {"all": [{"color": "W"}, {"supertype": "legendary"}, {"type": "creature"}, {"controller": "you"}]},
            "gives": [{"add_keyword": {"bands_with_other": {"all": [{"supertype": "legendary"}, {"type": "creature"}]}}}]
        }}]}),
    );
    let white = with(legend("Ann"), json!({"colors": ["W"]}));
    let mut t = game(vec![hall, white, legend("Bob"), legend("Cid"), creature("Bear", 2, 2)])
        .field(A, &["Hall", "Ann", "Bob", "Cid", "Bear"])
        .start();
    t.attack(&["Bob", "Cid", "Bear", "Ann"]);
    // Bob and Cid alone are no band.
    assert_eq!(bands(&t).len(), 2);
    band(&mut t, "Ann", "Bob");
    assert_eq!(bands(&t).len(), 1);
    band(&mut t, "Cid", "Bob");
    assert!(t.has_priority());
}

/// Rule 702.22j: against a blocker with banding the defending player divides
/// the damage, and nothing has to trample over.
#[test]
fn blockers_with_banding() {
    let giant = with_keyword("Giant", 6, 6, json!("trample"));
    let shield = with_keyword("Shield", 0, 3, json!("banding"));
    let mut t = game(vec![giant, shield, creature("Bear", 2, 2)])
        .field(A, &["Giant"])
        .field(B, &["Shield", "Bear"])
        .start();
    t.attack(&["Giant"]);
    t.block(&[("Shield", "Giant"), ("Bear", "Giant")]);
    t.go_to_damage_choice();
    assert_eq!(t.player_to_act(), B);
    t.submit(Choice::Number(6));
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.lives("Shield"), t.lives("Bear")), (20, false, true));
}

/// Rule 702.22e: the band stays a band. Rule 702.22f: what is removed is not in it.
#[test]
fn a_band_lasts() {
    let forget = instant(
        "Forget",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"remove_keyword": "banding"}]}}]),
    );
    let charm = card(
        "Drum",
        json!({"types": ["artifact"], "abilities": [{"activated": {"cost": ["tap"], "do": {
            "targets": [{"what": a_creature()}],
            "effects": [{"modify": {
                "what": {"each": {"banded_with": {"target": 0}}},
                "gives": [{"add_keyword": "first_strike"}]
            }}]
        }}}]}),
    );
    let mut t = game(vec![
        hero(),
        forget,
        charm,
        creature("Bear", 2, 2),
        creature("Ox", 3, 4),
    ])
    .field(A, &["Hero", "Bear", "Drum"])
    .field(B, &["Ox"])
    .hand(B, &["Forget"])
    .start();
    t.attack(&["Hero", "Bear"]);
    band(&mut t, "Bear", "Hero");
    let hero = t.target("Hero");
    t.activate(A, "Drum", &[hero]);
    t.resolve_all();
    assert!(t.now("Bear").has(&Keyword::FirstStrike) && !t.now("Hero").has(&Keyword::FirstStrike));
    t.cast_and_resolve(B, "Forget", &[hero]);
    t.block(&[("Ox", "Bear")]);
    assert_eq!(blockers(&t, "Hero"), ["Ox"]);
    // Without banding now the blocker's controller divides its damage.
    t.go_to_damage_choice();
    assert_eq!(t.player_to_act(), B);
}

/// Rule 702.22b: who loses banding does not band with others either.
#[test]
fn banding_is_lost() {
    let keywords = json!({"keywords": ["banding", {"bands_with_other": {"type": "creature"}}]});
    let lose = |name: &str, what: Json| {
        instant(
            name,
            &[a_creature()],
            json!([{"modify": {"what": {"target": 0}, "gives": [what]}}]),
        )
    };
    let some = lose("Some", json!({"lose_named": "bands_with_other"}));
    let all = lose("All", json!({"remove_keyword": "banding"}));
    let mut t = game(vec![with(creature("Hero", 1, 1), keywords), some, all])
        .field(A, &["Hero"])
        .hand(A, &["Some", "All"])
        .start();
    let hero = t.target("Hero");
    assert_eq!(t.now("Hero").keywords.len(), 2);
    t.cast_and_resolve(A, "Some", &[hero]);
    assert_eq!(t.now("Hero").keywords.iter().collect::<Vec<_>>(), [&Keyword::Banding]);
    t.to(Step::End);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "All", &[hero]);
    assert_eq!(t.now("Hero").keywords.len(), 0);
}

// ---- Without a declaration ----

fn curtain() -> Json {
    instant(
        "Curtain",
        &[json!({"permanent": "unblocked"})],
        json!([{"become_blocked": {"target": 0}}]),
    )
}

/// Rules 509.3c, 509.3d, 702.22i: it is blocked by nothing, and so is its band.
#[test]
fn it_becomes_blocked() {
    let gain = |n: i32| json!([{"gain_life": {"amount": n}}]);
    let when = |name: &str, when: Json, n: i32| {
        card(
            name,
            json!({"types": ["enchantment"], "abilities": [trigger(when, gain(n))]}),
        )
    };
    let one = when("One", json!({"becomes_blocked": "any"}), 1);
    let ten = when("Ten", json!({"blocked_by": {"who": "any", "by": "any"}}), 10);
    let mut t = game(vec![
        hero(),
        curtain(),
        one,
        ten,
        creature("Bear", 2, 2),
        creature("Ox", 3, 4),
    ])
    .field(A, &["Hero", "Bear", "Ox", "One", "Ten"])
    .hand(B, &["Curtain"])
    .start();
    t.attack(&["Hero", "Bear", "Ox"]);
    band(&mut t, "Bear", "Hero");
    t.to(Step::DeclareBlockers);
    let bear = t.target("Bear");
    t.cast_and_resolve(B, "Curtain", &[bear]);
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 17);
}

/// Rules 509.3b, 509.3d, 509.4: a creature that enters blocking.
#[test]
fn it_enters_blocking() {
    let make = |attacking: Json| json!([{"create_token": {"token": "Cat", "attacking": attacking}}]);
    let king = with(
        creature("King", 3, 4),
        json!({"abilities": [trigger(json!({"blocks_one": {"who": "any", "what": "any"}}), make(json!({"blocking": "that"})))]}),
    );
    let guard = instant(
        "Guard",
        &[json!({"permanent": "attacking"})],
        make(json!({"blocking": {"target": 0}})),
    );
    let spikes = with(
        creature("Bear", 2, 5),
        json!({"abilities": [trigger(json!({"blocked_by": {"who": "this", "by": "any"}}), json!([{"gain_life": {"amount": 1}}]))]}),
    );
    let mut t = game(vec![cat(), king, guard, spikes, creature("Ox", 3, 3)])
        .field(A, &["Bear", "Ox"])
        .field(B, &["King"])
        .hand(B, &["Guard"])
        .start();
    t.attack(&["Bear", "Ox"]);
    t.block(&[("King", "Bear")]);
    t.resolve_all();
    assert_eq!(blockers(&t, "Bear"), ["King", "Cat"]);
    assert_eq!(
        (t.life(A), t.all_on_field("Cat").len()),
        (22, 1),
        "the Cat never blocked"
    );
    let ox = t.target("Ox");
    t.cast_and_resolve(B, "Guard", &[ox]);
    assert_eq!(blockers(&t, "Ox"), ["Cat"]);
    t.until(|t| matches!(t.kind(), DecisionKind::AssignDamage { .. }));
    t.submit(Choice::Number(2));
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.object("Bear").damage, t.object("Ox").damage), (20, 4, 1));
}

/// Rule 509.4a: only a defending player's creature blocks, and only what still attacks.
#[test]
fn it_does_not_block() {
    let guard = instant(
        "Guard",
        &[a_creature()],
        json!([{"create_token": {"token": "Cat", "attacking": {"blocking": {"target": 0}}}}]),
    );
    let mut t = game(vec![cat(), guard, creature("Bear", 2, 5), creature("Ox", 3, 3)])
        .field(A, &["Bear", "Ox"])
        .hand(A, &["Guard"])
        .hand(B, &["Guard"])
        .start();
    let (bear, ox) = (t.target("Bear"), t.target("Ox"));
    t.attack(&["Bear"]);
    t.to(Step::DeclareBlockers);
    t.cast_and_resolve(A, "Guard", &[bear]);
    t.cast_and_resolve(B, "Guard", &[ox]);
    assert_eq!(t.all_on_field("Cat").len(), 2);
    assert!(blockers(&t, "Bear").is_empty());
    assert_eq!(t.game.combat().unwrap().attackers.len(), 1);
}
