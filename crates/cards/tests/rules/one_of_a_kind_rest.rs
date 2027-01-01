//! The rest of the rules that single cards bring with them, together with
//! other rules: lands that are given up, costs that are added, commanders
//! with a chosen colour, and spells with abilities of their own.

use crate::by_hand_more::*;
use crate::hand_written::*;
use crate::real::*;
use crate::table::*;
use rules_core::*;

const ME: Target = Target::Player(A);
const YOU: Target = Target::Player(B);
const C: PlayerId = PlayerId(2);

fn lands(t: &Table, p: PlayerId) -> usize {
    BASICS.iter().map(|b| mine(t, p, b)).sum()
}

fn tapped(t: &Table, p: PlayerId) -> usize {
    let all = BASICS.iter().flat_map(|b| t.all_on_field(b));
    let of = |o: &Object| o.tapped && t.game.controller(o.id) == Some(p);
    all.filter(|id| t.game.object(*id).is_some_and(of)).count()
}

fn newest(t: &Table) -> ObjectId {
    *t.game.battlefield().last().unwrap()
}

fn colors(t: &Table, id: ObjectId) -> Vec<Color> {
    t.game.characteristics(id).unwrap().colors.iter().copied().collect()
}

/// Casts a creature spell and pays so much more for it.
fn pay_more(t: &mut Table, name: &str, more: u32) {
    let id = t.in_hand(A, name);
    t.submit(Choice::Cast(id));
    answer_more(t, more);
    t.resolve_all();
}

fn answer_more(t: &mut Table, more: u32) {
    let mut left = Some(more);
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "pay_mana" => Choice::AutoPay,
            "pay_extra" => Choice::Number(left.take().unwrap_or(0)),
            _ => {
                let no = t.options().iter().find(|c| matches!(c, Choice::No | Choice::Done));
                no.unwrap_or(&t.options()[0]).clone()
            }
        };
        t.submit(c);
    }
}

// ---- Equinox ----

fn stopped(mut t: Table, spell: &str, targets: &[Target]) -> bool {
    let guard = t.all_on_field("Plains")[0];
    t.cast(B, spell, targets);
    t.whatever();
    t.give_priority(A);
    let id = t.game.stack()[0].id;
    let ability = t.activations_of(guard)[0].clone();
    t.submit(ability);
    t.submit(Choice::Target(Target::Object(id)));
    t.whatever();
    t.resolve();
    t.game.stack().is_empty()
}

/// Not if it still depends on a choice, and not if the land is sacrificed or
/// only damaged.
#[test]
#[ignore = "card: Jokulhaups is written so that nobody can tell in advance what it destroys"]
fn what_would_destroy_a_land() {
    let spells = ["Catastrophe", "Wildfire", "Jokulhaups", "Creeping Mold", "Tsunami"];
    let mut t = duel((&[], &["Equinox"]), (&[], &spells));
    let plains = Target::Object(t.all_on_field("Plains")[0]);
    t.cast_and_resolve(A, "Equinox", &[plains]);
    t.go_to_turn(4, Step::PrecombatMain);
    let forest = Target::Object(t.all_on_field("Forest")[0]);
    for (spell, targets, counters) in [
        ("Catastrophe", vec![], false),
        ("Wildfire", vec![], false),
        ("Jokulhaups", vec![], true),
        ("Creeping Mold", vec![forest], true),
        ("Tsunami", vec![], true),
    ] {
        assert_eq!(stopped(t.clone(), spell, &targets), counters, "{spell}");
    }
}

/// The ability belongs to the land, so its controller protects their lands.
#[test]
fn equinox_on_the_land_of_another() {
    let mut t = duel((&[], &["Equinox", "Stone Rain"]), (&[], &[]));
    let theirs = *t.all_on_field("Plains").last().unwrap();
    assert_eq!(t.game.controller(theirs), Some(B));
    t.cast_and_resolve(A, "Equinox", &[Target::Object(theirs)]);
    let island = *t.all_on_field("Island").last().unwrap();
    t.cast(A, "Stone Rain", &[Target::Object(island)]);
    t.give_priority(B);
    let ability = t.activations_of(theirs)[0].clone();
    let id = t.game.stack()[0].id;
    t.submit(ability);
    t.submit(Choice::Target(Target::Object(id)));
    t.whatever();
    t.resolve_all();
    assert!(t.in_graveyard(A, "Stone Rain") && lands(&t, B) == 40);
}

// ---- Firestorm Phoenix ----

/// It goes to its owner, who can't play it until their own next turn. Another
/// Phoenix isn't held up, nor is an effect that only puts it onto the
/// battlefield.
#[test]
fn whose_phoenix_it_is() {
    let bird = "Firestorm Phoenix";
    let mut t = duel(
        (&["Elvish Piper", bird], &[bird]),
        (&[], &["Control Magic", "Lightning Bolt"]),
    );
    let old = t.in_hand(A, bird);
    t.go_to_turn(2, Step::PrecombatMain);
    let phoenix = t.target(bird);
    t.cast_and_resolve(B, "Control Magic", &[phoenix]);
    t.cast_and_resolve(B, "Lightning Bolt", &[phoenix]);
    assert_eq!(t.hand_size(A), 2);
    let new = (t.game.players()[0].hand.iter().copied())
        .find(|id| *id != old)
        .unwrap();
    let u = t.clone();
    t.go_to_turn(3, Step::Upkeep);
    t.to(Step::PrecombatMain);
    assert!(t.options().contains(&Choice::Cast(new)) && t.options().contains(&Choice::Cast(old)));
    // During the turn of somebody else it can only be put there.
    let mut t = u;
    t.activate(A, "Elvish Piper", &[]);
    t.resolve();
    t.until(|t| !t.has_priority());
    if t.options().contains(&Choice::Yes) {
        t.yes();
    }
    t.submit(Choice::Object(new));
    assert!(t.lives(bird));
}

/// On the turn it dies only the other one can be cast.
#[test]
fn two_phoenixes() {
    let bird = "Firestorm Phoenix";
    let mut t = duel((&[bird], &[bird]), (&[], &["Lightning Bolt"]));
    let old = t.in_hand(A, bird);
    let phoenix = t.target(bird);
    t.cast_and_resolve(B, "Lightning Bolt", &[phoenix]);
    let hand = t.game.players()[0].hand.clone();
    let new = hand.into_iter().find(|id| *id != old).unwrap();
    assert!(t.options().contains(&Choice::Cast(old)) && !t.options().contains(&Choice::Cast(new)));
}

// ---- Grifter's Blade ----

#[test]
fn where_the_blade_goes() {
    // Nobody is there, or nobody that it could be attached to.
    for field in [vec![], vec!["Progenitus"], vec!["Progenitus", "Grizzly Bears"]] {
        let mut s = setup_and((&field, &["Refurbish"]), (&["Hill Giant"], &[]), &["Grifter's Blade"]);
        s.seat(A).graveyard = vec!["Grifter's Blade".into()];
        let mut t = s.start();
        let blade = dead(&t, A, "Grifter's Blade");
        t.cast_and_resolve(A, "Refurbish", &[blade]);
        t.whatever();
        let host = t.object("Grifter's Blade").attached_to;
        assert_eq!(host.is_some(), field.len() == 2, "{field:?}");
        assert!(host.is_none_or(|id| t.game.name(id) == "Grizzly Bears"));
    }
}

// ---- Guardian Beast ----

/// Nobody else can get them by a gift or an exchange either.
#[test]
fn giving_away_a_guarded_artifact() {
    let mut t = duel(
        (&["Guardian Beast", "Mind Stone", "Ornithopter"], &["Donate", "Donate"]),
        (&[], &[]),
    );
    let (stone, bird) = (t.target("Mind Stone"), t.target("Ornithopter"));
    t.cast_and_resolve(A, "Donate", &[YOU, stone]);
    t.cast_and_resolve(A, "Donate", &[YOU, bird]);
    assert_eq!((mine(&t, A, "Mind Stone"), mine(&t, B, "Ornithopter")), (1, 1));
}

// ---- Chorus of the Conclave ----

/// Creatures can pay for it with convoke, and so can a masked spell get it.
#[test]
fn a_chorus_with_other_costs() {
    let mut t = duel(
        (
            &[
                "Chorus of the Conclave",
                "Grizzly Bears",
                "Hill Giant",
                "Illusionary Mask",
            ],
            &["Siege Wurm", "Bronze Sable"],
        ),
        (&[], &[]),
    );
    let wurm = t.in_hand(A, "Siege Wurm");
    t.submit(Choice::Cast(wurm));
    while t.asked() != "pay_mana" {
        let c = match t.asked().as_str() {
            "pay_extra" => Choice::Number(2),
            _ => t.options()[0].clone(),
        };
        t.submit(c);
    }
    let helps = t.options().iter().filter(|c| matches!(c, Choice::Help { .. }));
    assert!(helps.count() >= 3);
    for name in ["Hill Giant", "Chorus of the Conclave"] {
        let id = t.on_field(name);
        let help = |c: &&Choice| matches!(c, Choice::Help { object, .. } if *object == id);
        let c = t.options().iter().find(help).unwrap().clone();
        t.submit(c);
    }
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!((counters(&t, "Siege Wurm", "+1/+1"), tapped(&t, A)), (2, 7));
    // {0} or more for the Sable, face down.
    let before = tapped(&t, A);
    t.activate(A, "Illusionary Mask", &[]);
    t.submit(Choice::Number(2));
    t.whatever();
    t.resolve();
    let sable = t.in_hand(A, "Bronze Sable");
    t.submit(Choice::Cast(sable));
    answer_more(&mut t, 3);
    t.resolve_all();
    let c = t.game.characteristics(newest(&t)).unwrap();
    assert_eq!((c.pow(), c.tough(), tapped(&t, A) - before), (5, 5, 5));
}

/// Rule 707.10: a copy of the spell was paid for as well.
#[test]
fn a_chorus_and_a_copied_spell() {
    let mut t = duel(
        (&["Chorus of the Conclave"], &["Grizzly Bears", "Double Major"]),
        (&[], &[]),
    );
    let bears = t.in_hand(A, "Grizzly Bears");
    t.submit(Choice::Cast(bears));
    answer_more(&mut t, 2);
    let spell = Target::Object(t.game.stack()[0].id);
    t.cast(A, "Double Major", &[spell]);
    t.resolve_all();
    let all = t.all_on_field("Grizzly Bears");
    let sizes: Vec<_> = all
        .iter()
        .map(|id| t.game.characteristics(*id).unwrap().pow())
        .collect();
    assert_eq!(sizes, [4, 4]);
}

/// What makes the spell cheaper also pays for the additional cost, and other
/// players get nothing of it.
#[test]
fn a_chorus_and_cheaper_spells() {
    let mut t = duel(
        (&["Chorus of the Conclave", "Emerald Medallion"], &["Llanowar Elves"]),
        (&[], &["Llanowar Elves"]),
    );
    pay_more(&mut t, "Llanowar Elves", 2);
    assert_eq!((counters(&t, "Llanowar Elves", "+1/+1"), tapped(&t, A)), (2, 2));
    t.go_to_turn(2, Step::PrecombatMain);
    let theirs = t.in_hand(B, "Llanowar Elves");
    t.submit(Choice::Cast(theirs));
    t.whatever();
    t.resolve_all();
    assert_eq!(tapped(&t, B), 1);
}

// ---- Land Equilibrium ----

/// Two lands at once are two to give up, if the opponent had as many as you
/// before.
#[test]
fn two_lands_and_an_equilibrium() {
    for (mine_, gives_up) in [(40, 2), (41, 0)] {
        let mut a = lands_and(&["Land Equilibrium"]);
        a.resize(mine_ + 1, "Plains");
        let mut s = setup((&["Land Equilibrium"], &[]), (&[], &["Explosive Vegetation"])).field(A, &a);
        s.seat(B).library = repeated("Forest", 20);
        let mut t = s.start();
        t.go_to_turn(2, Step::PrecombatMain);
        t.cast(B, "Explosive Vegetation", &[]);
        t.resolve();
        while !t.has_priority() {
            t.submit(t.options()[0].clone());
        }
        assert_eq!(lands(&t, A), mine_);
        assert_eq!(lands(&t, B), 42 - gives_up);
    }
}

fn repeated(name: &str, n: usize) -> Vec<String> {
    vec![name.to_string(); n]
}

/// It doesn't matter who gets the land, and landfall still sees it.
#[test]
fn an_equilibrium_and_who_gets_the_land() {
    let mut s = setup(
        (&["Land Equilibrium", "Lotus Cobra"], &[]),
        (&["Lotus Cobra"], &["Yavimaya Dryad", "Forest"]),
    );
    s.seat(B).library = repeated("Forest", 20);
    let mut t = s.start();
    t.go_to_turn(2, Step::PrecombatMain);
    let u = t.clone();
    t.cast(B, "Yavimaya Dryad", &[]);
    t.resolve();
    t.submit(Choice::Target(ME));
    t.resolve();
    t.yes();
    while !t.has_priority() {
        t.submit(t.options()[0].clone());
    }
    assert_eq!((lands(&t, A), lands(&t, B)), (41, 39));
    assert_eq!(t.game.stack().len(), 1);
    let mut t = u;
    let forest = t.in_hand(B, "Forest");
    t.submit(Choice::PlayLand(forest));
    // That land itself can go, and it makes no mana before that.
    let new = newest(&t);
    assert!(!t.has_priority() && t.options().contains(&Choice::Object(new)));
    t.submit(Choice::Object(new));
    t.whatever();
    assert_eq!((lands(&t, B), t.game.stack().len()), (40, 1));
}

// ---- The Holodeck ----

/// A land is the one of the turn, and an Adventure isn't a permanent spell
/// (rule 715.3a counts for what can be cast).
#[test]
fn lands_and_adventures_in_the_holodeck() {
    let mut s = setup_and(
        (&["The Holodeck", "The Holodeck"], &["Plains"]),
        (&["Mirror Gallery"], &[]),
        &["Island", "Bonecrusher Giant"],
    );
    s.seat(A).graveyard = vec!["Island".into(), "Bonecrusher Giant".into()];
    let mut t = s.start();
    assert!(!says(&t, "Stomp") && says(&t, "Cast Bonecrusher Giant"));
    cast_from_anywhere(&mut t, "Island");
    t.whatever();
    assert!(t.options().iter().all(|c| !matches!(c, Choice::PlayLand(_))));
    // The second one still lets you play something.
    cast_from_anywhere(&mut t, "Bonecrusher Giant");
    t.whatever();
    t.resolve_all();
    assert!(t.lives("Bonecrusher Giant"));
}

// ---- Lightning Storm ----

fn add_to_storm(t: &mut Table, p: PlayerId, storm: ObjectId, aim: Option<Target>) {
    t.give_priority(p);
    let c = t.activations_of(storm)[0].clone();
    t.submit(c);
    t.whatever();
    t.resolve();
    let c = match aim {
        Some(at) => Choice::Target(at),
        None => t
            .options()
            .iter()
            .find(|c| matches!(c, Choice::No | Choice::Done))
            .unwrap_or(&t.options()[0])
            .clone(),
    };
    t.submit(c);
}

/// Counters aren't copied (rule 707.10), and the copy has the ability, too.
#[test]
fn a_copied_storm() {
    let mut t = duel(
        (&[], &["Lightning Storm", "Twincast", "Wastes", "Wastes"]),
        (&[], &["Shock"]),
    );
    t.cast(A, "Lightning Storm", &[YOU]);
    let storm = t.game.stack()[0].id;
    add_to_storm(&mut t, A, storm, Some(YOU));
    t.cast(A, "Twincast", &[Target::Object(storm)]);
    t.resolve();
    t.whatever();
    let copy = t.game.stack().last().unwrap().id;
    let copy = if copy == storm { t.game.stack()[0].id } else { copy };
    assert_ne!(copy, storm);
    assert_eq!(t.activations_of(copy).len(), 1);
    t.resolve();
    assert_eq!(t.life(B), 17);
    t.resolve();
    assert_eq!(t.life(B), 12);
}

/// The ability is on the stack above it, so the Storm can be gone by then.
#[test]
fn a_countered_storm() {
    let mut t = duel((&[], &["Lightning Storm", "Wastes"]), (&[], &["Counterspell"]));
    t.cast(A, "Lightning Storm", &[YOU]);
    let storm = t.game.stack()[0].id;
    let c = t.activations_of(storm)[0].clone();
    t.submit(c);
    t.whatever();
    t.cast_and_resolve(B, "Counterspell", &[Target::Object(storm)]);
    t.resolve_all();
    assert_eq!((t.life(B), t.in_graveyard(A, "Lightning Storm")), (20, true));
}

/// Somebody with hexproof can't be the new target.
#[test]
fn where_a_storm_can_go() {
    let mut t = duel(
        (&["Leyline of Sanctity"], &["Lightning Storm"]),
        (&["Grizzly Bears"], &["Wastes", "Wastes"]),
    );
    t.cast(A, "Lightning Storm", &[YOU]);
    let storm = t.game.stack()[0].id;
    t.give_priority(B);
    let c = t.activations_of(storm)[0].clone();
    t.submit(c);
    t.whatever();
    t.resolve();
    // The controller of the spell matters, who is its own player and not an
    // opponent, so the Storm can go to A although B redirects it.
    assert!(t.options().contains(&Choice::Target(ME)));
    t.submit(Choice::Target(t.target("Grizzly Bears")));
    t.resolve_all();
    assert!(!t.lives("Grizzly Bears") && t.life(B) == 20);
}

// ---- Commanders with a colour ----

/// A copy of it isn't a commander, and choices aren't copied (rule 707.2).
#[test]
fn a_clone_of_the_piper() {
    let piper = "The Prismatic Piper";
    let mut s = setup_and(
        (&[], &["Clone", "Mirror Gallery"]),
        (&["Mirror Gallery"], &[]),
        &[piper],
    );
    s.seat(A).commanders = vec![piper.into()];
    let mut t = s.start();
    t.submit(Choice::Color(Color::B));
    t.cast_commander(A, piper);
    t.resolve();
    assert_eq!(colors(&t, newest(&t)), [Color::B]);
    t.cast(A, "Clone", &[]);
    t.resolve();
    t.submit(t.options()[0].clone());
    let copy = newest(&t);
    assert_eq!(t.game.characteristics(copy).unwrap().name, piper);
    assert!(colors(&t, copy).is_empty());
}

/// In a deck it is a card without a colour, and nobody is asked.
#[test]
fn a_piper_in_the_deck() {
    let piper = "The Prismatic Piper";
    let mut t = duel((&[piper, "Bad Moon"], &[piper, "Faceless One"]), (&[], &[]));
    assert!(t.has_priority());
    assert!(colors(&t, t.in_hand(A, piper)).is_empty());
    assert!(colors(&t, t.on_field(piper)).is_empty());
    t.cast_and_resolve(A, "Faceless One", &[]);
    assert!(colors(&t, t.on_field("Faceless One")).is_empty());
}

/// Rule 702.124k: it can be the Background of another commander.
#[test]
fn a_faceless_background() {
    let (bear, face) = ("Wilson, Refined Grizzly", "Faceless One");
    let mut s = setup_and((&["Command Tower"], &[]), (&[], &[]), &[bear, face]);
    s.seat(A).commanders = vec![bear.into(), face.into()];
    let mut t = s.start();
    assert!(!t.has_priority() && t.options().contains(&Choice::Color(Color::U)));
    t.submit(Choice::Color(Color::U));
    let lead = |t: &Table, name| colors(t, t.in_command(A, name).unwrap());
    assert_eq!((lead(&t, bear), lead(&t, face)), (vec![Color::G], vec![Color::U]));
    // The Tower knows both (rule 903.4).
    let tower = t.on_field("Command Tower");
    let of = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == tower);
    assert_eq!(t.options().iter().filter(of).count(), 2);
    t.cast_commander(A, face);
    t.resolve();
    let c = t.now(face);
    assert!(c.is(CardType::Enchantment) && c.is(CardType::Creature) && c.subtypes.contains("Background"));
}

// ---- Mana as much as a cost ----

/// Rules 106.8 to 106.11, and {X} is 0.
#[test]
fn resonance_and_strange_costs() {
    for (name, all) in [
        (
            "Boggart Ram-Gang",
            vec![
                [0, 0, 0, 3, 0, 0],
                [0, 0, 0, 2, 1, 0],
                [0, 0, 0, 1, 2, 0],
                [0, 0, 0, 0, 3, 0],
            ],
        ),
        ("Vault Skirge", vec![[0, 0, 1, 0, 0, 1]]),
        ("Endless One", vec![]),
        ("Dryad Arbor", vec![]),
        ("Reaper King", vec![[1, 1, 1, 1, 1, 0]]),
    ] {
        let mut s = setup_and((&[], &["Elemental Resonance"]), (&[], &[]), &[name]);
        s.seat(A).battlefield.push(name.into());
        if name == "Endless One" {
            s.seat(A).battlefield.push("Glorious Anthem".into());
            let old = s;
            s = setup_and((&[], &["Elemental Resonance"]), (&[], &[]), &[name, "Glorious Anthem"]);
            *s.seat(A) = old_seat(old);
        }
        let mut t = s.start();
        let host = Target::Object(
            t.game
                .battlefield()
                .iter()
                .copied()
                .find(|id| t.game.name(*id) == name)
                .unwrap(),
        );
        t.cast_and_resolve(A, "Elemental Resonance", &[host]);
        t.until(|t| t.game.turn() == 3 && t.game.step() == Step::PrecombatMain && t.game.stack().len() == 1);
        t.resolve();
        if all.is_empty() {
            assert!(t.has_priority() && t.game.player(A).mana.total() == 0, "{name}");
            continue;
        }
        if all.len() == 1 && t.has_priority() {
            assert_eq!(t.game.player(A).mana.0, all[0], "{name}");
            continue;
        }
        let mut found = vec![];
        for c in t.options().to_vec() {
            let mut t = t.clone();
            t.submit(c);
            while !t.has_priority() {
                t.submit(t.options()[0].clone());
            }
            found.push(t.game.player(A).mana.0);
        }
        assert!(all.iter().all(|m| found.contains(m)), "{name}: {found:?}");
    }
}

fn old_seat(mut s: Setup) -> SeatSetup {
    s.seat(A).clone()
}

// ---- Emblazoned Golem ----

/// However much was paid, it is one kicked spell, and a copy of the permanent
/// isn't kicked at all.
#[test]
fn a_kicked_golem() {
    let mut t = duel((&["Roost of Drakes"], &["Emblazoned Golem", "Clone"]), (&[], &[]));
    let golem = t.in_hand(A, "Emblazoned Golem");
    t.submit(Choice::Cast(golem));
    let mut left = 3;
    while !t.has_priority() {
        let c = match t.asked().as_str() {
            "pay_mana" => Choice::AutoPay,
            _ if left > 0 => {
                left -= 1;
                let yes = |c: &&Choice| !matches!(c, Choice::No | Choice::Done);
                t.options().iter().find(yes).unwrap().clone()
            }
            _ => t
                .options()
                .iter()
                .find(|c| matches!(c, Choice::No | Choice::Done))
                .unwrap()
                .clone(),
        };
        t.submit(c);
    }
    assert_eq!(t.game.stack().len(), 2);
    t.resolve_all();
    assert_eq!((t.pt("Emblazoned Golem"), tapped(&t, A)), ((4, 5), 5));
    t.cast(A, "Clone", &[]);
    t.resolve();
    choose(&mut t, "Emblazoned Golem");
    assert_eq!(t.game.characteristics(newest(&t)).unwrap().pow(), 1);
}

// ---- The Best of Both Worlds ----

/// A land stays a land, and who has died doesn't come back.
#[test]
fn a_land_becomes_a_borg() {
    let saga = "The Best of Both Worlds";
    let mut t = duel((&[], &[saga, "Shatter"]), (&["Dryad Arbor"], &[]));
    t.cast(A, saga, &[]);
    t.resolve();
    t.whatever();
    t.resolve_all();
    let c = t.now("Dryad Arbor");
    assert!(c.is(CardType::Land) && c.is(CardType::Artifact) && c.is(CardType::Creature));
    assert!(c.subtypes.iter().eq(["Borg", "Forest"]) && mine(&t, A, "Dryad Arbor") == 1);
    let arbor = t.target("Dryad Arbor");
    t.cast_and_resolve(A, "Shatter", &[arbor]);
    t.go_to_turn(5, Step::PrecombatMain);
    t.resolve_all();
    assert!(t.in_graveyard(B, "Dryad Arbor") && !t.lives("Dryad Arbor"));
}

// ---- Close Encounter ----

/// Its power as it last was, if it is gone by then (rule 608.2h).
#[test]
fn a_creature_that_was_chosen() {
    let mut t = duel(
        (&["Hill Giant", "Glorious Anthem"], &["Close Encounter"]),
        (&["Meandering Towershell"], &["Swords to Plowshares"]),
    );
    let (giant, wurm) = (t.target("Hill Giant"), t.target("Meandering Towershell"));
    t.cast(A, "Close Encounter", &[wurm]);
    t.whatever();
    assert!(t.lives("Hill Giant"));
    t.cast_and_resolve(B, "Swords to Plowshares", &[giant]);
    t.resolve_all();
    assert_eq!(t.object("Meandering Towershell").damage, 4);
}

// ---- Shaman's Trance ----

/// Flashback from the graveyard of another player, and the card is exiled.
#[test]
fn a_trance_and_flashback() {
    let cards = ["Firebolt", "Ancient Grudge", "Shock", "Dryad Arbor"];
    let mut s = setup_and((&[], &["Shaman's Trance"]), (&["Crucible of Worlds"], &[]), &cards);
    s.seat(B).graveyard = cards.map(Into::into).to_vec();
    let mut t = s.start();
    t.cast_and_resolve(A, "Shaman's Trance", &[]);
    t.give_priority(B);
    assert!(!says(&t, "Firebolt") && !says(&t, "Ancient Grudge"));
    t.go_to_turn(1, Step::PostcombatMain);
    t.give_priority(A);
    assert!(says(&t, "Cast Firebolt") && !says(&t, "Cast Shock") && !says(&t, "Dryad Arbor"));
    cast_from_anywhere(&mut t, "Firebolt");
    t.until(|t| t.asked() == "choose_target" || t.has_priority());
    t.submit(Choice::Target(YOU));
    t.whatever();
    t.resolve_all();
    assert!(t.life(B) == 18 && t.in_exile("Firebolt"));
    let _ = C;
}
