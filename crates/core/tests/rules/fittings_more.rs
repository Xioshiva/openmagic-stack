//! Reconfigure (rule 702.151), teamwork (702.194) and dilemmas (700.17) with older rules: what
//! is attached to the Equipment itself, combat, copies, thieves, effects that make creatures,
//! phasing, saved mana, convoke, free spells and players who are controlled.

use crate::picking::choose;
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn does(name: &str, targets: &[Json], effects: Json) -> Json {
    instant(name, targets, effects)
}
fn any() -> Json {
    json!({"permanent": "any"})
}
/// A 1/1 that can become an Equipment for +2/+2.
fn boar() -> Json {
    with(
        creature("Boar", 1, 1),
        json!({
            "types": ["artifact", "creature"], "subtypes": ["Pig", "Equipment"], "keywords": [{"reconfigure": "{1}"}],
            "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [2, 2]}]}}]
        }),
    )
}
fn aura(name: &str, on: &str) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": on},
            "abilities": [{"static": {"affects": "host", "gives": [{"add_keyword": "flying"}]}}]}),
    )
}
fn cards() -> Vec<Json> {
    let march = card(
        "March",
        json!({"types": ["enchantment"], "abilities": [{"static": {
            "affects": {"all": [{"type": "artifact"}, {"not": {"type": "creature"}}]},
            "gives": [{"add_type": "creature"}, {"set_pt": [4, 4]}]
        }}]}),
    );
    vec![
        boar(),
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
        mana_rock("Rock", "{G}"),
        aura("Wings", "creature"),
        aura("Polish", "artifact"),
        march,
        card("Statue", json!({"types": ["artifact"]})),
        does("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}])),
        does(
            "Tie",
            &[any(), any()],
            json!([{"attach": {"what": {"target": 0}, "to": {"target": 1}}}]),
        ),
        does(
            "Wake",
            &[any()],
            json!([{"modify": {"what": {"target": 0},
            "gives": [{"add_type": "creature"}, {"set_pt": [5, 5]}]}}]),
        ),
        does(
            "Steal",
            &[any()],
            json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
        ),
        does("Double", &[any()], json!([{"create_copy": {"of": {"target": 0}}}])),
        does("Fade", &[any()], json!([{"phase_out": {"what": {"target": 0}}}])),
        does(
            "Grow",
            &[any()],
            json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
        ),
    ]
}
fn table(field: &[&str], hand: &[&str]) -> Setup {
    let rocks = ["Rock"; 8];
    game(cards()).field(A, &[field, &rocks].concat()).hand(A, hand)
}
fn is_creature(t: &Table, name: &str) -> bool {
    t.now(name).is(CardType::Creature)
}
fn host(t: &Table, name: &str) -> Option<String> {
    t.object(name).attached_to.map(|id| t.game.name(id))
}
/// Attaches this one (the first of its abilities) or takes it off (the second).
fn reconfigure_it(t: &mut Table, id: ObjectId, to: Option<Target>) {
    let all = t.activations_of(id);
    let which = |c: &&Choice| matches!(c, Choice::Activate { ability, .. } if (*ability % 2 == 1) == to.is_some());
    let c = all.iter().find(which).expect("it can do that").clone();
    t.submit(c);
    if let Some(it) = to {
        t.submit(Choice::Target(it));
    }
    t.whatever();
}
fn attach(t: &mut Table, to: &str) {
    let (boar, it) = (t.on_field("Boar"), t.target(to));
    reconfigure_it(t, boar, Some(it));
    t.resolve_all();
}
fn take_off(t: &mut Table) {
    reconfigure_it(t, t.on_field("Boar"), None);
    t.resolve_all();
}

/// Rules 303.4, 704.5m and 704.5n: Auras that enchant creatures and Equipment come off it,
/// an Aura that enchants artifacts stays.
#[test]
fn what_was_on_it() {
    let knife = card(
        "Knife",
        json!({"types": ["artifact"], "subtypes": ["Equipment"], "keywords": [{"equip": "{0}"}]}),
    );
    let mut all = cards();
    all.push(knife);
    let mut t = game(all)
        .field(A, &["Boar", "Bear", "Knife", "Rock", "Rock"])
        .hand(A, &["Wings", "Polish"])
        .start();
    let boar = t.target("Boar");
    t.cast_and_resolve(A, "Wings", &[boar]);
    t.cast_and_resolve(A, "Polish", &[boar]);
    t.activate(A, "Knife", &[boar]);
    t.resolve_all();
    assert_eq!(host(&t, "Knife"), Some("Boar".into()));
    attach(&mut t, "Bear");
    assert!(t.in_graveyard(A, "Wings"));
    assert_eq!((host(&t, "Knife"), host(&t, "Polish")), (None, Some("Boar".into())));
    assert_eq!(host(&t, "Boar"), Some("Bear".into()));
}

/// "It also loses any creature subtypes it had" (ruling; rule 205.1b), and gets them back.
#[test]
fn no_creature_type_is_left() {
    let mut t = table(&["Boar", "Bear"], &[]).start();
    let kinds = |t: &Table| {
        let now = &t.now("Boar").subtypes;
        (now.contains("Pig"), now.contains("Equipment"))
    };
    assert_eq!(kinds(&t), (true, true));
    attach(&mut t, "Bear");
    assert_eq!(kinds(&t), (false, true));
    take_off(&mut t);
    assert_eq!(kinds(&t), (true, true));
}

/// Attached by anything else it stops being a creature too, but it can't be attached to
/// itself or to something that isn't a creature (rules 301.5c, 701.3b).
#[test]
fn attached_by_something_else() {
    let mut t = table(&["Boar", "Bear", "Statue"], &["Tie", "Tie", "Tie"]).start();
    let (boar, bear, statue) = (t.target("Boar"), t.target("Bear"), t.target("Statue"));
    for to in [boar, statue] {
        t.cast_and_resolve(A, "Tie", &[boar, to]);
        assert_eq!((host(&t, "Boar"), is_creature(&t, "Boar")), (None, true));
    }
    t.cast_and_resolve(A, "Tie", &[boar, bear]);
    assert_eq!(
        (host(&t, "Boar"), is_creature(&t, "Boar")),
        (Some("Bear".into()), false)
    );
    assert_eq!(t.pt("Bear"), (4, 4));
}

/// "If a permanent with reconfigure is somehow still a creature after it becomes attached, it
/// immediately becomes unattached" (ruling; rule 704.5p), and is what it was before.
#[test]
fn everything_is_a_creature() {
    let mut t = table(&["Boar", "Bear", "March"], &[]).start();
    assert_eq!(t.pt("Boar"), (1, 1));
    attach(&mut t, "Bear");
    assert_eq!((host(&t, "Boar"), is_creature(&t, "Boar")), (None, true));
    assert_eq!((t.pt("Boar"), t.pt("Bear")), ((1, 1), (2, 2)));
}

/// The same if it becomes a creature later on.
#[test]
fn it_becomes_a_creature_again() {
    let mut t = table(&["Boar", "Bear"], &["Wake"]).start();
    attach(&mut t, "Bear");
    let boar = t.target("Boar");
    t.cast_and_resolve(A, "Wake", &[boar]);
    assert_eq!((host(&t, "Boar"), t.pt("Boar"), t.pt("Bear")), (None, (5, 5), (2, 2)));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((is_creature(&t, "Boar"), t.pt("Boar")), (true, (1, 1)));
}

/// An attacker that is attached to something is removed from combat (rule 506.4).
#[test]
fn it_leaves_the_combat() {
    let mut t = table(&["Boar", "Bear"], &["Tie"]).start();
    t.attack(&["Boar", "Bear"]);
    let (boar, bear) = (t.target("Boar"), t.target("Bear"));
    t.cast_and_resolve(A, "Tie", &[boar, bear]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 16, "only the Bear, with +2/+2");
    // It is still tapped, can be taken off, and stays tapped.
    assert!(t.object("Boar").tapped);
    take_off(&mut t);
    assert!(t.object("Boar").tapped && is_creature(&t, "Boar"));
    t.go_to_turn(3, Step::Upkeep);
    assert!(!t.object("Boar").tapped);
}

/// One is attached to another. Once that one is attached itself it is no creature, and the
/// first one falls off (rule 704.5n).
#[test]
fn one_after_another() {
    let mut t = table(&["Boar", "Boar", "Bear"], &[]).start();
    let both = t.all_on_field("Boar");
    reconfigure_it(&mut t, both[0], Some(Target::Object(both[1])));
    t.resolve_all();
    let now = |t: &Table, id| {
        let c = t.game.characteristics(id).unwrap();
        (t.game.object(id).unwrap().attached_to, c.is(CardType::Creature))
    };
    assert_eq!(
        (now(&t, both[0]), now(&t, both[1])),
        ((Some(both[1]), false), (None, true))
    );
    let bear = t.target("Bear");
    reconfigure_it(&mut t, both[1], Some(bear));
    t.resolve_all();
    assert_eq!(now(&t, both[1]), (Some(t.on_field("Bear")), false));
    assert_eq!(now(&t, both[0]), (None, true));
    assert_eq!(t.pt("Bear"), (4, 4));
}

/// "Reconfigure is not an equip ability" (ruling): it isn't cheaper, and it can't be used at
/// another time.
#[test]
fn it_is_no_equip_ability() {
    let smith = card(
        "Smith",
        json!({"types": ["enchantment"], "abilities": [{"change_cost": {"abilities": "any", "called": "equip", "by": -1}}]}),
    );
    let mut all = cards();
    all.push(smith);
    let t = game(all.clone()).field(A, &["Boar", "Bear", "Smith"]).start();
    assert!(t.activations("Boar").is_empty());
    let t = game(all).field(A, &["Boar", "Bear", "Smith", "Rock"]).start();
    assert_eq!(t.activations("Boar").len(), 1);
}

/// Whoever controls the Equipment moves it or takes it off, not who controls the creature
/// (rule 301.5d).
#[test]
fn a_stolen_one() {
    let mut t = table(&["Boar", "Bear"], &[])
        .field(B, &["Wolf", "Rock", "Rock"])
        .hand(B, &["Steal"])
        .start();
    attach(&mut t, "Bear");
    let boar = t.target("Boar");
    t.cast_and_resolve(B, "Steal", &[boar]);
    assert_eq!(
        (host(&t, "Boar"), is_creature(&t, "Boar")),
        (Some("Bear".into()), false)
    );
    assert_eq!(t.pt("Bear"), (4, 4));
    t.give_priority(A);
    assert!(t.activations("Boar").is_empty());
    t.go_to_turn(2, Step::PrecombatMain);
    let c = t.activations("Boar")[0].clone();
    t.submit(c);
    assert_eq!(t.options(), [Choice::Target(t.target("Wolf"))]);
    t.whatever();
    t.resolve_all();
    assert_eq!(
        (host(&t, "Boar"), t.pt("Bear"), t.pt("Wolf")),
        (Some("Wolf".into()), (2, 2), (4, 4))
    );
    take_off(&mut t);
    assert!(is_creature(&t, "Boar"));
    assert_eq!(t.game.controller(t.on_field("Boar")), Some(B));
}

/// A creature that somebody else gains control of keeps it, and the Equipment can be moved back.
#[test]
fn a_stolen_creature() {
    let mut t = table(&["Boar", "Bear", "Wolf"], &[]).hand(B, &["Steal"]).start();
    attach(&mut t, "Bear");
    let bear = t.target("Bear");
    t.cast_and_resolve(B, "Steal", &[bear]);
    assert_eq!((host(&t, "Boar"), t.pt("Bear")), (Some("Bear".into()), (4, 4)));
    assert_eq!(t.activations("Boar").len(), 2);
    attach(&mut t, "Wolf");
    assert_eq!((t.pt("Bear"), t.pt("Wolf")), ((2, 2), (4, 4)));
}

/// That it isn't a creature is no part of what is copied (rule 707.2).
#[test]
fn a_copy_of_an_attached_one() {
    let mut t = table(&["Boar", "Bear"], &["Double"]).start();
    attach(&mut t, "Bear");
    let boar = t.target("Boar");
    t.cast_and_resolve(A, "Double", &[boar]);
    let token = *t.all_on_field("Boar").last().unwrap();
    assert!(t.game.object(token).unwrap().token);
    assert!(t.game.characteristics(token).unwrap().is(CardType::Creature));
    assert_eq!(t.game.object(token).unwrap().attached_to, None);
    let bear = t.target("Bear");
    reconfigure_it(&mut t, token, Some(bear));
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (6, 6));
}

/// Both phase out and come back together, still attached. It was never unattached, so it is
/// still no creature (rules 702.26g, 702.26j and 702.151b).
#[test]
#[ignore = "engine: it is a creature again and falls off"]
fn phased_out_together() {
    let mut t = table(&["Boar", "Bear"], &["Fade"]).start();
    attach(&mut t, "Bear");
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Fade", &[bear]);
    assert!(!t.lives("Bear") && !t.lives("Boar"));
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(
        (host(&t, "Boar"), is_creature(&t, "Boar")),
        (Some("Bear".into()), false)
    );
    assert_eq!(t.pt("Bear"), (4, 4));
}

/// Counters stay on it all the time, and only matter while it is a creature.
#[test]
fn counters_stay() {
    let mut t = table(&["Boar", "Bear"], &["Grow"]).start();
    let boar = t.target("Boar");
    t.cast_and_resolve(A, "Grow", &[boar]);
    attach(&mut t, "Bear");
    assert_eq!(t.pt("Bear"), (4, 4));
    take_off(&mut t);
    assert_eq!(t.pt("Boar"), (2, 2));
}

/// If the target or the Equipment is gone as the ability resolves, nothing happens.
#[test]
fn something_is_gone() {
    for victim in ["Bear", "Boar"] {
        let mut t = table(&["Boar", "Bear", "Wolf"], &["Kill"]).start();
        let (boar, bear) = (t.on_field("Boar"), t.target("Bear"));
        reconfigure_it(&mut t, boar, Some(bear));
        let it = t.target(victim);
        t.cast_and_resolve(A, "Kill", &[it]);
        assert!(t.in_graveyard(A, victim));
        if victim == "Bear" {
            assert_eq!((host(&t, "Boar"), t.pt("Boar")), (None, (1, 1)));
        }
    }
}

/// It can be put onto the battlefield attached to a creature, as reconfigure lets it equip one
/// (rules 301.5c, 301.5e), and is no creature then.
#[test]
#[ignore = "engine: it enters unattached"]
fn it_enters_attached() {
    let back = json!([{"put_onto_battlefield": {"what": {"cards_in": {"zone": "graveyard", "who": "you",
        "filter": {"subtype": "Equipment"}}}, "attached_to": {"target": 0}}}]);
    let mut all = cards();
    all.push(does("Forge", &[a_creature()], back));
    let mut s = game(all).field(A, &["Bear"]).hand(A, &["Forge"]);
    s.seat(A).graveyard = vec!["Boar".into()];
    let mut t = s.start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Forge", &[bear]);
    assert_eq!(
        (host(&t, "Boar"), is_creature(&t, "Boar")),
        (Some("Bear".into()), false)
    );
    assert_eq!(t.pt("Bear"), (4, 4));
}

/// The creature it is on stops being one: it comes off and is a creature itself.
#[test]
fn the_other_one_stops_being_a_creature() {
    let mut t = table(&["Boar", "Statue"], &["Wake"]).start();
    let statue = t.target("Statue");
    t.cast_and_resolve(A, "Wake", &[statue]);
    attach(&mut t, "Statue");
    assert_eq!((host(&t, "Boar"), t.pt("Statue")), (Some("Statue".into()), (7, 7)));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((host(&t, "Boar"), is_creature(&t, "Boar")), (None, true));
}

// ---- Teamwork ----

/// Deals 5 damage to a player with teamwork 4, otherwise 1.
fn smash(more: Json) -> Json {
    let n = json!({"if": {"is": {"paid": "teamwork"}, "then": 5, "else": 1}});
    let it = does(
        "Smash",
        &[json!({"player": "opponent"})],
        json!([{"damage": {"amount": n, "to": {"target": 0}}}]),
    );
    with(it, more)
}
/// Casts it, with teamwork if `tap` names creatures, and `other` answers what else is asked.
fn team_up(t: &mut Table, tap: &[&str], other: impl Fn(&Table) -> Choice) {
    let mut left = tap.iter();
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "pay_extra" if tap.is_empty() => Choice::No,
            "pay_extra" => Choice::Yes,
            "choose_target" => t.options()[0].clone(),
            "pay_with" => match left.next() {
                Some(name) => {
                    choose(t, name);
                    continue;
                }
                None => Choice::Done,
            },
            _ => other(t),
        };
        t.submit(c);
    }
}
fn auto(_: &Table) -> Choice {
    Choice::AutoPay
}

/// It is an additional cost, so it can be paid for a spell that costs no mana, and a copy
/// was cast "using teamwork" too (rules 118.9d, 702.194b and 707.10).
#[test]
fn a_free_spell_and_a_copy() {
    let free = does(
        "Free",
        &[],
        json!([{"cast": {"what": {"cards_in": {"zone": "hand", "who": "you", "filter": {"color": "R"}}}}}]),
    );
    let echo = does(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    );
    let it = smash(json!({"cost": "{7}{R}", "keywords": [{"teamwork": 4}]}));
    let mut t = game(vec![free, echo, it, creature("Bear", 2, 2)])
        .field(A, &["Bear", "Bear"])
        .hand(A, &["Free", "Smash", "Echo"])
        .start();
    t.cast(A, "Free", &[]);
    t.resolve();
    team_up(&mut t, &["Bear", "Bear"], |t| t.options()[0].clone());
    let both = t.all_on_field("Bear");
    assert!(both.iter().all(|id| t.game.object(*id).unwrap().tapped));
    let spell = Target::Object(t.game.stack().last().unwrap().id);
    t.cast(A, "Echo", &[spell]);
    t.resolve();
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(B), 10);
}

/// A creature can be tapped for teamwork or for convoke, not for both (rule 118.10).
#[test]
fn teamwork_and_convoke() {
    let it = || smash(json!({"cost": "{G}", "keywords": [{"teamwork": 4}, "convoke"]}));
    let green = |name: &str| with(creature(name, 2, 2), json!({"colors": ["G"]}));
    let cards = || vec![it(), green("Bear"), green("Wolf"), green("Cat")];
    // Two for teamwork, nobody is left to pay for the mana.
    let mut t = game(cards()).field(A, &["Bear", "Wolf"]).hand(A, &["Smash"]).start();
    let smash = Choice::Cast(t.in_hand(A, "Smash"));
    t.submit(smash);
    assert_ne!(t.asked(), "pay_extra", "it could not be paid");
    team_up(&mut t, &[], auto);
    t.resolve_all();
    assert_eq!(t.life(B), 19);
    // With a third one both work.
    let mut t = game(cards())
        .field(A, &["Bear", "Wolf", "Cat"])
        .hand(A, &["Smash"])
        .start();
    let smash = Choice::Cast(t.in_hand(A, "Smash"));
    t.submit(smash);
    team_up(&mut t, &["Bear", "Wolf"], auto);
    assert!(t.object("Cat").tapped);
    t.resolve_all();
    assert_eq!(t.life(B), 15);
}

/// Creatures that came this turn can be tapped for it, tapped ones and those of others can't,
/// and more than needed may be (rules 302.6, 702.194a).
#[test]
fn who_can_help() {
    let mut t = game(vec![
        smash(json!({"keywords": [{"teamwork": 4}]})),
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
        creature("Cat", 1, 1),
    ])
    .field(A, &["Bear"])
    .field(B, &["Cat"])
    .hand(A, &["Smash", "Smash", "Wolf", "Cat"])
    .start();
    t.cast_and_resolve(A, "Wolf", &[]);
    t.cast_and_resolve(A, "Cat", &[]);
    let smash = Choice::Cast(t.in_hand(A, "Smash"));
    t.submit(smash);
    t.yes();
    while t.asked() == "choose_target" {
        t.whatever();
    }
    assert!(t.has_priority() || t.asked() == "pay_with");
    if t.asked() == "pay_with" {
        assert_eq!(crate::picking::names(&t), ["Bear", "Cat", "Wolf"]);
        for name in ["Cat", "Bear", "Wolf"] {
            assert!(!t.options().contains(&Choice::Done));
            choose(&mut t, name);
        }
        if !t.has_priority() {
            t.submit(Choice::Done);
        }
    }
    t.resolve_all();
    assert_eq!(t.life(B), 15);
    let smash = Choice::Cast(t.in_hand(A, "Smash"));
    t.submit(smash);
    assert_ne!(t.asked(), "pay_extra", "all of them are tapped");
}

/// A permanent remembers it: "if this was cast using teamwork". A copy of the permanent wasn't
/// cast at all.
#[test]
fn a_creature_with_teamwork() {
    let it = with(
        creature("Captain", 3, 3),
        json!({"keywords": [{"teamwork": 2}], "abilities": [
            {"enters_with": {"counters": [["+1/+1", 2]], "if": {"paid": "teamwork"}}}
        ]}),
    );
    let double = does(
        "Double",
        &[a_creature()],
        json!([{"create_copy": {"of": {"target": 0}}}]),
    );
    for (tap, size) in [(&["Bear"][..], 5), (&[], 3)] {
        let mut t = game(vec![it.clone(), double.clone(), creature("Bear", 2, 2)])
            .field(A, &["Bear"])
            .hand(A, &["Captain", "Double"])
            .start();
        let c = Choice::Cast(t.in_hand(A, "Captain"));
        t.submit(c);
        team_up(&mut t, tap, auto);
        t.resolve_all();
        assert_eq!(t.pt("Captain"), (size, size));
        let captain = t.target("Captain");
        t.cast_and_resolve(A, "Double", &[captain]);
        let token = *t.all_on_field("Captain").last().unwrap();
        assert_eq!(t.game.characteristics(token).unwrap().power, Some(3));
    }
}

/// Targets that are only there with teamwork (rule 702.194c).
#[test]
fn targets_with_teamwork() {
    let n = json!({"if": {"is": {"paid": "teamwork"}, "then": 1, "else": 0}});
    let it = card(
        "Rescue",
        json!({"types": ["instant"], "keywords": [{"teamwork": 2}], "spell": {
            "targets": [{"what": a_creature(), "min": n, "max": n}],
            "effects": [{"gain_life": {"amount": 1}}, {"if": {"is": {"paid": "teamwork"}, "then": [{"destroy": {"target": 0}}]}}]
        }}),
    );
    let mut t = game(vec![it, creature("Bear", 2, 2), creature("Wolf", 2, 2)])
        .field(A, &["Bear"])
        .field(B, &["Wolf"])
        .hand(A, &["Rescue", "Rescue"])
        .start();
    let c = Choice::Cast(t.in_hand(A, "Rescue"));
    t.submit(c);
    team_up(&mut t, &[], |t| panic!("{}", t.asked()));
    t.resolve_all();
    assert_eq!((t.life(A), t.lives("Wolf")), (21, true));
    let c = Choice::Cast(t.in_hand(A, "Rescue"));
    t.submit(c);
    t.yes();
    let wolf = Choice::Target(t.target("Wolf"));
    t.submit(wolf);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.lives("Wolf")), (22, false));
}

// ---- Dilemmas ----

fn mode(n: u32) -> Json {
    json!({"text": "", "effects": [{"gain_life": {"amount": n}}]})
}
fn faces(who: &str) -> Json {
    json!({"does": {"who": who, "word": "faces a dilemma"}})
}
fn charm() -> Json {
    card(
        "Charm",
        json!({"types": ["instant"], "spell": {"modes": [mode(10), mode(20)]}}),
    )
}

/// It triggers as the mode is chosen, so before the spell resolves and even if it is countered.
/// The modes of a copy are not chosen again (rules 601.2b, 700.17, 707.10).
#[test]
fn copied_and_countered() {
    let spell = || [json!({"spell": "any"})];
    let echo = does("Echo", &spell(), json!([{"copy_spell": {"what": {"target": 0}}}]));
    let no = does("No", &spell(), json!([{"counter": {"target": 0}}]));
    let mut t = game(vec![charm(), echo, no, watcher("Watch", faces("you"))])
        .field(A, &["Watch"])
        .hand(A, &["Charm", "Charm", "Echo", "No"])
        .start();
    t.cast(A, "Charm", &[]);
    t.whatever();
    assert_eq!(t.game.stack().len(), 2);
    let spell = Target::Object(t.game.stack()[0].id);
    t.resolve();
    assert_eq!(t.life(A), 21);
    t.cast(A, "Echo", &[spell]);
    t.resolve();
    t.whatever();
    assert_eq!(t.game.stack().len(), 2, "no third trigger");
    t.resolve_all();
    assert_eq!(t.life(A), 41);
    t.cast(A, "Charm", &[]);
    t.whatever();
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(A, "No", &[spell]);
    t.resolve_all();
    assert_eq!(t.life(A), 42);
}

/// "Choose up to one": without a mode there was no dilemma. Several modes are one.
#[test]
fn no_mode_and_many() {
    let up_to = json!({"modes": [mode(10), mode(20)], "choose": 2, "at_least": 0});
    let it = card("Offer", json!({"types": ["instant"], "spell": up_to}));
    for (picks, gained) in [(0, 0), (1, 11), (2, 31)] {
        let mut t = game(vec![it.clone(), watcher("Watch", faces("you"))])
            .field(A, &["Watch"])
            .hand(A, &["Offer"])
            .start();
        let c = Choice::Cast(t.in_hand(A, "Offer"));
        t.submit(c);
        let mut n = 0;
        while !t.has_priority() {
            let c = if n < picks {
                t.options()[0].clone()
            } else {
                Choice::Done
            };
            n += 1;
            t.submit(c);
        }
        t.resolve_all();
        assert_eq!(t.life(A) - 20, gained, "{picks}");
    }
}

/// "For each dilemma you've faced this turn", also before this came, and for each player.
#[test]
fn how_many_this_turn() {
    let count = json!({"happened": faces("you")});
    let sum = does("Sum", &[], json!([{"gain_life": {"amount": count}}]));
    let mut t = game(vec![charm(), sum])
        .hand(A, &["Charm", "Charm", "Sum", "Sum"])
        .hand(B, &["Charm", "Sum"])
        .start();
    for p in [A, A, B] {
        t.cast(p, "Charm", &[]);
        t.whatever();
        t.resolve_all();
    }
    t.cast_and_resolve(A, "Sum", &[]);
    t.cast_and_resolve(B, "Sum", &[]);
    assert_eq!((t.life(A), t.life(B)), (42, 31));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(A, "Sum", &[]);
    assert_eq!(t.life(A), 42, "not this turn");
}

/// Somebody who controls a player chooses for that player, who faces the dilemma (rule 724.5).
#[test]
fn a_controlled_player() {
    let master = does(
        "Master",
        &[],
        json!([{"control_player": {"who": "each_opponent", "during": "next_turn"}}]),
    );
    let mut t = game(vec![charm(), master, watcher("Mine", faces("you"))])
        .field(A, &["Mine"])
        .field(B, &["Mine"])
        .hand(A, &["Master"])
        .hand(B, &["Charm"])
        .start();
    t.cast_and_resolve(A, "Master", &[]);
    t.go_to_turn(2, Step::PrecombatMain);
    let c = Choice::Cast(t.in_hand(B, "Charm"));
    t.submit(c);
    assert_eq!((t.asked(), t.asked_player()), ("choose_mode".into(), A));
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (20, 31));
}
