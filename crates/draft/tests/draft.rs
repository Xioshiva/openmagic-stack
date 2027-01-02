//! Drafts from the first pack to the finished decks, with the starter cards.

use rules_core::{CardDb, PlayerId};
use rules_draft::*;
use rules_formats::{Deck, DeckRules, Format};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

fn db() -> Arc<CardDb> {
    rules_cards::starter_db()
}

/// Cards that can be in a deck, without basic lands.
fn names(db: &CardDb) -> Vec<String> {
    let basics = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    let all = db.names().filter(|(id, _)| !db.is_token(*id));
    all.map(|(_, n)| n.to_string())
        .filter(|n| !basics.contains(&n.as_str()))
        .collect()
}

fn set(sheets: Value, pack: Value) -> CardSet {
    serde_json::from_value(json!({"code": "test", "name": "Test", "sheets": sheets, "pack": pack})).unwrap()
}

/// 45 cards for each seat, out of all starter cards.
fn usual(db: &CardDb, seats: usize, seed: u64) -> Vec<Vec<Pack>> {
    let set = set(json!({"any": names(db)}), json!([{"cards": 15, "from": {"any": 1}}]));
    set.check(db).unwrap();
    open_packs(&[&set, &set, &set], seats, seed).unwrap()
}

fn people(n: usize) -> Vec<DraftSeat> {
    (0..n).map(|i| DraftSeat::person(&format!("Player {i}"))).collect()
}

fn ask(draft: &mut Draft, seat: u8, request: Value) -> Value {
    serde_json::from_str(&draft.handle_json(PlayerId(seat), &request.to_string())).unwrap()
}

fn look(draft: &mut Draft, seat: u8) -> Value {
    let update = ask(draft, seat, json!({"type": "look"}));
    assert_eq!(update["type"], "draft", "{update}");
    update
}

fn refused(draft: &mut Draft, seat: u8, request: Value) -> String {
    let before = draft.record().clone();
    let answer = ask(draft, seat, request.clone());
    assert_eq!(answer["type"], "error", "{request} got {answer}");
    assert_eq!(*draft.record(), before, "nothing has changed");
    answer["code"].as_str().unwrap().into()
}

/// Packs where the first card says who opened it in which round.
fn marked(db: &CardDb, seats: usize, size: usize) -> Vec<Vec<Pack>> {
    let mut names = names(db).into_iter().map(|name| DraftCard {
        name,
        sheet: "any".into(),
    });
    let mut pack = || names.by_ref().take(size).collect::<Pack>();
    (0..3).map(|_| (0..seats).map(|_| pack()).collect()).collect()
}

#[test]
fn packs_go_left_then_right_then_left() {
    let db = db();
    let packs = marked(&db, 4, 5);
    let mut draft = Draft::new(db, people(4), packs.clone()).unwrap();
    for (round, step) in [(0, 1), (1, 3), (2, 1)] {
        for pick in 0..5 {
            for seat in 0..4 {
                // The pack that started `pick` seats away, without what was taken from it.
                let from = (seat + 4 * 5 - step * pick) % 4;
                let update = look(&mut draft, seat as u8);
                assert_eq!(update["round"], round + 1);
                assert_eq!(update["pick"], pick + 1);
                assert_eq!(update["passes_to"], (seat + step) % 4);
                assert_eq!(update["pack"], json!(packs[round][from][pick..]));
            }
            (0..4).for_each(|seat| draft.pick(PlayerId(seat), 0).unwrap());
        }
    }
    let end = look(&mut draft, 0);
    assert_eq!(
        (&end["stage"], &end["pack"], &end["pick"], &end["passes_to"]),
        (&json!("building"), &Value::Null, &Value::Null, &Value::Null)
    );
    assert_eq!(end["pool"].as_array().unwrap().len(), 15);
}

#[test]
fn nobody_waits_for_others_as_long_as_there_is_a_pack() {
    let db = db();
    let packs = marked(&db, 3, 4);
    let mut draft = Draft::new(db, people(3), packs).unwrap();
    draft.pick(PlayerId(0), 0).unwrap();
    // The next pack has to come from seat 2, which still thinks.
    let waiting = look(&mut draft, 0);
    assert_eq!((&waiting["pack"], &waiting["pick"]), (&Value::Null, &json!(2)));
    assert_eq!(
        refused(&mut draft, 0, json!({"type": "pick", "revision": 1, "card": 0})),
        "not_your_decision"
    );
    // Two packs wait in front of seat 1, and it only sees the first one.
    let busy = look(&mut draft, 1);
    assert_eq!(busy["seats"][1]["packs"], 2);
    assert_eq!(busy["pack"].as_array().unwrap().len(), 4);
    draft.pick(PlayerId(1), 3).unwrap();
    draft.pick(PlayerId(1), 0).unwrap();
    assert_eq!(look(&mut draft, 1)["seats"][1]["cards"], 2);
    assert_eq!(look(&mut draft, 2)["seats"][2]["packs"], 3);
}

#[test]
fn the_next_round_begins_when_everybody_has_their_cards() {
    let db = db();
    let packs = marked(&db, 2, 2);
    let mut draft = Draft::new(db, people(2), packs).unwrap();
    for seat in [0, 1, 1] {
        draft.pick(PlayerId(seat), 0).unwrap();
    }
    let waiting = look(&mut draft, 1);
    assert_eq!(
        (&waiting["round"], &waiting["pick"], &waiting["pack"]),
        (&json!(1), &Value::Null, &Value::Null)
    );
    draft.pick(PlayerId(0), 0).unwrap();
    let next = look(&mut draft, 1);
    assert_eq!((&next["round"], &next["pick"]), (&json!(2), &json!(1)));
}

#[test]
fn a_seat_only_learns_what_it_may_know() {
    let db = db();
    let packs = marked(&db, 4, 9);
    let mut draft = Draft::new(db, people(4), packs).unwrap();
    // What each seat had in front of it so far.
    let mut seen = vec![Vec::<String>::new(); 4];
    for turn in 0..3 * 9 {
        for (seat, seen) in seen.iter_mut().enumerate() {
            let update = look(&mut draft, seat as u8);
            let pack = update["pack"].as_array().unwrap();
            seen.extend(pack.iter().map(|c| c["name"].as_str().unwrap().to_string()));
            let text = update.to_string();
            for name in draft.record().packs.iter().flatten().flatten().map(|c| &c.name) {
                let said = text.contains(&format!("\"{name}\""));
                assert!(!said || seen.contains(name), "seat {seat} learns about {name}");
            }
        }
        (0..4).for_each(|seat| draft.pick(PlayerId(seat), turn % (9 - turn % 9)).unwrap());
    }
}

#[test]
fn what_is_not_possible_changes_nothing() {
    let db = db();
    let mut draft = Draft::new(db.clone(), people(2), usual(&db, 2, 5)).unwrap();
    assert_eq!(refused(&mut draft, 2, json!({"type": "look"})), "unknown_seat");
    assert_eq!(refused(&mut draft, 0, json!({"type": "peek"})), "bad_request");
    assert_eq!(
        refused(&mut draft, 0, json!({"type": "ask_bot", "bot": "nobody"})),
        "bad_request"
    );
    assert_eq!(
        refused(&mut draft, 0, json!({"type": "pick", "revision": 1, "card": 0})),
        "stale"
    );
    assert_eq!(
        refused(&mut draft, 0, json!({"type": "pick", "revision": 0, "card": 15})),
        "illegal"
    );
    assert_eq!(
        refused(&mut draft, 0, json!({"type": "deck", "main": [["Forest", 40]]})),
        "illegal"
    );

    let fails = |seats, packs: &[Vec<Pack>]| Draft::new(db.clone(), seats, packs.to_vec()).err().unwrap();
    let packs = usual(&db, 2, 5);
    assert!(fails(people(1), &packs).contains("2 to 8"));
    assert!(fails(people(3), &packs).contains("a pack for each seat"));
    assert!(fails(people(2), &[]).contains("rounds"));
    assert!(draft.ask_bot(PlayerId(2), "rules").unwrap_err().contains("there is no"));
    assert!(fails(vec![DraftSeat::bot("A", "nobody"), DraftSeat::person("B")], &packs).contains("nobody"));
    let mut unknown = packs.clone();
    unknown[1][1][3].name = "No Such Card".into();
    assert!(fails(people(2), &unknown).contains("No Such Card"));
}

#[test]
fn a_deck_out_of_what_was_drafted() {
    let db = db();
    let seats = vec![DraftSeat::person("Ann"), DraftSeat::bot("Bot", "rules")];
    let mut draft = Draft::new(db.clone(), seats, usual(&db, 2, 9)).unwrap();
    while let Some(pack) = look(&mut draft, 0)["pack"].as_array() {
        let (revision, card) = (look(&mut draft, 0)["revision"].clone(), pack.len() - 1);
        ask(
            &mut draft,
            0,
            json!({"type": "pick", "revision": revision, "card": card}),
        );
    }
    let update = look(&mut draft, 0);
    assert_eq!(update["stage"], "building");
    assert_eq!(
        (&update["seats"][0]["ready"], &update["seats"][1]["ready"]),
        (&json!(false), &json!(true))
    );
    let mut pool: BTreeMap<&str, u32> = BTreeMap::new();
    for card in update["pool"].as_array().unwrap() {
        *pool.entry(card["name"].as_str().unwrap()).or_default() += 1;
    }
    assert_eq!(pool.values().sum::<u32>(), 45);

    // All of one card and one more, which is one too many.
    let (name, n) = pool.iter().next().unwrap();
    let deck = |cards: u32, lands: u32| json!({"type": "deck", "main": [[name, cards], ["Forest", lands]]});
    assert_eq!(refused(&mut draft, 0, deck(n + 1, 40)), "illegal");
    assert_eq!(refused(&mut draft, 0, deck(*n, 39 - n)), "illegal");
    assert_eq!(refused(&mut draft, 0, deck(*n, u32::MAX)), "illegal");
    assert_eq!(
        refused(
            &mut draft,
            0,
            json!({"type": "deck", "main": [[name, n], [name, 1], ["Forest", 40]]})
        ),
        "illegal"
    );
    let done = ask(&mut draft, 0, deck(*n, 40 - n));
    assert_eq!(done["stage"], "done");
    assert!(draft.is_over());

    // The rest is the sideboard, and the decks are fine for a game.
    let mine = draft.deck(PlayerId(0)).unwrap();
    assert_eq!(done["deck"], json!(mine));
    assert_eq!(Deck::count(&mine.main), 40);
    assert_eq!(Deck::count(&mine.sideboard), 45 - *n as u64);
    for seat in [0, 1] {
        assert_eq!(
            DeckRules::limited().check(&draft.deck(PlayerId(seat)).unwrap(), &db),
            []
        );
    }
    // There is still time for another one.
    let advice = ask(&mut draft, 0, json!({"type": "ask_bot"}));
    assert_eq!(advice["card"], Value::Null);
    let main = advice["deck"]["main"].clone();
    let changed = ask(&mut draft, 0, json!({"type": "deck", "main": main}));
    assert_eq!(changed["deck"], advice["deck"]);
}

#[test]
fn a_saved_draft_goes_on_where_it_was() {
    let db = db();
    let seats = || {
        vec![
            DraftSeat::person("Ann"),
            DraftSeat::bot("B", "rules"),
            DraftSeat::bot("C", "random"),
        ]
    };
    let mut draft = Draft::new(db.clone(), seats(), usual(&db, 3, 3)).unwrap();
    let mut picks = 0;
    while !draft.is_over() {
        let text = serde_json::to_string(draft.record()).unwrap();
        let mut again = Draft::from_record(db.clone(), serde_json::from_str(&text).unwrap()).unwrap();
        assert_eq!(again.record(), draft.record());
        (0..3).for_each(|seat| assert_eq!(look(&mut again, seat), look(&mut draft, seat)));
        match draft.ask_bot(PlayerId(0), "rules").unwrap() {
            Advice::Pick(card) => draft.pick(PlayerId(0), card).unwrap(),
            Advice::Deck(deck) => draft.set_deck(PlayerId(0), deck.main).unwrap(),
            Advice::Wait => panic!("bots don't let anybody wait"),
        }
        picks += 1;
    }
    assert_eq!(picks, 46);
    let mut old = draft.record().clone();
    old.version = 0;
    assert!(Draft::from_record(db.clone(), old).err().unwrap().contains("version"));
    let mut wrong = draft.record().clone();
    wrong.actions.swap(0, 1);
    wrong.actions.remove(0);
    assert!(Draft::from_record(db, wrong).is_err());
}

#[test]
fn packs_are_what_the_set_says() {
    let db = db();
    let all = names(&db);
    let set = set(
        json!({"common": all[..30], "rare": all[30..40], "mythic": all[40..44]}),
        json!([{"cards": 9, "from": {"common": 1}}, {"from": {"rare": 6, "mythic": 1}}]),
    );
    assert_eq!(set.pack_size(), 10);
    let rounds = vec![&set; 12];
    let packs = open_packs(&rounds, 8, 1).unwrap();
    assert_eq!(packs, open_packs(&rounds, 8, 1).unwrap(), "the same seed");
    assert_ne!(packs, open_packs(&rounds, 8, 2).unwrap());
    let mut mythics = 0;
    for pack in packs.iter().flatten() {
        let count = |sheet: &str| pack.iter().filter(|c| c.sheet == sheet).count();
        assert_eq!((count("common"), count("rare") + count("mythic")), (9, 1));
        mythics += count("mythic");
        assert!(
            (0..10).all(|i| !pack[..i].iter().any(|c| c.name == pack[i].name)),
            "no card twice"
        );
        assert!(pack.iter().all(|c| set.sheets[&c.sheet].contains(&c.name)));
    }
    assert!((6..=24).contains(&mythics), "{mythics} of 96, about 14 are expected");
}

#[test]
fn a_cube_has_one_of_each_card() {
    let db = db();
    let all = names(&db);
    let mut cube = set(json!({"cube": all[..180]}), json!([{"cards": 15, "from": {"cube": 1}}]));
    cube.single = true;
    let packs = open_packs(&[&cube; 3], 4, 1).unwrap();
    let mut cards: Vec<&str> = packs.iter().flatten().flatten().map(|c| c.name.as_str()).collect();
    cards.sort();
    cards.dedup();
    assert_eq!(cards.len(), 180);
    assert!(open_packs(&[&cube; 3], 5, 1).unwrap_err().contains("too few"));
}

#[test]
fn sets_that_make_no_sense_are_refused() {
    let db = db();
    let fails = |sheets, pack| set(sheets, pack).check(&db).unwrap_err();
    assert!(fails(json!({"a": ["Ember Bolt"]}), json!([])).contains("1 to 100"));
    assert!(fails(
        json!({"a": ["Ember Bolt"]}),
        json!([{"cards": 4_000_000_000u32, "from": {"a": 1}}, {"cards": 4_000_000_000u32, "from": {"a": 1}}])
    )
    .contains("1 to 100"));
    assert!(fails(json!({"a": ["Ember Bolt"]}), json!([{"from": {"b": 1}}])).contains("\"b\""));
    assert!(fails(json!({"a": []}), json!([{"from": {"a": 1}}])).contains("no cards"));
    assert!(fails(json!({"a": ["No Such Card"]}), json!([{"from": {"a": 1}}])).contains("No Such Card"));

    let (one, two) = (["Ember Bolt"], ["Timber Bear"]);
    let of = |cards| set(json!({"a": cards}), json!([{"from": {"a": 1}}]));
    let opens = |rounds: &[&CardSet]| Draft::open(db.clone(), people(2), rounds, 1).err();
    assert_eq!(opens(&[&of(one), &of(one)]), None);
    assert!(opens(&[&of(one), &of(two)]).unwrap().contains("the code \"test\""));
    assert!(opens(&vec![&of(one); 1_000_000]).unwrap().contains("rounds"));
}

#[test]
fn bots_go_by_the_ratings_of_a_set() {
    let db = db();
    let mut set = set(json!({"any": names(&db)}), json!([{"cards": 15, "from": {"any": 1}}]));
    let seats = || vec![DraftSeat::bot("Bot", "rules"), DraftSeat::person("Ann")];
    for name in names(&db) {
        // Nothing is as good as this card, so a bot takes it out of the first pack.
        set.ratings = [(name.clone(), 50.0)].into();
        set.check(&db).unwrap();
        let mut draft = Draft::open(db.clone(), seats(), &[&set], 3).unwrap();
        let first = &draft.record().packs[0][0];
        let is_land = db.card(db.find(&name).unwrap()).is(rules_core::CardType::Land);
        if !is_land && first.iter().any(|c| c.name == name) {
            assert_eq!(draft.view(PlayerId(0)).pool[0].name, name);
        }
        assert_eq!(draft.record().ratings, set.ratings, "a saved draft goes on with them");
        assert!(!look(&mut draft, 1).to_string().contains("ratings"), "nobody is told");
    }
    set.ratings = [("No Such Card".into(), 1.0)].into();
    assert!(set.check(&db).is_err());
}

/// Somebody who asks a bot is a person, and other cards can be good for people than for bots.
#[test]
fn advice_goes_by_what_is_good_for_people() {
    let db = db();
    let all = names(&db);
    let is_land = |name: &String| db.card(db.find(name).unwrap()).is(rules_core::CardType::Land);
    let [bots, people] = [0, 1].map(|n| all.iter().filter(|name| !is_land(name)).nth(n).unwrap().clone());
    let mut set = set(json!({"any": all[..30]}), json!([{"cards": 30, "from": {"any": 1}}]));
    set.ratings = [(bots.clone(), 50.0), (people.clone(), 1.0)].into();
    let seats = || vec![DraftSeat::bot("Bot", "rules"), DraftSeat::person("Ann")];
    let advice = |draft: &Draft| {
        let Advice::Pick(card) = draft.ask_bot(PlayerId(1), "rules").unwrap() else {
            panic!()
        };
        draft.view(PlayerId(1)).pack.unwrap()[card].name.clone()
    };
    let draft = Draft::open(db.clone(), seats(), &[&set], 3).unwrap();
    assert_eq!(advice(&draft), bots, "nobody says what is good for people");
    let old = serde_json::to_value(draft.record()).unwrap();
    assert!(old.get("people").is_none());

    set.people = [(people.clone(), 50.0), (bots.clone(), 1.0)].into();
    let draft = Draft::open(db.clone(), seats(), &[&set], 3).unwrap();
    assert_eq!(draft.view(PlayerId(0)).pool[0].name, bots);
    assert_eq!(advice(&draft), people);
    let again = Draft::from_record(db.clone(), draft.record().clone()).unwrap();
    assert_eq!(advice(&again), people, "a saved draft goes on with them");

    set.people = [("No Such Card".into(), 1.0)].into();
    assert!(set.check(&db).is_err());
}

/// What a bot takes out of this pack, with these cards already.
fn taken(ratings: &[(&str, f32)], pool: &[&str], pack: &[&str]) -> String {
    let card = |name: &&str| DraftCard {
        name: name.to_string(),
        sheet: "any".into(),
    };
    let ratings = ratings.iter().map(|(name, r)| (name.to_string(), *r)).collect();
    let judge = Arc::new(Judge::new(db(), []).knowing(&ratings));
    let [pool, pack] = [pool, pack].map(|cards| cards.iter().map(card).collect::<Vec<_>>());
    let pick = drafter("rules", &judge, 1).unwrap().pick(&pool, &pack);
    pack[pick].name.clone()
}

#[test]
fn bots_take_a_basic_land_last() {
    // Nothing is worse than this card, and everybody has as many lands as they like.
    let bad = [("Timber Bear", -20.0)];
    assert_eq!(taken(&bad, &[], &["Forest", "Timber Bear", "Plains"]), "Timber Bear");
    assert_eq!(
        taken(&bad, &["Ember Bolt"], &["Timber Bear", "Mountain"]),
        "Timber Bear"
    );
}

/// A card for every deck makes more decks better, but only one of them will be played.
#[test]
fn a_good_card_goes_before_one_that_fits_everywhere() {
    let ratings = [("Timber Bear", 6.0), ("Brass Sentinel", 2.0)];
    for pool in [&[][..], &["Timber Bear", "Timber Bear"]] {
        assert_eq!(taken(&ratings, pool, &["Brass Sentinel", "Timber Bear"]), "Timber Bear");
    }
}

#[test]
fn poor_cards_are_better_than_a_deck_of_lands() {
    let db = db();
    let mut set = set(json!({"any": names(&db)}), json!([{"cards": 15, "from": {"any": 1}}]));
    set.ratings = names(&db).into_iter().map(|name| (name, -5.0)).collect();
    let seats = (0..4).map(|n| DraftSeat::bot(&format!("Bot {n}"), "rules")).collect();
    let draft = Draft::open(db.clone(), seats, &[&set; 5], 3).unwrap();
    for seat in (0..4).map(PlayerId) {
        let deck = draft.deck(seat).unwrap();
        let is_land = |name: &str| db.card(db.find(name).unwrap()).is(rules_core::CardType::Land);
        let lands: u32 = deck.main.iter().filter(|(name, _)| is_land(name)).map(|(_, n)| n).sum();
        assert_eq!(lands, 18, "{deck}");
    }
}
