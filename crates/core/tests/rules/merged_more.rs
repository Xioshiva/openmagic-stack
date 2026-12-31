//! Permanents that are made of several cards, with older rules: effects from before and
//! after they merged, what they remember, how they leave and come back, and what melds
//! (rules 701.42, 702.140, 713, 731, and rulings).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: impl Into<Json>) -> Json {
    json!({"gain_life": {"amount": n.into()}})
}
fn does(name: &str, effects: Json) -> Json {
    instant(name, &[json!({"permanent": "any"})], effects)
}
/// Changes a permanent for this turn, or for longer.
fn change(name: &str, gives: Json, until: &str) -> Json {
    does(
        name,
        json!([{"modify": {"what": {"target": 0}, "gives": gives, "until": until}}]),
    )
}
/// A 5/5 with trample and mutate {1}. One life when it mutates, ten when it enters.
fn beast() -> Json {
    with(
        creature("Beast", 5, 5),
        json!({"subtypes": ["Beast"], "cost": "{4}", "colors": ["G"], "keywords": ["trample", {"mutate": "{1}"}], "abilities": [
            trigger(json!({"does": {"what": "this", "word": "mutates"}}), json!([gain(1)])),
            trigger(json!({"enters": "this"}), json!([gain(10)]))
        ]}),
    )
}
/// A 2/2 with flying and more.
fn bird(more: Json) -> Json {
    let mut bird = with(
        creature("Bird", 2, 2),
        json!({"subtypes": ["Bird"], "cost": "{2}", "keywords": ["flying"]}),
    );
    if let Some(k) = more.get("keywords") {
        bird["keywords"]
            .as_array_mut()
            .unwrap()
            .extend(k.as_array().unwrap().clone());
    }
    for (key, v) in more.as_object().unwrap().iter().filter(|(k, _)| *k != "keywords") {
        bird[key] = v.clone();
    }
    bird
}
/// Lots of mana, Bird as it is and these cards.
fn table(bird: Json, more: Vec<Json>) -> Setup {
    let all = vec![
        beast(),
        bird,
        does("Axe", json!([{"destroy": {"target": 0}}])),
        does("Wave", json!([{"return_to_hand": {"target": 0}}])),
        does(
            "Blink",
            json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
        ),
        mana_rock("Rock", "{W}{U}{B}{C}{C}{C}{C}{C}"),
    ];
    game([all, more].concat()).field(A, &["Rock", "Rock", "Bird"])
}
fn start(s: Setup) -> Table {
    let mut t = s.start();
    t.to(Step::PrecombatMain);
    t
}
fn merge(t: &mut Table, id: ObjectId, on_top: bool) {
    t.cast_by_at(A, "Beast", "mutate", &[at(id)]);
    t.until(|t| t.asked() == "merge_on_top");
    if on_top {
        t.yes()
    } else {
        t.no()
    }
    t.resolve_all();
}
fn at(id: ObjectId) -> Target {
    Target::Object(id)
}
fn now(t: &Table, id: ObjectId) -> &Characteristics {
    t.game.characteristics(id).unwrap()
}
fn pt(t: &Table, id: ObjectId) -> (i32, i32) {
    (now(t, id).power.unwrap(), now(t, id).toughness.unwrap())
}
fn names(t: &Table, cards: &[ObjectId]) -> Vec<String> {
    let mut all: Vec<String> = cards.iter().map(|id| t.game.name(*id)).collect();
    all.sort();
    all
}
/// The creatures on the battlefield.
fn creatures(t: &Table) -> Vec<ObjectId> {
    let is = |id: &ObjectId| now(t, *id).is_creature();
    t.game.battlefield().iter().copied().filter(is).collect()
}

/// Rule 702.140b: all the ways in which the target can become illegal. Then it enters as
/// any other creature.
#[test]
fn an_illegal_target() {
    let ways = [
        ("becomes a Human", json!([{"add_subtype": "Human"}])),
        ("is no creature", json!([{"set_types": ["artifact"]}])),
        ("is protected", json!([{"add_keyword": {"protection": {"color": "G"}}}])),
        ("has shroud", json!([{"add_keyword": "shroud"}])),
    ];
    for (how, gives) in ways {
        let s = table(bird(json!({})), vec![change("Turn", gives, "end_of_turn")]);
        let mut t = start(s.hand(A, &["Beast"]).hand(B, &["Turn"]));
        let id = t.on_field("Bird");
        t.cast_by_at(A, "Beast", "mutate", &[at(id)]);
        t.cast(B, "Turn", &[at(id)]);
        t.resolve_all();
        assert_eq!(t.life(A), 30, "{how}");
        assert!(t.lives("Beast") && t.lives("Bird"));
        assert_eq!(pt(&t, t.on_field("Beast")), (5, 5));
    }
}

/// Rules 731.2b, 731.2c: what was done to the creature before stays: counters, damage,
/// effects, Auras, Equipment, marks. It isn't sick, and nothing entered.
#[test]
fn what_it_had_before() {
    let grow = change(
        "Grow",
        json!([{"add_pt": [1, 1]}, {"add_keyword": "vigilance"}]),
        "end_of_turn",
    );
    let hurt = does(
        "Hurt",
        json!([{"damage": {"amount": 2, "to": {"target": 0}}}, {"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}},
               {"modify": {"what": {"target": 0}, "gives": [{"mark": "monstrous"}], "until": "forever"}}]),
    );
    let sword = card(
        "Sword",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}], "abilities": [
            {"static": {"affects": "host", "gives": [{"add_pt": [10, 0]}]}}
        ]}),
    );
    for on_top in [true, false] {
        let s = table(bird(json!({})), vec![grow.clone(), hurt.clone(), sword.clone()]).field(A, &["Sword", "Rock"]);
        let mut t = start(
            s.hand(A, &["Beast", "Grow", "Hurt"])
                .field(A, &["Rock", "Rock", "Bird", "Sword"]),
        );
        let id = t.on_field("Bird");
        t.activate(A, "Sword", &[at(id)]);
        t.resolve_all();
        t.cast_and_resolve(A, "Grow", &[at(id)]);
        t.cast_and_resolve(A, "Hurt", &[at(id)]);
        merge(&mut t, id, on_top);
        let size = if on_top { 5 } else { 2 };
        assert_eq!(pt(&t, id), (size + 12, size + 2));
        assert!(now(&t, id).has(&Keyword::Vigilance));
        assert!(now(&t, id).marks.contains("monstrous"));
        let o = t.game.object(id).unwrap();
        assert_eq!((o.damage, o.counters["+1/+1"]), (2, 1));
        assert_eq!(t.life(A), 21);
        let name = t.game.name(id).to_string();
        t.attack(&[&name]);
        t.to(Step::PostcombatMain);
        assert_eq!(t.life(B), 20 - size - 12);
        assert!(!t.game.object(id).unwrap().tapped);
    }
}

/// Damage from before counts for what is on top now (rule 704.5g).
#[test]
fn a_smaller_top() {
    let hurt = does("Hurt", json!([{"damage": {"amount": 5, "to": {"target": 0}}}]));
    let ox = with(creature("Ox", 2, 7), json!({"subtypes": ["Ox"]}));
    let grave = watcher("Grave", json!({"dies": {"type": "creature"}}));
    let s = table(bird(json!({})), vec![hurt, ox, grave])
        .field(A, &["Rock", "Ox"])
        .field(B, &["Grave"]);
    let mut t = start(s.hand(A, &["Beast", "Hurt"]));
    let id = t.on_field("Ox");
    t.cast_and_resolve(A, "Hurt", &[at(id)]);
    merge(&mut t, id, true);
    assert_eq!(names(&t, &t.game.player(A).graveyard), ["Beast", "Hurt", "Ox"]);
    // The trigger of the mutation is on the stack after it is gone.
    assert_eq!((t.life(A), t.life(B)), (21, 21));
}

/// Rule 702.140f: effects on the spell go on for the creature.
#[test]
fn effects_on_the_spell() {
    let bless = instant(
        "Bless",
        &[json!({"spell": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_keyword": "lifelink"}, {"add_pt": [3, 3]}], "until": "forever"}}]),
    );
    let s = table(bird(json!({})), vec![bless]);
    let mut t = start(s.hand(A, &["Beast", "Bless"]));
    let id = t.on_field("Bird");
    t.cast_by_at(A, "Beast", "mutate", &[at(id)]);
    let spell = t.game.stack()[0].id;
    t.cast(A, "Bless", &[at(spell)]);
    t.until(|t| t.asked() == "merge_on_top");
    t.no();
    t.resolve_all();
    assert_eq!(pt(&t, id), (5, 5));
    assert!(now(&t, id).has(&Keyword::Lifelink) && now(&t, id).has(&Keyword::Trample));
}

/// Rules 613.2, 731.2a: once it is something else, it is only that. Afterwards it is all
/// of them again.
#[test]
fn it_becomes_a_copy() {
    let elf = with(creature("Elf", 1, 1), json!({"keywords": ["reach"]}));
    let copy = |until: &str| {
        card(
            "Mimic",
            json!({"types": ["instant"], "spell": {
                "targets": [{"what": {"permanent": "any"}}, {"what": {"permanent": "any"}}],
                "effects": [{"become_copy": {"what": {"target": 0}, "of": {"target": 1}, "until": until}}]
            }}),
        )
    };
    for until in ["end_of_turn", "forever"] {
        let s = table(bird(json!({})), vec![elf.clone(), copy(until)]).field(A, &["Rock", "Rock", "Bird", "Elf"]);
        let mut t = start(s.hand(A, &["Beast", "Mimic", "Axe"]));
        let id = t.on_field("Bird");
        merge(&mut t, id, true);
        let elf = t.on_field("Elf");
        t.cast_and_resolve(A, "Mimic", &[at(id), at(elf)]);
        let c = now(&t, id);
        assert_eq!((c.name.as_str(), pt(&t, id)), ("Elf", (1, 1)));
        assert!(c.has(&Keyword::Reach) && !c.has(&Keyword::Flying) && !c.has(&Keyword::Trample));
        t.go_to_turn(2, Step::Upkeep);
        let (name, flies) = if until == "forever" {
            ("Elf", false)
        } else {
            ("Beast", true)
        };
        assert_eq!(
            (now(&t, id).name.as_str(), now(&t, id).has(&Keyword::Flying)),
            (name, flies)
        );
        t.cast_and_resolve(A, "Axe", &[at(id)]);
        assert_eq!(
            names(&t, &t.game.player(A).graveyard),
            ["Axe", "Beast", "Bird", "Mimic"]
        );
    }
}

/// An enchantment that is turned into a creature for a turn and gets Beast on top is one
/// for good. The effect still makes it 3/3 until then (rule 613.4b).
#[test]
fn onto_something_animated() {
    let wake = change(
        "Wake",
        json!([{"add_type": "creature"}, {"set_pt": [3, 3]}]),
        "end_of_turn",
    );
    let shrine = card(
        "Shrine",
        json!({"types": ["enchantment"], "abilities": [
            {"static": {"affects": {"all": [{"type": "creature"}, {"controller": "you"}]}, "gives": [{"add_pt": [0, 1]}]}}
        ]}),
    );
    for on_top in [true, false] {
        let s = table(bird(json!({})), vec![wake.clone(), shrine.clone()]).field(A, &["Rock", "Rock", "Shrine"]);
        let mut t = start(s.hand(A, &["Beast", "Wake"]));
        let id = t.on_field("Shrine");
        t.cast_and_resolve(A, "Wake", &[at(id)]);
        merge(&mut t, id, on_top);
        assert_eq!(pt(&t, id), (3, 4));
        t.go_to_turn(2, Step::Upkeep);
        let c = now(&t, id);
        assert_eq!((c.is_creature(), c.is(CardType::Enchantment)), (on_top, !on_top));
        assert!(c.has(&Keyword::Trample));
        if on_top {
            assert_eq!(pt(&t, id), (5, 6));
        }
    }
}

/// Rule 604.3: an ability that defines power and toughness works from below, too.
#[test]
fn defined_from_below() {
    let define = json!({"static": {"affects": "this", "gives": [{"define_pt": [
        {"count": {"type": "artifact"}}, {"count": {"type": "artifact"}}
    ]}]}});
    let mut t =
        start(table(bird(json!({"power": 0, "toughness": 0, "abilities": [define]})), vec![]).hand(A, &["Beast"]));
    let id = t.on_field("Bird");
    assert_eq!(pt(&t, id), (2, 2));
    merge(&mut t, id, true);
    assert_eq!((now(&t, id).name.as_str(), pt(&t, id)), ("Beast", (2, 2)));
}

/// What was chosen as the creature entered and what it exiled stay known, whatever is on
/// top.
#[test]
fn what_it_remembers() {
    let jail = json!({"triggered": {"when": {"enters": "this"}, "do": {
        "targets": [{"what": a_creature()}], "effects": [{"exile_until_leaves": {"target": 0}}]}}});
    let ban = json!({"rules_for": {"who": "each_player", "rules": [{"cant_cast": {"what": {"chosen": "name"}}}]}});
    let choose = json!({"as_enters": [{"choose": {"what": {"name": "any"}}}]});
    let warden = bird(json!({"abilities": [choose, ban, jail]}));
    let elf = with(creature("Elf", 1, 1), json!({"keywords": ["flash"]}));
    for on_top in [true, false] {
        let s = table(warden.clone(), vec![elf.clone()])
            .field(A, &["Rock", "Rock"])
            .field(B, &["Elf"]);
        let mut t = start(s.hand(A, &["Beast", "Bird", "Axe", "Elf"]));
        t.cast(A, "Bird", &[]);
        t.resolve();
        t.submit(Choice::Word("Elf".into()));
        t.until(|t| t.asked() == "choose_target");
        t.submit(Choice::Target(t.target("Elf")));
        t.resolve_all();
        let id = t.on_field("Bird");
        merge(&mut t, id, on_top);
        assert!(t.in_exile("Elf") && !t.castable("Elf"));
        t.cast_and_resolve(A, "Axe", &[at(id)]);
        assert!(t.lives("Elf") && t.castable("Elf"));
    }
}

/// Rule 731.3c: each of them comes back, with its own counter.
#[test]
fn undying_and_persist() {
    for (keyword, size) in [("undying", 1), ("persist", -1)] {
        for on_top in [true, false] {
            let s = table(bird(json!({"keywords": [keyword]})), vec![]);
            let mut t = start(s.hand(A, &["Beast", "Axe", "Axe"]));
            let id = t.on_field("Bird");
            merge(&mut t, id, on_top);
            t.cast_and_resolve(A, "Axe", &[at(id)]);
            let (bird, beast) = (t.on_field("Bird"), t.on_field("Beast"));
            assert_eq!(pt(&t, bird), (2 + size, 2 + size));
            assert_eq!(pt(&t, beast), (5 + size, 5 + size));
            assert_eq!(t.life(A), 31);
            // They are two creatures now, and only one has the keyword.
            t.cast_and_resolve(A, "Axe", &[at(beast)]);
            assert_eq!(creatures(&t), [bird]);
        }
    }
}

/// What happens to the creature that was unearthed, or that would be exiled if it dies,
/// happens to all of its cards.
#[test]
fn unearthed() {
    for (axe, on_top) in [(true, true), (true, false), (false, true)] {
        let mut s = table(bird(json!({"keywords": [{"unearth": "{0}"}]})), vec![]).field(A, &["Rock", "Rock"]);
        s.seat(A).graveyard = vec!["Bird".into()];
        let mut t = start(s.hand(A, &["Beast", "Axe"]));
        let card = t.game.player(A).graveyard[0];
        let back = t.activations_of(card)[0].clone();
        t.submit(back);
        t.resolve_all();
        let id = t.on_field("Bird");
        merge(&mut t, id, on_top);
        if axe {
            t.cast_and_resolve(A, "Axe", &[at(id)]);
        } else {
            t.go_to_turn(2, Step::Upkeep);
        }
        assert_eq!(names(&t, t.game.exile()), ["Beast", "Bird"]);
        assert!(creatures(&t).is_empty());
    }
}

/// All of the cards go to their owner. A thief gets all of them back (rule 731.3c).
#[test]
fn a_thief() {
    let rise = instant(
        "Rise",
        &[a_creature()],
        json!([{"destroy": {"target": 0}}, {"put_onto_battlefield": {"what": "last", "yours": true}}]),
    );
    let mut t = start(
        table(bird(json!({})), vec![rise])
            .hand(A, &["Beast"])
            .hand(B, &["Rise"]),
    );
    let id = t.on_field("Bird");
    merge(&mut t, id, false);
    t.cast_and_resolve(B, "Rise", &[at(id)]);
    let all = creatures(&t);
    assert_eq!(names(&t, &all), ["Beast", "Bird"]);
    assert!(all.iter().all(|id| now(&t, *id).controller == B));
    assert_eq!((t.life(A), t.life(B)), (21, 30));
}

/// One permanent moved, but two cards (rules 713.8e, 731.3): "whenever a creature dies"
/// is about one, and two cards are in the graveyard or library.
#[test]
fn how_many_moved() {
    let tuck = does("Tuck", json!([{"put_on_library": {"what": {"target": 0}}}]));
    let shuffle = does("Shuffle", json!([{"shuffle_into_library": {"target": 0}}]));
    for spell in ["Tuck", "Shuffle", "Wave"] {
        let s = table(bird(json!({})), vec![tuck.clone(), shuffle.clone()]).library_size(A, 5);
        let mut t = start(s.hand(A, &["Beast", spell]));
        let id = t.on_field("Bird");
        merge(&mut t, id, true);
        let (library, hand) = (t.game.player(A).library.len(), t.hand_size(A));
        t.cast(A, spell, &[at(id)]);
        t.resolve();
        t.whatever();
        t.resolve_all();
        let more = (t.game.player(A).library.len() - library, t.hand_size(A) + 1 - hand);
        assert_eq!(more, if spell == "Wave" { (0, 2) } else { (2, 0) }, "{spell}");
        assert!(creatures(&t).is_empty());
    }
}

/// Cast for mutate from the command zone: the tax is for both ways. Merged, it is still
/// the commander (rule 903.8).
#[test]
fn a_commander_that_mutates() {
    let mut t = start(
        table(bird(json!({})), vec![])
            .commanders(A, &["Beast"])
            .hand(A, &["Axe"]),
    );
    let price = |t: &Table| {
        let ways = t.game.view(A).casting;
        let mutate = ways.iter().find(|w| w.by == "mutate").map(|w| w.price.clone());
        mutate.unwrap_or_default()
    };
    assert_eq!(price(&t), "{1}");
    let id = t.on_field("Bird");
    merge(&mut t, id, true);
    t.cast(A, "Axe", &[at(id)]);
    t.resolve_all();
    assert_eq!(t.asked(), "command_zone");
    t.yes();
    t.resolve_all();
    assert_eq!(names(&t, &t.game.player(A).command), ["Beast"]);
    assert_eq!(names(&t, &t.game.player(A).graveyard), ["Axe", "Bird"]);
}

/// An alternative cost can't be paid for a spell that costs nothing. Taxes and
/// reductions are for both ways.
#[test]
fn what_mutate_costs() {
    let gift = instant(
        "Gift",
        &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
        json!([{"cast": {"what": {"target": 0}}}]),
    );
    let tax = card(
        "Tax",
        json!({"types": ["artifact"], "abilities": [{"change_cost": {"spells": {"type": "creature"}, "by": 2}}]}),
    );
    let mut s = table(bird(json!({})), vec![gift, tax])
        .hand(A, &["Gift"])
        .field(A, &["Rock", "Rock", "Bird", "Tax"]);
    s.seat(A).graveyard = vec!["Beast".into()];
    let mut t = start(s.hand(A, &["Gift", "Beast"]));
    let prices: Vec<String> = {
        let ways = t.game.view(A).casting;
        ways.iter()
            .filter(|w| t.game.name(w.object) == "Beast")
            .map(|w| w.price.clone())
            .collect()
    };
    assert_eq!(prices, ["{6}", "{3}"]);
    let it = at(t.game.player(A).graveyard[0]);
    t.cast(A, "Gift", &[it]);
    t.resolve();
    assert_eq!(t.asked(), "may_cast");
    let by = |c: &Choice| matches!(c, Choice::CastAs { by, .. } if by == "mutate");
    assert!(!t.options().iter().any(by), "{:?}", t.options());
}

/// A creature that attacks and gets something on top goes on attacking, and it stays
/// blocked.
#[test]
fn during_combat() {
    let quick = {
        let mut b = beast();
        b["keywords"].as_array_mut().unwrap().push(json!("flash"));
        b
    };
    let wall = creature("Wall", 0, 3);
    let mut all = vec![quick, wall, bird(json!({"keywords": ["vigilance"]}))];
    all[2]["keywords"] = json!(["vigilance"]);
    let s = game([all, vec![mana_rock("Rock", "{C}{C}")]].concat())
        .field(A, &["Rock", "Bird"])
        .field(B, &["Wall"])
        .hand(A, &["Beast"]);
    let mut t = start(s);
    let id = t.on_field("Bird");
    t.attack(&["Bird"]);
    t.block(&[("Wall", "Bird")]);
    merge(&mut t, id, true);
    t.to(Step::PostcombatMain);
    // Five damage with trample against a toughness of three.
    assert_eq!((t.life(B), t.lives("Wall")), (18, false));
}

/// Rules 731.2f, 731.2g: all of it is turned face down, and all is turned up again. With
/// an instant in it that is impossible.
#[test]
fn turned_down_and_up() {
    let show = instant(
        "Show",
        &[],
        json!([{"manifest": {"what": {"top_cards": {"count": 1}}}}]),
    );
    let turn = |name: &str, how: &str| does(name, json!([{how: {"target": 0}}]));
    for (card, up) in [("Bird", true), ("Show", false)] {
        let more = vec![show.clone(), turn("Down", "turn_face_down"), turn("Up", "turn_face_up")];
        let s = table(bird(json!({})), more)
            .field(A, &["Rock", "Rock", "Rock"])
            .on_top(A, &[card]);
        let mut t = start(s.hand(A, &["Beast", "Show", "Down", "Up"]));
        t.cast_and_resolve(A, "Show", &[]);
        let id = creatures(&t)[0];
        merge(&mut t, id, true);
        assert_eq!((now(&t, id).name.as_str(), pt(&t, id)), ("Beast", (5, 5)));
        assert!(!now(&t, id).has(&Keyword::Flying), "that part is face down");
        t.cast_and_resolve(A, "Down", &[at(id)]);
        let c = now(&t, id);
        assert_eq!(
            (c.name.as_str(), pt(&t, id), c.has(&Keyword::Trample)),
            ("", (2, 2), false)
        );
        t.cast_and_resolve(A, "Up", &[at(id)]);
        let c = now(&t, id);
        assert_eq!(
            (c.name.as_str(), c.has(&Keyword::Flying)),
            (if up { "Beast" } else { "" }, up),
            "{card}"
        );
    }
}

/// A Room that is a creature can have something under or on top of it. On top it is still
/// a Room, whose other door can be unlocked (rules 709.5e, 731.2a).
#[test]
#[ignore = "engine: a Room that something merged with stays as it was when a door is unlocked"]
fn a_room_in_it() {
    let door = |name: &str, keyword: &str| {
        json!({"name": name, "types": ["enchantment"], "subtypes": ["Room"], "cost": "{1}", "abilities": [
            {"static": {"affects": "this", "gives": [{"add_keyword": keyword}]}}
        ]})
    };
    let room = json!({"name": "Bath // Attic", "layout": "room", "faces": [door("Bath", "reach"), door("Attic", "vigilance")]});
    let wake = change("Wake", json!([{"add_type": "creature"}, {"set_pt": [3, 3]}]), "forever");
    for on_top in [false, true] {
        let s = table(bird(json!({})), vec![room.clone(), wake.clone()]).field(A, &["Rock", "Rock", "Rock"]);
        let mut t = start(s.hand(A, &["Beast", "Wake", "Bath // Attic"]));
        t.cast_by(A, "Bath", "");
        t.resolve_all();
        let id = *t.game.battlefield().last().unwrap();
        t.cast_and_resolve(A, "Wake", &[at(id)]);
        merge(&mut t, id, on_top);
        let has = |t: &Table| {
            ["reach", "vigilance", "trample"].map(|k| now(t, id).has(&serde_json::from_value(json!(k)).unwrap()))
        };
        assert_eq!(now(&t, id).name, if on_top { "Beast" } else { "Bath" });
        assert_eq!(has(&t), [true, false, true]);
        if on_top {
            continue;
        }
        let unlock = |c: &&Choice| {
            matches!(
                c,
                Choice::Special {
                    action: SpecialAction::Unlock(_),
                    ..
                }
            )
        };
        let unlock = t.options().iter().find(unlock).expect("the other door").clone();
        t.submit(unlock);
        t.resolve_all();
        assert_eq!(has(&t), [true, true, true]);
        assert_eq!(now(&t, id).name, "Bath // Attic");
    }
}

/// A Clone of a merged creature is one card with all abilities. Another card can merge
/// with that.
#[test]
fn onto_a_clone() {
    let clone = with(
        creature("Clone", 0, 0),
        json!({"cost": "{1}", "abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    );
    let elf = with(
        creature("Elf", 1, 1),
        json!({"cost": "{2}", "keywords": [{"mutate": "{1}"}, "reach"]}),
    );
    for on_top in [true, false] {
        let s = table(bird(json!({})), vec![clone.clone(), elf.clone()]).field(A, &["Rock", "Rock", "Rock", "Bird"]);
        let mut t = start(s.hand(A, &["Beast", "Clone", "Elf", "Axe"]));
        let id = t.on_field("Bird");
        merge(&mut t, id, true);
        t.cast(A, "Clone", &[]);
        t.resolve();
        t.submit(Choice::Object(id));
        t.resolve_all();
        let copy = *creatures(&t).iter().find(|x| **x != id).unwrap();
        // It enters with what Beast does then, and it has never mutated itself.
        assert_eq!((now(&t, copy).name.as_str(), t.life(A)), ("Beast", 31));
        assert!(now(&t, copy).has(&Keyword::Flying));
        t.cast_by_at(A, "Elf", "mutate", &[at(copy)]);
        t.until(|t| t.asked() == "merge_on_top");
        if on_top {
            t.yes()
        } else {
            t.no()
        }
        t.resolve_all();
        let c = now(&t, copy);
        assert_eq!((c.name.as_str(), t.life(A)), (if on_top { "Elf" } else { "Beast" }, 32));
        assert!([Keyword::Flying, Keyword::Trample, Keyword::Reach]
            .iter()
            .all(|k| c.has(k)));
        t.cast_and_resolve(A, "Axe", &[at(copy)]);
        assert_eq!(names(&t, &t.game.player(A).graveyard), ["Axe", "Clone", "Elf"]);
    }
}

/// Creatures that are something else as well: a land that is one for a turn, a Vehicle
/// that is crewed and a planeswalker.
#[test]
fn other_hosts() {
    let mana = json!({"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{G}"]}}]}}});
    let host = |types: Json, more: Json| with(card("Host", json!({"types": types})), more);
    let hosts = [
        host(json!(["land"]), json!({"abilities": [mana]})),
        host(
            json!(["artifact"]),
            json!({"subtypes": ["Vehicle"], "power": 4, "toughness": 4, "keywords": [{"crew": 0}]}),
        ),
        host(json!(["planeswalker"]), json!({"loyalty": 3})),
    ];
    let wake = change(
        "Wake",
        json!([{"add_type": "creature"}, {"set_pt": [3, 3]}]),
        "end_of_turn",
    );
    let hurt = does("Hurt", json!([{"damage": {"amount": 2, "to": {"target": 0}}}]));
    for (n, host) in hosts.into_iter().enumerate() {
        for on_top in [true, false] {
            let s = table(bird(json!({})), vec![host.clone(), wake.clone(), hurt.clone()])
                .field(A, &["Rock", "Rock", "Host"]);
            let mut t = start(s.hand(A, &["Beast", "Wake", "Hurt"]));
            let id = t.on_field("Host");
            t.cast_and_resolve(A, "Wake", &[at(id)]);
            merge(&mut t, id, on_top);
            t.cast_and_resolve(A, "Hurt", &[at(id)]);
            let loyalty = t.game.object(id).unwrap().counters.get("loyalty").copied();
            // What is on top is no planeswalker, so damage takes no counters from it.
            assert_eq!(loyalty, [None, None, Some(if on_top { 3 } else { 1 })][n]);
            t.go_to_turn(3, Step::PrecombatMain);
            let c = now(&t, id);
            assert_eq!(c.is_creature(), on_top);
            assert!(c.has(&Keyword::Trample));
            let is = [
                c.is(CardType::Land),
                c.is(CardType::Artifact),
                c.is(CardType::Planeswalker),
            ];
            assert_eq!(is.contains(&true), !on_top);
            if n == 0 {
                assert!(
                    !t.activations_of(id).is_empty()
                        || t.options()
                            .iter()
                            .any(|c| matches!(c, Choice::TapForMana { object, .. } if *object == id))
                );
            }
            if on_top {
                assert_eq!(pt(&t, id), (5, 5));
            } else if n == 1 {
                t.activate(A, "Host", &[]);
                t.resolve_all();
                assert_eq!(pt(&t, id), (4, 4));
            }
        }
    }
}

/// Merging is not entering: "if a creature entered under your control this turn".
#[test]
fn nothing_entered() {
    let count = instant(
        "Count",
        &[],
        json!([gain(json!({"happened": {"enters": {"type": "creature"}}}))]),
    );
    let mut t = start(table(bird(json!({})), vec![count]).hand(A, &["Beast", "Count"]));
    let id = t.on_field("Bird");
    merge(&mut t, id, true);
    t.cast_and_resolve(A, "Count", &[]);
    assert_eq!(t.life(A), 21);
}

/// With a legendary creature on top it is legendary, and under it is not (rule 704.5j).
#[test]
fn legends() {
    let queen = with(
        creature("Queen", 3, 3),
        json!({"cost": "{1}", "supertypes": ["legendary"], "keywords": [{"mutate": "{1}"}]}),
    );
    for on_top in [true, false] {
        let s = table(bird(json!({})), vec![queen.clone()]).field(A, &["Rock", "Rock", "Bird", "Queen"]);
        let mut t = start(s.hand(A, &["Queen"]));
        let id = t.on_field("Bird");
        t.cast_by_at(A, "Queen", "mutate", &[at(id)]);
        t.until(|t| t.asked() == "merge_on_top");
        if on_top {
            t.yes()
        } else {
            t.no()
        }
        if on_top {
            assert_eq!(t.asked(), "keep_legend");
            t.submit(Choice::Object(id));
        }
        t.resolve_all();
        let left = if on_top { vec!["Queen"] } else { vec!["Bird", "Queen"] };
        assert_eq!(names(&t, &creatures(&t)), left);
        assert_eq!(t.game.player(A).graveyard.len(), if on_top { 1 } else { 0 });
    }
}

/// Rule 731.2j: with a part that has two faces it can't be turned face down.
#[test]
fn two_faces_stay_up() {
    let wolf = json!({"name": "Bird", "layout": "transform", "types": ["creature"], "cost": "{1}", "power": 1, "toughness": 1,
        "faces": [{"name": "Wolf", "types": ["creature"], "colors": ["G"], "power": 4, "toughness": 4}]});
    let down = does("Down", json!([{"turn_face_down": {"target": 0}}]));
    for on_top in [true, false] {
        let mut t = start(table(wolf.clone(), vec![down.clone()]).hand(A, &["Beast", "Down"]));
        let id = t.on_field("Bird");
        merge(&mut t, id, on_top);
        t.cast_and_resolve(A, "Down", &[at(id)]);
        assert_eq!(now(&t, id).name, if on_top { "Beast" } else { "Bird" });
    }
}

/// Rule 731.3e: "if a card would be put into a graveyard, exile it instead" is about a
/// merged permanent as a whole if it is no token. If it is one, only its cards are exiled.
#[test]
#[ignore = "engine: with a token on top the cards go to the graveyard, too"]
fn cards_that_are_exiled() {
    let helm = card(
        "Helm",
        json!({"types": ["artifact"], "abilities": [{"instead_of_graveyard": {"what": {"not": "token"}, "to": "exile"}}]}),
    );
    let make = instant("Make", &[], json!([{"create_token": {"token": "Frog"}}]));
    let frog = with(creature("Frog", 1, 1), json!({"token": true}));
    let last = card(
        "Last",
        json!({"types": ["artifact"], "abilities": [trigger(json!({"dies": {"type": "creature"}}), json!([gain(100)]))]}),
    );
    for on_top in [true, false] {
        let s = table(
            bird(json!({})),
            vec![helm.clone(), make.clone(), frog.clone(), last.clone()],
        )
        .field(A, &["Rock", "Rock", "Helm", "Last"]);
        let mut t = start(s.hand(A, &["Beast", "Make", "Axe"]));
        t.cast_and_resolve(A, "Make", &[]);
        let id = creatures(&t)[0];
        merge(&mut t, id, on_top);
        t.cast_and_resolve(A, "Axe", &[at(id)]);
        assert_eq!(names(&t, t.game.exile()), ["Axe", "Beast", "Make"], "{on_top}");
        // With the token on top it dies.
        assert_eq!(t.life(A), if on_top { 21 } else { 121 });
    }
}

// ---- Meld ----

/// Left is a 1/1 for {3} and Right a 2/2 for {4}, whose "{0}" melds them into Whole, a
/// 9/9 that gives 10 life as it enters.
fn halves() -> Vec<Json> {
    let mine = json!({"all": [{"type": "creature"}, {"named": "Left"}, {"owner": "you"}, {"controller": "you"}]});
    let this = json!({"matches": ["this", {"all": [{"owner": "you"}, {"controller": "you"}]}]});
    let meld = json!([{"if": {"is": {"all": [this, {"at_least": [{"count": mine}, 1]}]}, "then": [
        {"pick": {"from": {"each": mine}}},
        {"exile": {"together": ["this", "last"]}},
        {"meld": {"what": "last", "into": "Whole"}}
    ]}}]);
    let ability = json!({"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": meld}}});
    let whole = json!({"token": true, "layout": "melded", "melds": ["Left", "Right"], "cost": null, "colors": ["W"], "mana_value": 7,
        "abilities": [trigger(json!({"enters": "this"}), json!([gain(10)]))]});
    vec![
        with(
            creature("Left", 1, 1),
            json!({"cost": "{3}", "supertypes": ["legendary"]}),
        ),
        with(creature("Right", 2, 2), json!({"cost": "{4}", "abilities": [ability]})),
        with(creature("Whole", 9, 9), whole),
    ]
}
fn pair(more: Vec<Json>) -> Setup {
    table(bird(json!({})), [halves(), more].concat()).field(A, &["Rock", "Rock", "Left", "Right"])
}
fn meld(t: &mut Table) -> ObjectId {
    t.activate(A, "Right", &[]);
    t.resolve_all();
    t.on_field("Whole")
}

/// Rules 201.4e, 713.9: the name of the melded permanent can be chosen.
#[test]
#[ignore = "engine: names of melded permanents are not offered"]
fn its_name_can_be_chosen() {
    let ban = json!({"rules_for": {"who": "each_player", "rules": [{"cant_activate": {"what": {"chosen": "name"}}}]}});
    let needle = card(
        "Needle",
        json!({"types": ["artifact"], "cost": "{1}", "abilities": [{"as_enters": [{"choose": {"what": {"name": "any"}}}]}, ban]}),
    );
    let mut t = start(pair(vec![needle]).hand(A, &["Needle"]));
    t.cast(A, "Needle", &[]);
    t.resolve();
    let words = t.options();
    assert!(words.contains(&Choice::Word("Left".into())));
    assert!(words.contains(&Choice::Word("Whole".into())), "{words:?}");
}

/// Rules 713.8, 713.8c: both cards come back as what they are, and they can be melded
/// again. It has its own summoning sickness and nothing of what the two had.
#[test]
fn apart_and_together() {
    let count = instant(
        "Count",
        &[],
        json!([gain(
            json!({"counters_on": {"on": {"each": {"type": "creature"}}, "kind": "+1/+1"}})
        )]),
    );
    let grow = does(
        "Grow",
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
    );
    let mut t = start(pair(vec![count, grow]).hand(A, &["Grow", "Count", "Blink", "Wave"]));
    let left = t.on_field("Left");
    t.cast_and_resolve(A, "Grow", &[at(left)]);
    let id = meld(&mut t);
    assert_eq!(pt(&t, id), (9, 9));
    t.cast_and_resolve(A, "Count", &[]);
    assert_eq!(t.life(A), 30);
    t.cast_and_resolve(A, "Blink", &[at(id)]);
    assert_eq!(names(&t, &creatures(&t)), ["Left", "Right"]);
    let id = meld(&mut t);
    assert_eq!(t.life(A), 40);
    t.cast_and_resolve(A, "Wave", &[at(id)]);
    assert_eq!(names(&t, &t.game.player(A).hand), ["Left", "Right"]);
    assert!(creatures(&t).is_empty());
}

/// "If you both own and control" them. If somebody else controls Whole, both cards still
/// go to their owner, and whoever steals the creature from the graveyard gets both.
#[test]
fn somebody_elses() {
    let steal = instant(
        "Steal",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "end_of_turn"}}]),
    );
    let rise = instant(
        "Rise",
        &[a_creature()],
        json!([{"destroy": {"target": 0}}, {"put_onto_battlefield": {"what": "last", "yours": true}}]),
    );
    // Left is B's for a turn.
    let mut t = start(pair(vec![steal.clone(), rise.clone()]).hand(B, &["Steal"]));
    let left = t.on_field("Left");
    t.cast_and_resolve(B, "Steal", &[at(left)]);
    t.activate(A, "Right", &[]);
    t.resolve_all();
    assert_eq!(names(&t, &creatures(&t)), ["Left", "Right"]);
    // Whole is, and it comes back.
    let mut t = start(pair(vec![steal, rise]).hand(B, &["Steal", "Rise"]).hand(A, &["Axe"]));
    let id = meld(&mut t);
    t.cast_and_resolve(B, "Steal", &[at(id)]);
    assert_eq!(now(&t, id).controller, B);
    t.cast_and_resolve(B, "Rise", &[at(id)]);
    let all = creatures(&t);
    assert_eq!(names(&t, &all), ["Left", "Right"]);
    assert!(all
        .iter()
        .all(|id| now(&t, *id).controller == B && t.game.object(*id).unwrap().owner == A));
    t.cast_and_resolve(A, "Axe", &[at(all[0])]);
    assert_eq!(t.game.player(A).graveyard.len(), 2);
}

/// Rules 903.3c, 903.9: Whole is the commander if one of its cards is, its damage counts
/// for that, and that card can go to the command zone.
#[test]
fn a_commander_in_the_pair() {
    for zone in ["Axe", "Blink", "Wave"] {
        let s = table(bird(json!({})), halves())
            .field(A, &["Rock", "Rock", "Rock", "Right"])
            .commanders(A, &["Left"]);
        let mut t = start(s.hand(A, &[zone]));
        t.cast_by(A, "Left", "");
        t.resolve_all();
        let id = meld(&mut t);
        assert!(t.game.view(A).card(id).unwrap().commander);
        assert_eq!(names(&t, &t.game.player(A).command), Vec::<String>::new());
        if zone == "Axe" {
            t.go_to_turn(3, Step::PrecombatMain);
            t.attack(&["Whole"]);
            t.to(Step::PostcombatMain);
            assert_eq!(t.game.commanders()[0].damage, [0, 9]);
        }
        t.cast(A, zone, &[at(id)]);
        t.resolve_all();
        if zone == "Blink" {
            // It was in exile only while the spell resolved.
            assert_eq!(names(&t, &creatures(&t)), ["Left", "Right"]);
            assert!(t.game.view(A).card(t.on_field("Left")).unwrap().commander);
            assert!(!t.game.view(A).card(t.on_field("Right")).unwrap().commander);
            continue;
        }
        assert_eq!(t.asked(), "command_zone");
        t.yes();
        t.resolve_all();
        assert_eq!(names(&t, &t.game.player(A).command), ["Left"]);
        let p = t.game.player(A);
        assert!(names(&t, if zone == "Axe" { &p.graveyard } else { &p.hand }).contains(&"Right".into()));
        // The tax is as after any other cast.
        let price = t
            .game
            .view(A)
            .casting
            .iter()
            .find(|w| t.game.name(w.object) == "Left")
            .map(|w| w.price.clone());
        assert_eq!(price, Some("{5}".into()));
    }
}

/// Rules 713.1c, 713.7: neither the cards of a pair nor Whole can be turned over or face
/// down. A copy of Left is no such card, but it looks like one, and that is enough.
#[test]
fn halves_stay_up() {
    let down = does("Down", json!([{"turn_face_down": {"target": 0}}]));
    let turn = does("Turn", json!([{"transform": {"target": 0}}]));
    let mut t = start(pair(vec![down, turn]).hand(A, &["Down", "Down", "Down", "Turn", "Turn"]));
    for name in ["Left", "Right"] {
        let id = t.on_field(name);
        t.cast_and_resolve(A, "Down", &[at(id)]);
        assert_eq!(now(&t, id).name, name);
    }
    let left = t.on_field("Left");
    t.cast_and_resolve(A, "Turn", &[at(left)]);
    assert_eq!(now(&t, left).name, "Left");
    let id = meld(&mut t);
    for spell in ["Down", "Turn"] {
        t.cast_and_resolve(A, spell, &[at(id)]);
        assert_eq!((now(&t, id).name.as_str(), pt(&t, id)), ("Whole", (9, 9)), "{spell}");
    }
}

/// Rule 713.8e: one permanent moved, and two cards.
#[test]
fn one_or_two() {
    let watch = card(
        "Watch",
        json!({"types": ["artifact"], "abilities": [
            trigger(json!({"dies": {"type": "creature"}}), json!([gain(1)])),
            trigger(json!({"enters": {"type": "creature"}}), json!([gain(100)]))
        ]}),
    );
    let drain = instant(
        "Drain",
        &[],
        json!([{"destroy": {"each": {"type": "creature"}}}, gain(json!({"times": [1000, {"count_sel": "moved"}]}))]),
    );
    let grave = instant(
        "Grave",
        &[],
        json!([gain(
            json!({"times": [10000, {"count_sel": {"cards_in": {"zone": "graveyard", "who": "you", "filter": {"type": "creature"}}}}]})
        )]),
    );
    let s = pair(vec![watch, drain, grave]).field(A, &["Rock", "Rock", "Left", "Right", "Watch"]);
    let mut t = start(s.hand(A, &["Drain", "Grave"]));
    meld(&mut t);
    assert_eq!(t.life(A), 130);
    t.cast_and_resolve(A, "Drain", &[]);
    assert_eq!(t.life(A), 1131);
    t.cast_and_resolve(A, "Grave", &[]);
    assert_eq!(t.life(A), 21131);
}

/// Rules 713.5a, 713.5b: outside of Whole the cards are only their front faces. Both are
/// taken by "until this leaves" and come back together.
#[test]
fn in_other_zones() {
    let jail = card(
        "Jail",
        json!({"types": ["enchantment"], "cost": "{1}", "abilities": [
            {"triggered": {"when": {"enters": "this"}, "do": {"targets": [{"what": a_creature()}], "effects": [{"exile_until_leaves": {"target": 0}}]}}}
        ]}),
    );
    let mut t = start(pair(vec![jail]).hand(A, &["Jail", "Axe"]));
    let id = meld(&mut t);
    t.cast(A, "Jail", &[]);
    t.until(|t| t.asked() == "choose_target" || t.lives("Jail") && t.has_priority() && t.game.stack().is_empty());
    if t.asked() == "choose_target" {
        t.submit(Choice::Target(at(id)));
    }
    t.resolve_all();
    let gone = t.game.exile().to_vec();
    assert_eq!(names(&t, &gone), ["Left", "Right"]);
    let values: u32 = gone.iter().map(|id| now(&t, *id).mana_value).sum();
    assert_eq!(values, 7);
    let jail = t.on_field("Jail");
    t.cast_and_resolve(A, "Axe", &[at(jail)]);
    assert_eq!(names(&t, &creatures(&t)), ["Left", "Right"]);
}

/// Rules 202.3c, 713.5c: what Whole costs is the sum, for every effect that asks, also
/// with a copy effect that ends and with something merged under it.
#[test]
fn its_mana_value() {
    let elf = with(creature("Elf", 1, 1), json!({"cost": "{2}"}));
    let mimic = card(
        "Mimic",
        json!({"types": ["instant"], "spell": {
            "targets": [{"what": {"permanent": "any"}}, {"what": {"permanent": "any"}}],
            "effects": [{"become_copy": {"what": {"target": 0}, "of": {"target": 1}, "until": "end_of_turn"}}]
        }}),
    );
    let s = pair(vec![elf, mimic]).field(A, &["Rock", "Rock", "Rock", "Left", "Right", "Elf"]);
    let mut t = start(s.hand(A, &["Mimic", "Mimic", "Beast"]));
    let id = meld(&mut t);
    let elf = t.on_field("Elf");
    // Elf is a copy of Whole.
    t.cast_and_resolve(A, "Mimic", &[at(elf), at(id)]);
    assert_eq!((now(&t, elf).name.as_str(), now(&t, elf).mana_value), ("Whole", 0));
    // Whole is a copy of that, and afterwards itself again.
    t.cast_and_resolve(A, "Mimic", &[at(id), at(elf)]);
    assert_eq!((now(&t, id).name.as_str(), now(&t, id).mana_value), ("Whole", 0));
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!((now(&t, id).mana_value, now(&t, elf).mana_value), (7, 2));
    merge(&mut t, id, false);
    assert_eq!((now(&t, id).name.as_str(), now(&t, id).mana_value), ("Whole", 7));
    assert!(now(&t, id).has(&Keyword::Trample));
}

/// A creature that merged with one of the pair makes it something else: with Beast on top
/// it isn't named Left, and under it both cards are exiled. Then only the right two meld
/// (rule 701.42c).
#[test]
fn halves_that_merged() {
    for on_top in [true, false] {
        let mut t = start(pair(vec![]).hand(A, &["Beast"]));
        let id = t.on_field("Left");
        merge(&mut t, id, on_top);
        t.activate(A, "Right", &[]);
        t.resolve_all();
        if on_top {
            assert_eq!(names(&t, &creatures(&t)), ["Beast", "Right"]);
            assert!(t.game.exile().is_empty());
        } else {
            assert_eq!(names(&t, &creatures(&t)), ["Whole"]);
            assert_eq!(names(&t, t.game.exile()), ["Beast"]);
        }
    }
}
