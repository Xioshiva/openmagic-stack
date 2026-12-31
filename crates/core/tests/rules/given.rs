//! Keywords and abilities that effects give to cards in the hand and the
//! graveyard and to spells (rules 113.6, 400.7a, 611.2, 611.3).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// An enchantment that gives something in another zone.
fn lord(name: &str, zones: &[&str], affects: Json, gives: Json) -> Json {
    let a = json!([{"static": {"in": zones, "affects": affects, "gives": gives}}]);
    card(name, json!({"types": ["enchantment"], "abilities": a}))
}
fn yours(filter: Json) -> Json {
    json!({"all": [filter, {"controller": "you"}]})
}
fn an_instant() -> Json {
    json!({"type": "instant"})
}
fn song(name: &str, cost: &str) -> Json {
    with(
        instant(name, &[], json!([{"gain_life": {"amount": 1}}])),
        json!({"cost": cost}),
    )
}
/// "Target instant card in your graveyard gains flashback until end of turn.
/// The flashback cost is equal to its mana cost."
fn memory() -> Json {
    let there = json!({"card_in": {"zone": "graveyard", "filter": yours(an_instant())}});
    let gives = json!([{"add_keyword": {"flashback": [{"its_mana": {}}]}}]);
    instant(
        "Memory",
        &[there],
        json!([{"modify": {"what": {"target": 0}, "gives": gives}}]),
    )
}
fn in_grave(t: &Table, p: PlayerId, name: &str) -> Target {
    let grave = &t.game.player(p).graveyard;
    Target::Object(*grave.iter().find(|id| t.game.name(**id) == name).unwrap())
}
fn price(t: &Table, name: &str, by: &str) -> Option<String> {
    let view = t.game.view(t.player_to_act());
    let is = |w: &&CastOption| t.game.name(w.object) == name && w.by == by;
    view.casting.iter().find(is).map(|w| w.price.clone())
}

/// The card can be cast from the graveyard this turn and is exiled then.
#[test]
fn flashback_for_its_mana_cost() {
    let mut t = game(vec![memory(), song("Song", "{2}"), mana_rock("Rock", "{C}")])
        .field(A, &["Rock", "Rock", "Rock", "Rock"])
        .hand(A, &["Memory", "Song", "Song"])
        .start();
    t.cast_and_resolve(A, "Song", &[]);
    t.give_priority(A);
    assert_eq!(t.ways("Song").len(), 1);
    let it = in_grave(&t, A, "Song");
    t.cast_and_resolve(A, "Memory", &[it]);
    t.give_priority(A);
    assert_eq!(price(&t, "Song", "flashback").as_deref(), Some("{2}"));
    t.cast_by(A, "Song", "flashback");
    t.resolve_all();
    assert!(t.in_exile("Song"));
    assert_eq!(t.life(A), 22);
}

#[test]
fn it_ends_with_the_turn() {
    let mut t = game(vec![memory(), song("Song", "{0}")])
        .hand(A, &["Memory", "Song"])
        .start();
    t.cast_and_resolve(A, "Song", &[]);
    let it = in_grave(&t, A, "Song");
    t.cast_and_resolve(A, "Memory", &[it]);
    t.give_priority(A);
    assert!(t.castable("Song"));
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert!(!t.castable("Song"));
}

/// Rule 709.4a: each half of a split card has its own mana cost on the stack.
#[test]
fn flashback_for_a_split_card() {
    let two = json!({"name": "Two", "layout": "split", "faces": [song("Left", "{1}"), song("Right", "{3}")]});
    let mut t = game(vec![memory(), two, mana_rock("Rock", "{C}")])
        .field(A, &["Rock", "Rock", "Rock", "Rock"])
        .hand(A, &["Memory", "Two"])
        .start();
    t.cast_by(A, "Left", "");
    t.resolve_all();
    let grave = &t.game.player(A).graveyard;
    let it = Target::Object(grave[0]);
    t.cast_and_resolve(A, "Memory", &[it]);
    t.give_priority(A);
    t.cast_by(A, "Right", "flashback");
    t.resolve_all();
    assert_eq!((t.life(A), t.game.player(A).graveyard.len()), (22, 1));
}

/// Rule 118.6: without a mana cost there is nothing that could be paid.
#[test]
fn no_mana_cost_no_flashback() {
    let odd = instant("Odd", &[], json!([{"gain_life": {"amount": 1}}]));
    let mill = instant("Mill", &[], json!([{"mill": {"count": 1}}]));
    let odd = with(odd, json!({"colors": ["G"]}));
    let odd = {
        let mut o = odd;
        o.as_object_mut().unwrap().remove("cost");
        o
    };
    let mut t = game(vec![memory(), odd, mill])
        .on_top(A, &["Odd"])
        .hand(A, &["Memory", "Mill"])
        .start();
    t.cast_and_resolve(A, "Mill", &[]);
    let it = in_grave(&t, A, "Odd");
    t.cast_and_resolve(A, "Memory", &[it]);
    t.give_priority(A);
    assert!(!t.castable("Odd"));
}

/// "Each instant card in your graveyard has flashback {1}", as long as the
/// enchantment is there and only for its controller.
#[test]
fn a_permanent_that_gives_flashback() {
    let old = lord(
        "Old",
        &["graveyard"],
        yours(an_instant()),
        json!([{"add_keyword": {"flashback": "{1}"}}]),
    );
    let kill = instant(
        "Kill",
        &[json!({"permanent": {"type": "enchantment"}})],
        json!([{"destroy": {"target": 0}}]),
    );
    let mut t = game(vec![old, song("Song", "{0}"), kill, mana_rock("Rock", "{C}")])
        .field(A, &["Old", "Rock"])
        .field(B, &["Rock"])
        .hand(A, &["Song", "Song"])
        .hand(B, &["Song", "Kill"])
        .start();
    t.cast_and_resolve(B, "Song", &[]);
    t.cast(A, "Song", &[]);
    t.give_priority(B);
    assert_eq!(t.ways("Song"), []);
    t.resolve_all();
    t.give_priority(A);
    assert_eq!(price(&t, "Song", "flashback").as_deref(), Some("{1}"));
    let it = t.target("Old");
    t.cast_and_resolve(B, "Kill", &[it]);
    t.give_priority(A);
    assert_eq!(price(&t, "Song", "flashback"), None);
}

/// "Cards in graveyards lose all abilities."
#[test]
fn cards_that_lose_flashback() {
    let jailer = lord("Jailer", &["graveyard"], json!("any"), json!(["lose_all_abilities"]));
    let old = with(song("Song", "{0}"), json!({"flashback": "{0}"}));
    for (field, can) in [(vec![], true), (vec!["Jailer"], false)] {
        let mut t = game(vec![jailer.clone(), old.clone()])
            .field(B, &field)
            .hand(A, &["Song"])
            .start();
        t.cast_and_resolve(A, "Song", &[]);
        t.give_priority(A);
        assert_eq!(t.castable("Song"), can);
    }
}

/// "Each creature card in your graveyard has unearth {1}": an activated ability
/// that works in the graveyard.
#[test]
fn an_ability_in_the_graveyard() {
    let king = lord(
        "King",
        &["graveyard"],
        yours(json!({"type": "creature"})),
        json!([{"add_keyword": {"unearth": "{1}"}}]),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![king, kill, creature("Bear", 2, 2), mana_rock("Rock", "{C}")])
        .field(A, &["King", "Bear", "Rock"])
        .hand(A, &["Kill"])
        .start();
    let it = t.target("Bear");
    t.cast_and_resolve(A, "Kill", &[it]);
    t.give_priority(A);
    let Target::Object(id) = in_grave(&t, A, "Bear") else {
        unreachable!()
    };
    let all = t.activations_of(id);
    assert_eq!(all.len(), 1);
    t.submit(all[0].clone());
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Bear") && t.now("Bear").has(&Keyword::Haste));
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.in_exile("Bear"));
}

/// "Each instant card in your hand has cycling {1}."
#[test]
fn an_ability_in_the_hand() {
    let ring = lord(
        "Ring",
        &["hand"],
        yours(an_instant()),
        json!([{"add_keyword": {"cycling": "{1}"}}]),
    );
    let start = |field: &[&str]| {
        game(vec![ring.clone(), song("Song", "{9}"), mana_rock("Rock", "{C}")])
            .field(A, field)
            .hand(A, &["Song"])
            .start()
    };
    let hand = |t: &Table| t.game.player(A).hand[0];
    let t = start(&["Rock"]);
    assert!(t.activations_of(hand(&t)).is_empty());
    let mut t = start(&["Rock", "Ring"]);
    let all = t.activations_of(hand(&t));
    t.submit(all[0].clone());
    t.whatever();
    t.resolve_all();
    assert!(t.in_graveyard(A, "Song"));
    assert_eq!(t.hand_size(A), 1);
}

/// "Spells you cast from your hand have cascade": not those from elsewhere, and
/// not those of others.
#[test]
fn cascade_for_spells_from_the_hand() {
    let storm = lord(
        "Storm",
        &["stack"],
        json!({"all": [{"controller": "you"}, {"cast_from": ["hand"]}, an_instant()]}),
        json!([{"add_keyword": "cascade"}]),
    );
    let big = with(song("Big", "{3}"), json!({"flashback": "{3}"}));
    let start = || {
        game(vec![
            storm.clone(),
            big.clone(),
            song("Small", "{1}"),
            mana_rock("Rock", "{C}{C}{C}"),
        ])
        .field(A, &["Storm", "Rock", "Rock"])
        .field(B, &["Rock"])
        .hand(A, &["Big"])
        .hand(B, &["Big"])
        .library_size(A, 9)
        .library_size(B, 9)
        .on_top(A, &["Small"])
        .on_top(B, &["Small"])
        .start()
    };
    let mut t = start();
    t.cast(A, "Big", &[]);
    t.until(|t| t.asked() == "may_cast");
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    // From the graveyard it has no cascade.
    t.give_priority(A);
    t.cast_by(A, "Big", "flashback");
    t.resolve_all();
    assert_eq!(t.life(A), 23);
    let mut t = start();
    t.cast_and_resolve(B, "Big", &[]);
    assert_eq!(t.life(B), 21);
}

/// "Instant spells you control have lifelink and deathtouch."
#[test]
fn lifelink_for_spells() {
    let master = lord(
        "Master",
        &["stack"],
        yours(an_instant()),
        json!([{"add_keyword": "lifelink"}, {"add_keyword": "deathtouch"}]),
    );
    let bolt = instant(
        "Bolt",
        &[json!("any_target")],
        json!([{"damage": {"to": {"target": 0}, "amount": 1}}]),
    );
    let mut t = game(vec![master, bolt, creature("Giant", 5, 5)])
        .field(A, &["Master"])
        .field(B, &["Giant"])
        .hand(A, &["Bolt"])
        .start();
    let it = t.target("Giant");
    t.cast_and_resolve(A, "Bolt", &[it]);
    assert!(!t.lives("Giant"));
    assert_eq!(t.life(A), 21);
}

/// "Creature spells you cast have convoke."
#[test]
fn convoke_for_creature_spells() {
    let chief = lord(
        "Chief",
        &["stack"],
        yours(json!({"type": "creature"})),
        json!([{"add_keyword": "convoke"}]),
    );
    let giant = with(creature("Giant", 5, 5), json!({"cost": "{2}"}));
    let start = |field: &[&str]| {
        game(vec![
            chief.clone(),
            giant.clone(),
            creature("Bear", 2, 2),
            song("Song", "{2}"),
        ])
        .field(A, field)
        .hand(A, &["Giant", "Song"])
        .start()
    };
    assert!(!start(&["Bear", "Bear"]).castable("Giant"));
    let mut t = start(&["Bear", "Bear", "Chief"]);
    assert!(!t.castable("Song"));
    t.cast(A, "Giant", &[]);
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Giant"));
}

/// "The next instant spell you cast this turn has replicate {1}" and "... costs
/// {1} less for each artifact": only one spell, and only for one player.
#[test]
fn the_next_spell() {
    let ready = |gives: Json| {
        let rule = json!({"spells_gain": {"what": an_instant(), "gives": gives, "next": true}});
        instant(
            "Ready",
            &[],
            json!([{"rules_for": {"rules": [rule], "until": "end_of_turn"}}]),
        )
    };
    let start = |gives: Json| {
        game(vec![ready(gives), song("Song", "{1}"), mana_rock("Rock", "{C}")])
            .field(A, &["Rock", "Rock"])
            .field(B, &["Rock", "Rock"])
            .hand(A, &["Ready", "Song", "Song"])
            .hand(B, &["Song"])
            .start()
    };
    let mut t = start(json!([{"add_keyword": {"replicate": [{"its_mana": {}}]}}]));
    t.cast_and_resolve(A, "Ready", &[]);
    t.cast(B, "Song", &[]);
    assert_eq!(t.asked(), "priority");
    t.resolve_all();
    t.cast(A, "Song", &[]);
    assert_eq!(t.asked(), "pay_extra");
    t.yes();
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (22, 21));
    let artifacts = json!([{"add_keyword": {"affinity": {"type": "artifact"}}}]);
    let mut t = start(artifacts);
    t.cast_and_resolve(A, "Ready", &[]);
    t.give_priority(A);
    assert_eq!(price(&t, "Song", "").as_deref(), Some("{0}"));
    t.cast_and_resolve(A, "Song", &[]);
    t.give_priority(A);
    assert_eq!(price(&t, "Song", "").as_deref(), Some("{1}"));
}

/// "The first instant spell you cast each turn has replicate {0}."
#[test]
fn the_first_spell_each_turn() {
    let first = json!({"all": [{"controller": "you"}, {"first_each_turn": an_instant()}, an_instant()]});
    let gives = json!([{"add_keyword": {"casualty": 1}}]);
    let anhelo = lord("Painter", &["stack"], first, gives);
    let mut t = game(vec![anhelo, song("Song", "{0}"), creature("Bear", 2, 2)])
        .field(A, &["Painter", "Bear", "Bear", "Bear"])
        .field(B, &["Bear"])
        .hand(A, &["Song", "Song", "Song", "Bear"])
        .hand(B, &["Song"])
        .start();
    t.cast_and_resolve(A, "Bear", &[]);
    t.cast(B, "Song", &[]);
    assert_eq!(t.asked(), "priority");
    t.resolve_all();
    t.cast(A, "Song", &[]);
    assert_eq!(t.asked(), "pay_extra");
    t.yes();
    t.whatever();
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    t.cast(A, "Song", &[]);
    assert_eq!(t.asked(), "priority");
    t.resolve_all();
    assert_eq!(t.life(A), 23);
}

/// Rule 400.7a: what a spell got stays with the permanent that it becomes.
/// Rule 702.175: "creature spells you cast have offspring {1}".
#[test]
fn offspring_for_creature_spells() {
    let valley = lord(
        "Valley",
        &["stack"],
        yours(json!({"type": "creature"})),
        json!([{"add_keyword": {"offspring": "{1}"}}]),
    );
    let mut t = game(vec![valley, creature("Bear", 2, 2), mana_rock("Rock", "{C}")])
        .field(A, &["Valley", "Rock"])
        .hand(A, &["Bear", "Bear"])
        .start();
    t.cast(A, "Bear", &[]);
    t.yes();
    t.whatever();
    t.resolve_all();
    assert_eq!(t.all_on_field("Bear").len(), 2);
    // Without the cost, nothing happens.
    t.cast(A, "Bear", &[]);
    t.resolve_all();
    assert_eq!(t.all_on_field("Bear").len(), 3);
}

/// The same for "that spell gains haste" and "it can't be countered".
#[test]
fn a_spell_that_gains_something() {
    let gives = json!([{"add_keyword": "haste"}, {"rule": "cant_be_countered"}]);
    let when = json!({"casts_spell": {"what": {"type": "creature"}}});
    let effect = json!([{"modify": {"what": "that", "gives": gives, "until": "forever"}}]);
    let fan = card(
        "Fan",
        json!({"types": ["enchantment"], "abilities": [trigger(when, effect)]}),
    );
    let no = instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]));
    let mut t = game(vec![fan, no, creature("Bear", 2, 2)])
        .field(A, &["Fan"])
        .hand(A, &["Bear"])
        .hand(B, &["No"])
        .start();
    t.cast(A, "Bear", &[]);
    let bear = Target::Object(t.game.stack()[0].id);
    t.resolve();
    t.cast(B, "No", &[bear]);
    t.resolve_all();
    assert!(t.lives("Bear") && t.now("Bear").has(&Keyword::Haste));
}

/// "Each creature card in your hand without foretell has foretell. Its foretell
/// cost is equal to its mana cost reduced by {2}."
#[test]
fn foretell_for_less() {
    let devourer = lord(
        "Devourer",
        &["hand"],
        yours(json!({"not": {"has_keyword": "foretell"}})),
        json!([{"add_keyword": {"foretell": [{"its_mana": {"less": "{2}"}}]}}]),
    );
    let giant = with(creature("Giant", 5, 5), json!({"cost": "{4}"}));
    let mut t = game(vec![devourer, giant, mana_rock("Rock", "{C}")])
        .field(A, &["Devourer", "Rock", "Rock"])
        .hand(A, &["Giant"])
        .start();
    let special = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Special { .. }))
        .cloned();
    t.submit(special.unwrap());
    t.whatever();
    t.go_to_turn(3, Step::PrecombatMain);
    t.give_priority(A);
    let view = t.game.view(A);
    assert_eq!((&*view.casting[0].by, &*view.casting[0].price), ("foretell", "{2}"));
}

/// "Creature cards you own that aren't on the battlefield have flash."
#[test]
fn flash_everywhere() {
    let mage = lord(
        "Mage",
        &["hand", "graveyard", "exile", "library", "stack", "command"],
        yours(json!({"type": "creature"})),
        json!([{"add_keyword": "flash"}]),
    );
    let mut t = game(vec![mage, creature("Bear", 2, 2)])
        .field(B, &["Mage"])
        .hand(B, &["Bear"])
        .start();
    t.cast_and_resolve(B, "Bear", &[]);
    assert!(t.lives("Bear"));
}

/// "Creature cards in your graveyard gain 'You may cast this card from your
/// graveyard' until end of turn."
#[test]
fn a_permission_for_cards() {
    let may = json!({"play_from": {"zone": "graveyard", "what": "this"}});
    let there = json!({"cards_in": {"zone": "graveyard", "who": "you", "filter": {"type": "creature"}}});
    let feast = instant(
        "Feast",
        &[],
        json!([{"modify": {"what": there, "gives": [{"add_ability": may}]}}]),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![feast, kill, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Feast", "Kill"])
        .start();
    let it = t.target("Bear");
    t.cast_and_resolve(A, "Kill", &[it]);
    t.give_priority(A);
    assert!(!t.castable("Bear"));
    t.cast_and_resolve(A, "Feast", &[]);
    t.cast_by(A, "Bear", "");
    t.resolve_all();
    assert!(t.lives("Bear"));
}
