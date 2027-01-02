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
fn who_goes_first_can_be_chosen() {
    let begin = |seed, first| {
        let seats = vec![seat("Ann", RED), seat("Ben", BLUE)];
        Session::start_with(rules_cards::starter_db(), &DeckRules::sixty_card(), seats, seed, first)
    };
    for p in [P0, P1] {
        for seed in 0..5 {
            let s = begin(seed, Some(p)).unwrap();
            assert_eq!(s.game().active_player(), p);
            // A saved game remembers it.
            let again = Session::from_record(rules_cards::starter_db(), &s.record()).unwrap();
            assert_eq!(again.game().active_player(), p);
        }
    }
    assert!(begin(1, Some(PlayerId(2))).is_err());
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
    // Cards that have changed since are no problem while the game is the same.
    let mut changed = good.clone();
    changed.cards += 1;
    assert!(Session::from_record(db.clone(), &changed).is_ok());
    changed.summary.as_mut().unwrap().sign = None;
    assert!(Session::from_record(db.clone(), &changed).is_ok());
    for now in [
        fails(|r| (r.cards, r.summary) = (1, None)),
        fails(|r| (r.cards, r.actions[10]) = (1, Action::Choose(5000))),
        fails(|r| (r.cards, r.summary.as_mut().unwrap().turn) = (1, 99)),
        fails(|r| (r.cards, r.summary.as_mut().unwrap().sign) = (1, Some("0".into()))),
    ] {
        assert!(now.contains("other definitions"), "{now}");
    }
    assert!(fails(|r| r.summary.as_mut().unwrap().sign = Some("0".into())).contains("different game"));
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

/// Answers everything that the settings answer, and the rest at random.
/// Returns where each seat was asked with priority, and whose turn that was.
fn play_with(s: &mut Session, prefs: &[Prefs; 2], rounds: usize) -> Vec<(PlayerId, Step, bool)> {
    let mut rng = Rng::new(5);
    let mut asked = vec![];
    for _ in 0..rounds {
        let Some(p) = s.waiting_for() else { break };
        if let Some(option) = s.automatic(p, &prefs[p.0 as usize]) {
            s.choose(p, option).unwrap();
            continue;
        }
        let g = s.game();
        if g.decision().unwrap().kind == DecisionKind::Priority {
            asked.push((p, g.step(), g.active_player() == p));
        }
        s.choose_with(p, |_, d| rng.below(d.options.len())).unwrap();
    }
    asked
}

fn prefs(json: Value) -> Prefs {
    serde_json::from_value(json).unwrap()
}

#[test]
fn settings_answer_for_a_player() {
    let all = || prefs(json!({}));
    let useful = || prefs(json!({"stops": "useful", "auto_pay": true}));
    // Without settings nothing is answered.
    let mut s = start(3);
    assert_eq!(s.automatic(P0, &all()), None);
    let asked = play_with(&mut s, &[all(), all()], 2_000);
    assert!(asked.iter().any(|(_, step, _)| *step == Step::Upkeep));
    // With them, only where something can be done.
    let mut s = start(3);
    let asked = play_with(&mut s, &[all(), useful()], 20_000);
    let of = |seat: PlayerId| asked.iter().filter(move |(p, ..)| *p == seat).collect::<Vec<_>>();
    assert!(of(P0).len() > 2 * of(P1).len() && !of(P1).is_empty());
    for (_, step, mine) in asked.iter().filter(|(p, ..)| *p == P1) {
        // Draw steps and the like only when somebody did something there.
        assert!(!*mine || *step != Step::End, "{step:?}");
    }
    // Everything is asked with full control.
    let s = start(3);
    let p = s.waiting_for().unwrap();
    let full = prefs(json!({"stops": "useful", "full_control": true}));
    assert_eq!(s.automatic(p, &full), None);
}

/// With nothing but lands, a turn is over by itself after the land. With
/// `end_turn` it waits for the player, unless they are skipping.
#[test]
fn a_turn_that_waits_for_its_player() {
    let quick = prefs(json!({"stops": "useful"}));
    let keeps = prefs(json!({"stops": "useful", "end_turn": true}));
    let lands = || vec![seat("Ann", "60 Forest"), seat("Bob", "60 Forest")];
    let mut s = Session::start(rules_cards::starter_db(), &DeckRules::sixty_card(), lands(), 8).unwrap();
    let asked = play_with(&mut s, &[keeps.clone(), quick], 400);
    let ends = |seat: PlayerId| {
        asked
            .iter()
            .filter(|a| **a == (seat, Step::PostcombatMain, true))
            .count()
    };
    assert!(ends(P0) >= 8 && ends(P0) > 2 * ends(PlayerId(1)), "{asked:?}");
    assert!(asked.iter().all(|(_, _, own)| *own), "{asked:?}");

    while (s.game().active_player(), s.game().step()) != (P0, Step::PostcombatMain) {
        let p = s.waiting_for().unwrap();
        let pass = s
            .game()
            .decision()
            .unwrap()
            .options
            .iter()
            .position(|o| *o == Choice::Pass);
        s.choose(p, pass.unwrap_or(0)).unwrap();
    }
    let skip = Some(Skip {
        turn: s.game().turn(),
        step: None,
        whatever_happens: false,
    });
    assert_eq!(s.automatic(P0, &keeps), None);
    assert!(s.automatic(P0, &Prefs { skip, ..keeps }).is_some());
}

/// The steps of one turn of Ann in which each player is asked on an empty
/// stack, who can use an instant at any time. They cast nothing.
fn asked_in_a_fight(prefs: &Prefs, attacks: bool) -> [Vec<Step>; 2] {
    let side = |creature: &str| SeatSetup {
        hand: vec!["Ember Bolt".into()],
        battlefield: vec!["Mountain".into(), creature.into()],
        library: vec!["Mountain".into(); 5],
        ..SeatSetup::default()
    };
    let seats = [side("Forge Duelist"), side("Timber Bear")];
    let mut g = Game::from_position(rules_cards::starter_db(), GameConfig::default(), &seats, 1).unwrap();
    let mut asked = [vec![], vec![]];
    while g.turn() == 1 && g.step() != Step::Cleanup {
        let d = g.decision().unwrap().clone();
        let option = automatic(&g, d.player, prefs, false).unwrap_or_else(|| {
            let wanted = match d.kind {
                DecisionKind::Priority => {
                    assert!(d.options.iter().any(|c| matches!(c, Choice::Cast(_))));
                    asked[d.player.0 as usize].push(g.step());
                    |c: &Choice| *c == Choice::Pass
                }
                DecisionKind::DeclareAttackers if attacks => |c: &Choice| matches!(c, Choice::Attack { .. }),
                _ => |c: &Choice| *c == Choice::Done,
            };
            d.options.iter().position(wanted).unwrap_or(0)
        });
        g.choose(option).unwrap();
    }
    asked
}

/// Every chance to act in a fight is a stop, also right after attackers were
/// declared, for whoever attacks and for the others.
#[test]
fn every_priority_in_combat_is_a_stop() {
    use Step::*;
    let useful = prefs(json!({"stops": "useful", "auto_pay": true}));
    let fight = [
        BeginCombat,
        DeclareAttackers,
        DeclareBlockers,
        FirstStrikeDamage,
        CombatDamage,
        EndCombat,
    ];
    let [ann, ben] = asked_in_a_fight(&useful, true);
    assert_eq!(ann, [&[PrecombatMain], &fight[..], &[PostcombatMain]].concat());
    assert_eq!(ben, [&fight[..], &[End]].concat());
    // Without an attack, nothing comes after the beginning of combat.
    let [ann, ben] = asked_in_a_fight(&useful, false);
    assert_eq!(ann, [PrecombatMain, BeginCombat, PostcombatMain]);
    assert_eq!(ben, [BeginCombat, End]);
}

#[test]
fn skipping_to_a_step() {
    let mut s = start(4);
    while s.game().decision().unwrap().kind != DecisionKind::Priority {
        let p = s.waiting_for().unwrap();
        s.choose(p, 0).unwrap();
    }
    let me = s.waiting_for().unwrap();
    let turn = s.game().turn();
    let mut mine = prefs(json!({"skip": {"turn": turn, "step": "end"}}));
    let other = prefs(json!({"stops": "useful"}));
    while let Some(option) = s.automatic(
        s.waiting_for().unwrap(),
        if s.waiting_for() == Some(me) { &mine } else { &other },
    ) {
        let p = s.waiting_for().unwrap();
        s.choose(p, option).unwrap();
    }
    assert_eq!(
        (s.waiting_for(), s.game().turn(), s.game().step()),
        (Some(me), turn, Step::End)
    );
    // They have arrived, so that is over with whatever they do.
    mine.chose(s.game(), 0);
    assert_eq!(mine.skip, None);
}

/// Rule 730.1: a game within the game has turns and steps of its own, and
/// these say when somebody is asked there.
#[test]
fn settings_in_a_game_within_the_game() {
    let card = r#"{"name": "Inner Game", "cost": "{W}", "types": ["sorcery"], "spell": {"effects": ["play_subgame"]}}"#;
    let cards = rules_cards::CardPack::new(card);
    let db = rules_cards::build_db(&[&rules_cards::StarterSet, &cards]).unwrap();
    let deck = "24 Plains\n20 Inner Game\n16 Dawn Recruit";
    let seats = vec![seat("Ann", deck), seat("Ben", deck)];
    let mut s = Session::start(std::sync::Arc::new(db), &DeckRules::open(), seats, 7).unwrap();
    let mut useful = prefs(json!({"stops": "useful", "auto_pay": true}));
    let mut main_phases = [0, 0];
    while main_phases.iter().any(|n| *n < 3) {
        let p = s.waiting_for().expect("the game goes on");
        if let Some(option) = s.automatic(p, &useful) {
            s.choose(p, option).unwrap();
            continue;
        }
        let view = s.game().view(p);
        let d = s.game().decision().unwrap().clone();
        if view.within > 0 && d.kind == DecisionKind::Priority && view.stack.is_empty() {
            let mine = view.active == p;
            let main = matches!(view.step, Step::PrecombatMain | Step::PostcombatMain);
            let fight = view.step == Step::BeginCombat || view.attacked;
            assert!(mine == main || fight, "{p} is asked in {:?}", view.step);
            main_phases[p.0 as usize] += usize::from(main);
            // On the way to the end of this turn nobody asks.
            useful.skip = Some(Skip {
                turn: view.turn,
                step: Some(Step::End),
                whatever_happens: false,
            });
            assert!(s.automatic(p, &useful).is_some());
            useful.chose(s.game(), 0);
            assert_eq!(useful.skip.is_none(), d.options[0] != Choice::Pass);
            useful.skip = None;
        }
        let acts = |o: &Choice| matches!(o, Choice::PlayLand(_) | Choice::Cast(_));
        // That card only once, or there are more and more games.
        let acts = |o: &&Choice| acts(o) && (view.within == 0 || matches!(o, Choice::PlayLand(_)));
        let option = d.options.iter().position(|o| acts(&o)).unwrap_or(0);
        s.choose(p, option).unwrap();
    }
}

#[test]
fn automatic_over_json() {
    let mut s = start(3);
    let p = s.waiting_for().unwrap();
    let revision = s.revision();
    let a = ask(&mut s, p, json!({"type": "automatic", "prefs": {"stops": "useful"}}));
    assert_eq!(a, json!({"type": "automatic", "revision": revision, "option": null}));
    let wrong = ask(&mut s, p, json!({"type": "automatic", "prefs": {"stop": "useful"}}));
    assert_eq!(wrong["code"], "bad_request");
    assert_eq!(s.revision(), revision);
}

/// Seat 255 belongs to nobody and sees what everybody sees.
#[test]
fn somebody_who_watches() {
    let mut s = start(5);
    let mut rng = Rng::new(2);
    for _ in 0..400 {
        if s.result().is_some() {
            break;
        }
        step(&mut s, &mut rng);
        let u = ask(&mut s, SPECTATOR, json!({"type": "look"}));
        assert_eq!(u["type"], "update", "{u}");
        assert!(u["decision"].is_null() && u["view"]["hand"].as_array().unwrap().is_empty());
        // What they see, each of the players sees as well.
        for c in u["view"]["looking_at"].as_array().unwrap() {
            for p in [P0, P1] {
                let theirs = serde_json::to_value(s.game().view(p)).unwrap();
                let there = |from: &str| theirs[from].as_array().unwrap().iter().any(|x| x["id"] == c["id"]);
                assert!(there("looking_at") || there("hand"));
            }
        }
    }
    let revision = s.revision();
    let no = ask(
        &mut s,
        SPECTATOR,
        json!({"type": "choose", "revision": revision, "option": 0}),
    );
    assert_eq!(no["code"], "unknown_seat");
}

/// "Always yes" and "always no" to a trigger.
#[test]
fn what_they_always_say_to_a_trigger() {
    for yes in [true, false] {
        let lands = vec!["Mountain".to_string(); 3];
        let me = SeatSetup {
            hand: vec!["Scrapyard Gremlin".into()],
            battlefield: lands,
            library: vec!["Mountain".into(); 5],
            ..SeatSetup::default()
        };
        let you = SeatSetup {
            battlefield: vec!["Iron Blade".into()],
            library: vec!["Mountain".into(); 5],
            ..SeatSetup::default()
        };
        let db = rules_cards::starter_db();
        let mut g = Game::from_position(db, GameConfig::default(), &[me, you], 1).unwrap();
        let mine = prefs(json!({"auto_pay": true, "stops": "possible",
            "triggers": [{"card": "Somebody Else", "yes": !yes}, {"card": "Scrapyard Gremlin", "yes": yes}]}));
        let mut asked = vec![];
        for _ in 0..30 {
            let d = g.decision().unwrap().clone();
            let option = automatic(&g, d.player, &mine, false).unwrap_or_else(|| {
                asked.push(g.question(&d));
                let casts = |c: &Choice| matches!(c, Choice::Cast(_));
                d.options.iter().position(casts).unwrap_or(0)
            });
            g.choose(option).unwrap();
            if g.step() != Step::PrecombatMain && asked.len() > 1 {
                break;
            }
        }
        assert!(asked.iter().all(|q| !q.starts_with("Use")), "{asked:?}");
        let blades = g
            .view(P0)
            .battlefield
            .iter()
            .filter(|c| c.now.name == "Iron Blade")
            .count();
        assert_eq!(blades == 0, yes, "{asked:?}");
    }
}
