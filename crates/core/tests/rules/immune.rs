//! Hexproof and protection from anything (rules 702.11, 702.16), what ignores
//! them, and abilities that a permanent has because something else has them.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn colored(c: Json, color: &str) -> Json {
    with(c, json!({"colors": [color]}))
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn gives(affects: Json, gives: Json) -> Json {
    json!([{"static": {"affects": affects, "gives": gives}}])
}
fn protected_from(what: Json) -> Json {
    json!({"add_keyword": {"protection": what}})
}
fn shock(name: &str, color: &str) -> Json {
    let any = [json!("any_target")];
    let hit = instant(name, &any, json!([{"damage": {"to": {"target": 0}, "amount": 2}}]));
    colored(hit, color)
}
fn aura(name: &str, color: &str, abilities: Json) -> Json {
    let c = json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"}, "abilities": abilities});
    colored(card(name, c), color)
}
fn yours() -> Json {
    json!({"all": [{"type": "creature"}, {"controller": "you"}]})
}
/// A creature with an ability that hurts the opponents.
fn pinger(name: &str) -> Json {
    let hit = json!([{"damage": {"to": "each_opponent", "amount": {"power_of": "this"}}}]);
    let own = json!([{"activated": {"cost": ["tap"], "do": {"effects": hit}}}]);
    with(creature(name, 1, 1), json!({ "abilities": own }))
}
fn can_hit(t: &mut Table, p: PlayerId, spell: &str, what: Target) -> bool {
    t.give_priority(p);
    let hand = &t.game.player(p).hand;
    let id = *hand
        .iter()
        .find(|id| t.game.name(**id) == spell)
        .expect("it is in hand");
    let mut later = t.game.clone();
    later.submit(&Choice::Cast(id)).unwrap();
    later.decision().unwrap().options.contains(&Choice::Target(what))
}
fn on(t: &Table, name: &str) -> Option<String> {
    t.object(name).attached_to.map(|to| t.game.name(to).to_string())
}

// ---- Hexproof from something ----

/// Rule 702.11e: only opponents are stopped, and only with such sources.
#[test]
fn hexproof_from_a_color() {
    let knight = with(
        creature("Knight", 2, 2),
        json!({"keywords": [{"hexproof_from": {"color": "B"}}]}),
    );
    let mut t = game(vec![knight, shock("Dark", "B"), shock("Flame", "R")])
        .field(A, &["Knight"])
        .hand(A, &["Dark"])
        .hand(B, &["Dark", "Flame"])
        .start();
    let knight = t.target("Knight");
    assert!(can_hit(&mut t, A, "Dark", knight));
    assert!(can_hit(&mut t, B, "Flame", knight));
    assert!(!can_hit(&mut t, B, "Dark", knight));
}

/// A player can have it too, for a while.
#[test]
fn a_player_with_hexproof_from_a_color() {
    let veil = json!([{"rules_for": {"rules": [{"hexproof_from": {"color": "B"}}]}}]);
    let mut t = game(vec![
        instant("Veil", &[], veil),
        shock("Dark", "B"),
        shock("Flame", "R"),
    ])
    .hand(A, &["Veil", "Dark"])
    .hand(B, &["Dark", "Flame"])
    .start();
    let me = Target::Player(A);
    t.give_priority(B);
    assert!(can_hit(&mut t, B, "Dark", me));
    t.pass();
    t.to(Step::Upkeep);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Veil", &[]);
    assert!(can_hit(&mut t, A, "Dark", me));
    assert!(can_hit(&mut t, B, "Flame", me));
    assert!(!can_hit(&mut t, B, "Dark", me));
}

/// "Creatures your opponents control can be the targets of spells and abilities you
/// control as though they didn't have hexproof." Shroud still stops them.
#[test]
fn hexproof_that_is_ignored() {
    let cards = vec![
        enchantment(
            "Spotlight",
            json!([{"rules_for": {"rules": [{"ignores_hexproof": {"controller": "opponent"}}]}}]),
        ),
        enchantment(
            "Judge",
            json!([{"rules_for": {"rules": ["ignores_hexproof_of_opponents"]}}]),
        ),
        enchantment("Leyline", json!([{"rules_for": {"rules": ["hexproof"]}}])),
        keywords(creature("Sprite", 1, 1), &["hexproof"]),
        with(
            creature("Knight", 2, 2),
            json!({"keywords": [{"hexproof_from": {"color": "B"}}]}),
        ),
        keywords(creature("Ghost", 1, 1), &["shroud"]),
        shock("Dark", "B"),
    ];
    let hits = |seen: &[&str]| {
        let mut t = game(cards.clone())
            .field(A, seen)
            .field(B, &["Leyline", "Sprite", "Knight", "Ghost"])
            .hand(A, &["Dark"])
            .start();
        let all = [
            t.target("Sprite"),
            t.target("Knight"),
            t.target("Ghost"),
            Target::Player(B),
        ];
        all.map(|x| can_hit(&mut t, A, "Dark", x))
    };
    assert_eq!(hits(&[]), [false; 4]);
    assert_eq!(hits(&["Spotlight"]), [true, true, false, false]);
    assert_eq!(hits(&["Judge"]), [false, false, false, true]);
}

// ---- Protection ----

/// Protection from each colour doesn't care about colourless things, and a
/// red and green spell is stopped twice.
#[test]
fn protection_from_each_color() {
    let two = with(shock("Clash", "R"), json!({"colors": ["R", "G"]}));
    let spirit = with(
        creature("Spirit", 2, 2),
        json!({"keywords": [{"protection": {"not": "colorless"}}]}),
    );
    let grey = instant(
        "Grey",
        &[json!("any_target")],
        json!([{"damage": {"to": {"target": 0}, "amount": 2}}]),
    );
    let mut t = game(vec![two, spirit, grey])
        .field(A, &["Spirit"])
        .hand(A, &["Clash", "Grey"])
        .start();
    let spirit = t.target("Spirit");
    assert!(!can_hit(&mut t, A, "Clash", spirit));
    assert!(can_hit(&mut t, A, "Grey", spirit));
}

/// Rules 702.16b, 702.16e: a player with protection from a colour can't be
/// targeted by it and takes no damage from it.
#[test]
fn a_player_with_protection_from_the_chosen_color() {
    let ask = json!([{"choose": {"what": "color"}}, {"rules_for": {"rules": [{"protection": {"chosen": "color"}}]}}]);
    let mut t = game(vec![
        instant("Shelter", &[], ask),
        shock("Flame", "R"),
        colored(creature("Imp", 2, 2), "R"),
        colored(creature("Elf", 1, 1), "G"),
    ])
    .field(A, &["Imp", "Elf"])
    .hand(A, &["Flame"])
    .hand(B, &["Shelter"])
    .start();
    t.attack(&["Imp", "Elf"]);
    t.cast(B, "Shelter", &[]);
    t.resolve();
    t.submit(Choice::Color(Color::R));
    assert!(!can_hit(&mut t, A, "Flame", Target::Player(B)));
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 19);
}

/// "Enchanted creature has protection from white. This effect doesn't remove this
/// Aura." Another white Aura goes, and the Ward itself stays (rule 702.16n).
#[test]
fn an_aura_that_keeps_itself() {
    let ward = |f: Json| aura("Ward", "W", gives(json!("host"), json!([protected_from(f)])));
    let run = |f: Json| {
        let mut t = game(vec![ward(f), aura("Halo", "W", json!([])), creature("Ox", 2, 4)])
            .field(A, &["Ox"])
            .hand(A, &["Ward", "Halo"])
            .start();
        let ox = t.target("Ox");
        t.cast_and_resolve(A, "Halo", &[ox]);
        t.cast_and_resolve(A, "Ward", &[ox]);
        (t.lives("Halo"), t.lives("Ward"))
    };
    assert_eq!(run(json!({"color": "W"})), (false, false));
    assert_eq!(run(json!({"all": [{"color": "W"}, {"keeps": "this"}]})), (false, true));
    // "This effect doesn't remove Auras."
    assert_eq!(
        run(json!({"all": [{"color": "W"}, {"keeps": {"subtype": "Aura"}}]})),
        (true, true)
    );
}

/// Another one with the same words keeps only itself.
#[test]
fn two_auras_that_keep_themselves() {
    let f = json!({"all": [{"color": "W"}, {"keeps": "this"}]});
    let ward = |name| aura(name, "W", gives(json!("host"), json!([protected_from(f.clone())])));
    let mut t = game(vec![ward("Ward"), ward("Shell"), creature("Ox", 2, 4)])
        .field(A, &["Ox"])
        .hand(A, &["Ward", "Shell"])
        .start();
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Ward", &[ox]);
    assert_eq!(on(&t, "Ward").as_deref(), Some("Ox"));
    // The Ox can't be the target of the second one any more.
    assert!(!t.castable("Shell"));
}

/// "Protection from each color that's not in your commander's color identity."
/// Without a commander there is no such colour.
#[test]
fn protection_from_other_colors_than_the_commanders() {
    let plate = enchantment(
        "Plate",
        gives(yours(), json!([protected_from(json!("outside_identity"))])),
    );
    let boss = with(
        creature("Boss", 3, 3),
        json!({"cost": "{R}", "supertypes": ["legendary"]}),
    );
    let cards = vec![
        plate,
        boss,
        creature("Ox", 2, 4),
        shock("Flame", "R"),
        shock("Dark", "B"),
    ];
    let hits = |leader: &[&str]| {
        let mut t = game(cards.clone())
            .commanders(A, leader)
            .field(A, &["Plate", "Ox"])
            .hand(A, &["Flame", "Dark"])
            .start();
        let ox = t.target("Ox");
        (can_hit(&mut t, A, "Flame", ox), can_hit(&mut t, A, "Dark", ox))
    };
    assert_eq!(hits(&["Boss"]), (true, false));
    assert_eq!(hits(&[]), (true, true));
}

// ---- Abilities of others ----

/// "~ has all activated abilities of all creature cards in all graveyards." They
/// are its own, so it taps itself, and it needs no other permanent (rule 113.3).
#[test]
fn abilities_from_the_graveyard() {
    let of = json!({"cards_in": {"zone": "graveyard", "who": "each_player", "filter": {"type": "creature"}}});
    let own = json!([{"add_abilities_of": {"of": of, "only": "activated"}}]);
    let ooze = with(creature("Ooze", 4, 3), json!({"abilities": gives(json!("this"), own)}));
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let clean = json!([{"exile": {"cards_in": {"zone": "graveyard", "who": "each_player", "filter": "any"}}}]);
    let mut t = game(vec![ooze, pinger("Archer"), kill, instant("Clean", &[], clean)])
        .field(A, &["Ooze"])
        .field(B, &["Archer"])
        .hand(A, &["Kill", "Clean"])
        .start();
    assert_eq!(t.activations("Ooze").len(), 0);
    let archer = t.target("Archer");
    t.cast_and_resolve(A, "Kill", &[archer]);
    t.activate(A, "Ooze", &[]);
    t.resolve();
    assert_eq!((t.life(B), t.object("Ooze").tapped), (16, true));
    t.cast_and_resolve(A, "Clean", &[]);
    assert_eq!(t.now("Ooze").abilities.len(), 1);
}

/// Rule 613.8a: what gives it more abilities depends on what gives those to the
/// others, so the order in which they came doesn't matter.
#[test]
fn abilities_that_others_were_given() {
    let hit = json!([{"damage": {"to": "each_opponent", "amount": 1}}]);
    let zap = json!({"activated": {"cost": ["tap"], "do": {"effects": hit}}});
    let elves = json!({"all": [{"subtype": "Elf"}, {"controller": "you"}]});
    let copy = json!([{"add_abilities_of": {"of": {"each": elves}, "only": "activated"}}]);
    let master = with(
        creature("Master", 1, 1),
        json!({"subtypes": ["Human"], "abilities": gives(json!("this"), copy)}),
    );
    let teacher = enchantment("Teacher", gives(elves, json!([{ "add_ability": zap }])));
    let elf = with(creature("Archer", 1, 1), json!({"subtypes": ["Elf"]}));
    let mut t = game(vec![master, teacher, elf])
        .field(A, &["Master", "Archer"])
        .hand(A, &["Teacher"])
        .start();
    assert_eq!(t.activations("Master").len(), 0);
    t.cast_and_resolve(A, "Teacher", &[]);
    assert_eq!((t.activations("Master").len(), t.activations("Archer").len()), (1, 1));
}

/// "~ has protection from each colour that a creature you control has protection
/// from": the keyword comes with what it is from.
#[test]
fn keywords_of_others() {
    let others = json!({"each": {"all": [{"type": "creature"}, {"controller": "you"}, "other"]}});
    let same = |k: &str| json!({"add_keywords_of": {"of": others, "named": k}});
    let own = gives(json!("this"), json!([same("protection"), same("flying")]));
    let mut t = game(vec![
        with(creature("Mimic", 2, 2), json!({ "abilities": own })),
        with(
            creature("Saint", 1, 1),
            json!({"keywords": [{"protection": {"color": "R"}}, "vigilance"]}),
        ),
        keywords(creature("Bird", 1, 1), &["flying"]),
        shock("Flame", "R"),
        shock("Dark", "B"),
    ])
    .field(A, &["Mimic", "Saint"])
    .field(B, &["Bird"])
    .hand(A, &["Flame", "Dark"])
    .start();
    let mimic = t.target("Mimic");
    assert!(!can_hit(&mut t, A, "Flame", mimic));
    assert!(can_hit(&mut t, A, "Dark", mimic));
    let now = t.now("Mimic");
    assert!(!now.has(&Keyword::Flying) && !now.has(&Keyword::Vigilance));
}

/// Rule 205.1b: new artifact types replace the old ones, and creature types stay.
#[test]
fn new_subtypes_of_one_kind() {
    let change =
        json!([{"modify": {"what": {"target": 0}, "gives": [{"set_subtypes": ["Treasure"]}], "until": "forever"}}]);
    let golem = json!({"types": ["artifact", "creature"], "subtypes": ["Golem", "Equipment"]});
    let mut t = game(vec![
        with(creature("Golem", 3, 3), golem),
        instant("Midas", &[a_creature()], change),
    ])
    .field(A, &["Golem"])
    .hand(A, &["Midas"])
    .start();
    let golem = t.target("Golem");
    t.cast_and_resolve(A, "Midas", &[golem]);
    let mut now: Vec<String> = t.now("Golem").subtypes.iter().map(|s| s.to_string()).collect();
    now.sort();
    assert_eq!(now, ["Golem", "Treasure"]);
}
