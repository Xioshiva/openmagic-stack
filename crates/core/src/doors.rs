//! Rooms: permanents with two doors that are unlocked one at a time (rule 709.5).

use crate::card::*;
use crate::copies::Copied;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::types::*;
use crate::view::DoorView;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// See [`Effect::ChangeDoor`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct DoorTask {
    pub player: PlayerId,
    source: ObjectId,
    object: ObjectId,
    how: DoorChange,
    door: Option<Door>,
}

impl Door {
    pub(crate) const BOTH: [Door; 2] = [Door::Left, Door::Right];

    fn bit(self) -> u8 {
        1 << self as u8
    }
    /// The side of the card with only this half.
    pub(crate) fn side(self) -> u8 {
        self as u8 + 1
    }
}

/// The side of the card that a Room is with these doors unlocked.
fn side_with(open: u8) -> u8 {
    [3, Door::Left.side(), Door::Right.side(), 0][open as usize & 3]
}

/// What a copy of a Room can be, by the doors that are unlocked.
pub(crate) fn copied_rooms(card: CardId, except: &[Modification]) -> Vec<Arc<Copied>> {
    let one = |open| Arc::new(Copied::new(card.on_side(side_with(open)), except.to_vec()));
    (0..4).map(one).collect()
}

impl Trigger {
    /// "This door" is this one.
    pub(crate) fn belongs_to(&mut self, door: Door) {
        match self {
            Trigger::Unlocks {
                what: what @ Unlocked::ThisDoor,
                ..
            } => *what = Unlocked::Door(door),
            Trigger::AnyOf(all) => all.iter_mut().for_each(|t| t.belongs_to(door)),
            _ => {}
        }
    }
}

impl Object {
    pub(crate) fn is_open(&self, d: Door) -> bool {
        self.doors & d.bit() != 0
    }
}

impl Game {
    /// Whether it is a Room, and its card.
    pub(crate) fn room(&self, id: ObjectId) -> Option<CardId> {
        let o = self.objects.get(&id)?;
        let card = o.true_face().front();
        let is = o.zone == Zone::Battlefield && o.face_down.is_none();
        (is && self.db.card(card).layout == Layout::Room).then_some(card)
    }

    /// Doors of this permanent that are locked, or unlocked.
    pub(crate) fn doors(&self, id: ObjectId, open: bool) -> Vec<Door> {
        if self.room(id).is_none() {
            return vec![];
        }
        let o = &self.objects[&id];
        let all = Door::BOTH.into_iter();
        all.filter(|d| o.is_open(*d) == open).collect()
    }

    pub(crate) fn door_name(&self, id: ObjectId, d: Door) -> &str {
        let card = self.objects.get(&id).map(|o| o.true_face().on_side(d.side()));
        card.map_or("", |c| &self.db.card(c).name)
    }

    pub(crate) fn door_views(&self, id: ObjectId) -> Vec<DoorView> {
        let Some(room) = self.room(id) else { return vec![] };
        let view = |d: Door| {
            let half = self.db.card(room.on_side(d.side()));
            DoorView {
                name: half.name.clone(),
                cost: half.cost.clone(),
                text: half.text.clone(),
                unlocked: self.objects[&id].is_open(d),
            }
        };
        Door::BOTH.map(view).into()
    }

    /// As it enters: what was cast is unlocked (rule 709.5d).
    pub(crate) fn note_doors(&mut self, id: ObjectId) -> Option<Door> {
        let o = &self.objects[&id];
        if self.db.card(o.card.front()).layout != Layout::Room {
            return None;
        }
        let cast = Door::BOTH.into_iter().find(|d| d.side() == o.side);
        self.set_doors(id, cast.map_or(0, Door::bit));
        cast
    }

    fn set_doors(&mut self, id: ObjectId, open: u8) {
        let own = self.objects[&id].card.front();
        let is_room = self.db.card(own).layout == Layout::Room;
        let o = self.objects.get_mut(&id).unwrap();
        o.doors = open;
        self.dirty = true;
        if !is_room {
            return;
        }
        o.side = side_with(open);
        if let Some(top) = o.made_of.first_mut() {
            top.side = side_with(open);
            self.put_together(id);
        }
    }

    pub(crate) fn unlocked(&mut self, player: PlayerId, object: ObjectId, door: Door) {
        let whole = self.doors(object, false).is_empty();
        self.emit(Event::Unlocked {
            player,
            object,
            door,
            whole,
        });
    }

    fn change_door(&mut self, player: PlayerId, id: ObjectId, d: Door) {
        let (now, open) = (self.objects[&id].doors, self.objects[&id].is_open(d));
        self.set_doors(id, now ^ d.bit());
        self.refresh();
        if !open {
            self.unlocked(player, id, d);
        }
    }

    /// See [`Effect::ChangeDoor`].
    pub(crate) fn change_doors(&mut self, ids: Vec<ObjectId>, how: DoorChange, door: Option<Door>, ctx: &EffectCtx) {
        for object in ids.into_iter().rev() {
            self.agenda.push(Task::Door(DoorTask {
                player: ctx.controller,
                source: ctx.source,
                object,
                how,
                door,
            }));
        }
    }

    pub(crate) fn go_on_with_door(&mut self, t: DoorTask, answer: Option<Choice>) {
        let mut open = match t.how {
            DoorChange::Unlock => self.doors(t.object, false),
            DoorChange::Lock => self.doors(t.object, true),
            DoorChange::Either if self.room(t.object).is_none() => vec![],
            DoorChange::Either => Door::BOTH.to_vec(),
        };
        open.retain(|d| t.door.is_none_or(|x| x == *d));
        match (answer, &open[..]) {
            (_, []) => {}
            (Some(Choice::Door { door, .. }), _) | (None, &[door]) => self.change_door(t.player, t.object, door),
            _ => {
                let choice = |door: &Door| Choice::Door {
                    object: t.object,
                    door: *door,
                };
                let options = open.iter().map(choice).collect();
                let kind = DecisionKind::ChooseDoor { source: t.source };
                self.ask(t.player, kind, options, Task::Door(t));
            }
        }
    }
}
