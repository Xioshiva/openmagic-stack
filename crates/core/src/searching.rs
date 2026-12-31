//! Searching libraries (rule 701.23).

use crate::card::*;
use crate::chars::Look;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::types::*;

impl Look<'_> {
    /// Whose libraries the selected cards are in, also if they are empty.
    pub(crate) fn libraries(&self, of: &Sel, ctx: &EffectCtx) -> Vec<PlayerId> {
        match of {
            Sel::CardsIn {
                zone: Zone::Library,
                who,
                ..
            } => self.players(who, ctx),
            Sel::Together(all) => all.iter().flat_map(|s| self.libraries(s, ctx)).collect(),
            _ => vec![],
        }
    }
}

impl Game {
    /// The cards that the player gets to see when searching this library
    /// because of something that `by` controls, or `None` if they can't search
    /// (rule 701.23e).
    pub(crate) fn searchable(&self, player: PlayerId, whose: PlayerId, by: PlayerId) -> Option<Vec<ObjectId>> {
        let mut library = self.player(whose).library.clone();
        for r in self.look().rules_of(player) {
            match r.rule {
                PlayerRule::CantSearch => return None,
                PlayerRule::CantMakeThemselvesSearch if player == whose && player == by => return None,
                PlayerRule::SearchesTop(n) => drop(library.drain(..library.len().saturating_sub(n as usize))),
                _ => {}
            }
        }
        Some(library)
    }

    /// The player searches this library now.
    pub(crate) fn search(&mut self, player: PlayerId, whose: PlayerId, by: PlayerId) -> Option<Vec<ObjectId>> {
        let library = self.searchable(player, whose, by)?;
        // Also for what comes after "each player may search ...".
        for t in self.agenda.iter_mut() {
            if let Task::Effects { ctx, .. } = t {
                if !ctx.searched.contains(&player) {
                    ctx.searched.push(player);
                }
            }
        }
        self.emit(Event::Searched { player, whose });
        Some(library)
    }

    /// Shuffles the libraries that these cards are in and puts them back on top.
    pub(crate) fn shuffle_without(&mut self, ids: &[ObjectId]) {
        for p in self.apnap() {
            let library = &mut self.players[p.0 as usize].library;
            let (mut mine, rest): (Vec<_>, Vec<_>) = library.iter().partition(|id| ids.contains(id));
            if mine.is_empty() {
                continue;
            }
            *library = rest;
            self.shuffle(p);
            self.players[p.0 as usize].library.append(&mut mine);
            self.dirty = true;
        }
    }
}
