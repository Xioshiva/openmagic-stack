//! Reads deck lists as other programs and websites write them.

use crate::{commanders, Deck};
use rules_core::{name_and_lights, CardDb, CardDef, CardType, Color};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

/// A deck list from somewhere else, read by [`import`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Import {
    /// With the names that the cards have here. Unknown cards are in it as well,
    /// so that the check of a format finds them.
    pub deck: Deck,
    /// The same deck in the plain text form that [`Deck`] reads.
    pub list: String,
    /// What the deck is called, if the list says so.
    pub name: Option<String>,
    /// Cards that are not in the database, as the list writes them.
    pub unknown: Vec<String>,
    /// For people: what was guessed and what was left out.
    pub notes: Vec<String>,
}

/// No list has longer lines, even with many tags. A whole web page in one line
/// would take minutes, because remarks are taken off one by one.
const LONGEST_LINE: usize = 1000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    Main,
    Side,
    Commander,
    Companion,
    /// Maybeboards, tokens and the like.
    Out,
}

enum Heading {
    Part(Part),
    /// A kind of card, such as "Creatures". The part stays the same.
    Kind,
    About,
}

/// Reads a list with set codes, collector numbers, foil marks, categories and
/// headings, as Moxfield, Archidekt, MTGTop8, MTGGoldfish, Deckstats, TappedOut,
/// Arena and Magic Online write them. Names may differ in accents, capitals and
/// in how the faces of a card are joined.
///
/// Lists often don't say which card is the commander. If there are 100 cards, it
/// looks for the one that can be meant.
pub fn import(text: &str, db: &CardDb) -> Import {
    let mut reader = Reader {
        names: Names::new(db),
        entries: vec![],
        left_out: 0,
        out: Import::default(),
    };
    reader.read(text);
    reader.finish()
}

/// Finds cards by a name that may be written in another way.
struct Names<'a> {
    db: &'a CardDb,
    by_key: HashMap<String, &'a str>,
}

impl<'a> Names<'a> {
    fn new(db: &'a CardDb) -> Self {
        let mut by_key = HashMap::new();
        let cards: Vec<&str> = db.names().filter(|(id, _)| !db.is_token(*id)).map(|(_, n)| n).collect();
        for name in &cards {
            by_key.insert(key(name), *name);
        }
        // Many lists have only the first half.
        for name in cards {
            if let Some((front, _)) = name.split_once(" // ") {
                by_key.entry(key(front)).or_insert(name);
            }
        }
        Names { db, by_key }
    }

    fn find(&self, name: &str) -> Option<&'a str> {
        let whole = key(name);
        let find = |k: &str| self.by_key.get(k).copied();
        // Arena marks cards that it changed with "A-".
        let plain = whole.strip_prefix("a-").unwrap_or(&whole);
        find(&whole)
            .or_else(|| find(plain))
            .or_else(|| find(plain.split_once('/')?.0))
    }

    fn read(&self, name: &str) -> Option<&'a CardDef> {
        self.db.read(self.db.find(name)?).ok().map(|c| &**c)
    }

    fn is_token(&self, name: &str) -> bool {
        self.db.find(name).is_some_and(|id| self.db.is_token(id))
    }
}

/// What is left of a name without everything that programs write differently.
pub(crate) fn key(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        match c {
            '/' | ' ' | '\u{a0}' => {
                // " // ", "/" and "//" are the same, and so is any space.
                let last = out.chars().last();
                if c == '/' {
                    out.truncate(out.trim_end_matches([' ', '/']).len());
                    out.push('/');
                } else if !matches!(last, None | Some(' ' | '/')) {
                    out.push(' ');
                }
            }
            '’' | '‘' | '`' | '´' => out.push('\''),
            '“' | '”' => out.push('"'),
            '–' | '—' | '−' | '‐' | '‑' => out.push('-'),
            '꞉' => out.push(':'),
            'Æ' | 'æ' => out.push_str("ae"),
            _ => out.extend(c.to_lowercase().map(without_accent)),
        }
    }
    out.truncate(out.trim_end().len());
    out
}

fn without_accent(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' | 'ē' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'ī' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => 'o',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' => 'u',
        'ý' | 'ÿ' => 'y',
        c => c,
    }
}

fn heading(line: &str) -> Option<Heading> {
    let line = line.trim_matches(|c: char| c.is_whitespace() || "/#-=*:".contains(c));
    // "Creatures (24)", "Lands [20]", "Sideboard: 15"
    let end = line.trim_end_matches(|c: char| c.is_ascii_digit() || " ()[]:".contains(c));
    Some(match end.to_lowercase().as_str() {
        "deck" | "main" | "main deck" | "maindeck" | "mainboard" | "main board" => Heading::Part(Part::Main),
        "side" | "sideboard" | "side board" => Heading::Part(Part::Side),
        "commander" | "commanders" | "command zone" => Heading::Part(Part::Commander),
        "companion" | "companions" => Heading::Part(Part::Companion),
        "maybeboard" | "maybe board" | "maybe" | "considering" | "acquireboard" | "wishlist" | "token" | "tokens"
        | "tokens & extras" => Heading::Part(Part::Out),
        "about" => Heading::About,
        // Cards of these two are told apart by what they are.
        "attraction" | "attractions" | "sticker" | "stickers" => Heading::Kind,
        "creature"
        | "creatures"
        | "land"
        | "lands"
        | "instant"
        | "instants"
        | "sorcery"
        | "sorceries"
        | "artifact"
        | "artifacts"
        | "enchantment"
        | "enchantments"
        | "planeswalker"
        | "planeswalkers"
        | "battle"
        | "battles"
        | "spell"
        | "spells"
        | "other spells"
        | "instants and sorceries"
        | "instants and sorc."
        | "other" => Heading::Kind,
        _ => return None,
    })
}

/// "4", "4x" or "4 x" and what follows.
fn counted(line: &str) -> (Option<u32>, &str) {
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (number, rest) = line.split_at(digits);
    let Ok(number) = number.parse() else {
        return (None, line);
    };
    let sign = rest.trim_start().strip_prefix(['x', 'X', '×']);
    let rest = sign.filter(|r| r.starts_with(char::is_whitespace)).unwrap_or(rest);
    if !rest.starts_with(char::is_whitespace) {
        return (None, line);
    }
    (Some(number), rest.trim_start())
}

/// Takes one remark off the end, such as "(M21) 123", "*F*" or "[Ramp]".
/// Returns what is left and the remark.
fn without_remark(text: &str) -> Option<(&str, &str)> {
    let text = text.trim_end();
    // Tags come last and can have spaces in them.
    if let Some(at) = text.find(" #") {
        return Some((text[..at].trim_end(), &text[at + 1..]));
    }
    let pair = |open: char, close: char| {
        let inner = text.strip_suffix(close)?;
        inner.rfind(open)
    };
    let set = || {
        // A collector number can follow: "(PLST) MH2-123".
        let (before, number) = text.rsplit_once(' ')?;
        let before = before.trim_end();
        let is_set = before.ends_with(')') && number.chars().any(|c| c.is_ascii_digit());
        before.rfind('(').filter(|_| is_set)
    };
    let at = [('(', ')'), ('[', ']'), ('<', '>'), ('*', '*'), ('^', '^')]
        .into_iter()
        .find_map(|(open, close)| pair(open, close))
        .or_else(set)?;
    Some((text[..at].trim_end(), &text[at..])).filter(|(rest, _)| !rest.is_empty())
}

/// Which part a remark puts the card into.
fn part_of(remark: &str) -> Option<Part> {
    let remark = remark.to_lowercase();
    if remark.starts_with('#') {
        // Deckstats: "1 Name # !Commander"
        return remark.contains("!commander").then_some(Part::Commander);
    }
    if remark == "*cmdr*" {
        return Some(Part::Commander);
    }
    // Archidekt: "[Maybeboard{noDeck}{noPrice},Ramp]", the first one counts.
    let first = remark.strip_prefix('[')?.trim_end_matches(']').split(',').next()?;
    if first.contains("{nodeck}") {
        return Some(Part::Out);
    }
    match heading(first.split('{').next()?)? {
        Heading::Part(part) => Some(part),
        _ => None,
    }
}

struct Entry {
    part: Part,
    name: String,
    count: u32,
    /// Lines are in groups with empty lines between them.
    group: usize,
}

struct Reader<'a> {
    names: Names<'a>,
    entries: Vec<Entry>,
    left_out: u64,
    out: Import,
}

impl Reader<'_> {
    fn note(&mut self, text: String) {
        self.out.notes.push(text);
    }

    fn left_out_line(&mut self, line: &str) {
        let short: String = line.chars().take(60).collect();
        self.note(format!("this line is not a card and was left out: {short}"));
    }

    fn read(&mut self, text: &str) {
        let mut part = Part::Main;
        let mut group = 0;
        let mut about = false;
        let mut headings = false;
        for line in text.lines() {
            let line = line.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
            if line.is_empty() {
                let last = self.entries.last();
                if last.is_some_and(|e| e.group == group) {
                    group += 1;
                    // Not every list says where the deck begins.
                    if matches!(part, Part::Commander | Part::Companion) {
                        part = Part::Main;
                    }
                }
                about = false;
                continue;
            }
            if about {
                if let Some(name) = line.strip_prefix("Name ") {
                    self.out.name = Some(name.trim().to_string());
                }
                continue;
            }
            if line.len() > LONGEST_LINE {
                self.left_out_line(line);
                continue;
            }
            let (count, rest) = counted(line);
            let side = || line.get(..3).filter(|s| s.eq_ignore_ascii_case("sb:"));
            let found = match side() {
                Some(_) => {
                    headings = true;
                    let (count, rest) = counted(line[3..].trim_start());
                    Some((Part::Side, count.unwrap_or(1), rest))
                }
                None => count.map(|n| (part, n, rest)),
            };
            // "24 LANDS" is a heading as well.
            let known = self.names.find(rest).is_some();
            if let Some(h) = heading(rest).filter(|_| !known) {
                headings = true;
                match h {
                    Heading::Part(p) => part = p,
                    Heading::Kind if matches!(part, Part::Commander | Part::Companion) => part = Part::Main,
                    Heading::Kind => {}
                    Heading::About => about = true,
                }
                continue;
            }
            if let Some((part, count, rest)) = found {
                self.card(part, count, rest, group);
            } else if line.starts_with("//") || line.starts_with('#') {
                continue;
            } else if self.known(line).is_some() {
                self.card(part, 1, line, group);
            } else if line.ends_with(')') && line.contains(" (") {
                // A category of one's own, with the number of its cards.
                headings = true;
                if matches!(part, Part::Commander | Part::Companion) {
                    part = Part::Main;
                }
            } else {
                self.left_out_line(line);
            }
        }
        if !headings {
            self.sideboard_after_gap();
        }
    }

    /// The card's name here and the remarks after it, if the card is known.
    fn known<'t>(&self, text: &'t str) -> Option<(String, Vec<&'t str>)> {
        let mut rest = text;
        let mut remarks = vec![];
        loop {
            if let Some(name) = self.names.find(rest) {
                return Some((name.to_string(), remarks));
            }
            // "Name (2, 6)" says which numbers of an Attraction are lit up.
            let (name, lights) = name_and_lights(rest);
            if let (Some(card), Some(_)) = (self.names.find(name), lights) {
                if self.names.read(card).is_some_and(|c| c.is_attraction()) {
                    return Some((format!("{card}{}", &rest[name.len()..]), remarks));
                }
            }
            let (shorter, remark) = without_remark(rest)?;
            remarks.push(remark);
            rest = shorter;
        }
    }

    fn card(&mut self, part: Part, count: u32, text: &str, group: usize) {
        // Tables have the price and the like in further columns.
        let mut text = text.split('\t').next().unwrap_or(text).trim();
        // "[M21] Name", "[M21#123] Name"
        while let Some((_, rest)) = text.strip_prefix('[').and_then(|t| t.split_once(']')) {
            text = rest.trim_start();
        }
        if text.is_empty() || count == 0 {
            return;
        }
        let (name, remarks) = self.known(text).unwrap_or_else(|| {
            let mut rest = text;
            let mut remarks = vec![];
            while let Some((shorter, remark)) = without_remark(rest) {
                remarks.push(remark);
                rest = shorter;
            }
            (rest.to_string(), remarks)
        });
        // The last remark was taken off first. Any of them can move the card.
        let part = remarks.iter().find_map(|r| part_of(r)).unwrap_or(part);
        if part == Part::Out || self.names.find(&name).is_none() && self.names.is_token(&name) {
            self.left_out += count as u64;
            return;
        }
        let entry = Entry {
            part,
            name,
            count,
            group,
        };
        self.entries.push(entry);
    }

    fn in_part(&self, part: Part) -> Vec<usize> {
        let all = self.entries.iter().enumerate();
        all.filter(|(_, e)| e.part == part).map(|(i, _)| i).collect()
    }

    fn count(&self, part: Part) -> u64 {
        let of_part = self.entries.iter().filter(|e| e.part == part);
        of_part.map(|e| e.count as u64).sum()
    }

    /// Some lists have only an empty line before the sideboard.
    fn sideboard_after_gap(&mut self) {
        let Some(last) = self.entries.last().map(|e| e.group) else {
            return;
        };
        let after: u64 = self
            .entries
            .iter()
            .filter(|e| e.group == last)
            .map(|e| e.count as u64)
            .sum();
        let before = self.count(Part::Main) - after.min(self.count(Part::Main));
        if last == 1 && before >= 40 && after <= 15 {
            for e in self.entries.iter_mut().filter(|e| e.group == last) {
                e.part = Part::Side;
            }
        }
    }

    /// 100 cards without a commander: who can it be?
    fn find_commander(&mut self) {
        let side = self.count(Part::Side);
        if self.count(Part::Commander) > 0 || self.count(Part::Main) + side != 100 || side > 2 {
            return;
        }
        let card = |e: &Entry| self.names.read(&e.name);
        let leads = |which: &[usize]| {
            let cards: Option<Vec<_>> = which.iter().map(|i| card(&self.entries[*i])).collect();
            let single = which.iter().all(|i| self.entries[*i].count == 1);
            single
                && match cards.as_deref() {
                    Some([a]) => commanders::can_lead(a),
                    Some([a, b]) => commanders::can_lead_together(a, b),
                    _ => false,
                }
        };
        let colors: BTreeSet<Color> = self
            .entries
            .iter()
            .filter_map(card)
            .flat_map(|c| c.color_identity())
            .collect();
        let fits = |which: &[usize]| {
            let own: BTreeSet<Color> = which
                .iter()
                .filter_map(|i| card(&self.entries[*i]))
                .flat_map(|c| c.color_identity())
                .collect();
            leads(which) && colors.is_subset(&own)
        };
        let basic = |e: &Entry| card(e).is_some_and(|c| c.is(CardType::Land) || commanders::own_limit(c).is_some());
        if self.entries.iter().any(|e| e.count > 1 && !basic(e)) {
            return;
        }
        // Beside the deck (Magic Online, MTGTop8), else the first or the last of the list,
        // else the only one that has all the colours.
        let beside = self.in_part(Part::Side);
        let found = if side > 0 {
            Some(beside).filter(|b| leads(b))
        } else {
            let main = self.in_part(Part::Main);
            let n = main.len();
            let ends = [
                &main[..1],
                &main[..2.min(n)],
                &main[n - 1..],
                &main[n.saturating_sub(2)..],
            ];
            let end = ends.into_iter().find(|w| fits(w)).map(<[usize]>::to_vec);
            end.or_else(|| {
                let all: Vec<usize> = main.iter().copied().filter(|i| fits(&[*i])).collect();
                Some(all).filter(|a| a.len() == 1)
            })
        };
        let Some(found) = found else {
            return;
        };
        let names: Vec<&str> = found.iter().map(|i| self.entries[*i].name.as_str()).collect();
        let note = format!(
            "the list doesn't name its commander, so this was taken: {}",
            names.join(" and ")
        );
        for i in found {
            self.entries[i].part = Part::Commander;
        }
        self.note(note);
    }

    fn finish(mut self) -> Import {
        self.find_commander();
        match self.left_out {
            0 => {}
            1 => self.note("1 card was left out: a token, or not part of the deck itself".into()),
            n => self.note(format!(
                "{n} cards were left out: tokens, or not part of the deck itself"
            )),
        }
        let beside: Vec<String> = self
            .entries
            .iter()
            .filter(|e| e.part == Part::Side)
            .map(|e| e.name.clone())
            .collect();
        let mut deck = Deck::default();
        let add = |list: &mut Vec<(String, u32)>, e: &Entry| match list.iter_mut().find(|(n, _)| *n == e.name) {
            Some((_, n)) => *n = n.saturating_add(e.count),
            None => list.push((e.name.clone(), e.count)),
        };
        for e in &self.entries {
            let known = self.names.find(name_and_lights(&e.name).0);
            let card = known.and_then(|name| self.names.read(name));
            if known.is_none() && !self.out.unknown.contains(&e.name) {
                self.out.unknown.push(e.name.clone());
            }
            match e.part {
                _ if card.is_some_and(|c| c.is_attraction()) => add(&mut deck.attractions, e),
                _ if card.is_some_and(|c| c.stickers.is_some()) => {
                    let sheets = std::iter::repeat_n(e.name.clone(), e.count.min(100) as usize);
                    deck.stickers.extend(sheets);
                }
                Part::Commander if !deck.commanders.contains(&e.name) => deck.commanders.push(e.name.clone()),
                Part::Commander | Part::Out => {}
                // Arena lists it twice, because it is in the sideboard, too.
                Part::Companion if beside.contains(&e.name) => {}
                Part::Companion | Part::Side => add(&mut deck.sideboard, e),
                Part::Main => add(&mut deck.main, e),
            }
        }
        self.out.list = deck.to_string();
        self.out.deck = deck;
        self.out
    }
}
