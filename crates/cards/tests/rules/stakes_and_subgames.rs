//! Games within the game (rule 730) and playing for ante (rule 407) together
//! with other rules.

use crate::by_hand_more::*;
use crate::hand_written::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

const ME: Target = Target::Player(A);
const YOU: Target = Target::Player(B);
const C: PlayerId = PlayerId(2);

fn library(t: &Table, p: PlayerId) -> Vec<String> {
    let all = &t.game.players()[p.0 as usize].library;
    let mut all: Vec<_> = all.iter().map(|id| t.game.name(*id)).collect();
    all.sort();
    all
}

fn within(t: &Table) -> u32 {
    t.game.view(A).within
}

fn keep(t: &mut Table) {
    while t.options().contains(&Choice::Keep) {
        t.submit(Choice::Keep);
    }
}

/// Resolves the spell on top, which begins a subgame.
fn begin(t: &mut Table) {
    let before = within(t);
    t.resolve();
    assert_eq!(within(t), before + 1);
    keep(t);
}

fn repeated(names: &[&str], n: usize) -> Vec<String> {
    (0..n).map(|i| names[i % names.len()].to_string()).collect()
}

/// Lands are played and nothing else happens until this can be cast.
fn until_castable(t: &mut Table, p: PlayerId, name: &str) -> Choice {
    for _ in 0..600 {
        if t.has_priority() && t.player_to_act() == p {
            let it = |c: &&Choice| matches!(c, Choice::Cast(id) if t.game.view(p).hand.iter().any(|c| c.id == *id && c.now.name == name));
            if let Some(c) = t.options().iter().find(it) {
                return c.clone();
            }
        }
        let land = t.options().iter().find(|c| matches!(c, Choice::PlayLand(_))).cloned();
        t.submit(land.unwrap_or_else(|| t.options()[0].clone()));
    }
    panic!("{name} can't be cast");
}

fn give_up(t: &mut Table, p: PlayerId) {
    t.game.concede(p).unwrap();
}

/// Rule 730.5: everybody takes all their cards back, also who lost the subgame
/// before the others did.
#[test]
#[ignore = "engine: who loses a subgame before the others do gets no cards back"]
fn three_players_in_a_subgame() {
    let s = setup((&[], &["Shahrazad"]), (&[], &[])).players(3);
    let mut t = s
        .library_size(A, 30)
        .library_size(B, 5)
        .library_size(C, 31)
        .life(C, 15)
        .start();
    t.cast(A, "Shahrazad", &[]);
    begin(&mut t);
    // The one with five cards is out, and the others go on.
    while !t.game.view(A).players[1].lost {
        t.submit(t.options()[0].clone());
    }
    assert_eq!(within(&t), 1);
    give_up(&mut t, C);
    assert_eq!(within(&t), 0);
    assert_eq!((t.life(A), t.life(B), t.life(C)), (20, 10, 7));
    assert_eq!(
        (library(&t, A).len(), library(&t, B).len(), library(&t, C).len()),
        (30, 5, 31)
    );
}

/// Rules 104.4a and 730.3: if both can't draw seven cards it is a draw, and
/// nobody has won it.
#[test]
fn a_draw_in_a_subgame() {
    let s = setup((&["Exquisite Blood"], &["Shahrazad"]), (&[], &[]));
    let mut t = s.library_size(A, 6).library_size(B, 3).life(B, 1).life(A, 9).start();
    t.cast(A, "Shahrazad", &[]);
    t.resolve();
    for _ in 0..2 {
        t.submit(Choice::Keep);
    }
    assert_eq!(t.life(A), 4);
    assert_eq!(t.game.result(), Some(GameResult::Won(A)));
}

/// Rule 730.1b: nothing of one game means anything in the other.
#[test]
fn the_main_game_stays_as_it_was() {
    let mut s = setup(
        (&["Howling Mine"], &["Silence", "Prologue to Phyresis", "Shahrazad"]),
        (&["Serra Angel"], &["Memnite"]),
    )
    .life(B, 13);
    for p in [A, B] {
        s.seat(p).library = repeated(&["Memnite"], 40);
    }
    let mut t = s.start();
    t.cast_and_resolve(A, "Prologue to Phyresis", &[]);
    t.cast_and_resolve(A, "Silence", &[]);
    let mountain = t.all_on_field("Mountain")[0];
    let tap = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == mountain);
    let tap = t.options().iter().find(tap).unwrap().clone();
    t.submit(tap);
    t.cast(A, "Shahrazad", &[]);
    begin(&mut t);
    let you = |t: &Table| t.game.view(B).players[1].clone();
    assert_eq!((you(&t).life, you(&t).poison), (20, 0));
    // They can cast spells there, and draw one card.
    let memnite = until_castable(&mut t, B, "Memnite");
    t.submit(memnite);
    while t.game.view(B).battlefield.is_empty() {
        t.submit(t.options()[0].clone());
    }
    until_castable(&mut t, A, "Memnite");
    give_up(&mut t, B);
    assert_eq!((you(&t).life, you(&t).poison), (6, 1));
    assert_eq!(t.game.player(A).mana.0, [0, 0, 0, 1, 0, 0]);
    assert!(t.lives("Serra Angel") && t.game.turn() == 1);
    t.give_priority(B);
    assert!(!t.castable("Memnite"));
    assert_eq!((library(&t, A).len(), library(&t, B).len()), (39, 40));
}

/// Rule 730.6.
#[test]
fn a_subgame_of_a_subgame() {
    let mut s = setup((&[], &["Shahrazad"]), (&[], &[]));
    for p in [A, B] {
        s.seat(p).library = repeated(&["Plains", "Shahrazad"], 60);
    }
    let mut t = s.start();
    t.cast(A, "Shahrazad", &[]);
    begin(&mut t);
    let again = until_castable(&mut t, A, "Shahrazad");
    let cards = |t: &Table| (t.game.view(A).players[0].library_size, t.game.view(A).hand.len());
    t.submit(again);
    t.whatever();
    let before = (cards(&t), t.game.view(A).battlefield.len());
    while within(&t) == 1 {
        t.submit(Choice::Pass);
    }
    assert_eq!(within(&t), 2);
    keep(&mut t);
    give_up(&mut t, A);
    assert_eq!(within(&t), 1);
    let lives = |t: &Table| [0, 1].map(|i| t.game.view(A).players[i].life);
    assert_eq!(lives(&t), [10, 20]);
    assert_eq!((cards(&t), t.game.view(A).battlefield.len()), before);
    give_up(&mut t, B);
    assert_eq!((within(&t), lives(&t)), (0, [20, 10]));
    assert_eq!((library(&t, A).len(), library(&t, B).len()), (60, 60));
}

/// Rule 730.5: every card comes back, wherever it is when the subgame ends.
#[test]
fn every_card_comes_back() {
    let deck = [
        "City of Brass",
        "Raise the Alarm",
        "Swords to Plowshares",
        "City of Brass",
        "Reality Ripple",
        "Clone",
        "City of Brass",
        "Bonecrusher Giant",
        "Gemrazer",
        "City of Brass",
        "Soul Summons",
        "Behold the Multiverse",
        "City of Brass",
        "Control Magic",
        "Banisher Priest",
        "City of Brass",
        "Delver of Secrets",
        "Illusionary Mask",
        "City of Brass",
        "Grizzly Bears",
    ];
    for seed in 0..12u64 {
        let mut s = setup_and((&[], &["Shahrazad"]), (&[], &[]), &deck);
        for p in [A, B] {
            s.seat(p).library = repeated(&deck, 60);
        }
        let mut t = s.start_with(seed);
        t.cast(A, "Shahrazad", &[]);
        let before = library(&t, A);
        begin(&mut t);
        let mut n = seed;
        for _ in 0..500 {
            if within(&t) == 0 {
                break;
            }
            n = n
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let all = t.options();
            // Passing only every third time, so that something happens.
            let acts: Vec<_> = all.iter().filter(|c| **c != Choice::Pass).collect();
            let from = match (n >> 33).is_multiple_of(3) || acts.is_empty() {
                true => all.to_vec(),
                false => acts.into_iter().cloned().collect(),
            };
            t.submit(from[(n >> 35) as usize % from.len()].clone());
        }
        if within(&t) == 1 {
            give_up(&mut t, B);
        }
        assert_eq!((library(&t, A), library(&t, B)), (before.clone(), before), "{seed}");
        assert!(t.game.battlefield().len() == 80 && t.game.exile().is_empty());
    }
}

/// A copy has a subgame of its own (rule 707.10), and whoever loses life by
/// the first one has less to lose in the second.
#[test]
fn a_copy_of_shahrazad() {
    let s = setup((&["Exquisite Blood"], &["Shahrazad"]), (&[], &["Twincast"]));
    let mut t = s.library_size(A, 20).library_size(B, 20).start();
    t.cast(A, "Shahrazad", &[]);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(B, "Twincast", &[spell]);
    t.resolve();
    begin(&mut t);
    give_up(&mut t, B);
    assert_eq!((within(&t), t.life(B)), (0, 10));
    t.resolve();
    assert_eq!(t.life(A), 30);
    begin(&mut t);
    give_up(&mut t, B);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (35, 5));
}

/// A card that was brought into the subgame belongs to the library after it.
#[test]
fn a_wish_in_a_subgame() {
    let mut s = setup_and(
        (&[], &["Shahrazad", "Burning Wish"]),
        (&[], &[]),
        &["Divination", "Rampant Growth"],
    );
    s.seat(A).sideboard = vec!["Divination".into(), "Rampant Growth".into()];
    for p in [A, B] {
        s.seat(p).library = repeated(&["Mountain", "Burning Wish"], 40);
    }
    let mut t = s.start();
    t.cast(A, "Shahrazad", &[]);
    begin(&mut t);
    let wish = until_castable(&mut t, A, "Burning Wish");
    t.submit(wish);
    while !says(&t, "Divination") {
        let c = [Choice::AutoPay, Choice::Yes, Choice::Pass]
            .into_iter()
            .find(|c| t.options().contains(c));
        t.submit(c.unwrap());
    }
    pick(&mut t, "Divination");
    give_up(&mut t, B);
    assert_eq!(library(&t, A).iter().filter(|n| *n == "Divination").count(), 1);
    assert_eq!(library(&t, A).len(), 41);
    t.cast(A, "Burning Wish", &[]);
    t.resolve();
    t.until(|t| !t.has_priority() || t.game.stack().is_empty());
    if t.options().contains(&Choice::Yes) {
        t.yes();
    }
    assert!(says(&t, "Rampant Growth") && !says(&t, "Divination"));
}

/// Casting it in the main game doesn't make it cost more in the other one, and
/// the other way round (rule 903.8).
#[test]
fn commander_tax_and_a_subgame() {
    let lead = "Isamaru, Hound of Konda";
    let mut s = setup_and((&[], &["Shahrazad"]), (&[], &["Shock"]), &[lead]).commanders(A, &[lead]);
    for p in [A, B] {
        s.seat(p).library = repeated(&["Plains"], 40);
    }
    let mut t = s.start();
    t.cast_commander(A, lead);
    t.resolve();
    t.cast(B, "Shock", &[t.target(lead)]);
    t.resolve();
    t.until(|t| !t.has_priority() || t.in_command(A, lead).is_some());
    if t.options().contains(&Choice::Yes) {
        t.yes();
    }
    assert!(t.in_command(A, lead).is_some());
    t.cast(A, "Shahrazad", &[]);
    begin(&mut t);
    // One Plains is enough there.
    while t.game.view(A).battlefield.iter().all(|c| c.now.controller != A) {
        let land = t.options().iter().find(|c| matches!(c, Choice::PlayLand(_))).cloned();
        t.submit(land.unwrap_or_else(|| t.options()[0].clone()));
    }
    while !(t.has_priority() && t.player_to_act() == A) {
        t.submit(t.options()[0].clone());
    }
    let dog = t.game.view(A).players[0].command[0].id;
    t.submit(Choice::Cast(dog));
    t.whatever();
    give_up(&mut t, B);
    // It was on the stack, so its owner may choose where it goes.
    while t.options().contains(&Choice::Yes) {
        t.yes();
    }
    t.whatever();
    assert!(t.in_command(A, lead).is_some() && within(&t) == 0);
    let free = |t: &Table| {
        let all = BASICS.iter().flat_map(|b| t.all_on_field(b));
        all.filter(|id| t.game.object(*id).is_some_and(|o| !o.tapped && o.owner == A))
            .count()
    };
    let before = free(&t);
    t.cast_commander(A, lead);
    assert_eq!(before - free(&t), 3);
}

/// Somebody who has left the main game isn't in the subgame either.
#[test]
fn who_is_in_a_subgame() {
    let s = setup((&[], &["Shahrazad"]), (&[], &[])).players(3);
    let mut t = s.library_size(A, 20).library_size(C, 20).start();
    t.leave(B);
    t.cast(A, "Shahrazad", &[]);
    begin(&mut t);
    assert!(t.game.view(A).players[1].lost);
    give_up(&mut t, A);
    assert_eq!((within(&t), t.life(A), t.life(C)), (0, 10, 20));
}

/// Somebody else makes the decisions of this turn in the main game, but not
/// those in the subgame (rules 723.1, 730.1b).
#[test]
fn a_controlled_player_in_a_subgame() {
    let s = setup((&["Mindslaver"], &[]), (&[], &["Shahrazad"]));
    let mut t = s.library_size(A, 20).library_size(B, 20).start();
    t.activate(A, "Mindslaver", &[YOU]);
    t.resolve();
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.game.decision().unwrap().acts_for, Some(B));
    t.cast(B, "Shahrazad", &[]);
    t.resolve();
    for _ in 0..2 {
        let d = t.game.decision().unwrap();
        assert_eq!(d.acts_for, None);
        t.submit(Choice::Keep);
    }
    assert_eq!(within(&t), 1);
    give_up(&mut t, B);
    t.give_priority(B);
    assert_eq!(t.game.decision().unwrap().acts_for, Some(B));
}

/// Rule 730.2: it starts like any other game, so a card may begin on the
/// battlefield (rule 103.6a), and whoever goes first draws no card.
#[test]
fn a_leyline_in_a_subgame() {
    let mut s = setup_and((&[], &["Shahrazad"]), (&[], &[]), &["Leyline of Sanctity"]);
    for p in [A, B] {
        s.seat(p).library = repeated(&["Leyline of Sanctity"], 20);
    }
    let mut t = s.start();
    t.cast(A, "Shahrazad", &[]);
    begin(&mut t);
    while t.game.view(A).step == Step::Upkeep || !t.has_priority() {
        let on = |c: &&Choice| matches!(c, Choice::Object(_) | Choice::Yes);
        t.submit(t.options().iter().find(on).unwrap_or(&t.options()[0]).clone());
    }
    let view = t.game.view(A);
    assert!(!view.battlefield.is_empty());
    let cards = |p: usize| {
        let mine = view.battlefield.iter().filter(|c| c.owner.0 as usize == p);
        mine.count() + view.players[p].hand_size
    };
    assert_eq!((cards(0), cards(1)), (7, 7));
}

fn stakes(t: &Table, p: PlayerId) -> usize {
    t.game.players()[p.0 as usize].ante.len()
}

fn owner_of(t: &Table, name: &str) -> PlayerId {
    let all = t.game.battlefield().iter().chain(t.game.exile());
    let dead = t.game.players().iter().flat_map(|p| p.graveyard.iter().chain(&p.hand));
    let mut all = all.chain(dead).filter(|id| t.game.name(**id) == name);
    let id = all.next().expect("it is somewhere");
    t.game.object(*id).unwrap().owner
}

/// Rule 407.4: only the owner of something can ante it.
#[test]
fn a_bird_that_was_taken() {
    let mut t = duel((&["Jeweled Bird"], &[]), (&[], &["Steal Artifact"]));
    t.go_to_turn(2, Step::PrecombatMain);
    let bird = t.target("Jeweled Bird");
    t.cast_and_resolve(B, "Steal Artifact", &[bird]);
    let cards = t.hand_size(B);
    t.activate(B, "Jeweled Bird", &[]);
    t.resolve_all();
    assert!(t.lives("Jeweled Bird"));
    assert_eq!((stakes(&t, A), stakes(&t, B), t.hand_size(B)), (0, 0, cards));
}

/// Rule 800.4n: what somebody has put at stake stays when they leave.
#[test]
fn stakes_of_who_has_left() {
    let deck = vec![("Forest".to_string(), 60)];
    let db = setup((&[], &[]), (&[], &[])).db();
    let config = GameConfig {
        ante: true,
        ..GameConfig::default()
    };
    let mut g = Game::new(db, config, &[deck.clone(), deck.clone(), deck], 3).unwrap();
    g.concede(B).unwrap();
    assert_eq!(g.players().iter().map(|p| p.ante.len()).collect::<Vec<_>>(), [1, 1, 1]);
    g.concede(C).unwrap();
    assert_eq!(g.result(), Some(GameResult::Won(A)));
    let all = g.players().iter().flat_map(|p| &p.ante);
    assert!(all.map(|id| g.object(*id).unwrap().owner).eq([A; 3]));
}

/// Rule 407.3: without ante these cards aren't in the sideboard either, so
/// nothing can bring them into the game.
#[test]
fn no_wish_for_ante_cards() {
    let side = [("Contract from Below".to_string(), 1), ("Divination".to_string(), 1)];
    let db = setup_and(
        (&[], &["Burning Wish"]),
        (&[], &[]),
        &["Contract from Below", "Divination"],
    )
    .db();
    for ante in [true, false] {
        let config = GameConfig {
            ante,
            ..GameConfig::default()
        };
        let seat = SeatCards {
            deck: vec![("Mountain".into(), 60)],
            sideboard: side.to_vec(),
            ..SeatCards::default()
        };
        let g = Game::with_seats(db.clone(), config, &[seat.clone(), seat], 1).unwrap();
        assert_eq!(g.player(A).outside.len(), 1 + ante as usize);
    }
}

/// If the Tablet is gone by then, the other card is still at issue.
#[test]
fn a_tablet_that_is_gone() {
    for pays in [true, false] {
        let s = setup((&["Bronze Tablet"], &[]), (&["Serra Angel"], &["Shatter"]));
        let mut t = s.library_size(A, 9).library_size(B, 9).start();
        t.go_to_turn(3, Step::PrecombatMain);
        let angel = t.target("Serra Angel");
        t.activate(A, "Bronze Tablet", &[angel]);
        let tablet = t.target("Bronze Tablet");
        t.cast(B, "Shatter", &[tablet]);
        t.resolve();
        assert!(t.in_graveyard(A, "Bronze Tablet"));
        t.resolve();
        t.submit(if pays { Choice::Yes } else { Choice::No });
        t.whatever();
        assert!(t.in_exile("Serra Angel") && !t.in_exile("Bronze Tablet"));
        assert_eq!(owner_of(&t, "Serra Angel"), if pays { B } else { A });
    }
    // And without a target nothing happens at all (rule 608.2b).
    let s = setup((&["Bronze Tablet"], &[]), (&["Serra Angel"], &["Unsummon"]));
    let mut t = s.library_size(A, 9).library_size(B, 9).start();
    t.go_to_turn(3, Step::PrecombatMain);
    let angel = t.target("Serra Angel");
    t.activate(A, "Bronze Tablet", &[angel]);
    t.cast(B, "Unsummon", &[angel]);
    t.resolve_all();
    assert!(t.object("Bronze Tablet").tapped && t.life(B) == 20);
}

/// Nobody can pay more life than they have (rule 119.4).
#[test]
fn ten_life_for_the_efreet() {
    for (life, asks) in [(10, true), (9, false)] {
        let s = setup((&["Tempest Efreet"], &[]), (&["Platinum Angel"], &["Hill Giant"]));
        let mut t = s.life(B, life).start();
        t.activate(A, "Tempest Efreet", &[YOU]);
        t.resolve();
        assert_eq!(t.options().contains(&Choice::Yes), asks);
        if asks {
            t.yes();
            assert_eq!((t.life(B), owner_of(&t, "Hill Giant")), (0, B));
            assert!(t.in_graveyard(A, "Tempest Efreet"));
        } else {
            t.whatever();
            assert!(t.holds(A, "Hill Giant") && t.in_graveyard(B, "Tempest Efreet"));
        }
    }
}

/// Rule 701.12a: without a card in their hand nothing is exchanged.
#[test]
#[ignore = "card: Tempest Efreet changes its owner without a card to exchange it for"]
fn nothing_to_exchange_for_the_efreet() {
    let mut t = duel((&["Tempest Efreet"], &[]), (&[], &[]));
    t.activate(A, "Tempest Efreet", &[YOU]);
    t.resolve();
    t.no();
    t.whatever();
    assert!(t.in_graveyard(A, "Tempest Efreet"));
    assert_eq!(owner_of(&t, "Tempest Efreet"), A);
}

/// The Efreet goes to their graveyard from anywhere, also from exile.
#[test]
fn an_exiled_efreet() {
    let mut t = duel((&["Tempest Efreet"], &[]), (&["Leyline of the Void"], &["Hill Giant"]));
    t.activate(A, "Tempest Efreet", &[YOU]);
    assert!(t.in_exile("Tempest Efreet"));
    t.resolve();
    t.no();
    t.whatever();
    assert!(t.in_graveyard(B, "Tempest Efreet") && t.holds(A, "Hill Giant"));
}

/// It isn't destroyed, and with your own artifact nothing changes hands.
#[test]
fn fiends_and_other_artifacts() {
    let mut t = duel((&["Timmerian Fiends"], &[]), (&["Darksteel Ingot"], &[]));
    t.activate(A, "Timmerian Fiends", &[t.target("Darksteel Ingot")]);
    t.resolve();
    t.no();
    t.whatever();
    assert!(t.in_graveyard(A, "Darksteel Ingot") && t.in_graveyard(B, "Timmerian Fiends"));
    // Another player controls it, but the owner is asked.
    let mut t = duel(
        (&["Timmerian Fiends"], &["Steal Artifact"]),
        (&["Darksteel Ingot"], &[]),
    );
    let ingot = t.target("Darksteel Ingot");
    t.cast_and_resolve(A, "Steal Artifact", &[ingot]);
    t.activate(A, "Timmerian Fiends", &[ingot]);
    t.resolve();
    assert_eq!(t.asked_player(), B);
    t.yes();
    assert_eq!((stakes(&t, B), owner_of(&t, "Darksteel Ingot")), (1, B));
    assert!(t.lives("Darksteel Ingot"));
}

/// A card that you own now goes to your graveyard, and comes back for you.
#[test]
fn what_you_own_now() {
    let mut t = duel(
        (&["Tempest Efreet"], &["Unsummon", "Raise Dead"]),
        (&["Mind Stone"], &["Grizzly Bears"]),
    );
    t.activate(A, "Tempest Efreet", &[YOU]);
    t.resolve();
    t.no();
    t.whatever();
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    t.cast_and_resolve(A, "Unsummon", &[t.target("Grizzly Bears")]);
    assert!(t.holds(A, "Grizzly Bears"));
    let efreet = dead(&t, B, "Tempest Efreet");
    let raise = t.in_hand(A, "Raise Dead");
    assert!(!t.options().contains(&Choice::Cast(raise)) && t.game.object(efreet.object().unwrap()).unwrap().owner == B);
    let _ = ME;
}

/// Rule 800.4a: with a player goes what they own now, and what they once
/// owned stays.
#[test]
fn an_old_owner_leaves() {
    let s = setup((&["Tempest Efreet"], &[]), (&[], &["Grizzly Bears"])).players(3);
    let mut t = s.start();
    t.activate(A, "Tempest Efreet", &[YOU]);
    t.resolve();
    t.no();
    t.whatever();
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    t.leave(B);
    assert!(t.lives("Grizzly Bears"));
    let all = t.game.players().iter().flat_map(|p| &p.graveyard);
    assert_eq!(all.filter(|id| t.game.name(**id) == "Tempest Efreet").count(), 0);
}

/// Rule 701.12a: no card in the library, no exchange.
#[test]
fn darkpact_without_a_library() {
    let mut s = setup_and((&[], &["Darkpact"]), (&[], &[]), &["Serra Angel"]);
    s.seat(B).ante = vec!["Serra Angel".into()];
    s.seat(A).library = vec![];
    let mut t = s.start();
    let angel = t.game.players()[1].ante[0];
    t.cast_and_resolve(A, "Darkpact", &[Target::Object(angel)]);
    let all: Vec<ObjectId> = t.game.players().iter().flat_map(|p| p.ante.clone()).collect();
    assert_eq!(all.len(), 1);
    assert_eq!(t.game.object(all[0]).unwrap().owner, A);
    assert!(library(&t, A).is_empty());
}
