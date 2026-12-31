//! "Cast this spell only ...", "any player may activate this ability" and planeswalkers
//! that are used twice each turn, together with older rules: other ways to cast, copies,
//! costs, timing, bans, limits and thieves (rules 601.3, 602.1, 602.5, 606.3, and rulings).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: impl Into<Json>) -> Json {
    json!({"gain_life": {"amount": n.into()}})
}
fn does(name: &str, effects: Json) -> Json {
    instant(name, &[json!({"permanent": "any"})], effects)
}
/// Takes control for this turn.
fn steal() -> Json {
    does(
        "Steal",
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "end_of_turn"}}]),
    )
}
fn artifact(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["artifact"], "abilities": abilities}))
}
/// An artifact whose ability anybody may activate.
fn open_to_all(name: &str, more: Json) -> Json {
    let mut a = json!({"cost": [{"mana": "{0}"}], "by": "each_player", "do": {"effects": [gain(1)]}});
    a.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    artifact(name, json!([{"activated": a}]))
}
fn can_use(t: &mut Table, p: PlayerId, name: &str) -> bool {
    t.give_priority(p);
    !t.activations(name).is_empty()
}
fn at(id: ObjectId) -> Target {
    Target::Object(id)
}

// ---- Cast this spell only ... ----

/// The limit is about casting (rule 601.3). A spell that was cast in time does what it
/// does whenever it resolves, and copies of it aren't cast.
#[test]
fn afterwards_it_does_not_matter() {
    let rally = with(
        instant("Rally", &[], json!([gain(1)])),
        json!({"cast_if": {"at_least": [{"count": {"type": "creature"}}, 1]}}),
    );
    let cards = vec![
        rally,
        creature("Bear", 2, 2),
        does("Axe", json!([{"destroy": {"target": 0}}])),
        instant(
            "Twin",
            &[json!({"spell": "any"})],
            json!([{"copy_spell": {"what": {"target": 0}, "count": 2}}]),
        ),
    ];
    let mut t = game(cards)
        .field(A, &["Bear"])
        .hand(A, &["Rally", "Rally", "Axe", "Twin"])
        .start();
    let bear = t.target("Bear");
    t.cast(A, "Rally", &[]);
    let rally = at(t.game.stack()[0].id);
    t.cast(A, "Twin", &[rally]);
    t.cast(A, "Axe", &[bear]);
    t.resolve();
    assert!(!t.lives("Bear") && !t.castable("Rally"));
    t.resolve_all();
    assert_eq!(t.life(A), 23);
}

/// Another way to cast it, or an effect that says so, doesn't lift the limit. Neither does
/// "as though it had flash".
#[test]
fn no_way_around_it() {
    let only = json!({"cast_if": "your_turn", "flashback": "{0}", "keywords": [{"madness": "{0}"}]});
    let rally = with(
        card("Rally", json!({"types": ["sorcery"], "spell": {"effects": [gain(1)]}})),
        only,
    );
    let quick = artifact("Quick", json!([{"cast_as_instant": "any"}]));
    let play = instant(
        "Play",
        &[],
        json!([{"cast": {"what": {"cards_in": {"zone": "hand", "who": "you"}}, "spell": {"type": "sorcery"}, "count": 1}}]),
    );
    let drop = instant("Drop", &[], json!([{"discard": {"what": {"type": "sorcery"}}}]));
    let mut s = game(vec![rally, quick, play, drop])
        .field(B, &["Quick"])
        .hand(B, &["Rally", "Rally", "Play", "Drop"]);
    s.seat(B).graveyard = vec!["Rally".into()];
    let mut t = s.start();
    t.to(Step::PrecombatMain);
    t.give_priority(B);
    assert_eq!(t.ways("Rally"), []);
    t.cast(B, "Play", &[]);
    t.resolve();
    assert!(t.has_priority(), "it can't be cast: {}", t.asked());
    t.cast(B, "Drop", &[]);
    t.resolve();
    // Madness puts it into exile. It can't be cast from there now, so it goes on.
    t.whatever();
    assert!(t.in_exile("Rally"));
    t.resolve();
    assert!(t.has_priority(), "it can't be cast: {}", t.asked());
    assert_eq!(t.game.player(B).graveyard.len(), 4);
    // In B's own turn all of it is possible, at any time.
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(B);
    let mut ways: Vec<String> = t.ways("Rally").into_iter().map(|w| w.1).collect();
    ways.sort();
    ways.dedup();
    assert_eq!(ways, ["", "flashback"]);
}

/// A limit in the text of one face is only for that one (rule 715.3b).
#[test]
fn one_face_of_two() {
    let tale = card(
        "Tale",
        json!({"types": ["sorcery"], "cost": "{0}", "cast_if": {"at_least": [{"count": {"type": "creature"}}, 2]},
            "spell": {"effects": [gain(10)]}, "layout": "adventure", "faces": [
            {"name": "Start", "types": ["sorcery"], "subtypes": ["Adventure"], "cost": "{0}", "spell": {"effects": [gain(1)]}}
        ]}),
    );
    let grow = instant("Grow", &[], json!([{"create_token": {"token": "Frog", "count": 2}}]));
    let frog = with(creature("Frog", 1, 1), json!({"token": true}));
    let mut t = game(vec![tale, grow, frog]).hand(A, &["Tale", "Grow"]).start();
    t.to(Step::PrecombatMain);
    let names = |t: &Table| -> Vec<String> {
        let ways = t.game.view(A).casting;
        let mut all: Vec<String> = ways
            .iter()
            .filter(|w| t.game.name(w.object) == "Tale")
            .map(|w| format!("{}{}", w.side, w.by))
            .collect();
        all.sort();
        all
    };
    assert_eq!(names(&t).len(), 1, "{:?}", names(&t));
    t.cast_by(A, "Start", "");
    t.resolve_all();
    assert_eq!((t.life(A), t.in_exile("Tale")), (21, true));
    assert!(names(&t).is_empty());
    t.cast_and_resolve(A, "Grow", &[]);
    assert_eq!(names(&t).len(), 1);
    t.cast_by(A, "Tale", "");
    t.resolve_all();
    assert_eq!(t.life(A), 31);
}

/// "Only if you've cast another spell this turn": one that was countered counts, and one
/// of somebody else doesn't. "Another" is not the spell itself.
#[test]
fn only_after_another_one() {
    let angel = with(
        creature("Angel", 4, 4),
        json!({"keywords": ["flash"], "cast_if": {"at_least": [{"happened": {"casts_spell": {}}}, 1]}}),
    );
    let cards = vec![
        angel,
        instant("Sip", &[], json!([gain(1)])),
        instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}])),
    ];
    let mut t = game(cards).hand(A, &["Angel", "Sip"]).hand(B, &["Sip", "No"]).start();
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(B, "Sip", &[]);
    t.give_priority(A);
    assert!(!t.castable("Angel"));
    t.cast(A, "Sip", &[]);
    assert!(t.castable("Angel"), "it is cast as soon as it is on the stack");
    let sip = at(t.game.stack()[0].id);
    t.cast(B, "No", &[sip]);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    t.cast_and_resolve(A, "Angel", &[]);
    assert!(t.lives("Angel"));
    let mut t2 = t;
    t2.go_to_turn(2, Step::Upkeep);
    assert_eq!(t2.game.player(A).graveyard.len(), 1);
}

// ---- Any player may activate this ability ----

/// Rule 602.1a: whoever activates it pays: from their hand, with their life and creatures.
/// "You", "target opponent" and "you control" are seen from there.
#[test]
fn who_pays_and_who_gets() {
    let dig = json!({"cost": [{"discard": {}}, {"pay_life": 1}, {"sacrifice": {"what": {"type": "creature"}}}], "do": {
        "targets": [{"what": {"player": "opponent"}}, {"what": {"permanent": {"controller": "you"}}}],
        "effects": [{"lose_life": {"who": {"target": 0}, "amount": 5}}, {"put_counters": {"on": {"target": 1}, "kind": "+1/+1"}}, {"draw": {}}]
    }});
    let cards = vec![
        open_to_all("Pit", dig),
        creature("Bear", 2, 2),
        creature("Ox", 2, 4),
        creature("Cat", 1, 1),
    ];
    let s = game(cards).field(A, &["Pit", "Bear"]).field(B, &["Ox", "Cat"]);
    let mut t = s.hand(A, &["Bear", "Bear"]).hand(B, &["Cat"]).start();
    t.to(Step::PrecombatMain);
    t.give_priority(B);
    let c = t.activations("Pit")[0].clone();
    t.submit(c);
    let mut seen = vec![];
    while !t.has_priority() {
        seen.push(t.options().to_vec());
        assert_eq!(t.player_to_act(), B);
        let ox = t.on_field("Ox");
        let pick = [Choice::Target(Target::Player(A)), Choice::Target(at(ox))];
        let cat = t.all_on_field("Cat").first().copied().map(Choice::Object);
        let next = t
            .options()
            .iter()
            .find(|c| pick.contains(c) || Some(*c) == cat.as_ref());
        let next = next.unwrap_or(&t.options()[0]).clone();
        t.submit(next);
    }
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (15, 19));
    assert!(t.in_graveyard(B, "Cat") && !t.lives("Cat"));
    assert_eq!((t.pt("Ox"), t.hand_size(A), t.hand_size(B)), ((3, 5), 2, 1));
}

/// "Any player may activate this ability but only as a sorcery": each of them in their own
/// main phase with an empty stack (rule 602.5d).
#[test]
fn as_a_sorcery() {
    let cards = vec![
        open_to_all("Pit", json!({"sorcery_speed": true})),
        instant("Sip", &[], json!([gain(1)])),
    ];
    let mut t = game(cards)
        .field(A, &["Pit"])
        .hand(A, &["Sip"])
        .hand(B, &["Sip"])
        .start();
    t.to(Step::PrecombatMain);
    assert!(can_use(&mut t, A, "Pit"));
    t.cast(A, "Sip", &[]);
    assert!(!can_use(&mut t, A, "Pit") && !can_use(&mut t, B, "Pit"));
    t.resolve_all();
    assert!(!can_use(&mut t, B, "Pit"));
    t.go_to_turn(2, Step::Upkeep);
    assert!(!can_use(&mut t, B, "Pit"));
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(can_use(&mut t, B, "Pit"));
    assert!(!can_use(&mut t, A, "Pit"));
}

/// Rule 602.5a: a creature that its controller hasn't had since their turn began can't be
/// tapped for its ability by anybody. Rule 602.5b: "only once each turn" is for all
/// players together.
#[test]
fn limits_are_for_everybody() {
    let tap = json!({"cost": ["tap"], "by": "each_player", "do": {"effects": [gain(1)]}});
    let imp = with(
        creature("Imp", 1, 1),
        json!({"keywords": ["flash"], "abilities": [{"activated": tap}]}),
    );
    let once = open_to_all("Pit", json!({"once_per_turn": true}));
    let mut t = game(vec![imp, once]).field(A, &["Pit"]).hand(A, &["Imp"]).start();
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Imp", &[]);
    assert!(!can_use(&mut t, A, "Imp") && !can_use(&mut t, B, "Imp"));
    t.go_to_turn(2, Step::Upkeep);
    assert!(!can_use(&mut t, B, "Imp"), "A's turn has to begin first");
    t.activate(B, "Pit", &[]);
    assert!(!can_use(&mut t, B, "Pit") && !can_use(&mut t, A, "Pit"));
    t.resolve_all();
    assert!(!can_use(&mut t, A, "Pit"));
    t.go_to_turn(3, Step::Upkeep);
    t.activate(B, "Imp", &[]);
    t.resolve_all();
    assert_eq!(t.life(B), 22);
    assert!(can_use(&mut t, A, "Pit"));
}

/// Taxes and bans can be about whose permanent it is, or about who activates it.
#[test]
fn what_others_say_about_it() {
    let tax = |name: &str, change: Json| artifact(name, json!([{"change_cost": change}]));
    let cards = vec![
        open_to_all("Pit", json!({"cost": [{"mana": "{2}"}]})),
        tax(
            "Less",
            json!({"abilities": {"type": "artifact"}, "who": "you", "by": -2}),
        ),
        tax(
            "More",
            json!({"abilities": {"type": "artifact"}, "who": "opponent", "by": 1}),
        ),
        artifact(
            "Ban",
            json!([{"rules_for": {"who": "each_opponent", "rules": [{"cant_activate": {"what": {"type": "artifact"}}}]}}]),
        ),
        does(
            "Numb",
            json!([{"modify": {"what": {"target": 0}, "gives": [{"rule": "cant_activate"}], "until": "end_of_turn"}}]),
        ),
        mana_rock("Rock", "{C}{C}"),
    ];
    let start = |a: &[&str], b: &[&str]| {
        let mut t = game(cards.clone()).field(A, a).field(B, b).hand(A, &["Numb"]).start();
        t.to(Step::PrecombatMain);
        t
    };
    let uses = |t: &mut Table| [A, B].map(|p| can_use(t, p, "Pit"));
    assert_eq!(uses(&mut start(&["Pit"], &[])), [false, false]);
    assert_eq!(uses(&mut start(&["Pit"], &["Rock"])), [false, true]);
    // B's effect is about what B activates.
    assert_eq!(uses(&mut start(&["Pit"], &["Less"])), [false, true]);
    assert_eq!(uses(&mut start(&["Pit", "Less"], &["Less"])), [true, true]);
    assert_eq!(uses(&mut start(&["Pit", "More", "Rock"], &["Rock"])), [true, false]);
    assert_eq!(uses(&mut start(&["Pit", "Ban", "Rock"], &["Rock"])), [true, false]);
    // And this one is about the artifact.
    let mut t = start(&["Pit", "Rock"], &["Rock"]);
    let pit = t.target("Pit");
    t.cast_and_resolve(A, "Numb", &[pit]);
    assert_eq!(uses(&mut t), [false, false]);
}

/// The ability belongs to the player who activated it, whose opponents see it as such. It
/// resolves without the artifact, and only its controller can copy it as "you control".
#[test]
fn whose_ability_it_is() {
    let cards = vec![
        open_to_all(
            "Pit",
            json!({"do": {"effects": [gain(1), {"lose_life": {"who": "each_opponent", "amount": 1}}]}}),
        ),
        artifact(
            "Eye",
            json!([trigger(json!({"activates": {"who": "opponent"}}), json!([gain(100)]))]),
        ),
        instant(
            "Twin",
            &[json!({"ability": {"controller": "you"}})],
            json!([{"copy_spell": {"what": {"target": 0}, "count": 1}}]),
        ),
        does("Axe", json!([{"destroy": {"target": 0}}])),
    ];
    let mut t = game(cards)
        .field(A, &["Pit", "Eye"])
        .field(B, &["Eye"])
        .hand(A, &["Twin", "Axe"])
        .hand(B, &["Twin"])
        .start();
    t.to(Step::PrecombatMain);
    t.activate(B, "Pit", &[]);
    let it = t.game.stack().iter().find(|i| i.controller == B).unwrap().id;
    let pit = t.target("Pit");
    t.cast(A, "Axe", &[pit]);
    t.resolve();
    assert!(!t.lives("Pit"));
    // A controls only the trigger of A's Eye.
    t.give_priority(A);
    let twin = t.in_hand(A, "Twin");
    t.submit(Choice::Cast(twin));
    assert!(!t.options().contains(&Choice::Target(at(it))), "{:?}", t.options());
    t.whatever();
    t.cast(B, "Twin", &[at(it)]);
    t.resolve_all();
    // Eye twice for A, and the ability twice for B.
    assert_eq!((t.life(A), t.life(B)), (218, 22));
}

/// Somebody else's mana ability can pay for a spell and for a tax that is asked for while
/// something resolves (rule 605.3a). The mana is theirs.
#[test]
fn mana_from_elsewhere() {
    let spring = json!({"cost": [{"remove_counters": {"kind": "charge", "count": 1}}], "by": "each_player",
        "do": {"effects": [{"add_mana": {"mana": ["{C}"]}}]}});
    let mut spring = open_to_all("Spring", spring);
    spring["abilities"]
        .as_array_mut()
        .unwrap()
        .push(json!({"enters_with": {"counters": [["charge", 3]]}}));
    let leak = instant(
        "Leak",
        &[json!({"spell": "any"})],
        json!([{"pay": {"who": {"controller_of": {"target": 0}}, "cost": "{2}", "else": [{"counter": {"target": 0}}]}}]),
    );
    let bear = with(creature("Bear", 2, 2), json!({"cost": "{1}", "keywords": ["flash"]}));
    let mut t = game(vec![spring, leak, bear])
        .hand(A, &["Spring", "Leak"])
        .hand(B, &["Bear"])
        .start();
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Spring", &[]);
    t.cast(B, "Bear", &[]);
    assert_eq!(t.object("Spring").counters.get("charge"), Some(&2));
    let bear = at(t.game.stack()[0].id);
    t.cast(A, "Leak", &[bear]);
    t.resolve();
    assert_eq!(t.player_to_act(), B);
    t.yes();
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Bear"));
    assert_eq!(t.object("Spring").counters.get("charge"), None);
}

// ---- Loyalty abilities twice each turn ----

fn ann() -> Json {
    let ability = |loyalty: i32, life: i32| json!({"activated": {"cost": [{"loyalty": loyalty}], "do": {"effects": [gain(life)]}}});
    card(
        "Ann",
        json!({"types": ["planeswalker"], "loyalty": 3, "abilities": [ability(1, 1), ability(-2, 10)]}),
    )
}
/// "You may activate the loyalty abilities of planeswalkers you control twice each turn
/// rather than only once."
fn oath() -> Json {
    let affects = json!({"all": [{"type": "planeswalker"}, {"controller": "you"}]});
    artifact(
        "Oath",
        json!([{"static": {"affects": affects, "gives": [{"rule": "loyalty_twice"}]}}]),
    )
}

/// Twice, not more often, also with two such effects, and only in its controller's main
/// phase with an empty stack. The cost has to be paid each time.
#[test]
fn twice_and_no_more() {
    for oaths in 0..3 {
        let field = [vec!["Ann"], vec!["Oath"; oaths]].concat();
        let mut t = game(vec![ann(), oath()]).field(A, &field).start();
        t.to(Step::PrecombatMain);
        for n in 0..(1 + oaths.min(1)) {
            assert_eq!(t.activations("Ann").len(), 2, "{n}");
            let c = t.activations("Ann")[0].clone();
            t.submit(c);
            assert!(t.activations("Ann").is_empty(), "the stack is not empty");
            t.resolve_all();
        }
        assert!(t.activations("Ann").is_empty());
        assert_eq!(t.life(A), 21 + oaths.min(1) as i32);
        t.go_to_turn(2, Step::PrecombatMain);
        t.give_priority(A);
        assert!(t.activations("Ann").is_empty());
        t.go_to_turn(3, Step::PrecombatMain);
        assert_eq!(t.activations("Ann").len(), 2);
    }
    // Three counters: -2 once, and then only +1.
    let mut t = game(vec![ann(), oath()]).field(A, &["Ann", "Oath"]).start();
    t.to(Step::PrecombatMain);
    let c = t.activations("Ann")[1].clone();
    t.submit(c);
    t.resolve_all();
    assert_eq!((t.life(A), t.activations("Ann").len()), (30, 1));
}

/// The effect counts when the ability is activated: it can come after the first time, and
/// go again. What was used stays used for whoever controls the planeswalker later, and a
/// planeswalker that comes back is a new one (rules 606.3, 400.7).
#[test]
fn used_already() {
    let bring = instant(
        "Bring",
        &[],
        json!([{"put_onto_battlefield": {"what": {"cards_in": {"zone": "hand", "who": "you", "filter": {"type": "artifact"}}}}}]),
    );
    let blink = does(
        "Blink",
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let axe = does("Axe", json!([{"destroy": {"target": 0}}]));
    let cards = vec![ann(), oath(), bring, blink, axe, steal()];
    let once = |t: &mut Table| {
        let c = t.activations("Ann")[0].clone();
        t.submit(c);
        t.resolve_all();
    };
    let s = game(cards.clone())
        .field(A, &["Ann"])
        .hand(A, &["Oath", "Bring", "Blink", "Axe"]);
    let mut t = s.start();
    t.to(Step::PrecombatMain);
    once(&mut t);
    assert!(t.activations("Ann").is_empty());
    t.cast_and_resolve(A, "Bring", &[]);
    assert_eq!(t.activations("Ann").len(), 2);
    let oath = t.target("Oath");
    t.cast_and_resolve(A, "Axe", &[oath]);
    assert!(t.activations("Ann").is_empty());
    let ann = t.target("Ann");
    t.cast_and_resolve(A, "Blink", &[ann]);
    assert_eq!(t.activations("Ann").len(), 2);
    // A used Bea's Ann once, and with Oath once more.
    let mut t = game(cards)
        .field(A, &["Oath"])
        .field(B, &["Ann"])
        .hand(A, &["Steal", "Axe"])
        .start();
    t.to(Step::PrecombatMain);
    let ann = t.target("Ann");
    t.cast_and_resolve(A, "Steal", &[ann]);
    once(&mut t);
    once(&mut t);
    assert!(t.activations("Ann").is_empty());
    t.go_to_turn(2, Step::PrecombatMain);
    once(&mut t);
    assert!(t.activations("Ann").is_empty());
    assert_eq!((t.life(A), t.life(B)), (22, 21));
}
