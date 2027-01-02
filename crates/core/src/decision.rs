//! Every choice in the game has the same shape: one player picks one entry
//! from a list of legal options. Bigger choices, such as declaring attackers,
//! are a series of these that ends with [`Choice::Done`].

use crate::card::{Costs, Door, Effect, Topic};
use crate::damage::DamageSpec;
use crate::dice::RollTo;
use crate::mana::{Help, ManaCost, ManaPool};
use crate::special::SpecialAction;
use crate::stickers::StickerView;
use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    /// Who has to answer.
    pub player: PlayerId,
    /// Whose decision it is, if somebody else makes it for them (rule 724.5).
    /// Then all of it is about this player: their cards, mana and creatures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acts_for: Option<PlayerId>,
    pub kind: DecisionKind,
    /// Never empty, and every entry is legal.
    pub options: Vec<Choice>,
}

impl Decision {
    /// The player that this is about, who usually answers it as well.
    pub fn whose(&self) -> PlayerId {
        self.acts_for.unwrap_or(self.player)
    }
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// Coins that somebody flipped for one flip: all but one are ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoinsSeen {
    pub player: PlayerId,
    pub coins: u32,
    /// How many came up heads, or are won.
    pub good: u32,
}

/// Why the player is being asked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionKind {
    /// Who takes the first turn (rule 103.1)? Options are all players, the one who
    /// decides first. Only asked with [`crate::GameConfig::chooses_first`].
    FirstTurn,
    Mulligan {
        taken: u32,
    },
    /// Act, or pass priority.
    Priority,
    ChooseMode,
    /// Pay this optional cost, such as "kicker"?
    PayExtra {
        name: String,
        cost: String,
    },
    /// Which of these costs to pay; the options are their positions.
    ChooseCost {
        costs: Vec<String>,
    },
    /// Objects to pay this cost with, apart from sacrificing and discarding.
    PayWith {
        cost: String,
    },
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
    /// A colour, a creature type, a name... for this object. There can be many
    /// options, such as every creature type.
    Choose {
        source: ObjectId,
        topic: Topic,
        /// For coins of which one is ignored: all that still have to be
        /// decided, this one first.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        flips: Vec<CoinsSeen>,
    },
    /// What `player` votes for; that is somebody else if you choose how they
    /// vote. [`Choice::Done`] is no vote, or not another one.
    Vote {
        source: ObjectId,
        player: PlayerId,
        /// The votes that are known already.
        votes: Vec<(PlayerId, Choice)>,
        /// What happens once everybody has voted.
        then: Vec<Effect>,
        /// Everybody only chooses something, which is no vote.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        no_vote: bool,
    },
    /// Which counters of `object` go away, or to `moved`: a kind for one
    /// counter, or a number if there is only one kind left. When a cost is
    /// paid, `object` is the source, whatever the counters are taken from.
    ChooseCounters {
        source: ObjectId,
        object: ObjectId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        moved: Option<ObjectId>,
    },
    /// Choose a card or permanent, with [`Choice::Done`] if that is enough.
    Pick {
        source: ObjectId,
        /// How many more can be chosen.
        left: u32,
        /// What happens next. In it, `last` and `picked` are what is chosen
        /// here, and `rest` is what is left.
        then: Vec<Effect>,
    },
    /// Which of these permanents of yours does this next, such as explore. Or to
    /// which of these permanents and players your effect does it next.
    WhichNext {
        source: ObjectId,
        effects: Vec<Effect>,
    },
    /// You would draw a card: what happens instead? Options are what the
    /// changes are from, and [`Choice::Done`] if you can just draw. `instead` is
    /// what each of them does.
    InsteadOfDraw {
        instead: Vec<Vec<Effect>>,
    },
    /// You would lose the game: which of these happens instead? Options are
    /// what they are from, and `instead` is what each of them does.
    InsteadOfLosing {
        instead: Vec<Vec<Effect>>,
    },
    /// Which of the two piles is chosen. Options are "the first pile" and "the
    /// second pile"; the other one is `rest` in `then`.
    ChoosePile {
        source: ObjectId,
        piles: [Vec<ObjectId>; 2],
        then: Vec<Effect>,
    },
    /// Which door of a Room is unlocked or locked.
    ChooseDoor {
        source: ObjectId,
    },
    /// Search your library as well, and not only the other zones?
    SearchToo {
        source: ObjectId,
    },
    /// Nothing to decide: these cards are shown to you, see
    /// [`crate::PlayerView::looking_at`].
    Look {
        source: ObjectId,
    },
    /// Who gets another counter of each kind (rule 701.34).
    Proliferate,
    /// Which permanent to copy; [`Choice::Done`] copies nothing.
    ChooseCopy {
        object: ObjectId,
    },
    /// Which of these cards to manifest; the other goes to the graveyard.
    ChooseToManifest,
    /// Pay a mana cost. [`Choice::AutoPay`] is always there and costs `life`
    /// on top of the mana.
    PayMana {
        cost: String,
        #[serde(default, skip_serializing_if = "is_zero")]
        life: u32,
    },
    DeclareAttackers,
    DeclareBlockers,
    /// Which of the piles this creature goes into, from 1 on, or 0 for none.
    /// Afterwards each pile blocks another attacker, which chance chooses.
    PutIntoPile {
        creature: ObjectId,
        piles: u32,
    },
    /// Which mana ability of this permanent the player has to activate.
    UseManaAbility {
        object: ObjectId,
    },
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
    /// Scry: pick cards to put on the bottom. Each one goes below the one before.
    ToBottom,
    /// Surveil: pick cards to put into the graveyard.
    ToGraveyard,
    /// Put these into a library, one after the other: the last pick ends up
    /// above the others. They go on top of it, or to the `bottom`.
    OrderTop {
        #[serde(default)]
        bottom: bool,
    },
    /// Legend rule: pick the one to keep.
    KeepLegend,
    /// Both cards of a melded permanent were exiled: which one is the last, for what
    /// `source` says about "the last card exiled with it" (rule 713.8b).
    LastExiled {
        source: ObjectId,
    },
    /// Which card is their companion, or none (rule 103.2b).
    Companion,
    /// Which conspiracy do you put into the command zone? Asked again until the
    /// answer is [`Choice::Done`].
    Conspiracy,
    /// Assist: who may help to pay for the spell, and that player is then asked
    /// for a number: how much generic mana they pay (rule 702.132a).
    Assist {
        spell: ObjectId,
    },
    /// It would be destroyed, and more than one thing can happen instead: an
    /// Aura with umbra armor is destroyed, or what the option says.
    SaveIt {
        object: ObjectId,
    },
    /// The Ring tempts you: which creature is your Ring-bearer (rule 701.54a)?
    RingBearer,
    /// Which room comes next, or with `enter` which dungeon to begin
    /// (rule 701.49). Options are their names.
    Venture {
        enter: bool,
    },
    /// Pick permanents that you do not untap in your untap step.
    LeaveTapped,
    /// What an Aura that was not cast attaches to.
    AttachTo {
        aura: ObjectId,
    },
    /// Whether a mutating creature spell goes on top of the creature that it
    /// merges with. It goes under it otherwise (rule 702.140c).
    MergeOnTop {
        spell: ObjectId,
        with: ObjectId,
    },
    /// "You may".
    May {
        source: ObjectId,
        /// What happens on yes.
        effects: Vec<Effect>,
        /// Whether a triggered ability asks this.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        triggered: bool,
    },
    /// Pay so that something is not countered.
    PayToSave {
        item: ObjectId,
        cost: String,
        pay: Costs,
    },
    /// Pay this while something resolves?
    MayPay {
        source: ObjectId,
        cost: String,
        pay: Costs,
        /// What happens on yes, and on no.
        then: Vec<Effect>,
        otherwise: Vec<Effect>,
        /// Whether a triggered ability asks this.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        triggered: bool,
    },
    ChooseMana,
    /// Several effects change the same damage: which one applies first
    /// (rule 616.1). Options are the sources of those effects.
    OrderReplacements {
        damage: DamageSpec,
    },
    /// It would be put into a graveyard, and more than one thing can happen
    /// instead: which one does? [`Choice::Replacement`] says what it is from,
    /// [`Choice::Word`] what it is where nothing on the battlefield does it.
    InsteadOfGraveyard {
        object: ObjectId,
    },
    /// Put this on top of its owner's library instead of into a graveyard?
    OntoLibrary {
        object: ObjectId,
    },
    /// Put your commander into the command zone instead of `to`, or from there
    /// if it is a graveyard or exile (rule 903.9).
    CommandZone {
        object: ObjectId,
        to: Zone,
    },
    /// Which attackers attack as a band (rule 702.22). Options are
    /// [`Choice::Band`] and [`Choice::Done`].
    FormBands,
    /// Which player or planeswalker a creature that enters attacking attacks.
    AttackWhat {
        attacker: ObjectId,
    },
    /// Add the text of a card with splice from the hand to this spell, or no more.
    Splice {
        onto: ObjectId,
    },
    /// Cast one of these cards now, or no more of them.
    MayCast {
        objects: Vec<ObjectId>,
        free: bool,
    },
    /// Which sticker to put on something, or none (rule 123.3). Options are
    /// [`Choice::Sticker`] and [`Choice::Done`].
    ChooseSticker {
        source: ObjectId,
    },
    /// What this sticker goes on.
    StickOn {
        sticker: StickerView,
    },
    /// Which of the cards that were one permanent keeps its stickers (rule
    /// 123.5c).
    KeepStickers,
    /// Where the word on a name sticker goes. The options are the names that
    /// the object could have then (rule 123.6b).
    PlaceWord {
        object: ObjectId,
    },
    /// What to do with the dice that this player rolled, before anything sees the
    /// results (rules 706.2, 706.6). Options are [`Choice::Roll`], and
    /// [`Choice::Done`] if nobody has to.
    ChangeRoll {
        source: ObjectId,
        player: PlayerId,
        rolls: Vec<u32>,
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
    /// Another face of a card, as a land.
    PlayLandAs {
        object: ObjectId,
        side: u8,
        name: String,
    },
    Cast(ObjectId),
    /// Cast it in another way: `by` is "flashback", "escape" and so on, or
    /// empty if only the face is another one. `name` is the name of that face.
    CastAs {
        object: ObjectId,
        way: usize,
        name: String,
        by: String,
    },
    Activate {
        object: ObjectId,
        ability: usize,
    },
    /// Something that uses no stack, such as turning a card face up.
    Special {
        object: ObjectId,
        action: SpecialAction,
        cost: Costs,
    },
    /// Use a mana ability right away.
    TapForMana {
        object: ObjectId,
        ability: usize,
        mana: ManaPool,
        /// Another object that is sacrificed, tapped... for it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        with: Option<ObjectId>,
    },
    /// Tap this permanent or exile this card to help pay: for a symbol of the
    /// colour, or for one generic mana.
    Help {
        object: ObjectId,
        by: Help,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<Color>,
    },
    /// Pay 2 life for this symbol of the cost, such as `{W/P}`.
    PayLife(ManaCost),
    /// Let the engine choose what pays for the rest of the cost.
    AutoPay,
    Attack {
        attacker: ObjectId,
        defender: Target,
    },
    /// This attacker joins the band of the other one.
    Band {
        creature: ObjectId,
        with: ObjectId,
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
    Color(Color),
    /// A creature type, a name or another word.
    Word(String),
    Sticker(StickerView),
    /// One of the dice with this result, and what happens to it.
    Roll {
        die: u32,
        to: RollTo,
    },
    Player(PlayerId),
    /// One half of a Room.
    Door {
        object: ObjectId,
        door: Door,
    },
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
