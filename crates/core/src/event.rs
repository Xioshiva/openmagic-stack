//! What happened. Interfaces, sound and logs follow the game through these.

use crate::card::{Door, Title};
use crate::decision::Choice;
use crate::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    GameStarted {
        first: PlayerId,
    },
    Mulligan {
        player: PlayerId,
    },
    HandKept {
        player: PlayerId,
    },
    TurnBegan {
        player: PlayerId,
        turn: u32,
    },
    StepBegan {
        step: Step,
    },
    /// `card` is empty when the move is between hidden zones. `new` is empty
    /// when a token left the battlefield.
    Moved {
        old: ObjectId,
        new: Option<ObjectId>,
        card: Option<CardId>,
        owner: PlayerId,
        from: Zone,
        to: Zone,
        /// Another card of the same melded or merged permanent.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        part: bool,
    },
    TokenCreated {
        token: ObjectId,
        card: CardId,
        controller: PlayerId,
    },
    Drew {
        player: PlayerId,
        card: ObjectId,
    },
    Discarded {
        player: PlayerId,
        card: ObjectId,
    },
    /// The card was discarded to pay for cycling it.
    Cycled {
        player: PlayerId,
        card: ObjectId,
    },
    LandPlayed {
        player: PlayerId,
        land: ObjectId,
        from: Zone,
    },
    /// The card was put from the library into the graveyard by milling.
    Milled {
        player: PlayerId,
        card: ObjectId,
    },
    Sacrificed {
        player: PlayerId,
        object: ObjectId,
    },
    Destroyed {
        object: ObjectId,
    },
    Regenerated {
        object: ObjectId,
        /// The spell or ability that did it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<ObjectId>,
    },
    /// Another player controls this permanent now.
    ControlChanged {
        object: ObjectId,
        from: PlayerId,
        to: Option<PlayerId>,
    },
    /// From now on everything is about a game within the game (rule 730), until
    /// `subgame_ended`.
    SubgameBegan,
    /// Everything starts over (rule 728).
    GameRestarted {
        by: PlayerId,
    },
    SubgameEnded {
        winner: Option<PlayerId>,
    },
    /// A card was flipped onto the table. If it didn't turn over completely, it
    /// touches nothing.
    CardFlipped {
        player: PlayerId,
        object: ObjectId,
        turned: bool,
        touched: Vec<ObjectId>,
    },
    /// Another player owns this card now. Only happens in games for ante.
    OwnerChanged {
        object: ObjectId,
        from: PlayerId,
        to: PlayerId,
    },
    /// Finished scrying, or surveilling.
    Scried {
        player: PlayerId,
        surveil: bool,
        /// How many cards they looked at.
        #[serde(default)]
        count: u32,
    },
    Shuffled {
        player: PlayerId,
    },
    /// `vote` is a word, an object or a player. Secret votes come together.
    Voted {
        player: PlayerId,
        vote: Choice,
    },
    VotingFinished {
        votes: Vec<(PlayerId, Choice)>,
    },
    /// `whose` is the player whose library it is.
    Searched {
        player: PlayerId,
        whose: PlayerId,
    },
    SpellCast {
        player: PlayerId,
        spell: ObjectId,
        card: CardId,
        targets: Vec<Target>,
    },
    /// A copy of a spell or ability was put on the stack. It was not cast.
    StackCopied {
        player: PlayerId,
        item: ObjectId,
        of: ObjectId,
    },
    /// Casting or activating was taken back; reread the view.
    ActionTakenBack {
        player: PlayerId,
    },
    /// Only if something waits for it.
    ManaAbilityUsed {
        player: PlayerId,
        source: ObjectId,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        called: String,
        /// Whether {T} is in its cost.
        #[serde(default, skip_serializing_if = "crate::card::is_false")]
        taps: bool,
        /// How much mana it adds.
        #[serde(default)]
        mana: u32,
    },
    /// Only if something waits for it. A permanent was tapped for this mana,
    /// apart from what others add, or gave it in another way.
    TappedForMana {
        player: PlayerId,
        source: ObjectId,
        mana: crate::mana::ManaPool,
        taps: bool,
    },
    AbilityActivated {
        player: PlayerId,
        source: ObjectId,
        item: ObjectId,
        targets: Vec<Target>,
        /// "equip", "loyalty", "boast"... Empty if it has no name.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        called: String,
        /// Whether {T} is in its cost.
        #[serde(default, skip_serializing_if = "crate::card::is_false")]
        taps: bool,
    },
    AbilityTriggered {
        player: PlayerId,
        source: ObjectId,
        item: ObjectId,
        targets: Vec<Target>,
    },
    BecameTarget {
        target: Target,
        item: ObjectId,
        by: PlayerId,
    },
    Resolved {
        item: ObjectId,
    },
    /// All targets became illegal, or an intervening "if" stopped being true.
    DidNotResolve {
        item: ObjectId,
        /// What an ability is of. The entry of the stack is gone by now.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<ObjectId>,
    },
    Countered {
        item: ObjectId,
        /// What an ability is of. The entry of the stack is gone by now.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<ObjectId>,
    },
    ManaAdded {
        player: PlayerId,
        source: ObjectId,
        mana: crate::mana::ManaPool,
    },
    /// A hidden card is shown to everyone.
    Revealed {
        player: PlayerId,
        object: ObjectId,
        card: CardId,
    },
    /// A permanent turned over to its other face.
    Transformed {
        object: ObjectId,
        card: CardId,
    },
    TurnedFaceUp {
        object: ObjectId,
        card: CardId,
    },
    TurnedFaceDown {
        object: ObjectId,
    },
    /// It is a copy of something else now.
    BecameCopy {
        object: ObjectId,
        card: CardId,
    },
    Tapped {
        object: ObjectId,
        /// Because it is declared as an attacker.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        to_attack: bool,
    },
    Untapped {
        object: ObjectId,
    },
    Damage {
        source: ObjectId,
        to: Target,
        amount: u32,
        combat: bool,
        /// How much more than lethal damage it was, together with what else
        /// hit the same permanent at that time.
        #[serde(default, skip_serializing_if = "nothing")]
        excess: u32,
    },
    DamagePrevented {
        to: Target,
        amount: u32,
    },
    LifeGained {
        player: PlayerId,
        amount: u32,
    },
    LifeLost {
        player: PlayerId,
        amount: u32,
    },
    PlayerGotCounters {
        player: PlayerId,
        kind: String,
        count: u32,
        /// Who put them there.
        by: PlayerId,
    },
    PlayerLostCounters {
        player: PlayerId,
        kind: String,
        count: u32,
    },
    Proliferated {
        player: PlayerId,
    },
    /// Became the monarch, took the initiative or got the city's blessing.
    TitleGained {
        player: PlayerId,
        title: Title,
    },
    /// The Ring tempted the player, who chose this creature if there is one.
    RingTempted {
        player: PlayerId,
        bearer: Option<ObjectId>,
    },
    /// The player's marker is in this room of the dungeon now.
    Ventured {
        player: PlayerId,
        dungeon: ObjectId,
        room: usize,
    },
    /// A door of a Room is unlocked, and `whole` if the other one was already.
    Unlocked {
        player: PlayerId,
        object: ObjectId,
        door: Door,
        whole: bool,
    },
    DungeonCompleted {
        player: PlayerId,
        card: CardId,
    },
    SpeedChanged {
        player: PlayerId,
        speed: u32,
    },
    /// `was` is empty if it was neither day nor night so far.
    TimeChanged {
        now: DayTime,
        was: Option<DayTime>,
    },
    CoinFlipped {
        player: PlayerId,
        won: bool,
        /// It is only about heads and tails, so nobody wins or loses the flip
        /// (rule 705.2). `won` means heads then.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        uncalled: bool,
    },
    /// `natural` is the number on the die, `result` is after changes to it.
    DiceRolled {
        player: PlayerId,
        sides: u32,
        natural: u32,
        result: u32,
        /// The player rolls to visit their Attractions.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        visit: bool,
        /// It is the planar die, which has no numbers.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        planar: bool,
    },
    CountersAdded {
        object: ObjectId,
        kind: String,
        count: u32,
        by: PlayerId,
    },
    /// See [`crate::Effect::Does`].
    Did {
        object: ObjectId,
        word: String,
        /// What it did it to: the Vehicle that it crews.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<ObjectId>,
    },
    /// The same for what players do, such as "discovers".
    PlayerDid {
        player: PlayerId,
        word: String,
        /// What they did it to.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        object: Option<ObjectId>,
        #[serde(default, skip_serializing_if = "crate::cast::is_zero")]
        amount: u32,
    },
    /// It has a new mark, such as "saddled".
    Marked {
        object: ObjectId,
        word: String,
    },
    CountersRemoved {
        object: ObjectId,
        kind: String,
        count: u32,
    },
    Attached {
        object: ObjectId,
        to: ObjectId,
    },
    Unattached {
        object: ObjectId,
        from: ObjectId,
    },
    /// After all of them were chosen, once for each combat.
    AttackersDeclared {
        player: PlayerId,
        attackers: Vec<ObjectId>,
    },
    Attacked {
        attacker: ObjectId,
        defender: Target,
    },
    /// One for every creature that is blocked.
    Blocked {
        blocker: ObjectId,
        attacker: ObjectId,
        /// Whether it is the only or first one for this blocker.
        first: bool,
        /// It entered blocking, so it never "blocked" (rule 509.4).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        entered: bool,
    },
    BecameBlocked {
        attacker: ObjectId,
    },
    /// It was blocked already, and an effect added one more creature that blocks it.
    BlockerAdded {
        attacker: ObjectId,
    },
    NotBlocked {
        attacker: ObjectId,
        defender: Target,
    },
    PlayerLost {
        player: PlayerId,
        reason: LossReason,
    },
    GameOver {
        result: GameResult,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LossReason {
    Life,
    EmptyLibrary,
    Poison,
    /// Combat damage from one commander (rule 903.10a).
    CommanderDamage,
    Conceded,
    /// A spell or ability said so.
    Effect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameResult {
    Won(PlayerId),
    Draw,
}

fn nothing(n: &u32) -> bool {
    *n == 0
}
