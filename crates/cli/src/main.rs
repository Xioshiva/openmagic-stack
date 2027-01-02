//! Play against a bot in the terminal, watch bots play, or let them play
//! many games.

mod person;
mod report;
mod seat;

use rules_core::*;
use rules_formats::{Deck, DeckRules, Format};
use seat::{bot, run, Seat};
use std::time::Instant;

const HELP: &str = "\
rules-cli                    watch two bots play one game
rules-cli play               play against a bot
rules-cli selfplay [GAMES]   let two bots play many games and report
rules-cli GAMES              short report: rules and random bots, for testing
rules-cli formats            list the formats and the decks for each

Options
  --a BOT, --b BOT    the bots; --b is your opponent in `play`
  --deck NAME         deck of the first player (you, in `play`)
  --against NAME      deck of the second player, and of all others
  --format ID         check the decks for a format and use its numbers, such as its
                      starting life. Without --deck, its own decks play
                      (in `selfplay` every deck that isn't named against every other)
  --players NUMBER    two to six players for `play` and watching
  --seed NUMBER       same seed, same game
  --json              print the selfplay report as JSON

NAME   red-green, white-black-blue, or a text file with lines such as `4 Ember Bolt`.
       Cards can be from the starter set or real ones, see docs/MAGIC_CARDS.md.
       Commander decks: commander-fliers, commander-life, commander-rot, commander-spells.
       A line `Commander` with `1 NAME` below it makes it a Commander game.
       `rules-cli formats` names more decks.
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
    deck: Option<String>,
    against: Option<String>,
    format: Option<String>,
    seed: Option<u64>,
    players: usize,
    json: bool,
    words: Vec<String>,
}

fn options() -> Result<Options, String> {
    let mut o = Options {
        a: "rules".into(),
        b: "rules".into(),
        deck: None,
        against: None,
        format: None,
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
            "--deck" => o.deck = Some(value()?),
            "--against" => o.against = Some(value()?),
            "--format" => o.format = Some(value()?),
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

fn formats() -> Vec<DeckRules> {
    rules_formats::formats(rules_cards::MAGIC_FORMATS, rules_cards::MAGIC_POOLS).expect("the formats are valid")
}

/// Names of the decks that fit a format.
fn decks_for(format: &DeckRules, db: &CardDb) -> Vec<&'static str> {
    let mut all = decks();
    all.retain(|(_, deck)| format.commander != deck.commanders.is_empty() && format.check(deck, db).is_empty());
    let ready = format.ready_decks(rules_cards::MAGIC_DECKS, db);
    all.iter().map(|d| d.0).chain(ready.iter().map(|d| d.0)).collect()
}

fn find_deck(name: &str, db: &CardDb) -> Result<Deck, String> {
    let all = decks();
    let names: Vec<&str> = all.iter().map(|d| d.0).collect();
    let found = all.iter().find(|d| d.0 == name).map(|d| d.1.clone());
    if let Some(deck) = found {
        return Ok(deck);
    }
    let ready = rules_formats::ready_decks(rules_cards::MAGIC_DECKS);
    if let Some((_, list)) = ready.iter().find(|d| d.0 == name) {
        return list.parse();
    }
    let text = std::fs::read_to_string(name).map_err(|_| {
        let names = names.join(", ");
        format!("no deck or file {name:?}, the decks are: {names} and those of `rules-cli formats`")
    })?;
    let found = rules_formats::import(&text, db);
    for note in &found.notes {
        eprintln!("{name}: {note}");
    }
    Ok(found.deck)
}

/// What the format finds wrong with the decks and the number of players.
fn check(format: &DeckRules, decks: &[(String, Deck)], players: usize, db: &CardDb) -> Result<(), String> {
    let mut wrong = vec![];
    if !format.players().contains(&players) {
        let (from, to) = format.players().into_inner();
        wrong.push(format!("{} is for {from} to {to} players", format.name()));
    }
    for (name, deck) in decks {
        let found = format.check(deck, db).into_iter();
        wrong.extend(found.map(|p| format!("{name}: {}", p.message)));
    }
    if wrong.is_empty() {
        return Ok(());
    }
    Err(wrong.join("\n"))
}

fn find_format(o: &Options) -> Result<Option<DeckRules>, String> {
    let Some(id) = &o.format else { return Ok(None) };
    let found = formats().into_iter().find(|f| f.id() == id);
    let found = found.ok_or_else(|| format!("no format {id:?}, see `rules-cli formats`"));
    found.map(Some)
}

/// The numbers of the format, or else those that fit the decks.
fn config<'a>(format: &Option<DeckRules>, mut decks: impl Iterator<Item = &'a Deck>) -> GameConfig {
    match format {
        Some(f) => f.config(),
        None if decks.any(|d| !d.commanders.is_empty()) => GameConfig::commander(),
        None => GameConfig::default(),
    }
}

fn seat(d: &Deck) -> SeatCards {
    let d = d.clone();
    SeatCards {
        deck: d.main,
        commanders: d.commanders,
        sideboard: d.sideboard,
        attractions: d.attractions,
        stickers: d.stickers,
        drafted: d.drafted,
    }
}

/// Lets two bots play many games with the decks of the options.
fn many_games(o: &Options, games: u64) -> Result<report::Report, String> {
    let first_seed = o.seed.unwrap_or(0);
    if o.players != 2 {
        return Err("selfplay is for two players".into());
    }
    if o.deck.is_none() && o.against.is_none() && o.format.is_none() {
        let all = report::Match::with_all_decks();
        return report::selfplay(&rules_cards::starter_db(), &all, &o.a, &o.b, games, first_seed);
    }
    let db = rules_cards::full_db();
    let format = find_format(o)?;
    let own = match &format {
        Some(f) => decks_for(f, &db),
        None => vec!["red-green", "white-black-blue"],
    };
    let named = |name: &Option<String>| -> Result<Vec<(String, Deck)>, String> {
        let names = match name {
            Some(n) => vec![n.as_str()],
            None => own.clone(),
        };
        let all = names.into_iter().map(|n| Ok((n.to_string(), find_deck(n, &db)?)));
        all.collect()
    };
    let decks = [named(&o.deck)?, named(&o.against)?];
    if decks.iter().any(Vec::is_empty) {
        return Err("this format has no decks, choose some with --deck and --against".into());
    }
    if let Some(f) = &format {
        decks.iter().try_for_each(|d| check(f, d, 2, &db))?;
    }
    let config = config(&format, decks.iter().flatten().map(|d| &d.1));
    report::selfplay(&db, &report::Match { decks, config }, &o.a, &o.b, games, first_seed)
}

fn one_game(o: &Options, person: bool) -> Result<(), String> {
    let db = rules_cards::full_db();
    let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let fresh = clock.map_or(0, |t| t.subsec_nanos() as u64);
    let seed = o.seed.unwrap_or(fresh);
    println!("Seed {seed}");
    let format = find_format(o)?;
    let own = match &format {
        Some(f) => decks_for(f, &db),
        None => vec!["red-green", "white-black-blue"],
    };
    let named = |name: &Option<String>, i: usize| -> Result<(String, Deck), String> {
        let other = own.get(i).or(own.first()).map(|n| n.to_string());
        let name = name
            .clone()
            .or(other)
            .ok_or("this format has no decks, choose some with --deck and --against")?;
        let deck = find_deck(&name, &db)?;
        Ok((name, deck))
    };
    let chosen = [named(&o.deck, 0)?, named(&o.against, 1)?];
    if let Some(f) = &format {
        check(f, &chosen, o.players, &db)?;
    }
    let [(_, first), (_, others)] = chosen;
    let mut decks = vec![first];
    decks.resize(o.players, others);
    let config = config(&format, decks.iter());
    let seats: Vec<_> = decks.iter().map(seat).collect();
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
    let selfplay = |o: &Options, games: u64| {
        let t = Instant::now();
        let r = many_games(o, games)?;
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
        Some("formats") => {
            let db = rules_cards::full_db();
            for f in formats() {
                println!("{}: {}", f.id(), f.name());
                for name in decks_for(&f, &db) {
                    println!("    {name}");
                }
            }
            Ok(())
        }
        Some("selfplay") => {
            let games = o.words.get(1).map_or(Ok(400), |n| n.parse());
            selfplay(&o, games.map_err(|_| "GAMES needs a number")?)
        }
        Some(n) if n.parse::<u64>().is_ok() => {
            let games = n.parse().unwrap();
            let mut o = o;
            o.b = "random".into();
            for a in ["rules", "random"] {
                o.a = a.into();
                selfplay(&o, games)?;
            }
            Ok(())
        }
        _ => {
            print!("{HELP}");
            Ok(())
        }
    }
}
