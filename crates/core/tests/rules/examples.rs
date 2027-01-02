//! Positions from the examples in the official rules, each told in our own words.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn having(c: Json, abilities: Json) -> Json {
    with(c, json!({ "abilities": abilities }))
}
fn in_graveyard(filter: Json) -> Json {
    json!({"cards_in": {"zone": "graveyard", "who": "you", "filter": filter}})
}
fn free(effects: Json, targets: Json) -> Json {
    json!({"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": effects, "targets": targets}}})
}
fn objects(t: &Table) -> Vec<String> {
    let name = |c: &Choice| match c {
        Choice::Object(id) => t.game.name(*id),
        c => format!("{c:?}"),
    };
    let mut all: Vec<String> = t.options().iter().map(name).collect();
    all.sort();
    all
}

/// Hits every creature and player for 5, with A at 5 life.
fn all_for_five(toughness: i32, shield: bool) -> Table {
    let life = json!({"set_life": {"who": "you", "to": 7}});
    let saves = json!({"rules_for": {"rules": [{"instead_of_losing": {"do": [{"exile": "this"}, life]}}]}});
    let all = json!({"together": [{"each": {"type": "creature"}}, "each_player"]});
    let quake = instant("Quake", &[], json!([{"damage": {"amount": 5, "to": all}}]));
    let heal = free(json!([{"regenerate": "this"}]), json!([]));
    let angel = having(creature("Angel", 5, toughness), json!([saves, heal]));
    let mut t = game(vec![angel, quake])
        .field(A, &["Angel"])
        .hand(B, &["Quake"])
        .life(A, 5)
        .start();
    if shield {
        t.activate(A, "Angel", &[]);
        t.resolve();
    }
    t.cast(B, "Quake", &[]);
    t.resolve();
    t
}

/// Rule 400.6: the creature that is exiled instead of its controller losing has too much
/// damage at the same time. They say where it goes.
#[test]
fn exiled_and_destroyed_at_once() {
    for (i, dies) in [(0, false), (1, true)] {
        let mut t = all_for_five(5, false);
        assert_eq!((t.asked().as_str(), t.asked_player()), ("instead_of_graveyard", A));
        assert_eq!(t.options().len(), 2);
        t.submit(t.options()[i].clone());
        assert_eq!((t.life(A), t.lives("Angel")), (7, false));
        assert_eq!((t.in_graveyard(A, "Angel"), t.in_exile("Angel")), (dies, !dies));
    }
    // It wouldn't die, so there is nothing to choose.
    for (toughness, shield) in [(6, false), (5, true)] {
        let t = all_for_five(toughness, shield);
        assert!(t.has_priority());
        assert_eq!((t.life(A), t.in_exile("Angel")), (7, true));
    }
}

/// Rule 608.2f: a card is revealed for one target after the other, and the caster says
/// for which one next, knowing what came before. What belongs to the active player is first.
#[test]
fn one_target_after_the_other() {
    let any = json!({"what": {"any_of": [{"permanent": {"type": "creature"}}, {"player": "any"}]}, "min": 0, "max": 9});
    let hit = json!({"damage": {"amount": {"mana_value_of": "last"}, "to": {"together": ["that", "that_player"]}}});
    let each = json!({"for_each": {"of": {"target": 0}, "in_your_order": true, "do": [
        {"exile": {"top_cards": {"who": "you", "count": 1}}}, hit
    ]}});
    let burst = card(
        "Burst",
        json!({"types": ["sorcery"], "spell": {"targets": [any], "effects": [each]}}),
    );
    let worth = |n: i32| {
        with(
            creature(&format!("Card {n}"), 1, 1),
            json!({"cost": format!("{{{n}}}")}),
        )
    };
    for bear_first in [true, false] {
        let big = [creature("Bear", 2, 7), creature("Mine", 2, 7)];
        let cards = [burst.clone(), worth(1), worth(2), worth(3)].into_iter().chain(big);
        let mut t = game(cards.collect())
            .field(A, &["Mine"])
            .field(B, &["Bear"])
            .hand(A, &["Burst"])
            .on_top(A, &["Card 1", "Card 2", "Card 3"])
            .start();
        let (bear, mine) = (t.target("Bear"), t.target("Mine"));
        t.cast(A, "Burst", &[Target::Player(B), bear, mine]);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.asked_player()), ("which_next", A));
        assert_eq!(t.object("Mine").damage, 1);
        let next = match bear {
            Target::Object(id) if bear_first => Choice::Object(id),
            _ => Choice::Player(B),
        };
        assert_eq!(t.options().len(), 2);
        t.submit(next);
        let (damage, life) = if bear_first { (2, 17) } else { (3, 18) };
        assert_eq!((t.object("Bear").damage, t.life(B)), (damage, life));
        assert!(t.has_priority());
    }
}

/// Exiles any number of creature cards from its controller's graveyard as it enters.
fn eater() -> Json {
    having(
        creature("Eater", 3, 3),
        json!([{"as_enters": [
            {"pick": {"from": in_graveyard(json!({"type": "creature"})), "any_number": true}}, {"exile": "picked"}
        ]}]),
    )
}

/// Rule 614.13a: cards that enter at the same time can't be exiled for it.
#[test]
fn not_those_that_enter_with_it() {
    let both = json!({"any_of": [{"named": "Eater"}, {"named": "Bear"}]});
    let rise = instant(
        "Rise",
        &[],
        json!([{"put_onto_battlefield": {"what": in_graveyard(both)}}]),
    );
    let cards = vec![eater(), rise, creature("Bear", 2, 2), creature("Ox", 2, 2)];
    let mut setup = game(cards).hand(A, &["Rise"]);
    setup.seat(A).graveyard = ["Eater", "Bear", "Ox"].map(String::from).to_vec();
    let mut t = setup.start();
    t.cast(A, "Rise", &[]);
    t.resolve();
    assert_eq!(t.asked(), "pick");
    assert_eq!(objects(&t), ["Done", "Ox"]);
    let ox = t.options().iter().find(|c| **c != Choice::Done).cloned().unwrap();
    t.submit(ox);
    assert!(t.lives("Eater") && t.lives("Bear") && t.in_exile("Ox"));
}

/// Rule 614.13b: a land comes from the top of the library and costs life, which is paid
/// with cards from there. It enters, and the next ones are exiled.
#[test]
fn not_the_one_that_enters() {
    let pool = having(
        card("Pool", json!({"types": ["land"]})),
        json!([{"as_enters": [{"pay": {"cost": [{"pay_life": 2}], "else": [{"enter": {"tapped": true}}]}}]}]),
    );
    let mill = having(
        card("Mill", json!({"types": ["land"]})),
        json!([{"as_enters": [{"mill": {"count": 2}}]}]),
    );
    let top = json!({"top_cards": {"who": "you", "count": 1}});
    let dig = instant("Dig", &[], json!([{"put_onto_battlefield": {"what": top}}]));
    let cellar = having(
        card("Cellar", json!({"types": ["enchantment"]})),
        json!([{"rules_for": {"rules": ["pays_life_from_library"]}}]),
    );
    let all = || {
        let rest = [creature("Bear", 2, 2), creature("Ox", 2, 2)];
        [pool.clone(), mill.clone(), dig.clone(), cellar.clone()]
            .into_iter()
            .chain(rest)
            .collect()
    };
    let mut t = game(all())
        .field(A, &["Cellar"])
        .hand(A, &["Dig"])
        .on_top(A, &["Pool", "Bear", "Ox"])
        .start();
    t.cast(A, "Dig", &[]);
    t.resolve();
    t.yes();
    assert_eq!((t.life(A), t.lives("Pool"), t.object("Pool").tapped), (20, true, false));
    assert!(t.in_exile("Bear") && t.in_exile("Ox"));

    let mut t = game(all()).hand(A, &["Dig"]).on_top(A, &["Mill", "Bear", "Ox"]).start();
    t.cast(A, "Dig", &[]);
    t.resolve();
    assert!(t.lives("Mill") && t.in_graveyard(A, "Bear") && t.in_graveyard(A, "Ox"));
}

/// Rule 607.5: a creature gets abilities from two others. What the one exiled can't be
/// found by the other one.
#[test]
fn linked_abilities_of_others() {
    let target = json!([{"what": {"permanent": {"type": "creature"}}}]);
    let learns = json!([{"modify": {"what": "this", "gives": [{"add_abilities_of": {"of": {"target": 0}, "only": "activated"}}]}}]);
    let exiled = json!({"all": ["exiled_with_this", {"type": "creature"}]});
    let exiled = json!({"cards_in": {"zone": "exile", "who": "each_player", "filter": exiled}});
    let back = json!([{"pick": {"from": exiled}}, {"put_onto_battlefield": {"what": "picked", "yours": true}}]);
    let burner = json!({"activated": {"cost": [{"mana": "{0}"}, {"exile_top": 2}], "do": {"effects": [{"gain_life": {"amount": 1}}]}}});
    let cards = vec![
        having(creature("Pupil", 3, 3), json!([free(learns, target.clone())])),
        having(creature("Burner", 1, 1), json!([burner])),
        having(
            creature("Jailer", 1, 1),
            json!([free(json!([{"exile": {"target": 0}}]), target), free(back, json!([]))]),
        ),
        creature("Bear", 2, 2),
        creature("Ox", 2, 2),
    ];
    let mut t = game(cards)
        .field(A, &["Pupil", "Burner", "Jailer"])
        .field(B, &["Ox"])
        .on_top(A, &["Bear", "Bear"])
        .start();
    let use_it = |t: &mut Table, n: usize, targets: &[Target]| {
        t.submit(t.activations("Pupil")[n].clone());
        t.announce(targets);
        t.resolve();
    };
    let (burner, jailer, ox) = (t.target("Burner"), t.target("Jailer"), t.target("Ox"));
    use_it(&mut t, 0, &[burner]);
    use_it(&mut t, 1, &[]);
    assert!(t.in_exile("Bear"));
    use_it(&mut t, 0, &[jailer]);
    use_it(&mut t, 2, &[ox]);
    assert!(t.in_exile("Ox"));
    use_it(&mut t, 3, &[]);
    assert!(t.has_priority(), "only one card can come back");
    assert!(t.lives("Ox") && !t.lives("Bear"));
}

/// Rules 604.3a and 613.6: an ability that an effect gives defines nothing. Its size
/// counts from the moment of that effect, after an older one and before a newer one.
#[test]
fn a_size_from_an_effect() {
    let n = json!({"count_sel": in_graveyard(json!({"type": "creature"}))});
    let sized = json!({"static": {"affects": "this", "gives": [{"define_pt": [n, n]}]}});
    let wakes = json!([{"modify": {"what": "this", "gives": [{"add_type": "creature"}, {"add_ability": sized}]}}]);
    let tomb = having(
        card("Tomb", json!({"types": ["land"]})),
        json!([free(wakes, json!([]))]),
    );
    let land = json!({"permanent": {"type": "land"}});
    let wave = json!([{"modify": {"what": {"target": 0}, "gives": [{"add_type": "creature"}, {"set_pt": [3, 3]}]}}]);
    let grow = json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [1, 1]}]}}]);
    let cards = vec![
        tomb,
        instant("Wave", &[land], wave),
        instant("Grow", &[a_creature()], grow),
        creature("Bear", 2, 2),
    ];
    let mut setup = game(cards).field(A, &["Tomb"]).hand(A, &["Wave", "Wave", "Grow"]);
    setup.seat(A).graveyard = vec!["Bear".into(); 5];
    let mut t = setup.start();
    let it = t.target("Tomb");
    t.cast_and_resolve(A, "Wave", &[it]);
    t.cast_and_resolve(A, "Grow", &[it]);
    assert_eq!(t.pt("Tomb"), (4, 4));
    t.activate(A, "Tomb", &[]);
    t.resolve();
    assert_eq!(t.pt("Tomb"), (6, 6));
    t.cast_and_resolve(A, "Wave", &[it]);
    assert_eq!(t.pt("Tomb"), (4, 4));
}

/// Rule 707.9f: "and if it's a creature, it can fly" is about the copy. A land that is a
/// creature for now is copied as a land, unless all lands are creatures.
#[test]
fn an_exception_for_creatures() {
    let wake = json!([{"modify": {"what": {"target": 0}, "gives": [{"add_type": "creature"}, {"set_pt": [3, 3]}]}}]);
    let double = json!({"enters_as_copy": {"of": {"controller": "you"}, "if_it": [[{"type": "creature"}, [{"add_keyword": "flying"}]]]}});
    let life =
        json!({"static": {"affects": {"type": "land"}, "gives": [{"add_type": "creature"}, {"set_pt": [1, 1]}]}});
    let cards = vec![
        card("Hut", json!({"types": ["land"]})),
        creature("Bear", 2, 2),
        instant("Wake", &[json!({"permanent": {"type": "land"}})], wake),
        having(creature("Double", 0, 0), json!([double])),
        having(card("Life", json!({"types": ["enchantment"]})), json!([life])),
    ];
    for (field, of, flies) in [
        (vec!["Hut"], "Hut", false),
        (vec!["Hut", "Life"], "Hut", true),
        (vec!["Hut", "Bear"], "Bear", true),
    ] {
        let mut t = game(cards.clone())
            .field(A, &field)
            .hand(A, &["Wake", "Double"])
            .start();
        let hut = t.target("Hut");
        t.cast_and_resolve(A, "Wake", &[hut]);
        t.cast(A, "Double", &[]);
        t.resolve();
        t.submit(Choice::Object(t.on_field(of)));
        let copy = *t.all_on_field(of).last().unwrap();
        assert!(t.all_on_field(of).len() == 2);
        assert_eq!(
            t.game.characteristics(copy).unwrap().has(&Keyword::Flying),
            flies,
            "{field:?}"
        );
    }
}

/// Rules 114.4 and 613.1: effects that change the objects in the command zone don't take
/// the abilities of an emblem away.
#[test]
fn an_emblem_that_is_painted_over() {
    let grey = json!([{"static": {"in": ["command"], "affects": "any", "gives": [{"set_colors": []}]}}]);
    let larger = json!({"static": {"affects": {"type": "creature"}, "gives": [{"add_pt": [1, 1]}]}});
    let cards = vec![
        having(card("Grey", json!({"types": ["artifact"]})), grey),
        creature("Bear", 2, 2),
        instant("Word", &[], json!([{"emblem": {"abilities": [larger]}}])),
    ];
    let mut t = game(cards).field(A, &["Bear"]).hand(A, &["Word", "Grey"]).start();
    t.cast_and_resolve(A, "Word", &[]);
    assert_eq!(t.pt("Bear"), (3, 3));
    t.cast_and_resolve(A, "Grey", &[]);
    assert_eq!(t.pt("Bear"), (3, 3));
}
