//! Random Commander games with real cards for two to six players. After each
//! choice the basic rules have to hold, a game that was saved and loaded has to
//! go on like the one that was not, taking back has to restore everything, and
//! a guess about hidden cards has to look the same.
//!
//! `MAGIC_GAMES` sets how many games, and `MAGIC_SEED` the first one. With
//! `MAGIC_TRACE` every choice is printed before it is made, with the seconds
//! since the start, for `tools/nightly`. Somebody leaves at one of `MAGIC_LEAVE`
//! questions.
#![cfg(feature = "magic")]

use rules_core::*;
use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const COMMANDER_DAMAGE: u32 = 7;
const POISON: u32 = 5;

/// The cards, sorted for building decks.
struct Pool {
    db: Arc<CardDb>,
    commanders: Vec<CardId>,
    spells: Vec<CardId>,
    lands: Vec<CardId>,
    /// Cards that wait outside the game, for "learn".
    lessons: Vec<CardId>,
    attractions: Vec<CardId>,
    sticker_sheets: Vec<CardId>,
}

fn is_attraction(c: &CardDef) -> bool {
    c.subtypes.iter().any(|s| s == "Attraction")
}

impl Pool {
    fn new() -> Pool {
        let db = rules_cards::full_db();
        let mut pool = Pool {
            db: db.clone(),
            commanders: vec![],
            spells: vec![],
            lands: vec![],
            lessons: vec![],
            attractions: vec![],
            sticker_sheets: vec![],
        };
        for (id, card) in db.iter() {
            if is_attraction(card) {
                pool.attractions.push(id);
            } else if card.stickers.is_some() {
                pool.sticker_sheets.push(id);
            }
        }
        let fits = |c: &CardDef| !c.token && !c.is(CardType::Conspiracy) && !is_attraction(c);
        for (id, card) in db.iter().filter(|(_, c)| fits(c)) {
            if card.is(CardType::Land) {
                pool.lands.push(id);
                continue;
            }
            pool.spells.push(id);
            if card.subtypes.iter().any(|s| s == "Lesson") {
                pool.lessons.push(id);
            }
            if card.is(CardType::Creature) && card.supertypes.contains(&Supertype::Legendary) {
                pool.commanders.push(id);
            }
        }
        pool
    }

    /// Different cards that fit these colours (rules 903.5b, 903.5c).
    fn pick(&self, from: &[CardId], colors: &BTreeSet<Color>, rng: &mut Rng, count: usize) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        while out.len() < count {
            let card = self.db.card(from[rng.below(from.len())]);
            if card.color_identity().is_subset(colors) && !out.contains(&card.name) {
                out.push(card.name.clone());
            }
        }
        out
    }

    /// A commander, and a table full of cards that may be in its deck, so that
    /// a lot happens from the first turn on.
    fn seat(&self, rng: &mut Rng) -> SeatSetup {
        let commander = self.db.card(self.commanders[rng.below(self.commanders.len())]);
        let colors = commander.color_identity();
        let basics = BASIC_LAND_TYPES.iter().filter(|b| colors.contains(&b.1)).map(|b| b.0);
        let basics: Vec<&str> = if colors.is_empty() {
            vec!["Island"]
        } else {
            basics.collect()
        };
        let mut basics = basics.iter().cycle().map(|b| b.to_string());

        let permanent = |n: &String| self.db.card(self.db.find(n).unwrap()).is_permanent();
        let spells = self.pick(&self.spells, &colors, rng, 40);
        let (mut battlefield, mut rest): (Vec<_>, Vec<_>) = spells.into_iter().partition(permanent);
        rest.extend(battlefield.split_off(battlefield.len().min(8)));
        battlefield.extend(self.pick(&self.lands, &colors, rng, 2));
        battlefield.extend(basics.by_ref().take(8));
        rng.shuffle(&mut rest);
        let hand = rest.split_off(rest.len() - 8);
        let graveyard = rest.split_off(rest.len() - 5);
        rest.extend(basics.take(6));
        rng.shuffle(&mut rest);
        SeatSetup {
            sideboard: self.pick(&self.lessons, &colors, rng, 2),
            attractions: self.pick(&self.attractions, &colors, rng, 3),
            stickers: self.pick(&self.sticker_sheets, &colors, rng, 3),
            life: Some(15),
            hand,
            battlefield,
            graveyard,
            library: rest,
            commanders: vec![commander.name.clone()],
            ..SeatSetup::default()
        }
    }

    fn game(&self, seed: u64) -> Game {
        let mut rng = Rng::new(seed);
        let players = 2 + seed as usize % 5;
        let seats: Vec<SeatSetup> = (0..players).map(|_| self.seat(&mut rng)).collect();
        let config = GameConfig {
            commander_damage: COMMANDER_DAMAGE,
            poison_to_lose: POISON,
            ..GameConfig::commander()
        };
        Game::from_position(self.db.clone(), config, &seats, seed).unwrap()
    }
}

/// What has to be true whenever somebody chooses something. `cards` is how many
/// there are.
fn check(g: &Game, cards: usize) {
    let Some(d) = g.decision() else { return };
    let mut seen = BTreeSet::new();
    let mut under = 0;
    let mut place = |id: ObjectId, zone: Zone, owner: Option<PlayerId>| {
        let (o, name) = (g.object(id).unwrap(), g.name(id));
        assert_eq!(o.zone, zone, "{name}");
        assert!(owner.is_none_or(|p| p == o.owner), "{name} is with another player");
        // Copies of cards are in exile for prepared permanents (rule 723.3a), and
        // anywhere until an effect has let a player cast them (rule 707.12a).
        let copy = d.kind != DecisionKind::Priority
            || g.battlefield()
                .iter()
                .any(|x| g.object(*x).unwrap().prepared == Some(id));
        // The Undercity isn't a card that anybody brings along.
        let dungeon = zone == Zone::Command && g.db().card(o.card).is(CardType::Dungeon);
        let may_be = !o.token || matches!(zone, Zone::Battlefield | Zone::Stack) || copy || dungeon;
        assert!(may_be, "the token {name} is in {zone:?}");
        under += o.cards().saturating_sub((!o.token).into());
        if o.token {
            return;
        }
        // Attractions have a deck of their own, where nobody counts them.
        if is_attraction(g.db().card(o.card)) {
            return;
        }
        // Emblems and dungeons are no cards of a deck.
        if o.card.is_built_in() || g.db().card(o.card).is(CardType::Dungeon) {
            assert_eq!(zone, Zone::Command, "{name}");
            return;
        }
        assert!(seen.insert(id), "{name} is in two places");
    };
    for p in g.players() {
        for (zone, list) in [
            (Zone::Library, &p.library),
            (Zone::Hand, &p.hand),
            (Zone::Graveyard, &p.graveyard),
            (Zone::Command, &p.command),
            (Zone::Outside, &p.outside),
            (Zone::Ante, &p.ante),
        ] {
            // What is at stake stays (rule 800.4n).
            let gone = !p.lost || zone == Zone::Ante || list.is_empty();
            assert!(gone, "{} left and has cards", p.id);
            list.iter().for_each(|id| place(*id, zone, Some(p.id)));
        }
    }
    g.battlefield()
        .iter()
        .for_each(|id| place(*id, Zone::Battlefield, None));
    g.exile().iter().for_each(|id| place(*id, Zone::Exile, None));
    let spells = g.stack().iter().filter(|i| i.is_spell());
    spells.for_each(|i| place(i.id, Zone::Stack, None));
    for o in g.phased_out().filter(|o| !o.token) {
        assert!(seen.insert(o.id), "{:?} is phased out and somewhere else", o.id);
    }
    if g.players().iter().all(|p| !p.lost) {
        // A spell that is being announced is not on the stack yet.
        let there = seen.len() + under;
        let all = there == cards || (g.can_take_back() && there + 1 == cards);
        assert!(all, "{there} of {cards} cards");
    }

    assert!(!g.player(d.player).lost, "{} left and has to choose", d.player);
    assert!(!d.options.is_empty(), "nothing to choose for {:?}", d.kind);
    assert!(!g.question(d).is_empty());
    for (i, o) in d.options.iter().enumerate().take(100) {
        assert!(!d.options[..i].contains(o), "{o:?} is offered twice in {:?}", d.kind);
        assert!(!g.describe(o).is_empty());
    }
    if d.kind == DecisionKind::Priority {
        settled(g);
    }
}

/// Nobody gets priority before all state-based actions are done (rules 704.3 to 704.6).
fn settled(g: &Game) {
    let goes_on = |p: &&Player| !p.lost && !g.has_rule(p.id, &PlayerRule::CantLose);
    for p in g.players().iter().filter(goes_on) {
        let alive = p.life > 0 || g.has_rule(p.id, &PlayerRule::NoLossFromLife);
        assert!(alive && p.poison() < POISON, "{} has lost", p.id);
    }
    for c in g.commanders() {
        let players: Vec<bool> = g.players().iter().map(|p| goes_on(&p)).collect();
        let hit = |(p, n): (usize, &u32)| *n >= COMMANDER_DAMAGE && players[p];
        assert!(
            !c.damage.iter().enumerate().any(hit),
            "somebody has lost to a commander"
        );
    }
    let mut legends = BTreeSet::new();
    for id in g.battlefield() {
        let (o, c) = (g.object(*id).unwrap(), g.characteristics(*id).unwrap());
        let counters = |k: &str| o.counters.get(k).copied().unwrap_or(0);
        assert!(!g.player(c.controller).lost, "{} belongs to nobody", c.name);
        if c.is_creature() {
            assert!(c.tough() > 0, "{} has toughness {}", c.name, c.tough());
            let tougher = c.has(&Keyword::Indestructible) || c.restricted(Restriction::SurvivesSharedDamage);
            let dead = o.damage as i32 >= c.tough() && !tougher;
            assert!(!dead, "{} has {} damage", c.name, o.damage);
        }
        let gone = c.is(CardType::Planeswalker) && counters("loyalty") == 0;
        assert!(!gone, "{} has no loyalty", c.name);
        let pairs = counters("+1/+1") > 0 && counters("-1/-1") > 0;
        assert!(!pairs, "{} has +1/+1 and -1/-1 counters", c.name);
        assert!(
            !c.is_a("Aura") || o.attached_to.is_some() || o.on_player.is_some(),
            "{} enchants nothing",
            c.name
        );
        if let Some(host) = o.attached_to {
            // Animate Dead enchants the card until its ability has brought it back.
            let card = g.db().card(o.card).enchant_card.is_some();
            let zone = g.object(host).map(|h| h.zone);
            let there = zone == Some(Zone::Battlefield) || card && zone == Some(Zone::Graveyard);
            assert!(host != *id && there, "{} hangs in the air", c.name);
            assert!(!c.is_creature(), "{} is a creature and attached", c.name);
        }
        let legend = c.supertypes.contains(&Supertype::Legendary)
            && !c.name.is_empty()
            && !g.ignores_legend_rule(c.controller, *id);
        assert!(
            !legend || legends.insert((c.controller, c.name.clone())),
            "two of {}",
            c.name
        );
    }
}

/// Whether something makes players play with their hands revealed, or this card
/// itself can have that effect, as Firestorm Phoenix does.
fn plays_open(g: &Game, card: ObjectId) -> bool {
    let says = |id: ObjectId, what: &str| {
        let card = g.db().card(g.object(id).unwrap().card);
        serde_json::to_string(card).unwrap().contains(what)
    };
    says(card, "\"reveals\"") || g.battlefield().iter().any(|id| says(*id, "hand_revealed"))
}

/// Nobody sees the hands of others, and everybody sees their own options.
fn check_views(g: &Game, _: u64) {
    let Some(d) = g.decision() else { return };
    for p in g.players().iter().filter(|p| !p.lost) {
        let v = g.view(p.id);
        assert_eq!(v.decision.as_ref(), Some(d).filter(|d| d.player == p.id));
        // Whoever controls a player sees what that one sees (rule 724.4).
        let free = |q: &&Player| q.id != p.id && g.master_of(q.id) == q.id;
        let hands = g.players().iter().filter(free).flat_map(|q| &q.hand);
        // A spell or ability can show them until it is done.
        for id in hands.filter(|_| d.kind == DecisionKind::Priority) {
            let seen = v.card(*id).is_some() && !plays_open(g, *id);
            assert!(!seen, "{} sees {} in a hand", p.id, g.name(*id));
        }
        // A source of damage can be a spell.
        let on_stack = |id: ObjectId| v.stack.iter().any(|i| i.id == id);
        for o in v.decision.iter().flat_map(|d| &d.options) {
            if let Choice::Cast(id) | Choice::PlayLand(id) | Choice::Object(id) = o {
                let seen = v.card(*id).is_some() || on_stack(*id);
                assert!(seen, "{} cannot see {} for {:?}", p.id, g.name(*id), d.kind);
            }
        }
    }
}

/// A guess about hidden cards, as bots make it, looks the same to them.
fn check_guesses(g: &Game, seed: u64) {
    for p in g.players().iter().filter(|p| !p.lost && g.decision().is_some()) {
        same(
            &g.view(p.id),
            &g.guess_hidden(p.id, seed).view(p.id),
            "a guess about hidden cards",
        );
    }
}

/// What is asked, and what the options are called, tells nothing that the player can't see:
/// it is the same wherever the hidden cards are.
fn check_question(g: &Game, d: &Decision, seed: u64) {
    let says = |g: &Game| -> Vec<String> {
        let options = d.options.iter().map(|c| g.describe(c));
        options.chain([g.question(d)]).collect()
    };
    let said = says(g);
    if std::env::var_os("MAGIC_QUESTIONS").is_some() {
        println!(
            "Q {:?} | {} | {}",
            d.kind,
            said[said.len() - 1],
            said[..said.len() - 1].join(" / ")
        );
    }
    let guess = says(&g.guess_hidden(d.player, seed));
    assert_eq!(said, guess, "the same question with other hidden cards, {:?}", d.kind);
}

/// Somebody gives up now, and the others play on for a while (rule 800.4).
fn check_leaving(g: &Game, seed: u64) {
    let Some(d) = g.decision() else { return };
    let there: Vec<PlayerId> = g.players().iter().filter(|p| !p.lost).map(|p| p.id).collect();
    if there.len() < 3 {
        return;
    }
    let now = g.turn() as u64 * 1009 + g.battlefield().len() as u64 * 31 + d.options.len() as u64;
    let mut rng = Rng::new(seed ^ now << 20);
    // Not at every question, which would take a minute.
    if rng.below(number("MAGIC_LEAVE", 5) as usize) > 0 {
        return;
    }
    let who = [d.player, there[rng.below(there.len())]][rng.below(2)];
    let mut g = g.clone();
    let mut done = vec![format!("{who} leaves at {:?} for {}", d.kind, d.player)];
    let result = catch_unwind(AssertUnwindSafe(|| {
        g.concede(who).unwrap();
        for _ in 0..30 {
            check(&g, 0);
            let Some(d) = g.decision().cloned() else { break };
            let gone = |p: &PlayerId| g.player(*p).lost;
            let absent = d.options.iter().find(|o| match o {
                Choice::Player(p) | Choice::Target(Target::Player(p)) => gone(p),
                Choice::Attack { defender, .. } => matches!(defender, Target::Player(p) if gone(p)),
                _ => false,
            });
            assert!(absent.is_none(), "{absent:?} is offered for {:?}", d.kind);
            let i = choose(&d, &mut rng);
            done.push(format!("{}: {} [{:?}]", d.player, g.describe(&d.options[i]), d.kind));
            g.choose(i).unwrap();
        }
    }));
    if let Err(e) = result {
        let text = e.downcast_ref::<String>().map(String::as_str);
        let text = text.or(e.downcast_ref::<&str>().copied()).unwrap_or("?");
        let last: Vec<String> = done.iter().map(|t| t.chars().take(300).collect()).collect();
        panic!("{text}\n  {}", last.join("\n  "));
    }
}

/// Both have to be equal once they are saved. Otherwise it shows the first difference.
fn same(a: &impl serde::Serialize, b: &impl serde::Serialize, what: &str) {
    let [a, b] = [serde_json::to_string(a), serde_json::to_string(b)].map(|t| t.unwrap());
    if a != b {
        let at = a.bytes().zip(b.bytes()).take_while(|(a, b)| a == b).count();
        let near = |t: &str| {
            let near = at.saturating_sub(200)..(at + 200).min(t.len());
            t.get(near).unwrap_or("?").to_string()
        };
        panic!("{what} is different\n    {}\n    {}", near(&a), near(&b));
    }
}

/// Any option, but passing and making mana for nothing are less likely.
fn choose(d: &Decision, rng: &mut Rng) -> usize {
    let dull = |c: &Choice| matches!(c, Choice::Pass | Choice::TapForMana { .. });
    let mut i = rng.below(d.options.len());
    for _ in 0..6 {
        if d.kind != DecisionKind::Priority || !dull(&d.options[i]) || rng.below(5) == 0 {
            break;
        }
        i = rng.below(d.options.len());
    }
    i
}

/// What was tapped and gave mana has to be what was said before. `paid_for` is where the ability
/// comes from, which can give mana itself once it is paid for.
fn paid_with(events: &[Event], said: &AutoPayment, paid_for: Option<ObjectId>) {
    let end = |e: &Event| {
        matches!(
            e,
            Event::SpellCast { .. } | Event::AbilityActivated { .. } | Event::Resolved { .. }
        )
    };
    let all = &events[..events.iter().position(end).unwrap_or(events.len())];
    let tapped = |id: ObjectId| {
        all.iter()
            .any(|e| matches!(e, Event::Tapped { object, .. } if *object == id))
    };
    for e in all {
        match e {
            Event::ManaAdded { source, .. } if tapped(*source) && paid_for != Some(*source) => {
                assert!(
                    said.objects.contains(source),
                    "{source:?} gave mana, and {said:?} was said"
                );
            }
            _ => {}
        }
    }
    let gone = |id: ObjectId| all.iter().any(|e| matches!(e, Event::Moved { old, .. } if *old == id));
    let gave = |id: ObjectId| {
        all.iter()
            .any(|e| matches!(e, Event::ManaAdded { source, .. } if *source == id))
    };
    let unused = said
        .objects
        .iter()
        .find(|id| !tapped(**id) && !gone(**id) && !gave(**id));
    assert!(unused.is_none(), "{unused:?} was not used, and {said:?} was said");
}

/// Anybody can ask at any moment how the fight ends, and then it ends.
fn fight_ahead(g: &Game, d: &Decision, option: usize) {
    for p in g.players() {
        if let Some(f) = g.foresee_fight(p.id, &[]) {
            let here = |id: &ObjectId| g.battlefield().contains(id);
            assert!(f.gone.iter().chain(&f.may_go).chain(&f.at_risk).all(here), "{f:?}");
        }
    }
    let plan = match d.options[option] {
        Choice::Attack { attacker, defender } => (attacker, defender),
        Choice::Block { blocker, attacker } => (blocker, Target::Object(attacker)),
        _ => return,
    };
    g.foresee_fight(d.player, &[plan]);
}

/// Plays one game and does `more` now and then. `log` tells what was chosen, in
/// case something panics.
fn play(pool: &Pool, seed: u64, more: fn(&Game, u64), log: &Mutex<Vec<String>>) {
    let trace = std::env::var_os("MAGIC_TRACE").map(|_| Instant::now());
    let mut g = pool.game(seed);
    let mut rng = Rng::new(seed ^ 0x5eed);
    // Speed and the like are in the command zone, but they are no cards.
    let real = |id: &&ObjectId| !g.object(**id).unwrap().card.is_built_in();
    let commanders = |p: &Player| p.command.iter().filter(real).count();
    let own = |p: &Player| [&p.library, &p.hand, &p.graveyard, &p.outside].map(|z| z.len());
    let zones = |p: &Player| own(p).iter().sum::<usize>() + commanders(p);
    // A permanent that is prepared from the start has a copy in exile.
    // What dies at once can leave tokens behind.
    let shared = g.exile().iter().chain(g.battlefield());
    let shared = shared.filter(|id| !g.object(**id).unwrap().token).count();
    let cards = g.players().iter().map(zones).sum::<usize>() + shared;
    let mut announced: Option<Game> = None;
    let mut ability_of = None;
    for _ in 0..2500 {
        // Copies of copies can get out of hand.
        if g.battlefield().len() > 120 || g.stack().len() > 40 {
            break;
        }
        check(&g, cards);
        if rng.below(10) == 0 {
            more(&g, seed);
        }
        let Some(d) = g.decision().cloned() else { break };
        if !matches!(d.kind, DecisionKind::Priority | DecisionKind::PayMana { .. }) {
            check_question(&g, &d, seed);
        }
        let i = choose(&d, &mut rng);
        let at = format!("turn {}, {:?}", g.turn(), g.step());
        let what = format!("{at}, {}: {} [{:?}]", d.player, g.describe(&d.options[i]), d.kind);
        if let Some(start) = trace {
            eprintln!("[{:.3}] {what}", start.elapsed().as_secs_f32());
        }
        log.lock().unwrap().push(what);

        let loaded = (rng.below(5) == 0).then(|| {
            let text = serde_json::to_string(&g).unwrap();
            let mut l: Game = serde_json::from_str(&text).unwrap();
            l.attach_db(pool.db.clone()).unwrap();
            l
        });
        if g.combat().is_some() && rng.below(3) == 0 {
            fight_ahead(&g, &d, i);
        }
        let announces = matches!(
            d.options[i],
            Choice::Cast(_) | Choice::CastAs { .. } | Choice::Activate { .. } | Choice::Special { .. }
        );
        // With priority, mana can be taken back as well.
        let taps = d.kind == DecisionKind::Priority && matches!(d.options[i], Choice::TapForMana { .. });
        if announces || taps {
            announced = Some(g.clone());
        }
        if announces {
            ability_of = match d.options[i] {
                Choice::Activate { object, .. } => Some(object),
                _ => None,
            };
        }
        let ahead = (announces || d.options[i] == Choice::AutoPay).then(|| g.payment_ahead(announces.then_some(i)));
        let events = g.choose(i).unwrap();
        if let Some(Some(said)) = ahead.filter(|_| d.options[i] == Choice::AutoPay) {
            paid_with(&events, &said, ability_of);
        }
        events.iter().for_each(|e| drop(g.describe_event(e)));
        // It could not be paid for, so taking back means what was before it.
        if events.iter().any(|e| matches!(e, Event::ActionTakenBack { .. })) {
            announced = None;
        }
        if let Some(mut l) = loaded {
            same(&events, &l.choose(i).unwrap(), "what happens after loading");
            same(&g, &l, "the game after loading");
        }
        if g.can_take_back() && rng.below(4) == 0 {
            let mut back = g.clone();
            back.take_back().unwrap();
            if let Some(before) = &announced {
                same(before, &back, "the game after taking back");
            }
        }
    }
    if let Some(start) = trace {
        eprintln!("[{:.3}] done", start.elapsed().as_secs_f32());
    }
}

fn number(name: &str, or: u64) -> u64 {
    std::env::var(name).ok().and_then(|n| n.parse().ok()).unwrap_or(or)
}

#[test]
fn commander_games_with_real_cards() {
    many_games(10, check_views);
}

#[test]
fn guesses_with_real_cards() {
    many_games(5, check_guesses);
}

#[test]
fn players_who_leave() {
    many_games(5, check_leaving);
}

fn many_games(games: u64, more: fn(&Game, u64)) {
    let pool = Pool::new();
    let (first, games) = (number("MAGIC_SEED", 1), number("MAGIC_GAMES", games));
    let next = AtomicU64::new(first);
    let problems = Mutex::new(vec![]);
    let work = || loop {
        let seed = next.fetch_add(1, Ordering::Relaxed);
        if seed >= first + games {
            break;
        }
        let log = Mutex::new(vec![]);
        if let Err(e) = catch_unwind(AssertUnwindSafe(|| play(&pool, seed, more, &log))) {
            let text = e.downcast_ref::<String>().map(String::as_str);
            let text = text.or(e.downcast_ref::<&str>().copied()).unwrap_or("?");
            let short: String = text.chars().take(1500).collect();
            let log = log.into_inner().unwrap();
            let last = log[log.len().saturating_sub(10)..].join("\n  ");
            let problem = format!("MAGIC_SEED={seed} MAGIC_GAMES=1: {short}\n  {last}");
            problems.lock().unwrap().push(problem);
        }
    };
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get());
    std::thread::scope(|s| (0..threads).for_each(|_| drop(s.spawn(work))));
    let problems = problems.into_inner().unwrap();
    assert!(problems.is_empty(), "{}", problems.join("\n\n"));
}
