//! Random games with commanders, several players and the less common rules, to
//! find crashes and lost cards. Rules scenarios live in `rules/`.

use rules_core::*;
use std::sync::Arc;

const CARDS: &str = r#"[
  {"name": "Forest", "types": ["land"], "supertypes": ["basic"], "subtypes": ["Forest"]},
  {"name": "Mountain", "types": ["land"], "supertypes": ["basic"], "subtypes": ["Mountain"]},
  {"name": "Goblin", "token": true, "types": ["creature"], "colors": ["R"], "power": 1, "toughness": 1},
  {"name": "Warlord", "cost": "{1}{R}", "types": ["creature"], "supertypes": ["legendary"], "power": 3, "toughness": 2, "keywords": ["haste"], "abilities": [
    {"triggered": {"when": {"attacks": "this"}, "do": {"effects": [{"create_token": {"token": "Goblin", "tapped": true, "attacking": true}}]}}}]},
  {"name": "Mother", "cost": "{1}{G}", "types": ["creature"], "supertypes": ["legendary"], "power": 2, "toughness": 3, "abilities": [
    {"change_counters": {"on": {"controller": "you"}, "plus": 1}},
    {"static": {"affects": "this", "gives": [{"block_more": 1}]}},
    {"activated": {"cost": [{"mana": "{G}"}], "do": {"effects": [{"put_counters": {"on": "this", "kind": "+1/+1", "count": 1}}]}}}]},
  {"name": "Snake", "cost": "{G}", "types": ["creature"], "power": 1, "toughness": 1, "keywords": ["infect"]},
  {"name": "Tick", "cost": "{1}{G}", "types": ["creature"], "power": 2, "toughness": 2, "keywords": [{"toxic": 1}, "wither", "trample"]},
  {"name": "Guard", "cost": "{1}{R}", "types": ["creature"], "power": 2, "toughness": 4, "abilities": [
    {"static": {"affects": "this", "gives": [{"block_more": 2}]}}]},
  {"name": "Bull", "cost": "{R}", "types": ["creature"], "power": 2, "toughness": 1, "abilities": [
    {"static": {"affects": "this", "gives": [{"rule": "must_attack"}, {"blocked_only_by": {"power_at_least": 2}}]}}]},
  {"name": "Toll", "cost": "{1}{G}", "types": ["enchantment"], "abilities": [{"attack_cost": {"cost": "{1}", "planeswalkers": true}}]},
  {"name": "Double", "cost": "{2}{G}", "types": ["enchantment"], "abilities": [
    {"change_tokens": {"plus": 1}}, {"change_life_gain": {"plus": 1}}]},
  {"name": "Bolt", "cost": "{R}", "types": ["instant"], "spell": {"targets": [{"what": "any_target"}], "effects": [{"damage": {"amount": 3, "to": {"target": 0}}}]}},
  {"name": "Blaze", "cost": "{X}{R}", "types": ["sorcery"], "spell": {"targets": [{"what": "any_target", "max": 2}], "effects": [{"damage": {"amount": "x", "to": {"target": 0}}}]}},
  {"name": "Echo", "cost": "{R}", "types": ["instant"], "spell": {"targets": [{"what": {"spell": {"not": {"type": "instant"}}}}], "effects": [{"copy_spell": {"what": {"target": 0}, "count": 2}}]}},
  {"name": "Bend", "cost": "{R}", "types": ["instant"], "spell": {"targets": [{"what": {"spell": "any"}}], "effects": [{"new_targets": {"target": 0}}]}},
  {"name": "Impulse", "cost": "{1}{R}", "types": ["sorcery"], "spell": {"effects": [
    {"exile": {"top_cards": {"count": 2}}}, {"may_play": {"what": "last", "until": "end_of_your_next_turn"}}]}},
  {"name": "Cascade", "cost": "{2}{R}", "types": ["sorcery"], "spell": {"effects": [
    {"exile": {"top_cards": {"count": 3}}}, {"cast": {"what": "last"}}]}},
  {"name": "Gift", "cost": "{1}{G}", "types": ["instant"], "spell": {"effects": [
    {"cast": {"what": {"cards_in": {"zone": "hand", "who": "you", "filter": "any"}}, "free": false}}]}},
  {"name": "Away", "cost": "{R}", "types": ["instant"], "spell": {"choose": 1, "modes": [
    {"targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"return_to_hand": {"target": 0}}]},
    {"targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"shuffle_into_library": {"target": 0}}]}]}},
  {"name": "Altar", "cost": "{1}", "types": ["artifact"], "abilities": [
    {"activated": {"cost": [{"mana": "{1}"}], "do": {"effects": [{"may": {"do": [
      {"sacrifice": {"who": "you", "what": {"type": "creature"}}},
      {"when_you_do": {"targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"destroy": {"target": 0}}]}}]}}]}}}]},
  {"name": "Thief", "cost": "{2}{R}", "types": ["sorcery"], "spell": {"targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [
    {"modify": {"what": {"target": 0}, "gives": ["gain_control", {"add_keyword": "haste"}], "until": "end_of_your_next_turn"}}]}},
  {"name": "Raise", "cost": "{2}{G}", "types": ["sorcery"], "spell": {"targets": [{"what": {"card_in": {"zone": "graveyard", "filter": {"type": "creature"}}}}], "effects": [
    {"put_onto_battlefield": {"what": {"target": 0}, "yours": true}}, {"gain_life": {"amount": 2}}]}}
]"#;

fn db() -> Arc<CardDb> {
    let mut db = CardDb::new();
    for c in serde_json::from_str::<Vec<CardDef>>(CARDS).unwrap() {
        db.add(c).unwrap();
    }
    db.check().unwrap();
    Arc::new(db)
}

const DECK: usize = 45;

fn new_game(players: usize, seed: u64) -> Game {
    let mut deck: Vec<(String, u32)> = vec![("Forest".into(), 9), ("Mountain".into(), 9)];
    let db = db();
    let playable =
        |c: &&Arc<CardDef>| !c.token && !c.is(CardType::Land) && !c.supertypes.contains(&Supertype::Legendary);
    let names: Vec<String> = db
        .iter()
        .map(|(_, c)| c)
        .filter(playable)
        .map(|c| c.name.clone())
        .collect();
    for i in 0..DECK - 18 - 1 {
        deck.push((names[i % names.len()].clone(), 1));
    }
    let commanders: Vec<Vec<String>> = (0..players)
        .map(|i| vec![["Warlord", "Mother"][i % 2].into()])
        .collect();
    let config = GameConfig {
        // Players that choose at random would hardly ever win otherwise.
        starting_life: 10,
        commander_damage: 4,
        poison_to_lose: 2,
        ..GameConfig::commander()
    };
    Game::with_commanders(db, config, &vec![deck; players], &commanders, seed).unwrap()
}

/// No card gets lost or doubled, and every option is offered once.
fn check(g: &Game) {
    let mut seen = std::collections::BTreeSet::new();
    let mut cards = 0;
    let mut commanders = 0;
    for p in g.players() {
        for (zone, list) in [
            (Zone::Library, &p.library),
            (Zone::Hand, &p.hand),
            (Zone::Graveyard, &p.graveyard),
            (Zone::Command, &p.command),
            (Zone::Battlefield, &g.battlefield().to_vec()),
            (Zone::Exile, &g.exile().to_vec()),
        ] {
            let shared = matches!(zone, Zone::Battlefield | Zone::Exile);
            for id in list {
                let o = g.object(*id).unwrap();
                if shared && o.owner != p.id {
                    continue;
                }
                assert!(seen.insert(*id));
                assert_eq!((o.zone, o.owner), (zone, p.id));
                assert!(!o.token || zone == Zone::Battlefield);
                cards += !o.token as usize;
                commanders += o.commander.is_some() as usize;
            }
        }
    }
    let on_stack = g.stack().iter().filter_map(|i| g.object(i.id));
    for o in on_stack.filter(|o| !o.token) {
        cards += 1;
        commanders += o.commander.is_some() as usize;
    }
    let living = g.players().iter().filter(|p| !p.lost).count();
    let announced = |have: usize, want: usize| have == want || (g.can_take_back() && have + 1 == want);
    if g.result().is_none() {
        assert!(announced(cards, living * DECK), "{cards} cards for {living} players");
        assert!(announced(commanders, living));
        for c in g.commanders().iter().filter(|c| !g.player(c.owner).lost) {
            assert!(g.object(c.object).unwrap().commander.is_some());
        }
    }
    let Some(d) = g.decision() else { return };
    assert!(!g.player(d.player).lost, "{} is out and has to choose", d.player);
    assert!(!d.options.is_empty());
    for (i, o) in d.options.iter().enumerate().take(200) {
        assert!(!d.options[..i].contains(o), "{o:?} is offered twice in {:?}", d.kind);
    }
    if !g.history().len().is_multiple_of(4) {
        return;
    }
    let v = g.view(d.player);
    assert_eq!(v.decision.as_ref(), Some(d));
    for o in &d.options {
        g.describe(o);
        if let Choice::Cast(id) | Choice::PlayLand(id) | Choice::Object(id) = o {
            assert!(v.card(*id).is_some(), "{} cannot see {o:?}", d.player);
        }
    }
}

struct Seen {
    decisions: std::collections::BTreeSet<String>,
    losses: std::collections::BTreeSet<String>,
    finished: usize,
}

fn play(players: usize, seeds: std::ops::Range<u64>, give_up: bool) -> Seen {
    let mut seen = Seen {
        decisions: Default::default(),
        losses: Default::default(),
        finished: 0,
    };
    for seed in seeds {
        let mut g = new_game(players, seed);
        let mut rng = Rng::new(seed);
        for n in 0..40_000 {
            check(&g);
            let Some(d) = g.decision().cloned() else { break };
            let kind = format!("{:?}", d.kind);
            seen.decisions
                .insert(kind.split([' ', '{']).next().unwrap().to_string());
            let events = if give_up && n % 701 == 700 {
                let living: Vec<PlayerId> = g.players().iter().filter(|p| !p.lost).map(|p| p.id).collect();
                g.concede(living[rng.below(living.len())]).unwrap()
            } else if g.can_take_back() && rng.below(12) == 0 {
                g.take_back().unwrap()
            } else {
                g.choose(rng.below(d.options.len())).unwrap()
            };
            for e in &events {
                g.describe_event(e);
                if let Event::PlayerLost { reason, .. } = e {
                    seen.losses.insert(format!("{reason:?}"));
                }
            }
        }
        seen.finished += g.result().is_some() as usize;
    }
    seen
}

#[test]
fn two_player_commander() {
    assert_eq!(play(2, 0..12, false).finished, 12);
}

#[test]
fn four_player_commander() {
    let seen = play(4, 0..10, false);
    assert_eq!(seen.finished, 10);
    for kind in ["CommandZone", "MayCast", "NewTarget", "AssignDamage", "AttackWhat"] {
        assert!(seen.decisions.contains(kind), "no {kind} in {:?}", seen.decisions);
    }
    for reason in ["Life", "CommanderDamage", "Poison"] {
        assert!(
            seen.losses.contains(reason),
            "nobody lost by {reason}: {:?}",
            seen.losses
        );
    }
}

#[test]
fn players_give_up_at_any_time() {
    let seen = play(5, 20..32, true);
    assert_eq!(seen.finished, 12);
}
