//! Reconfigure (rule 702.151) and what is unattached (rule 701.3d), teamwork
//! (rule 702.194) and facing a dilemma (rule 700.17).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn does(name: &str, targets: &[Json], effects: Json) -> Json {
    instant(name, targets, effects)
}
/// A 1/1 that can become an Equipment for +2/+2.
fn boar() -> Json {
    with(
        creature("Boar", 1, 1),
        json!({
            "types": ["artifact", "creature"], "subtypes": ["Equipment"], "keywords": [{"reconfigure": "{G}"}],
            "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [2, 2]}]}}]
        }),
    )
}
fn table() -> Setup {
    let kill = does("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let blank = does(
        "Blank",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"]}}]),
    );
    game(vec![
        boar(),
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
        mana_rock("Rock", "{G}"),
        kill,
        blank,
    ])
    .field(A, &["Boar", "Bear", "Wolf", "Rock", "Rock", "Rock"])
}
fn is_creature(t: &Table, name: &str) -> bool {
    t.now(name).is(CardType::Creature)
}
fn host(t: &Table, name: &str) -> Option<ObjectId> {
    t.object(name).attached_to
}
/// Attaches it (the first of its abilities) or takes it off (the second).
fn reconfigure(t: &mut Table, to: Option<&str>) {
    let all = t.activations("Boar");
    let which = |c: &&Choice| matches!(c, Choice::Activate { ability, .. } if (*ability % 2 == 1) == to.is_some());
    let c = all.iter().find(which).expect("it can do that").clone();
    t.submit(c);
    if let Some(name) = to {
        let target = Choice::Target(t.target(name));
        t.submit(target);
    }
    t.whatever();
    t.resolve_all();
}

/// It is no creature while it is attached, and one again afterwards.
#[test]
fn on_and_off() {
    let mut t = table().start();
    assert_eq!(t.activations("Boar").len(), 1, "it is not attached yet");
    reconfigure(&mut t, Some("Bear"));
    assert_eq!(
        (host(&t, "Boar"), is_creature(&t, "Boar")),
        (Some(t.on_field("Bear")), false)
    );
    assert_eq!(t.pt("Bear"), (4, 4));
    reconfigure(&mut t, Some("Wolf"));
    assert_eq!(
        (t.pt("Bear"), t.pt("Wolf"), is_creature(&t, "Boar")),
        ((2, 2), (4, 4), false)
    );
    reconfigure(&mut t, None);
    assert_eq!((host(&t, "Boar"), t.pt("Boar"), t.pt("Wolf")), (None, (1, 1), (2, 2)));
    assert!(is_creature(&t, "Boar"));
}

/// Only as a sorcery. If the creature dies it comes off and can fight again.
#[test]
fn the_creature_dies() {
    let mut t = table().hand(A, &["Kill"]).start();
    reconfigure(&mut t, Some("Bear"));
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Kill", &[bear]);
    assert_eq!((host(&t, "Boar"), t.pt("Boar")), (None, (1, 1)));
    assert!(is_creature(&t, "Boar"));
    t.to(Step::End);
    assert!(t.activations("Boar").is_empty());
}

/// Without its abilities it stays an Equipment until it comes off (rule 702.151b).
#[test]
fn it_loses_its_abilities() {
    let mut t = table().hand(A, &["Blank", "Kill"]).start();
    reconfigure(&mut t, Some("Bear"));
    let boar = t.target("Boar");
    t.cast_and_resolve(A, "Blank", &[boar]);
    assert_eq!((t.pt("Bear"), is_creature(&t, "Boar")), ((2, 2), false));
    assert_eq!(host(&t, "Boar"), Some(t.on_field("Bear")));
}

/// Another creature that is an Equipment can't be attached (rule 301.5c).
#[test]
fn others_stay_creatures() {
    let golem = with(
        creature("Golem", 3, 3),
        json!({"types": ["artifact", "creature"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}]}),
    );
    let mut t = game(vec![golem, creature("Bear", 2, 2)])
        .field(A, &["Golem", "Bear"])
        .start();
    let bear = t.target("Bear");
    t.activate(A, "Golem", &[bear]);
    t.resolve_all();
    assert_eq!((host(&t, "Golem"), t.pt("Golem")), (None, (3, 3)));
}

/// "Equipped creature has "{T}, Unattach this Equipment: ...""
#[test]
fn unattached_as_a_cost() {
    let throw = json!({"activated": {"cost": ["tap", {"unattach": {"what": "giver"}}], "do": {
        "targets": [{"what": {"player": "any"}}], "effects": [{"damage": {"amount": 1, "to": {"target": 0}}}]}}});
    let knife = card(
        "Knife",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}],
            "abilities": [{"static": {"affects": "host", "gives": [{"add_ability": throw}]}}]}),
    );
    let off = json!({"becomes_unattached": {"what": {"subtype": "Equipment"}}});
    let watch = watcher("Watch", off);
    let strip = json!([{"unattach": {"each": {"all": [{"subtype": "Equipment"}, {"attached_to": {"target": 0}}]}}}]);
    let strip = does("Strip", &[a_creature()], strip);
    let mut t = game(vec![knife, watch, strip, creature("Bear", 2, 2)])
        .field(A, &["Knife", "Knife", "Bear", "Watch"])
        .hand(A, &["Strip"])
        .start();
    let bear = t.target("Bear");
    for knife in t.all_on_field("Knife") {
        let equip = |c: &&Choice| matches!(c, Choice::Activate { object, .. } if *object == knife);
        let c = t.options().iter().find(equip).unwrap().clone();
        t.submit(c);
        t.submit(Choice::Target(bear));
        t.whatever();
        t.resolve_all();
    }
    let before = t.life(A);
    let c = t.activations("Bear")[0].clone();
    t.submit(c);
    t.submit(Choice::Target(Target::Player(B)));
    t.whatever();
    let on = |t: &Table| {
        let all = t.all_on_field("Knife").into_iter();
        all.filter(|id| t.game.object(*id).unwrap().attached_to.is_some())
            .count()
    };
    assert_eq!(on(&t), 1, "only the one whose ability it is");
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (before + 1, 19));
    t.cast_and_resolve(A, "Strip", &[bear]);
    assert_eq!((on(&t), t.life(A)), (0, before + 2));
}

// ---- Teamwork ----

/// Any number of creatures with enough power, also those that came this turn.
#[test]
fn teamwork() {
    let smash = with(
        does(
            "Smash",
            &[json!({"player": "any"})],
            json!([
                {"damage": {"amount": {"if": {"is": {"paid": "teamwork"}, "then": 5, "else": 1}}, "to": {"target": 0}}}
            ]),
        ),
        json!({"keywords": [{"teamwork": 4}]}),
    );
    let watch = watcher("Watch", json!({"casts_spell": {"what": {"paid": "teamwork"}}}));
    let cards = vec![
        smash,
        watch,
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
        creature("Rat", 1, 1),
    ];
    let cast = |field: &[&str], tap: &[&str]| {
        let mut t = game(cards.clone())
            .field(A, &[field, &["Watch"]].concat())
            .hand(A, &["Smash"])
            .start();
        t.submit(Choice::Cast(t.in_hand(A, "Smash")));
        let mut asked = false;
        while !t.has_priority() {
            let c = match t.asked().as_str() {
                "pay_extra" if tap.is_empty() => Choice::No,
                "pay_extra" => Choice::Yes,
                "choose_target" => Choice::Target(Target::Player(B)),
                "pay_with" => {
                    let next = tap
                        .iter()
                        .find(|n| !t.object(n).tapped && t.options().contains(&Choice::Object(t.on_field(n))));
                    next.map_or(Choice::Done, |n| Choice::Object(t.on_field(n)))
                }
                "pay_mana" => Choice::AutoPay,
                other => panic!("{other}: {:?}", t.options()),
            };
            asked |= t.asked() == "pay_extra";
            t.submit(c);
        }
        t.resolve_all();
        (asked, t.life(B), t.life(A))
    };
    assert_eq!(cast(&["Bear", "Wolf", "Rat"], &["Bear", "Wolf"]), (true, 15, 21));
    assert_eq!(cast(&["Bear", "Wolf", "Rat"], &[]), (true, 19, 20));
    assert_eq!(cast(&["Bear", "Rat"], &[]), (false, 19, 20), "too weak");
}

// ---- Dilemmas ----

/// Whenever a player chooses modes, for a spell or an ability, once for each of these.
#[test]
fn facing_a_dilemma() {
    let gain = |n: u32| json!({"text": "", "effects": [{"gain_life": {"amount": n}}]});
    let modes = json!({"modes": [gain(10), gain(20)]});
    let charm = card("Charm", json!({"types": ["instant"], "spell": modes}));
    let both = json!({"modes": [gain(10), gain(20)], "choose": 2});
    let both = card("Both", json!({"types": ["instant"], "spell": both}));
    let plain = does("Plain", &[], json!([{"gain_life": {"amount": 10}}]));
    let watch = watcher("Watch", json!({"does": {"who": "you", "word": "faces a dilemma"}}));
    let sage = with(
        creature("Sage", 1, 1),
        json!({"abilities": [{"triggered": {"when": {"enters": "this"}, "do": modes}}]}),
    );
    let mut t = game(vec![charm, both, plain, watch, sage])
        .field(A, &["Watch"])
        .hand(A, &["Charm", "Both", "Plain", "Sage"])
        .hand(B, &["Charm"])
        .start();
    let mut life = 20;
    for (p, name, gained) in [
        (A, "Charm", 11),
        (A, "Both", 31),
        (A, "Plain", 10),
        (A, "Sage", 11),
        (B, "Charm", 0),
    ] {
        t.give_priority(p);
        t.submit(Choice::Cast(t.in_hand(p, name)));
        while !(t.has_priority() && t.game.stack().is_empty()) {
            let c = match t.asked().as_str() {
                "priority" => Choice::Pass,
                "choose_mode" => t.options()[0].clone(),
                "pay_mana" => Choice::AutoPay,
                other => panic!("{other}"),
            };
            t.submit(c);
        }
        life += gained;
        assert_eq!(t.life(A), life, "{name}");
    }
}
