//! Real cards that merge, meld, trade places or can be used only at some times, together
//! with cards of older rules.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn at(id: ObjectId) -> Target {
    Target::Object(id)
}
fn main_phase(a: (&[&str], &[&str]), b: (&[&str], &[&str])) -> Table {
    let mut t = duel(a, b);
    t.to(Step::PrecombatMain);
    t
}
fn who(t: &Table, name: &str) -> PlayerId {
    t.game.controller(t.on_field(name)).unwrap()
}
/// Casts it for its mutate cost onto this creature. What it does then is up to the test.
fn mutate(t: &mut Table, p: PlayerId, name: &str, onto: ObjectId, on_top: bool) {
    t.cast_by_at(p, name, "mutate", &[at(onto)]);
    t.until(|t| t.asked() == "merge_on_top");
    if on_top {
        t.yes()
    } else {
        t.no()
    }
}
fn creatures(t: &Table) -> Vec<String> {
    let is = |id: &&ObjectId| t.game.characteristics(**id).unwrap().is_creature();
    let mut all: Vec<String> = t
        .game
        .battlefield()
        .iter()
        .filter(is)
        .map(|id| t.game.name(*id))
        .collect();
    all.sort();
    all
}

/// "If you control neither creature, draw three cards", which is about after the exchange.
#[test]
fn modify_memory() {
    for (one, other, draws) in [(A, B, false), (B, C, true), (B, B, false)] {
        let field = |p: PlayerId| {
            let mine = [(one, "Grizzly Bears"), (other, "Hill Giant")];
            lands_and(&mine.iter().filter(|x| x.0 == p).map(|x| x.1).collect::<Vec<_>>())
        };
        let s = real(&["Modify Memory", "Grizzly Bears", "Hill Giant"]).players(3);
        let s = s
            .field(A, &field(A))
            .field(B, &field(B))
            .field(C, &field(C))
            .hand(A, &["Modify Memory"]);
        let mut t = s.start();
        t.to(Step::PrecombatMain);
        let both = [t.target("Grizzly Bears"), t.target("Hill Giant")];
        if one == other {
            assert!(!t.castable("Modify Memory"), "the creatures need different controllers");
            continue;
        }
        t.cast_and_resolve(A, "Modify Memory", &both);
        assert_eq!((who(&t, "Grizzly Bears"), who(&t, "Hill Giant")), (other, one));
        assert_eq!(t.hand_size(A), if draws { 3 } else { 0 });
    }
}

/// Cast from the graveyard for blitz it has haste, draws a card when it dies and is
/// sacrificed once.
#[test]
fn blitz_from_the_graveyard() {
    for (name, life) in [("Tenacious Underdog", 18), ("Sabin, Master Monk", 20)] {
        let mut s = real(&[name, "Grizzly Bears"])
            .field(A, &lands_and(&[]))
            .hand(A, &["Grizzly Bears"]);
        s.seat(A).graveyard = vec![name.into()];
        let mut t = s.start();
        t.to(Step::PrecombatMain);
        assert_eq!(
            t.game
                .view(A)
                .casting
                .iter()
                .filter(|w| t.game.name(w.object) == name)
                .count(),
            1
        );
        t.cast_by(A, name, "blitz");
        if t.asked() == "discard" {
            t.whatever();
        }
        t.resolve_all();
        assert!(t.now(name).has(&Keyword::Haste));
        let hand = t.hand_size(A);
        assert_eq!((t.life(A), hand), (life, if life == 18 { 1 } else { 0 }));
        t.go_to_turn(2, Step::Upkeep);
        assert!(t.in_graveyard(A, name));
        assert_eq!(t.hand_size(A), hand + 1, "{name}");
    }
}

/// "You may cast this card from your graveyard using its warp ability": from there and
/// then from exile on a later turn.
#[test]
fn warp_from_the_graveyard() {
    let mut s = real(&["Timeline Culler"]).field(A, &lands_and(&[]));
    s.seat(A).graveyard = vec!["Timeline Culler".into()];
    let mut t = s.start();
    t.to(Step::PrecombatMain);
    t.cast_by(A, "Timeline Culler", "warp");
    t.resolve_all();
    assert_eq!(t.life(A), 18);
    assert!(!t.castable("Timeline Culler"));
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.in_exile("Timeline Culler"));
    t.go_to_turn(3, Step::PrecombatMain);
    let ways = t.ways("Timeline Culler");
    assert_eq!(ways.len(), 1, "{ways:?}");
    t.cast_by(A, "Timeline Culler", &ways[0].1.clone());
    t.resolve_all();
    assert_eq!(t.life(A), 18);
    t.go_to_turn(4, Step::Upkeep);
    assert!(t.lives("Timeline Culler"));
}

/// The Adventure can be cast without Doctors, and the other half can't, not even from
/// exile after that.
#[test]
fn twice_upon_a_time() {
    let mut t = main_phase((&[], &["Twice Upon a Time"]), (&[], &[]));
    assert_eq!(t.ways("Twice Upon a Time").len(), 1);
    t.cast_by(A, "Unlikely Meeting", "");
    t.resolve_all();
    assert!(t.in_exile("Twice Upon a Time"));
    assert_eq!(t.ways("Twice Upon a Time"), []);
}

/// "Is also a Cleric, Rogue, Warrior, and Wizard" and "is every creature type" work in all
/// zones (rules 604.3, 205.3, and rulings): in the hand, in the graveyard and as a spell.
#[test]
#[ignore = "card: they have only their printed types outside of the battlefield"]
fn types_everywhere() {
    for name in ["Veteran Adventurer", "Stonework Packbeast", "Mistform Ultimus"] {
        let mut s = real(&[name]).field(A, &lands_and(&[name])).hand(A, &[name]);
        s.seat(A).graveyard = vec![name.into()];
        let mut t = s.start();
        t.to(Step::PrecombatMain);
        let p = t.game.player(A);
        let places = [p.graveyard[0], p.hand[0], t.on_field(name)];
        t.cast_by(A, name, "");
        let spell = t.game.stack()[0].id;
        for id in places.into_iter().chain([spell]) {
            let c = t.game.characteristics(id).unwrap();
            assert!(
                ["Cleric", "Rogue", "Warrior", "Wizard"].iter().all(|x| c.is_a(x)),
                "{name} {c:?}"
            );
        }
    }
}

/// Rules 201.4e, 713.9: Nevermore can name Brisela, although no such card can be cast.
#[test]
#[ignore = "engine: names of melded permanents are not offered"]
fn nevermore_names_brisela() {
    let mut t = main_phase((&["Bruna, the Fading Light"], &["Nevermore"]), (&[], &[]));
    t.cast(A, "Nevermore", &[]);
    t.resolve();
    assert!(t
        .options()
        .contains(&Choice::Word("Brisela, Voice of Nightmares".into())));
}

/// Brisela is exiled and returns as two cards, and both do what they do then: Bruna brings
/// a creature back. At the next end step they meld again.
#[test]
fn brisela_blinks() {
    let pair = ["Bruna, the Fading Light", "Gisela, the Broken Blade"];
    let mut t = main_phase((&pair, &["Cloudshift", "Path to Exile"]), (&["Banisher Priest"], &[]));
    t.to(Step::End);
    t.resolve_all();
    let id = t.on_field("Brisela, Voice of Nightmares");
    assert_eq!(t.pt("Brisela, Voice of Nightmares"), (9, 10));
    // Nobody but A has any use for cheap spells now, and A can cast them.
    t.cast(A, "Cloudshift", &[at(id)]);
    t.resolve();
    assert_eq!(creatures(&t), ["Banisher Priest", pair[0], pair[1]]);
    t.go_to_turn(3, Step::End);
    t.resolve_all();
    assert!(t.lives("Brisela, Voice of Nightmares"));
    let id = t.on_field("Brisela, Voice of Nightmares");
    t.cast(A, "Path to Exile", &[at(id)]);
    t.until(|t| t.has_priority() && t.game.stack().is_empty());
    assert!(t.in_exile(pair[0]) && t.in_exile(pair[1]));
}

/// Mutating Vadrok casts a card from the graveyard; the pile is the source of all that it
/// says, and "flying, first strike" work from below.
#[test]
fn vadrok() {
    let mut s =
        real(&["Vadrok, Apex of Thunder", "Grizzly Bears", "Lightning Bolt"]).field(A, &lands_and(&["Grizzly Bears"]));
    s = s.hand(A, &["Vadrok, Apex of Thunder"]);
    s.seat(A).graveyard = vec!["Lightning Bolt".into()];
    let mut t = s.start();
    t.to(Step::PrecombatMain);
    let bears = t.on_field("Grizzly Bears");
    mutate(&mut t, A, "Vadrok, Apex of Thunder", bears, false);
    t.until(|t| t.asked() == "may_cast" || t.asked() == "choose_target");
    if t.asked() == "choose_target" {
        t.whatever();
        t.until(|t| t.asked() == "may_cast");
    }
    let cast = t
        .options()
        .iter()
        .find(|c| !matches!(c, Choice::No | Choice::Done))
        .unwrap()
        .clone();
    t.submit(cast);
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert_eq!(t.life(B), 17);
    let c = t.now("Grizzly Bears");
    assert!(c.has(&Keyword::Flying) && c.has(&Keyword::FirstStrike) && !c.supertypes.contains(&Supertype::Legendary));
}

/// Nethroi brings back creatures with total power 10 or less, also those that belong to
/// the pile that died before.
#[test]
fn nethroi() {
    let mut s = real(&[
        "Nethroi, Apex of Death",
        "Grizzly Bears",
        "Hill Giant",
        "Colossal Dreadmaw",
        "Majestic Auricorn",
    ]);
    s = s
        .field(A, &lands_and(&["Grizzly Bears"]))
        .hand(A, &["Nethroi, Apex of Death"]);
    s.seat(A).graveyard = ["Hill Giant", "Colossal Dreadmaw", "Majestic Auricorn"]
        .map(String::from)
        .to_vec();
    let mut t = s.start();
    t.to(Step::PrecombatMain);
    let bears = t.on_field("Grizzly Bears");
    mutate(&mut t, A, "Nethroi, Apex of Death", bears, true);
    t.until(|t| t.asked() == "choose_target");
    let card = |t: &Table, name: &str| {
        let g = &t.game.player(A).graveyard;
        Choice::Target(at(*g.iter().find(|id| t.game.name(**id) == name).unwrap()))
    };
    t.submit(card(&t, "Colossal Dreadmaw"));
    // Three more would be 13 with Hill Giant and Auricorn, so only one of them fits.
    assert!(t.options().contains(&card(&t, "Hill Giant")));
    t.submit(card(&t, "Majestic Auricorn"));
    assert!(
        t.has_priority() || !t.options().contains(&card(&t, "Hill Giant")),
        "{:?}",
        t.options()
    );
    if !t.has_priority() {
        t.submit(Choice::Done);
    }
    t.resolve_all();
    assert_eq!(
        creatures(&t),
        ["Colossal Dreadmaw", "Majestic Auricorn", "Nethroi, Apex of Death"]
    );
    // Auricorn entered. It didn't mutate.
    assert_eq!(t.life(A), 20);
}

/// Spellskite takes one target of a spell that it could be a target of, and nothing
/// happens to others (rulings).
#[test]
fn spellskite() {
    let mut t = main_phase(
        (&["Grizzly Bears"], &["Giant Growth", "Terror", "Reinterpret"]),
        (&["Spellskite", "Hill Giant"], &[]),
    );
    let (skite, giant, bears) = (
        t.target("Spellskite"),
        t.target("Hill Giant"),
        t.target("Grizzly Bears"),
    );
    let mut use_it = |name: &str, target: Target| {
        t.cast(A, name, &[target]);
        let spell = at(t.game.stack().last().unwrap().id);
        t.activate(B, "Spellskite", &[spell]);
        t.until(|t| t.has_priority() && t.game.stack().is_empty());
        (t.pt("Spellskite"), t.lives("Grizzly Bears"), t.lives("Hill Giant"))
    };
    assert_eq!(use_it("Giant Growth", bears), ((3, 7), true, true));
    // Terror can't target an artifact creature.
    assert_eq!(use_it("Terror", giant), ((3, 7), true, false));
    let _ = skite;
}

/// The Lost and the Damned: spells and lands from anywhere other than the hand.
#[test]
#[ignore = "engine: it is not known that something came from the hand onto the battlefield"]
fn the_lost_and_the_damned() {
    let mut s = real(&[
        "The Lost and the Damned",
        "Tenacious Underdog",
        "Evolving Wilds",
        "Forest",
        "Grizzly Bears",
    ]);
    s = s
        .field(A, &lands_and(&["The Lost and the Damned", "Evolving Wilds"]))
        .hand(A, &["Forest", "Grizzly Bears"]);
    s.seat(A).graveyard = vec!["Tenacious Underdog".into()];
    let mut t = s.on_top(A, &["Island"]).start();
    t.to(Step::PrecombatMain);
    let spawn = |t: &Table| t.all_on_field("Spawn").len();
    let forest = t.in_hand(A, "Forest");
    t.submit(Choice::PlayLand(forest));
    t.resolve_all();
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert_eq!(spawn(&t), 0);
    t.cast_by(A, "Tenacious Underdog", "blitz");
    t.resolve_all();
    assert_eq!(spawn(&t), 1);
    t.activate(A, "Evolving Wilds", &[]);
    t.until(|t| t.asked() == "search" || t.has_priority() && t.game.stack().is_empty());
    while !t.has_priority() {
        t.whatever();
    }
    t.resolve_all();
    assert_eq!(spawn(&t), 2);
}

/// Thousand-Faced Shadow enters "from your hand" and is attacking.
#[test]
#[ignore = "engine: it is not known that it came from the hand, nor yet that it is attacking"]
fn thousand_faced_shadow() {
    let mut t = main_phase(
        (&["Grizzly Bears", "Hill Giant"], &["Thousand-Faced Shadow"]),
        (&[], &[]),
    );
    t.attack(&["Grizzly Bears", "Hill Giant"]);
    t.to(Step::DeclareBlockers);
    t.give_priority(A);
    let (bears, ninja) = (t.on_field("Grizzly Bears"), t.in_hand(A, "Thousand-Faced Shadow"));
    let ninjutsu = t.activations_of(ninja)[0].clone();
    t.submit(ninjutsu);
    t.submit(Choice::Object(bears));
    t.until(|t| t.has_priority());
    t.resolve_all();
    assert_eq!(t.all_on_field("Hill Giant").len(), 2);
    t.to(Step::PostcombatMain);
    assert_eq!(t.life(B), 20 - 3 - 3 - 1);
}

/// Faldorn: "whenever a land you control enters from exile or you cast a spell from exile".
#[test]
#[ignore = "engine: it is not known that something came from exile onto the battlefield"]
fn faldorn() {
    let s = real(&["Faldorn, Dread Wolf Herald", "Reckless Impulse", "Grizzly Bears"]);
    let s = s
        .field(A, &lands_and(&["Faldorn, Dread Wolf Herald"]))
        .hand(A, &["Reckless Impulse"]);
    let mut t = s.on_top(A, &["Forest", "Grizzly Bears"]).start();
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Reckless Impulse", &[]);
    t.cast_by(A, "Grizzly Bears", &t.ways("Grizzly Bears")[0].1.clone());
    t.resolve_all();
    assert_eq!(t.all_on_field("Wolf").len(), 1);
    let land = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::PlayLand(id) if t.game.exile().contains(id)));
    let land = land.unwrap().clone();
    t.submit(land);
    t.resolve_all();
    assert_eq!(t.all_on_field("Wolf").len(), 2);
}

/// Lethal Vapors: whoever gets rid of it skips their own next turn, once each time.
#[test]
fn lethal_vapors() {
    let mut t = main_phase((&["Lethal Vapors"], &[]), (&[], &["Restoration Angel"]));
    t.activate(B, "Lethal Vapors", &[]);
    t.activate(B, "Lethal Vapors", &[]);
    t.resolve_all();
    assert!(!t.lives("Lethal Vapors"));
    // B skips two turns, and A has turns 2 and 3.
    for turn in [2, 3] {
        t.go_to_turn(turn, Step::Upkeep);
        t.give_priority(A);
        assert_eq!(t.game.active_player(), A, "{turn}");
    }
    t.go_to_turn(4, Step::Upkeep);
    assert_eq!(t.game.active_player(), B);
}

/// Oath of Teferi and planeswalkers that come from elsewhere, and one that it exiles and
/// returns: it is a new one.
#[test]
fn oath_of_teferi() {
    let mut t = main_phase((&["Chandra, Torch of Defiance"], &["Oath of Teferi"]), (&[], &[]));
    let chandra = t.on_field("Chandra, Torch of Defiance");
    let use_it = |t: &mut Table, id: ObjectId| {
        let c = t.activations_of(id)[0].clone();
        t.submit(c);
        while !t.has_priority() || !t.game.stack().is_empty() {
            t.resolve_all();
            t.whatever();
        }
    };
    use_it(&mut t, chandra);
    assert!(t.activations_of(chandra).is_empty());
    t.cast(A, "Oath of Teferi", &[]);
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(at(chandra)));
    t.resolve_all();
    assert!(t.in_exile("Chandra, Torch of Defiance"));
    t.go_to_turn(3, Step::PrecombatMain);
    let chandra = t.on_field("Chandra, Torch of Defiance");
    for _ in 0..2 {
        assert!(!t.activations_of(chandra).is_empty());
        use_it(&mut t, chandra);
    }
    assert!(t.activations_of(chandra).is_empty());
}

/// Perplexing Chimera takes a mutating spell. That is an effect on the spell, and so it is
/// one on the pile that comes of it (rule 702.140f).
#[test]
fn chimera_and_a_mutating_spell() {
    let mut t = main_phase(
        (&["Grizzly Bears"], &["Majestic Auricorn"]),
        (&["Perplexing Chimera"], &[]),
    );
    let bears = t.on_field("Grizzly Bears");
    t.cast_by_at(A, "Majestic Auricorn", "mutate", &[at(bears)]);
    t.until(|t| t.asked() == "may");
    t.yes();
    t.until(|t| t.asked() == "merge_on_top");
    assert_eq!(t.player_to_act(), B, "the spell's controller decides");
    t.yes();
    t.resolve_all();
    assert_eq!((who(&t, "Majestic Auricorn"), who(&t, "Perplexing Chimera")), (B, A));
    assert_eq!((t.life(A), t.life(B)), (20, 24));
}

/// Willbender and a mutating spell with its only target; Cyclonic Rift and Living Death on
/// a pile: one permanent, but all of its cards.
#[test]
fn a_pile_and_other_zones() {
    let mut t = main_phase(
        (&["Grizzly Bears"], &["Majestic Auricorn", "Vulpikeet", "Living Death"]),
        (&["Hill Giant"], &["Cyclonic Rift"]),
    );
    let bears = t.on_field("Grizzly Bears");
    mutate(&mut t, A, "Majestic Auricorn", bears, true);
    t.resolve_all();
    mutate(&mut t, A, "Vulpikeet", bears, true);
    t.resolve_all();
    // Auricorn's trigger happened twice, and Vulpikeet's once.
    assert_eq!((t.life(A), t.pt("Vulpikeet")), (28, (3, 4)));
    t.cast_and_resolve(A, "Living Death", &[]);
    // They were sacrificed after the graveyard was exiled.
    assert_eq!(creatures(&t), Vec::<String>::new());
    assert_eq!(t.game.player(A).graveyard.len(), 4);
    let mut t = main_phase(
        (&["Grizzly Bears"], &["Majestic Auricorn"]),
        (&["Hill Giant"], &["Cyclonic Rift"]),
    );
    let bears = t.on_field("Grizzly Bears");
    mutate(&mut t, A, "Majestic Auricorn", bears, true);
    t.resolve_all();
    let pile = t.target("Majestic Auricorn");
    t.cast_and_resolve(B, "Cyclonic Rift", &[pile]);
    t.in_hand(A, "Grizzly Bears");
    t.in_hand(A, "Majestic Auricorn");
}
