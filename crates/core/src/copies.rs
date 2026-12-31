//! Copies of spells and abilities, and new targets for them (rules 707.10, 115.7).

use crate::decision::*;
use crate::event::Event;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};

/// Goes through the targets of something on the stack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Retarget {
    item: ObjectId,
    pub player: PlayerId,
    /// The target it is at: part, entry and position.
    part: usize,
    slot: usize,
    n: usize,
    /// Whether the player may change the targets.
    choose: bool,
    /// What became a target of it.
    told: Vec<Target>,
    is_copy: bool,
}

impl Retarget {
    pub fn new(item: ObjectId, player: PlayerId, choose: bool, is_copy: bool) -> Self {
        Retarget {
            item,
            player,
            part: 0,
            slot: 0,
            n: 0,
            choose,
            told: vec![],
            is_copy,
        }
    }
}

impl Game {
    /// Puts a copy on top of the stack. It has the same choices as the original
    /// and is controlled by `player`. It is not cast. The original may have
    /// left the stack already (rule 608.2h).
    pub(crate) fn copy_on_stack(&mut self, of: ObjectId, player: PlayerId) -> Option<ObjectId> {
        let mut copy = self.stack.iter().chain(&self.past).find(|i| i.id == of)?.clone();
        let id = if copy.is_spell() {
            let old = self.look().object(of)?.clone();
            let id = self.new_object(old.card, player, Zone::Stack);
            let o = self.objects.get_mut(&id).unwrap();
            o.token = true;
            o.copies = old.copies;
            o.x = old.x;
            o.kicked = old.kicked;
            copy.kind = StackKind::Spell;
            copy.source = id;
            copy.ctx.source = id;
            id
        } else {
            self.new_id()
        };
        copy.id = id;
        copy.controller = player;
        copy.ctx.item = id;
        copy.ctx.controller = player;
        self.stack.push(copy);
        self.events.push(Event::StackCopied { player, item: id, of });
        Some(id)
    }

    pub(crate) fn new_targets(&mut self, mut t: Retarget, mut answer: Option<Choice>) {
        while let Some(at) = self.stack.iter().position(|i| i.id == t.item) {
            let item = &self.stack[at];
            let Some(part) = item.parts.get(t.part) else { break };
            let Some(slot) = part.targets.get(t.slot) else {
                (t.part, t.slot, t.n) = (t.part + 1, 0, 0);
                continue;
            };
            let Some(&old) = slot.get(t.n) else {
                (t.slot, t.n) = (t.slot + 1, 0);
                continue;
            };
            let new = match answer.take() {
                Some(Choice::Target(new)) => new,
                _ if !t.choose => old,
                _ => {
                    let spec = &part.specs[t.slot];
                    let taken = |x: &Target| {
                        slot.contains(x) || (spec.another && part.targets[..t.slot].iter().flatten().any(|y| x == y))
                    };
                    let mut options = vec![Choice::Target(old)];
                    let legal = self.legal_targets(&spec.what, item.source, item.controller);
                    options.extend(legal.into_iter().filter(|x| !taken(x)).map(Choice::Target));
                    if options.len() > 1 {
                        let kind = DecisionKind::NewTarget { item: t.item, old };
                        self.ask(t.player, kind, options, Task::NewTargets(t));
                        return;
                    }
                    old
                }
            };
            if (new != old || t.is_copy) && !t.told.contains(&new) {
                t.told.push(new);
            }
            let part = &mut self.stack[at].parts[t.part];
            part.targets[t.slot][t.n] = new;
            if let Some(share) = part.divided[t.slot].get_mut(t.n) {
                share.0 = new;
            }
            t.n += 1;
        }
        let Some(by) = self.stack.iter().find(|i| i.id == t.item).map(|i| i.controller) else {
            return;
        };
        for target in t.told {
            self.emit(Event::BecameTarget {
                target,
                item: t.item,
                by,
            });
        }
    }
}
