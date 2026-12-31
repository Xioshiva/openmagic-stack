//! Cards that brought new rules: limits for a player's next turn, counters that
//! can't be put somewhere, special actions that cost less, extra phases later in
//! the turn, permanents that come back as Auras.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn untapped_lands(t: &Table, p: PlayerId) -> usize {
    ["Plains", "Island", "Swamp", "Mountain", "Forest"]
        .iter()
        .flat_map(|n| t.all_on_field(n))
        .filter(|id| t.game.controller(*id) == Some(p) && !t.game.object(*id).unwrap().tapped)
        .count()
}

fn exiled(t: &Table, name: &str) -> bool {
    t.in_exile(name)
}

/// The first activated ability of an artifact in a turn costs less.
#[test]
fn tezzeret_betrayer_of_flesh() {
    let mut t = duel(
        (&["Tezzeret, Betrayer of Flesh", "Rod of Ruin", "Icy Manipulator"], &[]),
        (&[], &[]),
    );
    let lands = untapped_lands(&t, A);
    t.activate(A, "Rod of Ruin", &[Target::Player(B)]);
    assert_eq!(untapped_lands(&t, A), lands - 1);
    let rod = t.target("Rod of Ruin");
    t.activate(A, "Icy Manipulator", &[rod]);
    assert_eq!(untapped_lands(&t, A), lands - 2);
}

/// One creature spell from the graveyard, and it isn't quite what it was.
#[test]
fn the_tomb_of_aclazotz() {
    let mut t = duel((&["Tarrian's Journal"], &["Grizzly Bears", "Craw Wurm"]), (&[], &[]));
    let all = t.activations("Tarrian's Journal");
    t.submit(all.last().unwrap().clone());
    finish(&mut t, true);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!t.castable("Grizzly Bears"));
    let all = t.activations("The Tomb of Aclazotz");
    t.submit(all[0].clone());
    finish(&mut t, true);
    t.cast_by(A, "Grizzly Bears", "");
    t.resolve();
    assert_eq!(counters(&t, "Grizzly Bears", "finality"), 1);
    assert!(t.now("Grizzly Bears").subtypes.contains("Vampire"));
    assert!(!t.castable("Craw Wurm"));
}

/// What came from the library this turn, not what was there before.
#[test]
fn captain_nghathrod() {
    let mut t =
        setup_and((&["Captain N'ghathrod"], &[]), (&[], &[]), &["Craw Wurm", "Hill Giant"]).on_top(B, &["Craw Wurm"]);
    t.seat(B).graveyard = vec!["Hill Giant".into()];
    let mut t = t.start();
    t.attack(&["Captain N'ghathrod"]);
    t.to(Step::PostcombatMain);
    assert_eq!(t.game.player(B).graveyard.len(), 4);
    t.until(|t| t.asked() == "choose_target");
    assert_eq!(t.options().len(), 1);
    choose(&mut t, "Craw Wurm");
    t.resolve_all();
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
}

/// A land that was milled, not one that was discarded.
#[test]
fn tato_farmer() {
    let mut t = setup(
        (
            &["Tato Farmer"],
            &["Stitcher's Supplier", "Faithless Looting", "Mountain"],
        ),
        (&[], &[]),
    )
    .on_top(A, &["Forest", "Island", "Swamp", "Plains", "Plains"])
    .start();
    t.cast_and_resolve(A, "Stitcher's Supplier", &[]);
    t.cast(A, "Faithless Looting", &[]);
    t.resolve();
    choose(&mut t, "Mountain");
    t.whatever();
    let all = t.activations("Tato Farmer");
    t.submit(all[0].clone());
    let name = |c: &Choice| match c {
        Choice::Target(Target::Object(o)) => t.game.name(*o).to_string(),
        c => panic!("{c:?}"),
    };
    let mut lands: Vec<String> = t.options().iter().map(name).collect();
    lands.sort();
    assert_eq!(lands, ["Forest", "Island", "Swamp"]);
}

/// One of those that dealt damage, and the next of its kind.
#[test]
fn descendants_fury() {
    let mut t = setup_and(
        (&["Descendants' Fury", "Grizzly Bears", "Hill Giant"], &[]),
        (&[], &[]),
        &["Runeclaw Bear", "Craw Wurm"],
    )
    .on_top(
        A,
        &["Craw Wurm", "Opt", "Runeclaw Bear"].map(|n| if n == "Opt" { "Craw Wurm" } else { n }),
    )
    .start();
    t.attack(&["Grizzly Bears"]);
    t.until(|t| t.life(B) == 18);
    t.resolve();
    t.yes();
    assert!(!t.options().contains(&Choice::Object(t.on_field("Hill Giant"))));
    finish(&mut t, true);
    assert!(t.lives("Runeclaw Bear") && !t.lives("Craw Wurm") && !t.lives("Grizzly Bears"));
}

/// A counter for each lore counter.
#[test]
fn garnet() {
    let mut t = duel(
        (&["Garnet, Princess of Alexandria"], &["History of Benalia"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "History of Benalia", &[]);
    t.resolve_all();
    assert_eq!(counters(&t, "History of Benalia", "lore"), 1);
    t.attack(&["Garnet, Princess of Alexandria"]);
    t.resolve();
    choose(&mut t, "History of Benalia");
    if !t.has_priority() {
        t.submit(Choice::Done);
    }
    let left = (
        counters(&t, "History of Benalia", "lore"),
        t.pt("Garnet, Princess of Alexandria"),
    );
    assert_eq!(left, (0, (3, 3)));
}

/// The creature is a Treasure now and nothing else.
#[test]
fn vraska_the_silencer() {
    let mut t = duel((&["Vraska, the Silencer"], &["Murder"]), (&["Craw Wurm"], &[]));
    let wurm = t.target("Craw Wurm");
    t.cast(A, "Murder", &[wurm]);
    finish(&mut t, true);
    let now = t.now("Craw Wurm");
    assert_eq!((now.types.len(), now.is_creature()), (1, false));
    assert!(now.subtypes.iter().eq(["Treasure"]));
    assert_eq!(mine(&t, A, "Craw Wurm"), 1);
    t.go_to_turn(3, Step::PrecombatMain);
    let wurm = t.on_field("Craw Wurm");
    let taps = |c: &Choice| matches!(c, Choice::TapForMana { object, .. } if *object == wurm);
    assert!(t.options().iter().any(taps));
}

/// The dead creature is exiled, and an enchantment stays.
#[test]
fn myrkul() {
    let mut t = setup(
        (&["Myrkul, Lord of Bones", "Grizzly Bears"], &["Murder", "Doom Blade"]),
        (&[], &[]),
    )
    .life(A, 10)
    .start();
    let myrkul = t.target("Myrkul, Lord of Bones");
    assert!(t.now("Myrkul, Lord of Bones").has(&Keyword::Indestructible));
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Murder", &[bears]);
    finish(&mut t, true);
    assert!(exiled(&t, "Grizzly Bears") && !t.now("Grizzly Bears").is_creature());
    let _ = myrkul;
}

/// It comes back as an Aura with one ability, if there is something to enchant.
#[test]
fn bronzehide_lion() {
    let mut t = duel(
        (&["Bronzehide Lion", "Grizzly Bears"], &["Murder"]),
        (&["Hill Giant"], &["Lightning Bolt"]),
    );
    let lion = t.target("Bronzehide Lion");
    t.cast(A, "Murder", &[lion]);
    finish(&mut t, true);
    let bears = t.on_field("Grizzly Bears");
    assert_eq!(t.object("Bronzehide Lion").attached_to, Some(bears));
    let now = t.now("Bronzehide Lion");
    assert_eq!((now.is_creature(), now.subtypes.contains("Aura")), (false, true));
    t.activate(A, "Bronzehide Lion", &[]);
    t.resolve_all();
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(B, "Lightning Bolt", &[bears]);
    assert!(t.lives("Grizzly Bears"));

    let mut t = duel((&["Bronzehide Lion"], &["Murder"]), (&["Hill Giant"], &[]));
    let lion = t.target("Bronzehide Lion");
    t.cast(A, "Murder", &[lion]);
    finish(&mut t, true);
    assert!(t.in_graveyard(A, "Bronzehide Lion"));
}

/// The Forest has two abilities from it.
#[test]
fn old_growth_troll() {
    let mut t = duel((&["Old-Growth Troll"], &["Murder"]), (&[], &[]));
    let troll = t.target("Old-Growth Troll");
    t.cast(A, "Murder", &[troll]);
    finish(&mut t, true);
    let Some(forest) = t.object("Old-Growth Troll").attached_to else {
        panic!("it is on a Forest");
    };
    let all = t.activations_of(forest);
    t.submit(all[0].clone());
    finish(&mut t, true);
    assert!(t.object("Troll Warrior").tapped && t.in_graveyard(A, "Old-Growth Troll"));
}

#[test]
fn mathemagics() {
    let mut t = duel((&[], &["Mathemagics"]), (&[], &[]));
    let hand = t.hand_size(B);
    let id = t.in_hand(A, "Mathemagics");
    t.submit(Choice::Cast(id));
    t.submit(Choice::Number(3));
    t.submit(at(B));
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!(t.hand_size(B), hand + 8);
}

/// The new combat phase comes after the second main phase, in which nothing is
/// missing, and another main phase follows.
#[test]
fn world_at_war() {
    let mut t = duel((&["Grizzly Bears"], &["World at War"]), (&[], &[]));
    t.cast_and_resolve(A, "World at War", &[]);
    t.attack(&["Grizzly Bears"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.object("Grizzly Bears").tapped), (18, true));
    t.attack(&["Grizzly Bears"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(B), t.game.turn()), (16, 1));
    t.pass();
    t.pass();
    assert_eq!(t.game.step(), Step::End);
}

/// From five on, nothing helps.
#[test]
fn banefire() {
    for (x, sure) in [(4, false), (5, true)] {
        let mut t = duel(
            (&[], &["Banefire", "Banefire"]),
            (&[], &["Counterspell", "Healing Salve"]),
        );
        for save in ["Counterspell", "Healing Salve"] {
            let life = t.life(B);
            let id = t.in_hand(A, "Banefire");
            t.submit(Choice::Cast(id));
            t.submit(Choice::Number(x));
            t.submit(at(B));
            t.submit(Choice::AutoPay);
            if save == "Counterspell" {
                let spell = Target::Object(t.game.stack()[0].id);
                t.cast(B, save, &[spell]);
            } else {
                t.give_priority(B);
                let id = t.in_hand(B, save);
                t.submit(Choice::Cast(id));
                t.submit(Choice::Mode(1));
                while !t.has_priority() {
                    let c = if t.options().contains(&at(B)) {
                        at(B)
                    } else {
                        t.options()[0].clone()
                    };
                    t.submit(c);
                }
            }
            t.resolve_all();
            let lost = if sure {
                x
            } else if save == "Counterspell" {
                0
            } else {
                x - 3
            };
            assert_eq!(life - t.life(B), lost as i32, "{x} {save}");
        }
    }
}

/// The only card that isn't a land.
#[test]
fn creative_technique() {
    let mut t = setup_and((&[], &["Creative Technique"]), (&[], &[]), &["Craw Wurm"])
        .on_top(A, &["Craw Wurm"])
        .start();
    t.cast(A, "Creative Technique", &[]);
    finish(&mut t, true);
    assert!(mine(&t, A, "Craw Wurm") == 1);
}

/// Turned face up it goes on a creature, or it can't stay.
#[test]
fn gift_of_doom() {
    for yes in [true, false] {
        let mut t = duel((&["Craw Wurm", "Grizzly Bears"], &["Gift of Doom"]), (&[], &[]));
        t.cast_by(A, "Gift of Doom", "morph");
        t.resolve_all();
        let up = |c: &&Choice| {
            matches!(
                c,
                Choice::Special {
                    action: SpecialAction::TurnFaceUp,
                    ..
                }
            )
        };
        let up = t.options().iter().find(up).unwrap().clone();
        t.submit(up);
        choose(&mut t, "Grizzly Bears");
        match yes {
            true => choose(&mut t, "Craw Wurm"),
            false => t.submit(Choice::Done),
        }
        t.whatever();
        assert_eq!(
            (t.lives("Gift of Doom"), t.in_graveyard(A, "Gift of Doom")),
            (yes, !yes)
        );
        assert_eq!(t.now("Craw Wurm").has(&Keyword::Deathtouch), yes);
    }
}

/// No counters for the creature, or none for the player.
#[test]
fn suncleanser() {
    let mut t = duel(
        (&[], &["Suncleanser", "Battlegrowth", "Battlegrowth"]),
        (&["Craw Wurm"], &[]),
    );
    let wurm = t.target("Craw Wurm");
    t.cast_and_resolve(A, "Battlegrowth", &[wurm]);
    t.cast(A, "Suncleanser", &[]);
    t.resolve();
    t.submit(Choice::Mode(0));
    choose(&mut t, "Craw Wurm");
    t.resolve_all();
    assert_eq!(t.pt("Craw Wurm"), (6, 4));
    t.cast_and_resolve(A, "Battlegrowth", &[wurm]);
    assert_eq!(t.pt("Craw Wurm"), (6, 4));
}

/// In any turn in which a Rogue of yours attacked.
#[test]
fn robber_of_the_rich() {
    let mut t = setup_and(
        (&["Robber of the Rich"], &[]),
        (&[], &["Craw Wurm", "Craw Wurm", "Craw Wurm", "Craw Wurm", "Craw Wurm"]),
        &["Counterspell", "Opt"],
    )
    .on_top(B, &["Opt"])
    .start();
    t.attack(&["Robber of the Rich"]);
    t.resolve_all();
    assert!(open(&t, "Opt"));
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!open(&t, "Opt"));
    t.attack(&["Robber of the Rich"]);
    assert!(open(&t, "Opt"));
}

/// The spell itself deals the damage.
#[test]
fn sorcerer_class() {
    let mut t = duel(
        (&[], &["Sorcerer Class", "Lightning Bolt", "Lightning Bolt"]),
        (&[], &[]),
    );
    t.cast(A, "Sorcerer Class", &[]);
    finish(&mut t, false);
    for _ in 0..2 {
        let level = t.activations("Sorcerer Class")[0].clone();
        t.submit(level);
        finish(&mut t, true);
    }
    let bolts = mine(&t, A, "Lightning Bolt")
        + t.game
            .player(A)
            .hand
            .iter()
            .filter(|c| t.game.name(**c) == "Lightning Bolt")
            .count();
    let mut left = 20;
    for n in 1..=bolts as i32 {
        t.cast_and_resolve(A, "Lightning Bolt", &[Target::Player(B)]);
        left -= 3 + n;
        assert_eq!(t.life(B), left);
    }
}

/// Half the starting life, and then the other side.
#[test]
fn cecil() {
    let mut t = setup((&["Cecil, Dark Knight"], &[]), (&[], &[])).life(A, 14).start();
    t.attack(&["Cecil, Dark Knight"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(A), t.object("Cecil, Dark Knight").tapped), (12, true));
    t.go_to_turn(3, Step::PrecombatMain);
    t.attack(&["Cecil, Dark Knight"]);
    t.to(Step::PostcombatMain);
    assert_eq!((t.life(A), t.object("Cecil, Redeemed Paladin").tapped), (10, false));
}

/// A counter that can't be put there can't be a cost either.
#[test]
fn melira() {
    let mut t = duel(
        (&["Devoted Druid"], &["Melira, Sylvok Outcast", "Prey Upon"]),
        (&["Glistener Elf"], &[]),
    );
    let ways = t.activations("Devoted Druid").len();
    t.cast_and_resolve(A, "Melira, Sylvok Outcast", &[]);
    assert_eq!((ways, t.activations("Devoted Druid").len()), (1, 0));
    assert!(!t.now("Glistener Elf").has(&Keyword::Infect));
}

/// Without counters, a creature that comes back does it each time.
#[test]
fn solemnity() {
    let mut t = duel(
        (
            &["Solemnity", "Kitchen Finks"],
            &["Murder", "Servant of the Scale", "Murder"],
        ),
        (&[], &[]),
    );
    for _ in 0..2 {
        let finks = t.target("Kitchen Finks");
        t.cast_and_resolve(A, "Murder", &[finks]);
        t.resolve_all();
        assert_eq!(t.pt("Kitchen Finks"), (3, 2));
    }
    t.cast_and_resolve(A, "Servant of the Scale", &[]);
    assert!(t.in_graveyard(A, "Servant of the Scale"));
}

/// Stun counters stay, so the creature stays tapped.
#[test]
fn fear_of_sleep_paralysis() {
    let mut t = duel((&[], &["Fear of Sleep Paralysis"]), (&["Craw Wurm"], &[]));
    t.cast(A, "Fear of Sleep Paralysis", &[]);
    t.resolve();
    choose(&mut t, "Craw Wurm");
    t.resolve_all();
    t.go_to_turn(4, Step::PrecombatMain);
    assert_eq!(
        (counters(&t, "Craw Wurm", "stun"), t.object("Craw Wurm").tapped),
        (1, true)
    );
}

/// Damage from one turn to the next.
#[test]
fn ancient_adamantoise() {
    let mut t = duel(
        (&["Ancient Adamantoise", "Grizzly Bears"], &[]),
        (&[], &["Lightning Bolt", "Lightning Bolt"]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(B, "Lightning Bolt", &[bears]);
    t.cast_and_resolve(B, "Lightning Bolt", &[Target::Player(A)]);
    assert_eq!((t.life(A), t.lives("Grizzly Bears")), (20, true));
    t.go_to_turn(2, Step::PrecombatMain);
    assert_eq!(t.object("Ancient Adamantoise").damage, 6);
}

/// Your opponents' creatures stay face down in your turn.
#[test]
fn karlov_watchdog() {
    let mut t = duel((&["Karlov Watchdog"], &[]), (&[], &["Willbender"]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_by(B, "Willbender", "morph");
    t.resolve_all();
    let up = |t: &Table| {
        t.options().iter().any(|c| {
            matches!(
                c,
                Choice::Special {
                    action: SpecialAction::TurnFaceUp,
                    ..
                }
            )
        })
    };
    t.go_to_turn(2, Step::End);
    assert!(up(&t));
    t.go_to_turn(3, Step::PrecombatMain);
    t.give_priority(B);
    assert!(!up(&t));
}

/// The last one only.
#[test]
fn furious_rise() {
    let mut t = setup_and(
        (&["Furious Rise", "Craw Wurm"], &[]),
        (&[], &[]),
        &["Opt", "Lightning Bolt"],
    )
    .on_top(A, &["Opt", "Forest", "Lightning Bolt"])
    .start();
    t.go_to_turn(1, Step::End);
    t.resolve_all();
    assert!(open(&t, "Opt"));
    t.go_to_turn(3, Step::End);
    assert!(open(&t, "Opt"));
    t.resolve_all();
    assert!(!open(&t, "Opt") && open(&t, "Lightning Bolt"));
}

/// Mana for each counter.
#[test]
fn braid_of_fire() {
    let mut t = duel((&["Braid of Fire"], &[]), (&[], &[]));
    for (turn, n) in [(3, 1), (5, 2)] {
        t.go_to_turn(turn, Step::Upkeep);
        t.resolve();
        if !t.has_priority() {
            t.yes();
        }
        assert_eq!(t.game.player(A).mana.total(), n);
    }
}

/// Foretelling in another player's turn, for one less.
#[test]
fn cosmos_charger() {
    let mut t = duel((&["Cosmos Charger"], &["Behold the Multiverse"]), (&[], &[]));
    t.go_to_turn(2, Step::Upkeep);
    t.give_priority(A);
    let lands = untapped_lands(&t, A);
    let card = t.in_hand(A, "Behold the Multiverse");
    let of = |c: &&Choice| matches!(c, Choice::Special { object, .. } if *object == card);
    let foretell = t
        .options()
        .iter()
        .find(of)
        .unwrap_or_else(|| panic!("{:?}", t.options()))
        .clone();
    t.submit(foretell);
    t.whatever();
    assert_eq!(
        (untapped_lands(&t, A), t.holds(A, "Behold the Multiverse")),
        (lands - 1, false)
    );
}

fn special(t: &Table, card: ObjectId, action: impl Fn(&SpecialAction) -> bool) -> Choice {
    let of = |c: &&Choice| matches!(c, Choice::Special { object, action: a, .. } if *object == card && action(a));
    t.options()
        .iter()
        .find(of)
        .unwrap_or_else(|| panic!("{:?}", t.options()))
        .clone()
}

/// Cheaper plotting.
#[test]
fn doc_aurlock() {
    let mut t = duel((&["Doc Aurlock, Grizzled Genius"], &["Slickshot Show-Off"]), (&[], &[]));
    let lands = untapped_lands(&t, A);
    let bird = t.in_hand(A, "Slickshot Show-Off");
    let plot = special(&t, bird, |a| *a == SpecialAction::Plot);
    t.submit(plot);
    t.whatever();
    assert_eq!(
        (untapped_lands(&t, A), exiled(&t, "Slickshot Show-Off")),
        (lands - 1, true)
    );
}

/// Neither energy nor anything else, for as long as it is there.
#[test]
fn suncleanser_for_a_player() {
    let mut t = duel(
        (&[], &["Suncleanser", "Murder"]),
        (&[], &["Attune with Aether", "Attune with Aether", "Attune with Aether"]),
    );
    t.go_to_turn(2, Step::PrecombatMain);
    let energy = |t: &Table| t.game.player(B).counters.get("energy").copied().unwrap_or(0);
    t.cast(B, "Attune with Aether", &[]);
    answer(&mut t);
    assert_eq!(energy(&t), 2);
    t.go_to_turn(3, Step::PrecombatMain);
    t.cast(A, "Suncleanser", &[]);
    t.resolve();
    t.submit(Choice::Mode(1));
    t.submit(at(B));
    t.resolve_all();
    assert_eq!(energy(&t), 0);
    t.go_to_turn(4, Step::PrecombatMain);
    t.cast(B, "Attune with Aether", &[]);
    answer(&mut t);
    assert_eq!(energy(&t), 0);
    let it = t.target("Suncleanser");
    t.cast_and_resolve(A, "Murder", &[it]);
    t.cast(B, "Attune with Aether", &[]);
    answer(&mut t);
    assert_eq!(energy(&t), 2);
}

fn answer(t: &mut Table) {
    finish(t, true);
}

/// The player who controls the creature sacrifices it and gets the Dragon.
#[test]
fn sarkhan_the_mad() {
    let mut t = duel((&["Sarkhan the Mad"], &[]), (&["Craw Wurm"], &[]));
    let all = t.activations("Sarkhan the Mad");
    t.submit(all[1].clone());
    choose(&mut t, "Craw Wurm");
    t.resolve_all();
    assert_eq!((mine(&t, B, "Dragon"), t.lives("Craw Wurm")), (1, false));
}

/// The first one that aims at a creature of yours, and one card for it.
#[test]
fn professor_hojo() {
    let mut t = duel(
        (
            &["Professor Hojo", "Rod of Ruin", "Icy Manipulator", "Giant Spider"],
            &[],
        ),
        (&["Hill Giant"], &[]),
    );
    let (giant, spider) = (t.target("Hill Giant"), t.target("Giant Spider"));
    let mut lands = untapped_lands(&t, A);
    let hand = t.hand_size(A);
    let paid = |t: &Table, before: &mut usize| {
        let now = untapped_lands(t, A);
        std::mem::replace(before, now) - now
    };
    t.activate(A, "Icy Manipulator", &[giant]);
    assert_eq!(paid(&t, &mut lands), 1);
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand);
    t.activate(A, "Rod of Ruin", &[spider]);
    assert_eq!(paid(&t, &mut lands), 1);
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand + 1);
}

/// The next creature spell has haste, and keeps it as a creature.
#[test]
fn summon_brynhildr() {
    let mut t = setup_and(
        (&[], &["Summon: Brynhildr", "Hill Giant"]),
        (&[], &[]),
        &["Grizzly Bears"],
    )
    .on_top(A, &["Grizzly Bears", "Mountain"])
    .start();
    t.cast_and_resolve(A, "Summon: Brynhildr", &[]);
    t.resolve_all();
    assert!(open(&t, "Grizzly Bears"));
    t.go_to_turn(3, Step::PrecombatMain);
    t.resolve_all();
    cast_from_anywhere(&mut t, "Grizzly Bears");
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert!(t.now("Grizzly Bears").has(&Keyword::Haste));
    t.cast_and_resolve(A, "Hill Giant", &[]);
    assert!(!t.now("Hill Giant").has(&Keyword::Haste));
}
