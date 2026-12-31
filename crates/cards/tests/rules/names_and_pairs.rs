//! Cards that name a card or pair with another creature, and cards that keep a
//! player from sacrificing or discarding, as their official rulings explain them.

use crate::real::*;
use crate::table::*;
use rules_core::*;

fn word(t: &mut Table, w: &str) {
    t.submit(Choice::Word(w.into()));
}
/// Answers with the object of this name among the options.
fn object(t: &mut Table, name: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{name} is not among {:?}", t.options())));
}
fn library(t: &Table, p: PlayerId) -> Vec<ObjectId> {
    t.game.player(p).library.clone()
}
/// Answers with the first option until the stack is empty.
fn settle(t: &mut Table) {
    t.whatever();
    while !t.game.stack().is_empty() {
        t.resolve();
        t.whatever();
    }
}
fn faces(t: &Table, name: &str) -> Vec<String> {
    t.ways(name).into_iter().map(|w| w.0).collect()
}

/// "If the player has no cards in their library, the effect does nothing. It
/// does not cause any damage."
#[test]
#[ignore = "card: it deals 2 damage when there is no card to reveal"]
fn vexing_arcanix_without_a_library() {
    for (cards, life) in [(0, 20), (3, 18)] {
        let mut t = setup_and((&["Vexing Arcanix"], &[]), (&[], &[]), &["Shock"])
            .library_size(B, cards)
            .start();
        t.activate(A, "Vexing Arcanix", &[Target::Player(B)]);
        t.resolve();
        assert_eq!(t.player_to_act(), B);
        word(&mut t, "Shock");
        assert_eq!(t.life(B), life, "{cards} cards");
    }
}

/// With fewer than six cards in the library, and when it isn't in the graveyard
/// any more, no card is exiled at all.
#[test]
#[ignore = "card: it takes the cards also with fewer than six, or without itself"]
fn triumph_of_saint_katherine() {
    let triumph = "Triumph of Saint Katherine";
    let start = |cards| {
        setup((&[triumph], &[]), (&[], &["Doom Blade", "Tormod's Crypt"]))
            .library_size(A, cards)
            .start()
    };
    for (cards, buried) in [(6, false), (5, true)] {
        let mut t = start(cards);
        let it = t.target(triumph);
        t.cast_and_resolve(B, "Doom Blade", &[it]);
        t.resolve_all();
        assert_eq!(t.in_graveyard(A, triumph), buried, "{cards} cards");
        assert_eq!(library(&t, A).len(), cards + usize::from(!buried));
    }
    // It left the graveyard first.
    let mut t = start(10);
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(B, "Tormod's Crypt", &[]);
    let before: Vec<ObjectId> = library(&t, A);
    let it = t.target(triumph);
    t.cast(B, "Doom Blade", &[it]);
    t.resolve();
    t.activate(B, "Tormod's Crypt", &[Target::Player(A)]);
    t.resolve_all();
    assert_eq!(library(&t, A), before);
}

/// "Whenever an opponent [...] activates an ability of a source with the chosen
/// name": mana abilities too, unlike in the texts that leave them out.
#[test]
fn kai_winn_and_a_mana_ability() {
    let mut t = duel((&[], &["Kai Winn, Faithless Leader"]), (&["Sol Ring"], &[]));
    t.cast(A, "Kai Winn, Faithless Leader", &[]);
    t.resolve();
    word(&mut t, "Sol Ring");
    t.give_priority(B);
    let ring = t.object("Sol Ring").id;
    let taps = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == ring);
    let tap = t.options().iter().find(taps).cloned();
    t.submit(tap.unwrap());
    t.resolve_all();
    assert_eq!(t.life(B), 17);
}

/// Rule 201.4b: the name of one half of a split card.
#[test]
#[ignore = "engine: it offers \"Fire // Ice\" as one name, and then nothing has it"]
fn alhammarret_sees_a_split_card() {
    let mut t = duel((&[], &["Alhammarret, High Arbiter"]), (&[], &["Fire // Ice", "Shock"]));
    t.cast(A, "Alhammarret, High Arbiter", &[]);
    t.resolve();
    word(&mut t, "Ice");
    t.give_priority(B);
    assert_eq!(faces(&t, "Fire // Ice"), ["Fire"]);
}

/// "Discards all the cards in their hand, then draws that many cards minus one."
/// Tamiyo's owner discards nothing.
#[test]
fn dark_deal_and_tamiyo() {
    let mut t = duel(
        (&[], &["Dark Deal", "Shock", "Shock", "Shock"]),
        (&["Tamiyo, Collector of Tales"], &["Shock", "Shock"]),
    );
    t.cast_and_resolve(A, "Dark Deal", &[]);
    assert_eq!((t.hand_size(A), t.hand_size(B)), (2, 2));
}

/// The cards in the graveyard must be found, "because that's a zone everyone can see".
#[test]
#[ignore = "card: cards in the graveyard may stay there"]
fn thought_hemorrhage() {
    let mut s = setup(
        (&[], &["Thought Hemorrhage"]),
        (&[], &["Shock", "Shock", "Grizzly Bears"]),
    )
    .on_top(B, &["Shock"]);
    s.seat(B).graveyard = vec!["Shock".into()];
    let mut t = s.start();
    t.cast(A, "Thought Hemorrhage", &[Target::Player(B)]);
    t.resolve();
    word(&mut t, "Shock");
    assert_eq!(t.life(B), 14);
    while t.asked() == "pick" {
        t.submit(Choice::Done);
    }
    assert!(!t.in_graveyard(B, "Shock"));
    assert!(t.hand_size(B) >= 1);
}

/// "If they are both dealt damage at the same time, the ability triggers twice."
/// Damage from two sources at the same time is one event for each creature.
#[test]
fn donna_noble() {
    let mut t = duel((&["Hill Giant"], &["Donna Noble", "Pyroclasm"]), (&[], &[]));
    t.cast_and_resolve(A, "Donna Noble", &[]);
    object(&mut t, "Hill Giant");
    t.cast(A, "Pyroclasm", &[]);
    t.resolve();
    settle(&mut t);
    assert_eq!((t.life(B), t.lives("Donna Noble")), (16, true));

    let mut t = duel(
        (&["Hill Giant"], &["Donna Noble"]),
        (&["Grizzly Bears", "Trained Armodon"], &[]),
    );
    t.cast_and_resolve(A, "Donna Noble", &[]);
    object(&mut t, "Hill Giant");
    t.attack(&["Hill Giant"]);
    t.block(&[("Grizzly Bears", "Hill Giant"), ("Trained Armodon", "Hill Giant")]);
    t.to(Step::EndCombat);
    assert_eq!((t.life(B), t.lives("Hill Giant")), (15, false));
}

/// "You may return it to the battlefield under its owner's control at the
/// beginning of your next upkeep", for both when they die together.
#[test]
fn breathkeeper_seraph() {
    let mut t = duel(
        (&["Hill Giant"], &["Breathkeeper Seraph", "Damnation"]),
        (&["Grizzly Bears"], &[]),
    );
    t.cast_and_resolve(A, "Breathkeeper Seraph", &[]);
    object(&mut t, "Hill Giant");
    t.cast_and_resolve(A, "Damnation", &[]);
    for _ in 0..20 {
        match t.asked().as_str() {
            "may" => t.submit(Choice::Yes),
            _ if t.game.stack().is_empty() => break,
            _ => t.whatever(),
        }
    }
    assert!(t.in_graveyard(A, "Hill Giant") && t.in_graveyard(A, "Breathkeeper Seraph"));
    t.go_to_turn(2, Step::Draw);
    assert!(!t.lives("Hill Giant"));
    t.go_to_turn(3, Step::Upkeep);
    t.resolve_all();
    assert!(t.lives("Hill Giant") && t.lives("Breathkeeper Seraph") && !t.lives("Grizzly Bears"));
}

/// The number of cards with that name must be exactly the chosen one.
#[test]
fn mindblaze() {
    for (number, life) in [(2, 12), (1, 20), (3, 20)] {
        let mut t = setup_and((&[], &["Mindblaze"]), (&[], &[]), &["Shock"])
            .library_size(B, 5)
            .on_top(B, &["Shock", "Shock"])
            .start();
        t.cast(A, "Mindblaze", &[Target::Player(B)]);
        t.resolve();
        word(&mut t, "Shock");
        // "A number greater than 0": also one that can't be right.
        t.submit(Choice::Number(number));
        assert_eq!((t.life(B), library(&t, B).len()), (life, 7));
    }
}

/// The equipped creature visits the others, can't be sacrificed there and
/// attacks anybody but its controller at home.
#[test]
fn assault_suit() {
    let mut t = duel(
        (&["Assault Suit", "Hill Giant"], &[]),
        (&["Viscera Seer"], &["Diabolic Edict"]),
    );
    let giant = t.target("Hill Giant");
    t.activate(A, "Assault Suit", &[giant]);
    t.resolve_all();
    t.go_to_turn(2, Step::Upkeep);
    t.until(|t| t.asked() == "may");
    assert_eq!(t.player_to_act(), A);
    t.submit(Choice::Yes);
    assert_eq!(t.now("Hill Giant").controller, B);
    // Only the Seer can be sacrificed for its ability.
    t.give_priority(B);
    let seer = t.object("Viscera Seer").id;
    t.activate(B, "Viscera Seer", &[]);
    if t.asked() == "pick" || t.asked() == "sacrifice" {
        assert_eq!(t.options(), [Choice::Object(seer)]);
        object(&mut t, "Viscera Seer");
    }
    t.resolve_all();
    assert!(t.lives("Hill Giant") && !t.lives("Viscera Seer"));
    t.go_to_turn(2, Step::DeclareAttackers);
    t.until(|t| t.has_priority());
    assert!(!t.object("Hill Giant").tapped);
    t.go_to_turn(3, Step::Upkeep);
    assert_eq!(t.now("Hill Giant").controller, A);
}

/// Tokens of both, with haste and without soulbond; they are gone after combat.
#[test]
fn mirage_phalanx() {
    let mut t = duel((&["Hill Giant"], &["Mirage Phalanx"]), (&[], &[]));
    t.cast_and_resolve(A, "Mirage Phalanx", &[]);
    object(&mut t, "Hill Giant");
    t.to(Step::BeginCombat);
    t.resolve_all();
    let count = |t: &Table| {
        (
            t.all_on_field("Hill Giant").len(),
            t.all_on_field("Mirage Phalanx").len(),
        )
    };
    assert_eq!(count(&t), (2, 2));
    // The token of the Phalanx pairs with nothing.
    assert_eq!(t.asked(), "priority");
    t.to(Step::PostcombatMain);
    assert_eq!(count(&t), (1, 1));
}

/// Two cards with the same name leave, wherever they are, and a face-down one stays.
#[test]
fn legions_end() {
    let mut s = setup(
        (&[], &["Legion's End"]),
        (
            &["Grizzly Bears", "Grizzly Bears", "Hill Giant"],
            &["Grizzly Bears", "Shock"],
        ),
    );
    s.seat(B).graveyard = vec!["Grizzly Bears".into(), "Hill Giant".into()];
    let mut t = s.start();
    let bear = Target::Object(t.all_on_field("Grizzly Bears")[0]);
    t.cast_and_resolve(A, "Legion's End", &[bear]);
    assert!(!t.lives("Grizzly Bears") && t.lives("Hill Giant"));
    assert!(!t.in_graveyard(B, "Grizzly Bears") && t.in_graveyard(B, "Hill Giant"));
    assert_eq!((t.hand_size(B), t.holds(B, "Shock")), (1, true));
}

/// It can only attack while it is paired with a creature that has soulbond.
#[test]
fn flowering_lumberknot() {
    let lumber = "Flowering Lumberknot";
    let mut t = duel((&[lumber], &["Doom Weaver", "Sudden Spoiling"]), (&[], &[]));
    t.cast_and_resolve(A, "Doom Weaver", &[]);
    object(&mut t, lumber);
    assert!(t.object(lumber).paired_with.is_some());
    assert!(!t.now(lumber).restricted(Restriction::CantAttack));
    // "If the creature it is paired with loses soulbond, it will remain paired,
    // but won't be able to attack or block."
    t.go_to_turn(2, Step::PrecombatMain);
    t.cast_and_resolve(A, "Sudden Spoiling", &[Target::Player(A)]);
    assert!(t.object(lumber).paired_with.is_some());
}

/// "Use the creature's power as it last existed on the battlefield."
#[test]
fn doom_weaver() {
    let mut t = duel((&["Hill Giant"], &["Doom Weaver", "Giant Growth"]), (&[], &["Murder"]));
    t.cast_and_resolve(A, "Doom Weaver", &[]);
    object(&mut t, "Hill Giant");
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Giant Growth", &[giant]);
    let hand = t.hand_size(A);
    t.cast_and_resolve(B, "Murder", &[giant]);
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand + 6);
}

/// It goes around the table, and an effect can't make anybody sacrifice it.
#[test]
fn hithlain_rope() {
    let mut t = duel((&["Hithlain Rope"], &["Smokestack"]), (&[], &["Smash to Smithereens"]));
    let hand = t.hand_size(A);
    let draws = t.activations("Hithlain Rope")[1].clone();
    t.submit(draws);
    t.submit(Choice::AutoPay);
    t.resolve_all();
    assert_eq!(t.hand_size(A), hand + 1);
    assert_eq!(t.now("Hithlain Rope").controller, B);
}

/// The disguised ones become new, cloaked ones that keep nothing.
#[test]
fn become_anonymous() {
    let mut t = setup_and(
        (&["Hill Giant"], &["Become Anonymous", "Act of Treason"]),
        (&["Grizzly Bears"], &[]),
        &["Air Elemental", "Shock"],
    )
    .on_top(A, &["Air Elemental", "Shock"])
    .start();
    // Not a creature of somebody else, even under one's control.
    let bear = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Act of Treason", &[bear]);
    let giant = t.target("Hill Giant");
    t.cast(A, "Become Anonymous", &[giant]);
    t.resolve_all();
    let hidden: Vec<ObjectId> = t.all_on_field("a face-down card");
    assert_eq!(hidden.len(), 3);
    assert!(hidden.iter().all(|id| t.game.object(*id).unwrap().tapped));
    assert!(!t.lives("Hill Giant"));
}

/// Whether B, with so many lands, can activate the ability of the card in hand
/// after A's spell with the choice of that card's name.
fn can_use(theirs: &[&str], cast: Option<&str>, card: &str, land: &str, lands: usize) -> bool {
    let mut all = theirs.to_vec();
    all.extend(cast);
    all.push(card);
    let hand: Vec<&str> = cast.into_iter().collect();
    let mut t = real(&all)
        .field(A, &lands_and(theirs))
        .hand(A, &hand)
        .field(B, &vec![land; lands])
        .hand(B, &[card])
        .start();
    if let Some(name) = cast {
        t.cast(A, name, &[]);
        t.resolve();
        while t.asked() != "priority" {
            match t.asked().as_str() {
                "choose" => word(&mut t, card),
                _ => t.submit(t.options()[0].clone()),
            }
        }
    }
    t.give_priority(B);
    !t.activations_of(t.in_hand(B, card)).is_empty()
}

/// "Affects cards regardless of what zone they're in. This includes cards in hands,
/// cards in graveyards, and exiled cards" (Anointed Peacekeeper).
#[test]
#[ignore = "card: only abilities of permanents cost more (Anointed Peacekeeper, Skyseer's Chariot)"]
fn abilities_of_sources_with_that_name() {
    for name in ["Anointed Peacekeeper", "Skyseer's Chariot"] {
        let can = |lands| can_use(&[], Some(name), "Sandbar Merfolk", "Island", lands);
        assert_eq!((can(3), can(4)), (false, true), "{name}");
    }
}

/// Abilities in general, without "of permanents": cycling is one of them.
#[test]
#[ignore = "card: only abilities of permanents cost more (Suppression Field, Tithe Taker)"]
fn abilities_that_players_activate() {
    for (name, more) in [("Suppression Field", 2), ("Tithe Taker", 1)] {
        let can = |lands| can_use(&[name], None, "Sandbar Merfolk", "Island", lands);
        assert_eq!((can(1 + more), can(2 + more)), (false, true), "{name}");
    }
}

/// "A cycling cost of {2} would become {1}, and one of {1}{R} would become {R}."
#[test]
#[ignore = "card: only abilities of permanents cost less"]
fn zirda_and_cycling() {
    for (lands, possible) in [(0, false), (1, true)] {
        let t = real(&["Zirda, the Dawnwaker", "Sandbar Merfolk"])
            .field(A, &["Zirda, the Dawnwaker", "Island"][..1 + lands])
            .hand(A, &["Sandbar Merfolk"])
            .start();
        let found = t.activations_of(t.in_hand(A, "Sandbar Merfolk"));
        assert_eq!(!found.is_empty(), possible);
    }
}

/// "Abilities your opponents activate that target a Merfolk you control": also one
/// of a card in a hand.
#[test]
#[ignore = "card: only abilities of permanents cost more"]
fn kopala_and_a_channel_ability() {
    let can = |lands| {
        can_use(
            &["Kopala, Warden of Waves"],
            None,
            "Ghost-Lit Raider",
            "Mountain",
            lands,
        )
    };
    assert_eq!((can(5), can(6)), (false, true));
}
