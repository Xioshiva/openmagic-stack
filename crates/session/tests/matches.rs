//! Matches of several games with sideboarding. Rule numbers as everywhere; `MTR` are the
//! Magic Tournament Rules of February 27, 2026.

use rules_cards::{build_db, JsonCards, StarterSet};
use rules_core::*;
use rules_formats::{Deck, DeckRules, Format};
use rules_session::*;
use serde_json::{json, Value};
use std::sync::Arc;

const ANN: PlayerId = PlayerId(0);
const BEN: PlayerId = PlayerId(1);

const RED: &str = "16 Mountain\n8 Forest\n4 Ember Bolt\n4 Rushing Raider\n4 Forge Duelist\n4 Wildfire Burst\n\
    4 Grove Mystic\n4 Timber Bear\n4 Trampling Boar\n4 Sudden Growth\n4 Iron Blade\n\
    Sideboard\n3 Radiant Judgment\n2 Deny";
const BLUE: &str = "10 Island\n8 Swamp\n8 Plains\n4 Mist Drake\n4 Deny\n4 Deep Study\n4 Night Stalker\n\
    4 Venomous Asp\n4 Grave Chorus\n4 Dawn Recruit\n4 Banner Captain\n2 Radiant Judgment\n\
    Sideboard\n2 Radiant Judgment\n4 Timber Bear";

/// Cards that end a game at once.
const QUICK: &str = r#"[
    {"name": "Truce", "cost": "{0}", "types": ["instant"], "spell": {"effects": ["draw_game"]}},
    {"name": "Friend", "cost": "{1}", "types": ["creature"], "power": 1, "toughness": 1,
     "companion": {"every": {"type": "land"}}}
]"#;

fn db() -> Arc<CardDb> {
    Arc::new(build_db(&[&StarterSet, &JsonCards(QUICK)]).unwrap())
}
fn deck(list: &str) -> Deck {
    list.parse().unwrap()
}
fn seats(decks: &[&str]) -> Vec<Seat> {
    let seat = |(list, name): (&&str, &str)| Seat {
        name: name.into(),
        deck: deck(list),
        bot: None,
    };
    decks.iter().zip(["Ann", "Ben", "Cleo"]).map(seat).collect()
}
fn sixty() -> Arc<dyn Format> {
    Arc::new(DeckRules::sixty_card())
}
fn start_as(format: DeckRules, decks: &[&str], seed: u64, best_of: u32) -> Result<Match, String> {
    Match::start(db(), Arc::new(format), seats(decks), seed, best_of, None)
}
fn start(seed: u64) -> Match {
    start_as(DeckRules::sixty_card(), &[RED, BLUE], seed, 3).unwrap()
}
fn ask(m: &mut Match, p: PlayerId, request: Value) -> Value {
    serde_json::from_str(&m.handle_json(p, &request.to_string())).unwrap()
}
fn look(m: &mut Match, p: PlayerId) -> Value {
    ask(m, p, json!({"type": "look"}))
}
fn lists(list: &str) -> Option<DeckLists> {
    let Deck { main, sideboard, .. } = deck(list);
    Some(DeckLists { main, sideboard })
}
/// Both keep their decks.
fn go_on(m: &mut Match) {
    m.sideboard(ANN, None).unwrap();
    m.sideboard(BEN, None).unwrap();
}
/// Answers the question who begins, and returns who was asked.
fn begin(m: &mut Match, first: PlayerId) -> PlayerId {
    let d = m.session().game().decision().unwrap().clone();
    assert_eq!(d.kind, DecisionKind::FirstTurn);
    let option = d.options.iter().position(|o| *o == Choice::Player(first)).unwrap();
    m.choose(d.player, option).unwrap();
    assert_eq!(m.session().game().active_player(), first);
    d.player
}
fn step(m: &mut Match, rng: &mut Rng) {
    let p = m.waiting_for().unwrap();
    if m.is_sideboarding(p) {
        m.sideboard(p, None).unwrap();
    } else if m.can_take_back(p) && rng.below(20) == 0 {
        m.take_back(p).unwrap();
    } else {
        m.choose_with(p, |_, d| rng.below(d.options.len())).unwrap();
    }
}
/// The names of all cards that a player has in their library and hand.
fn holds(m: &Match, p: PlayerId, name: &str) -> usize {
    let g = m.session().game();
    let pl = &g.players()[p.0 as usize];
    let all = pl.library.iter().chain(&pl.hand);
    all.filter(|id| g.name(**id) == name).count()
}
/// Somebody casts the Truce in their hand, and the game is a draw.
fn draw(m: &mut Match) {
    while m.session().result().is_none() {
        let p = m.waiting_for().unwrap();
        m.choose_with(p, |_, d| {
            let cast = |c: &Choice| matches!(c, Choice::Cast(_));
            d.options.iter().position(cast).unwrap_or(0)
        })
        .unwrap();
    }
    assert_eq!(m.session().result(), Some(GameResult::Draw));
}

#[test]
fn a_whole_match_over_json() {
    for seed in 0..3 {
        let mut m = start(seed);
        let mut rng = Rng::new(seed);
        let mut seen = [0, 0];
        let (mut revision, mut chooser) = (0, None);
        while let Some(p) = m.waiting_for() {
            let i = p.0 as usize;
            let now = ask(&mut m, p, json!({"type": "look", "seen": seen[i]}));
            // Both go on counting in the next game.
            assert!(now["revision"].as_u64().unwrap() >= revision);
            assert!(now["seen"].as_u64().unwrap() >= seen[i]);
            revision = now["revision"].as_u64().unwrap();
            let at = &now["match"];
            assert_eq!(at["best_of"], 3);
            let answer = if at["next"].is_object() {
                assert!(now["decision"].is_null() && !now["view"]["result"].is_null());
                let loser = 1 - at["results"].as_array().unwrap().last().unwrap()["won"]
                    .as_u64()
                    .unwrap();
                assert_eq!(at["next"]["chooser"], loser);
                chooser = Some(loser);
                json!({"type": "sideboard", "seen": now["seen"]})
            } else {
                if now["decision"]["kind"] == "first_turn" {
                    // Rule 103.1: the loser of the game before.
                    assert!(chooser.is_none_or(|c| c == p.0 as u64));
                    assert_eq!(now["decision"]["question"], "Who takes the first turn?");
                    assert_eq!(now["decision"]["options"][0]["choice"], json!({"player": p}));
                    assert!(now["view"]["hand"].as_array().unwrap().is_empty());
                }
                let n = now["decision"]["options"].as_array().unwrap().len();
                json!({"type": "choose", "revision": revision, "option": rng.below(n), "seen": now["seen"]})
            };
            let after = ask(&mut m, p, answer);
            assert_eq!(after["type"], "update", "{after}");
            seen[i] = after["seen"].as_u64().unwrap();
        }
        let end = look(&mut m, ANN);
        let won = end["match"]["result"]["won"].as_u64().unwrap() as usize;
        assert_eq!(end["match"]["wins"][won], 2);
        assert_eq!(end["match"]["game"].as_u64().unwrap() as usize, m.results().len());
        assert!((2..=3).contains(&m.results().len()) && end["match"]["next"].is_null());
        // Only the events of the last game.
        let started = |e: &&Value| e["event"]["type"] == "game_started";
        assert_eq!(end["events"].as_array().unwrap().iter().filter(started).count(), 1);
        let late = ask(&mut m, ANN, json!({"type": "sideboard"}));
        assert_eq!(late["code"], "game_over");
    }
}

/// Rule 103.1: chance chooses who chooses, and then the loser of each game.
#[test]
fn who_chooses_who_begins() {
    let asked = |seed| start(seed).waiting_for().unwrap();
    assert!((0..20).any(|s| asked(s) == ANN) && (0..20).any(|s| asked(s) == BEN));

    let mut m = start(1);
    begin(&mut m, BEN);
    m.concede(ANN).unwrap();
    assert_eq!(m.wins(), [0, 1]);
    go_on(&mut m);
    // They can let the other one begin.
    assert_eq!(begin(&mut m, BEN), ANN);
    m.concede(BEN).unwrap();
    go_on(&mut m);
    assert_eq!(begin(&mut m, BEN), BEN);
    m.concede(ANN).unwrap();
    assert_eq!((m.result(), m.wins()), (Some(GameResult::Won(BEN)), vec![1, 2]));
    assert!(m.waiting_for().is_none());
}

/// The setup can say who begins. In the next games the loser chooses.
#[test]
fn the_first_player_of_the_setup() {
    let mut m = Match::start(db(), sixty(), seats(&[RED, BLUE]), 1, 3, Some(BEN)).unwrap();
    assert_eq!(m.session().game().active_player(), BEN);
    assert_ne!(look(&mut m, BEN)["decision"]["kind"], "first_turn");
    m.concede(BEN).unwrap();
    go_on(&mut m);
    assert_eq!(begin(&mut m, ANN), BEN);
}

/// Rule 103.1 and MTR 2.1: a draw counts for nobody, and whoever chose before chooses again.
#[test]
fn drawn_games() {
    let quick = "40 Truce\n20 Plains";
    let mut m = start_as(DeckRules::open(), &[quick, quick], 4, 3).unwrap();
    let chooser = begin(&mut m, BEN);
    for _ in 0..4 {
        draw(&mut m);
        assert_eq!((m.wins(), m.result()), (vec![0, 0], None));
        go_on(&mut m);
        assert_eq!(begin(&mut m, ANN), chooser);
    }
    m.concede(ANN).unwrap();
    go_on(&mut m);
    assert_eq!(begin(&mut m, ANN), ANN);
    draw(&mut m);
    go_on(&mut m);
    assert_eq!(begin(&mut m, ANN), ANN);
    m.concede(ANN).unwrap();
    assert_eq!(m.result(), Some(GameResult::Won(BEN)));
    assert_eq!((m.number(), m.results().len()), (7, 7));
    // Who the setup lets begin counts as the one who chose.
    let mut m = Match::start(
        db(),
        Arc::new(DeckRules::open()),
        seats(&[quick, quick]),
        1,
        3,
        Some(BEN),
    )
    .unwrap();
    draw(&mut m);
    go_on(&mut m);
    assert_eq!(begin(&mut m, ANN), BEN);
    // A single game can be a draw.
    let mut m = start_as(DeckRules::open(), &[quick, quick], 4, 1).unwrap();
    draw(&mut m);
    assert_eq!(m.result(), Some(GameResult::Draw));
}

const RED_2: &str = "16 Mountain\n8 Forest\n3 Radiant Judgment\n1 Deny\n4 Rushing Raider\n4 Forge Duelist\n\
    4 Wildfire Burst\n4 Grove Mystic\n4 Timber Bear\n4 Trampling Boar\n4 Sudden Growth\n4 Iron Blade\n\
    Sideboard\n1 Deny\n4 Ember Bolt";

/// Rule 100.4: the same cards in another division, and the deck stays legal.
#[test]
fn sideboarding() {
    let mut m = start(2);
    assert!(!m.is_sideboarding(ANN));
    assert_eq!(
        ask(&mut m, ANN, json!({"type": "sideboard"}))["code"],
        "illegal",
        "during a game"
    );
    assert_eq!(
        (holds(&m, ANN, "Ember Bolt"), holds(&m, ANN, "Radiant Judgment")),
        (4, 0)
    );
    m.concede(ANN).unwrap();
    assert!(m.is_sideboarding(ANN) && m.is_sideboarding(BEN));

    let mut refused = |list: &str, why: &str| {
        let e = m.sideboard(ANN, lists(list)).unwrap_err();
        assert_eq!(e.code, ErrorCode::Illegal);
        assert!(e.message.contains(why), "{}", e.message);
    };
    // The numbers are right, but one card comes from nowhere.
    refused(
        &RED.replace("3 Radiant", "2 Radiant").replace("2 Deny", "3 Deny"),
        "3 copies of Deny",
    );
    refused(&RED.replace("2 Deny", ""), "0 copies of Deny");
    refused(&RED.replace("2 Deny", "2 Deny\n1 Night Stalker"), "but there are 0");
    refused(&RED.replace("2 Deny", "2 Deny\n1 No Such Card"), "No Such Card");
    let small = RED
        .replace("16 Mountain", "15 Mountain")
        .replace("2 Deny", "2 Deny\n1 Mountain");
    refused(&small, "the main deck has 59 cards");
    refused(&RED.replace("2 Deny", "2 Deny\n4000000000 Mountain"), "more than");
    assert!(m.is_sideboarding(ANN));
    let half = ask(&mut m, ANN, json!({"type": "sideboard", "sideboard": [["Forest", 15]]}));
    assert_eq!(half["code"], "bad_request");
    // An empty sideboard can be left out.
    let short = ask(&mut m, ANN, json!({"type": "sideboard", "main": [["Forest", 60]]}));
    assert_eq!(short["code"], "illegal");

    // Entries without cards don't matter.
    m.sideboard(ANN, lists(&RED.replace("2 Deny", "2 Deny\n0 Mist Drake")))
        .unwrap();
    assert!(!m.record().setup.seats[0]
        .deck
        .sideboard
        .iter()
        .any(|c| c.0 == "Mist Drake"));
    assert!(!look(&mut m, ANN)["match"]["next"]["deck"]
        .to_string()
        .contains("Mist Drake"));

    // More cards in the deck than before are allowed (MTR 3.16).
    let larger = RED.replace(
        "Sideboard\n3 Radiant Judgment\n2 Deny",
        "3 Radiant Judgment\nSideboard\n2 Deny",
    );
    m.sideboard(ANN, lists(&larger)).unwrap();
    // As long as the other one isn't ready, she can think again.
    m.sideboard(ANN, lists(RED_2)).unwrap();
    assert!(!m.is_sideboarding(ANN) && m.is_sideboarding(BEN));
    assert_eq!(m.waiting_for(), Some(BEN));
    let request = json!({"type": "sideboard", "main": deck(BLUE).main, "sideboard": deck(BLUE).sideboard});
    let u = ask(&mut m, BEN, request);
    assert_eq!((&u["match"]["game"], &u["match"]["next"]), (&json!(2), &Value::Null));
    assert_eq!(u["view"]["result"], Value::Null);
    assert_eq!(
        (holds(&m, ANN, "Ember Bolt"), holds(&m, ANN, "Radiant Judgment")),
        (0, 3)
    );
    begin(&mut m, ANN);
    let side = &look(&mut m, ANN)["view"]["sideboard"];
    assert_eq!(side.as_array().unwrap().len(), 5);

    // The next time she starts from this deck, and can go back to the first one.
    m.concede(BEN).unwrap();
    let next = look(&mut m, ANN)["match"]["next"].clone();
    assert_eq!(next["deck"]["sideboard"], json!([["Deny", 1], ["Ember Bolt", 4]]));
    assert_eq!(next["original"], json!(deck(RED)));
    go_on(&mut m);
    assert_eq!(holds(&m, ANN, "Radiant Judgment"), 3);
}

/// Rule 100.4a: fifteen cards at most, also when a large deck gets smaller.
#[test]
fn a_sideboard_that_gets_too_large() {
    let large = "30 Mountain\n30 Forest\n10 Plains\nSideboard\n4 Ember Bolt\n4 Deny\n4 Timber Bear";
    let mut m = start_as(DeckRules::sixty_card(), &[large, BLUE], 2, 3).unwrap();
    m.concede(ANN).unwrap();
    let small = |n: u32| {
        let side = "4 Ember Bolt\n4 Deny\n4 Timber Bear";
        lists(&format!(
            "30 Mountain\n30 Forest\n{} Plains\nSideboard\n{side}\n{n} Plains",
            10 - n
        ))
    };
    let e = m.sideboard(ANN, small(4)).unwrap_err();
    assert!(e.message.contains("16 cards and may have at most 15"), "{e}");
    m.sideboard(ANN, small(3)).unwrap();
}

/// MTR 7.2: in Limited there are always more basic lands.
#[test]
fn basic_lands_in_limited() {
    let pool = "17 Forest\n23 Timber Bear\nSideboard\n6 Night Stalker";
    let mut m = start_as(DeckRules::limited(), &[pool, pool], 2, 3).unwrap();
    m.concede(ANN).unwrap();
    let next = look(&mut m, ANN)["match"]["next"].clone();
    assert_eq!(next["free_cards"].as_array().unwrap().len(), 5);
    let other = "9 Forest\n8 Swamp\n17 Timber Bear\n6 Night Stalker\nSideboard\n6 Timber Bear";
    m.sideboard(ANN, lists(other)).unwrap();
    let more = other.replace("17 Timber Bear", "18 Timber Bear");
    assert!(m.sideboard(ANN, lists(&more)).is_err());
    m.sideboard(BEN, None).unwrap();
    assert_eq!(holds(&m, ANN, "Swamp"), 8);
    // Nobody has more of them in constructed decks.
    let mut m = start(1);
    m.concede(ANN).unwrap();
    let swamps = RED.replace("Sideboard", "4 Swamp\nSideboard");
    assert!(m.sideboard(ANN, lists(&swamps)).is_err());
}

/// MTR 3.16: nobody has to tell how many cards they changed.
#[test]
fn what_the_other_player_learns() {
    let mut m = start(2);
    m.concede(ANN).unwrap();
    let before = look(&mut m, BEN);
    m.sideboard(ANN, lists(RED_2)).unwrap();
    let after = look(&mut m, BEN);
    assert_eq!(before["match"]["next"]["ready"], json!([false, false]));
    assert_eq!(after["match"]["next"]["ready"], json!([true, false]));
    assert_eq!(before["match"]["next"]["deck"], after["match"]["next"]["deck"]);
    assert_eq!((&before["events"], &before["view"]), (&after["events"], &after["view"]));
    for p in [BEN, SPECTATOR] {
        let text = look(&mut m, p)["match"].to_string();
        assert!(!text.contains("Ember Bolt"), "{text}");
    }
    assert_eq!(look(&mut m, SPECTATOR)["match"]["next"]["deck"], Value::Null);
    m.sideboard(BEN, None).unwrap();
    begin(&mut m, ANN);
    let u = look(&mut m, BEN);
    assert_eq!(u["view"]["looking_at"], json!([]));
    // But they can count its cards at any time.
    let sizes: Vec<_> = u["view"]["players"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["sideboard_size"])
        .collect();
    assert_eq!(sizes, [5, 6]);
}

/// Rule 702.139b: a companion fits the deck of this game, and not the one before.
#[test]
fn a_companion_after_sideboarding() {
    let lands = "60 Plains\nSideboard\n1 Friend\n4 Timber Bear";
    let bears = "60 Plains\n4 Timber Bear\nSideboard\n1 Friend";
    let mut m = start_as(DeckRules::sixty_card(), &[lands, BLUE], 3, 3).unwrap();
    begin(&mut m, ANN);
    let asks = |m: &Match| m.session().game().decision().unwrap().kind == DecisionKind::Companion;
    assert!(asks(&m));
    m.choose(ANN, 0).unwrap();
    assert!(look(&mut m, BEN)["view"]["players"][0]["companion"].is_object());
    m.concede(ANN).unwrap();
    m.sideboard(ANN, lists(bears)).unwrap();
    m.sideboard(BEN, None).unwrap();
    begin(&mut m, ANN);
    assert!(!asks(&m));
    assert!(look(&mut m, BEN)["view"]["players"][0]["companion"].is_null());
}

#[test]
fn giving_up_the_match() {
    // In the middle of a game, which counts for the other one.
    let mut m = start(5);
    begin(&mut m, ANN);
    let u = ask(&mut m, ANN, json!({"type": "concede_match"}));
    assert_eq!(u["match"]["result"], json!({"won": 1}));
    assert_eq!(
        (&u["match"]["wins"], &u["view"]["result"]),
        (&json!([0, 1]), &json!({"won": 1}))
    );
    assert!(m.waiting_for().is_none());
    for request in ["concede", "concede_match", "sideboard"] {
        let e = ask(&mut m, BEN, json!({"type": request}));
        assert_eq!(e["type"], "error", "{request}");
    }
    // Between two games, also by the one who is ahead.
    let mut m = start(5);
    m.concede(ANN).unwrap();
    assert_eq!(ask(&mut m, ANN, json!({"type": "concede"}))["code"], "game_over");
    m.sideboard(ANN, None).unwrap();
    m.concede_match(BEN).unwrap();
    assert_eq!((m.result(), m.wins()), (Some(GameResult::Won(ANN)), vec![0, 1]));
    assert!(look(&mut m, ANN)["match"]["next"].is_null());
    assert!(m.sideboard(BEN, None).is_err());
}

/// An answer to a question of the last game must not answer one of this game.
#[test]
fn late_answers() {
    let mut m = start(6);
    let p = m.waiting_for().unwrap();
    let old = json!({"type": "choose", "revision": 0, "option": 0});
    m.concede(ANN).unwrap();
    assert_eq!(ask(&mut m, p, old.clone())["type"], "error");
    go_on(&mut m);
    assert_eq!(m.revision(), 3);
    assert_eq!(m.waiting_for(), Some(ANN));
    assert_eq!(ask(&mut m, ANN, old)["code"], "stale");
    // A double click on the button that keeps the deck.
    assert_eq!(ask(&mut m, ANN, json!({"type": "sideboard"}))["code"], "illegal");
    assert_eq!(m.revision(), 3);
}

/// Somebody who hasn't looked for a while gets the events of this game, and all of them.
#[test]
fn events_of_an_earlier_game() {
    let mut m = start(6);
    let mut rng = Rng::new(1);
    for _ in 0..20 {
        step(&mut m, &mut rng);
    }
    let first = look(&mut m, ANN)["seen"].as_u64().unwrap();
    m.concede(ANN).unwrap();
    go_on(&mut m);
    begin(&mut m, ANN);
    let all = look(&mut m, ANN);
    let some = ask(&mut m, ANN, json!({"type": "look", "seen": first}));
    assert!(!all["events"].as_array().unwrap().is_empty());
    assert_eq!(all["events"], some["events"]);
    assert_eq!(all["events"][0]["event"]["type"], "game_started");
    let now = all["seen"].as_u64().unwrap();
    assert!(now > first + all["events"].as_array().unwrap().len() as u64 - 1);
    let none = ask(&mut m, ANN, json!({"type": "look", "seen": now}));
    assert_eq!(none["events"], json!([]));
}

fn again(m: &Match) -> Result<Match, String> {
    let text = serde_json::to_string(&m.record()).unwrap();
    let record: Record = serde_json::from_str(&text).unwrap();
    assert_eq!(record, m.record());
    Match::from_record(db(), &record, |id| (id == "sixty_card").then(sixty))
}

/// A match can be saved at any moment, and goes on in the same way.
#[test]
fn saved_matches() {
    let mut m = start(7);
    let mut rng = Rng::new(7);
    let (mut n, mut beside) = (0, 0);
    while m.result().is_none() {
        let waits = m.waiting_for().unwrap();
        if m.is_sideboarding(waits) && beside < 4 {
            beside += 1;
            let mut copy = again(&m).unwrap();
            assert_eq!(copy.record(), m.record());
            if waits == ANN {
                for m in [&mut m, &mut copy] {
                    m.sideboard(ANN, lists(RED_2)).unwrap();
                }
                assert_eq!(copy.record(), m.record());
                copy = again(&copy).unwrap();
            }
            for p in [ANN, BEN, SPECTATOR] {
                assert_eq!(copy.update(p, 0), m.update(p, 0));
            }
            m = copy;
        } else if n % 400 == 0 {
            m = again(&m).unwrap();
        }
        n += 1;
        step(&mut m, &mut rng);
    }
    assert!(beside >= 1);
    let end = again(&m).unwrap();
    assert_eq!((end.result(), end.wins()), (m.result(), m.wins()));
    assert_eq!(m.summary().wins, m.wins());

    // What is refused: another end, no such format, and a match as a single game.
    let mut record = m.record();
    assert!(Match::from_record(db(), &record, |_| None)
        .err()
        .unwrap()
        .contains("unknown format"));
    assert!(Session::from_record(db(), &record).err().unwrap().contains("match"));
    record.actions.pop();
    assert!(Match::from_record(db(), &record, |_| Some(sixty())).is_err());
    record.summary = None;
    assert!(Match::from_record(db(), &record, |_| Some(sixty())).is_ok());
    record.actions.push(Action::ConcedeMatch(PlayerId(9)));
    assert!(Match::from_record(db(), &record, |_| Some(sixty())).is_err());
}

/// A single game is the same in a match and in a session, down to what is saved.
#[test]
fn a_match_of_one_game() {
    for seed in 0..3 {
        let mut m = start_as(DeckRules::sixty_card(), &[RED, BLUE], seed, 1).unwrap();
        let mut s = Session::start(db(), &DeckRules::sixty_card(), seats(&[RED, BLUE]), seed).unwrap();
        let mut rng = Rng::new(seed);
        for _ in 0..300 {
            let Some(p) = s.waiting_for() else { break };
            let option = rng.below(s.game().decision().unwrap().options.len());
            s.choose(p, option).unwrap();
            m.choose(p, option).unwrap();
        }
        for p in [ANN, BEN, SPECTATOR] {
            let request = r#"{"type": "look"}"#;
            assert_eq!(m.handle_json(p, request), s.handle_json(p, request));
        }
        let text = serde_json::to_string(&s.record()).unwrap();
        assert_eq!(serde_json::to_string(&m.record()).unwrap(), text);
        for new in ["best_of", "wins", "chooses_first"] {
            assert!(!text.contains(new), "{new} is not in saves of single games");
        }
        assert_eq!(Session::from_record(db(), &m.record()).unwrap().record(), s.record());
        m.concede_match(BEN).unwrap();
        assert_eq!(m.result(), Some(GameResult::Won(ANN)));
        assert_eq!(Session::from_record(db(), &m.record()).unwrap().result(), m.result());
    }
    let mut s = Session::start(db(), &DeckRules::sixty_card(), seats(&[RED, BLUE]), 1).unwrap();
    assert!(s.handle_json(ANN, r#"{"type": "sideboard"}"#).contains("single game"));
}

#[test]
fn setups_that_are_refused() {
    let why = |f: DeckRules, decks: &[&str], n| start_as(f, decks, 1, n).err().unwrap();
    assert!(why(DeckRules::sixty_card(), &[RED, BLUE], 2).contains("odd number"));
    assert!(why(DeckRules::sixty_card(), &[RED, BLUE], 0).contains("odd number"));
    assert!(why(DeckRules::sixty_card(), &[RED, BLUE, RED], 3).contains("two players"));
    assert!(why(DeckRules::sixty_card(), &[RED, "10 Island"], 3).starts_with("the deck of Ben"));
    // Rule 903.5f.
    let life = include_str!("../../cards/decks/commander-life.txt");
    assert!(why(DeckRules::commander(), &[life, life], 3).contains("single game"));
    let commander = start_as(DeckRules::commander(), &[life, life, life], 1, 1).unwrap();
    assert_eq!(commander.seats().len(), 3);
    assert!(start_as(DeckRules::sixty_card(), &[RED, BLUE], 1, 5).is_ok());
}

/// In a game with more players, whoever gives up leaves, and the others go on.
#[test]
fn a_game_with_three_players() {
    let mut m = start_as(DeckRules::sixty_card(), &[RED, BLUE, RED], 1, 1).unwrap();
    m.concede_match(ANN).unwrap();
    assert!(m.result().is_none());
    // Once is enough. Again it changes nothing, so that the others can go on.
    let now = m.revision();
    assert_eq!(ask(&mut m, ANN, json!({"type": "concede_match"}))["type"], "error");
    assert_eq!(m.revision(), now);
    m.concede_match(BEN).unwrap();
    assert_eq!(m.result(), Some(GameResult::Won(PlayerId(2))));
}
