//! More of the cards that Commander decks play most, against their official
//! rulings: what lasts, what is counted, and where a card is when it matters.

use crate::by_hand_more::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

/// "If the creature would leave the battlefield, exile it instead" is true from
/// the moment that it returns.
#[test]
#[ignore = "card: has the replacement only from the end step on"]
fn whip_of_erebos() {
    for answer in ["Murder", "Unsummon", ""] {
        let mut s = setup_and(
            (&["Whip of Erebos"], &[]),
            (&[], &[answer].map(|n| if n.is_empty() { "Murder" } else { n })),
            &["Grizzly Bears"],
        );
        s.seat(A).graveyard = vec!["Grizzly Bears".into()];
        let mut t = s.start();
        let bears = dead(&t, A, "Grizzly Bears");
        t.activate(A, "Whip of Erebos", &[bears]);
        t.resolve();
        assert!(t.now("Grizzly Bears").has(&Keyword::Haste));
        if !answer.is_empty() {
            let bears = t.target("Grizzly Bears");
            t.cast_and_resolve(B, answer, &[bears]);
        } else {
            t.go_to_turn(2, Step::Upkeep);
        }
        assert!(t.in_exile("Grizzly Bears"), "{answer}");
    }
}

/// Both parts end with the turn.
#[test]
#[ignore = "card: the first strike lasts forever"]
fn legion_leadership() {
    let mut t = duel((&["Grizzly Bears"], &["Legion Leadership"]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Legion Leadership", &[bears]);
    assert_eq!(t.pt("Grizzly Bears"), (4, 2));
    assert!(t.now("Grizzly Bears").has(&Keyword::FirstStrike));
    t.go_to_turn(2, Step::Upkeep);
    assert_eq!(t.pt("Grizzly Bears"), (2, 2));
    assert!(!t.now("Grizzly Bears").has(&Keyword::FirstStrike));
}

/// The same for the second half of a sentence.
#[test]
#[ignore = "card: the haste and the Swamps last forever"]
fn until_end_of_turn_and_what_follows() {
    let mut t = duel((&[], &["Grab the Reins", "Nightcreep"]), (&["Hill Giant"], &[]));
    let giant = t.target("Hill Giant");
    let reins = t.in_hand(A, "Grab the Reins");
    t.submit(Choice::Cast(reins));
    while !t.has_priority() {
        match t.asked().as_str() {
            "choose_target" => t.submit(Choice::Target(giant)),
            "pay_mana" => t.submit(Choice::AutoPay),
            "pay_extra" => t.no(),
            _ => t.submit(Choice::Mode(0)),
        }
    }
    finish(&mut t, true);
    t.cast_and_resolve(A, "Nightcreep", &[]);
    let now = t.now("Hill Giant");
    assert!(now.controller == A && now.has(&Keyword::Haste) && now.colors.contains(&Color::B));
    assert_eq!(swamps(&t), 80);
    t.go_to_turn(2, Step::Upkeep);
    let now = t.now("Hill Giant");
    assert!(now.controller == B && now.colors.contains(&Color::R));
    assert_eq!((now.has(&Keyword::Haste), swamps(&t)), (false, 16));
}

fn swamps(t: &Table) -> usize {
    let lands = BASICS.iter().flat_map(|name| t.all_on_field(name));
    let swamp = |id: &ObjectId| t.game.characteristics(*id).unwrap().subtypes.contains("Swamp");
    lands.filter(swamp).count()
}

/// Five others than the one that enters, not than the land that counts them.
#[test]
#[ignore = "card: counts the land that enters as another one"]
fn five_other_mountains() {
    for (land, basic) in [
        ("Valakut, the Molten Pinnacle", "Mountain"),
        ("Roiling Canopy", "Forest"),
    ] {
        for (there, happens) in [(4, false), (5, true)] {
            let mut field = vec![basic; there];
            field.extend([land, "Grizzly Bears"]);
            let mut t = real(&[land, "Grizzly Bears"])
                .field(A, &field)
                .hand(A, &[basic])
                .start();
            cast_from_anywhere(&mut t, basic);
            if t.asked() == "choose_target" {
                let bears = t.target("Grizzly Bears");
                t.submit(Choice::Target(if basic == "Forest" {
                    bears
                } else {
                    Target::Player(B)
                }));
            }
            finish(&mut t, true);
            let done = (t.life(B), t.pt("Grizzly Bears").0);
            let expected = match (happens, basic) {
                (false, _) => (20, 2),
                (true, "Forest") => (20, 5),
                (true, _) => (17, 2),
            };
            assert_eq!(done, expected, "{there} others, {land}");
        }
    }
}

/// No other than the creature that attacks: it doesn't have to be Jin Sakai.
#[test]
#[ignore = "card: counts the attacking creature as another one"]
fn jin_sakai_and_someone_else() {
    for (who, happens) in [
        (&["Grizzly Bears"][..], true),
        (&["Jin Sakai, Ghost of Tsushima"][..], true),
        (&["Grizzly Bears", "Hill Giant"][..], false),
    ] {
        let mut t = duel(
            (&["Jin Sakai, Ghost of Tsushima", "Grizzly Bears", "Hill Giant"], &[]),
            (&[], &[]),
        );
        t.attack(who);
        assert_eq!(
            !t.game.stack().is_empty() || t.asked() == "choose_mode",
            happens,
            "{who:?}"
        );
    }
}

/// "Any other target" than the enchanted creature, not than the Aura.
#[test]
#[ignore = "card: can target the enchanted creature"]
fn pain_for_all() {
    let mut t = duel((&["Grizzly Bears"], &["Pain for All"]), (&["Hill Giant"], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Pain for All", &[bears]);
    t.resolve();
    assert_eq!(t.asked(), "choose_target");
    let others = [t.target("Hill Giant"), Target::Player(A), Target::Player(B)];
    let all: Vec<_> = t.options().to_vec();
    assert!(others.iter().all(|o| all.contains(&Choice::Target(*o))));
    assert!(!all.contains(&Choice::Target(bears)));
}

/// "Other creatures you control" than the enchanted one.
#[test]
#[ignore = "card: counts the counters on the enchanted creature too"]
fn gleam_of_authority() {
    let mut t = duel(
        (
            &["Grizzly Bears", "Hill Giant"],
            &["Gleam of Authority", "Battlegrowth", "Battlegrowth", "Battlegrowth"],
        ),
        (&[], &[]),
    );
    let (bears, giant) = (t.target("Grizzly Bears"), t.target("Hill Giant"));
    t.cast_and_resolve(A, "Gleam of Authority", &[bears]);
    for grown in [bears, giant, giant] {
        t.cast_and_resolve(A, "Battlegrowth", &[grown]);
    }
    assert_eq!(t.pt("Grizzly Bears"), (2 + 1 + 2, 2 + 1 + 2));
}

/// "Other creatures you control get -1/-1" than the enchanted one.
#[test]
#[ignore = "card: the enchanted creature gets -1/-1 too"]
fn vampirism() {
    let mut t = duel(
        (&["Hill Giant", "Gray Ogre", "Craw Wurm"], &["Vampirism"]),
        (&["Grizzly Bears"], &[]),
    );
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Vampirism", &[giant]);
    let all = ["Hill Giant", "Gray Ogre", "Craw Wurm", "Grizzly Bears"];
    assert_eq!(all.map(|n| t.pt(n)), [(5, 5), (1, 1), (5, 3), (2, 2)]);
}

/// Zombies get the one, and other creatures than Zombies the other.
#[test]
#[ignore = "card: Zombies are among the other creatures"]
fn in_oketras_name() {
    let mut t = duel(
        (&["Grizzly Bears", "Walking Corpse"], &["In Oketra's Name"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "In Oketra's Name", &[]);
    assert_eq!((t.pt("Grizzly Bears"), t.pt("Walking Corpse")), ((3, 3), (4, 3)));
}

/// The enchanted creature is still known after the Aura was sacrificed.
#[test]
fn crown_of_vigor() {
    let mut t = duel(
        (&["Grizzly Bears", "Hill Giant", "Runeclaw Bear"], &["Crown of Vigor"]),
        (&["Bear Cub"], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Crown of Vigor", &[bears]);
    t.activate(A, "Crown of Vigor", &[]);
    t.resolve();
    assert!(t.in_graveyard(A, "Crown of Vigor"));
    let all = ["Grizzly Bears", "Runeclaw Bear", "Bear Cub", "Hill Giant"];
    assert_eq!(all.map(|n| t.pt(n)), [(3, 3); 4]);
}

/// Another creature than the target, before or with it.
#[test]
fn chain_assassination() {
    for first in [false, true] {
        let mut t = duel(
            (&["Grizzly Bears"], &["Chain Assassination", "Murder"]),
            (&["Hill Giant"], &[]),
        );
        if first {
            let bears = t.target("Grizzly Bears");
            t.cast_and_resolve(A, "Murder", &[bears]);
        }
        let (hand, giant) = (t.hand_size(A) - 1, t.target("Hill Giant"));
        t.cast_and_resolve(A, "Chain Assassination", &[giant]);
        assert_eq!(t.hand_size(A), hand + usize::from(first));
    }
}

/// A land that was a creature counts as the creature that it was.
#[test]
fn a_creature_that_was_a_land() {
    let mut t = duel((&["Mutavault"], &["Curse of the Swine"]), (&[], &[]));
    t.activate(A, "Mutavault", &[]);
    t.resolve();
    let vault = t.target("Mutavault");
    let curse = t.in_hand(A, "Curse of the Swine");
    t.submit(Choice::Cast(curse));
    t.submit(Choice::Number(1));
    t.submit(Choice::Target(vault));
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert!(t.in_exile("Mutavault"));
    assert_eq!(t.all_on_field("Boar").len(), 1);

    let mut t = duel((&["Mutavault"], &["Noxious Gearhulk"]), (&[], &[]));
    t.activate(A, "Mutavault", &[]);
    t.resolve();
    let vault = t.target("Mutavault");
    t.cast(A, "Noxious Gearhulk", &[]);
    t.resolve();
    t.submit(Choice::Target(vault));
    finish(&mut t, true);
    assert!(t.in_graveyard(A, "Mutavault"));
    assert_eq!(t.life(A), 22);
}

/// One trigger for each creature, so it isn't the sum.
#[test]
fn terrasymbiosis() {
    let mut t = duel(
        (
            &[
                "Terrasymbiosis",
                "Felidar Retreat",
                "Grizzly Bears",
                "Hill Giant",
                "Gray Ogre",
            ],
            &["Forest"],
        ),
        (&[], &[]),
    );
    cast_from_anywhere(&mut t, "Forest");
    t.submit(Choice::Mode(1));
    t.resolve();
    assert_eq!(t.pt("Hill Giant"), (4, 4));
    let hand = t.hand_size(A);
    finish(&mut t, true);
    assert_eq!(t.hand_size(A), hand + 1);
}

/// The enchanted player and the one who watches are attacked by the same
/// player, in either order.
#[test]
fn curse_of_opulence_and_two_that_are_attacked() {
    for order in [[A, B], [B, A]] {
        let mut t = real(&["Curse of Opulence", "Grizzly Bears", "Hill Giant"])
            .players(3)
            .field(A, &lands_and(&[]))
            .hand(A, &["Curse of Opulence"])
            .field(C, &["Grizzly Bears", "Hill Giant"])
            .start();
        t.cast(A, "Curse of Opulence", &[Target::Player(B)]);
        t.resolve_all();
        t.go_to_turn(3, Step::BeginCombat);
        t.go_to_attackers();
        for (name, whom) in ["Grizzly Bears", "Hill Giant"].iter().zip(order) {
            let attacker = t.on_field(name);
            t.submit(Choice::Attack {
                attacker,
                defender: Target::Player(whom),
            });
        }
        finish(&mut t, true);
        assert_eq!(
            (mine(&t, A, "Gold"), mine(&t, B, "Gold"), mine(&t, C, "Gold")),
            (1, 0, 1)
        );
    }
}

/// Rule 113.6k: "when you discard this card" works wherever the card went.
#[test]
fn discarded_and_not_in_the_graveyard() {
    let mut t = duel((&["Rest in Peace"], &["Bartered Cow", "Faithless Looting"]), (&[], &[]));
    t.cast(A, "Faithless Looting", &[]);
    t.resolve();
    let cow = t.in_hand(A, "Bartered Cow");
    t.submit(Choice::Object(cow));
    finish(&mut t, true);
    assert!(t.in_exile("Bartered Cow"));
    assert_eq!(t.all_on_field("Food").len(), 1);
}

/// And so does "when you cycle this card" (rule 702.29c).
#[test]
#[ignore = "engine: only discarding works from other zones than the graveyard"]
fn cycled_and_not_in_the_graveyard() {
    for away in [&[][..], &["Rest in Peace"][..]] {
        let mut t = duel((away, &["Shark Typhoon"]), (&[], &[]));
        let shark = t.in_hand(A, "Shark Typhoon");
        let cycle = |c: &&Choice| matches!(c, Choice::Activate { object, .. } if *object == shark);
        let cycle = t.options().iter().find(cycle).unwrap().clone();
        t.submit(cycle);
        t.submit(Choice::Number(3));
        t.submit(Choice::AutoPay);
        finish(&mut t, true);
        assert_eq!(t.in_exile("Shark Typhoon"), !away.is_empty());
        assert_eq!(t.pt("Shark"), (3, 3), "{away:?}");
    }
}

/// The hand and the graveyard at once: each library is shuffled one time.
#[test]
#[ignore = "card: shuffles each library twice"]
fn timetwister() {
    let mut s = setup_and(
        (&["Psychogenic Probe"], &["Timetwister", "Murder"]),
        (&[], &["Shock"]),
        &[],
    );
    for p in [A, B] {
        s.seat(p).graveyard = vec!["Shock".into(); 3];
    }
    let mut t = s.start();
    t.cast(A, "Timetwister", &[]);
    finish(&mut t, true);
    assert_eq!([A, B].map(|p| (t.hand_size(p), t.life(p))), [(7, 18); 2]);
    let left = |p| t.game.player(p).graveyard.len();
    assert_eq!((left(A), left(B)), (1, 0));
}

#[test]
#[ignore = "card: shuffles the library twice"]
fn midnight_clock() {
    let mut s = setup_and(
        (&["Midnight Clock", "Psychogenic Probe"], &["Shock"]),
        (&[], &[]),
        &["Murder"],
    );
    s.seat(A).graveyard = vec!["Murder".into(); 3];
    let mut t = s.start();
    let wind = |t: &mut Table, times: u32| {
        for _ in 0..times {
            t.activate(A, "Midnight Clock", &[]);
            t.resolve();
        }
    };
    wind(&mut t, 5);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(counters(&t, "Midnight Clock", "hour"), 7);
    wind(&mut t, 5);
    finish(&mut t, true);
    assert!(t.in_exile("Midnight Clock"));
    assert_eq!((t.hand_size(A), t.life(A)), (7, 18));
}

/// Who sacrificed only a token has sacrificed.
#[test]
fn plaguecrafter() {
    let mut t = setup(
        (&[], &["Plaguecrafter", "Shock"]),
        (&[], &["Raise the Alarm", "Murder"]),
    )
    .players(3)
    .hand(C, &["Murder", "Murder"])
    .start();
    t.cast_and_resolve(B, "Raise the Alarm", &[]);
    t.cast(A, "Plaguecrafter", &[]);
    finish(&mut t, true);
    assert_eq!(t.all_on_field("Soldier").len(), 1);
    assert!(t.in_graveyard(A, "Plaguecrafter"));
    assert_eq!([A, B, C].map(|p| t.hand_size(p)), [1, 1, 1]);
}

/// It had them when it died, although the last counters came at once.
#[test]
fn chasm_skulker() {
    let mut t = duel((&["Chasm Skulker"], &["Divination", "Black Sun's Zenith"]), (&[], &[]));
    t.cast(A, "Divination", &[]);
    t.resolve_all();
    assert_eq!(t.pt("Chasm Skulker"), (3, 3));
    let zenith = t.in_hand(A, "Black Sun's Zenith");
    t.submit(Choice::Cast(zenith));
    t.submit(Choice::Number(3));
    t.submit(Choice::AutoPay);
    finish(&mut t, true);
    assert_eq!(t.all_on_field("Squid").len(), 2);
}

/// Nothing from a graveyard without one, and all of them under your control.
#[test]
fn breach_the_multiverse() {
    let mut t = setup_and(
        (&["Hill Giant"], &["Breach the Multiverse"]),
        (&[], &[]),
        &["Craw Wurm", "Gray Ogre"],
    )
    .players(3)
    .on_top(A, &["Craw Wurm", "Gray Ogre"])
    .on_top(C, &["Craw Wurm"])
    .start();
    t.cast(A, "Breach the Multiverse", &[]);
    t.resolve();
    assert_eq!(t.asked(), "pick");
    let ogre = dead(&t, A, "Gray Ogre");
    let Target::Object(ogre) = ogre else { panic!() };
    t.submit(Choice::Object(ogre));
    finish(&mut t, true);
    assert_eq!((mine(&t, A, "Gray Ogre"), mine(&t, A, "Craw Wurm")), (1, 1));
    for name in ["Hill Giant", "Gray Ogre", "Craw Wurm"] {
        assert!(t.now(name).subtypes.contains("Phyrexian"), "{name}");
    }
}

/// The card that costs too much goes to the hand, bargained or not.
#[test]
fn beseech_the_mirror() {
    for (name, cast) in [("Craw Wurm", false), ("Gray Ogre", true)] {
        let mut t = setup_and(
            (&["Sol Ring"], &["Beseech the Mirror"]),
            (&[], &[]),
            &["Craw Wurm", "Gray Ogre"],
        )
        .on_top(A, &["Craw Wurm", "Gray Ogre"])
        .start();
        t.cast(A, "Beseech the Mirror", &[]);
        println!("{}", t.asked());
        while !t.has_priority() {
            println!("{} {:?}", t.asked(), t.options());
            match t.asked().as_str() {
                "pay_mana" => t.submit(Choice::AutoPay),
                "may_pay" => t.yes(),
                _ => t.whatever(),
            }
        }
        t.resolve();
        println!("{} {:?}", t.asked(), t.options().len());
        choose(&mut t, name);
        finish(&mut t, true);
        assert!(t.in_graveyard(A, "Sol Ring"));
        assert_eq!((t.lives(name), t.hand_size(A)), (cast, usize::from(!cast)), "{name}");
    }
}

/// Each time with its own colour, also after it has left.
#[test]
fn skrelv_defector_mite() {
    let mut t = duel(
        (&["Skrelv, Defector Mite", "Grizzly Bears"], &["Twiddle"]),
        (&[], &["Shock", "Murder", "Unsummon"]),
    );
    let bears = t.target("Grizzly Bears");
    for color in [Color::R, Color::B] {
        t.activate(A, "Skrelv, Defector Mite", &[bears]);
        t.resolve();
        t.submit(Choice::Color(color));
        finish(&mut t, true);
        if color == Color::R {
            let mite = t.target("Skrelv, Defector Mite");
            t.cast(A, "Twiddle", &[mite]);
            finish(&mut t, true);
        }
    }
    let mite = t.target("Skrelv, Defector Mite");
    t.cast_and_resolve(B, "Unsummon", &[mite]);
    t.give_priority(B);
    // Only the lone Skrelv's owner has other creatures, so there are no targets.
    assert_eq!((t.castable("Shock"), t.castable("Murder")), (true, false));
    let shock = t.in_hand(B, "Shock");
    t.submit(Choice::Cast(shock));
    assert!(!t.options().contains(&Choice::Target(bears)));
}

/// A copy of something that is a creature only for now is no creature, and has
/// no creature types (rules 205.3d, 707.2).
#[test]
fn glasspool_mimic_and_a_land() {
    let mut t = duel((&["Mutavault"], &["Glasspool Mimic"]), (&[], &[]));
    t.activate(A, "Mutavault", &[]);
    t.resolve();
    t.cast(A, "Glasspool Mimic", &[]);
    t.resolve();
    choose(&mut t, "Mutavault");
    finish(&mut t, true);
    let copy = t.all_on_field("Mutavault").into_iter().max().unwrap();
    let now = t.game.characteristics(copy).unwrap();
    assert!(!now.is_creature());
    assert!(!now.subtypes.contains("Rogue"), "{:?}", now.subtypes);
}

/// The number is worked out once.
#[test]
fn destiny_spinner() {
    let mut t = duel(
        (
            &["Destiny Spinner", "Rest in Peace", "Mutavault"],
            &["Leyline of Sanctity"],
        ),
        (&[], &["Murder"]),
    );
    let land = t.target("Mutavault");
    t.activate(A, "Destiny Spinner", &[land]);
    t.resolve();
    assert_eq!(t.pt("Mutavault"), (2, 2));
    t.cast(A, "Leyline of Sanctity", &[]);
    finish(&mut t, true);
    assert_eq!(t.pt("Mutavault"), (2, 2));
    let spinner = t.target("Destiny Spinner");
    t.cast_and_resolve(B, "Murder", &[spinner]);
    assert_eq!(t.pt("Mutavault"), (2, 2));
}
