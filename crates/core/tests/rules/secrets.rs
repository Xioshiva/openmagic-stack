//! Face-down cards, mixed with older rules.

use crate::commander::{kill, legend};
use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};

fn gain(n: i32) -> Json {
    json!([{"gain_life": {"amount": n}}])
}
/// A 4/4 with flying and a morph cost of {0}.
fn owl() -> Json {
    with(
        creature("Owl", 4, 4),
        json!({"cost": "{8}", "keywords": ["flying", {"morph": "{0}"}]}),
    )
}
fn mask() -> Json {
    instant("Mask", &[a_creature()], json!([{"turn_face_down": {"target": 0}}]))
}
fn unmask() -> Json {
    instant(
        "Unmask",
        &[json!({"permanent": "face_down"})],
        json!([{"turn_face_up": {"target": 0}}]),
    )
}
/// Manifests the top card of the library.
fn show() -> Json {
    instant(
        "Show",
        &[],
        json!([{"manifest": {"what": {"top_cards": {"count": 1}}}}]),
    )
}
fn blink() -> Json {
    instant(
        "Blink",
        &[a_creature()],
        json!([{"exile": {"target": 0}}, {"put_onto_battlefield": {"what": "last"}}]),
    )
}
fn law(name: &str, affects: Json, gives: Json) -> Json {
    card(
        name,
        json!({"types": ["enchantment"], "abilities": [{"static": {"affects": affects, "gives": gives}}]}),
    )
}
fn hidden(t: &Table) -> Vec<ObjectId> {
    let down = |id: &ObjectId| t.game.object(*id).unwrap().face_down.is_some();
    t.game.battlefield().iter().copied().filter(down).collect()
}
fn only_hidden(t: &Table) -> ObjectId {
    let all = hidden(t);
    assert_eq!(all.len(), 1, "face-down permanents");
    all[0]
}
/// The special actions that the player with priority could take, with their costs.
fn specials(t: &Table) -> Vec<(Choice, String)> {
    let special = |c: &Choice| match c {
        Choice::Special { cost, .. } => Some((c.clone(), cost.to_string())),
        _ => None,
    };
    t.options().iter().filter_map(special).collect()
}
/// Takes the only special action and pays for it.
fn take_special(t: &mut Table) {
    let all = specials(t);
    assert_eq!(all.len(), 1, "{all:?}");
    t.submit(all[0].0.clone());
    while matches!(t.kind(), DecisionKind::PayMana { .. }) {
        t.submit(Choice::AutoPay);
    }
}
fn chars(t: &Table, id: ObjectId) -> &Characteristics {
    t.game.characteristics(id).unwrap()
}
fn is_down(t: &Table, id: ObjectId) -> bool {
    t.game.object(id).unwrap().face_down.is_some()
}
fn damage(t: &Table, id: ObjectId) -> u32 {
    t.game.object(id).unwrap().damage
}

// ---- Who may do what ----

/// Rules 708.5, 702.37e: whoever controls a face-down creature may look at it
/// and turn it up. The player who had it before may not.
#[test]
fn stealing_a_face_down_creature() {
    let take = instant(
        "Take",
        &[a_creature()],
        json!([{"modify": {"what": {"target": 0}, "gives": ["gain_control"], "until": "forever"}}]),
    );
    let mut t = game(vec![owl(), mask(), take])
        .players(3)
        .field(A, &["Owl"])
        .hand(A, &["Mask"])
        .hand(B, &["Take"])
        .start();
    let id = t.on_field("Owl");
    t.cast_and_resolve(A, "Mask", &[Target::Object(id)]);
    let knows = |t: &Table, p| t.game.view(p).card(id).unwrap().secret.is_some();
    assert_eq!([A, B, C].map(|p| knows(&t, p)), [true, false, false]);
    t.cast_and_resolve(B, "Take", &[Target::Object(id)]);
    assert_eq!([A, B, C].map(|p| knows(&t, p)), [false, true, false]);
    t.give_priority(A);
    assert!(specials(&t).is_empty());
    t.give_priority(B);
    take_special(&mut t);
    assert_eq!((t.on_field("Owl"), t.now("Owl").controller), (id, B));
}

/// Rule 702.37e: a card whose morph would be gone if it were face up cannot be
/// turned up that way. A manifested creature card can, for its mana cost is
/// what counts (rule 701.40b).
#[test]
fn no_morph_among_creatures_without_abilities() {
    let hush = law("Hush", json!({"type": "creature"}), json!(["lose_all_abilities"]));
    let mut t = game(vec![owl(), mask(), hush, show(), creature("Ogre", 3, 3)])
        .field(A, &["Owl"])
        .hand(A, &["Mask", "Hush", "Show"])
        .on_top(A, &["Ogre"])
        .start();
    t.cast_and_resolve(A, "Mask", &[t.target("Owl")]);
    assert_eq!(specials(&t).len(), 1);
    t.cast_and_resolve(A, "Hush", &[]);
    assert_eq!(specials(&t).len(), 0, "it would have no morph");
    t.cast_and_resolve(A, "Show", &[]);
    take_special(&mut t);
    assert!(t.lives("Ogre"));
}

/// Rules 701.40b, 708.10: whether a manifested permanent can be turned up, and
/// for what, depends on the card, also when it is a copy of something else.
#[test]
fn a_manifested_card_that_becomes_a_copy() {
    let shape = instant(
        "Shape",
        &[a_creature(), a_creature()],
        json!([{"become_copy": {"what": {"target": 0}, "of": {"target": 1}, "until": "forever"}}]),
    );
    let mut t = game(vec![
        show(),
        shape,
        with(creature("Ogre", 3, 3), json!({"cost": "{1}"})),
        with(creature("Bear", 2, 2), json!({"cost": "{2}", "keywords": ["trample"]})),
        mana_rock("Rock", "{C}{C}{C}"),
    ])
    .field(A, &["Bear", "Rock"])
    .hand(A, &["Show", "Shape"])
    .on_top(A, &["Ogre"])
    .start();
    t.cast_and_resolve(A, "Show", &[]);
    let id = only_hidden(&t);
    assert_eq!(specials(&t)[0].1, "{1}");
    t.cast_and_resolve(A, "Shape", &[Target::Object(id), t.target("Bear")]);
    assert!(is_down(&t, id) && !chars(&t, id).has(&Keyword::Trample));
    assert_eq!(specials(&t)[0].1, "{1}", "the cost of the Ogre");
    take_special(&mut t);
    assert_eq!(chars(&t, id).name, "Bear");
}

/// Rule 701.40g: a permanent whose card is an instant stays face down, even if
/// it has become a copy of a creature.
#[test]
fn a_manifested_instant_that_becomes_a_copy() {
    let shape = instant(
        "Shape",
        &[a_creature(), a_creature()],
        json!([{"become_copy": {"what": {"target": 0}, "of": {"target": 1}, "until": "forever"}}]),
    );
    let mut t = game(vec![
        show(),
        shape,
        unmask(),
        instant("Zap", &[], gain(1)),
        creature("Bear", 2, 2),
    ])
    .field(A, &["Bear"])
    .hand(A, &["Show", "Shape", "Unmask"])
    .on_top(A, &["Zap"])
    .start();
    t.cast_and_resolve(A, "Show", &[]);
    let id = only_hidden(&t);
    t.cast_and_resolve(A, "Shape", &[Target::Object(id), t.target("Bear")]);
    assert!(specials(&t).is_empty(), "it is not a creature card");
    t.cast_and_resolve(A, "Unmask", &[Target::Object(id)]);
    assert!(is_down(&t, id));
}

// ---- What they are ----

/// Rules 201.2a, 704.5j: creatures without a name do not have the same name,
/// so the legend rule does not care about them.
#[test]
fn nameless_legends() {
    let fame = law(
        "Fame",
        json!({"type": "creature"}),
        json!([{"add_supertype": "legendary"}]),
    );
    let mut t = game(vec![mask(), fame, creature("Bear", 2, 2), creature("Wolf", 3, 3)])
        .field(A, &["Bear", "Wolf"])
        .hand(A, &["Mask", "Mask", "Fame"])
        .start();
    t.cast_and_resolve(A, "Mask", &[t.target("Bear")]);
    t.cast_and_resolve(A, "Mask", &[t.target("Wolf")]);
    t.cast(A, "Fame", &[]);
    t.resolve();
    assert_eq!((t.asked().as_str(), hidden(&t).len()), ("priority", 2));
}

/// Rules 708.2a, 708.8, 704.5g: damage stays when a creature is turned over,
/// and may be too much for what it is now.
#[test]
fn damage_and_turning_over() {
    let ping = instant(
        "Ping",
        &[a_creature()],
        json!([{"damage": {"amount": 1, "to": {"target": 0}}}]),
    );
    let mite = with(
        creature("Mite", 1, 1),
        json!({"keywords": [{"morph": "{0}"}], "abilities": [
            trigger(json!({"turned_face_up": "this"}), gain(1)),
            trigger(json!({"dies": "this"}), gain(10))]}),
    );
    let mut t = game(vec![owl(), mite, mask(), ping])
        .field(A, &["Owl", "Mite"])
        .hand(A, &["Mask", "Mask", "Ping", "Ping", "Ping"])
        .start();
    let (owl, mite) = (t.on_field("Owl"), t.on_field("Mite"));
    t.cast_and_resolve(A, "Ping", &[Target::Object(owl)]);
    t.cast_and_resolve(A, "Ping", &[Target::Object(owl)]);
    t.cast_and_resolve(A, "Mask", &[Target::Object(owl)]);
    assert!(t.in_graveyard(A, "Owl"));
    t.cast_and_resolve(A, "Mask", &[Target::Object(mite)]);
    t.cast_and_resolve(A, "Ping", &[Target::Object(mite)]);
    assert_eq!((is_down(&t, mite), damage(&t, mite)), (true, 1));
    take_special(&mut t);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Mite"));
    assert_eq!(t.life(A), 31, "it was turned up, and then it died face up");
}

/// Rules 708.8, 506.4: a creature that is turned up goes on attacking with its
/// own power. If it is no creature, it leaves combat and Auras fall off.
#[test]
fn turned_up_during_combat() {
    let halo = card(
        "Halo",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"}, "abilities": []}),
    );
    let mut t = game(vec![
        owl(),
        mask(),
        unmask(),
        show(),
        halo,
        card("Relic", json!({"types": ["artifact"]})),
    ])
    .field(A, &["Owl"])
    .hand(A, &["Mask", "Show", "Halo", "Unmask"])
    .on_top(A, &["Relic"])
    .start();
    let owl = t.on_field("Owl");
    t.cast_and_resolve(A, "Show", &[]);
    let relic = only_hidden(&t);
    t.cast_and_resolve(A, "Halo", &[Target::Object(relic)]);
    t.cast_and_resolve(A, "Mask", &[Target::Object(owl)]);
    t.go_to_turn(3, Step::PrecombatMain);
    t.go_to_attackers();
    for attacker in [owl, relic] {
        let defender = Target::Player(B);
        t.submit(Choice::Attack { attacker, defender });
    }
    t.to(Step::DeclareBlockers);
    take_special(&mut t);
    t.cast_and_resolve(A, "Unmask", &[Target::Object(relic)]);
    assert_eq!((t.on_field("Relic"), t.in_graveyard(A, "Halo")), (relic, true));
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 16);
}

/// Rules 702.37e, 708.8: being turned up is not entering. A planeswalker has no
/// loyalty, nothing enters with counters, a Saga has no lore counter yet, and
/// an Aura is attached to nothing.
#[test]
fn turning_up_what_never_entered() {
    let ann = card("Ann", json!({"types": ["planeswalker"], "loyalty": 5, "abilities": []}));
    let hydra = with(
        creature("Hydra", 1, 1),
        json!({"abilities": [{"enters_with": {"counters": [["+1/+1", 3]]}},
                             trigger(json!({"enters": "this"}), gain(100))]}),
    );
    let tale = card(
        "Tale",
        json!({"types": ["enchantment"], "subtypes": ["Saga"], "abilities": [
            trigger(json!({"chapter": [1]}), gain(1)), trigger(json!({"chapter": [2]}), gain(10))]}),
    );
    let halo = card(
        "Halo",
        json!({"types": ["enchantment"], "subtypes": ["Aura"], "enchant": {"type": "creature"}, "abilities": []}),
    );
    let mut t = game(vec![ann, hydra, tale, halo, show(), unmask()])
        .hand(
            A,
            &["Show", "Unmask", "Show", "Unmask", "Show", "Unmask", "Show", "Unmask"],
        )
        .on_top(A, &["Ann", "Hydra", "Halo", "Tale"])
        .start();
    for name in ["Ann", "Hydra", "Halo", "Tale"] {
        t.cast_and_resolve(A, "Show", &[]);
        let id = only_hidden(&t);
        t.cast_and_resolve(A, "Unmask", &[Target::Object(id)]);
        let stays = matches!(name, "Hydra" | "Tale");
        assert_eq!((t.lives(name), t.in_graveyard(A, name)), (stays, !stays), "{name}");
    }
    assert_eq!((t.pt("Hydra"), t.life(A)), ((1, 1), 20));
    t.go_to_turn(3, Step::PrecombatMain);
    t.resolve_all();
    assert_eq!(t.life(A), 21, "the first chapter");
}

/// Rules 708.9, 400.7: a face-down creature that leaves and returns is a new
/// one, face up, and enters like any other.
#[test]
fn a_face_down_creature_that_blinks() {
    let cat = with(
        creature("Cat", 3, 3),
        json!({"abilities": [trigger(json!({"enters": "this"}), gain(1))]}),
    );
    let mut t = game(vec![cat, blink(), mask(), show()])
        .hand(A, &["Show", "Blink"])
        .on_top(A, &["Cat"])
        .start();
    t.cast_and_resolve(A, "Show", &[]);
    assert_eq!(t.life(A), 20);
    let id = only_hidden(&t);
    t.cast_and_resolve(A, "Blink", &[Target::Object(id)]);
    assert_eq!((t.pt("Cat"), t.life(A)), ((3, 3), 21));
}

/// Rule 613.7f: turning over gives a new timestamp, so its own static ability
/// now comes after the one that was there first.
#[test]
fn turning_up_is_newer() {
    let dwarf = with(
        creature("Dwarf", 3, 3),
        json!({"keywords": [{"morph": "{0}"}], "abilities": [
            {"static": {"affects": {"type": "creature"}, "gives": [{"set_pt": [1, 1]}]}}]}),
    );
    let titans = law("Titans", json!({"type": "creature"}), json!([{"set_pt": [5, 5]}]));
    let mut t = game(vec![dwarf, titans, mask(), creature("Bear", 2, 2)])
        .field(A, &["Dwarf", "Titans", "Bear"])
        .hand(A, &["Mask"])
        .start();
    assert_eq!(t.pt("Bear"), (5, 5));
    t.cast_and_resolve(A, "Mask", &[t.target("Dwarf")]);
    assert_eq!(chars(&t, only_hidden(&t)).power, Some(5));
    take_special(&mut t);
    assert_eq!((t.pt("Bear"), t.pt("Dwarf")), ((1, 1), (1, 1)));
}

/// Rule 708.11: what happens "as it is turned face up" comes first. If it
/// becomes a copy, "when this is turned face up" of the copy triggers.
#[test]
fn turned_up_as_a_copy() {
    let actor = with(
        creature("Actor", 0, 1),
        json!({"keywords": [{"morph": "{0}"}], "abilities": [
            {"as_turned_face_up": [{"become_copy": {"of": {"each": {"named": "Star"}}}}]}]}),
    );
    let star = with(
        creature("Star", 3, 3),
        json!({"abilities": [trigger(json!({"turned_face_up": "this"}), gain(5))]}),
    );
    let mut t = game(vec![actor, star, mask()])
        .field(A, &["Actor", "Star"])
        .hand(A, &["Mask"])
        .start();
    let actor = t.on_field("Actor");
    t.cast_and_resolve(A, "Mask", &[Target::Object(actor)]);
    take_special(&mut t);
    t.resolve_all();
    assert_eq!((&*chars(&t, actor).name, t.life(A)), ("Star", 25));
}

// ---- Double-faced cards ----

/// Rule 712.13: a double-faced permanent cannot be turned face down.
#[test]
fn turning_a_transforming_card_down() {
    let two = with(
        creature("Villager", 1, 1),
        json!({"layout": "transform", "faces": [
            {"name": "Beast", "types": ["creature"], "colors": ["G"], "power": 5, "toughness": 4}]}),
    );
    let mut t = game(vec![two, mask()])
        .field(A, &["Villager"])
        .hand(A, &["Mask"])
        .start();
    t.cast_and_resolve(A, "Mask", &[t.target("Villager")]);
    assert!(t.lives("Villager"));
}

/// Rule 712.13: the same for modal double-faced cards.
#[test]
fn turning_a_modal_card_down() {
    let two = with(
        creature("Clerk", 1, 1),
        json!({"layout": "modal", "faces": [{"name": "Hall", "types": ["land"], "abilities": []}]}),
    );
    let mut t = game(vec![two, mask()]).field(A, &["Clerk"]).hand(A, &["Mask"]).start();
    t.cast_and_resolve(A, "Mask", &[t.target("Clerk")]);
    assert!(t.lives("Clerk"));
}

/// Rule 712.12a: a double-faced card that is face down cannot transform. It is
/// turned up with its front.
#[test]
fn a_manifested_double_faced_card() {
    let two = with(
        creature("Villager", 1, 1),
        json!({"layout": "transform", "faces": [
            {"name": "Beast", "types": ["creature"], "colors": ["G"], "power": 5, "toughness": 4}]}),
    );
    let over = instant("Over", &[a_creature()], json!([{"transform": {"target": 0}}]));
    let mut t = game(vec![two, show(), over])
        .hand(A, &["Show", "Over", "Over"])
        .on_top(A, &["Villager"])
        .start();
    t.cast_and_resolve(A, "Show", &[]);
    let id = only_hidden(&t);
    t.cast_and_resolve(A, "Over", &[Target::Object(id)]);
    assert!(is_down(&t, id));
    take_special(&mut t);
    assert_eq!(t.on_field("Villager"), id);
    t.cast_and_resolve(A, "Over", &[Target::Object(id)]);
    assert_eq!(t.on_field("Beast"), id);
}

// ---- Casting face down ----

/// Rules 702.37c, 708.4: what may be cast from somewhere is asked about the
/// face-down 2/2, not about the card.
#[test]
fn casting_face_down_from_the_graveyard() {
    let tomb = |what: Json| {
        card(
            "Tomb",
            json!({"types": ["enchantment"], "abilities": [{"play_from": {"zone": "graveyard", "what": what}}]}),
        )
    };
    let ways = |what: Json| {
        let mut t = game(vec![owl(), kill(), tomb(what), mana_rock("Rock", "{8}")])
            .field(A, &["Owl", "Tomb", "Rock"])
            .hand(A, &["Kill"])
            .start();
        t.cast_and_resolve(A, "Kill", &[t.target("Owl")]);
        let by = |(_, by): (String, String)| by;
        t.ways("Owl").into_iter().map(by).collect::<Vec<_>>()
    };
    assert_eq!(ways(json!({"type": "creature"})), ["", "morph"]);
    assert_eq!(ways(json!({"mana_value_at_most": 2})), ["morph"]);
    assert_eq!(ways(json!({"power_at_least": 4})), [""]);
}

/// Rule 708.4: flash of a card means nothing when it is cast face down.
#[test]
fn flash_does_not_help_a_face_down_spell() {
    let imp = with(creature("Imp", 1, 1), json!({"keywords": ["flash", {"morph": "{0}"}]}));
    let mut t = game(vec![imp, mana_rock("Rock", "{C}{C}{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Imp"])
        .start();
    assert_eq!(t.ways("Imp").len(), 2);
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    assert_eq!(t.ways("Imp"), [("Imp".to_string(), String::new())]);
}

/// Rules 708.4, 708.9: a face-down spell is a creature spell with mana value 0
/// for others. Everybody sees the card once it is countered.
#[test]
fn countering_a_face_down_spell() {
    let no = instant(
        "No",
        &[json!({"spell": {"all": [{"type": "creature"}, {"mana_value_at_most": 0}]}})],
        json!([{"counter": {"target": 0}}]),
    );
    let mut t = game(vec![
        owl(),
        no,
        mana_rock("Rock", "{C}{C}{C}"),
        watcher("Zoo", json!({"casts_spell": {"what": {"type": "creature"}}})),
        watcher("Air", json!({"casts_spell": {"what": {"keyword": "flying"}}})),
    ])
    .field(A, &["Rock", "Zoo", "Air"])
    .hand(A, &["Owl"])
    .hand(B, &["No"])
    .start();
    t.cast_by(A, "Owl", "morph");
    let spell = t.game.stack()[0].id;
    t.resolve();
    assert_eq!(t.life(A), 21);
    t.cast_and_resolve(B, "No", &[Target::Object(spell)]);
    assert!(t.in_graveyard(A, "Owl"));
    let shown = |e: &Event| matches!(e, Event::Moved { old, card: Some(c), .. } if *old == spell && !c.is_hidden());
    assert!(t.log.iter().any(shown));
}

/// Rules 903.8, 903.9a, 903.10a: a commander can be cast face down from the
/// command zone, with the tax. It is still the commander.
#[test]
fn a_commander_that_is_cast_face_down() {
    let boss = with(
        legend("Boss", 5, 5),
        json!({"cost": "{8}", "keywords": [{"morph": "{0}"}]}),
    );
    let mut t = game(vec![boss, kill(), mana_rock("Rock", "{C}{C}{C}{C}{C}")])
        .commanders(A, &["Boss"])
        .field(A, &["Rock"])
        .hand(A, &["Kill"])
        .start();
    t.cast_by(A, "Boss", "morph");
    t.resolve_all();
    let boss = only_hidden(&t);
    t.go_to_turn(3, Step::PrecombatMain);
    t.go_to_attackers();
    let defender = Target::Player(B);
    t.submit(Choice::Attack {
        attacker: boss,
        defender,
    });
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), &t.game.commanders()[0].damage[..]), (18, &[0, 2][..]));
    t.cast(A, "Kill", &[Target::Object(boss)]);
    t.resolve();
    assert_eq!(t.asked(), "command_zone");
    t.yes();
    let view = t.game.view(A);
    let way = view.casting.iter().find(|w| w.by == "morph").unwrap();
    assert_eq!(way.mana.to_string(), "{5}");
}

// ---- Exile ----

/// Rules 702.170d, 716.3a, 716.3d: a plotted card can be cast as its Adventure
/// for free. After that it is on an adventure, and the creature costs mana.
#[test]
fn plotting_an_adventure() {
    let knight = with(
        creature("Knight", 3, 3),
        json!({"cost": "{1}", "keywords": [{"plot": "{0}"}], "layout": "adventure", "faces": [
            {"name": "Quest", "cost": "{9}", "types": ["sorcery"], "subtypes": ["Adventure"],
             "spell": {"effects": gain(5)}}]}),
    );
    let mut t = game(vec![knight, mana_rock("Rock", "{C}")])
        .hand(A, &["Knight", "Rock"])
        .start();
    take_special(&mut t);
    assert!(t.in_exile("Knight") && t.game.view(A).casting.iter().all(|w| w.by != "plot"));
    t.go_to_turn(3, Step::PrecombatMain);
    let mut ways = t.ways("Knight");
    ways.sort();
    let plot = |n: &str| (n.to_string(), "plot".to_string());
    assert_eq!(ways, [plot("Knight"), plot("Quest")]);
    t.cast_by(A, "Quest", "plot");
    t.resolve_all();
    assert_eq!((t.life(A), t.in_exile("Knight")), (25, true));
    assert!(!t.castable("Knight"), "without mana");
    t.cast_and_resolve(A, "Rock", &[]);
    assert_eq!(t.ways("Knight"), [("Knight".to_string(), String::new())]);
}

/// Rules 702.143a, 118.9d: kicker is paid on top of a foretell cost, and the
/// card goes to the graveyard as usual.
#[test]
fn kicking_a_foretold_spell() {
    let omen = with(
        instant(
            "Omen",
            &[],
            json!([{"if": {"is": "kicked", "then": gain(10), "else": gain(1)}}]),
        ),
        json!({"cost": "{9}", "kicker": "{1}", "keywords": [{"foretell": "{1}"}]}),
    );
    let mut t = game(vec![omen, mana_rock("Rock", "{C}{C}")])
        .field(A, &["Rock"])
        .hand(A, &["Omen"])
        .start();
    take_special(&mut t);
    t.go_to_turn(3, Step::Upkeep);
    t.cast_by(A, "Omen", "foretell");
    assert_eq!(t.asked(), "pay_extra");
    t.yes();
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), t.in_graveyard(A, "Omen")), (30, true));
}

/// Rule 701.62a: manifest dread with fewer than two cards does what it can.
#[test]
fn manifest_dread_with_few_cards() {
    let dread = instant("Dread", &[], json!(["manifest_dread", {"gain_life": {"amount": 1}}]));
    for (cards, found) in [(1, 1), (0, 0)] {
        let mut t = game(vec![dread.clone()])
            .library_size(A, cards)
            .hand(A, &["Dread"])
            .start();
        t.cast(A, "Dread", &[]);
        t.resolve();
        t.whatever();
        assert_eq!((hidden(&t).len(), t.life(A)), (found, 21));
        assert_eq!(t.game.player(A).library.len(), 0);
    }
}

/// Rules 401.5, 602.2a: a top card that is played revealed, and a card in hand
/// whose ability is being activated, are no secrets. A guess about what others
/// have, for bots that try things out, keeps both.
#[test]
fn guesses_keep_what_everybody_sees() {
    let show = card(
        "Show",
        json!({"types": ["enchantment"], "abilities": [{"see_top_card": {"everyone": true}}]}),
    );
    let trick = with(
        creature("Trick", 1, 1),
        json!({"cost": "{8}", "abilities": [{"activated": {
            "cost": ["discard_this"], "from": "hand",
            "do": {"targets": [{"what": "any_target"}], "effects": [{"damage": {"amount": 1, "to": {"target": 0}}}]}
        }}]}),
    );
    let same = |t: &Table| (0..20).all(|seed| t.game.guess_hidden(B, seed).view(B) == t.game.view(B));
    let mut t = game(vec![show, trick, creature("Top", 2, 2)])
        .field(A, &["Show"])
        .hand(A, &["Trick", "Pebble", "Pebble"])
        .on_top(A, &["Top"])
        .start();
    assert_eq!(t.game.view(B).looking_at[0].now.name, "Top");
    assert!(same(&t), "the top card");
    let card = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Activate { .. }))
        .unwrap();
    t.submit(card.clone());
    assert_eq!(t.asked(), "choose_target");
    assert_eq!(t.game.view(B).announcing.unwrap().name, "Trick");
    assert!(same(&t), "the card that is used");
}

/// Rules 701.20a, 602.2a, 702.49b: a card whose ability works from the hand stays
/// revealed until that ability has left the stack. A guess keeps it.
#[test]
fn guesses_keep_the_source_of_an_ability() {
    let omen = with(
        creature("Omen", 1, 1),
        json!({"cost": "{8}", "abilities": [{"activated": {
            "cost": [{"mana": "{0}"}], "from": "hand", "once_per_turn": true,
            "do": {"effects": gain(1)}
        }}]}),
    );
    let mut t = game(vec![omen]).hand(A, &["Omen", "Pebble", "Pebble"]).start();
    let c = t.options().iter().find(|c| matches!(c, Choice::Activate { .. }));
    t.submit(c.unwrap().clone());
    assert_eq!((t.game.stack().len(), t.holds(A, "Omen")), (1, true));
    for seed in 0..20 {
        assert_eq!(t.game.guess_hidden(B, seed).view(B).stack, t.game.view(B).stack);
    }
}

/// Rules 708.5, 903.3: nobody else learns that a card from the library which
/// was put onto the battlefield face down is somebody's commander.
#[test]
fn a_manifested_commander_is_a_secret() {
    let hide = instant(
        "Hide",
        &[a_creature()],
        json!([{"shuffle_into_library": {"target": 0}}]),
    );
    let mut t = game(vec![legend("Boss", 3, 3), hide, show()])
        .library_size(A, 0)
        .commanders(A, &["Boss"])
        .hand(A, &["Hide", "Show"])
        .start();
    t.cast_commander(A, "Boss");
    t.resolve_all();
    t.cast(A, "Hide", &[t.target("Boss")]);
    t.resolve();
    t.no();
    t.cast_and_resolve(A, "Show", &[]);
    let id = only_hidden(&t);
    let seen = |p: PlayerId| {
        let v = t.game.view(p);
        let object = v.battlefield.iter().find(|o| o.id == id).unwrap().commander;
        (v.players[0].commanders[0].object, object)
    };
    assert_eq!(seen(A), (Some(id), true));
    assert_eq!(seen(B), (None, false));
}

/// Rules 701.40b, 701.40e: a manifested creature with morph can be turned face up for its
/// mana cost or for its morph cost. If they are the same, that is one choice, not two.
#[test]
fn two_ways_that_are_the_same() {
    let hide = instant(
        "Hide",
        &[],
        json!([{"manifest": {"what": {"top_cards": {"count": 1}}}}]),
    );
    for (morph, ways) in [("{1}", 2), ("{2}", 1)] {
        let crab = with(
            creature("Crab", 3, 3),
            json!({"cost": "{2}", "keywords": [{"morph": morph}]}),
        );
        let mut t = game(vec![hide.clone(), crab, mana_rock("Rock", "{2}")])
            .field(A, &["Rock"])
            .hand(A, &["Hide"])
            .on_top(A, &["Crab"])
            .start();
        t.cast_and_resolve(A, "Hide", &[]);
        assert_eq!(specials(&t).len(), ways, "{:?}", specials(&t));
    }
}

/// Somebody who doesn't know a deck guesses it: nothing in the guess comes from
/// the real one, apart from what everybody has seen.
#[test]
fn a_guessed_deck_replaces_the_real_one() {
    let mut s = game(vec![
        creature("Seen", 2, 2),
        creature("Secret", 3, 3),
        creature("Guessed", 1, 1),
    ])
    .field(A, &["Seen"])
    .hand(A, &["Secret", "Secret", "Seen"])
    .hand(B, &["Secret"]);
    for p in [A, B] {
        s.seat(p).sideboard = vec!["Secret".into(); 3];
    }
    let mut t = s.start();
    t.game.take_events();
    let db = t.game.db().clone();
    let id = |name: &str| db.find(name).unwrap();
    let card_of = |g: &Game, o: ObjectId| g.object(o).unwrap().card;
    let hidden = |g: &Game, p: PlayerId| -> Vec<CardId> {
        let pl = g.player(p);
        let all = pl.hand.iter().chain(&pl.library);
        all.map(|o| card_of(g, *o)).collect()
    };
    // Only the owner knows what is in a sideboard.
    let side = |g: &Game, p: PlayerId| {
        g.player(p)
            .outside
            .iter()
            .filter(|o| card_of(g, **o) == id("Secret"))
            .count()
    };
    let places = hidden(&t.game, A).len();
    // One of the two "Seen" is on the battlefield, so one is left.
    let mut deck = vec![id("Guessed"); places - 1];
    deck.extend([id("Seen"), id("Seen")]);
    for seed in 0..10 {
        let g = t.game.guess_decks(B, seed, &[deck.clone()]);
        assert_eq!(g.view(B), t.game.view(B), "what B sees stays");
        assert_eq!(hidden(&g, B).len(), hidden(&t.game, B).len());
        assert!(hidden(&g, B).contains(&id("Secret")), "their own cards stay");
        assert_eq!((side(&g, A), side(&g, B)), (0, 3));
        assert_eq!(g.player(A).outside.len(), 3);
        let mine = hidden(&g, A);
        assert_eq!(mine.iter().filter(|c| **c == id("Seen")).count(), 1);
        assert_eq!(mine.iter().filter(|c| **c == id("Guessed")).count(), places - 1);
        // Shuffled again it is still the guess.
        let again = g.guess_hidden(B, seed + 1);
        assert!(!hidden(&again, A).contains(&id("Secret")));
        // Two cards are enough for a guess.
        let few = t.game.guess_decks(B, seed, &[vec![id("Guessed"), id("Seen")]]);
        assert_eq!(hidden(&few, A).len(), places);
        assert!(!hidden(&few, A).contains(&id("Secret")));
    }
    // Where the cards really are makes no difference for a guess.
    let other = t.game.guess_hidden(B, 77);
    assert_ne!(other.view(A), t.game.view(A));
    for decks in [vec![], vec![deck]] {
        let guesses = [&t.game, &other].map(|g| g.guess_decks(B, 5, &decks));
        assert_eq!(guesses[0].view(A), guesses[1].view(A));
    }
    // Without a guess it is the real deck.
    let real = t.game.guess_decks(B, 3, &[]);
    assert_eq!(real.view(A), t.game.guess_hidden(B, 3).view(A));
}

/// What somebody had as they left the game is for after it, and no guess knows it.
#[test]
fn guesses_know_nothing_of_who_has_left() {
    let mut t = game(vec![creature("Secret", 2, 2)])
        .players(3)
        .hand(C, &["Secret"])
        .start();
    let before = t.game.unplayed(C);
    assert_eq!(before.hand.len(), 1);
    t.game.concede(C).unwrap();
    assert!(t.game.player(C).hand.is_empty());
    assert_eq!(t.game.unplayed(C), before);
    for viewer in [A, B, C] {
        let guess = t.game.guess_hidden(viewer, 1);
        assert_eq!(guess.unplayed(C), Unplayed::default());
        // Nor does anybody see it in the game that goes on.
        let sees = serde_json::to_value(t.game.view(viewer)).unwrap();
        assert!(sees["players"][2].get("left_with").is_none());
        assert_eq!(sees["players"][2]["hand_size"], 0);
    }
}
