use rules_core::*;
use rules_formats::{Deck, DeckRules};
use rules_session::*;
use serde_json::{json, Value};

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);

const RED: &str = "16 Mountain\n8 Forest\n4 Ember Bolt\n4 Rushing Raider\n4 Forge Duelist\n4 Wildfire Burst\n\
    4 Grove Mystic\n4 Timber Bear\n4 Trampling Boar\n4 Sudden Growth\n4 Iron Blade";
const BLUE: &str = "10 Island\n8 Swamp\n8 Plains\n4 Mist Drake\n4 Deny\n4 Deep Study\n4 Night Stalker\n\
    4 Venomous Asp\n4 Grave Chorus\n4 Dawn Recruit\n4 Banner Captain\n2 Radiant Judgment";

fn seat(name: &str, deck: &str) -> Seat {
    Seat {
        name: name.into(),
        deck: deck.parse().unwrap(),
        bot: None,
    }
}

fn start(seed: u64) -> Session {
    let seats = vec![seat("Ann", RED), seat("Ben", BLUE)];
    Session::start(rules_cards::starter_db(), &DeckRules::sixty_card(), seats, seed).unwrap()
}

fn ask(s: &mut Session, p: PlayerId, request: Value) -> Value {
    serde_json::from_str(&s.handle_json(p, &request.to_string())).unwrap()
}

/// Random choices, sometimes taking a spell back.
fn step(s: &mut Session, rng: &mut Rng) {
    let p = s.waiting_for().unwrap();
    if s.can_take_back(p) && rng.below(20) == 0 {
        s.take_back(p).unwrap();
    } else {
        s.choose_with(p, |_, d| rng.below(d.options.len())).unwrap();
    }
}

fn play_out(s: &mut Session, seed: u64) {
    let mut rng = Rng::new(seed);
    while s.result().is_none() {
        assert!(s.revision() < 100_000, "the game does not end");
        step(s, &mut rng);
    }
}

#[test]
fn a_whole_game_over_json() {
    let mut s = start(1);
    let mut seen = [0, 0];
    let mut rng = Rng::new(9);
    while let Some(p) = s.waiting_for() {
        let i = p.0 as usize;
        let u = ask(&mut s, p, json!({"type": "look", "seen": seen[i]}));
        assert_eq!(u["type"], "update");
        assert_eq!(u["names"], json!(["Ann", "Ben"]));
        assert!(u["decision"]["question"].as_str().unwrap().ends_with(['.', '?']));
        let options = u["decision"]["options"].as_array().unwrap();
        let pick = &options[rng.below(options.len())];
        assert!(pick["text"].is_string());
        let answer = json!({"type": "choose", "revision": u["revision"], "option": pick["index"], "seen": u["seen"]});
        let u = ask(&mut s, p, answer);
        assert_eq!(u["type"], "update", "{u}");
        seen[i] = u["seen"].as_u64().unwrap() as usize;
    }
    let u = ask(&mut s, P0, json!({"type": "look"}));
    assert!(!u["view"]["result"].is_null());
    assert!(u["decision"].is_null());
    assert_eq!(
        u["events"].as_array().unwrap().len(),
        u["seen"].as_u64().unwrap() as usize
    );
    let again = ask(
        &mut s,
        P0,
        json!({"type": "choose", "revision": u["revision"], "option": 0}),
    );
    assert_eq!(again["code"], "game_over");
}

#[test]
fn wrong_requests_change_nothing() {
    let mut s = start(2);
    let p = s.waiting_for().unwrap();
    let other = PlayerId(1 - p.0);
    let code = |s: &mut Session, p, r| ask(s, p, r)["code"].as_str().map(str::to_string);
    let is = |c: &str| Some(c.to_string());
    assert_eq!(code(&mut s, p, json!({"type": "jump"})), is("bad_request"));
    assert_eq!(
        code(&mut s, p, json!({"type": "choose", "option": 0})),
        is("bad_request")
    );
    assert_eq!(code(&mut s, PlayerId(7), json!({"type": "look"})), is("unknown_seat"));
    assert_eq!(
        code(&mut s, PlayerId(7), json!({"type": "concede"})),
        is("unknown_seat")
    );
    let choose = json!({"type": "choose", "revision": 0, "option": 0});
    assert_eq!(code(&mut s, other, choose.clone()), is("not_your_decision"));
    assert_eq!(
        code(&mut s, p, json!({"type": "choose", "revision": 0, "option": 99})),
        is("illegal")
    );
    assert_eq!(
        code(&mut s, p, json!({"type": "take_back", "revision": 0})),
        is("illegal")
    );
    assert_eq!(s.revision(), 0);
    // A double click: the second one must not answer the next decision.
    assert_eq!(code(&mut s, p, choose.clone()), None);
    assert_eq!(code(&mut s, p, choose), is("stale"));
    assert_eq!(s.revision(), 1);
}

#[test]
fn bad_setups_are_refused() {
    let db = rules_cards::starter_db();
    let begin = |f: &DeckRules, seats| Session::start(db.clone(), f, seats, 1).map(|_| ()).unwrap_err();
    let sixty = DeckRules::sixty_card();
    assert!(begin(&sixty, vec![seat("Ann", RED)]).contains("players"));
    let small = vec![seat("Ann", RED), seat("Ben", "10 Island")];
    assert!(begin(&sixty, small).starts_with("the deck of Ben: "));
    let huge = vec![seat("Ann", RED), seat("Ben", "4000000000 Island")];
    assert!(begin(&DeckRules::open(), huge).contains("more than"));
    for part in ["Sideboard", "Attractions"] {
        let list = format!("10 Island\n{part}\n4000000000 Island");
        let huge = vec![seat("Ann", RED), seat("Ben", &list)];
        let why = begin(&DeckRules::open(), huge);
        assert!(why.contains("more than") || why.contains("Attraction"), "{part}: {why}");
    }
}

/// Nothing a player gets may name an object the other one has hidden.
#[test]
fn hidden_cards_stay_hidden() {
    for seed in 0..5 {
        let mut s = start(seed);
        let mut rng = Rng::new(seed);
        // Ids of cards while they were in a hidden zone, by owner.
        let mut secret = [std::collections::BTreeSet::new(), std::collections::BTreeSet::new()];
        let mut seen = [0, 0];
        loop {
            for p in s.game().players() {
                secret[p.id.0 as usize].extend(p.hand.iter().chain(&p.library).map(|o| o.0));
            }
            // At once: after a spell was taken back, another card may get its id.
            for p in [P0, P1] {
                let theirs = &secret[1 - p.0 as usize];
                let news = s.update(p, seen[p.0 as usize]);
                seen[p.0 as usize] = news.seen;
                for line in news.events {
                    let e = &line.event;
                    let fields: &[&str] = match e["type"].as_str().unwrap() {
                        "moved" => &["old", "new"],
                        "drew" => &["card"],
                        _ => &[],
                    };
                    for f in fields {
                        let id = e[f].as_u64();
                        assert!(id.is_none_or(|i| !theirs.contains(&(i as u32))), "{p} sees {e}");
                    }
                }
            }
            if s.result().is_some() {
                break;
            }
            step(&mut s, &mut rng);
        }
    }
}

#[test]
fn records_replay_exactly() {
    let db = rules_cards::starter_db();
    let mut took_back = false;
    for seed in 0..5 {
        let mut s = start(seed);
        play_out(&mut s, seed);
        let text = serde_json::to_string(&s.record()).unwrap();
        let record: Record = serde_json::from_str(&text).unwrap();
        took_back |= record.actions.contains(&Action::TakeBack);
        let again = Session::from_record(db.clone(), &record).unwrap();
        assert_eq!(again.revision(), s.revision());
        assert_eq!(again.update(P0, 0), s.update(P0, 0));
        assert_eq!(again.update(P1, 0), s.update(P1, 0));
    }
    assert!(took_back, "the test should cover taking back");
}

#[test]
fn a_saved_game_goes_on_the_same_way() {
    let mut s = start(3);
    let mut rng = Rng::new(3);
    for _ in 0..150 {
        step(&mut s, &mut rng);
    }
    let mut loaded = Session::from_record(rules_cards::starter_db(), &s.record()).unwrap();
    play_out(&mut s, 77);
    play_out(&mut loaded, 77);
    assert_eq!(loaded.record(), s.record());
}

#[test]
fn records_that_do_not_fit_are_refused() {
    let db = rules_cards::starter_db();
    let mut s = start(4);
    let mut rng = Rng::new(4);
    for _ in 0..100 {
        step(&mut s, &mut rng);
    }
    let good = s.record();
    let fails = |change: fn(&mut Record)| {
        let mut r = good.clone();
        change(&mut r);
        Session::from_record(db.clone(), &r).unwrap_err()
    };
    assert!(fails(|r| r.cards += 1).contains("other definitions"));
    assert!(fails(|r| r.engine = "0.0.1".into()).contains("engine 0.0.1"));
    assert!(fails(|r| r.version = 9).contains("layout"));
    assert!(fails(|r| r.actions[10] = Action::Choose(5000)).starts_with("action 11"));
    assert!(fails(|r| r.summary.as_mut().unwrap().turn += 1).contains("different game"));
    // Going back to an earlier moment is fine.
    let mut early = good.clone();
    early.actions.truncate(40);
    early.summary = None;
    assert_eq!(Session::from_record(db, &early).unwrap().revision(), 40);
}

#[test]
fn conceding_works_out_of_turn_and_is_recorded() {
    let mut s = start(5);
    let p = s.waiting_for().unwrap();
    let other = PlayerId(1 - p.0);
    let u = ask(&mut s, other, json!({"type": "concede"}));
    assert_eq!(u["view"]["result"], json!({"won": p}));
    let again = Session::from_record(rules_cards::starter_db(), &s.record()).unwrap();
    assert_eq!(again.result(), Some(GameResult::Won(p)));
}

#[test]
fn big_seeds_survive_javascript() {
    let s = start(u64::MAX - 1);
    let mut v = serde_json::to_value(s.record()).unwrap();
    assert_eq!(v["setup"]["seed"], "18446744073709551614");
    assert!(v["cards"].is_string());
    v["setup"]["seed"] = json!(7);
    assert_eq!(serde_json::from_value::<Record>(v).unwrap().setup.seed, 7);
    let _: Deck = serde_json::from_value(json!({"main": [["Forest", 60]]})).unwrap();
}

/// Four players with commanders, two of whom give up at some point.
#[test]
fn a_commander_game_can_be_saved_and_replayed() {
    let list = "Commander\n1 Sister Oriane, Lifekeeper\nDeck\n50 Forest\n48 Plains\n1 Timber Bear";
    let seats = ["Ann", "Ben", "Cem", "Dee"].map(|n| seat(n, list)).to_vec();
    let mut s = Session::start(rules_cards::starter_db(), &DeckRules::commander(), seats, 4).unwrap();
    let u = ask(&mut s, P1, json!({"type": "look"}));
    assert_eq!(
        u["view"]["players"][3]["command"][0]["now"]["name"],
        "Sister Oriane, Lifekeeper"
    );
    let mut rng = Rng::new(2);
    for n in 0..3000 {
        if n == 400 || n == 900 {
            s.concede(PlayerId(1 + (n > 400) as u8)).unwrap();
        }
        if s.waiting_for().is_none() {
            break;
        }
        step(&mut s, &mut rng);
    }
    assert!(s.game().players()[1].lost && s.game().commanders().iter().any(|c| c.casts > 0));
    let text = serde_json::to_string(&s.record()).unwrap();
    let again = Session::from_record(rules_cards::starter_db(), &serde_json::from_str(&text).unwrap()).unwrap();
    assert_eq!(again.summary(), s.summary());
}
