//! Positions with one clearly right play, and a check that the bot copes with
//! any mix of cards.

use rules_bots::*;
use rules_core::*;
use std::sync::Arc;

const EXTRA: &str = r#"[
  {"name": "Split Fire", "cost": "{R}", "types": ["instant"], "spell": {
    "targets": [{"what": "any_target", "max": 3, "divide": 3}], "effects": [{"damage_divided": 0}]}},
  {"name": "Mirror", "cost": "{R}", "types": ["creature"], "power": 0, "toughness": 0,
    "abilities": [{"enters_as_copy": {"type": "creature"}}]},
  {"name": "Options", "cost": "{R}", "types": ["sorcery"], "spell": {"modes": [
    {"text": "Lose 3 life.", "effects": [{"lose_life": {"amount": 3}}]},
    {"text": "Destroy target creature.", "targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"destroy": {"target": 0}}]}]}},
  {"name": "Shackles", "cost": "{R}", "types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"},
    "abilities": [{"static": {"affects": "host", "gives": [{"rule": "cant_attack"}, {"rule": "cant_block"}]}}]},
  {"name": "Wings", "cost": "{R}", "types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"},
    "abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [1, 1]}, {"add_keyword": "flying"}]}}]},
  {"name": "Sharpshooter", "cost": "{R}", "types": ["creature"], "power": 1, "toughness": 1,
    "abilities": [{"triggered": {"when": {"enters": "this"}, "do": {
      "targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"damage": {"amount": 1, "to": {"target": 0}}}]}}}]},
  {"name": "Bannerman", "cost": "{R}", "types": ["creature"], "power": 1, "toughness": 1, "keywords": ["banding"]},
  {"name": "Old Champion", "cost": "{4}{R}", "types": ["creature"], "power": 4, "toughness": 4},
  {"name": "Stone Giant", "cost": "{5}{R}", "types": ["creature"], "power": 5, "toughness": 5},
  {"name": "Free Pump", "cost": "{R}", "types": ["creature"], "power": 1, "toughness": 1,
    "abilities": [{"activated": {"cost": [{"mana": "{0}"}], "do": {"effects": [{"put_counters": {"on": "this", "kind": "+1/+1"}}]}}}]},
  {"name": "Captain of Fire", "cost": "{R}", "types": ["planeswalker"], "loyalty": 3, "abilities": [
    {"activated": {"cost": [{"loyalty": 1}], "sorcery_speed": true, "do": {"effects": [{"damage": {"amount": 1, "to": "each_opponent"}}]}}},
    {"activated": {"cost": [{"loyalty": -2}], "sorcery_speed": true, "do": {
      "targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"destroy": {"target": 0}}]}}}]},
  {"name": "Ashen Duke", "cost": "{1}{R}{G}", "types": ["creature"], "supertypes": ["legendary"], "power": 4, "toughness": 3, "keywords": ["haste"]},
  {"name": "Big Kick", "cost": "{R}", "kicker": "{2}", "types": ["sorcery"], "spell": {
    "targets": [{"what": "any_target"}], "effects": [{"if": {"is": "kicked", "then": [{"damage": {"amount": 4, "to": {"target": 0}}}],
      "else": [{"damage": {"amount": 1, "to": {"target": 0}}}]}}]}},
  {"name": "Passed On", "cost": "{R}", "types": ["sorcery"], "spell": {"targets": [{"what": {"player": "any"}}], "effects": [
    {"discard": {"who": {"target": 0}, "count": 2}},
    {"may": {"who": {"target": 0}, "do": [{"copy_spell": {"what": "this", "who": "that_player"}}]}}]}},
  {"name": "Endless Gain", "cost": "{R}", "types": ["enchantment"], "abilities": [
    {"triggered": {"when": {"gains_life": "you"}, "do": {"effects": [{"may": {"do": [{"gain_life": {"amount": 1}}]}}]}}},
    {"triggered": {"when": {"step_begins": {"step": "end"}}, "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]}
]"#;

fn db() -> Arc<CardDb> {
    let sources: [&dyn rules_cards::CardSource; 2] = [&rules_cards::StarterSet, &rules_cards::JsonCards(EXTRA)];
    Arc::new(rules_cards::build_db(&sources).unwrap())
}

struct Side<'a> {
    life: i32,
    hand: &'a [&'a str],
    battlefield: &'a [&'a str],
}

fn side<'a>(life: i32, hand: &'a [&'a str], battlefield: &'a [&'a str]) -> Side<'a> {
    Side {
        life,
        hand,
        battlefield,
    }
}

/// Plays the first turn from a position and returns what happened, in words.
fn first_turn(sides: [Side; 2], mut agents: [Box<dyn Agent>; 2]) -> String {
    let names = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let seats = sides.map(|s| SeatSetup {
        life: Some(s.life),
        hand: names(s.hand),
        battlefield: names(s.battlefield),
        library: names(&["Plains"; 10]),
        ..Default::default()
    });
    let mut g = Game::from_position(db(), GameConfig::default(), &seats, 1).unwrap();
    let mut log = vec![];
    while let Some(d) = g.decision().cloned().filter(|_| g.turn() == 1) {
        let i = agents[d.player.0 as usize].choose(&g.view(d.player), &d);
        let events = g.choose(i).unwrap();
        log.extend(events.iter().filter_map(|e| g.describe_event(e)));
    }
    log.join("\n")
}

fn bot() -> Box<dyn Agent> {
    Box::new(RuleBot::new(db()))
}

/// Attacks with everything and does nothing else.
struct AllOut;
impl Agent for AllOut {
    fn choose(&mut self, _: &PlayerView, d: &Decision) -> usize {
        let attack = d.options.iter().position(|c| matches!(c, Choice::Attack { .. }));
        attack.unwrap_or(0)
    }
}

/// The bot's first turn against a bot.
fn turn(me: Side, foe: Side) -> String {
    first_turn([me, foe], [bot(), bot()])
}

#[test]
fn burns_the_opponent_out() {
    let log = turn(
        side(20, &["Ember Bolt"], &["Mountain"]),
        side(2, &[], &["Trampling Boar"]),
    );
    assert!(log.contains("Ember Bolt targeting Player 2"), "{log}");
    assert!(log.contains("Player 1 wins"), "{log}");
}

#[test]
fn attacks_when_it_wins_and_not_into_a_wall() {
    let log = turn(
        side(20, &[], &["Timber Bear", "Timber Bear"]),
        side(2, &[], &["Timber Bear"]),
    );
    assert!(log.contains("Player 1 wins"), "{log}");
    let log = turn(side(20, &[], &["Timber Bear"]), side(20, &[], &["Forge Duelist"]));
    assert!(!log.contains("attacks"), "{log}");
}

/// Whom the bot in seat `me` attacks, or hits with a spell, in its first turn with
/// four players.
fn victim(me: usize, sides: [Side; 4]) -> Option<usize> {
    let names = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let seats = sides.map(|s| SeatSetup {
        life: Some(s.life),
        hand: names(s.hand),
        battlefield: names(s.battlefield),
        library: names(&["Plains"; 10]),
        ..Default::default()
    });
    let mut g = Game::from_position(db(), GameConfig::default(), &seats, 1).unwrap();
    let mut bots = [bot(), bot(), bot(), bot()];
    while let Some(d) = g.decision().cloned().filter(|_| g.turn() <= me as u32 + 1) {
        let i = bots[d.player.0 as usize].choose(&g.view(d.player), &d);
        match &d.options[i] {
            Choice::Attack { defender: t, .. } | Choice::Target(t) if d.player.0 as usize == me => {
                return t.player().map(|p| p.0 as usize);
            }
            _ => {}
        }
        g.choose(i).unwrap();
    }
    None
}

/// Nobody is attacked because of their seat.
#[test]
fn chooses_whom_to_attack() {
    for me in 0..4 {
        let seat = |n: usize| (me + n) % 4;
        // `special` is the one in this seat, and the others have nothing.
        let table =
            |hand: &'static [&str], mine: &'static [&str], special: usize, life: i32, theirs: &'static [&str]| {
                std::array::from_fn(|i| match i {
                    i if i == me => side(20, hand, mine),
                    i if i == special => side(life, &[], theirs),
                    _ => side(20, &[], &[]),
                })
            };
        // All the same: the next player.
        assert_eq!(victim(me, table(&[], &["Mist Drake"], me, 20, &[])), Some(seat(1)));
        for n in 1..4 {
            // Somebody who can be finished off.
            let weak = table(&[], &["Mist Drake"], seat(n), 2, &[]);
            assert_eq!(victim(me, weak), Some(seat(n)));
            let weak = table(&["Ember Bolt"], &["Mountain"], seat(n), 2, &[]);
            assert_eq!(victim(me, weak), Some(seat(n)));
            // The greatest danger.
            let strong = table(
                &[],
                &["Mist Drake", "Stone Giant"],
                seat(n),
                20,
                &["Grove Mystic", "Grove Mystic"],
            );
            assert_eq!(victim(me, strong), Some(seat(n)));
        }
    }
}

#[test]
fn keeps_a_blocker_home_when_the_swing_back_is_lethal() {
    let log = turn(side(2, &[], &["Mist Drake"]), side(20, &[], &["Dawn Recruit"]));
    assert!(!log.contains("attacks"), "{log}");
}

#[test]
fn chump_blocks_only_to_survive() {
    let fight = |life| {
        first_turn(
            [side(20, &[], &["Forge Duelist"]), side(life, &[], &["Grove Mystic"])],
            [Box::new(AllOut), bot()],
        )
    };
    assert!(fight(3).contains("Grove Mystic blocks"));
    assert!(!fight(20).contains("blocks"));
}

#[test]
fn saves_tricks_for_combat() {
    let log = turn(
        side(20, &["Sudden Growth"], &["Forest", "Mist Drake"]),
        side(20, &[], &[]),
    );
    let (attack, trick) = (log.find("attacks"), log.find("casts Sudden Growth"));
    assert!(attack.is_some() && trick > attack, "{log}");
    let quiet = turn(
        side(20, &["Sudden Growth"], &["Forest"]),
        side(20, &[], &["Timber Bear"]),
    );
    assert!(!quiet.contains("casts"), "{quiet}");
}

#[test]
fn counters_what_matters() {
    let log = turn(
        side(20, &["Trampling Boar"], &["Forest"; 4]),
        side(20, &["Deny"], &["Island"; 3]),
    );
    assert!(log.contains("Trampling Boar is countered"), "{log}");
}

#[test]
fn sweeps_only_when_it_gains() {
    let lands = ["Plains"; 4];
    let ahead = [&lands[..], &["Banner Captain", "Dawn Recruit"]].concat();
    let log = turn(
        side(20, &["Radiant Judgment"], &lands),
        side(20, &[], &["Timber Bear", "Night Stalker"]),
    );
    assert!(log.contains("casts Radiant Judgment"), "{log}");
    let log = turn(side(20, &["Radiant Judgment"], &ahead), side(20, &[], &["Timber Bear"]));
    assert!(!log.contains("casts Radiant Judgment"), "{log}");
}

#[test]
fn understands_cards_it_has_never_seen() {
    let foe = || side(20, &[], &["Venomous Asp", "Forge Duelist"]);
    let cast = |card: &str| turn(side(20, &[card], &["Mountain"; 3]), foe());
    let expect = |card: &str, what: &str| {
        let log = cast(card);
        assert!(log.contains(what), "{what}?\n{log}");
    };
    expect("Split Fire", "Split Fire deals 1 to Venomous Asp");
    expect("Split Fire", "Split Fire deals 2 to Forge Duelist");
    expect("Options", "targeting Forge Duelist");
    expect("Sharpshooter", "Sharpshooter deals 1 to Venomous Asp");
    expect("Big Kick", "Big Kick deals 4 to Forge Duelist");
    expect("Shackles", "Shackles targeting Forge Duelist");
    expect("Captain of Fire", "Forge Duelist goes to Graveyard");
    let log = turn(side(20, &["Wings"], &["Mountain", "Timber Bear"]), foe());
    assert!(log.contains("Wings targeting Timber Bear"), "{log}");
    assert!(log.contains("Timber Bear attacks"), "{log}");
}

/// Attacks and blocks whenever it can, and leaves everything else to the bot.
struct Eager(Box<dyn Agent>);
impl Agent for Eager {
    fn choose(&mut self, v: &PlayerView, d: &Decision) -> usize {
        let fight = |c: &Choice| matches!(c, Choice::Attack { .. } | Choice::Block { .. });
        let fight = d.options.iter().position(fight);
        fight.unwrap_or_else(|| self.0.choose(v, d))
    }
}

/// In a band the least useful creature takes the damage.
#[test]
fn a_band_saves_the_best_creature() {
    let log = first_turn(
        [
            side(20, &[], &["Bannerman", "Old Champion"]),
            side(20, &[], &["Stone Giant"]),
        ],
        [Box::new(Eager(bot())), Box::new(Eager(bot()))],
    );
    assert!(log.contains("Bannerman goes to Graveyard"), "{log}");
    assert!(log.contains("Stone Giant goes to Graveyard"), "{log}");
    assert!(!log.contains("Old Champion goes to Graveyard"), "{log}");
}

#[test]
fn free_abilities_do_not_go_on_forever() {
    let log = turn(side(20, &[], &["Free Pump"]), side(20, &[], &[]));
    assert_eq!(log.matches("uses Free Pump").count(), 5, "{log}");
}

/// A chain that anybody may copy goes on only while it takes cards from
/// somebody, and an offer that can be repeated for ever is not.
#[test]
fn loops_that_a_player_may_end_do_end() {
    let hand = ["Passed On", "Stone Giant", "Stone Giant"];
    let log = turn(side(20, &hand, &["Mountain"]), side(20, &["Stone Giant"; 3], &[]));
    let copies = log.matches("copies Passed On").count();
    assert!((1..=3).contains(&copies), "{copies}: {log}");
    let log = turn(side(20, &[], &["Endless Gain"]), side(20, &[], &[]));
    assert_eq!(log.matches("gains 1 life").count(), 51, "{log}");
}

/// Every answer has to be a listed option and every game has to end, with
/// decks picked at random from all cards.
#[test]
fn plays_any_cards_to_the_end() {
    let db = db();
    // A random player can keep using a free ability for ages, so leave that out.
    let cards: Vec<&Arc<CardDef>> = db
        .iter()
        .map(|c| c.1)
        .filter(|c| !c.token && c.name != "Free Pump")
        .collect();
    let basics = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    let mut beaten = 0;
    for seed in 0..60 {
        let mut rng = Rng::new(seed);
        let mut deck = || {
            let mut d: Vec<(String, u32)> = basics.iter().map(|b| (b.to_string(), 4)).collect();
            d.extend((0..30).map(|_| (cards[rng.below(cards.len())].name.clone(), 1)));
            d
        };
        let decks = [deck(), deck()];
        let mut g = Game::new(db.clone(), GameConfig::default(), &decks, seed).unwrap();
        let random = seed % 2 == 1;
        let foe: Box<dyn Agent> = if !random { bot() } else { Box::new(RandomBot::new(seed)) };
        let result = play(&mut g, &mut [bot(), foe], 20_000, |_, _| {});
        assert!(result.is_some(), "seed {seed} did not end");
        beaten += u32::from(random && result == Some(GameResult::Won(PlayerId(0))));
    }
    assert!(beaten >= 26, "only {beaten} of 30 random players beaten");
}

/// Four players with commanders. The bots cast theirs again when they die.
#[test]
fn plays_commander_with_four_players() {
    let db = db();
    let cards: Vec<&Arc<CardDef>> = db
        .iter()
        .map(|c| c.1)
        .filter(|c| !c.token && c.name != "Free Pump")
        .collect();
    let mut casts = 0;
    for seed in 0..6 {
        let mut rng = Rng::new(seed);
        let mut deck = || {
            let mut d: Vec<(String, u32)> = vec![("Mountain".into(), 12), ("Forest".into(), 12)];
            d.extend((0..36).map(|_| (cards[rng.below(cards.len())].name.clone(), 1)));
            d
        };
        let decks = [deck(), deck(), deck(), deck()];
        let commanders = vec![vec!["Ashen Duke".to_string()]; 4];
        let mut g = Game::with_commanders(db.clone(), GameConfig::commander(), &decks, &commanders, seed).unwrap();
        let mut bots = [bot(), bot(), bot(), bot()];
        let result = play(&mut g, &mut bots, 40_000, |_, _| {});
        assert!(result.is_some(), "seed {seed} did not end");
        casts += g.commanders().iter().map(|c| c.casts).sum::<u32>();
    }
    assert!(casts > 6 * 4, "commanders were only cast {casts} times");
}

/// The Commander decks that come with the cards, all at one table.
#[test]
fn plays_the_bundled_commander_decks() {
    let db = rules_cards::starter_db();
    let decks: Vec<rules_formats::Deck> = rules_cards::DECKS.iter().map(|d| d.1.parse().unwrap()).collect();
    assert_eq!(decks.len(), 4);
    let commanders: Vec<_> = decks.iter().map(|d| d.commanders.clone()).collect();
    let cards: Vec<_> = decks.into_iter().map(|d| d.main).collect();
    let mut cast = [0; 4];
    for seed in 0..4 {
        let mut g = Game::with_commanders(db.clone(), GameConfig::commander(), &cards, &commanders, seed).unwrap();
        let mut bots: Vec<Box<dyn Agent>> = (0..4)
            .map(|_| Box::new(RuleBot::new(db.clone())) as Box<dyn Agent>)
            .collect();
        let result = play(&mut g, &mut bots, 40_000, |_, _| {});
        assert!(result.is_some(), "seed {seed} did not end");
        for c in g.commanders() {
            cast[c.owner.0 as usize] += c.casts;
        }
    }
    assert!(cast.iter().all(|n| *n > 0), "a commander was never cast: {cast:?}");
}

/// Bots written in Rust can sit behind a network, so views must survive JSON.
#[test]
fn decides_the_same_from_a_copy_sent_as_json() {
    let deck = vec![
        ("Mountain".to_string(), 20),
        ("Ember Bolt".into(), 10),
        ("Rushing Raider".into(), 30),
    ];
    let mut g = Game::new(db(), GameConfig::default(), &[deck.clone(), deck], 3).unwrap();
    let (mut here, mut there) = (bot(), bot());
    for _ in 0..200 {
        let Some(d) = g.decision().cloned() else { break };
        let view = g.view(d.player);
        let copy: PlayerView = serde_json::from_str(&serde_json::to_string(&view).unwrap()).unwrap();
        let i = here.choose(&view, &d);
        assert_eq!(i, there.choose(&copy, copy.decision.as_ref().unwrap()));
        g.choose(i).unwrap();
    }
}
