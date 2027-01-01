//! Cards with several faces, together with copies, combat, other players and
//! what other cards allow.

use crate::commander::{kill, legend};
use crate::leaving::buried;
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: i32) -> Json {
    json!([{"gain_life": {"amount": n}}])
}
fn sorcery(name: &str, n: i32) -> Json {
    card(name, json!({"types": ["sorcery"], "spell": {"effects": gain(n)}}))
}
fn faces(front: Json, layout: &str, others: &[Json]) -> Json {
    with(front, json!({"layout": layout, "faces": others}))
}
/// "{0}: Transform this."
fn turns() -> Json {
    json!({"activated": {"cost": [], "do": {"effects": [{"transform": "this"}]}}})
}
fn villager() -> Json {
    faces(
        with(
            creature("Villager", 1, 1),
            json!({"cost": "{1}{G}", "abilities": [turns()]}),
        ),
        "transform",
        &[json!({"name": "Beast", "types": ["creature"], "colors": ["G"], "power": 5, "toughness": 4})],
    )
}
fn turn_over() -> Json {
    instant(
        "Turn",
        &[json!({"permanent": "any"})],
        json!([{"transform": {"target": 0}}]),
    )
}
fn mirror() -> Json {
    with(
        creature("Mirror", 0, 1),
        json!({"abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    )
}
fn twin() -> Json {
    instant("Twin", &[a_creature()], json!([{"create_copy": {"of": {"target": 0}}}]))
}
fn counterspell() -> Json {
    instant("No", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}]))
}
fn echo() -> Json {
    instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}}}]),
    )
}
fn top_of_stack(t: &Table) -> Target {
    Target::Object(t.game.stack().last().unwrap().id)
}
/// "You may play cards like this from there."
fn permit(name: &str, zone: &str, what: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"play_from": {"zone": zone, "what": what}}]}),
    )
}
/// Names of the faces that can be cast or played as a land now.
fn playable(t: &Table) -> Vec<String> {
    let view = t.game.view(t.player_to_act());
    let mut all: Vec<String> = view
        .casting
        .iter()
        .map(|w| {
            let card = t.game.object(w.object).unwrap().card;
            t.game.db().card(card.on_side(w.side)).name.clone()
        })
        .collect();
    for c in t.options() {
        match c {
            Choice::PlayLand(id) => all.push(t.game.name(*id)),
            Choice::PlayLandAs { name, .. } => all.push(name.clone()),
            _ => {}
        }
    }
    all.sort();
    all
}

// ---- Double-faced cards ----

/// Rule 701.27g: an ability of a permanent turns it over only if it has not
/// turned since the ability went on the stack. A spell always does.
#[test]
fn using_the_ability_twice_turns_it_over_once() {
    let mut t = game(vec![villager(), turn_over()])
        .field(A, &["Villager"])
        .hand(A, &["Turn"])
        .start();
    t.activate(A, "Villager", &[]);
    t.activate(A, "Villager", &[]);
    t.resolve_all();
    assert!(t.lives("Beast"), "the second ability does nothing");
    t.cast_and_resolve(A, "Turn", &[t.target("Beast")]);
    assert!(t.lives("Villager"));
}

/// The same with the spell in between: it turned since the ability went on the
/// stack, so the ability is ignored.
#[test]
fn turned_over_in_response() {
    let mut t = game(vec![villager(), turn_over()])
        .field(A, &["Villager"])
        .hand(A, &["Turn"])
        .start();
    t.activate(A, "Villager", &[]);
    t.cast_and_resolve(A, "Turn", &[t.target("Villager")]);
    assert!(t.lives("Beast"));
}

/// Rule 701.27g: a delayed trigger turns it over only if it has not turned
/// since the trigger was created, not since it went on the stack.
#[test]
fn turned_over_before_the_delayed_trigger() {
    let slow = json!({"activated": {"cost": [], "do": {"effects": [
        {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"transform": "this"}]}}]}}});
    let villager = with(villager(), json!({"abilities": [slow]}));
    for (before, after) in [(false, false), (true, false), (false, true)] {
        let mut t = game(vec![villager.clone(), turn_over()])
            .field(A, &["Villager"])
            .hand(A, &["Turn", "Turn", "Turn"])
            .start();
        let it = t.target("Villager");
        if before {
            t.cast_and_resolve(A, "Turn", &[it]);
            t.cast_and_resolve(A, "Turn", &[it]);
        }
        t.activate(A, "Villager", &[]);
        t.resolve_all();
        if after {
            t.cast_and_resolve(A, "Turn", &[it]);
        }
        t.to(Step::End);
        t.resolve_all();
        assert!(t.lives("Beast"), "turned before: {before}, turned after: {after}");
    }
}

/// Rules 707.8a, 701.27d: a token that is a copy of a double-faced permanent has
/// both faces. A copy of something that only copies such a permanent has not.
#[test]
fn a_token_of_a_copied_villager() {
    let mut t = game(vec![villager(), mirror(), twin(), turn_over()])
        .field(A, &["Villager"])
        .hand(A, &["Mirror", "Twin", "Turn"])
        .start();
    let first = t.on_field("Villager");
    t.cast(A, "Mirror", &[]);
    t.resolve();
    t.submit(Choice::Object(first));
    let copy = *t.all_on_field("Villager").iter().find(|v| **v != first).unwrap();
    t.cast_and_resolve(A, "Twin", &[Target::Object(copy)]);
    let token = t
        .all_on_field("Villager")
        .into_iter()
        .find(|v| ![first, copy].contains(v))
        .unwrap();
    t.cast_and_resolve(A, "Turn", &[Target::Object(token)]);
    assert!(!t.lives("Beast"));
}

/// Rule 202.3b: the back has the mana value of the front, but something that
/// copies the back has mana value 0. The copy itself cannot turn over (701.27d).
#[test]
fn a_copy_of_the_back() {
    let mut t = game(vec![villager(), mirror(), turn_over()])
        .field(A, &["Villager"])
        .hand(A, &["Mirror", "Turn"])
        .start();
    let original = t.on_field("Villager");
    t.activate(A, "Villager", &[]);
    t.resolve_all();
    assert_eq!(t.now("Beast").mana_value, 2);
    t.cast(A, "Mirror", &[]);
    t.resolve();
    t.submit(Choice::Object(original));
    let copy = *t.all_on_field("Beast").iter().find(|id| **id != original).unwrap();
    t.cast_and_resolve(A, "Turn", &[Target::Object(copy)]);
    let c = t.game.characteristics(copy).unwrap();
    assert_eq!((c.name.as_str(), c.power), ("Beast", Some(5)));
    assert_eq!(c.mana_value, 0);
}

/// Rule 707.8a: a token that copies a double-faced permanent has both faces
/// too. It starts with the same one up.
#[test]
fn a_token_with_two_faces() {
    let mut t = game(vec![villager(), twin(), turn_over()])
        .field(A, &["Villager"])
        .hand(A, &["Twin", "Turn"])
        .start();
    let original = t.on_field("Villager");
    t.activate(A, "Villager", &[]);
    t.resolve_all();
    t.cast_and_resolve(A, "Twin", &[Target::Object(original)]);
    let token = *t.all_on_field("Beast").iter().find(|id| **id != original).unwrap();
    t.cast_and_resolve(A, "Turn", &[Target::Object(token)]);
    assert_eq!(t.on_field("Villager"), token);
    assert_eq!(t.now("Villager").mana_value, 2);
}

/// Turns into something from its graveyard, by its way called "disturb".
fn spirit(back: Json) -> Json {
    faces(
        with(
            creature("Traveler", 2, 2),
            json!({"cost": "{3}", "ways": [{"name": "disturb", "from": "graveyard", "side": 1, "cost": "{0}"}]}),
        ),
        "transform",
        &[back],
    )
}

/// Rules 702.146, 712.6b: with disturb the back is cast, and only its
/// characteristics count, except for the mana value. It enters with its back
/// up. In the graveyard it is the front again (712.6a).
#[test]
fn disturb() {
    let ghost = json!({"name": "Ghost", "types": ["creature"], "colors": ["U"], "power": 3, "toughness": 1,
                       "keywords": ["flying"]});
    let blue = watcher("Blue", json!({"casts_spell": {"what": {"color": "U"}}}));
    let mut t = game(vec![spirit(ghost), blue, counterspell(), kill()])
        .field(A, &["Traveler", "Blue"])
        .hand(A, &["Kill", "Kill"])
        .hand(B, &["No"])
        .start();
    t.cast_and_resolve(A, "Kill", &[t.target("Traveler")]);
    assert_eq!(t.ways("Traveler"), [("Ghost".to_string(), "disturb".to_string())]);
    t.cast_by(A, "Ghost", "disturb");
    let spell = t.game.stack()[0].id;
    assert_eq!(t.game.name(spell), "Ghost");
    let on_stack = t.game.view(A).stack[0].clone();
    assert_eq!(on_stack.name, "Ghost");
    t.resolve_all();
    assert_eq!(t.life(A), 21, "a blue spell was cast");
    assert_eq!(t.pt("Ghost"), (3, 1));
    assert_eq!(t.now("Ghost").mana_value, 3);
    t.cast_and_resolve(A, "Kill", &[t.target("Ghost")]);
    assert!(t.in_graveyard(A, "Traveler"));
    t.cast_by(A, "Ghost", "disturb");
    let ghost = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(B, "No", &[ghost]);
    assert!(t.in_graveyard(A, "Traveler"), "a countered back is a front again");
}

/// Rules 303.4a, 702.146: if the back is an Aura, the spell has a target. The
/// Aura goes to the graveyard as the creature it was.
#[test]
fn disturb_into_an_aura() {
    let gift = json!({"name": "Gift", "types": ["enchantment"], "subtypes": ["Aura"], "colors": ["W"],
                      "enchant": {"type": "creature"},
                      "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [2, 2]}]}}]});
    let mut t = game(vec![spirit(gift), kill(), creature("Bear", 2, 2)])
        .field(A, &["Traveler", "Bear"])
        .hand(A, &["Kill", "Kill"])
        .hand(B, &["Kill"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Kill", &[t.target("Traveler")]);
    t.cast_by_at(A, "Gift", "disturb", &[bear]);
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (4, 4));
    assert_eq!(t.object("Gift").attached_to, bear.object());
    t.cast_and_resolve(A, "Kill", &[bear]);
    assert!(t.in_graveyard(A, "Traveler"));
    assert!(!t.castable("Traveler"), "nothing to enchant");
}

/// Rules 707.10g, 608.3f: a copy of a spell with its back up becomes a token
/// with its back up.
#[test]
fn copying_a_spell_with_its_back_up() {
    let ghost = json!({"name": "Ghost", "types": ["creature"], "colors": ["U"], "power": 3, "toughness": 1});
    let mut t = game(vec![spirit(ghost), echo(), kill(), turn_over()])
        .field(A, &["Traveler"])
        .hand(A, &["Kill", "Echo", "Turn"])
        .start();
    t.cast_and_resolve(A, "Kill", &[t.target("Traveler")]);
    t.cast_by(A, "Ghost", "disturb");
    t.cast(A, "Echo", &[top_of_stack(&t)]);
    t.resolve_all();
    let ghosts = t.all_on_field("Ghost");
    assert_eq!(ghosts.len(), 2);
    let token = ghosts.iter().find(|id| t.game.object(**id).unwrap().token).unwrap();
    t.cast_and_resolve(A, "Turn", &[Target::Object(*token)]);
    assert_eq!(t.on_field("Traveler"), *token);
}

/// Rules 306.5b, 704.5i: a planeswalker gets its loyalty as it enters. One
/// that only turns over has none and dies.
#[test]
fn a_planeswalker_on_the_back() {
    let hero = faces(
        with(legend("Hero", 2, 2), json!({"cost": "{2}"})),
        "transform",
        &[
            json!({"name": "Heroic", "types": ["planeswalker"], "colors": ["W"], "loyalty": 4,
                 "abilities": [{"activated": {"cost": [{"loyalty": 1}], "do": {"effects": gain(1)}}}]}),
        ],
    );
    let back = instant(
        "Ascend",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last", "transformed": true}}]),
    );
    let mut t = game(vec![hero, back, turn_over()])
        .field(A, &["Hero"])
        .field(B, &["Hero"])
        .hand(A, &["Ascend", "Turn"])
        .start();
    let heroes = t.all_on_field("Hero");
    t.cast_and_resolve(A, "Ascend", &[Target::Object(heroes[0])]);
    assert_eq!(t.object("Heroic").counters["loyalty"], 4);
    t.activate(A, "Heroic", &[]);
    t.resolve_all();
    assert_eq!((t.object("Heroic").counters["loyalty"], t.life(A)), (5, 21));
    t.cast_and_resolve(A, "Turn", &[Target::Object(heroes[1])]);
    assert!(t.in_graveyard(B, "Hero"));
}

/// Rules 712.15, 506.4: turning over is not leaving. An attacker goes on
/// attacking as whatever it is now, unless that is no creature.
#[test]
fn turning_over_in_combat() {
    let relic = faces(
        creature("Idol", 4, 4),
        "transform",
        &[json!({"name": "Statue", "types": ["artifact"], "colors": []})],
    );
    let mut t = game(vec![villager(), relic, turn_over()])
        .field(A, &["Villager", "Idol"])
        .hand(A, &["Turn", "Turn", "Turn"])
        .start();
    t.attack(&["Villager", "Idol"]);
    t.cast_and_resolve(A, "Turn", &[t.target("Villager")]);
    t.cast_and_resolve(A, "Turn", &[t.target("Idol")]);
    // Back again, but it is not attacking any more.
    t.cast_and_resolve(A, "Turn", &[t.target("Statue")]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 15);
}

/// Rules 712.6e, 712.6a: a modal double-faced card is what is up on the
/// battlefield, with its own mana value, and its front everywhere else.
#[test]
fn the_back_of_a_modal_card() {
    let c = faces(
        with(creature("Mage", 2, 2), json!({"cost": "{3}"})),
        "modal",
        &[json!({"name": "Tower", "types": ["land"]})],
    );
    let bounce = instant(
        "Bounce",
        &[json!({"permanent": "any"})],
        json!([{"return_to_hand": {"target": 0}}]),
    );
    let search = instant(
        "Search",
        &[],
        json!([{"search": {"what": {"type": "land"}, "to": "battlefield"}}]),
    );
    let mut t = game(vec![c, bounce, search])
        .library_size(A, 0)
        .on_top(A, &["Mage"])
        .hand(A, &["Mage", "Bounce", "Search"])
        .start();
    let tower = |c: &&Choice| matches!(c, Choice::PlayLandAs { .. });
    let play = t.options().iter().find(tower).expect("the back is a land").clone();
    t.submit(play);
    assert_eq!(t.now("Tower").mana_value, 0);
    t.cast(A, "Search", &[]);
    t.resolve();
    t.resolve_all();
    assert!(
        !t.lives("Mage") && t.all_on_field("Tower").len() == 1,
        "no land in the library"
    );
    t.cast_and_resolve(A, "Bounce", &[t.target("Tower")]);
    assert!(t.holds(A, "Mage"));
}

fn mage() -> Json {
    faces(
        creature("Mage", 2, 2),
        "modal",
        &[json!({"name": "Tower", "types": ["land"]})],
    )
}

/// A modal card on the battlefield can turn over if its other side is a
/// permanent, and then has the mana value of that side. A sorcery can't be there.
#[test]
fn a_modal_card_turns_over() {
    let hero = |back: Json| {
        faces(
            with(creature("Hero", 2, 2), json!({"cost": "{1}{G}"})),
            "modal",
            &[back],
        )
    };
    let monster = json!({"name": "Monster", "types": ["creature"], "cost": "{4}{G}", "power": 5, "toughness": 5});
    let speech = json!({"name": "Speech", "types": ["sorcery"], "cost": "{G}", "spell": {"effects": gain(3)}});
    for (back, name, value) in [(monster, "Monster", 5), (speech, "Hero", 2)] {
        let mut t = game(vec![hero(back), turn_over()])
            .field(A, &["Hero"])
            .hand(A, &["Turn"])
            .start();
        t.cast_and_resolve(A, "Turn", &[t.target("Hero")]);
        assert!(t.lives(name));
        assert_eq!(t.now(name).mana_value, value);
    }
}

/// Rules 712.8c, 712.9: what allows casting creatures from the library does not
/// allow playing the land on the back.
#[test]
fn casting_creatures_from_the_library_is_not_playing_lands() {
    let t = game(vec![mage(), permit("Oracle", "library", json!({"type": "creature"}))])
        .field(A, &["Oracle"])
        .on_top(A, &["Mage"])
        .start();
    assert_eq!(playable(&t), ["Mage"]);
}

/// Rule 712.9: "you may play lands from your graveyard" allows playing the back
/// of a creature card as a land, and nothing else.
#[test]
fn playing_the_land_on_the_back_from_the_graveyard() {
    let mut t = game(vec![
        mage(),
        kill(),
        permit("Crucible", "graveyard", json!({"type": "land"})),
    ])
    .field(A, &["Crucible", "Mage"])
    .hand(A, &["Kill"])
    .start();
    t.cast_and_resolve(A, "Kill", &[t.target("Mage")]);
    assert_eq!(playable(&t), ["Tower"]);
}

// ---- Adventures and Omens ----

fn knight() -> Json {
    faces(
        with(creature("Knight", 3, 3), json!({"cost": "{0}"})),
        "adventure",
        &[with(sorcery("Quest", 2), json!({"subtypes": ["Adventure"]}))],
    )
}

/// Rule 716.3a: only the part that is cast is looked at, so an Adventure is
/// not a creature spell.
#[test]
fn casting_creatures_from_the_library_is_not_going_on_an_adventure() {
    let t = game(vec![knight(), permit("Oracle", "library", json!({"type": "creature"}))])
        .field(A, &["Oracle"])
        .on_top(A, &["Knight"])
        .start();
    assert_eq!(playable(&t), ["Knight"]);
}

/// Rule 716.3a: a creature card with an Adventure can be cast from the
/// graveyard as a sorcery, if that is allowed.
#[test]
fn casting_only_the_adventure_from_the_graveyard() {
    let mut t = game(vec![
        knight(),
        kill(),
        permit("Relive", "graveyard", json!({"type": "sorcery"})),
    ])
    .field(A, &["Relive", "Knight"])
    .hand(A, &["Kill"])
    .start();
    t.cast_and_resolve(A, "Kill", &[t.target("Knight")]);
    assert_eq!(playable(&t), ["Quest"]);
}

/// Rule 716.3d: whoever controlled the Adventure may play the card afterwards,
/// also if somebody else owns it.
#[test]
fn an_adventure_with_a_borrowed_card() {
    let borrow = instant(
        "Borrow",
        &[json!({"card_in": {"zone": "graveyard", "filter": "any"}})],
        json!([{"exile": {"target": 0}}, {"may_play": {"what": "last"}}]),
    );
    let mut t = game(vec![knight(), borrow, kill()])
        .field(B, &["Knight"])
        .hand(A, &["Borrow", "Kill"])
        .start();
    t.cast_and_resolve(A, "Kill", &[t.target("Knight")]);
    let card = buried(&t, B, "Knight");
    t.cast_and_resolve(A, "Borrow", &[card]);
    t.cast_by(A, "Quest", "");
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    assert!(t.in_exile("Knight"));
    assert_eq!(playable(&t), ["Knight"], "A controlled the Adventure");
    t.cast_by(A, "Knight", "");
    t.resolve_all();
    assert_eq!((t.object("Knight").owner, t.now("Knight").controller), (B, A));
}

/// Rules 608.2b, 716.3c, 716.3d: an Adventure that does not resolve is not
/// exiled, and a copy of one leaves nothing behind.
#[test]
fn adventures_that_fail_or_are_copied() {
    let c = faces(
        creature("Knight", 3, 3),
        "adventure",
        &[
            json!({"name": "Duel", "cost": "{0}", "types": ["instant"], "subtypes": ["Adventure"], "spell": {
            "targets": [{"what": a_creature()}], "effects": [{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]}}),
        ],
    );
    let mut t = game(vec![c, kill(), echo(), creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Knight", "Knight", "Echo"])
        .hand(B, &["Kill"])
        .start();
    let bear = t.target("Bear");
    t.cast_by_at(A, "Duel", "", &[bear]);
    t.cast(A, "Echo", &[top_of_stack(&t)]);
    t.resolve();
    t.resolve_all();
    assert_eq!(t.pt("Bear"), (4, 4));
    assert_eq!(t.game.exile().len(), 1);
    t.cast_by_at(A, "Duel", "", &[bear]);
    t.cast(B, "Kill", &[bear]);
    t.resolve_all();
    assert_eq!(t.game.exile().len(), 1);
    assert!(t.in_graveyard(A, "Knight"));
}

/// Rules 903.8, 716.3: the Adventure of a commander costs the tax too, and
/// casting it raises the tax. From exile there is no tax.
#[test]
fn a_commander_with_an_adventure() {
    let c = with(knight(), json!({"supertypes": ["legendary"]}));
    let mut t = game(vec![c, kill(), mana_rock("Rock", "{C}{C}")])
        .commanders(A, &["Knight"])
        .field(A, &["Rock"])
        .hand(A, &["Kill"])
        .start();
    t.cast_by(A, "Quest", "");
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    // It may go to the command zone, but stays in exile.
    t.no();
    assert!(t.in_exile("Knight"));
    t.cast_by(A, "Knight", "");
    assert_eq!(t.asked(), "priority", "no tax outside the command zone");
    t.resolve_all();
    assert!(!t.object("Rock").tapped);
    t.cast(A, "Kill", &[t.target("Knight")]);
    t.resolve();
    t.yes();
    assert_eq!(playable(&t), ["Knight", "Quest"]);
    t.cast_by(A, "Quest", "");
    assert!(t.object("Rock").tapped, "it was cast from the command zone once");
}

/// Rule 721.3d: an Omen is shuffled into its owner's library as it resolves,
/// but a countered one goes to the graveyard.
#[test]
fn omens() {
    let c = faces(creature("Dragon", 4, 4), "omen", &[sorcery("Sign", 3)]);
    let mut t = game(vec![c, counterspell()])
        .hand(A, &["Dragon", "Dragon"])
        .hand(B, &["No"])
        .start();
    let library = t.game.player(A).library.len();
    t.cast_by(A, "Sign", "");
    t.resolve_all();
    assert_eq!((t.life(A), t.game.player(A).library.len()), (23, library + 1));
    assert!(!t.in_graveyard(A, "Dragon"));
    t.cast_by(A, "Sign", "");
    let sign = top_of_stack(&t);
    t.cast_and_resolve(B, "No", &[sign]);
    assert!(t.in_graveyard(A, "Dragon"));
    assert_eq!((t.life(A), t.game.player(A).library.len()), (23, library + 1));
}

// ---- Split cards ----

/// Rules 709.3b, 709.4b: a half on the stack has only its own colour and mana
/// value. A fused spell has both and is one spell (702.102b).
#[test]
fn halves_and_what_looks_at_them() {
    let half = |name: &str, cost: &str| with(sorcery(name, 1), json!({"cost": cost}));
    let c = json!({"name": "Fire Water", "layout": "fuse", "faces": [half("Fire", "{1}{R}"), half("Water", "{3}{U}")]});
    let blue = watcher("Blue", json!({"casts_spell": {"what": {"color": "U"}}}));
    let red = watcher("Red", json!({"casts_spell": {"what": {"color": "R"}}}));
    let big = watcher("Big", json!({"casts_spell": {"what": {"mana_value_at_least": 5}}}));
    let cheaper = card(
        "Tide",
        json!({"types": ["enchantment"], "abilities": [{"change_cost": {"spells": {"color": "U"}, "by": -1}}]}),
    );
    let rock = mana_rock("Rock", "{C}{C}{C}{C}{U}{R}");
    for (face, watched, costs) in [
        ("Fire", 1, "{1}{R}"),
        ("Water", 1, "{2}{U}"),
        ("Fire Water", 3, "{3}{U}{R}"),
    ] {
        let cards = vec![
            c.clone(),
            blue.clone(),
            red.clone(),
            big.clone(),
            cheaper.clone(),
            rock.clone(),
        ];
        let mut t = game(cards)
            .field(A, &["Blue", "Red", "Big", "Tide", "Rock"])
            .hand(A, &["Fire Water"])
            .start();
        t.cast_by(A, face, "");
        let left = t.game.player(A).mana.total();
        let cost: ManaCost = costs.parse().unwrap();
        assert_eq!(left, 6 - cost.mana_value(), "{face}");
        t.resolve_all();
        let halves = if watched == 3 { 2 } else { 1 };
        assert_eq!(t.life(A), 20 + watched + halves, "{face}");
    }
}

/// Rules 702.102d, 608.2b: the halves of a fused spell have their own targets,
/// and one of them may be gone.
#[test]
fn a_fused_spell_with_one_target_left() {
    let half = |name: &str, effect: Json| {
        json!({"name": name, "cost": "{0}", "types": ["instant"], "spell": {
            "targets": [{"what": a_creature()}], "effects": [effect]}})
    };
    let c = json!({"name": "Ice Snow", "layout": "fuse", "faces": [
        half("Ice", json!({"tap": {"target": 0}})),
        half("Snow", json!({"destroy": {"target": 0}}))
    ]});
    let mut t = game(vec![c, kill(), creature("Bear", 2, 2), creature("Wolf", 3, 3)])
        .field(B, &["Bear", "Wolf"])
        .hand(A, &["Ice Snow"])
        .hand(B, &["Kill"])
        .start();
    let (bear, wolf) = (t.target("Bear"), t.target("Wolf"));
    t.cast_by_at(A, "Ice Snow", "", &[wolf, bear]);
    t.cast(B, "Kill", &[bear]);
    t.resolve_all();
    assert!(t.object("Wolf").tapped, "the left half still taps");
    assert!(t.in_graveyard(A, "Ice Snow"));
}

/// Rule 702.127a: a spell cast with aftermath is exiled however it leaves the
/// stack.
#[test]
fn aftermath_is_exiled_when_it_is_countered() {
    let c = json!({"name": "Dusk Dawn", "layout": "aftermath", "faces": [sorcery("Dusk", 1), sorcery("Dawn", 10)]});
    let mut t = game(vec![c, counterspell()])
        .hand(A, &["Dusk Dawn"])
        .hand(B, &["No", "No"])
        .start();
    t.cast_by(A, "Dusk", "");
    let dusk = top_of_stack(&t);
    t.cast_and_resolve(B, "No", &[dusk]);
    assert!(t.in_graveyard(A, "Dusk Dawn"));
    t.cast_by(A, "Dawn", "aftermath");
    let dawn = top_of_stack(&t);
    t.cast_and_resolve(B, "No", &[dawn]);
    assert_eq!((t.life(A), t.in_exile("Dusk Dawn")), (20, true));
}

// ---- Prototypes and flip cards ----

/// Rules 719.3d, 719.4: a copy of a prototyped permanent is small too, but the
/// card is big again once it leaves and returns.
#[test]
fn copying_and_returning_a_prototype() {
    let small = json!({"name": "Golem", "types": ["artifact", "creature"], "cost": "{G}", "power": 2, "toughness": 2});
    let golem = faces(
        with(
            creature("Golem", 6, 6),
            json!({"types": ["artifact", "creature"], "cost": "{7}"}),
        ),
        "prototype",
        &[small],
    );
    let blink = instant(
        "Blink",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let mut t = game(vec![golem, twin(), blink, mana_rock("Rock", "{G}")])
        .field(A, &["Rock"])
        .hand(A, &["Golem", "Twin", "Blink"])
        .start();
    t.cast_by(A, "Golem", "");
    t.resolve_all();
    let original = t.on_field("Golem");
    t.cast_and_resolve(A, "Twin", &[Target::Object(original)]);
    let token = *t.all_on_field("Golem").iter().find(|id| **id != original).unwrap();
    let c = t.game.characteristics(token).unwrap();
    assert_eq!(
        (c.power, c.mana_value, c.colors.contains(&Color::G)),
        (Some(2), 1, true)
    );
    t.cast_and_resolve(A, "Blink", &[Target::Object(original)]);
    let card = *t.all_on_field("Golem").iter().find(|id| **id != token).unwrap();
    let c = t.game.characteristics(card).unwrap();
    assert_eq!((c.power, c.mana_value, c.colors.is_empty()), (Some(6), 7, true));
}

fn student() -> Json {
    faces(
        with(creature("Student", 1, 1), json!({"cost": "{1}{U}"})),
        "flip",
        &[json!({"name": "Master", "types": ["creature"], "power": 4, "toughness": 4})],
    )
}

/// Rules 110.5, 707.2: being flipped is a status, and a copy does not get it.
#[test]
fn a_copy_of_a_flipped_creature_is_not_flipped() {
    let mut t = game(vec![student(), twin(), turn_over()])
        .field(A, &["Student"])
        .hand(A, &["Twin", "Turn"])
        .start();
    t.cast_and_resolve(A, "Turn", &[t.target("Student")]);
    t.cast_and_resolve(A, "Twin", &[t.target("Master")]);
    assert_eq!((t.pt("Master"), t.pt("Student")), ((4, 4), (1, 1)));
}

/// Rules 707.2, 710.2: something that copies a flip card can be flipped, too.
#[test]
fn flipping_a_copy() {
    let mut t = game(vec![student(), mirror(), turn_over()])
        .field(A, &["Student"])
        .hand(A, &["Mirror", "Turn"])
        .start();
    let original = t.on_field("Student");
    t.cast(A, "Mirror", &[]);
    t.resolve();
    t.submit(Choice::Object(original));
    let copy = *t.all_on_field("Student").iter().find(|id| **id != original).unwrap();
    t.cast_and_resolve(A, "Turn", &[Target::Object(copy)]);
    assert_eq!(t.on_field("Master"), copy);
}

// ---- Colour identity ----

/// Rules 903.4, 903.4d, 903.4e: every mana symbol counts, also on the other
/// faces and in the costs of modes.
#[test]
fn colour_identity_of_everything_on_the_card() {
    let identity = |c: Json| -> Vec<Color> {
        let mut db = CardDb::new();
        let id = db.add(serde_json::from_value(c).unwrap()).unwrap();
        db.card(id).color_identity().into_iter().collect()
    };
    let front = || with(creature("Front", 1, 1), json!({"cost": "{W}"}));
    let back = json!({"name": "Back", "types": ["creature"], "colors": ["R"], "power": 1, "toughness": 1,
                      "abilities": [{"activated": {"cost": [{"mana": "{B}"}], "do": {"effects": gain(1)}}}]});
    assert_eq!(
        identity(faces(front(), "transform", &[back])),
        [Color::W, Color::B, Color::R]
    );
    let quest = with(sorcery("Quest", 1), json!({"cost": "{G}"}));
    assert_eq!(identity(faces(front(), "adventure", &[quest])), [Color::W, Color::G]);
    let kicked = with(
        front(),
        json!({"kicker": "{U}", "ways": [{"name": "evoke", "cost": "{B}"}]}),
    );
    assert_eq!(identity(kicked), [Color::W, Color::U, Color::B]);
    let spree = with(
        sorcery("Heist", 1),
        json!({"cost": "{W}", "spell": {"choose": 2, "at_least": 1, "modes": [
            {"cost": "{R}", "effects": gain(1)}, {"cost": "{G}", "effects": gain(2)}
        ]}}),
    );
    assert_eq!(identity(spree), [Color::W, Color::R, Color::G]);
}
