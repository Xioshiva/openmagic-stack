//! Searching and shuffling libraries, things in common, and things that enter
//! attached.

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Chooses the card with this name.
pub fn choose(t: &mut Table, name: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{name} can't be chosen: {}", t.asked())));
}
pub fn can_choose(t: &Table, name: &str) -> bool {
    let is = |c: &Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    t.options().iter().any(is)
}
fn lands(t: &Table, p: PlayerId) -> usize {
    let mine = |id: &&ObjectId| {
        let c = t.game.characteristics(**id).unwrap();
        c.controller == p && c.types.contains(&CardType::Land)
    };
    t.game.battlefield().iter().filter(mine).count()
}

/// A game with these cards on top of the library of A.
fn with_deck(a: (&[&str], &[&str]), deck: &[&str]) -> Setup {
    let all = [a.0, a.1, deck].concat();
    real(&all)
        .field(A, &lands_and(a.0))
        .hand(A, a.1)
        .field(B, &lands_and(&[]))
        .on_top(A, deck)
}

/// The controller of the exiled creature may search, not the one who exiled it.
#[test]
fn path_to_exile() {
    for yes in [true, false] {
        let mut t = setup((&[], &["Path to Exile"]), (&["Grizzly Bears"], &[]))
            .on_top(B, &["Island"])
            .start();
        let bears = t.target("Grizzly Bears");
        t.cast(A, "Path to Exile", &[bears]);
        t.resolve();
        assert_eq!((t.player_to_act(), t.in_exile("Grizzly Bears")), (B, true));
        t.submit(if yes { Choice::Yes } else { Choice::No });
        assert_eq!(lands(&t, A), 40);
        if yes {
            choose(&mut t, "Island");
        }
        assert_eq!(lands(&t, B), if yes { 41 } else { 40 });
    }
}

#[test]
fn cultivate() {
    let mut t = with_deck((&[], &["Cultivate"]), &["Island", "Swamp", "Grizzly Bears"]).start();
    t.cast(A, "Cultivate", &[]);
    t.resolve();
    assert!(!can_choose(&t, "Grizzly Bears"));
    choose(&mut t, "Island");
    choose(&mut t, "Swamp");
    choose(&mut t, "Swamp");
    assert!(t.holds(A, "Island"));
    assert_eq!(lands(&t, A), 41);
}

/// "Up to four cards with different names", and the opponent chooses two.
#[test]
fn gifts_ungiven() {
    let deck = ["Shock", "Shock", "Memnite", "Murder", "Ornithopter"];
    let mut t = with_deck((&[], &["Gifts Ungiven"]), &deck).start();
    t.cast(A, "Gifts Ungiven", &[Target::Player(B)]);
    t.resolve();
    choose(&mut t, "Shock");
    assert!(!can_choose(&t, "Shock"));
    for name in ["Memnite", "Murder", "Ornithopter"] {
        choose(&mut t, name);
    }
    assert_eq!(t.player_to_act(), B);
    choose(&mut t, "Shock");
    choose(&mut t, "Murder");
    assert!(t.in_graveyard(A, "Shock") && t.in_graveyard(A, "Murder"));
    assert!(t.holds(A, "Memnite") && t.holds(A, "Ornithopter"));
}

/// "Any number of creature cards with total mana value 6 or less."
#[test]
fn protean_hulk() {
    let deck = ["Grizzly Bears", "Colossal Dreadmaw", "Memnite", "Craw Wurm"];
    let mut t = with_deck((&["Protean Hulk"], &["Murder"]), &deck).start();
    t.cast(A, "Murder", &[t.target("Protean Hulk")]);
    t.resolve_all();
    choose(&mut t, "Grizzly Bears");
    assert!(can_choose(&t, "Memnite") && !can_choose(&t, "Craw Wurm"));
    // Nothing else fits after that.
    choose(&mut t, "Memnite");
    assert!(t.lives("Grizzly Bears") && t.lives("Memnite") && !t.lives("Craw Wurm"));
}

/// The opponent sees only the top four cards.
#[test]
fn aven_mindcensor() {
    let deck = [
        "Shock",
        "Murder",
        "Memnite",
        "Ornithopter",
        "Craw Wurm",
        "Aven Mindcensor",
    ];
    for bird in [true, false] {
        let mut table = with_deck((&[], &["Diabolic Tutor"]), &deck);
        if bird {
            table = table.field(B, &["Aven Mindcensor"]);
        }
        let mut t = table.start();
        t.cast(A, "Diabolic Tutor", &[]);
        t.resolve();
        assert!(can_choose(&t, "Ornithopter"));
        assert_eq!(can_choose(&t, "Craw Wurm"), !bird);
    }
}

/// The owner shuffles it away and may get something better or worse.
#[test]
fn chaos_warp() {
    let mut t = real(&["Chaos Warp", "Grizzly Bears"])
        .field(A, &lands_and(&[]))
        .hand(A, &["Chaos Warp"])
        .field(B, &["Grizzly Bears"])
        .start();
    let old = t.on_field("Grizzly Bears");
    t.cast_and_resolve(A, "Chaos Warp", &[Target::Object(old)]);
    assert!(!t.game.battlefield().contains(&old));
}

/// Only what the target player has in the graveyard can be chosen (rules
/// 115.1, 601.2c).
#[test]
fn memorys_journey() {
    let mut t = duel(
        (&[], &["Memory's Journey", "Shock", "Shock"]),
        (&["Grizzly Bears", "Memnite"], &[]),
    );
    t.cast_and_resolve(A, "Shock", &[t.target("Grizzly Bears")]);
    t.cast_and_resolve(A, "Shock", &[t.target("Memnite")]);
    let find = |t: &Table, name: &str| {
        let mut all = t.game.player(B).graveyard.iter();
        all.find(|id| t.game.name(**id) == name).copied()
    };
    let bears = Target::Object(find(&t, "Grizzly Bears").unwrap());
    let id = t.game.player(A).hand[0];
    t.give_priority(A);
    t.submit(Choice::Cast(id));
    t.submit(Choice::Target(Target::Player(B)));
    let cards = t.options().iter().filter(|c| matches!(c, Choice::Target(_))).count();
    assert_eq!(cards, 2, "not the two Shocks of the other player");
    t.submit(Choice::Target(bears));
    t.submit(Choice::Done);
    t.whatever();
    t.resolve_all();
    assert!(find(&t, "Grizzly Bears").is_none() && find(&t, "Memnite").is_some());
}

/// "Destroy target nonland permanent and all other permanents with the same
/// name": also those of other players, and not the target twice.
#[test]
fn maelstrom_pulse() {
    let mut t = duel(
        (&["Memnite"], &["Maelstrom Pulse"]),
        (&["Memnite", "Memnite", "Grizzly Bears"], &[]),
    );
    let one = t.all_on_field("Memnite")[0];
    t.cast_and_resolve(A, "Maelstrom Pulse", &[Target::Object(one)]);
    assert!(!t.lives("Memnite") && t.lives("Grizzly Bears"));
}

/// Each creature counts the others that share a type with it.
#[test]
fn coat_of_arms() {
    let t = duel(
        (&["Coat of Arms", "Llanowar Elves", "Elvish Mystic"], &[]),
        (&["Llanowar Elves", "Grizzly Bears"], &[]),
    );
    assert_eq!(t.pt("Elvish Mystic"), (3, 3));
    assert_eq!(t.pt("Grizzly Bears"), (2, 2));
}

/// "Destroy target creature if it's tapped" is about the target.
#[test]
fn deathbringer_liege() {
    let mut t = duel(
        (&["Deathbringer Liege"], &["Murder", "Raise the Alarm"]),
        (&["Grizzly Bears", "Memnite"], &[]),
    );
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Raise the Alarm", &[bears]);
    t.resolve();
    t.yes();
    assert!(t.object("Grizzly Bears").tapped);
    t.resolve_all();
    let memnite = t.target("Memnite");
    t.cast(A, "Murder", &[memnite, bears]);
    t.resolve();
    t.yes();
    assert!(!t.lives("Grizzly Bears"));
}

/// The creature is back at once, and the Aura at the next end step.
#[test]
fn gift_of_immortality() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Gift of Immortality"]),
        (&[], &["Murder", "Murder"]),
    );
    t.cast_and_resolve(A, "Gift of Immortality", &[t.target("Grizzly Bears")]);
    t.cast(B, "Murder", &[t.target("Grizzly Bears")]);
    t.resolve_all();
    assert!(t.lives("Grizzly Bears") && t.in_graveyard(A, "Gift of Immortality"));
    t.to(Step::End);
    t.resolve_all();
    let host = t.object("Gift of Immortality").attached_to;
    assert_eq!(host, Some(t.on_field("Grizzly Bears")));
}

/// Without a creature the Aura stays in the graveyard (rule 303.4g).
#[test]
fn gift_without_a_creature() {
    let mut t = duel(
        (&["Grizzly Bears"], &["Gift of Immortality"]),
        (&[], &["Murder", "Murder"]),
    );
    t.cast_and_resolve(A, "Gift of Immortality", &[t.target("Grizzly Bears")]);
    for _ in 0..2 {
        t.cast(B, "Murder", &[t.target("Grizzly Bears")]);
        t.resolve_all();
    }
    t.to(Step::End);
    t.resolve_all();
    assert!(t.in_graveyard(A, "Gift of Immortality") && t.in_graveyard(A, "Grizzly Bears"));
}

/// Equipment that enters is attached for free, when it could be cast in
/// response.
#[test]
fn sigardas_aid() {
    let mut t = duel((&["Sigarda's Aid", "Grizzly Bears"], &["Bonesplitter"]), (&[], &[]));
    t.go_to_turn(2, Step::Upkeep);
    t.cast(A, "Bonesplitter", &[]);
    t.resolve();
    let bears = Choice::Target(t.target("Grizzly Bears"));
    if t.options().contains(&bears) {
        t.submit(bears);
    }
    t.resolve();
    t.yes();
    assert_eq!(t.pt("Grizzly Bears"), (4, 2));
}
