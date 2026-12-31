//! Rarer costs: beholding (rule 701.4), putting cards somewhere, "any number of",
//! a card with mana value X, untapping, half of the life.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

/// An enchantment that does this for a cost: gain 1 life, or `effects`.
fn shrine(cost: Json, effects: Json) -> Json {
    card(
        "Shrine",
        json!({"types": ["enchantment"], "abilities": [{"activated": {"cost": cost, "do": {"effects": effects}}}]}),
    )
}
fn gain(n: impl Into<Json>) -> Json {
    json!([{"gain_life": {"amount": n.into()}}])
}
/// An instant that gains 1 life for this additional cost.
fn chant(cost: Json) -> Json {
    card(
        "Chant",
        json!({"types": ["instant"], "additional_costs": cost, "spell": {"effects": gain(1)}}),
    )
}
/// Uses the only ability of the shrine and picks these things for the cost.
fn use_it(t: &mut Table, picks: &[&str]) {
    let all = t.activations("Shrine");
    t.submit(all[0].clone());
    pick(t, picks);
    t.resolve_all();
}
fn pick(t: &mut Table, picks: &[&str]) {
    for name in picks {
        let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == *name);
        let c = t
            .options()
            .iter()
            .find(is)
            .unwrap_or_else(|| panic!("{name}: {:?}", t.options()))
            .clone();
        t.submit(c);
    }
    assert!(t.has_priority(), "{:?}", t.kind());
}
fn revealed(t: &Table) -> usize {
    let shown = |e: &&Event| matches!(e, Event::Revealed { .. });
    t.log.iter().filter(shown).count()
}
fn dragon(name: &str) -> Json {
    with(creature(name, 4, 4), json!({"subtypes": ["Dragon"]}))
}
fn is_dragon() -> Json {
    json!({"subtype": "Dragon"})
}
fn names(t: &Table, ids: &[ObjectId]) -> Vec<String> {
    ids.iter().map(|id| t.game.name(*id).to_string()).collect()
}

// ---- Behold ----

/// A Dragon card in the hand is shown, a Dragon permanent only chosen. Both stay.
#[test]
fn beholding() {
    let cards = vec![
        chant(json!([{"behold": {"what": is_dragon()}}])),
        dragon("Ryu"),
        dragon("Wyrm"),
        creature("Bear", 2, 2),
    ];
    for (name, shows) in [("Ryu", 1), ("Wyrm", 0)] {
        let mut t = game(cards.clone())
            .field(A, &["Wyrm", "Bear"])
            .field(B, &["Wyrm"])
            .hand(A, &["Chant", "Ryu", "Bear"])
            .start();
        t.submit(Choice::Cast(t.in_hand(A, "Chant")));
        assert_eq!(t.options().len(), 2, "not those of others");
        pick(&mut t, &[name]);
        t.resolve_all();
        assert_eq!((t.life(A), revealed(&t)), (21, shows));
        assert!(t.holds(A, "Ryu") && t.lives("Wyrm"));
    }
    let t = game(cards)
        .field(A, &["Bear"])
        .field(B, &["Wyrm"])
        .hand(A, &["Chant"])
        .start();
    assert!(!t.castable("Chant"));
}

/// "Behold a Dragon and exile it. When this leaves the battlefield, return the
/// exiled card to its owner's hand." The spell exiles it, the permanent finds it.
#[test]
fn beholding_and_exiling() {
    let exiled = json!({"cards_in": {"zone": "exile", "who": "each_player", "filter": "exiled_with_this"}});
    let champion = with(
        creature("Champion", 5, 5),
        json!({
            "additional_costs": [{"behold": {"what": is_dragon(), "exile": true}}],
            "abilities": [{"triggered": {"when": {"leaves": "this"}, "do": {"effects": [{"return_to_hand": exiled}]}}}]
        }),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![champion, kill, dragon("Ryu"), dragon("Wyrm")])
        .field(A, &["Wyrm"])
        .hand(A, &["Champion", "Ryu", "Kill", "Kill"])
        .start();
    t.submit(Choice::Cast(t.in_hand(A, "Champion")));
    pick(&mut t, &["Wyrm"]);
    t.resolve_all();
    assert!(t.lives("Champion") && t.in_exile("Wyrm") && !t.lives("Wyrm"));
    let it = t.target("Champion");
    t.cast_and_resolve(A, "Kill", &[it]);
    t.resolve_all();
    assert!(!t.in_exile("Wyrm") && t.holds(A, "Wyrm") && t.holds(A, "Ryu"));
}

// ---- Putting cards somewhere ----

/// A card that an opponent owns goes from exile to their graveyard.
#[test]
fn processing() {
    let cost = json!([{"put": {"what": {"owner": "opponent"}, "from": "exile", "to": "graveyard", "anyones": true}}]);
    let banish = instant(
        "Banish",
        &[json!({"permanent": "any"})],
        json!([{"exile": {"target": 0}}]),
    );
    let mut t = game(vec![
        shrine(cost, gain(1)),
        banish,
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
    ])
    .field(A, &["Shrine", "Wolf"])
    .field(B, &["Bear"])
    .hand(A, &["Banish", "Banish"])
    .start();
    for name in ["Wolf", "Bear"] {
        assert!(t.activations("Shrine").is_empty());
        let it = t.target(name);
        t.cast_and_resolve(A, "Banish", &[it]);
    }
    use_it(&mut t, &["Bear"]);
    assert!(t.in_graveyard(B, "Bear") && t.in_exile("Wolf"));
    assert_eq!(t.life(A), 21);
    assert!(t.activations("Shrine").is_empty());
}

/// From the hand onto the library, and from the graveyard under it.
#[test]
fn library_as_a_cost() {
    let top = json!([{"put": {"from": "hand", "to": "library"}}]);
    let mut t = game(vec![
        shrine(top, gain(1)),
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
    ])
    .field(A, &["Shrine"])
    .hand(A, &["Bear", "Wolf"])
    .library_size(A, 3)
    .start();
    use_it(&mut t, &["Wolf"]);
    use_it(&mut t, &["Bear"]);
    let library = names(&t, &t.game.player(A).library.clone());
    assert_eq!(
        library,
        ["Pebble", "Pebble", "Pebble", "Wolf", "Bear"],
        "the last one is the top"
    );
    assert!(t.activations("Shrine").is_empty());

    let bottom = json!([{"put": {"count": 2, "from": "graveyard", "to": "library", "bottom": true}}]);
    let mut s = game(vec![
        shrine(bottom, gain(1)),
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
    ])
    .field(A, &["Shrine"])
    .library_size(A, 2);
    s.seat(A).graveyard = vec!["Bear".into(), "Wolf".into(), "Bear".into()];
    let mut t = s.start();
    use_it(&mut t, &["Wolf", "Bear"]);
    let mut under = names(&t, &t.game.player(A).library[..2]);
    under.sort();
    assert_eq!(
        (under, t.game.player(A).library.len()),
        (vec!["Bear".into(), "Wolf".into()], 4)
    );
    assert!(t.activations("Shrine").is_empty(), "only one card is left");
}

/// "Put this card from your graveyard on the bottom of your library"
#[test]
fn this_card_to_the_bottom() {
    let back = json!({"activated": {"cost": [{"mana": "{0}"}, "this_to_bottom"], "from": "graveyard", "do": {"effects": gain(2)}}});
    let ghost = with(creature("Ghost", 1, 1), json!({"abilities": [back]}));
    let mut s = game(vec![ghost]).library_size(A, 2);
    s.seat(A).graveyard = vec!["Ghost".into()];
    let mut t = s.start();
    let id = t.game.player(A).graveyard[0];
    let c = t.activations_of(id)[0].clone();
    t.submit(c);
    t.resolve_all();
    assert_eq!((t.life(A), t.in_graveyard(A, "Ghost")), (22, false));
    assert_eq!(names(&t, &t.game.player(A).library.clone())[0], "Ghost");
}

/// The creature card nearest to the top of the graveyard, whatever lies on it.
#[test]
fn the_top_creature_card() {
    let cost = json!([{"exile": {"what": {"type": "creature"}, "top": true}}]);
    let mut s = game(vec![
        shrine(cost, gain(1)),
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
    ])
    .field(A, &["Shrine"]);
    s.seat(A).graveyard = vec!["Bear".into(), "Wolf".into(), "Pebble".into()];
    let mut t = s.start();
    for name in ["Wolf", "Bear"] {
        assert!(!t.in_exile(name));
        use_it(&mut t, &[name]);
        assert!(t.in_exile(name));
    }
    assert!(t.activations("Shrine").is_empty() && t.in_graveyard(A, "Pebble"));
}

// ---- Numbers ----

/// "Exile a blue card with mana value X from your hand": X can only be what is there.
#[test]
fn a_card_with_mana_value_x() {
    let what = json!({"all": [{"color": "U"}, {"mana_value_at_least": "x"}, {"mana_value_at_most": "x"}]});
    let ways = json!([{"name": "exile", "cost": [{"exile": {"what": what, "from": "hand"}}]}]);
    let shoal = card(
        "Shoal",
        json!({"types": ["instant"], "cost": "{X}{U}{U}", "colors": ["U"], "ways": ways, "spell": {"effects": gain("x")}}),
    );
    let costs = |name: &str, cost: &str| with(creature(name, 1, 1), json!({"cost": cost}));
    let cards = vec![
        shoal,
        costs("Fish", "{1}{U}"),
        costs("Whale", "{4}{U}{U}"),
        costs("Bear", "{1}{G}"),
    ];
    let mut t = game(cards.clone()).hand(A, &["Shoal", "Fish", "Whale", "Bear"]).start();
    let free = |c: &&Choice| matches!(c, Choice::CastAs { .. });
    let c = t.options().iter().find(free).unwrap().clone();
    t.submit(c);
    assert_eq!(t.asked(), "choose_x");
    assert_eq!(t.options(), [Choice::Number(2), Choice::Number(6)]);
    t.submit(Choice::Number(6));
    pick(&mut t, &["Whale"]);
    t.resolve_all();
    assert_eq!(t.life(A), 26);
    let t = game(cards).hand(A, &["Shoal", "Bear"]).start();
    assert_eq!(t.options(), [Choice::Pass]);
}

/// "Sacrifice any number of creatures" is X, and "one or more" is an X that is not 0.
#[test]
fn any_number() {
    let any = json!({"sacrifice": {"what": {"type": "creature"}, "count": "x"}});
    let gone = gain(json!({"times": [3, {"count_sel": "paid"}]}));
    let cards = |cost: Json| vec![shrine(cost, gone.clone()), creature("Bear", 2, 2)];
    let mut t = game(cards(json!([any])))
        .field(A, &["Shrine", "Bear", "Bear", "Bear"])
        .start();
    let c = t.activations("Shrine")[0].clone();
    t.submit(c);
    assert_eq!(t.options().len(), 4);
    t.submit(Choice::Number(2));
    pick(&mut t, &["Bear", "Bear"]);
    t.resolve_all();
    assert_eq!((t.life(A), t.all_on_field("Bear").len()), (26, 1));
    let t = game(cards(json!([any, "nonzero_x"]))).field(A, &["Shrine"]).start();
    assert!(t.activations("Shrine").is_empty());
}

/// "Sacrifice all creatures you control": there is nothing to choose, and none is enough.
#[test]
fn all_of_them() {
    let mine = json!({"all": [{"type": "creature"}, {"controller": "you"}]});
    let all = json!([{"sacrifice": {"what": {"type": "creature"}, "count": {"count": mine}}}]);
    let mut t = game(vec![shrine(all, gain(1)), creature("Bear", 2, 2)])
        .field(A, &["Shrine", "Bear", "Bear"])
        .field(B, &["Bear"])
        .start();
    use_it(&mut t, &[]);
    assert_eq!((t.life(A), t.all_on_field("Bear").len()), (21, 1));
    use_it(&mut t, &[]);
    assert_eq!(t.life(A), 22);
}

/// Creatures with total power 6 or more, and as many as the player likes.
#[test]
fn enough_power() {
    let cost = json!([{"sacrifice": {"what": {"type": "creature"}, "power": 6}}]);
    let cards = vec![shrine(cost, gain(1)), creature("Bear", 2, 2), creature("Ox", 5, 5)];
    let mut t = game(cards.clone()).field(A, &["Shrine", "Bear", "Ox", "Ox"]).start();
    let c = t.activations("Shrine")[0].clone();
    t.submit(c);
    for name in ["Bear", "Ox"] {
        assert!(!t.options().contains(&Choice::Done));
        let id = Choice::Object(t.all_on_field(name)[0]);
        t.submit(id);
    }
    t.submit(Choice::Done);
    t.resolve_all();
    assert_eq!((t.life(A), t.lives("Bear"), t.all_on_field("Ox").len()), (21, false, 1));
    let t = game(cards).field(A, &["Shrine", "Ox"]).start();
    assert!(t.activations("Shrine").is_empty());
}

/// "Pay half your life, rounded up"
#[test]
fn half_the_life() {
    let half = json!({"half": {"of": {"life_of": "you"}, "rounded_up": true}});
    let mut t = game(vec![shrine(json!([{"pay_life": half}]), json!([{"draw": {}}]))])
        .field(A, &["Shrine"])
        .life(A, 13)
        .start();
    for left in [6, 3, 1] {
        use_it(&mut t, &[]);
        assert_eq!(t.life(A), left);
    }
}

// ---- The rest ----

#[test]
fn showing_the_whole_hand() {
    let mut t = game(vec![
        shrine(json!(["reveal_hand"]), gain(json!({"count_sel": "paid"}))),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Shrine"])
    .hand(A, &["Bear", "Bear", "Bear"])
    .start();
    use_it(&mut t, &[]);
    assert_eq!((t.life(A), revealed(&t), t.hand_size(A)), (23, 3, 3));
}

/// Tapped creatures, for each cost another one.
#[test]
fn untapping_others() {
    let mine = json!({"all": [{"type": "creature"}, {"controller": "you"}]});
    let cost = json!([{"untap_others": {"what": mine, "count": 2}}]);
    let mut t = game(vec![
        shrine(cost, gain(1)),
        creature("Bear", 2, 2),
        creature("Wolf", 2, 2),
        creature("Cat", 1, 1),
    ])
    .field(A, &["Shrine", "Bear", "Wolf", "Cat"])
    .start();
    assert!(t.activations("Shrine").is_empty());
    t.attack(&["Bear", "Wolf"]);
    t.until(|t| t.has_priority());
    t.give_priority(A);
    let c = t.activations("Shrine")[0].clone();
    t.submit(c);
    assert_eq!(t.options().len(), 2, "only the tapped ones");
    pick(&mut t, &["Wolf", "Bear"]);
    assert!(!t.object("Bear").tapped && !t.object("Wolf").tapped);
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

/// "This can't be sacrificed": not for an effect and not for a cost. "Spells and
/// abilities your opponents control can't cause you to sacrifice permanents."
#[test]
fn nothing_to_sacrifice() {
    let give_up = json!([{"sacrifice": {"who": "each_player", "what": {"type": "creature"}}}]);
    let unless = json!([{"pay": {"who": "each_opponent", "cost": [{"sacrifice": {"what": {"type": "creature"}}}],
        "else": [{"lose_life": {"who": "each_opponent", "amount": 3}}]}}]);
    let safe = json!({"static": {"affects": "this", "gives": [{"rule": "cant_be_sacrificed"}]}});
    let spared = json!({"rules_for": {"rules": [{"cant_be_made_to": ["sacrifice", "discard"]}]}});
    let altar = json!({"activated": {"cost": [{"sacrifice": {"what": {"type": "creature"}}}], "do": {"effects": [{"draw": {}}]}}});
    let cards = || {
        vec![
            with(creature("Rock", 1, 1), json!({"abilities": [safe]})),
            creature("Bear", 2, 2),
            card("Angel", json!({"types": ["enchantment"], "abilities": [spared]})),
            card("Altar", json!({"types": ["artifact"], "abilities": [altar]})),
            instant("Edict", &[], give_up.clone()),
            instant("Toll", &[], unless.clone()),
            instant("Rot", &[], json!([{"discard": {"who": "each_player", "count": 1}}])),
        ]
    };
    let mut t = game(cards())
        .field(A, &["Rock", "Altar"])
        .field(B, &["Rock", "Bear"])
        .hand(A, &["Edict", "Toll"])
        .start();
    assert!(t.activations("Altar").is_empty());
    t.cast_and_resolve(A, "Edict", &[]);
    assert!(!t.lives("Bear"));
    assert_eq!(t.all_on_field("Rock").len(), 2);
    t.cast_and_resolve(A, "Toll", &[]);
    assert_eq!(t.life(B), 17);

    // Edict and Rot come from an opponent of B, and B has nothing to choose.
    let mut t = game(cards())
        .field(A, &["Bear"])
        .field(B, &["Angel", "Bear", "Altar"])
        .hand(A, &["Edict", "Toll", "Rot", "Rock"])
        .hand(B, &["Edict", "Rock"])
        .start();
    t.cast_and_resolve(A, "Toll", &[]);
    assert_eq!((t.life(B), t.all_on_field("Bear").len()), (17, 2));
    t.cast(A, "Rot", &[]);
    t.resolve();
    assert_eq!((t.asked().as_str(), t.player_to_act()), ("discard", A));
    t.submit(Choice::Object(t.in_hand(A, "Rock")));
    assert_eq!((t.asked().as_str(), t.hand_size(A), t.hand_size(B)), ("priority", 1, 2));
    t.cast_and_resolve(A, "Edict", &[]);
    assert_eq!(t.now("Bear").controller, B);
    assert_eq!(t.all_on_field("Bear").len(), 1);
    // Their own spells and costs are something else.
    t.give_priority(B);
    assert!(!t.activations("Altar").is_empty());
    t.cast_and_resolve(B, "Edict", &[]);
    assert!(!t.lives("Bear"));
}
