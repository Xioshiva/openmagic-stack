//! What will be tapped for a spell, before it is cast.

use rules_core::*;
use rules_formats::DeckRules;
use rules_session::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::Arc;

const RED: &str = "16 Mountain\n8 Forest\n4 Ember Bolt\n4 Rushing Raider\n4 Forge Duelist\n4 Wildfire Burst\n\
    4 Grove Mystic\n4 Timber Bear\n4 Trampling Boar\n4 Sudden Growth\n4 Iron Blade";
const BLUE: &str = "10 Island\n8 Swamp\n8 Plains\n4 Mist Drake\n4 Deny\n4 Deep Study\n4 Night Stalker\n\
    4 Venomous Asp\n4 Grave Chorus\n4 Dawn Recruit\n4 Banner Captain\n2 Radiant Judgment";

fn seats() -> Vec<Seat> {
    let seat = |(name, deck): (&str, &str)| Seat {
        name: name.into(),
        deck: deck.parse().unwrap(),
        bot: None,
    };
    [("Ann", RED), ("Ben", BLUE)].map(seat).into()
}

fn start(seed: u64) -> Session {
    Session::start(rules_cards::starter_db(), &DeckRules::sixty_card(), seats(), seed).unwrap()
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

/// Both play lands and pass until somebody can cast a Timber Bear. Says who and with which
/// option.
fn until_a_bear(s: &mut Session) -> (PlayerId, usize) {
    loop {
        let p = s.waiting_for().unwrap();
        let game = s.game();
        let options = &game.decision().unwrap().options;
        let bear = |c: &Choice| matches!(c, Choice::Cast(_)) && game.describe(c).contains("Timber Bear");
        if let Some(option) = options.iter().position(bear) {
            return (p, option);
        }
        let land = options.iter().position(|c| matches!(c, Choice::PlayLand(_)));
        s.choose(p, land.unwrap_or(0)).unwrap();
    }
}

#[test]
fn an_interface_asks_for_it() {
    let mut s = start(4);
    let (p, option) = until_a_bear(&mut s);
    let other = PlayerId(1 - p.0);
    let (revision, record) = (s.revision(), s.record());
    let mut ask =
        |p, request: Value| -> Value { serde_json::from_str(&s.handle_json(p, &request.to_string())).unwrap() };
    let said = ask(p, json!({"type": "payment", "revision": revision, "option": option}));
    assert_eq!(said["type"], "payment");
    assert_eq!(said["revision"], revision);
    assert_eq!(said["payment"]["cost"], "{1}{G}");
    assert_eq!(said["payment"]["objects"].as_array().unwrap().len(), 2);
    assert_eq!(said["payment"]["life"], 0);

    let of = |option| json!({"type": "payment", "revision": revision, "option": option});
    let announced = json!({"type": "payment", "revision": revision});
    for (p, request) in [(p, of(0)), (p, of(999)), (other, of(option)), (p, announced)] {
        let said = ask(p, request.clone());
        assert_eq!(said["type"], "payment", "{request}");
        assert_eq!(said["payment"], Value::Null, "{request}");
    }
    let late = ask(
        p,
        json!({"type": "payment", "revision": revision + 1, "option": option}),
    );
    assert_eq!((&late["type"], &late["code"]), (&json!("error"), &json!("stale")));
    assert_eq!(s.record(), record);
}

#[test]
fn a_match_answers_like_its_game() {
    let sixty: Arc<dyn rules_formats::Format> = Arc::new(DeckRules::sixty_card());
    let mut m = Match::start(rules_cards::starter_db(), sixty, seats(), 4, 3, None).unwrap();
    let mut rng = Rng::new(3);
    let mut paid = 0;
    while paid < 20 {
        let p = m.session().waiting_for().unwrap();
        let options = m.session().game().decision().unwrap().options.len();
        for option in 0..options {
            let request = json!({"type": "payment", "revision": m.revision(), "option": option});
            let said: Value = serde_json::from_str(&m.handle_json(p, &request.to_string())).unwrap();
            let same = m.session().payment(p, Some(option));
            assert_eq!(said["payment"], serde_json::to_value(&same).unwrap());
            paid += same.is_some() as usize;
        }
        m.choose(p, rng.below(options)).unwrap();
    }
}

/// Whatever automatic payment uses in random games is what was said before.
#[test]
fn what_will_be_used_for_the_mana() {
    let used = |events: &[EventLine]| {
        let id = |e: &EventLine, key: &str| e.event[key].as_u64().map(|n| n as u32);
        let of = |e: &EventLine| match e.event["type"].as_str()? {
            "tapped" | "sacrificed" => id(e, "object"),
            _ => None,
        };
        events.iter().filter_map(of).collect::<BTreeSet<u32>>()
    };
    let (mut tried, mut lands) = (0, 0);
    for seed in 0..25 {
        let mut s = start(seed);
        let mut rng = Rng::new(seed);
        while s.result().is_none() && s.revision() < 3000 {
            let p = s.waiting_for().unwrap();
            let d = s.game().decision().unwrap().clone();
            let pay = d.options.iter().position(|c| *c == Choice::AutoPay);
            let cast = d.options.iter().position(|c| matches!(c, Choice::Cast(_)));
            let Some(option) = pay.or(cast.filter(|_| rng.below(3) > 0)) else {
                step(&mut s, &mut rng);
                continue;
            };
            let before = s.record();
            let ask = if pay.is_some() { None } else { Some(option) };
            let said = s.payment(p, ask).unwrap();
            assert_eq!(s.record(), before);
            let seen = s.update(p, 0).seen;
            s.choose(p, option).unwrap();
            // As `payment_ahead` answers.
            while s.can_take_back(p) && s.game().decision().is_some_and(|d| d.kind != DecisionKind::Priority) {
                let again = s.payment(p, None).unwrap();
                assert_eq!(again, said);
                let options = &s.game().decision().unwrap().options;
                let least = |c: &Choice| matches!(c, Choice::No | Choice::Done);
                let next = options.iter().position(least).unwrap_or(0);
                s.choose(p, next).unwrap();
            }
            let all = s.update(p, seen).events;
            let paid = all
                .iter()
                .position(|e| e.event["type"] == "spell_cast" || e.event["type"] == "ability_activated");
            let objects: BTreeSet<u32> = said.objects.iter().map(|o| o.0).collect();
            let really = used(&all[..paid.unwrap_or(all.len())]);
            assert_eq!(objects, really);
            tried += 1;
            lands += objects.len();
        }
    }
    assert!(tried > 100 && lands > 200, "{tried} {lands}");
}
