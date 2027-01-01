//! Stickers (rule 123): the sheets that players bring along, putting stickers
//! on objects, and what they change there.

use crate::card::*;
use crate::chars::*;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;

/// Any kind of them, for `{"does": {"who": "you", "word": ...}}`.
pub(crate) const PUTS: &str = "puts a sticker";

/// How many sheets each player can use in a game (rule 123.2).
const SHEETS: usize = 3;

/// A sticker of one of the owner's sheets. Its position there says which one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) struct StickerId {
    sheet: u8,
    number: u8,
}

/// A sticker on an object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Placed {
    pub sticker: StickerId,
    pub time: u64,
    /// For name stickers: how many words of the name are before it (rule 123.6c).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    after: Option<u32>,
}

/// A sticker as players see it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StickerView {
    /// The name of the sheet.
    pub sheet: String,
    /// Its place on the sheet.
    pub number: u8,
    pub kind: StickerKind,
    /// How many ticket counters it costs.
    #[serde(default)]
    pub cost: u32,
    /// The word, the ability in the author's own words, or the size. Art
    /// stickers have none.
    pub text: String,
}

impl fmt::Display for StickerView {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self.kind {
            StickerKind::Name => write!(f, "name sticker \"{}\"", self.text),
            StickerKind::Ability => write!(f, "ability sticker \"{}\"", self.text),
            StickerKind::PowerAndToughness => write!(f, "{} sticker", self.text),
            StickerKind::Art => write!(f, "art sticker {} of {}", self.number + 1, self.sheet),
        }
    }
}

/// A player puts stickers on something. See [`Effect::PutSticker`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Sticking {
    pub player: PlayerId,
    source: ObjectId,
    on: Vec<ObjectId>,
    kinds: Vec<StickerKind>,
    /// How many more.
    left: u32,
    /// They are free, but would not cost more than this.
    free_up_to: Option<u32>,
    sticker: Option<StickerId>,
    object: Option<ObjectId>,
    /// What got one.
    done: Vec<Target>,
}

/// One entry of a sheet.
enum Entry<'a> {
    Name(&'a str),
    Art,
    Ability(&'a AbilitySticker),
    Size(&'a SizeSticker),
}

impl Entry<'_> {
    fn kind(&self) -> StickerKind {
        match self {
            Entry::Name(_) => StickerKind::Name,
            Entry::Art => StickerKind::Art,
            Entry::Ability(_) => StickerKind::Ability,
            Entry::Size(_) => StickerKind::PowerAndToughness,
        }
    }
    fn cost(&self) -> u32 {
        match self {
            Entry::Name(_) | Entry::Art => 0,
            Entry::Ability(a) => a.cost,
            Entry::Size(s) => s.cost,
        }
    }
    fn text(&self) -> String {
        match self {
            Entry::Name(word) => word.to_string(),
            Entry::Art => String::new(),
            Entry::Ability(a) => a.text.clone(),
            Entry::Size(s) => format!("{}/{}", s.power, s.toughness),
        }
    }
}

impl StickerKind {
    /// "Whenever you put a name sticker on a creature".
    fn event(self) -> &'static str {
        match self {
            StickerKind::Name => "puts a name sticker",
            StickerKind::Ability => "puts an ability sticker",
            StickerKind::PowerAndToughness => "puts a power and toughness sticker",
            StickerKind::Art => "puts an art sticker",
        }
    }
}

/// Whether what a player did is what a trigger waits for. Every kind of sticker
/// is a sticker.
pub(crate) fn same_deed(asked: &str, done: &str) -> bool {
    asked == done || asked == PUTS && done.starts_with("puts a") && done.ends_with(" sticker")
}

impl StickerSheet {
    fn entries(&self) -> impl Iterator<Item = Entry<'_>> {
        let names = self.names.iter().map(|n| Entry::Name(n));
        let art = (0..self.art).map(|_| Entry::Art);
        let abilities = self.abilities.iter().map(Entry::Ability);
        names
            .chain(art)
            .chain(abilities)
            .chain(self.sizes.iter().map(Entry::Size))
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        let gives = |m: &Modification| matches!(m, Modification::AddAbility(_) | Modification::AddKeyword(_));
        match self.abilities.iter().flat_map(|a| &a.gives).all(gives) {
            true => Ok(()),
            false => Err("an ability sticker only has `add_ability` and `add_keyword`".into()),
        }
    }
}

/// Whether this is only a line to write on, which is no word (rule 123.6a).
fn is_blank(word: &str) -> bool {
    word.chars().all(|c| c == '_')
}

/// The name with another word after so many of its words. It goes on the line
/// if there is one (rule 123.6c).
pub(crate) fn with_word(name: &str, word: &str, after: u32) -> String {
    let mut parts: Vec<&str> = name.split(' ').filter(|p| !p.is_empty()).collect();
    let mut words = 0;
    let mut at = 0;
    while words < after && at < parts.len() {
        words += !is_blank(parts[at]) as u32;
        at += 1;
    }
    let on_line;
    match parts.get(at) {
        Some(p) if is_blank(p) => parts[at] = word,
        // "_____-o-saurus".
        Some(p) if p.starts_with("__") => {
            on_line = format!("{word}{}", p.trim_start_matches('_'));
            parts[at] = &on_line;
        }
        _ => parts.insert(at, word),
    }
    parts.join(" ")
}

/// Every name that this one can become (rule 123.6b).
fn placements(name: &str, word: &str) -> Vec<(u32, String)> {
    let words = name.split(' ').filter(|p| !p.is_empty() && !is_blank(p)).count() as u32;
    let mut out: Vec<(u32, String)> = vec![];
    for after in 0..=words {
        let new = with_word(name, word, after);
        if out.iter().all(|(_, n)| *n != new) {
            out.push((after, new));
        }
    }
    out
}

impl Game {
    /// Takes the sheets that a player brought. With more than three of them,
    /// three are chosen at random (rule 123.2a).
    pub(crate) fn sticker_sheets(&mut self, names: &[String]) -> Result<Vec<CardId>, String> {
        let mut all = vec![];
        for name in names {
            let card = self
                .db
                .find(name)
                .ok_or_else(|| format!("unknown sticker sheet {name:?}"))?;
            if self.db.card(card).stickers.is_none() {
                return Err(format!("{name} is not a sticker sheet"));
            }
            all.push(card);
        }
        if all.len() > SHEETS {
            self.rng.shuffle(&mut all);
            all.truncate(SHEETS);
            all.sort();
        }
        Ok(all)
    }

    fn sheet(&self, card: CardId) -> &StickerSheet {
        self.db
            .card(card)
            .stickers
            .as_ref()
            .expect("checked when the game began")
    }

    fn entry(&self, owner: PlayerId, s: StickerId) -> Entry<'_> {
        let sheet = self.sheet(self.player(owner).sheets[s.sheet as usize]);
        sheet.entries().nth(s.number as usize).expect("it is on the sheet")
    }

    fn all_stickers(&self, p: PlayerId) -> impl Iterator<Item = StickerId> + '_ {
        let sheets = self.player(p).sheets.iter().enumerate();
        sheets.flat_map(|(i, card)| {
            let numbers = 0..self.sheet(*card).entries().count() as u8;
            numbers.map(move |number| StickerId { sheet: i as u8, number })
        })
    }

    /// Everything that has stickers on it, with those that are phased out.
    fn stickered(&self) -> impl Iterator<Item = &Object> {
        let away = self.phased.iter().map(|p| &p.object);
        self.objects.values().chain(away).filter(|o| !o.stickers.is_empty())
    }

    /// Stickers that are not on an object yet (rule 123.3).
    fn free_stickers(&self, p: PlayerId) -> Vec<StickerId> {
        let mine = self.stickered().filter(|o| o.owner == p);
        let used: BTreeSet<StickerId> = mine.flat_map(|o| &o.stickers).map(|s| s.sticker).collect();
        self.all_stickers(p).filter(|s| !used.contains(s)).collect()
    }

    fn sticker_view(&self, owner: PlayerId, s: StickerId) -> StickerView {
        let entry = self.entry(owner, s);
        StickerView {
            sheet: self.db.card(self.player(owner).sheets[s.sheet as usize]).name.clone(),
            number: s.number,
            kind: entry.kind(),
            cost: entry.cost(),
            text: entry.text(),
        }
    }

    /// What is on this object, in the order in which it came there.
    pub(crate) fn stickers_on(&self, o: &Object) -> Vec<StickerView> {
        o.stickers
            .iter()
            .map(|s| self.sticker_view(o.owner, s.sticker))
            .collect()
    }

    /// These are on this object now, for example those of a card that melds or
    /// merges into it (rules 123.5a, 123.5b). They stay in the same order.
    pub(crate) fn move_stickers(&mut self, stickers: Vec<Placed>, into: ObjectId) {
        if let Some(o) = self.objects.get_mut(&into) {
            o.stickers.extend(stickers);
            o.stickers.sort_by_key(|s| s.time);
            self.renew_stickers(into);
        }
    }

    /// They get new timestamps along with what they are on (rule 613.7k).
    pub(crate) fn renew_stickers(&mut self, on: ObjectId) {
        for i in 0..self.objects.get(&on).map_or(0, |o| o.stickers.len()) {
            let now = self.tick();
            self.objects.get_mut(&on).unwrap().stickers[i].time = now;
        }
    }

    /// The parts of a permanent are cards of their own now, and one of them
    /// keeps what was stuck on it (rule 123.5c).
    pub(crate) fn stickers_of_parts(&mut self, stickers: Vec<Placed>, owner: PlayerId, mut all: Vec<ObjectId>) {
        all.retain(|id| !self.objects[id].zone.is_secret());
        let Some(first) = all.first() else { return };
        if self.objects[first].stickers.is_empty() {
            self.move_stickers(stickers, *first);
        }
        if all.len() > 1 {
            self.agenda.push(Task::KeepStickers { owner, all });
        }
    }

    pub(crate) fn keep_stickers(&mut self, owner: PlayerId, all: Vec<ObjectId>, answer: Option<Choice>) {
        let has = |id: &&ObjectId| self.objects.get(id).is_some_and(|o| !o.stickers.is_empty());
        let Some(from) = all.iter().find(has).copied() else {
            return;
        };
        let Some(answer) = answer else {
            let there = all.iter().filter(|id| self.objects.contains_key(id));
            let options = there.map(|id| Choice::Object(*id)).collect();
            let next = Task::KeepStickers { owner, all };
            return self.ask(owner, DecisionKind::KeepStickers, options, next);
        };
        if let Choice::Object(to) = answer {
            let stickers = std::mem::take(&mut self.objects.get_mut(&from).unwrap().stickers);
            self.move_stickers(stickers, to);
            self.dirty = true;
        }
    }

    /// Everything outside the battlefield that a sticker changes.
    pub(crate) fn stickers_elsewhere(&self) -> impl Iterator<Item = &Object> {
        let any = self.players.iter().any(|p| !p.sheets.is_empty());
        let there = self.objects.values().filter(move |_| any);
        there.filter(|o| o.zone != Zone::Battlefield && !o.stickers.is_empty())
    }

    /// What this player can still put on something.
    pub(crate) fn stickers_left(&self, p: PlayerId) -> Vec<StickerView> {
        let all = self.free_stickers(p).into_iter();
        all.map(|s| self.sticker_view(p, s)).collect()
    }

    /// What a sticker does to the object it is on (rules 123.6 to 123.9).
    pub(crate) fn sticker_effect(&self, owner: PlayerId, s: &Placed) -> Vec<Modification> {
        match self.entry(owner, s.sticker) {
            Entry::Name(word) => vec![Modification::AddWord {
                word: word.into(),
                after: s.after.unwrap_or(0),
            }],
            Entry::Art => vec![],
            Entry::Ability(a) => a.gives.clone(),
            Entry::Size(s) => vec![Modification::SetPt(
                Some(Value::N(s.power)),
                Some(Value::N(s.toughness)),
            )],
        }
    }

    pub(crate) fn put_stickers(&mut self, e: &PutSticker, ctx: &EffectCtx) {
        let look = self.look();
        let number = |v: &Value| look.value(v, ctx).max(0) as u32;
        let task = Sticking {
            player: ctx.controller,
            source: ctx.source,
            on: look.objects(&e.on, ctx),
            kinds: e.kinds.clone(),
            left: number(&e.up_to),
            free_up_to: e.free_up_to.as_ref().map(number),
            sticker: None,
            object: None,
            done: vec![],
        };
        self.agenda.push(Task::Sticking(Box::new(task)));
    }

    /// The stickers that can be used for this now.
    fn sticks(&self, t: &Sticking) -> Vec<StickerId> {
        let tickets = self
            .player(t.player)
            .counters
            .get(counters::TICKET)
            .copied()
            .unwrap_or(0);
        let most = t.free_up_to.unwrap_or(tickets);
        let fits = |s: &StickerId| {
            let entry = self.entry(t.player, *s);
            (t.kinds.is_empty() || t.kinds.contains(&entry.kind())) && entry.cost() <= most
        };
        self.free_stickers(t.player).into_iter().filter(fits).collect()
    }

    pub(crate) fn go_on_sticking(&mut self, mut t: Sticking, answer: Option<Choice>) {
        let sheets = &self.player(t.player).sheets;
        match answer {
            Some(Choice::Sticker(v)) => {
                let named = |card: &CardId| self.db.card(*card).name == v.sheet;
                let free = self.free_stickers(t.player);
                let is = |s: &&StickerId| s.number == v.number && named(&sheets[s.sheet as usize]);
                t.sticker = free.iter().find(is).copied();
            }
            Some(Choice::Object(id)) => t.object = Some(id),
            Some(Choice::Word(name)) => {
                let (id, sticker) = (t.object.unwrap(), t.sticker.unwrap());
                let after = self
                    .names_for(t.player, id, sticker)
                    .into_iter()
                    .find(|(_, n)| *n == name);
                return self.stick(t, after.map(|(after, _)| after));
            }
            Some(_) => t.left = 0,
            None => {}
        }
        // Stickers only go on the player's own things (rule 123.3b).
        let own = |id: &ObjectId| self.objects.get(id).is_some_and(|o| o.owner == t.player);
        t.on.retain(own);
        let Some(sticker) = t.sticker else {
            let usable = self.sticks(&t);
            if t.left == 0 || t.on.is_empty() || usable.is_empty() {
                return self.set_last(t.done);
            }
            let mut options: Vec<Choice> = vec![];
            for view in usable.into_iter().map(|s| self.sticker_view(t.player, s)) {
                // The same sheet can be there twice.
                if !options.contains(&Choice::Sticker(view.clone())) {
                    options.push(Choice::Sticker(view));
                }
            }
            options.push(Choice::Done);
            let kind = DecisionKind::ChooseSticker { source: t.source };
            return self.ask(t.player, kind, options, Task::Sticking(Box::new(t)));
        };
        let object = match (t.object, &t.on[..]) {
            (Some(id), _) => id,
            (None, [id]) => *id,
            (None, all) => {
                let options = all.iter().copied().map(Choice::Object).collect();
                let sticker = self.sticker_view(t.player, sticker);
                let kind = DecisionKind::StickOn { sticker };
                return self.ask(t.player, kind, options, Task::Sticking(Box::new(t)));
            }
        };
        t.object = Some(object);
        let names = self.names_for(t.player, object, sticker);
        match &names[..] {
            [] => self.stick(t, None),
            [(after, _)] => {
                let after = *after;
                self.stick(t, Some(after))
            }
            _ => {
                let whose = self.objects[&object].zone == Zone::Battlefield;
                let by = self.controller(object).filter(|_| whose).unwrap_or(t.player);
                let options = names.into_iter().map(|(_, n)| Choice::Word(n)).collect();
                let kind = DecisionKind::PlaceWord { object };
                self.ask(by, kind, options, Task::Sticking(Box::new(t)))
            }
        }
    }

    /// The names that a name sticker can make. Empty for the other kinds.
    fn names_for(&self, p: PlayerId, object: ObjectId, s: StickerId) -> Vec<(u32, String)> {
        let Entry::Name(word) = self.entry(p, s) else {
            return vec![];
        };
        let name = self.look().chars(object).map(|c| c.name.clone());
        placements(&name.unwrap_or_default(), word)
    }

    /// Puts it there, and goes on with the next one.
    fn stick(&mut self, mut t: Sticking, after: Option<u32>) {
        let (Some(sticker), Some(id)) = (t.sticker.take(), t.object.take()) else {
            return;
        };
        let entry = self.entry(t.player, sticker);
        let (kind, cost) = (entry.kind(), entry.cost());
        if t.free_up_to.is_none() && cost > 0 {
            let all = &mut self.players[t.player.0 as usize].counters;
            if let Some(n) = all.get_mut(counters::TICKET) {
                *n = n.saturating_sub(cost);
            }
            all.retain(|_, n| *n > 0);
        }
        let time = self.tick();
        self.objects
            .get_mut(&id)
            .unwrap()
            .stickers
            .push(Placed { sticker, time, after });
        self.dirty = true;
        self.emit(Event::PlayerDid {
            player: t.player,
            word: kind.event().into(),
            object: Some(id),
            amount: 1,
        });
        t.done.push(Target::Object(id));
        t.left -= 1;
        self.agenda.push(Task::Sticking(Box::new(t)));
    }
}

fn letters(word: &str) -> impl Iterator<Item = char> + '_ {
    word.chars()
        .filter(|c| c.is_alphabetic())
        .map(|c| c.to_ascii_lowercase())
}

impl Look<'_> {
    /// Whether it is a creature or Vehicle card.
    pub(crate) fn has_size(&self, id: ObjectId) -> bool {
        let sized = |c: &Characteristics| c.is_creature() || c.subtypes.contains("Vehicle");
        self.chars(id).is_some_and(sized)
    }

    /// Whether there is a sticker on it, of this kind if one is given (rule 123.4).
    pub(crate) fn is_stickered(&self, o: &Object, kind: Option<StickerKind>) -> bool {
        let is = |s: &Placed| kind.is_none_or(|k| self.g.entry(o.owner, s.sticker).kind() == k);
        o.stickers.iter().any(is)
    }

    /// See [`Value::Stickers`].
    pub(crate) fn count_stickers(&self, v: &StickerCount, ctx: &EffectCtx) -> i32 {
        let g = self.g;
        let begins = self.chosen(ctx.pov()).find_map(|c| c.words.last()?.chars().next());
        let mut found: Vec<(u64, Entry)> = vec![];
        for id in self.objects(&v.on, ctx) {
            let Some(o) = self.object(id) else { continue };
            for s in &o.stickers {
                let entry = g.entry(o.owner, s.sticker);
                let fits = match &entry {
                    Entry::Name(word) => {
                        let n = letters(word).count() as u32;
                        let first = letters(word).next();
                        v.at_least.is_none_or(|x| n >= x)
                            && v.at_most.is_none_or(|x| n <= x)
                            && (!v.begins_as_chosen || first == begins.map(|c| c.to_ascii_lowercase()))
                    }
                    _ => v.at_least.or(v.at_most).is_none() && !v.begins_as_chosen,
                };
                if fits && v.kind.is_none_or(|k| k == entry.kind()) {
                    found.push((s.time, entry));
                }
            }
        }
        if v.newest {
            found.sort_by_key(|(time, _)| std::cmp::Reverse(*time));
            found.truncate(1);
        }
        let one = |e: &Entry| match (&v.count, e) {
            (StickerNumber::Stickers, _) => 1,
            (StickerNumber::Letter(c), Entry::Name(word)) => letters(word).filter(|x| x == c).count() as i32,
            (StickerNumber::Vowels, Entry::Name(word)) => letters(word)
                .filter(|c| "aeiouy".contains(*c))
                .collect::<BTreeSet<_>>()
                .len() as i32,
            (StickerNumber::Power, Entry::Size(s)) => s.power,
            (StickerNumber::Toughness, Entry::Size(s)) => s.toughness,
            _ => 0,
        };
        found.iter().map(|(_, e)| one(e)).sum()
    }

    /// The abilities of the ability stickers on these, in order (rule 123.7a).
    pub(crate) fn sticker_abilities(&self, of: &Sel, pov: Pov) -> Vec<Modification> {
        let mut out = vec![];
        for o in self
            .simple_objects(of, pov)
            .into_iter()
            .filter_map(|id| self.object(id))
        {
            for s in &o.stickers {
                if let Entry::Ability(a) = self.g.entry(o.owner, s.sticker) {
                    out.extend(a.gives.iter().cloned());
                }
            }
        }
        out
    }
}
