//! Rules for players, emblems, cards exiled until something leaves, extra
//! phases, skipped steps and turns, and life totals (rules 114, 119, 402, 500,
//! 607, 610, 702.11).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
/// An enchantment that changes the rules for some players.
fn rule(name: &str, who: &str, rules: Json) -> Json {
    enchantment(name, json!([{"rules_for": {"who": who, "rules": rules}}]))
}
fn bolt() -> Json {
    let hit = json!([{"damage": {"amount": 3, "to": {"target": 0}}}]);
    instant("Bolt", &[json!("any_target")], hit)
}
fn salve() -> Json {
    instant("Salve", &[], json!([{"gain_life": {"amount": 4}}]))
}
fn shatter() -> Json {
    instant(
        "Shatter",
        &[json!({"permanent": "any"})],
        json!([{"destroy": {"target": 0}}]),
    )
}
fn jail() -> Json {
    let on = json!({"permanent": {"not": {"type": "land"}}});
    let enters = json!({"triggered": {"when": {"enters": "this"}, "do": {
        "targets": [{"what": on}], "effects": [{"exile_until_leaves": {"target": 0}}]
    }}});
    enchantment("Jail", json!([enters]))
}
/// Announces the spell, looks at its targets and takes it back.
fn targets_of(t: &mut Table, p: PlayerId, name: &str) -> Vec<Target> {
    t.give_priority(p);
    let id = t.game.player(p).hand.iter().copied().find(|c| t.game.name(*c) == name);
    t.submit(Choice::Cast(id.unwrap()));
    let target = |c: &Choice| match c {
        Choice::Target(t) => Some(*t),
        _ => None,
    };
    let out = t.options().iter().filter_map(target).collect();
    t.game.take_back().unwrap();
    out
}

/// Rules 702.11c, 702.16b and 702.18a: who can target a player, and with what.
#[test]
fn hexproof_shroud_and_protection_for_players() {
    let cards = vec![
        with(bolt(), json!({"colors": ["R"]})),
        rule("Veil", "you", json!(["hexproof"])),
        rule("Fog Wall", "you", json!(["shroud"])),
        rule("Warm Coat", "you", json!([{"protection": {"color": "R"}}])),
    ];
    let mut t = game(cards)
        .hand(A, &["Bolt", "Veil", "Fog Wall", "Warm Coat"])
        .hand(B, &["Bolt"])
        .start();
    let (a, b) = (Target::Player(A), Target::Player(B));
    t.cast_and_resolve(A, "Veil", &[]);
    assert_eq!(targets_of(&mut t, A, "Bolt"), [a, b]);
    assert_eq!(targets_of(&mut t, B, "Bolt"), [b]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast_and_resolve(A, "Fog Wall", &[]);
    assert_eq!(targets_of(&mut t, A, "Bolt"), [b]);

    let cards = vec![
        with(bolt(), json!({"colors": ["R"]})),
        rule("Warm Coat", "you", json!([{"protection": {"color": "R"}}])),
        with(creature("Imp", 2, 2), json!({"colors": ["R"]})),
        creature("Ox", 1, 4),
    ];
    let mut t = game(cards)
        .field(A, &["Imp", "Ox"])
        .field(B, &["Warm Coat"])
        .hand(A, &["Bolt"])
        .start();
    assert_eq!(targets_of(&mut t, A, "Bolt").first(), Some(&a));
    assert!(!targets_of(&mut t, A, "Bolt").contains(&b));
    // Combat damage does not target, but it is prevented (rule 702.16e).
    t.attack(&["Imp", "Ox"]);
    t.to(Step::EndCombat);
    assert_eq!(t.life(B), 19);
}

/// Rule 402.2, and 613.11: later rules about hand size count last.
#[test]
fn hand_size() {
    let cards = vec![
        rule("Library", "you", json!(["no_max_hand_size"])),
        rule("Small Bag", "each_opponent", json!([{"change_hand_size": -2}])),
        rule("Tiny Bag", "each_player", json!([{"max_hand_size": 1}])),
    ];
    let hand = ["Pebble"; 9];
    for (field, a, b) in [
        (&["Library"][..], 9, 7),
        (&["Small Bag"], 7, 5),
        (&["Tiny Bag", "Library"], 9, 1),
        (&["Library", "Tiny Bag"], 1, 1),
    ] {
        let mut t = game(cards.clone())
            .field(A, field)
            .hand(A, &hand)
            .hand(B, &hand)
            .start();
        t.go_to_turn(3, Step::Upkeep);
        assert_eq!((t.hand_size(A), t.hand_size(B)), (a, b), "{field:?}");
    }
}

fn lands_offered(t: &Table) -> usize {
    let land = |c: &&Choice| matches!(c, Choice::PlayLand(_));
    t.options().iter().filter(land).count()
}
fn play_a_land(t: &mut Table) {
    let land = |c: &&Choice| matches!(c, Choice::PlayLand(_));
    let c = t.options().iter().find(land).unwrap().clone();
    t.submit(c);
}

/// Rule 305.2: how many lands can be played.
#[test]
fn more_lands_and_none() {
    let cards = vec![
        rule("Garden", "you", json!([{"extra_lands": 1}])),
        rule("Eden", "each_player", json!(["any_number_of_lands"])),
        rule("Frost", "each_player", json!(["cant_play_lands"])),
        instant("Dig", &[], json!([{"rules_for": {"rules": [{"extra_lands": 1}]}}])),
    ];
    for (field, dig, lands) in [
        (&[][..], 0, 1),
        (&["Garden"], 0, 2),
        (&["Garden", "Garden"], 1, 4),
        (&["Eden"], 0, 6),
        (&["Eden", "Frost"], 0, 0),
    ] {
        let mut t = game(cards.clone())
            .field(A, field)
            .hand(A, &["Pebble", "Pebble", "Pebble", "Pebble", "Pebble", "Pebble", "Dig"])
            .start();
        for _ in 0..dig {
            t.cast_and_resolve(A, "Dig", &[]);
        }
        for _ in 0..lands {
            play_a_land(&mut t);
        }
        assert_eq!(lands_offered(&t), 0, "{field:?}");
    }
}

/// An effect of a resolved spell lasts only for the turn; the last known
/// answer to "how many" changes with the permanent.
#[test]
fn rules_for_this_turn_end() {
    let quiet = instant(
        "Hush",
        &[],
        json!([{"rules_for": {"who": "each_opponent", "rules": [{"cant_cast": {"what": {"not": {"type": "creature"}}}}]}}]),
    );
    let mut t = game(vec![quiet, salve(), keywords(creature("Moth", 1, 1), &["flash"])])
        .hand(A, &["Hush", "Salve"])
        .hand(B, &["Salve", "Moth"])
        .start();
    t.cast_and_resolve(A, "Hush", &[]);
    t.give_priority(B);
    assert!(!t.castable("Salve") && t.castable("Moth"));
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(B);
    assert!(t.castable("Salve"));
}

/// Rule 101.2: "can't cast" in all its forms.
#[test]
fn limits_on_casting() {
    let cards = vec![
        salve(),
        creature("Bear", 2, 2),
        rule("Law", "each_player", json!([{"cant_cast": {"limit": 1}}])),
        rule("Lens", "each_opponent", json!([{"cast_as_sorcery": "any"}])),
        rule("Cage", "each_player", json!([{"cant_cast": {"from": ["graveyard"]}}])),
        with(
            instant("Echoing Word", &[], json!([{"gain_life": {"amount": 1}}])),
            json!({"ways": [{"name": "flashback", "cost": [], "from": "graveyard", "exile_after": true}]}),
        ),
    ];
    let mut t = game(cards)
        .field(A, &["Law", "Lens", "Cage"])
        .hand(A, &["Salve", "Salve", "Echoing Word"])
        .hand(B, &["Salve"])
        .start();
    t.give_priority(B);
    assert!(!t.castable("Salve"), "only when they could cast a sorcery");
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(B);
    assert!(t.castable("Salve"));
    t.cast_and_resolve(B, "Salve", &[]);
    t.give_priority(A);
    t.cast_and_resolve(A, "Echoing Word", &[]);
    t.give_priority(A);
    assert!(!t.castable("Salve"), "one spell each turn");
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.castable("Salve") && !t.castable("Echoing Word"));
}

/// Abilities can't be activated; mana abilities only if the rule says so.
#[test]
fn limits_on_activating() {
    let cards = vec![
        mana_rock("Rock", "{C}"),
        card(
            "Spring",
            json!({"types": ["artifact"], "abilities": [
                {"activated": {"cost": ["tap"], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}
            ]}),
        ),
        rule(
            "Rust",
            "each_player",
            json!([{"cant_activate": {"what": {"type": "artifact"}}}]),
        ),
        rule(
            "Null",
            "each_player",
            json!([{"cant_activate": {"what": {"type": "artifact"}, "mana": true}}]),
        ),
        with(creature("Golem", 1, 1), json!({"cost": "{1}"})),
    ];
    for (field, spring, golem) in [
        (&["Rock", "Spring"][..], 1, true),
        (&["Rock", "Spring", "Rust"], 0, true),
        (&["Rock", "Spring", "Null"], 0, false),
    ] {
        let t = game(cards.clone()).field(A, field).hand(A, &["Golem"]).start();
        assert_eq!(
            (t.activations("Spring").len(), t.castable("Golem")),
            (spring, golem),
            "{field:?}"
        );
    }
}

/// Rules 119.7 and 119.8, and damage with "can't lose life" (120.3).
#[test]
fn life_that_does_not_change() {
    let cards = vec![
        bolt(),
        salve(),
        rule("Drought", "each_opponent", json!(["cant_gain_life"])),
        rule("Bubble", "you", json!(["cant_lose_life"])),
        rule("Grace", "you", json!(["survive_damage"])),
        instant(
            "Leech",
            &[],
            json!([{"lose_life": {"who": "each_player", "amount": 5}}]),
        ),
        with(
            instant("Blood Price", &[], json!([{"draw": {"count": 1}}])),
            json!({"additional_costs": [{"pay_life": 2}]}),
        ),
        watcher("Wake", json!({"loses_life": "any"})),
    ];
    let mut t = game(cards.clone())
        .field(A, &["Drought", "Bubble"])
        .hand(A, &["Bolt", "Leech", "Blood Price"])
        .hand(B, &["Salve"])
        .start();
    t.cast_and_resolve(B, "Salve", &[]);
    assert_eq!(t.life(B), 20);
    t.cast_and_resolve(A, "Bolt", &[Target::Player(A)]);
    t.cast_and_resolve(A, "Leech", &[]);
    assert_eq!((t.life(A), t.life(B)), (20, 15));
    t.give_priority(A);
    assert!(!t.castable("Blood Price"));

    let mut t = game(cards)
        .field(A, &["Grace"])
        .hand(A, &["Bolt", "Leech"])
        .life(A, 2)
        .life(B, 30)
        .start();
    t.cast_and_resolve(A, "Bolt", &[Target::Player(A)]);
    assert_eq!(t.life(A), 1);
    let lost = |e: &&Event| matches!(e, Event::LifeLost { player: A, amount: 1 });
    assert_eq!(t.log.iter().filter(lost).count(), 1);
    t.cast(A, "Leech", &[]);
    t.resolve();
    assert_eq!(t.game.result(), Some(GameResult::Won(B)), "life loss is not damage");
}

/// Rules 104.2b, 104.3: players who can't lose, or can't win.
#[test]
fn games_that_go_on() {
    let cards = vec![
        rule("Angel", "you", json!(["cant_lose"])),
        rule("Seal", "each_opponent", json!(["cant_win"])),
        rule("Thread", "you", json!(["no_loss_from_life"])),
        instant(
            "Drain",
            &[],
            json!([{"lose_life": {"who": "each_player", "amount": 30}}]),
        ),
        instant("Triumph", &[], json!(["win_game"])),
        instant("Doom", &[], json!([{"lose_game": "each_player"}])),
        shatter(),
    ];
    let mut t = game(cards.clone())
        .field(A, &["Angel"])
        .field(B, &["Seal", "Thread"])
        .hand(A, &["Drain", "Triumph"])
        .hand(B, &["Shatter"])
        .start();
    t.cast_and_resolve(A, "Drain", &[]);
    t.cast_and_resolve(A, "Triumph", &[]);
    assert_eq!((t.game.result(), t.life(A), t.life(B)), (None, -10, -10));
    let angel = t.target("Angel");
    t.cast(B, "Shatter", &[angel]);
    t.resolve();
    assert_eq!(t.game.result(), Some(GameResult::Won(B)));

    let mut t = game(cards).field(A, &["Angel"]).hand(A, &["Doom"]).start();
    t.cast(A, "Doom", &[]);
    t.resolve();
    assert_eq!(t.game.result(), Some(GameResult::Won(A)));
}

/// "Can't draw more than one card each turn", "can't search", "can't get counters".
#[test]
fn draws_searches_and_counters() {
    let cards = vec![
        rule(
            "Quiet Order",
            "each_player",
            json!([{"draw_limit": 1}, "cant_search", "cant_get_counters"]),
        ),
        instant("Study", &[], json!([{"draw": {"count": 3}}])),
        instant(
            "Seek",
            &[],
            json!([{"search": {"what": {"type": "land"}, "to": "hand"}}]),
        ),
        instant("Charge", &[], json!([{"get_counters": {"kind": "energy", "count": 2}}])),
    ];
    let mut t = game(cards)
        .field(A, &["Quiet Order"])
        .hand(A, &["Study", "Seek", "Charge", "Study"])
        .start();
    t.cast_and_resolve(A, "Study", &[]);
    assert_eq!(t.hand_size(A), 4);
    t.cast_and_resolve(A, "Study", &[]);
    t.cast_and_resolve(A, "Charge", &[]);
    t.cast_and_resolve(A, "Seek", &[]);
    assert_eq!((t.hand_size(A), t.game.player(A).counter("energy")), (1, 0));
    assert!(
        matches!(t.log[t.log.len() - 3..], [.., Event::Shuffled { player: A }, _]) || {
            t.log.iter().any(|e| matches!(e, Event::Shuffled { player: A }))
        }
    );
}

/// Rule 508.1c: attacks on a player that can't be attacked. A creature that has
/// to attack stays at home if it can only attack them.
#[test]
fn players_that_cannot_be_attacked() {
    let raging = with(
        creature("Raging Bull", 2, 2),
        json!({"abilities": [{"static": {"affects": "this", "gives": [{"rule": "must_attack"}]}}]}),
    );
    let cards = vec![
        rule(
            "Moat",
            "you",
            json!([{"cant_be_attacked": {"by": {"not": {"keyword": "flying"}}}}]),
        ),
        raging,
        keywords(creature("Hawk", 1, 1), &["flying"]),
        creature("Ox", 1, 4),
    ];
    let mut t = game(cards.clone())
        .field(A, &["Hawk", "Ox"])
        .field(B, &["Moat"])
        .start();
    t.go_to_attackers();
    let hawk = t.on_field("Hawk");
    let defender = Target::Player(B);
    assert_eq!(
        t.options(),
        [
            Choice::Done,
            Choice::Attack {
                attacker: hawk,
                defender
            }
        ]
    );

    let mut t = game(cards)
        .players(3)
        .field(A, &["Raging Bull", "Hawk"])
        .field(B, &["Moat"])
        .start();
    t.go_to_attackers();
    let bull = t.on_field("Raging Bull");
    let only_c = Choice::Attack {
        attacker: bull,
        defender: Target::Player(C),
    };
    assert!(t.options().contains(&only_c) && !t.options().contains(&Choice::Done));
    t.leave(C);
    assert!(t.game.decision().is_some());
}

/// Rule 704.5j without the legend rule, and spells that can't be countered.
#[test]
fn legends_and_safe_spells() {
    let cards = vec![
        with(creature("Queen", 2, 2), json!({"supertypes": ["legendary"]})),
        rule("Mirror Hall", "you", json!([{"no_legend_rule": {"type": "creature"}}])),
        rule(
            "Ward Stone",
            "you",
            json!([{"spells_cant_be_countered": {"type": "creature"}}]),
        ),
        instant("Nope", &[json!({"spell": "any"})], json!([{"counter": {"target": 0}}])),
        salve(),
    ];
    let mut t = game(cards)
        .field(A, &["Mirror Hall", "Ward Stone", "Queen"])
        .hand(A, &["Queen", "Salve"])
        .hand(B, &["Nope", "Nope"])
        .start();
    for (name, stays) in [("Queen", true), ("Salve", false)] {
        t.cast(A, name, &[]);
        let spell = Target::Object(t.game.stack()[0].id);
        t.cast(B, "Nope", &[spell]);
        t.resolve();
        assert_eq!(t.game.stack().len(), stays as usize, "{name}");
        t.resolve_all();
    }
    assert_eq!((t.all_on_field("Queen").len(), t.life(A)), (2, 20));
}

/// Rule 615.12: damage that can't be prevented.
#[test]
fn damage_that_cannot_be_prevented() {
    let cards = vec![
        bolt(),
        instant("Shield", &[], json!([{"prevent_damage": {"to": "you", "amount": 10}}])),
        rule("Leyline", "you", json!([{"cant_prevent_damage": "any"}])),
    ];
    for (field, life) in [(&[][..], 20), (&["Leyline"], 17)] {
        let mut t = game(cards.clone()).field(B, field).hand(A, &["Bolt", "Shield"]).start();
        t.cast_and_resolve(A, "Shield", &[]);
        t.cast_and_resolve(A, "Bolt", &[Target::Player(A)]);
        assert_eq!(t.life(A), life);
    }
}

/// "You don't lose unspent green mana" (rule 500.5).
#[test]
fn mana_that_stays() {
    let cards = vec![
        rule("Reservoir", "you", json!([{"keeps_mana": ["G"]}])),
        instant("Surge", &[], json!([{"add_mana": {"mana": ["{G}{G}{R}"]}}])),
    ];
    let mut t = game(cards).field(A, &["Reservoir"]).hand(A, &["Surge"]).start();
    t.cast_and_resolve(A, "Surge", &[]);
    assert_eq!(t.game.player(A).mana.total(), 3);
    t.to(Step::BeginCombat);
    assert_eq!(t.game.player(A).mana.total(), 2);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.game.player(A).mana.total(), 2);
}

// ---- Emblems ----

/// Rule 114: an emblem's abilities work from the command zone, for good.
#[test]
fn emblems() {
    let make = |abilities: Json| {
        instant(
            "Vow",
            &[],
            json!([{"emblem": {"text": "In our own words", "abilities": abilities}}]),
        )
    };
    let lord = json!({"static": {"affects": {"all": [{"type": "creature"}, {"controller": "you"}]}, "gives": [{"add_pt": [1, 1]}, {"add_keyword": "flying"}]}});
    let growing = trigger(
        json!({"step_begins": {"step": "end", "whose": "you"}}),
        json!([{"gain_life": {"amount": 2}}]),
    );
    let hand = json!({"rules_for": {"rules": ["no_max_hand_size"]}});
    let mut t = game(vec![
        make(json!([lord, growing, hand])),
        creature("Bear", 2, 2),
        creature("Ox", 1, 4),
    ])
    .field(A, &["Bear"])
    .field(B, &["Ox"])
    .hand(
        A,
        &[
            "Vow", "Vow", "Pebble", "Pebble", "Pebble", "Pebble", "Pebble", "Pebble", "Pebble", "Pebble", "Pebble",
        ],
    )
    .start();
    t.cast_and_resolve(A, "Vow", &[]);
    assert_eq!((t.pt("Bear"), t.pt("Ox")), ((3, 3), (1, 4)));
    assert!(t.now("Bear").has(&Keyword::Flying));
    t.cast_and_resolve(A, "Vow", &[]);
    assert_eq!(t.pt("Bear"), (4, 4));
    let view = t.game.view(B);
    let emblem = &view.players[0].command[0];
    assert_eq!(
        (emblem.now.name.as_str(), emblem.text.as_str()),
        ("Emblem", "In our own words")
    );
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.life(A), t.hand_size(A)), (24, 9));
    // It is part of a saved game.
    let text = serde_json::to_string(&t.game).unwrap();
    let mut back: Game = serde_json::from_str(&text).unwrap();
    back.attach_db(t.game.db().clone()).unwrap();
    assert_eq!(back.characteristics(t.on_field("Bear")).unwrap().power, Some(4));
}

/// Abilities that work in a graveyard, and only there.
#[test]
fn abilities_that_work_in_a_graveyard() {
    let anger = with(
        creature("Anger", 2, 2),
        json!({"abilities": [{"in": {"zone": "graveyard", "ability": {"static": {
            "affects": {"all": [{"type": "creature"}, {"controller": "you"}]}, "gives": [{"add_keyword": "haste"}]
        }}}}]}),
    );
    let mut t = game(vec![anger, creature("Bear", 2, 2), shatter()])
        .field(A, &["Anger", "Bear"])
        .hand(A, &["Shatter"])
        .start();
    assert!(!t.now("Bear").has(&Keyword::Haste));
    let anger = t.target("Anger");
    t.cast_and_resolve(A, "Shatter", &[anger]);
    assert!(t.now("Bear").has(&Keyword::Haste));
}

// ---- Exile until something leaves ----

/// Rule 610.3: it comes back right after the jail left, before anything else.
#[test]
fn exiled_until_it_leaves() {
    let bear = with(
        creature("Bear", 2, 2),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", 1]]}}]}),
    );
    let mut t = game(vec![jail(), bear, shatter()])
        .field(B, &["Bear"])
        .hand(A, &["Jail", "Shatter"])
        .start();
    let first = t.on_field("Bear");
    t.cast(A, "Jail", &[]);
    t.resolve();
    let bear = t.target("Bear");
    t.submit(Choice::Target(bear));
    t.resolve_all();
    assert!(t.in_exile("Bear") && !t.lives("Bear"));
    let card = t.game.view(A).exile[0].clone();
    assert_eq!(card.exiled_by, Some(t.on_field("Jail")));
    let jail = t.target("Jail");
    t.cast_and_resolve(A, "Shatter", &[jail]);
    assert!(t.on_field("Bear") != first && t.pt("Bear") == (3, 3));
    assert_eq!(t.game.controller(t.on_field("Bear")), Some(B));
}

/// If the jail is gone before its ability resolves, nothing happens. Tokens do
/// not come back.
#[test]
fn a_jail_that_is_gone_already() {
    let twins = instant("Twins", &[], json!([{"create_token": {"token": "Rat"}}]));
    let rat = with(creature("Rat", 1, 1), json!({"token": true}));
    let mut t = game(vec![jail(), creature("Bear", 2, 2), shatter(), twins, rat])
        .field(B, &["Bear"])
        .hand(A, &["Jail", "Shatter"])
        .start();
    t.cast(A, "Jail", &[]);
    t.resolve();
    let bear = t.target("Bear");
    t.submit(Choice::Target(bear));
    let jail = t.target("Jail");
    t.cast_and_resolve(A, "Shatter", &[jail]);
    assert!(t.lives("Bear"));

    let (jail, twins) = (
        self::jail(),
        instant("Twins", &[], json!([{"create_token": {"token": "Rat"}}])),
    );
    let rat = with(creature("Rat", 1, 1), json!({"token": true}));
    let mut t = game(vec![jail, shatter(), twins, rat])
        .hand(A, &["Twins", "Jail", "Shatter"])
        .start();
    t.cast_and_resolve(A, "Twins", &[]);
    t.cast(A, "Jail", &[]);
    t.resolve();
    let rat = t.target("Rat");
    t.submit(Choice::Target(rat));
    t.resolve_all();
    let jail = t.target("Jail");
    t.cast_and_resolve(A, "Shatter", &[jail]);
    assert!(!t.lives("Rat") && t.game.exile().is_empty());
}

/// Two jails that hold each other's card: a permanent that comes back triggers
/// again, and a hand card goes back to the hand.
#[test]
fn jails_in_jails_and_cards_from_hands() {
    let thief = enchantment(
        "Thief",
        json!([{"triggered": {"when": {"enters": "this"}, "do": {
            "targets": [{"what": {"player": "any"}}],
            "effects": [{"exile_until_leaves": {"cards_in": {"who": {"target": 0}, "zone": "hand", "filter": "any"}}}]
        }}}]),
    );
    let mut t = game(vec![jail(), creature("Bear", 2, 2), shatter(), thief])
        .field(B, &["Bear"])
        .hand(A, &["Jail", "Shatter", "Shatter", "Thief"])
        .hand(B, &["Jail", "Pebble"])
        .start();
    t.cast(A, "Thief", &[]);
    t.resolve();
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert_eq!((t.hand_size(B), t.game.exile().len()), (0, 2));
    let thief = t.target("Thief");
    t.cast_and_resolve(A, "Shatter", &[thief]);
    assert_eq!((t.hand_size(B), t.game.exile().len()), (2, 0));

    t.cast(A, "Jail", &[]);
    t.resolve();
    let bear = t.target("Bear");
    t.submit(Choice::Target(bear));
    t.resolve_all();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Jail", &[]);
    t.resolve();
    let first = t
        .game
        .battlefield()
        .iter()
        .copied()
        .find(|id| t.game.controller(*id) == Some(A));
    t.submit(Choice::Target(Target::Object(first.unwrap())));
    t.resolve_all();
    assert!(t.lives("Bear"), "the first jail left");
    let second = t.target("Jail");
    t.cast(A, "Shatter", &[second]);
    t.resolve();
    // The first jail is back and wants something again.
    assert!(matches!(t.kind(), DecisionKind::ChooseTarget { .. }));
    let bear = t.target("Bear");
    t.submit(Choice::Target(bear));
    t.resolve_all();
    assert!(!t.lives("Bear") && t.lives("Jail"));
}

/// "Cards exiled with this" (rule 607.2a), also after a resolving spell became
/// the permanent, and playing them although somebody else owns them.
#[test]
fn cards_exiled_with_it() {
    let vault = card(
        "Vault",
        json!({"types": ["artifact"], "abilities": [
            {"activated": {"cost": ["tap"], "do": {"targets": [{"what": {"player": "any"}}], "effects": [{"exile": {"top_cards": {"who": {"target": 0}, "count": 1}}}]}}},
            {"play_from": {"zone": "exile", "what": "exiled_with_this"}},
            {"static": {"affects": "this", "gives": [{"add_type": "creature"}, {"set_pt": [{"count_sel": {"cards_in": {"who": "each_player", "zone": "exile", "filter": "exiled_with_this"}}}, 5]}]}}
        ]}),
    );
    let mut t = game(vec![
        vault,
        creature("Bear", 2, 2),
        salve(),
        instant(
            "Sweep",
            &[],
            json!([{"exile": {"top_cards": {"who": "you", "count": 1}}}]),
        ),
    ])
    .field(A, &["Vault"])
    .on_top(B, &["Salve"])
    .hand(A, &["Sweep"])
    .start();
    t.cast_and_resolve(A, "Sweep", &[]);
    assert_eq!(t.pt("Vault"), (0, 5));
    t.activate(A, "Vault", &[Target::Player(B)]);
    t.resolve_all();
    assert_eq!(t.pt("Vault"), (1, 5));
    t.give_priority(A);
    assert_eq!(t.ways("Salve"), [("Salve".into(), String::new())]);
    t.cast_by(A, "Salve", "");
    t.resolve_all();
    assert_eq!((t.life(A), t.pt("Vault")), (24, (0, 5)));
    assert!(t.in_graveyard(B, "Salve"));
    t.give_priority(B);
    assert!(!t.castable("Salve"));
}

// ---- Turns ----

fn steps_of_turn(t: &mut Table) -> Vec<Step> {
    let turn = t.game.turn();
    t.log.clear();
    t.until(|t| t.game.turn() > turn);
    let mut s = t.steps();
    s.retain(|s| *s != Step::Untap || t.game.turn() == turn);
    s
}

/// Rule 500.8: extra phases, the latest one first.
#[test]
fn extra_phases() {
    use Step::*;
    let cards = vec![
        instant("Again", &[], json!([{"extra_phases": ["combat", "main"]}])),
        instant("Once More", &[], json!([{"extra_phases": ["combat"]}])),
        instant("Dawn", &[], json!([{"extra_phases": ["beginning"]}])),
        creature("Bear", 2, 2),
    ];
    let mut t = game(cards)
        .field(A, &["Bear"])
        .hand(A, &["Again", "Once More", "Dawn"])
        .start();
    t.cast_and_resolve(A, "Again", &[]);
    t.log.clear();
    t.to(BeginCombat);
    t.cast_and_resolve(A, "Once More", &[]);
    let turn = t.game.turn();
    t.until(|t| t.game.step() == PostcombatMain && *t.kind() == DecisionKind::Priority);
    t.cast_and_resolve(A, "Dawn", &[]);
    t.until(|t| t.game.turn() > turn);
    let steps: Vec<Step> = t.steps().into_iter().take_while(|s| *s != Cleanup).collect();
    let combat = [BeginCombat, DeclareAttackers, EndCombat];
    let expected: Vec<Step> = [
        &combat[..],
        &combat,
        &[PostcombatMain, Untap, Upkeep, Draw],
        &combat,
        &[PostcombatMain, End],
    ]
    .concat();
    assert_eq!(steps, expected);
}

/// Rules 614.10 and 500.11: steps and turns that are skipped.
#[test]
fn skipped_steps_and_turns() {
    use Step::*;
    let cards = vec![
        rule("Stasis", "each_player", json!([{"skip_step": "untap"}])),
        rule("Hunger", "you", json!([{"skip_step": "draw"}])),
        instant(
            "Truce",
            &[],
            json!([{"skip_step": {"who": "each_opponent", "step": "begin_combat"}}]),
        ),
        instant("Lullaby", &[], json!([{"skip_turn": "each_opponent"}])),
        mana_rock("Rock", "{C}"),
    ];
    let mut t = game(cards)
        .field(A, &["Rock", "Stasis"])
        .field(B, &["Hunger"])
        .hand(A, &["Truce", "Lullaby"])
        .start();
    let rock = t.on_field("Rock");
    let tap = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::TapForMana { .. }))
        .unwrap()
        .clone();
    t.submit(tap);
    t.cast_and_resolve(A, "Truce", &[]);
    t.go_to_turn(2, Upkeep);
    t.log.clear();
    t.until(|t| t.game.turn() == 3);
    let steps = t.steps();
    assert_eq!(steps[..4], [PrecombatMain, PostcombatMain, End, Cleanup]);
    assert!(t.game.object(rock).unwrap().tapped);
    t.to(PrecombatMain);
    t.cast_and_resolve(A, "Lullaby", &[]);
    t.go_to_turn(4, Upkeep);
    assert_eq!(t.game.active_player(), A);
    t.go_to_turn(5, Upkeep);
    assert_eq!(t.game.active_player(), B);
    assert_eq!(steps_of_turn(&mut t).contains(&BeginCombat), true);
}

// ---- Life totals ----

/// Rules 119.5 and 701.12: setting and exchanging life totals.
#[test]
fn setting_and_exchanging_life() {
    let cards = vec![
        instant("Level", &[], json!([{"set_life": {"who": "each_player", "to": 10}}])),
        instant("Swap", &[], json!([{"exchange_life": ["you", "each_opponent"]}])),
        rule("Drought", "you", json!(["cant_gain_life"])),
        watcher("Wake", json!({"gains_life": "you"})),
    ];
    let mut t = game(cards.clone())
        .hand(A, &["Level", "Swap"])
        .life(A, 3)
        .life(B, 17)
        .start();
    t.cast_and_resolve(A, "Swap", &[]);
    assert_eq!((t.life(A), t.life(B)), (17, 3));
    let changes = |e: &&Event| {
        matches!(
            e,
            Event::LifeGained { player: A, amount: 14 } | Event::LifeLost { player: B, amount: 14 }
        )
    };
    assert_eq!(t.log.iter().filter(changes).count(), 2);
    t.cast_and_resolve(A, "Level", &[]);
    assert_eq!((t.life(A), t.life(B)), (10, 10));

    let mut t = game(cards).field(A, &["Drought"]).hand(A, &["Swap"]).life(A, 3).start();
    t.cast_and_resolve(A, "Swap", &[]);
    assert_eq!((t.life(A), t.life(B)), (3, 20));
}

// ---- Entering ----

/// Permanents that an effect brings with counters, and spells that do more
/// once they are permanents, such as dash (rule 702.109a).
#[test]
fn entering_with_more() {
    let dash = with(
        creature("Runner", 3, 1),
        json!({"cost": "{5}", "ways": [{
            "name": "dash", "cost": [],
            "then": [
                {"modify": {"what": "this", "gives": [{"add_keyword": "haste"}], "until": "forever"}},
                {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"return_to_hand": "this"}]}}
            ]
        }]}),
    );
    let rat = with(creature("Rat", 1, 1), json!({"token": true}));
    let cards = vec![
        dash,
        rat,
        instant(
            "Litter",
            &[],
            json!([{"create_token": {"token": "Rat", "count": 2, "counters": [["+1/+1", 2]]}}]),
        ),
    ];
    let mut t = game(cards).hand(A, &["Runner", "Litter"]).start();
    t.cast_and_resolve(A, "Litter", &[]);
    let rats = t.all_on_field("Rat");
    assert_eq!(rats.len(), 2);
    assert!(rats
        .iter()
        .all(|r| t.game.characteristics(*r).unwrap().power == Some(3)));
    t.cast_by(A, "Runner", "dash");
    t.resolve_all();
    assert!(t.now("Runner").has(&Keyword::Haste));
    t.attack(&["Runner"]);
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.life(B), t.holds(A, "Runner")), (17, true));
}
