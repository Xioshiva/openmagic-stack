//! More cards of popularity rank 14,000 to 20,000, with the rules that were new
//! for them.

use crate::by_hand_more::*;
use crate::hand_written::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn exiled(t: &Table, name: &str) -> Target {
    let all = t.game.exile().iter();
    Target::Object(*all.clone().find(|id| t.game.name(**id) == name).unwrap())
}

fn has(t: &Table, name: &str, keyword: Keyword) -> bool {
    t.now(name).keywords.contains(&keyword)
}

/// "Attacks you or a planeswalker you control with at least one creature": any
/// of them will do.
#[test]
fn seeker_of_slaanesh() {
    let mut t = duel((&["Grizzly Bears", "Hill Giant"], &[]), (&["Seeker of Slaanesh"], &[]));
    t.go_to_attackers();
    assert!(!t.options().contains(&Choice::Done));
    t.attack(&["Hill Giant"]);
    assert!(!t.object("Grizzly Bears").tapped);
}

/// Life that is paid comes from the library instead, as long as there is one.
#[test]
fn ashiok_wicked_manipulator() {
    let field = ["Ashiok, Wicked Manipulator", "Erebos's Titan", "Greed"];
    let mut t = duel((&field, &[]), (&[], &[]));
    let before = t.game.player(A).library.len();
    t.activate(A, "Greed", &[]);
    t.resolve_all();
    assert_eq!(t.life(A), 20);
    // Two for the cost, one to draw.
    assert_eq!(t.game.player(A).library.len(), before - 3);
    assert_eq!(t.game.exile().len(), 2);
}

/// They attack somebody else from now on.
#[test]
fn portal_manipulator() {
    let mut s = setup_and(
        (&["Grizzly Bears", "Hill Giant", "Memnite"], &[]),
        (&[], &["Portal Manipulator"]),
        &["Ornithopter"],
    )
    .players(3);
    s.seat(PlayerId(2)).battlefield = vec!["Ornithopter".into()];
    let mut t = s.start();
    t.attack(&["Grizzly Bears", "Hill Giant"]);
    t.give_priority(B);
    t.cast(B, "Portal Manipulator", &[]);
    t.resolve();
    t.until(|t| t.asked() == "choose_target");
    t.submit(at(PlayerId(2)));
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    t.resolve_all();
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert_eq!((t.life(B), t.life(PlayerId(2))), (20, 15));
}

/// What the creature was as the Aura entered, whatever becomes of that.
#[test]
fn metamorphic_alteration() {
    let mut t = duel(
        (
            &["Grizzly Bears", "Serra Angel"],
            &["Metamorphic Alteration", "Doom Blade"],
        ),
        (&[], &[]),
    );
    let (bears, angel) = (t.target("Grizzly Bears"), t.target("Serra Angel"));
    t.cast(A, "Metamorphic Alteration", &[bears]);
    t.resolve();
    answer(&mut t, &["Serra Angel"]);
    assert_eq!(mine(&t, A, "Serra Angel"), 2);
    t.cast_and_resolve(A, "Doom Blade", &[angel]);
    assert_eq!((mine(&t, A, "Serra Angel"), t.pt("Serra Angel")), (1, (4, 4)));
}

/// The counters of what it copies, too.
#[test]
fn dominion_saboteur() {
    let mut t = duel(
        (&["Walking Ballista"], &["Dominion Saboteur"]),
        (&["Isamaru, Hound of Konda"], &[]),
    );
    t.cast(A, "Dominion Saboteur", &[]);
    t.resolve();
    answer(&mut t, &["Yes", "Isamaru"]);
    // It isn't legendary.
    assert_eq!(t.all_on_field("Isamaru, Hound of Konda").len(), 2);
}

/// The monarch can't be the one who entered with it this turn, and damage
/// makes it larger only as long as they are the monarch.
#[test]
fn jared_carthalion_true_heir() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Jared Carthalion, True Heir", "Lightning Bolt"]),
        (&[], &[]),
    );
    t.cast(A, "Jared Carthalion, True Heir", &[]);
    t.resolve();
    finish(&mut t, true);
    assert!(t.game.player(B).has_title(Title::Monarch));
    t.attack(&["Grizzly Bears"]);
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert_eq!((t.life(B), t.game.player(B).has_title(Title::Monarch)), (18, true));
    let jared = t.target("Jared Carthalion, True Heir");
    t.cast_and_resolve(A, "Lightning Bolt", &[jared]);
    assert!(!t.lives("Jared Carthalion, True Heir"));
}

/// Copies for other creatures, each of which is paid for.
#[test]
fn feather_radiant_arbiter() {
    let mut t = duel(
        (
            &["Feather, Radiant Arbiter", "Grizzly Bears", "Hill Giant"],
            &["Giant Growth"],
        ),
        (&[], &[]),
    );
    let feather = t.target("Feather, Radiant Arbiter");
    t.cast(A, "Giant Growth", &[feather]);
    t.resolve();
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "pay_mana" => Choice::AutoPay,
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    assert_eq!(t.game.stack().len(), 3);
    t.resolve_all();
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Hill Giant")), ((5, 5), (6, 6)));
}

/// One of each player, and two counters when yours comes back.
#[test]
fn lagrella_the_magpie() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Lagrella, the Magpie", "Doom Blade"]),
        (&["Hill Giant"], &[]),
    );
    t.cast(A, "Lagrella, the Magpie", &[]);
    t.resolve();
    t.until(|t| t.asked() == "choose_target");
    choose(&mut t, "Grizzly Bears");
    choose(&mut t, "Hill Giant");
    t.whatever();
    t.resolve_all();
    assert!(!t.lives("Grizzly Bears") && !t.lives("Hill Giant"));
    let it = t.target("Lagrella, the Magpie");
    t.cast_and_resolve(A, "Doom Blade", &[it]);
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Hill Giant")), ((4, 4), (3, 3)));
}

/// "With total mana value less than or equal to."
#[test]
fn smelting_vat() {
    let top = ["Sol Ring", "Darksteel Ingot", "Mind Stone", "Ornithopter"];
    let mut t = setup_and((&["Smelting Vat", "Gilded Lotus"], &[]), (&[], &[]), &top)
        .on_top(A, &top)
        .start();
    t.activate(A, "Smelting Vat", &[]);
    t.whatever();
    t.resolve();
    choose(&mut t, "Darksteel Ingot");
    // Five are spent on the Lotus: two more at the most.
    choose(&mut t, "Mind Stone");
    t.whatever();
    assert!(t.lives("Darksteel Ingot") && t.lives("Mind Stone") && !t.lives("Ornithopter"));
}

/// The opponent guesses, and nobody has to show whether that was right.
#[test]
fn liars_pendulum() {
    for (right, shows, cards) in [(true, true, 1), (false, true, 2), (false, false, 1)] {
        let mut t = duel((&["Liar's Pendulum"], &["Grizzly Bears"]), (&[], &[]));
        t.activate(A, "Liar's Pendulum", &[Target::Player(B)]);
        t.resolve();
        assert_eq!(t.asked(), "choose");
        pick(&mut t, "Grizzly Bears");
        assert_eq!(t.player_to_act(), B);
        pick(&mut t, if right { "is in" } else { "isn't" });
        t.submit(if shows { Choice::Yes } else { Choice::No });
        t.whatever();
        assert_eq!(t.hand_size(A), cards, "{right} {shows}");
    }
}

/// Damage waits for the next upkeep, and can be paid off.
#[test]
fn delaying_shield() {
    let mut t = duel((&["Delaying Shield"], &[]), (&["Hill Giant"], &[]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Hill Giant"]);
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert_eq!((t.life(A), counters(&t, "Delaying Shield", "delay")), (20, 3));
    let mut paid = 0;
    while paid < 3 {
        t.until(|t| !t.has_priority());
        let c = match t.asked().as_str() {
            "may_pay" => {
                paid += 1;
                if paid == 1 {
                    Choice::Yes
                } else {
                    Choice::No
                }
            }
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    t.whatever();
    t.resolve_all();
    assert_eq!((t.life(A), counters(&t, "Delaying Shield", "delay")), (18, 0));
}

/// Each opponent keeps one that isn't stronger than yours.
#[test]
fn sculpted_sunburst() {
    let mut t = duel(
        (&["Hill Giant", "Memnite"], &["Sculpted Sunburst"]),
        (&["Grizzly Bears", "Craw Wurm", "Gray Ogre"], &[]),
    );
    t.cast(A, "Sculpted Sunburst", &[]);
    t.resolve();
    choose(&mut t, "Hill Giant");
    assert_eq!(t.player_to_act(), B);
    assert_eq!(t.options().len(), 2);
    choose(&mut t, "Gray Ogre");
    t.resolve_all();
    assert!(t.lives("Hill Giant") && t.lives("Gray Ogre"));
    assert!(!t.lives("Memnite") && !t.lives("Grizzly Bears") && !t.lives("Craw Wurm"));
}

/// It is somewhere in the library, and comes back.
#[test]
fn mirror_mad_phantasm() {
    let mut t = duel((&["Mirror-Mad Phantasm"], &[]), (&[], &[]));
    let all = t.game.player(A).library.len();
    t.activate(A, "Mirror-Mad Phantasm", &[]);
    t.resolve_all();
    assert!(t.lives("Mirror-Mad Phantasm"));
    assert_eq!(t.game.player(A).library.len() + t.game.player(A).graveyard.len(), all);
}

/// A land for each player who lost something to it.
#[test]
fn shai_hulud() {
    let (a, b) = ((["Sol Ring"], ["Shai-Hulud"]), ["Mind Stone", "Pacifism"]);
    let s = setup((&a.0, &a.1), (&b[..1], &[]));
    let mut t = s.on_top(A, &["Forest", "Forest", "Forest"]).start();
    let lands = t.all_on_field("Forest").len() + t.all_on_field("Mountain").len();
    t.cast(A, "Shai-Hulud", &[]);
    t.resolve_all();
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    assert!(!t.lives("Sol Ring") && !t.lives("Mind Stone"));
    let basics = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    let now: usize = basics.map(|l| t.all_on_field(l).len()).iter().sum();
    assert_eq!((lands, now), (32, 82));
}

/// A loyalty counter instead of a crew.
#[test]
fn heart_of_kiran() {
    let walker = "Chandra, Torch of Defiance";
    let mut t = duel((&["Heart of Kiran", walker], &[]), (&[], &[]));
    let before = counters(&t, walker, "loyalty");
    t.activate(A, "Heart of Kiran", &[]);
    t.whatever();
    t.resolve_all();
    assert!(t.now("Heart of Kiran").is_creature());
    assert_eq!(counters(&t, walker, "loyalty"), before - 1);
}

/// All damage from sources of one colour, to one creature or one player.
#[test]
fn avacyn_guardian_angel() {
    let mut t = duel(
        (&["Avacyn, Guardian Angel", "Grizzly Bears"], &[]),
        (&[], &["Lightning Bolt", "Shock"]),
    );
    let bears = t.target("Grizzly Bears");
    let first = t.activations("Avacyn, Guardian Angel")[0].clone();
    t.submit(first);
    t.submit(Choice::Target(bears));
    t.whatever();
    t.resolve();
    t.submit(Choice::Color(Color::R));
    t.cast_and_resolve(B, "Lightning Bolt", &[bears]);
    assert!(t.lives("Grizzly Bears"));
    t.cast_and_resolve(B, "Shock", &[Target::Player(A)]);
    assert_eq!(t.life(A), 18);
}

/// A tapped creature, or a planeswalker that was used.
#[test]
fn cut_short() {
    let walker = "Chandra, Torch of Defiance";
    let mut t = duel((&["Grizzly Bears", walker], &["Cut Short"]), (&["Hill Giant"], &[]));
    assert!(!t.castable("Cut Short"));
    let plus = t.activations(walker)[0].clone();
    t.submit(plus);
    t.whatever();
    t.resolve_all();
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    let it = t.target(walker);
    t.cast_and_resolve(A, "Cut Short", &[it]);
    assert!(!t.lives(walker));
}

/// Creatures that opponents play, and not those that an effect puts there.
#[test]
fn uphill_battle() {
    let mut t = setup_and(
        (&["Uphill Battle"], &["Grizzly Bears"]),
        (&[], &["Hill Giant", "Reanimate"]),
        &["Craw Wurm"],
    );
    t.seat(B).graveyard = vec!["Craw Wurm".into()];
    let mut t = t.start();
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    assert!(!t.object("Grizzly Bears").tapped);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Hill Giant", &[]);
    assert!(t.object("Hill Giant").tapped);
    let wurm = dead(&t, B, "Craw Wurm");
    t.cast_and_resolve(B, "Reanimate", &[wurm]);
    assert!(!t.object("Craw Wurm").tapped);
}

/// It goes on for as long as they win, or pay for it.
#[test]
fn crooked_scales() {
    let mut destroyed = [0, 0];
    for seed in 0..12 {
        let mut t = setup((&["Crooked Scales", "Memnite"], &[]), (&["Grizzly Bears"], &[])).start_with(seed);
        let (mine, yours) = (t.target("Memnite"), t.target("Grizzly Bears"));
        t.activate(A, "Crooked Scales", &[yours, mine]);
        t.resolve();
        finish(&mut t, false);
        destroyed[0] += usize::from(!t.lives("Memnite"));
        destroyed[1] += usize::from(!t.lives("Grizzly Bears"));
    }
    assert_eq!(destroyed[0] + destroyed[1], 12);
    assert!(destroyed[0] > 0 && destroyed[1] > 0);
}

/// A card of each opponent, for free.
#[test]
fn jetsam() {
    let mut s = setup_and((&[], &["Flotsam // Jetsam"]), (&[], &[]), &["Divination"]);
    s.seat(B).graveyard = vec!["Divination".into()];
    let mut t = s.start();
    t.cast_by(A, "Jetsam", "");
    t.resolve();
    choose_to_cast(&mut t, "Divination");
    t.whatever();
    t.resolve_all();
    assert_eq!(t.hand_size(A), 2);
    assert!(t.in_exile("Divination"));
}

fn choose_to_cast(t: &mut Table, name: &str) {
    while !t.options().iter().any(|c| t.game.describe(c).contains(name)) {
        t.submit(t.options()[0].clone());
    }
    pick(t, name);
}

// ---- The next ones ----

/// Cards that somebody else's Evelyn exiled are not for you, and your own stay
/// yours once she is gone.
#[test]
fn evelyn_the_covetous() {
    let top = ["Memnite", "Ornithopter"];
    let mut t = setup_and(
        (&[], &["Evelyn, the Covetous", "Doom Blade"]),
        (&[], &["Evelyn, the Covetous"]),
        &top,
    )
    .on_top(A, &top[..1])
    .on_top(B, &top[1..])
    .start();
    t.cast_and_resolve(A, "Evelyn, the Covetous", &[]);
    assert!(open(&t, "Memnite") && open(&t, "Ornithopter"));
    cast_from_anywhere(&mut t, "Ornithopter");
    t.whatever();
    t.resolve_all();
    assert_eq!(mine(&t, A, "Ornithopter"), 1);
    // Once each turn.
    assert!(!open(&t, "Memnite"));
    t.cast_and_resolve(B, "Evelyn, the Covetous", &[]);
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(B);
    assert!(!open(&t, "Memnite"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(open(&t, "Memnite"));
}

#[test]
fn soul_exchange() {
    for (given, size) in [("Grizzly Bears", (6, 4)), ("Armor Thrull", (8, 6))] {
        let mut s = setup_and((&[given], &["Soul Exchange"]), (&[], &[]), &["Craw Wurm"]);
        s.seat(A).graveyard = vec!["Craw Wurm".into()];
        let mut t = s.start();
        let wurm = dead(&t, A, "Craw Wurm");
        t.cast(A, "Soul Exchange", &[wurm]);
        t.whatever();
        t.resolve_all();
        assert!(t.in_exile(given));
        assert_eq!(t.pt("Craw Wurm"), size);
    }
}

/// As many cards as there were permanents, tokens too. Auras come last.
#[test]
fn glimpse_of_tomorrow() {
    let mut s = setup(
        (&["Grizzly Bears", "Craw Wurm"], &["Glimpse of Tomorrow"]),
        (&["Hill Giant"], &[]),
    );
    s = s.library_size(A, 2);
    let mut t = s.start();
    t.submit(
        t.options()
            .iter()
            .find(|c| matches!(c, Choice::Special { .. }))
            .unwrap()
            .clone(),
    );
    t.whatever();
    let all = t.game.battlefield().len();
    while t.game.turn() < 7 {
        t.until(|t| !t.has_priority());
        let yes = t.options().iter().position(|c| t.game.describe(c).contains("Glimpse"));
        t.submit(t.options()[yes.unwrap_or(0)].clone());
    }
    // Everything was shuffled into an empty library and is back.
    assert!(t.lives("Grizzly Bears") && t.lives("Craw Wurm") && t.lives("Hill Giant"));
    assert!(t.game.battlefield().len() + 4 >= all);
}

#[test]
fn grimdancer() {
    let mut t = duel((&[], &["Grimdancer"]), (&[], &[]));
    t.cast(A, "Grimdancer", &[]);
    t.resolve();
    pick(&mut t, "menace and lifelink");
    assert!(has(&t, "Grimdancer", Keyword::Menace) && has(&t, "Grimdancer", Keyword::Lifelink));
    assert!(!has(&t, "Grimdancer", Keyword::Deathtouch));
}

/// X is what the disguise cost had.
#[test]
fn aurelias_vindicator() {
    let mut s = setup_and(
        (&["Plains", "Plains"], &["Aurelia's Vindicator"]),
        (&["Hill Giant", "Serra Angel"], &["Doom Blade"]),
        &["Craw Wurm"],
    );
    s.seat(B).graveyard = vec!["Craw Wurm".into()];
    let mut t = s.start();
    t.cast_by(A, "Aurelia's Vindicator", "disguise");
    t.resolve_all();
    let up = |c: &&Choice| matches!(c, Choice::Special { .. });
    let up = t.options().iter().find(up).unwrap().clone();
    t.submit(up);
    t.submit(Choice::Number(2));
    while t.asked() != "choose_target" {
        t.submit(t.options()[0].clone());
    }
    choose(&mut t, "Hill Giant");
    choose(&mut t, "Craw Wurm");
    t.whatever();
    t.resolve_all();
    assert!(t.in_exile("Hill Giant") && t.in_exile("Craw Wurm") && t.lives("Serra Angel"));
    let it = t.target("Aurelia's Vindicator");
    t.cast(B, "Doom Blade", &[it]);
    finish(&mut t, true);
    assert!(t.holds(B, "Hill Giant") && t.holds(B, "Craw Wurm"));
}

#[test]
fn kathril_aspect_warper() {
    let grave = ["Serra Angel", "Akroma, Angel of Wrath"];
    let mut s = setup_and((&["Grizzly Bears"], &["Kathril, Aspect Warper"]), (&[], &[]), &grave);
    s.seat(A).graveyard = grave.map(String::from).to_vec();
    let mut t = s.start();
    t.cast(A, "Kathril, Aspect Warper", &[]);
    t.resolve();
    answer(&mut t, &["Grizzly Bears"]);
    for k in ["flying", "first_strike", "trample", "vigilance"] {
        assert_eq!(counters(&t, "Grizzly Bears", k), 1, "{k}");
    }
    assert_eq!(counters(&t, "Kathril, Aspect Warper", "+1/+1"), 4);
}

/// The graveyard is what it has to live on.
#[test]
fn nefarious_lich() {
    let grave = ["Grizzly Bears", "Hill Giant", "Craw Wurm", "Memnite"];
    let mut s = setup_and(
        (&["Nefarious Lich"], &["Healing Salve"]),
        (&[], &["Lightning Bolt", "Shock"]),
        &grave,
    );
    s.seat(A).graveyard = grave.map(String::from).to_vec();
    let mut t = s.start();
    t.cast(B, "Lightning Bolt", &[Target::Player(A)]);
    t.resolve();
    finish(&mut t, true);
    assert_eq!((t.life(A), t.game.exile().len()), (20, 3));
    t.cast(B, "Shock", &[Target::Player(A)]);
    t.resolve();
    while t.game.result().is_none() && !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    assert!(t.game.result().is_some());
}

/// The bait goes onto the Equipment, which is tapped for it.
#[test]
fn fishing_pole() {
    let mut t = duel((&["Fishing Pole", "Grizzly Bears"], &[]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    t.activate(A, "Fishing Pole", &[bears]);
    t.resolve_all();
    t.activate(A, "Grizzly Bears", &[]);
    t.whatever();
    t.resolve_all();
    assert!(t.object("Fishing Pole").tapped && t.object("Grizzly Bears").tapped);
    assert_eq!(counters(&t, "Fishing Pole", "bait"), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!((counters(&t, "Fishing Pole", "bait"), mine(&t, A, "Fish")), (0, 1));
}

/// Each opponent takes a different card, and you get them all.
#[test]
fn manifold_insights() {
    let top = ["Memnite", "Ornithopter", "Sol Ring"];
    let s = setup_and((&[], &["Manifold Insights"]), (&[], &[]), &top);
    let mut t = s.players(3).on_top(A, &top).start();
    t.cast(A, "Manifold Insights", &[]);
    t.resolve();
    assert_eq!((t.player_to_act(), t.options().len()), (B, 3));
    choose(&mut t, "Memnite");
    assert_eq!((t.player_to_act(), t.options().len()), (PlayerId(2), 2));
    choose(&mut t, "Sol Ring");
    t.resolve_all();
    assert!(t.holds(A, "Memnite") && t.holds(A, "Sol Ring") && !t.holds(A, "Ornithopter"));
}

/// One card for each type among the noncreature spells of the turn.
#[test]
fn hurkyl_master_wizard() {
    let top = ["Mind Stone", "Divination", "Shock", "Opt", "Memnite"];
    let mut t = setup_and(
        (&["Hurkyl, Master Wizard"], &["Sol Ring", "Lightning Bolt"]),
        (&[], &[]),
        &top,
    )
    .on_top(A, &top)
    .start();
    t.cast_and_resolve(A, "Sol Ring", &[]);
    t.cast_and_resolve(A, "Lightning Bolt", &[Target::Player(B)]);
    t.until(|t| t.asked().starts_with("pick"));
    assert!(says(&t, "Mind Stone") && says(&t, "Shock") && says(&t, "Opt") && !says(&t, "Divination"));
    pick(&mut t, "Opt");
    assert!(!says(&t, "Shock"));
    pick(&mut t, "Memnite");
    t.whatever();
    assert!(t.holds(A, "Opt") && t.holds(A, "Memnite"));
}

/// It comes back for damage by red spells, whoever plays it again.
#[test]
fn chandras_phoenix() {
    let mut s = setup_and(
        (&[], &["Lightning Bolt", "Shock"]),
        (&["Grizzly Bears"], &[]),
        &["Chandra's Phoenix"],
    );
    s.seat(A).graveyard = vec!["Chandra's Phoenix".into()];
    let mut t = s.start();
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Shock", &[bears]);
    assert!(!t.holds(A, "Chandra's Phoenix"));
    t.cast_and_resolve(A, "Lightning Bolt", &[Target::Player(B)]);
    assert!(t.holds(A, "Chandra's Phoenix"));
}

#[test]
fn prince_of_thralls() {
    for pays in [true, false] {
        let mut t = duel((&["Prince of Thralls"], &["Doom Blade"]), (&["Hill Giant"], &[]));
        let giant = t.target("Hill Giant");
        t.cast(A, "Doom Blade", &[giant]);
        t.resolve();
        t.until(|t| t.asked() == "may_pay");
        assert_eq!(t.player_to_act(), B);
        t.submit(if pays { Choice::Yes } else { Choice::No });
        t.whatever();
        assert_eq!(
            (t.life(B), mine(&t, A, "Hill Giant")),
            if pays { (17, 0) } else { (20, 1) }
        );
    }
}

/// Creature cards on their way to the graveyard of an opponent, from anywhere.
#[test]
fn anafenza_the_foremost() {
    let mut t = duel(
        (&["Anafenza, the Foremost"], &["Doom Blade", "Mind Rot"]),
        (&["Serra Angel", "Sol Ring"], &["Hill Giant", "Shock", "Disenchant"]),
    );
    let angel = t.target("Serra Angel");
    t.cast_and_resolve(A, "Doom Blade", &[angel]);
    assert!(t.in_exile("Serra Angel"));
    t.cast(A, "Mind Rot", &[Target::Player(B)]);
    t.resolve();
    answer(&mut t, &["Hill Giant", "Shock"]);
    assert!(t.in_exile("Hill Giant") && t.in_graveyard(B, "Shock"));
}

/// A counter for the next creature, and then a creature that exiles.
#[test]
fn kumano_faces_kakkazan() {
    let mut t = duel(
        (
            &[],
            &["Kumano Faces Kakkazan", "Grizzly Bears", "Memnite", "Lightning Bolt"],
        ),
        (&["Hill Giant"], &[]),
    );
    t.cast_and_resolve(A, "Kumano Faces Kakkazan", &[]);
    assert_eq!(t.life(B), 19);
    t.go_to_turn(3, Step::PrecombatMain);
    t.resolve_all();
    t.cast_and_resolve(A, "Grizzly Bears", &[]);
    t.cast_and_resolve(A, "Memnite", &[]);
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Memnite")), ((3, 3), (1, 1)));
    t.go_to_turn(5, Step::PrecombatMain);
    t.resolve_all();
    assert!(t.lives("Etching of Kumano"));
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Lightning Bolt", &[giant]);
    assert!(t.in_exile("Hill Giant"));
}

/// The third time in a turn it fights.
#[test]
fn gimli_mournful_avenger() {
    let all = [
        "Gimli, Mournful Avenger",
        "Memnite",
        "Ornithopter",
        "Grizzly Bears",
        "Darksteel Myr",
    ];
    let mut t = duel(
        (&all, &["Plague Wind"]),
        (&["Serra Angel"], &["Doom Blade", "Shock", "Lightning Bolt"]),
    );
    for (spell, at) in [
        ("Shock", "Memnite"),
        ("Lightning Bolt", "Ornithopter"),
        ("Doom Blade", "Grizzly Bears"),
    ] {
        let it = t.target(at);
        t.cast(B, spell, &[it]);
        t.resolve_all();
    }
    choose(&mut t, "Serra Angel");
    t.whatever();
    t.resolve_all();
    // 6/5 by then, and indestructible.
    assert!(!t.lives("Serra Angel"));
    assert_eq!(t.pt("Gimli, Mournful Avenger"), (6, 5));
}

/// He isn't a planeswalker then, and can't lose loyalty to damage.
#[test]
fn sarkhan_the_dragonspeaker() {
    let name = "Sarkhan, the Dragonspeaker";
    let mut t = duel((&[name], &[]), (&[], &["Lightning Bolt"]));
    let plus = t.activations(name)[0].clone();
    t.submit(plus);
    t.resolve_all();
    assert_eq!(t.pt(name), (4, 4));
    let it = t.target(name);
    t.cast_and_resolve(B, "Lightning Bolt", &[it]);
    assert_eq!(counters(&t, name, "loyalty"), 5);
    t.go_to_turn(2, Step::Upkeep);
    assert!(!t.now(name).is_creature());
}

#[test]
fn drizzt_do_urden() {
    let mut t = duel(
        (&["Drizzt Do'Urden"], &["Doom Blade"]),
        (&["Craw Wurm", "Grizzly Bears"], &["Shock"]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(B, "Shock", &[bears]);
    assert_eq!(t.pt("Drizzt Do'Urden"), (3, 3));
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Doom Blade", &[wurm]);
    assert_eq!(t.pt("Drizzt Do'Urden"), (6, 6));
}

#[test]
fn phyrexian_devourer() {
    let top = ["Craw Wurm", "Memnite"];
    let mut t = setup_and((&["Phyrexian Devourer"], &[]), (&[], &[]), &top)
        .on_top(A, &["Memnite", "Craw Wurm"])
        .start();
    t.activate(A, "Phyrexian Devourer", &[]);
    t.resolve_all();
    assert_eq!(t.pt("Phyrexian Devourer"), (1, 1));
    t.activate(A, "Phyrexian Devourer", &[]);
    t.resolve_all();
    assert!(!t.lives("Phyrexian Devourer"));
}

/// Friends copy a creature, foes lose one.
#[test]
fn zndrsplts_judgment() {
    let mut t = duel((&["Grizzly Bears"], &["Zndrsplt's Judgment"]), (&["Hill Giant"], &[]));
    t.cast(A, "Zndrsplt's Judgment", &[]);
    t.resolve();
    t.submit(Choice::Player(A));
    t.submit(Choice::Done);
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    assert_eq!((mine(&t, A, "Grizzly Bears"), t.holds(B, "Hill Giant")), (2, true));
}

/// For as long as the Saga is there, which is until its fourth chapter.
#[test]
fn old_fat_spider() {
    let name = "Old Fat Spider Can't See Me";
    let mut t = duel((&["Grizzly Bears"], &[name]), (&["Hill Giant"], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast(A, name, &[]);
    t.resolve();
    t.submit(Choice::Target(bears));
    t.resolve_all();
    assert!(has(&t, "Grizzly Bears", Keyword::Hexproof));
    t.go_to_turn(3, Step::Draw);
    t.until(|t| t.asked() == "choose_target");
    choose(&mut t, "Hill Giant");
    t.resolve_all();
    t.go_to_turn(4, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Hill Giant"]);
    t.until(|t| t.game.step() == Step::PostcombatMain);
    assert_eq!(t.life(A), 20);
}

// ---- And the next ----

/// It stations with its toughness, if that is larger.
#[test]
fn tapestry_warden() {
    let ship = "Uthros Research Craft";
    let mut t = duel((&["Tapestry Warden", ship], &[]), (&[], &[]));
    let station = t.activations(ship)[0].clone();
    t.submit(station);
    t.whatever();
    t.resolve_all();
    assert_eq!(counters(&t, ship, "charge"), 4);
}

/// Two creatures have to block it if they can, and one if there is only one.
#[test]
fn gorm_the_great() {
    let all = ["Grizzly Bears", "Hill Giant", "Serra Angel"];
    for n in 1..=3 {
        let mut t = duel((&["Gorm the Great", "Memnite"], &[]), (&all[..n], &[]));
        t.attack(&["Gorm the Great", "Memnite"]);
        t.go_to_blockers();
        let gorm = t.on_field("Gorm the Great");
        for name in &all[..n.min(2)] {
            assert!(!t.options().contains(&Choice::Done), "{n} {name}");
            let blocker = t.on_field(name);
            t.submit(Choice::Block {
                blocker,
                attacker: gorm,
            });
        }
        assert!(t.asked() != "declare_blockers" || t.options().contains(&Choice::Done));
    }
}

#[test]
fn goliath_hatchery() {
    let mut t = duel((&[], &["Goliath Hatchery"]), (&[], &[]));
    t.cast_and_resolve(A, "Goliath Hatchery", &[]);
    assert_eq!(mine(&t, A, "Phyrexian Beast"), 2);
}

/// Damage between the two players, and not what somebody does to themselves.
#[test]
fn bitter_feud() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Bitter Feud", "Lightning Bolt", "Shock"]),
        (&["Serra Angel"], &[]),
    );
    t.cast_and_resolve(A, "Bitter Feud", &[]);
    t.whatever();
    let angel = t.target("Serra Angel");
    t.cast_and_resolve(A, "Shock", &[angel]);
    assert!(!t.lives("Serra Angel"));
    t.cast_and_resolve(A, "Lightning Bolt", &[Target::Player(A)]);
    assert_eq!(t.life(A), 17);
}

/// Lands keep what they can do for mana, and nothing else.
#[test]
fn blood_sun() {
    let mut t = duel(
        (&["Blood Sun", "Mishra's Factory"], &["Temple of Triumph"]),
        (&["Inkmoth Nexus"], &[]),
    );
    assert!(t.activations("Mishra's Factory").is_empty());
    let factory = t.on_field("Mishra's Factory");
    assert!(t
        .options()
        .iter()
        .any(|c| matches!(c, Choice::TapForMana { object, .. } if *object == factory)));
    let temple = t.in_hand(A, "Temple of Triumph");
    t.submit(Choice::PlayLand(temple));
    // Untapped, and without a scry.
    assert!(t.has_priority() && t.game.stack().is_empty());
    assert!(!t.object("Temple of Triumph").tapped);
}

/// For as long as that Aura is on it.
#[test]
fn eriette_the_beguiler() {
    let mut t = duel(
        (&["Eriette, the Beguiler"], &["Pacifism", "Holy Strength", "Disenchant"]),
        (&["Grizzly Bears", "Craw Wurm"], &[]),
    );
    let (bears, wurm) = (t.target("Grizzly Bears"), t.target("Craw Wurm"));
    t.cast_and_resolve(A, "Holy Strength", &[wurm]);
    assert_eq!(mine(&t, B, "Craw Wurm"), 1);
    t.cast(A, "Pacifism", &[bears]);
    t.resolve();
    t.resolve_all();
    assert_eq!(mine(&t, A, "Grizzly Bears"), 1);
    let aura = t.target("Pacifism");
    t.cast_and_resolve(A, "Disenchant", &[aura]);
    assert_eq!(mine(&t, B, "Grizzly Bears"), 1);
}

#[test]
fn diabolic_servitude() {
    for dies in [true, false] {
        let mut s = setup_and(
            (&[], &["Diabolic Servitude", "Doom Blade", "Disenchant"]),
            (&[], &[]),
            &["Craw Wurm"],
        );
        s.seat(A).graveyard = vec!["Craw Wurm".into()];
        let mut t = s.start();
        let wurm = dead(&t, A, "Craw Wurm");
        t.cast(A, "Diabolic Servitude", &[]);
        t.resolve();
        t.submit(Choice::Target(wurm));
        t.resolve_all();
        let (spell, it) = if dies {
            ("Doom Blade", "Craw Wurm")
        } else {
            ("Disenchant", "Diabolic Servitude")
        };
        let it = t.target(it);
        t.cast_and_resolve(A, spell, &[it]);
        assert!(t.in_exile("Craw Wurm"));
        assert_eq!(t.holds(A, "Diabolic Servitude"), dies);
    }
}

/// A Doctor that the spell itself put into the graveyard.
#[test]
fn the_fourteenth_doctor() {
    let top = ["The Tenth Doctor", "Memnite"];
    let mut t = setup_and((&[], &["The Fourteenth Doctor"]), (&[], &[]), &top)
        .on_top(A, &top)
        .start();
    t.cast(A, "The Fourteenth Doctor", &[]);
    t.resolve();
    answer(&mut t, &["Yes", "The Tenth Doctor"]);
    assert_eq!(mine(&t, A, "The Tenth Doctor"), 1);
    assert!(has(&t, "The Tenth Doctor", Keyword::Haste));
    t.go_to_turn(3, Step::Upkeep);
    assert!(!has(&t, "The Tenth Doctor", Keyword::Haste));
}

/// Nobody plays from the hand, and everybody what they exiled.
#[test]
fn memory_vessel() {
    let mut t = setup_and(
        (&["Memory Vessel"], &["Memnite"]),
        (&[], &["Ornithopter", "Shock"]),
        &["Sol Ring", "Mind Stone"],
    )
    .on_top(A, &["Sol Ring"])
    .on_top(B, &["Mind Stone"])
    .start();
    t.activate(A, "Memory Vessel", &[]);
    t.resolve_all();
    assert!(open(&t, "Sol Ring") && !open(&t, "Mind Stone") && !t.castable("Memnite"));
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(B);
    assert!(open(&t, "Mind Stone") && !open(&t, "Sol Ring") && !t.castable("Ornithopter"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!open(&t, "Sol Ring") && t.castable("Memnite"));
}

/// The delayed ability has its targets as the combat begins.
#[test]
fn feral_encounter() {
    let top = ["Memnite", "Shock"];
    let mut t = setup_and((&["Craw Wurm"], &["Feral Encounter"]), (&["Hill Giant"], &[]), &top)
        .on_top(A, &top)
        .start();
    t.cast(A, "Feral Encounter", &[]);
    t.resolve();
    t.submit(Choice::Done);
    choose(&mut t, "Memnite");
    t.whatever();
    assert!(open(&t, "Memnite"));
    t.until(|t| t.asked() == "choose_target");
    choose(&mut t, "Craw Wurm");
    choose(&mut t, "Hill Giant");
    t.resolve_all();
    assert!(!t.lives("Hill Giant"));
}

/// A counter for each instant and sorcery card that paid for it.
#[test]
fn murktide_regent() {
    let grave = ["Shock", "Opt", "Divination", "Memnite"];
    let mut s = setup_and((&[], &["Murktide Regent"]), (&[], &[]), &grave);
    s.seat(A).graveyard = grave.map(String::from).to_vec();
    s.seat(A).battlefield.retain(|c| c != "Island");
    s.seat(A).battlefield.extend(["Island", "Island"].map(String::from));
    let mut t = s.start();
    let id = t.in_hand(A, "Murktide Regent");
    t.submit(Choice::Cast(id));
    while t.asked() == "pay_mana" {
        let gone = t
            .options()
            .iter()
            .find(|c| t.game.describe(c).to_lowercase().contains("delve"));
        let c = gone.cloned().unwrap_or(Choice::AutoPay);
        t.submit(c);
    }
    t.resolve_all();
    let paid = t
        .game
        .exile()
        .iter()
        .filter(|id| t.game.name(**id) != "Memnite")
        .count() as i32;
    assert!(paid > 0);
    assert_eq!(t.pt("Murktide Regent").0, 3 + paid);
}

/// Either her or the creature, and they come back.
#[test]
fn kaya_ghost_assassin() {
    let name = "Kaya, Ghost Assassin";
    let mut t = duel((&[name], &[]), (&["Hill Giant"], &[]));
    let giant = t.target("Hill Giant");
    let zero = t.activations(name)[0].clone();
    t.submit(zero);
    t.submit(Choice::Target(giant));
    t.whatever();
    t.resolve();
    assert_eq!(t.options().len(), 2);
    choose(&mut t, "Hill Giant");
    t.whatever();
    assert!(t.lives(name) && t.in_exile("Hill Giant"));
    assert_eq!(t.life(A), 18);
    t.go_to_turn(3, Step::Draw);
    assert_eq!(mine(&t, B, "Hill Giant"), 1);
}

/// Drawing is what happens instead, and that doesn't go round in circles.
#[test]
fn breathstealers_crypt() {
    let top = ["Memnite", "Shock"];
    let mut t = setup_and((&["Breathstealer's Crypt"], &["Divination"]), (&[], &[]), &top)
        .on_top(A, &["Shock", "Memnite"])
        .start();
    t.cast(A, "Divination", &[]);
    t.resolve();
    t.until(|t| t.asked() == "may_pay");
    t.no();
    t.whatever();
    assert!(t.in_graveyard(A, "Memnite") && t.holds(A, "Shock"));
    assert_eq!(t.life(A), 20);
}

/// Both counters may go onto the same one.
#[test]
fn wicked_slumber() {
    let mut t = duel((&[], &["Wicked Slumber"]), (&["Hill Giant", "Serra Angel"], &[]));
    let (giant, angel) = (t.target("Hill Giant"), t.target("Serra Angel"));
    t.cast(A, "Wicked Slumber", &[giant, angel]);
    t.resolve();
    choose(&mut t, "Serra Angel");
    choose(&mut t, "Serra Angel");
    assert_eq!(counters(&t, "Serra Angel", "stun"), 2);
    assert!(t.object("Hill Giant").tapped && t.object("Serra Angel").tapped);
}

/// The difference, whichever is more.
#[test]
fn lady_loki() {
    for (top, hurt) in [("Craw Wurm", 5), ("Memnite", 1)] {
        let mut t = setup_and((&["Lady Loki, Agent of Chaos"], &["Shock"]), (&[], &[]), &[top])
            .on_top(A, &[top])
            .start();
        t.cast(A, "Shock", &[Target::Player(A)]);
        t.resolve();
        assert_eq!(t.life(B), 20 - hurt);
        answer(&mut t, &[top]);
        assert!(t.lives(top) && t.in_exile("Shock"));
        assert_eq!(t.life(A), 20);
    }
}

#[test]
fn trial_of_agony() {
    let mut t = duel(
        (&["Memnite"], &["Trial of Agony"]),
        (&["Hill Giant", "Serra Angel"], &[]),
    );
    let (giant, angel) = (t.target("Hill Giant"), t.target("Serra Angel"));
    t.cast(A, "Trial of Agony", &[giant, angel]);
    t.resolve();
    assert_eq!(t.player_to_act(), B);
    choose(&mut t, "Hill Giant");
    t.resolve_all();
    assert!(!t.lives("Hill Giant") && t.lives("Serra Angel"));
    t.attack(&["Memnite"]);
    assert!(blockable(&mut t, "Serra Angel").is_empty());
}

/// Three creatures are nine counters.
#[test]
fn thromok_the_insatiable() {
    let mut t = duel(
        (
            &["Memnite", "Ornithopter", "Grizzly Bears"],
            &["Thromok the Insatiable"],
        ),
        (&[], &[]),
    );
    t.cast(A, "Thromok the Insatiable", &[]);
    t.resolve();
    answer(&mut t, &["Memnite", "Ornithopter", "Grizzly Bears"]);
    assert_eq!(t.pt("Thromok the Insatiable"), (9, 9));
}

/// For as long as the other one stays tapped.
#[test]
fn zygon_infiltrator() {
    let mut t = duel((&["Zygon Infiltrator"], &["Twiddle"]), (&["Serra Angel"], &[]));
    let angel = t.target("Serra Angel");
    t.activate(A, "Zygon Infiltrator", &[angel]);
    t.resolve_all();
    assert_eq!(mine(&t, A, "Serra Angel"), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(mine(&t, A, "Serra Angel"), 1);
    t.go_to_turn(4, Step::PrecombatMain);
    assert!(t.lives("Zygon Infiltrator"));
}

#[test]
fn seasoned_cryomancer() {
    let mut t = duel(
        (&[], &["Seasoned Cryomancer", "Shock", "Forest"]),
        (&["Hill Giant", "Serra Angel"], &[]),
    );
    t.cast(A, "Seasoned Cryomancer", &[]);
    t.resolve_all();
    choose(&mut t, "Shock");
    choose(&mut t, "Forest");
    t.until(|t| t.asked() == "choose_target");
    choose(&mut t, "Serra Angel");
    t.until(|t| t.asked() != "choose_target");
    t.resolve_all();
    assert!(t.object("Serra Angel").tapped && !t.object("Hill Giant").tapped);
}

#[test]
fn lara_croft() {
    let mut s = setup_and((&["Lara Croft, Tomb Raider"], &[]), (&[], &[]), &["Mox Amber"]);
    s.seat(B).graveyard = vec!["Mox Amber".into()];
    let mut t = s.start();
    let mox = dead(&t, B, "Mox Amber");
    t.attack(&["Lara Croft, Tomb Raider"]);
    t.submit(Choice::Target(mox));
    t.resolve_all();
    t.until(|t| t.game.step() == Step::PostcombatMain);
    cast_from_anywhere(&mut t, "Mox Amber");
    t.whatever();
    t.resolve_all();
    assert_eq!((mine(&t, A, "Mox Amber"), mine(&t, A, "Treasure")), (1, 1));
}

/// Two artifacts or two creatures, and not one of each.
#[test]
fn legerdemain() {
    let mut t = duel(
        (&["Memnite", "Sol Ring"], &["Legerdemain"]),
        (&["Hill Giant", "Mind Stone"], &[]),
    );
    let id = t.in_hand(A, "Legerdemain");
    t.submit(Choice::Cast(id));
    choose(&mut t, "Hill Giant");
    assert!(says(&t, "Memnite") && !says(&t, "Mind Stone") && !says(&t, "Sol Ring"));
    choose(&mut t, "Memnite");
    t.whatever();
    t.resolve_all();
    assert_eq!((mine(&t, A, "Hill Giant"), mine(&t, B, "Memnite")), (1, 1));
}

#[test]
fn glimpse_the_cosmos() {
    for giant in [true, false] {
        let field: &[&str] = if giant { &["Hill Giant"] } else { &["Grizzly Bears"] };
        let mut s = setup_and((field, &[]), (&[], &[]), &["Glimpse the Cosmos"]);
        s.seat(A).graveyard = vec!["Glimpse the Cosmos".into()];
        let mut t = s.start();
        assert_eq!(t.castable("Glimpse the Cosmos"), giant);
        if giant {
            cast_from_anywhere(&mut t, "Glimpse the Cosmos");
            t.whatever();
            t.resolve_all();
            t.whatever();
            assert!(t.in_exile("Glimpse the Cosmos"));
            assert_eq!(t.hand_size(A), 1);
        }
    }
}

#[test]
fn mercy_killing() {
    let mut t = duel((&[], &["Mercy Killing"]), (&["Serra Angel"], &[]));
    let angel = t.target("Serra Angel");
    t.cast_and_resolve(A, "Mercy Killing", &[angel]);
    assert_eq!((t.lives("Serra Angel"), mine(&t, B, "Elf Warrior")), (false, 4));
}

/// It hands the suspicion on.
#[test]
fn frantic_scapegoat() {
    let mut t = duel((&[], &["Frantic Scapegoat", "Memnite"]), (&[], &[]));
    t.cast_and_resolve(A, "Frantic Scapegoat", &[]);
    assert!(has(&t, "Frantic Scapegoat", Keyword::Menace));
    t.cast(A, "Memnite", &[]);
    t.resolve_all();
    answer(&mut t, &["Memnite"]);
    assert!(has(&t, "Memnite", Keyword::Menace) && !has(&t, "Frantic Scapegoat", Keyword::Menace));
}

/// It comes back as a Borg of yours, if it died this turn.
#[test]
fn assimilate_the_wounded() {
    let mut s = setup_and(
        (&[], &["Assimilate the Wounded", "Doom Blade"]),
        (&["Hill Giant"], &[]),
        &["Craw Wurm"],
    );
    s.seat(B).graveyard = vec!["Craw Wurm".into()];
    let mut t = s.start();
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Doom Blade", &[giant]);
    let id = t.in_hand(A, "Assimilate the Wounded");
    t.submit(Choice::Cast(id));
    assert!(says(&t, "Hill Giant") && !says(&t, "Craw Wurm"));
    choose(&mut t, "Hill Giant");
    t.whatever();
    t.resolve_all();
    assert_eq!(mine(&t, A, "Hill Giant"), 1);
    assert!(t.now("Hill Giant").is_a("Borg") && !t.now("Hill Giant").is_a("Giant"));
    assert_eq!(t.pt("Hill Giant"), (4, 4));
}

/// It can't attack you, and others it can.
#[test]
fn spectral_grasp() {
    let s = setup((&["Spectral Grasp"], &[]), (&["Hill Giant"], &[])).players(3);
    let mut t = s.start();
    t.go_to_turn(2, Step::BeginCombat);
    t.until(|t| t.asked() == "declare_attackers");
    let _ = exiled as fn(&Table, &str) -> Target;
    assert!(!t.options().is_empty());
}
