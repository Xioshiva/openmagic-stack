//! Copies of cards outside the battlefield and the stack: those that an effect
//! lets a player cast (rule 707.12), and the spells of prepared permanents (723).

use crate::card::*;
use crate::event::Event;
use crate::game::*;
use crate::types::*;

/// The way to cast the copy that a prepared permanent keeps in exile.
pub(crate) const PREPARED: &str = "prepared";

impl Object {
    /// Copies are no cards: nothing finds them that looks for a card in exile.
    pub(crate) fn copy_of_a_card(&self) -> bool {
        self.token && matches!(self.zone, Zone::Hand | Zone::Library | Zone::Graveyard | Zone::Exile)
    }
}

impl Game {
    /// Copies this card, side by side with it.
    pub(crate) fn copy_card(&mut self, card: CardId, owner: PlayerId, zone: Zone) -> ObjectId {
        let id = self.new_object(card, owner, zone);
        self.objects.get_mut(&id).unwrap().token = true;
        if let Some(list) = self.zone_list(zone, owner) {
            list.push(id);
        }
        self.dirty = true;
        id
    }

    /// Copies cards in the zone where they are, or into another one. The copies
    /// are gone if nobody casts them right away (rule 704.5e).
    pub(crate) fn copy_cards(
        &mut self,
        ids: &[ObjectId],
        count: u32,
        owner: PlayerId,
        into: Option<Zone>,
    ) -> Vec<ObjectId> {
        let mut out = vec![];
        for id in ids {
            let Some(o) = self.look().object(*id) else { continue };
            let (card, zone) = (o.card.on_side(o.side), into.unwrap_or(o.zone));
            if !matches!(zone, Zone::Battlefield | Zone::Stack) {
                out.extend((0..count).map(|_| self.copy_card(card, owner, zone)));
            }
        }
        out
    }

    /// The spell in the inset frame of this permanent. It is a part of what copies
    /// of the permanent copy (rule 723.2b).
    fn prepare_spell(&self, id: ObjectId) -> Option<CardId> {
        let o = self.objects.get(&id)?;
        if o.zone != Zone::Battlefield || o.face_down.is_some() {
            return None;
        }
        let card = o.true_face().front();
        (self.db.card(card).layout == Layout::Prepare).then(|| card.on_side(1))
    }

    /// Rules 723.3a and 723.3c.
    pub(crate) fn prepare(&mut self, id: ObjectId) {
        let Some(o) = self.objects.get(&id) else { return };
        let owner = self.look().controller(id).unwrap_or(o.controller);
        if o.prepared.is_none() && self.copy_its_spell(id, owner) {
            self.emit(Event::Marked {
                object: id,
                word: PREPARED.into(),
            });
        }
    }

    /// Whether it has one.
    pub(crate) fn copy_its_spell(&mut self, id: ObjectId, owner: PlayerId) -> bool {
        let Some(spell) = self.prepare_spell(id) else {
            return false;
        };
        let copy = self.copy_card(spell, owner, Zone::Exile);
        self.objects.get_mut(&id).unwrap().prepared = Some(copy);
        true
    }

    pub(crate) fn unprepare(&mut self, id: ObjectId) {
        if let Some(o) = self.objects.get_mut(&id) {
            o.prepared = None;
            self.dirty = true;
        }
    }

    /// Once its spell is cast, a permanent is not prepared any more (rule 723.3c).
    pub(crate) fn no_longer_prepared(&mut self, spell: ObjectId) {
        let is = |copy: ObjectId| self.lki.get(&copy).and_then(|l| l.became) == Some(spell);
        let from = self
            .battlefield
            .iter()
            .copied()
            .find(|id| self.objects[id].prepared.is_some_and(is));
        if let Some(id) = from {
            self.unprepare(id);
        }
    }

    /// The copies that `p` may cast because of permanents they control.
    pub(crate) fn prepared_spells(&self, p: PlayerId) -> impl Iterator<Item = ObjectId> + '_ {
        self.controlled_by(p).filter_map(|id| self.objects[&id].prepared)
    }

    /// Copies of cards don't stay anywhere, except in exile while the permanent
    /// is prepared (rules 704.5e, 723.3c). Whether any of them is gone now.
    pub(crate) fn drop_copies(&mut self) -> bool {
        let kept: Vec<ObjectId> = self
            .battlefield
            .iter()
            .filter_map(|id| self.objects[id].prepared)
            .collect();
        let stray = |o: &&Object| o.copy_of_a_card() && !kept.contains(&o.id);
        let gone: Vec<ObjectId> = self.objects.values().filter(stray).map(|o| o.id).collect();
        for id in &gone {
            let o = self.objects.remove(id).unwrap();
            if let Some(list) = self.zone_list(o.zone, o.owner) {
                list.retain(|x| x != id);
            }
        }
        self.dirty |= !gone.is_empty();
        !gone.is_empty()
    }
}
