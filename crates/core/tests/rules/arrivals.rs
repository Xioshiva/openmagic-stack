//! Choices for permanents that enter, mixed with effects that change them, with
//! copies, Auras and players who leave (rules 303.4, 607, 614.12, 707.6).

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn as_enters(effects: Json) -> Json {
    json!({ "as_enters": effects })
}
fn enchantment(name: &str, abilities: Json) -> Json {
    card(name, json!({"types": ["enchantment"], "abilities": abilities}))
}
fn colored(name: &str, color: &str) -> Json {
    with(creature(name, 2, 2), json!({"colors": [color]}))
}
/// "As this enters, choose a color. This has protection from the chosen color."
fn voice() -> Json {
    with(
        creature("Voice", 2, 2),
        json!({"abilities": [
            as_enters(json!([{"choose": {"what": "color"}}])),
            {"static": {"affects": "this", "gives": [{"add_keyword": {"protection": {"chosen": "color"}}}]}}
        ]}),
    )
}
/// "As this enters, you may pay 2 life. If you don't, it enters tapped."
fn spring() -> Json {
    json!({"name": "Spring", "types": ["land"], "abilities": [as_enters(json!([
        {"pay": {"cost": [{"pay_life": 2}], "else": [{"enter": {"tapped": true}}]}}
    ]))]})
}
fn begin(t: &mut Table, name: &str, targets: &[Target]) {
    t.cast(A, name, targets);
    t.resolve();
}
fn play_land(t: &mut Table, name: &str) {
    let id = in_hand(t, name);
    t.submit(Choice::PlayLand(id));
}
fn in_hand(t: &Table, name: &str) -> ObjectId {
    let p = t.player_to_act();
    t.game.view(p).hand.iter().find(|c| c.now.name == name).unwrap().id
}
fn object(t: &Table, name: &str) -> Choice {
    Choice::Object(t.on_field(name))
}
/// Whether the only creature is protected from red and from blue spells.
fn protected(t: &Table) -> (bool, bool) {
    (!t.castable("Red"), !t.castable("Blue"))
}
/// A spell with a creature as its target.
fn zap(name: &str, color: &str) -> Json {
    let zap = instant(name, &[a_creature()], json!([{"tap": {"target": 0}}]));
    with(zap, json!({"colors": [color]}))
}

// ---- Which abilities count as it enters ----

/// Rule 614.12: the abilities count that it would have on the battlefield. A
/// land that is only a Mountain there does not ask for life.
#[test]
fn a_land_that_loses_its_question() {
    let moon = enchantment(
        "Moon",
        json!([{"static": {"affects": {"type": "land"}, "gives": [{"set_land_types": ["Mountain"]}]}}]),
    );
    let mut t = game(vec![moon, spring()])
        .field(B, &["Moon"])
        .hand(A, &["Spring"])
        .start();
    play_land(&mut t, "Spring");
    assert_eq!(t.asked(), "priority");
    assert!(!t.object("Spring").tapped && t.life(A) == 20);
}

/// Rule 614.12: creatures without abilities have nothing to choose. When the
/// abilities come back later, the choice is undefined (rule 607.5a).
#[test]
fn a_creature_that_loses_its_question() {
    let hush = enchantment(
        "Hush",
        json!([{"static": {"affects": {"type": "creature"}, "gives": ["lose_all_abilities"]}}]),
    );
    let end = instant(
        "End",
        &[json!({"permanent": {"type": "enchantment"}})],
        json!([{"destroy": {"target": 0}}]),
    );
    let mut t = game(vec![hush, end, voice()])
        .field(A, &["Hush"])
        .hand(A, &["Voice", "End"])
        .start();
    t.cast_and_resolve(A, "Voice", &[]);
    let hush = t.target("Hush");
    t.cast_and_resolve(A, "End", &[hush]);
    assert!(t.now("Voice").keywords.is_empty(), "nothing was chosen");
}

/// Losing the abilities for a turn does not lose the choice.
#[test]
fn a_choice_that_waits() {
    let hush = instant(
        "Hush",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["lose_all_abilities"]}}]),
    );
    let mut t = game(vec![hush, voice(), zap("Red", "R"), zap("Blue", "U")])
        .hand(A, &["Voice", "Hush", "Red", "Blue"])
        .start();
    begin(&mut t, "Voice", &[]);
    t.submit(Choice::Color(Color::R));
    assert_eq!(protected(&t), (true, false));
    let voice = t.target("Voice");
    t.cast_and_resolve(A, "Hush", &[voice]);
    assert!(protected(&t) == (false, false));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(protected(&t).0);
}

/// Rules 400.7, 607.2d: a permanent that leaves and returns is a new object, so
/// it asks again and forgets what was chosen.
#[test]
fn a_new_object_asks_again() {
    let blink = instant(
        "Blink",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let mut t = game(vec![blink, voice(), zap("Red", "R"), zap("Blue", "U")])
        .hand(A, &["Voice", "Blink", "Red", "Blue"])
        .start();
    begin(&mut t, "Voice", &[]);
    t.submit(Choice::Color(Color::R));
    let voice = t.target("Voice");
    begin(&mut t, "Blink", &[voice]);
    assert_eq!(t.asked(), "choose");
    t.submit(Choice::Color(Color::U));
    assert_eq!(protected(&t), (false, true));
}

// ---- Choices and copies ----

/// Rule 607.5a, both cases of the second example: a permanent that becomes a
/// copy later has made no choice for the abilities it copies, even if it made
/// one for its own. Its own choice counts again afterwards.
#[test]
fn a_choice_for_other_abilities() {
    let shift = instant(
        "Shift",
        &[a_creature(), a_creature()],
        json!([{"become_copy": {"what": {"target": 0}, "of": {"target": 1}, "until": "end_of_turn"}}]),
    );
    let banner = with(
        creature("Banner", 1, 1),
        json!({"abilities": [
            as_enters(json!([{"choose": {"what": "color"}}])),
            {"static": {"affects": {"all": [{"type": "creature"}, {"chosen": "color"}]}, "gives": [{"add_pt": [5, 5]}]}}
        ]}),
    );
    let herald = with(banner.clone(), json!({"name": "Herald"}));
    let mut t = game(vec![shift, banner, herald, colored("Red", "R"), colored("Blue", "U")])
        .field(A, &["Red", "Blue"])
        .hand(A, &["Banner", "Herald", "Shift"])
        .start();
    begin(&mut t, "Banner", &[]);
    t.submit(Choice::Color(Color::R));
    begin(&mut t, "Herald", &[]);
    t.submit(Choice::Color(Color::U));
    assert_eq!((t.pt("Red"), t.pt("Blue")), ((7, 7), (7, 7)));
    let (banner, herald) = (t.target("Banner"), t.target("Herald"));
    t.cast_and_resolve(A, "Shift", &[banner, herald]);
    assert_eq!((t.pt("Red"), t.pt("Blue")), ((2, 2), (7, 7)));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!((t.pt("Red"), t.pt("Blue")), ((7, 7), (7, 7)));
}

/// Rule 707.10: what is chosen on resolution is chosen for each copy.
#[test]
fn a_copy_of_a_spell_chooses_for_itself() {
    let dye = instant(
        "Dye",
        &[a_creature()],
        json!([{"choose": {"what": "color"}}, {"modify": {"what": {"target": 0}, "gives": [{"chosen": "add_color"}]}}]),
    );
    let echo = instant(
        "Echo",
        &[json!({"spell": "any"})],
        json!([{"copy_spell": {"what": {"target": 0}, "count": 2}}]),
    );
    let mut t = game(vec![dye, echo, creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Dye", "Echo"])
        .start();
    let bear = t.target("Bear");
    t.cast(A, "Dye", &[bear]);
    let dye = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Echo", &[dye]);
    t.resolve();
    for c in [Color::R, Color::U, Color::G] {
        t.resolve();
        t.submit(Choice::Color(c));
    }
    assert_eq!(t.now("Bear").colors, [Color::R, Color::U, Color::G].into());
}

/// Rules 201.2, 707.2, 708.2: a chosen name finds copies, but no face-down
/// permanent. Rule 702.73a: a changeling has the chosen type.
#[test]
fn names_and_types_of_strange_creatures() {
    let ban = enchantment(
        "Ban",
        json!([
            as_enters(json!([{"choose": {"what": {"name": {"type": "creature"}}}}])),
            {"static": {"affects": {"chosen": "name"}, "gives": [{"add_pt": [-1, -1]}]}}
        ]),
    );
    let banner = enchantment(
        "Banner",
        json!([
            as_enters(json!([{"choose": {"what": "creature_type"}}])),
            {"static": {"affects": {"all": [{"type": "creature"}, {"chosen": "creature_type"}]}, "gives": [{"add_pt": [3, 3]}]}}
        ]),
    );
    let bear = with(
        creature("Bear", 4, 4),
        json!({"keywords": [{"morph": "{3}"}], "subtypes": ["Bear"]}),
    );
    let mirror = with(
        creature("Mirror", 0, 1),
        json!({"abilities": [{"enters_as_copy": {"type": "creature"}}]}),
    );
    let any = with(
        creature("Anyone", 1, 1),
        json!({"abilities": [{"static": {"affects": "this", "gives": ["every_creature_type"]}}]}),
    );
    let hide = instant("Hide", &[a_creature()], json!([{"turn_face_down": {"target": 0}}]));
    let mut t = game(vec![ban, banner, bear, mirror, any, hide])
        .field(A, &["Bear", "Anyone"])
        .hand(A, &["Ban", "Mirror", "Banner", "Hide"])
        .start();
    let original = t.target("Bear");
    begin(&mut t, "Mirror", &[]);
    t.submit(Choice::Object(original.object().unwrap()));
    begin(&mut t, "Ban", &[]);
    t.submit(Choice::Word("Bear".into()));
    t.cast_and_resolve(A, "Hide", &[original]);
    begin(&mut t, "Banner", &[]);
    t.submit(Choice::Word("Bear".into()));
    let mut all: Vec<_> = t
        .game
        .battlefield()
        .iter()
        .map(|id| t.game.characteristics(*id).unwrap())
        .collect();
    all.retain(|c| c.is(CardType::Creature));
    let mut sizes: Vec<_> = all.iter().map(|c| (c.name.as_str(), c.power.unwrap())).collect();
    sizes.sort();
    assert_eq!(sizes, [("", 2), ("Anyone", 4), ("Bear", 6)]);
}

// ---- Protection from what was chosen ----

/// Rules 303.4c, 702.16c: an Aura of the chosen colour falls off, Equipment
/// comes loose, and others stay.
#[test]
fn what_is_attached_to_a_protected_creature() {
    let ward = instant(
        "Ward",
        &[a_creature()],
        json!([
            {"choose": {"what": "color"}},
            {"modify": {"what": {"target": 0}, "gives": [{"add_keyword": {"protection": {"chosen": "color"}}}]}}
        ]),
    );
    let aura = |name: &str, color: &str| {
        json!({"name": name, "cost": "{0}", "types": ["enchantment"], "subtypes": ["Aura"], "colors": [color],
            "enchant": {"type": "creature"}})
    };
    let mut t = game(vec![ward, aura("Red", "R"), aura("Blue", "U"), creature("Bear", 2, 2)])
        .field(A, &["Bear"])
        .hand(A, &["Red", "Blue", "Ward"])
        .start();
    let bear = t.target("Bear");
    t.cast_and_resolve(A, "Red", &[bear]);
    t.cast_and_resolve(A, "Blue", &[bear]);
    begin(&mut t, "Ward", &[bear]);
    t.submit(Choice::Color(Color::R));
    assert!(t.in_graveyard(A, "Red") && t.lives("Blue"));
}

// ---- Auras that are not cast ----

fn aura(name: &str, enchant: Json, more: Json) -> Json {
    let base = json!({"name": name, "cost": "{0}", "types": ["enchantment"], "subtypes": ["Aura"], "colors": ["R"],
        "enchant": enchant});
    with(base, more)
}
/// Puts everything from graveyards onto the battlefield under your control.
fn rise() -> Json {
    instant(
        "Rise",
        &[],
        json!([{"put_onto_battlefield": {"what": {"cards_in": {"zone": "graveyard", "who": "each_player", "filter": "any"}}, "yours": true}}]),
    )
}

/// Rules 303.4f, 303.4g: an Aura cannot enchant what enters at the same time.
#[test]
fn an_aura_and_a_creature_together() {
    let dig = instant("Dig", &[], json!([{"mill": {"count": 2}}]));
    for other in [true, false] {
        let field: &[&str] = if other { &["Ox"] } else { &[] };
        let cards = vec![
            rise(),
            dig.clone(),
            aura("Wings", json!({"type": "creature"}), json!({})),
            creature("Bear", 2, 2),
            creature("Ox", 2, 4),
        ];
        let mut t = game(cards)
            .on_top(A, &["Wings", "Bear"])
            .hand(A, &["Dig", "Rise"])
            .field(B, field)
            .start();
        t.cast_and_resolve(A, "Dig", &[]);
        t.cast_and_resolve(A, "Rise", &[]);
        assert!(t.lives("Bear"));
        assert_eq!((t.lives("Wings"), t.in_graveyard(A, "Wings")), (other, !other));
        if other {
            assert_eq!(t.object("Wings").attached_to, Some(t.on_field("Ox")));
        }
    }
}

/// Rule 303.4f: the player who gets the Aura chooses. Its enchant ability is
/// read from that side, hexproof does not matter, and protection does.
#[test]
fn an_aura_from_an_opponent() {
    let safe = with(
        creature("Safe", 1, 1),
        json!({"keywords": [{"protection": {"color": "R"}}]}),
    );
    let sly = with(creature("Sly", 1, 1), json!({"keywords": ["hexproof"]}));
    let dig = instant("Dig", &[], json!([{"mill": {"count": 1}}]));
    for (enchant, options) in [
        (json!({"type": "creature"}), vec!["Bear", "Ox", "Sly"]),
        (
            json!({"all": [{"type": "creature"}, {"controller": "you"}]}),
            vec!["Bear", "Ox"],
        ),
        (
            json!({"all": [{"type": "creature"}, {"controller": "opponent"}]}),
            vec!["Sly"],
        ),
    ] {
        let mut t = game(vec![
            rise(),
            dig.clone(),
            safe.clone(),
            sly.clone(),
            aura("Wings", enchant, json!({})),
            creature("Bear", 2, 2),
            creature("Ox", 2, 4),
        ])
        .on_top(B, &["Wings"])
        .hand(B, &["Dig"])
        .hand(A, &["Rise"])
        .field(A, &["Bear", "Ox", "Safe"])
        .field(B, &["Sly", "Safe"])
        .start();
        t.cast_and_resolve(B, "Dig", &[]);
        begin(&mut t, "Rise", &[]);
        if options.len() > 1 {
            assert_eq!(t.player_to_act(), A);
            let found: Vec<_> = t.options().to_vec();
            let wanted: Vec<_> = options.iter().map(|n| object(&t, n)).collect();
            assert_eq!(found, wanted);
            t.submit(found[0].clone());
        }
        assert_eq!(t.object("Wings").attached_to, Some(t.on_field(options[0])));
        assert_eq!(t.now("Wings").controller, A);
    }
}

/// Rules 303.4f, 303.4g: a token that is a copy of an Aura. Without anything
/// to enchant it is not created, so nothing triggers.
#[test]
fn a_token_of_an_aura() {
    let twin = instant(
        "Twin",
        &[json!({"permanent": {"type": "enchantment"}})],
        json!([{"create_copy": {"of": {"target": 0}}}]),
    );
    let bell = enchantment(
        "Bell",
        json!([trigger(json!({"enters": "any"}), json!([{"gain_life": {"amount": 1}}]))]),
    );
    let wings = aura(
        "Wings",
        json!({"all": [{"type": "creature"}, {"controller": "you"}]}),
        json!({}),
    );
    for field in [&["Bell", "Bear"][..], &["Bell"][..]] {
        let mut t = game(vec![twin.clone(), bell.clone(), wings.clone(), creature("Bear", 2, 2)])
            .field(A, field)
            .field(B, &["Bear"])
            .hand(B, &["Wings"])
            .hand(A, &["Twin"])
            .start();
        let theirs = *t.all_on_field("Bear").last().unwrap();
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast_and_resolve(B, "Wings", &[Target::Object(theirs)]);
        let life = t.life(A);
        let wings = t.target("Wings");
        t.cast_and_resolve(A, "Twin", &[wings]);
        let made = t.all_on_field("Wings").len() - 1;
        assert_eq!(made, field.len() - 1);
        assert_eq!(t.life(A), life + made as i32);
    }
}

/// Rules 303.4f, 303.4g, 707.5: an enchantment that enters as a copy of an
/// Aura. It was no Aura spell, so its controller chooses now, and without a
/// legal choice it goes to the graveyard.
#[test]
fn entering_as_a_copy_of_an_aura() {
    let shape = enchantment("Shape", json!([{"enters_as_copy": {"type": "enchantment"}}]));
    let wings = aura(
        "Wings",
        json!({"all": [{"type": "creature"}, {"controller": "you"}]}),
        json!({"abilities": [{"static": {"affects": "host", "gives": [{"add_pt": [1, 1]}]}}]}),
    );
    for mine in [&["Bear"][..], &[]] {
        let mut t = game(vec![
            shape.clone(),
            wings.clone(),
            creature("Bear", 2, 2),
            creature("Ox", 2, 4),
        ])
        .field(A, mine)
        .field(B, &["Ox"])
        .hand(B, &["Wings"])
        .hand(A, &["Shape"])
        .start();
        t.go_to_turn(2, Step::PrecombatMain);
        let ox = t.target("Ox");
        t.cast_and_resolve(B, "Wings", &[ox]);
        t.go_to_turn(3, Step::PrecombatMain);
        begin(&mut t, "Shape", &[]);
        let wings = object(&t, "Wings");
        t.submit(wings);
        if mine.is_empty() {
            assert!(t.in_graveyard(A, "Shape"));
        } else {
            assert_eq!(t.pt("Bear"), (3, 3));
            assert_eq!(t.all_on_field("Wings").len(), 2);
        }
        assert_eq!(t.pt("Ox"), (3, 5));
    }
}

// ---- Paying as it enters ----

/// Rule 119.4: exactly as much life as you have can be paid, and then the game
/// is lost.
#[test]
fn paying_the_last_life_for_a_land() {
    let mut t = game(vec![spring()]).hand(A, &["Spring"]).life(A, 2).start();
    play_land(&mut t, "Spring");
    t.submit(Choice::Yes);
    assert_eq!(t.game.result(), Some(GameResult::Won(B)));
}

/// Rule 614.12b: two that enter together cannot both be paid for with the same
/// life. Rule 614.12a: both are asked about before either is there.
#[test]
fn paying_for_two_lands_together() {
    let bring = instant(
        "Bring",
        &[],
        json!([{"put_onto_battlefield": {"what": {"cards_in": {"zone": "hand", "who": "you", "filter": {"type": "land"}}}}}]),
    );
    for (life, asked) in [(4, 2), (3, 1)] {
        let mut t = game(vec![spring(), bring.clone()])
            .hand(A, &["Bring", "Spring", "Spring"])
            .life(A, life)
            .start();
        begin(&mut t, "Bring", &[]);
        for _ in 0..asked {
            assert!(t.options().contains(&Choice::Yes) && !t.lives("Spring"));
            t.submit(Choice::Yes);
        }
        if life == 4 {
            continue;
        }
        let tapped = t.all_on_field("Spring");
        let tapped = tapped.iter().filter(|id| t.game.object(**id).unwrap().tapped).count();
        assert_eq!((tapped, t.life(A)), (1, 1));
    }
}

/// Rules 603.6a, 614.12, 614.13: what is sacrificed as it enters is gone before
/// it is there, so its own ability does not see it.
#[test]
fn a_sacrifice_as_it_enters() {
    let ghoul = with(
        creature("Ghoul", 2, 2),
        json!({"abilities": [
            as_enters(json!([{"pay": {"cost": [{"sacrifice": {"what": {"type": "creature"}}}],
                "then": [{"enter": {"counters": [["+1/+1", 2]]}}],
                "else": [{"enter": {"instead": "graveyard"}}]}}])),
            trigger(json!({"dies": {"type": "creature"}}), json!([{"gain_life": {"amount": 1}}])),
        ]}),
    );
    let twice = enchantment("Twice", json!([{"change_counters": {"on": "any", "times": 2}}]));
    let mut t = game(vec![ghoul, twice, creature("Bear", 2, 2)])
        .field(A, &["Bear", "Twice"])
        .hand(A, &["Ghoul", "Ghoul"])
        .start();
    begin(&mut t, "Ghoul", &[]);
    t.submit(Choice::Yes);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.pt("Ghoul"), t.life(A), t.lives("Bear")), ((6, 6), 20, false));
    // The second one may take the first, which sees itself die.
    begin(&mut t, "Ghoul", &[]);
    t.submit(Choice::Yes);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.pt("Ghoul"), t.life(A)), ((6, 6), 21));
}

/// Rules 107.3m, 614.12: X is what was paid, and 0 if it was not cast.
#[test]
fn a_number_up_to_x() {
    let tide = with(
        creature("Tide", 1, 1),
        json!({"cost": "{X}", "abilities": [as_enters(json!([
            {"choose": {"what": {"number": [0, "x"]}}},
            {"enter": {"counters": [["+1/+1", "chosen_number"]]}}
        ]))]}),
    );
    let blink = instant(
        "Blink",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    );
    let rock = mana_rock("Rock", "{C}");
    let mut t = game(vec![tide, blink, rock])
        .field(A, &["Rock", "Rock"])
        .hand(A, &["Tide", "Blink"])
        .start();
    let id = in_hand(&t, "Tide");
    t.submit(Choice::Cast(id));
    t.submit(Choice::Number(2));
    t.submit(Choice::AutoPay);
    t.resolve();
    assert_eq!(t.options(), [0, 1, 2].map(Choice::Number));
    t.submit(Choice::Number(2));
    assert_eq!(t.pt("Tide"), (3, 3));
    let tide = t.target("Tide");
    t.cast_and_resolve(A, "Blink", &[tide]);
    assert_eq!(t.pt("Tide"), (1, 1));
}

// ---- Players who leave ----

/// Rule 800.4: a chosen player who has left the game loses nothing more, and
/// nobody else takes the place.
#[test]
fn the_chosen_player_leaves() {
    let curse = enchantment(
        "Curse",
        json!([
            as_enters(json!([{"choose": {"what": {"player": "each_opponent"}}}])),
            trigger(
                json!({"step_begins": {"step": "upkeep", "whose": "any"}}),
                json!([
                {"lose_life": {"who": "chosen_player", "amount": 1}}, {"gain_life": {"amount": 1}}])
            ),
        ]),
    );
    let mut t = game(vec![curse]).players(3).hand(A, &["Curse"]).start();
    begin(&mut t, "Curse", &[]);
    t.submit(Choice::Player(C));
    t.go_to_turn(2, Step::Draw);
    assert_eq!([A, B, C].map(|p| t.life(p)), [21, 20, 19]);
    t.leave(C);
    t.go_to_turn(3, Step::Draw);
    assert_eq!([A, B].map(|p| t.life(p)), [22, 20]);
}

/// Rule 800.4a: the one who has to choose leaves the game in the middle of it.
#[test]
fn leaving_while_choosing() {
    let mut t = game(vec![voice()]).players(3).hand(A, &["Voice"]).start();
    begin(&mut t, "Voice", &[]);
    assert_eq!(t.asked(), "choose");
    t.leave(A);
    assert!(!t.lives("Voice"));
    assert_eq!(t.player_to_act(), B);
    t.go_to_turn(3, Step::Upkeep);
}

/// "As long as this card is in your graveyard, each creature you control enters
/// with an additional +1/+1 counter" (rule 113.6b), and then it returns itself.
#[test]
fn a_card_that_helps_from_the_graveyard_returns() {
    let ghost = with(
        creature("Ghost", 5, 5),
        json!({"abilities": [{"in": {"zone": "graveyard", "ability": {"static": {
            "affects": {"all": [{"type": "creature"}, {"controller": "you"}]},
            "gives": [{"enters_with": {"counters": [["+1/+1", 1]]}}]}}}}]}),
    );
    let rise = instant(
        "Rise",
        &[json!({"card_in": {"zone": "graveyard", "filter": {"type": "creature"}}})],
        json!([{"put_onto_battlefield": {"what": {"target": 0}}}]),
    );
    let kill = instant("Kill", &[a_creature()], json!([{"destroy": {"target": 0}}]));
    let mut t = game(vec![ghost, rise, kill, creature("Bear", 2, 2)])
        .field(A, &["Ghost"])
        .hand(A, &["Kill", "Bear", "Rise", "Bear"])
        .start();
    let it = t.target("Ghost");
    t.cast_and_resolve(A, "Kill", &[it]);
    t.cast_and_resolve(A, "Bear", &[]);
    assert_eq!(t.pt("Bear"), (3, 3));
    let grave = &t.game.player(A).graveyard;
    let it = grave.iter().find(|id| t.game.name(**id) == "Ghost").unwrap();
    let it = Target::Object(*it);
    t.cast_and_resolve(A, "Rise", &[it]);
    assert!(t.lives("Ghost"));
}

/// Rules 508.4, 702.49c, 603.6a: a creature that is put onto the battlefield attacking is
/// attacking as it enters, so "when this enters, if it's attacking" triggers. Nothing
/// attacked, as it wasn't declared.
#[test]
#[ignore = "engine: it is not attacking yet when it is checked what triggers"]
fn it_enters_attacking() {
    let ninja = with(
        creature("Ninja", 1, 1),
        json!({"keywords": [{"ninjutsu": "{0}"}], "abilities": [
            {"triggered": {"when": {"enters": "this"}, "if": {"matches": ["this", "attacking"]}, "do": {"effects": [{"gain_life": {"amount": 1}}]}}},
            trigger(json!({"attacks": "this"}), json!([{"gain_life": {"amount": 100}}]))
        ]}),
    );
    let cards = vec![
        ninja,
        creature("Bear", 2, 2),
        creature("Ox", 2, 4),
        instant(
            "Join",
            &[],
            json!([{"put_onto_battlefield": {"what": {"cards_in": {"zone": "hand", "who": "you", "filter": {"type": "creature"}}}, "tapped": true, "attacking": true}}]),
        ),
    ];
    for way in ["ninjutsu", "Join"] {
        let mut t = game(cards.clone())
            .field(A, &["Bear", "Ox"])
            .hand(A, &["Ninja", "Join"])
            .start();
        t.to(Step::PrecombatMain);
        t.attack(&["Bear", "Ox"]);
        t.to(Step::DeclareBlockers);
        t.give_priority(A);
        if way == "Join" {
            t.cast(A, "Join", &[]);
        } else {
            let (bear, ninja) = (t.on_field("Bear"), t.in_hand(A, "Ninja"));
            let c = t.activations_of(ninja)[0].clone();
            t.submit(c);
            t.submit(Choice::Object(bear));
        }
        t.until(|t| t.has_priority());
        t.resolve_all();
        t.to(Step::PostcombatMain);
        assert_eq!(t.life(B), if way == "Join" { 15 } else { 17 }, "{way}");
        assert_eq!(t.life(A), 21, "{way}");
    }
}
