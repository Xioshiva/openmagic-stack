//! Real Rooms, and cards that are about what is face down.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn special(t: &Table, text: &str) -> Vec<Choice> {
    let is = |c: &&Choice| matches!(c, Choice::Special { .. }) && t.game.describe(c).contains(text);
    t.options().iter().filter(is).cloned().collect()
}
fn unlock(t: &mut Table, door: &str) {
    let c = special(t, &format!("Unlock {door}")).remove(0);
    t.submit(c);
    t.whatever();
}
fn pick(t: &mut Table, name: &str) {
    let is = |c: &&Choice| t.game.describe(c).contains(name);
    let c = t
        .options()
        .iter()
        .find(is)
        .unwrap_or_else(|| panic!("no {name}"))
        .clone();
    t.submit(c);
}
fn down(t: &Table) -> Vec<ObjectId> {
    let is = |id: &&ObjectId| t.game.object(**id).unwrap().face_down.is_some();
    t.game.battlefield().iter().filter(is).copied().collect()
}
fn printed(t: &Table, id: ObjectId) -> &str {
    &t.game.db().card(t.game.object(id).unwrap().card).name
}

/// An enchantment enters and the Room is fully unlocked: each of them once.
#[test]
fn eerie() {
    let mut t = duel(
        (
            &["Balemurk Leech", "Rampaging Soulrager"],
            &["Glassworks // Shattered Yard"],
        ),
        (&["Hill Giant"], &[]),
    );
    t.to(Step::PrecombatMain);
    t.cast_by(A, "Glassworks", "");
    t.until(|t| t.asked() == "choose_target");
    let giant = t.target("Hill Giant");
    t.submit(Choice::Target(giant));
    t.resolve_all();
    assert!(!t.lives("Hill Giant"));
    assert_eq!((t.life(B), t.pt("Rampaging Soulrager")), (19, (1, 4)));
    unlock(&mut t, "Shattered Yard");
    t.resolve_all();
    assert_eq!((t.life(B), t.pt("Rampaging Soulrager")), (18, (4, 4)));
    t.to(Step::End);
    t.resolve_all();
    assert_eq!(t.life(B), 17);
}

/// The names of the doors of a Room that is in the library count, but only those of the
/// unlocked ones of what is on the battlefield (ruling).
#[test]
fn a_room_with_another_name() {
    let rooms = [
        "Central Elevator // Promising Stairs",
        "Central Elevator // Promising Stairs",
        "Glassworks // Shattered Yard",
    ];
    let mut t = real(&rooms)
        .field(A, &lands_and(&[]))
        .hand(A, &rooms[..1])
        .library_size(A, 20)
        .on_top(A, &rooms[1..])
        .start();
    t.to(Step::PrecombatMain);
    t.cast_by(A, "Central Elevator", "");
    t.until(|t| t.asked() == "search");
    let found: Vec<String> = t.options().iter().map(|c| t.game.describe(c)).collect();
    assert!(found.iter().any(|f| f.contains("Glassworks")), "{found:?}");
    assert!(!found.iter().any(|f| f.contains("Promising")), "{found:?}");
}

/// "Lock or unlock a door of target Room you control."
#[test]
fn marina_vendrell() {
    let mut t = duel((&["Marina Vendrell"], &["Funeral Room // Awakening Hall"]), (&[], &[]));
    t.to(Step::PrecombatMain);
    t.cast_by(A, "Funeral Room", "");
    t.resolve_all();
    let room = t.target("Funeral Room");
    t.activate(A, "Marina Vendrell", &[room]);
    t.resolve();
    assert_eq!(t.asked(), "choose_door");
    let all: Vec<String> = t.options().iter().map(|c| t.game.describe(c)).collect();
    assert_eq!(all, ["Lock Funeral Room", "Unlock Awakening Hall"]);
    pick(&mut t, "Unlock");
    t.resolve_all();
    assert!(t.lives("Funeral Room // Awakening Hall"));
}

/// Mana for enchantment spells, doors and turning permanents face up.
#[test]
fn creeping_peeper() {
    let hand = ["Underwater Tunnel // Slimy Aquarium", "Ornithopter", "Opt"];
    let mut t = real(&[&hand[..], &["Creeping Peeper", "Flying Men"]].concat())
        .field(A, &["Creeping Peeper"; 6])
        .hand(A, &hand)
        .library_size(A, 20)
        .on_top(A, &["Flying Men"; 4])
        .start();
    t.to(Step::PrecombatMain);
    assert!(!t.castable("Opt"));
    t.cast_by(A, "Underwater Tunnel", "");
    t.whatever();
    t.resolve_all();
    t.whatever();
    unlock(&mut t, "Slimy Aquarium");
    t.until(|t| t.asked() == "choose_to_manifest");
    pick(&mut t, "Flying Men");
    t.resolve_all();
    assert_eq!(t.now("Underwater Tunnel // Slimy Aquarium").mana_value, 5);
    let up = special(&t, "face up").remove(0);
    t.submit(up);
    t.whatever();
    assert_eq!(t.pt("Flying Men"), (2, 2));
}

/// "Once each turn, you may pay {0} rather than pay the mana cost for a spell you cast
/// from exile": only for what may be cast from there anyway.
#[test]
fn warped_space() {
    let hand = ["Charred Foyer // Warped Space", "Swords to Plowshares"];
    let mut t = real(&[&hand[..], &["Hill Giant", "Craw Wurm", "Grizzly Bears"]].concat())
        .field(A, &lands_and(&["Hill Giant"]))
        .hand(A, &hand)
        .library_size(A, 20)
        .on_top(A, &["Craw Wurm", "Grizzly Bears"])
        .start();
    t.to(Step::PrecombatMain);
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Swords to Plowshares", &[giant]);
    t.cast_by(A, "Charred Foyer", "");
    t.resolve_all();
    unlock(&mut t, "Warped Space");
    t.resolve_all();
    assert!(!t.castable("Hill Giant"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.resolve_all();
    assert!(!t.castable("Hill Giant"));
    let ways = t.game.view(A).casting;
    let wurm = |w: &&CastOption| t.game.name(w.object) == "Craw Wurm";
    let prices: Vec<&str> = ways.iter().filter(wurm).map(|w| &*w.price).collect();
    assert_eq!(prices, ["{4}{G}{G}", "{0}"]);
    let free = |c: &&Choice| matches!(c, Choice::CastAs { .. }) && t.game.describe(c).contains("Craw Wurm");
    let c = t.options().iter().find(free).unwrap().clone();
    t.submit(c);
    t.resolve_all();
    let tapped = t
        .all_on_field("Forest")
        .iter()
        .filter(|id| t.game.object(**id).unwrap().tapped)
        .count();
    assert_eq!((t.lives("Craw Wurm"), tapped), (true, 0));
}

/// What dies is a card again: "exile it if it's an instant or sorcery card".
#[test]
fn cryptic_pursuit() {
    let hand = ["Opt", "Lightning Bolt", "Shock"];
    let mut t = real(&[&hand[..], &["Cryptic Pursuit", "Divination"]].concat())
        .field(A, &lands_and(&["Cryptic Pursuit"]))
        .hand(A, &hand)
        .library_size(A, 20)
        .on_top(A, &["Divination"])
        .start();
    t.to(Step::PrecombatMain);
    t.cast(A, "Lightning Bolt", &[Target::Player(B)]);
    t.resolve_all();
    let it = down(&t);
    assert_eq!((it.len(), printed(&t, it[0])), (1, "Divination"));
    t.cast(A, "Shock", &[Target::Object(it[0])]);
    t.resolve();
    assert_eq!(down(&t).len(), 2);
    t.resolve_all();
    assert!(t.in_exile("Divination") && t.castable("Divination"));
}

/// "If it's a creature card" is about the card that was revealed.
#[test]
fn hauntwoods_shrieker() {
    for (name, up) in [("Hill Giant", true), ("Divination", false), ("Ornithopter", true)] {
        let mut t = real(&["Hauntwoods Shrieker", "Soul Summons", name])
            .field(A, &lands_and(&["Hauntwoods Shrieker"]))
            .hand(A, &["Soul Summons"])
            .library_size(A, 20)
            .on_top(A, &[name])
            .start();
        t.to(Step::PrecombatMain);
        t.cast(A, "Soul Summons", &[]);
        t.resolve_all();
        let it = down(&t)[0];
        t.activate(A, "Hauntwoods Shrieker", &[Target::Object(it)]);
        t.resolve();
        assert_eq!(t.asked() == "may", up, "{name}");
        if up {
            t.yes();
        }
        assert_eq!(down(&t).is_empty(), up);
    }
}

/// Only the first face-down spell of a turn costs less, and a morph card that is cast
/// face up does not count.
#[test]
fn kadena() {
    let mut t = duel(
        (
            &["Kadena, Slinking Sorcerer"],
            &["Battering Craghorn", "Battering Craghorn", "Battering Craghorn"],
        ),
        (&[], &[]),
    );
    let tapped = |t: &Table| {
        let is = |id: &&ObjectId| t.game.object(**id).unwrap().tapped;
        t.game.battlefield().iter().filter(is).count()
    };
    t.to(Step::PrecombatMain);
    t.cast_by(A, "Battering Craghorn", "");
    t.whatever();
    t.resolve_all();
    assert_eq!((tapped(&t), t.hand_size(A)), (4, 2));
    t.cast_by(A, "Battering Craghorn", "morph");
    t.whatever();
    t.resolve_all();
    assert_eq!((tapped(&t), t.hand_size(A)), (4, 2));
    t.cast_by(A, "Battering Craghorn", "morph");
    t.whatever();
    t.resolve_all();
    assert_eq!((tapped(&t), t.hand_size(A)), (7, 2));
}

/// "Put a card you put into your graveyard this way into your hand", "Whenever you turn a
/// permanent face up" and "manifest dread, then put a counter on that creature".
#[test]
fn manifest_dread() {
    let hand = ["Underwater Tunnel // Slimy Aquarium"];
    let mut t = real(&[
        "Paranormal Analyst",
        "Growing Dread",
        hand[0],
        "Hill Giant",
        "Divination",
    ])
    .field(A, &lands_and(&["Paranormal Analyst", "Growing Dread"]))
    .hand(A, &hand)
    .library_size(A, 20)
    .on_top(A, &["Hill Giant", "Divination"])
    .start();
    t.to(Step::PrecombatMain);
    t.cast_by(A, "Slimy Aquarium", "");
    t.until(|t| t.asked() == "choose_to_manifest");
    pick(&mut t, "Hill Giant");
    t.resolve_all();
    assert!(t.holds(A, "Divination"));
    let it = down(&t)[0];
    assert_eq!(t.game.object(it).unwrap().counters["+1/+1"], 1);
    let up = special(&t, "face up").remove(0);
    t.submit(up);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.pt("Hill Giant"), (5, 5));
}

/// The second and the third time it does something else, whatever made it trigger.
#[test]
fn victor() {
    let hand = ["Funeral Room // Awakening Hall", "Glorious Anthem"];
    let mut s = setup(
        (&["Victor, Valgavoth's Seneschal"], &hand),
        (&[], &["Craw Wurm", "Divination"]),
    );
    s.seat(B).graveyard = vec!["Divination".into()];
    let mut t = s.library_size(A, 20).start();
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Glorious Anthem", &[]);
    t.until(|t| t.asked() != "priority" || t.game.stack().is_empty());
    t.whatever();
    t.resolve_all();
    assert_eq!(t.hand_size(B), 2);
    t.cast_by(A, "Funeral Room", "");
    t.until(|t| t.asked() == "discard");
    pick(&mut t, "Craw Wurm");
    t.resolve_all();
    unlock(&mut t, "Awakening Hall");
    t.until(|t| t.lives("Craw Wurm"));
    assert_eq!(t.game.characteristics(t.on_field("Craw Wurm")).unwrap().controller, A);
}

/// "Turn that creature face up or put a +1/+1 counter on it."
#[test]
fn one_or_the_other() {
    let mut t = duel((&["Hill Giant"], &["Experimental Lab // Staff Room"]), (&[], &[]));
    t.to(Step::PrecombatMain);
    t.cast_by(A, "Staff Room", "");
    t.resolve_all();
    t.attack(&["Hill Giant"]);
    t.until(|t| t.asked() == "may" || t.game.step() == Step::PostcombatMain);
    t.no();
    t.resolve_all();
    assert_eq!(t.pt("Hill Giant"), (4, 4));
}

/// Whatever card it is, it is what the effect says while it is face down (rule 708.2).
#[test]
fn face_down_as_something_else() {
    let mut t = duel(
        (
            &["Yedora, Grave Gardener", "Grizzly Bears"],
            &["Shock", "Llanowar Elves"],
        ),
        (&[], &[]),
    );
    t.to(Step::PrecombatMain);
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Shock", &[bears]);
    t.until(|t| t.asked() == "may");
    t.yes();
    let it = down(&t)[0];
    let c = t.game.characteristics(it).unwrap();
    assert!(c.is(CardType::Land) && !c.is(CardType::Creature) && c.subtypes.contains("Forest"));
    assert_eq!((printed(&t, it), c.name.as_str()), ("Grizzly Bears", ""));
}

/// It gives {G} as any Forest does.
#[test]
fn a_forest_that_was_a_creature() {
    let mut t = real(&["Yedora, Grave Gardener", "Grizzly Bears", "Shock", "Llanowar Elves"])
        .field(A, &["Yedora, Grave Gardener", "Grizzly Bears", "Mountain"])
        .hand(A, &["Shock", "Llanowar Elves"])
        .start();
    t.to(Step::PrecombatMain);
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Shock", &[bears]);
    t.until(|t| t.asked() == "may");
    t.yes();
    t.resolve_all();
    t.cast_and_resolve(A, "Llanowar Elves", &[]);
    assert!(t.lives("Llanowar Elves"));
}

/// "They're 2/2 Cyberman artifact creatures."
#[test]
fn cybership() {
    let mut t = setup(
        (&["Cybership", "Hill Giant", "Air Elemental"], &[]),
        (&[], &["Divination", "Craw Wurm"]),
    )
    .hand(B, &[])
    .library_size(B, 20)
    .on_top(B, &["Divination", "Craw Wurm"])
    .start();
    t.to(Step::PrecombatMain);
    let crew = t.activations("Cybership")[0].clone();
    t.submit(crew);
    t.whatever();
    t.resolve_all();
    t.attack(&["Cybership"]);
    t.until(|t| down(t).len() == 2);
    for id in down(&t) {
        let c = t.game.characteristics(id).unwrap();
        assert!(c.is(CardType::Artifact) && c.is(CardType::Creature) && c.subtypes.contains("Cyberman"));
        assert_eq!((c.power, c.toughness, c.controller), (Some(2), Some(2), A));
    }
}
