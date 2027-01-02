//! Plays the scenes in `crates/cards/tests/scenes`: small games written as
//! text, each with the state of the game it must lead to. The README there
//! says how they are written.
//!
//! - `SCENE=Hofri cargo test -p rules-cards --features magic --test rules \
//!   scenes -- --nocapture` plays the scenes with this in their title and
//!   tells what happens.
//! - `SCENES=/tmp/mine.txt` plays and tells the scenes of this file instead.
//! - `SCENES_WRITE=1` writes the states that the games lead to now into the
//!   files. Read what changed before you keep it.

use rules_core::*;
use std::fmt::Write as _;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::Arc;

const BASICS: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// A game in which words from a scene are turned into choices.
struct Scene {
    game: Game,
    told: String,
}

fn player(word: &str) -> Option<PlayerId> {
    ["A", "B", "C", "D"]
        .iter()
        .position(|p| *p == word)
        .map(|n| PlayerId(n as u8))
}

fn declaring(d: &Decision) -> bool {
    matches!(d.kind, DecisionKind::DeclareAttackers | DecisionKind::DeclareBlockers)
}

impl Scene {
    fn tell(&mut self, line: &str) {
        writeln!(self.told, "{line}").unwrap();
    }

    fn submit(&mut self, choice: &Choice) {
        let happened = self.game.submit(choice).map_err(|e| e.to_string());
        self.tell_all(happened);
    }

    fn tell_all(&mut self, happened: Result<Vec<Event>, String>) {
        match happened {
            Ok(events) => {
                for e in events {
                    let dull = matches!(
                        e,
                        Event::Tapped { .. } | Event::ManaAdded { .. } | Event::StepBegan { .. }
                    );
                    if let (false, Some(text)) = (dull, self.game.describe_event(&e)) {
                        self.tell(&format!("   . {text}"));
                    }
                }
            }
            Err(e) => self.stop(&e),
        }
    }

    /// The scene can't go on as it is written.
    fn stop(&mut self, why: &str) -> ! {
        self.ask_that();
        panic!("{why}\n{}", self.told);
    }

    fn options(&self) -> Vec<Choice> {
        self.game.decision().map_or(vec![], |d| d.options.clone())
    }

    fn has_priority(&self) -> bool {
        self.game.decision().is_some_and(|d| d.kind == DecisionKind::Priority)
    }

    /// Tells what is asked now.
    fn ask(&mut self) {
        if !self.has_priority() {
            self.ask_that();
        }
    }

    fn ask_that(&mut self) {
        let text = match self.game.decision() {
            None => format!("   game over: {:?}", self.game.result()),
            Some(d) => {
                let options: Vec<String> = d.options.iter().take(24).map(|c| self.game.describe(c)).collect();
                format!("   ? {}: {} [{}]", d.player, self.game.question(d), options.join(" | "))
            }
        };
        self.tell(&text);
    }

    fn pay(&mut self) {
        while self
            .game
            .decision()
            .is_some_and(|d| matches!(d.kind, DecisionKind::PayMana { .. }))
        {
            self.submit(&Choice::AutoPay);
        }
    }

    /// Whether this option is what the word says, to the letter.
    fn is(&self, option: &Choice, word: &str) -> bool {
        match option {
            Choice::Yes => word == "yes",
            Choice::No => word == "no",
            Choice::Done => word == "done",
            Choice::Number(n) => word == n.to_string(),
            Choice::Player(p) | Choice::Target(Target::Player(p)) => player(&word.to_uppercase()) == Some(*p),
            Choice::Object(o) | Choice::Target(Target::Object(o)) => self.game.name(*o).to_lowercase() == word,
            Choice::Word(w) => w.to_lowercase() == word,
            _ => false,
        }
    }

    fn answer(&mut self, answer: &str) {
        self.pay();
        let answer = answer.trim();
        if answer.is_empty() {
            return;
        }
        let options = self.options();
        let word = answer.to_lowercase();
        let found = match answer.strip_prefix('#') {
            Some(n) => options.get(n.parse::<usize>().expect("a number")),
            None => options.iter().find(|c| self.is(c, &word)).or_else(|| {
                let part = |c: &&Choice| word.len() > 1 && self.game.describe(c).to_lowercase().contains(&word);
                options.iter().find(part)
            }),
        };
        match found {
            Some(c) => self.submit(c),
            None => self.stop(&format!("no answer {answer:?}")),
        }
        self.pay();
    }

    /// The ways to cast or play a card with this name, or to use something.
    fn ways(&self, name: &str, cast: bool) -> Vec<Choice> {
        let game = &self.game;
        let is = |o: &ObjectId| game.name(*o) == name;
        // A face-down card has no name here, but whoever may play it or turn it
        // up knows it.
        let says = |c: &Choice, verbs: [&str; 2]| {
            let text = game.describe(c);
            verbs.iter().any(|v| text.starts_with(&format!("{v} {name} #")))
        };
        let of = |c: &Choice| match c {
            Choice::Cast(o) | Choice::PlayLand(o) => cast && (is(o) || says(c, ["Cast", "Play"])),
            Choice::CastAs {
                object, name: n, by, ..
            } => cast && (n == name || is(object) || *by == name),
            Choice::PlayLandAs { object, name: n, .. } => cast && (n == name || is(object)),
            _ if !cast && says(c, ["Turn"; 2]) => true,
            Choice::Activate { object, .. } | Choice::Special { object, .. } => !cast && is(object),
            Choice::TapForMana { object, .. } => !cast && is(object) && !BASICS.contains(&name),
            _ => false,
        };
        self.options().into_iter().filter(of).collect()
    }

    /// The ways to attack with this creature.
    fn attacks(&self, name: &str, whom: &str) -> Option<Choice> {
        let with = |c: &Choice| match c {
            Choice::Attack { attacker, defender } if self.game.name(*attacker) == name => match defender {
                _ if whom.is_empty() => true,
                Target::Player(p) => player(whom) == Some(*p),
                Target::Object(o) => self.game.name(*o) == whom,
            },
            _ => false,
        };
        self.options().into_iter().find(with)
    }

    fn blocks(&self, by: &str, of: &str) -> Option<Choice> {
        let with = |c: &Choice| {
            matches!(c, Choice::Block { blocker, attacker }
                if self.game.name(*blocker) == by && self.game.name(*attacker) == of)
        };
        self.options().into_iter().find(with)
    }

    /// This must not be possible.
    fn not(&mut self, line: &str) {
        let (command, what) = line.split_once(' ').expect("what can't be done");
        let (name, whom) = what.split_once(" > ").unwrap_or((what, ""));
        let can = match command {
            "c" | "a" if !self.has_priority() => self.stop("something else is asked"),
            "c" | "a" => !self.ways(what, command == "c").is_empty(),
            "atk" => {
                self.until(self.game.turn(), "attackers");
                self.attacks(name, whom).is_some()
            }
            "blk" => {
                self.until(self.game.turn(), "blockers");
                self.blocks(name, whom).is_some()
            }
            _ => self.stop(&format!("what is {command:?}?")),
        };
        if can {
            self.stop("but it is possible");
        }
    }

    /// Casts or plays a card, or uses an ability of something.
    fn act(&mut self, what: &str, cast: bool) {
        let (name, answers) = what.split_once(" : ").unwrap_or((what, ""));
        let (name, nth) = match name.split_once(" #") {
            Some((n, k)) => (n.trim(), k.trim().parse::<usize>().expect("a number")),
            None => (name.trim(), 0),
        };
        for _ in 0..4 {
            if let Some(c) = self.ways(name, cast).into_iter().nth(nth) {
                self.submit(&c);
                self.pay();
                for a in answers.split(" | ").filter(|a| !a.trim().is_empty()) {
                    if self.has_priority() {
                        self.stop(&format!("nothing is asked, so {a:?} is no answer"));
                    }
                    self.answer(a);
                }
                return self.ask();
            }
            // The other player may have priority.
            let before = (self.game.stack().len(), self.game.step());
            if !self.has_priority() {
                break;
            }
            self.submit(&Choice::Pass);
            if before != (self.game.stack().len(), self.game.step()) {
                break;
            }
        }
        self.stop(&format!("can't find {name}"));
    }

    fn resolve(&mut self, all: bool) {
        let height = self.game.stack().len();
        for _ in 0..200 {
            self.pay();
            let now = self.game.stack().len();
            if !self.has_priority() || now == 0 || !all && now < height {
                break;
            }
            self.submit(&Choice::Pass);
        }
        self.ask();
    }

    /// Resolves everything, with the first answer to every question.
    fn finish(&mut self) {
        for _ in 0..300 {
            self.pay();
            if self.game.decision().is_none() || self.has_priority() && self.game.stack().is_empty() {
                break;
            }
            if self.has_priority() {
                self.submit(&Choice::Pass);
            } else {
                self.ask();
                self.submit(&self.options()[0].clone());
            }
        }
    }

    /// Lets time pass up to this step, where nobody attacks or blocks.
    fn until(&mut self, turn: u32, step: &str) {
        for _ in 0..3000 {
            let Some(d) = self.game.decision().cloned() else { break };
            let now = format!("{:?}", self.game.step()).to_lowercase();
            let there = match step {
                "end" => now == "end",
                "combat" => now == "begincombat",
                _ => now.contains(step),
            };
            let stops = self.has_priority() || step.contains("attackers") || step.contains("blockers");
            if self.game.turn() >= turn && there && stops {
                break;
            }
            if self.game.turn() > turn {
                self.stop("too late");
            }
            let choice = match d.kind {
                DecisionKind::Priority => Choice::Pass,
                _ if declaring(&d) && d.options.contains(&Choice::Done) => Choice::Done,
                _ => {
                    self.ask();
                    d.options[0].clone()
                }
            };
            self.submit(&choice);
        }
        self.ask();
    }

    fn done_declaring(&mut self) {
        let more = self
            .game
            .decision()
            .is_some_and(|d| declaring(d) && d.options.contains(&Choice::Done));
        if more {
            self.submit(&Choice::Done);
        }
        self.ask();
    }

    fn attack(&mut self, all: &str) {
        self.until(self.game.turn(), "attackers");
        for who in all.split(" | ") {
            let (who, whom) = who.split_once(" > ").unwrap_or((who, ""));
            for name in who.split(';').map(str::trim).filter(|n| !n.is_empty()) {
                match self.attacks(name, whom) {
                    Some(c) => self.submit(&c),
                    None => self.stop(&format!("{name} can't attack {whom}")),
                }
            }
        }
        self.done_declaring();
    }

    fn block(&mut self, pairs: &str) {
        self.until(self.game.turn(), "blockers");
        for pair in pairs.split(';').map(str::trim).filter(|n| !n.is_empty()) {
            let (by, of) = pair.split_once(" > ").expect("blocker > attacker");
            match self.blocks(by, of) {
                Some(c) => self.submit(&c),
                None => self.stop(&format!("{by} can't block {of}")),
            }
        }
        self.done_declaring();
    }

    fn play(&mut self, line: &str) {
        self.tell(&format!("> {line}"));
        let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
        match command {
            "c" => self.act(rest, true),
            "a" => self.act(rest, false),
            "cr" | "ar" => {
                self.act(rest, command == "cr");
                if self.has_priority() {
                    self.resolve(true);
                }
            }
            "x" => {
                rest.split(" | ").for_each(|a| self.answer(a));
                self.ask();
            }
            "r" => self.resolve(true),
            "r1" => self.resolve(false),
            "f" => self.finish(),
            "p" => {
                self.submit(&Choice::Pass);
                self.ask();
            }
            "t" => {
                let (turn, step) = rest.split_once(' ').unwrap_or((rest, "precombatmain"));
                self.until(turn.parse().expect("a turn"), step);
            }
            "atk" => self.attack(rest),
            "blk" => self.block(rest),
            "not" => self.not(rest),
            "leave" => {
                let happened = self.game.concede(player(rest).expect("a player"));
                self.tell_all(happened);
                self.ask();
            }
            _ => self.stop(&format!("what is {command:?}?")),
        }
    }

    /// The whole game in a few lines, without the basic lands.
    fn state(&self) -> Vec<String> {
        let g = &self.game;
        let names = |ids: &[ObjectId]| {
            let mut runs: Vec<(String, usize)> = vec![];
            for name in ids.iter().map(|o| g.name(*o).to_string()) {
                match runs.last_mut() {
                    Some((last, n)) if *last == name => *n += 1,
                    _ => runs.push((name, 1)),
                }
            }
            let words = runs
                .into_iter()
                .map(|(name, n)| if n > 1 { format!("{n} {name}") } else { name });
            words.collect::<Vec<_>>().join(", ")
        };
        let mut lines = vec![format!("turn {}, {:?}, {}", g.turn(), g.step(), g.active_player())];
        for p in g.players() {
            let mut line = format!("{}: {} life", p.id, p.life);
            for (kind, n) in &p.counters {
                write!(line, ", {n} {kind}").unwrap();
            }
            write!(line, ", {} cards in library", p.library.len()).unwrap();
            lines.push(line);
            for (zone, ids) in [("hand", &p.hand), ("graveyard", &p.graveyard), ("command", &p.command)] {
                if !ids.is_empty() {
                    lines.push(format!("  {zone}: {}", names(ids)));
                }
            }
            if p.mana.total() > 0 {
                lines.push(format!("  mana: {}", p.mana));
            }
            let mine = |o: &&ObjectId| g.controller(**o) == Some(p.id);
            let all: Vec<ObjectId> = g.battlefield().iter().filter(mine).copied().collect();
            let (lands, others): (Vec<_>, Vec<_>) = all
                .into_iter()
                .partition(|o| BASICS.contains(&&*g.name(*o)) && g.object(*o).unwrap().counters.is_empty());
            let free = lands.iter().filter(|o| !g.object(**o).unwrap().tapped).count();
            lines.push(format!("  {free} of {} basic lands untapped", lands.len()));
            lines.extend(others.iter().map(|o| format!("  {}", self.permanent(*o, p.id))));
        }
        if !g.exile().is_empty() {
            lines.push(format!("exile: {}", names(g.exile())));
        }
        let stack: Vec<ObjectId> = g.stack().iter().map(|i| i.id).collect();
        if !stack.is_empty() {
            lines.push(format!("stack: {}", names(&stack)));
        }
        if let Some(result) = g.result() {
            lines.push(format!("over: {result:?}"));
        }
        lines
    }

    fn permanent(&self, id: ObjectId, controller: PlayerId) -> String {
        let (o, c) = (self.game.object(id).unwrap(), self.game.characteristics(id).unwrap());
        let mut line = self.game.name(id).to_string();
        if let (Some(power), Some(toughness)) = (c.power, c.toughness) {
            write!(line, " {power}/{toughness}").unwrap();
        }
        let colors: Vec<String> = c.colors.iter().map(|c| format!("{c:?}")).collect();
        let kinds = c
            .types
            .iter()
            .map(|t| format!("{t:?}"))
            .chain(c.subtypes.iter().cloned());
        write!(
            line,
            " [{}]",
            colors.into_iter().chain(kinds).collect::<Vec<_>>().join(" ")
        )
        .unwrap();
        let keywords: Vec<&str> = c.keywords.iter().map(|k| k.name()).collect();
        if !keywords.is_empty() {
            write!(line, " {}", keywords.join(", ")).unwrap();
        }
        for (kind, n) in &o.counters {
            write!(line, ", {n} {kind}").unwrap();
        }
        for (so, word) in [(o.tapped, "tapped"), (o.token, "token")] {
            if so {
                write!(line, ", {word}").unwrap();
            }
        }
        if let Some(to) = o.attached_to {
            write!(line, ", on {}", self.game.name(to)).unwrap();
        }
        if let Some(to) = o.on_player {
            write!(line, ", on {to}").unwrap();
        }
        if o.owner != controller {
            write!(line, ", owned by {}", o.owner).unwrap();
        }
        line
    }
}

/// How the game begins.
struct Start {
    seats: Vec<SeatSetup>,
    seed: u64,
    bare: bool,
    commander: bool,
}

impl Start {
    fn new() -> Self {
        let mut start = Start {
            seats: vec![],
            seed: 1,
            bare: false,
            commander: false,
        };
        start.seat(1);
        start
    }

    fn seat(&mut self, n: usize) -> &mut SeatSetup {
        while self.seats.len() <= n {
            self.seats.push(SeatSetup {
                library: vec!["Wastes".into(); 30],
                ..Default::default()
            });
        }
        &mut self.seats[n]
    }

    /// Whether the line was about the beginning.
    fn read(&mut self, line: &str) -> bool {
        if let Some((key, rest)) = line.split_once(": ").filter(|(k, _)| k.len() <= 2) {
            if let Some(p) = player(&key[..1]) {
                let list = rest.split(';').map(|x| x.trim().to_string()).filter(|x| !x.is_empty());
                let list: Vec<String> = list.collect();
                let seat = self.seat(p.0 as usize);
                match &key[1..] {
                    "" => seat.battlefield = list,
                    "h" => seat.hand = list,
                    "g" => seat.graveyard = list,
                    "l" => drop(seat.library.splice(0..0, list)),
                    "s" => seat.sideboard = list,
                    "a" => seat.attractions = list,
                    "k" => seat.stickers = list,
                    "c" => seat.commanders = list,
                    "n" => seat.life = Some(rest.trim().parse().expect("a number")),
                    other => panic!("what is {other:?}?"),
                }
                return true;
            }
        }
        match line.split_once(' ').unwrap_or((line, "")) {
            ("players", n) => drop(self.seat(n.parse::<usize>().expect("a number") - 1)),
            ("seed", n) => self.seed = n.parse().expect("a number"),
            ("bare", _) => self.bare = true,
            ("whole", _) => self.commander = true,
            _ => return false,
        }
        true
    }

    fn begin(mut self, db: &Arc<CardDb>) -> Scene {
        if !self.bare {
            for seat in &mut self.seats {
                let lands = BASICS.iter().flat_map(|b| vec![b.to_string(); 8]);
                seat.battlefield = lands.chain(seat.battlefield.drain(..)).collect();
            }
        }
        let commander = self.commander || self.seats.iter().any(|s| !s.commanders.is_empty());
        let config = if commander {
            GameConfig::commander()
        } else {
            GameConfig::default()
        };
        let mut game = Game::from_position(db.clone(), config, &self.seats, self.seed).unwrap();
        game.take_events();
        let mut scene = Scene {
            game,
            told: String::new(),
        };
        scene.ask();
        scene
    }
}

/// Plays one scene. Gives it back with the states it led to, and what it told.
fn play(db: &Arc<CardDb>, text: &str) -> (String, String) {
    let mut start = Some(Start::new());
    let mut scene: Option<Scene> = None;
    let mut out = String::new();
    for line in text.lines().filter(|l| !l.starts_with("| ")) {
        out.push_str(line);
        out.push('\n');
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") || start.as_mut().is_some_and(|s| s.read(line)) {
            continue;
        }
        let scene = scene.get_or_insert_with(|| start.take().unwrap().begin(db));
        if line == "s" {
            for l in scene.state() {
                writeln!(out, "| {l}").unwrap();
                scene.tell(&format!("   {l}"));
            }
        } else {
            scene.play(line);
        }
    }
    (out, scene.map_or(String::new(), |s| s.told))
}

fn files() -> Vec<PathBuf> {
    if let Some(file) = std::env::var_os("SCENES") {
        return vec![file.into()];
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/scenes");
    let all = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path());
    let mut all: Vec<PathBuf> = all.filter(|p| p.extension().is_some_and(|e| e == "txt")).collect();
    all.sort();
    all
}

#[test]
fn scenes_lead_where_they_should() {
    let db = rules_cards::full_db();
    let only = std::env::var("SCENE").ok();
    let write = std::env::var("SCENES_WRITE").is_ok();
    let new = std::env::var_os("SCENES").is_some();
    let tell = only.is_some() || new;
    let check = |path: &PathBuf| {
        let text = std::fs::read_to_string(path).unwrap();
        let mut played = String::new();
        let mut wrong = vec![];
        for (n, scene) in text.split("\n== ").enumerate() {
            let scene = if n == 0 {
                scene.to_string()
            } else {
                format!("== {scene}\n")
            };
            let scene = scene.trim_end().to_string() + "\n";
            let (title, body) = scene.split_once('\n').unwrap();
            let Some(name) = title.strip_prefix("== ") else {
                played.push_str(&scene);
                continue;
            };
            if only.as_ref().is_some_and(|o| !name.contains(&**o)) {
                continue;
            }
            // First of all, so that it stands above the message if it can't be played.
            if tell {
                println!("== {name}");
            }
            match catch_unwind(AssertUnwindSafe(|| play(&db, body))) {
                Ok((now, told)) => {
                    if tell {
                        println!("{told}");
                    }
                    if now != body && !new {
                        let differs = now.lines().zip(body.lines()).find(|(a, b)| a != b);
                        let (a, b) = differs.unwrap_or(("more or fewer lines", ""));
                        wrong.push(format!("{name}:\n    now    {a}\n    before {b}"));
                    }
                    write!(played, "\n== {name}\n{now}").unwrap();
                }
                Err(_) => {
                    wrong.push(format!("{name}: can't be played"));
                    write!(played, "\n== {name}\n{body}").unwrap();
                }
            }
        }
        if write && only.is_none() {
            std::fs::write(path, played.trim_start()).unwrap();
        }
        wrong
    };
    let files = files();
    let wrong: Vec<String> = std::thread::scope(|s| {
        let all: Vec<_> = files.iter().map(|f| s.spawn(|| check(f))).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    let report = format!("{} scenes differ:\n{}", wrong.len(), wrong.join("\n"));
    assert!(wrong.is_empty() || write || new, "{report}");
    println!("{report}");
}
