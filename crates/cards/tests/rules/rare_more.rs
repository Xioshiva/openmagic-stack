//! Real cards with umbra armor, bending, expend, splice, cipher and fuse, together with
//! older cards.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn tapped(t: &Table) -> usize {
    let tapped = |id: &&ObjectId| t.game.object(**id).unwrap().tapped;
    t.game.battlefield().iter().filter(tapped).count()
}

fn red(t: &Table, p: PlayerId) -> u32 {
    t.game.player(p).mana.total()
}

/// Resolves everything, with the first answer to each question.
fn finish(t: &mut Table) {
    while !t.game.stack().is_empty() || !t.has_priority() {
        t.resolve_all();
        t.whatever();
    }
}

/// Answers with the option that names this card.
fn pick(t: &mut Table, name: &str) {
    let object = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let choice = t.options().iter().find(object).cloned();
    t.submit(choice.unwrap_or_else(|| panic!("{name} is not among {:?}", t.options())));
}

/// An effect that destroys the Mystic at the same time does not end what it does, and any
/// Aura will do, also one of the opponent.
#[test]
fn umbra_mystic() {
    let mine = ["Umbra Mystic", "Craw Wurm", "Grizzly Bears"];
    let mut t = duel((&mine, &[]), (&[], &["Pacifism", "Wrath of God"]));
    t.to(Step::End);
    t.go_to_turn(2, Step::PrecombatMain);
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(B, "Pacifism", &[wurm]);
    t.cast_and_resolve(B, "Wrath of God", &[]);
    assert!(t.lives("Craw Wurm") && t.in_graveyard(B, "Pacifism"));
    assert!(!t.lives("Umbra Mystic") && !t.lives("Grizzly Bears"));
}

/// What destroys the creature and the Aura at once destroys only the Aura.
#[test]
fn planar_cleansing() {
    let mut t = duel((&["Craw Wurm"], &["Boar Umbra", "Planar Cleansing"]), (&[], &[]));
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Boar Umbra", &[wurm]);
    t.cast_and_resolve(A, "Planar Cleansing", &[]);
    assert!(t.lives("Craw Wurm") && t.in_graveyard(A, "Boar Umbra"));
}

/// It saves the creature of the one who controls the Aura, and holds that of another player.
#[test]
fn dog_umbra() {
    let field = ["Craw Wurm"];
    let mut t = duel(
        (&field, &["Dog Umbra"]),
        (&["Grizzly Bears"], &["Doom Blade", "Act of Treason"]),
    );
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Dog Umbra", &[wurm]);
    t.cast_and_resolve(B, "Doom Blade", &[wurm]);
    assert!(t.lives("Craw Wurm") && t.in_graveyard(A, "Dog Umbra"));

    let mut t = duel((&field, &["Dog Umbra"]), (&[], &["Act of Treason", "Doom Blade"]));
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Dog Umbra", &[wurm]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Act of Treason", &[wurm]);
    assert_eq!(t.now("Craw Wurm").controller, B);
    t.cast(B, "Doom Blade", &[wurm]);
    t.resolve_all();
    assert!(!t.lives("Craw Wurm"));
}

/// An opponent's creature is modified by Auras of that opponent (rule 700.9), not by yours.
#[test]
#[ignore = "card: any Aura you control counts"]
fn lion_umbra() {
    for (hand, own) in [("Pacifism", false), ("Hardened Scales", false)] {
        let mut t = duel((&[], &[hand, "Lion Umbra"]), (&["Craw Wurm"], &[]));
        let wurm = t.target("Craw Wurm");
        let on: &[Target] = if hand == "Pacifism" { &[wurm] } else { &[] };
        t.cast_and_resolve(A, hand, on);
        assert_eq!(t.castable("Lion Umbra"), own, "{hand}");
    }
}

/// All four kinds of bending in one turn, one of them in combat, and back in the next upkeep.
#[test]
fn avatar_aang() {
    let mut t = duel(
        (
            &["Avatar Aang", "Giant Koi"],
            &["Airbending Lesson", "Earthbending Lesson"],
        ),
        (&["Grizzly Bears"], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Airbending Lesson", &[bears]);
    assert!(t.in_exile("Grizzly Bears"));
    // The Lesson draws a card as well.
    assert_eq!(t.hand_size(A), 1 + 2);
    let forest = Target::Object(t.all_on_field("Forest")[0]);
    t.cast_and_resolve(A, "Earthbending Lesson", &[forest]);
    assert_eq!(t.hand_size(A), 3);
    t.activate(A, "Giant Koi", &[]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), 4);
    assert!(t.lives("Avatar Aang"));
    t.attack(&["Avatar Aang"]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), 5);
    assert_eq!(red(&t, A), 2);
    assert_eq!(t.pt("Aang, Master of Elements"), (6, 6));
    t.until(|t| t.asked() == "may");
    assert_eq!((t.game.turn(), t.game.step(), t.life(B)), (2, Step::Upkeep, 14));
    t.yes();
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B), t.hand_size(A)), (24, 10, 9));
    assert_eq!(t.pt("Avatar Aang"), (8, 8));
}

/// The mana lasts from the declaration of attackers until the end of combat, and the copy
/// of the spell it pays for needs none.
#[test]
fn fire_lord_azula() {
    let mut t = real(&["Fire Lord Azula", "Lightning Bolt"])
        .field(A, &["Fire Lord Azula"])
        .hand(A, &["Lightning Bolt", "Lightning Bolt"])
        .start();
    assert!(!t.castable("Lightning Bolt"));
    t.attack(&["Fire Lord Azula"]);
    t.resolve_all();
    assert_eq!(red(&t, A), 2);
    t.cast(A, "Lightning Bolt", &[Target::Player(B)]);
    finish(&mut t);
    assert_eq!((t.life(B), red(&t, A)), (14, 1));
    t.to(Step::DeclareBlockers);
    assert_eq!(red(&t, A), 1);
    t.to(Step::EndCombat);
    assert_eq!((t.life(B), red(&t, A)), (10, 1));
    t.to(Step::PostcombatMain);
    assert_eq!(red(&t, A), 0);
    assert!(!t.castable("Lightning Bolt"));
}

/// A creature that is cast from exile enters from the stack, a land that is played from
/// there does enter from exile.
#[test]
fn fire_lord_zuko() {
    let mut t = real(&["Fire Lord Zuko", "Reckless Impulse", "Grizzly Bears", "Craw Wurm"])
        .field(A, &lands_and(&["Fire Lord Zuko"]))
        .hand(A, &["Reckless Impulse", "Grizzly Bears"])
        .on_top(A, &["Craw Wurm", "Mountain"])
        .start();
    t.cast_and_resolve(A, "Reckless Impulse", &[]);
    assert_eq!(t.pt("Fire Lord Zuko"), (2, 4));
    let way = t.ways("Craw Wurm")[0].clone();
    t.cast_by(A, &way.0, &way.1);
    t.resolve();
    assert_eq!(t.pt("Fire Lord Zuko"), (3, 5));
    t.resolve_all();
    assert_eq!((t.pt("Fire Lord Zuko"), t.pt("Craw Wurm")), ((3, 5), (6, 4)));
    let land = |c: &&Choice| matches!(c, Choice::PlayLand(_));
    let land = t.options().iter().find(land).cloned().expect("the Mountain");
    t.submit(land);
    t.resolve_all();
    assert_eq!((t.pt("Fire Lord Zuko"), t.pt("Craw Wurm")), ((4, 6), (7, 5)));
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert_eq!((t.pt("Fire Lord Zuko"), t.pt("Grizzly Bears")), ((4, 6), (2, 2)));
}

/// The creatures that pay for the spell are the ones that it takes away until the end step.
#[test]
fn waterbenders_restoration() {
    let mut t = real(&["Waterbender's Restoration", "Craw Wurm", "Air Elemental"])
        .field(A, &["Craw Wurm", "Air Elemental", "Island", "Island"])
        .hand(A, &["Waterbender's Restoration"])
        .start();
    let id = t.in_hand(A, "Waterbender's Restoration");
    t.submit(Choice::Cast(id));
    let most = t.options().iter().filter(|c| matches!(c, Choice::Number(_))).count();
    assert_eq!(most, 3, "{:?}", t.options());
    t.submit(Choice::Number(2));
    for name in ["Craw Wurm", "Air Elemental"] {
        t.submit(Choice::Target(t.target(name)));
    }
    while !t.has_priority() {
        t.whatever();
    }
    assert_eq!(tapped(&t), 4);
    t.resolve_all();
    assert!(t.in_exile("Craw Wurm") && t.in_exile("Air Elemental"));
    t.to(Step::End);
    t.resolve_all();
    assert!(!t.object("Craw Wurm").tapped && !t.object("Air Elemental").tapped);
}

/// Creatures pay for ward, and that is waterbending too.
#[test]
fn the_unagi_of_kyoshi_island() {
    for helpers in [3, 4] {
        let field = [vec!["Avatar Aang", "Swamp", "Swamp"], vec!["Craw Wurm"; helpers - 1]].concat();
        let mut t = real(&[
            "The Unagi of Kyoshi Island",
            "Avatar Aang",
            "Craw Wurm",
            "Doom Blade",
            "Divination",
        ])
        .field(A, &field)
        .hand(A, &["Doom Blade"])
        .field(B, &["The Unagi of Kyoshi Island"])
        .start();
        let unagi = t.target("The Unagi of Kyoshi Island");
        t.cast(A, "Doom Blade", &[unagi]);
        finish(&mut t);
        let paid = helpers == 4;
        assert_eq!(t.lives("The Unagi of Kyoshi Island"), !paid);
        assert_eq!(t.hand_size(A), paid as usize);
        assert_eq!(tapped(&t), if paid { 6 } else { 2 });
    }
}

/// "Without paying its mana cost" leaves the additional cost.
#[test]
fn yue_and_water_whip() {
    let hand = ["Water Whip", "Lava Axe"];
    let mut t = duel(
        (&["Yue, the Moon Spirit"], &hand),
        (&["Craw Wurm", "Grizzly Bears"], &[]),
    );
    t.activate(A, "Yue, the Moon Spirit", &[]);
    assert_eq!(tapped(&t), 6);
    t.resolve();
    let whip = t.in_hand(A, "Water Whip");
    t.submit(Choice::Cast(whip));
    for name in ["Craw Wurm", "Grizzly Bears"] {
        t.submit(Choice::Target(t.target(name)));
    }
    while !t.has_priority() {
        t.whatever();
    }
    assert_eq!(tapped(&t), 11);
    t.resolve_all();
    assert_eq!((t.hand_size(A), t.hand_size(B)), (3, 2));
}

/// The cards that pay for the splice, and a white creature that does it.
#[test]
fn odd_prices_for_a_splice() {
    for dead in [3, 4] {
        let mut s = setup((&[], &["Lava Spike", "Horobi's Whisper"]), (&["Craw Wurm"], &[]));
        s.seat(A).graveyard = vec!["Lava Spike".into(); dead];
        let mut t = s.start();
        let spike = t.in_hand(A, "Lava Spike");
        t.submit(Choice::Cast(spike));
        assert_eq!(t.asked() == "splice", dead == 4, "{}", t.asked());
        if dead == 4 {
            pick(&mut t, "Horobi's Whisper");
            t.submit(Choice::Target(Target::Player(B)));
            t.submit(Choice::Target(t.target("Craw Wurm")));
            finish(&mut t);
            assert_eq!((t.life(B), t.lives("Craw Wurm")), (17, false));
            assert_eq!(t.game.player(A).graveyard.len(), 1);
            assert!(t.holds(A, "Horobi's Whisper"));
        }
    }
    for (name, can) in [("Craw Wurm", false), ("Serra Angel", true)] {
        let mut t = duel((&[name], &["Lava Spike", "Hundred-Talon Strike"]), (&[], &[]));
        let spike = t.in_hand(A, "Lava Spike");
        t.submit(Choice::Cast(spike));
        assert_eq!(t.asked() == "splice", can, "{name}");
        if can {
            pick(&mut t, "Hundred-Talon Strike");
            t.submit(Choice::Target(Target::Player(B)));
            t.submit(Choice::Target(t.target(name)));
            finish(&mut t);
            assert!(t.object(name).tapped);
            assert_eq!(t.pt(name), (5, 4));
        }
    }
}

/// One of them comes back with the spliced text, and both leave at the end step.
#[test]
fn through_the_breach_with_goryos_vengeance() {
    let hand = ["Through the Breach", "Goryo's Vengeance", "Craw Wurm"];
    let mut s = setup((&["Griselbrand"], &hand), (&[], &[]));
    s.seat(A).battlefield.retain(|n| n != "Griselbrand");
    s.seat(A).graveyard = vec!["Griselbrand".into()];
    let mut t = s.start();
    let demon = t.game.player(A).graveyard[0];
    let breach = t.in_hand(A, "Through the Breach");
    t.submit(Choice::Cast(breach));
    pick(&mut t, "Goryo's Vengeance");
    t.submit(Choice::Target(Target::Object(demon)));
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve();
    pick(&mut t, "Craw Wurm");
    t.resolve_all();
    t.attack(&["Griselbrand", "Craw Wurm"]);
    t.to(Step::End);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (27, 7));
    assert!(t.in_exile("Griselbrand") && t.in_graveyard(A, "Craw Wurm"));
}

/// Four mana for the ritual with another one spliced on it, and the next spell gets to eight.
#[test]
fn muerra_and_desperate_ritual() {
    let muerra = "Muerra, Trash Tactician";
    let hand = ["Desperate Ritual", "Desperate Ritual", "Craw Wurm"];
    let mut t = duel((&[muerra], &hand), (&[], &[]));
    // One mana for the Raccoon, which pays for the first spell.
    finish(&mut t);
    assert_eq!(red(&t, A), 1);
    let ritual = t.in_hand(A, "Desperate Ritual");
    t.submit(Choice::Cast(ritual));
    pick(&mut t, "Desperate Ritual");
    while !t.has_priority() {
        t.whatever();
    }
    assert_eq!(t.game.stack().len(), 2);
    t.resolve_all();
    assert_eq!((t.life(A), red(&t, A)), (23, 6));
    t.cast(A, "Craw Wurm", &[]);
    assert_eq!(t.game.stack().len(), 2);
    t.resolve_all();
    assert_eq!((t.life(A), t.game.exile().len()), (23, 2));
}

/// Two cards are drawn before they are counted.
#[test]
fn toil_and_trouble() {
    let mut t = duel((&[], &["Toil // Trouble"]), (&[], &["Craw Wurm"]));
    t.cast_by_at(A, "Toil // Trouble", "", &[Target::Player(B), Target::Player(B)]);
    t.resolve_all();
    assert_eq!((t.hand_size(B), t.life(B)), (3, 20 - 2 - 3));
}

/// One card for each Bird of the other half.
#[test]
fn beck_and_call() {
    let mut t = duel((&[], &["Beck // Call", "Grizzly Bears"]), (&[], &[]));
    t.cast_by_at(A, "Beck // Call", "", &[]);
    finish(&mut t);
    assert_eq!((t.all_on_field("Bird").len(), t.hand_size(A)), (4, 5));
    t.cast(A, "Grizzly Bears", &[]);
    finish(&mut t);
    assert_eq!(t.hand_size(A), 5);
}

/// The most cards that one player has discarded count, also when they are exiled instead,
/// and the spell is encoded on a creature all the same.
#[test]
fn whispering_madness() {
    let field = ["Rest in Peace", "Air Elemental"];
    let mut t = duel(
        (&field, &["Whispering Madness", "Lava Axe"]),
        (&[], &["Lava Axe", "Doom Blade", "Craw Wurm"]),
    );
    t.cast(A, "Whispering Madness", &[]);
    t.resolve();
    pick(&mut t, "Air Elemental");
    assert_eq!((t.hand_size(A), t.hand_size(B)), (3, 3));
    assert_eq!(t.game.exile().len(), 5);
    t.attack(&["Air Elemental"]);
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    finish(&mut t);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (3, 3));
    assert_eq!(t.game.exile().len(), 11);
}

/// Each player chooses two; they come back when the Steamboat leaves, except for the one that
/// has gone to the graveyard.
#[test]
fn foreboding_steamboat() {
    let boat = "Foreboding Steamboat";
    let mut t = duel(
        (&["Craw Wurm", "Air Elemental", "Serra Angel"], &[boat]),
        (&["Grizzly Bears", "Raging Goblin"], &["Akroma's Vengeance"]),
    );
    t.cast(A, boat, &[]);
    t.resolve();
    t.resolve();
    pick(&mut t, "Craw Wurm");
    pick(&mut t, "Air Elemental");
    finish(&mut t);
    let field = ["Craw Wurm", "Air Elemental", "Grizzly Bears", "Raging Goblin"];
    assert!(field.iter().all(|n| t.in_exile(n)));
    t.go_to_turn(3, Step::PrecombatMain);
    t.activate(A, boat, &[]);
    finish(&mut t);
    t.attack(&[boat]);
    t.resolve();
    pick(&mut t, "Grizzly Bears");
    finish(&mut t);
    assert!(t.in_graveyard(B, "Grizzly Bears") && t.lives("Clue"));
    t.go_to_turn(4, Step::PrecombatMain);
    t.cast_and_resolve(B, "Akroma's Vengeance", &[]);
    assert!(!t.lives(boat) && !t.lives("Serra Angel") && !t.lives("Clue"));
    assert!(t.lives("Craw Wurm") && t.lives("Air Elemental") && t.lives("Raging Goblin"));
    assert_eq!(t.now("Raging Goblin").controller, B);
}

/// An empty hand can be discarded (a ruling).
#[test]
fn byway_barterer() {
    let mut t = duel((&["Byway Barterer"], &["Craw Wurm"]), (&[], &[]));
    t.cast(A, "Craw Wurm", &[]);
    t.resolve();
    assert_eq!(t.asked(), "may");
    t.yes();
    t.resolve_all();
    assert_eq!(t.hand_size(A), 2);
}

/// Two firebending abilities of one creature, and one of the other.
#[test]
fn sozins_comet() {
    let mut t = duel((&["Sun Warriors", "Craw Wurm"], &["Sozin's Comet"]), (&[], &[]));
    t.cast_and_resolve(A, "Sozin's Comet", &[]);
    t.attack(&["Sun Warriors", "Craw Wurm"]);
    t.resolve_all();
    assert_eq!(red(&t, A), 5 + 5 + 2);
    t.to(Step::PostcombatMain);
    assert_eq!(red(&t, A), 0);
}

/// X is worked out as the ability resolves.
#[test]
fn zuko_firebending_master() {
    let zuko = "Zuko, Firebending Master";
    let mut t = duel((&[zuko], &["Lightning Bolt"]), (&[], &[]));
    t.attack(&[zuko]);
    assert_eq!(t.game.stack().len(), 1);
    t.cast_and_resolve(A, "Lightning Bolt", &[Target::Player(B)]);
    assert_eq!(red(&t, A), 1);
}

/// Lessons for {1}, other instants for their mana cost, and never what has none.
#[test]
fn iroh_grand_lotus() {
    let iroh = "Iroh, Grand Lotus";
    let dead = ["Water Whip", "Lightning Bolt", "Evermind", "Craw Wurm"];
    let mut s = setup((&[iroh], &dead), (&["Craw Wurm"], &[]));
    s.seat(A).graveyard = std::mem::take(&mut s.seat(A).hand);
    let mut t = s.start();
    let ways = |t: &Table, n: &str| t.ways(n).into_iter().map(|w| w.1).collect::<Vec<_>>();
    assert_eq!(ways(&t, "Water Whip"), ["flashback"]);
    assert_eq!(ways(&t, "Lightning Bolt"), ["flashback"]);
    assert!(!t.castable("Evermind") && !t.castable("Craw Wurm"));
    let wurm = t.target("Craw Wurm");
    t.cast_by_at(A, "Water Whip", "flashback", &[wurm]);
    assert_eq!(tapped(&t), 6);
    t.resolve_all();
    assert!(t.in_exile("Water Whip") && t.holds(B, "Craw Wurm"));
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(A);
    assert!(!t.castable("Lightning Bolt"));
}

/// The damage of the first half has been dealt when the second one saves a creature, and it
/// wears off while the creature is phased out (rule 514.2).
#[test]
fn gallifrey_falls_and_no_more() {
    let falls = "Gallifrey Falls // No More";
    let field = ["Grizzly Bears", "Craw Wurm"];
    let mut t = duel((&field, &[falls]), (&["Serra Angel"], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast_by_at(A, falls, "", &[bears]);
    finish(&mut t);
    assert!(!t.lives("Grizzly Bears") && !t.in_graveyard(A, "Grizzly Bears"));
    assert!(t.in_exile("Serra Angel") && t.in_exile("Craw Wurm"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.lives("Grizzly Bears"));
}
