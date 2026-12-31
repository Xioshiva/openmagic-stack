//! More about cards that are exiled face down and about hideaway, together with
//! older rules: linked abilities, stolen permanents, copies, commanders, players
//! who leave (rules 305.2, 406.3, 406.4, 406.6, 702.75, 800.4a, 903.9a).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn costs(c: Json, cost: &str) -> Json {
    with(c, json!({ "cost": cost }))
}
fn relic(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["artifact"], "abilities": abilities}))
}
fn rule(r: Json) -> Json {
    json!({"rules_for": {"rules": [r]}})
}
fn when_it_enters(effects: Json) -> Json {
    trigger(json!({"enters": "this"}), effects)
}
fn top(n: u32) -> Json {
    json!({"top_cards": {"count": n}})
}
fn face_down(what: Json) -> Json {
    json!({"exile_face_down": {"what": what}})
}
fn look() -> Json {
    rule(json!({"may_look_at": "exiled_with_this"}))
}
fn play() -> Json {
    rule(json!({"may_play": {"from": "exile", "what": "exiled_with_this"}}))
}
/// All cards in exile that match, whoever owns them.
fn exiled(filter: Json) -> Json {
    json!({"cards_in": {"zone": "exile", "who": "each_player", "filter": filter}})
}
fn gain(amount: Json) -> Json {
    json!({"gain_life": {"amount": amount}})
}
fn free(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn aimed(name: &str, what: Json, effects: Json) -> Json {
    instant(name, &[json!({ "permanent": what })], effects)
}
fn helpers() -> Vec<Json> {
    vec![
        creature("Bear", 2, 2),
        creature("Imp", 1, 1),
        card("Hill", json!({"types": ["land"], "abilities": []})),
        aimed("Break", json!("any"), json!([{"destroy": {"target": 0}}])),
        aimed(
            "Steal",
            json!("any"),
            json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
        ),
        aimed(
            "Blink",
            json!("any"),
            json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
        ),
        aimed(
            "Silence",
            json!("any"),
            json!([{"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"], "until": "forever"}}]),
        ),
    ]
}
/// The card really, also if it is face down.
fn printed(t: &Table, id: ObjectId) -> &str {
    &t.game.db().card(t.game.object(id).unwrap().card).name
}
fn hidden(t: &Table) -> Vec<ObjectId> {
    let down = |id: &ObjectId| t.game.object(*id).unwrap().face_down.is_some();
    t.game.exile().iter().copied().filter(down).collect()
}
fn hidden_one(t: &Table, name: &str) -> ObjectId {
    let all = hidden(t);
    *all.iter().find(|id| printed(t, **id) == name).expect(name)
}
fn sees(t: &Table, p: PlayerId, name: &str) -> bool {
    let view = t.game.view(p);
    let seen = view.card(hidden_one(t, name)).expect("the card is there").secret;
    seen.is_some()
}
fn castable(t: &Table, name: &str) -> bool {
    let id = hidden_one(t, name);
    let view = t.game.view(t.player_to_act());
    view.casting.iter().any(|w| w.object == id)
}
fn setup(more: Vec<Json>) -> Setup {
    game([helpers(), more].concat()).library_size(A, 9).library_size(B, 9)
}
/// Exiles the top card of the library face down as it enters.
fn a_box(more: &[Json]) -> Json {
    let first = when_it_enters(json!([face_down(top(1))]));
    relic("Box", json!([&[first], more].concat()))
}

/// Rule 406.3a: a card that was exiled face down has no characteristics, but it is a
/// card in exile.
#[test]
fn it_is_nothing_but_a_card() {
    let ask = |name: &str, filter: Json| free(name, json!([gain(json!({"count_sel": exiled(filter)}))]));
    for (hide, creatures) in [(true, 20), (false, 21)] {
        let away = match hide {
            true => face_down(top(1)),
            false => json!({"exile": top(1)}),
        };
        let mut t = setup(vec![
            free("Away", json!([away])),
            ask("Creatures", json!({"type": "creature"})),
            ask("Bears", json!({"named": "Bear"})),
            ask("Cards", json!("any")),
        ])
        .hand(A, &["Away", "Creatures", "Bears", "Cards"])
        .on_top(A, &["Bear"])
        .start();
        t.cast_and_resolve(A, "Away", &[]);
        t.cast_and_resolve(A, "Creatures", &[]);
        assert_eq!(t.life(A), creatures);
        t.cast_and_resolve(A, "Bears", &[]);
        assert_eq!(t.life(A), 2 * creatures - 20);
        // All instants that were cast went to the graveyard.
        t.cast_and_resolve(A, "Cards", &[]);
        assert_eq!(t.life(A), 2 * creatures - 20 + 1);
    }
}

/// Its abilities don't work there either: a card that comes back from exile by itself
/// stays there.
#[test]
fn its_abilities_do_not_work() {
    let ghost = with(
        creature("Ghost", 1, 1),
        json!({"abilities": [{"triggered": {
            "when": {"step_begins": {"step": "upkeep", "whose": "any"}},
            "from": "exile",
            "do": {"effects": [{"put_onto_battlefield": {"what": "this"}}]}}}]}),
    );
    for (hide, back) in [(true, false), (false, true)] {
        let away = match hide {
            true => face_down(top(1)),
            false => json!({"exile": top(1)}),
        };
        let mut t = setup(vec![ghost.clone(), free("Away", json!([away]))])
            .hand(A, &["Away"])
            .on_top(A, &["Ghost"])
            .start();
        t.cast_and_resolve(A, "Away", &[]);
        t.go_to_turn(2, Step::PrecombatMain);
        assert_eq!(t.lives("Ghost"), back);
    }
}

/// Rule 406.3b: "you may cast creature spells from among them" asks what the spell
/// would be, for a player who may look at the card.
#[test]
fn only_creatures_from_among_them() {
    let creatures = json!({"all": [{"type": "creature"}, "exiled_with_this"]});
    let chest = a_box(&[look(), rule(json!({"may_play": {"from": "exile", "what": creatures}}))]);
    for (card, works) in [("Bear", true), ("Song", false)] {
        let mut t = setup(vec![chest.clone(), free("Song", json!([gain(json!(1))]))])
            .hand(A, &["Box"])
            .on_top(A, &[card])
            .start();
        t.cast_and_resolve(A, "Box", &[]);
        t.give_priority(A);
        assert_eq!(castable(&t, card), works, "{card}");
    }
}

/// Rules 400.7, 406.6: after it left and came back it is a new object. The first card
/// can still be looked at, but not played.
#[test]
fn a_new_object_has_new_cards() {
    let mut t = setup(vec![a_box(&[look(), play()])])
        .hand(A, &["Box", "Blink"])
        .on_top(A, &["Bear", "Imp"])
        .start();
    t.cast_and_resolve(A, "Box", &[]);
    let it = t.target("Box");
    t.cast_and_resolve(A, "Blink", &[it]);
    t.resolve_all();
    t.give_priority(A);
    assert!(sees(&t, A, "Bear") && sees(&t, A, "Imp"));
    assert!(castable(&t, "Imp") && !castable(&t, "Bear"));
}

/// The thief of the permanent plays the card of its owner, and later the owner gets
/// the card back in the graveyard.
#[test]
fn a_thief_plays_it() {
    let mut t = setup(vec![a_box(&[look(), play()])])
        .hand(A, &["Box"])
        .hand(B, &["Steal", "Break"])
        .on_top(A, &["Bear"])
        .start();
    t.cast_and_resolve(A, "Box", &[]);
    let it = t.target("Box");
    t.cast_and_resolve(B, "Steal", &[it]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(B);
    assert!(castable(&t, "Bear"));
    t.cast_by(B, "Bear", "");
    t.resolve_all();
    assert_eq!(t.now("Bear").controller, B);
    let bear = t.target("Bear");
    t.cast_and_resolve(B, "Break", &[bear]);
    assert!(t.in_graveyard(A, "Bear"));
}

/// What other players see gives nothing away.
#[test]
fn nothing_shows_what_it_is() {
    let mut t = setup(vec![a_box(&[look(), play()]), costs(creature("Ogre", 3, 3), "{4}")])
        .hand(A, &["Box"])
        .on_top(A, &["Ogre"])
        .start();
    t.cast_and_resolve(A, "Box", &[]);
    let id = hidden_one(&t, "Ogre");
    let view = t.game.view(B);
    let shown = view.card(id).unwrap();
    assert!(shown.now.name.is_empty() && shown.now.types.is_empty() && shown.now.power.is_none());
    assert!(shown.mana_cost.is_none() && shown.secret.is_none());
    assert_ne!(shown.card, t.game.object(id).unwrap().card);
    let all = serde_json::to_string(&view).unwrap();
    assert!(!all.contains("Ogre") && !all.contains("{4}"));
    // Its controller does see it.
    let all = serde_json::to_string(&t.game.view(A)).unwrap();
    assert!(all.contains("{4}"));
}

/// Rule 406.4: nobody can look at them, so one of them is chosen at random, and
/// nobody learns what the others are.
#[test]
#[ignore = "engine: the player sees them all and picks one"]
fn one_of_them_at_random() {
    let give = json!({"activated": {"cost": ["tap"], "do": {"effects": [
        {"pick": {"from": exiled(json!("exiled_with_this"))}},
        {"return_to_hand": "last"},
    ]}}});
    let chest = relic("Chest", json!([when_it_enters(json!([face_down(top(3))])), give]));
    let mut t = setup(vec![chest])
        .hand(A, &["Chest"])
        .on_top(A, &["Bear", "Imp", "Hill"])
        .start();
    t.cast_and_resolve(A, "Chest", &[]);
    assert_eq!(hidden(&t).len(), 3);
    t.give_priority(A);
    t.activate(A, "Chest", &[]);
    t.resolve();
    let ids = hidden(&t);
    let view = t.game.view(A);
    let learned = ids.iter().filter(|id| {
        let seen = view.card(**id);
        seen.is_some_and(|c| c.secret.is_some()) || view.looking_at.iter().any(|c| c.id == **id)
    });
    assert_eq!(learned.count(), 0);
}

/// A leaving player takes their own cards along. Cards of others stay where they are,
/// and nobody may look at them (ruling for Gonti, Lord of Luxury).
#[test]
fn a_player_leaves() {
    let theirs = json!({"top_cards": {"who": {"target": 0}, "count": 1}});
    let grab = instant(
        "Grab",
        &[json!({"player": "any"})],
        json!([{"exile_face_down": {"what": theirs, "seen_by": "you"}}]),
    );
    let mut t = setup(vec![grab])
        .players(3)
        .library_size(C, 9)
        .hand(A, &["Grab", "Grab"])
        .on_top(A, &["Bear"])
        .on_top(B, &["Imp"])
        .start();
    t.cast_and_resolve(A, "Grab", &[Target::Player(A)]);
    t.cast_and_resolve(A, "Grab", &[Target::Player(B)]);
    assert!(sees(&t, A, "Imp") && !sees(&t, B, "Imp"));
    t.leave(A);
    assert_eq!(hidden(&t).len(), 1);
    assert!(!sees(&t, B, "Imp") && !sees(&t, C, "Imp"));
}

/// Rule 903.9a: a commander that was exiled face down can go to the command zone.
#[test]
fn a_commander() {
    let mut t = setup(vec![
        with(creature("Queen", 3, 3), json!({"supertypes": ["legendary"]})),
        aimed("Home", json!("any"), json!([{"return_to_hand": {"target": 0}}])),
        free(
            "Bury",
            json!([face_down(json!({"cards_in": {"zone": "hand", "who": "you"}}))]),
        ),
    ])
    .commanders(A, &["Queen"])
    .hand(A, &["Home", "Bury"])
    .start();
    t.cast_commander(A, "Queen");
    t.resolve_all();
    let queen = t.target("Queen");
    t.cast(A, "Home", &[queen]);
    t.resolve();
    t.no();
    assert!(t.holds(A, "Queen"));
    t.cast(A, "Bury", &[]);
    t.resolve();
    t.yes();
    assert!(t.in_command(A, "Queen").is_some());
}

/// A permanent that is exiled face down leaves the battlefield like any other, and a
/// token is gone.
#[test]
fn permanents_that_are_exiled_face_down() {
    let imp = with(creature("Token", 1, 1), json!({"token": true}));
    let mut t = setup(vec![
        imp,
        free("Make", json!([{"create_token": {"token": "Token"}}])),
        aimed("Vanish", json!("any"), json!([face_down(json!({"target": 0}))])),
        watcher("Eye", json!({"leaves": {"type": "creature"}})),
    ])
    .field(A, &["Bear", "Eye"])
    .hand(A, &["Make", "Vanish", "Vanish"])
    .start();
    t.cast_and_resolve(A, "Make", &[]);
    for (name, left, life) in [("Bear", 1, 21), ("Token", 1, 22)] {
        let it = t.target(name);
        t.cast_and_resolve(A, "Vanish", &[it]);
        t.resolve_all();
        assert_eq!((hidden(&t).len(), t.life(A)), (left, life), "{name}");
    }
}

// ---- Hideaway ----

fn den(more: Json) -> Json {
    with(
        relic(
            "Den",
            json!([{"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [
                {"cast": {"what": exiled(json!("exiled_with_this")), "play": true}}
            ]}}}]),
        ),
        with(json!({"keywords": [{"hideaway": 2}]}), more),
    )
}
fn choose(t: &mut Table, name: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).expect(name).clone();
    t.submit(c);
}
/// Casts it and hides this card, one of the top two.
fn hide(t: &mut Table, p: PlayerId, name: &str) {
    t.cast(p, "Den", &[]);
    t.resolve();
    t.resolve();
    choose(t, name);
    t.whatever();
}
/// Asks to play the hidden card. Answers yes if that is possible.
fn open(t: &mut Table, p: PlayerId) {
    t.give_priority(p);
    t.activate(p, "Den", &[]);
    t.resolve();
    if t.asked() != "priority" {
        t.submit(t.options()[0].clone());
        t.whatever();
    }
    t.resolve_all();
}

/// Rule 305.2b: a land can be played this way only if a land could be played.
#[test]
fn a_hidden_land() {
    let start = || {
        setup(vec![den(json!({}))])
            .hand(A, &["Den", "Hill"])
            .on_top(A, &["Hill", "Bear"])
            .start()
    };
    // On the turn of another player.
    let mut t = start();
    hide(&mut t, A, "Hill");
    t.go_to_turn(2, Step::PrecombatMain);
    open(&mut t, A);
    assert_eq!((t.all_on_field("Hill").len(), hidden(&t).len()), (0, 1));
    // After another land.
    t.go_to_turn(3, Step::PrecombatMain);
    let hill = t.in_hand(A, "Hill");
    t.submit(Choice::PlayLand(hill));
    open(&mut t, A);
    assert_eq!((t.all_on_field("Hill").len(), hidden(&t).len()), (1, 1));
    // It is the land for the turn.
    let mut t = start();
    hide(&mut t, A, "Hill");
    open(&mut t, A);
    assert_eq!((t.all_on_field("Hill").len(), hidden(&t).len()), (1, 0));
    t.give_priority(A);
    let hill = t.in_hand(A, "Hill");
    assert!(!t.options().contains(&Choice::PlayLand(hill)));
}

/// A creature can be cast in the turn of another player. X is 0 (rule 107.3b), and an
/// additional cost can be paid.
#[test]
fn a_hidden_spell() {
    let hydra = with(
        costs(creature("Hydra", 1, 1), "{X}{G}"),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", "x"]]}}]}),
    );
    let mut t = setup(vec![den(json!({})), hydra, mana_rock("Rock", "{C}")])
        .hand(A, &["Den"])
        .field(A, &["Rock", "Rock", "Rock"])
        .on_top(A, &["Hydra", "Bear"])
        .start();
    hide(&mut t, A, "Hydra");
    t.go_to_turn(2, Step::Upkeep);
    open(&mut t, A);
    assert_eq!(t.pt("Hydra"), (1, 1));
}

/// "If you control no more than" is not there: with fewer cards in the library one of
/// them is hidden all the same, and with none nothing is.
#[test]
fn a_small_library() {
    for n in [0, 1] {
        let mut t = setup(vec![den(json!({}))]).hand(A, &["Den"]).library_size(A, n).start();
        t.cast(A, "Den", &[]);
        t.resolve();
        t.resolve();
        t.whatever();
        t.resolve_all();
        assert_eq!((hidden(&t).len(), t.game.player(A).library.len()), (n, 0));
    }
}

/// Rule 607.2: each of them plays its own card.
#[test]
fn two_of_them() {
    let mut t = setup(vec![den(json!({}))])
        .hand(A, &["Den"])
        .hand(B, &["Den"])
        .on_top(A, &["Bear", "Bear"])
        .on_top(B, &["Imp", "Imp"])
        .start();
    hide(&mut t, A, "Bear");
    t.go_to_turn(2, Step::PrecombatMain);
    hide(&mut t, B, "Imp");
    let theirs = *t
        .all_on_field("Den")
        .iter()
        .find(|id| t.game.object(**id).unwrap().owner == B)
        .unwrap();
    t.give_priority(B);
    let c = t.activations_of(theirs)[0].clone();
    t.submit(c);
    t.resolve();
    t.submit(t.options()[0].clone());
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Imp") && !t.lives("Bear"));
    assert!(sees(&t, A, "Bear") && !sees(&t, B, "Bear"));
}

/// A token that is a copy hides a card of its own, and does not know the other one.
#[test]
fn a_copy_of_it() {
    let copy = aimed("Copy", json!("any"), json!([{"create_copy": {"of": {"target": 0}}}]));
    let mut t = setup(vec![den(json!({})), copy])
        .hand(A, &["Den", "Copy"])
        .on_top(A, &["Bear", "Imp", "Hill", "Hill"])
        .start();
    hide(&mut t, A, "Bear");
    let it = t.target("Den");
    t.cast(A, "Copy", &[it]);
    t.resolve();
    t.resolve();
    t.whatever();
    assert_eq!(hidden(&t).len(), 2);
    let token = *t
        .all_on_field("Den")
        .iter()
        .find(|id| t.game.object(**id).unwrap().token)
        .unwrap();
    t.give_priority(A);
    let c = t.activations_of(token)[0].clone();
    t.submit(c);
    t.resolve();
    if t.asked() != "priority" {
        t.submit(t.options()[0].clone());
        t.whatever();
    }
    t.resolve_all();
    assert!(!t.lives("Bear") && t.lives("Hill"));
}

/// Rule 702.75a: whoever controls the permanent may look, may go on after that, and
/// plays the card for free.
#[test]
fn it_is_stolen() {
    let mut t = setup(vec![den(json!({}))])
        .hand(A, &["Den", "Steal"])
        .hand(B, &["Steal"])
        .on_top(A, &["Bear", "Imp"])
        .start();
    hide(&mut t, A, "Bear");
    assert!(!sees(&t, B, "Bear"));
    let it = t.target("Den");
    t.cast_and_resolve(B, "Steal", &[it]);
    assert!(sees(&t, A, "Bear") && sees(&t, B, "Bear"));
    t.cast_and_resolve(A, "Steal", &[it]);
    assert!(sees(&t, B, "Bear"));
    open(&mut t, A);
    assert!(t.lives("Bear"));
}

/// Rule 702.75a: it is the exiled card that says who may look at it, so it does not
/// matter whether the permanent still has its abilities.
#[test]
#[ignore = "engine: only the abilities of the permanent let a player look"]
fn it_has_lost_its_abilities() {
    let mut t = setup(vec![den(json!({}))])
        .hand(A, &["Den", "Silence"])
        .hand(B, &["Steal"])
        .on_top(A, &["Bear", "Imp"])
        .start();
    hide(&mut t, A, "Bear");
    let it = t.target("Den");
    t.cast_and_resolve(A, "Silence", &[it]);
    t.cast_and_resolve(B, "Steal", &[it]);
    assert!(sees(&t, B, "Bear"));
}

/// The permanent is gone before the ability resolves. The card is hidden for good, and
/// "return the exiled card" found none (ruling for Watcher for Tomorrow).
#[test]
fn it_is_gone_too_soon() {
    let back = trigger(
        json!({"leaves": "this"}),
        json!([{"return_to_hand": exiled(json!("exiled_with_this"))}]),
    );
    let den = with(relic("Den", json!([back])), json!({"keywords": [{"hideaway": 2}]}));
    let start = || {
        setup(vec![den.clone()])
            .hand(A, &["Den"])
            .hand(B, &["Break"])
            .on_top(A, &["Bear", "Imp"])
            .start()
    };
    let mut t = start();
    hide(&mut t, A, "Bear");
    let it = t.target("Den");
    t.cast_and_resolve(B, "Break", &[it]);
    t.resolve_all();
    assert!(t.holds(A, "Bear"));

    let mut t = start();
    t.cast(A, "Den", &[]);
    t.resolve();
    let it = t.target("Den");
    t.cast(B, "Break", &[it]);
    t.until(|t| t.asked() != "priority");
    choose(&mut t, "Bear");
    t.whatever();
    t.resolve_all();
    assert!(!t.holds(A, "Bear"));
    assert!(sees(&t, A, "Bear") && !sees(&t, B, "Bear"));
}
