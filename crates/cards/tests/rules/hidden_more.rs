//! More real cards that are exiled face down and hideaway, with stolen and lost
//! permanents, split cards and several players.

use crate::real::*;
use crate::searching::choose;
use crate::table::*;
use rules_core::*;

/// The name printed on it, also if it is face down.
fn printed(t: &Table, id: ObjectId) -> &str {
    &t.game.db().card(t.game.object(id).unwrap().card).name
}
fn hidden(t: &Table) -> Vec<ObjectId> {
    let down = |id: &ObjectId| t.game.object(*id).unwrap().face_down.is_some();
    t.game.exile().iter().copied().filter(down).collect()
}
fn hidden_one(t: &Table, name: &str) -> ObjectId {
    let all = hidden(t);
    *all.iter().find(|id| printed(t, **id) == name).expect(name)
}
fn sees(t: &Table, p: PlayerId, name: &str) -> bool {
    let id = hidden_one(t, name);
    t.game.view(p).card(id).unwrap().secret.is_some()
}
/// Chooses a card that is face down.
fn choose_hidden(t: &mut Table, name: &str) {
    let c = Choice::Object(hidden_one(t, name));
    assert!(t.options().contains(&c), "{name}");
    t.submit(c);
}
/// The ways in which the player who has priority can cast this face-down card.
fn ways(t: &Table, name: &str) -> usize {
    let id = hidden_one(t, name);
    let view = t.game.view(t.player_to_act());
    view.casting.iter().filter(|w| w.object == id).count()
}
/// Casts a card from exile in the first way there is.
fn cast_hidden(t: &mut Table, name: &str) {
    let id = hidden_one(t, name);
    let is = |c: &&Choice| match c {
        Choice::Cast(x) => *x == id,
        Choice::CastAs { object, .. } => *object == id,
        _ => false,
    };
    let c = t.options().iter().find(is).expect(name).clone();
    t.submit(c);
    t.whatever();
}
fn play_land(t: &mut Table, p: PlayerId, name: &str) {
    t.give_priority(p);
    let land = t.in_hand(p, name);
    t.submit(Choice::PlayLand(land));
}
/// Activates the ability with this number.
fn ability(t: &mut Table, p: PlayerId, name: &str, n: usize) {
    t.give_priority(p);
    let c = t.activations(name)[n].clone();
    t.submit(c);
    t.whatever();
}
fn last_ability(t: &mut Table, p: PlayerId, name: &str) {
    t.give_priority(p);
    let c = t.activations(name).last().unwrap().clone();
    t.submit(c);
    t.whatever();
}
/// Four cards for a land with hideaway 4, this one first.
fn with_top(s: Setup, p: PlayerId, name: &str) -> Setup {
    s.library_size(p, 20).on_top(p, &[name, "Shock", "Shock", "Shock"])
}

/// "If you attacked with three or more creatures this turn": three different creatures
/// (ruling), dead ones too.
#[test]
#[ignore = "card: a creature that attacks twice is counted twice"]
fn windbrisk_heights() {
    let bears = ["Grizzly Bears", "Hill Giant", "Craw Wurm"];
    for (first, second, kills, plays) in [
        (&bears[..], &[][..], false, true),
        (&bears, &[], true, true),
        (&bears[..2], &bears[2..], false, true),
        (&bears[..2], &bears[..1], false, false),
    ] {
        let more = ["Windbrisk Heights", "Serra Angel", "Shock", "Relentless Assault"];
        let s = real(&[&bears[..], &more].concat())
            .field(A, &lands_and(&bears))
            .field(B, &lands_and(&[]))
            .hand(A, &["Windbrisk Heights", "Relentless Assault", "Shock"]);
        let mut t = with_top(s, A, "Serra Angel").start();
        t.to(Step::PrecombatMain);
        play_land(&mut t, A, "Windbrisk Heights");
        t.resolve();
        choose(&mut t, "Serra Angel");
        t.go_to_turn(3, Step::PrecombatMain);
        t.attack(first);
        if kills {
            let bears = t.target("Grizzly Bears");
            t.cast_and_resolve(A, "Shock", &[bears]);
        }
        t.to(Step::PostcombatMain);
        if !second.is_empty() {
            t.cast_and_resolve(A, "Relentless Assault", &[]);
            t.until(|t| t.asked() == "declare_attackers");
            t.attack(second);
            t.to(Step::PostcombatMain);
        }
        last_ability(&mut t, A, "Windbrisk Heights");
        t.resolve();
        t.whatever();
        t.resolve_all();
        assert_eq!(t.lives("Serra Angel"), plays, "{first:?} {second:?} {kills}");
    }
}

/// "If an opponent was dealt 7 or more damage this turn": also one who has left the
/// game by then (ruling).
#[test]
#[ignore = "engine: what happened to a player who left the game is forgotten"]
fn spinerock_knoll() {
    for (life, left) in [(20, false), (8, true)] {
        let names = ["Spinerock Knoll", "Serra Angel", "Shock", "Lava Axe"];
        let s = real(&names)
            .players(3)
            .field(A, &lands_and(&[]))
            .hand(A, &["Spinerock Knoll", "Lava Axe", "Lava Axe"])
            .library_size(B, 20)
            .library_size(C, 20)
            .life(C, life);
        let mut t = with_top(s, A, "Serra Angel").start();
        t.to(Step::PrecombatMain);
        play_land(&mut t, A, "Spinerock Knoll");
        t.resolve();
        choose(&mut t, "Serra Angel");
        t.go_to_turn(4, Step::PrecombatMain);
        for _ in 0..2 {
            t.cast_and_resolve(A, "Lava Axe", &[Target::Player(C)]);
        }
        assert_eq!(t.game.player(C).lost, left);
        last_ability(&mut t, A, "Spinerock Knoll");
        t.resolve();
        t.whatever();
        t.resolve_all();
        assert!(t.lives("Serra Angel"), "{left}");
    }
}

/// One card for each opponent. Nobody looks at them, and one at random goes to the hand
/// (ruling).
#[test]
#[ignore = "engine: the player sees them all and picks one"]
fn wall_of_mourning() {
    let creatures = ["Memnite", "Grizzly Bears", "Hill Giant"];
    let deck = ["Serra Angel", "Shivan Dragon", "Craw Wurm"];
    let mut t = real(&[&creatures[..], &deck, &["Wall of Mourning"]].concat())
        .players(4)
        .field(A, &lands_and(&creatures))
        .hand(A, &["Wall of Mourning"])
        .library_size(A, 20)
        .on_top(A, &deck)
        .start();
    t.to(Step::PrecombatMain);
    t.cast(A, "Wall of Mourning", &[]);
    t.resolve();
    t.resolve();
    let ids = hidden(&t);
    assert_eq!(ids.len(), 3);
    assert!(deck.iter().all(|n| !sees(&t, A, n)));
    t.to(Step::End);
    t.resolve();
    let view = t.game.view(A);
    let shown = |id: &&ObjectId| view.looking_at.iter().any(|c| c.id == **id);
    assert_eq!(ids.iter().filter(shown).count(), 0);
    t.whatever();
    assert_eq!((hidden(&t).len(), t.hand_size(A)), (2, 1));
}

/// The ability goes on without the creature: its controller may still look at the cards
/// and chooses one of them (ruling). A new one has no connection to them.
#[test]
fn bane_alley_broker() {
    let mut t = duel(
        (
            &["Bane Alley Broker"],
            &["Serra Angel", "Grizzly Bears", "Hill Giant", "Unsummon"],
        ),
        (&[], &["Shock"]),
    );
    for (turn, name) in [(1, "Serra Angel"), (3, "Grizzly Bears")] {
        t.go_to_turn(turn, Step::PrecombatMain);
        ability(&mut t, A, "Bane Alley Broker", 0);
        t.until(|t| t.asked() != "priority");
        choose(&mut t, name);
        assert!(sees(&t, A, name) && !sees(&t, B, name));
    }
    t.go_to_turn(5, Step::PrecombatMain);
    ability(&mut t, A, "Bane Alley Broker", 1);
    let it = t.target("Bane Alley Broker");
    t.cast(A, "Unsummon", &[it]);
    t.resolve();
    assert!(t.holds(A, "Bane Alley Broker"));
    t.resolve();
    choose_hidden(&mut t, "Grizzly Bears");
    assert!(t.holds(A, "Grizzly Bears") && sees(&t, A, "Serra Angel"));
    t.cast_and_resolve(A, "Bane Alley Broker", &[]);
    t.go_to_turn(7, Step::PrecombatMain);
    ability(&mut t, A, "Bane Alley Broker", 1);
    t.resolve_all();
    assert_eq!(hidden(&t).len(), 1);
}

/// Lands and spells from among them, one spell each turn. Without the enchantment they
/// can only be looked at (ruling).
#[test]
fn colfenors_plans() {
    let deck = ["Island", "Memnite", "Ornithopter", "Serra Angel"];
    let s = setup(
        (&[], &["Colfenor's Plans", "Serra Angel", "Memnite", "Ornithopter"]),
        (&[], &["Disenchant"]),
    );
    let mut t = s.library_size(A, 20).on_top(A, &deck).start();
    t.to(Step::PrecombatMain);
    t.cast_and_resolve(A, "Colfenor's Plans", &[]);
    assert_eq!(hidden(&t).len(), 7);
    assert!(sees(&t, A, "Memnite") && !sees(&t, B, "Memnite"));
    t.give_priority(A);
    // It was the spell for this turn. A land is no spell.
    assert_eq!(ways(&t, "Memnite"), 0);
    let island = hidden_one(&t, "Island");
    assert!(t.options().contains(&Choice::PlayLand(island)));
    t.submit(Choice::PlayLand(island));
    let hand = t.hand_size(A);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(t.hand_size(A), hand, "no draw step");
    assert_eq!((ways(&t, "Memnite"), ways(&t, "Ornithopter")), (1, 1));
    cast_hidden(&mut t, "Memnite");
    t.resolve_all();
    assert!(t.lives("Memnite"));
    t.give_priority(A);
    assert_eq!(ways(&t, "Ornithopter"), 0);
    t.go_to_turn(5, Step::PrecombatMain);
    let it = t.target("Colfenor's Plans");
    t.cast_and_resolve(B, "Disenchant", &[it]);
    t.give_priority(A);
    assert!(sees(&t, A, "Ornithopter"));
    assert_eq!(ways(&t, "Ornithopter"), 0);
}

/// Activates it with a card in exile and this answer. Then: where is the exiled card, and
/// was the hand discarded?
fn open_the_vault(answer: &str) -> (Table, bool) {
    let s = setup(
        (&["Knowledge Vault"], &["Shock"]),
        (&["Vedalken Orrery"], &["Disenchant", "Confiscate", "Serra Angel"]),
    );
    let mut t = s.library_size(A, 20).on_top(A, &["Serra Angel"]).start();
    t.to(Step::PrecombatMain);
    ability(&mut t, A, "Knowledge Vault", 0);
    t.resolve();
    assert!(!sees(&t, A, "Serra Angel"));
    t.give_priority(A);
    ability(&mut t, A, "Knowledge Vault", 0);
    if !answer.is_empty() {
        let it = t.target("Knowledge Vault");
        t.cast_and_resolve(B, answer, &[it]);
    }
    t.resolve_all();
    let discarded = !t.holds(A, "Shock");
    (t, discarded)
}

/// "Sacrifice this artifact. If you do": not if it is gone (ruling). When it leaves, the
/// cards go to the graveyard.
#[test]
fn knowledge_vault() {
    let (t, discarded) = open_the_vault("");
    assert!(discarded && t.holds(A, "Serra Angel"));
    let (t, discarded) = open_the_vault("Disenchant");
    assert!(!discarded && t.in_graveyard(A, "Serra Angel"));
}

/// Nobody can sacrifice what somebody else controls (rule 701.21a).
#[test]
#[ignore = "card: it asks whether the artifact is there, not whether it was sacrificed"]
fn somebody_elses_knowledge_vault() {
    let (t, discarded) = open_the_vault("Confiscate");
    assert!(!discarded && t.lives("Knowledge Vault"));
    assert_eq!(hidden(&t).len(), 1);
}

/// Activated in the end step, the card comes in the next end step of this player.
#[test]
fn necropotence_in_the_end_step() {
    let s = setup((&["Necropotence"], &[]), (&[], &["Serra Angel"]));
    let mut t = s.library_size(A, 20).on_top(A, &["Serra Angel"]).start();
    t.go_to_turn(1, Step::End);
    t.activate(A, "Necropotence", &[]);
    t.resolve();
    t.go_to_turn(3, Step::PrecombatMain);
    assert!(!t.holds(A, "Serra Angel") && !sees(&t, A, "Serra Angel"));
    t.to(Step::End);
    t.resolve_all();
    assert!(t.holds(A, "Serra Angel"));
}

/// "If it's an instant spell with mana value 2 or less" is about the spell, so half of
/// a split card will do (ruling). Otherwise the card goes to the hand.
#[test]
fn discover_the_impossible() {
    for (found, free) in [
        ("Fire // Ice", true),
        ("Shock", true),
        ("Divination", false),
        ("Memnite", false),
    ] {
        let s = setup(
            (&[], &["Discover the Impossible"]),
            (&[], &["Fire // Ice", "Shock", "Divination", "Memnite"]),
        );
        let mut t = s.library_size(A, 20).on_top(A, &[found]).start();
        t.cast(A, "Discover the Impossible", &[]);
        t.resolve();
        let id = t.options().iter().find_map(|c| match c {
            Choice::Object(id) if printed(&t, *id) == found => Some(*id),
            _ => None,
        });
        t.submit(Choice::Object(id.unwrap()));
        assert_eq!(t.asked() != "priority", free, "{found}");
        if free {
            assert!(t.options().contains(&Choice::Done) || t.options().contains(&Choice::No));
            let no = [Choice::Done, Choice::No].into_iter().find(|c| t.options().contains(c));
            t.submit(no.unwrap());
        }
        t.whatever();
        assert!(hidden(&t).is_empty());
        assert_eq!(t.hand_size(A), 1, "{found}");
    }
}

/// Turned into the enchantment, it is still the permanent that exiled the first card
/// (ruling). One card on each turn, a land or a spell, for nothing.
#[test]
fn jacob_hauken() {
    let s = setup(
        (&["Jacob Hauken, Inspector"], &["Serra Angel", "Hill Giant"]),
        (&[], &["Disenchant", "Craw Wurm"]),
    );
    let mut t = s
        .library_size(A, 20)
        .on_top(A, &["Island", "Craw Wurm", "Hill Giant"])
        .start();
    t.to(Step::PrecombatMain);
    t.give_priority(A);
    let c = t.activations("Jacob Hauken, Inspector")[0].clone();
    t.submit(c);
    t.until(|t| t.asked() != "priority");
    choose(&mut t, "Serra Angel");
    t.yes();
    t.whatever();
    assert!(t.lives("Hauken's Insight") && sees(&t, A, "Serra Angel"));
    t.give_priority(A);
    assert_eq!(ways(&t, "Serra Angel"), 1);
    // The card from the library in the upkeep of the next turn is one more.
    t.go_to_turn(2, Step::PrecombatMain);
    t.give_priority(A);
    assert_eq!(ways(&t, "Serra Angel"), 0);
    t.go_to_turn(3, Step::PrecombatMain);
    assert_eq!(hidden(&t).len(), 2);
    assert_eq!((ways(&t, "Serra Angel"), ways(&t, "Craw Wurm")), (1, 1));
    cast_hidden(&mut t, "Serra Angel");
    t.resolve_all();
    assert!(t.lives("Serra Angel"));
    t.give_priority(A);
    assert_eq!(ways(&t, "Craw Wurm"), 0);
    let it = t.target("Hauken's Insight");
    t.cast_and_resolve(B, "Disenchant", &[it]);
    t.go_to_turn(5, Step::PrecombatMain);
    assert!(sees(&t, A, "Craw Wurm"));
    assert_eq!(ways(&t, "Craw Wurm"), 0);
}

/// The creature comes under the control of whoever controlled the Egg (ruling for Clone
/// Shell). Nobody sees the card before.
#[test]
fn summoners_egg() {
    let mut t = duel(
        (&[], &["Summoner's Egg", "Serra Angel"]),
        (&["Vedalken Orrery"], &["Confiscate", "Murder"]),
    );
    t.cast(A, "Summoner's Egg", &[]);
    t.resolve();
    t.until(|t| t.asked() != "priority");
    choose(&mut t, "Serra Angel");
    t.whatever();
    t.resolve_all();
    assert!(!sees(&t, A, "Serra Angel"));
    let egg = t.target("Summoner's Egg");
    t.cast_and_resolve(B, "Confiscate", &[egg]);
    assert!(!sees(&t, B, "Serra Angel"));
    t.cast_and_resolve(B, "Murder", &[egg]);
    t.resolve_all();
    assert_eq!(t.now("Serra Angel").controller, B);
}

/// A card of the opponent, which only the thief sees. A land can be played.
#[test]
fn praetors_grasp() {
    for found in ["Serra Angel", "Mosswort Bridge"] {
        let s = setup((&[], &["Praetor's Grasp"]), (&[], &["Serra Angel", "Mosswort Bridge"]));
        let mut t = s
            .library_size(B, 20)
            .on_top(B, &["Serra Angel", "Mosswort Bridge"])
            .start();
        t.to(Step::PrecombatMain);
        t.cast(A, "Praetor's Grasp", &[Target::Player(B)]);
        t.resolve();
        choose(&mut t, found);
        t.whatever();
        assert!(sees(&t, A, found) && !sees(&t, B, found));
        assert_eq!(t.game.player(B).library.len(), 21);
        t.go_to_turn(3, Step::PrecombatMain);
        let id = hidden_one(&t, found);
        if found == "Serra Angel" {
            cast_hidden(&mut t, found);
            t.resolve_all();
        } else {
            t.submit(Choice::PlayLand(id));
            t.whatever();
            t.resolve_all();
        }
        assert_eq!(t.now(found).controller, A);
    }
}

/// Without Intet the card can still be looked at, but not played (ruling).
#[test]
fn intet() {
    let mut t = setup((&["Intet, the Dreamer"], &[]), (&[], &["Murder", "Serra Angel"]))
        .library_size(A, 20)
        .on_top(A, &["Serra Angel"])
        .start();
    t.attack(&["Intet, the Dreamer"]);
    t.until(|t| t.asked() != "priority" && t.asked() != "declare_blockers");
    t.yes();
    t.whatever();
    t.to(Step::PostcombatMain);
    assert!(sees(&t, A, "Serra Angel"));
    t.give_priority(A);
    assert_eq!(ways(&t, "Serra Angel"), 1);
    let intet = t.target("Intet, the Dreamer");
    t.cast_and_resolve(B, "Murder", &[intet]);
    t.give_priority(A);
    assert!(sees(&t, A, "Serra Angel"));
    assert_eq!(ways(&t, "Serra Angel"), 0);
}

/// "When this enchantment is put into a graveyard from the battlefield": not when it is
/// returned to the hand, and not if it was destroyed before the first ability resolved.
#[test]
fn induced_amnesia() {
    for (answer, early, back) in [
        ("Disenchant", false, true),
        ("Boomerang", false, false),
        ("Disenchant", true, false),
    ] {
        let mut t = setup(
            (&[], &["Induced Amnesia", "Disenchant", "Boomerang"]),
            (&[], &["Serra Angel", "Hill Giant"]),
        )
        .library_size(B, 20)
        .start();
        t.cast(A, "Induced Amnesia", &[]);
        t.resolve();
        t.submit(Choice::Target(Target::Player(B)));
        let it = t.target("Induced Amnesia");
        if early {
            t.cast_and_resolve(A, answer, &[it]);
        }
        t.resolve_all();
        assert_eq!((hidden(&t).len(), t.hand_size(B)), (2, 2));
        assert!(!sees(&t, B, "Serra Angel") && !sees(&t, A, "Serra Angel"));
        if !early {
            t.cast_and_resolve(A, answer, &[it]);
            t.resolve_all();
        }
        assert_eq!(t.holds(B, "Serra Angel"), back, "{answer} {early}");
        assert_eq!(hidden(&t).is_empty(), back);
    }
}

/// Both of them look at face-down creatures, not at spells (ruling), and what a player
/// controls is their own secret all the same.
#[test]
fn keeper_of_the_lens() {
    for name in ["Keeper of the Lens", "Found Footage"] {
        let mut t = duel((&[], &["Exalted Angel"]), (&[name], &["Shock"]));
        t.to(Step::PrecombatMain);
        t.cast_by(A, "Exalted Angel", "morph");
        t.whatever();
        let spell = t.game.stack()[0].source;
        let id = t.game.stack()[0].id;
        for x in [spell, id] {
            let view = t.game.view(B);
            assert!(view.card(x).is_none_or(|c| c.secret.is_none()));
        }
        assert!(!serde_json::to_string(&t.game.view(B).stack)
            .unwrap()
            .contains("Exalted"));
        t.resolve_all();
        let angel = *t
            .game
            .battlefield()
            .iter()
            .find(|id| printed(&t, **id) == "Exalted Angel")
            .unwrap();
        for p in [A, B] {
            assert!(t.game.view(p).card(angel).unwrap().secret.is_some(), "{name}");
        }
    }
}
