//! Cards from drafts with conspiracies, which ask what their owner noted or
//! removed as they drafted them. The engine does not play the draft itself:
//! whoever starts the game passes the notes along, see [`SeatCards::drafted`].

use crate::card::*;
use crate::chars::*;
use crate::decision::*;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};

/// What belongs to one drafted card.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DraftNote {
    /// The name of the card that says so.
    pub with: String,
    /// A number that was noted. 1 for a correct guess.
    #[serde(skip_serializing_if = "is_zero")]
    pub number: u32,
    /// Names, creature types, or colours such as "red".
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<String>,
    /// Players that were noted, by their seat.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub players: Vec<PlayerId>,
    /// Cards that were removed from the draft with it. They are not in the game.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<String>,
    /// Drafted cards that are exiled with it before the game begins.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub exiled: Vec<String>,
}
fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl DraftNote {
    /// How many entries it has.
    pub fn size(&self) -> usize {
        1 + self.words.len() + self.players.len() + self.removed.len() + self.exiled.len()
    }

    /// The cards that the game has to know.
    pub(crate) fn cards(&self) -> impl Iterator<Item = &String> {
        self.removed.iter().chain(&self.exiled)
    }
}

/// How a card has to do with the notes, see [`Filter::Drafted`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftedBy {
    /// Its name was noted.
    Name,
    /// One of its creature types was noted.
    CreatureType,
    /// One of its colours was chosen.
    Color,
    /// It was exiled before the game.
    Exiled,
}

/// Whether the card itself is like this, going by what is printed on it.
fn is_printed(c: &Characteristics, f: &Filter) -> bool {
    match f {
        Filter::Type(t) => c.types.contains(t),
        Filter::Subtype(t) => c.is_a(t),
        Filter::Keyword(k) => c.has(k),
        Filter::HasKeyword(k) => c.has_named(k),
        Filter::All(all) => all.iter().all(|f| is_printed(c, f)),
        Filter::AnyOf(all) => all.iter().any(|f| is_printed(c, f)),
        Filter::Not(f) => !is_printed(c, f),
        _ => false,
    }
}

impl Game {
    /// Exiles the cards that were drafted for that.
    pub(crate) fn take_notes(&mut self, p: PlayerId, notes: &[DraftNote]) -> Result<(), String> {
        for note in notes {
            for name in &note.exiled {
                let card = self.db.find(name).ok_or_else(|| format!("unknown card {name:?}"))?;
                let id = self.new_object(card, p, Zone::Exile);
                self.objects.get_mut(&id).unwrap().drafted_with = Some(note.with.clone());
                self.exile.push(id);
            }
        }
        self.players[p.0 as usize].drafted = notes.to_vec();
        Ok(())
    }
}

impl Game {
    /// Who has to choose colours for which cards before the game begins.
    pub(crate) fn uncircled(&self) -> Vec<(PlayerId, CardId)> {
        let mut out: Vec<(PlayerId, CardId)> = vec![];
        for o in self.objects.values().filter(|o| !o.token) {
            let card = self.db.card(o.card);
            let noted = || self.player(o.owner).drafted.iter().any(|n| n.with == card.name);
            if card.circled_colors > 0 && !out.contains(&(o.owner, o.card)) && !noted() {
                out.push((o.owner, o.card));
            }
        }
        out
    }

    pub(crate) fn circle_colors(&mut self, mut waiting: Vec<(PlayerId, CardId)>, answer: Option<Choice>) {
        let Some(&(p, card)) = waiting.last() else { return };
        let def = self.db.card(card);
        let (name, most) = (def.name.clone(), def.circled_colors as usize);
        let notes = &mut self.players[p.0 as usize].drafted;
        let at = notes.iter().position(|n| n.with == name).unwrap_or_else(|| {
            notes.push(DraftNote {
                with: name.clone(),
                ..DraftNote::default()
            });
            notes.len() - 1
        });
        if let Some(Choice::Color(c)) = answer {
            notes[at].words.push(c.name().to_string());
        }
        if notes[at].words.len() >= most {
            waiting.pop();
            self.agenda.push(Task::CircleColors(waiting));
            return;
        }
        let left = Color::ALL
            .into_iter()
            .filter(|c| !notes[at].words.iter().any(|w| w == c.name()));
        let options = left.map(Choice::Color).collect();
        let source = self.objects.values().find(|o| o.owner == p && o.card == card);
        let kind = DecisionKind::Choose {
            source: source.map_or(ObjectId(0), |o| o.id),
            topic: Topic::Color,
            flips: vec![],
        };
        self.ask(p, kind, options, Task::CircleColors(waiting));
    }
}

impl Look<'_> {
    /// What this player noted for cards with this name.
    fn notes(&self, p: PlayerId, with: &str) -> Vec<&DraftNote> {
        self.g.player(p).drafted.iter().filter(|n| n.with == with).collect()
    }

    /// The highest number that this player noted for cards with this name.
    pub(crate) fn draft_number(&self, p: PlayerId, with: &str) -> u32 {
        let numbers = self.notes(p, with).into_iter().map(|n| n.number);
        numbers.max().unwrap_or(0)
    }

    /// How many cards like this they removed from the draft with them.
    pub(crate) fn draft_removed(&self, p: PlayerId, with: &str, what: Option<&Filter>) -> usize {
        let db = &self.g.db;
        let is = |name: &str, f: &Filter| db.find(name).is_some_and(|c| is_printed(db.base(c), f));
        let notes = self.notes(p, with).into_iter();
        let removed = notes.flat_map(|n| &n.removed);
        removed.filter(|name| what.is_none_or(|f| is(name, f))).count()
    }

    pub(crate) fn draft_players(&self, p: PlayerId, with: &str) -> Vec<PlayerId> {
        let notes = self.notes(p, with).into_iter();
        notes.flat_map(|n| n.players.iter().copied()).collect()
    }

    pub(crate) fn draft_colors(&self, p: PlayerId, with: &str) -> Vec<Color> {
        let notes = self.notes(p, with);
        let chosen = |c: &Color| notes.iter().any(|n| n.words.iter().any(|w| w == c.name()));
        Color::ALL.into_iter().filter(chosen).collect()
    }

    /// Whether the notes of this player for cards with this name are about it.
    pub(crate) fn is_drafted(&self, o: &Object, c: &Characteristics, by: DraftedBy, p: PlayerId, with: &str) -> bool {
        let notes = self.notes(p, with);
        let mut words = notes.iter().flat_map(|n| &n.words);
        match by {
            DraftedBy::Name => words.any(|w| c.name.split(" // ").any(|name| name == w)),
            DraftedBy::CreatureType => words.any(|w| c.is_a(w)),
            DraftedBy::Color => self.draft_colors(p, with).iter().any(|x| c.colors.contains(x)),
            DraftedBy::Exiled => o.owner == p && o.drafted_with.as_deref() == Some(with),
        }
    }
}
