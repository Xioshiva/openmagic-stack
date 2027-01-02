//! Questions in plain English: what a yes, a no, a mode or a pick would do.
//! It is about the words, so there is hardly a rule here.

use crate::table::*;
use rules_core::{Choice, Step};
use serde_json::{json, Value as Json};

fn question(t: &Table) -> String {
    t.game.question(t.game.decision().unwrap())
}

fn sorcery(name: &str, more: Json) -> Json {
    with(card(name, json!({"types": ["sorcery"]})), more)
}

/// Casts a spell with these effects and returns what is asked as it resolves.
fn asks(effects: Json) -> String {
    let mut t = game(vec![instant("Spell", &[], effects), creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Spell", "Bear"])
        .hand(B, &["Bear"])
        .start();
    t.cast(A, "Spell", &[]);
    t.resolve();
    question(&t)
}

fn may(effects: Json, otherwise: Json) -> String {
    asks(json!([{"may": {"do": effects, "otherwise": otherwise}}]))
}

#[test]
fn what_a_yes_does() {
    assert_eq!(may(json!([{"draw": {}}]), json!([])), "Spell: draw a card?");
    assert_eq!(
        may(json!([{"draw": {"count": 2}}]), json!([{"lose_life": {"amount": 1}}])),
        "Spell: draw 2 cards? If not, lose 1 life."
    );
    assert_eq!(
        may(json!([{"discard": {}}, {"draw": {"who": "each_opponent"}}]), json!([])),
        "Spell: discard a card, then have Player 2 draw a card?"
    );
    let one = |effect: Json| may(json!([effect]), json!([]));
    assert_eq!(
        one(json!({"choose": {"what": {"word": ["left", "right"]}}})),
        "Spell: choose left or right?"
    );
    assert_eq!(
        one(json!({"they_scry": {"who": "each_opponent", "count": 2}})),
        "Spell: have Player 2 scry 2?"
    );
    assert_eq!(
        one(json!({"dig_until": {"until": {"type": "creature"}}})),
        "Spell: reveal cards from the library until there is a creature card?"
    );
    assert_eq!(
        one(json!({"lose_counters": {"kind": "rad"}})),
        "Spell: lose all rad counters?"
    );
    assert_eq!(
        one(json!({"later": {"when": {"step_begins": {"step": "upkeep"}}, "do": [{"draw": {}}]}})),
        "Spell: draw a card later?"
    );
    assert_eq!(
        one(json!({"modify": {"what": {"each": {"not": "tapped"}}, "gives": [{"add_supertype": "snow"}]}})),
        "Spell: make each untapped permanent snow?"
    );
    assert_eq!(
        one(json!({"destroy": {"each": {"any_of": [{"color": "U"}, {"color": "B"}]}}})),
        "Spell: destroy each blue or black permanent?"
    );
    let kinds = ["artifact", "battle", "creature", "enchantment", "land", "planeswalker"];
    let lasting: Vec<Json> = kinds.iter().map(|k| json!({"type": k})).collect();
    let two = json!({"pick": {"from": {"top_cards": {"count": 4}}, "what": {"any_of": lasting}, "count": 2}});
    assert_eq!(
        may(json!([two, {"return_to_hand": "last"}]), json!([])),
        "Spell: choose 2 permanent cards, then put them into your hand?"
    );
    assert_eq!(
        may(
            json!([{"skip_step": {"who": "you", "step": "draw"}}, {"gain_life": {"amount": 2}}]),
            json!([])
        ),
        "Spell: skip the next draw step, then gain 2 life?"
    );
    assert_eq!(one(json!({"skip_turn": "you"})), "Spell: skip the next turn?");
    // What nobody has words for yet.
    let odd = json!([{"set_time": "night"}]);
    assert_eq!(may(odd.clone(), json!([])), "Use the effect of Spell?");
    assert_eq!(
        may(json!([{"draw": {}}, odd[0]]), json!([])),
        "Spell: draw a card, and more?"
    );
}

/// Rules 118.12 and 118.12b: the cost, what it is for, and what happens
/// otherwise, from the point of view of whoever is asked.
#[test]
fn what_a_payment_does() {
    let pay = |pay: Json| asks(json!([{"pay": pay}]));
    assert_eq!(
        pay(json!({"cost": [{"pay_life": 2}], "then": [{"draw": {}}]})),
        "Spell: pay 2 life to draw a card?"
    );
    let discard = json!([{"discard": {}}]);
    assert_eq!(
        pay(json!({"who": "each_opponent", "cost": discard,
            "else": [{"lose_life": {"who": "that_player", "amount": 4}}]})),
        "Spell: discard a card? If not, lose 4 life."
    );
    assert_eq!(
        pay(json!({"who": "each_opponent", "cost": discard, "else": [{"draw": {"who": "you"}}]})),
        "Spell: discard a card? If not, have Player 1 draw a card."
    );
    assert_eq!(
        pay(json!({"cost": [{"discard": {}}], "then": [{"set_time": "night"}]})),
        "Pay for Spell: discard a card?"
    );
}

/// Rule 702.24a: cumulative upkeep can ask for something to happen, each time
/// once more.
#[test]
fn what_is_done_to_pay() {
    let vortex = json!({"types": ["enchantment"], "keywords": [{"cumulative_upkeep": [{"do": [{"draw": {}}]}]}]});
    let mut t = game(vec![card("Vortex", vortex)]).field(A, &["Vortex"]).start();
    let mut asked = vec![];
    for turn in [3, 5] {
        t.go_to_turn(turn, Step::Upkeep);
        t.resolve();
        asked.push(question(&t));
        t.yes();
    }
    assert_eq!(
        asked,
        [
            "Vortex: draw a card? If not, sacrifice Vortex.",
            "Vortex: draw a card, 2 times? If not, sacrifice Vortex."
        ]
    );
}

/// Rule 702.24a: the same life for each counter adds up.
#[test]
fn life_for_each_counter() {
    let chasm = json!({"types": ["enchantment"], "keywords": [{"cumulative_upkeep": [{"pay_life": 2}]}]});
    let mut t = game(vec![card("Chasm", chasm)]).field(A, &["Chasm"]).start();
    t.go_to_turn(3, Step::Upkeep);
    t.resolve();
    t.yes();
    t.go_to_turn(5, Step::Upkeep);
    t.resolve();
    assert_eq!(question(&t), "Chasm: pay 4 life? If not, sacrifice Chasm.");
}

/// Rule 602.2b: an option says what the cost asks for.
#[test]
fn what_an_ability_costs() {
    let costs = json!([
        [{"mana": "{1}"}, "tap", {"exile": {"what": {"type": "creature"}, "from": "graveyard"}}],
        [{"sacrifice": {"what": {"all": [{"type": "creature"}, {"power_at_least": 2}]}}}],
        [{"discard": {"count": "x"}}],
        [{"remove_counters": {"kind": "charge", "count": 2}}],
        [{"put": {"from": "hand", "to": "library"}}],
    ]);
    let of = |c: &Json| json!({"activated": {"cost": c, "do": {"effects": [{"gain_life": {"amount": 1}}]}}});
    let all: Vec<Json> = costs.as_array().unwrap().iter().map(of).collect();
    let rock = card("Rock", json!({"types": ["artifact"], "abilities": all}));
    let mut setup = game(vec![rock, creature("Bear", 2, 2), mana_rock("Stone", "{C}")])
        .field(A, &["Rock", "Bear", "Stone"])
        .hand(A, &["Bear"]);
    setup.seat(A).graveyard = vec!["Bear".into()];
    let t = setup.start();
    let all = options(&t);
    let uses: Vec<&String> = all.iter().filter(|o| o.starts_with("Use Rock")).collect();
    let costs: Vec<&str> = uses.iter().map(|o| o.split_once(" (").unwrap().1).collect();
    assert_eq!(
        costs,
        [
            "{1}, {T}, exile a creature card from your graveyard)",
            "sacrifice a creature with power 2 or more)",
            "discard X cards)",
            "put a card from your hand on top of the library)",
        ]
    );
}

/// Rule 107.3: how often a cost can be paid.
#[test]
fn how_often_it_can_be_paid() {
    let pay = |cost: Json| {
        let pay = json!([{"pay": {"cost": cost, "then": [{"gain_life": {"amount": "x"}}]}}]);
        let spell = instant("Spell", &[], pay);
        let mut t = game(vec![spell, mana_rock("Rock", "{C}")])
            .field(A, &["Rock", "Rock", "Rock", "Rock"])
            .hand(A, &["Spell"])
            .start();
        t.cast(A, "Spell", &[]);
        t.resolve();
        question(&t)
    };
    let twice = json!([{"mana_x_times": "{1}"}, "nonzero_x", {"x_at_most": 2}]);
    assert_eq!(pay(twice), "Spell: pay {1} up to 2 times to gain life?");
    let often = json!([{"mana_x_times": "{1}"}, "nonzero_x"]);
    assert_eq!(pay(often), "Spell: pay {1} any number of times to gain life?");
}

/// The options are described too.
fn options(t: &Table) -> Vec<String> {
    t.options().iter().map(|c| t.game.describe(c)).collect()
}

/// Rules 601.2b and 700.2: what each mode does, and which costs there are to
/// choose from.
#[test]
fn what_a_mode_does() {
    let yours = json!({"all": [{"type": "creature"}, {"controller": "opponent"}]});
    let charm = json!({"spell": {"modes": [
        {"effects": [{"draw": {}}, {"lose_life": {"amount": 1}}]},
        {"targets": [{"what": {"permanent": yours}}], "effects": [{"destroy": {"target": 0}}]},
        {"targets": [{"what": {"player": "any"}}], "effects": [{"mill": {"who": {"target": 0}, "count": 5}}]},
        {"effects": [{"set_time": "night"}]},
        {"text": "End it all.", "effects": [{"set_time": "night"}]}
    ]}});
    let price = json!({"additional_costs": [{"one_of": [
        {"discard": {}}, [{"pay_life": 3}], {"sacrifice": {"what": {"type": "creature"}, "count": 2}}
    ]}]});
    let bear = creature("Bear", 2, 2);
    let mut t = game(vec![sorcery("Charm", charm), bear])
        .field(A, &["Bear", "Bear"])
        .field(B, &["Bear"])
        .hand(A, &["Charm", "Bear"])
        .start();
    t.cast(A, "Charm", &[]);
    assert_eq!(question(&t), "Choose a mode for Charm.");
    assert_eq!(
        options(&t),
        [
            "Mode 1: draw a card, then lose 1 life",
            "Mode 2: destroy a creature an opponent controls",
            "Mode 3: have a player mill 5 cards",
            "Mode 4",
            "Mode 5: End it all.",
        ]
    );
    let priced = with(sorcery("Priced", json!({"spell": {"effects": []}})), price);
    let mut t = game(vec![priced, creature("Bear", 2, 2)])
        .field(A, &["Bear", "Bear"])
        .hand(A, &["Priced", "Bear"])
        .start();
    t.cast(A, "Priced", &[]);
    assert_eq!(
        options(&t),
        [
            "Mode 1: discard a card",
            "Mode 2: pay 3 life",
            "Mode 3: sacrifice 2 creatures"
        ]
    );
}

/// The card's description of a mode is more exact, if it has one.
#[test]
fn a_mode_in_the_words_of_the_card() {
    let big = json!({"all": [{"type": "creature"}, {"power_at_least": 3}]});
    let modes = json!([
        {"targets": [{"what": {"permanent": big}}], "effects": [{"exile": {"target": 0}}]},
        {"effects": [{"set_time": "night"}]},
    ]);
    let says = |text: &str| {
        let text = text.to_string();
        let charm = json!({"spell": {"modes": modes}, "text": text});
        let mut t = game(vec![sorcery("Charm", charm), creature("Giant", 3, 3)])
            .field(B, &["Giant"])
            .hand(A, &["Charm"])
            .start();
        t.cast(A, "Charm", &[]);
        options(&t)
    };
    let exact = [
        "Mode 1: exile target creature with power 3 or more",
        "Mode 2: it is night, and nobody sleeps",
    ];
    let both = "exile target creature with power 3 or more; or it is night, and nobody sleeps";
    assert_eq!(says(&format!("Choose 1: {both}.")), exact);
    assert_eq!(says(&format!("Flash. Choose 1 to 2: {both}. Draw 1.")), exact);
    // Nothing is made up if the words don't fit.
    for other in [
        "",
        "Choose 1: it is night.",
        "Choose 1 of these, then if that happened: a; or b.",
    ] {
        assert_eq!(
            says(other),
            ["Mode 1: exile a creature with power 3 or more", "Mode 2"],
            "{other}"
        );
    }
}

/// What a filter says is in the words, and several things are in the plural.
#[test]
fn what_is_paid_with() {
    let tap = |what: Json| {
        let cost = json!([{"tap_others": {"what": what, "count": 2}}]);
        let drum = json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": cost, "do": {"effects": [{"draw": {}}]}}}
        ]});
        let bird = with(
            creature("Bird", 3, 1),
            json!({"colors": ["W"], "keywords": ["flying"], "subtypes": ["Bird"]}),
        );
        let mut t = game(vec![card("Drum", drum), bird])
            .field(A, &["Drum", "Bird", "Bird", "Bird"])
            .start();
        t.activate(A, "Drum", &[]);
        question(&t)
    };
    let (creature, artifact) = (json!({"type": "creature"}), json!({"type": "artifact"}));
    for (what, says) in [
        (json!({"any_of": [artifact, creature]}), "artifacts or creatures"),
        (
            json!({"any_of": [artifact, creature, {"type": "land"}]}),
            "artifacts, creatures or lands",
        ),
        (
            json!({"any_of": [{"color": "W"}, {"color": "U"}]}),
            "white or blue permanents",
        ),
        (
            json!({"any_of": [{"subtype": "Bird"}, {"subtype": "Elf"}]}),
            "Birds or Elves",
        ),
        (
            json!({"all": [creature, {"keyword": "flying"}, {"power_at_least": 2}]}),
            "creatures with flying and power 2 or more",
        ),
        (
            json!({"all": [creature, {"not": {"keyword": "reach"}}]}),
            "creatures without reach",
        ),
    ] {
        assert_eq!(tap(what), format!("Choose what to use: tap 2 {says}."));
    }
}

/// What happens with a card that somebody picks.
#[test]
fn what_a_pick_does() {
    let library = json!({"top_cards": {"count": 3}});
    let pick = |then: Json| {
        let mut all = vec![json!({"pick": {"from": library, "count": 2}})];
        all.extend(then.as_array().unwrap().iter().cloned());
        asks(json!(all))
    };
    assert_eq!(
        pick(json!([{"return_to_hand": "last"}, {"put_into_graveyard": "rest"}])),
        "Choose a card for Spell, up to 2 more: put it into your hand, then put the rest into the graveyard."
    );
    assert_eq!(
        pick(json!([{"set_time": "night"}])),
        "Choose a card for Spell, up to 2 more."
    );
}

/// Rule 101.4: everybody chooses one of each kind, and a limit is in the words.
#[test]
fn which_ones_can_be_picked() {
    let picks = |limit: Json, then: Json, more: &[&str]| {
        let from = json!({"each": {"controller": "you"}});
        let pick = json!({"pick": {"who": "you", "from": from, "any_number": true, "limit": limit}});
        let spell = sorcery("Spell", json!({"spell": {"effects": [pick, then]}}));
        let golem = card(
            "Golem",
            json!({"types": ["artifact", "creature"], "power": 1, "toughness": 1}),
        );
        let rock = card("Rock", json!({"types": ["artifact"]}));
        let mut t = game(vec![spell, golem, rock, creature("Bear", 2, 2)])
            .field(A, &["Golem", "Rock", "Bear"])
            .hand(A, &["Spell"])
            .start();
        t.cast(A, "Spell", &[]);
        t.resolve();
        let mut all = vec![question(&t)];
        for name in more {
            let id = t.on_field(name);
            t.submit(Choice::Object(id));
            all.push(question(&t));
        }
        all
    };
    let kinds = json!({"each_of": [{"type": "artifact"}, {"type": "creature"}, {"type": "enchantment"}]});
    let rest = json!({"controller_sacrifices": {"except": [{"each": {"controller": "you"}}, "picked"]}});
    assert_eq!(
        picks(kinds, rest, &["Rock"]),
        [
            "Choose an artifact or a creature for Spell, up to 2 more: sacrifice the rest.",
            "Choose a creature for Spell: sacrifice the rest."
        ]
    );
    let total = json!({"total": {"of": "power", "at_most": 2}});
    let asked = picks(total, json!({"exile": "last"}), &[]);
    assert_eq!(
        asked[0],
        "Choose a permanent for Spell, up to 3 more, with total power 2 or less: exile it."
    );
    let names = json!({"different": "name"});
    let asked = picks(names, json!({"phase_out": {"what": "last"}}), &[]);
    assert_eq!(
        asked[0],
        "Choose a permanent for Spell, up to 3 more, with different names: have it phase out."
    );
}

/// Rules 701.9b and 701.21a: how many, and what, as they are chosen one by one.
#[test]
fn what_is_lost() {
    let lose = |effect: Json| {
        let land = card("Cave", json!({"types": ["land"]}));
        let mut t = game(vec![
            instant("Spell", &[], json!([effect])),
            creature("Bear", 2, 2),
            land,
        ])
        .field(A, &["Bear", "Bear", "Bear", "Cave"])
        .hand(A, &["Spell", "Bear", "Bear", "Bear"])
        .start();
        t.cast(A, "Spell", &[]);
        t.resolve();
        let first = question(&t);
        let one = t.options()[0].clone();
        t.submit(one);
        [first, question(&t)]
    };
    assert_eq!(
        lose(json!({"discard": {"count": 2}})),
        ["Discard 2 cards.", "Discard another card."]
    );
    assert_eq!(
        lose(json!({"sacrifice": {"what": {"type": "creature"}, "count": 2}})),
        ["Sacrifice 2 creatures.", "Sacrifice another creature."]
    );
    assert_eq!(
        lose(json!({"sacrifice": {"what": "any", "any_number": true}})),
        [
            "Sacrifice any number of permanents.",
            "Sacrifice any number of permanents."
        ]
    );
}

/// Rule 601.2b: what can be paid on top of the mana cost.
#[test]
fn what_else_can_be_paid() {
    let extra = |name: &str, cost: Json| {
        let more = json!({"optional_costs": [{"name": name, "cost": cost}]});
        let dragon = with(creature("Dragon", 4, 4), json!({"subtypes": ["Dragon"]}));
        let spell = with(instant("Spell", &[], json!([{"draw": {}}])), more);
        let mut t = game(vec![spell, dragon, mana_rock("Rock", "{C}")])
            .field(A, &["Dragon", "Rock", "Rock"])
            .hand(A, &["Spell", "Dragon"])
            .start();
        t.give_priority(A);
        let id = t.in_hand(A, "Spell");
        t.submit(Choice::Cast(id));
        question(&t)
    };
    let dragon = json!({"subtype": "Dragon"});
    assert_eq!(extra("kicker", json!("{2}")), "Pay {2} for kicker?");
    assert_eq!(extra("kicker {2}", json!("{2}")), "Pay {2} for kicker?");
    let sacrifice = json!([{"sacrifice": {"what": {"type": "creature"}}}]);
    assert_eq!(extra("casualty", sacrifice), "Sacrifice a creature for casualty?");
    assert_eq!(
        extra("additional", json!([{"reveal": {"what": dragon}}])),
        "Reveal a Dragon card?"
    );
    assert_eq!(
        extra("additional", json!([{"behold": {"what": dragon}}])),
        "Behold a Dragon?"
    );
    assert_eq!(
        extra("gift", json!(["promise_opponent"])),
        "Promise a gift to an opponent?"
    );
}

/// Rule 601.2h: what is asked for while objects are chosen for a cost.
#[test]
fn what_it_is_chosen_for() {
    let cost = json!([{"exile": {"what": {"type": "creature"}, "count": 2}}]);
    let spell = with(
        instant("Spell", &[], json!([{"draw": {}}])),
        json!({"additional_costs": cost}),
    );
    let mut s = game(vec![spell, creature("Bear", 2, 2)]).hand(A, &["Spell"]);
    s.seat(A).graveyard = vec!["Bear".into(); 3];
    let mut t = s.start();
    t.give_priority(A);
    let id = t.in_hand(A, "Spell");
    t.submit(Choice::Cast(id));
    let cost = "exile 2 creature cards from your graveyard";
    assert_eq!(question(&t), format!("Choose what to use: {cost}."));
    let first = t.game.decision().unwrap().options[0].clone();
    t.submit(first);
    assert_eq!(question(&t), format!("Choose what to use, 1 so far: {cost}."));
}

/// An effect that names a price for casting says so, as nothing on the card does.
#[test]
fn what_casting_it_costs() {
    let cast = |cost: Json| {
        let hand = json!({"cards_in": {"zone": "hand", "who": "you"}});
        let spell = instant("Spell", &[], json!([{"cast": {"what": hand, "cost": cost}}]));
        let bear = with(creature("Bear", 2, 2), json!({"cost": "{1}{G}"}));
        let mut t = game(vec![spell, bear])
            .field(A, &["Bear"])
            .hand(A, &["Spell", "Bear"])
            .start();
        t.cast(A, "Spell", &[]);
        t.resolve();
        question(&t)
    };
    assert_eq!(
        cast(json!({"pay_life": {"mana_value_of": "this"}})),
        "Cast Bear? To do that, pay 2 life."
    );
    assert_eq!(
        cast(json!([{"sacrifice": {"what": {"type": "creature"}}}])),
        "Cast Bear? To do that, sacrifice a creature."
    );
}

/// Rule 400.2: the question doesn't name a card that its reader can't see.
#[test]
fn what_nobody_has_seen() {
    let hand = json!({"cards_in": {"zone": "hand", "who": "each_opponent"}});
    let asked = may(json!([{"exile": hand}]), json!([]));
    assert_eq!(asked, "Spell: exile a card?");
    let own = json!({"cards_in": {"zone": "hand", "who": "you"}});
    let asked = may(json!([{"exile": own}]), json!([]));
    assert_eq!(asked, "Spell: exile Bear?");
}
