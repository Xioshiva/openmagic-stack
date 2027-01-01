//! Creatures that are put into piles instead of being declared as blockers.
//! Chance says which pile blocks which attacker.

use crate::card::*;
use crate::decision::*;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};

/// A defending player is making piles.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct BlockPiles {
    pub player: PlayerId,
    /// The attackers that this player defends against.
    attackers: Vec<ObjectId>,
    /// The creatures that are not placed yet.
    left: Vec<ObjectId>,
    /// As many as there are attackers.
    piles: Vec<Vec<ObjectId>>,
}

impl Game {
    /// Asks for the piles of this player, if that is how blocking works now.
    pub(crate) fn block_in_piles(&mut self, player: PlayerId) -> Option<BlockPiles> {
        if !self.has_rule(player, &PlayerRule::BlocksInPiles) {
            return None;
        }
        let all = self.combat.iter().flat_map(|c| &c.attackers);
        let attackers: Vec<ObjectId> = all.filter(|a| a.defending == player).map(|a| a.id).collect();
        let able = |id: &ObjectId| attackers.iter().any(|a| self.can_block(*id, *a));
        Some(BlockPiles {
            player,
            left: self.controlled_by(player).filter(able).collect(),
            piles: vec![vec![]; attackers.len()],
            attackers,
        })
    }

    pub(crate) fn make_piles(&mut self, mut p: BlockPiles, answer: Option<Choice>) {
        if let (Some(Choice::Number(n)), Some(id)) = (answer, p.left.first().copied()) {
            let pile = (n as usize).checked_sub(1).and_then(|at| p.piles.get_mut(at));
            let placed = pile.is_some();
            pile.into_iter().for_each(|pile| pile.push(id));
            // One that can block more creatures can be in more piles.
            let times = p.piles.iter().filter(|x| x.contains(&id)).count();
            if !placed || times > self.cache[&id].extra_blocks as usize || times == p.piles.len() {
                p.left.remove(0);
            }
        }
        if let Some(creature) = p.left.first().copied() {
            let open = |n: &u32| *n == 0 || !p.piles[*n as usize - 1].contains(&creature);
            let options = (0..=p.piles.len() as u32).filter(open).map(Choice::Number).collect();
            let kind = DecisionKind::PutIntoPile {
                creature,
                piles: p.piles.len() as u32,
            };
            return self.ask(p.player, kind, options, Task::BlockPiles(Box::new(p)));
        }
        let mut whom = std::mem::take(&mut p.attackers);
        self.rng.shuffle(&mut whom);
        for (pile, attacker) in p.piles.iter().zip(whom) {
            let free = |id: &ObjectId| self.more_block_due(*id, &[attacker], &[]).is_free();
            let able = |id: &&ObjectId| self.can_block(**id, attacker) && free(id);
            let mut all: Vec<ObjectId> = pile.iter().filter(able).copied().collect();
            let (min, max) = self.blockers_needed(attacker);
            all.truncate(max);
            if all.len() < min {
                continue;
            }
            let attackers = self.combat.iter_mut().flat_map(|c| &mut c.attackers);
            for a in attackers.filter(|a| a.id == attacker) {
                a.blockers = all.clone();
            }
        }
        self.dirty = true;
    }
}
