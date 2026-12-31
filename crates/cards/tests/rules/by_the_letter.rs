//! Cards whose definition is easy to get almost right.

use crate::gone_by_then::settle;
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn object(t: &mut Table, name: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).cloned();
    t.submit(c.expect("it is among the options"));
}

fn tapped_lands(t: &Table) -> usize {
    let names = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    let all = names.iter().flat_map(|n| t.all_on_field(n));
    all.filter(|id| t.game.object(*id).unwrap().tapped).count()
}

fn permanents(t: &Table, p: PlayerId) -> usize {
    let all = t.game.battlefield().iter();
    all.filter(|id| t.game.controller(**id) == Some(p)).count()
}

/// The mana value of the card that was discarded for it, not of one that was drawn.
#[test]
fn the_card_it_discarded() {
    let mut t = setup((&[], &["Summon: Kujata", "Air Elemental"]), (&[], &[]))
        .library_size(A, 20)
        .start();
    t.cast(A, "Summon: Kujata", &[]);
    settle(&mut t);
    t.go_to_turn(3, Step::PrecombatMain);
    settle(&mut t);
    let life = t.life(B);
    t.go_to_turn(5, Step::PrecombatMain);
    while t.has_priority() && !t.game.stack().is_empty() {
        t.resolve();
    }
    object(&mut t, "Air Elemental");
    settle(&mut t);
    assert_eq!(life - t.life(B), 5);
}

/// Every exiled card does what its own colour or type says.
#[test]
fn one_thing_for_each_colour() {
    let name = "Culmination of Studies";
    let top = ["Lightning Bolt", "Counsel of the Soratami", "Forest", "Shock", "Shock"];
    let mut t = setup_and((&[], &[name]), (&[], &[]), &top).on_top(A, &top).start();
    t.give_priority(A);
    let id = t.in_hand(A, name);
    t.submit(Choice::Cast(id));
    t.submit(Choice::Number(3));
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert!(t.holds(A, "Shock"));
    assert_eq!((t.hand_size(A), t.life(B)), (1, 19));
    assert_eq!(t.all_on_field("Treasure").len(), 1);
}

/// One target, and one more for each time it was kicked (rules 601.2c, 702.33c).
#[test]
#[ignore = "card: a kicker that was paid twice adds no targets"]
fn one_target_more_for_each_kick() {
    let mut t = duel((&[], &["Comet Storm"]), (&["Grizzly Bears", "Memnite"], &[]));
    t.give_priority(A);
    let id = t.in_hand(A, "Comet Storm");
    let bears = Choice::Target(t.target("Grizzly Bears"));
    let memnite = Choice::Target(t.target("Memnite"));
    let wanted = [Choice::Number(2), bears, memnite, Choice::Target(Target::Player(B))];
    t.submit(Choice::Cast(id));
    let mut kicked = 0;
    while t.asked() != "pay_mana" {
        let c = match t.asked().as_str() {
            "pay_extra" if kicked == 2 => Choice::No,
            "pay_extra" => {
                kicked += 1;
                Choice::Yes
            }
            _ => wanted.iter().find(|c| t.options().contains(c)).unwrap().clone(),
        };
        t.submit(c);
    }
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!(t.life(B), 18);
    assert!(!t.lives("Grizzly Bears") && !t.lives("Memnite"));
}

/// Loyalty counters are counters: the ones it enters with, and the ones a loyalty ability costs
/// (rules 122.6, 606.4).
#[test]
fn loyalty_counters_too() {
    let mut t = duel((&["All Will Be One"], &["Sorin Markov"]), (&[], &[]));
    let you = Choice::Target(Target::Player(B));
    t.cast(A, "Sorin Markov", &[]);
    t.resolve();
    t.submit(you.clone());
    t.resolve_all();
    assert_eq!(t.life(B), 16);
    let up = t.activations("Sorin Markov")[0].clone();
    t.submit(up);
    while t.asked() == "choose_target" {
        t.submit(you.clone());
    }
    t.resolve_all();
    assert_eq!(t.life(B), 12);
}

/// Without an untapped Mountain the land goes to the graveyard, and nothing is sacrificed for it.
#[test]
fn an_untapped_mountain() {
    let name = "Balduvian Trading Post";
    let play = |t: &mut Table| {
        t.give_priority(A);
        let id = t.in_hand(A, name);
        t.submit(Choice::PlayLand(id));
        settle(t);
        (t.lives(name), t.in_graveyard(A, name))
    };
    for (land, enters) in [("Mountain", true), ("Forest", false)] {
        let mut t = real(&[name]).field(A, &[land]).hand(A, &[name]).start();
        assert_eq!(play(&mut t), (enters, !enters));
        assert_eq!(t.lives(land), !enters);
    }
    let names = [name, "Shock"];
    let mut t = real(&names).field(A, &["Mountain"]).hand(A, &names).start();
    t.cast_and_resolve(A, "Shock", &[Target::Player(B)]);
    assert_eq!(play(&mut t), (false, true));
    assert!(t.lives("Mountain"));
}

/// Haste for a creature that was put onto the battlefield from a graveyard, but not for one that was cast
/// from the hand.
#[test]
#[ignore = "card: gives haste to every nontoken creature"]
fn not_from_the_hand() {
    let hand = ["Grizzly Bears", "Reanimate", "Shock"];
    let mut t = duel((&["Chainer, Nightmare Adept"], &hand), (&[], &[]));
    let haste = |t: &Table| t.now("Grizzly Bears").has(&Keyword::Haste);
    t.cast(A, "Grizzly Bears", &[]);
    settle(&mut t);
    assert!(!haste(&t));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Shock", &[bears]);
    settle(&mut t);
    let buried = &t.game.player(A).graveyard;
    let bears = *buried.iter().find(|c| t.game.name(**c) == "Grizzly Bears").unwrap();
    t.cast(A, "Reanimate", &[Target::Object(bears)]);
    settle(&mut t);
    assert!(haste(&t));
}

/// Its controller taps the permanent or you get a Vampire, which is no choice if it is tapped already.
#[test]
#[ignore = "card: a permanent that is tapped already can be tapped for it"]
fn tapped_already() {
    for (tapped_before, answer) in [(false, Choice::Yes), (false, Choice::No), (true, Choice::Yes)] {
        let mut t = duel((&["Charismatic Conqueror"], &[]), (&[], &["Sol Ring"]));
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(B, "Sol Ring", &[]);
        t.resolve();
        if tapped_before {
            t.give_priority(B);
            let ring = t.on_field("Sol Ring");
            let taps = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == ring);
            let tap = t.options().iter().find(taps).cloned();
            t.submit(tap.unwrap());
        }
        t.resolve();
        assert_eq!(t.asked() == "may", !tapped_before);
        if !tapped_before {
            assert_eq!(t.player_to_act(), B);
            t.submit(answer.clone());
        }
        settle(&mut t);
        let vampire = tapped_before || answer == Choice::No;
        assert_eq!(t.all_on_field("Vampire").len(), usize::from(vampire));
        assert_eq!(t.object("Sol Ring").tapped, tapped_before || !vampire);
    }
}

/// In each of your turns, at any time, and only the first equip is free.
#[test]
fn the_first_equip_is_free() {
    let field = ["Forge Anew", "Bonesplitter", "Grizzly Bears", "Hill Giant"];
    let mut t = duel((&field, &[]), (&[], &[]));
    t.go_to_turn(3, Step::Upkeep);
    for (name, pt, tapped) in [("Grizzly Bears", (4, 2), 0), ("Hill Giant", (5, 3), 1)] {
        let who = t.target(name);
        t.activate(A, "Bonesplitter", &[who]);
        t.resolve_all();
        assert_eq!((t.pt(name), tapped_lands(&t)), (pt, tapped));
    }
    t.go_to_turn(4, Step::PrecombatMain);
    t.give_priority(A);
    assert!(t.activations("Bonesplitter").is_empty());
}

/// Two cards can't be milled from a library of one (rule 701.17b).
#[test]
#[ignore = "engine: a player may choose to mill more cards than there are"]
fn no_two_cards_to_mill() {
    let mut t = setup((&["Hedge Shredder", "Grizzly Bears"], &[]), (&[], &[]))
        .library_size(A, 1)
        .start();
    t.give_priority(A);
    let crew = t.activations("Hedge Shredder")[0].clone();
    t.submit(crew);
    t.whatever();
    t.resolve_all();
    t.attack(&["Hedge Shredder"]);
    t.resolve();
    assert!(t.has_priority(), "it asks whether to mill");
}

/// Two lands, whichever of them is the Swamp and whichever the Forest.
#[test]
fn a_swamp_and_a_forest() {
    let names = ["Jarad, Golgari Lich Lord", "Overgrown Tomb"];
    for first in 0..2 {
        let mut s = real(&names).field(A, &["Swamp", "Overgrown Tomb", "Plains"]);
        s.seat(A).graveyard = vec![names[0].into()];
        let mut t = s.start();
        t.give_priority(A);
        let is = |c: &&Choice| matches!(c, Choice::Activate { .. });
        let c = t.options().iter().find(is).cloned();
        t.submit(c.unwrap());
        while !t.has_priority() {
            let last = t.options().len() - 1;
            t.submit(t.options()[first.min(last)].clone());
        }
        t.resolve_all();
        assert!(t.holds(A, names[0]));
        assert!(!t.lives("Swamp") && !t.lives("Overgrown Tomb") && t.lives("Plains"));
    }
}

/// What it put onto the battlefield doesn't set it off again.
#[test]
fn not_by_its_own_doing() {
    let hand = ["Forest", "Memnite", "Ornithopter"];
    let mut t = duel((&["Kodama of the East Tree"], &hand), (&[], &[]));
    t.give_priority(A);
    let id = t.in_hand(A, "Forest");
    t.submit(Choice::PlayLand(id));
    t.resolve();
    object(&mut t, "Memnite");
    settle(&mut t);
    assert!(t.lives("Memnite") && t.holds(A, "Ornithopter"));
}

/// One Island isn't two, so it stays tapped and the Island stays.
#[test]
fn it_needs_two_islands() {
    let mut t = real(&["Leviathan"])
        .field(A, &["Leviathan", "Island", "Plains"])
        .start();
    t.go_to_turn(3, Step::Upkeep);
    t.resolve();
    while !t.has_priority() {
        let yes = t.options().contains(&Choice::Yes);
        let c = if yes { Choice::Yes } else { t.options()[0].clone() };
        t.submit(c);
    }
    assert!(t.lives("Island"));
}

/// Overloaded it copies all of them, and each copy is cast.
#[test]
fn every_one_of_them_is_copied() {
    let buried = ["Lightning Bolt", "Counsel of the Soratami", "Shock"];
    let mut s = setup_and((&[], &["Mizzix's Mastery"]), (&[], &[]), &buried);
    s.seat(A).graveyard = buried.map(Into::into).into();
    let mut t = s.start();
    t.cast_by(A, "Mizzix's Mastery", "overload");
    t.resolve();
    while !t.has_priority() {
        let you = Choice::Target(Target::Player(B));
        let c = if t.options().contains(&you) {
            you
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!((t.life(B), t.hand_size(A)), (15, 2));
}

/// All five colours are paid for, but only for the chosen type.
#[test]
fn five_colours_less() {
    let hand = ["Morophon, the Boundless", "Sliver Queen", "Elite Vanguard"];
    let all = [&hand[..], &["Wastes"]].concat();
    let mut t = real(&all).field(A, &["Wastes"; 7]).hand(A, &hand).start();
    t.cast(A, hand[0], &[]);
    t.resolve();
    t.submit(Choice::Word("Sliver".into()));
    settle(&mut t);
    assert!(t.castable("Sliver Queen") && !t.castable("Elite Vanguard"));
    t.cast(A, "Sliver Queen", &[]);
    settle(&mut t);
    assert_eq!(t.pt("Sliver Queen"), (8, 8));
}

/// An artifact land is played as a land and never cast (rule 305.9), so it can't use the artifact's turn.
#[test]
#[ignore = "card: a second land can be played in place of the artifact"]
fn an_artifact_land_is_a_land() {
    let field = ["Muldrotha, the Gravetide", "Exploration"];
    let buried = [
        "Seat of the Synod",
        "Vault of Whispers",
        "Memnite",
        "Ornithopter",
        "Sol Ring",
    ];
    let mut s = setup_and((&field, &[]), (&[], &[]), &buried);
    s.seat(A).graveyard = buried.map(Into::into).into();
    let mut t = s.start();
    t.give_priority(A);
    let from_there = |t: &Table, name: &str| {
        let is = |c: &&Choice| match c {
            Choice::PlayLand(id) | Choice::Cast(id) => t.game.name(*id) == name,
            Choice::PlayLandAs { object, .. } | Choice::CastAs { object, .. } => t.game.name(*object) == name,
            _ => false,
        };
        t.options().iter().find(is).cloned()
    };
    let land = from_there(&t, "Seat of the Synod").unwrap();
    t.submit(land);
    settle(&mut t);
    assert_eq!(from_there(&t, "Vault of Whispers"), None);
    // One as the artifact and one as the creature.
    for name in ["Memnite", "Ornithopter"] {
        let c = from_there(&t, name).unwrap();
        t.submit(c);
        settle(&mut t);
        assert!(t.lives(name));
    }
    assert_eq!(from_there(&t, "Sol Ring"), None);
}

/// With an even X its mana value is odd, and it can be cast; with an odd X it can't (rule 601.2e).
#[test]
#[ignore = "engine: a forbidden mana value can be chosen with X"]
fn only_an_even_x() {
    let hand = ["Blaze", "Shock", "Counsel of the Soratami", "Memnite"];
    let mut t = duel((&["Void Winnower"], &[]), (&[], &hand));
    t.go_to_turn(2, Step::PrecombatMain);
    assert!(t.castable("Shock") && t.castable("Counsel of the Soratami"));
    assert!(!t.castable("Memnite"), "zero is even");
    let id = t.in_hand(B, "Blaze");
    t.submit(Choice::Cast(id));
    for c in t.options() {
        assert!(matches!(c, Choice::Number(x) if x % 2 == 0), "{c:?}");
    }
}

/// The card it exiled instead is cast for life, and only for life.
#[test]
fn for_life_only() {
    let field = ["Valgavoth, Terror Eater", "Swamp", "Swamp", "Swamp"];
    let mut t = real(&["Valgavoth, Terror Eater", "Murder", "Hill Giant"])
        .field(A, &field)
        .hand(A, &["Murder"])
        .field(B, &["Hill Giant"])
        .start();
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Murder", &[giant]);
    assert!(t.in_exile("Hill Giant"));
    t.give_priority(A);
    let ways = t.ways("Hill Giant");
    assert_eq!(ways.len(), 1);
    t.cast_by(A, "Hill Giant", &ways[0].1);
    settle(&mut t);
    assert!(t.lives("Hill Giant"));
    assert_eq!(t.life(A), 16);
}

/// One copy more, unless there is none to begin with.
#[test]
fn one_more_than_no_copies() {
    for (before, damage) in [(false, 1), (true, 3)] {
        let hand = ["Grapeshot", "Memnite"];
        let mut t = duel((&["Twinning Staff"], &hand), (&[], &[]));
        if before {
            t.cast_and_resolve(A, "Memnite", &[]);
        }
        t.cast(A, "Grapeshot", &[Target::Player(B)]);
        settle(&mut t);
        assert_eq!(20 - t.life(B), damage);
    }
}

/// Twice as many and four more, in the order the milling player likes (rule 616.1).
#[test]
fn twice_as_many_and_four_more() {
    let field = ["Bruvac the Grandiloquent", "The Water Crystal"];
    let mut t = setup((&field, &["Mind Sculpt"]), (&[], &[]))
        .library_size(B, 40)
        .start();
    t.cast(A, "Mind Sculpt", &[Target::Player(B)]);
    t.resolve();
    if !t.has_priority() {
        assert_eq!(t.player_to_act(), B);
        t.whatever();
    }
    assert!([18, 22].contains(&t.game.player(B).graveyard.len()));
}

/// Half a black symbol is a black symbol, so it can be paid with life (rule 107.4e).
#[test]
fn half_a_black_symbol() {
    let names = ["K'rrik, Son of Yawgmoth", "Rakdos Cackler"];
    let mut t = real(&names).field(A, &names[..1]).hand(A, &names[1..]).start();
    t.cast(A, names[1], &[]);
    settle(&mut t);
    assert!(t.lives(names[1]));
    assert_eq!((t.life(A), t.pt(names[0])), (18, (3, 3)));
}

/// The Equipment planeswalker isn't attacked while it is attached, and collects what its creature deals.
#[test]
fn a_planeswalker_to_wear() {
    let field = ["The Aetherspark", "Grizzly Bears"];
    let mut t = duel((&field, &[]), (&["Hill Giant"], &[]));
    let loyalty = |t: &Table| counters(t, "The Aetherspark", "loyalty");
    t.give_priority(A);
    let up = t.activations("The Aetherspark")[0].clone();
    t.submit(up);
    let bears = t.target("Grizzly Bears");
    t.submit(Choice::Target(bears));
    t.resolve_all();
    assert_eq!((t.pt("Grizzly Bears"), loyalty(&t)), ((3, 3), 5));
    t.attack(&["Grizzly Bears"]);
    t.to(Step::EndCombat);
    t.resolve_all();
    assert_eq!((t.life(B), loyalty(&t)), (17, 8));
    t.go_to_turn(2, Step::PrecombatMain);
    t.go_to_attackers();
    let spark = t.target("The Aetherspark");
    let at_it = |c: &Choice| matches!(c, Choice::Attack { defender, .. } if *defender == spark);
    assert!(t.options().len() > 1 && !t.options().iter().any(at_it));
}

/// Two of the cards drawn this turn, not a card that was in the hand before.
#[test]
fn two_that_were_drawn() {
    let top = ["Memnite", "Ornithopter", "Hill Giant"];
    let mut t = setup_and((&["Sylvan Library"], &["Shock"]), (&[], &[]), &top)
        .on_top(A, &top)
        .start();
    t.go_to_turn(3, Step::Draw);
    t.resolve();
    t.yes();
    assert_eq!(t.options().len(), 3, "not Shock");
    object(&mut t, "Hill Giant");
    object(&mut t, "Memnite");
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "may_pay" if t.life(A) == 20 => Choice::Yes,
            "may_pay" => Choice::No,
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    assert_eq!((t.life(A), t.hand_size(A)), (16, 3));
}

/// It is over with the second card of a name, and nothing goes to the hand.
#[test]
fn the_same_name_again() {
    let top = ["Memnite", "Ornithopter", "Memnite", "Hill Giant"];
    let mut t = setup_and((&[], &["Tainted Pact"]), (&[], &[]), &top)
        .on_top(A, &top)
        .start();
    t.cast(A, "Tainted Pact", &[]);
    t.resolve();
    t.no();
    t.no();
    assert!(t.has_priority());
    assert_eq!(t.hand_size(A), 0);
}

/// The spell's controller digs for another name, passes lands, and casts it without paying.
#[test]
fn something_else_instead() {
    let bears = ["Grizzly Bears"; 5];
    let top = [&bears[..], &["Forest", "Hill Giant"]].concat();
    let mut t = setup_and((&[], &["Tibalt's Trickery"]), (&[], &["Grizzly Bears"]), &top)
        .on_top(B, &top)
        .start();
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Grizzly Bears", &[]);
    let spell = t.game.stack().last().unwrap().id;
    t.cast(A, "Tibalt's Trickery", &[Target::Object(spell)]);
    t.resolve();
    assert_eq!(t.player_to_act(), B);
    settle(&mut t);
    assert!(t.lives("Hill Giant") && !t.lives("Grizzly Bears"));
    // The countered spell, and up to three milled cards.
    assert!((2..=4).contains(&t.game.player(B).graveyard.len()));
    assert!(!t.in_exile("Forest"), "the others are back in the library");
}

/// A mana cost of {0} or {1}: a land has none, and {2} is too much.
#[test]
fn a_mana_cost_of_nothing_or_one() {
    let found = ["Seat of the Synod", "Memnite", "Sol Ring", "Azorius Signet"];
    let top = [&["Hill Giant"; 2][..], &found].concat();
    let mut t = setup_and((&[], &["Urza's Saga"]), (&[], &[]), &top)
        .on_top(A, &top)
        .start();
    t.give_priority(A);
    let id = t.in_hand(A, "Urza's Saga");
    t.submit(Choice::PlayLand(id));
    settle(&mut t);
    t.go_to_turn(3, Step::PrecombatMain);
    settle(&mut t);
    t.go_to_turn(5, Step::PrecombatMain);
    while t.has_priority() && !t.game.stack().is_empty() {
        t.resolve();
    }
    let mut names = Vec::new();
    for c in t.options() {
        if let Choice::Object(id) = c {
            names.push(t.game.name(*id));
        }
    }
    names.sort_unstable();
    assert_eq!(names, ["Memnite", "Sol Ring"]);
}

/// Each draws for the other one's cards, but not for the cards that this gave them.
#[test]
fn a_pair_of_rings() {
    let spell = "Counsel of the Soratami";
    let mut t = duel((&[], &["Wedding Ring", spell]), (&[], &[]));
    t.cast(A, "Wedding Ring", &[]);
    t.resolve();
    if t.asked() == "choose_target" {
        t.submit(Choice::Target(Target::Player(B)));
    }
    t.resolve_all();
    assert_eq!(t.all_on_field("Wedding Ring").len(), 2);
    t.cast(A, spell, &[]);
    settle(&mut t);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (2, 2));
}

/// A life total that can't change isn't set to 10 either (rule 119.5).
#[test]
fn a_life_total_that_stays() {
    let mut t = duel((&["Sorin Markov"], &["Lightning Bolt"]), (&[], &["Flare of Fortitude"]));
    t.cast_and_resolve(B, "Flare of Fortitude", &[]);
    t.give_priority(A);
    let down = t.activations("Sorin Markov")[1].clone();
    t.submit(down);
    if t.asked() == "choose_target" {
        t.submit(Choice::Target(Target::Player(B)));
    }
    t.resolve_all();
    assert_eq!(t.life(B), 20);
    t.cast_and_resolve(A, "Lightning Bolt", &[Target::Player(B)]);
    assert_eq!(t.life(B), 20);
}

/// Everybody pays what they like and finds as many lands as were paid for in total.
#[test]
fn everybody_joins_in() {
    let lands = ["Forest"; 3];
    let mut t = setup((&[], &["Collective Voyage"]), (&[], &[]))
        .on_top(A, &lands)
        .on_top(B, &lands)
        .start();
    let before = (permanents(&t, A), permanents(&t, B));
    t.cast(A, "Collective Voyage", &[]);
    t.resolve();
    while !t.has_priority() {
        let one = Choice::Number(1);
        let c = if t.options().contains(&one) {
            one
        } else {
            t.options()[0].clone()
        };
        t.submit(c);
    }
    assert_eq!((permanents(&t, A), permanents(&t, B)), (before.0 + 2, before.1 + 2));
}

/// Spells in the hand can be cast the new way as soon as an Assassin has hit somebody (rule 702.173a).
#[test]
fn assassins_get_another_way() {
    let ezio = "Ezio Auditore da Firenze";
    let mut t = duel((&[ezio], &["Hired Poisoner"]), (&[], &[]));
    assert_eq!(t.ways("Hired Poisoner").len(), 1);
    t.attack(&[ezio]);
    t.to(Step::PostcombatMain);
    let ways: Vec<String> = t.ways("Hired Poisoner").into_iter().map(|w| w.1).collect();
    assert_eq!(ways, ["", "freerunning"]);
}

/// Cast during combat there is no main phase that the new combat phases could follow.
#[test]
#[ignore = "card: adds the combat phases outside a main phase too"]
fn after_which_main_phase() {
    for in_combat in [true, false] {
        let demon = "Hellcarver Demon";
        let spell = "Full Throttle";
        let mut t = setup_and((&[demon], &[spell]), (&[], &[]), &[spell])
            .on_top(A, &[spell])
            .start();
        if in_combat {
            t.attack(&[demon]);
            t.to(Step::CombatDamage);
            t.resolve();
            t.whatever();
            settle(&mut t);
        } else {
            t.cast_and_resolve(A, spell, &[]);
        }
        t.go_to_turn(2, Step::Upkeep);
        let combats = t.steps().iter().filter(|s| **s == Step::BeginCombat).count();
        assert_eq!(combats, if in_combat { 1 } else { 3 });
    }
}

/// Only an artifact card that costs less than the one that was lost.
#[test]
fn a_cheaper_one() {
    let buried = ["Memnite", "Sol Ring"];
    let field = ["Scrap Trawler", "Bonesplitter"];
    let mut s = setup_and((&field, &["Shatter"]), (&[], &[]), &buried);
    s.seat(A).graveyard = buried.map(Into::into).into();
    let mut t = s.start();
    let what = t.target("Bonesplitter");
    t.cast(A, "Shatter", &[what]);
    t.resolve();
    let memnite = t.game.player(A).graveyard[0];
    assert_eq!(t.options(), [Choice::Target(Target::Object(memnite))]);
}
