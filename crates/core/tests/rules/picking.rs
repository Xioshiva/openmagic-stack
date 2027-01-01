//! Looking at cards, revealing them and choosing among them without targeting
//! (rules 115.10a, 401, 608.2d, 701.20).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

const LANDS: [&str; 3] = ["Bear", "Hut", "Ox"];

pub fn cards() -> Vec<Json> {
    vec![
        with(creature("Bear", 2, 2), json!({"cost": "{2}"})),
        with(creature("Ox", 3, 3), json!({"cost": "{3}"})),
        with(creature("Cow", 1, 1), json!({"cost": "{1}"})),
        card("Hut", json!({"types": ["land"]})),
        keywords(creature("Ghost", 1, 1), &["hexproof"]),
    ]
}
fn with_spell(name: &str, effects: Json) -> Vec<Json> {
    let mut all = cards();
    all.push(instant(name, &[], effects));
    all
}
fn top(n: u32) -> Json {
    json!({"top_cards": {"count": n}})
}
/// Casts it and lets it resolve until something is asked.
pub fn begin(t: &mut Table, name: &str, targets: &[Target]) {
    t.cast(A, name, targets);
    t.resolve();
}
pub fn names(t: &Table) -> Vec<String> {
    let objects = t.options().iter().filter_map(|c| match c {
        Choice::Object(id) => Some(t.game.name(*id)),
        _ => None,
    });
    let mut all: Vec<String> = objects.collect();
    all.sort();
    all
}
pub fn choose(t: &mut Table, name: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{name} is not among {:?}", names(t))));
}
fn looking_at(t: &Table, p: PlayerId) -> Vec<String> {
    let mut all: Vec<String> = t.game.view(p).looking_at.iter().map(|c| c.now.name.clone()).collect();
    all.sort();
    all
}
pub fn library(t: &Table, p: PlayerId) -> Vec<String> {
    t.game
        .player(p)
        .library
        .iter()
        .rev()
        .map(|id| t.game.name(*id))
        .collect()
}

/// "Look at the top three cards of your library. You may reveal a creature
/// card from among them and put it into your hand. Put the rest on the bottom
/// of your library in any order."
#[test]
fn from_the_top_of_the_library() {
    let effects = json!([
        {"pick": {"from": top(3), "what": {"type": "creature"}, "up_to": true, "reveal": true}},
        {"return_to_hand": "last"},
        {"put_on_library": {"what": "rest", "bottom": true}}
    ]);
    let mut t = game(with_spell("Dig", effects))
        .on_top(A, &LANDS)
        .hand(A, &["Dig"])
        .start();
    begin(&mut t, "Dig", &[]);
    assert_eq!(
        (t.asked(), names(&t)),
        ("pick".into(), vec!["Bear".to_string(), "Ox".into()])
    );
    assert!(t.options().contains(&Choice::Done));
    // All three are seen, and only by the one who looks at them.
    assert_eq!(
        (looking_at(&t, A), looking_at(&t, B).len()),
        (LANDS.map(String::from).to_vec(), 0)
    );
    choose(&mut t, "Ox");
    assert!(t.holds(A, "Ox"));
    // The two others are put on the bottom, the last one above the first.
    assert_eq!(
        (t.asked(), names(&t)),
        ("order_top".into(), vec!["Bear".to_string(), "Hut".into()])
    );
    choose(&mut t, "Bear");
    t.resolve_all();
    let bottom = library(&t, A);
    assert_eq!(bottom[bottom.len() - 2..], ["Hut".to_string(), "Bear".into()]);
    let shown = t.log.iter().filter(|e| matches!(e, Event::Revealed { .. })).count();
    assert_eq!((shown, looking_at(&t, A).len()), (1, 0));
}

/// Nothing fits: the player still sees the cards. Taking none is always allowed.
#[test]
fn nothing_to_pick() {
    let effects = json!([
        {"pick": {"from": top(2), "what": {"type": "artifact"}, "up_to": true}},
        {"return_to_hand": "last"},
        {"if": {"is": {"at_least": [{"count_sel": "last"}, 1]}, "then": [], "else": [{"gain_life": {"amount": 1}}]}},
        {"put_into_graveyard": "rest"}
    ]);
    let mut t = game(with_spell("Dig", effects))
        .on_top(A, &LANDS)
        .hand(A, &["Dig"])
        .start();
    begin(&mut t, "Dig", &[]);
    assert_eq!(
        (t.asked(), looking_at(&t, A)),
        ("look".into(), vec!["Bear".to_string(), "Hut".into()])
    );
    assert_eq!(t.options(), [Choice::Done]);
    t.submit(Choice::Done);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Bear") && t.in_graveyard(A, "Hut"));
    assert_eq!((t.life(A), t.hand_size(A)), (21, 0));
}

/// "Put one of them into your hand and the rest into your graveyard" is not
/// optional, and a smaller library offers less (rule 608.2d).
#[test]
fn picks_that_must_be_made() {
    let effects = json!([
        {"pick": {"from": top(3), "count": 2}},
        {"return_to_hand": "last"},
        {"put_into_graveyard": "rest"}
    ]);
    let dig = with_spell("Dig", effects);
    let mut t = game(dig.clone()).on_top(A, &LANDS).hand(A, &["Dig"]).start();
    begin(&mut t, "Dig", &[]);
    assert!(!t.options().contains(&Choice::Done));
    choose(&mut t, "Hut");
    assert!(!t.options().contains(&Choice::Done));
    choose(&mut t, "Bear");
    t.resolve_all();
    assert!(t.holds(A, "Hut") && t.holds(A, "Bear") && t.in_graveyard(A, "Ox"));

    let mut t = game(dig)
        .library_size(A, 0)
        .on_top(A, &["Bear"])
        .hand(A, &["Dig"])
        .start();
    t.cast_and_resolve(A, "Dig", &[]);
    assert!(t.holds(A, "Bear"));
}

/// A creature card and a land card, then the rest: `more` adds to the first pick.
#[test]
fn one_of_each() {
    let effects = json!([
        {"pick": {"from": top(3), "what": {"type": "creature"}, "up_to": true}},
        {"pick": {"from": "rest", "what": {"type": "land"}, "up_to": true, "more": true}},
        {"return_to_hand": "last"},
        {"put_into_graveyard": "rest"}
    ]);
    let mut t = game(with_spell("Dig", effects))
        .on_top(A, &LANDS)
        .hand(A, &["Dig"])
        .start();
    begin(&mut t, "Dig", &[]);
    choose(&mut t, "Bear");
    assert_eq!(names(&t), ["Hut"]);
    choose(&mut t, "Hut");
    t.resolve_all();
    assert!(t.holds(A, "Bear") && t.holds(A, "Hut") && t.in_graveyard(A, "Ox"));
}

/// "Any number of creature cards with total mana value 5 or less", "up to two
/// cards with different names".
#[test]
fn limits() {
    let total = json!([
        {"pick": {"from": top(4), "what": {"type": "creature"}, "any_number": true,
                  "limit": {"total": {"of": "mana_value", "at_most": 5}}}},
        {"put_onto_battlefield": {"what": "last"}},
        {"put_on_library": {"what": "rest", "bottom": true, "random": true}}
    ]);
    let many = ["Bear", "Ox", "Cow", "Bear"];
    let mut t = game(with_spell("Call", total))
        .on_top(A, &many)
        .hand(A, &["Call"])
        .start();
    begin(&mut t, "Call", &[]);
    choose(&mut t, "Bear");
    assert_eq!(names(&t), ["Bear", "Cow", "Ox"]);
    choose(&mut t, "Bear");
    assert_eq!(names(&t), ["Cow"]);
    t.submit(Choice::Done);
    t.resolve_all();
    assert_eq!(t.all_on_field("Bear").len(), 2);

    let different = json!([
        {"pick": {"from": top(4), "count": 3, "up_to": true, "limit": {"different": "name"}}},
        {"return_to_hand": "last"}
    ]);
    let mut t = game(with_spell("Call", different))
        .on_top(A, &many)
        .hand(A, &["Call"])
        .start();
    begin(&mut t, "Call", &[]);
    choose(&mut t, "Bear");
    assert_eq!(names(&t), ["Cow", "Ox"]);
}

/// "Target opponent reveals their hand. You choose a nonland card from it.
/// That player discards that card."
#[test]
fn from_a_revealed_hand() {
    let mut all = cards();
    let hand = json!({"cards_in": {"zone": "hand", "who": {"target": 0}, "filter": "any"}});
    all.push(instant(
        "Pry",
        &[json!({"player": "opponent"})],
        json!([
            {"reveal": hand},
            {"pick": {"from": "last", "what": {"not": {"type": "land"}}}},
            {"discard_cards": "last"}
        ]),
    ));
    all.push(watcher("Woe", json!({"discards": "opponent"})));
    let mut t = game(all)
        .field(A, &["Woe"])
        .hand(A, &["Pry"])
        .hand(B, &["Bear", "Hut", "Ox"])
        .start();
    begin(&mut t, "Pry", &[Target::Player(B)]);
    assert_eq!(
        (t.player_to_act(), names(&t)),
        (A, vec!["Bear".to_string(), "Ox".into()])
    );
    assert_eq!(looking_at(&t, A), LANDS);
    choose(&mut t, "Ox");
    t.resolve_all();
    assert!(t.in_graveyard(B, "Ox") && t.holds(B, "Bear"));
    assert_eq!((t.life(A), looking_at(&t, A).len()), (21, 0), "it was discarded");
}

/// "Each player reveals their hand and discards all creature cards."
#[test]
fn several_players_discard() {
    let hands = json!({"cards_in": {"zone": "hand", "who": "each_player"}});
    let effects = json!([
        {"reveal": hands},
        {"discard_cards": {"among": {"those": "last", "what": {"type": "creature"}}}}
    ]);
    let mut t = game(with_spell("Purge", effects))
        .hand(A, &["Purge", "Cow", "Hut"])
        .hand(B, &["Bear", "Hut", "Ox"])
        .start();
    begin(&mut t, "Purge", &[]);
    assert!(t.in_graveyard(A, "Cow") && t.in_graveyard(B, "Bear") && t.in_graveyard(B, "Ox"));
    assert!(t.holds(A, "Hut") && t.holds(B, "Hut"));
}

/// Rule 115.10a: what is chosen without the word "target" can have hexproof.
#[test]
fn choosing_is_not_targeting() {
    let effects = json!([
        {"pick": {"from": {"each": {"type": "creature"}}}},
        {"return_to_hand": "last"}
    ]);
    let mut t = game(with_spell("Wave", effects))
        .field(B, &["Ghost", "Bear"])
        .hand(A, &["Wave"])
        .start();
    begin(&mut t, "Wave", &[]);
    assert_eq!(names(&t), ["Bear", "Ghost"]);
    choose(&mut t, "Ghost");
    assert!(t.holds(B, "Ghost") && t.lives("Bear"));
}

/// "Each player chooses a creature they control. Destroy the rest."
/// The active player chooses first (rule 101.4), and then they all die at once.
#[test]
fn each_player_chooses() {
    let mine = json!({"cards_in": {"zone": "battlefield", "who": "that_player", "filter": {"type": "creature"}}});
    let effects = json!([
        {"pick": {"who": "each_player", "from": mine}},
        {"destroy": "rest"}
    ]);
    let mut t = game(with_spell("Duel", effects))
        .field(A, &["Bear", "Cow"])
        .field(B, &["Ox", "Ghost"])
        .hand(A, &["Duel"])
        .start();
    begin(&mut t, "Duel", &[]);
    assert_eq!(
        (t.player_to_act(), names(&t)),
        (A, vec!["Bear".to_string(), "Cow".into()])
    );
    choose(&mut t, "Bear");
    assert_eq!(
        (t.player_to_act(), names(&t)),
        (B, vec!["Ghost".to_string(), "Ox".into()])
    );
    assert!(t.lives("Cow"));
    choose(&mut t, "Ox");
    assert!(t.lives("Bear") && t.lives("Ox") && !t.lives("Cow") && !t.lives("Ghost"));
}

/// "An opponent separates those cards into two piles. Put one pile into your
/// hand and the other into your graveyard."
#[test]
fn two_piles() {
    let effects = json!([
        {"reveal": top(3)},
        {"pick": {"who": "each_opponent", "from": "last", "any_number": true}},
        {"choose_pile": {}},
        {"return_to_hand": "last"},
        {"put_into_graveyard": "rest"}
    ]);
    let facts = with_spell("Facts", effects);
    for (pile, kept) in [("the first pile", 1), ("the second pile", 2)] {
        let mut t = game(facts.clone()).on_top(A, &LANDS).hand(A, &["Facts"]).start();
        begin(&mut t, "Facts", &[]);
        assert_eq!(
            (t.player_to_act(), looking_at(&t, B)),
            (B, LANDS.map(String::from).to_vec())
        );
        choose(&mut t, "Ox");
        t.submit(Choice::Done);
        assert_eq!(t.player_to_act(), A);
        let question = t.game.question(t.game.decision().unwrap());
        assert!(
            question.starts_with("Which pile do you choose for Facts: Ox; or "),
            "{question}"
        );
        t.submit(Choice::Word(pile.into()));
        t.resolve_all();
        assert_eq!((t.hand_size(A), t.holds(A, "Ox")), (kept, kept == 1));
        assert_eq!(t.game.player(A).graveyard.len(), 4 - kept);
    }
}

/// "Look at the top two cards of target player's library, then put them back in
/// any order": whoever looks arranges them.
#[test]
fn arranging_the_library_of_another_player() {
    let mut all = cards();
    let two = json!({"top_cards": {"who": {"target": 0}, "count": 2}});
    all.push(instant(
        "Vision",
        &[json!({"player": "any"})],
        json!([{"look_at": two}, {"put_on_library": {"what": "last"}}]),
    ));
    let mut t = game(all).on_top(B, &["Bear", "Ox"]).hand(A, &["Vision"]).start();
    begin(&mut t, "Vision", &[Target::Player(B)]);
    // They see the cards while they put them in order, without a question before it.
    assert_eq!(
        (t.player_to_act(), t.asked(), looking_at(&t, A)),
        (A, "order_top".into(), vec!["Bear".to_string(), "Ox".into()])
    );
    choose(&mut t, "Bear");
    t.resolve_all();
    assert_eq!(library(&t, B)[..2], ["Ox".to_string(), "Bear".into()]);
}

/// Whoever looks at cards says that they have seen them, but only if the next
/// question isn't about these cards anyway.
#[test]
fn looking_is_no_question_of_its_own() {
    let look = |n: u32| json!({"look_at": top(n)});
    let back = |bottom: bool| json!({"put_on_library": {"what": "last", "bottom": bottom}});
    let take = |what: Json| json!({"pick": {"from": "last", "what": what, "up_to": true}});
    let away = json!({"may": {"do": [{"put_into_graveyard": "last"}]}});
    let all = json!({"pick": {"from": "last", "all": true}});
    let draw = json!({"draw": {}});
    for (on_top, effects, asked) in [
        (["Bear", "Ox"], vec![look(2), back(false)], "order_top"),
        (["Bear", "Ox"], vec![look(2), back(true)], "order_top"),
        // Nothing to put in order.
        (["Bear", "Bear"], vec![look(2), back(false)], "look"),
        (["Bear", "Ox"], vec![look(1), back(false)], "look"),
        (["Bear", "Ox"], vec![look(2), take(json!({"type": "creature"}))], "pick"),
        // Nothing to choose, and no choice.
        (["Bear", "Ox"], vec![look(2), take(json!({"type": "artifact"}))], "look"),
        (["Bear", "Ox"], vec![look(2), all.clone()], "look"),
        (["Bear", "Ox"], vec![look(1), away.clone()], "may"),
        (["Bear", "Ox"], vec![look(1), draw.clone(), away], "look"),
    ] {
        let n = effects[0]["look_at"]["top_cards"]["count"].as_u64().unwrap() as usize;
        let mut t = game(with_spell("Gaze", json!(effects)))
            .on_top(A, &on_top)
            .hand(A, &["Gaze"])
            .start();
        begin(&mut t, "Gaze", &[]);
        assert_eq!(
            (t.asked(), looking_at(&t, A).len()),
            (asked.to_string(), n),
            "{effects:?}"
        );
        // Once is enough.
        if asked == "look" {
            t.submit(Choice::Done);
            assert_ne!(t.asked(), "look", "{effects:?}");
        }
    }
}

/// The question says whether the cards go on top or to the bottom. The last one
/// is above the others both times.
#[test]
fn in_order_on_top_or_at_the_bottom() {
    for bottom in [false, true] {
        let effects = json!([{"look_at": top(3)}, {"put_on_library": {"what": "last", "bottom": bottom}}]);
        let mut t = game(with_spell("Gaze", effects))
            .on_top(A, &["Bear", "Ox", "Hut"])
            .hand(A, &["Gaze"])
            .start();
        begin(&mut t, "Gaze", &[]);
        let d = t.game.decision().unwrap().clone();
        assert_eq!(
            serde_json::to_value(&d.kind).unwrap(),
            json!({"order_top": {"bottom": bottom}})
        );
        assert_eq!(t.game.question(&d).contains("on the bottom"), bottom);
        for name in ["Ox", "Hut"] {
            choose(&mut t, name);
        }
        t.resolve_all();
        let cards = library(&t, A);
        let at = if bottom { cards.len() - 3 } else { 0 };
        assert_eq!(cards[at..at + 3], ["Bear".to_string(), "Hut".into(), "Ox".into()]);
    }
}

/// "Return a creature card at random from your graveyard to your hand."
#[test]
fn at_random() {
    let mut all = cards();
    let grave = json!({"cards_in": {"zone": "graveyard", "who": "you", "filter": {"type": "creature"}}});
    all.push(instant(
        "Luck",
        &[],
        json!([
            {"mill": {"count": 3}},
            {"pick": {"from": grave, "random": true}},
            {"return_to_hand": "last"}
        ]),
    ));
    let mut t = game(all).on_top(A, &LANDS).hand(A, &["Luck"]).start();
    t.cast_and_resolve(A, "Luck", &[]);
    assert_eq!(
        (t.holds(A, "Bear") as u32 + t.holds(A, "Ox") as u32, t.hand_size(A)),
        (1, 1)
    );
}

/// "Put all creature cards from among them onto the battlefield and the rest
/// into your graveyard": there is nothing to choose.
#[test]
fn all_that_match() {
    let effects = json!([
        {"reveal": top(3)},
        {"pick": {"from": "last", "what": {"type": "creature"}, "all": true}},
        {"put_onto_battlefield": {"what": "last"}},
        {"put_into_graveyard": "rest"}
    ]);
    let mut t = game(with_spell("Call", effects))
        .on_top(A, &LANDS)
        .hand(A, &["Call"])
        .start();
    t.cast_and_resolve(A, "Call", &[]);
    assert!(t.lives("Bear") && t.lives("Ox") && t.in_graveyard(A, "Hut"));
}

/// "You may put a creature card from your hand or graveyard onto the
/// battlefield. Put two +1/+1 counters on it. If you didn't, draw a card."
/// What was picked is known after other effects too.
#[test]
fn from_two_zones() {
    let mine = |zone: &str| json!({"cards_in": {"zone": zone, "who": "you"}});
    let effects = json!([
        {"mill": {"count": 1}},
        {"pick": {"from": {"together": [mine("hand"), mine("graveyard")]}, "what": {"type": "creature"}, "up_to": true}},
        {"put_onto_battlefield": {"what": "picked"}},
        {"if": {"is": {"at_least": [{"count_sel": "last"}, 1]}, "then": [], "else": [{"draw": {}}]}},
        {"gain_life": {"amount": {"count_sel": "picked"}}}
    ]);
    let both = with_spell("Rise", effects);
    for (pick, life) in [(Some("Ox"), 21), (Some("Bear"), 21), (None, 20)] {
        let mut t = game(both.clone()).on_top(A, &["Ox"]).hand(A, &["Rise", "Bear"]).start();
        begin(&mut t, "Rise", &[]);
        assert_eq!(names(&t), ["Bear", "Ox"]);
        match pick {
            Some(name) => choose(&mut t, name),
            None => t.submit(Choice::Done),
        }
        t.resolve_all();
        assert_eq!(t.life(A), life);
        let there = |name| pick == Some(name);
        assert_eq!((t.lives("Ox"), t.lives("Bear")), (there("Ox"), there("Bear")));
        assert_eq!(
            t.hand_size(A),
            if pick == Some("Ox") { 1 } else { pick.map_or(2, |_| 0) }
        );
    }
}

/// "Reveal the top card of your library. If it's a creature card, ..." and the
/// card that was turned over is still known after the damage.
#[test]
fn the_card_that_was_revealed() {
    let effects = json!([
        {"reveal": top(1)},
        {"damage": {"amount": {"mana_value_of": "last"}, "to": {"target": 0}}},
        {"return_to_hand": "picked"}
    ]);
    let mut all = cards();
    all.push(instant("Omen", &[json!({"player": "any"})], effects));
    let mut t = game(all).on_top(A, &["Ox"]).hand(A, &["Omen"]).start();
    t.cast_and_resolve(A, "Omen", &[Target::Player(B)]);
    assert!(t.life(B) == 17 && t.holds(A, "Ox"));
}

/// "Target player shuffles." (Rule 701.24)
#[test]
fn shuffling() {
    let mut all = cards();
    all.push(instant(
        "Mix",
        &[json!({"player": "any"})],
        json!([{"shuffle": {"target": 0}}]),
    ));
    let many = ["Bear", "Ox", "Cow", "Hut", "Ghost", "Bear", "Ox", "Cow", "Hut", "Ghost"];
    let mut t = game(all).on_top(B, &many).hand(A, &["Mix"]).start();
    let before = library(&t, B);
    t.cast_and_resolve(A, "Mix", &[Target::Player(B)]);
    let mut after = library(&t, B);
    assert_ne!(before, after);
    let mut before = before;
    before.sort();
    after.sort();
    assert_eq!(before, after);
}
