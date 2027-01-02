//! Several effects want to change the same event (rules 614.5, 615.12, 616.1):
//! where something goes instead of a graveyard, damage, life, counters, tokens,
//! and what enters.

use crate::picking::{choose, names};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn standing(name: &str, ability: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": [ability]}))
}
fn does(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
fn to_a_creature(name: &str, effects: Json) -> Json {
    instant(name, &[a_creature()], effects)
}
fn damage(name: &str, amount: u32) -> Json {
    instant(
        name,
        &[json!("any_target")],
        json!([{"damage": {"amount": amount, "to": {"target": 0}}}]),
    )
}
/// Chooses the effect of this.
fn apply(t: &mut Table, name: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Replacement { source, .. } if t.game.name(*source) == name);
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("no {name} among {:?}", t.options())));
}
fn bear() -> Json {
    creature("Bear", 2, 2)
}
/// Nothing goes to a graveyard any more: it is exiled.
fn void(name: &str) -> Json {
    standing(name, json!({"instead_of_graveyard": {"what": "any"}}))
}
/// The creatures of others are exiled as they die, and bring 1 life.
fn leech() -> Json {
    let what = json!({"all": [{"type": "creature"}, {"controller": "opponent"}]});
    standing(
        "Leech",
        json!({"instead_of_dying": {"what": what, "do": [{"gain_life": {"amount": 1}}]}}),
    )
}
fn shove() -> Json {
    to_a_creature("Shove", json!([{"destroy": {"target": 0}}]))
}
fn wrath() -> Json {
    does("Wrath", json!([{"destroy": {"each": {"type": "creature"}}}]))
}

/// Rule 616.1: the controller of a creature that would die chooses which of two
/// effects exiles it. Only the chosen one does what else it says.
#[test]
fn the_controller_chooses_what_exiles_it() {
    for (chosen, life) in [("Void", 20), ("Leech", 21)] {
        let mut t = game(vec![void("Void"), leech(), bear(), shove()])
            .field(A, &["Leech", "Void"])
            .field(B, &["Bear"])
            .hand(A, &["Shove"])
            .start();
        let it = t.target("Bear");
        t.cast(A, "Shove", &[it]);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("instead_of_graveyard", B));
        assert!(t.lives("Bear"));
        // Only one of them happens, so nothing is "first".
        let says: Vec<String> = t.options().iter().map(|c| t.game.describe(c)).collect();
        assert!(
            says.iter().all(|s| s.starts_with("Apply ") && !s.contains(" first")),
            "{says:?}"
        );
        apply(&mut t, chosen);
        assert_eq!((t.in_exile("Bear"), t.life(A)), (true, life), "{chosen}");
        assert!(t.in_exile("Shove"));
    }
}

/// Rule 113.6: what an enchantment does with everything else doesn't work in a hand,
/// in a library or on the stack, so it goes to the graveyard itself from there.
#[test]
fn it_works_only_on_the_battlefield() {
    let cards = vec![
        void("Void"),
        does("Empty", json!([{"discard": {"who": "each_opponent"}}])),
        does("Grind", json!([{"mill": {"who": "each_opponent", "count": 1}}])),
    ];
    let mut t = game(cards)
        .hand(A, &["Empty", "Grind"])
        .hand(B, &["Void"])
        .on_top(B, &["Void"])
        .start();
    t.cast_and_resolve(A, "Empty", &[]);
    t.cast_and_resolve(A, "Grind", &[]);
    assert_eq!(t.game.players()[1].graveyard.len(), 2);
    assert!(!t.in_exile("Void"));
}

/// Rule 616.1: each of several creatures that die at the same time has its own
/// answer, and damage is no different from destroying them.
#[test]
fn each_of_them_is_asked_about() {
    let mut t = game(vec![
        void("Void"),
        leech(),
        bear(),
        creature("Cow", 2, 2),
        does(
            "Quake",
            json!([{"damage": {"amount": 2, "to": {"each": {"type": "creature"}}}}]),
        ),
    ])
    .field(A, &["Leech", "Void"])
    .field(B, &["Bear", "Cow"])
    .hand(A, &["Quake"])
    .start();
    t.cast(A, "Quake", &[]);
    t.resolve();
    for name in ["Void", "Leech"] {
        assert_eq!(t.asked(), "instead_of_graveyard");
        apply(&mut t, name);
    }
    assert!(t.has_priority() && t.in_exile("Bear") && t.in_exile("Cow"));
    assert_eq!(t.life(A), 21);
}

/// Nobody is asked if it makes no difference.
#[test]
fn two_that_do_the_same() {
    let mut t = game(vec![void("Void"), void("Abyss"), bear(), shove()])
        .field(A, &["Abyss", "Void"])
        .field(B, &["Bear"])
        .hand(A, &["Shove"])
        .start();
    let it = t.target("Bear");
    t.cast_and_resolve(A, "Shove", &[it]);
    assert!(t.has_priority() && t.in_exile("Bear"));
}

/// Rule 614.15: an ability of the card itself is no self-replacement effect, so
/// it does not come first. Its owner chooses for a card that nobody controls.
#[test]
fn its_own_ability_and_another_one() {
    let giant = with(
        creature("Giant", 9, 9),
        json!({"abilities": [{"instead_of_graveyard": {"what": "this", "to": "library"}}]}),
    );
    for (chosen, exiled) in [("Giant", false), ("Void", true)] {
        let mill = instant(
            "Mill",
            &[json!({"player": "any"})],
            json!([{"mill": {"count": 1, "who": {"target": 0}}}]),
        );
        let mut t = game(vec![void("Void"), giant.clone(), shove(), mill])
            .field(A, &["Void"])
            .field(B, &["Giant"])
            .on_top(B, &["Giant"])
            .hand(A, &["Shove", "Mill"])
            .start();
        let library = t.game.player(B).library.len();
        let giant = t.target("Giant");
        for (spell, target) in [("Mill", Target::Player(B)), ("Shove", giant)] {
            t.cast(A, spell, &[target]);
            t.resolve();
            assert_eq!((t.asked().as_str(), t.player_to_act()), ("instead_of_graveyard", B));
            apply(&mut t, chosen);
            assert!(t.has_priority(), "{spell}");
        }
        assert_eq!(t.in_exile("Giant"), exiled);
        // One was put into it, and one came out or went back.
        let now = t.game.player(B).library.len();
        assert_eq!(now, if exiled { library - 1 } else { library + 1 });
    }
}

/// Rules 122.1h, 616.1: a finality counter is one of the effects.
#[test]
fn a_finality_counter_and_another_effect() {
    let end = to_a_creature(
        "End",
        json!([{"put_counters": {"on": {"target": 0}, "kind": "finality"}}]),
    );
    for (at, life) in [(0, 20), (1, 21)] {
        let mut t = game(vec![leech(), end.clone(), bear(), wrath()])
            .field(A, &["Leech"])
            .field(B, &["Bear"])
            .hand(A, &["End", "Wrath"])
            .start();
        let it = t.target("Bear");
        t.cast_and_resolve(A, "End", &[it]);
        t.cast(A, "Wrath", &[]);
        t.resolve();
        assert_eq!(t.asked(), "instead_of_graveyard");
        assert!(matches!(t.options(), [Choice::Word(_), Choice::Replacement { .. }]));
        let way = t.options()[at].clone();
        t.submit(way);
        assert_eq!((t.in_exile("Bear"), t.life(A)), (true, life));
    }
}

/// No damage to this creature: its controller gains that much life.
fn saint() -> Json {
    let change =
        json!({"to": {"permanents": "this"}, "prevent": "that_much", "then": [{"gain_life": {"amount": "that_much"}}]});
    with(
        creature("Saint", 3, 3),
        json!({"abilities": [{"change_damage": change}]}),
    )
}

/// Rules 615.1a, 616.1: protection is one of the effects that could prevent the
/// damage. Another one that does more can be used in its place.
#[test]
fn protection_and_a_better_shield() {
    let red = |c: Json| with(c, json!({"colors": ["R"]}));
    let storm = red(does(
        "Storm",
        json!([{"damage": {"amount": 2, "to": {"each": {"type": "creature"}}}}]),
    ));
    let saint = with(saint(), json!({"keywords": [{"protection": {"color": "R"}}]}));
    for (at, life) in [(0, 22), (1, 20)] {
        let mut t = game(vec![storm.clone(), saint.clone()])
            .field(A, &["Saint"])
            .hand(B, &["Storm"])
            .start();
        t.give_priority(B);
        t.cast(B, "Storm", &[]);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("order_replacements", A));
        let way = t.options()[at].clone();
        t.submit(way);
        assert_eq!((t.life(A), t.object("Saint").damage), (life, 0));
    }
}

/// Rule 616.1: the same if all combat damage is prevented. Who has nothing
/// better isn't asked.
#[test]
fn no_combat_damage_and_a_better_shield() {
    let fog = does("Fog", json!(["prevent_all_combat_damage"]));
    let mut t = game(vec![fog, saint(), bear()])
        .field(A, &["Saint"])
        .field(B, &["Bear"])
        .hand(A, &["Fog"])
        .start();
    t.cast_and_resolve(A, "Fog", &[]);
    t.attack(&["Saint"]);
    t.block(&[("Bear", "Saint")]);
    t.until(|t| !t.has_priority());
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("order_replacements", A));
    let way = t.options()[0].clone();
    t.submit(way);
    assert_eq!((t.life(A), t.object("Bear").damage), (22, 0));
}

/// Rules 120.8, 616.1: one more and one less is the same in any order, unless
/// nothing is left in between.
#[test]
fn one_more_and_one_less() {
    let more = standing("More", json!({"change_damage": {"plus": 2}}));
    let less = standing("Less", json!({"change_damage": {"plus": -1}}));
    let cards = vec![more, less, damage("Prick", 1), damage("Stab", 2)];
    for (chosen, left) in [("Less", 20), ("More", 18)] {
        let mut t = game(cards.clone())
            .field(A, &["More", "Less"])
            .hand(A, &["Prick", "Stab"])
            .start();
        t.cast(A, "Prick", &[Target::Player(B)]);
        t.resolve();
        assert_eq!((t.asked().as_str(), t.player_to_act()), ("order_replacements", B));
        apply(&mut t, chosen);
        assert_eq!(t.life(B), left);
        t.cast(A, "Stab", &[Target::Player(B)]);
        t.resolve();
        assert!(t.has_priority());
        assert_eq!(t.life(B), left - 3);
    }
}

/// Two permanents that do the same are no choice: each leaves 1 damage.
#[test]
fn two_that_leave_one() {
    let all_but_one = json!({"prevent": {"plus": ["that_much", -1]}, "to": "you"});
    let guard = |name: &str| standing(name, json!({"change_damage": all_but_one}));
    let mut t = game(vec![guard("Guard"), guard("Ward"), damage("Stab", 3)])
        .field(A, &["Guard", "Ward"])
        .hand(A, &["Stab"])
        .start();
    t.cast_and_resolve(A, "Stab", &[Target::Player(A)]);
    assert!(t.has_priority());
    assert_eq!(t.life(A), 19);
}

/// Rule 616.1: whoever gains life does not have to double it first if it will
/// be lost instead, but would if they drew cards for it.
#[test]
fn life_that_something_else_happens_to() {
    let double = standing("Double", json!({"change_life_gain": {"times": 2}}));
    let heal = does("Heal", json!([{"gain_life": {"amount": 3}}]));
    let instead = |effect: Json| standing("Instead", json!({"change_life_gain": {"instead": [effect]}}));
    let lose = json!({"lose_life": {"who": "that_player", "amount": "that_much"}});
    for (effect, life, cards) in [(lose, 17, 0), (json!({"draw": {"count": "that_much"}}), 20, 6)] {
        let mut t = game(vec![double.clone(), instead(effect), heal.clone()])
            .field(A, &["Double", "Instead"])
            .hand(A, &["Heal"])
            .start();
        t.cast_and_resolve(A, "Heal", &[]);
        assert_eq!((t.life(A), t.hand_size(A)), (life, cards));
    }
}

/// Rule 616.1: half of two counters and one more are two, in the better order
/// for who controls the creature.
#[test]
fn half_as_many_counters_and_one_more() {
    let change = |change: Json| {
        let mut all = json!({"on": "any", "kind": "+1/+1"});
        all.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
        json!({ "change_counters": all })
    };
    let half = standing("Half", change(json!({"half": true})));
    let more = standing("More", change(json!({"plus": 1})));
    let grow = to_a_creature(
        "Grow",
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1", "count": 2}}]),
    );
    let mut t = game(vec![half, more, grow, bear()])
        .field(A, &["Half", "More", "Bear"])
        .hand(A, &["Grow"])
        .start();
    let it = t.target("Bear");
    t.cast_and_resolve(A, "Grow", &[it]);
    assert_eq!(t.pt("Bear"), (4, 4));
}

/// Rule 616.1b: who gets the tokens comes before anything else about them, so
/// "if you would create tokens" is about the other player then.
#[test]
fn whose_tokens_they_are_comes_first() {
    let steal = standing("Steal", json!({"change_tokens": {"who": "opponent", "yours": true}}));
    let twice = standing("Twice", json!({"change_tokens": {"times": 2}}));
    let extra = standing("Extra", json!({"change_tokens": {"plus": 1}}));
    let saproling = with(creature("Saproling", 1, 1), json!({"token": true}));
    let make = does("Make", json!([{"create_token": {"token": "Saproling"}}]));
    let mut t = game(vec![steal, twice, extra, saproling, make])
        .field(A, &["Twice", "Extra"])
        .field(B, &["Steal", "Extra"])
        .hand(A, &["Make"])
        .start();
    t.cast_and_resolve(A, "Make", &[]);
    let all = t.all_on_field("Saproling");
    let whose: Vec<_> = all.iter().map(|id| t.game.controller(*id)).collect();
    assert_eq!(whose, [Some(B), Some(B)]);
}

/// Rule 616.1c: something enters as a copy before anything else is asked about
/// it. What exiles creatures that nobody cast looks at what it has become.
#[test]
fn a_copy_before_it_is_exiled() {
    let what = json!({"any_of": [{"type": "creature"}, {"type": "artifact"}]});
    let mimic = with(
        creature("Mimic", 0, 0),
        json!({"abilities": [{"enters_as_copy": {"of": what}}]}),
    );
    let guard = standing(
        "Guard",
        json!({"rules_for": {"who": "each_player", "rules": [{"exiled_unless_cast": {"type": "creature"}}]}}),
    );
    let raise = instant(
        "Raise",
        &[json!({"card_in": {"zone": "graveyard", "filter": {"type": "creature"}}})],
        json!([{"put_onto_battlefield": {"what": {"target": 0}}}]),
    );
    let urn = card("Urn", json!({"types": ["artifact"]}));
    for (copied, urns, exiled) in [("Urn", 2, false), ("Bear", 1, true)] {
        let mut start = game(vec![mimic.clone(), guard.clone(), raise.clone(), urn.clone(), bear()])
            .field(A, &["Guard", "Urn", "Bear"])
            .hand(A, &["Raise"]);
        start.seat(A).graveyard = vec!["Mimic".into()];
        let mut t = start.start();
        let mimic = Target::Object(t.game.player(A).graveyard[0]);
        t.cast(A, "Raise", &[mimic]);
        t.resolve();
        assert!(names(&t).iter().any(|n| n == copied), "{:?}", names(&t));
        choose(&mut t, copied);
        assert_eq!((t.all_on_field("Urn").len(), t.in_exile("Mimic")), (urns, exiled));
    }
}

/// Rule 614.12: what enters is looked at as it will be, but it is no permanent
/// yet. So a God doesn't count its own mana cost for being a creature, and what
/// needs three artifacts isn't one of them.
#[test]
fn a_god_is_not_devoted_to_itself_yet() {
    let devoted = json!({"not": {"at_least": [{"devotion": ["W"]}, 5]}});
    let yours = json!({"all": [{"type": "artifact"}, {"controller": "you"}]});
    let three = json!({"at_least": [{"count": yours}, 3]});
    let god = with(
        creature("God", 5, 6),
        json!({"cost": "{3}{W}", "types": ["enchantment", "creature"], "abilities": [
            {"static": {"affects": "this", "gives": [{"remove_type": "creature"}], "if": devoted}}]}),
    );
    let relic = card(
        "Relic",
        json!({"types": ["artifact"], "abilities": [
            {"static": {"affects": "this", "gives": [{"add_type": "creature"}, {"set_pt": [5, 5]}], "if": three}}]}),
    );
    let knight = with(creature("Knight", 2, 2), json!({"cost": "{W}{W}"}));
    let urn = card("Urn", json!({"types": ["artifact"]}));
    let theirs = json!({"all": [{"type": "creature"}, {"controller": "opponent"}]});
    let noble = standing(
        "Noble",
        json!({"static": {"affects": theirs, "gives": [{"enters_with": {"tapped": true}}]}}),
    );
    let hand = json!({"cards_in": {"zone": "hand", "who": "you"}});
    let show = does("Show", json!([{"put_onto_battlefield": {"what": hand}}]));
    for (enters, other, tapped) in [
        ("God", vec!["Knight"; 2], false),
        ("God", vec!["Knight"; 3], true),
        ("Relic", vec!["Urn"; 2], false),
        ("Relic", vec!["Urn"; 3], true),
    ] {
        let (god, relic, knight) = (god.clone(), relic.clone(), knight.clone());
        let mut t = game(vec![god, relic, knight, urn.clone(), noble.clone(), show.clone()])
            .field(A, &other)
            .field(B, &["Noble"])
            .hand(A, &["Show", enters])
            .start();
        t.cast_and_resolve(A, "Show", &[]);
        assert!(tapped <= t.now(enters).is(CardType::Creature));
        assert_eq!(t.object(enters).tapped, tapped, "{enters} with {other:?}");
    }
}
