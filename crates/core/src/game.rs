//! The state of a game, the turn structure and priority.
//!
//! The engine is a loop over an agenda of tasks. It runs until a player has to
//! choose something, then stops with a [`Decision`]. Nothing calls back into
//! the program that uses it, and the whole state can be cloned or saved at
//! any decision.

use crate::attractions::{name_and_lights, Attraction};
use crate::block_piles::BlockPiles;
use crate::card::*;
use crate::cast::{CastInfo, Casting, Offer};
use crate::chars::*;
use crate::chosen::{Choosing, Chosen};
use crate::coins::Flipping;
use crate::combat::{Combat, DamageTask};
use crate::commander::{BoundFor, Commander};
use crate::conspiracies::Hands;
use crate::copies::{Copied, Retarget};
use crate::counting::{Sharing, Taking};
use crate::damage::minds_strikes;
use crate::damage::DamageEvent;
use crate::db::CardDb;
use crate::decision::*;
use crate::detours::{asks_where, goes_its_own_way, Ways};
use crate::dice::{Rerolling, Rolled, Rolling};
use crate::doors::DoorTask;
use crate::drafted::DraftNote;
use crate::drawing::{Drawing, Draws};
use crate::effects::{EffectCtx, InYourOrder, OneByOne, Pick, PickThen, Shield};
use crate::entering::apart;
use crate::entering::{Arrival, Entering, Then};
use crate::event::*;
use crate::face_down::FaceDown;
use crate::held::Held;
use crate::history::{looks_back, reaches_out, watches_mana, works_outside, Batch, Limited, Past};
use crate::layers::{about, defines_power, Basis, Start};
use crate::loops::Watch;
use crate::mana::{AnyMana, Mana, ManaPool};
use crate::mastery::{Mastery, Reign};
use crate::merging::Component;
use crate::opening::Opening;
use crate::payment::Mixing;
use crate::phasing::Phased;
use crate::picking::{Piles, Selecting};
use crate::players::Ruled;
use crate::pricing::changes_prices;
use crate::random::Proliferating;
use crate::rng::Rng;
use crate::states::watches_states;
use crate::stickers::{Placed, Sticking};
use crate::tapped::{minds_basics, watches_taps, Yield};
use crate::titles::{is_ordinary, Status, Venturing};
use crate::triggers::{Delayed, Waiting};
use crate::types::*;
use crate::voting::Voting;
use crate::wording::{rewords, Rewording};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

/// Numbers that differ between formats. The rules themselves do not change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameConfig {
    pub starting_life: i32,
    /// Starting life in a game with more than two players, if that is another
    /// number (rule 903.12f).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multiplayer_life: Option<i32>,
    pub starting_hand: u32,
    pub max_hand_size: u32,
    pub poison_to_lose: u32,
    /// Whether the first mulligan costs no card. If empty, it is free with
    /// more than two players (rule 103.5c).
    pub free_mulligan: Option<bool>,
    /// Who starts. Random if empty.
    pub first_player: Option<PlayerId>,
    /// This player decides who starts, such as the one who lost the last game of a
    /// match (rule 103.1). Without effect together with `first_player`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chooses_first: Option<PlayerId>,
    /// Combat damage from one commander that makes a player lose (rule 903.10a).
    /// With 0 it never does (rule 903.12h).
    pub commander_damage: u32,
    /// How many cards a deck needs, for a companion that wants more.
    pub min_deck: u32,
    /// Everybody puts a random card of their deck at stake, and the winner owns
    /// them all at the end (rule 407). This only exists inside the game.
    #[serde(skip_serializing_if = "is_false")]
    pub ante: bool,
}

impl Default for GameConfig {
    fn default() -> Self {
        GameConfig {
            starting_life: 20,
            multiplayer_life: None,
            starting_hand: 7,
            max_hand_size: 7,
            poison_to_lose: 10,
            free_mulligan: None,
            first_player: None,
            chooses_first: None,
            commander_damage: 21,
            min_deck: 60,
            ante: false,
        }
    }
}

impl GameConfig {
    /// The numbers of Commander: 40 life (rule 903.7).
    pub fn commander() -> Self {
        GameConfig {
            starting_life: 40,
            min_deck: 100,
            ..Self::default()
        }
    }
}

/// The cards that a player has in hand and library, the one that they would draw
/// next first. Only for after the game.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unplayed {
    pub hand: Vec<CardId>,
    pub library: Vec<CardId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub life: i32,
    /// Poison, energy, experience and so on.
    pub counters: BTreeMap<String, u32>,
    pub mana: ManaPool,
    /// The part of `mana` that has something special about it.
    pub marked: Vec<Mana>,
    /// The last entry is the top card.
    pub library: Vec<ObjectId>,
    pub hand: Vec<ObjectId>,
    pub graveyard: Vec<ObjectId>,
    /// Emblems, and commanders that are not in the game right now.
    pub command: Vec<ObjectId>,
    /// The sideboard.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outside: Vec<ObjectId>,
    /// Their cards in the ante zone (rule 407).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ante: Vec<ObjectId>,
    /// There are always more of these outside the game.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) endless: Vec<CardId>,
    /// The Attraction deck. The last one is on top.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) attractions: Vec<Attraction>,
    /// The sheets of stickers that they can use (rule 123.2c).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) sheets: Vec<CardId>,
    /// What they noted as they drafted their cards.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drafted: Vec<DraftNote>,
    /// See [`Condition::PoolUsed`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) pool_used: bool,
    /// The card in the sideboard that they showed before the game, until they
    /// have paid for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) companion: Option<ObjectId>,
    pub lands_played: u32,
    /// Mana that they spent on spells this turn.
    #[serde(default)]
    pub(crate) expended: u32,
    /// Whether they have flipped a coin this turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) flipped: bool,
    pub mulligans: u32,
    pub lost: bool,
    pub(crate) drew_from_empty: bool,
    #[serde(default)]
    pub(crate) draws: Draws,
    /// When their last two upkeeps began.
    #[serde(default)]
    pub(crate) upkeeps: [u64; 2],
    /// Who makes them roll one more die the next time this turn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) extra_dice: Vec<PlayerId>,
    /// How many turns they have begun.
    #[serde(default)]
    pub turns: u32,
    /// The extra ones among them.
    #[serde(default, skip_serializing_if = "crate::cast::is_zero")]
    pub(crate) extra_turns: u32,
    /// Every spell that they have cast.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) has_cast: Vec<CardId>,
    /// Every card that they have cycled.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) has_cycled: Vec<CardId>,
    /// The spells of this player that have resolved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) resolved: Vec<CardId>,
    /// Steps and turns that they skip the next time.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) skips: Vec<Step>,
    /// The names of creatures that have dealt combat damage to them, if a card
    /// asks for that.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) struck_by: Vec<String>,
    /// The same, but only for this turn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) skips_now: Vec<Step>,
    /// What happens as they untap their permanents the next time.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) as_untaps: Vec<(EffectCtx, Vec<Effect>)>,
    #[serde(default)]
    pub(crate) skip_turns: u32,
    /// What doesn't untap in their next untap step, and because of what.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) keeps_tapped: Vec<KeepsTapped>,
    /// What they still had as they left a game that went on without them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) left_with: Option<Unplayed>,
    /// The monarch, dungeons, the Ring and so on.
    #[serde(default, skip_serializing_if = "is_ordinary")]
    pub status: Status,
}

/// A card or token in some zone. Printed values are in the card database and
/// current ones in [`Game::characteristics`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: ObjectId,
    pub card: CardId,
    pub owner: PlayerId,
    /// Controller before control-changing effects.
    pub(crate) controller: PlayerId,
    /// When its controller got it.
    #[serde(default)]
    pub(crate) came: u64,
    /// The moment when it came to its zone, the same for all that came together.
    #[serde(default)]
    pub(crate) since: u64,
    pub token: bool,
    /// What it is a copy of since it is there (rule 707.2).
    pub copies: Option<Arc<Copied>>,
    /// What an effect made it a copy of. Follows from the floating effects.
    pub becomes: Option<Arc<Copied>>,
    pub face_down: Option<FaceDown>,
    /// What it is while it is face down, if an effect said more than that
    /// (rule 708.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) looks: Option<Arc<Copied>>,
    /// Players who may look at it, apart from the controller of a permanent.
    pub(crate) seen_by: Vec<PlayerId>,
    /// So may whoever controls the permanent that exiled it (rule 702.75a).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) seen_with: bool,
    pub zone: Zone,
    pub timestamp: u64,
    pub tapped: bool,
    pub damage: u32,
    pub(crate) deathtouched: bool,
    /// Regeneration shields: which spells and abilities made them.
    pub(crate) regeneration: Vec<ObjectId>,
    /// It doesn't untap during its controller's next untap step.
    #[serde(default)]
    pub(crate) stays_tapped: u32,
    /// The players who exerted this since their last untap step.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) exerted_by: Vec<PlayerId>,
    pub counters: BTreeMap<String, u32>,
    /// When counters of each kind were last put on it.
    pub(crate) counter_times: BTreeMap<String, u64>,
    pub attached_to: Option<ObjectId>,
    /// The player that this Aura is attached to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_player: Option<PlayerId>,
    /// The creature that it is paired with (rule 702.95).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paired_with: Option<ObjectId>,
    /// The kinds of dice and the results that are stored on it (rule 706.8).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stored: Vec<(u32, u32)>,
    /// Who controlled both of them when they were paired.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) paired_by: Option<PlayerId>,
    /// The numbers that are lit up on this Attraction card.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) lights: Vec<u8>,
    /// See [`Effect::NoteObjects`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) noted: Vec<ObjectId>,
    /// See [`Effect::NoteMana`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) noted_mana: Option<ManaPool>,
    /// See [`Effect::ExileSpell`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) was_spell: Option<Box<(StackItem, CastInfo)>>,
    /// For a spell that somebody else gained control of: who put it onto the
    /// stack. What it becomes is theirs by default (rule 110.2b).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) put_by: Option<PlayerId>,
    /// What its owner has stuck on it (rule 123).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) stickers: Vec<Placed>,
    /// What it has dealt damage to this game.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) hurt: Vec<Target>,
    /// It has dealt damage to whatever.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) dealt_damage: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) dealt_combat_damage: bool,
    /// What had exiled it before it went to the stack or the battlefield.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) was_exiled_by: Option<ObjectId>,
    /// What created this token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) created_by: Option<ObjectId>,
    /// The card with which it was exiled before the game, see [`DraftNote`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) drafted_with: Option<String>,
    /// An effect that looks like an emblem ends then. The number is the turn in
    /// which it began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) passes: Option<(Duration, u32)>,
    /// Who protects this battle (rule 310.9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protector: Option<PlayerId>,
    /// Not controlled continuously since its controller's turn began (rule 302.6).
    pub sick: bool,
    /// How many of its loyalty abilities were activated this turn.
    pub(crate) loyalty_used: u32,
    /// Its abilities with a limit for each turn that were used.
    pub(crate) used_this_turn: Vec<Limited>,
    /// The same for those that can be activated only once.
    pub(crate) used_up: Vec<Limited>,
    /// The modes that were chosen for its abilities, and in which turn. Only
    /// for those that say "that hasn't been chosen".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) modes_chosen: Vec<(Arc<Body>, usize, u32)>,
    /// The last [`ObjectId`] when it last turned over.
    pub(crate) turned: ObjectId,
    /// Whether it was flipped, which matters if it is a flip card or a copy of
    /// one (rule 110.5c).
    pub(crate) flipped: bool,
    /// What was chosen as it entered or by its abilities.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<Arc<Chosen>>,
    /// What was chosen while an effect made it a copy of this. The abilities of
    /// a copy know no other choices (rule 607.5a).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) chosen_as: Option<(Arc<Copied>, Arc<Chosen>)>,
    /// The face that is up: 0 for the card itself, 1 for the first of its
    /// other faces.
    pub side: u8,
    /// The cards and tokens that it is made of, from the top to the bottom, if
    /// it is a melded or merged permanent (rules 713, 731).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub made_of: Vec<Component>,
    /// The unlocked doors of a Room: 1 for the left one and 2 for the right one.
    #[serde(default, skip_serializing_if = "no_doors")]
    pub doors: u8,
    /// How it was cast, for spells and the permanents they become.
    pub cast: CastInfo,
    /// Index into [`Game::commanders`].
    pub commander: Option<u8>,
    /// The source of the effect or cost that exiled it (rule 607.2a).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exiled_by: Option<ObjectId>,
    /// The cards that the ability doing that is printed on, see [`Game::is_linked`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) exiled_through: Vec<CardId>,
    /// Who controlled that source then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exiled_for: Option<PlayerId>,
    /// The copy of its spell in exile, for a prepared permanent (rule 723.3c).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prepared: Option<ObjectId>,
    /// What an emblem says.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

fn no_doors(n: &u8) -> bool {
    *n == 0
}

impl Object {
    /// Removes all damage from it.
    pub(crate) fn heal(&mut self) {
        self.damage = 0;
        self.deathtouched = false;
    }

    /// The card whose printed values this object has now.
    pub fn face(&self) -> CardId {
        match self.face_down {
            Some(f) => f.card(),
            None => self.true_face(),
        }
    }
}

/// Last known information about an object that has moved on (rule 608.2h).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Lki {
    pub object: Object,
    pub chars: Arc<Characteristics>,
    /// The object it became.
    pub became: Option<ObjectId>,
    /// The other cards of a melded or merged permanent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<ObjectId>,
    /// What was attached to it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attached: Vec<ObjectId>,
    /// The zone it went to, where a token doesn't become anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub went: Option<Zone>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StackKind {
    Spell,
    Activated,
    Triggered,
}

/// The chosen part of a spell or ability: one per mode.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub specs: Vec<TargetSpec>,
    pub effects: Vec<Effect>,
    pub targets: Vec<Vec<Target>>,
    /// How a divided amount was split, per entry of `specs`.
    pub divided: Vec<Vec<(Target, u32)>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StackItem {
    /// For spells, also the id of the card on the stack.
    pub id: ObjectId,
    pub controller: PlayerId,
    pub source: ObjectId,
    pub kind: StackKind,
    pub(crate) condition: Option<Condition>,
    /// A chapter ability of a Saga.
    pub(crate) chapter: bool,
    /// The modes that were chosen, in the order of its card.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modes: Vec<usize>,
    pub parts: Vec<Part>,
    /// The same before an effect changed the text of the spell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) printed: Option<Vec<Part>>,
    pub(crate) ctx: EffectCtx,
}

impl StackItem {
    pub fn is_spell(&self) -> bool {
        self.kind == StackKind::Spell
    }
    /// What this is an ability of, if it is one.
    pub(crate) fn ability_of(&self) -> Option<ObjectId> {
        (!self.is_spell()).then_some(self.source)
    }
    pub fn targets(&self) -> impl Iterator<Item = Target> + '_ {
        self.parts.iter().flat_map(|p| p.targets.iter().flatten().copied())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Task {
    /// This player decides who takes the first turn.
    FirstTurn(PlayerId),
    /// A colour has to be chosen for these commanders, the last one first.
    CommanderColors(Vec<u8>),
    /// These players still choose colours for these cards of theirs, the last
    /// one first.
    CircleColors(Vec<(PlayerId, CardId)>),
    /// These players can still show a companion.
    Companions(Vec<PlayerId>),
    /// These players can still start with a conspiracy.
    Conspiracies(Vec<PlayerId>),
    /// Everybody shuffles and draws.
    Deal,
    Hands(Hands),
    /// This player opens one.
    OpenAttraction(PlayerId),
    /// It has entered, unless something else happened.
    Opened {
        player: PlayerId,
        card: ObjectId,
    },
    Mulligans {
        waiting: Vec<PlayerId>,
        again: Vec<PlayerId>,
    },
    Opening(Opening),
    BeginTurn(PlayerId),
    BeginStep(Step),
    EndStep,
    /// What untaps in the untap step does now.
    Untapping,
    Priority,
    Resolve,
    /// Puts a resolved instant or sorcery where it goes.
    FinishSpell(ObjectId),
    /// A mutating creature spell merges with this creature.
    Merge {
        player: PlayerId,
        spell: ObjectId,
        with: ObjectId,
    },
    Cast(Box<Casting>),
    /// Somebody has to protect this battle.
    Protector {
        player: PlayerId,
        battle: ObjectId,
    },
    Effects {
        ctx: EffectCtx,
        queue: VecDeque<Effect>,
    },
    May {
        player: PlayerId,
        ctx: EffectCtx,
        yes: Vec<Effect>,
        no: Vec<Effect>,
        #[serde(default)]
        villainous: bool,
    },
    ChooseMana {
        ctx: EffectCtx,
        who: PlayerId,
        options: Vec<Yield>,
        /// From a mana ability with {T} in its cost.
        taps: bool,
        rule: Option<Arc<ManaRule>>,
    },
    MixMana(Mixing),
    Pick(Pick),
    OneByOne(Box<OneByOne>),
    InYourOrder(Box<InYourOrder>),
    Drawing(Drawing),
    /// This player would lose the game.
    InsteadOfLosing(PlayerId, LossReason),
    /// What saves this player exiles something that dies at the same time.
    SlainAsWell {
        player: PlayerId,
        ctx: EffectCtx,
        queue: VecDeque<Effect>,
    },
    Choosing(Choosing),
    Rewording(Box<Rewording>),
    Voting(Box<Voting>),
    Rolling(Box<Rolling>),
    Flipping(Box<Flipping>),
    Rerolling(Rerolling),
    Rolled(Rolled),
    Select(Selecting),
    Pile(Piles),
    /// This player says who chooses instead of somebody who left (rule 800.4g).
    InTheirPlace {
        by: PlayerId,
        source: ObjectId,
        task: Box<Task>,
    },
    Door(DoorTask),
    /// Somebody looked at cards.
    Seen,
    /// All who were asked to pay have decided.
    Payments(crate::pay::Payments),
    Proliferate(Proliferating),
    Taking(Taking),
    Sharing(Sharing),
    Venture(Venturing),
    /// Permanents that enter once everything about them is known.
    Enter(Entering),
    /// An Aura that was not cast enters attached to one of these players.
    EnchantPlayer {
        aura: ObjectId,
        options: Vec<Choice>,
    },
    Shuffle(PlayerId),
    /// Asks whether a commander goes to the command zone. With `instead` the
    /// answer is kept for the move that comes next.
    CommandZone {
        object: ObjectId,
        to: Zone,
        instead: bool,
    },
    /// Who decides where which permanent goes, see [`crate::detours`].
    Detour(Vec<(PlayerId, ObjectId)>),
    /// Who decides which effect applies to what would be put into a graveyard.
    WhichWay(Vec<Ways>),
    /// Does this again with the same answer, now that this is decided.
    Again(Box<(Task, Option<Choice>)>),
    MayCast(Box<Offer>),
    Sticking(Box<Sticking>),
    /// One of these cards keeps the stickers of the permanent that they were.
    KeepStickers {
        owner: PlayerId,
        all: Vec<ObjectId>,
    },
    /// Tells everybody about it once what was in between is done.
    Emit(Event),
    NewTargets(Retarget),
    Attackers,
    /// The attacking player says whom these creatures attack, which were chosen
    /// for them.
    AttackWhom(Vec<ObjectId>),
    AttackersDeclared,
    /// It can attack one of these, and this player chooses.
    JoinAttack(ObjectId, Vec<Target>, PlayerId),
    /// Under whose control this enters.
    HandOver(ObjectId, PlayerId, Vec<PlayerId>),
    /// What these attackers attack from now on, see [`Effect::Reselect`].
    Reselect(PlayerId, Vec<ObjectId>, bool),
    /// Some of the declared attackers may form bands.
    Bands,
    Blockers(Vec<PlayerId>),
    BlockPiles(Box<BlockPiles>),
    /// The player uses a mana ability of each of these.
    UseManaOf(PlayerId, Vec<ObjectId>),
    Damage(DamageTask),
    /// Starts assigning combat damage from the beginning.
    AssignAgain,
    DealDamage(DamageEvent),
    WearOff,
    /// One of these happens instead of destroying it.
    /// Somebody may create other tokens instead.
    OtherTokens {
        player: PlayerId,
        /// Whose ability it is.
        source: ObjectId,
        options: Vec<Choice>,
    },
    WayOut {
        object: ObjectId,
        ways: Vec<Choice>,
    },
    CleanupCheck,
    /// The turn or this combat phase ends as soon as everything that has to be
    /// checked is (rule 725).
    End(Ending),
}

/// Lets a player play a card from an unusual place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Permission {
    pub object: ObjectId,
    pub player: PlayerId,
    pub free: bool,
    /// Paid instead of the mana cost.
    pub cost: Option<Costs>,
    /// Paid in addition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plus: Option<Costs>,
    /// What this way to cast it is called.
    pub by: String,
    /// Only this face.
    pub side: Option<u8>,
    /// Only after the turn in which it began.
    pub later: bool,
    pub at_sorcery_speed: bool,
    /// Lands cannot be played.
    pub only_cast: bool,
    /// Only as a spell like this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell: Option<Filter>,
    pub any_mana: AnyMana,
    /// Exiled instead of going to the graveyard from the stack.
    #[serde(default)]
    pub exile_after: bool,
    /// Put on the bottom of the library instead.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bottom_after: bool,
    /// What the spells and lands get.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gives: Vec<Modification>,
    /// "You may play one of those cards": which offer this is, and how many of
    /// them can still be played.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<(u64, u32)>,
    /// Only while this is true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
    pub until: Duration,
    pub source: ObjectId,
    /// The turn it began.
    pub since: u32,
}

impl Permission {
    /// To play it as usual, as long as it is there.
    pub fn new(object: ObjectId, player: PlayerId, source: ObjectId, since: u32) -> Self {
        Permission {
            object,
            player,
            free: false,
            cost: None,
            plus: None,
            by: String::new(),
            side: None,
            later: false,
            at_sorcery_speed: false,
            only_cast: false,
            spell: None,
            any_mana: AnyMana::No,
            exile_after: false,
            bottom_after: false,
            gives: vec![],
            offer: None,
            condition: None,
            until: Duration::Forever,
            source,
            since,
        }
    }
}

/// What allows playing a card and is used up by that.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum UsedUp {
    Rule(OnceEachTurn),
    /// See [`Permission::offer`].
    Offer(u64),
}

/// A rule that lets a player play one card each turn, and where it is from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct OnceEachTurn {
    pub source: ObjectId,
    /// The effect that it is from, if it is not a permanent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lasting: Option<u64>,
    pub rule: Arc<MayPlay>,
}

/// Permanents that a player has tapped for mana with priority, one after the
/// other and without doing anything else.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct EarlyTaps {
    /// The game before the first one.
    before: Game,
    /// Where each one is in the history.
    at: Vec<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    #[serde(skip)]
    pub(crate) db: Arc<CardDb>,
    /// Every card of the decks and the tokens they can create.
    pub(crate) used: Vec<CardId>,
    pub(crate) fingerprint: u64,
    pub(crate) config: GameConfig,
    /// The game that is played within this one right now (rule 730).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) subgame: Option<Box<Game>>,
    pub(crate) rng: Rng,
    pub(crate) players: Vec<Player>,
    pub(crate) objects: BTreeMap<ObjectId, Object>,
    pub(crate) lki: BTreeMap<ObjectId, Lki>,
    pub(crate) battlefield: Vec<ObjectId>,
    pub(crate) exile: Vec<ObjectId>,
    /// The last entry is the top.
    pub(crate) stack: Vec<StackItem>,
    /// Spells and abilities that left the stack this turn, for copies of them.
    pub(crate) past: Vec<StackItem>,
    /// What was tapped for convoke or improvise since a spell was announced.
    #[serde(default)]
    pub(crate) helped: Vec<ObjectId>,
    /// For how many symbols of the cost that is being paid life was paid.
    #[serde(default)]
    pub(crate) life_for_mana: u32,
    /// Hidden cards that a player sees until the spell or ability is done.
    #[serde(default)]
    pub(crate) shown: Vec<(PlayerId, ObjectId)>,
    /// Answers to the legend rule that were not carried out yet.
    pub(crate) kept: Vec<ObjectId>,
    pub(crate) floating: Vec<FloatingEffect>,
    pub(crate) shields: Vec<Shield>,
    /// Cards that are exiled until something leaves the battlefield.
    #[serde(default)]
    pub(crate) held: Vec<Held>,
    /// Those that come back now.
    #[serde(default)]
    pub(crate) returning: Vec<Held>,
    /// Permanents that are phased out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) phased: Vec<Phased>,
    pub(crate) prevent_combat_damage: bool,
    pub(crate) permissions: Vec<Permission>,
    /// The rules about one card each turn that were used in this one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) once_each_turn: Vec<OnceEachTurn>,
    pub(crate) commanders: Vec<Commander>,
    /// Answers for commanders that are about to move, and whether they go to
    /// the command zone instead (rule 903.9b).
    pub(crate) diverted: Vec<(ObjectId, bool)>,
    /// Whether these permanents go where their controllers may put them instead
    /// of into a graveyard.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) detours: Vec<(ObjectId, bool)>,
    /// Whose controllers have to decide that first.
    #[serde(skip)]
    pub(crate) undecided: Vec<(PlayerId, ObjectId)>,
    /// Which effect applies to what would be put into a graveyard.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) detours_chosen: Vec<(ObjectId, Choice)>,
    /// Who has to choose that first.
    #[serde(skip)]
    pub(crate) torn: Vec<Ways>,
    /// What is about to enter, see [`Game::as_it_arrives`].
    #[serde(skip)]
    pub(crate) arriving: Option<ObjectId>,
    pub(crate) waiting: Vec<Waiting>,
    pub(crate) delayed: Vec<Delayed>,
    pub(crate) combat: Option<Combat>,
    pub(crate) active: PlayerId,
    /// Whose regular turn came last; extra turns do not change the order.
    pub(crate) regular: PlayerId,
    /// Who took the first turn of the game.
    pub(crate) first: PlayerId,
    /// Whether the turns go round the other way, to the right.
    #[serde(default, skip_serializing_if = "is_false")]
    pub(crate) backwards: bool,
    /// Whether what resolves has let somebody make piles already.
    #[serde(default, skip_serializing_if = "is_false")]
    pub(crate) piled: bool,
    pub(crate) extra_turns: Vec<ExtraTurn>,
    /// What the turn that comes next is, if it is an extra turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    next_extra: Option<ExtraTurn>,
    /// Whether this is an extra turn.
    #[serde(default)]
    pub(crate) is_extra: bool,
    pub(crate) turn: u32,
    /// How things were as it began.
    #[serde(default)]
    pub(crate) turn_start: TurnStart,
    /// The life totals as the latest spell or ability began to resolve.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) life_before: Vec<i32>,
    /// What already asked whether the next turn or step is skipped.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    skip_asked: Vec<ObjectId>,
    pub(crate) step: Step,
    /// Empty until a card cares about it.
    #[serde(default)]
    pub(crate) time: Option<DayTime>,
    /// Spells that the active player cast in the turn before this one.
    #[serde(default)]
    pub(crate) cast_last_turn: usize,
    /// The last one comes next.
    #[serde(default)]
    pub(crate) extra_phases: Vec<ExtraPhase>,
    /// The only creatures that can attack in this phase, if it is such a one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) only_attackers: Option<(EffectCtx, Filter)>,
    /// A combat phase has ended this turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) first_combat_over: bool,
    #[serde(default)]
    pub(crate) second_main_over: bool,
    /// What triggers as the next step begins, because the phase is such a one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    phase_begins: Option<(EffectCtx, Vec<Effect>)>,
    /// Extra steps after this one.
    #[serde(default)]
    pub(crate) extra_steps: Vec<Step>,
    /// In an extra step: the step after it, and whether the phase ends before that.
    #[serde(default)]
    after_extra: Option<(Step, bool)>,
    /// Where the turn goes on after them.
    #[serde(default)]
    resume: Option<Step>,
    pub(crate) priority: PlayerId,
    pub(crate) passes: usize,
    /// What tells an endless loop, see [`crate::loops`].
    #[serde(default)]
    pub(crate) watch: Watch,
    pub(crate) next_id: u32,
    clock: u64,
    pub(crate) agenda: Vec<Task>,
    pub(crate) pending: Option<Decision>,
    pub(crate) result: Option<GameResult>,
    pub(crate) events: Vec<Event>,
    pub(crate) history: Vec<u32>,
    /// See [`crate::history`].
    pub(crate) this_turn: Vec<Arc<Past>>,
    /// The same for the last turn of each player, the latest one at the end.
    #[serde(default)]
    pub(crate) last_turns: Vec<(PlayerId, Arc<Vec<Arc<Past>>>)>,
    /// Whether some static ability may depend on it.
    pub(crate) looks_back: bool,
    /// Whether any card triggers when mana abilities are used.
    #[serde(default)]
    pub(crate) watches_mana: bool,
    /// Whether any card cares about permanents being tapped for mana.
    #[serde(default)]
    pub(crate) watches_taps: bool,
    /// Whether something can only be paid with mana from basic lands.
    #[serde(default)]
    pub(crate) minds_basics: bool,
    /// Whether any card changes what abilities cost.
    #[serde(default)]
    pub(crate) changes_prices: bool,
    /// Whether somebody could have to say where a permanent goes, see [`crate::detours`].
    #[serde(default)]
    pub(crate) asks_where: bool,
    /// Whether a card has such an ability that works in every zone.
    #[serde(default)]
    pub(crate) goes_its_own_way: bool,
    /// Whether something asks which creatures have dealt combat damage.
    #[serde(default)]
    pub(crate) minds_strikes: bool,
    /// What happens just before the first turn of a game that was restarted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) after_restart: Option<Box<Task>>,
    /// What is done about permanents that are about to be destroyed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) ways_chosen: Vec<(ObjectId, Choice)>,
    /// What is created instead of other tokens, for each ability that asks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) tokens_chosen: Vec<(ObjectId, Choice)>,
    /// Who controls whom.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) masteries: Vec<Mastery>,
    /// Whether any ability triggers because something is true (rule 603.8).
    #[serde(default)]
    pub(crate) watches_states: bool,
    /// Whether something in the game changes words in the text of others.
    #[serde(skip)]
    pub(crate) rewords: bool,
    /// The one of those abilities that is resolving, and what it is from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) resolving: Option<(ObjectId, Arc<Ability>)>,
    /// What a mana ability that was just used belongs to, until it adds mana.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) giving: Option<(ObjectId, bool)>,
    /// Whether some trigger works outside the battlefield.
    pub(crate) outside: bool,
    /// Triggers for "one or more" that the current events set off already.
    #[serde(skip)]
    pub(crate) batch: Batch,
    pub(crate) snapshot: Option<Box<Game>>,
    /// In such a snapshot: what was tried then, if somebody has left since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tried: Option<Choice>,
    /// What was tapped for mana with priority just now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) early: Option<Box<EarlyTaps>>,
    #[serde(skip)]
    pub(crate) cache: Arc<CharMap>,
    /// What each permanent is before any effect, as far as that is known.
    #[serde(skip)]
    pub(crate) starts: Arc<BTreeMap<ObjectId, Start>>,
    /// What else `cache` was worked out from.
    #[serde(skip)]
    pub(crate) basis: Arc<Basis>,
    /// The same for cards in other zones that define their own power.
    #[serde(skip)]
    pub(crate) defined: CharMap,
    /// Whether something changes what spells are.
    #[serde(skip)]
    pub(crate) spells_change: bool,
    /// Whether there are such cards in the game.
    #[serde(skip)]
    pub(crate) defines: bool,
    /// Emblems and others that have abilities outside the battlefield, with
    /// those that work there.
    #[serde(skip)]
    pub(crate) beyond: CharMap,
    /// Whether there are cards like that.
    #[serde(skip)]
    pub(crate) reaches: bool,
    /// What is different for each player now.
    #[serde(skip)]
    pub(crate) rules: Vec<Ruled>,
    /// Whether an effect makes a permanent a copy right now.
    pub(crate) copying: bool,
    #[serde(skip, default = "yes")]
    pub(crate) dirty: bool,
    /// See [`Game::hurry`].
    #[serde(skip)]
    hurry: Option<Idle>,
    /// Nothing triggers in this copy, see [`Game::foresee_fight`].
    #[serde(skip)]
    pub(crate) quiet: bool,
}
fn yes() -> bool {
    true
}

/// Says whether this player does nothing with priority now.
pub type Idle = fn(&Game, PlayerId) -> bool;

/// What a player brings to a game, by card name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SeatCards {
    pub deck: Vec<(String, u32)>,
    /// They are not part of the deck. Use them with [`GameConfig::commander`].
    pub commanders: Vec<String>,
    /// Cards outside the game, which a few cards can fetch.
    pub sideboard: Vec<(String, u32)>,
    /// The Attraction deck: "Name", or "Name (2, 6)" for the version of the
    /// card on which these numbers are lit up.
    pub attractions: Vec<(String, u32)>,
    /// Sheets of stickers. If there are more than three, three are chosen at
    /// random as the game starts (rule 123.2a).
    pub stickers: Vec<String>,
    /// What was noted for cards that are about the draft.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub drafted: Vec<DraftNote>,
}

/// One player's side of a position for [`Game::from_position`], by card name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SeatSetup {
    pub life: Option<i32>,
    pub hand: Vec<String>,
    pub battlefield: Vec<String>,
    pub graveyard: Vec<String>,
    /// The first entry is the top card.
    pub library: Vec<String>,
    /// Commanders, in the command zone.
    pub commanders: Vec<String>,
    /// Cards outside the game.
    pub sideboard: Vec<String>,
    /// Cards at stake, if the game is played for ante.
    pub ante: Vec<String>,
    /// The Attraction deck. The first entry is the top card.
    pub attractions: Vec<String>,
    /// Sheets of stickers.
    pub stickers: Vec<String>,
    /// What they noted as they drafted their cards.
    pub drafted: Vec<DraftNote>,
}

impl Player {
    pub(crate) fn new(id: PlayerId, life: i32) -> Player {
        Player {
            id,
            drafted: vec![],
            life,
            counters: BTreeMap::new(),
            mana: ManaPool::default(),
            marked: vec![],
            extra_dice: vec![],
            library: vec![],
            hand: vec![],
            graveyard: vec![],
            command: vec![],
            companion: None,
            outside: vec![],
            ante: vec![],
            endless: vec![],
            attractions: vec![],
            sheets: vec![],
            pool_used: false,
            lands_played: 0,
            expended: 0,
            flipped: false,
            draws: Draws::default(),
            mulligans: 0,
            lost: false,
            drew_from_empty: false,
            upkeeps: [0; 2],
            skips: vec![],
            struck_by: vec![],
            skips_now: vec![],
            as_untaps: vec![],
            keeps_tapped: vec![],
            skip_turns: 0,
            extra_turns: 0,
            turns: 0,
            has_cast: vec![],
            has_cycled: vec![],
            resolved: vec![],
            left_with: None,
            status: Status::default(),
        }
    }
}

/// How long the engine may run without anybody choosing something before it
/// declares the endless loop a draw (rule 104.4b).
const LOOP_LIMIT: u32 = 100_000;

pub(crate) struct Move {
    pub id: ObjectId,
    pub to: Zone,
    pub bottom: bool,
    /// How many cards of the library are above it.
    pub under: u32,
    pub controller: Option<PlayerId>,
    pub tapped: bool,
    /// The permanent or player that it is attached to there.
    pub attach: Option<Target>,
    pub copies: Option<Arc<Copied>>,
    /// The face it has there.
    pub side: u8,
    pub face_down: Option<FaceDown>,
    /// See [`Object::looks`].
    pub looks: Option<Arc<Copied>>,
    /// Who may look at it in exile.
    pub seen_by: Vec<PlayerId>,
    pub seen_with: bool,
    pub chosen: Option<Arc<Chosen>>,
    /// Counters it enters with, on top of what its abilities say.
    pub counters: Vec<(String, u32)>,
    pub with: Option<(Vec<EntersWith>, ObjectId)>,
    /// What it is and has from the moment it enters (rule 611.2e).
    pub gives: Vec<(Vec<Modification>, Duration)>,
    /// How long it is what `copies` says.
    pub until: Option<Duration>,
    /// What it can attack as it enters.
    pub attacks: Vec<Target>,
    /// What exiles it.
    pub by: Option<ObjectId>,
    /// See [`Object::exiled_through`].
    pub through: Vec<CardId>,
    /// The card that it is melded with. `copies` is what they become.
    pub melds: Option<ObjectId>,
}

impl Move {
    pub fn new(id: ObjectId, to: Zone) -> Self {
        Move {
            id,
            to,
            bottom: false,
            under: 0,
            controller: None,
            tapped: false,
            attach: None,
            copies: None,
            side: 0,
            face_down: None,
            looks: None,
            seen_by: vec![],
            seen_with: false,
            chosen: None,
            counters: vec![],
            with: None,
            gives: vec![],
            until: None,
            attacks: vec![],
            by: None,
            through: vec![],
            melds: None,
        }
    }
}

/// Graveyards and exile before something enters from there.
#[derive(Default)]
struct Origin {
    objects: Vec<Object>,
    exile: Vec<ObjectId>,
    graveyards: Vec<Vec<ObjectId>>,
}

/// A turn that is taken after this one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct TurnStart {
    /// How many cards each player had in hand.
    pub hands: Vec<u32>,
    /// What their life totals were.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub life: Vec<i32>,
    /// Which titles they had.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub titles: Vec<(PlayerId, Title)>,
    pub untapped: Vec<ObjectId>,
    /// What could have been declared as an attacker since then.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub able_to_attack: Vec<ObjectId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ExtraTurn {
    pub player: PlayerId,
    /// What happens as it begins.
    pub begins: Option<(EffectCtx, VecDeque<Effect>)>,
}

/// A phase after this one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ExtraPhase {
    /// Its first step.
    pub step: Step,
    /// That is its only one.
    pub alone: bool,
    /// It comes after the first combat phase of the turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub after_first: bool,
    /// It comes after the second main phase of the turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub after_second_main: bool,
    /// What triggers as it begins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub begins: Option<(EffectCtx, Vec<Effect>)>,
    /// The only creatures that can attack in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only: Option<(EffectCtx, Filter)>,
}
impl ExtraPhase {
    pub fn new(step: Step, alone: bool) -> Self {
        ExtraPhase {
            step,
            alone,
            after_first: false,
            after_second_main: false,
            begins: None,
            only: None,
        }
    }
}

/// What doesn't untap in a player's next untap step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct KeepsTapped {
    pub source: ObjectId,
    pub what: Filter,
    /// Not only what that player controls.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub everyones: bool,
}

/// What effects do to a number: life, counters and the like.
#[derive(Clone, Copy)]
enum AmountStep {
    Times(u32),
    Plus(i32),
    Half(u32),
    Becomes(u32),
}

/// What is left of `n` after all of these, in the order that leads to the most
/// or the least. Nothing changes what has become nothing.
fn in_best_order(n: u32, steps: &[AmountStep], more: bool) -> u32 {
    if n == 0 {
        return 0;
    }
    let each = (0..steps.len()).map(|i| {
        let mut rest = steps.to_vec();
        let n = match rest.remove(i) {
            AmountStep::Times(times) => n.saturating_mul(times),
            AmountStep::Plus(plus) => n.saturating_add_signed(plus),
            AmountStep::Half(halves) => n >> halves.min(31),
            AmountStep::Becomes(becomes) => becomes,
        };
        in_best_order(n, &rest, more)
    });
    let best = if more { each.max() } else { each.min() };
    best.unwrap_or(n)
}

pub(crate) enum Settled {
    /// Nothing had to be done.
    Clean,
    /// State-based actions happened; nothing is waiting now.
    Acted,
    /// Tasks were added to the agenda, ending with the one passed in.
    Busy,
}

/// Whether a condition is about what the permanent itself is like.
fn about_this(c: &Condition) -> bool {
    match c {
        Condition::Matches(Sel::This, _) => true,
        Condition::Not(c) => about_this(c),
        Condition::All(all) | Condition::AnyOf(all) => all.iter().any(about_this),
        _ => false,
    }
}

impl Game {
    /// Starts a game. Each deck is a list of card names and counts. The same
    /// arguments and the same choices always give the same game.
    pub fn new(db: Arc<CardDb>, config: GameConfig, decks: &[Vec<(String, u32)>], seed: u64) -> Result<Game, String> {
        Self::with_commanders(db, config, decks, &[], seed)
    }

    /// Starts a game in which players have commanders (rule 903). They are
    /// not part of the decks. Use it with [`GameConfig::commander`].
    pub fn with_commanders(
        db: Arc<CardDb>,
        config: GameConfig,
        decks: &[Vec<(String, u32)>],
        commanders: &[Vec<String>],
        seed: u64,
    ) -> Result<Game, String> {
        let seat = |(i, deck): (usize, &Vec<(String, u32)>)| SeatCards {
            deck: deck.clone(),
            commanders: commanders.get(i).cloned().unwrap_or_default(),
            ..SeatCards::default()
        };
        let seats: Vec<SeatCards> = decks.iter().enumerate().map(seat).collect();
        Self::with_seats(db, config, &seats, seed)
    }

    /// Finds out again what the cards in `used` make necessary.
    fn look_through_used(&mut self) {
        let any = |test: fn(&CardDef) -> bool| self.db.any_side(&self.used, test);
        (self.defines, self.reaches) = (any(defines_power), any(reaches_out));
        (self.looks_back, self.watches_mana) = (any(looks_back), any(watches_mana));
        (self.watches_taps, self.minds_basics) = (any(watches_taps), any(minds_basics));
        (self.changes_prices, self.asks_where) = (any(changes_prices), any(asks_where));
        (self.minds_strikes, self.watches_states) = (any(minds_strikes), any(watches_states));
        (self.rewords, self.outside) = (any(rewords), any(works_outside));
        self.goes_its_own_way = any(goes_its_own_way);
    }

    /// A game without players in which nothing has happened yet.
    pub(crate) fn blank(db: Arc<CardDb>, config: GameConfig, used: Vec<CardId>, seed: u64) -> Game {
        Game {
            fingerprint: db.fingerprint(&used),
            defines: db.any_side(&used, defines_power),
            reaches: db.any_side(&used, reaches_out),
            looks_back: db.any_side(&used, looks_back),
            watches_mana: db.any_side(&used, watches_mana),
            watches_taps: db.any_side(&used, watches_taps),
            minds_basics: db.any_side(&used, minds_basics),
            changes_prices: db.any_side(&used, changes_prices),
            asks_where: db.any_side(&used, asks_where),
            goes_its_own_way: db.any_side(&used, goes_its_own_way),
            minds_strikes: db.any_side(&used, minds_strikes),
            after_restart: None,
            watches_states: db.any_side(&used, watches_states),
            rewords: db.any_side(&used, rewords),
            resolving: None,
            masteries: vec![],
            ways_chosen: vec![],
            tokens_chosen: vec![],
            giving: None,
            outside: db.any_side(&used, works_outside),
            used,
            db,
            rng: Rng::new(seed),
            players: vec![],
            objects: BTreeMap::new(),
            lki: BTreeMap::new(),
            battlefield: vec![],
            exile: vec![],
            stack: vec![],
            past: vec![],
            helped: vec![],
            life_for_mana: 0,
            shown: vec![],
            kept: vec![],
            floating: vec![],
            shields: vec![],
            held: vec![],
            returning: vec![],
            phased: vec![],
            prevent_combat_damage: false,
            permissions: vec![],
            once_each_turn: vec![],
            commanders: vec![],
            diverted: vec![],
            detours: vec![],
            undecided: vec![],
            detours_chosen: vec![],
            torn: vec![],
            arriving: None,
            waiting: vec![],
            delayed: vec![],
            combat: None,
            active: PlayerId(0),
            regular: PlayerId(0),
            first: PlayerId(0),
            backwards: false,
            piled: false,
            extra_turns: vec![],
            next_extra: None,
            is_extra: false,
            turn_start: TurnStart::default(),
            life_before: vec![],
            skip_asked: vec![],
            turn: 0,
            step: Step::Untap,
            time: None,
            cast_last_turn: 0,
            extra_phases: vec![],
            only_attackers: None,
            first_combat_over: false,
            second_main_over: false,
            phase_begins: None,
            extra_steps: vec![],
            after_extra: None,
            resume: None,
            priority: PlayerId(0),
            passes: 0,
            watch: Watch::default(),
            next_id: 1,
            clock: 1,
            agenda: vec![],
            pending: None,
            result: None,
            events: vec![],
            history: vec![],
            this_turn: vec![],
            last_turns: vec![],
            batch: Default::default(),
            snapshot: None,
            tried: None,
            early: None,
            cache: Default::default(),
            starts: Default::default(),
            basis: Default::default(),
            defined: Default::default(),
            spells_change: false,
            beyond: Default::default(),
            rules: vec![],
            copying: false,
            dirty: true,
            hurry: None,
            quiet: false,
            config,
            subgame: None,
        }
    }

    /// Starts a game with everything that players bring along.
    pub fn with_seats(db: Arc<CardDb>, config: GameConfig, seats: &[SeatCards], seed: u64) -> Result<Game, String> {
        if seats.len() < 2 || seats.len() > 8 {
            return Err("a game needs 2 to 8 players".into());
        }
        let mut used = vec![];
        let names = |s: &SeatCards| -> Vec<String> {
            let cards = s.deck.iter().map(|c| &c.0);
            let all = cards.chain(&s.commanders).chain(s.sideboard.iter().map(|c| &c.0));
            let more = s.attractions.iter().map(|c| name_and_lights(&c.0).0.to_string());
            let drafted = s.drafted.iter().flat_map(|n| n.cards().cloned());
            all.cloned()
                .chain(more)
                .chain(s.stickers.iter().cloned())
                .chain(drafted)
                .collect()
        };
        for name in seats.iter().flat_map(names) {
            used.push(db.find(&name).ok_or_else(|| format!("unknown card {name:?}"))?);
        }
        let used = db.with_tokens(&used)?;
        let life = config.multiplayer_life.filter(|_| seats.len() > 2);
        let config = GameConfig {
            starting_life: life.unwrap_or(config.starting_life),
            multiplayer_life: None,
            ..config
        };
        let mut g = Game::blank(db, config, used, seed);
        for (i, seat) in seats.iter().enumerate() {
            let id = PlayerId(i as u8);
            let mut library = vec![];
            let mut outside = vec![];
            for (list, cards, zone) in [
                (&mut library, &seat.deck, Zone::Library),
                (&mut outside, &seat.sideboard, Zone::Outside),
            ] {
                for (name, count) in cards {
                    let card = g.db.find(name).ok_or_else(|| format!("unknown card {name:?}"))?;
                    if g.db.card(card).token || g.db.card(card).is(CardType::Dungeon) {
                        return Err(format!("{name} is a token or a dungeon and cannot be in a deck"));
                    }
                    if g.db.card(card).is_attraction() {
                        return Err(format!("{name} belongs into the Attraction deck"));
                    }
                    if g.db.card(card).is(CardType::Conspiracy) && zone == Zone::Library {
                        return Err(format!("{name} is a conspiracy and belongs into the sideboard"));
                    }
                    if g.db.card(card).only_for_ante && !g.config.ante {
                        continue; // They are removed before the game (rule 407.3).
                    }
                    for _ in 0..*count {
                        list.push(g.new_object(card, id, zone));
                    }
                }
            }
            let each = |(name, n): &(String, u32)| vec![name.clone(); *n as usize];
            let attractions = g.attraction_deck(&seat.attractions.iter().flat_map(each).collect::<Vec<_>>())?;
            let sheets = g.sticker_sheets(&seat.stickers)?;
            g.players.push(Player {
                library,
                outside,
                attractions,
                sheets,
                ..Player::new(id, g.config.starting_life)
            });
            g.take_notes(id, &seat.drafted)?;
            for name in &seat.commanders {
                g.add_commander(id, name, seats.len())?;
            }
        }
        let exists = |p: &PlayerId| (p.0 as usize) < seats.len();
        let (first, chooser) = (g.config.first_player, g.config.chooses_first);
        if !first.iter().chain(&chooser).all(exists) {
            return Err("the first player does not exist".into());
        }
        match (first, chooser) {
            (Some(p), _) => g.start_with(p),
            (None, Some(p)) => {
                (g.active, g.regular, g.first) = (p, p, p);
                g.agenda.push(Task::FirstTurn(p));
            }
            (None, None) => {
                let p = PlayerId(g.rng.below(seats.len()) as u8);
                g.start_with(p);
            }
        }
        g.advance(None);
        Ok(g)
    }

    /// This player takes the first turn. What happens before it comes next (rule 103.2).
    fn start_with(&mut self, first: PlayerId) {
        (self.active, self.regular, self.first) = (first, first, first);
        self.events.push(Event::GameStarted { first });
        let has = |id: &ObjectId| self.db.card(self.objects[id].card).companion.is_some();
        let companions = self.players.iter().flat_map(|p| &p.outside).any(has);
        let plots = |id: &ObjectId| self.db.card(self.objects[id].card).is(CardType::Conspiracy);
        let conspiracies = self.players.iter().flat_map(|p| &p.outside).any(plots);
        self.agenda.push(Task::Deal);
        if conspiracies {
            self.agenda.push(Task::Conspiracies(self.apnap()));
        }
        if companions {
            self.agenda.push(Task::Companions(self.apnap()));
        }
        self.agenda.push(Task::CommanderColors(self.colorless_commanders()));
        self.agenda.push(Task::CircleColors(self.uncircled()));
    }

    /// Rule 103.1. If the chooser has left, the next player decides.
    fn choose_first(&mut self, mut chooser: PlayerId, answer: Option<Choice>) {
        if let Some(Choice::Player(first)) = answer {
            return self.start_with(first);
        }
        if self.player(chooser).lost {
            chooser = self.next_player(chooser);
        }
        let options = self.seats_from(chooser).into_iter().map(Choice::Player).collect();
        self.ask(chooser, DecisionKind::FirstTurn, options, Task::FirstTurn(chooser));
    }

    /// Starts from a given position, in the first main phase of player 1's
    /// turn: for tests, puzzles and tutorials. Nothing triggers for permanents
    /// that are there from the start, and they can attack and use {T} abilities.
    pub fn from_position(db: Arc<CardDb>, config: GameConfig, seats: &[SeatSetup], seed: u64) -> Result<Game, String> {
        let empty = vec![vec![]; seats.len()];
        let config = GameConfig {
            first_player: Some(PlayerId(0)),
            ..config
        };
        let zones = |s: &SeatSetup| {
            let all = [
                &s.hand,
                &s.battlefield,
                &s.graveyard,
                &s.library,
                &s.commanders,
                &s.sideboard,
                &s.ante,
                &s.attractions,
                &s.stickers,
            ];
            let drafted = s.drafted.iter().flat_map(|n| n.cards().cloned());
            all.into_iter().flatten().cloned().chain(drafted).collect::<Vec<_>>()
        };
        let mut used = vec![];
        for name in seats.iter().flat_map(zones) {
            let name = name_and_lights(&name).0;
            used.push(db.find(name).ok_or_else(|| format!("unknown card {name:?}"))?);
        }
        let mut g = Game::new(db, config, &empty, seed)?;
        g.used = g.db.with_tokens(&used)?;
        g.fingerprint = g.db.fingerprint(&g.used);
        g.look_through_used();
        g.events.clear();
        g.this_turn.clear();
        g.pending = None;
        g.agenda.clear();
        g.turn = 1;
        g.players[0].turns = 1;
        for (i, seat) in seats.iter().enumerate() {
            let p = PlayerId(i as u8);
            for (zone, names) in [
                (Zone::Library, &seat.library),
                (Zone::Hand, &seat.hand),
                (Zone::Graveyard, &seat.graveyard),
                (Zone::Battlefield, &seat.battlefield),
                (Zone::Outside, &seat.sideboard),
                (Zone::Ante, &seat.ante),
            ] {
                for entry in names {
                    let name = name_and_lights(entry).0;
                    let card = g.db.find(name).ok_or_else(|| format!("unknown card {name:?}"))?;
                    let id = g.new_object(card, p, zone);
                    if g.db.card(card).is_attraction() {
                        let version = g.attraction_deck(std::slice::from_ref(entry))?.remove(0);
                        g.objects.get_mut(&id).unwrap().lights = version.lights;
                    }
                    g.zone_list(zone, p).unwrap().push(id);
                    if zone == Zone::Battlefield {
                        g.objects.get_mut(&id).unwrap().sick = false;
                        g.enters_with(id, &[], &[], None);
                    }
                }
            }
            for name in &seat.commanders {
                g.add_commander(p, name, seats.len())?;
            }
            let mut attractions = g.attraction_deck(&seat.attractions)?;
            attractions.reverse();
            g.players[i].attractions = attractions;
            g.players[i].sheets = g.sticker_sheets(&seat.stickers)?;
            g.take_notes(p, &seat.drafted)?;
            let pl = &mut g.players[i];
            pl.library.reverse();
            pl.drew_from_empty = false;
            if let Some(life) = seat.life {
                pl.life = life;
            }
        }
        g.events.clear();
        g.dirty = true;
        g.agenda.push(Task::BeginStep(Step::PrecombatMain));
        g.agenda.push(Task::CommanderColors(g.colorless_commanders()));
        g.agenda.push(Task::CircleColors(g.uncircled()));
        g.advance(None);
        Ok(g)
    }

    // ---- What users of the engine call ----

    /// What has to be decided now. Empty when the game is over.
    pub fn decision(&self) -> Option<&Decision> {
        self.pending.as_ref()
    }

    pub fn result(&self) -> Option<GameResult> {
        self.result
    }

    /// Picks option `index` of the current decision and runs the game to the
    /// next one. Returns everything that happened.
    pub fn choose(&mut self, index: usize) -> Result<Vec<Event>, String> {
        if self.subgame.is_some() {
            return self.choose_in_subgame(index);
        }
        let d = self.pending.as_ref().ok_or("the game is over")?;
        let choice = d
            .options
            .get(index)
            .cloned()
            .ok_or_else(|| format!("option {index} does not exist, there are {}", d.options.len()))?;
        let taps = matches!(choice, Choice::TapForMana { .. }) && d.kind == DecisionKind::Priority;
        let player = d.player;
        let mut early = self.early.take();
        if matches!(
            choice,
            Choice::Cast(_) | Choice::CastAs { .. } | Choice::Activate { .. } | Choice::Special { .. }
        ) {
            self.snapshot = None;
            let mut now = self.clone();
            now.early = early.take();
            self.snapshot = Some(Box::new(now));
        } else if taps && early.is_none() {
            let before = self.clone();
            early = Some(Box::new(EarlyTaps { before, at: vec![] }));
        }
        let (at, stack, rng) = (self.history.len(), self.stack.len(), self.rng.clone());
        if !Game::is_idle(d, &choice) {
            self.watch = Watch::default();
        }
        self.pending = None;
        self.history.push(index as u32);
        self.advance(Some(choice));
        if let Some(mut early) = early.filter(|_| taps) {
            let same = |d: &Decision| d.kind == DecisionKind::Priority && d.player == player;
            let settled = self.pending.as_ref().is_some_and(same) && self.stack.len() == stack;
            if settled && self.rng == rng && !self.events.iter().any(|e| self.showed_something(e)) {
                early.at.push(at);
                self.early = Some(early);
            }
        }
        Ok(self.take_events())
    }

    /// Whether somebody may have learned something from this event.
    fn showed_something(&self, e: &Event) -> bool {
        match e {
            Event::Moved { old, from, .. } => {
                let was_secret = |l: &Lki| l.object.face_down.is_some();
                matches!(from, Zone::Library | Zone::Hand) || self.lki.get(old).is_some_and(was_secret)
            }
            Event::Revealed { .. }
            | Event::Scried { .. }
            | Event::Searched { .. }
            | Event::TurnedFaceUp { .. }
            | Event::PlayerLost { .. } => true,
            _ => false,
        }
    }

    /// Like [`Game::choose`], naming the option itself.
    pub fn submit(&mut self, choice: &Choice) -> Result<Vec<Event>, String> {
        let d = self.pending.as_ref().ok_or("the game is over")?;
        let i = d
            .options
            .iter()
            .position(|c| c == choice)
            .ok_or("that is not a legal option now")?;
        self.choose(i)
    }

    /// Whether [`Game::take_back`] works now.
    pub fn can_take_back(&self) -> bool {
        match &self.subgame {
            Some(g) => g.can_take_back(),
            None => self.snapshot.is_some() || self.early.is_some(),
        }
    }

    /// Undoes a spell or ability that is still being announced or paid for
    /// (rule 734.1). With priority it undoes the latest [`Choice::TapForMana`],
    /// as long as the player has done nothing else since then and nobody has
    /// learned anything from it. Several can be undone one after the other.
    pub fn take_back(&mut self) -> Result<Vec<Event>, String> {
        if self.subgame.is_some() {
            return self.take_back_in_subgame();
        }
        if let Some(snap) = self.snapshot.take() {
            *self = *snap;
            self.tried = None;
        } else {
            let early = self.early.take().ok_or("there is nothing to take back")?;
            let EarlyTaps { before, mut at } = *early;
            // The ones before the last happen again.
            let again = before.history.len()..at.pop().unwrap_or_default();
            let again = self.history[again].to_vec();
            *self = before;
            for index in again {
                self.choose(index as usize)?;
            }
        }
        let player = self.pending.as_ref().map_or(self.priority, |d| d.player);
        Ok(vec![Event::ActionTakenBack { player }])
    }

    /// The same when it turns out that it is not possible. It is not offered
    /// again in this decision.
    pub(crate) fn rewind(&mut self, player: PlayerId) {
        let Some(before) = self.snapshot.take() else { return };
        // The choices so far stay part of the replay.
        let history = std::mem::take(&mut self.history);
        let tried = history[before.history.len()] as usize;
        *self = *before;
        self.history = history;
        let other = self.tried.take();
        if let Some(d) = &mut self.pending {
            let same = |c: &Choice| d.options.iter().position(|o| o == c);
            if let Some(tried) = other.as_ref().map_or(Some(tried), same) {
                d.options.remove(tried);
            }
        }
        self.events.push(Event::ActionTakenBack { player });
    }

    /// Events since the last call. [`Game::choose`] already returns them; this
    /// is for the ones from [`Game::new`].
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// Every option index chosen so far. Together with the arguments of
    /// [`Game::new`] this is a complete replay. Conceding is not part of it.
    pub fn history(&self) -> &[u32] {
        &self.history
    }

    /// For copies of a game that a bot plays out in its head: saves the time to
    /// find out what is legal when nobody would do anything. From the next priority
    /// on, passing is the only option where `idle` says so, and elsewhere mana can only
    /// be made while paying for something, as with [`Choice::AutoPay`]. Copies of the
    /// copy hurry as well; a saved game doesn't.
    pub fn hurry(&mut self, idle: Idle) {
        self.hurry = Some(idle);
    }

    /// Reconnects a loaded game to its card data.
    pub fn attach_db(&mut self, db: Arc<CardDb>) -> Result<(), String> {
        let same = self.used.iter().all(|c| c.index() < db.len()) && db.fingerprint(&self.used) == self.fingerprint;
        if !same {
            return Err("this game was saved with different card data".into());
        }
        self.use_db(&db);
        Ok(())
    }

    pub(crate) fn use_db(&mut self, db: &Arc<CardDb>) {
        if let Some(g) = &mut self.subgame {
            g.use_db(db);
        }
        if let Some(s) = &mut self.snapshot {
            s.use_db(db);
        }
        if let Some(e) = &mut self.early {
            e.before.use_db(db);
        }
        self.db = db.clone();
        self.defines = self.db.any_side(&self.used, defines_power);
        self.reaches = self.db.any_side(&self.used, reaches_out);
        self.dirty = true;
        self.refresh();
    }

    /// A copy in which everything `viewer` cannot see is shuffled among the
    /// places it could be. Search bots can play it out without cheating.
    ///
    /// The same seed gives the same guess, wherever the cards really are. It does
    /// know which cards are in the decks of the others; [`Game::guess_decks`]
    /// doesn't.
    pub fn guess_hidden(&self, viewer: PlayerId, seed: u64) -> Game {
        self.guess_decks(viewer, seed, &[])
    }

    /// The same for a player who doesn't know the decks of the others. `decks` has
    /// a guess for each player: all cards that they may have begun with. What
    /// `viewer` has seen of their cards is taken out of it, and the rest fills the
    /// places that `viewer` can't see; if there are too few, some come twice. Their
    /// sideboards become any of these cards.
    /// Without a guess, or with an empty one, the real cards are used.
    ///
    /// For many guesses with the same decks, call this once and then
    /// [`Game::guess_hidden`] of what it returns, which is faster.
    pub fn guess_decks(&self, viewer: PlayerId, seed: u64, decks: &[Vec<CardId>]) -> Game {
        let mut g = self.clone();
        let mut rng = Rng::new(seed);
        let new = decks.iter().flatten().filter(|c| !self.used.contains(c)).copied();
        let new: Vec<CardId> = new.collect::<BTreeSet<_>>().into_iter().collect();
        if !new.is_empty() {
            let more = g.db.with_tokens(&new).unwrap_or(new);
            g.used.extend(more.into_iter().filter(|c| !self.used.contains(c)));
            g.look_through_used();
        }
        if let Some(s) = &mut g.subgame {
            **s = s.guess_decks(viewer, rng.next_u64(), decks);
        }
        let view = self.own_view(viewer);
        let used = view.announcing.map(|a| a.source);
        // A card whose ability is on the stack stays revealed (rule 602.2a).
        let abilities = self.stack.iter().map(|i| i.ctx.source);
        let mut seen: Vec<ObjectId> = view
            .looking_at
            .iter()
            .map(|c| c.id)
            .chain(used)
            .chain(abilities)
            .collect();
        seen.extend(view.decision.iter().flat_map(|d| &d.options).filter_map(|c| match c {
            Choice::Object(id) => Some(*id),
            _ => None,
        }));
        let eyes = self.eyes(viewer);
        for p in 0..g.players.len() {
            g.players[p].left_with = None;
            let pl = &g.players[p];
            let mut ids = pl.library.clone();
            if !eyes.contains(&pl.id) {
                ids.extend(&pl.hand);
            }
            let secret = |o: &&Object| o.owner == pl.id && o.face_down.is_some() && !self.sees(viewer, o.id);
            ids.extend(g.objects.values().filter(secret).map(|o| o.id));
            // Cards the viewer is looking at right now stay as they are.
            ids.retain(|id| !seen.contains(id));
            let mut cards: Vec<_> = ids
                .iter()
                .map(|i| (g.objects[i].card, g.objects[i].commander))
                .collect();
            if let Some(deck) = decks.get(p).filter(|d| !d.is_empty() && !eyes.contains(&pl.id)) {
                let mut left = deck.clone();
                let open = |o: &&Object| o.owner == pl.id && !o.token && o.zone != Zone::Outside;
                for o in g.objects.values().filter(open).filter(|o| !ids.contains(&o.id)) {
                    if let Some(i) = left.iter().position(|c| *c == o.card) {
                        left.swap_remove(i);
                    }
                }
                rng.shuffle(&mut left);
                for (card, _) in cards.iter_mut().filter(|c| c.1.is_none()) {
                    *card = left.pop().unwrap_or_else(|| deck[rng.below(deck.len())]);
                }
                // Nobody has seen their sideboard either, apart from a companion.
                let shown = |id: &ObjectId| seen.contains(id) || pl.companion == Some(*id);
                for id in pl.outside.iter().filter(|id| !shown(id)) {
                    g.objects.get_mut(id).unwrap().card = deck[rng.below(deck.len())];
                }
            }
            // In a fixed order first: where the cards really are makes no difference.
            cards.sort_unstable();
            rng.shuffle(&mut cards);
            for (i, (card, commander)) in ids.iter().zip(cards) {
                let o = g.objects.get_mut(i).unwrap();
                (o.card, o.commander) = (card, commander);
                if let Some(c) = commander {
                    g.commanders[c as usize].object = *i;
                }
            }
        }
        g.rng = Rng::new(rng.next_u64());
        (g.snapshot, g.early) = (None, None);
        g.dirty = true;
        g.refresh();
        g
    }

    pub fn db(&self) -> &Arc<CardDb> {
        &self.db
    }
    /// Identifies the definitions of all cards in this game. The same decks
    /// give the same number until one of their cards is changed.
    pub fn cards_fingerprint(&self) -> u64 {
        self.fingerprint
    }
    pub fn players(&self) -> &[Player] {
        &self.players
    }
    /// What the player has in hand and library, or had as they left the game.
    /// Hidden from the others, and from the player as well.
    pub fn unplayed(&self, p: PlayerId) -> Unplayed {
        let p = self.player(p);
        let cards = |ids: &mut dyn Iterator<Item = &ObjectId>| ids.map(|id| self.objects[id].card.front()).collect();
        p.left_with.clone().unwrap_or_else(|| Unplayed {
            hand: cards(&mut p.hand.iter()),
            library: cards(&mut p.library.iter().rev()),
        })
    }
    pub fn player(&self, p: PlayerId) -> &Player {
        &self.players[p.0 as usize]
    }
    pub fn object(&self, id: ObjectId) -> Option<&Object> {
        self.objects.get(&id)
    }
    pub fn battlefield(&self) -> &[ObjectId] {
        &self.battlefield
    }
    pub fn exile(&self) -> &[ObjectId] {
        &self.exile
    }
    pub fn stack(&self) -> &[StackItem] {
        &self.stack
    }
    pub fn active_player(&self) -> PlayerId {
        self.active
    }
    pub fn turn(&self) -> u32 {
        self.turn
    }
    pub fn step(&self) -> Step {
        self.step
    }
    /// Day or night. Empty until a card cares about it.
    pub fn time(&self) -> Option<DayTime> {
        self.time
    }
    pub fn commanders(&self) -> &[Commander] {
        &self.commanders
    }
    pub fn combat(&self) -> Option<&Combat> {
        self.combat.as_ref()
    }
    /// Current characteristics, or the last known ones if the object is gone.
    pub fn characteristics(&self, id: ObjectId) -> Option<&Characteristics> {
        self.look().chars(id)
    }
    pub fn controller(&self, id: ObjectId) -> Option<PlayerId> {
        self.look().controller(id)
    }

    // ---- Main loop ----

    pub(crate) fn advance(&mut self, mut answer: Option<Choice>) {
        let mut rounds = 0;
        while self.pending.is_none() && self.result.is_none() {
            rounds += 1;
            if rounds > LOOP_LIMIT {
                self.finish(GameResult::Draw);
                break;
            }
            self.refresh();
            if !self.returning.is_empty() {
                self.bring_back();
                self.dirty = true;
                continue;
            }
            if self.phased_and_free() {
                self.phase_in_the_free();
                continue;
            }
            let task = self.agenda.pop().expect("the agenda always ends with the turn");
            // These only ask, or say themselves when they change something.
            let quiet = matches!(
                task,
                Task::Priority | Task::Cast(_) | Task::Pick(_) | Task::Select(_) | Task::Seen | Task::May { .. }
            );
            let (task, with) = match task {
                Task::Again(t) => *t,
                task => (task, answer.take()),
            };
            self.undecided.clear();
            self.torn.clear();
            let before = self.before(&task, &with);
            self.run(task, with);
            self.dirty |= !quiet;
            self.go_back(before);
        }
        self.refresh();
    }

    pub(crate) fn ask(&mut self, player: PlayerId, kind: DecisionKind, options: Vec<Choice>, then: Task) {
        debug_assert!(!options.is_empty(), "no options for {kind:?}");
        self.agenda.push(then);
        let master = self.master_of(player);
        self.pending = Some(Decision {
            player: master,
            acts_for: (master != player).then_some(player),
            kind,
            options,
        });
    }

    /// The first player decides something that the second one does.
    pub(crate) fn ask_for(
        &mut self,
        chooser: PlayerId,
        player: PlayerId,
        kind: DecisionKind,
        options: Vec<Choice>,
        then: Task,
    ) {
        self.ask(chooser, kind, options, then);
        let decision = self.pending.as_mut().unwrap();
        decision.acts_for = (decision.player != player).then_some(player);
    }

    fn run(&mut self, task: Task, answer: Option<Choice>) {
        self.begin_batch();
        match task {
            Task::FirstTurn(chooser) => self.choose_first(chooser, answer),
            Task::CommanderColors(waiting) => self.color_commanders(waiting, answer),
            Task::CircleColors(waiting) => self.circle_colors(waiting, answer),
            Task::Companions(waiting) => self.choose_companions(waiting, answer),
            Task::Conspiracies(waiting) => self.choose_conspiracies(waiting, answer),
            Task::Deal => self.deal(),
            Task::Hands(h) => self.keep_one_hand(h, answer),
            Task::OpenAttraction(p) => self.open_attraction(p),
            Task::Opened { player, card } => self.opened(player, card),
            Task::Mulligans { waiting, again } => self.mulligans(waiting, again, answer),
            Task::Opening(o) => self.go_on_opening(o, answer),
            Task::BeginTurn(p) => self.begin_turn(p),
            Task::BeginStep(s) => self.begin_step(s),
            Task::EndStep => self.end_step(),
            Task::Untapping => self.untap_step(self.active),
            Task::Priority => self.priority_task(answer),
            Task::Resolve => self.resolve_top(),
            Task::FinishSpell(id) => self.finish_spell(id),
            Task::Cast(c) => self.continue_cast(*c, answer),
            Task::Effects { ctx, mut queue } => {
                self.bless();
                self.keep_time();
                if let Some(e) = queue.pop_front() {
                    if let Some(question) = self.before_destroying(&e, &ctx) {
                        queue.push_front(e);
                        self.agenda.push(Task::Effects { ctx, queue });
                        return self.agenda.push(question);
                    }
                    if let Some((object, to)) = self.commander_about_to_move(&e, &ctx) {
                        queue.push_front(e);
                        self.agenda.push(Task::Effects { ctx, queue });
                        self.agenda.push(Task::CommandZone {
                            object,
                            to,
                            instead: true,
                        });
                        return;
                    }
                    let mut rest = ctx.clone();
                    // What asks about the effect before does not change the answer.
                    if !matches!(e, Effect::WhenYouDo(_) | Effect::If { .. }) {
                        rest.did = true;
                    }
                    self.agenda.push(Task::Effects { ctx: rest, queue });
                    self.run_effect(e, ctx);
                    self.diverted.clear();
                    self.tokens_chosen.clear();
                }
            }
            Task::May {
                player,
                ctx,
                yes,
                no,
                villainous,
            } => self.may(player, ctx, (yes, no), villainous, answer),
            Task::ChooseMana {
                ctx,
                who,
                options,
                taps,
                rule,
            } => self.choose_mana(ctx, who, options, taps, rule, answer),
            Task::MixMana(m) => self.mix_mana(m, answer),
            Task::Pick(p) => self.pick(p, answer),
            Task::OneByOne(all) => self.do_next(all),
            Task::InYourOrder(all) => self.in_your_order(all, answer),
            Task::Drawing(d) => self.go_on_drawing(d, answer),
            Task::InsteadOfLosing(p, reason) => self.instead_of_losing(p, reason, answer),
            Task::SlainAsWell { player, ctx, queue } => self.slain_as_well(player, ctx, queue, answer),
            Task::Choosing(c) => self.go_on_choosing(c, answer),
            Task::Rewording(r) => self.go_on_rewording(*r, answer),
            Task::Voting(v) => self.go_on_voting(*v, answer),
            Task::Protector { battle, .. } => self.choose_protector(battle, answer),
            Task::Rolling(r) => self.go_on_rolling(*r, answer),
            Task::Flipping(f) => self.go_on_flipping(*f, answer),
            Task::Rerolling(t) => self.reroll_stored(t, answer),
            Task::Rolled(r) => self.choose_roll(r, answer),
            Task::Select(s) => self.select_some(s, answer),
            Task::Pile(p) => self.take_pile(p, answer),
            Task::InTheirPlace { by, source, task } => self.in_their_place(by, source, task, answer),
            Task::Door(t) => self.go_on_with_door(t, answer),
            Task::Seen => {}
            Task::Payments(all) => self.pay_together(all),
            Task::Proliferate(p) => self.proliferate(p, answer),
            Task::Taking(t) => self.take_picked(t, answer),
            Task::Sharing(s) => self.share_out(s, answer),
            Task::Venture(v) => self.venture(v, answer),
            Task::Enter(e) => self.enter(e),
            Task::EnchantPlayer { aura, options } => self.enchant_player(aura, options, answer),
            Task::Shuffle(p) => self.shuffle(p),
            Task::Detour(open) => self.ask_where(open, answer),
            Task::WhichWay(open) => self.ask_which_way(open, answer),
            Task::Again(_) => unreachable!("it is unpacked before"),
            Task::CommandZone { object, to, instead } => self.command_zone(object, to, instead, answer),
            Task::MayCast(o) => self.may_cast(o, answer),
            Task::Sticking(t) => self.go_on_sticking(*t, answer),
            Task::KeepStickers { owner, all } => self.keep_stickers(owner, all, answer),
            Task::Emit(event) => self.emit(event),
            Task::NewTargets(t) => self.new_targets(t, answer),
            Task::Merge { spell, with, .. } => self.merge(spell, with, answer == Some(Choice::Yes)),
            Task::Attackers => self.declare_attackers(answer),
            Task::AttackWhom(left) => self.attack_whom(left, answer),
            Task::AttackersDeclared => self.attackers_declared(),
            Task::JoinAttack(id, what, by) => self.join_attack(id, what, by, answer),
            Task::HandOver(id, p, who) => self.hand_over(id, p, who, answer),
            Task::Reselect(p, ids, players) => self.reselect(p, ids, players, answer),
            Task::Bands => self.form_bands(answer),
            Task::Blockers(p) => self.declare_blockers(p, answer),
            Task::BlockPiles(p) => self.make_piles(*p, answer),
            Task::UseManaOf(p, left) => self.use_mana_of(p, left, answer),
            Task::Damage(d) => self.combat_damage(d, answer),
            Task::AssignAgain => self.start_combat_damage(self.step == Step::FirstStrikeDamage),
            Task::DealDamage(d) => self.run_damage(d, answer),
            Task::WayOut { object, ways } => self.choose_way_out(object, ways, answer),
            Task::OtherTokens {
                player,
                source,
                options,
            } => self.choose_tokens(player, source, options, answer),
            Task::WearOff => {
                // Rule 514.2.
                let away = self.phased.iter_mut().map(|x| &mut x.object);
                for o in self.objects.values_mut().chain(away) {
                    o.regeneration.clear();
                    let c = self.cache.get(&o.id);
                    if !c.is_some_and(|c| c.restricted(Restriction::KeepsDamage)) {
                        o.damage = 0;
                        o.deathtouched = false;
                    }
                }
                let (turn, active) = (self.turn, self.active);
                let over = |until: &Duration, who: PlayerId, since: u32| match until {
                    Duration::EndOfTurn | Duration::EndOfTurnOr(_) => true,
                    Duration::EndOfYourNextTurn | Duration::EndOfCombatOnYourNextTurn => who == active && since < turn,
                    Duration::NextTurnOf(p) | Duration::EndOfNextTurnOf(p) => {
                        matches!(&**p, Sel::These(p) if p.contains(&Target::Player(active))) && since < turn
                    }
                    Duration::EndOfNextTurn => since < turn,
                    _ => false,
                };
                self.floating.retain(|f| !over(&f.until, f.controller, f.since));
                self.permissions.retain(|x| !over(&x.until, x.player, x.since));
                self.shields.retain(|s| !over(&s.until, s.ctx.controller, s.since));
                self.effects_pass(|o| matches!(&o.passes, Some((until, since)) if over(until, o.owner, *since)));
                self.prevent_combat_damage = false;
                self.dirty = true;
                // "When you lose control of it this turn" looks back at what
                // ends now (rule 603.10d).
                self.refresh();
                self.delayed.retain(|d| !over(&d.until, d.waiting.controller, d.since));
            }
            Task::End(what) => {
                if let Settled::Busy = self.settle_state(&Task::End(what)) {
                    return;
                }
                if self.combat.is_some() {
                    self.combat_ends();
                }
                self.step = Step::EndCombat;
                if what == Ending::Turn {
                    self.extra_phases.clear();
                    self.resume = None;
                    self.step = Step::End;
                }
                self.end_step();
            }
            Task::CleanupCheck => match self.settle(Task::Priority) {
                Settled::Clean => {
                    let next = self.next_turn_player();
                    self.empty_pools(true);
                    self.agenda.push(Task::BeginTurn(next));
                }
                // Rule 514.3a: players get priority, then cleanup repeats.
                Settled::Acted => self.agenda.push(Task::Priority),
                Settled::Busy => {}
            },
        }
    }

    // ---- Turn structure ----

    fn mulligans(&mut self, mut waiting: Vec<PlayerId>, mut again: Vec<PlayerId>, answer: Option<Choice>) {
        match answer {
            Some(Choice::Keep) => {
                let p = waiting.remove(0);
                self.events.push(Event::HandKept { player: p });
                let mut n = self.player(p).mulligans;
                if self.config.free_mulligan.unwrap_or(self.players.len() > 2) {
                    n = n.saturating_sub(1);
                }
                self.agenda.push(Task::Mulligans { waiting, again });
                if n > 0 {
                    let from = self.player(p).hand.clone();
                    self.agenda.push(Task::Pick(Pick::new(
                        p,
                        DecisionKind::ToBottom,
                        from,
                        n,
                        n,
                        PickThen::HandToBottom,
                    )));
                }
                return;
            }
            Some(Choice::Special { object, .. }) => {
                let p = waiting[0];
                let used = self.used_at_mulligans(p).into_iter().find(|(card, _)| *card == object);
                self.agenda.push(Task::Mulligans { waiting, again });
                if let Some((card, effects)) = used {
                    let ctx = EffectCtx::new(card, p);
                    let queue = effects.into();
                    self.agenda.push(Task::Effects { ctx, queue });
                }
                return;
            }
            Some(_) => again.push(waiting.remove(0)),
            None => {}
        }
        if let Some(&p) = waiting.first() {
            let taken = self.player(p).mulligans;
            let mut options = vec![Choice::Keep];
            if taken < self.starting_hand(p) {
                options.push(Choice::Mulligan);
                self.refresh();
                let special = |(object, _)| Choice::Special {
                    object,
                    action: crate::SpecialAction::AtMulligan,
                    cost: Costs::default(),
                };
                options.extend(self.used_at_mulligans(p).into_iter().map(special));
            }
            self.ask(
                p,
                DecisionKind::Mulligan { taken },
                options,
                Task::Mulligans { waiting, again },
            );
        } else if !again.is_empty() {
            for &p in &again {
                self.events.push(Event::Mulligan { player: p });
                let hand = self.player(p).hand.clone();
                self.move_objects(hand.into_iter().map(|c| Move::new(c, Zone::Library)).collect());
                self.shuffle(p);
                self.draw_hand(p);
                self.players[p.0 as usize].mulligans += 1;
            }
            self.agenda.push(Task::Mulligans {
                waiting: again,
                again: vec![],
            });
        }
    }

    fn begin_turn(&mut self, p: PlayerId) {
        if self.player(p).lost {
            let next = self.next_turn_player();
            self.agenda.push(Task::BeginTurn(next));
            return;
        }
        // The turn that was asked about is skipped.
        if self.players[p.0 as usize].skip_turns > 0 && !self.skip_asked.is_empty() {
            self.players[p.0 as usize].skip_turns -= 1;
            self.skip_asked.clear();
            let next = self.next_turn_player();
            self.agenda.push(Task::BeginTurn(next));
            return;
        }
        if self.ask_to_skip(p, None) {
            return;
        }
        let any = Pov::new(self.active, ObjectId(0));
        self.cast_last_turn = self.spells_cast(self.active, &Filter::Any, any);
        let delayed = std::mem::take(&mut self.delayed);
        let mut floating = std::mem::take(&mut self.floating);
        let there = |id: &ObjectId| self.objects.contains_key(id) || self.is_phased_out(*id);
        floating.retain(|f| f.matching.is_some() || !f.rules.is_empty() || f.objects.iter().any(there));
        self.floating = floating;
        self.held.retain(|h| self.objects.contains_key(&h.card));
        self.extra_phases.clear();
        self.first_combat_over = false;
        self.second_main_over = false;
        self.extra_steps.clear();
        self.after_extra = None;
        self.resume = None;
        // Something may still copy it later.
        let waits = |i: &StackItem| delayed.iter().any(|d| d.waiting.ctx.source == i.id);
        self.past.retain(|i| i.is_spell() && waits(i));
        let ended = (self.active, Arc::new(std::mem::take(&mut self.this_turn)));
        self.last_turns.retain(|(p, _)| *p != ended.0);
        self.last_turns.push(ended);
        let turns = self.last_turns.iter().filter(|_| self.looks_back);
        let seen: BTreeSet<ObjectId> = turns
            .flat_map(|(_, all)| all.iter().flat_map(|e| e.chars.keys().copied()))
            .collect();
        self.lki
            .retain(|id, _| seen.contains(id) || delayed.iter().any(|d| d.waiting.ctx.knows_of(*id)));
        self.delayed = delayed;
        self.dirty = true;
        self.active = p;
        self.turn += 1;
        self.mastery_ends(Reign::NextTurn);
        self.mastery_begins(p, Reign::NextTurn);
        self.players[p.0 as usize].turns += 1;
        self.turn_start = TurnStart {
            hands: self.players.iter().map(|p| p.hand.len() as u32).collect(),
            life: self.players.iter().map(|p| p.life).collect(),
            titles: self.titles_now(),
            untapped: (self.battlefield.iter().copied())
                .filter(|id| !self.objects[id].tapped)
                .collect(),
            able_to_attack: vec![],
        };
        for pl in &mut self.players {
            pl.lands_played = 0;
            pl.expended = 0;
            pl.flipped = false;
            pl.draws = Draws::default();
            pl.extra_dice.clear();
        }
        let cache = self.cache.clone();
        let here = self.objects.iter_mut().map(|(id, o)| (cache.get(id), o));
        let away = self.phased.iter_mut().map(|x| (Some(&x.chars), &mut x.object));
        for (now, o) in here.chain(away) {
            if now.is_some_and(|c| c.controller == p) {
                o.sick = false;
            }
            o.loyalty_used = 0;
            o.used_this_turn.clear();
        }
        self.once_each_turn.clear();
        self.players.iter_mut().for_each(|p| p.skips_now.clear());
        let objects = &self.objects;
        self.permissions.retain(|x| objects.contains_key(&x.object));
        let mut floating = std::mem::take(&mut self.floating);
        let mut permissions = std::mem::take(&mut self.permissions);
        floating.retain(|f| !matches!(&f.until, Duration::TurnOf(s) if self.is_about(s)));
        permissions.retain(|x| !matches!(&x.until, Duration::TurnOf(s) if self.is_about(s)));
        (self.floating, self.permissions) = (floating, permissions);
        self.ends_for(p, Duration::YourNextTurn);
        self.events.push(Event::TurnBegan {
            player: p,
            turn: self.turn,
        });
        self.agenda.push(Task::BeginStep(Step::Untap));
        let extra = self.next_extra.take();
        self.is_extra = extra.is_some();
        self.players[p.0 as usize].extra_turns += u32::from(self.is_extra);
        if let Some((ctx, queue)) = extra.and_then(|x| x.begins) {
            self.agenda.push(Task::Effects { ctx, queue });
        }
    }

    /// "If you would begin your draw step, you may skip that step instead. If you
    /// do, ..." Asks for one of these, and then the turn or step begins again.
    fn ask_to_skip(&mut self, p: PlayerId, step: Option<Step>) -> bool {
        let skipping = step.is_some_and(|s| self.players[p.0 as usize].skips.contains(&s));
        let asks = |r: Ruled| {
            let effects = match &r.rule {
                PlayerRule::MaySkipStep { step: s, effects } if Some(*s) == step => effects,
                PlayerRule::MaySkipTurn { effects } if step.is_none() => effects,
                _ => return None,
            };
            (!self.skip_asked.contains(&r.source)).then(|| (r.source, effects.clone()))
        };
        let found = self.look().rules_of(p).cloned().find_map(asks).filter(|_| !skipping);
        let Some((source, mut effects)) = found else {
            self.skip_asked.clear();
            return false;
        };
        let who = Sel::You;
        let (again, skip) = match step {
            Some(step) => (
                Task::BeginStep(step),
                Effect::SkipStep {
                    who,
                    step,
                    this_turn: false,
                },
            ),
            None => (Task::BeginTurn(p), Effect::SkipTurn(who)),
        };
        self.skip_asked.push(source);
        effects.insert(0, skip);
        let ask = Effect::May {
            who: Sel::You,
            effects,
            otherwise: vec![],
            villainous: false,
        };
        self.agenda.push(again);
        self.agenda.push(Task::Effects {
            ctx: EffectCtx::new(source, p),
            queue: vec![ask].into(),
        });
        true
    }

    fn begin_step(&mut self, s: Step) {
        self.watch = Watch::default();
        let p = self.active;
        // The starting player of a two-player game skips the first draw step.
        let first = s == Step::Draw && self.turn == 1 && self.players.len() == 2 && self.resume.is_none();
        if !first && self.ask_to_skip(p, Some(s)) {
            return;
        }
        let begins = self.phase_begins.take();
        if first || self.skips_step(p, s) {
            let last = if s == Step::BeginCombat { Step::EndCombat } else { s };
            let next = self.step_after(last);
            self.agenda.push(Task::BeginStep(next));
            return;
        }
        self.step = s;
        self.forget_draws(false);
        self.dirty = true; // Something may depend on the step.
        self.passes = 0;
        self.priority = p;
        if s == Step::BeginCombat {
            self.mastery_begins(p, Reign::NextCombat);
            self.combat = Some(Combat::default());
        }
        if s == Step::Untap {
            let mut floating = std::mem::take(&mut self.floating);
            floating.retain(|f| !matches!(&f.until, Duration::UntapStepOf(p) if self.is_about(p)));
            self.floating = floating;
        }
        if s == Step::Upkeep {
            let now = self.tick();
            let last = &mut self.players[p.0 as usize].upkeeps;
            *last = [last[1], now];
            self.ends_for(p, Duration::YourNextUpkeep);
        }
        if s == Step::End {
            self.ends_for(p, Duration::YourNextEndStep);
        }
        self.emit(Event::StepBegan { step: s });
        if let Some((ctx, effects)) = begins {
            let body = Body {
                effects,
                ..Body::default()
            };
            let ability = Arc::new(Ability::from(Triggered::new(Trigger::WhenYouDo, body)));
            self.waiting.push(Waiting::new(ctx.controller, ability, ctx));
        }
        match s {
            Step::Untap => {
                self.phases_change(); // Rule 502.1.
                self.agenda.push(Task::EndStep);
                let also = std::mem::take(&mut self.players[p.0 as usize].as_untaps);
                let also = also.into_iter().map(|(ctx, effects)| Task::Effects {
                    ctx,
                    queue: effects.into(),
                });
                self.agenda.extend(also.rev());
                self.agenda.push(Task::Untapping);
                let before = |r: Ruled| match &r.rule {
                    PlayerRule::BeforeUntapping(e) => Some(Task::Effects {
                        ctx: EffectCtx {
                            that_player: Some(p),
                            ..r.ctx()
                        },
                        queue: e.clone().into(),
                    }),
                    _ => None,
                };
                let before: Vec<Task> = self.look().rules_of(p).filter_map(|r| before(r.clone())).collect();
                self.agenda.extend(before);
                // What turns over now may ask something before that.
                self.time_goes_by(); // Rule 502.2.
                return;
            }
            Step::Draw => {
                self.agenda.push(Task::Priority);
                self.start_drawing(p, 1);
                return;
            }
            Step::PrecombatMain => {
                // Rule 715.3c.
                let sagas: Vec<ObjectId> = self
                    .controlled_by(p)
                    .filter(|id| self.cache[id].last_chapter().is_some())
                    .collect();
                for id in sagas {
                    self.add_counters(id, counters::LORE, 1, p);
                }
                self.agenda.push(Task::Priority);
                return self.time_to_visit(p);
            }
            Step::Cleanup => {
                self.agenda.push(Task::CleanupCheck);
                self.agenda.push(Task::WearOff);
                let hand = self.player(p).hand.clone();
                let most = self.max_hand_size(p).unwrap_or(u32::MAX);
                let over = (hand.len() as u32).saturating_sub(most);
                if over > 0 && !self.player(p).lost {
                    self.agenda.push(Task::Pick(Pick::new(
                        p,
                        DecisionKind::Discard,
                        hand,
                        over,
                        over,
                        PickThen::Discard(crate::effects::Together::default()),
                    )));
                }
                return;
            }
            _ => {}
        }
        self.agenda.push(Task::Priority);
        match s {
            Step::DeclareAttackers => self.agenda.push(Task::Attackers),
            Step::DeclareBlockers => {
                let order = self.apnap().into_iter().filter(|q| *q != p).collect();
                self.agenda.push(Task::Blockers(order));
            }
            Step::FirstStrikeDamage | Step::CombatDamage => self.start_combat_damage(s == Step::FirstStrikeDamage),
            _ => {}
        }
    }

    fn end_step(&mut self) {
        self.empty_pools(false);
        let next = self.step_after(self.step);
        if self.step == Step::EndCombat {
            self.combat_ends();
        }
        if self.step == Step::Upkeep {
            let (p, turn) = (self.active, self.turn);
            let over = |until: &Duration, since: u32| *until == Duration::EndOfYourNextUpkeep && since < turn;
            self.floating
                .retain(|f| !(f.controller == p && over(&f.until, f.since)));
            self.permissions.retain(|x| !(x.player == p && over(&x.until, x.since)));
            self.dirty = true;
        }
        self.agenda.push(Task::BeginStep(next));
    }

    fn combat_ends(&mut self) {
        self.combat = None;
        self.mastery_ends(Reign::NextCombat);
        // Rule 511.3.
        let (turn, active) = (self.turn, self.active);
        let over = |until: &Duration, who: PlayerId, since: u32| match until {
            Duration::EndOfCombat => true,
            Duration::EndOfCombatOnYourNextTurn => who == active && since < turn,
            _ => false,
        };
        self.floating.retain(|f| !over(&f.until, f.controller, f.since));
        self.permissions.retain(|x| !over(&x.until, x.player, x.since));
        self.delayed.retain(|d| !over(&d.until, d.waiting.controller, d.since));
        self.shields.retain(|s| !over(&s.until, s.ctx.controller, s.since));
        self.dirty = true;
    }

    /// See [`Effect::End`]. What is resolving goes on to its end first.
    pub(crate) fn end_now(&mut self, what: Ending, ctx: &EffectCtx) {
        match what {
            Ending::PaidEffect => {
                let ends = |f: &FloatingEffect| {
                    f.source == ctx.source
                        && f.controller == ctx.controller
                        && matches!(f.until, Duration::UntilPaid(_))
                };
                let paid = |d: &Delayed| {
                    d.waiting.ctx.source == ctx.source && d.unless.as_ref().is_some_and(|u| u.0 == ctx.controller)
                };
                if let Some(at) = self.floating.iter().position(ends) {
                    self.floating.remove(at);
                } else if let Some(at) = self.delayed.iter().position(paid) {
                    self.delayed.remove(at);
                }
                self.dirty = true;
                return;
            }
            Ending::Combat if self.combat.is_none() => return,
            _ => {}
        }
        // Rules 725.1a, 725.1b.
        self.waiting.clear();
        self.begin_batch();
        let spells: Vec<ObjectId> = self.stack.iter().filter(|i| i.is_spell()).map(|i| i.id).collect();
        for i in std::mem::take(&mut self.stack) {
            self.past.push(i);
        }
        self.move_objects(spells.into_iter().map(|id| Move::new(id, Zone::Exile)).collect());
        let at = self.agenda.iter().rposition(|t| *t == Task::Priority);
        match at {
            Some(at) => self.agenda[at] = Task::End(what),
            None => self.agenda.insert(0, Task::End(what)),
        }
    }

    /// The step that follows this one, which may begin an extra phase (rule 500.8).
    fn step_after(&mut self, step: Step) -> Step {
        let attacked = self.combat.as_ref().is_some_and(|c| c.attacked);
        let next = match step {
            Step::Untap => Step::Upkeep,
            Step::Upkeep => Step::Draw,
            Step::Draw => Step::PrecombatMain,
            Step::PrecombatMain => Step::BeginCombat,
            Step::BeginCombat => Step::DeclareAttackers,
            Step::DeclareAttackers if attacked => Step::DeclareBlockers,
            Step::DeclareBlockers if self.has_first_strikers() => Step::FirstStrikeDamage,
            Step::DeclareBlockers | Step::FirstStrikeDamage => Step::CombatDamage,
            Step::DeclareAttackers | Step::CombatDamage => Step::EndCombat,
            Step::EndCombat => Step::PostcombatMain,
            Step::PostcombatMain => Step::End,
            // After priority in a cleanup step comes another cleanup step.
            Step::End | Step::Cleanup => Step::Cleanup,
        };
        let last = matches!(
            step,
            Step::Draw | Step::PrecombatMain | Step::EndCombat | Step::PostcombatMain
        );
        let (next, last) = self.after_extra.take().unwrap_or((next, last));
        if let Some(extra) = self.extra_steps.pop() {
            self.after_extra = Some((next, last));
            return extra;
        }
        if !last {
            return next;
        }
        let next = self.resume.take().unwrap_or(next);
        self.only_attackers = None;
        if step == Step::EndCombat {
            self.first_combat_over = true;
            self.extra_phases.iter_mut().for_each(|x| x.after_first = false);
        }
        if step == Step::PostcombatMain {
            self.second_main_over = true;
            self.extra_phases.iter_mut().for_each(|x| x.after_second_main = false);
        }
        let at = (self.extra_phases.iter()).rposition(|x| !x.after_first && !x.after_second_main);
        match at.map(|i| self.extra_phases.remove(i)) {
            Some(extra) => {
                self.resume = Some(next);
                self.after_extra = extra.alone.then_some((next, true));
                self.phase_begins = extra.begins;
                self.only_attackers = extra.only;
                extra.step
            }
            None => next,
        }
    }

    fn next_turn_player(&mut self) -> PlayerId {
        loop {
            let p = self.next_in_line();
            let skips = &mut self.players[p.0 as usize].skip_turns;
            if *skips == 0 {
                return p;
            }
            *skips -= 1;
        }
    }

    fn next_in_line(&mut self) -> PlayerId {
        self.next_extra = None;
        while let Some(x) = self.extra_turns.pop() {
            if !self.player(x.player).lost && !self.has_rule(x.player, &PlayerRule::SkipsExtraTurns) {
                let p = x.player;
                self.next_extra = Some(x);
                return p;
            }
        }
        let next = self.next_player(self.regular);
        let mut skipped = self.seat_after(self.regular, 1);
        while skipped != next {
            self.skip_turn_of(skipped);
            skipped = self.seat_after(skipped, 1);
        }
        self.regular = next;
        next
    }

    /// The seat that comes so many turns after this one.
    pub(crate) fn seat_after(&self, p: PlayerId, turns: usize) -> PlayerId {
        let n = self.players.len();
        let turns = turns % n;
        let i = if self.backwards { n - turns } else { turns };
        PlayerId(((p.0 as usize + i) % n) as u8)
    }

    /// Next player in turn order who is still in the game.
    pub(crate) fn next_player(&self, p: PlayerId) -> PlayerId {
        (1..=self.players.len())
            .map(|i| self.seat_after(p, i))
            .find(|q| !self.player(*q).lost)
            .unwrap_or(p)
    }

    pub(crate) fn living(&self) -> Vec<PlayerId> {
        self.players.iter().filter(|p| !p.lost).map(|p| p.id).collect()
    }

    /// Living players, active player first, then turn order (rule 101.4).
    pub(crate) fn apnap(&self) -> Vec<PlayerId> {
        self.seats_from(self.active)
    }

    /// Everyone who is still in the game in turn order, starting with this
    /// player or whoever comes next.
    pub(crate) fn seats_from(&self, first: PlayerId) -> Vec<PlayerId> {
        (0..self.players.len())
            .map(|i| self.seat_after(first, i))
            .filter(|p| !self.player(*p).lost)
            .collect()
    }

    // ---- Priority ----

    /// State-based actions and waiting triggers, repeated until nothing is
    /// left (rule 117.5). Every grant of priority goes through here.
    fn settle(&mut self, again: Task) -> Settled {
        let acted = match self.settle_state(&again) {
            Settled::Busy => return Settled::Busy,
            acted => acted,
        };
        self.resolving = None;
        self.check_states();
        if self.quiet {
            self.waiting.clear();
        }
        if self.waiting.is_empty() {
            return acted;
        }
        self.agenda.push(again);
        self.place_trigger(None);
        Settled::Busy
    }

    /// Only the state-based actions.
    fn settle_state(&mut self, again: &Task) -> Settled {
        let mut acted = false;
        loop {
            let before = self.agenda.len();
            let Some(picks) = self.state_based_actions() else {
                break;
            };
            // What else happens with them, such as a token for what was exiled
            // instead of dying.
            let more = self.agenda.split_off(before.min(self.agenda.len()));
            acted = true;
            if self.result.is_some() {
                return Settled::Busy;
            }
            self.dirty = true;
            self.refresh();
            if !picks.is_empty() || !more.is_empty() || !self.returning.is_empty() {
                self.agenda.push(again.clone());
                self.agenda.extend(more);
                self.agenda.extend(picks.into_iter().rev());
                return Settled::Busy;
            }
        }
        if acted {
            Settled::Acted
        } else {
            Settled::Clean
        }
    }

    fn priority_task(&mut self, answer: Option<Choice>) {
        let Some(choice) = answer else {
            if let Settled::Busy = self.settle(Task::Priority) {
                return;
            }
            if self.player(self.priority).lost {
                self.priority = self.next_player(self.priority);
            }
            self.shown.clear();
            if self.goes_on_for_ever() {
                self.finish(GameResult::Draw);
                return;
            }
            let options = match self.hurry {
                Some(idle) if idle(self, self.priority) => vec![Choice::Pass],
                _ => self.priority_options(self.priority),
            };
            self.ask(self.priority, DecisionKind::Priority, options, Task::Priority);
            return;
        };
        if let Choice::Trigger { index, .. } = choice {
            self.agenda.push(Task::Priority);
            self.place_trigger(Some(index));
            return;
        }
        let p = self.priority;
        if choice == Choice::Pass {
            self.passes += 1;
            if self.passes < self.living().len() {
                self.priority = self.next_player(p);
                self.agenda.push(Task::Priority);
            } else if self.stack.is_empty() {
                self.agenda.push(Task::EndStep);
            } else {
                self.passes = 0;
                self.priority = self.active;
                self.agenda.push(Task::Priority);
                self.agenda.push(Task::Resolve);
            }
            return;
        }
        self.passes = 0;
        self.agenda.push(Task::Priority);
        match choice {
            Choice::PlayLand(id) => self.play_land(p, id, 0),
            Choice::PlayLandAs { object, side, .. } => self.play_land(p, object, side),
            Choice::TapForMana { .. } => {
                let more = self.use_mana_ability(p, &choice);
                self.agenda.extend(more);
            }
            Choice::Cast(id) => self.cast_by_way(p, id, 0),
            Choice::CastAs { object, way, .. } => self.cast_by_way(p, object, way),
            Choice::Activate { object, ability } => self.begin_activate(p, object, ability),
            Choice::Special { .. } => self.begin_special(p, &choice),
            other => unreachable!("{other:?} is never offered with priority"),
        }
    }

    fn priority_options(&self, p: PlayerId) -> Vec<Choice> {
        let mut out = vec![Choice::Pass];
        let pl = self.player(p);
        out.extend(self.land_choices(p));
        for id in pl.hand.iter().copied().chain(self.cards_elsewhere(p)) {
            let ways = self.cast_ways(p, id);
            if !ways.is_empty() {
                out.extend(self.cast_choices(p, id, &ways, false));
            }
        }
        // "{3}{B/G}{B/G}: Put this card from exile onto the battlefield tapped."
        let mine_in_exile = |id: &ObjectId| {
            let o = &self.objects[id];
            o.owner == p && o.face_down.is_none()
        };
        for id in self
            .usable_by(p)
            .chain(pl.hand.iter().copied())
            .chain(pl.graveyard.iter().copied())
            .chain(pl.command.iter().copied())
            .chain(self.exile.iter().copied().filter(mine_in_exile))
            .chain(self.stack.iter().filter(|i| i.is_spell()).map(|i| i.id))
        {
            for ability in self.activatable(p, id) {
                out.push(Choice::Activate { object: id, ability });
            }
        }
        out.extend(self.special_choices(p));
        if self.hurry.is_none() {
            out.extend(self.mana_choices(p));
        }
        out
    }

    fn play_land(&mut self, p: PlayerId, id: ObjectId, side: u8) {
        let (used, gives) = self.used_for_land(p, id, side);
        self.use_up(p, used);
        self.put_land(p, id, side, gives);
    }

    pub(crate) fn put_land(&mut self, p: PlayerId, id: ObjectId, side: u8, gives: Vec<Modification>) {
        self.players[p.0 as usize].lands_played += 1;
        let (enters, gives) = crate::effects::apart_entering(gives);
        self.enter(Entering {
            all: vec![Arrival {
                side,
                with: (!enters.is_empty()).then_some((enters, id)),
                gives: match gives.is_empty() {
                    true => vec![],
                    false => vec![(gives, Duration::Forever)],
                },
                ..Arrival::new(id, p)
            }],
            then: Then::LandPlayed(p),
        });
    }

    fn cast_by_way(&mut self, p: PlayerId, id: ObjectId, way: usize) {
        let way = self.cast_ways(p, id).swap_remove(way);
        self.begin_cast(p, id, way);
    }

    pub(crate) fn sorcery_timing(&self, p: PlayerId) -> bool {
        // An ability is on the stack until it has resolved (rule 608.2n).
        let resolves = |t: &Task| matches!(t, Task::Effects { .. });
        p == self.active && self.step.is_main() && self.stack.is_empty() && !self.agenda.iter().any(resolves)
    }

    // ---- State changes that everything else is built from ----

    pub(crate) fn look(&self) -> Look<'_> {
        Look::new(self, &self.cache)
    }

    /// Whether an effect goes on. One that would be over as it begins does
    /// nothing at all (rule 611.2b).
    pub(crate) fn lasts(&self, until: &Duration, source: ObjectId, you: PlayerId) -> bool {
        let look = self.look();
        match until {
            Duration::While(c) => look.condition(c, &EffectCtx::new(source, you)),
            Duration::WhileThis(f) => {
                self.cache.contains_key(&source) && look.matches(source, f, Pov::new(you, source))
            }
            _ => true,
        }
    }

    /// Two creatures of this player that are not paired yet (rule 702.95c).
    pub(crate) fn pair(&mut self, a: ObjectId, b: ObjectId, p: PlayerId) {
        let free = |id: ObjectId| {
            let c = self.cache.get(&id);
            c.is_some_and(|c| c.is_creature() && c.controller == p) && self.objects[&id].paired_with.is_none()
        };
        if a == b || !free(a) || !free(b) {
            return;
        }
        for (one, other) in [(a, b), (b, a)] {
            let o = self.objects.get_mut(&one).unwrap();
            (o.paired_with, o.paired_by) = (Some(other), Some(p));
        }
        self.dirty = true;
    }

    /// Creatures are not paired any more once one of them is gone, is no
    /// creature or has another controller (rule 702.95e).
    fn part_pairs(&mut self) -> bool {
        let mut over = vec![];
        for id in &self.battlefield {
            let o = &self.objects[id];
            let Some(other) = o.paired_with else { continue };
            // What phases out is not seen any more, either (rule 702.26f).
            let still = |id: &ObjectId| {
                let c = self.cache.get(id);
                c.is_some_and(|c| c.is_creature() && Some(c.controller) == o.paired_by)
            };
            over.extend((!still(id) || !still(&other)).then_some([*id, other]));
        }
        for id in over.iter().flatten() {
            if let Some(o) = self.objects.get_mut(id) {
                (o.paired_with, o.paired_by) = (None, None);
            }
        }
        !over.is_empty()
    }

    /// Ends effects that last "for as long as" something is true (rule 611.2b).
    fn end_what_is_over(&mut self) -> bool {
        let gone: Vec<bool> = (self.permissions.iter())
            .map(|x| !self.lasts(&x.until, x.source, x.player))
            .collect();
        let over: Vec<(bool, Vec<ObjectId>)> = (self.floating.iter())
            .map(|f| match &f.until {
                Duration::WhileIt(filter) => {
                    let look = self.look();
                    let pov = Pov::new(f.controller, f.source);
                    let still = |id: &&ObjectId| self.objects.contains_key(id) && look.matches(**id, filter, pov);
                    let left: Vec<ObjectId> = f.objects.iter().filter(still).copied().collect();
                    (left.is_empty(), left)
                }
                Duration::UntilUnattached => {
                    let off = |id: &ObjectId| self.objects.get(id).is_some_and(|o| o.attached_to.is_none());
                    let there = |id: &&ObjectId| self.objects.contains_key(id) || self.is_phased_out(**id);
                    let left: Vec<ObjectId> = f.objects.iter().filter(there).filter(|id| !off(id)).copied().collect();
                    (left.is_empty(), left)
                }
                until => (!self.lasts(until, f.source, f.controller), f.objects.clone()),
            })
            .collect();
        if !self.shields.is_empty() {
            let mut shields = std::mem::take(&mut self.shields);
            shields.retain(|s| self.lasts(&s.until, s.ctx.source, s.ctx.controller));
            self.shields = shields;
        }
        let mut n = 0;
        self.permissions.retain(|_| {
            n += 1;
            !gone[n - 1]
        });
        let mut changed = false;
        let mut each = over.into_iter();
        self.floating.retain_mut(|f| {
            let (over, left) = each.next().unwrap();
            changed |= over || left.len() < f.objects.len();
            f.objects = left;
            !over
        });
        changed
    }

    /// Brings characteristics up to date if anything changed.
    pub(crate) fn refresh(&mut self) {
        if !self.dirty {
            debug_assert_eq!(
                self.beyond,
                self.kept(self.acting_elsewhere()),
                "a change was not reported"
            );
            debug_assert_eq!(*self.cache, self.compute_characteristics(), "a change was not reported");
            debug_assert_eq!(self.rules, self.rules_for_players(), "a change was not reported");
            debug_assert_eq!(self.defined, self.work_out_elsewhere().0, "a change was not reported");
            return;
        }
        let old = self.cache.clone();
        self.work_out();
        while self.end_what_is_over() || self.part_pairs() {
            self.work_out();
        }
        self.note_seen();
        self.dirty = false;
        // A change of control makes a creature summoning sick and removes it from combat.
        let changes = !Arc::ptr_eq(&old, &self.cache);
        let changed: Vec<ObjectId> = (self.cache.iter().filter(|_| changes))
            .filter(|(id, c)| old.get(id).is_some_and(|o| o.controller != c.controller))
            .map(|(id, _)| *id)
            .collect();
        for id in &changed {
            let now = self.tick();
            let o = self.objects.get_mut(id).unwrap();
            (o.sick, o.came) = (true, now);
            self.remove_from_combat(*id);
        }
        if self.combat.is_some() && changes {
            let stopped = |is: fn(&Characteristics) -> bool| -> Vec<ObjectId> {
                let was = |id: &ObjectId| old.get(id).is_some_and(|o| is(o));
                let all = self.cache.iter().filter(|(id, c)| !is(c) && was(id));
                all.map(|(id, _)| *id).collect()
            };
            let (no_fighters, not_attackable) = (stopped(|c| c.can_fight()), stopped(|c| c.can_be_attacked()));
            no_fighters.into_iter().for_each(|id| self.stop_fighting(id));
            not_attackable.into_iter().for_each(|id| self.stop_being_attacked(id));
        }
        if self.dirty {
            self.refresh();
        }
        // Whoever lost it looks back at it (rule 603.10d), whoever gains it has it already.
        let now = (!changed.is_empty()).then(|| self.cache.clone());
        for object in changed {
            let (from, to) = (old[&object].controller, self.cache.get(&object).map(|c| c.controller));
            let ev = Event::ControlChanged { object, from, to };
            self.collect_triggers(&ev, &old, true);
            if let Some(now) = &now {
                self.collect_triggers(&ev, now, false);
            }
            self.events.push(ev);
        }
        self.check_states();
    }

    /// What everything is now, and what follows for the players.
    fn work_out(&mut self) {
        let beyond = self.acting_elsewhere();
        if self.follows_from_basis() && self.same_basis(&beyond) && self.still_right() {
            debug_assert!(self.copies_are_noted(), "a copy was not noted");
            debug_assert_eq!(*self.cache, self.compute_characteristics(), "an effect looks at more");
            return;
        }
        self.note_copies();
        self.note_basis(&beyond);
        self.beyond = beyond;
        self.work_out_all();
        // "Cards in graveyards lose all abilities."
        let left = self.kept(self.beyond.clone());
        if left != self.beyond {
            self.beyond = left;
            self.work_out_all();
        }
    }

    /// Whether the rules for players and the cards elsewhere are what they were.
    fn still_right(&self) -> bool {
        self.rules == self.rules_for_players() && {
            let (defined, spells_change) = self.work_out_elsewhere();
            self.defined == defined && self.spells_change == spells_change
        }
    }

    /// A permanent may look at a card somewhere else that looks at the permanents, or at a
    /// rule for its player ("your devotion is increased by one"), so this goes on until those
    /// stay what they are.
    fn work_out_all(&mut self) {
        for _ in 0..8 {
            let (cache, looked) = self.work_out_layers();
            self.cache = Arc::new(cache);
            self.note_found(looked);
            let rules = self.rules_for_players();
            let same_rules = rules == self.rules;
            self.rules = rules;
            let (now, spells_change) = self.work_out_elsewhere();
            let same = same_rules && now == self.defined;
            (self.defined, self.spells_change) = (now, spells_change);
            if same {
                return;
            }
        }
        self.note_found(about::OUTSIDE);
    }

    pub(crate) fn controlled_by(&self, p: PlayerId) -> impl Iterator<Item = ObjectId> + '_ {
        self.battlefield
            .iter()
            .copied()
            .filter(move |id| self.cache.get(id).is_some_and(|c| c.controller == p))
    }

    /// The permanents that may have abilities for this player: their own, and
    /// those with an ability that others may activate.
    pub(crate) fn usable_by(&self, p: PlayerId) -> impl Iterator<Item = ObjectId> + '_ {
        let shared = |a: &Arc<Ability>| matches!(&**a, Ability::Activated(a) if a.by.is_some());
        let of = move |id: &ObjectId| {
            (self.cache.get(id)).is_some_and(|c| c.controller == p || c.abilities.iter().any(shared))
                || self.borrows(p, *id)
        };
        self.battlefield.iter().copied().filter(of)
    }

    /// Takes a spell or ability off the stack. It can still be copied.
    pub(crate) fn off_stack(&mut self, id: ObjectId) -> Option<StackItem> {
        let at = self.stack.iter().position(|i| i.id == id)?;
        let item = self.stack.remove(at);
        self.past.push(item.clone());
        Some(item)
    }

    pub(crate) fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// Whatever this object does counts as newer than everything before (rule
    /// 613.7), and what its stickers do as newer still (rule 613.7k).
    pub(crate) fn new_timestamp(&mut self, id: ObjectId) {
        let time = self.tick();
        if let Some(o) = self.objects.get_mut(&id) {
            o.timestamp = time;
        }
        self.renew_stickers(id);
    }

    pub(crate) fn new_id(&mut self) -> ObjectId {
        self.next_id += 1;
        ObjectId(self.next_id)
    }

    /// The side of `card` is the face it starts with.
    pub(crate) fn new_object(&mut self, card: CardId, owner: PlayerId, zone: Zone) -> ObjectId {
        let id = self.new_id();
        let timestamp = self.tick();
        self.objects.insert(
            id,
            Object {
                id,
                card: card.front(),
                side: card.side(),
                doors: 0,
                made_of: vec![],
                owner,
                controller: owner,
                came: timestamp,
                since: self.batch.start,
                token: self.db.card(card).token,
                copies: None,
                becomes: None,
                face_down: None,
                looks: None,
                seen_by: vec![],
                seen_with: false,
                zone,
                timestamp,
                tapped: false,
                damage: 0,
                deathtouched: false,
                regeneration: vec![],
                stays_tapped: 0,
                exerted_by: vec![],
                counters: BTreeMap::new(),
                counter_times: BTreeMap::new(),
                attached_to: None,
                on_player: None,
                paired_with: None,
                paired_by: None,
                stored: vec![],
                lights: vec![],
                noted: vec![],
                noted_mana: None,
                was_spell: None,
                put_by: None,
                stickers: vec![],
                hurt: vec![],
                dealt_damage: false,
                dealt_combat_damage: false,
                was_exiled_by: None,
                created_by: None,
                drafted_with: None,
                passes: None,
                protector: None,
                sick: true,
                loyalty_used: 0,
                used_this_turn: vec![],
                used_up: vec![],
                modes_chosen: vec![],
                turned: ObjectId(0),
                flipped: false,
                chosen: None,
                chosen_as: None,
                cast: CastInfo::default(),
                commander: None,
                exiled_by: None,
                exiled_through: vec![],
                exiled_for: None,
                prepared: None,
                note: String::new(),
            },
        );
        id
    }

    pub(crate) fn zone_list(&mut self, zone: Zone, owner: PlayerId) -> Option<&mut Vec<ObjectId>> {
        let p = &mut self.players[owner.0 as usize];
        match zone {
            Zone::Library => Some(&mut p.library),
            Zone::Hand => Some(&mut p.hand),
            Zone::Graveyard => Some(&mut p.graveyard),
            Zone::Battlefield => Some(&mut self.battlefield),
            Zone::Exile => Some(&mut self.exile),
            Zone::Command => Some(&mut p.command),
            Zone::Outside => Some(&mut p.outside),
            Zone::Ante => Some(&mut p.ante),
            // Spells are listed in `stack` as items, by the casting code.
            Zone::Stack => None,
        }
    }

    /// What is remembered about an object when it goes away now.
    pub(crate) fn last_known(&self, id: ObjectId) -> Option<(ObjectId, Lki)> {
        let object = self.objects.get(&id)?.clone();
        let mut chars = self.look().shared_chars(id)?;
        let who = self.look().controller(id)?;
        if chars.controller != who {
            Arc::make_mut(&mut chars).controller = who;
        }
        let lki = Lki {
            object,
            chars,
            became: None,
            others: vec![],
            attached: vec![],
            went: None,
        };
        Some((id, lki))
    }

    /// Moves objects between zones at the same time. Returns the new ids; a
    /// token that leaves the battlefield has none. After them follow the other
    /// cards of merged permanents.
    pub(crate) fn move_objects(&mut self, moves: Vec<Move>) -> Vec<Option<ObjectId>> {
        if moves.is_empty() {
            // Somebody asks this way all the time. Only time goes on.
            let lasts = !self.floating.is_empty() || !self.permissions.is_empty() || !self.shields.is_empty();
            self.dirty |= lasts || self.watches_states;
            self.refresh();
            self.begin_batch();
            self.bless();
            return vec![];
        }
        self.dirty = true;
        self.refresh();
        let before = self.cache.clone();
        self.begin_batch();
        let mut out = vec![];
        let mut entered: Vec<ObjectId> = vec![];
        let mut marked = vec![];
        let mut given = vec![];
        let mut stolen = vec![];
        let mut opened = vec![];
        let mut attacking = vec![];
        let mut moved: Vec<Event> = vec![];
        let mut plan = moves;
        let mut to_shuffle: BTreeSet<PlayerId> = BTreeSet::new();
        // The other cards of merged permanents, and where they go if the
        // commander goes to the command zone (rule 903.9c).
        let mut others: Vec<ObjectId> = vec![];
        let mut without: BTreeMap<ObjectId, Zone> = BTreeMap::new();
        // Where the cards in a token go if that is somewhere else (rule 731.3e).
        let mut cards_in_it: BTreeMap<ObjectId, Zone> = BTreeMap::new();
        let mut also = vec![];
        plan.retain(|m| match m.face_down {
            _ if m.to != Zone::Battlefield => true,
            Some(how) => !self.cant_enter_face_down(m.id, how, m.looks.as_deref()),
            None => !self.cant_enter(m.id),
        });
        for m in &mut plan {
            if self.cant_go_anywhere_else(m.id, m.to) {
                m.to = Zone::Exile;
            }
            let gone = m.to != Zone::Battlefield && self.objects.get(&m.id).is_some_and(|o| o.cast.exile_after);
            if gone && self.objects[&m.id].zone == Zone::Stack {
                m.to = Zone::Exile; // Flashback and the like (rule 702.34a).
            }
            if !matches!(m.to, Zone::Command | Zone::Stack) && self.is_signature_spell(m.id) {
                m.to = Zone::Command;
            }
            if let Some(how) = m.face_down.filter(|_| m.to == Zone::Battlefield) {
                let p = m.controller.unwrap_or(self.objects[&m.id].owner);
                let chars = self.face_down_base(how, m.looks.as_deref());
                if self.objects[&m.id].zone != Zone::Stack && self.is_unwelcome(m.id, p, chars) {
                    *m = Move::new(m.id, Zone::Exile);
                }
            }
            if m.to == Zone::Graveyard {
                self.note_undecided(m.id);
                let instead = self.instead_of_graveyard(m.id);
                (m.to, m.by) = (instead.to, m.by.or(instead.by));
                m.counters.extend(instead.counters);
                m.bottom |= instead.at == Some(LibraryEnd::Bottom);
                also.extend(instead.then);
                let to = self.where_its_cards_go(m.id);
                cards_in_it.extend(to.filter(|to| *to != m.to).map(|to| (m.id, to)));
                let shuffled = m.to == Zone::Library && instead.at.is_none();
                // Its owner is asked before anything else happens (rule 903.9b).
                let commander = self.objects.get(&m.id).and_then(|o| o.commander);
                let asked = self.diverted.iter().any(|(d, _)| *d == m.id);
                if let Some(c) = commander.filter(|_| !asked && matches!(m.to, Zone::Hand | Zone::Library)) {
                    self.commanders[c as usize].bound_for = Some(BoundFor {
                        to: m.to,
                        bottom: m.bottom,
                        shuffled,
                    });
                    self.diverted.push((m.id, true));
                }
                to_shuffle.extend(shuffled.then(|| self.objects[&m.id].owner));
            }
            if matches!(m.to, Zone::Hand | Zone::Library) && self.diverted.contains(&(m.id, true)) {
                without.insert(m.id, m.to);
                m.to = Zone::Command;
            }
            let stays = matches!(m.to, Zone::Battlefield | Zone::Exile | Zone::Command);
            if !stays && self.objects.get(&m.id).is_some_and(|o| self.is_attraction_card(o)) {
                m.to = Zone::Command;
            }
        }
        let on = |id: &ObjectId| Some((self.objects[id].attached_to?, *id));
        let attached: Vec<_> = self.battlefield.iter().filter_map(on).collect();
        let mut origin = Origin::default();
        for m in &plan {
            let o = self.objects.get(&m.id).filter(|_| m.to == Zone::Battlefield);
            origin
                .objects
                .extend(o.filter(|o| matches!(o.zone, Zone::Graveyard | Zone::Exile)).cloned());
        }
        if !origin.objects.is_empty() {
            origin.exile = self.exile.clone();
            origin.graveyards = self.players.iter().map(|p| p.graveyard.clone()).collect();
        }
        for m in plan {
            let Some(old) = self.objects.get(&m.id).cloned() else {
                out.push(None);
                continue;
            };
            if self.is_conspiracy(&old) {
                out.push(Some(m.id)); // They never leave (rule 315.3).
                continue;
            }
            let (_, mut lki) = self.last_known(m.id).unwrap();
            let on_it = attached.iter().filter(|(to, _)| *to == m.id);
            lki.attached = on_it.map(|(_, id)| *id).collect();
            self.objects.remove(&m.id);
            if let Some(list) = self.zone_list(old.zone, old.owner) {
                list.retain(|i| *i != m.id);
            }
            if old.zone == Zone::Battlefield {
                self.linger(before.get(&m.id).map(|c| &**c));
                self.remember_fight(m.id);
                self.remove_from_combat(m.id);
                self.let_go(m.id);
            }
            let from = old.zone;
            let whose =
                m.by.filter(|_| m.to == Zone::Exile)
                    .and_then(|by| self.look().controller(by));
            // What is left of a merged permanent is its cards.
            let mut parts = old.real_cards();
            if without.contains_key(&m.id) {
                parts.sort_by_key(|(_, commander)| commander.is_none());
            }
            let single = parts.is_empty();
            let mut parts = parts.into_iter();
            let elsewhere = cards_in_it.get(&m.id).copied();
            let first = if elsewhere.is_some() { None } else { parts.next() };
            let (card, token, commander) = match (old.made_of.is_empty(), first) {
                (true, _) => (old.card, old.token, old.commander),
                (false, Some((card, commander))) => (card, false, commander),
                (false, None) => (old.card, true, None),
            };
            let melded = m.copies.as_ref().filter(|_| m.melds.is_some()).map(|c| c.card);
            // A copy of a card can be cast.
            let new = if token && !matches!(m.to, Zone::Battlefield | Zone::Stack) {
                None
            } else {
                Some(self.new_object(melded.unwrap_or(card), old.owner, m.to))
            };
            let other = m.melds.zip(new).and_then(|(other, id)| self.take_for_meld(other, id));
            // Rule 123.5.
            let stickers = match m.to {
                Zone::Library | Zone::Hand | Zone::Outside if single => vec![],
                _ => old.stickers.clone(),
            };
            if let Some(id) = new {
                if !stickers.is_empty() && !m.to.is_secret() {
                    self.move_stickers(stickers.clone(), id);
                }
                let list = self.zone_list(m.to, old.owner);
                if let Some(list) = list {
                    let at = if m.bottom {
                        0
                    } else {
                        list.len().saturating_sub(m.under as usize)
                    };
                    list.insert(at, id);
                }
                let o = self.objects.get_mut(&id).unwrap();
                let keeps = || lki.chars.abilities.iter().any(|a| **a == Ability::KeepsCounters {});
                if !matches!(m.to, Zone::Hand | Zone::Library) && !old.counters.is_empty() && keeps() {
                    o.counters = old.counters.clone();
                }
                o.token = token;
                o.lights = old.lights.clone();
                o.commander = commander.or(other.and_then(|c| c.1));
                for c in commander.into_iter().chain(other.and_then(|c| c.1)) {
                    self.commanders[c as usize].object = id;
                }
                o.face_down = m.face_down;
                o.looks = m.looks;
                o.chosen = commander.and_then(|c| self.commanders[c as usize].chosen());
                o.seen_by = m.seen_by.clone();
                o.seen_with = m.seen_with;
                o.exiled_by = m.by.filter(|_| m.to == Zone::Exile);
                o.exiled_through = m.through.clone();
                o.exiled_for = o.exiled_by.and(whose);
                let on = matches!(m.to, Zone::Stack | Zone::Battlefield);
                o.was_exiled_by = old.exiled_by.or(old.was_exiled_by).filter(|_| on);
                if m.to == Zone::Battlefield {
                    o.copies = m.copies.clone().filter(|_| other.is_none());
                    if let Some(other) = other {
                        let melded = vec![(card, commander), other];
                        let whole = o.components().remove(0);
                        o.made_of = vec![Component { melded, ..whole }];
                    }
                    o.side = m.side;
                    o.flipped = m.side > 0 && self.db.card(card.front()).layout == Layout::Flip;
                    if from == Zone::Stack {
                        o.copies = m.copies.clone().or(old.copies.clone());
                        o.side = old.side;
                        o.face_down = old.face_down;
                        o.cast = old.cast.clone();
                        // What effects gave the spell stays (rule 400.7a).
                        for f in &mut self.floating {
                            f.objects.iter_mut().filter(|x| **x == m.id).for_each(|x| *x = id);
                        }
                        // So does what changes its damage (rule 400.7c).
                        for s in &mut self.shields {
                            s.how.from.follow(m.id, id);
                        }
                        // What was exiled to pay for it is exiled with it.
                        for o in self.objects.values_mut().filter(|o| o.exiled_by == Some(m.id)) {
                            o.exiled_by = Some(id);
                        }
                    }
                    let o = self.objects.get_mut(&id).unwrap();
                    o.controller = m.controller.unwrap_or(old.owner);
                    o.tapped = m.tapped;
                    (o.attached_to, o.on_player) = apart(m.attach);
                    o.chosen = m.chosen.or(o.chosen.take());
                    o.noted = old.noted.clone(); // Chosen as it enters.
                    let you = o.controller;
                    let enters = |g: &mut Game| g.enters_with(id, &entered, &m.counters, m.with.as_ref());
                    match origin.objects.is_empty() {
                        true => enters(self),
                        false => self.enters_from(&mut origin, enters),
                    }
                    given.extend(m.gives.into_iter().map(|g| (id, you, g)));
                    attacking.extend((!m.attacks.is_empty()).then_some((id, m.attacks)));
                    if let Some(until) = m.until {
                        // From now on it is one because of an effect.
                        let o = self.objects.get_mut(&id).unwrap();
                        let copied = std::mem::replace(&mut o.copies, old.copies.clone());
                        let becomes = copied.into_iter().map(Modification::Become).collect();
                        given.push((id, you, (becomes, until)));
                    }
                    entered.push(id);
                    stolen.extend(old.put_by.filter(|_| old.zone == Zone::Stack).map(|p| (id, p)));
                    opened.extend(self.note_doors(id).map(|d| (id, d)));
                    // What was exiled as it was cast or as it entered (rule 607.2).
                    for e in self.exile.clone() {
                        let o = self.objects.get_mut(&e).unwrap();
                        if o.exiled_by == Some(m.id) {
                            o.exiled_by = Some(id);
                        }
                    }
                    // "The permanent it becomes", said before it entered.
                    let waiting = self.delayed.iter_mut().map(|d| &mut d.waiting.ctx);
                    waiting.filter(|c| c.source == m.id).for_each(|c| c.source = id);
                    // "When you do", about what it did as it entered (rule 603.12).
                    let done = self.waiting.iter_mut().filter(|w| w.is_about_a_deed());
                    let done = done.map(|w| &mut w.ctx).filter(|c| c.source == m.id);
                    done.for_each(|c| c.source = id);
                    let lasting = self.floating.iter_mut().filter(|f| f.source == m.id);
                    lasting.for_each(|f| f.source = id);
                } else if m.to == Zone::Stack {
                    o.controller = m.controller.unwrap_or(old.owner);
                    o.side = m.side;
                } else if m.to == Zone::Exile {
                    marked.extend(m.counters.iter().map(|(kind, n)| (id, kind.clone(), *n)));
                }
            }
            let hidden = Zone::is_secret;
            // A face-down card is shown when it leaves (rule 708.9).
            let blank = [FaceDown::Exiled, FaceDown::Agenda].map(Some);
            let secret = hidden(from) || blank.contains(&old.face_down);
            let shown = match new.map(|id| &self.objects[&id]) {
                Some(o) if blank.contains(&o.face_down) => None,
                Some(o) if m.to == Zone::Battlefield || o.face_down.is_some() => Some(o.face()),
                _ => (!(secret && hidden(m.to))).then(|| old.true_face()),
            };
            moved.push(Event::Moved {
                old: m.id,
                new,
                card: shown,
                owner: old.owner,
                from,
                to: m.to,
                part: false,
            });
            for (card, commander) in parts {
                let to = match commander {
                    _ if elsewhere.is_some() => elsewhere.unwrap_or(m.to),
                    None => without.get(&m.id).copied().unwrap_or(m.to),
                    Some(_) => m.to,
                };
                let id = self.new_object(card, old.owner, to);
                if let Some(list) = self.zone_list(to, old.owner) {
                    let at = list.len().saturating_sub(m.under as usize);
                    list.insert(if m.bottom { 0 } else { at }, id);
                }
                let o = self.objects.get_mut(&id).unwrap();
                o.commander = commander;
                o.face_down = m.face_down;
                o.seen_by = m.seen_by.clone();
                o.seen_with = m.seen_with;
                o.exiled_by = m.by.filter(|_| to == Zone::Exile);
                o.exiled_through = m.through.clone();
                o.exiled_for = o.exiled_by.and(whose);
                if let Some(c) = commander {
                    self.commanders[c as usize].object = id;
                }
                moved.push(Event::Moved {
                    old: m.id,
                    new: Some(id),
                    card: m.face_down.is_none().then_some(card),
                    owner: old.owner,
                    from,
                    to,
                    part: true,
                });
                lki.others.push(id);
            }
            if !stickers.is_empty() && !lki.others.is_empty() {
                let all = new.into_iter().chain(lki.others.iter().copied()).collect();
                self.stickers_of_parts(stickers, old.owner, all);
            }
            if from == Zone::Outside {
                self.one_more_outside(card, old.owner);
            }
            others.extend(&lki.others);
            lki.became = new;
            lki.went = Some(m.to);
            self.lki.insert(m.id, lki);
            out.push(new);
        }
        self.dirty = true;
        for (id, kind, n) in marked {
            self.put_counters(id, &kind, n, self.active);
        }
        for (id, controller, (gives, until)) in given {
            self.modify(vec![id], None, gives, until, &EffectCtx::new(id, controller));
        }
        for (id, by_default) in stolen {
            self.objects.get_mut(&id).unwrap().controller = by_default;
        }
        self.refresh();
        for id in &entered {
            if self.objects.get(id).is_some_and(|o| o.attached_to.is_some()) {
                self.fit(*id);
            }
        }
        self.refresh();
        for (id, what) in attacking {
            self.enter_attacking(id, &what);
        }
        self.refresh();
        self.bless();
        let mut ending = match self.waits_for_events() {
            true => moved.clone(),
            false => vec![],
        };
        for ev in moved {
            let Event::Moved { old, from, to, new, .. } = ev else {
                continue;
            };
            // Leaving looks back in time, entering looks at the result (rule 603.10).
            let seen = |z| matches!(z, Zone::Battlefield | Zone::Graveyard);
            if seen(from) || matches!(to, Zone::Graveyard | Zone::Exile) {
                self.collect_triggers(&ev, &before, true);
            }
            if let Some(host) = self.lki.get(&old).and_then(|l| l.object.attached_to) {
                self.collect_triggers(
                    &Event::Unattached {
                        object: old,
                        from: host,
                    },
                    &before,
                    true,
                );
            }
            if let (Zone::Battlefield, Some(id)) = (to, new) {
                let now = self.cache.clone();
                self.collect_triggers(&ev, &now, false);
                self.collect_entered_counters(id, &now);
                self.collect_entered_attached(id, &now);
            }
            self.events.push(ev);
        }
        for (id, door) in opened {
            if let Some(p) = self.look().controller(id) {
                self.unlocked(p, id, door);
            }
        }
        for ev in ending.drain(..) {
            self.end_with(&ev, Some(&before));
        }
        to_shuffle.into_iter().for_each(|p| self.shuffle(p));
        // Whoever looks for what became of it finds all cards (rule 731.3c).
        out.extend(others.into_iter().map(Some));
        self.agenda.extend(also.into_iter().rev());
        out
    }

    /// The same for what comes from a graveyard or exile. How it enters is
    /// worked out while it is still there (rule 614.12).
    fn enters_from(&mut self, was: &mut Origin, enters: impl FnOnce(&mut Game)) {
        let there = |g: &Game, o: &Object| g.objects.contains_key(&o.id);
        let back: Vec<Object> = was.objects.iter().filter(|o| !there(self, o)).cloned().collect();
        let ids: Vec<ObjectId> = back.iter().map(|o| o.id).collect();
        self.objects.extend(back.into_iter().map(|o| (o.id, o)));
        self.swap_lists(was);
        enters(self);
        self.swap_lists(was);
        self.objects.retain(|id, _| !ids.contains(id));
    }
    fn swap_lists(&mut self, was: &mut Origin) {
        std::mem::swap(&mut self.exile, &mut was.exile);
        for (p, was) in self.players.iter_mut().zip(&mut was.graveyards) {
            std::mem::swap(&mut p.graveyard, was);
        }
    }

    /// Counters, tapped status and loyalty a permanent enters with. The
    /// `others` that enter together with it are not there yet (rule 614.12).
    pub(crate) fn enters_with(
        &mut self,
        id: ObjectId,
        others: &[ObjectId],
        more: &[(String, u32)],
        with: Option<&(Vec<EntersWith>, ObjectId)>,
    ) {
        if others.is_empty() {
            return self.enters_alone_with(id, more, with);
        }
        let all = std::mem::take(&mut self.battlefield);
        // Mostly they are the newest, and there can be thousands of tokens.
        let before = all.len().saturating_sub(others.len() + 1);
        self.battlefield = match all.split_at(before) {
            (old, [new @ .., last]) if new == others => [old, &[*last]].concat(),
            _ => all.iter().copied().filter(|i| !others.contains(i)).collect(),
        };
        self.enters_alone_with(id, more, with);
        self.battlefield = all;
        self.dirty = true;
    }

    /// What everything is for the effects that change how this enters. It is no
    /// permanent yet, and isn't counted: a God only looks at the devotion to the
    /// other ones (rule 614.12, rulings).
    pub(crate) fn as_it_arrives(&mut self, id: ObjectId) -> CharMap {
        self.arriving = Some(id);
        let all = self.compute_characteristics();
        self.arriving = None;
        all
    }

    fn enters_alone_with(&mut self, id: ObjectId, more: &[(String, u32)], with: Option<&(Vec<EntersWith>, ObjectId)>) {
        let o = &self.objects[&id];
        let bound = self.db.base_of(o).has(&Keyword::Daybound);
        if bound && self.time == Some(DayTime::Night) && o.zone == Zone::Battlefield {
            // Rules 702.145b, 614.12: unless it has no abilities there.
            let there = self.as_it_arrives(id).remove(&id);
            if there.is_some_and(|c| c.has(&Keyword::Daybound)) {
                self.turn_over(id);
            }
        }
        let o = &self.objects[&id];
        let face = self.db.card(o.face());
        let starts = |m: &Modification| match m {
            Modification::StartingLoyalty(Value::N(n)) => Some((*n).max(0) as u32),
            _ => None,
        };
        let copied = o.copies.iter().flat_map(|c| &c.except).filter_map(starts).next_back();
        let printed = [
            (counters::LOYALTY, copied.or(face.loyalty)),
            (counters::DEFENSE, face.defense),
        ];
        let you = o.controller;
        let mut ctx = EffectCtx {
            x: o.cast.x,
            cast: o.cast.clone(),
            paid: o.cast.with.clone(),
            that: with.map(|(_, original)| *original),
            ..EffectCtx::new(id, o.controller)
        };
        // What already changes it counts, for example because it is a Mountain
        // there and nothing else (rule 614.12).
        let mut base = self.db.base_of(o).clone();
        let says = |a: &Ability| a.about_entering() || a.is_about_own_counters() || crate::entering::takes_a_text(a);
        if base.abilities.iter().any(|a| says(a)) || self.gives_ways_to_enter() {
            base = self.as_it_arrives(id).remove(&id).unwrap_or(base);
        }
        // Rule 702.150a.
        let fewer = 2 * self.objects[&id].cast.paid_with_life * u32::from(base.has_named("compleated"));
        for (kind, n) in printed.into_iter().filter_map(|(kind, n)| Some((kind, n?))) {
            let n = if kind == counters::LOYALTY {
                n.saturating_sub(fewer)
            } else {
                n
            };
            self.enters_with_counters(id, &base, kind, n, you);
        }
        for (kind, n) in more {
            self.enters_with_counters(id, &base, kind, *n, you);
        }
        if base.is_a("Saga") {
            // Rules 715.3a, 715.3b. Only read ahead asks a Saga for a number.
            let first = self.objects[&id].choices().and_then(|c| c.number);
            self.enters_with_counters(id, &base, counters::LORE, first.unwrap_or(1), you);
        }
        let own = base.abilities.iter().filter_map(|a| match &**a {
            Ability::EntersWith(how) => Some((how, None)),
            _ => None,
        });
        let copied = with.iter().flat_map(|(how, _)| how).map(|how| (how, None));
        let given = base.enters.iter().map(|(how, giver)| (how, *giver));
        let mut stays_untapped = false;
        for (how, giver) in own.chain(given).chain(copied) {
            ctx.giver = giver;
            let EntersWith {
                tapped,
                untapped,
                counters,
                kinds_on,
                counters_of,
                prepared,
                under: _,
                gives,
                condition,
            } = how;
            // What it will be there counts as well: "if it's a creature".
            let about = condition.as_ref().is_some_and(about_this);
            let there = about.then(|| self.as_it_arrives(id));
            let look = match &there {
                Some(map) => Look { map, ..self.look() },
                None => self.look(),
            };
            if condition.as_ref().is_some_and(|c| !look.condition(c, &ctx)) {
                continue;
            }
            let mut list: Vec<(String, u32)> = counters
                .iter()
                .map(|(k, v)| (k.clone(), look.value(v, &ctx).max(0) as u32))
                .collect();
            let on = kinds_on.iter().flat_map(|s| look.objects(s, &ctx));
            let kinds: BTreeSet<&String> = on
                .filter_map(|id| look.object(id))
                .flat_map(|o| o.counters.iter().filter(|(_, n)| **n > 0).map(|(k, _)| k))
                .collect();
            list.extend(kinds.into_iter().map(|k| (k.clone(), 1)));
            let same = counters_of.iter().flat_map(|s| look.objects(s, &ctx));
            let same = same.filter_map(|id| look.object(id)).flat_map(|o| &o.counters);
            list.extend(same.filter(|(_, n)| **n > 0).map(|(k, n)| (k.clone(), *n)));
            if *tapped {
                self.objects.get_mut(&id).unwrap().tapped = true;
            }
            stays_untapped |= *untapped;
            let lasting: Vec<_> = (!gives.is_empty())
                .then(|| self.settled(gives.clone(), &ctx))
                .into_iter()
                .collect();
            if *prepared {
                self.prepare(id);
            }
            for (k, n) in list {
                self.enters_with_counters(id, &base, &k, n, you);
            }
            for gives in lasting {
                self.dirty = true;
                self.modify(vec![id], None, gives, Duration::Forever, &ctx);
            }
        }
        if stays_untapped {
            // Its controller may put the effects in this order (rule 616.1).
            self.objects.get_mut(&id).unwrap().tapped = false;
        }
    }

    /// What this player's effects say until this moment is over.
    fn ends_for(&mut self, p: PlayerId, now: Duration) {
        self.floating.retain(|f| !(f.until == now && f.controller == p));
        self.permissions.retain(|x| !(x.until == now && x.player == p));
        self.delayed.retain(|d| !(d.until == now && d.waiting.controller == p));
        self.shields.retain(|s| !(s.until == now && s.ctx.controller == p));
        self.effects_pass(|o| o.owner == p && matches!(&o.passes, Some((until, _)) if *until == now));
        self.dirty = true;
    }

    /// Takes away the effects with abilities that are over.
    fn effects_pass(&mut self, over: impl Fn(&Object) -> bool) {
        for p in &mut self.players {
            let gone = p.command.iter().copied().filter(|id| over(&self.objects[id]));
            for id in gone.collect::<Vec<_>>() {
                p.command.retain(|x| *x != id);
                self.objects.remove(&id);
            }
        }
    }

    /// Whether something gives others an ability about how they enter.
    fn gives_ways_to_enter(&self) -> bool {
        let gives = |m: &Modification| {
            matches!(m, Modification::EntersWith(_)) || crate::layers::granted(m).iter().any(|a| a.about_entering())
        };
        self.all_gives().any(gives)
    }

    /// Everything that continuous effects do now.
    pub(crate) fn all_gives(&self) -> impl Iterator<Item = &Modification> {
        let floating = self.floating.iter().flat_map(|f| &f.gives);
        let all = self.acting().flat_map(|(_, c)| &c.abilities);
        let standing = all.filter_map(|a| match &**a {
            Ability::Static(s) => Some(&s.gives),
            _ => None,
        });
        floating.chain(standing.flatten())
    }

    /// Where the cards in a merged token go that is put into a graveyard, for
    /// what is only about cards (rule 731.3e).
    fn where_its_cards_go(&mut self, id: ObjectId) -> Option<Zone> {
        let o = self.objects.get_mut(&id)?;
        if !o.token || o.real_cards().is_empty() {
            return None;
        }
        o.token = false;
        let to = self.instead_of_graveyard(id).to;
        self.objects.get_mut(&id)?.token = true;
        Some(to)
    }

    /// The permanents that untap in the untap step of `p`.
    fn permanents_to_untap(&mut self, p: PlayerId) -> Vec<ObjectId> {
        let mut out = vec![];
        let mut exerted = vec![];
        for (id, o) in &mut self.objects {
            if o.exerted_by.contains(&p) {
                o.exerted_by.retain(|q| *q != p);
                exerted.push(*id);
            }
        }
        let keeps = std::mem::take(&mut self.players[p.0 as usize].keeps_tapped);
        let mine: Vec<ObjectId> = self.controlled_by(p).collect();
        let look = self.look();
        let kept = |id: &&ObjectId| {
            let same = |k: &&KeepsTapped| k.everyones || self.controller(**id) == Some(p);
            let mut those = keeps.iter().filter(same);
            those.any(|k| look.matches(**id, &k.what, Pov::new(p, k.source)))
        };
        let kept: Vec<ObjectId> = self.battlefield.iter().filter(kept).copied().collect();
        exerted.extend(&kept);
        for id in mine {
            let steps = &mut self.objects.get_mut(&id).unwrap().stays_tapped;
            let held = *steps > 0 || exerted.contains(&id);
            *steps = steps.saturating_sub(1);
            let stays = self.cache[&id].restricted(Restriction::DoesntUntap) || self.stuck(id);
            if self.objects[&id].tapped && !held && !stays {
                out.push(id);
            }
        }
        let look = self.look();
        for (src, c) in self.acting().filter(|(_, c)| c.controller != p) {
            for a in &c.abilities {
                if let Ability::UntapsEachTurn(f) = &**a {
                    let pov = Pov::new(c.controller, src);
                    let more = self
                        .battlefield
                        .iter()
                        .filter(|id| self.objects[id].tapped && look.matches(**id, f, pov))
                        .filter(|id| !kept.contains(id));
                    out.extend(more);
                }
            }
        }
        let mut seen = BTreeSet::new();
        out.retain(|id| seen.insert(*id));
        out
    }

    /// The part of the untap step in which permanents untap.
    fn untap_step(&mut self, p: PlayerId) {
        let ids = self.permanents_to_untap(p);
        let may_stay = |id: &ObjectId| self.cache[id].restricted(Restriction::MayStayTapped);
        let choice: Vec<ObjectId> = ids.iter().copied().filter(may_stay).collect();
        if choice.is_empty() {
            return self.untap_these(p, ids);
        }
        let n = choice.len() as u32;
        self.agenda.push(Task::Pick(Pick::new(
            p,
            DecisionKind::LeaveTapped,
            choice,
            0,
            n,
            PickThen::UntapRest { ids },
        )));
    }

    /// They all untap at the same time, once the player has chosen among those
    /// of which only so many can (rule 502.3).
    pub(crate) fn untap_these(&mut self, p: PlayerId, ids: Vec<ObjectId>) {
        let look = self.look();
        let other = |id: &ObjectId| self.instead_of_untapping(*id);
        let instead: Vec<Task> = ids.iter().filter_map(other).collect();
        if !instead.is_empty() {
            let ids = ids.into_iter().filter(|id| other(id).is_none()).collect();
            self.agenda.extend(instead.into_iter().rev());
            return self.untap_these(p, ids);
        }
        let limits = look.rules_of(p).filter_map(|r| {
            let PlayerRule::UntapsAtMost { what, count } = &r.rule else {
                return None;
            };
            let most = look.simple_value(count, r.pov()).max(0) as usize;
            let like = |id: &ObjectId| self.controller(*id) == Some(p) && look.matches(*id, what, r.pov());
            let among: Vec<ObjectId> = ids.iter().copied().filter(like).collect();
            (among.len() > most).then_some((among, most, r.source))
        });
        // The narrowest limit first: what is chosen for it counts for the others too.
        let Some((among, most, source)) = limits.min_by_key(|(among, ..)| among.len()) else {
            return ids.into_iter().for_each(|id| self.untap(id));
        };
        let kind = DecisionKind::Pick {
            source,
            left: most as u32,
            then: vec![Effect::Untap(Sel::Last)],
        };
        let then = PickThen::UntapOnly {
            ids,
            among: among.clone(),
        };
        let n = most as u32;
        self.agenda.push(Task::Pick(Pick::new(p, kind, among, n, n, then)));
    }

    /// What happens instead of untapping this during the untap step.
    fn instead_of_untapping(&self, id: ObjectId) -> Option<Task> {
        self.acting().find_map(|(source, c)| {
            c.abilities.iter().find_map(|a| match &**a {
                Ability::InsteadOfUntapping { what, effects }
                    if self.look().matches(id, what, Pov::new(c.controller, source)) =>
                {
                    let ctx = EffectCtx {
                        that: Some(id),
                        ..EffectCtx::new(source, c.controller)
                    };
                    let queue = effects.clone().into();
                    Some(Task::Effects { ctx, queue })
                }
                _ => None,
            })
        })
    }

    pub(crate) fn has_counter(&self, id: ObjectId, kind: &str) -> bool {
        self.objects
            .get(&id)
            .is_some_and(|o| o.counters.get(kind).is_some_and(|n| *n > 0))
    }

    /// `by` puts counters on something as an effect, which others can change (rule 614).
    pub(crate) fn add_counters(&mut self, id: ObjectId, kind: &str, count: u32, by: PlayerId) {
        self.put_counters(id, kind, self.counters_to_add(id, kind, count, by, false), by);
    }

    /// The same as it enters. What its own abilities say about its counters already
    /// counts (rules 113.6i, 614.12).
    fn enters_with_counters(&mut self, id: ObjectId, own: &Characteristics, kind: &str, count: u32, by: PlayerId) {
        self.put_counters(id, kind, self.counters_with(id, kind, count, by, false, Some(own)), by);
    }

    /// How many it gets if it would get so many.
    pub(crate) fn counters_to_add(&self, id: ObjectId, kind: &str, count: u32, by: PlayerId, cost: bool) -> u32 {
        self.counters_with(id, kind, count, by, cost, None)
    }

    fn counters_with(
        &self,
        id: ObjectId,
        kind: &str,
        count: u32,
        by: PlayerId,
        cost: bool,
        own: Option<&Characteristics>,
    ) -> u32 {
        if self.objects.get(&id).is_some_and(|o| o.zone == Zone::Exile) {
            return count;
        }
        if self
            .cache
            .get(&id)
            .is_some_and(|c| c.restricted(Restriction::CantGetCounters))
        {
            return 0;
        }
        let look = self.look();
        let good = !kind.starts_with('-') && kind != counters::STUN;
        let own = own.map(|c| (id, c, Ability::is_about_own_counters as fn(&Ability) -> bool));
        self.changed_amount_with(count, good, own, |a, pov| match a {
            Ability::ChangeCounters { on, kind: only, change }
                if only.as_ref().is_none_or(|k| k == kind)
                    && change.by.is_none_or(|w| w.is(by, pov.you))
                    && !(cost && change.not_costs)
                    && change.by_ability.as_ref().is_none_or(|name| {
                        let now = self.cause().and_then(|x| x.ability.as_ref());
                        now.is_some_and(|a| a.is_called(name))
                    })
                    && look.matches(id, on, pov) =>
            {
                Some(change.clone())
            }
            _ => None,
        })
    }

    /// Whether something says that it can't get counters of this kind.
    pub(crate) fn never_gets(&self, id: ObjectId, kind: &str) -> bool {
        if self
            .cache
            .get(&id)
            .is_some_and(|c| c.restricted(Restriction::CantGetCounters))
        {
            return true;
        }
        let look = self.look();
        self.acting().any(|(source, c)| {
            let pov = Pov::new(c.controller, source);
            c.abilities.iter().any(|a| match &**a {
                Ability::ChangeCounters { on, kind: only, change } => {
                    change.times == 0 && only.as_ref().is_none_or(|k| k == kind) && look.matches(id, on, pov)
                }
                _ => false,
            })
        })
    }

    /// Several effects apply in the order that suits the affected player, who
    /// would choose it (rule 616.1): additions first if `more` is good.
    pub(crate) fn changed_amount(
        &self,
        n: u32,
        more: bool,
        change: impl Fn(&Ability, Pov) -> Option<AmountChange>,
    ) -> u32 {
        self.changed_amount_with(n, more, None, change)
    }

    /// The same with some abilities of something that isn't there yet.
    fn changed_amount_with(
        &self,
        n: u32,
        more: bool,
        own: Option<(ObjectId, &Characteristics, fn(&Ability) -> bool)>,
        change: impl Fn(&Ability, Pov) -> Option<AmountChange>,
    ) -> u32 {
        let (mut times, mut plus, mut minus, mut halves) = (1u32, 0i32, 0i32, 0u32);
        let mut becomes: Option<u32> = None;
        let acting = self.acting().map(|(id, c)| (id, &**c, None));
        for (id, c, only) in acting.chain(own.map(|(id, c, only)| (id, c, Some(only)))) {
            let pov = Pov::new(c.controller, id);
            let counts = |a: &&Arc<Ability>| only.is_none_or(|only| only(a));
            let changes = c.abilities.iter().filter(counts).filter_map(|a| change(a, pov));
            let counts = |a: &AmountChange| {
                let ctx = EffectCtx::new(id, c.controller);
                a.condition.as_ref().is_none_or(|c| self.look().condition(c, &ctx))
            };
            for a in changes.filter(counts) {
                times = times.saturating_mul(a.times);
                plus = plus.saturating_add(a.plus.max(0));
                minus = minus.saturating_add(a.plus.min(0));
                halves += u32::from(a.half);
                becomes = a.becomes.map(|n| becomes.map_or(n, |b| b.min(n))).or(becomes);
            }
        }
        let all = [
            (times != 1).then_some(AmountStep::Times(times)),
            (plus != 0).then_some(AmountStep::Plus(plus)),
            (minus != 0).then_some(AmountStep::Plus(minus)),
            (halves != 0).then_some(AmountStep::Half(halves)),
            becomes.map(AmountStep::Becomes),
        ];
        let steps: Vec<AmountStep> = all.into_iter().flatten().collect();
        in_best_order(n, &steps, more).min(MOST as u32)
    }

    pub(crate) fn put_counters(&mut self, id: ObjectId, kind: &str, count: u32, by: PlayerId) {
        if count == 0 {
            return;
        }
        let now = self.tick();
        if let Some(o) = self.objects.get_mut(&id) {
            let there = o.counters.entry(kind.into()).or_insert(0);
            *there = there.saturating_add(count).min(MOST as u32);
            o.counter_times.insert(kind.into(), now);
            self.dirty = true;
            let ev = Event::CountersAdded {
                object: id,
                kind: kind.into(),
                count,
                by,
            };
            // Something that is just entering is not there yet; see
            // `collect_entered_counters`.
            if self.cache.contains_key(&id) {
                self.emit(ev);
            } else {
                self.events.push(ev);
            }
        }
    }

    pub(crate) fn remove_counters(&mut self, id: ObjectId, kind: &str, count: u32) {
        let Some(o) = self.objects.get_mut(&id) else { return };
        let have = o.counters.get(kind).copied().unwrap_or(0);
        let n = have.min(count);
        if n == 0 {
            return;
        }
        if have == n {
            o.counters.remove(kind);
        } else {
            o.counters.insert(kind.into(), have - n);
        }
        self.dirty = true;
        self.emit(Event::CountersRemoved {
            object: id,
            kind: kind.into(),
            count: n,
        });
    }

    pub(crate) fn tap(&mut self, id: ObjectId) {
        self.tap_to(id, false);
    }

    pub(crate) fn tap_to(&mut self, id: ObjectId, to_attack: bool) {
        if self.objects.get(&id).is_some_and(|o| !o.tapped) {
            self.unmask([id]);
        }
        if let Some(o) = self
            .objects
            .get_mut(&id)
            .filter(|o| !o.tapped && o.zone == Zone::Battlefield)
        {
            o.tapped = true;
            self.dirty = true;
            self.emit(Event::Tapped { object: id, to_attack });
        }
    }

    /// Whether it can't become untapped. Then its stun counters stay, too.
    pub(crate) fn stuck(&self, id: ObjectId) -> bool {
        let c = self.cache.get(&id);
        c.is_some_and(|c| c.restricted(Restriction::CantBecomeUntapped))
    }

    pub(crate) fn untap(&mut self, id: ObjectId) {
        if self.stuck(id) {
            return;
        }
        if self.has_counter(id, counters::STUN) && self.objects[&id].tapped {
            if self.cache[&id].restricted(Restriction::KeepsStunCounters) {
                return;
            }
            self.remove_counters(id, counters::STUN, 1);
            return;
        }
        if let Some(o) = self
            .objects
            .get_mut(&id)
            .filter(|o| o.tapped && o.zone == Zone::Battlefield)
        {
            o.tapped = false;
            self.dirty = true;
            self.emit(Event::Untapped { object: id });
        }
    }

    pub(crate) fn shuffle(&mut self, p: PlayerId) {
        let mut lib = std::mem::take(&mut self.players[p.0 as usize].library);
        self.rng.shuffle(&mut lib);
        // New ids, so that nobody can follow a card through a shuffle.
        for id in &mut lib {
            let old = self.objects.remove(id).expect("library cards exist");
            *id = self.new_object(old.card, p, Zone::Library);
            if let Some(c) = old.commander {
                self.objects.get_mut(id).unwrap().commander = Some(c);
                self.commanders[c as usize].object = *id;
            }
        }
        self.players[p.0 as usize].library = lib;
        self.dirty = true;
        self.emit(Event::Shuffled { player: p });
    }

    /// A new hand, before the game begins (rule 103.5).
    pub(crate) fn draw_hand(&mut self, p: PlayerId) {
        for _ in 0..self.starting_hand(p) {
            self.draw_one(p);
        }
    }

    /// How much life a player gains who would gain this much.
    fn life_to_gain(&self, p: PlayerId, n: u32) -> u32 {
        self.changed_amount(n, true, |a, pov| match a {
            Ability::ChangeLifeGain { who, change, .. } if who.is(p, pov.you) => Some(change.clone()),
            _ => None,
        })
    }

    /// Whether nothing says that they can't gain life (rule 119.7).
    pub(crate) fn can_gain_life(&self, p: PlayerId) -> bool {
        !self.has_rule(p, &PlayerRule::CantGainLife) && self.life_to_gain(p, 1) > 0
    }

    /// Gives back how much it was in the end.
    pub(crate) fn gain_life(&mut self, p: PlayerId, n: u32) -> u32 {
        let before = n.min(MOST as u32);
        let n = self.life_to_gain(p, before);
        if n == 0 || self.player(p).lost || self.has_rule(p, &PlayerRule::CantGainLife) {
            return 0;
        }
        if let Some(task) = self.instead_of_life(p, before, n) {
            self.agenda.push(task);
            return 0;
        }
        self.change_life(p, n as i32);
        self.dirty = true;
        self.emit(Event::LifeGained { player: p, amount: n });
        n
    }

    fn change_life(&mut self, p: PlayerId, by: i32) {
        let life = &mut self.players[p.0 as usize].life;
        *life = (*life + by).clamp(-MOST, MOST);
    }

    /// What happens instead when a player would gain life, in the order that
    /// suits them (rule 616.1): something good, and with all of it. What is bad
    /// for them comes before anything that would make it `more`.
    fn instead_of_life(&self, p: PlayerId, n: u32, more: u32) -> Option<Task> {
        let mut out: Option<(bool, Task)> = None;
        for (id, c) in self.acting() {
            for a in &c.abilities {
                let Ability::ChangeLifeGain {
                    who,
                    change,
                    by_own,
                    instead,
                } = &**a
                else {
                    continue;
                };
                let bad = instead.iter().any(|e| matches!(e, Effect::LoseLife { .. }));
                let ctx = EffectCtx {
                    amount: if bad { n.min(more) } else { more } as i32,
                    that_player: Some(p),
                    ..EffectCtx::new(id, c.controller)
                };
                if instead.is_empty()
                    || *by_own && !self.cause().is_some_and(|by| by.controller == p)
                    || !who.is(p, c.controller)
                    || change
                        .condition
                        .as_ref()
                        .is_some_and(|c| !self.look().condition(c, &ctx))
                    || out.as_ref().is_some_and(|(worse, _)| bad || !worse)
                {
                    continue;
                }
                let queue = instead.clone().into();
                out = Some((bad, Task::Effects { ctx, queue }));
            }
        }
        out.map(|(_, task)| task)
    }

    /// How much life a player loses who would lose this much.
    pub(crate) fn life_to_lose(&self, p: PlayerId, n: u32) -> u32 {
        self.changed_amount(n, false, |a, pov| match a {
            Ability::ChangeLifeLoss { who, change } if who.is(p, pov.you) => Some(change.clone()),
            _ => None,
        })
    }

    /// Life as a cost (rule 119.4). Whether there is enough was asked before.
    /// Paying life is losing it, and "whenever you pay life" knows of it.
    pub(crate) fn pay_life(&mut self, p: PlayerId, n: u32) {
        let source = |r: &crate::players::Ruled| (r.rule == PlayerRule::PaysLifeFromLibrary).then_some(r.source);
        let by = self.look().rules_of(p).find_map(source);
        let library = &self.player(p).library;
        if by.is_none() || n == 0 || library.len() < n as usize {
            if self.lose_life(p, n) > 0 {
                self.player_did(p, "pays life", n);
            }
            return;
        }
        let top = library.iter().rev().filter(|id| !self.is_arriving(**id));
        let top: Vec<ObjectId> = top.take(n as usize).copied().collect();
        let away = |id| Move {
            by,
            ..Move::new(id, Zone::Exile)
        };
        self.move_objects(top.into_iter().map(away).collect());
    }

    pub(crate) fn lose_life(&mut self, p: PlayerId, n: u32) -> u32 {
        if n == 0 || self.player(p).lost || self.has_rule(p, &PlayerRule::CantLoseLife) {
            return 0;
        }
        let n = self.life_to_lose(p, n);
        if self.something_instead_of_no_life(p, n) {
            return 0;
        }
        self.change_life(p, -(n as i32));
        self.dirty = true;
        self.emit(Event::LifeLost { player: p, amount: n });
        n
    }

    /// Whether something else happens instead of losing so much life. It is on
    /// the agenda then.
    pub(crate) fn something_instead_of_no_life(&mut self, p: PlayerId, n: u32) -> bool {
        let life = self.player(p).life;
        if n == 0 || life <= 0 || life > n as i32 {
            return false;
        }
        let about = |r: &Ruled| match &r.rule {
            PlayerRule::InsteadOfNoLife(effects) => Some((r.ctx(), effects.clone())),
            _ => None,
        };
        let found = self.look().rules_of(p).find_map(about);
        let Some((ctx, effects)) = found else { return false };
        let ctx = EffectCtx {
            that_player: Some(p),
            ..ctx
        };
        let queue = effects.into();
        self.agenda.push(Task::Effects { ctx, queue });
        true
    }

    /// Records an event and collects the abilities it triggers.
    pub(crate) fn emit(&mut self, ev: Event) {
        self.refresh();
        let now = self.cache.clone();
        self.collect_triggers(&ev, &now, false);
        self.end_with(&ev, None);
        self.events.push(ev);
    }

    /// Whether there is anything that lasts until something happens.
    pub(crate) fn waits_for_events(&self) -> bool {
        let until = |d: &Duration| matches!(d, Duration::EndOfTurnOr(_) | Duration::Until(_));
        let passes = |id: &ObjectId| self.objects[id].passes.as_ref().is_some_and(|(d, _)| until(d));
        self.floating.iter().any(|f| until(&f.until))
            || self.phased.iter().any(|x| x.until_event.is_some())
            || self.held.iter().any(|h| h.until.is_some())
            || self.players.iter().any(|p| p.command.iter().any(passes))
    }

    /// Some effects last until something happens. Leaving looks back at what
    /// was there `before`.
    pub(crate) fn end_with(&mut self, ev: &Event, before: Option<&CharMap>) {
        let look = self.look();
        let then = before.map(|map| Look::new(self, map));
        let now = |t: &Trigger, you, source| {
            let pov = Pov::new(you, source);
            look.triggers(t, ev, pov, false).is_some()
                || then.as_ref().is_some_and(|l| l.triggers(t, ev, pov, true).is_some())
        };
        let over: Vec<u64> = (self.floating.iter())
            .filter(
                |f| matches!(&f.until, Duration::EndOfTurnOr(t) | Duration::Until(t) if now(t, f.controller, f.source)),
            )
            .map(|f| f.timestamp)
            .collect();
        let passing = self.players.iter().flat_map(|p| &p.command).filter(|id| {
            let o = &self.objects[id];
            matches!(&o.passes, Some((Duration::EndOfTurnOr(t) | Duration::Until(t), _)) if now(t, o.owner, **id))
        });
        let passing: Vec<ObjectId> = passing.copied().collect();
        let waits = |x: &&Phased| {
            x.until_event
                .as_ref()
                .is_some_and(|(t, you, source)| now(t, *you, *source))
        };
        let back: Vec<ObjectId> = self.phased.iter().filter(waits).map(|x| x.object.id).collect();
        let held = |h: &&Held| h.until.as_ref().is_some_and(|(t, you)| now(t, *you, h.by));
        let free: Vec<ObjectId> = self.held.iter().filter(held).map(|h| h.card).collect();
        if !over.is_empty() {
            self.floating.retain(|f| !over.contains(&f.timestamp));
            self.dirty = true;
        }
        if !passing.is_empty() {
            self.effects_pass(|o| passing.contains(&o.id));
            self.dirty = true;
        }
        self.event_frees(&back);
        self.set_free(&free);
    }

    // ---- Ending ----

    pub(crate) fn finish(&mut self, result: GameResult) {
        self.show_agendas(&self.players.iter().map(|p| p.id).collect::<Vec<_>>());
        if let GameResult::Won(winner) = result {
            for id in self.players.iter().flat_map(|p| p.ante.clone()).collect::<Vec<_>>() {
                self.change_owner(id, winner); // Rule 407.2.
            }
        }
        self.result = Some(result);
        self.pending = None;
        (self.snapshot, self.early) = (None, None);
        self.agenda.clear();
        self.events.push(Event::GameOver { result });
    }
}
