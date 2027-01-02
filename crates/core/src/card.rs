//! The card definition model. Everything here is plain data that can be
//! written as JSON; see `docs/CARD_FORMAT.md`.

use crate::actions::NamedAction;
use crate::chars::Characteristics;
use crate::companions::DeckRule;
use crate::conspiracies::Beginning;
use crate::copies::Copied;
use crate::drafted::DraftedBy;
use crate::keywords::NamedKeyword;
use crate::mana::{AnyMana, ManaCost};
use crate::mastery::Reign;
use crate::special::SpecialAction;
use crate::types::*;
use crate::wording::{NewWord, TextBox};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

fn is_just_one(n: &u32) -> bool {
    *n == 1
}
fn one() -> u32 {
    1
}
fn yes_you() -> Who {
    Who::You
}
fn anyone() -> Who {
    Who::Any
}
fn is_anyone(w: &Who) -> bool {
    *w == Who::Any
}
fn to_you() -> DamageTo {
    DamageTo::You
}
fn sel_nobody() -> Sel {
    Sel::These(vec![])
}
fn is_nobody(s: &Sel) -> bool {
    *s == sel_nobody()
}
fn sel_you() -> Sel {
    Sel::You
}
fn is_you(s: &Sel) -> bool {
    *s == Sel::You
}
fn sel_this() -> Sel {
    Sel::This
}
fn is_this(s: &Sel) -> bool {
    *s == Sel::This
}
fn is_forever(d: &Duration) -> bool {
    *d == Duration::Forever
}
fn forever() -> Duration {
    Duration::Forever
}
fn value_one() -> Value {
    Value::N(1)
}
fn value_two() -> Value {
    Value::N(2)
}
fn is_two(v: &Value) -> bool {
    *v == Value::N(2)
}
pub(crate) fn is_no(any: &AnyMana) -> bool {
    *any == AnyMana::No
}
fn boxed_you() -> Box<Sel> {
    Box::new(Sel::You)
}
fn boxed_one() -> Box<Value> {
    Box::new(Value::N(1))
}
fn yes() -> bool {
    true
}

/// The printed definition of a card or token.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct CardDef {
    pub name: String,
    /// What effects and decks call it when the name is not unique, as with
    /// tokens of the same name and different sizes. Players never see it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<ManaCost>,
    pub types: Vec<CardType>,
    pub supertypes: Vec<Supertype>,
    pub subtypes: Vec<String>,
    /// Only needed when the colours differ from the mana cost, as for tokens
    /// and cards without a mana cost.
    pub colors: Option<Vec<Color>>,
    pub power: Option<i32>,
    pub toughness: Option<i32>,
    pub loyalty: Option<u32>,
    /// How many defense counters a battle enters with.
    pub defense: Option<u32>,
    pub keywords: Vec<Keyword>,
    /// What an instant or sorcery does when it resolves.
    pub spell: Option<Body>,
    /// Extra costs that must be paid to cast the spell.
    pub additional_costs: Vec<Cost>,
    /// Extra costs that may be paid, such as kicker and buyback.
    pub optional_costs: Vec<OptionalCost>,
    /// Other ways to cast it than for its mana cost from the hand.
    pub ways: Vec<Way>,
    /// What the spell remembers from the moment that it was cast: "if you
    /// controlled a Dragon as you cast this spell". Asked for with the
    /// condition `as_cast`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub as_cast: Vec<Condition>,
    /// The same for numbers, for the value `counted_as_cast`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub counted_as_cast: Vec<Value>,
    /// Companion: what the starting deck has to be like (rule 702.139).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub companion: Option<DeckRule>,
    /// If it is a commander, its owner chooses a colour before the game begins.
    /// That is the chosen colour wherever it goes, and part of its colour
    /// identity.
    #[serde(skip_serializing_if = "is_false")]
    pub color_as_commander: bool,
    /// As the deck is made, its owner chooses this many colours for cards with
    /// this name, see [`ManaOf::NotedColors`]. Who didn't is asked before the
    /// game begins.
    #[serde(skip_serializing_if = "is_zero")]
    pub circled_colors: u32,
    /// It is removed from the deck unless the game is played for ante (rule
    /// 407.3).
    #[serde(skip_serializing_if = "is_false")]
    pub only_for_ante: bool,
    /// What a conspiracy changes about how the game starts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beginning: Option<Box<Beginning>>,
    /// The numbers that are lit up on an Attraction, for each version of the
    /// card (rule 718.1).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lights: Vec<Vec<u8>>,
    /// Set for sheets of stickers, which are no cards (rule 123.2). They only
    /// need this and a name, and count as tokens here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stickers: Option<Box<StickerSheet>>,
    /// The names of the two cards that a melded permanent is made of.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub melds: Vec<String>,
    /// The mana value, if it does not follow from the cost: for melded
    /// permanents, the one of both cards together (rule 202.3c).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mana_value: Option<u32>,
    /// "Cast this spell only ..." (rule 601.3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cast_if: Option<Condition>,
    /// Short for an entry in `optional_costs`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kicker: Option<Costs>,
    /// Short for an entry in `ways`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flashback: Option<Costs>,
    /// For Auras: what they can enchant.
    pub enchant: Option<Filter>,
    /// It has to be like this, too, as it is chosen for the Aura spell, but not
    /// later: "you can't choose an untapped creature as this spell's target".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enchant_at_first: Option<Filter>,
    /// For Auras that enchant players.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enchant_player: Option<Who>,
    /// For Auras that enchant a card in a graveyard. An ability of theirs can
    /// give them something else to enchant.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enchant_card: Option<Filter>,
    pub abilities: Vec<Arc<Ability>>,
    /// For dungeons (rule 309). The first one is at the top.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rooms: Vec<Room>,
    /// How the card and its other `faces` belong together.
    pub layout: Layout,
    /// The back of a double-faced card, both halves of a split card, the
    /// Adventure... Each is a definition of its own.
    pub faces: Vec<CardDef>,
    /// Tokens can be created by effects but never put in a deck. The same goes
    /// for what two cards meld into.
    pub token: bool,
    /// A short description in the author's own words.
    pub text: String,
}

impl CardDef {
    /// Whether it has abilities that are neither keywords nor in `abilities`.
    pub(crate) fn has_more_abilities(&self) -> bool {
        self.spell.is_some()
            || !self.additional_costs.is_empty()
            || !self.optional_costs.is_empty()
            || !self.ways.is_empty()
            || self.cast_if.is_some()
            || self.kicker.is_some()
            || self.flashback.is_some()
            || self.is_aura()
            || !self.rooms.is_empty()
    }

    /// Whether one of its optional or alternative costs is this ability:
    /// "awaken", or "kicker" also for multikicker, sticker kicker and each of
    /// two kickers (rule 702.33).
    pub(crate) fn has_cost_called(&self, name: &str) -> bool {
        let kicker = |x: &str| name == "kicker" && (x.starts_with("kicker ") || x == "sticker kicker");
        self.optional_costs.iter().any(|c| c.name == name || kicker(&c.name))
            || self.ways.iter().any(|w| w.name == name)
    }
}

/// What is on a sheet of stickers (rule 123.1).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct StickerSheet {
    /// The name stickers.
    pub names: Vec<String>,
    /// How many art stickers there are.
    pub art: u8,
    pub abilities: Vec<AbilitySticker>,
    /// The power and toughness stickers.
    pub sizes: Vec<SizeSticker>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbilitySticker {
    /// How many ticket counters it costs.
    #[serde(default)]
    pub cost: u32,
    /// `add_ability` and `add_keyword`.
    pub gives: Vec<Modification>,
    /// What it says, in the author's own words.
    #[serde(default)]
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizeSticker {
    #[serde(default)]
    pub cost: u32,
    pub power: i32,
    pub toughness: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StickerKind {
    Name,
    Ability,
    PowerAndToughness,
    Art,
}

/// See [`Effect::PutSticker`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PutSticker {
    /// Where they can go. Players only put stickers on what they own.
    pub on: Sel,
    /// Empty for any kind.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<StickerKind>,
    #[serde(default = "value_one", skip_serializing_if = "is_one")]
    pub up_to: Value,
    /// "With ticket cost X or less without paying that sticker's ticket cost."
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_up_to: Option<Value>,
}

/// See [`Value::Stickers`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StickerCount {
    pub on: Sel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<StickerKind>,
    /// Only the one that got there last: "that sticker".
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub newest: bool,
    /// "Each name sticker with eight or more letters."
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_least: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_most: Option<u32>,
    /// "That begins with the chosen letter."
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub begins_as_chosen: bool,
    #[serde(default)]
    pub count: StickerNumber,
}

/// What is added up for these stickers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StickerNumber {
    /// One for each of them.
    #[default]
    Stickers,
    /// How often this letter is on them.
    Letter(char),
    /// How many different vowels are on each of them (rule 123.6e).
    Vowels,
    Power,
    Toughness,
}

/// Cards with more than one set of characteristics (rules 709 to 722).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    #[default]
    Normal,
    /// The card itself is the front, its only face is the back. It is cast as
    /// the front and can turn over on the battlefield (rule 712).
    Transform,
    /// Like `transform`, but either side can be played and it never turns over.
    Modal,
    /// Two halves in `faces`, and one of them is cast (rule 709). The card
    /// itself only needs a name.
    Split,
    /// A split card whose halves can be cast together from the hand (rule 702.102).
    Fuse,
    /// A split card whose second half is only cast from the graveyard, and
    /// exiled afterwards (rule 702.127).
    Aftermath,
    /// A split card that is a permanent: only the doors that are unlocked have
    /// their name, cost and abilities on the battlefield (rule 709.5).
    Room,
    /// A permanent with an Adventure as its face (rule 715).
    Adventure,
    /// A permanent with a spell of which copies can be cast (rule 723).
    Prepare,
    /// Like an Adventure, but it is shuffled into the library (rule 720).
    Omen,
    /// The face replaces the card once it is flipped (rule 710).
    Flip,
    /// The face has the other cost, colour, power and toughness (rule 718).
    Prototype,
    /// What the two cards in `melds` become together (rule 713). It is no card
    /// that anybody can have in a deck.
    Melded,
}

impl Layout {
    /// Two halves that can be there at once. The card itself has what both have.
    pub(crate) fn is_joined(&self) -> bool {
        matches!(self, Layout::Split | Layout::Fuse | Layout::Aftermath | Layout::Room)
    }
}

/// One half of a Room (rule 709.5j).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Door {
    Left,
    Right,
}

/// What [`Trigger::Unlocks`] waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unlocked {
    /// The door that has this ability. It is `door` once the card is read.
    ThisDoor,
    Door(Door),
    /// Any Room of which both doors are unlocked now.
    WholeRoom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DoorChange {
    Unlock,
    Lock,
    Either,
}

/// A room of a dungeon. What it does triggers when the player gets there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Room {
    pub name: String,
    /// The rooms that it leads to, by position. None means that this is the end.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub next: Vec<usize>,
    #[serde(rename = "do")]
    pub body: Body,
    /// What it does, in the author's own words.
    #[serde(default)]
    pub text: String,
}

/// A cost with any number of parts. A plain mana cost can be written as text.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "CostsForm", into = "CostsForm")]
pub struct Costs(pub Vec<Cost>);

#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum CostsForm {
    Mana(ManaCost),
    List(Vec<Cost>),
    One(Box<Cost>),
}
impl From<CostsForm> for Costs {
    fn from(c: CostsForm) -> Self {
        match c {
            CostsForm::Mana(m) => Costs(vec![Cost::Mana(m)]),
            CostsForm::List(c) => Costs(c),
            CostsForm::One(c) => Costs(vec![*c]),
        }
    }
}
impl From<Costs> for CostsForm {
    fn from(c: Costs) -> Self {
        match &c.0[..] {
            [Cost::Mana(m)] => CostsForm::Mana(m.clone()),
            _ => CostsForm::List(c.0),
        }
    }
}
impl From<ManaCost> for Costs {
    fn from(m: ManaCost) -> Self {
        Costs(vec![Cost::Mana(m)])
    }
}
impl Costs {
    pub(crate) fn is_nothing(&self) -> bool {
        self.0.is_empty()
    }
    /// All the mana in it.
    pub fn mana(&self) -> ManaCost {
        mana_in(&self.0)
    }
    /// With this much mana for every {X}.
    pub(crate) fn with_mana_x(&self, x: u32) -> Costs {
        let mana = |c: &Cost| match c {
            Cost::Mana(m) => Cost::Mana(m.with_x(x)),
            Cost::Waterbend(m) => Cost::Waterbend(m.with_x(x)),
            c => c.clone(),
        };
        Costs(self.0.iter().map(mana).collect())
    }
    /// With so much less generic mana, or more if it is negative.
    pub(crate) fn cheaper(&self, less: i32) -> Costs {
        let mut out = self.clone();
        if less < 0 && !out.0.iter().any(|c| matches!(c, Cost::Mana(_))) {
            out.0.push(Cost::Mana(ManaCost::default()));
        }
        for c in &mut out.0 {
            if let Cost::Mana(m) = c {
                *m = m.minus(&ManaCost::generic(less.max(0) as u32));
                m.generic += less.min(0).unsigned_abs();
                break;
            }
        }
        out
    }
    /// Everything except mana.
    pub fn rest(&self) -> impl Iterator<Item = &Cost> {
        self.0.iter().filter(|c| !matches!(c, Cost::Mana(_)))
    }
}
pub(crate) fn mana_in(costs: &[Cost]) -> ManaCost {
    costs.iter().fold(ManaCost::default(), |a, c| match c {
        Cost::Mana(m) => a.plus(m),
        Cost::Waterbend(m) => a.plus(&m.by_tapping()),
        _ => a,
    })
}

/// An extra cost that the player may pay while casting (rule 601.2b).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionalCost {
    /// What conditions and values call it: "kicker", "buyback"... `buyback`
    /// puts the card back into the hand by itself, the others do nothing.
    pub name: String,
    pub cost: Costs,
    /// Whether it can be paid any number of times.
    #[serde(default)]
    pub repeat: bool,
    /// The same, but the player says at once how often. The spell may cost
    /// less for it: "sacrifice any number of creatures".
    #[serde(default, skip_serializing_if = "is_false")]
    pub any_number: bool,
}

/// Another way to cast a card (rules 118.9, 601.2b, 601.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Way {
    /// What conditions and players call it: "flashback", "escape", "evoke"...
    pub name: String,
    /// Paid instead of the mana cost. Without it, the mana cost stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<Costs>,
    /// Paid on top of that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plus: Option<Costs>,
    /// Where the card is. Without it, wherever it can be cast from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Zone>,
    #[serde(default, rename = "if", skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
    /// The face that is cast, if it is another one: 1 is the first of `faces`.
    #[serde(default)]
    pub side: u8,
    /// What the spell does instead of the usual, as for overload and cleave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell: Option<Body>,
    /// It can be cast whenever an instant could.
    #[serde(default)]
    pub flash: bool,
    /// The card is exiled when it leaves the stack without becoming a permanent.
    #[serde(default)]
    pub exile_after: bool,
    /// What the resolving spell does right after the permanent entered, such as
    /// setting up "return it at the beginning of the next end step" for dash.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub then: Vec<Effect>,
}

/// Targets, modes and instructions of a spell or ability.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Body {
    pub targets: Vec<TargetSpec>,
    pub effects: Vec<Effect>,
    /// The controller chooses `choose` of these. Targets and effects outside
    /// the modes come first.
    pub modes: Vec<Mode>,
    pub choose: Value,
    /// The fewest modes to choose, if that is not `choose`: 1 for "one or both".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at_least: Option<Value>,
    /// "You may choose two": so many or none.
    #[serde(skip_serializing_if = "is_false")]
    pub or_none: bool,
    /// The same mode can be chosen again.
    pub repeat: bool,
    /// An opponent chooses the mode (rule 700.2e). They are `that_player` then.
    #[serde(skip_serializing_if = "is_false")]
    pub opponent_chooses: bool,
    /// Chance chooses the modes: "choose one at random".
    #[serde(default, skip_serializing_if = "is_false")]
    pub random: bool,
    /// The player who is the target is the chosen one of the permanent from the
    /// moment when the ability is put on the stack: "that player" of an ability
    /// that may resolve before this one.
    #[serde(skip_serializing_if = "is_false")]
    pub target_is_chosen: bool,
    /// The text of cards that were spliced onto this spell. No card has it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub spliced: Vec<Mode>,
    /// Paid for each mode beyond the first (rule 702.120).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub escalate: Option<Costs>,
    /// "Choose one that hasn't been chosen": only modes that were not chosen
    /// for this ability of this object before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unchosen: Option<Unchosen>,
}

/// Since when a mode must not have been chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unchosen {
    Ever,
    ThisTurn,
}

impl Default for Body {
    fn default() -> Self {
        Body {
            targets: vec![],
            effects: vec![],
            modes: vec![],
            choose: Value::N(1),
            at_least: None,
            or_none: false,
            repeat: false,
            opponent_chooses: false,
            random: false,
            target_is_chosen: false,
            spliced: vec![],
            escalate: None,
            unchosen: None,
        }
    }
}

impl Body {
    /// What choosing this mode costs on top, after so many others.
    pub(crate) fn price(&self, mode: usize, others: usize) -> Option<&Costs> {
        let more = self.escalate.as_ref().filter(|_| others > 0);
        self.modes[mode].cost.as_ref().or(more)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mode {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub targets: Vec<TargetSpec>,
    pub effects: Vec<Effect>,
    /// Paid on top if this mode is chosen, as with spree.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<Costs>,
    /// How much of `choose` it takes: "choose up to five {P} worth of modes".
    #[serde(default = "one", skip_serializing_if = "is_just_one")]
    pub worth: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetSpec {
    pub what: TargetKind,
    #[serde(default = "value_one")]
    pub min: Value,
    #[serde(default = "value_one")]
    pub max: Value,
    /// "Another target": must differ from everything targeted earlier.
    #[serde(default)]
    pub another: bool,
    /// "Each mode must target a different player": nothing that another mode
    /// of this spell or ability targets.
    #[serde(default, skip_serializing_if = "is_false")]
    pub apart: bool,
    /// "This ability still resolves if its target becomes illegal."
    #[serde(default, skip_serializing_if = "is_false")]
    pub resolves_without: bool,
    /// What they must have in common, or how much they can be together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<PickLimit>,
    /// Divide this much among the targets, at least 1 each, while casting
    /// (rule 601.2d). `damage_divided` then deals it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub divide: Option<Value>,
    /// "Distribute up to that many": the last target can get less.
    #[serde(default, skip_serializing_if = "is_false")]
    pub divide_less: bool,
    /// Never fewer than there can be: "for each opponent, destroy target
    /// artifact that player controls" with the limit that all of them have
    /// different controllers.
    #[serde(default, skip_serializing_if = "is_false")]
    pub as_many_as_possible: bool,
    /// "Target creature of an opponent's choice": this player chooses it. If it
    /// can be one of several, the controller of the spell or ability says who,
    /// and that is `chosen_player` from then on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_by: Option<Sel>,
    /// "Chosen at random": nobody is asked.
    #[serde(default, skip_serializing_if = "is_false")]
    pub random: bool,
    /// It has to be like this only as it is chosen: "you may cast this as though
    /// it had flash if it targets a permanent you control".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_first: Option<Filter>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum TargetKind {
    /// Creature, player or planeswalker.
    AnyTarget,
    Permanent(Filter),
    Player(Who),
    /// "Target player who controls more lands than you do."
    PlayerWho(PlayerWho),
    Spell(Filter),
    /// An activated or triggered ability on the stack, by its source.
    Ability(Filter),
    CardIn {
        zone: Zone,
        filter: Filter,
    },
    /// Any of these: "creature or player", "spell or ability".
    AnyOf(Vec<TargetKind>),
}

/// `{"player_who": {"one_of": SELECTOR}}`
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerWho {
    pub one_of: Sel,
    /// "As you activate this ability": it does not matter later.
    #[serde(default, skip_serializing_if = "is_false")]
    pub at_first: bool,
}

impl TargetSpec {
    /// One target of this kind.
    pub fn one(what: TargetKind) -> Self {
        TargetSpec {
            what,
            min: Value::N(1),
            max: Value::N(1),
            another: false,
            apart: false,
            resolves_without: false,
            limit: None,
            divide: None,
            divide_less: false,
            as_many_as_possible: false,
            chosen_by: None,
            random: false,
            at_first: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum Who {
    You,
    Opponent,
    Any,
}

/// Read by hand, so that keywords from the table look like the others; see
/// `keywords.rs`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", remote = "Self")]
#[serde(deny_unknown_fields)]
pub enum Keyword {
    Deathtouch,
    Defender,
    DoubleStrike,
    FirstStrike,
    Flash,
    Flying,
    Haste,
    Hexproof,
    Indestructible,
    Lifelink,
    Menace,
    Prowess,
    Reach,
    Shroud,
    Trample,
    Vigilance,
    /// Protection from anything that matches the filter.
    Protection(Box<Filter>),
    /// Opponents cannot target it with spells and abilities whose source
    /// matches (rule 702.11e).
    HexproofFrom(Box<Filter>),
    Ward(Costs),
    Equip(Costs),
    Cycling(Costs),
    /// Damage to creatures is dealt as -1/-1 counters (rule 702.80).
    Wither,
    /// Like wither, and players get poison counters (rule 702.90).
    Infect,
    /// Combat damage to a player also gives this many poison counters (rule 702.164).
    Toxic(u32),
    /// Can be cast face down for {3} and turned up for this cost (rule 702.37).
    Morph(Costs),
    /// Morph, and it gets a +1/+1 counter as it is turned up this way.
    Megamorph(Costs),
    /// Morph, and it has ward {2} while it is face down (rule 702.168).
    Disguise(Costs),
    /// Tap creatures with this much power: it is a creature until end of turn
    /// (rule 702.122).
    Crew(u32),
    /// Tap creatures with this much power: it is `saddled` until end of turn
    /// (rule 702.171).
    Saddle(u32),
    /// Untapped creatures of yours help to cast the spell (rule 702.51).
    Convoke,
    /// Untapped artifacts of yours help to cast the spell (rule 702.126).
    Improvise,
    /// Cards that are exiled from your graveyard help to cast it (rule 702.66).
    Delve,
    /// It turns over as night falls and enters turned over at night (rule 702.145).
    Daybound,
    /// The same for the other side.
    Nightbound,
    /// With ten permanents you get the city's blessing (rule 702.131).
    Ascend,
    /// With three historic permanents you have an enduring story for the rest
    /// of the game.
    Storied,
    /// Your speed is at least 1 (rule 702.179).
    StartYourEngines,
    /// It can attack in a band, and its controller divides the damage of what
    /// it fights with (rule 702.22).
    Banding,
    /// The same, but only among creatures that match: "bands with other
    /// legendary creatures".
    BandsWithOther(Box<Filter>),
    /// Any other keyword that is only short for something: `"exalted"`,
    /// `{"bushido": 1}`, `{"echo": "{2}{R}"}`.
    #[serde(skip)]
    Named(Box<NamedKeyword>),
}

/// Something that a player is or has (rules 702.131, 726, 727).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Title {
    /// Only one player is the monarch.
    Monarch,
    /// Only one player has the initiative.
    Initiative,
    CitysBlessing,
    EnduringStory,
}

impl Title {
    /// Any number of players can have it, and nobody loses it.
    pub(crate) fn for_good(self) -> bool {
        matches!(self, Title::CitysBlessing | Title::EnduringStory)
    }
}

/// What the rules count for each player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tally {
    /// From 0 to 4 (rule 702.179).
    Speed,
    /// How often the Ring tempted them.
    RingTemptations,
    /// Dungeons that they completed.
    Dungeons,
    /// Those of them with different names.
    DungeonNames,
    /// How often they cast their commanders from the command zone.
    CommanderCasts,
    /// Spells that they cast this turn.
    SpellsCast,
    /// Turns that they have begun this game.
    Turns,
    /// The extra ones among those.
    ExtraTurns,
}

impl Keyword {
    /// How it is written in JSON, without its number or cost.
    pub fn name(&self) -> &str {
        match self {
            Keyword::Deathtouch => "deathtouch",
            Keyword::Defender => "defender",
            Keyword::DoubleStrike => "double_strike",
            Keyword::FirstStrike => "first_strike",
            Keyword::Flash => "flash",
            Keyword::Flying => "flying",
            Keyword::Haste => "haste",
            Keyword::Hexproof => "hexproof",
            Keyword::Indestructible => "indestructible",
            Keyword::Lifelink => "lifelink",
            Keyword::Menace => "menace",
            Keyword::Prowess => "prowess",
            Keyword::Reach => "reach",
            Keyword::Shroud => "shroud",
            Keyword::Trample => "trample",
            Keyword::Vigilance => "vigilance",
            Keyword::Protection(_) => "protection",
            Keyword::HexproofFrom(_) => "hexproof_from",
            Keyword::Ward(_) => "ward",
            Keyword::Equip(_) => "equip",
            Keyword::Cycling(_) => "cycling",
            Keyword::Wither => "wither",
            Keyword::Infect => "infect",
            Keyword::Toxic(_) => "toxic",
            Keyword::Morph(_) => "morph",
            Keyword::Megamorph(_) => "megamorph",
            Keyword::Disguise(_) => "disguise",
            Keyword::Crew(_) => "crew",
            Keyword::Saddle(_) => "saddle",
            Keyword::Convoke => "convoke",
            Keyword::Improvise => "improvise",
            Keyword::Delve => "delve",
            Keyword::Daybound => "daybound",
            Keyword::Nightbound => "nightbound",
            Keyword::Ascend => "ascend",
            Keyword::Storied => "storied",
            Keyword::StartYourEngines => "start_your_engines",
            Keyword::Banding => "banding",
            Keyword::BandsWithOther(_) => "bands_with_other",
            Keyword::Named(k) => &k.name,
        }
    }
}

impl Who {
    /// Whether this is `p`, seen by `you`.
    pub fn is(self, p: PlayerId, you: PlayerId) -> bool {
        match self {
            Who::Any => true,
            Who::You => p == you,
            Who::Opponent => p != you,
        }
    }
}

/// A condition on one object, read from the point of view of the source.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum Filter {
    Any,
    /// The source itself.
    This,
    /// Anything except the source.
    Other,
    /// The object the source is attached to.
    Host,
    /// The permanent whose static ability gives this ability.
    Giver,
    Type(CardType),
    Supertype(Supertype),
    Subtype(String),
    Color(Color),
    Colorless,
    /// It has no abilities at all.
    NoAbilities,
    /// There is an {X} in its mana cost.
    XInCost,
    HasAdventure,
    Keyword(Keyword),
    /// The keyword with this name, whatever its number or cost: "with cycling".
    HasKeyword(String),
    Token,
    Tapped,
    Attacking,
    Blocking,
    /// Attacks, and nothing was declared as a blocker for it (rule 509.1h).
    Unblocked,
    /// Attacks and was blocked, even if what blocked it is gone.
    Blocked,
    /// Is blocking one of these.
    Blocks(Box<Sel>),
    /// One of these is blocking it.
    BlockedBy(Box<Sel>),
    /// Attacks in a band with one of these (rule 702.22).
    BandedWith(Box<Sel>),
    Controller(Who),
    Owner(Who),
    /// One of these players controls it: "target creature that player controls".
    ControlledBy(Box<Sel>),
    OwnedBy(Box<Sel>),
    /// Attacks one of these players: "creature attacking you".
    AttackingPlayer(Box<Sel>),
    /// Attacks them or a planeswalker of theirs.
    AttackingNear(Box<Sel>),
    /// Attacks a permanent that matches: "attacking a battle".
    AttackingA(Box<Filter>),
    /// A battle that one of these players protects (rule 310.9).
    ProtectedBy(Box<Sel>),
    PowerAtLeast(Box<Value>),
    PowerAtMost(Box<Value>),
    ToughnessAtMost(Box<Value>),
    /// Its toughness is greater than its power.
    MoreToughnessThanPower,
    /// Its power is greater than its base power (rule 208.4b).
    MoreThanBasePower,
    BasePower(i32),
    BaseToughness(i32),
    /// Its power, toughness or mana value is odd. Zero is even.
    Odd(Quality),
    /// It has an activated ability, wherever that works.
    HasActivated,
    /// It has so many activated abilities: "another activated ability" is 2.
    ActivatedAtLeast(u32),
    /// It has an activated ability with {T} in its cost.
    HasTapAbility,
    /// One of its abilities is a mana ability.
    HasManaAbility,
    /// An activated ability that is no mana ability.
    HasOtherAbility,
    /// It could have been declared as an attacker this turn.
    CouldAttack,
    /// It has dealt damage since it came to where it is.
    HasDealtDamage,
    HasDealtCombatDamage,
    /// One of these spells or abilities could have this as its only target.
    CouldBeTargetOf(Box<Sel>),
    /// A mana symbol is more than once in its mana cost.
    RepeatsManaSymbol,
    /// It has one of these mana costs: "an artifact card with mana cost {0}
    /// or {1}".
    ManaCosts(Vec<ManaCost>),
    /// Something else about it, which is `whom` in the condition: "with power
    /// equal to its toughness", "with mana value less than or equal to the
    /// number of cards in its controller's graveyard".
    Where(Box<Condition>),
    /// It is odd or even, whichever of these words was chosen.
    OddAsChosen(Quality),
    ManaValueAtLeast(Box<Value>),
    ManaValueAtMost(Box<Value>),
    Named(String),
    HasCounter(String),
    /// Counters of any kind.
    HasCounters,
    /// Something that matches is attached to it, such as an Equipment.
    HasAttached(Box<Filter>),
    /// Paired with another creature (rule 702.95b).
    Paired,
    /// Remembered by this permanent, see [`Effect::NoteObjects`].
    Noted,
    /// With a sticker on it, or with one of this kind (rule 123.4).
    Stickered(Option<StickerKind>),
    /// It is attached to this.
    AttachedTo(Box<Sel>),
    /// It is attached to a permanent of its own controller, as Auras have to be
    /// for "modified" (rule 700.9).
    AttachedToOwn,
    /// An Aura, in any zone, that could enchant this.
    CouldEnchant(Box<Sel>),
    /// This Aura could enchant it.
    EnchantableBy(Box<Sel>),
    FaceDown,
    /// What the card itself is, also while it is face down: "if it's a
    /// creature card".
    CardType(CardType),
    /// A Room with a door that is locked.
    HasLockedDoor,
    /// A card with two faces, a transforming or a modal one (rule 712.1).
    DoubleFaced,
    /// A double-faced permanent with its back face up (rule 701.27h).
    Transformed,
    /// Marked with this word by [`Modification::Mark`], such as "saddled".
    Marked(String),
    /// It has what was chosen with [`Effect::Choose`]: "creatures of the chosen
    /// type". `player` means that the chosen player controls it, `number` that
    /// it has that mana value.
    Chosen(Topic),
    /// What `{"chosen": "player"}` becomes when an effect begins.
    ControlledByPlayer(PlayerId),
    /// Exiled by an effect or a cost of the source (rule 607.2a).
    ExiledWithThis,
    /// `{"exiled_by": "you"}`: exiled by an ability that this player controlled.
    ExiledBy(Who),
    /// It is in this zone: "a creature card put into a graveyard this way".
    InZone(Zone),
    /// The Ring-bearer of whoever controls it (rule 701.54e).
    RingBearer,
    /// It is one of these: "when that creature dies".
    Is(Box<Sel>),
    /// It is a permanent now, and did not only look like this when it left.
    OnBattlefield,
    /// A creature that cannot attack or use {T} yet (rule 302.6).
    SummoningSick,
    /// Its controller has not controlled it continuously since their most
    /// recent turn began, whether it is a creature with haste or not.
    NewlyControlled,
    Goaded,
    /// It attacks, and something required that as it was declared as an attacker.
    HadToAttack,
    /// Somebody's commander.
    Commander,
    /// A spell or ability with a single target: one that has two is not, even if
    /// both are the same creature.
    SingleTarget,
    /// One with at least one target.
    WithTargets,
    /// A spell that modes were chosen for.
    Modal,
    /// Everything that a spell or ability targets is the same one, and is like
    /// this: "that targets only a single creature you control".
    TargetsOnly(Box<TargetKind>),
    /// The same for one that targets at least one of these.
    Targets(Box<TargetKind>),
    /// Of the abilities on the stack, only these.
    ActivatedAbility,
    TriggeredAbility,
    /// And only one with this name, such as "loyalty" or "cycling".
    AbilityCalled(String),
    /// A spell that was cast in this way, or the permanent it became.
    CastAs(String),
    /// The same for an optional cost that was paid: `{"paid": "kicker"}`.
    Paid(String),
    /// It was cast from one of these zones.
    CastFrom(Vec<Zone>),
    /// A card that somebody may cast in this way, wherever it is: a foretold
    /// card is one with `{"may_be_cast": "foretell"}`.
    MayBeCast(String),
    /// "The first instant or sorcery spell you cast each turn": the first
    /// spell like this that its controller cast this turn.
    FirstEachTurn(Box<Filter>),
    /// "The second spell cast this turn", whoever cast it.
    CastAsNumber(u32),
    /// A permanent that was untapped as this turn began.
    BeganUntapped,
    /// A card, or the spell or permanent it became, that this exiled.
    WasExiledWithThis,
    /// A token that this created.
    CreatedWithThis,
    /// One of these, or the spell or permanent that one of them became.
    Was(Box<Sel>),
    /// An Aura that says it enchants just this: `{"has_enchant": {"type":
    /// "creature"}}` for "enchant creature".
    HasEnchant(Box<Filter>),
    /// A land that could produce mana of this type (rule 106.7).
    CouldProduce(ManaType),
    /// What you noted as you drafted cards with this name is about it, see
    /// [`crate::DraftNote`].
    Drafted {
        with: String,
        by: DraftedBy,
    },
    /// It has a colour, a creature type or something else in common with one
    /// of these.
    Shares {
        what: Quality,
        with: Box<Sel>,
        /// With another one of these: that it is one of them itself doesn't
        /// count.
        #[serde(default, skip_serializing_if = "is_false")]
        another: bool,
    },
    /// It has a colour that no commander of yours has in its colour identity.
    /// False if you have no commander.
    OutsideIdentity,
    /// True for everything. In protection it tells what stays attached: "This
    /// effect doesn't remove Auras" is `{"keeps": {"subtype": "Aura"}}`.
    Keeps(Box<Filter>),
    /// A card in a graveyard with enough of these above it, which came there
    /// after it. Or it is `directly` below one.
    Under {
        what: Box<Filter>,
        #[serde(default = "one")]
        at_least: u32,
        #[serde(default, skip_serializing_if = "is_false")]
        directly: bool,
    },
    /// What `that` is in an event of this turn, such as a creature that was
    /// dealt damage by the source.
    ThisTurn(Box<Trigger>),
    All(Vec<Filter>),
    AnyOf(Vec<Filter>),
    Not(Box<Filter>),
}

/// What a choice is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum Topic {
    Color,
    CreatureType,
    LandType,
    CardType,
    Name,
    Player,
    Number,
    Word,
    /// The word in a text that another one replaces, see [`Effect::ChangeText`].
    OldWord,
    /// The one that takes its place.
    NewWord,
}

/// What [`Effect::Choose`] offers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum ChooseWhat {
    Color,
    /// Only these.
    Colors(Vec<Color>),
    CreatureType,
    CreatureTypes(Vec<String>),
    /// Every creature type except these.
    CreatureTypeBut(Vec<String>),
    /// "A creature type that hasn't been noted for this".
    NewCreatureType,
    /// The same, but one that this has: "one of its creature types".
    NewCreatureTypeOf(Sel),
    LandType,
    BasicLandType,
    NonbasicLandType,
    CardType(Vec<CardType>),
    /// A card type that at least two of these have.
    SharedCardType(Sel),
    /// The name of a card that matches. Looks at types and supertypes only.
    Name(Filter),
    /// The name of one of these.
    NameOf(Sel),
    Player(Sel),
    /// From the first number to the second.
    Number(Value, Value),
    /// The same without the numbers that this permanent is marked with, see
    /// [`Modification::Mark`].
    UnmarkedNumber(Value, Value),
    /// Words of the card itself, which [`Condition::Chose`] asks for.
    Word(Vec<String>),
    /// A kind of counter that is on one of these permanents or players. After
    /// that it is the kind "chosen".
    CounterKind(Sel),
    /// One of these kinds that `without` has no counter of.
    NewCounterKind {
        #[serde(rename = "of")]
        kinds: Vec<String>,
        without: Sel,
    },
}

/// How a modification uses what was chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChosenAs {
    AddColor,
    SetColor,
    AddCreatureType,
    SetCreatureType,
    AddLandType,
    SetLandType,
    SetName,
    /// All colour words in the text of spells and permanents are the chosen
    /// colour.
    ColorWords,
}

/// Selects objects or players while an effect runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum Sel {
    This,
    /// The targets chosen for the n-th entry of `targets`, from 0.
    Target(usize),
    /// The object that caused the trigger.
    That,
    /// All of them, for "one or more": "whenever you attack with two or more
    /// creatures, those creatures ...".
    Those,
    /// The player involved in the trigger.
    ThatPlayer,
    /// All of them, for "one or more" that asks nothing about the players: "each
    /// opponent dealt damage".
    ThosePlayers,
    /// What the previous effect created, moved or chose.
    Last,
    /// What the latest damage of this spell or ability was dealt to.
    Damaged,
    /// The cards that the latest effect let somebody draw.
    Drawn,
    /// What the latest effect that destroyed, sacrificed, discarded or moved
    /// something moved, as it was before: "for each creature destroyed this
    /// way, its controller ...". Tokens are among them.
    Moved,
    /// Only those that went to this zone.
    MovedTo(Zone),
    /// Who or what was dealt damage by the latest effect that dealt damage,
    /// made players gain or lose life or let them draw; or who gained life,
    /// lost life or drew cards because of it.
    Affected,
    /// What was sacrificed, discarded, exiled... to pay the costs.
    Paid,
    /// The creatures that convoked the spell, or the spell that became this.
    Convoked,
    /// The opponent who was chosen for the cost `promise_opponent`.
    Promised,
    /// Auras and Equipment that are attached to these, or were when they left.
    /// Those that are gone, too, are what they were.
    AttachedTo(Box<Sel>),
    /// The one of these that came to its zone last: "the last creature card
    /// exiled with it". Of players it is the one who was chosen last.
    Newest(Box<Sel>),
    /// Who voted for this word, once for each vote.
    Voters(String),
    /// The same for a number.
    VotersOfNumber(Box<Value>),
    /// The permanents, cards or players with votes, or with the most votes or
    /// tied for them.
    Voted,
    MostVoted,
    /// Each opponent who voted for a choice that you voted for, or for one that
    /// you did not vote for.
    VotedAsYou,
    VotedDifferently,
    /// What the source is attached to.
    Host,
    /// The permanent whose static ability gives this ability, such as the
    /// Equipment in `Equipped creature has "Sacrifice this Equipment: ..."`.
    Giver,
    /// The permanent that became a target, if the trigger is about that, or
    /// what was crewed, saddled and so on, see [`Trigger::Does`]. For
    /// "whenever a player activates an ability" it is what the ability is from,
    /// and for "becomes attached" the Aura or Equipment.
    Aimed,
    /// Every matching permanent.
    Each(Filter),
    /// Every matching card in a zone of the chosen players. On the
    /// battlefield, the permanents they control.
    CardsIn {
        zone: Zone,
        who: Box<Sel>,
        #[serde(default = "any_filter")]
        filter: Filter,
    },
    /// The top cards of each chosen player's library.
    TopCards {
        #[serde(default = "boxed_you")]
        who: Box<Sel>,
        #[serde(default = "boxed_one")]
        count: Box<Value>,
    },
    /// Every object that such an event was about this turn, once each, in the
    /// order of these events: "the sorcery spells they cast this turn".
    ObjectsOf(Box<Trigger>),
    /// The object that the last such event this turn was about: "the last card
    /// you drew this turn".
    LastOf(Box<Trigger>),
    /// What [`Effect::NoteObjects`] noted for this last.
    LastNoted,
    /// Everything that it noted: "the Goblins it devoured".
    AllNoted,
    /// Cards that were spliced onto these spells.
    SplicedOnto(Box<Sel>),
    /// The top matching cards of each chosen player's graveyard: those that
    /// were put there last.
    TopOfGraveyard {
        #[serde(default = "boxed_you")]
        who: Box<Sel>,
        #[serde(default = "boxed_one")]
        count: Box<Value>,
        #[serde(default = "any_filter")]
        what: Filter,
        /// Those at the bottom instead.
        #[serde(default, skip_serializing_if = "is_false")]
        bottom: bool,
    },
    /// The cards at the bottom of each chosen player's library.
    BottomCards {
        #[serde(default = "boxed_you")]
        who: Box<Sel>,
        #[serde(default = "boxed_one")]
        count: Box<Value>,
    },
    /// Every spell or ability on the stack like this, without targeting it,
    /// except for the one that says so.
    OnStack(Box<TargetKind>),
    /// All that can be chosen as a source of damage: permanents, spells, what
    /// the abilities that wait are from and about, also if it is gone, and
    /// what is face up in the command zone (rule 609.7a).
    DamageSources,
    You,
    /// The commanders that you own, wherever they are.
    YourCommanders,
    EachOpponent,
    EachPlayer,
    /// Each player in turn order, starting with this one instead of the player
    /// whose turn it is.
    StartingWith(Box<Sel>),
    /// The player who sits to the left of this one and comes next in turn order.
    LeftOf(Box<Sel>),
    RightOf(Box<Sel>),
    ControllerOf(Box<Sel>),
    OwnerOf(Box<Sel>),
    /// The creature that this one is paired with (rule 702.95b).
    PartnerOf(Box<Sel>),
    /// Chosen with [`Effect::Choose`].
    ChosenPlayer,
    /// The player that this Aura is attached to.
    EnchantedPlayer,
    /// Those of these objects that match: "each creature card milled this way".
    Among {
        those: Box<Sel>,
        what: Filter,
    },
    /// The first ones without the second ones: "each opponent other than ...".
    Except(Box<Sel>, Box<Sel>),
    /// All of these: "from your hand or graveyard".
    Together(Vec<Sel>),
    /// What the latest [`Effect::Pick`] chose, also after other effects.
    Picked,
    /// The other cards that [`Effect::DigUntil`] turned over: "put the rest
    /// on the bottom of your library".
    Rest,
    /// All the cards that it turned over.
    Dug,
    /// Players who searched a library during this spell or ability.
    Searched,
    /// Players who took the latest `may` or paid for the latest `pay`: "for
    /// each opponent who does".
    Agreed,
    /// Those of these players for whom something is true. In the condition,
    /// `whom` is the player: "each opponent who controls an artifact".
    PlayersWho(Box<Sel>, Box<Condition>),
    /// In an amount for several players or permanents, the one that gets it:
    /// "each opponent loses life equal to the number of cards in their hand".
    Whom,
    /// Players that were attacked with creatures this combat.
    AttackedPlayers,
    /// Players that you noted as you drafted cards with this name.
    NotedPlayers(String),
    /// In an ability that an effect gives: what this is as the effect begins,
    /// from then on. "It gains 'At the beginning of that player's upkeep, ...'"
    Now(Box<Sel>),
    /// What these became as they left, for example the cards of Auras that were
    /// attached to something. Those that didn't leave are still the same.
    Became(Box<Sel>),
    /// The defending player for each of these attackers.
    Defending(Box<Sel>),
    /// What these creatures attack: players, planeswalkers or battles.
    AttackedBy(Box<Sel>),
    /// The players and planeswalkers that these have dealt damage to this game.
    HurtBy(Box<Sel>),
    /// What these spells or abilities on the stack target.
    TargetsOf(Box<Sel>),
    /// What a selection became when an effect began.
    These(Vec<Target>),
}

/// A number. Plain JSON numbers work, as do the computed forms.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum Value {
    X,
    /// The amount in the trigger, such as damage dealt or life gained.
    ThatMuch,
    /// Permanents that match.
    Count(Filter),
    CountSel(Sel),
    /// How much damage these were dealt, life they lost or gained or cards they
    /// drew because of the latest effect that did such a thing. If life totals
    /// were exchanged, only the life that was lost.
    DoneTo(Sel),
    /// How much of the latest damage to these permanents was excess damage
    /// (rule 120.10).
    ExcessOn(Sel),
    PowerOf(Sel),
    /// The same for the keyword station, which some creatures use their
    /// toughness for.
    StationPowerOf(Sel),
    /// The total toxic value.
    ToxicOf(Sel),
    /// How many creature types were noted for them.
    TypesNotedFor(Sel),
    /// The numbers of this keyword together, as in "bushido 2".
    KeywordOf {
        of: Sel,
        named: String,
    },
    ToughnessOf(Sel),
    /// Without what only adds to it, such as counters (rule 208.4b).
    BasePowerOf(Sel),
    BaseToughnessOf(Sel),
    ManaValueOf(Sel),
    /// How many mana symbols of these colours are in their mana costs, or of
    /// any colour if none is named.
    ManaSymbols {
        of: Sel,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        colors: Vec<Color>,
        /// Only those that 2 life can pay for.
        #[serde(default, skip_serializing_if = "is_false")]
        phyrexian: bool,
    },
    /// The generic mana in their mana costs.
    GenericOf(Sel),
    /// How many votes there were for this word, or for these players or objects.
    Votes(String),
    VotesFor(Sel),
    /// The highest and the lowest number that got a vote.
    HighestVote,
    LowestVote,
    /// How often these commanders were cast from the command zone.
    CommandZoneCasts(Sel),
    /// The number in the card's `counted_as_cast` at the time when it was cast.
    CountedAsCast(usize),
    LifeOf(Sel),
    HandSizeOf(Sel),
    PoisonOf(Sel),
    /// Mana symbols of these colours in the costs of permanents you control
    /// (rule 700.5).
    Devotion(Vec<Color>),
    /// How many different ones there are, such as card types in a graveyard.
    Kinds {
        of: Sel,
        what: Quality,
    },
    /// The most of them that have one in common: "three or more lands with the
    /// same name".
    Alike {
        of: Sel,
        what: Quality,
    },
    /// Half of a number, rounded down unless it says otherwise.
    Half {
        of: Box<Value>,
        #[serde(default, skip_serializing_if = "is_false")]
        rounded_up: bool,
    },
    /// A third of a number and the like, rounded down unless it says otherwise.
    Share {
        of: Box<Value>,
        /// 3 for a third. "Divided evenly among them" is how many they are.
        parts: Box<Value>,
        #[serde(default, skip_serializing_if = "is_false")]
        rounded_up: bool,
    },
    /// What [`Effect::AddUp`] added up for these players.
    AddedUp(Sel),
    /// The highest number, or 0 if nothing matches.
    Greatest {
        of: Sel,
        what: Quality,
    },
    /// The lowest number, or 0 if nothing matches.
    Least {
        of: Sel,
        what: Quality,
    },
    /// The highest number that this is for one of these players or objects,
    /// each of them being `whom`, a player also `that_player`, or 0 without any.
    Highest {
        among: Sel,
        value: Box<Value>,
    },
    Lowest {
        among: Sel,
        value: Box<Value>,
    },
    /// 2 to the power of this.
    PowerOfTwo(Box<Value>),
    /// How much unspent mana they have.
    UnspentMana(Sel),
    /// Only mana of these types: "for each unspent green mana you have".
    UnspentManaOf {
        #[serde(default = "sel_you")]
        who: Sel,
        kinds: Vec<ManaType>,
    },
    /// Counters of this kind, or of every kind.
    CountersOn {
        on: Sel,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
    },
    /// How often this has happened this turn.
    Happened(Box<Trigger>),
    /// The sum of the amounts, such as life gained this turn.
    TotalOf(Box<Trigger>),
    /// How many different objects this has happened to this turn: "creatures
    /// that attacked this turn".
    ObjectsOf(Box<Trigger>),
    /// How many stickers there are on something, or what is on them.
    Stickers(Box<StickerCount>),
    /// The same for players: "opponents you attacked this turn".
    PlayersOf(Box<Trigger>),
    /// How often this has happened to these players this turn, or the sum of
    /// the amounts: "each opponent who lost 3 or more life this turn".
    HappenedTo {
        what: Box<Trigger>,
        who: Sel,
        #[serde(default, skip_serializing_if = "is_false")]
        total: bool,
        /// Every object only once: "dealt combat damage by three or more
        /// Pirates this turn".
        #[serde(default, skip_serializing_if = "is_false")]
        different: bool,
    },
    /// How often this optional cost was paid.
    TimesPaid(String),
    /// The same for these spells or permanents.
    TimesPaidFor {
        cost: String,
        of: Sel,
    },
    /// How many cards they had in hand as this turn began.
    HandAtTurnStart(Sel),
    /// Their life total then.
    LifeAtTurnStart(Sel),
    /// How often these permanents have mutated.
    TimesMutated(Sel),
    /// Mana spent to cast it, and the number of different colours in it.
    ManaSpent,
    ColorsSpent,
    /// How much of it was from snow permanents.
    SnowSpent,
    /// For how many symbols like {B/P} life was paid instead of mana.
    PaidWithLife,
    /// How much of it was of this kind: "if {W} was spent to cast this spell",
    /// "for each mana from a Treasure spent to cast it". With `on`, the mana
    /// that was spent to cast those.
    SpentOf {
        what: SpentKind,
        /// The text has a word for the colour, such as "three white mana", and no
        /// mana symbol.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        word: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<Sel>,
    },
    /// The highest number that you noted as you drafted cards with this name.
    DraftNumber(String),
    /// How many cards, or how many cards like this, you removed from the draft
    /// with cards of this name.
    DraftRemoved {
        with: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        what: Option<Box<Filter>>,
    },
    /// How many spells you have cast this game, or only those with this name.
    CastThisGame(Option<String>),
    /// How many cards with this name you have cycled this game.
    CycledThisGame(String),
    /// How many spells of yours with the name of this one have resolved this
    /// game. This one counts as soon as it resolves.
    TimesResolved,
    /// The life total that players start the game with.
    StartingLife,
    /// How many colours are in your commanders' colour identity.
    IdentityColors,
    /// How many players have lost the game.
    PlayersLost,
    /// Unlocked doors of permanents like this (rule 709.5j).
    UnlockedDoors(Box<Filter>),
    /// Creatures in the party of these players (rule 700.8).
    Party(Sel),
    /// The total power of the creatures that were declared as attackers this
    /// combat, as they were then (pack tactics).
    AttackPower,
    /// Mana spent to cast these spells or permanents, or for these abilities
    /// on the stack.
    ManaSpentOn(Sel),
    /// How many colours that mana had.
    ColorsSpentOn(Sel),
    /// The X that was chosen for this spell, or this ability on the stack.
    XOf(Sel),
    ChosenNumber,
    /// The total of the dice that were just rolled, or how many flips were won.
    Rolled,
    HighestRoll,
    LowestRoll,
    /// The results that were not chosen from "roll two d6 and choose one result".
    OtherRoll,
    /// How many different results there were.
    DifferentRolls,
    /// The most dice with the same result, so 2 or more are doubles (rule 706.5).
    AlikeRolls,
    /// How many dice have this result.
    RollsOf(u32),
    EvenRolls,
    OddRolls,
    /// The greatest number of results stored on this that are the same.
    AlikeStored(Sel),
    /// Counters that the cost or the latest effect took away or moved.
    CountersRemoved,
    /// How many counters were removed as costs of these abilities on the stack.
    RemovedFor(Sel),
    /// How much life was paid for these spells and abilities.
    LifePaidFor(Sel),
    /// How many permanents were sacrificed to pay for them.
    SacrificedFor(Sel),
    /// How often a mode was chosen for these spells.
    ModesChosen(Sel),
    /// What their life totals were as the spell or ability began to resolve.
    LifeBefore(Sel),
    /// Which number these players chose in a vote.
    VotedNumber(Sel),
    /// The greatest amount that one of these events was about this turn.
    MostOf(Box<Trigger>),
    /// How much of so much damage from this would be more than what is lethal.
    WouldBeExcess {
        amount: Box<Value>,
        on: Sel,
    },
    /// Speed and so on. The sum if there are several players.
    Tally {
        #[serde(default = "sel_you")]
        who: Sel,
        of: Tally,
    },
    /// Energy, experience, poison... of players.
    PlayerCounters {
        #[serde(default = "sel_you")]
        of: Sel,
        /// Of any kind if it is left out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
    },
    Plus(Vec<Value>),
    Times(Vec<Value>),
    If {
        #[serde(rename = "is")]
        condition: Box<Condition>,
        then: Box<Value>,
        #[serde(rename = "else")]
        otherwise: Box<Value>,
    },
    #[serde(untagged)]
    N(i32),
}

/// What [`Value::SpentOf`] counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpentKind {
    /// No mana at all: "you can't spend mana to cast this spell".
    #[serde(rename = "nothing")]
    Nothing,
    W,
    U,
    B,
    R,
    G,
    C,
    /// Mana from snow permanents.
    #[serde(rename = "snow")]
    Snow,
    #[serde(rename = "treasure")]
    Treasure,
    #[serde(rename = "creature")]
    Creature,
    #[serde(rename = "artifact")]
    Artifact,
    #[serde(rename = "desert")]
    Desert,
    #[serde(rename = "cave")]
    Cave,
    /// Mana from snow permanents, of any color that the spell has.
    #[serde(rename = "snow_of_its_colors")]
    SnowOfItsColors,
    /// Mana from basic lands. Only remembered for [`Ability::OnlyManaFrom`].
    #[serde(rename = "basic_land")]
    BasicLand,
}

/// What [`Value::Kinds`], [`Value::Greatest`] and [`Filter::Shares`] look at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    CardType,
    Supertype,
    /// Of any kind.
    Subtype,
    CreatureType,
    PlaneswalkerType,
    Color,
    Name,
    BasicLandType,
    /// A card type that a permanent can have, so neither instant nor kindred.
    PermanentType,
    Power,
    Toughness,
    ManaValue,
    /// The symbols of the whole cost. What has none is not counted.
    ManaCost,
    Controller,
    Owner,
    /// Of players.
    Life,
    /// Kinds of counters.
    Counter,
    /// How much damage it dealt this turn.
    DamageDealt,
}

/// From when on [`Condition::LastTurn`] looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Since {
    /// That turn and all after it.
    ItsStart,
    /// Only what came after that turn.
    ItsEnd,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum Condition {
    AtLeast(Value, Value),
    /// This is a prime number.
    Prime(Value),
    /// Short for `{"paid": "kicker"}`.
    Kicked,
    /// This optional cost was paid.
    Paid(String),
    /// The effect just before changed something: "if you do". It works after
    /// `tap`, `untap`, `attach`, `transform` and what moves objects.
    Done,
    /// It was cast this way: "flashback", "escape"...
    CastAs(String),
    /// It was cast at all, or from this zone.
    WasCast,
    /// It was cast at a time when its controller couldn't have cast a sorcery.
    CastOffTime,
    CastFrom(Zone),
    YourTurn,
    /// It is an extra turn.
    ExtraTurn,
    /// You took the first turn of the game, or will take it.
    StartingPlayer,
    /// These players together had one upkeep so far, or it is now.
    FirstUpkeep(Sel),
    /// No card was left outside the game when it started, except for basic lands
    /// and what a conspiracy brought.
    PoolUsed,
    /// It is the turn of one of these players.
    TurnOf(Sel),
    /// The current step is one of these.
    During(Vec<Step>),
    /// Every selected object matches, and there is at least one.
    Matches(Sel, Filter),
    /// Each of the first ones is one of the others: "that player is the chosen
    /// player". There is at least one.
    AreAmong(Sel, Sel),
    /// One of these has a colour of the mana that the trigger is about.
    SharesProducedColor(Sel),
    /// It is true for at least one of these players, who is `that_player` in it.
    AnyPlayer(Sel, Box<Condition>),
    /// This word was chosen, or the colour with this letter, such as "W".
    Chose(String),
    /// It came under its controller's control since the beginning of their
    /// last upkeep (rule 702.30a).
    CameSinceUpkeep(Sel),
    /// One of these players has the title: "if you're the monarch".
    HasTitle {
        #[serde(default = "sel_you")]
        who: Sel,
        title: Title,
        /// Whether they had it as the turn began.
        #[serde(default, skip_serializing_if = "is_false")]
        as_turn_began: bool,
    },
    /// It is day, or it is night.
    Time(DayTime),
    /// It is true when "this turn" means the turn before this one, or the last
    /// turn of one of these players: "if you lost life last turn".
    LastTurn {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        of: Option<Sel>,
        is: Box<Condition>,
        /// Also if it is true for a turn after that one: "since your last
        /// upkeep", or "since your last turn" if it is only about those.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        since: Option<Since>,
    },
    /// It is true when "this turn" means only this combat, or only this step:
    /// "if it attacked or blocked this combat".
    ThisCombat(Box<Condition>),
    ThisStep(Box<Condition>),
    /// It is true when "this turn" means the combat phase before this one, in a
    /// turn of one of these players: "that it didn't attack during your last
    /// combat".
    LastCombat {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        of: Option<Sel>,
        is: Box<Condition>,
    },
    /// The card's `as_cast` with this number was true when it was cast.
    AsCast(usize),
    /// You completed the dungeon with this name.
    /// A creature with this name has dealt combat damage to them this game.
    StruckBy {
        who: Sel,
        by: String,
    },
    CompletedDungeon(String),
    /// If these spells resolved now, they would destroy something that matches,
    /// without any choice or chance.
    WouldDestroy {
        spell: Sel,
        what: Filter,
    },
    Not(Box<Condition>),
    All(Vec<Condition>),
    AnyOf(Vec<Condition>),
}

/// For `Condition::Prime`.
pub fn is_prime(n: i32) -> bool {
    n > 1 && (2..).take_while(|d| d * d <= n).all(|d| n % d != 0)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum Cost {
    Mana(ManaCost),
    /// The same, but for each generic mana in it an untapped artifact or
    /// creature can be tapped instead (rule 701.67).
    Waterbend(ManaCost),
    Tap,
    Untap,
    SacrificeThis,
    DiscardThis,
    ExileThis,
    ReturnThis,
    Sacrifice {
        what: Filter,
        #[serde(default = "value_one")]
        count: Value,
        /// Any number of creatures with this total power instead of `count`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        power: Option<Value>,
    },
    /// Other cards from the hand.
    Discard {
        #[serde(default = "any_filter")]
        what: Filter,
        #[serde(default = "value_one")]
        count: Value,
        #[serde(default)]
        random: bool,
    },
    DiscardHand,
    /// Show the whole hand.
    RevealHand,
    /// Show this card.
    RevealThis,
    /// The player chooses an opponent, who is `promised` then: "gift a card"
    /// (rule 702.174).
    PromiseOpponent,
    /// Show other cards from the hand.
    Reveal {
        what: Filter,
        #[serde(default = "value_one")]
        count: Value,
    },
    /// Other cards from the graveyard or another zone of yours.
    Exile {
        #[serde(default = "any_filter")]
        what: Filter,
        #[serde(default = "graveyard")]
        from: Zone,
        #[serde(default = "value_one")]
        count: Value,
        /// Any number of cards with this total mana value instead of `count`
        /// (rule 701.59a).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mana_value: Option<Value>,
        /// Any number of cards for which this is true together instead of
        /// `count`. `last` are these cards: "with four or more card types
        /// among them". More cards never make it false.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        until: Option<Box<Condition>>,
        /// Those that are nearest to the top of the graveyard.
        #[serde(default, skip_serializing_if = "is_false")]
        top: bool,
        /// From there as well: "from among permanents you control and/or cards
        /// in your graveyard".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        or_from: Option<Zone>,
    },
    /// Put cards into another zone, on top of the library unless it says otherwise.
    Put {
        #[serde(default = "any_filter")]
        what: Filter,
        #[serde(default = "value_one")]
        count: Value,
        from: Zone,
        to: Zone,
        #[serde(default, skip_serializing_if = "is_false")]
        bottom: bool,
        /// Also cards that other players own.
        #[serde(default, skip_serializing_if = "is_false")]
        anyones: bool,
    },
    /// Put this card on the bottom of its owner's library.
    ThisToBottom,
    /// Show cards from the hand or choose permanents of yours (rule 701.4).
    Behold {
        what: Filter,
        #[serde(default = "value_one")]
        count: Value,
        /// "And exile it".
        #[serde(default, skip_serializing_if = "is_false")]
        exile: bool,
        /// Where the cards are instead of the hand.
        #[serde(default = "hand_zone", skip_serializing_if = "is_hand_zone")]
        from: Zone,
    },
    /// Return permanents to their owners' hands.
    Return {
        what: Filter,
        #[serde(default = "value_one")]
        count: Value,
    },
    /// Tap untapped permanents. Summoning sickness does not matter.
    TapOthers {
        what: Filter,
        #[serde(default = "value_one")]
        count: Value,
        /// Any number of creatures with this total power instead of `count`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        power: Option<Value>,
    },
    /// Untap tapped permanents, also those of other players.
    UntapOthers {
        what: Filter,
        #[serde(default = "value_one")]
        count: Value,
    },
    /// These stay on the battlefield, attached to nothing.
    Unattach {
        what: Filter,
        #[serde(default = "value_one")]
        count: Value,
    },
    /// Put cards from the top of the library into the graveyard or exile.
    Mill(Value),
    ExileTop(Value),
    PayLife(Value),
    /// From this permanent, or from any that match `from`.
    RemoveCounters {
        /// Counters of any kind if left out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
        #[serde(default = "value_one")]
        count: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<Filter>,
    },
    /// On this permanent, or on one that matches `on`.
    AddCounters {
        kind: String,
        #[serde(default = "value_one")]
        count: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<Filter>,
        /// Also on permanents that others control.
        #[serde(default, skip_serializing_if = "is_false")]
        anyones: bool,
    },
    /// This doesn't untap during your next untap step (rule 701.43).
    ExertThis,
    /// Not a cost itself: these effects happen right after the others are paid,
    /// before anyone can respond, as for sticker kicker (rule 702.33h).
    Do(Vec<Effect>),
    /// Not a cost itself: paying the others has a name, such as "forages",
    /// that can trigger abilities. See [`Trigger::Does`].
    Named(String),
    /// Not a cost itself: X is at least 1.
    NonzeroX,
    /// Not a cost itself: X can't be greater than this.
    XAtMost(Value),
    /// Not a cost itself: X is what `value` is for one of `among`, which is
    /// `whom` in it: "X is the number of cards in an opponent's hand".
    XIsOneOf {
        among: Sel,
        value: Value,
    },
    /// Not a cost itself: X is only paid with mana of these colours.
    XOf(Vec<Color>),
    /// Not a cost itself: only mana of the chosen colour pays for it.
    OnlyChosenColor,
    /// This mana X times: "you may pay {2}{R} any number of times".
    ManaXTimes(ManaCost),
    /// This much generic mana: "pay {X}, where X is its power". Only for what is
    /// paid as something resolves.
    Generic(Value),
    /// Not a cost itself: what is picked for the cost before this one takes so
    /// much generic mana away, for example `{"mana_value_of": "paid"}` for
    /// emerge.
    LessForIt(Value),
    /// Not a cost itself: the mana cost of what is sacrificed for the cost before
    /// this one is taken off the total cost (rule 702.48, offering).
    LessItsCost,
    /// Not a cost itself: the mana cost of what is picked for the cost before this
    /// one is paid, too: "exile a creature card from your graveyard and pay its
    /// mana cost".
    PlusItsCost,
    /// Not a cost itself: what is picked for the cost before this one has
    /// different names: "sacrifice three artifact tokens with different names".
    DifferentNames,
    /// Not a cost itself: what is picked for the cost before this one has the same
    /// owner: "put two cards from a single graveyard on the bottom".
    SameOwner,
    /// Not a cost itself: each two of what is picked for the cost before this one
    /// share this: "tap two creatures you control that share a creature type".
    Sharing(Quality),
    /// Counters of the player, such as energy.
    PayCounters {
        kind: String,
        #[serde(default = "value_one")]
        count: Value,
    },
    /// Loyalty ability cost, such as 1 or -3.
    Loyalty(i32),
    /// Loyalty ability cost -X.
    LoyaltyMinusX,
    /// The player chooses one of these.
    OneOf(Vec<Costs>),
    /// "The flashback cost is equal to its mana cost", for keywords that are
    /// given to cards, or the mana cost of another object.
    ItsMana {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        of: Option<Sel>,
        #[serde(default, skip_serializing_if = "no_mana")]
        less: ManaCost,
        /// Only generic mana, as much as its mana value.
        #[serde(default, skip_serializing_if = "is_false")]
        as_generic: bool,
        /// Waterbend that much.
        #[serde(default, skip_serializing_if = "is_false")]
        waterbend: bool,
    },
    /// What that card costs to suspend or foretell: whatever can be done with
    /// it in the hand.
    ToDo {
        action: SpecialAction,
        with: Sel,
    },
}
fn no_mana(m: &ManaCost) -> bool {
    *m == ManaCost::default()
}
fn graveyard() -> Zone {
    Zone::Graveyard
}
fn hand_zone() -> Zone {
    Zone::Hand
}
fn is_hand_zone(z: &Zone) -> bool {
    *z == Zone::Hand
}
fn exile_zone() -> Zone {
    Zone::Exile
}

/// How a permanent enters: tapped, prepared, or with counters on it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntersWith {
    #[serde(default)]
    pub tapped: bool,
    /// Not tapped, whatever else says that it enters tapped.
    #[serde(default, skip_serializing_if = "is_false")]
    pub untapped: bool,
    #[serde(default)]
    pub counters: Vec<(String, Value)>,
    /// A counter of each kind that is on one of these.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds_on: Option<Sel>,
    /// The same number and kinds of counters as on these.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counters_of: Option<Sel>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub prepared: bool,
    /// Under the control of one of these players: "an opponent of your choice".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub under: Option<Sel>,
    /// What it has for as long as it stays: "as a Mutant in addition to its
    /// other types".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gives: Vec<Modification>,
    #[serde(default, rename = "if")]
    pub condition: Option<Condition>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum Ability {
    Activated(Box<Activated>),
    Triggered(Box<Triggered>),
    Static(Static),
    /// This permanent enters tapped, or with counters on it.
    EntersWith(EntersWith),
    /// These effects happen before it enters: "as this enters, choose a colour".
    /// See [`Effect::Enter`].
    AsEnters(Vec<Effect>),
    /// These effects happen as this is declared as an attacker, before anything
    /// triggers (rule 508.1g): "you may exert this as it attacks".
    AsAttacks(Vec<Effect>),
    /// You may have this enter as a copy of a matching permanent (rule 707.5).
    EntersAsCopy(Box<CopyWhat>),
    /// These effects happen as it is turned face up, before anything triggers
    /// (rule 708.11).
    /// While you search your library, you may cast this from there.
    CastWhileSearching {},
    AsTurnedFaceUp(Vec<Effect>),
    /// The same as it transforms into this face.
    AsTransforms(Vec<Effect>),
    /// The same as it becomes attached to something: "As this Equipment becomes
    /// attached to a creature, choose a color."
    AsAttached(Vec<Effect>),
    /// These effects happen after everything else that this spell does, and
    /// may put it somewhere else than into the graveyard: rebound.
    AsResolves(Vec<Effect>),
    /// This happens as you draw a card, which is `that`. It works on the
    /// battlefield, and with `{"in": {"zone": "hand", ...}}` for the card itself.
    AsDrawn {
        #[serde(default = "any_filter")]
        what: Filter,
        /// Only for the first card you draw each turn.
        #[serde(default, skip_serializing_if = "is_false")]
        first: bool,
        #[serde(rename = "do")]
        effects: Vec<Effect>,
    },
    /// While this card is in your opening hand, you may do this before the
    /// first turn (rule 103.6). If it shows the card, `do` says so.
    OpeningHand {
        #[serde(default, rename = "if", skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
        /// Instead any time you could mulligan (rule 103.5b).
        #[serde(default, skip_serializing_if = "is_false")]
        any_mulligan: bool,
        #[serde(rename = "do")]
        effects: Vec<Effect>,
    },
    /// Matching permanents that would die are exiled instead.
    ExileInsteadOfDying(Filter),
    /// The same, and this happens as well. `that` is what was exiled.
    InsteadOfDying {
        what: Filter,
        #[serde(rename = "do")]
        effects: Vec<Effect>,
    },
    /// Matching cards and tokens go to exile, or are shuffled into the library,
    /// whenever they would be put into a graveyard from anywhere. "this" also
    /// works while the card is not on the battlefield.
    InsteadOfGraveyard {
        what: Filter,
        #[serde(default = "exile_zone")]
        to: Zone,
        /// Only if its owner discards it (rule 702.35a).
        #[serde(default, skip_serializing_if = "is_false")]
        discarded: bool,
        /// Only if a spell or ability of theirs causes that.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Who>,
        /// The counters that it gets there, by kind.
        #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        counters: std::collections::BTreeMap<String, u32>,
        /// Only from the battlefield: "if this would die".
        #[serde(default, skip_serializing_if = "is_false")]
        dying: bool,
        /// Not shuffled into the library, but put there.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<LibraryEnd>,
        /// "You may": only for "this", as long as it is on the battlefield.
        #[serde(default, skip_serializing_if = "is_false")]
        may: bool,
        /// What else happens then. `that` is the card where it is now.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        then: Vec<Effect>,
    },
    /// This happens to matching permanents, which are `that`, instead of being
    /// destroyed. With `healed`, all damage is removed from them.
    InsteadOfDestroying {
        what: Filter,
        #[serde(default, skip_serializing_if = "is_false")]
        healed: bool,
        #[serde(rename = "do")]
        effects: Vec<Effect>,
    },
    /// This happens instead of untapping them during the untap step.
    InsteadOfUntapping {
        what: Filter,
        #[serde(rename = "do")]
        effects: Vec<Effect>,
    },
    /// Matching permanents also untap during each other player's untap step.
    UntapsEachTurn(Filter),
    /// Damage is prevented, or something else happens instead (rules 614, 615).
    ChangeDamage(Box<DamageChange>),
    /// Spells or abilities cost more or less.
    ChangeCost(Box<CostChange>),
    /// You may play matching cards from this zone of yours. For the library,
    /// that is the top card.
    PlayFrom {
        zone: Zone,
        what: Filter,
    },
    /// You may look at the top card of your library at any time, or everyone may.
    SeeTopCard {
        #[serde(default)]
        everyone: bool,
    },
    /// You may cast matching spells whenever you could cast an instant.
    CastAsInstant(Filter),
    /// You may spend mana as though it were mana of any colour or any type.
    AnyMana {
        /// Only on this.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<SpendOn>,
        #[serde(default, skip_serializing_if = "is_no")]
        any: AnyMana,
        /// For every player, and not only for you.
        #[serde(default, skip_serializing_if = "is_false")]
        everyone: bool,
        /// Only mana of this type, and only as though it were of these: "you
        /// may spend white mana as though it were red mana".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        only: Option<(ManaType, Vec<ManaType>)>,
        /// "You may spend other mana only as though it were colorless mana."
        #[serde(default, skip_serializing_if = "is_false")]
        others_as_colorless: bool,
    },
    /// Only mana from such sources can be spent on this spell, or only if it is
    /// cast in this way.
    OnlyManaFrom {
        from: SpentKind,
        #[serde(default, rename = "as", skip_serializing_if = "Option::is_none")]
        way: Option<String>,
    },
    /// Creatures can't attack you unless their controller pays for each of
    /// them (rule 508.1d).
    AttackCost(AttackToll),
    /// Permanents that are tapped for mana give something else (rule 106.12b).
    ChangeMana(ManaChange),
    /// You create more tokens, or other ones (rule 614).
    ChangeTokens(TokenChange),
    /// A keyword action that permanents do happens differently: "If a creature
    /// you control would explore, instead it explores, then it explores again."
    ChangeAction(ActionChange),
    /// The same for counters that players get.
    ChangePlayerCounters {
        who: Who,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
        #[serde(flatten)]
        change: AmountChange,
    },
    /// Triggered abilities of matching permanents trigger an additional time.
    TriggersAgain {
        #[serde(default = "any_filter")]
        of: Filter,
        /// Only if this makes them trigger.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Trigger>,
        /// Those of these spells as well: "when you cast this spell".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spells: Option<Filter>,
        /// Those of emblems that you own as well.
        #[serde(default, skip_serializing_if = "is_false")]
        emblems: bool,
        /// Room abilities of dungeons that you own as well.
        #[serde(default, skip_serializing_if = "is_false")]
        rooms: bool,
        #[serde(default, rename = "if", skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
    },
    /// This doesn't make abilities trigger, or only not those of matching
    /// permanents.
    StopsTriggers {
        by: Trigger,
        #[serde(default = "any_filter", skip_serializing_if = "is_any")]
        of: Filter,
        /// Only ward abilities.
        #[serde(default, skip_serializing_if = "is_false")]
        ward: bool,
    },
    /// After a player puts a matching permanent onto the battlefield, this
    /// happens before anything else. The condition is checked before that.
    /// `that` is the permanent, `that_player` the player who put it there.
    AfterEntering {
        what: Filter,
        #[serde(default = "anyone", skip_serializing_if = "is_anyone")]
        by: Who,
        #[serde(default, rename = "if", skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
        #[serde(rename = "do")]
        effects: Vec<Effect>,
    },
    /// Whenever you cast a matching spell with mana that this permanent
    /// produced. `that` is the spell.
    WhenManaSpent {
        #[serde(default = "any_filter")]
        on: Filter,
        #[serde(rename = "do")]
        body: Body,
    },
    /// Its counters stay on it as it moves to any zone other than a hand or a
    /// library.
    KeepsCounters {},
    /// You flip or roll one more and ignore the worst.
    RollExtra(Luck),
    /// "After you roll a die, you may ... If you do, ..." (rule 706.2).
    ChangeRolls(ChangeRolls),
    /// More counters are put on matching permanents. `kind` limits it to one kind.
    ChangeCounters {
        on: Filter,
        #[serde(default)]
        kind: Option<String>,
        #[serde(flatten)]
        change: AmountChange,
    },
    /// What these players can and can't do.
    RulesFor {
        #[serde(default = "sel_you")]
        who: Sel,
        rules: Vec<PlayerRule>,
        /// `that_player` in it is the player in question.
        #[serde(default, rename = "if", skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
    },
    /// This ability works while the card is in this zone, and not on the
    /// battlefield: "as long as this is in your graveyard".
    In {
        zone: Zone,
        ability: Arc<Ability>,
    },
    /// Players gain more life, or none at all with `times` 0.
    ChangeLifeGain {
        #[serde(default = "yes_you")]
        who: Who,
        #[serde(flatten)]
        change: AmountChange,
        /// Only life that a spell or an ability of that player would give them.
        #[serde(default, skip_serializing_if = "is_false")]
        by_own: bool,
        /// This happens instead. `that_much` is the life, and `that_player`
        /// who would gain it.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        instead: Vec<Effect>,
    },
    /// They lose more life, also because of damage.
    ChangeLifeLoss {
        #[serde(default = "yes_you")]
        who: Who,
        #[serde(flatten)]
        change: AmountChange,
    },
}

/// Something that is different for a player.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum PlayerRule {
    Hexproof,
    Shroud,
    /// From sources that match.
    Protection(Filter),
    HexproofFrom(Filter),
    /// Can target these permanents as though they didn't have hexproof.
    IgnoresHexproof(Filter),
    /// As though they didn't have shroud.
    IgnoresShroud(Filter),
    /// As though opponents didn't have hexproof.
    IgnoresHexproofOfOpponents,
    NoMaxHandSize,
    MaxHandSize(Value),
    /// This much larger, or smaller if negative.
    ChangeHandSize(Value),
    /// More lands on each of their turns.
    ExtraLands(u32),
    AnyNumberOfLands,
    CantPlayLands,
    /// Lands like this.
    CantPlay(Filter),
    /// Spells and abilities of opponents can't make them do this. It also can't be
    /// chosen when such a spell or ability offers it.
    CantBeMadeTo(Vec<Forced>),
    /// Their own triggered abilities can't cause them to sacrifice or exile
    /// these permanents of theirs.
    SparedByTriggers(Filter),
    /// If an effect causes them to discard a card, they may put it on top of
    /// their library and not into their graveyard.
    DiscardsOnLibrary,
    /// The same only for spells and abilities of such a player.
    DiscardsOnLibraryFor(Who),
    /// "You may play lands and cast spells from other players' graveyards as
    /// though those cards were in your graveyard."
    OthersGraveyards,
    /// Matching spells, or more than `limit` of them each turn. `from` limits
    /// it to spells from these zones.
    CantCast {
        #[serde(default = "any_filter")]
        what: Filter,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        from: Vec<Zone>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<u32>,
        /// For an effect: what they have cast before it doesn't count, as in
        /// "you can cast only one more spell this turn".
        #[serde(default, skip_serializing_if = "is_false")]
        from_now: bool,
    },
    /// Matching spells only when they could cast a sorcery.
    CastAsSorcery(Filter),
    /// Abilities of matching permanents, and of matching cards elsewhere with
    /// `cards`. Mana abilities only with `mana`.
    CantActivate {
        #[serde(default = "any_filter")]
        what: Filter,
        #[serde(default, skip_serializing_if = "is_false")]
        mana: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        cards: bool,
        /// Only abilities with this name, such as "loyalty".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        called: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        except_called: Option<String>,
    },
    /// Abilities of matching permanents that are called this, whenever they
    /// could cast an instant: "equip", "loyalty".
    ActivatesAsInstant {
        called: String,
        #[serde(default = "any_filter", skip_serializing_if = "is_any")]
        of: Filter,
    },
    /// Matching spells of theirs can't be countered.
    SpellsCantBeCountered(Filter),
    /// The first time they flip coins each turn, all of those come up heads and
    /// win.
    WinsFirstFlips,
    /// The same for abilities of theirs as well, or only by something of a kind:
    /// "can't be countered by blue or black spells".
    CantBeCountered {
        what: TargetKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Untargetable>,
    },
    /// "If they would begin an extra turn, they skip that turn instead."
    SkipsExtraTurns,
    /// When they tap something for mana, it is another kind, or another amount.
    ChangeMana(ManaChange),
    /// Matching permanents that would enter under their control without being
    /// cast are exiled instead. For the filter they are what they would be.
    ExiledUnlessCast(Filter),
    /// Matching cards that would enter from one of these zones, or that were
    /// cast from there, are shuffled into their owners' libraries instead.
    ShuffledInsteadOfEntering {
        what: Filter,
        from: Vec<Zone>,
    },
    /// Matching cards of theirs can't enter the battlefield from these zones.
    CantEnter {
        #[serde(default = "any_filter", skip_serializing_if = "is_any")]
        what: Filter,
        /// Without it, they can't enter from anywhere.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<Vec<Zone>>,
    },
    /// They mill so many times as many cards, and then so many more.
    ChangeMill {
        #[serde(default = "one")]
        times: u32,
        #[serde(default, skip_serializing_if = "is_zero")]
        plus: u32,
    },
    /// They draw that many cards instead of scrying.
    DrawsInsteadOfScrying,
    /// The same for the number of cards they scry.
    /// Their devotion to each colour and each combination of colours is this much
    /// greater.
    MoreDevotion(u32),
    ChangeScry {
        #[serde(default = "one")]
        times: u32,
        #[serde(default, skip_serializing_if = "is_zero")]
        plus: u32,
        /// Whenever they surveil instead.
        #[serde(default, skip_serializing_if = "is_false")]
        surveil: bool,
    },
    /// This happens instead of a loss of life that would leave them with 0 or
    /// less: "if your life total would be reduced to 0 or less, ...".
    InsteadOfNoLife(Vec<Effect>),
    /// "If you would proliferate, proliferate twice instead."
    ProliferatesTwice,
    /// Matching creatures can't attack them.
    CantBeAttacked {
        #[serde(default = "any_filter")]
        by: Filter,
        #[serde(default, skip_serializing_if = "is_false")]
        planeswalkers: bool,
        /// "You or permanents you control."
        #[serde(default, skip_serializing_if = "is_false")]
        battles: bool,
    },
    /// Whoever attacks them has to pay for it.
    AttackCost(Box<AttackToll>),
    /// They have to pay for each creature that they block with.
    BlockCost(Toll),
    /// Not more creatures than this can attack them each combat.
    MaxAttackers(u32),
    /// They can't attack with more creatures than this each combat.
    AttacksWithAtMost(u32),
    /// At least one of their creatures has to attack one of these, or just
    /// anything, in each combat if able.
    MustAttackWithOne(Attacking),
    /// They can't block with more creatures than this each combat.
    BlocksWithAtMost(u32),
    /// They can't block if so many creatures of all players block already.
    BlocksInAll(u32),
    CantGainLife,
    /// Their life total can't get lower. Then they can't pay life either.
    CantLoseLife,
    /// "If you would pay life while your library has at least that many cards
    /// in it, exile that many cards from the top of your library instead."
    PaysLifeFromLibrary,
    /// "You can't become the monarch."
    CantGainTitle(Title),
    /// Damage leaves them with 1 life or more.
    SurviveDamage,
    /// Damage doesn't cause them to lose life. It is dealt all the same.
    DamageCostsNoLife,
    /// Damage is dealt to them as though its source had infect.
    DamageAsInfect,
    /// Damage is dealt to their creatures as though its source had wither.
    DamageAsWither,
    /// They gain the life that they would lose from rad counters.
    GainsLifeFromRadiation,
    /// How often they can venture into the dungeon each turn.
    VentureLimit(u32),
    /// They assign the combat damage of creatures attacking them, among the
    /// creatures blocking each of them, instead of the attacking player.
    AssignsAttackersDamage,
    /// The same for more life: who has so much is left with that.
    DamageLeaves(i32),
    /// They don't lose for having 0 or less life.
    NoLossFromLife,
    CantLose,
    /// "If you would lose the game, instead ...", but not for giving up.
    InsteadOfLosing(Arc<InsteadOfLosing>),
    CantWin,
    CantGetCounters,
    /// No more counters of this kind.
    CantGetMore(String),
    /// No more cards than this each turn.
    DrawLimit(u32),
    /// "If you would draw a card, ... instead" (rule 614.11).
    InsteadOfDraw(Arc<InsteadOfDraw>),
    CantSearch,
    /// What they control can't make them search their own library.
    CantMakeThemselvesSearch,
    /// They vote once more each time, or only if they want to.
    ExtraVote {
        #[serde(default, skip_serializing_if = "is_false")]
        optional: bool,
    },
    /// You choose how they vote.
    VotesChosenByYou,
    /// You choose which of their creatures attack. They still say whom, and
    /// nothing attacks that they would have to pay for.
    AttacksChosenByYou,
    /// You choose which of their creatures block, and how.
    BlocksChosenByYou,
    /// The same by the attacking player.
    BlocksChosenByAttacker,
    /// "If an opponent would face a villainous choice, they face that choice an
    /// additional time."
    FacesChoicesAgain,
    /// Spells that their spells and abilities would counter are exiled instead,
    /// and they may play these cards without paying their mana costs.
    PlaysInsteadOfCountering,
    /// Whoever this rule is from makes the decisions while this player
    /// searches their library (rule 724.2).
    ControlledWhileSearching,
    /// They exile the cards that they find in their library, and whoever this
    /// rule is from may play these with mana of any colour.
    ExilesWhatTheyFind,
    /// Permanents that phased out under their control stay phased out.
    CantPhaseIn,
    /// Copies spells once more each time, and may choose new targets for that
    /// copy.
    CopiesSpellsOnceMore,
    /// They draw cards from the bottom of their library.
    DrawsFromBottom,
    /// They can't pay life or sacrifice these to cast spells or to activate
    /// abilities.
    CantPayWith {
        #[serde(default, skip_serializing_if = "is_false")]
        life: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sacrifices: Option<Filter>,
        /// For mana abilities they can.
        #[serde(default, skip_serializing_if = "is_false")]
        but_mana: bool,
    },
    /// When they search a library, they only see this many cards from its top.
    SearchesTop(u32),
    /// This step does not happen. `begin_combat` stands for the whole phase.
    SkipStep(Step),
    /// Special actions with this name cost them so much less generic mana:
    /// `"foretell"`, `"plot"` or `"unlock"`. With `any_turn` they can foretell
    /// cards in the turns of others, too.
    SpecialAction {
        name: String,
        less: i32,
        #[serde(default, skip_serializing_if = "is_false")]
        any_turn: bool,
    },
    /// "If you would begin that step, you may skip it instead. If you do, ..."
    MaySkipStep {
        step: Step,
        #[serde(rename = "do")]
        effects: Vec<Effect>,
    },
    /// The same for their turns.
    MaySkipTurn {
        #[serde(rename = "do")]
        effects: Vec<Effect>,
    },
    /// This happens in their untap step before they untap anything. They are
    /// `that_player` in it.
    BeforeUntapping(Vec<Effect>),
    /// Of the permanents like this that they control, no more than so many
    /// untap in their untap step.
    UntapsAtMost {
        #[serde(default = "any_filter")]
        what: Filter,
        count: Value,
    },
    /// "For each {B} in a cost, you may pay 2 life rather than pay that mana."
    /// With `spells` it is only about one such symbol in the cost of each of
    /// these: "as an additional cost to cast green permanent spells, you may
    /// pay 2 life. Those spells cost {G} less to cast if you paid life this
    /// way".
    PaysLifeFor {
        color: Color,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spells: Option<Filter>,
    },
    /// Unspent mana of these types stays as steps and phases end.
    KeepsMana(Vec<ManaType>),
    /// Unspent mana that they would lose becomes mana of this type instead.
    ManaBecomes(ManaType),
    /// They lose as much life as the unspent mana they lose.
    ManaBurns,
    /// Matching creatures of theirs assign their combat damage as though nothing
    /// blocked them, whether they like it or not.
    HitsAsUnblocked(Filter),
    /// The legend rule leaves matching permanents of theirs alone.
    NoLegendRule(Filter),
    /// What would be put into their graveyard is exiled instead, if it matches.
    ExiledInsteadOfGraveyard(Filter),
    /// They can't target these permanents, or cards in graveyards or exile.
    CantTarget(Filter),
    /// They can't be the target of these.
    CantBeTargetOf(Untargetable),
    /// As they cast spells and activate abilities, they have to choose at least
    /// one matching permanent as a target if they can.
    MustTarget(Filter),
    /// Damage from matching sources can't be prevented, whoever it is dealt to.
    CantPreventDamage(Filter),
    CantPreventCombatDamage(Filter),
    /// They may look at matching face-down cards. If those are in exile, they
    /// may do so later as well (rule 406.3).
    MayLookAt(Filter),
    /// They play with their hand revealed.
    HandRevealed,
    /// They play with matching cards in their hand revealed.
    Reveals(Filter),
    /// As they cast matching spells, they may pay this as well. In what those
    /// permanents enter with because of the same source, `times_paid` with this
    /// name only counts what was paid for that source.
    MayAddCost {
        what: Filter,
        cost: OptionalCost,
    },
    /// They may use mana abilities with {T} of matching permanents that others
    /// control, and the mana can only be spent on this.
    TapsOthers {
        what: Filter,
        only: SpendOn,
    },
    /// Instead of declaring blockers they put creatures into piles, one pile for
    /// each attacker, and chance says which pile blocks which attacker.
    BlocksInPiles,
    /// "Any time you could cast an instant, you may pay this. If you do, ...":
    /// a special action. In the effects, "you" is whoever does it.
    MayDo {
        cost: Costs,
        #[serde(rename = "do")]
        effects: Vec<Effect>,
    },
    /// The top card of their library has this keyword, and they may plot nonland
    /// cards from there.
    PlotsFromLibrary(Keyword),
    /// They may look at the top card of their library at any time, or everyone may.
    SeesTopCard {
        #[serde(default, skip_serializing_if = "is_false")]
        everyone: bool,
        /// "You may look at the top card of their library at any time": not
        /// they, but whoever this comes from.
        #[serde(default, skip_serializing_if = "is_false")]
        by_you: bool,
    },
    /// They may play cards from an unusual place, or pay something else than
    /// the mana cost.
    MayPlay(Arc<MayPlay>),
    /// What they cast or activate costs more or less.
    ChangeCost(Box<CostChange>),
    /// Matching spells get this as they cast them, or only the `next` one:
    /// "the next spell you cast this turn has cascade".
    SpellsGain {
        #[serde(default = "any_filter")]
        what: Filter,
        gives: Vec<Modification>,
        #[serde(default, skip_serializing_if = "is_false")]
        next: bool,
    },
}

/// What players can vote for (rule 701.38).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum VoteFor {
    Words(Vec<String>),
    Objects(Sel),
    /// Any player, or anyone but themselves.
    Players,
    OtherPlayers,
    /// A number from the first to the second.
    Numbers(Box<Value>, Box<Value>),
}

/// More or less of something, such as counters or life.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AmountChange {
    /// 0 means that it can't happen: a cost can't be paid with that, either.
    #[serde(skip_serializing_if = "is_once")]
    pub times: u32,
    /// So many more, or less if negative.
    #[serde(skip_serializing_if = "is_none_more")]
    pub plus: i32,
    /// Half as many, rounded down.
    #[serde(skip_serializing_if = "is_false")]
    pub half: bool,
    /// So many after all other changes, however many it would be.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub becomes: Option<u32>,
    /// A player who gets any gets no more of them this turn.
    #[serde(skip_serializing_if = "is_false")]
    pub no_more_this_turn: bool,
    /// Only if this player puts them there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<Who>,
    /// Only if an ability that other cards call this puts them there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by_ability: Option<String>,
    /// Only what an effect does, and not a cost such as [+1].
    #[serde(skip_serializing_if = "is_false")]
    pub not_costs: bool,
    #[serde(rename = "if", skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
}
impl Default for AmountChange {
    fn default() -> Self {
        AmountChange {
            times: 1,
            plus: 0,
            half: false,
            becomes: None,
            no_more_this_turn: false,
            by: None,
            by_ability: None,
            not_costs: false,
            condition: None,
        }
    }
}
fn is_none_more(n: &i32) -> bool {
    *n == 0
}

/// How the tokens change that somebody creates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct TokenChange {
    pub who: Who,
    /// Only these tokens.
    #[serde(skip_serializing_if = "is_any")]
    pub what: Filter,
    #[serde(skip_serializing_if = "is_once")]
    pub times: u32,
    /// So many more of them.
    #[serde(skip_serializing_if = "is_zero")]
    pub plus: u32,
    /// Tokens that are created as well.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<TokenName>,
    /// As many of those as there would be, and not just one of each.
    #[serde(skip_serializing_if = "is_false")]
    pub as_many: bool,
    /// Each of them is replaced by one of each of these.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub into: Vec<TokenName>,
    /// They are created under your control instead.
    #[serde(skip_serializing_if = "is_false")]
    pub yours: bool,
    /// The player may create as many of these instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub may_be: Option<OtherTokens>,
    /// What is different about all of these tokens.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub except: Vec<Modification>,
    #[serde(rename = "if", skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
}
/// What `create_token` calls a token.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
#[serde(deny_unknown_fields)]
pub struct TokenName(pub String);

impl Default for TokenChange {
    fn default() -> Self {
        TokenChange {
            who: Who::You,
            what: Filter::Any,
            times: 1,
            plus: 0,
            also: vec![],
            as_many: false,
            into: vec![],
            yours: false,
            may_be: None,
            except: vec![],
            condition: None,
        }
    }
}

/// What somebody may create instead of other tokens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub enum OtherTokens {
    /// Copies of one of these permanents.
    CopiesOf(Sel),
    /// Tokens of one of these kinds.
    OneOf(Vec<TokenName>),
}

/// How a keyword action changes that a permanent does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionChange {
    /// Its name, such as "explore".
    pub action: String,
    /// Only if one of these does it.
    #[serde(default = "any_filter", skip_serializing_if = "is_any")]
    pub what: Filter,
    /// What you do before that.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub first: Vec<Effect>,
    /// How often it does it again.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub more: u32,
}

/// How damage is changed before it is dealt. In its numbers, `that_much` is the
/// damage that would be dealt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct DamageChange {
    /// What would deal it.
    #[serde(skip_serializing_if = "is_any")]
    pub from: Filter,
    /// Who or what it would be dealt to.
    pub to: DamageOn,
    /// Only combat damage, or only other damage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub combat: Option<bool>,
    /// Only if it is at least this much, or at most.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at_least: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at_most: Option<Value>,
    #[serde(rename = "if", skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
    /// This much of it is prevented: `that_much` for all of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prevent: Option<Value>,
    #[serde(skip_serializing_if = "is_once")]
    pub times: u32,
    #[serde(skip_serializing_if = "is_nothing")]
    pub plus: Value,
    /// It is this much instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub becomes: Option<Value>,
    /// It is dealt to this instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub onto: Option<Sel>,
    /// Only damage that a spell or ability deals while this is one of its
    /// targets.
    #[serde(skip_serializing_if = "is_false")]
    pub aimed: bool,
    /// `prevent` is for all damage of one source at the same time together.
    #[serde(skip_serializing_if = "is_false")]
    pub per_source: bool,
    /// Only if the source is somebody else's than whoever is dealt the damage,
    /// or whose permanent is.
    #[serde(skip_serializing_if = "is_false")]
    pub across: bool,
    /// What it was dealt before is healed.
    #[serde(skip_serializing_if = "is_false")]
    pub heals: bool,
    /// "You may": the controller is asked each time.
    #[serde(skip_serializing_if = "is_false")]
    pub may: bool,
    /// What happens after the damage. `that_much` is how much was prevented, or
    /// the damage that there was before the change. `that` is what dealt it,
    /// `that_player` controls that, and `damaged` is who or what it was for.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub then: Vec<Effect>,
    /// "Prevent that damage and mill that many cards": there, `that_much` is
    /// also what could not be prevented (rule 615.12).
    #[serde(skip_serializing_if = "is_false")]
    pub anyway: bool,
}
impl Default for DamageChange {
    fn default() -> Self {
        DamageChange {
            from: Filter::Any,
            to: DamageOn::Kind(DamageTo::Anything),
            combat: None,
            at_least: None,
            at_most: None,
            condition: None,
            prevent: None,
            times: 1,
            plus: Value::N(0),
            becomes: None,
            onto: None,
            aimed: false,
            per_source: false,
            across: false,
            heals: false,
            may: false,
            then: vec![],
            anyway: false,
        }
    }
}
fn is_once(n: &u32) -> bool {
    *n == 1
}

/// Who or what damage is for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DamageOn {
    Kind(DamageTo),
    These(Recipients),
}

/// Any of these players and permanents.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Recipients {
    /// Players, or what a selection like a target stands for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub players: Option<Sel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permanents: Option<Filter>,
}

/// What changes when matching permanents are tapped for mana.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManaChange {
    /// Who taps them.
    #[serde(default = "yes_you")]
    pub who: Who,
    #[serde(default = "any_filter")]
    pub what: Filter,
    /// Only if it would be at least so much mana.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub at_least: u32,
    /// Twice or three times as much.
    #[serde(default = "one")]
    pub times: u32,
    /// Mana of one of these types instead.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub into: Vec<ManaType>,
    /// The chosen colour counts as one of `into`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub into_chosen: bool,
    /// Only one mana then, however much it was.
    #[serde(default, skip_serializing_if = "is_false")]
    pub only_one: bool,
    /// Only mana of these types changes, and the rest stays. Left out, all of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub of: Vec<ManaType>,
    /// Also mana for which nothing is tapped, such as that of a spell.
    #[serde(default, skip_serializing_if = "is_false")]
    pub any_way: bool,
}

/// "You may cast creature spells from the top of your library", "you may cast
/// spells from your hand without paying their mana costs".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MayPlay {
    /// Where the cards are. Of a library that is the top card. Without it, this
    /// is about cards that they could play anyway.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Zone>,
    /// The spells and lands that this is about.
    #[serde(default = "any_filter", skip_serializing_if = "is_any")]
    pub what: Filter,
    /// Also cards that others own.
    #[serde(default, skip_serializing_if = "is_false")]
    pub anyones: bool,
    /// Without paying the mana cost.
    #[serde(default, skip_serializing_if = "is_false")]
    pub free: bool,
    /// Paid instead of the mana cost. `"this"` in it is the spell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<Costs>,
    /// Paid in addition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plus: Option<Costs>,
    /// What [`Condition::CastAs`] calls it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
    /// Only by this way of the card: "using their sneak abilities".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub way: String,
    /// Only one card each turn.
    #[serde(default, skip_serializing_if = "is_false")]
    pub once: bool,
    /// That is one card for all such rules of the same source together.
    #[serde(default, skip_serializing_if = "is_false")]
    pub in_all: bool,
    /// Whenever they could cast an instant.
    #[serde(default, skip_serializing_if = "is_false")]
    pub flash: bool,
    #[serde(default, skip_serializing_if = "is_no")]
    pub any_mana: AnyMana,
    /// If the spell would be put into a graveyard, it is exiled instead.
    #[serde(default, skip_serializing_if = "is_false")]
    pub exile_after: bool,
    /// "When you do, ...", if it is used up with that, see `once`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub then: Vec<Effect>,
    /// What the spell and the permanent it becomes get.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gives: Vec<Modification>,
}

impl MayPlay {
    /// Stands for all rules that are used up together, see `in_all`.
    pub(crate) fn any_of_them() -> Self {
        serde_json::from_str("{}").expect("every field has a default")
    }

    /// Something else is paid instead of the mana cost (rule 118.9).
    pub(crate) fn is_other_cost(&self) -> bool {
        self.free || self.cost.is_some()
    }

    /// "You may cast spells as though they had flash": nobody would say no.
    pub(crate) fn only_better(&self) -> bool {
        !self.free
            && self.cost.is_none()
            && self.plus.is_none()
            && self.by.is_empty()
            && self.way.is_empty()
            && !self.once
            && !self.exile_after
            && self.gives.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LibraryEnd {
    Top,
    Bottom,
}

/// Who can pay what so that something does not happen later.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unless {
    pub who: Sel,
    pub cost: Costs,
}

/// What happens instead when a player would lose the game. In the effects, it
/// is `that_player`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InsteadOfLosing {
    /// "The next time": the rule ends then.
    #[serde(default, skip_serializing_if = "is_false")]
    pub once: bool,
    #[serde(rename = "do")]
    pub effects: Vec<Effect>,
}

/// What happens instead when a player would draw a card. In the effects, it is
/// `that_player`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InsteadOfDraw {
    /// "You may".
    #[serde(default, skip_serializing_if = "is_false")]
    pub optional: bool,
    /// "The next time": the rule ends then.
    #[serde(default, skip_serializing_if = "is_false")]
    pub once: bool,
    /// Only the first time each turn.
    #[serde(default, skip_serializing_if = "is_false")]
    pub first: bool,
    /// "Except the first one you draw in each of your draw steps".
    #[serde(default, skip_serializing_if = "is_false")]
    pub except_first_in_draw_step: bool,
    /// Instead of all of the cards that are drawn at once, if they are so many.
    /// `amount` is how many they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_least: Option<u32>,
    /// Only a card that a cycling ability of a matching card would let them
    /// draw. That card is `that` in the effects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycling: Option<Filter>,
    #[serde(rename = "do")]
    pub effects: Vec<Effect>,
}

/// How much more or less spells or abilities cost (rules 118.7, 601.2f).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct CostChange {
    /// Matching spells. `"this"` works on the card itself while it is cast.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spells: Option<Filter>,
    /// Activated abilities of matching objects.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub abilities: Option<Filter>,
    /// Only abilities with this name, such as "equip", or spells that are
    /// cast in this way, such as "flashback".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub called: Option<String>,
    /// Only spells that are cast from these zones, or abilities of objects
    /// there. Without it that is the battlefield for abilities, unless
    /// `called` says which ones.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<Zone>,
    /// "Unless they're mana abilities."
    #[serde(skip_serializing_if = "is_false")]
    pub except_mana: bool,
    /// Who casts or activates it.
    pub who: Who,
    #[serde(rename = "if", skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
    /// Only if one of the targets matches.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub targets: Option<Filter>,
    /// The same if one of these players is a target: "that target you or a
    /// permanent you control" with both.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub targets_player: Option<Who>,
    /// The same if one of these is a target: "that target enchanted player".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub targets_these: Option<Sel>,
    /// How many of the targets have to be like that: "if it targets two
    /// creatures you control".
    #[serde(skip_serializing_if = "is_just_one")]
    pub targets_at_least: u32,
    /// Once for each target beyond the first.
    #[serde(skip_serializing_if = "is_false")]
    pub each_target: bool,
    /// Once for each target that matches: "for each creature it targets".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub for_targets: Option<Filter>,
    /// This is paid instead of the usual mana, before everything else. For
    /// abilities also instead of what else they cost: "you may pay {0} rather
    /// than pay the equip cost".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instead: Option<ManaCost>,
    /// This much more generic mana, or less if negative.
    #[serde(skip_serializing_if = "is_nothing")]
    pub by: Value,
    /// This mana on top.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub more: Option<ManaCost>,
    /// `more`, `less` and `plus` count once for each mana symbol of this colour
    /// in the mana cost of the spell or the activation cost of the ability.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub each_symbol: Option<Color>,
    /// Less by this mana. What is too much of a colour takes away generic mana.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub less: Option<ManaCost>,
    /// `less` only takes away coloured mana.
    #[serde(skip_serializing_if = "is_false")]
    pub only_colored: bool,
    /// Less by the mana costs of these objects.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub less_cost_of: Option<Sel>,
    /// Something else to pay on top: "cost an additional 3 life".
    #[serde(skip_serializing_if = "Costs::is_nothing")]
    pub plus: Costs,
    /// `more`, `less` and `plus` count this many times.
    #[serde(skip_serializing_if = "is_one")]
    pub times: Value,
    /// It can't reduce the mana to less than this much.
    #[serde(skip_serializing_if = "is_zero")]
    pub keeps: u32,
    /// In the end it costs at least this much mana.
    #[serde(skip_serializing_if = "is_zero")]
    pub at_least: u32,
    /// Only for the next one, in a rule that ends after it.
    #[serde(skip_serializing_if = "is_false")]
    pub next: bool,
    /// Only for spells with this optional cost paid, such as "buyback", and
    /// `by` takes away no more than its generic mana.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of_extra: Option<String>,
}
impl Default for CostChange {
    fn default() -> Self {
        CostChange {
            spells: None,
            abilities: None,
            called: None,
            from: vec![],
            except_mana: false,
            who: Who::You,
            condition: None,
            targets: None,
            targets_player: None,
            targets_these: None,
            targets_at_least: 1,
            each_target: false,
            for_targets: None,
            each_symbol: None,
            by: Value::N(0),
            more: None,
            less: None,
            only_colored: false,
            less_cost_of: None,
            of_extra: None,
            instead: None,
            plus: Costs::default(),
            times: Value::N(1),
            keeps: 0,
            at_least: 0,
            next: false,
        }
    }
}
fn is_nothing(v: &Value) -> bool {
    *v == Value::N(0)
}
fn is_one(v: &Value) -> bool {
    *v == Value::N(1)
}
fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// A phase that an effect adds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Untap, upkeep and draw.
    Beginning,
    Combat,
    Main,
}

/// What to enter as a copy of. Only a filter means a permanent, as it is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "CopyForm")]
#[serde(deny_unknown_fields)]
pub struct CopyWhat {
    pub of: Filter,
    /// Where the original is: the battlefield or a graveyard.
    pub from: Zone,
    /// "Except it has haste", and so on.
    pub except: Vec<Modification>,
    /// Without the exceptions if the original is like this: "except it has
    /// vanishing 3 if that creature doesn't have vanishing".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unless: Option<Filter>,
    /// How it enters then, on top of what the original says. Copies of this
    /// don't get it. `that` is the original.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<EntersWith>,
    /// It is a copy only for this long.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<Duration>,
    /// Only if this is true as it enters.
    #[serde(rename = "if", skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
    /// Nobody is asked whether it does, if there is something to copy.
    #[serde(skip_serializing_if = "is_false")]
    pub always: bool,
    /// More exceptions if it matches as a copy: "and, if it's a creature, ...".
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub if_it: Vec<(Filter, Vec<Modification>)>,
    /// "When you do, ...": an ability that triggers as it enters as a copy.
    /// `that` is the original.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when_you_do: Option<Body>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CopyFields {
    of: Filter,
    #[serde(default = "battlefield")]
    from: Zone,
    #[serde(default)]
    except: Vec<Modification>,
    #[serde(default)]
    unless: Option<Filter>,
    #[serde(default)]
    with: Vec<EntersWith>,
    #[serde(default)]
    until: Option<Duration>,
    #[serde(default, rename = "if")]
    condition: Option<Condition>,
    #[serde(default)]
    always: bool,
    #[serde(default)]
    if_it: Vec<(Filter, Vec<Modification>)>,
    #[serde(default)]
    when_you_do: Option<Body>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum CopyForm {
    Full(Box<CopyFields>),
    Of(Filter),
}
impl From<CopyForm> for CopyWhat {
    fn from(c: CopyForm) -> Self {
        match c {
            CopyForm::Full(c) => CopyWhat {
                of: c.of,
                from: c.from,
                except: c.except,
                unless: c.unless,
                with: c.with,
                until: c.until,
                condition: c.condition,
                always: c.always,
                if_it: c.if_it,
                when_you_do: c.when_you_do,
            },
            CopyForm::Of(of) => CopyWhat {
                of,
                from: Zone::Battlefield,
                except: vec![],
                unless: None,
                with: vec![],
                until: None,
                condition: None,
                always: false,
                if_it: vec![],
                when_you_do: None,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Activated {
    pub cost: Vec<Cost>,
    #[serde(rename = "do")]
    pub body: Body,
    #[serde(default)]
    pub sorcery_speed: bool,
    /// "Activate only as an instant": a mana ability that can't be used while
    /// something is being paid for.
    #[serde(default, skip_serializing_if = "is_false")]
    pub instant_speed: bool,
    #[serde(default)]
    pub once_per_turn: bool,
    /// "Activate no more than twice each turn."
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub times_per_turn: Option<u32>,
    /// "You may spend mana as though it were mana of any color to activate this
    /// ability."
    #[serde(default, skip_serializing_if = "is_no")]
    pub any_mana: AnyMana,
    /// Only mana of this type, as though it were of these: "you may spend blue
    /// mana as though it were mana of any color to activate this ability".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mana_as: Option<(ManaType, Vec<ManaType>)>,
    /// "Activate only once", as long as it stays where it is.
    #[serde(default, skip_serializing_if = "is_false")]
    pub only_once: bool,
    /// Marks other kinds of cycling, such as landcycling.
    #[serde(default, skip_serializing_if = "is_false")]
    pub cycling: bool,
    /// What other cards call it: "equip", "boast", "exhaust". Abilities of a
    /// keyword have its name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub called: String,
    /// "This ability costs {1} less to activate for each ..."
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub costs: Vec<CostChange>,
    /// "Activate only if ..."
    #[serde(default, rename = "if", skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
    /// Who may use it, if not only its controller: `each_player` for "any
    /// player may activate this ability". Whoever does is "you" in the ability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Sel>,
    /// Where the card must be to use the ability.
    #[serde(default = "battlefield")]
    pub from: Zone,
}
impl Default for Activated {
    fn default() -> Self {
        Activated {
            cost: vec![],
            body: Body::default(),
            sorcery_speed: false,
            instant_speed: false,
            once_per_turn: false,
            times_per_turn: None,
            any_mana: AnyMana::No,
            mana_as: None,
            only_once: false,
            cycling: false,
            called: String::new(),
            costs: vec![],
            condition: None,
            by: None,
            from: Zone::Battlefield,
        }
    }
}
fn battlefield() -> Zone {
    Zone::Battlefield
}

/// What is special about mana that an effect adds (rule 106.6).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ManaRule {
    /// It can only be spent on this.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub only: Option<SpendOn>,
    /// A matching spell that it is spent on gets `gives`, and so does the
    /// permanent that the spell becomes.
    pub to: Filter,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gives: Vec<Modification>,
    pub until: Duration,
    /// It stays until end of turn as steps and phases end.
    #[serde(skip_serializing_if = "is_false")]
    pub keeps: bool,
    /// It can't pay generic mana costs.
    #[serde(skip_serializing_if = "is_false")]
    pub not_generic: bool,
    /// "When you spend this mana to cast ...": what triggers once a matching
    /// spell has been cast. `that` is the spell.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when_spent: Option<Body>,
    /// It is because of [`Ability::WhenManaSpent`], which the permanent still
    /// needs to have then. It triggers once, however much of the mana it was.
    #[serde(skip_serializing_if = "is_false")]
    pub watched: bool,
    /// The same for abilities of matching objects.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_abilities: Option<Filter>,
    /// What the mana is from. The engine notes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<ObjectId>,
    /// The same until end of combat, as for firebending.
    #[serde(skip_serializing_if = "is_false")]
    pub in_combat: bool,
}
impl Default for ManaRule {
    fn default() -> Self {
        ManaRule {
            only: None,
            to: Filter::Any,
            gives: vec![],
            until: Duration::Forever,
            keeps: false,
            not_generic: false,
            when_spent: None,
            watched: false,
            to_abilities: None,
            source: None,
            in_combat: false,
        }
    }
}

/// What mana can be spent on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum SpendOn {
    /// To cast a matching spell.
    Spell(Filter),
    /// To activate an ability of a matching object.
    Ability(Filter),
    /// To activate an ability with this name, such as "equip" or "power_up",
    /// or for what a triggered ability of this keyword asks for, such as
    /// "cumulative_upkeep".
    AbilityCalled(String),
    /// On costs that contain {X}, whatever they are for.
    CostsWithX,
    /// On costs that contain {C}.
    CostsWithColorless,
    /// To foretell a card.
    Foretell,
    /// For whatever is neither a spell nor an ability, such as ward.
    AnythingElse,
    /// To unlock doors (rule 709.5e).
    Unlock,
    /// To turn permanents face up.
    TurnFaceUp,
    AnyOf(Vec<SpendOn>),
    /// Only on what all of these allow.
    AllOf(Vec<SpendOn>),
}

impl Ability {
    /// What it does if it is activated or triggers.
    fn body(&self) -> Option<&Body> {
        match self {
            Ability::Activated(a) => Some(&a.body),
            Ability::Triggered(t) => Some(&t.body),
            _ => None,
        }
    }
    /// How often it can be used each turn, and whether it works only once.
    pub(crate) fn limits(&self) -> (Option<u32>, bool) {
        match self {
            Ability::Activated(a) if a.once_per_turn => (Some(1), a.only_once),
            Ability::Activated(a) => (a.times_per_turn, a.only_once),
            Ability::Triggered(t) => (t.most_each_turn(), t.only_once),
            Ability::ChangeRolls(x) => (x.once_each_turn.then_some(1), false),
            _ => (None, false),
        }
    }
    pub(crate) fn is_called(&self, name: &str) -> bool {
        match self {
            Ability::Activated(a) => a.is_called(name),
            Ability::Triggered(t) => !name.is_empty() && t.called == name,
            _ => false,
        }
    }
    /// Whether it says how something enters.
    pub(crate) fn about_entering(&self) -> bool {
        matches!(self, Ability::EntersWith(_))
    }

    /// "Counters can't be put on this creature".
    pub(crate) fn is_about_own_counters(&self) -> bool {
        matches!(self, Ability::ChangeCounters { on: Filter::This, .. })
    }
}

impl Activated {
    /// Whether other cards can call it that.
    pub fn is_called(&self, name: &str) -> bool {
        match name {
            "loyalty" => self.is_loyalty(),
            "cycling" => self.cycling,
            _ => self.called == name,
        }
    }

    /// Rule 605.1a: no target, could add mana, not a loyalty ability, and
    /// moves no card to or from a library.
    pub fn is_mana_ability(&self) -> bool {
        use Effect::*;
        let library = self.body.effects.iter().any(|e| match e {
            // Cards can be revealed from a hand.
            Pick(how) => !matches!(how.from, Sel::CardsIn { zone: Zone::Hand, .. }),
            _ => matches!(
                e,
                Draw { .. }
                    | Mill { .. }
                    | Search { .. }
                    | DigUntil { .. }
                    | LookAt(_)
                    | Reveal(_)
                    | Scry(_)
                    | TheyScry { .. }
                    | Surveil(_)
                    | PutOnLibrary { .. }
                    | ShuffleIntoLibrary(_)
            ),
        });
        let pays = |c: &Cost| match c {
            Cost::Mill(_) | Cost::ExileTop(_) | Cost::ThisToBottom => true,
            Cost::Put { to, .. } => *to == Zone::Library,
            _ => false,
        };
        !library
            && !self.cost.iter().any(pays)
            && self.body.targets.is_empty()
            && self.body.modes.is_empty()
            && self.body.could_add_mana()
            && !self.is_loyalty()
    }
    pub fn is_loyalty(&self) -> bool {
        self.cost
            .iter()
            .any(|c| matches!(c, Cost::Loyalty(_) | Cost::LoyaltyMinusX))
    }
    pub fn mana_cost(&self) -> ManaCost {
        mana_in(&self.cost)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Triggered {
    pub when: Trigger,
    /// Intervening "if": checked when it triggers and again on resolution.
    #[serde(default, rename = "if", skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
    /// Has to be true only as it triggers, as in "whenever this attacks while
    /// you control a Dragon".
    #[serde(default, rename = "while", skip_serializing_if = "Option::is_none")]
    pub only_while: Option<Condition>,
    /// "One or more": triggers once for everything that happens at the same
    /// time. `that_much` is how many there were, or the damage.
    #[serde(default, skip_serializing_if = "is_false")]
    pub one_or_more: bool,
    /// "To one or more players": also only once if it happens to several players.
    /// Without `one_or_more` that is once for each object that does it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub players_too: bool,
    /// Triggers once for each counter, and not once for all that are put on or
    /// taken away together.
    #[serde(default, skip_serializing_if = "is_false")]
    pub each_counter: bool,
    /// Triggers only for the n-th such event of the turn by the same player
    /// or about the same object, such as "your second spell each turn".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nth: Option<u32>,
    /// "This ability triggers only once each turn."
    #[serde(default, skip_serializing_if = "is_false")]
    pub once_per_turn: bool,
    /// "This ability triggers only twice each turn."
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub times_per_turn: Option<u32>,
    /// "This ability triggers only once."
    #[serde(default, skip_serializing_if = "is_false")]
    pub only_once: bool,
    /// What `that_much` is, worked out as it triggers and not when it resolves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<Value>,
    /// Where the card must be. On the stack for "when you cast this spell".
    #[serde(default = "battlefield", skip_serializing_if = "is_battlefield")]
    pub from: Zone,
    /// What other cards call it, as in "a backup ability".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub called: String,
    #[serde(rename = "do")]
    pub body: Body,
}
fn is_battlefield(z: &Zone) -> bool {
    *z == Zone::Battlefield
}
impl Triggered {
    /// Whether it is what the keyword ward stands for.
    pub(crate) fn is_ward(&self) -> bool {
        matches!(
            &self.when,
            Trigger::BecomesTarget {
                what: Filter::This,
                by: Who::Opponent,
                ..
            }
        ) && matches!(
            &self.body.effects[..],
            [Effect::CounterUnlessPays { what: Sel::That, .. }]
        )
    }
    pub fn new(when: Trigger, body: Body) -> Self {
        Triggered {
            when,
            condition: None,
            only_while: None,
            one_or_more: false,
            players_too: false,
            each_counter: false,
            nth: None,
            once_per_turn: false,
            times_per_turn: None,
            only_once: false,
            amount: None,
            from: Zone::Battlefield,
            called: String::new(),
            body,
        }
    }
}
impl Triggered {
    /// How often it can trigger each turn, if that is limited.
    pub(crate) fn most_each_turn(&self) -> Option<u32> {
        self.once_per_turn.then_some(1).or(self.times_per_turn)
    }
    /// Whether there is a limit to how often it can trigger.
    pub(crate) fn is_limited(&self) -> bool {
        self.most_each_turn().is_some() || self.only_once
    }
}
impl From<Triggered> for Ability {
    fn from(t: Triggered) -> Self {
        Ability::Triggered(Box::new(t))
    }
}
pub(crate) fn is_false(b: &bool) -> bool {
    !b
}
fn is_any(f: &Filter) -> bool {
    *f == Filter::Any
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum Trigger {
    /// Whichever of these happens, for one ability with several events that
    /// "triggers only once each turn".
    AnyOf(Vec<Trigger>),
    /// Something is true, whatever made it so (rule 603.8). It triggers again
    /// only once it has left the stack.
    State(Box<Condition>),
    Enters(Filter),
    /// Put into a graveyard from the battlefield, creature or not (rule 700.4).
    Dies(Filter),
    /// Leaves the battlefield for any zone.
    Leaves(Filter),
    /// A card or permanent leaves a graveyard or the battlefield, or is put
    /// into a graveyard or exile. Drawing and shuffling cannot be seen here.
    /// Only `to` the battlefield, it enters from any zone and is judged as the
    /// permanent that it is there.
    Moves {
        what: Filter,
        /// From this zone, or one of these.
        #[serde(default, skip_serializing_if = "Zones::is_empty")]
        from: Zones,
        /// Into this zone, or one of these.
        #[serde(default, skip_serializing_if = "Zones::is_empty")]
        to: Zones,
    },
    /// `by` makes a triggered ability of the very permanent trigger that it is
    /// about: "whenever a creature entering causes a triggered ability of that
    /// creature to trigger". `that` is this ability on the stack.
    CausesTrigger {
        by: Box<Trigger>,
        /// Abilities of anything: "whenever a permanent entering causes a
        /// triggered ability to trigger".
        #[serde(default, skip_serializing_if = "is_false")]
        of_any: bool,
    },
    /// In what looks back: only what happened since this permanent came.
    WhileHere(Box<Trigger>),
    /// The event happens because a spell or ability says so, not as a cost.
    Caused {
        /// Who controls the spell or ability. If not anyone, `that_player` is
        /// this player.
        #[serde(default = "anyone", skip_serializing_if = "is_anyone")]
        by: Who,
        /// What spell it is, or what the ability is of.
        #[serde(default = "any_filter", skip_serializing_if = "is_any")]
        of: Filter,
        event: Box<Trigger>,
    },
    /// A spell or ability is countered.
    Countered(Filter),
    /// Is destroyed. `that` is what it was.
    Destroyed(Filter),
    /// Is regenerated in place of being destroyed.
    Regenerates {
        what: Filter,
        /// Only by the spell or ability that waits for it: "when it regenerates
        /// this way".
        #[serde(default, skip_serializing_if = "is_false")]
        this_way: bool,
    },
    /// This player loses control of it, also as it leaves the battlefield.
    /// `that` is what it was.
    LosesControl {
        #[serde(default = "yes_you")]
        who: Who,
        what: Filter,
        /// Only if such a player has it now: "whenever an opponent gains
        /// control of a permanent from you". With "you" it's for whoever has
        /// it now: "when you gain control of this from another player".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<Who>,
    },
    /// Is put from the library into the graveyard as somebody mills. `that` is
    /// the card.
    Mills {
        #[serde(default = "yes_you")]
        who: Who,
        #[serde(default = "any_filter")]
        what: Filter,
    },
    /// Becomes attached, also as it enters. `that` is what it is attached to.
    BecomesAttached {
        what: Filter,
        #[serde(default = "any_filter")]
        to: Filter,
    },
    /// Is not attached any more, also because it or the other permanent left
    /// (rule 701.3d). `that` is what it was attached to.
    BecomesUnattached {
        what: Filter,
        #[serde(default = "any_filter")]
        from: Filter,
    },
    Shuffles(Who),
    LosesGame(Who),
    /// Counters are put on a matching permanent. `amount` is how many.
    GetsCounters {
        what: Filter,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
        /// Only if this player puts them there (rule 122.6).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Who>,
        /// Only when it did not have so many before: "the fourth counter".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reaches: Option<u32>,
    },
    /// Counters are removed from a matching permanent. `amount` is how many.
    LosesCounters {
        what: Filter,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
        /// Only if none of that kind are left.
        #[serde(default, skip_serializing_if = "is_false")]
        last: bool,
    },
    /// Gets this mark while it does not have it: "becomes monstrous".
    Becomes {
        what: Filter,
        word: String,
    },
    /// See [`Effect::Does`].
    Does {
        /// Only what these players did, or permanents that they control.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        who: Option<Who>,
        /// What did it, or what a player did it to.
        #[serde(default = "any_filter")]
        what: Filter,
        word: String,
        /// What it did it to: "crews" what.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<Filter>,
    },
    /// A player gets counters such as energy. `amount` is how many.
    PlayerGetsCounters {
        #[serde(default = "yes_you")]
        who: Who,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
        /// Who puts them there.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Who>,
    },
    /// A player pays or loses such counters. `amount` is how many.
    PlayerLosesCounters {
        #[serde(default = "yes_you")]
        who: Who,
        kind: String,
    },
    Proliferates(Who),
    /// Becomes the monarch, or takes the initiative, also when they had it.
    GainsTitle {
        #[serde(default = "yes_you")]
        who: Who,
        title: Title,
    },
    /// Ventures into a dungeon.
    Ventures(Who),
    CompletesDungeon(Who),
    /// Unlocks a door of a Room (rules 709.5h, 709.5i). `that` is the Room.
    Unlocks {
        #[serde(default = "yes_you")]
        who: Who,
        what: Unlocked,
    },
    /// The Ring tempts this player. `that` is the Ring-bearer.
    RingTempts(Who),
    /// Day becomes night or night becomes day.
    TimeChanges,
    /// Written by `rooms`: the marker moves into this room of the dungeon.
    EntersRoom(usize),
    FlipsCoin {
        #[serde(default = "yes_you")]
        who: Who,
        /// Only if this player won or lost the flip.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        won: Option<bool>,
    },
    /// Rolls a die. `amount` is the result.
    RollsDice {
        #[serde(default = "yes_you")]
        who: Who,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at_least: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at_most: Option<u32>,
        /// Only the highest number on the die.
        #[serde(default, skip_serializing_if = "is_false")]
        highest: bool,
        /// Only if the die shows this number: "a natural 20".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        natural: Option<u32>,
        /// Only to visit Attractions.
        #[serde(default, skip_serializing_if = "is_false")]
        to_visit: bool,
    },
    Attacks(Filter),
    /// Attacks one of these players, or one of their planeswalkers too.
    AttacksPlayer {
        what: Filter,
        whom: Who,
        #[serde(default, skip_serializing_if = "is_false")]
        planeswalkers: bool,
    },
    /// Attacks a permanent: "whenever this attacks a battle".
    AttacksA {
        what: Filter,
        permanent: Filter,
    },
    /// Blocks, however many creatures it blocks at once.
    Blocks(Filter),
    /// For each creature that is blocked; `that` is the attacker.
    BlocksOne {
        who: Filter,
        #[serde(default = "any_filter")]
        what: Filter,
    },
    /// "Whenever you attack with two or more Goblins". `amount` is how many
    /// match. Triggers once for the whole attack.
    AttackWith {
        #[serde(default = "yes_you")]
        who: Who,
        #[serde(default = "any_filter")]
        what: Filter,
        #[serde(default = "one")]
        at_least: u32,
        /// The source has to be one of them.
        #[serde(default, skip_serializing_if = "is_false")]
        this: bool,
        /// No more than that: "with exactly two creatures".
        #[serde(default, skip_serializing_if = "is_false")]
        exactly: bool,
        /// Their power together has to be this much.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        total_power: Option<i32>,
    },
    /// A matching creature is the only attacker (rule 506.5).
    AttacksAlone(Filter),
    /// Attacks and is not blocked.
    Unblocked(Filter),
    BecomesTapped(Filter),
    /// The same, but not because it is declared as an attacker.
    TappedNotToAttack(Filter),
    BecomesUntapped(Filter),
    /// A mana ability with {T} in its cost is used (rule 106.12). `that` is what
    /// was tapped and `that_player` who did it. If the ability adds mana and has
    /// no targets, it is a mana ability itself and happens at once.
    TapsForMana {
        #[serde(default = "anyone", skip_serializing_if = "is_anyone")]
        who: Who,
        #[serde(default = "any_filter")]
        what: Filter,
        /// Only if it gives some of this mana.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mana: Option<ManaOf>,
        /// Also for mana abilities without {T}: "whenever a land's ability
        /// causes you to add mana".
        #[serde(default, skip_serializing_if = "is_false")]
        in_any_way: bool,
    },
    Sacrifices {
        #[serde(default = "yes_you")]
        who: Who,
        #[serde(default = "any_filter")]
        what: Filter,
    },
    /// Creates a token. `that` is the token.
    Creates {
        #[serde(default = "yes_you")]
        who: Who,
        #[serde(default = "any_filter")]
        what: Filter,
    },
    BecomesBlocked(Filter),
    /// Becomes blocked by so many creatures, also if an effect adds the last of them (rule 509.3e).
    BlockedByMany {
        who: Filter,
        at_least: u32,
    },
    /// Turns over to its other face.
    Transforms(Filter),
    TurnedFaceUp(Filter),
    /// Its lore counters reach one of these numbers (rule 715.2).
    Chapter(Vec<u32>),
    /// For each creature that blocks it; `that` is the blocker.
    BlockedBy {
        who: Filter,
        #[serde(default = "any_filter")]
        by: Filter,
    },
    DealsDamage {
        source: Filter,
        to: DamageTo,
        #[serde(default)]
        combat_only: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        noncombat_only: bool,
        /// Only so much at once, or more.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at_least: Option<u32>,
        /// Only so much at once, or less.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at_most: Option<u32>,
    },
    IsDealtDamage(Filter),
    /// The same with more limits. `that` is what is dealt damage.
    IsDealt {
        what: Filter,
        /// What deals it.
        #[serde(default = "any_filter", skip_serializing_if = "is_any")]
        by: Filter,
        /// "Whenever a source deals damage to this": once for each source, and
        /// `that` is the source.
        #[serde(default, skip_serializing_if = "is_false")]
        source: bool,
        /// Only damage of a spell or ability with this among its targets: "a
        /// spell that targets only a single creature deals damage to that
        /// creature".
        #[serde(default, skip_serializing_if = "is_false")]
        aimed: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        combat_only: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        noncombat_only: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at_least: Option<u32>,
    },
    /// Is dealt more than lethal damage. `amount` is how much more.
    IsDealtExcess {
        what: Filter,
        #[serde(default, skip_serializing_if = "is_false")]
        noncombat_only: bool,
    },
    /// Damage that would be dealt to one of these is prevented, by whatever.
    /// `that_much` is how much of all that is dealt at that time.
    DamagePrevented {
        #[serde(default = "to_you")]
        to: DamageTo,
    },
    StepBegins {
        step: Step,
        #[serde(default = "yes_you")]
        whose: Who,
    },
    CastsSpell {
        #[serde(default = "yes_you")]
        who: Who,
        #[serde(default = "any_filter")]
        what: Filter,
        /// Only if the spell targets a matching object.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        targets: Option<Filter>,
        /// "Whenever you cast or copy".
        #[serde(default, skip_serializing_if = "is_false")]
        copies: bool,
    },
    /// Copies a spell; `casts_spell` with `copies` is for "cast or copy".
    CopiesSpell {
        #[serde(default = "yes_you")]
        who: Who,
        #[serde(default = "any_filter")]
        what: Filter,
    },
    /// Targets an opponent, something an opponent controls or a card in an
    /// opponent's graveyard (rule 701.65).
    CommitsCrime(Who),
    Scries(Who),
    Surveils(Who),
    /// Everybody voted. In the effect, the votes are known.
    PlayersFinishVoting,
    /// Searches their own library.
    SearchesLibrary(Who),
    GainsLife(Who),
    LosesLife(Who),
    Draws(Who),
    /// Draws the first card of their own draw step, or any other card.
    DrawsCard {
        #[serde(default = "yes_you")]
        who: Who,
        first_of_draw_step: bool,
    },
    Discards(Who),
    DiscardsOne {
        #[serde(default = "yes_you")]
        who: Who,
        what: Filter,
    },
    /// Discards a matching card to pay for its cycling. "When you cycle this"
    /// works in the graveyard.
    Cycles {
        #[serde(default = "yes_you")]
        who: Who,
        #[serde(default = "any_filter")]
        what: Filter,
    },
    /// Activates an ability of a matching object, but no mana ability. `that`
    /// is the ability on the stack.
    Activates {
        #[serde(default = "yes_you")]
        who: Who,
        #[serde(default = "any_filter")]
        of: Filter,
        /// Only one with this name, such as "loyalty" or "exhaust".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        called: Option<String>,
        /// Only if one of the targets matches.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        targets: Option<Filter>,
        /// Only if {X} is in its cost.
        #[serde(default, skip_serializing_if = "is_false")]
        x_in_cost: bool,
        /// "That isn't a mana ability."
        #[serde(default, skip_serializing_if = "is_false")]
        not_mana: bool,
        /// Only mana abilities. The amount is how much mana it adds.
        #[serde(default, skip_serializing_if = "is_false")]
        only_mana: bool,
        /// Only with, or only without, {T} in its cost.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        with_tap: Option<bool>,
        /// Only abilities that work in one of these zones, such as those of
        /// cards in a graveyard. Without it `of` names permanents only.
        #[serde(default, skip_serializing_if = "Zones::is_empty")]
        from: Zones,
    },
    PlaysLand {
        #[serde(default = "yes_you")]
        who: Who,
        #[serde(default = "any_filter")]
        what: Filter,
        /// Only from one of these zones.
        #[serde(default, skip_serializing_if = "Zones::is_empty")]
        from: Zones,
    },
    /// A matching permanent becomes the target of a spell or ability `by` someone.
    /// `that` is the spell or ability, and [`Sel::Aimed`] the permanent.
    BecomesTarget {
        what: Filter,
        by: Who,
        /// Only these spells or abilities.
        #[serde(default = "any_filter", skip_serializing_if = "is_any")]
        of: Filter,
        /// Such a player as well: "whenever you or a permanent you control ...".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        player: Option<Who>,
        /// Such a spell as well: "a creature you control or a creature spell
        /// you control".
        #[serde(default, skip_serializing_if = "is_false")]
        spells: bool,
    },
    /// A matching spell or ability is put onto the stack, in whatever way.
    PutOnStack(Filter),
    /// Someone chooses one or more targets, or changes them. `that` is the
    /// spell or ability.
    ChoosesTargets {
        who: Who,
        /// Not if an ability of such a thing changes them.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        except_by: Option<Filter>,
    },
    /// Never happens by itself. Stands in for "when you do" (rule 603.12).
    WhenYouDo,
}
fn any_filter() -> Filter {
    Filter::Any
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum DamageTo {
    Player,
    You,
    PlayerOrPlaneswalker,
    PlayerOrBattle,
    Opponent,
    OpponentOrBattle,
    Creature,
    Anything,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Static {
    /// Where the objects are that it affects, if not on the battlefield: the
    /// hand, the graveyard, the stack...
    #[serde(default, rename = "in", skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<Zone>,
    pub affects: Filter,
    pub gives: Vec<Modification>,
    #[serde(default, rename = "if", skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
    /// "If this leaves the battlefield, this effect continues until end of turn."
    #[serde(default, skip_serializing_if = "is_false")]
    pub lingers: bool,
}

/// Which abilities [`Modification::AddAbilitiesOf`] is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbilityKind {
    Activated,
    Loyalty,
    ActivatedNotLoyalty,
    ActivatedNotMana,
    Triggered,
}

impl AbilityKind {
    pub fn is(self, a: &Ability) -> bool {
        match (self, a) {
            (AbilityKind::Activated, Ability::Activated(_)) => true,
            (AbilityKind::Loyalty, Ability::Activated(a)) => a.is_loyalty(),
            (AbilityKind::ActivatedNotLoyalty, Ability::Activated(a)) => !a.is_loyalty(),
            (AbilityKind::ActivatedNotMana, Ability::Activated(a)) => !a.is_mana_ability(),
            (AbilityKind::Triggered, Ability::Triggered(_)) => true,
            _ => false,
        }
    }
}

/// A change to an object's characteristics. Each kind applies in the layer
/// that rule 613.1 gives it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum Modification {
    /// Layer 1, only inside of `except`: its name is something else.
    SetName(String),
    /// All names of nonlegendary creature cards in addition to its own.
    EveryCreatureName,
    /// Only inside of `except`: it enters with so many loyalty counters.
    StartingLoyalty(Value),
    /// Only inside of `except`: it has no mana cost.
    NoManaCost,
    /// The ability that this is written in, as in "except it has this ability".
    ThisAbility,
    /// Set by [`Effect::BecomeCopy`].
    Become(Arc<Copied>),
    /// Layer 2: the effect's controller gains control.
    GainControl,
    /// This player controls it: "the monarch controls enchanted creature".
    ControlledBy(Sel),
    /// Set by the engine for [`Modification::ControlledBy`].
    Controller(PlayerId),
    /// Layer 4.
    AddType(CardType),
    RemoveType(CardType),
    /// Loses its other card types.
    SetTypes(Vec<CardType>),
    AddSubtype(String),
    /// Loses its other creature types.
    SetCreatureTypes(Vec<String>),
    /// Replaces the subtypes of the same kind: "it's a Treasure artifact". Not
    /// for lands. An empty list takes all of them away.
    SetSubtypes(Vec<String>),
    /// Becomes a land of these basic types and loses its other abilities
    /// (rule 305.7).
    SetLandTypes(Vec<String>),
    EveryCreatureType,
    AddSupertype(Supertype),
    RemoveSupertype(Supertype),
    /// Layer 5.
    AddColor(Color),
    SetColors(Vec<Color>),
    /// Layer 4 or 5, with what was chosen.
    Chosen(ChosenAs),
    /// Layer 6.
    AddKeyword(Keyword),
    RemoveKeyword(Keyword),
    /// Loses every keyword with this name: "ward", "protection"...
    LoseNamed(String),
    /// The same, and nothing can give it to it (rule 113.11).
    CantHave(String),
    AddAbility(Arc<Ability>),
    /// "It loses this ability": the one whose effect this is.
    LoseThisAbility,
    /// Set by `lose_this_ability` as it resolves.
    LoseAbility(Arc<Ability>),
    /// "It's an Aura with enchant creature": what it can be attached to.
    Enchants(Filter),
    /// "It has all activated abilities of all creature cards in all graveyards."
    AddAbilitiesOf {
        of: Sel,
        only: AbilityKind,
        /// "You may spend mana as though it were mana of any color to activate
        /// those abilities."
        #[serde(default, skip_serializing_if = "is_no")]
        any_mana: AnyMana,
        /// The same only for mana of this type, as though it were of these.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mana_as: Option<(ManaType, Vec<ManaType>)>,
        /// "You may activate each of those abilities only once each turn."
        #[serde(default, skip_serializing_if = "is_false")]
        once_per_turn: bool,
    },
    /// "It has all abilities of ability stickers on this Equipment."
    AddStickerAbilities(Sel),
    /// Set by [`Effect::ChangeText`]: one word of its text is another one
    /// (rule 612).
    ChangeWord(Box<NewWord>),
    /// Set by [`Effect::ExchangeText`]: the text box of another creature.
    TextBox(Arc<TextBox>),
    /// It has the full text of this card: its name, mana cost, colours, types,
    /// abilities, power and toughness (rule 612.5).
    FullTextOf(Sel),
    /// Set by the engine for [`Modification::FullTextOf`].
    FullText(Arc<Characteristics>),
    /// Only for a host, in a static ability: it is a copy of what
    /// [`Effect::NoteCopy`] remembered.
    BecomeNoted,
    /// Another word in its name, after so many of those that it has. Name
    /// stickers do that (rule 123.6).
    AddWord {
        word: String,
        after: u32,
    },
    /// The keywords with this name that one of these has: "creatures you
    /// control gain protection from ... if a creature you control has it".
    AddKeywordsOf {
        of: Sel,
        named: String,
    },
    /// It has the creature types that these have, and no others.
    SetCreatureTypesOf(Sel),
    LoseAllAbilities,
    /// "Loses all abilities except mana abilities."
    LoseNonManaAbilities,
    /// Layer 7a: characteristic-defining power and toughness. `null` keeps
    /// what is printed.
    DefinePt(Option<Value>, Option<Value>),
    /// Layer 7b.
    SetPt(Option<Value>, Option<Value>),
    /// Layer 7c.
    AddPt(Value, Value),
    /// Layer 7d.
    SwitchPt,
    /// After the layers: rules restrictions and requirements.
    Rule(Restriction),
    /// Can block this many more creatures each combat (rule 509.1b).
    BlockMore(Value),
    /// Its loyalty abilities can be activated so many times more each turn.
    /// Its mana abilities cost this much life on top.
    ManaCostsLife(u32),
    MoreLoyalty(u32),
    /// Its abilities with this name that can be activated only so many times
    /// can be activated more often.
    MoreUses {
        called: String,
        /// How many times more. Otherwise as though they had not been activated.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        times: Option<u32>,
    },
    /// Only matching creatures can block this.
    BlockedOnlyBy(Filter),
    /// It can block only matching creatures.
    BlocksOnly(Filter),
    /// What it has to do in combat, and other limits.
    Combat(CombatRule),
    /// Some spells or abilities can't target it.
    CantBeTargetOf(Untargetable),
    /// These can't be attached to it: "can't be equipped", "can't be enchanted
    /// by other Auras".
    CantBeAttached(Filter),
    /// "Can't have more than seven dream counters on it" (rule 704.5r).
    MaxCounters {
        kind: String,
        count: u32,
    },
    /// This Equipment can be attached only to these (rule 301.5c).
    AttachedOnlyTo(Filter),
    /// It crews Vehicles as though its power were this much greater.
    CrewPower(i32),
    /// The same for Mounts that it saddles.
    SaddlePower(i32),
    /// It crews Vehicles as though its power were this many times as great.
    CrewTimes(i32),
    /// The same for Spacecraft that it stations.
    StationTimes(i32),
    /// "Creatures you control enter tapped" or with more counters. This is not
    /// an ability that they have (rule 614.12).
    EntersWith(Box<EntersWith>),
    /// A word that [`Filter::Marked`] finds: "saddled", "monstrous"...
    Mark(String),
    /// The same for everything that isn't about other abilities. It can depend
    /// on power and toughness.
    LateMark(String),
}

/// What [`Effect::End`] ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    Turn,
    /// The combat phase, if this is one.
    Combat,
    /// What the source did until its controller pays.
    PaidEffect,
}

/// What a creature must do in combat if able, or can't do (rules 508.1c,
/// 508.1d, 509.1b, 509.1c). Read from the point of view of what says so.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum CombatRule {
    /// It attacks each combat if able, and a player other than you if able
    /// (rule 701.15).
    Goaded,
    /// It attacks this if able.
    MustAttack(AttackOf),
    CantAttack(AttackOf),
    /// It can attack this as though it had haste.
    HasteAgainst(AttackOf),
    /// It can attack this as though it didn't have defender.
    AttacksDespiteDefender(AttackOf),
    /// It can attack a player and their planeswalkers only if this is true.
    /// They are `that_player`.
    AttacksOnlyIf(Condition),
    /// "It can't attack alone."
    AttacksOnlyWith(Company),
    AttacksOnlyAlone,
    /// It attacks if able if something else like this attacks.
    AttacksIf(Filter),
    /// It blocks these if able.
    MustBlock(Sel),
    CantBlock(Sel),
    /// `that_player` controls the attacking creature.
    BlocksOnlyIf(Condition),
    BlocksOnlyWith(Company),
    /// A matching creature blocks it if able.
    MustBeBlocked(Filter),
    /// At least so many creatures block it if able.
    MustBeBlockedBy(u32),
    /// Each matching creature that is able to block it does so.
    Lures(Filter),
    /// It can't be blocked by fewer creatures than this.
    MinBlockers(u32),
    /// It can't be blocked unless all creatures that the defending player
    /// controls block it.
    BlockedByAll,
    MaxBlockers(u32),
    /// Its controller pays this if it attacks.
    AttackCost(Toll),
    /// Its controller pays this if it blocks a matching creature.
    BlockCost {
        #[serde(flatten)]
        toll: Toll,
        #[serde(default = "any_filter", skip_serializing_if = "is_any")]
        what: Filter,
    },
    /// Not more creatures than this can attack it, a planeswalker or a battle.
    MaxAttackers(u32),
    /// Landwalk: it can't be blocked while the defending player controls such a
    /// land (rule 702.14).
    Walks(Filter),
    /// It can be blocked as though it didn't have landwalk of exactly this kind,
    /// or of any kind.
    WalksInVain(Option<Filter>),
    /// It can block creatures as though they didn't have landwalk.
    BlocksWalkers,
    /// It can block matching creatures as though it had reach.
    ReachAgainst(Filter),
}

/// What a player pays for each creature that attacks or blocks (rules 508.1h,
/// 509.1d).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Toll {
    pub cost: Costs,
    /// How often. `that` in it is the creature.
    #[serde(default = "value_one", skip_serializing_if = "is_one")]
    pub times: Value,
}

/// What others pay for creatures that attack a player, or what the player
/// controls.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttackToll {
    #[serde(flatten)]
    pub toll: Toll,
    /// Which creatures.
    #[serde(default = "any_filter", skip_serializing_if = "is_any")]
    pub by: Filter,
    /// Whether they pay for attacking the player.
    #[serde(default = "yes")]
    pub player: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub planeswalkers: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub battles: bool,
}

/// Others that have to attack or block too.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Company {
    #[serde(default = "any_filter")]
    pub what: Filter,
    #[serde(default = "one")]
    pub count: u32,
}

/// "Can't be the target of blue spells", "... of abilities from artifact
/// sources your opponents control". Nothing that ignores hexproof ignores this.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Untargetable {
    /// Only spells, or only abilities.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only: Option<SpellsOr>,
    /// What the spell is, or the source of the ability.
    #[serde(default = "any_filter", skip_serializing_if = "is_any")]
    pub from: Filter,
    /// Who controls it.
    #[serde(default = "anyone", skip_serializing_if = "is_anyone")]
    pub by: Who,
    /// Only where nothing else can be targeted: "spells that can target only Walls".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aimed_only_at: Option<Filter>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum SpellsOr {
    Spells,
    Abilities,
    /// Everything but triggered abilities.
    SpellsAndActivated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Restriction {
    CantAttack,
    CantBlock,
    CantBeBlocked,
    /// It attacks each combat if able.
    MustAttack,
    /// It blocks each combat if able.
    MustBlock,
    /// It can attack as though it didn't have defender.
    IgnoresDefender,
    /// It can attack as though it had haste, or its abilities can be activated
    /// as though it had.
    AttacksWithHaste,
    AbilitiesWithHaste,
    /// Its controller may have it assign its combat damage as though it
    /// weren't blocked.
    AsThoughUnblocked,
    /// If it is unblocked, its combat damage can go to a creature that the
    /// defending player controls instead.
    MayHitCreature,
    /// Its combat damage can be divided among the defending player and any
    /// number of creatures they control.
    DividesDamage,
    /// Assigns combat damage as though its power was not negative: 2 for -2.
    DamageByAbsolutePower,
    /// Attacking doesn't cause it to tap.
    AttacksUntapped,
    /// It can block although it is tapped.
    BlocksTapped,
    /// Lethal damage only destroys it if one source dealt that much.
    SurvivesSharedDamage,
    /// Damage to it can't be prevented or dealt to something else instead.
    DamageForSure,
    /// As a source of damage it is colourless.
    ColorlessDamage,
    /// It assigns combat damage equal to its toughness, not its power.
    DamageByToughness,
    /// It assigns no combat damage.
    NoCombatDamage,
    /// It crews Vehicles using its toughness, not its power.
    CrewsByToughness,
    /// The same for Mounts that it saddles.
    SaddlesByToughness,
    /// It stations permanents using its toughness.
    StationsByToughness,
    DoesntUntap,
    /// Nothing untaps it, whatever a cost or an effect says.
    CantBecomeUntapped,
    /// It can't become suspected (rule 701.60).
    CantBecomeSuspected,
    CantBeCountered,
    /// No copies of this spell can be made.
    CantBeCopied,
    CantBeRegenerated,
    /// No counters can be put on it.
    CantGetCounters,
    /// "If this would be destroyed, regenerate it."
    AlwaysRegenerates,
    CantPhaseOut,
    /// Not for costs either.
    CantBeSacrificed,
    /// Nobody else can gain control of it.
    KeepsController,
    /// It can be given to a permanent that is phased out.
    CantPhaseIn,
    /// You may choose not to untap it during your untap step.
    MayStayTapped,
    /// Stun counters can't be removed from it.
    KeepsStunCounters,
    CantBeTurnedFaceUp,
    /// Also not as it becomes day or night.
    CantTransform,
    /// Damage on it isn't removed in cleanup steps.
    KeepsDamage,
    /// A planeswalker that stays there without loyalty counters.
    LivesWithoutLoyalty,
    /// Trample over planeswalkers (rule 702.19c).
    TramplesOverPlaneswalkers,
    /// Lethal damage is determined by its power instead of its toughness.
    LethalByPower,
    /// If damage would take all its loyalty counters away, one of them stays.
    KeepsOneLoyalty,
    /// Its activated abilities can't be activated.
    CantActivate,
    /// The same without its mana abilities.
    CantActivateButMana,
    /// Only its abilities with {T} in their cost can't be activated.
    CantActivateWithTap,
    /// It can't be tapped to crew a Vehicle.
    CantCrew,
    /// Its loyalty abilities can be used twice each turn, not only once.
    LoyaltyTwice,
    /// The same for boast abilities.
    BoastTwice,
    /// If it would die, it is exiled instead.
    ExiledInsteadOfDying,
    /// If it would leave the battlefield, it is exiled instead.
    ExiledInsteadOfLeaving,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum Duration {
    #[default]
    EndOfTurn,
    /// "Until end of turn, or until any player rolls a 1, whichever comes first."
    EndOfTurnOr(Box<Trigger>),
    /// "Until a player casts a creature spell."
    Until(Box<Trigger>),
    /// Until this combat phase ends, or the next one if there is none now.
    EndOfCombat,
    /// Until your next turn begins.
    YourNextTurn,
    /// Until your next upkeep begins.
    YourNextUpkeep,
    EndOfYourNextUpkeep,
    /// Until your next end step begins.
    YourNextEndStep,
    EndOfYourNextTurn,
    /// Until combat ends for the first time in your next turn.
    EndOfCombatOnYourNextTurn,
    /// For what may be played: until that happens to another card because of the
    /// same source: "until you exile another card with this enchantment".
    UntilAnother,
    /// Only during the next turn of this player, and not before: "that player
    /// can't cast spells during their next turn".
    NextTurnOf(Box<Sel>),
    /// From now on until the next turn of this player ends.
    EndOfNextTurnOf(Box<Sel>),
    /// Until the next turn of this player begins.
    TurnOf(Box<Sel>),
    /// "Until its controller's next untap step."
    UntapStepOf(Box<Sel>),
    /// Through this turn and the next one, whoever's that is.
    EndOfNextTurn,
    Forever,
    /// Until its controller pays this, any time they have priority (rule 116.2d).
    UntilPaid(ManaCost),
    /// "For as long as ..." It ends for good once that is not true (rule 611.2b).
    While(Box<Condition>),
    /// As long as the source is on the battlefield and matches: "for as long as
    /// you control this creature".
    WhileThis(Filter),
    /// For each object, as long as it matches.
    WhileIt(Filter),
    /// For each object, until it becomes unattached. It doesn't while it is
    /// phased out with what it is on.
    UntilUnattached,
}

/// See [`PlayerRule::CantBeMadeTo`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum Forced {
    Sacrifice,
    Discard,
}

/// Of two piles, those that the player who chooses doesn't see.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum FaceDownPiles {
    #[default]
    None,
    /// The one that is `rest`.
    Rest,
    Both,
}

impl FaceDownPiles {
    fn none(&self) -> bool {
        *self == FaceDownPiles::None
    }
}

/// What was chosen is `last` afterwards, and the others are `rest`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PickSome {
    /// Who chooses. If they are several, each of them does.
    #[serde(default = "sel_you", skip_serializing_if = "is_you")]
    pub who: Sel,
    /// Another player decides for them: "for each player, you choose a creature
    /// that player controls".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_by: Option<Sel>,
    pub from: Sel,
    /// Only these can be chosen.
    #[serde(default = "any_filter", skip_serializing_if = "is_any")]
    pub what: Filter,
    #[serde(default = "value_one", skip_serializing_if = "is_one")]
    pub count: Value,
    /// Fewer are fine, and also none.
    #[serde(default, skip_serializing_if = "is_false")]
    pub up_to: bool,
    /// As many as they like, instead of `count`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub any_number: bool,
    /// Every one of them, instead of `count`. Nobody decides anything then. But
    /// whoever searches does not have to find them where they are hidden.
    #[serde(default, skip_serializing_if = "is_false")]
    pub all: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<PickLimit>,
    /// As many as possible within `limit`, instead of `count`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub most: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub random: bool,
    /// Shows the chosen cards to everyone.
    #[serde(default, skip_serializing_if = "is_false")]
    pub reveal: bool,
    /// What was `last` before stays in it as well.
    #[serde(default, skip_serializing_if = "is_false")]
    pub more: bool,
    /// Nothing that another player has chosen for this: "that hasn't been
    /// chosen".
    #[serde(default, skip_serializing_if = "is_false")]
    pub apart: bool,
    /// They search the libraries in `from` (rule 701.23). They can find fewer
    /// cards than they are told to if it says which. Nothing is shuffled.
    #[serde(default, skip_serializing_if = "is_false")]
    pub search: bool,
    /// "Library and/or graveyard": whether they search a library is up to
    /// them. Afterwards `searched` is who did.
    #[serde(default, skip_serializing_if = "is_false")]
    pub library_optional: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum PickLimit {
    /// "With total mana value 4 or less."
    Total { of: Quality, at_most: Value },
    /// "With different names." No two of them have the same one.
    Different(Quality),
    /// "That share a creature type." All of them have one in common.
    Same(Quality),
    /// "An artifact, a creature, and a land": one for each of these. One that
    /// matches several of them can stand for all of those. Unless it is
    /// `up_to`, there is one for each that something matches.
    EachOf(Vec<Filter>),
}

/// `{"phase_out": {"what": SELECTOR}}`
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseOut {
    pub what: Sel,
    /// They phase in as this leaves the battlefield instead of before their
    /// controller untaps.
    #[serde(default, skip_serializing_if = "is_false")]
    pub until_this_leaves: bool,
    /// They phase in as this happens instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Box<Trigger>>,
    /// They are tapped as they phase in.
    #[serde(default, skip_serializing_if = "is_false")]
    pub tapped: bool,
    /// At the same time phased-out permanents that match phase in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<Filter>,
}

/// What [`Effect::RollDice`] rolls.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dice {
    pub sides: Value,
    #[serde(default = "value_one")]
    pub count: Value,
    /// Added to each result.
    #[serde(default = "zero")]
    pub plus: Value,
    /// Only so many of the dice count, the highest ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<u32>,
    /// The player picks one of the results.
    #[serde(default, skip_serializing_if = "is_false")]
    pub choose: bool,
    /// The results are stored on this permanent (rule 706.8).
    #[serde(default, skip_serializing_if = "is_false")]
    pub store: bool,
    /// The planar die has no numbers (rule 706.7).
    #[serde(default, skip_serializing_if = "is_false")]
    pub planar: bool,
    /// The players roll to visit their Attractions (rule 701.52).
    #[serde(default, skip_serializing_if = "is_false")]
    pub visit: bool,
    /// What happens for each result.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub results: Vec<RollResult>,
}

impl Dice {
    /// One of them.
    pub fn new(sides: Value) -> Self {
        Dice {
            sides,
            count: value_one(),
            plus: zero(),
            keep: None,
            choose: false,
            store: false,
            planar: false,
            visit: false,
            results: vec![],
        }
    }
}

fn is_no_value(v: &Value) -> bool {
    *v == Value::N(0)
}

fn zero() -> Value {
    Value::N(0)
}

/// "10-19 | Draw a card."
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RollResult {
    pub from: u32,
    /// No limit if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<u32>,
    #[serde(rename = "do")]
    pub effects: Vec<Effect>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum Luck {
    Dice,
    Coins,
    /// Without planes nothing depends on what a planar die shows.
    PlanarDice,
}

/// See [`Effect::FlipCoins`]. With one coin for each of several objects or
/// players, `picked` are those whose coin won or came up heads, and `rest` are
/// the others.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Coins {
    #[serde(default = "value_one")]
    pub count: Value,
    /// A coin for each of these, instead of `count`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub each: Option<Sel>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub until_lose: bool,
    /// It only matters whether it comes up heads, which is `win` here. Nobody
    /// wins or loses such a flip (rule 705.2).
    #[serde(default, skip_serializing_if = "is_false")]
    pub uncalled: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub win: Vec<Effect>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lose: Vec<Effect>,
}

/// See [`Ability::ChangeRolls`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeRolls {
    #[serde(default, skip_serializing_if = "Costs::is_nothing")]
    pub cost: Costs,
    pub how: RollChange,
    /// Only dice with so many sides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sides: Option<u32>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub once_each_turn: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum RollChange {
    /// Any number of the dice are rolled again.
    Reroll,
    /// One result is 1 more or 1 less.
    ByOne,
    /// One result is exchanged with the base power or toughness of this.
    Exchange,
}

/// Colours that depend on something.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManaOf {
    Chosen,
    /// Your commander's colour identity.
    Commander,
    /// The colours that these objects have.
    ColorsOf(Sel),
    /// Colours that you noted as you drafted cards with this name.
    NotedColors(String),
    /// One mana of each of the colours that they have, all of it together.
    EachColorOf(Sel),
    /// One mana for each coloured symbol in their mana costs, of that colour,
    /// all of it together. A hybrid symbol gives one of its two.
    SymbolsOf(Sel),
    /// As much mana of one colour as your devotion to it (rule 700.5).
    Devotion,
    /// Colours that matching lands could produce (rule 106.7).
    Lands(Filter),
    /// The same with colourless mana.
    LandsAnyType(Filter),
    /// The types that [`Trigger::TapsForMana`] is about: "one mana of any type
    /// that land produced".
    Produced,
    /// Just this one.
    Type(ManaType),
    /// As much as their mana costs: generic mana is colourless, and the player
    /// chooses a half of each hybrid symbol (rules 106.8 to 106.11).
    CostOf(Sel),
    /// What [`Effect::NoteMana`] noted for this last.
    Noted,
}

/// Whether something enters attacking, and what it attacks (rule 508.4). In JSON
/// it is `true` or `false`, or it says who is attacked. `{"blocking": …}` is for
/// what enters blocking instead (rule 509.4).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "AttackForm", into = "AttackForm")]
#[serde(deny_unknown_fields)]
pub enum Attacking {
    #[default]
    No,
    /// Its controller chooses.
    Any,
    Of(AttackOf),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum AttackOf {
    /// This player.
    Player(Sel),
    /// This player, or a planeswalker they control.
    Near(Sel),
    /// This planeswalker or battle.
    Permanent(Sel),
    /// The same as this creature attacks, or attacked when it left.
    Like(Sel),
    /// It does not attack: it blocks one of these attackers.
    Blocking(Sel),
}
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum AttackForm {
    Flag(bool),
    Of(AttackOf),
}
impl From<AttackForm> for Attacking {
    fn from(f: AttackForm) -> Self {
        match f {
            AttackForm::Flag(false) => Attacking::No,
            AttackForm::Flag(true) => Attacking::Any,
            AttackForm::Of(a) => Attacking::Of(a),
        }
    }
}
impl From<Attacking> for AttackForm {
    fn from(a: Attacking) -> Self {
        match a {
            Attacking::No => AttackForm::Flag(false),
            Attacking::Any => AttackForm::Flag(true),
            Attacking::Of(a) => AttackForm::Of(a),
        }
    }
}
impl Attacking {
    fn is_no(&self) -> bool {
        *self == Attacking::No
    }
}

/// One instruction of a spell or ability.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[serde(deny_unknown_fields)]
pub enum Effect {
    Damage {
        amount: Value,
        to: Sel,
        /// What deals the damage, if not the source.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<Sel>,
        /// Each of `from` deals it, all at once. `whom` in the amount is the
        /// one that deals it: "each deal damage equal to their power".
        #[serde(default, skip_serializing_if = "is_false")]
        each: bool,
        /// "The damage can't be prevented."
        #[serde(default, skip_serializing_if = "is_false")]
        for_sure: bool,
        /// Excess damage is dealt to this instead. `it` is the creature.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        excess: Option<Sel>,
    },
    /// Deals the damage that was divided among the targets of this entry.
    DamageDivided(usize),
    /// Prevents the next damage this turn that was divided among them.
    PreventDivided(usize),
    Destroy(Sel),
    Exile(Sel),
    /// Exiles spells with these counters, and remembers what was chosen for them.
    ExileSpell {
        what: Sel,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        counters: Vec<(String, Value)>,
    },
    /// Puts cards exiled by [`Effect::ExileSpell`] onto the stack as copies of
    /// the spells that they were. They are not cast.
    ResumeSpell(Sel),
    /// Until the source leaves the battlefield. Then they go back to where they
    /// were, under their owners' control. Nothing happens if it is gone already
    /// (rule 610.3).
    ExileUntilLeaves(Sel),
    /// The same until something happens, whatever becomes of the source: "until
    /// an opponent becomes the monarch".
    ExileUntil {
        what: Sel,
        until: Trigger,
    },
    /// Phases permanents out (rule 702.26). They are `last` then.
    PhaseOut(PhaseOut),
    ReturnToHand(Sel),
    PutIntoGraveyard(Sel),
    /// Back into the command zone, whoever controls them.
    PutIntoCommandZone(Sel),
    /// Those of these that `who` owns are put into the ante zone. "If you do"
    /// is true if there were any.
    Ante {
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        what: Sel,
    },
    /// This card is flipped onto the table, in the direction of `at`. What it
    /// touches is `last` then, and only `what` can be. See `thrown.rs` for how
    /// chance decides that.
    FlipCard {
        at: Sel,
        #[serde(default = "any_filter", skip_serializing_if = "is_any")]
        what: Filter,
    },
    /// Everybody plays a game with their library as their deck (rule 730). Who
    /// doesn't win it is `last` then.
    PlaySubgame,
    /// The game begins again, and you go first. These cards stay in exile, and
    /// `then` happens just before the first turn. They are `those` then.
    Restart {
        leaving: Sel,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        then: Vec<Effect>,
    },
    /// The player `to` owns these from now on. Cards in a hand, library or
    /// graveyard are in theirs then.
    ChangeOwner {
        what: Sel,
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        to: Sel,
    },
    /// The owner arranges two or more cards (rule 401.4).
    PutOnLibrary {
        what: Sel,
        #[serde(default)]
        bottom: bool,
        /// In a random order.
        #[serde(default, skip_serializing_if = "is_false")]
        random: bool,
        /// Their owners shuffle the other cards of the library first.
        #[serde(default, skip_serializing_if = "is_false")]
        shuffled: bool,
        /// Under this many cards. "Third from the top" is 2.
        #[serde(default = "zero", skip_serializing_if = "is_no_value")]
        under: Value,
        /// "In any order": the controller of this effect puts them in order,
        /// not their owners (rule 401.4).
        #[serde(default, skip_serializing_if = "is_false")]
        ordered: bool,
        /// Someone else puts them in order: "that player looks at the top three
        /// cards of your library, then puts them back in any order".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Sel>,
    },
    /// Reveals cards from the top of the library until `count` of them match,
    /// or exiles them face up instead. `last` are those that match, `rest` the
    /// others and `dug` all of them.
    DigUntil {
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        until: Filter,
        #[serde(default = "value_one")]
        count: Value,
        /// `count` is their total mana value.
        #[serde(default, skip_serializing_if = "is_false")]
        by_mana_value: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        exile: bool,
        /// It stops after this many cards in any case.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at_most: Option<Value>,
    },
    ShuffleIntoLibrary(Sel),
    /// These players shuffle their libraries.
    Shuffle(Sel),
    PutOntoBattlefield {
        what: Sel,
        #[serde(default)]
        tapped: bool,
        /// Under your control instead of its owner's.
        #[serde(default)]
        yours: bool,
        /// Under the control of this player.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        under: Option<Sel>,
        /// Already attacking (rule 508.4).
        #[serde(default)]
        attacking: Attacking,
        /// With its back face up. Only double-faced cards can do that.
        #[serde(default)]
        transformed: bool,
        /// More counters than it has by itself.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        counters: Vec<(String, Value)>,
        /// Auras and Equipment, attached to this. An Aura that can't enchant it
        /// stays where it is (rule 303.4g). If there are several, each Aura goes
        /// to the one that its controller likes.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        attached_to: Option<Sel>,
        /// What it is and has from the moment it enters (rule 611.2e): "it's a
        /// Vampire in addition to its other types".
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        gives: Vec<Modification>,
        /// Face down, whatever card it is, as a 2/2 creature that is changed like
        /// this: "They're 2/2 Cyberman artifact creatures" (rule 708.2).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        face_down: Option<Vec<Modification>>,
    },
    /// Puts two cards onto the battlefield as one permanent, if they belong
    /// together (rule 701.42). `into` is the name of what they become.
    Meld {
        what: Sel,
        into: String,
        #[serde(default, skip_serializing_if = "is_false")]
        tapped: bool,
        #[serde(default)]
        attacking: Attacking,
    },
    /// Turns double-faced permanents over, or flips a flip card.
    Transform(Sel),
    Tap(Sel),
    Untap(Sel),
    /// They don't attack or block any more (rule 506.4).
    RemoveFromCombat(Sel),
    /// These are attacking from now on, without having been declared as
    /// attackers.
    JoinAttack {
        what: Sel,
        attacking: Attacking,
        /// Who says whom they attack, if not the active player.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        who: Option<Box<Sel>>,
    },
    /// The same for blockers. What nothing else blocked in this combat becomes
    /// unblocked.
    StopBlocking(Sel),
    /// Between two attacking creatures: what blocks only one of them blocks the
    /// other one instead, if all of it could. Between two blocking creatures:
    /// each one blocks what the other one was blocking, if both could.
    SwapBlocks(Sel),
    /// Effects that goaded them end.
    NoLongerGoaded(Sel),
    /// The first blocks the second now, if it could block it.
    BlocksNow {
        what: Sel,
        whom: Sel,
    },
    /// It doesn't untap during its controller's next untap step.
    StaysTapped(Sel),
    /// The same for so many of its controller's untap steps in a row.
    StaysTappedFor {
        what: Sel,
        times: Value,
    },
    /// The permanents that these players control and that match don't untap
    /// during their next untap step, whenever they come (rule 611.2c).
    KeepTapped {
        #[serde(default = "sel_you")]
        who: Sel,
        what: Filter,
        /// Not only what they control: "creatures don't untap during target
        /// player's next untap step".
        #[serde(default, skip_serializing_if = "is_false")]
        everyones: bool,
    },
    /// These permanents don't untap in your next untap step (rule 701.43).
    Exert(Sel),
    Draw {
        #[serde(default = "sel_you")]
        who: Sel,
        #[serde(default = "value_one")]
        count: Value,
    },
    Discard {
        #[serde(default = "sel_you")]
        who: Sel,
        #[serde(default = "value_one")]
        count: Value,
        #[serde(default)]
        random: bool,
    },
    Mill {
        #[serde(default = "sel_you")]
        who: Sel,
        count: Value,
    },
    GainLife {
        #[serde(default = "sel_you")]
        who: Sel,
        amount: Value,
    },
    LoseLife {
        #[serde(default = "sel_you")]
        who: Sel,
        amount: Value,
    },
    /// Adds one of the listed amounts, `times` times over. With `mixed`, each
    /// time can be another one: "three mana in any combination of {R} and/or
    /// {G}".
    AddMana {
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        mana: Vec<ManaCost>,
        /// One mana of one of these colours, instead of `mana` or as
        /// more to choose from.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        of: Option<ManaOf>,
        #[serde(default = "value_one")]
        times: Value,
        #[serde(default, skip_serializing_if = "is_false")]
        mixed: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rule: Option<Arc<ManaRule>>,
    },
    /// `who` chooses something, for the rest of this effect and for the
    /// permanent that it is from: "choose a colour".
    Choose {
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        what: ChooseWhat,
        /// Different ones.
        #[serde(default = "one")]
        count: u32,
        /// `count` or more.
        #[serde(default, skip_serializing_if = "is_false")]
        or_more: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        random: bool,
        /// What was chosen before still counts as well.
        #[serde(default, skip_serializing_if = "is_false")]
        adds: bool,
        /// Nobody else gets to know it until [`Effect::RevealChoice`].
        #[serde(default, skip_serializing_if = "is_false")]
        secret: bool,
    },
    /// Everybody sees now what was chosen in secret for these.
    RevealChoice(Sel),
    /// Only inside of `as_enters`: how the permanent enters.
    Enter {
        #[serde(default)]
        tapped: bool,
        #[serde(default)]
        counters: Vec<(String, Value)>,
        #[serde(default, skip_serializing_if = "Attacking::is_no")]
        attacking: Attacking,
        /// It is put there instead.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instead: Option<Zone>,
        /// It enters attached to this, if it can be.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        attached_to: Option<Sel>,
    },
    /// This gets something as it enters or is turned face up: "it becomes your
    /// choice of a 3/3 creature or a 2/2 creature with flying". It is part of
    /// what others can copy (rule 707.2).
    SetCopiable(Vec<Modification>),
    /// Counters spells or abilities on the stack. `last` is where the spells
    /// went, and the permanents whose abilities they were.
    Counter(Sel),
    /// Counters a spell and puts it into this zone instead of the graveyard;
    /// a library means on top.
    CounterInto {
        what: Sel,
        zone: Zone,
    },
    CounterUnlessPays {
        what: Sel,
        cost: Costs,
    },
    CreateToken {
        token: String,
        #[serde(default = "value_one")]
        count: Value,
        #[serde(default = "sel_you")]
        who: Sel,
        #[serde(default)]
        tapped: bool,
        /// Already attacking (rule 508.4).
        #[serde(default)]
        attacking: Attacking,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        counters: Vec<(String, Value)>,
        /// What is different from the definition, such as the size of an X/X
        /// token. Part of what others can copy.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        except: Vec<Modification>,
        /// It enters attached to this. Without it, or if an Aura can't enchant
        /// it, there is no Aura (rule 303.4g).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        attached: Option<Sel>,
    },
    /// This player, or each owner, gains control of these permanents.
    /// `last` is what somebody else controlled before.
    GiveControl {
        what: Sel,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<Sel>,
        #[serde(default = "forever")]
        until: Duration,
    },
    /// All tokens that these effects create, at the same time.
    CreateTogether(Vec<Effect>),
    /// Creates tokens that are copies of a permanent (rule 707).
    CreateCopy {
        of: Sel,
        /// They enter with these.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        counters: Vec<(String, Value)>,
        #[serde(default = "value_one")]
        count: Value,
        #[serde(default = "sel_you")]
        who: Sel,
        #[serde(default)]
        tapped: bool,
        #[serde(default)]
        attacking: Attacking,
        /// "Except it has haste", and so on. Part of what others can copy.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        except: Vec<Modification>,
        /// It enters attached to this, as with `CreateToken`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        attached: Option<Sel>,
    },
    /// A permanent becomes a copy of another object (rule 707.2).
    BecomeCopy {
        #[serde(default = "sel_this")]
        what: Sel,
        of: Sel,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        except: Vec<Modification>,
        #[serde(default = "forever")]
        until: Duration,
    },
    /// Permanents, or cards in exile.
    TurnFaceUp(Sel),
    TurnFaceDown(Sel),
    /// "Turn it face down. It's a 2/2 Horror creature": what it is meanwhile,
    /// also for whatever copies it (rule 708.2).
    TurnFaceDownAs {
        what: Sel,
        looks: Vec<Modification>,
    },
    /// Puts cards onto the battlefield face down, under your control.
    Manifest {
        what: Sel,
        /// Who does it, if not you.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        who: Option<Sel>,
        /// They have ward {2}.
        #[serde(default)]
        cloak: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        tapped: bool,
    },
    /// Shuffles cards in exile that are face down, so that nobody knows which is which.
    ShufflePile(Sel),
    /// Manifest one of your top two cards, the other goes to the graveyard.
    ManifestDread,
    /// Exiles cards face down. Only these players may look at them, or nobody.
    ExileFaceDown {
        what: Sel,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seen_by: Option<Sel>,
        /// Whoever controls the permanent that exiled them may, too.
        #[serde(default, skip_serializing_if = "is_false")]
        by_controller: bool,
    },
    /// Copies cards outside the battlefield, for you to cast (rule 707.12).
    /// `last` are the copies. Those that are not cast now are gone.
    CopyCards {
        what: Sel,
        #[serde(default = "value_one")]
        count: Value,
        /// Puts the copies there instead. The original may be gone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        into: Option<Zone>,
    },
    /// Creates a copy of the card with this name, in exile.
    CopyNamed(String),
    /// These permanents become prepared, if they have a spell for it (rule 723.3a).
    Prepare(Sel),
    Unprepare(Sel),
    /// Unlocks or locks a door of each of these Rooms (rules 709.5f, 709.5g).
    ChangeDoor {
        what: Sel,
        how: DoorChange,
        /// Which one it is. Otherwise you choose.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        door: Option<Door>,
    },
    /// Copies a spell or ability on the stack (rule 707.10).
    CopySpell {
        /// Who gets the copies and chooses their new targets.
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        what: Sel,
        #[serde(default = "value_one")]
        count: Value,
        /// You may choose new targets for the copies.
        #[serde(default = "yes")]
        new_targets: bool,
        /// "Except the copy isn't legendary."
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        except: Vec<Modification>,
        /// One copy for each of these that the spell could target, which is
        /// then the only target of that copy.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        aimed_at: Option<Sel>,
    },
    /// Changes the targets of something on the stack, each to another legal one
    /// if there is any (rule 115.7a). You choose it.
    ChangeTargets {
        of: Sel,
        /// Only to one of these.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<Sel>,
        /// "The new target must be a creature."
        #[serde(default, skip_serializing_if = "Option::is_none")]
        only: Option<TargetKind>,
        /// "Change a target": only one of them (rule 115.7b).
        #[serde(default, skip_serializing_if = "is_false")]
        one: bool,
        /// "Reselect its target at random", which can be the same one again.
        #[serde(default, skip_serializing_if = "is_false")]
        random: bool,
    },
    /// Two players exchange control of these permanents or spells (rule
    /// 701.12b). `last` is what changed hands, nothing if that is impossible.
    ExchangeControl(Vec<Sel>),
    /// "Change the text of target spell or permanent by replacing all instances
    /// of one color word with another or one basic land type with another"
    /// (rule 612). Its controller chooses the two words.
    ChangeText {
        what: Sel,
        /// The kinds of words: `color`, `land_type` and `creature_type`.
        words: Vec<Topic>,
        /// The new word, if it is not a choice.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<String>,
        /// What the new word can't be.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        not: Vec<String>,
        #[serde(default = "forever")]
        until: Duration,
    },
    /// Two creatures exchange their text boxes (rule 612.5). The selectors are
    /// for both together.
    ExchangeText {
        what: Vec<Sel>,
        #[serde(default = "forever")]
        until: Duration,
    },
    /// Two creatures exchange their power (rule 701.12g). The selectors are for
    /// both together; without both of them nothing happens.
    ExchangePower {
        what: Vec<Sel>,
        #[serde(default)]
        until: Duration,
    },
    /// You may choose new targets for a spell or ability (rule 115.7d).
    NewTargets(Sel),
    /// `who` may cast these cards now, in any order. `last` is what was cast.
    Cast {
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        what: Sel,
        /// Without paying the mana cost; X is 0 (rule 107.3b).
        #[serde(default = "yes")]
        free: bool,
        /// Paid instead of the mana cost.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cost: Option<Costs>,
        /// What [`Condition::CastAs`] calls it.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        by: String,
        /// Only if the spell matches, whatever the card does: "if the
        /// resulting spell's mana value is less than 4".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spell: Option<Filter>,
        /// No more than so many of them.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        count: Option<Value>,
        /// "Spells with total mana value 10 or less."
        #[serde(default, skip_serializing_if = "Option::is_none")]
        total_mana_value: Option<Value>,
        /// "Casts it if able". If it is free, they can still refuse to pay mana
        /// for additional costs.
        #[serde(default, skip_serializing_if = "is_false")]
        must: bool,
        /// "Play" instead of "cast": also lands, if it is their turn and they
        /// can still play one (rule 305.3).
        #[serde(default, skip_serializing_if = "is_false")]
        play: bool,
        /// What was not cast is `rest` then, as after `pick`.
        #[serde(default, skip_serializing_if = "is_false")]
        rest: bool,
        /// If the spell would be put into a graveyard, it is exiled instead.
        #[serde(default, skip_serializing_if = "is_false")]
        exile_after: bool,
        /// With its back face up. Only double-faced cards can do that.
        #[serde(default, skip_serializing_if = "is_false")]
        transformed: bool,
        /// Only creature cards whose mana cost could be paid with the mana that
        /// was spent on this ability. They are cast face down as 2/2 creatures
        /// and turned face up right before they become tapped, assign or deal
        /// damage or are dealt damage.
        #[serde(default, skip_serializing_if = "is_false")]
        masked: bool,
        /// "And mana of any type can be spent to cast that spell."
        #[serde(default, skip_serializing_if = "is_no")]
        any_mana: AnyMana,
        /// Paid in addition to its other costs.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plus: Option<Costs>,
    },
    /// You may play these cards from where they are.
    MayPlay {
        what: Sel,
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        #[serde(default)]
        until: Duration,
        #[serde(default)]
        free: bool,
        /// Paid instead of the mana cost.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cost: Option<Costs>,
        /// Paid in addition: "a spell cast this way costs {2} more".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plus: Option<Costs>,
        /// What [`Condition::CastAs`] calls it.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        by: String,
        /// Not in the turn in which this happens.
        #[serde(default, skip_serializing_if = "is_false")]
        later: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        at_sorcery_speed: bool,
        /// Lands cannot be played.
        #[serde(default, skip_serializing_if = "is_false")]
        only_cast: bool,
        /// Only as a spell like this: "you may cast red spells from among them".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spell: Option<Filter>,
        /// Mana can be spent on it as though it were something else.
        #[serde(default, skip_serializing_if = "is_no")]
        any_mana: AnyMana,
        /// If the spell would be put into a graveyard, it is exiled instead.
        #[serde(default, skip_serializing_if = "is_false")]
        exile_after: bool,
        /// The same, but it goes to the bottom of its owner's library.
        #[serde(default, skip_serializing_if = "is_false")]
        bottom_after: bool,
        /// What the spells and lands get: "each land played this way enters
        /// tapped".
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        gives: Vec<Modification>,
        /// Not more than so many of them: "you may play one of those cards".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        count: Option<Value>,
        /// Only while this is true, whatever became of the source: "during any
        /// turn you attacked with a token, you may play that card".
        #[serde(default, rename = "if", skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
    },
    /// If this spell would be put into a graveyard, it is exiled instead.
    ExileAfter(Sel),
    /// The same, but it goes to the bottom of its owner's library.
    BottomAfter(Sel),
    /// These players put the cards in their graveyard in any order.
    ReorderGraveyard(Sel),
    /// "When you do, ...": an ability with its own targets that goes on the
    /// stack afterwards (rule 603.12). It remembers `last`.
    WhenYouDo(Body),
    /// Gives players poison counters.
    Poison {
        #[serde(default = "sel_you")]
        who: Sel,
        #[serde(default = "value_one")]
        count: Value,
    },
    /// Sets up a delayed trigger that happens once (rule 603.7). It remembers
    /// the targets and `last` of this effect. If it is about an object, that is
    /// `that` in it.
    Later {
        when: Trigger,
        #[serde(rename = "do")]
        effects: Vec<Effect>,
        /// It only waits for so long: "when that creature dies this turn".
        #[serde(default = "forever", skip_serializing_if = "is_forever")]
        until: Duration,
        /// Each time, and not only once: "whenever you attack this turn".
        #[serde(default, skip_serializing_if = "is_false")]
        every: bool,
        /// Once for everything that happens at the same time: "whenever one or
        /// more creatures you control deal combat damage to a player this turn".
        #[serde(default, skip_serializing_if = "is_false")]
        one_or_more: bool,
        /// "If" right after the event.
        #[serde(default, rename = "if", skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
        /// It has targets of its own, which are chosen when it triggers.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        targets: Vec<TargetSpec>,
        /// "Unless that player pays {2} before that": a special action.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unless: Option<Unless>,
    },
    /// Each of these players flips coins. `win` and `lose` happen for each flip.
    FlipCoins {
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        #[serde(flatten)]
        coins: Coins,
    },
    RollDice {
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        #[serde(flatten)]
        dice: Dice,
    },
    /// The next time these players roll dice this turn, they roll one more, and
    /// you choose one of those rolls to ignore.
    ExtraDie(Sel),
    /// You may roll any number of the results that are stored on these again.
    RerollStored(Sel),
    /// Players get energy, experience or other counters.
    GetCounters {
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        kind: String,
        #[serde(default = "value_one")]
        count: Value,
    },
    /// They lose them, all if there is no `count`, and of every kind if there is
    /// no `kind`.
    LoseCounters {
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        count: Option<Value>,
    },
    Proliferate,
    /// From one permanent onto another (rule 122.5). Every kind if there is no
    /// `kind`, and all of them if there is no `count`.
    MoveCounters {
        from: Sel,
        to: Sel,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        count: Option<Value>,
        /// Or fewer, if the controller likes.
        #[serde(default, skip_serializing_if = "is_false")]
        up_to: bool,
    },
    /// Twice as many of this kind, or of every kind.
    DoubleCounters {
        on: Sel,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
    },
    PutCounters {
        /// Players get them, too.
        on: Sel,
        /// "chosen" is the kind that was chosen, or that `for_each_kind` is at.
        kind: String,
        #[serde(default = "value_one")]
        count: Value,
    },
    RemoveCounters {
        from: Sel,
        /// The controller picks them if left out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
        #[serde(default = "value_one")]
        count: Value,
        /// Or fewer, if the controller likes.
        #[serde(default, skip_serializing_if = "is_false")]
        up_to: bool,
    },
    /// The same once for each kind of counter on these permanents and players,
    /// which is the kind "chosen" in it.
    ForEachKind {
        #[serde(default = "sel_nobody", skip_serializing_if = "is_nobody")]
        on: Sel,
        /// For each kind that the trigger is about: "one of each of those kinds
        /// of counters".
        #[serde(default, skip_serializing_if = "is_false")]
        those: bool,
        #[serde(rename = "do")]
        effects: Vec<Effect>,
    },
    RemoveAllCounters {
        from: Sel,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
    },
    /// Counters of the same kinds and numbers as `of` has or had on it.
    PutCountersOf {
        of: Sel,
        on: Sel,
    },
    /// The counters that were divided among the targets of this entry.
    CountersDivided {
        targets: usize,
        kind: String,
    },
    /// You say how many of these counters go to each of these permanents, without
    /// targets. All of them have to go somewhere.
    /// `from` deals so much damage divided among these as `by` chooses while it
    /// resolves.
    DamageShared {
        #[serde(default = "sel_this", skip_serializing_if = "is_this")]
        from: Sel,
        amount: Value,
        among: Sel,
        #[serde(default = "sel_you")]
        by: Sel,
    },
    DistributeCounters {
        among: Sel,
        kind: String,
        #[serde(default = "value_one")]
        count: Value,
    },
    Modify {
        what: Sel,
        gives: Vec<Modification>,
        #[serde(default)]
        until: Duration,
    },
    /// They are not "suspected" any more, and lose what they got together with
    /// that word.
    Unmark {
        what: Sel,
        word: String,
    },
    /// "Double the value of X" of these spells or abilities on the stack.
    DoubleX(Sel),
    /// You choose anew what each of these attackers attacks: "you may reselect
    /// which player or permanent target attacking creature is attacking". With
    /// `players` only which player. With `to` nobody chooses: they attack that
    /// player now.
    Reselect {
        what: Sel,
        #[serde(default, skip_serializing_if = "is_false")]
        players: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<Sel>,
    },
    /// "Double the power of ...": each of them gets as much as it has now, all
    /// at the same time (rule 701.10). `times` 3 means three times as much.
    MultiplyPt {
        what: Sel,
        #[serde(default, skip_serializing_if = "is_false")]
        power: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        toughness: bool,
        #[serde(default = "value_two", skip_serializing_if = "is_two")]
        times: Value,
        #[serde(default)]
        until: Duration,
    },
    /// Each selected player sacrifices permanents of their choice.
    Sacrifice {
        #[serde(default = "sel_you")]
        who: Sel,
        what: Filter,
        #[serde(default = "value_one")]
        count: Value,
        /// As many as they like, instead of `count`.
        #[serde(default, skip_serializing_if = "is_false")]
        any_number: bool,
        /// Only these, where "you" is you and not the player who sacrifices.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        among: Option<Sel>,
    },
    SacrificeObjects(Sel),
    /// "Its controller sacrifices it", whoever that is.
    ControllerSacrifices(Sel),
    /// Search your library, then shuffle.
    Search {
        /// Who searches their own library and gets the cards.
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        what: Filter,
        to: Zone,
        #[serde(default = "value_one")]
        count: Value,
        #[serde(default)]
        tapped: bool,
    },
    Scry(Value),
    Surveil(Value),
    /// These players do it, one after the other.
    TheyScry {
        who: Sel,
        #[serde(default = "value_one")]
        count: Value,
        #[serde(default, skip_serializing_if = "is_false")]
        surveil: bool,
    },
    Fight(Sel, Sel),
    /// Each of these creatures fights a different one of those, all at the
    /// same time. Who has no opponent left doesn't fight.
    FightEach {
        each: Sel,
        different: Sel,
    },
    /// These attackers become blocked, by nothing.
    BecomeBlocked(Sel),
    Attach {
        what: Sel,
        to: Sel,
    },
    /// These stay on the battlefield, attached to nothing (rule 701.3d).
    Unattach(Sel),
    /// Pairs two creatures of yours for as long as both remain that (rule 702.95).
    Pair {
        #[serde(default = "sel_this")]
        what: Sel,
        with: Sel,
    },
    /// This card in exile is encoded on a permanent (rule 702.99b), which is its
    /// `host` from now on.
    Encode {
        what: Sel,
        on: Sel,
    },
    /// Whether `who` pays this cost while the effect happens (rule 118.12):
    /// "you may pay {2}. If you do, ..." has `then`, "... unless you pay {2}"
    /// has `else`. In them, `that_player` is who was asked.
    Pay {
        #[serde(default = "sel_you")]
        who: Sel,
        cost: Costs,
        /// The whole cost this many times.
        #[serde(default = "value_one")]
        times: Value,
        #[serde(default)]
        then: Vec<Effect>,
        #[serde(default, rename = "else")]
        otherwise: Vec<Effect>,
    },
    /// "You may", or `who` may. In the effects, `that_player` is somebody else
    /// who was asked.
    May {
        #[serde(default = "sel_you")]
        who: Sel,
        #[serde(rename = "do")]
        effects: Vec<Effect>,
        #[serde(default)]
        otherwise: Vec<Effect>,
        /// A villainous choice (rule 701.55): this or `otherwise`, and also what
        /// is impossible can be chosen.
        #[serde(default, skip_serializing_if = "is_false")]
        villainous: bool,
    },
    If {
        #[serde(rename = "is")]
        condition: Condition,
        then: Vec<Effect>,
        #[serde(default, rename = "else")]
        otherwise: Vec<Effect>,
    },
    /// Tells others that these permanents did something that has a name, such
    /// as "evolves" or "exploits". See [`Trigger::Does`].
    Does {
        #[serde(default = "sel_this", skip_serializing_if = "is_this")]
        what: Sel,
        /// These players did it, and `what` is what they did it to.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        who: Option<Sel>,
        word: String,
        /// How much of it: "that much" for what triggers.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        amount: Option<Value>,
        /// What a permanent does it to: "exploits" which creature.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<Sel>,
    },
    /// These players lose all their unspent mana.
    LoseMana(Sel),
    /// The same, and you add the mana that they lost.
    TakeMana(Sel),
    /// This remembers what a copy of this is now, for
    /// [`Modification::BecomeNoted`].
    NoteCopy(Sel),
    /// This remembers how much mana of which type was spent on this spell or
    /// ability, for [`ManaOf::Noted`].
    NoteMana,
    /// These players activate a mana ability of each matching permanent they
    /// control, if they can.
    UseManaOf {
        who: Sel,
        what: Filter,
    },
    /// A keyword action, such as "bolster 2" (rule 701). See `actions.json`.
    Action(Box<NamedAction>),
    /// A player chooses among some cards or permanents without targeting them.
    Pick(PickSome),
    /// Of the two piles that are `last` and `rest`, one becomes `last` and the
    /// other `rest`.
    /// These are the two piles: the first is `last` afterwards and the second `rest`.
    Piles([Sel; 2]),
    ChoosePile {
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        /// Which piles are face down for that player.
        #[serde(default, skip_serializing_if = "FaceDownPiles::none")]
        face_down: FaceDownPiles,
    },
    /// You see these cards, which are `last` then.
    LookAt(Sel),
    /// Everyone sees them.
    Reveal(Sel),
    /// Their owners discard these cards.
    DiscardCards(Sel),
    /// The effects happen for one of these after the other. In them, it is
    /// `that` or `that_player`. Players do it in turn order.
    ForEach {
        of: Sel,
        /// The players who control these objects choose which one is next, the
        /// active player first (rules 701.44d, 701.50c).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        in_chosen_order: bool,
        /// You choose which one is next among those of the same player, who is one
        /// of them too, the active player first (rule 608.2f).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        in_your_order: bool,
        /// For players: each of them is "you" in it, as in "its controller
        /// manifests dread".
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        as_them: bool,
        #[serde(rename = "do")]
        effects: Vec<Effect>,
    },
    /// The effects happen so many times, one time after the other.
    Repeat {
        #[serde(default = "value_one")]
        times: Value,
        #[serde(rename = "do")]
        effects: Vec<Effect>,
    },
    /// The effect remembers this word until the next one, and
    /// `{"chose": WORD}` asks for it: whether anybody did something.
    Note(String),
    /// Adds this much to what [`Value::AddedUp`] knows for "that player", or for
    /// you: "the total amount of mana paid this way".
    AddUp(Value),
    /// "Repeat this process": everything in the innermost `repeat` happens
    /// once more.
    Again,
    /// Everybody votes, you first and then in turn order (rule 701.38). What
    /// comes next sees the votes: `votes`, `voters`, `most_voted`...
    Vote {
        #[serde(rename = "for")]
        what: VoteFor,
        /// Each of these players chooses, once and for themselves: it is not a
        /// vote, but the rest sees it in the same way.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        choosers: Option<Sel>,
        /// Nobody knows the other votes until all of them are there.
        #[serde(default, skip_serializing_if = "is_false")]
        secret: bool,
        /// They may vote for nothing: "for up to one creature".
        #[serde(default, skip_serializing_if = "is_false")]
        optional: bool,
    },
    /// The next time it would be destroyed this turn, it is not (rule 701.19).
    Regenerate(Sel),
    LoseGame(Sel),
    WinGame,
    /// Nobody wins or loses.
    DrawGame,
    /// Prevents the next damage this turn.
    PreventDamage {
        to: Sel,
        amount: Value,
    },
    PreventAllCombatDamage,
    /// The same as the ability `change_damage`, for a while.
    ChangeDamage {
        how: Box<DamageChange>,
        #[serde(default)]
        until: Duration,
        /// Only the next time that such damage would be dealt.
        #[serde(default, skip_serializing_if = "is_false")]
        next: bool,
        /// Only the next so much of it is prevented.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        amount: Option<Value>,
    },
    ExtraTurn(Sel),
    /// The same, and these effects happen as that turn begins: "during that
    /// turn, damage can't be prevented".
    ExtraTurnWith {
        #[serde(default = "sel_you")]
        who: Sel,
        begins: Vec<Effect>,
    },
    /// "You control target player during that player's next turn" (rule 724).
    ControlPlayer {
        /// Another player does.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Sel>,
        who: Sel,
        during: Reign,
        /// Which spell or ability has to be resolving, if that is the time.
        /// Otherwise it is this one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spell: Option<Sel>,
        /// "After that turn, that player takes an extra turn."
        #[serde(default, skip_serializing_if = "is_false")]
        extra_turn: bool,
    },
    /// These players skip their next turn.
    SkipTurn(Sel),
    /// From now on the turns go round the other way.
    ReverseTurnOrder,
    /// They skip this step the next time. `begin_combat` stands for the phase.
    SkipStep {
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        step: Step,
        /// "This turn": not a later one.
        #[serde(default, skip_serializing_if = "is_false")]
        this_turn: bool,
    },
    /// "During your next untap step, as you untap your permanents, ..."
    AsYouUntap(Vec<Effect>),
    /// More phases after this one, in this order (rule 500.8).
    ExtraPhases(Vec<Phase>),
    /// An extra combat phase, and what triggers at the beginning of it.
    ExtraCombat {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        begins: Vec<Effect>,
        /// "Only land creatures can attack during that combat phase."
        #[serde(default, skip_serializing_if = "Option::is_none")]
        only: Option<Filter>,
        /// Not after this phase but after the first combat phase of this turn.
        /// If that is over, there is no extra one.
        #[serde(default, skip_serializing_if = "is_false")]
        after_first: bool,
        /// The same with the second main phase of this turn. Behind the combat
        /// phase comes another main phase then.
        #[serde(default, skip_serializing_if = "is_false")]
        after_second_main: bool,
    },
    /// "End the turn" (rule 725).
    End(Ending),
    /// This step again, after the current step or after the current phase.
    ExtraSteps {
        step: Step,
        #[serde(default = "value_one", skip_serializing_if = "is_one")]
        count: Value,
        #[serde(default, skip_serializing_if = "is_false")]
        after_phase: bool,
    },
    /// What these players can and can't do for a while.
    RulesFor {
        #[serde(default = "sel_you")]
        who: Sel,
        rules: Vec<PlayerRule>,
        #[serde(default)]
        until: Duration,
    },
    /// They gain or lose as much as it takes (rule 119.5).
    SetLife {
        #[serde(default = "sel_you")]
        who: Sel,
        to: Value,
    },
    /// Two players exchange their life totals.
    ExchangeLife(Sel, Sel),
    /// A player's life total becomes the power or toughness of a permanent, and
    /// that becomes the life total (rule 701.12g).
    ExchangeLifeWith {
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        what: Sel,
        #[serde(default, skip_serializing_if = "is_false")]
        toughness: bool,
    },
    /// The monarch, the initiative or the city's blessing.
    GainTitle {
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        title: Title,
    },
    /// Goes on in a dungeon or begins one (rule 701.49).
    Venture {
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        /// Begins this one, as with "venture into Undercity". It is a subtype
        /// of the dungeon, which cannot be entered in another way.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        into: Option<String>,
    },
    /// The Ring tempts these players (rule 701.54). `last` is the Ring-bearer.
    TheRingTempts(Sel),
    /// Their speed increases by 1 (rule 702.179).
    SpeedUp(Sel),
    /// Their speed decreases by 1, but not below 1.
    SlowDown(Sel),
    /// These players open Attractions (rule 701.51). They roll to visit them with
    /// [`Dice::visit`].
    OpenAttraction {
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        #[serde(default = "value_one")]
        count: Value,
    },
    /// You may put a sticker on one of these (rule 123.3).
    PutSticker(Box<PutSticker>),
    /// This permanent remembers these objects, for [`Filter::Noted`].
    NoteObjects(Sel),
    /// From now on these cards count as exiled with another object, such as the
    /// token that got the other half of a linked ability.
    ExiledWith {
        what: Sel,
        with: Sel,
    },
    /// It becomes day or night (rule 732).
    SetTime(DayTime),
    /// An emblem with these abilities, which work from the command zone (rule 114).
    Emblem {
        #[serde(default = "sel_you", skip_serializing_if = "is_you")]
        who: Sel,
        abilities: Vec<Arc<Ability>>,
        /// What it says, in the author's own words.
        #[serde(default)]
        text: String,
        /// Not an emblem, but an effect that ends: "until end of turn, if you
        /// would put counters on a creature, put one more on it instead".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        until: Option<Duration>,
    },
    /// Runs a script registered with [`crate::CardDb::register_script`].
    Script(String),
}

impl CardDef {
    /// Its abilities, and those that its keywords from the table stand for.
    pub(crate) fn all_abilities(&self) -> impl Iterator<Item = &Arc<Ability>> {
        let stickers = self.stickers.iter().flat_map(|s| &s.abilities);
        let on_stickers = stickers.flat_map(|a| &a.gives).filter_map(|m| match m {
            Modification::AddAbility(a) => Some(a),
            _ => None,
        });
        let own = self.abilities.iter().chain(self.keywords.iter().flat_map(|k| match k {
            Keyword::Named(k) => k.abilities(),
            _ => &[],
        }));
        own.chain(on_stickers)
    }
    /// What it is found by: the `id`, or else the name.
    pub fn key(&self) -> &str {
        self.id.as_deref().unwrap_or(&self.name)
    }
    pub fn is(&self, t: CardType) -> bool {
        self.types.contains(&t)
    }
    /// Its types for people, such as `Legendary Creature - Goblin Warrior`.
    pub fn type_line(&self) -> String {
        let mut left: Vec<String> = self.supertypes.iter().map(|t| format!("{t:?}")).collect();
        left.extend(self.types.iter().map(|t| format!("{t:?}")));
        match self.subtypes.is_empty() {
            true => left.join(" "),
            false => format!("{} - {}", left.join(" "), self.subtypes.join(" ")),
        }
    }
    /// The numbers in its corner for people: `3/3`, `loyalty 4`, `defense 5`, or nothing.
    pub fn stats(&self) -> String {
        match (self.power, self.toughness, self.loyalty.or(self.defense)) {
            (Some(p), Some(t), _) => format!("{p}/{t}"),
            (_, _, Some(n)) if self.defense.is_some() => format!("defense {n}"),
            (_, _, Some(n)) => format!("loyalty {n}"),
            _ => String::new(),
        }
    }
    /// Whether it enchants permanents, players or cards.
    pub fn is_aura(&self) -> bool {
        self.enchant.is_some() || self.enchant_player.is_some() || self.enchant_card.is_some()
    }
    pub fn is_permanent(&self) -> bool {
        let never = [
            CardType::Instant,
            CardType::Sorcery,
            CardType::Dungeon,
            CardType::Conspiracy,
        ];
        !never.iter().any(|t| self.is(*t))
    }

    /// Checks mistakes that the JSON shape alone does not catch.
    pub fn validate(&self) -> Result<(), String> {
        let bad = |m: &str| Err(format!("{}: {m}", self.key()));
        let halves = self.layout.is_joined();
        let faces = match self.layout {
            Layout::Normal | Layout::Melded => 0,
            _ if halves => 2,
            _ => 1,
        };
        if self.faces.len() != faces {
            return Err(format!("{}: this layout needs {faces} faces", self.key()));
        }
        if self.faces.iter().any(|f| f.layout != Layout::Normal) {
            return bad("a face has a layout of its own");
        }
        // The Aura side of a card with bestow isn't among its faces.
        let bestow = |k: &Keyword| matches!(k, Keyword::Named(k) if k.name == "bestow");
        let sides = faces.max(self.keywords.iter().any(bestow) as usize);
        if self.ways.iter().any(|w| w.side as usize > sides) {
            return bad("a way to cast it uses a face that does not exist");
        }
        if halves {
            if !self.types.is_empty() || self.cost.is_some() {
                return bad("write everything but the name into the two `faces`");
            }
        } else {
            self.validate_face()?;
        }
        let shared = |f: &CardDef| (f.types.clone(), f.subtypes.clone(), f.supertypes.clone());
        if (self.layout == Layout::Melded) != (self.melds.len() == 2 && self.token) {
            return bad("`melds` has the names of two cards, and only for the layout `melded`, which is a `token`");
        }
        if self.layout == Layout::Room && shared(&self.faces[0]) != shared(&self.faces[1]) {
            return bad("the doors of a Room have the same types");
        }
        match self.layout {
            Layout::Prototype => Ok(()), // Takes the rest from the card.
            Layout::Flip => CardDef {
                cost: self.cost.clone(),
                ..self.faces[0].clone()
            }
            .validate_face(),
            _ => self.faces.iter().try_for_each(CardDef::validate_face),
        }
    }

    fn validate_face(&self) -> Result<(), String> {
        let bad = |m: String| Err(format!("{}: {m}", self.key()));
        if self.name.is_empty() {
            return Err("a card has no name".into());
        }
        if let Some(sheet) = &self.stickers {
            return match self.token && self.types.is_empty() {
                true => sheet.validate().or_else(bad),
                false => bad("a sheet of stickers is a `token` without types".into()),
            };
        }
        if self.types.is_empty() {
            return bad("has no card type".into());
        }
        if self.is(CardType::Creature) && (self.power.is_none() || self.toughness.is_none()) {
            return bad("is a creature without power and toughness".into());
        }
        // The other side of a card, which has no mana cost, can keep the counters.
        if self.is(CardType::Planeswalker) && self.loyalty.is_none() && self.cost.is_some() {
            return bad("is a planeswalker without loyalty".into());
        }
        if self.is(CardType::Battle) != self.defense.is_some() {
            return bad("battles need `defense`, and nothing else has it".into());
        }
        if self.is_permanent() && self.spell.is_some() {
            return bad("is a permanent, so it cannot have a `spell` part".into());
        }
        let conspiracy = self.is(CardType::Conspiracy);
        if self.beginning.is_some() && !conspiracy {
            return bad("only conspiracies have a `beginning`".into());
        }
        if self.is_attraction() == self.lights.is_empty() {
            return bad("Attractions need `lights`, and nothing else has them".into());
        }
        if !self.lights.iter().flatten().all(|n| (1..=6).contains(n)) {
            return bad("only the numbers 1 to 6 can be lit up".into());
        }
        if conspiracy && (self.cost.is_some() || self.spell.is_some()) {
            return bad("is a conspiracy, so it has no cost and no `spell` part".into());
        }
        let dungeon = self.is(CardType::Dungeon);
        if dungeon == self.rooms.is_empty() {
            return bad("`rooms` and the dungeon type must be used together".into());
        }
        for (i, r) in self.rooms.iter().enumerate() {
            if r.next.iter().any(|n| *n <= i || *n >= self.rooms.len()) {
                return bad(format!("{} leads to a room that is not below it", r.name));
            }
            if self.rooms[..i].iter().any(|o| o.name == r.name)
                || i > 0 && self.rooms.iter().all(|o| !o.next.contains(&i))
            {
                return bad(format!("{} is there twice, or nothing leads to it", r.name));
            }
            r.body.validate().or_else(bad)?;
        }
        let cast = self.is(CardType::Instant) || self.is(CardType::Sorcery);
        if cast && self.spell.is_none() {
            return bad("is an instant or sorcery without a `spell` part".into());
        }
        if self.subtypes.iter().any(|s| s == "Aura") != self.is_aura() {
            return bad(
                "`enchant` (or `enchant_player`, `enchant_card`) and the Aura subtype must be used together".into(),
            );
        }
        if self.cost.is_none() && self.colors.is_none() && !self.token && !self.is(CardType::Land) && !dungeon {
            return bad("has no mana cost; if that is right, write down its `colors`".into());
        }
        for w in &self.ways {
            let then = Body {
                effects: w.then.clone(),
                ..Body::default()
            };
            then.validate().or_else(bad)?;
        }
        let ways = self.ways.iter().filter_map(|w| w.spell.as_ref());
        let abilities = self.abilities.iter().filter_map(|a| match &**a {
            Ability::In { ability, .. } => ability.body(),
            a => a.body(),
        });
        let entering = self.abilities.iter().filter_map(|a| match &**a {
            Ability::AsEnters(effects)
            | Ability::AsTurnedFaceUp(effects)
            | Ability::AsTransforms(effects)
            | Ability::AsAttached(effects)
            | Ability::AsAttacks(effects)
            | Ability::AsDrawn { effects, .. }
            | Ability::OpeningHand { effects, .. }
            | Ability::InsteadOfDying { effects, .. }
            | Ability::InsteadOfDestroying { effects, .. }
            | Ability::InsteadOfUntapping { effects, .. }
            | Ability::AsResolves(effects) => Some(effects),
            _ => None,
        });
        let instead = self.abilities.iter().filter_map(|a| match &**a {
            Ability::RulesFor { rules, .. } => Some(rules.iter()),
            _ => None,
        });
        let instead = instead.flatten().filter_map(|r| match r {
            PlayerRule::InsteadOfDraw(i) => Some(&i.effects),
            PlayerRule::MayDo { effects, .. }
            | PlayerRule::MaySkipStep { effects, .. }
            | PlayerRule::MaySkipTurn { effects } => Some(effects),
            PlayerRule::InsteadOfLosing(i) => Some(&i.effects),
            PlayerRule::InsteadOfNoLife(effects) => Some(effects),
            PlayerRule::MayPlay(m) => Some(&m.then),
            _ => None,
        });
        for effects in entering.chain(instead) {
            let body = Body {
                effects: effects.clone(),
                ..Body::default()
            };
            body.validate().or_else(bad)?;
        }
        for body in self.spell.iter().chain(ways).chain(abilities) {
            body.validate().or_else(bad)?;
        }
        Ok(())
    }
}

impl Body {
    /// The parts that make up a spell or ability with these modes, in order.
    pub fn parts(&self, modes: &[usize]) -> Vec<Option<usize>> {
        let common = self.modes.is_empty() || !self.targets.is_empty() || !self.effects.is_empty();
        let first = common.then_some(None);
        let spliced = (0..self.spliced.len()).map(|n| Some(self.modes.len() + n));
        let modes = modes.iter().map(|m| Some(*m));
        first.into_iter().chain(modes).chain(spliced).collect()
    }

    /// Targets and effects of one part: a mode, or what is outside of them.
    pub fn part(&self, mode: Option<usize>) -> (&[TargetSpec], &[Effect]) {
        match mode {
            Some(m) => {
                let mode = self.modes.iter().chain(&self.spliced).nth(m);
                mode.map_or((&[], &[]), |m| (&m.targets, &m.effects))
            }
            None => (&self.targets, &self.effects),
        }
    }

    fn validate(&self) -> Result<(), String> {
        if let (false, Value::N(n), false) = (self.modes.is_empty(), &self.choose, self.repeat) {
            if *n <= 0 || *n as usize > self.modes.len() {
                return Err("`choose` does not fit the number of modes".into());
            }
        }
        for p in std::iter::once(None).chain((0..self.modes.len()).map(Some)) {
            let (targets, effects) = self.part(p);
            let wrong = |t: &TargetSpec| matches!((&t.min, &t.max), (Value::N(a), Value::N(b)) if a > b || *b == 0);
            if targets.iter().any(wrong) {
                return Err("a target has `min` above `max`".into());
            }
            // Every `target` index must exist. Looking at the serialised debug
            // form keeps this independent of how deeply effects nest.
            let mut own = effects.to_vec();
            check_inner(&mut own)?;
            let text = format!("{own:?}").replace("DamageDivided(", "Target(");
            let text = text.replace("PreventDivided(", "Target(");
            for piece in text.split("Target(").skip(1) {
                let n: usize = piece.split(')').next().unwrap_or("").parse().unwrap_or(0);
                if n >= targets.len() {
                    return Err(format!("uses target {n}, but only {} are defined", targets.len()));
                }
            }
        }
        Ok(())
    }
}

/// Checks the bodies of "when you do" abilities, which have their own targets,
/// and empties them.
fn check_inner(effects: &mut [Effect]) -> Result<(), String> {
    for e in effects {
        match e {
            Effect::WhenYouDo(b) => {
                b.validate()?;
                *b = Body::default();
            }
            Effect::AddMana { rule, .. } => {
                if let Some(b) = rule.take().and_then(|r| r.when_spent.clone()) {
                    b.validate()?;
                }
            }
            Effect::May { effects, otherwise, .. }
            | Effect::Pay {
                then: effects,
                otherwise,
                ..
            }
            | Effect::If {
                then: effects,
                otherwise,
                ..
            } => {
                check_inner(effects)?;
                check_inner(otherwise)?;
            }
            Effect::FlipCoins { coins, .. } => {
                check_inner(&mut coins.win)?;
                check_inner(&mut coins.lose)?;
            }
            Effect::RollDice { dice, .. } => {
                for r in &mut dice.results {
                    check_inner(&mut r.effects)?;
                }
            }
            Effect::Later { effects, targets, .. } => {
                let own = Body {
                    targets: std::mem::take(targets),
                    effects: std::mem::take(effects),
                    ..Body::default()
                };
                if own.targets.is_empty() {
                    // It uses those of this effect.
                    *effects = own.effects;
                    check_inner(effects)?;
                } else {
                    own.validate()?;
                }
            }
            Effect::ForEach { effects, .. } | Effect::Repeat { effects, .. } | Effect::CreateTogether(effects) => {
                check_inner(effects)?
            }
            Effect::Emblem { abilities, .. } => {
                for a in std::mem::take(abilities) {
                    a.body().map_or(Ok(()), Body::validate)?;
                }
            }
            // A granted ability has its own targets too.
            Effect::Modify { gives, .. }
            | Effect::BecomeCopy { except: gives, .. }
            | Effect::TurnFaceDownAs { looks: gives, .. }
            | Effect::CreateToken { except: gives, .. }
            | Effect::PutOntoBattlefield {
                face_down: Some(gives), ..
            }
            | Effect::CreateCopy { except: gives, .. } => {
                for g in gives.iter() {
                    let Modification::AddAbility(a) = g else { continue };
                    a.body().map_or(Ok(()), Body::validate)?;
                }
                gives.retain(|g| !matches!(g, Modification::AddAbility(_)));
            }
            _ => {}
        }
    }
    Ok(())
}

/// The five basic land types and the mana they give (rule 305.6).
pub const BASIC_LAND_TYPES: [(&str, Color); 5] = [
    ("Plains", Color::W),
    ("Island", Color::U),
    ("Swamp", Color::B),
    ("Mountain", Color::R),
    ("Forest", Color::G),
];
