//! Cards whose text says "it" about something other than themselves, found by
//! comparing real cards with their definitions.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Can the only possible blocker block this creature now?
fn can_be_blocked(t: &Table, name: &str) -> bool {
    let id = t.on_field(name);
    let is = |c: &Choice| matches!(c, Choice::Block { attacker, .. } if *attacker == id);
    t.options().iter().any(is)
}
fn put_on(t: &mut Table, what: &str, creature: &str) {
    let to = t.target(creature);
    t.activate(A, what, &[to]);
    t.whatever();
    t.resolve_all();
}

/// "Put a +1/+1 counter on equipped creature if it's green": the creature.
#[test]
#[ignore = "card: asks for the colour of the Ring"]
fn ring_of_kalonia() {
    let mut t = duel((&["Ring of Kalonia", "Grizzly Bears", "Hill Giant"], &[]), (&[], &[]));
    t.to(Step::PrecombatMain);
    put_on(&mut t, "Ring of Kalonia", "Grizzly Bears");
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(counters(&t, "Grizzly Bears", "+1/+1"), 1);
    put_on(&mut t, "Ring of Kalonia", "Hill Giant");
    t.go_to_turn(5, Step::PrecombatMain);
    assert_eq!(counters(&t, "Hill Giant", "+1/+1"), 0);
}

/// "Each untapped creature you control gets +0/+2 as long as it's not attacking":
/// each for itself, whatever Arcades does.
#[test]
#[ignore = "card: asks whether Arcades is attacking"]
fn arcades_sabboth() {
    let mut t = duel((&["Arcades Sabboth", "Serra Angel", "Grizzly Bears"], &[]), (&[], &[]));
    t.go_to_attackers();
    assert_eq!((t.pt("Serra Angel"), t.pt("Grizzly Bears")), ((4, 6), (2, 4)));
    t.attack(&["Serra Angel"]);
    assert_eq!((t.pt("Serra Angel"), t.pt("Grizzly Bears")), ((4, 4), (2, 4)));
    assert_eq!(t.pt("Arcades Sabboth"), (7, 9));
}

/// "Each land gets +2/+2 as long as it's a creature."
#[test]
#[ignore = "card: asks whether the enchantment is a creature"]
fn earth_surge() {
    let mut t = duel((&["Earth Surge", "Faerie Conclave"], &[]), (&[], &[]));
    t.to(Step::PrecombatMain);
    let last = t.activations("Faerie Conclave").pop().unwrap();
    t.submit(last);
    t.whatever();
    t.resolve_all();
    assert_eq!(t.pt("Faerie Conclave"), (4, 3));
}

/// "Enchanted creature has first strike as long as it's blocking and you control
/// a snow land": the creature blocks, not the Aura.
#[test]
#[ignore = "card: asks whether the Aura is blocking"]
fn snow_devil() {
    let mut t = duel(
        (&["Grizzly Bears", "Snow-Covered Forest"], &["Snow Devil"]),
        (&["Hill Giant"], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Snow Devil", &[bears]);
    assert!(!t.now("Grizzly Bears").has(&Keyword::FirstStrike));
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Hill Giant"]);
    t.go_to_blockers();
    t.block(&[("Grizzly Bears", "Hill Giant")]);
    assert!(t.now("Grizzly Bears").has(&Keyword::FirstStrike));
}

/// "Enchanted creature has shroud as long as it's untapped."
#[test]
#[ignore = "card: asks whether the Aura is untapped"]
fn spectral_cloak() {
    let mut t = duel((&["Grizzly Bears"], &["Spectral Cloak"]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Spectral Cloak", &[bears]);
    assert!(t.now("Grizzly Bears").has(&Keyword::Shroud));
    t.attack(&["Grizzly Bears"]);
    assert!(!t.now("Grizzly Bears").has(&Keyword::Shroud));
}

/// "Equipped creature can't be blocked as long as its power is 3 or less."
#[test]
#[ignore = "card: asks for the power of the Equipment"]
fn thieves_tools() {
    for (creature, blocked) in [("Hill Giant", false), ("Serra Angel", true)] {
        let mut t = duel(
            (&["Thieves' Tools", "Grizzly Bears", creature], &[]),
            (&["Wind Drake"], &[]),
        );
        t.to(Step::PrecombatMain);
        put_on(&mut t, "Thieves' Tools", creature);
        t.attack(&[creature, "Grizzly Bears"]);
        t.go_to_blockers();
        assert_eq!(can_be_blocked(&t, creature), blocked, "{creature}");
    }
}

/// "Enchanted creature deals 1 damage to its owner": the owner of the creature.
#[test]
#[ignore = "card: the owner of the Aura is dealt the damage"]
fn enslave() {
    let mut t = duel((&[], &["Enslave"]), (&["Grizzly Bears"], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Enslave", &[bears]);
    assert_eq!(t.object("Grizzly Bears").owner, B);
    t.go_to_turn(3, Step::Draw);
    assert_eq!((t.life(A), t.life(B)), (20, 19));
}

/// A card that calls itself by a part of its name, which is also a creature type.
#[test]
#[ignore = "card: every Wraith can't be blocked, and this Human can"]
fn wraith_vicious_vigilante() {
    let mut t = duel(
        (&["Wraith, Vicious Vigilante", "Ringwraiths"], &[]),
        (&["Hill Giant"], &[]),
    );
    t.attack(&["Wraith, Vicious Vigilante", "Ringwraiths"]);
    t.go_to_blockers();
    let blocked = |name| can_be_blocked(&t, name);
    assert!(!blocked("Wraith, Vicious Vigilante") && blocked("Ringwraiths"));
}

/// "Destroy all creatures. They can't be regenerated": the ones that enter later
/// can (rules 611.2c, 701.19c).
#[test]
#[ignore = "card: no creature can be regenerated for the rest of the turn"]
fn wrath_of_god() {
    for wrath in ["Wrath of God", "Damnation"] {
        let hand = [wrath, "Drudge Skeletons", "Murder"];
        let mut t = duel((&[], &hand), (&["Drudge Skeletons"], &[]));
        t.activate(B, "Drudge Skeletons", &[]);
        t.resolve_all();
        t.cast_and_resolve(A, wrath, &[]);
        assert!(!t.lives("Drudge Skeletons"));
        t.cast_and_resolve(A, "Drudge Skeletons", &[]);
        t.activate(A, "Drudge Skeletons", &[]);
        t.resolve_all();
        let skeletons = t.target("Drudge Skeletons");
        t.cast_and_resolve(A, "Murder", &[skeletons]);
        assert!(t.lives("Drudge Skeletons"));
    }
}

/// "Goad all creatures your opponents control. Until your next turn, those
/// creatures can't block": not the ones that come later (rule 611.2c).
#[test]
#[ignore = "card: creatures that enter later can't block"]
fn taunt_from_the_rampart() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Taunt from the Rampart"]),
        (&["Hill Giant"], &["Ashcoat Bear"]),
    );
    t.cast_and_resolve(A, "Taunt from the Rampart", &[]);
    t.cast_and_resolve(B, "Ashcoat Bear", &[]);
    t.attack(&["Grizzly Bears"]);
    t.go_to_blockers();
    let (old, new) = (t.on_field("Hill Giant"), t.on_field("Ashcoat Bear"));
    let blocks = |id: ObjectId| {
        let is = |c: &Choice| matches!(c, Choice::Block { blocker, .. } if *blocker == id);
        t.options().iter().any(is)
    };
    assert_eq!((blocks(old), blocks(new)), (false, true));
}

/// "Gain control of all artifacts your opponents control until end of turn. Untap
/// them. They gain haste": no opponent controls them by then.
#[test]
#[ignore = "card: nothing untaps and nothing gains haste"]
fn broadcast_takeover() {
    let mut t = duel((&[], &["Broadcast Takeover"]), (&["Memnite"], &[]));
    t.go_to_turn(2, Step::PrecombatMain);
    t.attack_what(Target::Player(A), &["Memnite"]);
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(t.object("Memnite").tapped);
    t.cast_and_resolve(A, "Broadcast Takeover", &[]);
    assert!(!t.object("Memnite").tapped);
    t.attack(&["Memnite"]);
}

/// "Gain control of all creatures with power 3 or less. Untap those creatures.
/// They gain haste": also when your Glorious Anthem makes them 4/4.
#[test]
#[ignore = "card: asks for the power again after the creatures changed sides"]
fn mob_rule() {
    let mut t = duel((&["Glorious Anthem"], &["Mob Rule"]), (&["Hill Giant"], &[]));
    t.give_priority(A);
    t.to(Step::PrecombatMain);
    let mob = |c: &&Choice| matches!(c, Choice::Cast(id) if t.game.name(*id) == "Mob Rule");
    let cast = t.options().iter().find(mob).unwrap().clone();
    t.submit(cast);
    t.submit(Choice::Mode(1));
    t.whatever();
    t.resolve_all();
    assert_eq!(t.pt("Hill Giant"), (4, 4));
    t.attack(&["Hill Giant"]);
}

/// "3 damage to each creature and each player instead": the creatures are not
/// dealt the other damage as well.
#[test]
#[ignore = "card: the creatures are dealt both amounts"]
fn sulfurous_blast() {
    let mut t = duel((&["Serra Angel"], &["Sulfurous Blast"]), (&["Hill Giant"], &[]));
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Sulfurous Blast", &[]);
    assert_eq!((t.life(A), t.life(B)), (17, 17));
    assert!(t.lives("Serra Angel") && !t.lives("Hill Giant"));

    let mut t = duel(
        (&["Gangrenous Zombies", "Snow-Covered Swamp", "Hill Giant"], &[]),
        (&["Grizzly Bears"], &[]),
    );
    t.to(Step::PrecombatMain);
    t.activate(A, "Gangrenous Zombies", &[]);
    t.resolve_all();
    assert_eq!((t.life(A), t.life(B)), (18, 18));
    assert!(t.lives("Hill Giant") && !t.lives("Grizzly Bears"));
}

/// The same with kicker: "it deals 4 damage to each creature without flying".
#[test]
#[ignore = "card: the creatures are dealt both amounts"]
fn breath_of_darigaaz() {
    for (spell, name) in [
        ("Breath of Darigaaz", "Earth Elemental"),
        ("Canopy Surge", "Shivan Dragon"),
    ] {
        for kicked in [false, true] {
            let mut t = duel((&[name], &[spell]), (&["Hill Giant", "Air Elemental"], &[]));
            t.to(Step::PrecombatMain);
            t.cast(A, spell, &[]);
            t.submit(if kicked { Choice::Yes } else { Choice::No });
            t.whatever();
            t.resolve_all();
            assert_eq!(t.life(B), if kicked { 16 } else { 19 });
            assert!(t.lives(name));
        }
    }
}

/// "You may pay {G/W}. If you do, put a +1/+1 counter on it. If it's a Unicorn, put
/// two on it instead": also for a Unicorn only if you pay.
#[test]
#[ignore = "card: a Unicorn gets them without paying"]
fn emiel_the_blessed() {
    for (name, count) in [("Grizzly Bears", 1), ("Pearled Unicorn", 2)] {
        for pays in [false, true] {
            let mut t = duel((&["Emiel the Blessed"], &[name]), (&[], &[]));
            t.cast_and_resolve(A, name, &[]);
            assert!(matches!(t.options(), [Choice::Yes, Choice::No]), "{}", t.asked());
            t.submit(if pays { Choice::Yes } else { Choice::No });
            t.whatever();
            t.resolve_all();
            assert_eq!(counters(&t, name, "+1/+1"), if pays { count } else { 0 });
        }
    }
}

/// "If that land is a Swamp, those creatures get +2/+0 instead": the land that
/// entered.
#[test]
#[ignore = "card: asks whether the creatures are Swamps"]
fn guul_draz_overseer() {
    for (land, power) in [("Swamp", 4), ("Forest", 3)] {
        let mut t = duel((&["Guul Draz Overseer", "Grizzly Bears"], &[land]), (&[], &[]));
        t.to(Step::PrecombatMain);
        let play = |c: &&Choice| matches!(c, Choice::PlayLand(_));
        let play = t.options().iter().find(play).unwrap().clone();
        t.submit(play);
        t.resolve_all();
        assert_eq!(t.pt("Grizzly Bears"), (power, 2));
    }
}

/// "If you didn't put a card onto the battlefield this way, create a Goblin": also
/// when it was no land, or when you didn't want to.
#[test]
#[ignore = "card: never makes a Goblin, as the card that was looked at counts"]
fn rulik_mons() {
    for (top, puts) in [("Island", false), ("Island", true), ("Murder", false)] {
        let mut t = setup((&["Rulik Mons, Warren Chief"], &[]), (&[], &["Murder"]))
            .on_top(A, &[top])
            .start();
        t.attack(&["Rulik Mons, Warren Chief"]);
        t.resolve();
        t.submit(Choice::Done);
        if top == "Island" {
            t.submit(if puts { Choice::Yes } else { Choice::No });
        }
        t.resolve_all();
        let goblins = t.all_on_field("Goblin").len();
        assert_eq!(goblins, if puts { 0 } else { 1 }, "{top} {puts}");
    }
}

/// "Whenever a Sliver deals combat damage to a creature, destroy that creature":
/// the one that was dealt damage. "Its controller may draw a card": the controller
/// of the Sliver, not the player who was dealt damage.
#[test]
fn that_creature_and_its_controller() {
    let mut t = duel((&["Toxin Sliver", "Muscle Sliver"], &[]), (&["Earth Elemental"], &[]));
    t.attack(&["Muscle Sliver"]);
    t.go_to_blockers();
    t.block(&[("Earth Elemental", "Muscle Sliver")]);
    t.to(Step::EndCombat);
    t.resolve_all();
    assert!(!t.lives("Earth Elemental"));
    for name in ["Synapse Sliver", "Edric, Spymaster of Trest"] {
        let mut t = duel((&[name, "Muscle Sliver"], &[]), (&["Hill Giant"], &[]));
        let before = (t.hand_size(A), t.hand_size(B));
        t.attack(&["Muscle Sliver"]);
        t.until(|t| t.asked() == "may");
        assert_eq!(t.player_to_act(), A);
        t.yes();
        t.resolve_all();
        assert_eq!((t.hand_size(A), t.hand_size(B)), (before.0 + 1, before.1), "{name}");
    }
}
