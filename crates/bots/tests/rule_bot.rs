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
    {"triggered": {"when": {"step_begins": {"step": "end"}}, "do": {"effects": [{"gain_life": {"amount": 1}}]}}}]},
  {"name": "Mirror Maker", "cost": "{R}", "types": ["creature"], "power": 1, "toughness": 1,
    "abilities": [{"activated": {"cost": [{"mana": "{0}"}], "sorcery_speed": true, "do": {"effects": [{"create_copy": {"of": "this"}}]}}}]},
  {"name": "Mender", "cost": "{R}", "types": ["creature"], "power": 0, "toughness": 1,
    "abilities": [{"activated": {"cost": [{"mana": "{G}"}], "do": {
      "targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"regenerate": {"target": 0}}]}}}]},
  {"name": "Blot Out", "cost": "{B}", "types": ["instant"], "spell": {
    "targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"destroy": {"target": 0}}]}},
  {"name": "Veil", "cost": "{G}", "types": ["instant"], "spell": {
    "targets": [{"what": {"permanent": {"type": "creature"}}}],
    "effects": [{"modify": {"what": {"target": 0}, "gives": [{"add_keyword": "hexproof"}]}}]}},
  {"name": "Guarded Giant", "cost": "{R}", "types": ["creature"], "power": 5, "toughness": 4, "keywords": [{"ward": "{2}"}]},
  {"name": "Guarded Mouse", "cost": "{R}", "types": ["creature"], "power": 1, "toughness": 1, "keywords": [{"ward": "{4}"}]},
  {"name": "Greedy Giant", "cost": "{R}", "types": ["creature"], "power": 5, "toughness": 4, "keywords": [{"ward": [{"discard": {}}]}]},
  {"name": "Bloody Giant", "cost": "{R}", "types": ["creature"], "power": 5, "toughness": 4, "keywords": [{"ward": [{"pay_life": 3}]}]},
  {"name": "Warden", "cost": "{R}", "types": ["enchantment"], "abilities": [{"triggered": {
    "when": {"becomes_target": {"what": {"controller": "you"}, "by": "opponent", "player": "you"}},
    "do": {"effects": [{"counter_unless_pays": {"what": "that", "cost": "{1}"}}]}}}]},
  {"name": "Small Tax", "cost": "{U}", "types": ["instant"], "spell": {
    "targets": [{"what": {"spell": "any"}}], "effects": [{"counter_unless_pays": {"what": {"target": 0}, "cost": [{"pay_life": 2}]}}]}},
  {"name": "Large Tax", "cost": "{U}", "types": ["instant"], "spell": {
    "targets": [{"what": {"spell": "any"}}], "effects": [{"counter_unless_pays": {"what": {"target": 0}, "cost": [{"pay_life": 15}]}}]}},
  {"name": "Doom", "cost": "{R}", "types": ["sorcery"], "spell": {
    "targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"destroy": {"target": 0}}]}},
  {"name": "Double Doom", "cost": "{R}", "types": ["sorcery"], "spell": {
    "targets": [{"what": {"permanent": {"type": "creature"}}, "min": 0, "max": 2}], "effects": [{"destroy": {"target": 0}}]}},
  {"name": "Ward Off", "cost": "{W}", "types": ["instant"], "spell": {"effects": [{"pick": {"from": "damage_sources"}},
    {"change_damage": {"how": {"from": {"is": "picked"}, "to": "you", "prevent": "that_much"}, "next": true}}]}},
  {"name": "Dear Doom", "cost": "{R}", "types": ["sorcery"],
    "additional_costs": [{"one_of": [[{"sacrifice": {"what": {"type": "creature"}}}], "{2}"]}], "spell": {
    "targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"destroy": {"target": 0}}]}},
  {"name": "Dear Cannon", "cost": "{R}", "types": ["artifact"], "abilities": [{"activated": {
    "cost": ["tap", {"one_of": [[{"sacrifice": {"what": {"type": "creature"}}}], "{2}"]}], "do": {
    "targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"destroy": {"target": 0}}]}}}]},
  {"name": "Walk or Fight", "cost": "{G}", "types": ["sorcery"], "spell": {"modes": [
    {"effects": [{"search": {"what": {"all": [{"type": "land"}, {"supertype": "basic"}]}, "to": "hand"}}]},
    {"targets": [{"what": {"permanent": {"all": [{"type": "creature"}, {"controller": "you"}]}}},
      {"what": {"permanent": {"all": [{"type": "creature"}, {"controller": "opponent"}]}}}],
      "effects": [{"fight": [{"target": 0}, {"target": 1}]}]}]}},
  {"name": "Cannon", "cost": "{R}", "types": ["artifact"], "abilities": [{"activated": {"cost": ["tap", {"mana": "{1}"}], "do": {
    "targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"destroy": {"target": 0}}]}}}]},
  {"name": "Assassin", "cost": "{R}", "types": ["creature"], "power": 1, "toughness": 1, "abilities": [{"triggered": {"when": {"enters": "this"}, "do": {
    "targets": [{"what": {"permanent": {"all": [{"type": "creature"}, {"controller": "opponent"}]}}}], "effects": [{"destroy": {"target": 0}}]}}}]},
  {"name": "Crossing", "types": ["land"], "abilities": [{"activated": {"cost": ["tap", {"pay_life": 1}, "sacrifice_this"], "do": {"effects": [
    {"search": {"what": {"any_of": [{"subtype": "Plains"}, {"subtype": "Island"}]}, "to": "battlefield"}}]}}}]},
  {"name": "Far Crossing", "types": ["land"], "abilities": [{"activated": {"cost": ["tap", {"pay_life": 1}, "sacrifice_this"], "do": {"effects": [
    {"search": {"what": {"any_of": [{"subtype": "Swamp"}, {"subtype": "Forest"}]}, "to": "battlefield"}}]}}}]},
  {"name": "Twin Well", "types": ["land"], "abilities": [{"activated": {"cost": ["tap"], "do": {"effects": [
    {"if": {"is": {"at_least": [{"count": {"all": [{"named": "Twin Well"}, {"controller": "you"}]}}, 2]},
      "then": [{"add_mana": {"mana": ["{C}{C}{C}"]}}], "else": [{"add_mana": {"mana": ["{C}"]}}]}}]}}}]},
  {"name": "Mixer", "types": ["land"], "abilities": [{"activated": {"cost": [{"mana": "{1}"}, "tap"], "do": {"effects": [{"add_mana": {"mana": ["{W}{U}"]}}]}}}]},
  {"name": "Salt Spring", "types": ["land"], "subtypes": ["Plains", "Island"],
    "abilities": [{"as_enters": [{"pay": {"cost": [{"pay_life": 2}], "else": [{"enter": {"tapped": true}}]}}]}]},
  {"name": "Slow Meadow", "types": ["land"], "subtypes": ["Plains", "Forest"], "abilities": [{"enters_with": {"tapped": true}}]},
  {"name": "White Cub", "cost": "{W}", "types": ["creature"], "power": 2, "toughness": 2},
  {"name": "White Bear", "cost": "{1}{W}", "types": ["creature"], "power": 2, "toughness": 2},
  {"name": "Six Golem", "cost": "{6}", "types": ["artifact", "creature"], "power": 6, "toughness": 6},
  {"name": "Seven Golem", "cost": "{7}", "types": ["artifact", "creature"], "power": 7, "toughness": 7},
  {"name": "Built Together", "cost": "{6}{W}", "types": ["artifact", "creature"], "power": 6, "toughness": 6, "keywords": ["improvise"]},
  {"name": "Trinket", "cost": "{1}", "types": ["artifact"]},
  {"name": "Roused Herd", "cost": "{G}", "types": ["sorcery"], "spell": {"effects": [{"modify": {
    "what": {"each": {"all": [{"type": "creature"}, {"controller": "you"}]}}, "gives": [{"add_pt": [3, 3]}, {"add_keyword": "trample"}]}}]}},
  {"name": "Blinding Smoke", "cost": "{R}", "types": ["sorcery"], "spell": {
    "targets": [{"what": {"permanent": {"type": "creature"}}, "max": 2}],
    "effects": [{"modify": {"what": {"target": 0}, "gives": [{"rule": "cant_block"}]}}]}},
  {"name": "Morning Mist", "cost": "{G}", "types": ["instant"], "spell": {"effects": ["prevent_all_combat_damage"]}},
  {"name": "Quick Growth", "cost": "{G}", "types": ["instant"], "spell": {
    "targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"put_counters": {"on": {"target": 0}, "kind": "+1/+1"}}]}},
  {"name": "Hide or Harden", "cost": "{G}", "kicker": "{2}", "types": ["instant"], "spell": {
    "targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"if": {"is": "kicked",
      "then": [{"modify": {"what": {"target": 0}, "gives": [{"add_pt": [4, 4]}]}}],
      "else": [{"modify": {"what": {"target": 0}, "gives": [{"add_keyword": "indestructible"}]}}]}}]}},
  {"name": "Old Notes", "cost": "{1}", "types": ["sorcery"], "keywords": [{"flashback": "{3}"}], "spell": {"effects": [{"draw": {}}]}},
  {"name": "Long Search", "cost": "{4}", "types": ["sorcery"], "spell": {"effects": [{"search": {"what": "any", "to": "hand"}}]}},
  {"name": "Gift Bringer", "cost": "{R}", "types": ["creature"], "power": 1, "toughness": 1,
    "abilities": [{"triggered": {"when": {"enters": "this"}, "do": {"effects": [
      {"cast": {"what": {"cards_in": {"zone": "hand", "who": "you"}}, "count": 1}}]}}}]},
  {"name": "Far Doom", "cost": "{6}{R}", "types": ["sorcery"],
    "additional_costs": [{"one_of": [[{"sacrifice": {"what": {"type": "creature"}}}], "{2}"]}], "spell": {
    "targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"destroy": {"target": 0}}]}},
  {"name": "Shy Giant", "cost": "{R}", "types": ["creature"], "power": 5, "toughness": 4,
    "additional_costs": [{"one_of": [[{"reveal": {"what": {"subtype": "Goblin"}}}], "{3}"]}]},
  {"name": "Proud Giant", "cost": "{R}", "types": ["creature"], "power": 5, "toughness": 4,
    "additional_costs": [{"one_of": [[{"behold": {"what": {"subtype": "Goblin"}}}], "{3}"]}]},
  {"name": "Scholar", "cost": "{3}{U}{U}{U}", "types": ["creature"], "power": 3, "toughness": 3, "layout": "modal",
    "faces": [{"name": "Scholar's Shore", "types": ["land"], "abilities": [{"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{U}"]}}]}}}]}]}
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
fn first_turn<const N: usize>(sides: [Side; N], mut agents: [Box<dyn Agent>; N]) -> String {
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

/// Blocks whatever it can and does nothing else.
struct Blocker;
impl Agent for Blocker {
    fn choose(&mut self, _: &PlayerView, d: &Decision) -> usize {
        let block = d.options.iter().position(|c| matches!(c, Choice::Block { .. }));
        block.unwrap_or(0)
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
        side(10, &[], &[]),
    );
    let (attack, trick) = (log.find("attacks"), log.find("casts Sudden Growth"));
    assert!(attack.is_some() && trick > attack, "{log}");
    let quiet = turn(
        side(20, &["Sudden Growth"], &["Forest"]),
        side(20, &[], &["Timber Bear"]),
    );
    assert!(!quiet.contains("casts"), "{quiet}");
}

/// It attacks and blocks where that is only good with the trick in its hand.
#[test]
fn fights_with_a_trick_in_mind() {
    for (trick, lands, with) in [
        ("Sudden Growth", 1, true),
        ("Sudden Growth", 0, false),
        // Only the kicked one would be enough to win the fight.
        ("Hide or Harden", 3, true),
    ] {
        let mine = [&vec!["Forest"; lands][..], &["Timber Bear"]].concat();
        let log = first_turn(
            [side(20, &[trick], &mine), side(6, &[], &["Old Champion"])],
            [bot(), Box::new(Blocker)],
        );
        assert_eq!(log.contains("Timber Bear attacks"), with, "{log}");
        assert_eq!(log.contains("Old Champion goes to Graveyard"), with, "{log}");
        assert!(!log.contains("Timber Bear goes to Graveyard"), "{log}");
        let log = first_turn(
            [side(20, &[], &["Old Champion"]), side(20, &[trick], &mine)],
            [Box::new(AllOut), bot()],
        );
        assert_eq!(log.contains("Timber Bear blocks"), with, "{log}");
        assert_eq!(log.contains("Old Champion goes to Graveyard"), with, "{log}");
    }
}

/// A counter is for the middle of a fight, if it can come then.
#[test]
fn grows_in_the_middle_of_a_fight() {
    let log = first_turn(
        [
            side(20, &["Quick Growth"], &["Forest", "Timber Bear"]),
            side(4, &[], &["White Bear"]),
        ],
        [bot(), Box::new(Blocker)],
    );
    let (block, trick) = (log.find("White Bear blocks"), log.find("casts Quick Growth"));
    assert!(block.is_some() && trick > block, "{log}");
    assert!(log.contains("White Bear goes to Graveyard"), "{log}");
    assert!(!log.contains("Timber Bear goes to Graveyard"), "{log}");
}

/// What changes all creatures counts for the whole attack.
#[test]
fn opens_an_attack_with_a_sorcery() {
    let bears = ["Forest", "Mountain", "Timber Bear", "Timber Bear", "Timber Bear"];
    let wall = ["Old Champion", "Old Champion"];
    for spell in ["Roused Herd", "Blinding Smoke"] {
        let log = turn(side(20, &[spell], &bears), side(6, &[], &wall));
        assert!(log.contains("Player 1 wins"), "{log}");
        // Nobody is there to attack.
        let log = turn(side(20, &[spell], &bears[..2]), side(6, &[], &wall));
        assert!(!log.contains("casts"), "{log}");
    }
}

/// No damage at all is good for the one who would lose more.
#[test]
fn prevents_a_lost_fight() {
    let attacked = |life| {
        first_turn(
            [
                side(20, &[], &["Old Champion"]),
                side(life, &["Morning Mist"], &["Forest"]),
            ],
            [Box::new(AllOut), bot()],
        )
    };
    let log = attacked(4);
    assert!(log.contains("casts Morning Mist") && !log.contains("wins"), "{log}");
    assert!(!attacked(20).contains("casts"));
}

/// The first time it costs a card, the second time only mana.
#[test]
fn draws_from_the_graveyard_too() {
    let log = turn(side(20, &["Old Notes"], &["Island"; 4]), side(20, &[], &[]));
    assert_eq!(log.matches("casts Old Notes").count(), 2, "{log}");
}

/// The best card of the library is more than any card.
#[test]
fn looks_for_a_card() {
    let log = turn(side(20, &["Long Search"], &["Island"; 4]), side(20, &[], &[]));
    assert!(log.contains("casts Long Search"), "{log}");
}

/// Only the mana cost is free, so its mana is still there for the others.
#[test]
fn pays_mana_for_a_free_spell_rather_than_a_creature() {
    let doom = |lands: usize| {
        let hand = ["Gift Bringer", "Far Doom"];
        let theirs = ["Old Champion"];
        turn(side(20, &hand, &vec!["Mountain"; lands]), side(20, &[], &theirs))
    };
    let dies = |log: &str, who: &str| log.contains(&format!("{who} goes to Graveyard"));
    let log = doom(3);
    assert!(dies(&log, "Old Champion") && !dies(&log, "Gift Bringer"), "{log}");
    let log = doom(2);
    assert!(dies(&log, "Old Champion") && dies(&log, "Gift Bringer"), "{log}");
}

/// What isn't there can't be shown instead of paying mana.
#[test]
fn shows_only_cards_that_it_has() {
    let lands = ["Mountain", "Swamp", "Swamp", "Plains"];
    for giant in ["Shy Giant", "Proud Giant"] {
        // All the mana for one, or two others.
        let hand = [giant, "Night Stalker", "White Cub", "Rushing Raider"];
        let log = turn(side(20, &hand[..3], &lands), side(20, &[], &[]));
        assert!(log.contains("Night Stalker") && log.contains("White Cub"), "{log}");
        assert!(!log.contains(giant), "{log}");
        let log = turn(side(20, &hand, &lands), side(20, &[], &[]));
        assert!(log.contains(giant) && log.contains("Night Stalker"), "{log}");
    }
}

/// Damage is for creatures as long as the opponent is far from dead.
#[test]
fn keeps_burn_for_creatures() {
    let burn = |life, theirs: &[&str]| turn(side(20, &["Ember Bolt"], &["Mountain"]), side(life, &[], theirs));
    assert!(!burn(12, &[]).contains("casts"));
    let log = burn(12, &["Timber Bear"]);
    assert!(log.contains("Ember Bolt targeting Timber Bear"), "{log}");
    let log = burn(8, &[]);
    assert!(log.contains("Ember Bolt targeting Player 2"), "{log}");
}

/// Neither for a little damage, nor for somebody else.
#[test]
fn growth_is_kept_for_more_than_damage() {
    let attack = |life| {
        turn(
            side(20, &["Sudden Growth"], &["Forest", "Mist Drake"]),
            side(life, &[], &[]),
        )
    };
    assert!(!attack(18).contains("casts"));
    assert!(attack(4).contains("Player 1 wins"));
}

/// Of costs that are alternatives it pays the one that takes the least from it.
#[test]
fn chooses_what_to_pay() {
    let doom = |mine: &[&str], theirs: &[&str]| turn(side(20, &["Dear Doom"], mine), side(20, &[], theirs));
    let dies = |log: &str, who: &str| log.contains(&format!("{who} goes to Graveyard"));
    // With the mana for it, no creature goes.
    let log = doom(&["Mountain", "Mountain", "Mountain", "Timber Bear"], &["Old Champion"]);
    assert!(dies(&log, "Old Champion") && !dies(&log, "Timber Bear"), "{log}");
    // Without, the smallest one goes, but only for something larger.
    let log = doom(&["Mountain", "Timber Bear", "Bannerman"], &["Old Champion"]);
    assert!(dies(&log, "Old Champion") && dies(&log, "Bannerman"), "{log}");
    assert!(!dies(&log, "Timber Bear"), "{log}");
    let log = doom(&["Mountain", "Timber Bear"], &["Bannerman"]);
    assert!(!log.contains("casts"), "{log}");
    // The same for an ability.
    let log = turn(
        side(20, &[], &["Mountain", "Mountain", "Dear Cannon", "Timber Bear"]),
        side(20, &[], &["Old Champion"]),
    );
    assert!(dies(&log, "Old Champion") && !dies(&log, "Timber Bear"), "{log}");
}

/// A land for the hand is worth a card only as long as there are few.
#[test]
fn looks_for_lands_only_if_it_needs_them() {
    let walk = |lands: usize, mine: &[&str]| {
        let mine = [&vec!["Forest"; lands][..], mine].concat();
        turn(side(20, &["Walk or Fight"], &mine), side(20, &[], &["Ashen Duke"]))
    };
    let log = walk(1, &[]);
    assert!(log.contains("casts Walk or Fight"), "{log}");
    let log = walk(5, &[]);
    assert!(!log.contains("casts"), "{log}");
    let log = walk(5, &["Stone Giant"]);
    assert!(log.contains("Walk or Fight targeting Stone Giant, Ashen Duke"), "{log}");
}

#[test]
fn saves_a_creature_with_a_trick() {
    let answer = |attack: &[&str], trick: &[&str], mine: &[&str]| {
        let lands = ["Mountain", "Swamp"];
        turn(side(20, attack, &lands), side(20, trick, mine))
    };
    let log = answer(&["Ember Bolt"], &["Sudden Growth"], &["Forest", "Timber Bear"]);
    assert!(log.contains("casts Sudden Growth targeting Timber Bear"), "{log}");
    assert!(!log.contains("Graveyard"), "{log}");
    // That wouldn't help.
    let log = answer(&["Blot Out"], &["Sudden Growth"], &["Forest", "Timber Bear"]);
    assert!(!log.contains("casts Sudden Growth"), "{log}");
    let log = answer(&["Blot Out"], &["Veil"], &["Forest", "Timber Bear"]);
    assert!(log.contains("casts Veil targeting Timber Bear"), "{log}");
    assert!(!log.contains("Timber Bear goes to Graveyard"), "{log}");
    let log = answer(&["Blot Out"], &[], &["Forest", "Timber Bear", "Mender"]);
    assert!(log.contains("uses Mender targeting Timber Bear"), "{log}");
    assert!(!log.contains("Timber Bear goes to Graveyard"), "{log}");
}

/// Only a creature of its own that would die, and once.
#[test]
fn regenerates_its_own_creatures() {
    let fight = |first: &[&str], second: &[&str], third: &[&str]| {
        let sides = [first, second, third].map(|b| side(20, &[], b));
        first_turn(sides, [Box::new(AllOut), bot(), bot()])
    };
    let log = fight(&["Old Champion"], &["Stone Giant", "Mender", "Forest"], &[]);
    assert!(log.contains("Stone Giant blocks"), "{log}");
    assert!(!log.contains("Mender"), "{log}");
    let log = fight(&["Stone Giant"], &["Stone Giant", "Mender", "Forest", "Forest"], &[]);
    assert_eq!(log.matches("uses Mender targeting Stone Giant").count(), 1, "{log}");
    assert_eq!(log.matches("Stone Giant goes to Graveyard").count(), 1, "{log}");
    // Two others fight.
    let log = fight(&["Stone Giant"], &["Stone Giant"], &["Mender", "Forest"]);
    assert_eq!(log.matches("Stone Giant goes to Graveyard").count(), 2, "{log}");
}

/// It goes back anyway, so it neither stays at home nor spares itself.
#[test]
fn attacks_with_what_it_borrowed() {
    let lands = ["Mountain"; 3];
    for (life, theirs) in [
        (20, &["Stone Giant"][..]),
        (4, &["Stone Giant", "Old Champion"]),
        (20, &["Old Champion", "Stone Giant", "Stone Giant"]),
    ] {
        let log = turn(side(life, &["Coup by Firelight"], &lands), side(20, &[], theirs));
        assert!(log.contains("casts Coup by Firelight"), "{log}");
        assert!(log.contains("attacks Player 2"), "{log}");
    }
}

/// Ward counts as a part of the price (rule 702.21).
#[test]
fn counts_what_ward_costs() {
    let play = |hand: &[&str], mine: &[&str], theirs: &[&str]| turn(side(20, hand, mine), side(20, &[], theirs));
    let lands = |n: usize| vec!["Mountain"; n];
    let giant = ["Guarded Giant"];
    for card in ["Doom", "Double Doom", "Shackles"] {
        for n in [1, 2] {
            let log = play(&[card], &lands(n), &giant);
            assert!(!log.contains("casts"), "{log}");
        }
        let log = play(&[card], &lands(3), &giant);
        assert!(log.contains(&format!("casts {card} targeting Guarded Giant")), "{log}");
        assert!(!log.contains("countered"), "{log}");
    }
    // Something else is worth the card, or can be aimed at as well.
    let log = play(&["Doom"], &lands(2), &["Guarded Giant", "Stone Giant"]);
    assert!(log.contains("Doom targeting Stone Giant"), "{log}");
    let both = ["Guarded Giant", "Guarded Giant", "Stone Giant"];
    let log = play(&["Double Doom"], &lands(3), &both);
    assert!(log.contains("casts Double Doom targeting"), "{log}");
    assert_eq!(log.matches("goes to Graveyard").count(), 2, "{log}");
    let log = play(&["Double Doom"], &lands(5), &both[..2]);
    assert_eq!(log.matches("Guarded Giant goes to Graveyard").count(), 2, "{log}");
    // Not for so little.
    let log = play(&["Doom"], &lands(5), &["Guarded Mouse"]);
    assert!(!log.contains("casts"), "{log}");
}

/// With many creatures no single block saves the bot, but enough of them do.
#[test]
fn holds_against_an_army() {
    for (n, m, lives) in [
        (12, 12, true),
        (20, 11, true),
        (20, 10, false),
        (60, 60, true),
        (60, 51, true),
    ] {
        let (many, mine) = (vec!["White Cub"; n], vec!["White Cub"; m]);
        let log = first_turn([side(20, &[], &many), side(20, &[], &mine)], [Box::new(AllOut), bot()]);
        assert_eq!(log.contains("wins"), !lives, "{n} attack {m}");
    }
}

/// A land that is given up for another one is worth it, above all for a card in hand.
#[test]
fn exchanges_lands() {
    let play = |life, hand: &[&str], lands: &[&str]| turn(side(life, hand, lands), side(20, &[], &[]));
    let log = play(20, &["Crossing", "White Cub"], &[]);
    assert!(log.contains("Crossing enters"), "{log}");
    assert!(log.contains("Crossing goes to Graveyard"), "{log}");
    assert!(log.contains("casts White Cub"), "{log}");
    // Without a use for the mana there is time until the opponent's turn ends.
    let log = play(20, &[], &["Crossing"]);
    assert!(!log.contains("Crossing goes"), "{log}");
    let log = play(1, &["White Cub"], &["Crossing"]);
    assert!(!log.contains("Crossing goes"), "{log}");
}

#[test]
fn counts_all_the_mana_of_a_land() {
    let play = |card: &str, lands: &[&str]| turn(side(20, &[card], lands), side(20, &[], &[]));
    for (card, lands, can) in [
        ("Six Golem", &["Twin Well", "Twin Well"][..], true),
        ("Seven Golem", &["Twin Well", "Twin Well"], false),
        ("Seven Golem", &["Twin Well", "Twin Well", "Mountain"], true),
        ("White Bear", &["Mixer", "Mountain"], true),
        ("White Bear", &["Mixer", "Twin Well"], true),
        // Artifacts pay for it.
        (
            "Built Together",
            &[
                "Plains", "Trinket", "Trinket", "Trinket", "Trinket", "Trinket", "Trinket",
            ],
            true,
        ),
        (
            "Built Together",
            &["Plains", "Trinket", "Trinket", "Trinket", "Trinket", "Trinket"],
            false,
        ),
    ] {
        let log = play(card, lands);
        assert_eq!(log.contains(&format!("casts {card}")), can, "{card}, {lands:?}: {log}");
    }
}

/// The colour that is missing, and tapped only while the mana isn't needed.
#[test]
fn plays_the_right_land() {
    let play = |hand: &[&str], lands: &[&str]| turn(side(20, hand, lands), side(20, &[], &[]));
    for other in ["Far Crossing", "Twin Well", "Mountain", "Slow Meadow"] {
        for hand in [["Crossing", other, "White Cub"], [other, "Crossing", "White Cub"]] {
            let log = play(&hand, &[]);
            assert!(log.contains("Crossing enters"), "{log}");
            assert!(log.contains("casts White Cub"), "{log}");
        }
    }
    let log = play(&["Plains", "Slow Meadow", "Six Golem"], &[]);
    assert!(log.contains("Slow Meadow enters"), "{log}");
    let log = play(&["Salt Spring", "White Cub"], &[]);
    assert!(log.contains("casts White Cub"), "{log}");
    let log = play(&["Salt Spring", "Six Golem"], &[]);
    assert!(log.contains("Salt Spring") && !log.contains("life"), "{log}");
}

/// A card that is a land on its other side is one while there are few.
#[test]
fn plays_the_land_side() {
    let play = |hand: &[&str], lands: &[&str]| turn(side(20, hand, lands), side(20, &[], &[]));
    let log = play(&["Scholar"], &["Island"]);
    assert!(log.contains("Scholar's Shore enters"), "{log}");
    let log = play(&["Scholar", "Island"], &["Island"]);
    assert!(log.contains("Island enters"), "{log}");
    let log = play(&["Scholar"], &["Island", "Island", "Island", "Island"]);
    assert!(!log.contains("Shore"), "{log}");
}

#[test]
fn pays_for_ward_with_more_than_mana() {
    let play = |life, hand: &[&str], theirs: &[&str]| turn(side(life, hand, &["Mountain"]), side(20, &[], theirs));
    let log = play(20, &["Doom"], &["Greedy Giant"]);
    assert!(!log.contains("casts"), "{log}");
    let log = play(20, &["Doom", "Old Champion"], &["Greedy Giant"]);
    assert!(log.contains("Greedy Giant goes to Graveyard"), "{log}");
    let log = play(20, &["Doom"], &["Bloody Giant"]);
    assert!(log.contains("Bloody Giant goes to Graveyard"), "{log}");
    for life in [2, 3] {
        let log = play(life, &["Doom"], &["Bloody Giant"]);
        assert!(!log.contains("casts"), "{log}");
    }
}

/// Only if the spell is worth it.
#[test]
fn pays_to_save_a_spell() {
    let boar = |tax: &str| {
        turn(
            side(20, &["Trampling Boar"], &["Forest"; 4]),
            side(20, &[tax], &["Island"]),
        )
    };
    let log = boar("Small Tax");
    assert!(log.contains("casts Small Tax"), "{log}");
    assert!(!log.contains("is countered"), "{log}");
    assert!(boar("Large Tax").contains("Trampling Boar is countered"));
}

/// Abilities, triggers, and cards that guard others.
#[test]
fn counts_ward_for_everything_that_aims() {
    let play = |hand: &[&str], mine: &[&str], theirs: &[&str]| turn(side(20, hand, mine), side(20, &[], theirs));
    let cannon = |n: usize| [vec!["Cannon"], vec!["Mountain"; n]].concat();
    let log = play(&[], &cannon(2), &["Guarded Giant"]);
    assert!(!log.contains("uses Cannon"), "{log}");
    let log = play(&[], &cannon(3), &["Guarded Giant"]);
    assert!(log.contains("Guarded Giant goes to Graveyard"), "{log}");
    let log = play(&["Assassin"], &["Mountain"], &["Guarded Giant", "Timber Bear"]);
    assert!(log.contains("Timber Bear goes to Graveyard"), "{log}");
    let log = play(&["Assassin"], &["Mountain"; 3], &["Guarded Giant", "Timber Bear"]);
    assert!(log.contains("Guarded Giant goes to Graveyard"), "{log}");
    let log = play(&["Doom"], &["Mountain"], &["Warden", "Stone Giant"]);
    assert!(!log.contains("casts"), "{log}");
    let log = play(&["Doom"], &["Mountain"; 2], &["Warden", "Stone Giant"]);
    assert!(log.contains("Stone Giant goes to Graveyard"), "{log}");
    let bolt = |n: usize| {
        turn(
            side(20, &["Ember Bolt"], &vec!["Mountain"; n]),
            side(2, &[], &["Warden"]),
        )
    };
    assert!(!bolt(1).contains("casts"));
    assert!(bolt(2).contains("Player 1 wins"));
}

/// Casts what it can while somebody attacks, and leaves the rest to the bot.
struct Warded(Box<dyn Agent>);
impl Agent for Warded {
    fn choose(&mut self, view: &PlayerView, d: &Decision) -> usize {
        let cast = d.options.iter().position(|c| matches!(c, Choice::Cast { .. }));
        cast.filter(|_| !view.combat.is_empty())
            .unwrap_or_else(|| self.0.choose(view, d))
    }
}

/// The greatest danger, not the first in the list.
#[test]
fn chooses_a_source_of_damage() {
    let attackers = ["Timber Bear", "Stone Giant", "Old Champion"];
    let log = first_turn(
        [side(20, &[], &attackers), side(20, &["Ward Off"], &["Plains"])],
        [Box::new(AllOut), Box::new(Warded(bot()))],
    );
    assert!(log.contains("5 damage to Player 2 is prevented"), "{log}");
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
    // Each copy has the ability, too.
    let log = turn(side(20, &[], &["Mirror Maker"]), side(20, &[], &[]));
    assert_eq!(log.matches("uses Mirror Maker").count(), 50, "{log}");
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
    // A random player can keep using a free ability for ages, so leave those out.
    let endless = ["Free Pump", "Mirror Maker"];
    let cards: Vec<&Arc<CardDef>> = db
        .iter()
        .map(|c| c.1)
        .filter(|c| !c.token && !endless.contains(&c.name.as_str()))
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
    let mut decks: Vec<rules_formats::Deck> = rules_cards::DECKS.iter().map(|d| d.1.parse().unwrap()).collect();
    decks.retain(|d| !d.commanders.is_empty());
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

/// What the cards of a hand are worth, for drafting.
#[test]
fn says_what_a_card_would_do() {
    let cards = ["Blot Out", "Stone Giant", "Sharpshooter", "Bannerman"];
    let hand: Vec<String> = cards.iter().map(|c| c.to_string()).collect();
    let seat = |hand, battlefield: Vec<&str>| SeatSetup {
        hand,
        battlefield: battlefield.into_iter().map(String::from).collect(),
        library: vec!["Mountain".into(); 10],
        ..SeatSetup::default()
    };
    let worth = |foe: Vec<&str>| {
        let seats = [seat(hand.clone(), vec!["Mountain"; 6]), seat(vec![], foe)];
        let g = Game::from_position(db(), GameConfig::default(), &seats, 1).unwrap();
        let view = g.view(PlayerId(0));
        let found = RuleBot::new(db()).worth(&view);
        let of = |i: usize| found.iter().find(|w| w.object == view.hand[i].id).map(|w| w.points);
        [of(0), of(1), of(2), of(3)]
    };
    let [blot, giant, shooter, plain] = worth(vec!["Bannerman"]);
    assert_eq!(blot, None, "there is no black mana");
    assert!(giant > shooter, "{giant:?} {shooter:?}");
    assert!(shooter > plain, "it also shoots something: {shooter:?} {plain:?}");
    let alone = worth(vec![]);
    assert!(alone[2] < shooter, "there is nothing to shoot: {alone:?}");
    assert_eq!(
        alone[1], giant,
        "what it costs and who is there doesn't matter to a plain creature"
    );
}
