//! The cards that are played least of all, which need rules of their own.

use crate::by_hand_more::*;
use crate::hand_written::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

fn tap_for_mana(t: &mut Table, land: ObjectId) {
    let taps = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == land);
    let c = t.options().iter().find(taps).unwrap().clone();
    t.submit(c);
}

/// As much life as there is white among opponents, and no more.
#[test]
fn nameless_race() {
    let mut t = duel((&[], &["Nameless Race"]), (&["Savannah Lions", "Pearled Unicorn"], &[]));
    t.cast(A, "Nameless Race", &[]);
    t.until(|t| !t.has_priority());
    assert_eq!(t.options().len(), 3);
    t.submit(Choice::Number(2));
    t.resolve_all();
    assert_eq!((t.life(A), t.pt("Nameless Race")), (18, (2, 2)));
}

/// Without the mana it has to attack, or is destroyed.
#[test]
fn arcums_whistle() {
    for pays in [true, false] {
        let mut t = duel((&["Arcum's Whistle"], &[]), (&["Hill Giant"], &[]));
        t.go_to_turn(2, Step::PrecombatMain);
        t.give_priority(A);
        let giant = t.target("Hill Giant");
        t.activate(A, "Arcum's Whistle", &[giant]);
        t.until(|t| !t.has_priority());
        if pays {
            t.yes();
        } else {
            t.no();
        }
        finish(&mut t, true);
        t.until(|t| t.asked() == "declare_attackers" || t.game.step() == Step::End);
        assert_eq!(t.options().contains(&Choice::Done), pays);
        assert!(t.lives("Hill Giant"));
    }
}

/// It enters attacking while something else of yours attacks.
#[test]
fn kira_nerys() {
    let name = "Kira Nerys, Firebrand";
    let mut t = duel(
        (&[name, "Grizzly Bears"], &["Ambush Viper", "Briarpack Alpha"]),
        (&[], &[]),
    );
    t.cast_and_resolve(A, "Ambush Viper", &[]);
    assert!(!t.object("Ambush Viper").tapped);
    t.attack(&["Grizzly Bears"]);
    t.give_priority(A);
    t.cast(A, "Briarpack Alpha", &[]);
    finish(&mut t, false);
    assert!(t.object("Briarpack Alpha").tapped);
    t.to(Step::PostcombatMain);
    assert!(t.life(B) <= 20 - 2 - 4, "{}", t.life(B));
}

#[test]
fn tyrannical_pitlord() {
    let name = "Tyrannical Pitlord";
    let mut t = duel((&["Grizzly Bears", "Hill Giant"], &[name, "Murder"]), (&[], &[]));
    t.cast(A, name, &[]);
    t.until(|t| !t.has_priority());
    pick(&mut t, "Hill Giant");
    t.resolve_all();
    assert_eq!((t.pt("Hill Giant"), t.pt("Grizzly Bears")), ((6, 6), (2, 2)));
    let it = t.target(name);
    t.cast_and_resolve(A, "Murder", &[it]);
    t.resolve_all();
    assert!(!t.lives("Hill Giant") && t.lives("Grizzly Bears"));
}

/// Two piles, and each attacker can only be blocked from one of them, or by
/// what flies.
#[test]
fn raging_river() {
    let mut t = duel(
        (&["Raging River", "Hill Giant"], &[]),
        (&["Grizzly Bears", "Runeclaw Bear", "Storm Crow"], &[]),
    );
    t.attack(&["Hill Giant"]);
    t.until(|t| !t.has_priority());
    assert!(!says(&t, "Storm Crow"));
    pick(&mut t, "Grizzly Bears");
    t.submit(Choice::Done);
    pick(&mut t, "left");
    for (name, can) in [("Grizzly Bears", true), ("Runeclaw Bear", false), ("Storm Crow", true)] {
        assert_eq!(!blockable(&mut t, name).is_empty(), can, "{name}");
    }
}

#[test]
fn bludgeon_brawl() {
    let mut t = duel(
        (&["Bludgeon Brawl", "Icy Manipulator", "Grizzly Bears", "Memnite"], &[]),
        (&[], &[]),
    );
    let bears = t.target("Grizzly Bears");
    assert!(t.activations("Memnite").is_empty());
    let id = t.on_field("Icy Manipulator");
    let equip = |t: &Table, c: &&Choice| t.game.describe(c).contains("mana value");
    let c = t.activations_of(id).iter().find(|c| equip(&t, c)).unwrap().clone();
    t.submit(c);
    t.submit(Choice::Target(bears));
    finish(&mut t, true);
    assert_eq!(t.pt("Grizzly Bears"), (6, 2));
}

/// Everybody makes two piles; an opponent of theirs says which one goes.
#[test]
fn bend_or_break() {
    let mut t = setup((&[], &["Bend or Break"]), (&["Forest", "Island"], &[])).start();
    let (forests, islands) = (t.all_on_field("Forest").len(), t.all_on_field("Island").len());
    t.cast(A, "Bend or Break", &[]);
    t.until(|t| !t.has_priority());
    // Nothing in the first pile of A, and one land in that of B.
    while t.asked_player() == A {
        t.submit(Choice::Done);
    }
    pick(&mut t, "Forest");
    t.submit(Choice::Done);
    answer(&mut t, &[]);
    let left = t.all_on_field("Forest").len() + t.all_on_field("Island").len();
    assert!(left < forests + islands);
    let all = t.game.battlefield().to_vec();
    let land = |id: &ObjectId| t.game.characteristics(*id).unwrap().types.contains(&CardType::Land);
    assert!(all
        .iter()
        .filter(|id| land(id))
        .all(|id| t.game.object(*id).unwrap().tapped));
}

/// A card with a lower mana value, and then the Aura comes back to it.
#[test]
fn next_of_kin() {
    let mut t = duel(
        (
            &["Hill Giant"],
            &["Next of Kin", "Murder", "Grizzly Bears", "Craw Wurm"],
        ),
        (&[], &[]),
    );
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Next of Kin", &[giant]);
    t.cast(A, "Murder", &[giant]);
    answer(&mut t, &["Yes", "Grizzly Bears"]);
    assert!(t.lives("Grizzly Bears") && !t.lives("Craw Wurm"));
    t.to(Step::End);
    t.resolve_all();
    let bears = t.on_field("Grizzly Bears");
    assert_eq!(t.object("Next of Kin").attached_to, Some(bears));
}

/// The card is exiled, and its mana cost is what there is to pay.
#[test]
fn back_from_the_brink() {
    let mut s = setup_and((&["Back from the Brink"], &[]), (&[], &[]), &["Hill Giant"]);
    s.seat(A).graveyard = vec!["Hill Giant".into()];
    let mut t = s.start();
    let free = |t: &Table| {
        let lands = BASICS.iter().flat_map(|b| t.all_on_field(b));
        let up = |l: &ObjectId| t.game.controller(*l) == Some(A) && !t.game.object(*l).unwrap().tapped;
        lands.filter(up).count()
    };
    let before = free(&t);
    t.activate(A, "Back from the Brink", &[]);
    finish(&mut t, true);
    assert_eq!(free(&t), before - 4);
    assert!(t.in_exile("Hill Giant") && t.object("Hill Giant").token);
}

/// A mountain of the opponent is untapped for red mana.
#[test]
fn benthic_explorers() {
    let mut s = setup((&["Benthic Explorers"], &[]), (&["Mountain"], &[]));
    s.seat(A).battlefield.retain(|c| c == "Benthic Explorers");
    let mut t = s.start();
    assert!(t.activations("Benthic Explorers").is_empty());
    t.give_priority(B);
    let mountain = t.all_on_field("Mountain");
    let m = *mountain.iter().find(|m| t.game.controller(**m) == Some(B)).unwrap();
    tap_for_mana(&mut t, m);
    t.give_priority(A);
    t.activate(A, "Benthic Explorers", &[]);
    answer(&mut t, &["Mountain"]);
    assert_eq!(t.game.player(A).mana.0[ManaType::R as usize], 1);
    assert!(!t.game.object(m).unwrap().tapped);
}

/// Less toughness for each snow land, but never all of it.
#[test]
fn snowblind() {
    let snow = ["Snow-Covered Forest"; 3];
    let mut field = vec!["Hill Giant", "Craw Wurm"];
    field.extend(snow);
    let mut t = duel((&[], &["Snowblind"]), (&field, &[]));
    let it = t.target("Hill Giant");
    t.cast_and_resolve(A, "Snowblind", &[it]);
    assert_eq!(t.pt("Hill Giant"), (0, 1));
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Hill Giant"]);
    assert_eq!(t.pt("Hill Giant"), (3, 3));
}

#[test]
fn pardic_firecat() {
    let mut s = setup_and((&[], &["Flame Burst"]), (&[], &[]), &["Pardic Firecat"]);
    s.seat(A).graveyard = vec!["Pardic Firecat".into(), "Flame Burst".into()];
    let mut t = s.start();
    t.cast_and_resolve(A, "Flame Burst", &[Target::Player(B)]);
    assert_eq!(t.life(B), 20 - 2 - 2);
}

/// The land is a Swamp until the Tomb has cleaned it up, long after it is gone.
#[test]
fn cyclopean_tomb() {
    let mut s = setup((&["Cyclopean Tomb"], &["Shatter"]), (&["Plains"], &[]));
    s.seat(B).battlefield = vec!["Plains".into()];
    let mut t = s.start();
    let plains = *t.all_on_field("Plains").last().unwrap();
    let swamp = |t: &Table| t.game.characteristics(plains).unwrap().subtypes.contains("Swamp");
    assert!(t.activations("Cyclopean Tomb").is_empty());
    t.go_to_turn(3, Step::Upkeep);
    t.activate(A, "Cyclopean Tomb", &[Target::Object(plains)]);
    t.resolve_all();
    assert!(swamp(&t));
    let tomb = t.target("Cyclopean Tomb");
    t.cast_and_resolve(A, "Shatter", &[tomb]);
    t.resolve_all();
    assert!(swamp(&t));
    t.go_to_turn(5, Step::Draw);
    assert!(!swamp(&t));
}

/// The Aura that sits on nothing hurts whoever had the creature.
#[test]
fn takklemaggot() {
    let mut t = duel(
        (&[], &["Takklemaggot", "Murder", "Murder"]),
        (&["Hill Giant", "Grizzly Bears"], &[]),
    );
    let (giant, bears) = (t.target("Hill Giant"), t.target("Grizzly Bears"));
    t.cast_and_resolve(A, "Takklemaggot", &[giant]);
    t.cast(A, "Murder", &[giant]);
    answer(&mut t, &["Grizzly Bears"]);
    assert_eq!(t.object("Takklemaggot").attached_to, bears.object());
    t.cast(A, "Murder", &[bears]);
    answer(&mut t, &[]);
    assert!(t.lives("Takklemaggot") && mine(&t, A, "Takklemaggot") == 1);
    t.go_to_turn(2, Step::Draw);
    assert_eq!((t.life(A), t.life(B)), (20, 19));
    t.go_to_turn(3, Step::Draw);
    assert_eq!((t.life(A), t.life(B)), (20, 19));
}

/// It comes back tapped, with its counters and its Auras.
#[test]
fn tawnoss_coffin() {
    let mut t = duel(
        (&["Tawnos's Coffin"], &["Battlegrowth", "Holy Strength", "Shatter"]),
        (&["Hill Giant"], &[]),
    );
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Battlegrowth", &[giant]);
    t.cast_and_resolve(A, "Holy Strength", &[giant]);
    t.activate(A, "Tawnos's Coffin", &[giant]);
    t.resolve_all();
    assert!(t.in_exile("Hill Giant") && t.in_exile("Holy Strength"));
    let coffin = t.target("Tawnos's Coffin");
    t.cast_and_resolve(A, "Shatter", &[coffin]);
    t.resolve_all();
    assert_eq!(t.pt("Hill Giant"), (5, 6));
    assert!(t.object("Hill Giant").tapped && !t.holds(B, "Hill Giant"));
    assert_eq!(t.object("Holy Strength").attached_to, t.target("Hill Giant").object());
}

#[test]
fn quarum_trench_gnomes() {
    let mut t = duel((&["Quarum Trench Gnomes"], &[]), (&["Plains"], &[]));
    let all = t.all_on_field("Plains");
    let plains = *all.iter().find(|p| t.game.controller(**p) == Some(B)).unwrap();
    t.activate(A, "Quarum Trench Gnomes", &[Target::Object(plains)]);
    t.resolve_all();
    t.give_priority(B);
    tap_for_mana(&mut t, plains);
    assert_eq!(t.game.player(B).mana.0, [0, 0, 0, 0, 0, 1]);
}

/// One more artifact for each additional cost, with life for the green ones.
#[test]
fn primitive_justice() {
    let mut t = duel(
        (&[], &["Primitive Justice"]),
        (&["Memnite", "Ornithopter", "Short Sword", "Bonesplitter"], &[]),
    );
    let id = t.in_hand(A, "Primitive Justice");
    t.submit(Choice::Cast(id));
    let mut times = [1, 2].into_iter();
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "choose_target" | "pay_mana" => t.options()[0].clone(),
            _ => match times.next() {
                Some(n) => t
                    .options()
                    .iter()
                    .find(|c| **c == Choice::Number(n))
                    .unwrap_or(&t.options()[0])
                    .clone(),
                None => t.options()[0].clone(),
            },
        };
        t.submit(c);
    }
    t.resolve_all();
    assert_eq!(t.life(A), 22);
    let names = ["Memnite", "Ornithopter", "Short Sword", "Bonesplitter"];
    assert!(names.iter().all(|n| !t.lives(n)));
}

/// What a Wall has blocked dies, and something else comes back for it.
#[test]
fn glyph_of_reincarnation() {
    let mut s = setup_and(
        (&["Craw Wurm"], &[]),
        (&["Wall of Stone"], &["Glyph of Reincarnation"]),
        &["Grizzly Bears"],
    );
    s.seat(A).graveyard = vec!["Grizzly Bears".into()];
    let mut t = s.start();
    t.attack(&["Craw Wurm"]);
    t.go_to_blockers();
    t.block(&[("Wall of Stone", "Craw Wurm")]);
    assert!(!t.castable("Glyph of Reincarnation"));
    t.to(Step::PostcombatMain);
    t.give_priority(B);
    let wall = t.target("Wall of Stone");
    t.cast(B, "Glyph of Reincarnation", &[wall]);
    answer(&mut t, &["Grizzly Bears"]);
    assert!(!t.lives("Craw Wurm"));
    assert_eq!(mine(&t, A, "Grizzly Bears"), 1);
}
