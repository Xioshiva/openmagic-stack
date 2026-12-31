//! Keyword actions mixed with older rules: creatures that are gone or stolen,
//! empty libraries and hands, tokens, copies, faces, and other replacement
//! effects (rules 400.7, 608.2h, 701).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn does(name: &str, effects: Json) -> Json {
    instant(name, &[], effects)
}
/// An instant with one target creature.
fn aims(name: &str, effects: Json) -> Json {
    instant(name, &[a_creature()], effects)
}
fn act(what: Json) -> Json {
    json!([{ "action": what }])
}
fn bear() -> Json {
    with(creature("Bear", 2, 2), json!({"cost": "{2}"}))
}
fn hut() -> Json {
    card("Hut", json!({"types": ["land"]}))
}
/// A creature that does this for {0}.
fn worker(name: &str, effects: Json) -> Json {
    with(
        creature(name, 1, 1),
        json!({"abilities": [{"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": effects}}}]}),
    )
}
/// Gains a life whenever somebody or something does this.
fn fan(what: Json) -> Json {
    watcher("Fan", json!({ "does": what }))
}
fn token(name: &str, power: i32, toughness: i32, more: Json) -> Json {
    with(with(creature(name, power, toughness), json!({"token": true})), more)
}
fn enchantment(name: &str, ability: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": [ability]}))
}
fn kill() -> Json {
    aims("Kill", json!([{"destroy": {"target": 0}}]))
}
fn steal() -> Json {
    instant(
        "Steal",
        &[json!({"permanent": "any"})],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    )
}
/// "Exile it, then return it to the battlefield."
fn blink() -> Json {
    instant(
        "Blink",
        &[json!({"permanent": "any"})],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    )
}
/// Nobody draws cards.
fn drought() -> Json {
    enchantment(
        "Drought",
        json!({"rules_for": {"who": "each_player", "rules": [{"draw_limit": 0}]}}),
    )
}
fn plus(t: &Table, name: &str) -> u32 {
    t.object(name).counters.get("+1/+1").copied().unwrap_or(0)
}
fn choose(t: &mut Table, text: &str) {
    let fits = |c: &&Choice| t.game.describe(c).contains(text);
    let c = t.options().iter().find(fits).cloned();
    t.submit(c.unwrap_or_else(|| panic!("no {text} for {} among {:?}", t.asked(), t.options())));
}
fn offered(t: &Table) -> Vec<String> {
    let all = t
        .options()
        .iter()
        .filter(|c| !matches!(c, Choice::Done | Choice::No | Choice::Pass));
    all.map(|c| t.game.describe(c)).collect()
}
/// Casts it and lets it resolve until something is asked.
fn begin(t: &mut Table, p: PlayerId, name: &str, targets: &[Target]) {
    t.cast(p, name, targets);
    t.resolve();
}
fn top(t: &Table, p: PlayerId) -> String {
    t.game.name(*t.game.player(p).library.last().unwrap())
}
fn bottom(t: &Table, p: PlayerId) -> String {
    t.game.name(t.game.player(p).library[0])
}

// ---- Connive and explore ----

/// Rules 701.50e, 701.50f: without a card to discard it still connives. To
/// connive 0 is nothing at all.
#[test]
fn connive_without_cards() {
    let agent = |n: u32| worker("Agent", act(json!({"connive": {"number": n}})));
    for (n, field, gained) in [(1, vec!["Agent", "Fan", "Drought"], 1), (2, vec!["Agent", "Fan"], 1)] {
        let mut t = game(vec![
            agent(n),
            fan(json!({"what": "any", "word": "connives"})),
            drought(),
            hut(),
        ])
        .field(A, &field)
        .on_top(A, &["Hut", "Hut"])
        .start();
        t.activate(A, "Agent", &[]);
        t.resolve_all();
        assert_eq!((plus(&t, "Agent"), t.life(A) - 20, t.hand_size(A)), (0, gained, 0));
    }
}

#[test]
#[ignore = "engine: conniving 0 triggers abilities"]
fn connive_nothing() {
    let agent = worker("Agent", act(json!({"connive": {"number": 0}})));
    let mut t = game(vec![agent, fan(json!({"what": "any", "word": "connives"}))])
        .field(A, &["Agent", "Fan"])
        .start();
    t.activate(A, "Agent", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
}

/// Rules 701.50b, 701.44c: who controlled it last draws and discards, or looks
/// at the card, if it is gone. If it is stolen, its new controller does.
#[test]
fn a_worker_that_is_gone_or_stolen() {
    for (what, word) in [("connive", "connives"), ("explore", "explores")] {
        for (answer, p) in [("Kill", A), ("Steal", B)] {
            let mut t = game(vec![
                worker("Agent", act(json!(what))),
                fan(json!({"what": "any", "word": word})),
                kill(),
                steal(),
                hut(),
            ])
            .field(A, &["Agent", "Fan"])
            .hand(B, &[answer])
            .on_top(A, &["Hut"])
            .on_top(B, &["Hut"])
            .start();
            let agent = t.target("Agent");
            t.activate(A, "Agent", &[]);
            t.cast_and_resolve(B, answer, &[agent]);
            let (graveyard, hand) = (t.in_graveyard(p, "Hut"), t.holds(p, "Hut"));
            assert_eq!(
                (graveyard, hand),
                (what == "connive", what == "explore"),
                "{what} {answer}"
            );
            assert!(answer == "Kill" || t.life(A) == 21);
        }
    }
}

/// The same rules, 701.44b and 701.50f: something that is gone has explored or
/// connived all the same, for whatever triggers then.
#[test]
#[ignore = "engine: what is gone does not explore or connive for triggers"]
fn a_worker_that_is_gone_has_done_it() {
    for (what, word) in [("connive", "connives"), ("explore", "explores")] {
        let mut t = game(vec![
            worker("Agent", act(json!(what))),
            fan(json!({"what": {"type": "creature"}, "word": word})),
            kill(),
            hut(),
        ])
        .field(A, &["Agent", "Fan"])
        .hand(B, &["Kill"])
        .on_top(A, &["Hut"])
        .start();
        let agent = t.target("Agent");
        t.activate(A, "Agent", &[]);
        t.cast_and_resolve(B, "Kill", &[agent]);
        assert_eq!(t.life(A), 21, "{what}");
    }
}

/// Rules 614.6, 701.9: a card that is exiled instead of going to the graveyard
/// was discarded all the same.
#[test]
fn conniving_while_graveyards_are_closed() {
    let void = enchantment("Void", json!({"instead_of_graveyard": {"what": "any", "to": "exile"}}));
    let mut t = game(vec![worker("Agent", act(json!("connive"))), void, bear()])
        .field(A, &["Agent", "Void"])
        .on_top(A, &["Bear"])
        .start();
    t.activate(A, "Agent", &[]);
    t.resolve_all();
    assert_eq!((plus(&t, "Agent"), t.in_exile("Bear")), (1, true));
}

/// Rules 701.50c, 701.44d: several of them do it one after the other. Explorers
/// see the same card again if it was not moved.
#[test]
fn several_workers() {
    let each = json!({"each": {"type": "creature"}});
    let both = |what: &str| match what {
        "connive" => does("All", act(json!({"connive": {"what": each}}))),
        _ => does("All", act(json!({ what: each }))),
    };
    let start = |what: &str| {
        game(vec![
            both(what),
            creature("Ant", 1, 1),
            creature("Bee", 1, 1),
            bear(),
            hut(),
        ])
        .field(A, &["Ant", "Bee"])
        .hand(A, &["All"])
        .on_top(A, &["Bear", "Hut"])
        .start()
    };
    let mut t = start("connive");
    begin(&mut t, A, "All", &[]);
    t.whatever();
    assert_eq!(plus(&t, "Ant") + plus(&t, "Bee"), 1);
    assert_eq!((t.hand_size(A), t.game.player(A).graveyard.len()), (0, 3));

    let mut t = start("explore");
    begin(&mut t, A, "All", &[]);
    while t.asked() != "priority" {
        let c = if t.options().contains(&Choice::No) {
            Choice::No
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    assert_eq!((plus(&t, "Ant"), plus(&t, "Bee"), top(&t, A)), (1, 1, "Bear".into()));
}

/// The same rules: the player who controls them says which one is first.
#[test]
#[ignore = "engine: the order is not asked"]
fn which_worker_is_first() {
    let all = does("All", act(json!({"connive": {"what": {"each": {"type": "creature"}}}})));
    let mut t = game(vec![all, creature("Ant", 1, 1), creature("Bee", 1, 1), bear(), hut()])
        .field(A, &["Ant", "Bee"])
        .hand(A, &["All"])
        .on_top(A, &["Bear", "Hut"])
        .start();
    begin(&mut t, A, "All", &[]);
    assert_eq!(offered(&t).len(), 2);
    choose(&mut t, "Bee");
    t.whatever();
    assert_eq!((plus(&t, "Ant"), plus(&t, "Bee")), (0, 1));
}

/// Rules 701.44a, 701.44b: without a card nothing was revealed as a land, so it
/// gets the counter. Nobody loses for it.
#[test]
fn exploring_an_empty_library() {
    let land = watcher("Land", json!({"does": {"what": "any", "word": "explores a land card"}}));
    let mut t = game(vec![
        worker("Scout", act(json!("explore"))),
        fan(json!({"what": "any", "word": "explores"})),
        land,
    ])
    .field(A, &["Scout", "Fan", "Land"])
    .library_size(A, 0)
    .start();
    t.activate(A, "Scout", &[]);
    t.resolve();
    assert_eq!(t.asked(), "priority");
    t.resolve_all();
    assert_eq!((plus(&t, "Scout"), t.life(A)), (1, 21));
}

// ---- Bolster, populate, amass, blight ----

/// Rules 701.39a, 115.10a: no target, so it can have shroud. What an effect does
/// to its toughness counts, and creatures of others don't.
#[test]
fn bolster_with_effects() {
    let ghost = keywords(creature("Ghost", 1, 3), &["shroud"]);
    let small = aims(
        "Shrink",
        json!([{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [0, -1]}]}}]),
    );
    let mut t = game(vec![
        does("Drill", act(json!({"bolster": 2}))),
        ghost,
        small,
        bear(),
        creature("Ox", 2, 3),
    ])
    .field(A, &["Ghost", "Ox"])
    .field(B, &["Bear"])
    .hand(A, &["Drill", "Shrink", "Drill"])
    .start();
    begin(&mut t, A, "Drill", &[]);
    assert_eq!(offered(&t).len(), 2);
    choose(&mut t, "Ghost");
    assert_eq!(t.pt("Ghost"), (3, 5));
    let ox = t.target("Ox");
    t.cast_and_resolve(A, "Shrink", &[ox]);
    t.cast_and_resolve(A, "Drill", &[]);
    assert_eq!((t.pt("Ox"), plus(&t, "Bear")), ((4, 4), 0));
}

/// Rules 701.36a, 707.2: the size that a token was made with is copied, and the
/// exceptions of a copy. Counters are not.
#[test]
fn populate_copies_the_size() {
    let spirit = token("Ghost", 0, 0, json!({}));
    let elder = worker("Elder", act(json!({"endure": {"number": 3, "token": "Ghost"}})));
    let big = aims(
        "Big",
        json!([{"create_copy": {"of": {"target": 0}, "except": [{"set_pt": [6, 6]}]}}]),
    );
    let more = aims(
        "More",
        json!([{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]),
    );
    let bloom = does("Bloom", act(json!("populate")));
    let mut t = game(vec![elder, spirit, big, more, bloom, bear()])
        .field(A, &["Elder"])
        .hand(A, &["More", "Bloom", "Big", "Bloom", "Bear"])
        .start();
    t.activate(A, "Elder", &[]);
    t.resolve();
    t.no();
    let ghost = t.target("Ghost");
    t.cast_and_resolve(A, "More", &[ghost]);
    t.cast_and_resolve(A, "Bloom", &[]);
    let size = |t: &Table, id: ObjectId| {
        let c = t.game.characteristics(id).unwrap();
        (c.power.unwrap(), c.toughness.unwrap())
    };
    let all: Vec<_> = t.all_on_field("Ghost").into_iter().map(|id| size(&t, id)).collect();
    assert_eq!(all, [(4, 4), (3, 3)]);

    let elder = t.target("Elder");
    t.cast_and_resolve(A, "Big", &[elder]);
    begin(&mut t, A, "Bloom", &[]);
    assert_eq!(offered(&t).len(), 3);
    choose(&mut t, "Elder");
    t.resolve_all();
    let mut all: Vec<_> = t.all_on_field("Elder").into_iter().map(|id| size(&t, id)).collect();
    all.sort();
    assert_eq!(all, [(1, 1), (6, 6), (6, 6)]);
}

/// Rules 701.47a, 701.47b: "amass 0" makes a token that dies, and the player has
/// amassed. An Army of another player is not used, a stolen one is.
#[test]
fn amass_nothing_and_stolen_armies() {
    let army = token("Horde", 0, 0, json!({"subtypes": ["Zombie", "Army"]}));
    let amass = |name: &str, n: u32| {
        let what = json!({"amass": {"number": n, "word": "Orc", "token": "Horde"}});
        does(name, act(what))
    };
    let mut t = game(vec![
        amass("None", 0),
        amass("Two", 2),
        army,
        steal(),
        fan(json!({"who": "you", "word": "amasses"})),
    ])
    .field(A, &["Fan"])
    .hand(A, &["None", "Two", "Steal", "Two"])
    .hand(B, &["Two"])
    .start();
    t.cast_and_resolve(A, "None", &[]);
    assert_eq!((t.lives("Horde"), t.life(A)), (false, 21));
    t.cast_and_resolve(B, "Two", &[]);
    t.cast_and_resolve(A, "Two", &[]);
    assert_eq!((t.all_on_field("Horde").len(), t.life(A)), (2, 22));
    let theirs = |id: &ObjectId| t.game.controller(*id) == Some(B);
    let theirs = t.all_on_field("Horde").into_iter().find(theirs).unwrap();
    t.cast_and_resolve(A, "Steal", &[Target::Object(theirs)]);
    begin(&mut t, A, "Two", &[]);
    assert_eq!(offered(&t).len(), 2);
    t.submit(Choice::Object(theirs));
    t.resolve_all();
    assert_eq!(t.game.object(theirs).unwrap().counters["+1/+1"], 4);
}

/// Rules 101.4, 701.68d: "each opponent blights 2" with three players. Who has no
/// creature has blighted as well.
#[test]
fn each_opponent_blights() {
    let rot = does("Rot", act(json!({"blight": {"number": 2, "who": "each_opponent"}})));
    let mut t = game(vec![
        rot,
        fan(json!({"who": "any", "word": "blights"})),
        bear(),
        creature("Ox", 3, 3),
    ])
    .players(3)
    .field(A, &["Fan"])
    .field(C, &["Bear", "Ox"])
    .hand(A, &["Rot"])
    .start();
    begin(&mut t, A, "Rot", &[]);
    assert_eq!((t.player_to_act(), offered(&t).len()), (C, 2));
    choose(&mut t, "Bear");
    t.resolve_all();
    assert_eq!((t.lives("Bear"), t.life(A)), (false, 22));
}

// ---- Clash ----

fn duel() -> Json {
    instant(
        "Duel",
        &[json!({"player": "opponent"})],
        json!([
            {"action": {"clash": {"target": 0}}},
            {"if": {"is": {"chose": "won the clash"}, "then": [{"gain_life": {"amount": 5}}]}}
        ]),
    )
}

/// Rules 701.30d, 202.3e, 709.4d: a card against no card wins, even a land. X is
/// 0, and a split card has the mana value of both halves.
#[test]
fn what_wins_a_clash() {
    let half =
        |name: &str, cost: &str| json!({"name": name, "cost": cost, "types": ["instant"], "spell": {"effects": []}});
    let both =
        json!({"name": "Fire Water", "layout": "split", "faces": [half("Fire", "{1}{R}"), half("Water", "{U}")]});
    let flood = with(does("Flood", json!([])), json!({"cost": "{X}{X}{U}"}));
    for (mine, theirs, won) in [
        (Some("Hut"), None, true),
        (None, Some("Hut"), false),
        (None, None, false),
        (Some("Fire Water"), Some("Bear"), true),
        (Some("Flood"), Some("Bear"), false),
        (Some("Flood"), Some("Hut"), true),
    ] {
        let set = |s: Setup, p, name: Option<&str>| match name {
            None => s.library_size(p, 0),
            Some(name) => s.on_top(p, &[name]),
        };
        let s = game(vec![duel(), both.clone(), flood.clone(), bear(), hut()]).hand(A, &["Duel"]);
        let mut t = set(set(s, A, mine), B, theirs).start();
        begin(&mut t, A, "Duel", &[Target::Player(B)]);
        while t.asked() == "may" {
            t.no();
        }
        assert_eq!(t.life(A), if won { 25 } else { 20 }, "{mine:?} and {theirs:?}");
    }
}

/// Rule 701.30c: the player whose turn it is decides first, and the cards move
/// after everybody has decided.
#[test]
#[ignore = "engine: the player who clashes decides first in every turn"]
fn clash_in_the_turn_of_an_opponent() {
    let mut t = game(vec![duel(), bear(), hut()])
        .on_top(A, &["Bear"])
        .on_top(B, &["Hut"])
        .hand(A, &["Duel"])
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    let drawn = t.holds(B, "Hut");
    begin(&mut t, A, "Duel", &[Target::Player(B)]);
    assert_eq!((drawn, t.player_to_act()), (true, B));
}

/// Rule 701.30: both players clash, and only one of them wins.
#[test]
fn both_players_clash() {
    let see = |name: &str, n: i32, word: &str| {
        let when = json!({"does": {"who": "you", "word": word}});
        enchantment(name, trigger(when, json!([{"gain_life": {"amount": n}}])))
    };
    let mut t = game(vec![
        duel(),
        bear(),
        hut(),
        see("Clash", 1, "clashes"),
        see("Win", 10, "wins a clash"),
    ])
    .field(A, &["Clash", "Win"])
    .field(B, &["Clash", "Win"])
    .on_top(A, &["Hut"])
    .on_top(B, &["Bear"])
    .hand(A, &["Duel"])
    .start();
    begin(&mut t, A, "Duel", &[Target::Player(B)]);
    t.yes();
    t.yes();
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (21, 31));
    assert_eq!((bottom(&t, A), bottom(&t, B)), ("Hut".into(), "Bear".into()));
}

// ---- Discover ----

fn dive() -> Json {
    does("Dive", act(json!({"discover": 3})))
}

/// Rule 701.57b: no card that fits. Everything goes to the bottom, and the player
/// has discovered.
#[test]
fn discover_nothing() {
    let mut t = game(vec![
        dive(),
        hut(),
        with(creature("Whale", 6, 6), json!({"cost": "{6}"})),
        fan(json!({"who": "you", "word": "discovers"})),
    ])
    .library_size(A, 0)
    .on_top(A, &["Hut", "Whale", "Hut"])
    .field(A, &["Fan"])
    .hand(A, &["Dive"])
    .start();
    t.cast_and_resolve(A, "Dive", &[]);
    let me = t.game.player(A);
    assert_eq!((me.library.len(), me.hand.len(), t.life(A)), (3, 0, 21));
}

/// Rule 701.57a: the spell has to be small enough as well, not only the card. So
/// an Adventure that costs more can't be cast.
#[test]
fn discover_an_adventure() {
    let knight = |cost: &str, quest: &str| {
        with(
            creature("Knight", 3, 3),
            json!({"cost": cost, "layout": "adventure", "faces": [
                {"name": "Quest", "cost": quest, "types": ["instant"], "subtypes": ["Adventure"],
                 "spell": {"effects": [{"gain_life": {"amount": 5}}]}}
            ]}),
        )
    };
    let start = |cost: &str, quest: &str| {
        let mut t = game(vec![dive(), knight(cost, quest)])
            .library_size(A, 0)
            .on_top(A, &["Knight"])
            .hand(A, &["Dive"])
            .start();
        begin(&mut t, A, "Dive", &[]);
        t
    };
    let t = start("{2}", "{5}");
    assert_eq!(offered(&t).len(), 1, "{:?}", offered(&t));
    let t = start("{2}", "{3}");
    assert_eq!(offered(&t).len(), 2, "{:?}", offered(&t));
    // The card has mana value 5.
    let t = start("{5}", "{1}");
    assert_eq!((t.asked(), t.game.player(A).library.len()), ("priority".into(), 1));
}

/// Rules 107.3b, 118.8, 601.3: X is 0 for a free spell, extra costs are still
/// paid, and who can't cast it takes the card.
#[test]
fn discover_what_cannot_be_cast() {
    let rite = with(
        does("Rite", json!([{"gain_life": {"amount": 5}}])),
        json!({"cost": "{1}", "additional_costs": [{"sacrifice": {"what": {"type": "creature"}}}]}),
    );
    let calm = enchantment(
        "Calm",
        json!({"rules_for": {"who": "each_player", "rules": [{"cant_cast": {"what": {"type": "instant"}, "from": ["exile"]}}]}}),
    );
    for (field, cast) in [(vec![], false), (vec!["Bear"], true), (vec!["Bear", "Calm"], false)] {
        let mut t = game(vec![dive(), rite.clone(), bear(), calm.clone()])
            .library_size(A, 0)
            .on_top(A, &["Rite"])
            .field(A, &field)
            .hand(A, &["Dive"])
            .start();
        begin(&mut t, A, "Dive", &[]);
        if cast {
            choose(&mut t, "Rite");
            t.whatever();
        }
        t.resolve_all();
        assert_eq!(
            (t.life(A), t.holds(A, "Rite")),
            if cast { (25, false) } else { (20, true) }
        );
        assert_eq!(t.lives("Bear"), field.contains(&"Bear") && !cast);
    }

    let flood = with(
        does("Flood", json!([{"gain_life": {"amount": {"plus": ["x", 1]}}}])),
        json!({"cost": "{X}{R}"}),
    );
    let mut t = game(vec![dive(), flood, mana_rock("Rock", "{R}")])
        .library_size(A, 0)
        .on_top(A, &["Flood"])
        .field(A, &["Rock", "Rock"])
        .hand(A, &["Dive"])
        .start();
    begin(&mut t, A, "Dive", &[]);
    choose(&mut t, "Flood");
    assert_eq!(t.asked(), "priority");
    t.resolve_all();
    assert_eq!(t.life(A), 21);
}

// ---- Earthbend and airbend ----

fn quake() -> Json {
    instant(
        "Quake",
        &[json!({"permanent": {"all": [{"type": "land"}, {"controller": "you"}]}})],
        act(json!({"earthbend": {"what": {"target": 0}, "number": 2}})),
    )
}

/// Rules 603.7c, 400.7: a land that was exiled and came back at once is a new
/// one. The delayed trigger can't find it.
#[test]
fn an_earthbent_land_that_blinks() {
    let mut t = game(vec![quake(), blink(), hut()])
        .field(A, &["Hut"])
        .hand(A, &["Quake", "Blink"])
        .start();
    let it = t.target("Hut");
    t.cast_and_resolve(A, "Quake", &[it]);
    t.cast(A, "Blink", &[it]);
    t.resolve();
    let new = t.on_field("Hut");
    t.resolve_all();
    assert_eq!((t.on_field("Hut"), t.object("Hut").tapped), (new, false));
    assert!(!t.now("Hut").is(CardType::Creature));
}

/// Rules 701.66a, 603.7d, 110.2a: it returns under the control of the player who
/// earthbent it, whoever had it last. Twice is not better than once. In a hand
/// it stays.
#[test]
fn an_earthbent_land_that_leaves() {
    let bounce = instant(
        "Bounce",
        &[json!({"permanent": "any"})],
        json!([{"return_to_hand": {"target": 0}}]),
    );
    let gone = instant(
        "Gone",
        &[json!({"permanent": "any"})],
        json!([{"exile": {"target": 0}}]),
    );
    for (end, back) in [("Kill", true), ("Gone", true), ("Bounce", false)] {
        let mut t = game(vec![quake(), steal(), kill(), gone.clone(), bounce.clone(), hut()])
            .field(A, &["Hut"])
            .hand(A, &["Quake", "Quake", end])
            .hand(B, &["Steal"])
            .start();
        let it = t.target("Hut");
        t.cast_and_resolve(A, "Quake", &[it]);
        t.cast_and_resolve(A, "Quake", &[it]);
        assert_eq!(t.pt("Hut"), (4, 4));
        t.cast_and_resolve(B, "Steal", &[it]);
        t.cast_and_resolve(A, end, &[it]);
        assert_eq!((t.lives("Hut"), t.holds(A, "Hut")), (back, !back), "{end}");
        if back {
            assert_eq!(t.game.controller(t.on_field("Hut")), Some(A));
            assert!(t.object("Hut").tapped && !t.now("Hut").is(CardType::Creature));
        }
    }
}

fn gust(kind: Json) -> Json {
    instant("Gust", &[kind], act(json!({"airbend": {"target": 0}})))
}
fn rocks(n: usize) -> Vec<&'static str> {
    vec!["Rock"; n]
}

/// Rules 701.65a, 111.8, 305.9: a token is gone, and a land can't be cast. A
/// stolen creature belongs to its owner again.
#[test]
fn airbend_tokens_lands_and_stolen_creatures() {
    let chick = token("Chick", 1, 1, json!({}));
    let hatch = does("Hatch", json!([{"create_token": {"token": "Chick"}}]));
    let mut t = game(vec![
        gust(json!({"permanent": "any"})),
        chick,
        hatch,
        hut(),
        bear(),
        steal(),
        mana_rock("Rock", "{C}"),
    ])
    .field(A, &rocks(2))
    .field(B, &[rocks(2), vec!["Bear", "Hut"]].concat())
    .hand(A, &["Hatch", "Gust", "Gust", "Steal", "Gust"])
    .start();
    t.cast_and_resolve(A, "Hatch", &[]);
    let it = t.target("Chick");
    t.cast_and_resolve(A, "Gust", &[it]);
    assert!(!t.lives("Chick") && !t.in_exile("Chick"));
    let it = t.target("Hut");
    t.cast_and_resolve(A, "Gust", &[it]);
    let it = t.target("Bear");
    t.cast_and_resolve(A, "Steal", &[it]);
    t.cast_and_resolve(A, "Gust", &[it]);
    assert!(t.ways("Bear").is_empty());
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.ways("Hut").is_empty());
    let hut = t.game.exile().iter().find(|id| t.game.name(**id) == "Hut").unwrap();
    assert!(!t.options().contains(&Choice::PlayLand(*hut)));
    t.cast_by(B, "Bear", "airbend");
    t.resolve_all();
    assert_eq!(t.game.controller(t.on_field("Bear")), Some(B));
}

/// Rules 118.9d, 107.3b, 400.7: {2} is an alternative cost. What costs more or
/// less changes it, X is 0, and once it was cast the permission is over.
#[test]
fn what_an_airbent_card_costs() {
    let change = |name: &str, by: i32| enchantment(name, json!({"change_cost": {"spells": "any", "by": by}}));
    let hydra = with(
        creature("Hydra", 1, 1),
        json!({"cost": "{X}{G}{G}", "abilities": [{"enters_with": {"counters": [["+1/+1", "x"]]}}]}),
    );
    for (more, n) in [(vec![], 2), (vec!["Tax"], 3), (vec!["Cheap"], 1)] {
        let mut t = game(vec![
            gust(a_creature()),
            hydra.clone(),
            kill(),
            change("Tax", 1),
            change("Cheap", -1),
            mana_rock("Rock", "{C}"),
        ])
        .field(A, &[more, rocks(4), vec!["Hydra"]].concat())
        .hand(A, &["Gust", "Kill"])
        .start();
        let it = t.target("Hydra");
        // The Tax is for this spell, too.
        t.cast_and_resolve(A, "Gust", &[it]);
        let used = |t: &Table| {
            t.all_on_field("Rock")
                .iter()
                .filter(|id| t.game.object(**id).unwrap().tapped)
                .count()
        };
        let before = used(&t);
        t.go_to_turn(3, Step::PrecombatMain);
        t.cast_by(A, "Hydra", "airbend");
        t.resolve_all();
        assert_eq!((used(&t), t.pt("Hydra")), (n, (1, 1)), "{before}");
        t.go_to_turn(5, Step::PrecombatMain);
        let it = t.target("Hydra");
        t.cast_and_resolve(A, "Kill", &[it]);
        assert!(t.ways("Hydra").is_empty());
    }
}

/// Rule 701.65a: a spell can be airbent. It does not resolve, and its owner may
/// cast it for {2}, when a spell like that can be cast.
#[test]
fn airbend_a_spell() {
    let mut t = game(vec![
        gust(json!({"spell": "any"})),
        with(creature("Whale", 6, 6), json!({"cost": "{6}"})),
        mana_rock("Rock", "{C}"),
    ])
    .field(A, &rocks(8))
    .hand(A, &["Whale"])
    .hand(B, &["Gust"])
    .start();
    t.cast(A, "Whale", &[]);
    let it = Target::Object(t.game.stack()[0].id);
    t.cast_and_resolve(B, "Gust", &[it]);
    assert!(t.in_exile("Whale") && t.game.stack().is_empty());
    t.give_priority(A);
    assert_eq!(t.ways("Whale").len(), 1);
    t.cast_by(A, "Whale", "airbend");
    t.resolve_all();
    assert!(t.lives("Whale"));
}

// ---- Endure, exert, learn, recruit ----

/// Rules 701.63a, 701.63b: a token is made unless counters are put on the
/// permanent. If it is gone, that can't be done.
#[test]
#[ignore = "engine: counters can be chosen for a permanent that is gone, and then no token is made"]
fn enduring_when_it_is_gone() {
    let elder = |n: u32| worker("Elder", act(json!({"endure": {"number": n, "token": "Ghost"}})));
    let spirit = || token("Ghost", 0, 0, json!({}));
    let mut t = game(vec![elder(2), spirit(), kill()])
        .field(A, &["Elder"])
        .hand(B, &["Kill"])
        .start();
    let it = t.target("Elder");
    t.activate(A, "Elder", &[]);
    t.cast(B, "Kill", &[it]);
    t.resolve();
    t.resolve();
    if t.asked() == "may" {
        t.yes();
    }
    t.resolve_all();
    assert!(t.lives("Ghost"));

    let mut t = game(vec![elder(0), spirit()]).field(A, &["Elder"]).start();
    t.activate(A, "Elder", &[]);
    t.resolve();
    assert_eq!((t.asked(), t.lives("Ghost")), ("priority".into(), false));
}

/// Rule 701.43a: it does not untap in the next untap step of the player who
/// exerted it. If another player has it then, it untaps for that player.
#[test]
#[ignore = "engine: it stays tapped in the next untap step of whoever controls it"]
fn an_exerted_creature_that_is_stolen() {
    let runner = with(
        creature("Runner", 2, 2),
        json!({"abilities": [{"as_attacks": [{"may": {"do": [{"action": "exert"}]}}]}]}),
    );
    let mut t = game(vec![runner, steal()])
        .field(A, &["Runner"])
        .hand(B, &["Steal"])
        .start();
    t.attack(&["Runner"]);
    t.yes();
    t.to(Step::End);
    let it = t.target("Runner");
    t.cast_and_resolve(B, "Steal", &[it]);
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(!t.object("Runner").tapped);
}

/// Rule 701.43b: twice in a turn is no longer than once.
#[test]
fn exerted_twice() {
    let runner = worker("Runner", act(json!("exert")));
    let mut t = game(vec![runner, fan(json!({"what": "any", "word": "is exerted"}))])
        .field(A, &["Runner", "Fan"])
        .start();
    t.activate(A, "Runner", &[]);
    t.resolve_all();
    t.activate(A, "Runner", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    t.attack(&["Runner"]);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.object("Runner").tapped);
    t.go_to_turn(5, Step::PrecombatMain);
    assert!(!t.object("Runner").tapped);
}

/// Rule 701.70a: no card was discarded, so there is no Soldier.
#[test]
fn recruit_without_cards() {
    let soldier = token("Soldier", 1, 1, json!({}));
    for (field, there) in [(vec!["Drought"], false), (vec![], true)] {
        let mut t = game(vec![
            does("Call", act(json!({"recruit": "Soldier"}))),
            soldier.clone(),
            drought(),
            bear(),
        ])
        .field(A, &field)
        .on_top(A, &["Bear"])
        .hand(A, &["Call"])
        .start();
        t.cast_and_resolve(A, "Call", &[]);
        assert_eq!(t.lives("Soldier"), there);
    }
}

/// Rules 701.71a, 704.5i: only a token counts, and it gets its counters before
/// it would be put into the graveyard for having none.
#[test]
fn empower_the_token() {
    let jace = |name: &str, token: bool, n: u32| {
        card(
            name,
            json!({"types": ["planeswalker"], "subtypes": ["Jace"], "loyalty": n, "token": token,
                "abilities": [{"activated": {"cost": [{"loyalty": -1}], "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]}),
        )
    };
    let power = does("Power", act(json!({"empower_jace": {"number": 2, "token": "Echo"}})));
    let mut t = game(vec![jace("Jace", false, 3), jace("Echo", true, 0), power])
        .field(A, &["Jace"])
        .hand(A, &["Power", "Power"])
        .start();
    t.cast_and_resolve(A, "Power", &[]);
    t.activate(A, "Echo", &[]);
    t.resolve_all();
    t.cast_and_resolve(A, "Power", &[]);
    let loyalty = |name: &str| t.object(name).counters["loyalty"];
    assert_eq!((loyalty("Jace"), loyalty("Echo"), t.life(A)), (3, 3, 21));
    assert_eq!((t.all_on_field("Echo").len(), t.activations("Echo").len()), (1, 0));
}
