//! Building blocks of the card format, tried out from set positions.

use rules_core::*;
use std::sync::Arc;

const CARDS: &str = r#"[
  {"name": "Mountain", "types": ["land"], "supertypes": ["basic"], "subtypes": ["Mountain"]},
  {"name": "Bear", "cost": "{1}{R}", "types": ["creature"], "power": 2, "toughness": 2},
  {"name": "Giant", "cost": "{4}{R}", "types": ["creature"], "power": 5, "toughness": 5, "abilities": [
    {"enters_with": {"counters": [["+1/+1", 1]]}}]},
  {"name": "Split Fire", "cost": "{R}", "types": ["instant"], "spell": {
    "targets": [{"what": "any_target", "max": 3, "divide": 3}], "effects": [{"damage_divided": 0}]}},
  {"name": "Shock", "cost": "{R}", "types": ["instant"], "spell": {
    "targets": [{"what": "any_target"}], "effects": [{"damage": {"amount": 2, "to": {"target": 0}}}]}},
  {"name": "Blink", "cost": "{R}", "types": ["instant"], "spell": {
    "targets": [{"what": {"permanent": {"type": "creature"}}}],
    "effects": [{"exile": {"target": 0}},
      {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"put_onto_battlefield": {"what": "last"}}]}}]}},
  {"name": "Mirror", "cost": "{R}", "types": ["creature"], "power": 0, "toughness": 0,
    "abilities": [{"enters_as_copy": {"type": "creature"}}]},
  {"name": "Twins", "cost": "{R}", "types": ["sorcery"], "spell": {
    "targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"create_copy": {"of": {"target": 0}, "count": 2}}]}},
  {"name": "Doubler", "cost": "{R}", "types": ["enchantment"], "abilities": [{"change_damage": {"to": "anything", "times": 2}}]},
  {"name": "Adder", "cost": "{R}", "types": ["enchantment"], "abilities": [{"change_damage": {"to": "anything", "plus": 1}}]},
  {"name": "Mend", "cost": "{R}", "types": ["instant"], "spell": {
    "targets": [{"what": {"permanent": {"type": "creature"}}}], "effects": [{"regenerate": {"target": 0}}]}},
  {"name": "Triumph", "cost": "{R}", "types": ["sorcery"], "spell": {"effects": ["win_game"]}}
]"#;

struct Table(Game);

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn table(hand: &[&str], mine: &[&str], theirs: &[&str]) -> Table {
    let mut db = CardDb::new();
    for c in serde_json::from_str::<Vec<CardDef>>(CARDS).unwrap() {
        db.add(c).unwrap();
    }
    let library = names(&["Mountain"; 10]);
    let seats = [
        SeatSetup {
            hand: names(hand),
            battlefield: names(mine),
            library: library.clone(),
            ..Default::default()
        },
        SeatSetup {
            battlefield: names(theirs),
            library,
            ..Default::default()
        },
    ];
    Table(Game::from_position(Arc::new(db), GameConfig::default(), &seats, 1).unwrap())
}

impl Table {
    fn find(&self, name: &str) -> Vec<ObjectId> {
        let g = &self.0;
        g.battlefield()
            .iter()
            .copied()
            .filter(|i| g.characteristics(*i).unwrap().name == name)
            .collect()
    }
    fn stats(&self, id: ObjectId) -> (i32, i32) {
        let c = self.0.characteristics(id).unwrap();
        (c.power.unwrap(), c.toughness.unwrap())
    }
    fn go(&mut self, c: Choice) {
        self.0
            .submit(&c)
            .unwrap_or_else(|e| panic!("{c:?}: {e}, {:?}", self.0.decision()));
    }
    fn cast(&mut self, name: &str) {
        let g = &self.0;
        let hand = &g.player(PlayerId(0)).hand;
        let id = *hand.iter().find(|i| g.name(**i) == name).unwrap();
        self.go(Choice::Cast(id));
    }
    fn pass_both(&mut self) {
        self.go(Choice::Pass);
        self.go(Choice::Pass);
    }
}

#[test]
fn divided_damage_gives_each_target_at_least_one() {
    let mut t = table(&["Split Fire"], &["Mountain"], &["Bear", "Giant"]);
    let (bear, giant) = (t.find("Bear")[0], t.find("Giant")[0]);
    t.cast("Split Fire");
    t.go(Choice::Target(Target::Object(bear)));
    t.go(Choice::Target(Target::Object(giant)));
    t.go(Choice::Done);
    // rule 601.2d: 1 or 2 for the first, the rest for the second.
    assert_eq!(t.0.decision().unwrap().options, [Choice::Number(1), Choice::Number(2)]);
    t.go(Choice::Number(2));
    t.go(Choice::AutoPay);
    t.pass_both();
    assert!(t.find("Bear").is_empty());
    assert_eq!(t.0.object(giant).unwrap().damage, 1);
}

#[test]
fn a_delayed_trigger_returns_a_new_object_at_the_end_step() {
    let mut t = table(&["Blink"], &["Mountain", "Giant"], &[]);
    let old = t.find("Giant")[0];
    t.cast("Blink");
    t.go(Choice::Target(Target::Object(old)));
    t.go(Choice::AutoPay);
    t.pass_both();
    assert!(t.find("Giant").is_empty());
    while t.0.step() != Step::End {
        let c = if t.0.decision().unwrap().options.contains(&Choice::Pass) {
            Choice::Pass
        } else {
            Choice::Done
        };
        t.go(c);
    }
    t.pass_both();
    let new = t.find("Giant")[0];
    assert_ne!(new, old); // rule 400.7
    assert_eq!(t.stats(new), (6, 6));
}

#[test]
fn a_copy_takes_printed_values_and_its_own_counters() {
    let mut t = table(&["Mirror"], &["Mountain"], &["Giant"]);
    let giant = t.find("Giant")[0];
    t.cast("Mirror");
    t.go(Choice::AutoPay);
    t.pass_both();
    t.go(Choice::Object(giant));
    let copy = *t.find("Giant").iter().find(|i| **i != giant).unwrap();
    // rule 707.5: the copied "enters with a counter" works for the copy.
    assert_eq!(t.stats(copy), (6, 6));
    assert_eq!(t.0.controller(copy), Some(PlayerId(0)));
}

#[test]
fn copying_nothing_leaves_the_printed_card() {
    let mut t = table(&["Mirror"], &["Mountain"], &["Giant"]);
    t.cast("Mirror");
    t.go(Choice::AutoPay);
    t.pass_both();
    t.go(Choice::Done);
    assert_eq!(t.0.player(PlayerId(0)).graveyard.len(), 1); // 0/0, rule 704.5f
}

#[test]
fn a_copied_card_is_itself_again_in_the_graveyard() {
    let mut t = table(&["Mirror", "Shock"], &["Mountain", "Mountain"], &["Bear"]);
    let bear = t.find("Bear")[0];
    t.cast("Mirror");
    t.go(Choice::AutoPay);
    t.pass_both();
    t.go(Choice::Object(bear));
    let copy = *t.find("Bear").iter().find(|i| **i != bear).unwrap();
    t.cast("Shock");
    t.go(Choice::Target(Target::Object(copy)));
    t.go(Choice::AutoPay);
    t.pass_both();
    let g = &t.0;
    let grave: Vec<String> = g.player(PlayerId(0)).graveyard.iter().map(|i| g.name(*i)).collect();
    assert_eq!(grave, ["Shock", "Mirror"]);
}

#[test]
fn token_copies_are_tokens() {
    let mut t = table(&["Twins"], &["Mountain", "Bear"], &[]);
    let bear = t.find("Bear")[0];
    t.cast("Twins");
    t.go(Choice::Target(Target::Object(bear)));
    t.go(Choice::AutoPay);
    t.pass_both();
    let tokens = t
        .find("Bear")
        .into_iter()
        .filter(|i| t.0.object(*i).unwrap().token)
        .count();
    assert_eq!((t.find("Bear").len(), tokens), (3, 2));
}

#[test]
fn the_view_shows_what_is_being_announced() {
    let mut t = table(&["Shock"], &["Mountain"], &["Bear"]);
    t.cast("Shock");
    let v = t.0.view(PlayerId(1));
    let a = v.announcing.clone().unwrap();
    assert_eq!((a.name.as_str(), a.card), ("Shock", t.0.db().find("Shock")));
    let text = serde_json::to_string(&v).unwrap();
    assert_eq!(serde_json::from_str::<PlayerView>(&text).unwrap(), v);
}

/// Casts Shock (2 damage) at player 2 and returns their life.
fn shock_with(mine: &[&str], first: Option<&str>) -> i32 {
    let mut all = vec!["Mountain"];
    all.extend(mine);
    let mut t = table(&["Shock"], &all, &[]);
    t.cast("Shock");
    t.go(Choice::Target(Target::Player(PlayerId(1))));
    t.go(Choice::AutoPay);
    t.pass_both();
    if let Some(name) = first {
        let d = t.0.decision().unwrap().clone();
        assert_eq!(d.player, PlayerId(1)); // the affected player chooses
        let texts: Vec<String> = d.options.iter().map(|c| t.0.describe(c)).collect();
        for (name, does) in [("Doubler", "twice as much"), ("Adder", "+1")] {
            let says =
                |s: &String| s.starts_with(&format!("Apply {name} #")) && s.ends_with(&format!(" first: {does}"));
            assert!(texts.iter().any(says), "{texts:?}");
        }
        let source = t.find(name)[0];
        let pick = d
            .options
            .iter()
            .position(|c| matches!(c, Choice::Replacement { source: s, .. } if *s == source));
        t.0.choose(pick.unwrap()).unwrap();
    }
    t.0.player(PlayerId(1)).life
}

#[test]
fn damage_replacements_apply_once_each_in_the_chosen_order() {
    // rule 614.5, 616.1
    assert_eq!(shock_with(&["Doubler", "Doubler"], None), 12);
    assert_eq!(shock_with(&["Doubler", "Adder"], Some("Doubler")), 15);
    assert_eq!(shock_with(&["Doubler", "Adder"], Some("Adder")), 14);
}

#[test]
fn regeneration_replaces_destruction() {
    let mut t = table(&["Mend", "Shock"], &["Mountain", "Mountain", "Bear"], &[]);
    let bear = t.find("Bear")[0];
    for spell in ["Mend", "Shock"] {
        t.cast(spell);
        t.go(Choice::Target(Target::Object(bear)));
        t.go(Choice::AutoPay);
        t.pass_both();
    }
    let o = t.0.object(bear).unwrap(); // rule 614.8
    assert_eq!((o.tapped, o.damage), (true, 0));
}

#[test]
fn an_effect_can_win_the_game() {
    let mut t = table(&["Triumph"], &["Mountain"], &[]);
    t.cast("Triumph");
    t.go(Choice::AutoPay);
    t.pass_both();
    assert_eq!(t.0.result(), Some(GameResult::Won(PlayerId(0))));
}

/// What nobody understands must not be skipped: the card would play wrongly.
#[test]
fn a_field_that_does_not_exist_is_refused() {
    let with = |effect: &str| {
        let card = format!(r#"{{"name": "A", "types": ["sorcery"], "spell": {{"effects": [{effect}]}}}}"#);
        serde_json::from_str::<CardDef>(&card)
            .map(|_| ())
            .map_err(|e| e.to_string())
    };
    for right in [
        r#"{"draw": {"count": 2}}"#,
        r#"{"flip_coins": {"count": 1, "win": [{"draw": {}}]}}"#,
        r#"{"destroy": {"each": {"all": [{"type": "land"}]}}}"#,
        r#"{"modify": {"what": "this", "gives": [{"add_keyword": "haste"}]}}"#,
    ] {
        assert_eq!(with(right), Ok(()), "{right}");
    }
    for wrong in [
        r#"{"draw": {"number": 2}}"#,
        r#"{"flip_coins": {"count": 1, "wins": [{"draw": {}}]}}"#,
        r#"{"pick": {"from": {"top_cards": {"counts": 2}}}}"#,
        r#"{"pick": {"from": {"top_cards": {"count": 2}}, "optional": true}}"#,
        r#"{"later": {"when": {"deals_damage": {"from": "this"}}, "do": []}}"#,
    ] {
        let said = with(wrong).expect_err(wrong);
        assert!(said.contains("unknown field"), "{wrong}: {said}");
    }
}
