//! Properties of the engine itself: replays, saves, hidden information and
//! invariants during random play. Rules scenarios live in other files.

use rules_core::*;
use std::sync::Arc;

const CARDS: &str = r#"[
  {"name": "Forest", "types": ["land"], "supertypes": ["basic"], "subtypes": ["Forest"]},
  {"name": "Mountain", "types": ["land"], "supertypes": ["basic"], "subtypes": ["Mountain"]},
  {"name": "Saproling", "token": true, "types": ["creature"], "subtypes": ["Saproling"], "colors": ["G"], "power": 1, "toughness": 1},
  {"name": "Treasure", "token": true, "types": ["artifact"], "subtypes": ["Treasure"], "abilities": [
    {"activated": {"cost": ["tap", "sacrifice_this"], "do": {"effects": [{"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"]}}]}}}]},
  {"name": "Bear", "cost": "{1}{G}", "types": ["creature"], "power": 2, "toughness": 2},
  {"name": "Menacer", "cost": "{1}{R}", "types": ["creature"], "power": 2, "toughness": 1, "keywords": ["menace", "first_strike"]},
  {"name": "Trampler", "cost": "{2}{G}", "types": ["creature"], "power": 4, "toughness": 3, "keywords": ["trample", {"ward": "{1}"}]},
  {"name": "Legend", "cost": "{R}", "types": ["creature"], "supertypes": ["legendary"], "power": 1, "toughness": 1, "keywords": ["double_strike", "prowess"]},
  {"name": "Sower", "cost": "{2}{G}", "types": ["sorcery"], "kicker": "{2}", "spell": {"effects": [
    {"create_token": {"token": "Saproling", "count": 2}},
    {"if": {"is": "kicked", "then": [{"create_token": {"token": "Treasure"}}]}}]}},
  {"name": "Choice", "cost": "{1}{R}", "types": ["instant"], "spell": {"choose": 1, "modes": [
    {"targets": [{"what": {"permanent": {"type": "creature"}}, "max": 2}], "effects": [{"damage": {"amount": 1, "to": {"target": 0}}}]},
    {"effects": [{"draw": {}}, {"discard": {}}]}]}},
  {"name": "Blaze", "cost": "{X}{R}", "types": ["sorcery"], "spell": {"targets": [{"what": "any_target"}], "effects": [{"damage": {"amount": "x", "to": {"target": 0}}}]}},
  {"name": "Aura", "cost": "{G}", "types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"}, "abilities": [
    {"static": {"affects": "host", "gives": [{"add_pt": [1, 1]}, {"add_keyword": "flying"}]}}]},
  {"name": "Walker", "cost": "{2}{R}", "types": ["planeswalker"], "supertypes": ["legendary"], "loyalty": 3, "abilities": [
    {"activated": {"cost": [{"loyalty": 1}], "do": {"effects": [{"scry": 2}]}}},
    {"activated": {"cost": [{"loyalty": -2}], "do": {"targets": [{"what": "any_target"}], "effects": [{"damage": {"amount": 2, "to": {"target": 0}}}]}}}]},
  {"name": "Altar", "cost": "{1}", "types": ["artifact"], "abilities": [
    {"activated": {"cost": [{"mana": "{1}"}, {"sacrifice": {"what": {"type": "creature"}}}], "do": {"effects": [{"gain_life": {"amount": {"power_of": "last"}}}]}}}]},
  {"name": "Fetcher", "cost": "{1}{G}", "types": ["creature"], "power": 1, "toughness": 1, "abilities": [
    {"triggered": {"when": {"enters": "this"}, "do": {"effects": [{"may": {"do": [{"search": {"what": {"supertype": "basic"}, "to": "battlefield", "tapped": true}}]}}]}}},
    {"triggered": {"when": {"dies": "this"}, "do": {"effects": [{"return_to_hand": "this"}]}}}]},
  {"name": "Thief", "cost": "{3}{R}", "types": ["sorcery"], "flashback": "{4}{R}", "spell": {"targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [
    {"modify": {"what": {"target": 0}, "gives": ["gain_control", {"add_keyword": "haste"}]}}, {"untap": {"target": 0}}]}}
]"#;

fn db() -> Arc<CardDb> {
    let mut db = CardDb::new();
    for c in serde_json::from_str::<Vec<CardDef>>(CARDS).unwrap() {
        db.add(c).unwrap();
    }
    Arc::new(db)
}

fn deck() -> Vec<(String, u32)> {
    let mut d: Vec<(String, u32)> = vec![("Forest".into(), 12), ("Mountain".into(), 12)];
    for c in db()
        .iter()
        .map(|(_, c)| c.clone())
        .filter(|c| !c.token && !c.is(CardType::Land))
    {
        d.push((c.name.clone(), 3));
    }
    d
}

fn new_game(players: usize, seed: u64) -> Game {
    Game::new(db(), GameConfig::default(), &vec![deck(); players], seed).unwrap()
}

/// Things that must be true at every decision.
fn check(g: &Game, players: usize) {
    let mut seen = std::collections::BTreeSet::new();
    let mut cards = 0;
    for p in g.players() {
        for (zone, list) in [
            (Zone::Library, &p.library),
            (Zone::Hand, &p.hand),
            (Zone::Graveyard, &p.graveyard),
        ] {
            for id in list {
                assert!(seen.insert(*id));
                let o = g.object(*id).unwrap();
                assert_eq!((o.zone, o.owner), (zone, p.id));
                cards += 1;
            }
        }
    }
    for (zone, list) in [(Zone::Battlefield, g.battlefield()), (Zone::Exile, g.exile())] {
        for id in list {
            assert!(seen.insert(*id));
            let o = g.object(*id).unwrap();
            assert_eq!(o.zone, zone);
            cards += !g.db().card(o.card).token as usize;
        }
    }
    let on_stack = g.stack().iter().filter(|i| i.is_spell()).count();
    // While a spell is being cast its card is on the stack without an item.
    let expected = players * deck().iter().map(|d| d.1 as usize).sum::<usize>();
    assert!(cards + on_stack == expected || (g.can_take_back() && cards + on_stack + 1 == expected));
    let Some(d) = g.decision() else { return };
    assert!(!d.options.is_empty());
    for (i, o) in d.options.iter().enumerate() {
        assert!(!d.options[..i].contains(o), "{o:?} is offered twice in {:?}", d.kind);
    }
    if d.kind == DecisionKind::Priority {
        // State-based actions have been handled.
        for id in g.battlefield() {
            let (o, c) = (g.object(*id).unwrap(), g.characteristics(*id).unwrap());
            if c.is_creature() {
                assert!(
                    c.tough() > 0 && (o.damage as i32) < c.tough(),
                    "{} should be dead",
                    c.name
                );
            }
            if c.subtypes.contains("Aura") {
                assert!(g.battlefield().contains(&o.attached_to.unwrap()));
            }
        }
    }
}

fn play(g: &mut Game, players: usize, seed: u64, limit: usize) {
    let mut rng = Rng::new(seed);
    for _ in 0..limit {
        check(g, players);
        let Some(d) = g.decision() else { return };
        let n = d.options.len();
        g.choose(rng.below(n)).unwrap();
    }
}

#[test]
fn random_games_keep_the_rules_of_bookkeeping() {
    for seed in 0..25 {
        let mut g = new_game(2, seed);
        play(&mut g, 2, seed, 30_000);
        assert!(g.result().is_some(), "seed {seed} did not finish");
    }
}

#[test]
fn a_replay_gives_the_same_game() {
    let mut a = new_game(2, 7);
    play(&mut a, 2, 99, 1500);
    let mut b = new_game(2, 7);
    for i in a.history() {
        b.choose(*i as usize).unwrap();
    }
    assert_eq!(serde_json::to_string(&a).unwrap(), serde_json::to_string(&b).unwrap());
}

#[test]
fn a_saved_game_goes_on_the_same_way() {
    for stop in [3, 100, 401, 777, 1000] {
        let mut a = new_game(2, 11);
        play(&mut a, 2, 5, stop);
        let text = serde_json::to_string(&a).unwrap();
        let mut b: Game = serde_json::from_str(&text).unwrap();
        b.attach_db(db()).unwrap();
        play(&mut a, 2, 6, 300);
        play(&mut b, 2, 6, 300);
        assert_eq!(serde_json::to_string(&a).unwrap(), serde_json::to_string(&b).unwrap());
    }
}

#[test]
fn a_saved_game_refuses_other_cards() {
    let text = serde_json::to_string(&new_game(2, 1)).unwrap();
    let mut g: Game = serde_json::from_str(&text).unwrap();
    assert!(g.attach_db(Arc::new(CardDb::new())).is_err());
}

#[test]
fn taking_back_restores_everything() {
    let mut undone = 0;
    for seed in 0..4 {
        let mut rng = Rng::new(seed);
        let mut g = new_game(2, seed);
        while let Some(d) = g.decision().cloned() {
            let i = rng.below(d.options.len());
            let before = serde_json::to_string(&g).unwrap();
            let starts = match d.options[i] {
                Choice::Cast(_) | Choice::Activate { .. } => true,
                Choice::TapForMana { .. } => d.kind == DecisionKind::Priority,
                _ => false,
            };
            g.choose(i).unwrap();
            if starts && g.can_take_back() {
                g.take_back().unwrap();
                assert_eq!(before, serde_json::to_string(&g).unwrap());
                undone += 1;
                g.choose(i).unwrap();
            }
            if g.history().len() > 1000 {
                break;
            }
        }
    }
    assert!(undone > 15, "{undone}");
}

#[test]
fn a_view_does_not_show_hidden_cards() {
    let mut g = new_game(2, 21);
    play(&mut g, 2, 4, 300);
    for viewer in [PlayerId(0), PlayerId(1)] {
        let v = g.view(viewer);
        let text = serde_json::to_string(&v).unwrap();
        let other = g.player(PlayerId(1 - viewer.0));
        for id in other.hand.iter().chain(&other.library).chain(&g.player(viewer).library) {
            assert!(v.card(*id).is_none());
            assert!(!text.contains(&format!("\"id\":{},", id.0)));
        }
        assert_eq!(v.decision.is_some(), g.decision().unwrap().player == viewer);
    }
}

#[test]
fn guessing_keeps_what_the_viewer_knows() {
    let mut g = new_game(2, 5);
    play(&mut g, 2, 8, 200);
    let me = PlayerId(0);
    let guess = g.guess_hidden(me, 1);
    assert_eq!(g.view(me), guess.view(me));
    let names = |g: &Game| -> Vec<CardId> {
        g.player(PlayerId(1))
            .library
            .iter()
            .map(|i| g.object(*i).unwrap().card)
            .collect()
    };
    assert_ne!(names(&g), names(&guess));
}

/// A hurried copy asks less, and otherwise goes on just like the game itself when
/// nobody does anything at the moments that are left out.
#[test]
fn a_hurried_copy_goes_on_the_same_way() {
    fn idle(g: &Game, p: PlayerId) -> bool {
        g.active_player() != p || !g.step().is_main()
    }
    let (mut saved, mut ended) = (0, 0);
    for seed in 0..10 {
        let mut slow = new_game(2, seed);
        play(&mut slow, 2, seed, 150);
        let mut quick = slow.clone();
        quick.hurry(idle);
        // What is asked already stays as it is.
        slow.choose(0).unwrap();
        quick.choose(0).unwrap();
        let (mut rng, mut same) = (Rng::new(seed), Rng::new(seed));
        for _ in 0..2000 {
            let Some(d) = slow.decision() else { break };
            let wanted = |c: &Choice| {
                let priority = d.kind == DecisionKind::Priority;
                !priority || !matches!(c, Choice::TapForMana { .. }) && (*c == Choice::Pass || !idle(&slow, d.player))
            };
            let left: Vec<usize> = (0..d.options.len()).filter(|i| wanted(&d.options[*i])).collect();
            let asked = &quick.decision().unwrap().options;
            assert_eq!(
                left.iter().map(|i| &d.options[*i]).collect::<Vec<_>>(),
                asked.iter().collect::<Vec<_>>()
            );
            saved += d.options.len() - left.len();
            slow.choose(left[rng.below(left.len())]).unwrap();
            quick.choose(same.below(left.len())).unwrap();
        }
        for p in [PlayerId(0), PlayerId(1)] {
            let seen = |g: &Game| PlayerView {
                decision: None,
                ..g.view(p)
            };
            assert!(seen(&slow) == seen(&quick), "seed {seed}");
        }
        assert_eq!(slow.result(), quick.result());
        ended += slow.result().is_some() as u32;
    }
    assert!(saved > 1000 && ended > 2, "{saved}, {ended}");
}

#[test]
fn four_players_can_finish_a_game() {
    let mut finished = 0;
    for seed in 0..4 {
        let mut g = new_game(4, seed);
        let mut rng = Rng::new(seed);
        for _ in 0..60_000 {
            let Some(d) = g.decision() else { break };
            let n = d.options.len();
            g.choose(rng.below(n)).unwrap();
        }
        finished += g.result().is_some() as u32;
    }
    assert_eq!(finished, 4);
}
