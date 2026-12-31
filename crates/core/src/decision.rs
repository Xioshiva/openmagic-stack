//! Every choice in the game has the same shape: one player picks one entry
//! from a list of legal options. Bigger choices, such as declaring attackers,
//! are a series of these that ends with [`Choice::Done`].

use crate::card::Effect;
use crate::damage::DamageSpec;
use crate::mana::ManaPool;
use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    pub player: PlayerId,
    pub kind: DecisionKind,
    /// Never empty, and every entry is legal.
    pub options: Vec<Choice>,
}

/// Why the player is being asked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionKind {
    Mulligan {
        taken: u32,
    },
    /// Act, or pass priority.
    Priority,
    ChooseMode,
    PayKicker,
    ChooseX,
    ChooseTarget {
        source: ObjectId,
        index: usize,
    },
    /// How much of a divided amount goes to `target`.
    Divide {
        target: Target,
        remaining: u32,
    },
    /// Which permanent to copy; [`Choice::Done`] copies nothing.
    ChooseCopy {
        object: ObjectId,
    },
    /// Pay a mana cost. [`Choice::AutoPay`] is always there.
    PayMana {
        cost: String,
    },
    DeclareAttackers,
    DeclareBlockers,
    /// Combat damage from `attacker` to `to`. Also used for a blocker with
    /// several attackers, which is `attacker` then.
    AssignDamage {
        attacker: ObjectId,
        to: Target,
        remaining: u32,
    },
    /// Which waiting trigger goes on the stack next.
    OrderTriggers,
    Discard,
    Sacrifice,
    /// Found cards in the library.
    Search,
    /// Scry: pick cards to put on the bottom.
    ToBottom,
    /// Surveil: pick cards to put into the graveyard.
    ToGraveyard,
    /// Pick the card that goes on top next to last; the last pick ends up on top.
    OrderTop,
    /// Legend rule: pick the one to keep.
    KeepLegend,
    /// What an Aura that was not cast attaches to.
    AttachTo {
        aura: ObjectId,
    },
    /// "You may".
    May {
        source: ObjectId,
        /// What happens on yes.
        effects: Vec<Effect>,
    },
    /// Pay so that something is not countered.
    PayToSave {
        item: ObjectId,
        cost: String,
    },
    ChooseMana,
    /// Several effects change the same damage: which one applies first
    /// (rule 616.1). Options are the sources of those effects.
    OrderReplacements {
        damage: DamageSpec,
    },
    /// Put your commander into the command zone instead of `to`, or from there
    /// if it is a graveyard or exile (rule 903.9).
    CommandZone {
        object: ObjectId,
        to: Zone,
    },
    /// Which player or planeswalker a creature that enters attacking attacks.
    AttackWhat {
        attacker: ObjectId,
    },
    /// Cast this card now, or not.
    MayCast {
        object: ObjectId,
        free: bool,
    },
    /// A new target for a spell or ability instead of `old`. The first option keeps it.
    NewTarget {
        item: ObjectId,
        old: Target,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    Keep,
    Mulligan,
    Pass,
    PlayLand(ObjectId),
    Cast(ObjectId),
    Activate {
        object: ObjectId,
        ability: usize,
    },
    /// Use a mana ability right away.
    TapForMana {
        object: ObjectId,
        ability: usize,
        mana: ManaPool,
    },
    /// Let the engine tap sources for the rest of the cost.
    AutoPay,
    Attack {
        attacker: ObjectId,
        defender: Target,
    },
    Block {
        blocker: ObjectId,
        attacker: ObjectId,
    },
    Target(Target),
    /// A card or permanent.
    Object(ObjectId),
    Mode(usize),
    Number(u32),
    Mana(ManaPool),
    /// An effect that changes an event, by its source and position.
    Replacement {
        source: ObjectId,
        index: usize,
    },
    /// A waiting trigger, by its source and position in the waiting list.
    Trigger {
        source: ObjectId,
        index: usize,
    },
    Yes,
    No,
    /// Finish a series of choices.
    Done,
}
