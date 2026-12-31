//! More real cards that copy cards, spells and abilities, change their targets, or
//! enter as a copy (rules 115.7, 707). Most of this is from their rulings.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// These permanents and hands, and these cards in A's graveyard.
fn grave(a: (&[&str], &[&str]), b: (&[&str], &[&str]), dead: &[&str]) -> Table {
    let known = [b.1, dead].concat();
    let mut s = setup(a, (b.0, &known)).hand(B, b.1);
    s.seat(A).graveyard = dead.iter().map(|n| n.to_string()).collect();
    for p in [A, B] {
        s = s.library_size(p, 20);
    }
    s.start()
}
fn plain(a: (&[&str], &[&str]), b: (&[&str], &[&str])) -> Table {
    grave(a, b, &[])
}
/// The first option that is about something with this name.
fn take(t: &mut Table, name: &str) {
    let named = |id: &ObjectId| t.game.name(*id) == name;
    let is = |c: &&Choice| match c {
        Choice::Object(o) | Choice::Cast(o) | Choice::Target(Target::Object(o)) => named(o),
        Choice::CastAs { name: n, .. } => n == name,
        _ => false,
    };
    let c = t
        .options()
        .iter()
        .find(is)
        .unwrap_or_else(|| panic!("no {name}: {:?}", t.options()))
        .clone();
    t.submit(c);
}
/// Goes on until this is asked, with the first option for everything else.
fn until_asked(t: &mut Table, kind: &str) {
    t.until(|t| t.asked() == kind);
    assert_eq!(t.asked(), kind);
}
/// The same until the stack is empty, and says how often this was asked. That gets the
/// answer `how` has for it. Other targets are B if possible.
fn finish(t: &mut Table, kind: &str, mut how: impl FnMut(&Table) -> Choice) -> usize {
    let mut asked = 0;
    while !(t.asked() == "priority" && t.game.stack().is_empty()) {
        if t.asked() == kind {
            asked += 1;
            let c = how(t);
            t.submit(c);
        } else if t.asked() == "priority" {
            t.resolve();
        } else {
            let b = Choice::Target(Target::Player(B));
            t.submit(if t.options().contains(&b) { b } else { first(t) });
        }
    }
    asked
}
fn first(t: &Table) -> Choice {
    t.options()[0].clone()
}
fn dead(t: &Table, p: PlayerId, name: &str) -> Target {
    let ids = &t.game.player(p).graveyard;
    Target::Object(*ids.iter().find(|id| t.game.name(**id) == name).unwrap())
}
fn bottom(t: &Table) -> Target {
    Target::Object(t.game.stack()[0].id)
}
fn tokens(t: &Table, name: &str) -> Vec<ObjectId> {
    let token = |id: &ObjectId| t.game.object(*id).unwrap().token;
    t.all_on_field(name).into_iter().filter(token).collect()
}
fn named_in(t: &Table, zone: &[ObjectId], name: &str) -> usize {
    zone.iter().filter(|id| t.game.name(**id) == name).count()
}

/// Mnemonic Deluge: three copies, each of them cast or not. The card and the Deluge stay
/// in exile.
#[test]
fn mnemonic_deluge() {
    for n in 0..=3 {
        let mut t = grave((&["Island"], &["Mnemonic Deluge"]), (&[], &[]), &["Lightning Helix"]);
        let helix = dead(&t, A, "Lightning Helix");
        t.cast(A, "Mnemonic Deluge", &[helix]);
        let mut left = n;
        finish(&mut t, "may_cast", |t| {
            left -= 1;
            if left < 0 {
                Choice::No
            } else {
                first(t)
            }
        });
        assert_eq!((t.life(A), t.life(B)), (20 + 3 * n, 20 - 3 * n));
        assert_eq!(t.game.exile().len(), 2);
        assert!(t.game.player(A).graveyard.is_empty());
    }
}

/// Kaervek, the Punisher: you pay for the copy, and only then you lose 2 life.
#[test]
fn kaervek() {
    for cast in [true, false] {
        let mut t = grave((&["Kaervek, the Punisher"], &["Shock"]), (&[], &[]), &["Gravedigger"]);
        let digger = dead(&t, A, "Gravedigger");
        t.cast(A, "Shock", &[Target::Player(B), digger]);
        until_asked(&mut t, "may_cast");
        if cast {
            take(&mut t, "Gravedigger");
        } else {
            t.no();
        }
        finish(&mut t, "", first);
        assert_eq!(t.life(A), if cast { 18 } else { 20 });
        assert_eq!(tokens(&t, "Gravedigger").len(), usize::from(cast));
        assert_eq!(named_in(&t, t.game.exile(), "Gravedigger"), 1);
    }
}

/// Arcane Bombardment: each turn there is one card more.
#[test]
fn arcane_bombardment() {
    let mut t = grave(
        (&["Arcane Bombardment"], &["Lava Spike", "Lava Spike"]),
        (&[], &[]),
        &["Divination", "Divination"],
    );
    t.cast(A, "Lava Spike", &[Target::Player(B)]);
    assert_eq!(finish(&mut t, "may_cast", first), 1);
    let hand = t.hand_size(A);
    assert_eq!((hand, t.life(B)), (3, 17));
    // Only the first one of the turn.
    t.go_to_turn(3, Step::PrecombatMain);
    let before = t.hand_size(A);
    t.cast(A, "Lava Spike", &[Target::Player(B)]);
    let mut cards = 0;
    let asked = finish(&mut t, "may_cast", |t| {
        cards = cards.max(t.options().len() - 1);
        first(t)
    });
    assert_eq!((asked, cards), (2, 2));
    assert_eq!(t.game.exile().len(), 2);
    // Two that draw, or one and a Lava Spike.
    let drawn = t.hand_size(A) + 1 - before;
    assert!((drawn, t.life(B)) == (4, 14) || (drawn, t.life(B)) == (2, 11) || (drawn, t.life(B)) == (2, 14));
}

/// Shiko: a copy of an Adventure card can be cast either way.
#[test]
fn shiko_and_an_adventure() {
    for part in ["Brazen Borrower", "Petty Theft"] {
        let mut t = grave(
            (&[], &["Shiko, Paragon of the Way"]),
            (&["Hill Giant"], &[]),
            &["Brazen Borrower"],
        );
        t.cast(A, "Shiko, Paragon of the Way", &[]);
        until_asked(&mut t, "may_cast");
        take(&mut t, part);
        finish(&mut t, "choose_target", |t| Choice::Target(t.target("Hill Giant")));
        let theft = part == "Petty Theft";
        assert_eq!(
            (tokens(&t, "Brazen Borrower").len(), t.hand_size(B)),
            if theft { (0, 1) } else { (1, 0) }
        );
        // The card itself is not on an adventure.
        assert_eq!(t.game.exile().len(), 1);
        t.give_priority(A);
        assert!(!t.castable("Brazen Borrower"));
    }
}

/// Reenact the Crime: only what was put into a graveyard this turn, from anywhere.
#[test]
fn reenact_the_crime() {
    let mut t = grave(
        (&[], &["Reenact the Crime", "Thrill of Possibility", "Mulldrifter"]),
        (&[], &[]),
        &["Hill Giant"],
    );
    t.give_priority(A);
    assert!(!t.castable("Reenact the Crime"));
    t.cast(A, "Thrill of Possibility", &[]);
    take(&mut t, "Mulldrifter");
    t.whatever();
    finish(&mut t, "", first);
    let bird = dead(&t, A, "Mulldrifter");
    t.cast(A, "Reenact the Crime", &[bird]);
    let hand = t.hand_size(A);
    finish(&mut t, "", first);
    assert_eq!((tokens(&t, "Mulldrifter").len(), t.hand_size(A)), (1, hand + 2));
}

/// Uro is sacrificed unless it escaped, and a copy of the spell was not cast at all
/// (ruling: "if you didn't cast it").
#[test]
#[ignore = "card: \"cast with escape\" is true for the copy, too"]
fn double_major_and_uro() {
    let dead = [
        "Uro, Titan of Nature's Wrath",
        "Shock",
        "Shock",
        "Shock",
        "Shock",
        "Shock",
    ];
    let mut t = grave((&[], &["Double Major"]), (&[], &[]), &dead);
    t.cast_by(A, dead[0], "escape");
    t.whatever();
    let uro = bottom(&t);
    t.cast(A, "Double Major", &[uro]);
    finish(&mut t, "", first);
    assert_eq!(t.life(A), 26, "both have entered");
    let all = t.all_on_field(dead[0]);
    assert_eq!((all.len(), tokens(&t, dead[0]).len()), (1, 0));
}

/// Double Major makes a token that isn't legendary, so both stay.
#[test]
fn double_major() {
    let mut t = plain((&[], &["Double Major", "Isamaru, Hound of Konda"]), (&[], &[]));
    t.cast(A, "Isamaru, Hound of Konda", &[]);
    let dog = bottom(&t);
    t.cast(A, "Double Major", &[dog]);
    finish(&mut t, "", first);
    assert_eq!(t.all_on_field("Isamaru, Hound of Konda").len(), 2);
}

/// Storm of Saruman: only the second spell of each turn.
#[test]
fn storm_of_saruman() {
    let dog = "Isamaru, Hound of Konda";
    let mut t = plain((&["Storm of Saruman"], &["Hill Giant", dog, "Divination"]), (&[], &[]));
    for (name, n) in [("Hill Giant", 1), (dog, 2)] {
        t.cast(A, name, &[]);
        finish(&mut t, "", first);
        assert_eq!(t.all_on_field(name).len(), n);
    }
    let hand = t.hand_size(A);
    t.cast(A, "Divination", &[]);
    finish(&mut t, "", first);
    assert_eq!(t.hand_size(A), hand + 1);
}

/// Kalamax: the first instant of each turn, and only if Kalamax is tapped then. Another
/// instant later is not the first one.
#[test]
fn kalamax() {
    let mut t = plain(
        (&["Kalamax, the Stormsire"], &["Lightning Helix", "Lightning Helix"]),
        (&[], &[]),
    );
    t.cast(A, "Lightning Helix", &[Target::Player(B)]);
    finish(&mut t, "", first);
    assert_eq!((t.life(A), t.life(B)), (23, 17));
    t.attack(&["Kalamax, the Stormsire"]);
    t.to(Step::DeclareAttackers);
    t.cast(A, "Lightning Helix", &[Target::Player(B)]);
    finish(&mut t, "", first);
    assert_eq!((t.life(A), t.life(B)), (26, 14), "the second one this turn");

    let mut t = plain((&["Kalamax, the Stormsire"], &["Lightning Helix"]), (&[], &[]));
    t.attack(&["Kalamax, the Stormsire"]);
    t.to(Step::DeclareAttackers);
    t.cast(A, "Lightning Helix", &[Target::Player(B)]);
    finish(&mut t, "", first);
    assert_eq!((t.life(A), t.life(B)), (26, 14));
    assert_eq!(counters(&t, "Kalamax, the Stormsire", "+1/+1"), 1);
}

/// Ivy copies it for herself, also if it was countered. She has to be a legal target.
#[test]
fn ivy() {
    let ivy = "Ivy, Gleeful Spellthief";
    let mut t = plain((&["Grizzly Bears"], &["Giant Growth"]), (&[ivy], &["Counterspell"]));
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Giant Growth", &[bears]);
    let growth = bottom(&t);
    t.cast(B, "Counterspell", &[growth]);
    finish(&mut t, "", first);
    assert_eq!((t.pt(ivy), t.pt("Grizzly Bears")), ((5, 4), (2, 2)));

    // A copy of an Aura spell becomes a token.
    let mut t = plain((&["Grizzly Bears"], &["Rancor"]), (&[ivy], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Rancor", &[bears]);
    finish(&mut t, "", first);
    assert_eq!((t.pt(ivy), t.pt("Grizzly Bears")), ((4, 1), (4, 2)));
    let copy = tokens(&t, "Rancor");
    assert_eq!((copy.len(), t.game.controller(copy[0])), (1, Some(B)));
}

/// Fork's copy is red, whatever the original was.
#[test]
fn fork() {
    let mut t = plain(
        (&["Silver Knight", "White Knight"], &["Unsummon", "Fork"]),
        (&["Hill Giant"], &[]),
    );
    let giant = t.target("Hill Giant");
    t.cast(A, "Unsummon", &[giant]);
    let spell = bottom(&t);
    t.cast(A, "Fork", &[spell]);
    until_asked(&mut t, "new_target");
    let can = |t: &Table, n: &str| t.options().contains(&Choice::Target(t.target(n)));
    // Protection from red and from black.
    assert!(!can(&t, "Silver Knight") && can(&t, "White Knight"));
    take(&mut t, "White Knight");
    finish(&mut t, "", first);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (1, 1));
}

/// Dualcaster Mage and Twinflame: each token copies the spell again.
#[test]
fn dualcaster_mage_and_twinflame() {
    let mage = "Dualcaster Mage";
    let mut t = plain((&["Grizzly Bears"], &["Twinflame", mage]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Twinflame", &[bears]);
    t.cast(A, mage, &[]);
    t.resolve();
    for round in 1..5 {
        until_asked(&mut t, "choose_target");
        take(&mut t, "Twinflame");
        until_asked(&mut t, "new_target");
        let newest = *t.all_on_field(mage).iter().max().unwrap();
        t.submit(Choice::Target(Target::Object(newest)));
        assert_eq!(t.all_on_field(mage).len(), round);
        t.until(|t| t.asked() != "priority");
    }
}

/// Commandeer and Aethersnatch: whoever controls the spell now is "you" for it.
#[test]
#[ignore = "engine: the controller of an instant or sorcery spell doesn't change"]
fn commandeer_and_aethersnatch() {
    for name in ["Commandeer", "Aethersnatch"] {
        let mut t = plain((&[], &["Divination"]), (&[], &[name]));
        t.cast(A, "Divination", &[]);
        let it = bottom(&t);
        t.cast(B, name, &[it]);
        finish(&mut t, "", first);
        assert_eq!((t.hand_size(A), t.hand_size(B)), (0, 2), "{name}");
        assert_eq!(t.game.player(A).graveyard.len(), 1, "{name}");
    }
}

/// The same with a creature: it is under the control of the other player.
#[test]
fn aethersnatch_for_a_creature() {
    let mut t = plain((&[], &["Mulldrifter"]), (&[], &["Aethersnatch"]));
    t.cast(A, "Mulldrifter", &[]);
    let it = bottom(&t);
    t.cast(B, "Aethersnatch", &[it]);
    finish(&mut t, "", first);
    assert_eq!(t.game.controller(t.on_field("Mulldrifter")), Some(B));
    assert_eq!((t.hand_size(A), t.hand_size(B)), (0, 2));
}

/// Swerve: Counterspell can be aimed at Swerve itself, which is gone afterwards. An Aura
/// spell has a target, too.
#[test]
fn swerve() {
    let mut t = plain((&[], &["Hill Giant", "Swerve"]), (&[], &["Counterspell"]));
    t.cast(A, "Hill Giant", &[]);
    let giant = bottom(&t);
    t.cast(B, "Counterspell", &[giant]);
    let no = Target::Object(t.game.stack().last().unwrap().id);
    t.cast(A, "Swerve", &[no]);
    finish(&mut t, "", first);
    assert!(t.lives("Hill Giant"));

    let mut t = plain((&["Grizzly Bears"], &["Rancor"]), (&["Hill Giant"], &["Swerve"]));
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Rancor", &[bears]);
    let rancor = bottom(&t);
    t.cast(B, "Swerve", &[rancor]);
    finish(&mut t, "", first);
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Hill Giant")), ((2, 2), (5, 3)));
}

/// Croaking Counterpart: a 1/1 Frog that is green. The spell that it prepares is as it
/// always is (ruling).
#[test]
fn croaking_counterpart_and_a_prepared_creature() {
    let mut t = plain((&["Variable Chaser"], &["Croaking Counterpart"]), (&[], &[]));
    let it = t.target("Variable Chaser");
    t.cast(A, "Croaking Counterpart", &[it]);
    finish(&mut t, "", first);
    let frog = t.game.characteristics(tokens(&t, "Variable Chaser")[0]).unwrap();
    assert_eq!((frog.power, frog.toughness), (Some(1), Some(1)));
    assert!(frog.is_a("Frog") && !frog.is_a("Wizard"));
    let exile = t.game.exile().iter().filter(|id| t.game.name(**id) == "Arc of Fortune");
    let arcs: Vec<_> = exile.map(|id| t.game.characteristics(*id).unwrap()).collect();
    assert_eq!(arcs.len(), 2);
    assert_eq!(
        (&arcs[0].colors, &arcs[0].subtypes),
        (&arcs[1].colors, &arcs[1].subtypes)
    );
    let hand = t.hand_size(A);
    t.cast_by(A, "Arc of Fortune", "prepared");
    finish(&mut t, "", first);
    assert_eq!((t.hand_size(A), t.hand_size(B), hand), (7, 7, 0));
}

/// Lazav: only creature cards, and a land that was a creature for a moment is none.
#[test]
fn lazav() {
    let lazav = "Lazav, Dimir Mastermind";
    let mut t = plain((&[lazav], &["Shock"]), (&["Mishra's Factory"], &[]));
    t.give_priority(B);
    let animate = t.activations("Mishra's Factory").last().unwrap().clone();
    t.submit(animate);
    t.whatever();
    t.resolve_all();
    let factory = t.target("Mishra's Factory");
    t.cast(A, "Shock", &[factory]);
    assert_eq!(finish(&mut t, "may", first), 0);
    assert!(!t.lives("Mishra's Factory") && t.lives(lazav));
}

/// Whatever a Clone was, it is a Clone in the graveyard. Lazav is a 0/0 then and dies.
#[test]
fn lazav_and_clone() {
    let lazav = "Lazav, Dimir Mastermind";
    let mut t = plain((&[lazav], &["Shock"]), (&["Grizzly Bears"], &["Clone"]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Clone", &[]);
    until_asked(&mut t, "choose_copy");
    take(&mut t, "Grizzly Bears");
    finish(&mut t, "", first);
    let copy = Target::Object(*t.all_on_field("Grizzly Bears").iter().max().unwrap());
    t.cast(A, "Shock", &[copy]);
    assert_eq!(finish(&mut t, "may", |_| Choice::Yes), 1);
    assert!(!t.lives(lazav), "a 0/0 Clone");
    assert_eq!(named_in(&t, &t.game.player(A).graveyard, lazav), 1);
}

/// Volo: a creature spell of a type that nobody shares. Copies of the first one count.
#[test]
fn volo() {
    let mut t = grave(
        (
            &["Volo, Guide to Monsters"],
            &["Hill Giant", "Llanowar Elves", "Elvish Visionary", "Grizzly Bears"],
        ),
        (&["Grizzly Bears"], &[]),
        &["Hill Giant"],
    );
    for (name, n) in [
        ("Hill Giant", 1),
        ("Llanowar Elves", 2),
        ("Elvish Visionary", 1),
        ("Grizzly Bears", 3),
    ] {
        t.cast(A, name, &[]);
        finish(&mut t, "", first);
        assert_eq!(t.all_on_field(name).len(), n, "{name}");
    }
}

/// Altered Ego: with X counters, and those of the original. Copying nothing, it dies.
#[test]
fn altered_ego() {
    for (of, pt) in [("Grizzly Bears", Some((4, 4))), ("", None)] {
        let mut t = plain((&[], &["Altered Ego"]), (&["Grizzly Bears"], &["Counterspell"]));
        let id = t.in_hand(A, "Altered Ego");
        t.submit(Choice::Cast(id));
        assert_eq!(t.asked(), "choose_x");
        t.submit(Choice::Number(2));
        t.whatever();
        let ego = bottom(&t);
        t.cast(B, "Counterspell", &[ego]);
        until_asked(&mut t, "choose_copy");
        match pt {
            Some(_) => take(&mut t, of),
            None => t.submit(Choice::Done),
        }
        finish(&mut t, "", first);
        let new = t
            .all_on_field("Grizzly Bears")
            .into_iter()
            .find(|id| t.game.controller(*id) == Some(A));
        let now = new.map(|id| t.game.characteristics(id).unwrap());
        assert_eq!(now.map(|c| (c.power.unwrap(), c.toughness.unwrap())), pt);
        assert!(!t.lives("Altered Ego"));
    }
}

/// Echoing Deeps enters tapped as a copy of a land card, and that is a Cave, too. What
/// the land says about entering counts, but it doesn't have to be played.
#[test]
fn echoing_deeps() {
    for copy in [true, false] {
        let mut t = grave((&[], &["Echoing Deeps"]), (&[], &[]), &["Simic Growth Chamber"]);
        t.give_priority(A);
        let play = t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::PlayLand { .. }))
            .unwrap()
            .clone();
        t.submit(play);
        assert_eq!(t.asked(), "choose_copy");
        if copy {
            take(&mut t, "Simic Growth Chamber");
            let lands = t.game.battlefield().len();
            finish(&mut t, "", first);
            assert_eq!(t.game.battlefield().len(), lands - 1, "one land goes back");
            if t.lives("Simic Growth Chamber") {
                let id = t.on_field("Simic Growth Chamber");
                assert!(t.game.object(id).unwrap().tapped);
                assert!(t.game.characteristics(id).unwrap().is_a("Cave"));
            }
        } else {
            t.submit(Choice::Done);
            finish(&mut t, "", first);
            assert!(!t.object("Echoing Deeps").tapped);
        }
    }
}

/// Callidus Assassin gets rid of the original. A Clone of it does the same to it.
#[test]
fn callidus_assassin() {
    let mut t = plain((&[], &["Callidus Assassin"]), (&["Hill Giant"], &["Clone"]));
    let giant = t.target("Hill Giant");
    t.cast(A, "Callidus Assassin", &[]);
    until_asked(&mut t, "choose_copy");
    take(&mut t, "Hill Giant");
    finish(&mut t, "choose_target", |_| Choice::Target(giant));
    let copy = t.target("Hill Giant");
    assert!(t.object("Hill Giant").tapped);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast(B, "Clone", &[]);
    until_asked(&mut t, "choose_copy");
    take(&mut t, "Hill Giant");
    assert_eq!(finish(&mut t, "choose_target", |_| Choice::Target(copy)), 1);
    let left = t.on_field("Hill Giant");
    assert_eq!(t.game.controller(left), Some(B));
    assert!(!t.game.object(left).unwrap().tapped);
}

/// Nalfeshnee copies what is cast from exile. The token has haste and is sacrificed.
#[test]
fn nalfeshnee() {
    let mut t = plain((&["Nalfeshnee"], &["Brazen Borrower"]), (&["Hill Giant"], &[]));
    let giant = t.target("Hill Giant");
    t.cast_by_at(A, "Petty Theft", "", &[giant]);
    finish(&mut t, "", first);
    t.give_priority(A);
    let id = *t
        .game
        .exile()
        .iter()
        .find(|id| t.game.name(**id) == "Brazen Borrower")
        .unwrap();
    let cast = t
        .options()
        .iter()
        .find(|c| matches!(c, Choice::Cast(x) if *x == id))
        .unwrap()
        .clone();
    t.submit(cast);
    t.whatever();
    finish(&mut t, "", first);
    let token = tokens(&t, "Brazen Borrower");
    assert_eq!((t.all_on_field("Brazen Borrower").len(), token.len()), (2, 1));
    t.go_to_attackers();
    let can = |c: &Choice| matches!(c, Choice::Attack { attacker, .. } if *attacker == token[0]);
    assert!(t.options().iter().any(can));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(
        (
            t.all_on_field("Brazen Borrower").len(),
            tokens(&t, "Brazen Borrower").len()
        ),
        (1, 0)
    );
}

/// Tale's End counters abilities and legendary spells, Disallow anything.
#[test]
fn tales_end() {
    let dog = "Isamaru, Hound of Konda";
    let mut t = plain((&[], &["Hill Giant", dog]), (&[], &["Tale's End", "Tale's End"]));
    t.cast(A, "Hill Giant", &[]);
    t.give_priority(B);
    assert!(!t.castable("Tale's End"));
    finish(&mut t, "", first);
    t.cast(A, dog, &[]);
    let spell = bottom(&t);
    t.cast(B, "Tale's End", &[spell]);
    finish(&mut t, "", first);
    assert!(!t.lives(dog));
}
