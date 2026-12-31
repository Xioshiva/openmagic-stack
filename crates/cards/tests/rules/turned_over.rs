//! Real cards that are put onto the battlefield face down, and what turns them over.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn down(t: &Table) -> Vec<ObjectId> {
    let is = |id: &&ObjectId| t.game.object(**id).unwrap().face_down.is_some();
    t.game.battlefield().iter().filter(is).copied().collect()
}
fn printed(t: &Table, id: ObjectId) -> &str {
    &t.game.db().card(t.game.object(id).unwrap().card).name
}
fn pt(t: &Table, id: ObjectId) -> (i32, i32) {
    let c = t.game.characteristics(id).unwrap();
    (c.power.unwrap(), c.toughness.unwrap())
}
fn turn_up(t: &Table) -> Vec<Choice> {
    let is = |c: &&Choice| matches!(c, Choice::Special { .. }) && t.game.describe(c).contains("face up");
    t.options().iter().filter(is).cloned().collect()
}
fn tapped(t: &Table) -> usize {
    let is = |id: &&ObjectId| t.game.object(**id).unwrap().tapped;
    t.game.battlefield().iter().filter(is).count()
}
fn at(id: ObjectId) -> Target {
    Target::Object(id)
}
/// With this card on top of the library, and lands.
fn table(field: &[&str], hand: &[&str], top: &[&str]) -> Table {
    let mut t = real(&[field, hand, top].concat())
        .field(A, &lands_and(field))
        .hand(A, hand)
        .field(B, &lands_and(&[]))
        .library_size(A, 20)
        .library_size(B, 20)
        .on_top(A, top)
        .start();
    t.to(Step::PrecombatMain);
    t
}
/// Manifests the top card.
fn summon(t: &mut Table) -> ObjectId {
    t.cast(A, "Soul Summons", &[]);
    t.resolve_all();
    *down(t).last().unwrap()
}
const YARUS: &str = "Yarus, Roar of the Old Gods";

/// Rule 603.10a: what dies face down has no abilities that see it. Yarus brings it back
/// and turns it face up.
#[test]
fn the_phoenix_dies_face_down() {
    let phoenix = "Ashcloud Phoenix";
    let mut t = table(&[], &["Soul Summons", "Shock", "Opt"], &[phoenix]);
    let it = summon(&mut t);
    t.cast(A, "Shock", &[at(it)]);
    t.resolve_all();
    assert!(t.in_graveyard(A, phoenix) && down(&t).is_empty());

    let mut t = table(&[YARUS], &["Soul Summons", "Shock", "Lightning Bolt"], &[phoenix]);
    let it = summon(&mut t);
    t.cast(A, "Shock", &[at(it)]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (18, 18));
    assert_eq!(t.pt(phoenix), (4, 1));
    // Face up it comes back by itself, face down.
    t.cast(A, "Lightning Bolt", &[t.target(phoenix)]);
    t.resolve_all();
    assert_eq!((down(&t).len(), printed(&t, down(&t)[0])), (1, phoenix));
    assert_eq!((t.life(A), t.life(B)), (18, 18));
}

/// Any permanent card, but no instant.
#[test]
fn yarus_and_other_cards() {
    let room = "Funeral Room // Awakening Hall";
    for (card, back) in [
        (room, true),
        ("Lightning Bolt", false),
        ("Forest", true),
        ("Ornithopter", true),
    ] {
        let mut t = table(&[YARUS], &["Soul Summons", "Shock"], &[card]);
        let forests = t.all_on_field("Forest").len();
        let it = summon(&mut t);
        t.cast(A, "Shock", &[at(it)]);
        t.resolve_all();
        assert_eq!(t.in_graveyard(A, card), !back, "{card}");
        assert!(down(&t).is_empty());
        match card {
            "Forest" => assert_eq!(t.all_on_field(card).len(), forests + 1),
            "Ornithopter" => assert!(t.lives(card)),
            _ => {}
        }
        let doors = t
            .options()
            .iter()
            .filter(|c| matches!(c, Choice::Special { .. }))
            .count();
        assert_eq!(doors, if card == room { 2 } else { 0 });
    }
}

/// A 2/2 creature while it is face down. It has no cost for turning up, and its own
/// effect is gone. An effect can turn it up (rule 708.8).
#[test]
fn obscuring_aether() {
    let aether = "Obscuring Aether";
    let ixidor = "Ixidor, Reality Sculptor";
    let mut t = table(
        &[aether, "Dream Chisel", ixidor],
        &["Battering Craghorn", "Battering Craghorn", "Battering Craghorn"],
        &["Opt"],
    );
    t.cast_by(A, "Battering Craghorn", "morph");
    t.whatever();
    t.resolve_all();
    assert_eq!(tapped(&t), 1);
    t.activate(A, aether, &[]);
    t.whatever();
    t.resolve_all();
    assert_eq!(tapped(&t), 3);
    let it = *down(&t).iter().find(|id| printed(&t, **id) == aether).unwrap();
    assert_eq!(pt(&t, it), (3, 3), "Ixidor helps it");
    t.cast_by(A, "Battering Craghorn", "morph");
    t.whatever();
    t.resolve_all();
    assert_eq!(tapped(&t), 5);
    assert!(!turn_up(&t)
        .iter()
        .any(|c| matches!(c, Choice::Special { object, .. } if *object == it)));
    t.activate(A, ixidor, &[at(it)]);
    t.whatever();
    t.resolve_all();
    assert_eq!((t.lives(aether), tapped(&t)), (true, 8));
    assert!(!t.now(aether).is_creature());
    t.cast_by(A, "Battering Craghorn", "morph");
    t.whatever();
    t.resolve_all();
    assert_eq!(tapped(&t), 9);
}

/// Put onto the battlefield face down without being manifested: only a morph cost turns
/// them up (rule 708.7).
#[test]
fn tezzerets_face_down_cards() {
    let hand = [
        "Battering Craghorn",
        "Hill Giant",
        "Opt",
        "Funeral Room // Awakening Hall",
    ];
    let mut t = real(&[&hand[..], &["Tezzeret, Cruel Machinist"]].concat())
        .field(A, &lands_and(&["Tezzeret, Cruel Machinist"]))
        .library_size(A, 20)
        .library_size(B, 20)
        .on_top(A, &hand)
        .start();
    t.to(Step::PrecombatMain);
    // Four loyalty and one more in each of three turns.
    for turn in [1, 3, 5] {
        t.go_to_turn(turn, Step::PrecombatMain);
        let more = t.activations("Tezzeret, Cruel Machinist")[0].clone();
        t.submit(more);
        t.resolve_all();
    }
    t.go_to_turn(7, Step::PrecombatMain);
    let last = t.activations("Tezzeret, Cruel Machinist").last().unwrap().clone();
    t.submit(last);
    t.resolve();
    for name in hand {
        let id = t.in_hand(A, name);
        t.submit(Choice::Object(id));
    }
    t.submit(Choice::Done);
    t.resolve_all();
    let all = down(&t);
    assert_eq!(all.len(), 4);
    for id in &all {
        let c = t.game.characteristics(*id).unwrap();
        assert!(c.is(CardType::Artifact) && c.is(CardType::Creature) && c.name.is_empty());
        assert_eq!(pt(&t, *id), (5, 5));
    }
    let up = turn_up(&t);
    assert_eq!(up.len(), 1, "{up:?}");
    t.submit(up[0].clone());
    t.whatever();
    let horn = t.on_field("Battering Craghorn");
    assert_eq!(pt(&t, horn), (3, 1), "it isn't what the effect said any more");
    assert!(!t.game.characteristics(horn).unwrap().is(CardType::Artifact));
}

/// The first land of a turn manifests dread. The second one turns something up, also
/// what isn't a creature card.
#[test]
fn zimone() {
    let room = "Funeral Room // Awakening Hall";
    let mut t = table(
        &["Zimone, Mystery Unraveler", "Secret Plans", "Exploration"],
        &["Forest", "Forest"],
        &[room, "Opt"],
    );
    t.submit(Choice::PlayLand(t.in_hand(A, "Forest")));
    t.until(|t| t.asked() == "choose_to_manifest");
    let first = t.options()[0].clone();
    t.submit(first);
    t.resolve_all();
    let it = down(&t)[0];
    assert_eq!((printed(&t, it), pt(&t, it)), (room, (2, 3)));
    let hand = t.hand_size(A);
    t.submit(Choice::PlayLand(t.in_hand(A, "Forest")));
    t.until(|t| t.asked() != "priority");
    t.submit(Choice::Object(it));
    t.resolve_all();
    assert!(down(&t).is_empty());
    assert_eq!(t.hand_size(A), hand, "a land less, a card more");
    assert!(
        t.game.characteristics(it).unwrap().name.is_empty(),
        "both doors are locked"
    );
}

/// Turned face up on purpose, the instant is only shown (rule 708.8b and ruling).
#[test]
fn break_open() {
    for (card, up) in [("Opt", false), ("Hill Giant", true), ("Forest", true)] {
        let mut t = real(&["Secret Plans", "Soul Summons", "Break Open", card])
            .field(A, &lands_and(&["Secret Plans"]))
            .hand(A, &["Soul Summons"])
            .field(B, &lands_and(&[]))
            .hand(B, &["Break Open"])
            .library_size(A, 20)
            .on_top(A, &[card])
            .start();
        t.to(Step::PrecombatMain);
        let it = summon(&mut t);
        let hand = t.hand_size(A);
        t.cast(B, "Break Open", &[at(it)]);
        t.resolve_all();
        assert_eq!(
            (down(&t).is_empty(), t.hand_size(A) - hand),
            (up, usize::from(up)),
            "{card}"
        );
    }
}

/// A creature that is turned up for the turn is sacrificed at its end, whatever it is
/// (Skirk Alarmist). The Raptor comes back for it, face up or face down.
#[test]
fn a_raptor_from_the_graveyard() {
    let raptor = "Deathmist Raptor";
    for up in [true, false] {
        let mut s = real(&[raptor, "Skirk Alarmist", "Soul Summons", "Hill Giant"])
            .field(A, &lands_and(&["Skirk Alarmist"]))
            .hand(A, &["Soul Summons"])
            .library_size(A, 20)
            .on_top(A, &["Hill Giant"]);
        s.seat(A).graveyard = vec![raptor.into()];
        let mut t = s.start();
        t.to(Step::PrecombatMain);
        let it = summon(&mut t);
        t.activate(A, "Skirk Alarmist", &[at(it)]);
        t.until(|t| t.asked() == "may");
        t.yes();
        if up {
            t.yes();
        } else {
            t.no();
        }
        t.resolve_all();
        assert_eq!((t.lives(raptor), down(&t).len()), (up, usize::from(!up)));
        t.to(Step::End);
        t.resolve_all();
        assert!(t.in_graveyard(A, "Hill Giant"));
        if !up {
            // {4}{G} for megamorph, with a counter.
            let c = turn_up(&t).remove(0);
            t.submit(c);
            t.whatever();
            assert_eq!(t.pt(raptor), (4, 4));
        }
    }
}

/// The flying counter stays when it is turned up. A spell that is cast face down and
/// what is cloaked enter with one.
#[test]
fn veiled_ascension() {
    let mut t = table(&["Veiled Ascension"], &["Battering Craghorn"], &[]);
    t.cast_by(A, "Battering Craghorn", "morph");
    t.whatever();
    t.resolve_all();
    let it = down(&t)[0];
    let flies = |t: &Table, id| t.game.characteristics(id).unwrap().has(&Keyword::Flying);
    assert!(flies(&t, it));
    let up = turn_up(&t).remove(0);
    t.submit(up);
    t.whatever();
    assert_eq!((t.pt("Battering Craghorn"), flies(&t, it)), ((3, 1), true));
    t.go_to_turn(3, Step::Upkeep);
    t.resolve();
    t.yes();
    let it = down(&t)[0];
    let c = t.game.characteristics(it).unwrap();
    assert!(flies(&t, it) && c.keywords.iter().any(|k| matches!(k, Keyword::Ward(_))));
}

/// Three effects make the spell cheaper, not the turning up.
#[test]
fn cheaper_face_down() {
    let mut t = table(
        &["Obscuring Aether", "Dream Chisel", "Goblin Maskmaker"],
        &["Battering Craghorn"],
        &[],
    );
    t.attack(&["Goblin Maskmaker"]);
    t.to(Step::PostcombatMain);
    let before = tapped(&t);
    t.cast_by(A, "Battering Craghorn", "morph");
    t.whatever();
    t.resolve_all();
    assert_eq!(tapped(&t), before);
    let up = turn_up(&t).remove(0);
    t.submit(up);
    t.whatever();
    assert_eq!(tapped(&t), before + 3);
}

/// It is turned up first and then deals damage equal to the power it has now, to all
/// others.
#[test]
fn showstopping_surprise() {
    let mut t = table(
        &["Craw Wurm", "Hill Giant"],
        &["Showstopping Surprise", "Soul Summons"],
        &["Air Elemental"],
    );
    let it = summon(&mut t);
    t.cast_and_resolve(A, "Showstopping Surprise", &[at(it)]);
    assert_eq!(t.pt("Air Elemental"), (4, 4));
    assert!(!t.lives("Craw Wurm") && !t.lives("Hill Giant"));
}

/// The last power counts, with what the enchantments gave (rule 608.2h). It comes back
/// for a Room that is fully unlocked.
#[test]
fn enchantments_and_doors() {
    let room = "Underwater Tunnel // Slimy Aquarium";
    let mut s = real(&[
        "Infernal Phantom",
        "Fear of Infinity",
        "Entity Tracker",
        room,
        "Lightning Bolt",
    ])
    .field(A, &lands_and(&["Infernal Phantom", "Entity Tracker"]))
    .hand(A, &[room, "Lightning Bolt"])
    .library_size(A, 20);
    s.seat(A).graveyard = vec!["Fear of Infinity".into()];
    let mut t = s.start();
    t.to(Step::PrecombatMain);
    t.cast_by(A, "Underwater Tunnel", "");
    t.until(|t| t.asked() == "may");
    t.no();
    t.whatever();
    t.resolve_all();
    assert_eq!((t.pt("Infernal Phantom"), t.hand_size(A)), ((4, 3), 2));
    let door = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Special { .. }))
        .unwrap()
        .clone();
    t.submit(door);
    t.until(|t| t.asked() == "may");
    t.yes();
    t.whatever();
    t.resolve_all();
    t.whatever();
    t.resolve_all();
    assert!(t.holds(A, "Fear of Infinity"));
    assert_eq!((t.pt("Infernal Phantom"), t.hand_size(A)), ((6, 3), 4));
    t.cast(A, "Lightning Bolt", &[t.target("Infernal Phantom")]);
    t.resolve();
    assert_eq!(t.asked(), "choose_target");
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert_eq!(t.life(B), 14);
}
