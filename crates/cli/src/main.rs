//! Play against a bot in the terminal, watch bots play, or let them play
//! many games.

mod person;
mod report;
mod seat;

use rules_core::*;
use rules_formats::Deck;
use seat::{bot, run, Seat};
use std::time::Instant;

const HELP: &str = "\
rules-cli                    watch two bots play one game
rules-cli play               play against a bot
rules-cli selfplay [GAMES]   let two bots play many games and report
rules-cli GAMES              short report: rules and random bots, for testing

Options
  --a BOT, --b BOT    the bots; --b is your opponent in `play`
  --deck NAME         deck of the first player (you, in `play`)
  --against NAME      deck of the second player, and of all others
  --players NUMBER    two to six players for `play` and watching
  --seed NUMBER       same seed, same game
  --json              print the selfplay report as JSON

NAME   red-green, white-black-blue, or a text file with lines such as `4 Ember Bolt`.
       Cards can be from the starter set or real ones, see docs/MAGIC_CARDS.md.
       Commander decks: commander-fliers, commander-life, commander-rot, commander-spells.
       A line `Commander` with `1 NAME` below it makes it a Commander game.
BOT    rules, random, or cmd:PROGRAM for your own bot in any language (docs/BOTS.md)
";

/// The decks that come with the program.
pub fn decks() -> Vec<(&'static str, Deck)> {
    let deck = |cards: &[(&str, u32)]| Deck {
        main: cards.iter().map(|(n, c)| (n.to_string(), *c)).collect(),
        ..Deck::default()
    };
    let mut all = vec![
        (
            "red-green",
            deck(&[
                ("Mountain", 16),
                ("Forest", 8),
                ("Ember Bolt", 4),
                ("Rushing Raider", 4),
                ("Forge Duelist", 4),
                ("Wildfire Burst", 4),
                ("Grove Mystic", 4),
                ("Timber Bear", 4),
                ("Trampling Boar", 4),
                ("Sudden Growth", 4),
                ("Iron Blade", 4),
            ]),
        ),
        (
            "white-black-blue",
            deck(&[
                ("Plains", 10),
                ("Swamp", 8),
                ("Island", 6),
                ("Dawn Recruit", 4),
                ("Banner Captain", 4),
                ("Lifebinder Acolyte", 4),
                ("Radiant Judgment", 2),
                ("Mist Drake", 4),
                ("Deny", 4),
                ("Deep Study", 3),
                ("Night Stalker", 4),
                ("Venomous Asp", 4),
                ("Grave Chorus", 3),
            ]),
        ),
    ];
    let bundled = rules_cards::DECKS.iter();
    all.extend(bundled.map(|(name, list)| (*name, list.parse().expect("bundled decks are valid"))));
    all
}

struct Options {
    a: String,
    b: String,
    deck: String,
    against: String,
    seed: Option<u64>,
    players: usize,
    json: bool,
    words: Vec<String>,
}

fn options() -> Result<Options, String> {
    let mut o = Options {
        a: "rules".into(),
        b: "rules".into(),
        deck: "red-green".into(),
        against: "white-black-blue".into(),
        seed: None,
        players: 2,
        json: false,
        words: vec![],
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--a" => o.a = value()?,
            "--b" => o.b = value()?,
            "--deck" => o.deck = value()?,
            "--against" => o.against = value()?,
            "--seed" => o.seed = Some(value()?.parse().map_err(|_| "--seed needs a number")?),
            "--players" => match value()?.parse() {
                Ok(n @ 2..=6) => o.players = n,
                _ => return Err("--players needs a number from 2 to 6".into()),
            },
            "--json" => o.json = true,
            x if x.starts_with("--") && x != "--help" => return Err(format!("unknown option {x}, see --help")),
            _ => o.words.push(arg),
        }
    }
    Ok(o)
}

fn find_deck(name: &str) -> Result<Deck, String> {
    let all = decks();
    let names: Vec<&str> = all.iter().map(|d| d.0).collect();
    let found = all.iter().find(|d| d.0 == name).map(|d| d.1.clone());
    if let Some(deck) = found {
        return Ok(deck);
    }
    let text = std::fs::read_to_string(name)
        .map_err(|_| format!("no deck or file {name:?}, the decks are: {}", names.join(", ")))?;
    let found = rules_formats::import(&text, &rules_cards::full_db());
    for note in &found.notes {
        println!("{name}: {note}");
    }
    Ok(found.deck)
}

fn one_game(o: &Options, person: bool) -> Result<(), String> {
    let db = rules_cards::full_db();
    let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let fresh = clock.map_or(0, |t| t.subsec_nanos() as u64);
    let seed = o.seed.unwrap_or(fresh);
    println!("Seed {seed}");
    let mut decks = vec![find_deck(&o.deck)?];
    decks.resize(o.players, find_deck(&o.against)?);
    let config = if decks.iter().any(|d| !d.commanders.is_empty()) {
        GameConfig::commander()
    } else {
        GameConfig::default()
    };
    let seat = |d: Deck| SeatCards {
        deck: d.main,
        commanders: d.commanders,
        sideboard: d.sideboard,
        attractions: d.attractions,
        stickers: d.stickers,
        drafted: d.drafted,
    };
    let seats: Vec<_> = decks.into_iter().map(seat).collect();
    let mut game = Game::with_seats(db.clone(), config, &seats, seed)?;
    let first = if person {
        Seat::Person(Default::default())
    } else {
        bot(&o.a, &db, seed)?
    };
    let mut seats = vec![first];
    for i in 1..o.players as u64 {
        seats.push(bot(&o.b, &db, seed + i)?);
    }
    let result = run(&mut game, &mut seats, 200_000, |g, events| {
        // The opening hands are not worth a line per card.
        let events = events
            .iter()
            .filter(|e| g.turn() > 0 || !matches!(e, Event::Drew { .. }));
        for line in events.filter_map(|e| g.describe_event(e)) {
            println!("{line}");
        }
    })?;
    if result.is_none() {
        println!("Stopped after 200000 decisions.");
    }
    Ok(())
}

fn main() {
    if let Err(e) = start() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn start() -> Result<(), String> {
    let o = options()?;
    let word = o.words.first().map(String::as_str);
    let selfplay = |a: &str, b: &str, games: u64| {
        let t = Instant::now();
        let r = report::selfplay(&rules_cards::starter_db(), a, b, games, o.seed.unwrap_or(0))?;
        if o.json {
            println!("{}", serde_json::to_string_pretty(&r).unwrap());
        } else {
            report::print(&r, t);
        }
        Ok(())
    };
    match word {
        None | Some("watch") => one_game(&o, false),
        Some("play") => one_game(&o, true),
        Some("selfplay") => {
            let games = o.words.get(1).map_or(Ok(400), |n| n.parse());
            selfplay(&o.a, &o.b, games.map_err(|_| "GAMES needs a number")?)
        }
        Some(n) if n.parse::<u64>().is_ok() => {
            let games = n.parse().unwrap();
            selfplay("rules", "random", games)?;
            selfplay("random", "random", games)
        }
        _ => {
            print!("{HELP}");
            Ok(())
        }
    }
}
