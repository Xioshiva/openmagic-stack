//! How a fight would end, as a message and over whole games.

use rules_cards::starter_db;
use rules_core::*;
use rules_formats::DeckRules;
use rules_session::*;
use serde_json::{json, Value};
use std::sync::Arc;

const RED: &str = "16 Mountain\n8 Forest\n4 Ember Bolt\n4 Rushing Raider\n4 Forge Duelist\n4 Wildfire Burst\n\
    4 Grove Mystic\n4 Timber Bear\n4 Trampling Boar\n4 Sudden Growth\n4 Iron Blade";
const BLUE: &str = "10 Island\n8 Swamp\n8 Plains\n4 Mist Drake\n4 Deny\n4 Deep Study\n4 Night Stalker\n\
    4 Venomous Asp\n4 Grave Chorus\n4 Dawn Recruit\n4 Banner Captain\n2 Radiant Judgment";

fn start(seed: u64) -> Match {
    let seat = |name: &str, deck: &str| Seat {
        name: name.into(),
        deck: deck.parse().unwrap(),
        bot: None,
    };
    let seats = vec![seat("Ann", RED), seat("Ben", BLUE)];
    Match::start(starter_db(), Arc::new(DeckRules::sixty_card()), seats, seed, 3, None).unwrap()
}

fn ask(m: &mut Match, p: PlayerId, request: Value) -> Value {
    serde_json::from_str(&m.handle_json(p, &request.to_string())).unwrap()
}

/// Random choices until the game asks this, or is over.
fn play_until(m: &mut Match, rng: &mut Rng, stop: impl Fn(&Decision) -> bool) -> Option<PlayerId> {
    loop {
        let d = m.session().game().decision()?;
        let p = d.player;
        if stop(d) {
            return Some(p);
        }
        m.choose_with(p, |_, d| rng.below(d.options.len())).unwrap();
    }
}

#[test]
fn a_plan_over_json() {
    let mut m = start(4);
    let mut rng = Rng::new(3);
    let none = ask(&mut m, PlayerId(0), json!({"type": "foresee_fight", "revision": 0}));
    assert_eq!(none["code"], "illegal", "nobody fights yet: {none}");
    let attacks = |d: &Decision| d.kind == DecisionKind::DeclareAttackers;
    let me = play_until(&mut m, &mut rng, attacks).unwrap();
    let revision = m.revision();
    let game = m.session().game();
    let attack = |c: &Choice| match *c {
        Choice::Attack { attacker, defender } => Some((attacker, defender)),
        _ => None,
    };
    let (attacker, defender) = game.decision().unwrap().options.iter().find_map(attack).unwrap();
    let power = game.characteristics(attacker).unwrap().power.unwrap_or(0);
    let other = PlayerId(1 - me.0);
    let life = game.players()[other.0 as usize].life - power;
    let plan = json!([{"creature": attacker, "against": defender}]);
    let request = json!({"type": "foresee_fight", "revision": revision, "plan": plan});
    let seen = ask(&mut m, me, request.clone());
    assert_eq!(
        seen,
        json!({
            "type": "fight_foreseen", "revision": revision, "gone": [], "may_go": [], "at_risk": seen["at_risk"],
            "players": [{"player": other, "damage": power, "life": life, "poison": 0, "lost": false}], "unsure": false,
        })
    );
    // Nobody else has a plan, but they can ask for the fight as it stands.
    assert_eq!(ask(&mut m, other, request)["code"], "not_your_decision");
    let now = ask(&mut m, other, json!({"type": "foresee_fight", "revision": revision}));
    assert_eq!((&now["players"], &now["unsure"]), (&json!([]), &json!(false)));
    let wrong = json!([{"creature": attacker, "against": {"object": attacker}}]);
    let wrong = ask(
        &mut m,
        me,
        json!({"type": "foresee_fight", "revision": revision, "plan": wrong}),
    );
    assert_eq!(wrong["code"], "illegal");
    let late = ask(&mut m, me, json!({"type": "foresee_fight", "revision": revision + 1}));
    assert_eq!(late["code"], "stale");
    assert_eq!(m.revision(), revision);
}

/// After blocks, everybody is told what then happens if everybody passes.
#[test]
fn it_comes_as_foreseen() {
    let (mut fights, mut deaths) = (0, 0);
    for seed in 0..12 {
        let mut m = start(seed);
        let mut rng = Rng::new(seed);
        let blocked = |d: &Decision| d.kind == DecisionKind::Priority;
        while play_until(&mut m, &mut rng, blocked).is_some() {
            let g = m.session().game();
            if g.step() == Step::DeclareBlockers && g.combat().is_some() && g.stack().is_empty() {
                let told = [0, 1].map(|p| g.foresee_fight(PlayerId(p), &[]).unwrap());
                let mut end = g.clone();
                while end.decision().is_some() && end.step() <= Step::CombatDamage {
                    let d = end.decision().unwrap();
                    if end.step() == Step::CombatDamage && d.kind == DecisionKind::Priority {
                        break;
                    }
                    end.choose(0).unwrap();
                }
                for f in told.iter().filter(|f| !f.unsure && f.may_go.is_empty()) {
                    let gone = |id: &&ObjectId| !end.battlefield().contains(id);
                    let gone: Vec<_> = g.battlefield().iter().filter(gone).copied().collect();
                    assert_eq!(f.gone, gone, "seed {seed}");
                    for p in &f.players {
                        assert_eq!(p.life, end.players()[p.player.0 as usize].life, "seed {seed}");
                    }
                    fights += 1;
                    deaths += gone.len();
                }
            }
            let p = g.decision().unwrap().player;
            m.choose_with(p, |_, d| rng.below(d.options.len())).unwrap();
        }
    }
    assert!(fights > 100 && deaths > 10, "{fights} fights with {deaths} deaths");
}
