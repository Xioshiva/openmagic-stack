//! Real sticker sheets, and the cards that put stickers on things.

use crate::real::*;
use crate::table::*;
use rules_core::*;

const SHEETS: [&str; 3] = [
    "Eldrazi Guacamole Tightrope",
    "Ancestral Hot Dog Minotaur",
    "Contortionist Otter Storm",
];

/// Both sides have these cards, and the player A has the sheets.
pub fn with(sheets: &[&str], field: &[&str], hand: &[&str], other: &[&str]) -> Setup {
    let mut s = setup((field, hand), (other, &[]));
    s.seat(A).stickers = sheets.iter().map(|s| s.to_string()).collect();
    s
}
pub fn on_sheets(field: &[&str], hand: &[&str], other: &[&str]) -> Table {
    with(&SHEETS, field, hand, other).start()
}
fn offered(t: &Table) -> Vec<String> {
    let text = |c: &Choice| match c {
        Choice::Sticker(s) => s.text.clone(),
        c => format!("{c:?}"),
    };
    t.options().iter().map(text).collect()
}
/// Takes the sticker that says this.
pub fn sticker(t: &mut Table, text: &str) {
    assert_eq!(t.asked(), "choose_sticker");
    let is = |c: &&Choice| matches!(c, Choice::Sticker(s) if s.text.starts_with(text));
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{text} is not among {:?}", offered(t))));
}
pub fn art(t: &mut Table) {
    let is = |c: &&Choice| matches!(c, Choice::Sticker(s) if s.kind == StickerKind::Art);
    let c = t.options().iter().find(is).cloned().unwrap();
    t.submit(c);
}
pub fn object(t: &mut Table, name: &str) {
    let is = |c: &&Choice| matches!(c, Choice::Object(id) if t.game.name(*id) == name);
    let c = t.options().iter().find(is).cloned();
    t.submit(c.unwrap_or_else(|| panic!("{name} is not among {:?}", t.options())));
}
pub fn name(t: &mut Table, whole: &str) {
    assert_eq!(t.asked(), "place_word");
    t.submit(Choice::Word(whole.into()));
}
pub fn tickets(t: &Table, p: PlayerId) -> u32 {
    t.game.player(p).counters.get("ticket").copied().unwrap_or(0)
}
/// Casts it and lets it and its ability resolve up to the first question.
pub fn play(t: &mut Table, card: &str) {
    t.cast(A, card, &[]);
    t.resolve();
    t.resolve();
}

/// "When this enters, you get {TK}, then you may put a sticker on a nonland permanent you
/// own": one ticket is not enough for an ability.
#[test]
fn aerialephant() {
    let mut t = on_sheets(&["Grizzly Bears"], &["Aerialephant"], &["Hill Giant"]);
    play(&mut t, "Aerialephant");
    assert_eq!(tickets(&t, A), 1);
    let nine_names_nine_pictures_or_nothing = 9 + 9 + 1;
    assert_eq!(t.options().len(), nine_names_nine_pictures_or_nothing);
    sticker(&mut t, "Hot Dog");
    assert_eq!(t.options().len(), 2, "neither the Giant nor lands");
    object(&mut t, "Grizzly Bears");
    name(&mut t, "Grizzly Hot Dog Bears");
    assert!(t.lives("Grizzly Hot Dog Bears"));
}

/// "It deals damage equal to the number of o's in name stickers on this enchantment."
#[test]
fn balls_of_fire() {
    let mut t = on_sheets(&[], &["_____ Balls of Fire", "Sword-Swallowing Seraph"], &[]);
    play(&mut t, "_____ Balls of Fire");
    sticker(&mut t, "Contortionist");
    name(&mut t, "Contortionist Balls of Fire");
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert_eq!(t.life(B), 20 - 3);
    // Any sticker counts, but not the o's of the name itself.
    play(&mut t, "Sword-Swallowing Seraph");
    sticker(&mut t, "Storm");
    object(&mut t, "Contortionist Balls of Fire");
    name(&mut t, "Contortionist Balls Storm of Fire");
    t.submit(Choice::Target(Target::Player(B)));
    t.resolve_all();
    assert_eq!(t.life(B), 17 - 4);
}

/// "You gain X life, where X is the number of unique vowels on that sticker."
#[test]
fn bird_and_goblin() {
    let hand = ["_____ Bird Gets the Worm", "_____ Goblin", "Wizards of the _____"];
    let mut t = on_sheets(&[], &hand, &[]);
    play(&mut t, hand[0]);
    sticker(&mut t, "Guacamole");
    name(&mut t, "Guacamole Bird Gets the Worm");
    t.resolve_all();
    assert_eq!(t.life(A), 20 + 4);
    play(&mut t, hand[1]);
    sticker(&mut t, "Tightrope");
    name(&mut t, "Tightrope Goblin");
    t.resolve_all();
    assert_eq!(t.game.player(A).mana.total(), 3);
    // Without a sticker nothing else happens either.
    let library = t.game.player(A).library.len();
    play(&mut t, hand[2]);
    t.submit(Choice::Done);
    t.resolve_all();
    assert_eq!(t.game.player(A).library.len(), library);
}

/// "Up to X target creatures each get -1/-1": the targets are chosen after the sticker.
#[test]
fn wolf_in_clothing() {
    let mut t = on_sheets(
        &[],
        &["_____ Balls of Fire", "Wolf in _____ Clothing"],
        &["Hill Giant", "Grizzly Bears"],
    );
    play(&mut t, "Wolf in _____ Clothing");
    sticker(&mut t, "Otter");
    name(&mut t, "Wolf in Otter Clothing");
    // O and E.
    let (giant, bears) = (t.target("Hill Giant"), t.target("Grizzly Bears"));
    t.submit(Choice::Target(giant));
    t.submit(Choice::Target(bears));
    t.resolve_all();
    assert_eq!((t.pt("Hill Giant"), t.pt("Grizzly Bears")), ((2, 2), (1, 1)));
}

/// "You may put an ability sticker with ticket cost X or less on it without paying ..."
#[test]
fn pin_collection() {
    let mut t = on_sheets(&["Grizzly Bears"], &["Pin Collection"], &[]);
    t.cast(A, "Pin Collection", &[]);
    t.submit(Choice::Number(3));
    t.submit(Choice::AutoPay);
    t.resolve();
    t.resolve();
    // Haste, afflict 2, flying, and "target creature gains haste".
    assert_eq!(t.options().len(), 4 + 1, "{:?}", offered(&t));
    sticker(&mut t, "Flying");
    let bears = t.target("Grizzly Bears");
    t.activate(A, "Pin Collection", &[bears]);
    t.resolve_all();
    assert_eq!(t.pt("Grizzly Bears"), (3, 3));
    assert!(t.now("Grizzly Bears").has(&Keyword::Flying));
}

/// "All abilities of ability stickers on other permanents you own and cards in your
/// graveyard."
#[test]
fn clandestine_chameleon() {
    let mut t = with(
        &SHEETS,
        &["Hill Giant"],
        &["Clandestine Chameleon", "Bioluminary", "Murder"],
        &[],
    )
    .start();
    play(&mut t, "Clandestine Chameleon");
    sticker(&mut t, "Haste");
    object(&mut t, "Hill Giant");
    assert!(t.now("Hill Giant").has(&Keyword::Haste));
    assert!(t.now("Clandestine Chameleon").has(&Keyword::Haste));
    let giant = t.target("Hill Giant");
    t.cast_and_resolve(A, "Murder", &[giant]);
    assert!(t.now("Clandestine Chameleon").has(&Keyword::Haste));
}

/// "You may cast this card from your graveyard by paying 2 life in addition to paying its
/// other costs."
#[test]
fn a_sticker_that_works_in_the_graveyard() {
    let mut t = on_sheets(
        &["Blorbian Buddy", "Prize Wall", "Ticket Turbotubes"],
        &["Stiltstrider", "Stiltstrider", "Murder", "Ambassador Blorpityblorpboop"],
        &[],
    );
    play(&mut t, "Stiltstrider");
    t.submit(Choice::Done);
    play(&mut t, "Ambassador Blorpityblorpboop");
    assert_eq!(tickets(&t, A), 5);
    let text = offered(&t).into_iter().find(|s| s.contains("graveyard")).unwrap();
    sticker(&mut t, &text);
    object(&mut t, "Ambassador Blorpityblorpboop");
    assert_eq!(tickets(&t, A), 0);
    let it = t.target("Ambassador Blorpityblorpboop");
    t.cast_and_resolve(A, "Murder", &[it]);
    let card = *t
        .game
        .player(A)
        .graveyard
        .iter()
        .find(|c| t.game.name(**c) == "Ambassador Blorpityblorpboop")
        .unwrap();
    t.submit(Choice::Cast(card));
    t.submit(Choice::AutoPay);
    assert_eq!(t.life(A), 18);
    t.resolve_all();
    assert!(t.lives("Ambassador Blorpityblorpboop"));
}

/// Rule 702.33h: the ticket and the sticker come with the cost, so the spell has the sticker.
#[test]
fn wicker_picker() {
    let mut t = on_sheets(&["Wicker Picker"], &["Grizzly Bears", "Hill Giant"], &[]);
    t.cast(A, "Grizzly Bears", &[]);
    assert_eq!(t.asked(), "pay_extra");
    t.yes();
    t.submit(Choice::AutoPay);
    assert_eq!(tickets(&t, A), 1);
    sticker(&mut t, "Otter");
    name(&mut t, "Otter Grizzly Bears");
    assert_eq!(t.game.stack().len(), 1, "it is still a spell");
    t.resolve();
    assert!(t.lives("Otter Grizzly Bears"));
    t.cast(A, "Hill Giant", &[]);
    t.no();
    t.submit(Choice::AutoPay);
    t.resolve();
    assert_eq!(tickets(&t, A), 1);
    assert!(t.lives("Hill Giant"));
}

/// "Whenever you place a sticker": another effect for art stickers.
#[test]
fn goblin_airbrusher_and_wee_champion() {
    let mut t = on_sheets(
        &["Goblin Airbrusher", "Wee Champion"],
        &["Minotaur de Force", "Glitterflitter"],
        &[],
    );
    play(&mut t, "Minotaur de Force");
    sticker(&mut t, "Otter");
    object(&mut t, "Wee Champion");
    name(&mut t, "Wee Otter Champion");
    t.resolve_all();
    assert_eq!(t.all_on_field("Treasure").len(), 1);
    assert_eq!(t.pt("Wee Otter Champion"), (1, 2));
    assert_eq!(counters(&t, "Wee Otter Champion", "+1/+1"), 0);
    play(&mut t, "Glitterflitter");
    art(&mut t);
    object(&mut t, "Goblin Airbrusher");
    t.resolve_all();
    assert_eq!(t.all_on_field("Treasure").len(), 3);
    assert_eq!(counters(&t, "Wee Otter Champion", "+1/+1"), 1);
}

/// "This Vehicle gets +1/+1 for each name sticker on it that begins with the chosen letter."
#[test]
fn rocketship() {
    let mut t = on_sheets(&["Grizzly Bears"], &["_____ _____ Rocketship"], &[]);
    play(&mut t, "_____ _____ Rocketship");
    sticker(&mut t, "Tightrope");
    name(&mut t, "Tightrope _____ Rocketship");
    sticker(&mut t, "Storm");
    name(&mut t, "Tightrope Storm Rocketship");
    t.go_to_turn(3, Step::PrecombatMain);
    let ship = "Tightrope Storm Rocketship";
    t.activate(A, ship, &[]);
    object(&mut t, "Grizzly Bears");
    t.resolve_all();
    let was = t.pt(ship);
    t.attack(&[ship]);
    t.resolve();
    t.submit(Choice::Word("t".into()));
    assert_eq!(t.pt(ship), (was.0 + 1, was.1 + 1));
}

/// "Then it becomes an Aura with enchant creature. Return a creature card from your
/// graveyard to the battlefield and attach this Aura to it."
#[test]
fn last_voyage() {
    let mut s = with(
        &SHEETS,
        &["Hill Giant"],
        &["Last Voyage of the _____", "Disenchant"],
        &[],
    );
    s.seat(A).battlefield.retain(|c| c != "Hill Giant");
    s.seat(A).graveyard = vec!["Hill Giant".into()];
    let mut t = s.start();
    play(&mut t, "Last Voyage of the _____");
    sticker(&mut t, "Storm");
    name(&mut t, "Last Voyage of the Storm");
    t.resolve_all();
    assert_eq!(t.pt("Hill Giant"), (5, 3));
    let voyage = t.target("Last Voyage of the Storm");
    t.cast_and_resolve(A, "Disenchant", &[voyage]);
    t.resolve_all();
    assert!(!t.lives("Hill Giant"));
}

/// "Roxi's power is equal to the number of permanents you control with an art sticker plus
/// the number of cards in your graveyard with an art sticker."
#[test]
fn roxi() {
    let mut t = on_sheets(&["Grizzly Bears"], &["Roxi, Publicist to the Stars", "Murder"], &[]);
    play(&mut t, "Roxi, Publicist to the Stars");
    art(&mut t);
    object(&mut t, "Grizzly Bears");
    art(&mut t);
    object(&mut t, "Roxi, Publicist to the Stars");
    assert_eq!(t.pt("Roxi, Publicist to the Stars"), (2, 4));
    let bears = t.target("Grizzly Bears");
    t.cast_and_resolve(A, "Murder", &[bears]);
    assert_eq!(t.pt("Roxi, Publicist to the Stars"), (2, 4));
}

/// "Base power equal to the total power of all stickers on permanents you control ..."
#[test]
fn ambassador() {
    let mut t = on_sheets(
        &["Hill Giant", "Grizzly Bears"],
        &["Ambassador Blorpityblorpboop", "Stiltstrider"],
        &[],
    );
    play(&mut t, "Ambassador Blorpityblorpboop");
    sticker(&mut t, "3/5");
    object(&mut t, "Hill Giant");
    play(&mut t, "Stiltstrider");
    sticker(&mut t, "5/1");
    object(&mut t, "Grizzly Bears");
    t.until(|t| t.game.step() == Step::BeginCombat && t.asked() == "may");
    t.yes();
    assert_eq!(t.pt("Ambassador Blorpityblorpboop"), (8, 6));
}

/// "If it's on the battlefield": from anywhere other than a graveyard or exile.
#[test]
fn name_sticker_goblin() {
    let goblin = "\"Name Sticker\" Goblin";
    let mut t = setup((&[], &[goblin]), (&[], &[])).start();
    t.cast_and_resolve(A, goblin, &[]);
    t.resolve_all();
    let mana = t.game.player(A).mana.total();
    assert!((4..=6).contains(&mana), "{mana}");
}

/// Every ability of every sheet fits on a creature.
#[test]
fn every_sticker_on_a_creature() {
    let db = rules_cards::full_db();
    assert!(db.sheets().len() >= 47);
    for id in db.sheets() {
        let sheet = db.card(*id).name.clone();
        for (at, _) in db.card(*id).stickers.as_ref().unwrap().abilities.iter().enumerate() {
            let hand = ["Stiltstrider"; 3];
            let mut t = with(&[&sheet], &["Hill Giant"], &hand, &["Grizzly Bears"]).start();
            for last in [false, false, true] {
                play(&mut t, "Stiltstrider");
                if !last {
                    t.submit(Choice::Done);
                }
            }
            let is = |c: &&Choice| matches!(c, Choice::Sticker(s) if s.kind == StickerKind::Ability);
            let c = t.options().iter().filter(is).nth(at).cloned().unwrap();
            t.submit(c);
            object(&mut t, "Hill Giant");
            let view = t.game.view(A);
            let giant = view.battlefield.iter().find(|c| !c.stickers.is_empty()).unwrap();
            assert_eq!(giant.stickers[0].kind, StickerKind::Ability, "{sheet}");
        }
    }
}
