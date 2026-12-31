//! Cards that are exiled face down, who may look at them and who may play them
//! (rule 406.3), and hideaway (rule 702.75).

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
fn top_face_down() -> Json {
    json!({"exile_face_down": {"what": {"top_cards": {}}}})
}
fn look() -> Json {
    rule(json!({"may_look_at": "exiled_with_this"}))
}
fn play() -> Json {
    rule(json!({"may_play": {"from": "exile", "what": "exiled_with_this"}}))
}
/// The only face-down card in exile.
fn hidden(t: &Table) -> ObjectId {
    let all = t.game.exile();
    let down: Vec<_> = all
        .iter()
        .filter(|id| t.game.object(**id).unwrap().face_down.is_some())
        .collect();
    assert_eq!(down.len(), 1, "face-down cards in exile");
    *down[0]
}
fn sees(t: &Table, p: PlayerId) -> bool {
    let view = t.game.view(p);
    let seen = view.card(hidden(t)).expect("the card is there").secret;
    seen.is_some()
}
fn castable(t: &Table) -> bool {
    let view = t.game.view(t.player_to_act());
    view.casting.iter().any(|w| w.object == hidden(t))
}
fn box_with(more: &[Json]) -> Setup {
    let mut abilities = vec![when_it_enters(json!([top_face_down()]))];
    abilities.extend(more.iter().cloned());
    let cards = vec![relic("Box", json!(abilities)), costs(creature("Bear", 2, 2), "{0}")];
    let gone = instant(
        "Break",
        &[json!({"permanent": "any"})],
        json!([{"destroy": {"target": 0}}]),
    );
    let steal = instant(
        "Steal",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    game([cards, vec![gone, steal]].concat())
        .hand(A, &["Box"])
        .hand(B, &["Break", "Steal"])
        .library_size(A, 9)
        .on_top(A, &["Bear"])
}

/// Nobody may look at it, not even its owner, and nobody can play what they can't see.
#[test]
fn nobody_may_look() {
    let mut t = box_with(&[play()]).start();
    t.cast_and_resolve(A, "Box", &[]);
    assert!(!sees(&t, A) && !sees(&t, B));
    t.give_priority(A);
    assert!(!castable(&t));
}

/// Who was allowed to look once may go on when the rule is gone.
#[test]
fn looking_goes_on() {
    let mut t = box_with(&[look(), play()]).start();
    t.cast_and_resolve(A, "Box", &[]);
    assert!(sees(&t, A) && !sees(&t, B));
    t.give_priority(A);
    assert!(castable(&t));
    let it = t.target("Box");
    t.cast_and_resolve(B, "Steal", &[it]);
    assert!(sees(&t, A) && sees(&t, B));
    let it = t.target("Box");
    t.cast_and_resolve(B, "Break", &[it]);
    assert!(sees(&t, A) && sees(&t, B));
    t.give_priority(A);
    assert!(!castable(&t));
}

/// Rule 406.3a: it is turned up as it is played, and the permanent is face up.
#[test]
fn playing_it() {
    let mut t = box_with(&[look(), play()]).start();
    t.cast_and_resolve(A, "Box", &[]);
    t.give_priority(A);
    t.cast_by(A, "Bear", "");
    let view = t.game.view(B);
    assert_eq!(view.stack.len(), 1);
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (2, 2));
    assert!(t.object("Bear").face_down.is_none());
}

/// A card in exile that is turned up can be seen by everyone, and is what it is.
#[test]
fn turned_up_in_exile() {
    let kept = json!({"cards_in": {"zone": "exile", "who": "each_player", "filter": "exiled_with_this"}});
    let is_creature = json!({"matches": ["last", {"type": "creature"}]});
    let dies = trigger(
        json!({"dies": "this"}),
        json!([
            {"turn_face_up": kept.clone()},
            {"reveal": kept},
            {"if": {"is": is_creature, "then": [{"put_onto_battlefield": {"what": "last"}}]}},
        ]),
    );
    for name in ["Bear", "Break"] {
        let mut t = box_with(std::slice::from_ref(&dies)).on_top(A, &[name]).start();
        t.cast_and_resolve(A, "Box", &[]);
        let id = hidden(&t);
        let it = t.target("Box");
        t.cast_and_resolve(B, "Break", &[it]);
        match name {
            "Bear" => assert!(t.lives("Bear")),
            _ => {
                assert!(t.game.object(id).unwrap().face_down.is_none());
                assert_eq!(t.game.name(id), "Break");
            }
        }
    }
}

/// Rule 406.3: a player who looks at it by an effect may look again.
#[test]
fn an_effect_that_looks() {
    let kept = json!({"cards_in": {"zone": "exile", "who": "each_player", "filter": "exiled_with_this"}});
    let peek = json!({"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [{"look_at": kept}]}}});
    let mut t = box_with(&[peek]).start();
    t.cast_and_resolve(A, "Box", &[]);
    assert!(!sees(&t, A));
    t.activate(A, "Box", &[]);
    t.resolve();
    t.whatever();
    t.go_to_turn(2, Step::Upkeep);
    assert!(sees(&t, A) && !sees(&t, B));
}

/// "You may look at face-down creatures you don't control": only while it is there.
#[test]
fn a_lens() {
    let lens = relic(
        "Lens",
        json!([rule(
            json!({"may_look_at": {"all": ["face_down", {"type": "creature"}, {"controller": "opponent"}]}})
        )]),
    );
    let moth = with(
        creature("Moth", 4, 4),
        json!({"cost": "{7}", "keywords": [{"morph": "{1}"}]}),
    );
    let gone = instant(
        "Break",
        &[json!({"permanent": "any"})],
        json!([{"destroy": {"target": 0}}]),
    );
    let mut t = game(vec![lens, moth, gone, mana_rock("Rock", "{C}")])
        .field(A, &["Rock", "Rock", "Rock"])
        .hand(A, &["Moth", "Break"])
        .hand(B, &["Lens"])
        .field(B, &["Lens"])
        .start();
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_by(A, "Moth", "morph");
    t.whatever();
    t.resolve_all();
    let down = |id: &&ObjectId| t.game.object(**id).unwrap().face_down.is_some();
    let id = *t.game.battlefield().iter().find(down).unwrap();
    let seen = |t: &Table| t.game.view(B).card(id).unwrap().secret.is_some();
    assert!(seen(&t));
    let it = t.target("Lens");
    t.cast_and_resolve(A, "Break", &[it]);
    assert!(!seen(&t));
}

/// Rule 702.75a.
#[test]
fn hideaway() {
    let den = relic(
        "Den",
        json!([{"activated": {"cost": ["tap"], "do": {"effects": [
            {"cast": {"what": {"cards_in": {"zone": "exile", "who": "each_player", "filter": "exiled_with_this"}}, "play": true}}
        ]}}}]),
    );
    let den = with(den, json!({"keywords": [{"hideaway": 3}]}));
    let hill = card("Hill", json!({"types": ["land"], "abilities": []}));
    let cards = vec![den, hill, costs(creature("Bear", 2, 2), "{9}"), creature("Imp", 1, 1)];
    for name in ["Bear", "Hill"] {
        let mut t = game(cards.clone())
            .hand(A, &["Den"])
            .library_size(A, 9)
            .on_top(A, &["Imp", name, "Imp", "Imp"])
            .start();
        t.cast(A, "Den", &[]);
        t.resolve();
        t.resolve();
        let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
        let it = t.options().iter().find(is).unwrap().clone();
        assert_eq!(t.options().len(), 3);
        t.submit(it);
        assert!(sees(&t, A) && !sees(&t, B));
        let library = &t.game.player(A).library;
        assert_eq!(library.len(), 9 + 4 - 1);
        assert_eq!(t.game.name(*library.last().unwrap()), "Imp");
        t.go_to_turn(3, Step::PrecombatMain);
        t.activate(A, "Den", &[]);
        t.resolve();
        t.submit(t.options()[0].clone());
        t.whatever();
        t.resolve_all();
        assert!(t.lives(name));
    }
}
