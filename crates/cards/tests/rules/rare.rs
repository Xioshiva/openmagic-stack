//! Real cards with splice, fuse, waterbend and other rare words, and what
//! happens "if you do".

use crate::real::*;
use crate::table::*;
use rules_core::*;

/// Answers with the option that names this card.
fn pick(t: &mut Table, name: &str) {
    let object = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let choice = t.options().iter().find(object).cloned();
    t.submit(choice.unwrap_or_else(|| panic!("{name} is not among {:?}", t.options())));
}

fn pay(t: &mut Table) {
    while t.asked() == "pay_mana" {
        t.submit(Choice::AutoPay);
    }
}

#[test]
fn glacial_ray_on_lava_spike() {
    let mut t = duel((&[], &["Lava Spike", "Glacial Ray"]), (&["Grizzly Bears"], &[]));
    let id = t.in_hand(A, "Lava Spike");
    t.submit(Choice::Cast(id));
    pick(&mut t, "Glacial Ray");
    t.submit(Choice::Target(Target::Player(B)));
    t.submit(Choice::Target(t.target("Grizzly Bears")));
    pay(&mut t);
    t.resolve_all();
    assert_eq!((t.life(B), t.lives("Grizzly Bears")), (17, false));
    assert!(t.holds(A, "Glacial Ray"));
}

/// Both halves of a card with fuse, or one of them.
#[test]
fn wear_and_tear() {
    let field = ["Sol Ring", "Glorious Anthem"];
    let mut t = duel((&[], &["Wear // Tear"]), (&field, &[]));
    let both = [t.target("Sol Ring"), t.target("Glorious Anthem")];
    let faces: Vec<String> = t.ways("Wear // Tear").into_iter().map(|w| w.0).collect();
    assert_eq!(faces.len(), 3, "{faces:?}");
    t.cast_by_at(A, "Wear // Tear", "", &both);
    t.resolve_all();
    assert!(!t.lives("Sol Ring") && !t.lives("Glorious Anthem"));

    let mut t = duel((&[], &["Wear // Tear"]), (&field, &[]));
    let anthem = t.target("Glorious Anthem");
    t.cast_by_at(A, "Tear", "", &[anthem]);
    t.resolve_all();
    assert!(t.lives("Sol Ring") && !t.lives("Glorious Anthem"));
}

/// The copy that cipher makes is cast each time the creature hits.
#[test]
fn stolen_identity() {
    let mut t = duel((&["Craw Wurm"], &["Stolen Identity"]), (&["Sol Ring"], &[]));
    let ring = t.target("Sol Ring");
    t.cast(A, "Stolen Identity", &[ring]);
    t.resolve();
    pick(&mut t, "Craw Wurm");
    assert_eq!(t.all_on_field("Sol Ring").len(), 2);
    t.attack(&["Craw Wurm"]);
    t.until(|t| t.asked() == "may_cast");
    t.submit(t.options()[0].clone());
    t.submit(Choice::Target(ring));
    t.resolve_all();
    assert_eq!(t.all_on_field("Sol Ring").len(), 3);
}

/// Waterbend {5} with five creatures, and {U}{U} with lands.
#[test]
fn water_whip() {
    let wurms = ["Craw Wurm"; 5];
    let lands = ["Island", "Island"];
    let mut t = real(&["Craw Wurm", "Island", "Water Whip", "Grizzly Bears"])
        .field(A, &[&wurms[..], &lands].concat())
        .field(B, &["Grizzly Bears"])
        .hand(A, &["Water Whip"])
        .start();
    let bears = t.target("Grizzly Bears");
    t.cast(A, "Water Whip", &[bears]);
    let tapped = |t: &Table| {
        t.game
            .battlefield()
            .iter()
            .filter(|id| t.game.object(**id).unwrap().tapped)
            .count()
    };
    assert_eq!(tapped(&t), 7);
    t.resolve_all();
    assert!(t.holds(B, "Grizzly Bears"));
    assert_eq!(t.hand_size(A), 2);
}

/// The power of what was sacrificed is what it was.
#[test]
fn foot_chopper() {
    let mut t = duel((&["Craw Wurm", "Foot Chopper"], &[]), (&[], &[]));
    let wurm = t.target("Craw Wurm");
    t.activate(A, "Foot Chopper", &[wurm]);
    t.resolve_all();
    let before = t.hand_size(A);
    t.attack(&["Craw Wurm"]);
    t.until(|t| t.asked() == "may");
    t.yes();
    t.resolve_all();
    assert_eq!((t.lives("Craw Wurm"), t.life(B)), (false, 14));
    assert_eq!(t.hand_size(A), before + 6);
}

/// It goes to the next creature, and there is another combat as long as there is one.
#[test]
fn breath_of_fury() {
    let mut t = duel((&["Craw Wurm", "Grizzly Bears"], &["Breath of Fury"]), (&[], &[]));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Breath of Fury", &[bears]);
    t.attack(&["Craw Wurm", "Grizzly Bears"]);
    t.until(|t| !t.lives("Grizzly Bears") && t.has_priority());
    assert!(!t.object("Craw Wurm").tapped);
    let wurm = t.on_field("Craw Wurm");
    assert_eq!(t.object("Breath of Fury").attached_to, Some(wurm));
    t.until(|t| t.asked() == "declare_attackers");
    t.attack(&["Craw Wurm"]);
    t.until(|t| !t.lives("Craw Wurm") && t.has_priority());
    assert_eq!(t.life(B), 20 - 8 - 6);
    t.to(Step::PostcombatMain);
    assert_eq!((t.game.turn(), t.lives("Breath of Fury")), (1, false));
}

/// The Goblin that blew up still knows who blocked it.
#[test]
fn ib_halfheart() {
    let field = ["Ib Halfheart, Goblin Tactician", "Raging Goblin"];
    let mut t = duel((&field, &[]), (&["Craw Wurm", "Grizzly Bears"], &[]));
    t.attack(&["Raging Goblin"]);
    t.block(&[("Craw Wurm", "Raging Goblin"), ("Grizzly Bears", "Raging Goblin")]);
    t.resolve_all();
    assert!(!t.lives("Raging Goblin") && !t.lives("Grizzly Bears") && !t.lives("Craw Wurm"));
}

/// It turns into an Aura and takes the creature.
#[test]
fn soul_seizer() {
    let mut t = duel((&["Soul Seizer"], &[]), (&["Craw Wurm"], &[]));
    t.attack(&["Soul Seizer"]);
    t.until(|t| t.asked() == "choose_target");
    t.submit(Choice::Target(t.target("Craw Wurm")));
    t.until(|t| t.asked() == "may");
    t.yes();
    t.resolve_all();
    assert!(t.lives("Ghastly Haunting"));
    assert_eq!(t.now("Craw Wurm").controller, A);
}
