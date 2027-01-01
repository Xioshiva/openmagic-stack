//! Playing for ante (rule 407): cards at stake, and cards that get another
//! owner. All of it only exists inside the game.

use crate::event::Event;
use crate::game::*;
use crate::types::*;

impl Game {
    /// Everybody puts a random card of their deck at stake (rule 407.2). The
    /// libraries have just been shuffled.
    pub(crate) fn put_at_stake(&mut self) {
        let cards: Vec<ObjectId> = (self.apnap().into_iter())
            .filter_map(|p| self.player(p).library.last().copied())
            .collect();
        self.move_objects(cards.into_iter().map(|id| Move::new(id, Zone::Ante)).collect());
    }

    /// From now on this player owns it, also as a card in another zone. It goes
    /// to their hand, library or graveyard if it is in such a zone, and nobody
    /// else controls it because of that.
    pub(crate) fn change_owner(&mut self, id: ObjectId, to: PlayerId) {
        let Some(o) = self.objects.get(&id) else { return };
        let (zone, from) = (o.zone, o.owner);
        if from == to {
            return;
        }
        if !matches!(zone, Zone::Battlefield | Zone::Exile | Zone::Stack) {
            if let Some(list) = self.zone_list(zone, from) {
                list.retain(|x| *x != id);
            }
            if let Some(list) = self.zone_list(zone, to) {
                list.push(id);
            }
        }
        let o = self.objects.get_mut(&id).unwrap();
        o.owner = to;
        if !matches!(zone, Zone::Battlefield | Zone::Stack) {
            o.controller = to;
        }
        self.dirty = true;
        self.events.push(Event::OwnerChanged { object: id, from, to });
    }
}
