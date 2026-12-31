//! What players choose: odd or even, colors, players, modes with a price, and
//! places in a library; and what makes cards something else.

use crate::real::*;
use crate::table::*;
use rules_core::*;

const C: PlayerId = PlayerId(2);

/// Answers questions with their first option and lets everything resolve.
fn settle(t: &mut Table) {
    t.whatever();
    while !t.game.stack().is_empty() {
        t.resolve();
        t.whatever();
    }
}

fn word(w: &str) -> Choice {
    Choice::Word(w.into())
}

/// Zero is even (rule 107.1a and rulings), so a token goes with the even ones.
#[test]
fn extinction_event() {
    for choice in ["odd", "even"] {
        let mut t = duel(
            (&["Grizzly Bears"], &["Extinction Event", "Raise the Alarm"]),
            (&["Trained Armodon"], &[]),
        );
        t.cast_and_resolve(A, "Raise the Alarm", &[]);
        t.cast(A, "Extinction Event", &[]);
        t.resolve();
        t.submit(word(choice));
        let even = choice == "even";
        assert_eq!(t.in_exile("Grizzly Bears"), even);
        assert_eq!(t.in_exile("Trained Armodon"), !even);
        assert_eq!(t.lives("Grizzly Bears"), !even);
        assert_eq!(t.all_on_field("Soldier").len(), if even { 0 } else { 2 });
    }
}

#[test]
fn ashlings_prerogative() {
    let mut t = duel(
        (
            &["Grizzly Bears"],
            &["Ashling's Prerogative", "Hill Giant", "Trained Armodon"],
        ),
        (&[], &[]),
    );
    t.cast(A, "Ashling's Prerogative", &[]);
    t.resolve();
    t.submit(word("even"));
    assert!(t.now("Grizzly Bears").has(&Keyword::Haste));
    t.cast_and_resolve(A, "Hill Giant", &[]);
    t.cast_and_resolve(A, "Trained Armodon", &[]);
    assert!(!t.object("Hill Giant").tapped && t.now("Hill Giant").has(&Keyword::Haste));
    assert!(t.object("Trained Armodon").tapped && !t.now("Trained Armodon").has(&Keyword::Haste));
}

/// Rule 700.2i: up to five {P} in all, and the same mode more than once.
#[test]
fn season_of_loss() {
    let mut t = duel(
        (&["Grizzly Bears", "Hill Giant"], &["Season of Loss"]),
        (&["Craw Wurm", "Storm Crow"], &[]),
    );
    t.cast(A, "Season of Loss", &[]);
    let modes = |t: &Table| -> Vec<usize> {
        let all = t.options().iter();
        all.filter_map(|c| match c {
            Choice::Mode(n) => Some(*n),
            _ => None,
        })
        .collect()
    };
    assert_eq!(modes(&t), [0, 1, 2]);
    t.submit(Choice::Mode(0));
    t.submit(Choice::Mode(0));
    assert_eq!(modes(&t), [0, 1, 2]);
    t.submit(Choice::Mode(1));
    // One {P} is left.
    if t.asked() == "choose_mode" {
        assert_eq!(modes(&t), [0]);
        t.submit(Choice::Done);
    }
    let hand = t.hand_size(A);
    settle(&mut t);
    // Two creatures of each player died, and two of them were A's.
    let creatures = ["Grizzly Bears", "Hill Giant", "Craw Wurm", "Storm Crow"];
    assert!(creatures.iter().all(|n| !t.lives(n)));
    assert_eq!(t.hand_size(A), hand + 2);
}

/// Friend or foe: every player is one of the two.
#[test]
fn pirs_whim() {
    let mut t = setup((&["Sol Ring"], &["Pir's Whim"]), (&["Mind Stone"], &[]))
        .players(3)
        .start();
    let stones = t.all_on_field("Mind Stone");
    let of = |t: &Table, p: PlayerId| {
        t.game
            .battlefield()
            .iter()
            .filter(|id| t.game.object(**id).unwrap().owner == p)
            .count()
    };
    let before = [of(&t, A), of(&t, B), of(&t, C)];
    t.cast(A, "Pir's Whim", &[]);
    t.resolve();
    // A and C are friends.
    t.submit(Choice::Player(A));
    t.submit(Choice::Player(C));
    t.submit(Choice::Done);
    settle(&mut t);
    let after = [of(&t, A), of(&t, B), of(&t, C)];
    assert_eq!(after, [before[0] + 1, before[1] - 1, before[2] + 1]);
    assert_eq!(t.all_on_field("Mind Stone").len(), stones.len() - 1);
}

/// "The color or colors of your choice" (rule 105.3).
#[test]
fn prismatic_lace() {
    let mut t = duel((&["Grizzly Bears"], &["Prismatic Lace"]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Prismatic Lace", &[bears]);
    t.resolve();
    t.submit(Choice::Color(Color::R));
    t.submit(Choice::Color(Color::U));
    t.submit(Choice::Done);
    assert_eq!(t.now("Grizzly Bears").colors, [Color::U, Color::R].into());
}

/// "Just beneath the top X cards" and "third from the top": with fewer cards
/// there it goes to the bottom (rule 401.7).
#[test]
fn places_in_a_library() {
    for (x, there) in [(0, 0), (2, 2), (4, 3)] {
        let mut t = setup((&["Grizzly Bears"], &["Unexpectedly Absent"]), (&[], &[]))
            .library_size(A, 3)
            .start();
        let bears = t.target("Grizzly Bears");
        t.cast(A, "Unexpectedly Absent", &[]);
        while !t.has_priority() {
            let options = t.options().to_vec();
            let c = match t.asked().as_str() {
                "choose_x" => Choice::Number(x),
                "choose_target" => Choice::Target(bears),
                _ => options[0].clone(),
            };
            t.submit(c);
        }
        t.resolve_all();
        let library = &t.game.player(A).library;
        // The top of the library is the last one.
        let place = library.iter().rev().position(|id| t.game.name(*id) == "Grizzly Bears");
        assert_eq!(place, Some(there), "X = {x}");
    }
}

/// The hand goes to the bottom, and as many cards come back; the spell itself
/// is not in the hand any more.
#[test]
fn arjun() {
    let mut t = duel(
        (&["Arjun, the Shifting Flame"], &["Opt", "Grizzly Bears", "Hill Giant"]),
        (&[], &[]),
    );
    t.cast(A, "Opt", &[]);
    t.resolve();
    // In any order.
    assert!(!t.has_priority());
    t.whatever();
    assert_eq!(t.hand_size(A), 2);
    assert!(!t.holds(A, "Grizzly Bears"));
    let library = &t.game.player(A).library;
    let mut last: Vec<_> = library[..2].iter().map(|id| t.game.name(*id)).collect();
    last.sort();
    assert_eq!(last, ["Grizzly Bears", "Hill Giant"]);
}

/// Only cards that it exiled itself, and only creature cards.
#[test]
fn emperor_of_bones() {
    let emperor = "Emperor of Bones";
    let mut s = setup_and((&[emperor], &[]), (&[], &[]), &["Craw Wurm"]);
    s.seat(B).graveyard = vec!["Craw Wurm".into()];
    let mut t = s.start();
    let card = t.game.player(B).graveyard[0];
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(Target::Object(card)));
    settle(&mut t);
    assert!(t.in_exile("Craw Wurm"));
    t.activate(A, emperor, &[]);
    settle(&mut t);
    assert_eq!(counters(&t, emperor, "+1/+1"), 2);
    assert_eq!(counters(&t, "Craw Wurm", "finality"), 1);
    assert!(t.now("Craw Wurm").has(&Keyword::Haste) && t.now("Craw Wurm").controller == A);
    t.to(Step::End);
    settle(&mut t);
    assert!(t.in_exile("Craw Wurm"));
}

/// "Two target cards from an opponent's graveyard": both from the same one.
#[test]
fn deadeye_tracker() {
    let mut s = setup_and((&["Deadeye Tracker"], &[]), (&[], &[]), &["Opt", "Craw Wurm"]).players(3);
    s.seat(B).graveyard = vec!["Opt".into(), "Craw Wurm".into()];
    s.seat(C).graveyard = vec!["Opt".into(), "Craw Wurm".into()];
    s.seat(A).graveyard = vec!["Opt".into(), "Craw Wurm".into()];
    let mut t = s.start();
    let ability = t.activations("Deadeye Tracker")[0].clone();
    t.submit(ability);
    assert_eq!((t.asked().as_str(), t.options().len()), ("choose_target", 4));
    let first = Target::Object(t.game.player(C).graveyard[0]);
    t.submit(Choice::Target(first));
    let second = Target::Object(t.game.player(C).graveyard[1]);
    assert_eq!(t.options(), [Choice::Target(second)]);
}

/// "As long as enchanted artifact isn't a creature, it's an artifact creature":
/// what it does itself does not stop it (rule 613.6).
#[test]
fn animate_artifact() {
    let mut t = duel((&["Mind Stone", "Mishra's Factory"], &["Animate Artifact"]), (&[], &[]));
    let stone = t.target("Mind Stone");
    t.cast_and_resolve(A, "Animate Artifact", &[stone]);
    assert_eq!(t.pt("Mind Stone"), (2, 2));
    assert!(t.now("Mind Stone").is(CardType::Artifact));
    assert_eq!(t.activations("Mind Stone").len(), 1);
}

/// One turns a creature into an artifact, the other makes it none any more, and
/// both in the order in which they were used.
#[test]
fn neurok_transmuter() {
    let mut t = duel((&["Neurok Transmuter", "Grizzly Bears"], &[]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    let is = |t: &Table| {
        (
            t.now("Grizzly Bears").is(CardType::Artifact),
            t.now("Grizzly Bears").colors.clone(),
        )
    };
    assert_eq!(t.activations("Neurok Transmuter").len(), 1);
    t.activate(A, "Neurok Transmuter", &[bears]);
    settle(&mut t);
    assert_eq!(is(&t), (true, [Color::G].into()));
    let both = t.activations("Neurok Transmuter");
    assert_eq!(both.len(), 2);
    t.submit(both[1].clone());
    settle(&mut t);
    assert_eq!(is(&t), (false, [Color::U].into()));
    assert!(t.now("Grizzly Bears").is_creature());
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(is(&t), (false, [Color::G].into()));
}

/// Without abilities it doesn't do anything as it enters either (rulings on
/// such cards: "enters" abilities don't trigger).
#[test]
fn xu_ifit() {
    let xu = "Xu-Ifit, Osteoharmonist";
    let mut s = setup_and((&[xu], &[]), (&[], &[]), &["Wall of Omens"]);
    s.seat(A).graveyard = vec!["Wall of Omens".into()];
    let mut t = s.start();
    let wall = Target::Object(t.game.player(A).graveyard[0]);
    t.activate(A, xu, &[wall]);
    t.resolve();
    assert!(t.game.stack().is_empty());
    let now = t.now("Wall of Omens");
    assert!(now.is_a("Skeleton") && now.is_a("Wall") && !now.has(&Keyword::Defender));
    assert!(now.abilities.is_empty());
}

/// Rule 113.6b: a creature everywhere but on the battlefield.
#[test]
fn grist() {
    let grist = "Grist, the Hunger Tide";
    let mut s = setup(
        (&[], &[grist, "Disfigure", "Essence Scatter"]),
        (&[], &["Essence Scatter"]),
    );
    s.seat(A).graveyard = vec![grist.into()];
    let mut t = s.start();
    let there = [t.game.player(A).hand[0], t.game.player(A).graveyard[0]];
    let is_insect = |t: &Table, id: ObjectId| {
        let c = t.game.characteristics(id).unwrap();
        c.is_creature() && c.is_a("Insect") && c.is(CardType::Planeswalker) && c.power == Some(1)
    };
    assert!(there.iter().all(|id| is_insect(&t, *id)));
    t.cast(A, grist, &[]);
    let spell = t.game.stack()[0].id;
    assert!(is_insect(&t, spell));
    // So a creature spell can be countered.
    t.give_priority(B);
    assert!(t.castable("Essence Scatter"));
    t.resolve_all();
    assert!(!t.now(grist).is_creature() && t.now(grist).is(CardType::Planeswalker));
    assert_eq!(counters(&t, grist, "loyalty"), 3);
}

/// "Equip planeswalker": what it is attached to is a creature because of it,
/// and has +1/+1 for each loyalty counter.
#[test]
fn luxior() {
    let gift = "Luxior, Giada's Gift";
    let mut t = duel((&[gift, "Jace Beleren", "Grizzly Bears"], &[]), (&[], &[]));
    let jace = t.target("Jace Beleren");
    let equip = t.activations(gift);
    assert_eq!(equip.len(), 2);
    for c in equip {
        t.give_priority(A);
        let mut game = t.game.clone();
        game.submit(&c).unwrap();
        if game.decision().unwrap().options.contains(&Choice::Target(jace)) || game.stack().len() == 1 {
            t.submit(c);
            break;
        }
    }
    settle(&mut t);
    let now = t.now("Jace Beleren");
    assert!(now.is_creature() && !now.is(CardType::Planeswalker));
    let loyalty = counters(&t, "Jace Beleren", "loyalty") as i32;
    assert_eq!(t.pt("Jace Beleren"), (loyalty, loyalty));
    // It stays there.
    t.go_to_turn(2, Step::Upkeep);
    assert!(t.now("Jace Beleren").is_creature());
}

/// A creature type other than Wall.
#[test]
fn unnatural_selection() {
    let mut t = duel((&["Unnatural Selection", "Grizzly Bears"], &[]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    t.activate(A, "Unnatural Selection", &[bears]);
    t.resolve();
    assert!(!t.options().contains(&word("Wall")) && t.options().contains(&word("Goblin")));
    t.submit(word("Goblin"));
    let now = t.now("Grizzly Bears");
    assert!(now.is_a("Goblin") && !now.is_a("Bear"));
}

/// Rule 603.10a: "total mana value 6 or less" of all that are found.
#[test]
fn protean_hulk() {
    let mut s = setup_and(
        (&["Protean Hulk"], &["Murder"]),
        (&[], &[]),
        &["Grizzly Bears", "Hill Giant", "Craw Wurm"],
    );
    let library = [
        "Craw Wurm",
        "Hill Giant",
        "Grizzly Bears",
        "Grizzly Bears",
        "Grizzly Bears",
    ];
    s.seat(A).library = library.map(String::from).to_vec();
    let mut t = s.start();
    let hulk = t.target("Protean Hulk");
    t.cast(A, "Murder", &[hulk]);
    t.until(|t| !t.has_priority());
    let named = |t: &Table, name: &str| {
        let all = t
            .options()
            .iter()
            .filter(|c| matches!(c, Choice::Object(id) if t.game.name(*id) == name));
        all.cloned().collect::<Vec<_>>()
    };
    let giant = named(&t, "Hill Giant")[0].clone();
    t.submit(giant);
    assert!(named(&t, "Craw Wurm").is_empty());
    let bears = named(&t, "Grizzly Bears")[0].clone();
    t.submit(bears);
    if !t.has_priority() {
        assert!(named(&t, "Grizzly Bears").is_empty());
        settle(&mut t);
    }
    assert!(t.lives("Hill Giant") && t.lives("Grizzly Bears"));
}
