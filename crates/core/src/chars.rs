//! What objects are, and the filters that test it. The layers are in `layers.rs`.

use crate::card::*;
use crate::cast::CastInfo;
use crate::effects::EffectCtx;
use crate::elsewhere::Guise;
use crate::game::{Game, Object};
use crate::history::Past;
use crate::keywords::NamedKeyword;
use crate::layers::is_defining;
use crate::mana::ManaCost;
use crate::subtypes::subtype_of;
use crate::types::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

/// What an object is right now, after all continuous effects.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Characteristics {
    pub name: String,
    pub controller: PlayerId,
    /// Of the printed cost (rule 202.3).
    pub mana_value: u32,
    pub colors: BTreeSet<Color>,
    pub types: BTreeSet<CardType>,
    pub supertypes: BTreeSet<Supertype>,
    pub subtypes: BTreeSet<String>,
    /// It has every creature type, on top of `subtypes` (rule 702.73).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub every_creature_type: bool,
    /// It also has all names of nonlegendary creature cards.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub every_creature_name: bool,
    /// Only creatures and Vehicles have one.
    pub power: Option<i32>,
    pub toughness: Option<i32>,
    /// Before anything was added to it or switched (rule 208.4b).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_power: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_toughness: Option<i32>,
    /// Such as flying. Those with a number or a cost are objects.
    pub keywords: Vec<Keyword>,
    /// All others, as in the definition of the card.
    pub abilities: Vec<Arc<Ability>>,
    /// Which of the `abilities` something else gave it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) given: Vec<(usize, Giver)>,
    /// What it can't or must do, such as attack.
    pub restrictions: BTreeSet<Restriction>,
    /// How many creatures it can block beyond the first.
    #[serde(default)]
    pub extra_blocks: u32,
    /// How many loyalty abilities more than usual can be activated each turn.
    pub more_loyalty: u32,
    /// See [`Modification::MoreUses`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) more_uses: Vec<(String, Option<u32>)>,
    /// Each blocker has to match all of these.
    #[serde(default)]
    pub blocked_only_by: Vec<Filter>,
    /// What it blocks has to match all of these.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks_only: Vec<Filter>,
    /// How many counters of a kind it can have at most.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub max_counters: Vec<(String, u32)>,
    /// What it is attached to has to match all of these.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attached_only_to: Vec<Filter>,
    /// What it must do in combat, and other limits.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub combat: Vec<CombatDuty>,
    /// How much greater its power counts as when it crews.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub crew_power: i32,
    /// The same when it saddles.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub saddle_power: i32,
    /// How many times as great it counts when it crews, or stations. 0 is once.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub crew_times: i32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub station_times: i32,
    /// What others say about how it enters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) enters: Vec<(EntersWith, Option<ObjectId>)>,
    /// Words such as "saddled" and "monstrous".
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub marks: BTreeSet<String>,
    /// What it can be attached to if it is an Aura.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enchant: Option<Filter>,
    /// What can't target it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub untargetable: Vec<Ban>,
    /// What can't be attached to it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repels: Vec<Repelled>,
    /// Keywords that nothing can give it.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) cant_have: BTreeSet<String>,
    /// It has abilities that are not listed above, such as other ways to cast it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) more_abilities: bool,
    /// There is an {X} in its mana cost.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub x_in_cost: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_adventure: bool,
}

/// A rule for a creature in combat, and what says so.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CombatDuty {
    pub rule: CombatRule,
    pub you: PlayerId,
    pub source: ObjectId,
}

/// What can't target a permanent, and what says so.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ban {
    pub rule: Untargetable,
    pub you: PlayerId,
    pub source: ObjectId,
}

/// What can't be attached to a permanent, and what says so.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Repelled {
    pub what: Filter,
    pub you: PlayerId,
    pub source: ObjectId,
}

fn is_zero(n: &i32) -> bool {
    *n == 0
}

/// What gave an ability to an object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Giver {
    /// A static ability of this object.
    Object(ObjectId),
    /// The effect with this timestamp.
    Effect(u64),
}

impl Characteristics {
    pub(crate) fn printed(def: &CardDef) -> Self {
        let mut c = Characteristics {
            name: def.name.clone(),
            controller: PlayerId(0),
            more_abilities: def.has_more_abilities(),
            x_in_cost: def.cost.as_ref().is_some_and(|c| c.x > 0),
            has_adventure: def.layout == Layout::Adventure,
            mana_value: (def.mana_value).unwrap_or_else(|| def.cost.as_ref().map_or(0, |c| c.mana_value())),
            colors: match &def.colors {
                Some(c) => c.iter().copied().collect(),
                None => def.cost.iter().flat_map(|c| c.colors()).collect(),
            },
            types: def.types.iter().copied().collect(),
            supertypes: def.supertypes.iter().copied().collect(),
            subtypes: def.subtypes.iter().cloned().collect(),
            every_creature_type: false,
            every_creature_name: false,
            cant_have: BTreeSet::new(),
            enchant: def.enchant.clone(),
            untargetable: vec![],
            repels: vec![],
            power: def.power,
            toughness: def.toughness,
            base_power: def.power,
            base_toughness: def.toughness,
            keywords: def.keywords.clone(),
            abilities: def.abilities.clone(),
            given: vec![],
            restrictions: BTreeSet::new(),
            extra_blocks: 0,
            more_loyalty: 0,
            more_uses: vec![],
            blocked_only_by: vec![],
            blocks_only: vec![],
            attached_only_to: vec![],
            max_counters: vec![],
            combat: vec![],
            crew_power: 0,
            saddle_power: 0,
            crew_times: 0,
            station_times: 0,
            enters: vec![],
            marks: BTreeSet::new(),
        };
        // Rule 310.12b.
        if c.subtypes.contains("Siege") {
            c.keywords.extend(crate::keywords::plain_keyword("siege"));
        }
        let kws: Vec<_> = c.keywords.iter().flat_map(keyword_abilities).collect();
        c.abilities.extend(kws);
        for (i, room) in def.rooms.iter().enumerate() {
            let t = Triggered::new(Trigger::EntersRoom(i), room.body.clone());
            c.abilities.push(Arc::new(t.into()));
        }
        // Colours and types that an ability defines are there in every zone.
        // Power and toughness can change all the time, so the layers do those.
        for a in def.all_abilities() {
            let Ability::Static(s) = &**a else { continue };
            for m in s.gives.iter().filter(|_| is_defining(s)) {
                if !matches!(m, Modification::DefinePt(..)) {
                    c.modify(m, PlayerId(0), [None, None]);
                }
            }
        }
        c
    }
    pub fn is(&self, t: CardType) -> bool {
        self.types.contains(&t)
    }
    pub fn is_creature(&self) -> bool {
        self.is(CardType::Creature)
    }
    /// Whether it has this creature type, land type or other subtype.
    pub fn is_a(&self, subtype: &str) -> bool {
        self.subtypes.contains(subtype) || (self.every_creature_type && subtype_of(subtype) == CardType::Creature)
    }
    /// The number of the last chapter of a Saga.
    pub(crate) fn last_chapter(&self) -> Option<u32> {
        let numbers = |a: &Arc<Ability>| match &**a {
            Ability::Triggered(t) => t.when.chapters().iter().max().copied(),
            _ => None,
        };
        let all = self.abilities.iter().filter_map(numbers);
        all.max().filter(|_| self.is_a("Saga"))
    }
    pub fn has(&self, k: &Keyword) -> bool {
        self.keywords.contains(k)
    }
    /// Whether it has the keyword with this name, whatever its number or cost.
    /// What a keyword that comes with a number, a cost or a filter says.
    pub(crate) fn named<'b>(&'b self, name: &'b str) -> impl Iterator<Item = &'b NamedKeyword> {
        self.keywords.iter().filter_map(move |k| match k {
            Keyword::Named(k) if k.name == name => Some(&**k),
            _ => None,
        })
    }
    pub fn has_named(&self, name: &str) -> bool {
        self.keywords.iter().any(|k| k.name() == name)
    }
    pub fn restricted(&self, r: Restriction) -> bool {
        self.restrictions.contains(&r)
    }
    pub fn is_goaded(&self) -> bool {
        self.combat.iter().any(|d| d.rule == CombatRule::Goaded)
    }
    pub fn pow(&self) -> i32 {
        self.power.unwrap_or(0)
    }
    pub fn tough(&self) -> i32 {
        self.toughness.unwrap_or(0)
    }
    /// How much damage is lethal to it.
    pub(crate) fn takes_to_die(&self) -> i32 {
        match self.restricted(Restriction::LethalByPower) {
            // It has to be dealt some damage.
            true => self.pow().max(1),
            false => self.tough(),
        }
    }

    /// Its total toxic value (rule 702.164b).
    pub fn toxic(&self) -> u32 {
        let values = self.keywords.iter().map(|k| match k {
            Keyword::Toxic(n) => *n,
            _ => 0,
        });
        values.sum()
    }
    /// The combat damage that it assigns (rule 510.1a).
    pub fn combat_damage(&self) -> i32 {
        if self.restricted(Restriction::NoCombatDamage) {
            0
        } else if self.restricted(Restriction::DamageByToughness) {
            self.tough()
        } else if self.restricted(Restriction::DamageByAbsolutePower) {
            self.pow().abs()
        } else {
            self.pow()
        }
    }
}

/// The abilities that a keyword stands for.
pub(crate) fn keyword_abilities(k: &Keyword) -> Vec<Arc<Ability>> {
    match k {
        Keyword::Named(k) => k.abilities().to_vec(),
        k => Vec::from_iter(keyword_ability(k)),
    }
}

fn keyword_ability(k: &Keyword) -> Option<Arc<Ability>> {
    let your_creature = Filter::All(vec![Filter::Type(CardType::Creature), Filter::Controller(Who::You)]);
    let a = match k {
        Keyword::Prowess => Ability::from(Triggered::new(
            Trigger::CastsSpell {
                who: Who::You,
                what: Filter::Not(Box::new(Filter::Type(CardType::Creature))),
                targets: None,
                copies: false,
            },
            Body {
                effects: vec![Effect::Modify {
                    what: Sel::This,
                    gives: vec![Modification::AddPt(Value::N(1), Value::N(1))],
                    until: Duration::EndOfTurn,
                }],
                ..Default::default()
            },
        )),
        Keyword::Ward(cost) => Ability::from(Triggered::new(
            Trigger::BecomesTarget {
                what: Filter::This,
                by: Who::Opponent,
                of: Filter::Any,
                player: None,
                spells: false,
            },
            Body {
                effects: vec![Effect::CounterUnlessPays {
                    what: Sel::That,
                    cost: cost.clone(),
                }],
                ..Default::default()
            },
        )),
        Keyword::Equip(cost) => Ability::Activated(Box::new(Activated {
            cost: cost.0.clone(),
            body: Body {
                targets: vec![TargetSpec::one(TargetKind::Permanent(your_creature))],
                effects: vec![Effect::Attach {
                    what: Sel::This,
                    to: Sel::Target(0),
                }],
                ..Default::default()
            },
            sorcery_speed: true,
            called: k.name().into(),
            ..Default::default()
        })),
        Keyword::Crew(n) | Keyword::Saddle(n) => {
            let crew = matches!(k, Keyword::Crew(_));
            let gives = if crew {
                vec![
                    Modification::AddType(CardType::Artifact),
                    Modification::AddType(CardType::Creature),
                ]
            } else {
                vec![Modification::Mark("saddled".into())]
            };
            Ability::Activated(Box::new(Activated {
                cost: vec![Cost::TapOthers {
                    what: Filter::All(vec![Filter::Type(CardType::Creature), Filter::Other]),
                    count: Value::N(1),
                    power: Some(Value::N(*n as i32)),
                }],
                body: Body {
                    effects: vec![
                        Effect::Modify {
                            what: Sel::This,
                            gives,
                            until: Duration::EndOfTurn,
                        },
                        Effect::Does {
                            what: Sel::This,
                            who: None,
                            word: if crew { "crewed" } else { "saddled" }.into(),
                            amount: None,
                            to: None,
                        },
                    ],
                    ..Default::default()
                },
                sorcery_speed: !crew,
                called: k.name().into(),
                ..Default::default()
            }))
        }
        Keyword::Cycling(cost) => Ability::Activated(Box::new(Activated {
            cost: cost.0.iter().cloned().chain([Cost::DiscardThis]).collect(),
            body: Body {
                effects: vec![Effect::Draw {
                    who: Sel::You,
                    count: Value::N(1),
                }],
                ..Default::default()
            },
            from: Zone::Hand,
            cycling: true,
            ..Default::default()
        })),
        _ => return None,
    };
    Some(Arc::new(a))
}

pub(crate) fn basic_land_ability(c: Color) -> Arc<Ability> {
    static CELL: OnceLock<Vec<Arc<Ability>>> = OnceLock::new();
    CELL.get_or_init(|| {
        Color::ALL
            .into_iter()
            .map(|c| {
                Arc::new(Ability::Activated(Box::new(Activated {
                    cost: vec![Cost::Tap],
                    body: Body {
                        effects: vec![Effect::AddMana {
                            who: Sel::You,
                            of: None,
                            mana: vec![format!("{{{c:?}}}").parse::<ManaCost>().unwrap()],
                            times: Value::N(1),
                            mixed: false,
                            rule: None,
                        }],
                        ..Default::default()
                    },
                    ..Default::default()
                })))
            })
            .collect()
    })[c as usize]
        .clone()
}

/// Shared, so that views, last known information and copies of a game are cheap.
pub(crate) type CharMap = BTreeMap<ObjectId, Arc<Characteristics>>;

/// A continuous effect from a resolved spell or ability.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FloatingEffect {
    pub timestamp: u64,
    pub source: ObjectId,
    pub controller: PlayerId,
    /// Fixed when the effect starts (rule 611.2c).
    pub objects: Vec<ObjectId>,
    /// Set instead for effects that change no characteristics, such as
    /// "creatures can't block": they also reach later objects (rule 611.2c).
    pub matching: Option<Filter>,
    pub gives: Vec<Modification>,
    /// Instead of all that: rules for these players.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub players: Vec<PlayerId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<PlayerRule>,
    /// What the effect knows, if its rules do something later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ctx: Option<Arc<EffectCtx>>,
    pub until: Duration,
    /// The turn it began.
    pub since: u32,
}

/// Where a filter or value is read from: who "you" are and what "this" is.
#[derive(Clone, Copy, Debug)]
pub struct Pov<'a> {
    pub you: PlayerId,
    pub source: Option<ObjectId>,
    /// What the spell or ability knows, if there is one.
    pub ctx: Option<&'a EffectCtx>,
}

impl Pov<'_> {
    pub fn new(you: PlayerId, source: ObjectId) -> Self {
        Pov {
            you,
            source: Some(source),
            ctx: None,
        }
    }
}

/// Reads the game through a particular set of characteristics.
#[derive(Clone, Copy)]
pub(crate) struct Look<'a> {
    pub g: &'a Game,
    pub map: &'a CharMap,
    /// What happened in another turn, when that is asked for instead of this one.
    pub past: Option<&'a [Arc<Past>]>,
    /// The event that is looked back at.
    pub then: Option<&'a Past>,
    /// What is not as printed outside the battlefield.
    pub beside: &'a CharMap,
    /// A card that is looked at as a spell.
    pub guise: Option<Guise<'a>>,
    /// A spell that is on its way, with what is announced so far.
    pub being_cast: Option<&'a EffectCtx>,
    /// It is about sources of damage.
    pub dealing: bool,
}

/// An object that was looked up, to ask several things about it.
#[derive(Clone, Copy)]
pub(crate) struct Found<'a> {
    pub id: ObjectId,
    pub c: &'a Characteristics,
    pub o: &'a Object,
    /// Whether the characteristics are from [`Look::map`], so that they say who controls it.
    pub here: bool,
}

impl<'a> Look<'a> {
    pub fn new(g: &'a Game, map: &'a CharMap) -> Self {
        Look {
            g,
            map,
            past: None,
            then: None,
            beside: &g.defined,
            guise: None,
            being_cast: None,
            dealing: false,
        }
    }

    /// Current characteristics, or last known information (rule 608.2h).
    pub fn chars(&self, id: ObjectId) -> Option<&'a Characteristics> {
        if let Some(c) = self.map.get(&id) {
            return Some(&**c);
        }
        if let Some(g) = self.guise.filter(|g| g.id == id) {
            return Some(g.chars);
        }
        if let Some(o) = self.g.objects.get(&id) {
            return Some(self.beside.get(&id).unwrap_or(self.g.db.base_of(o)));
        }
        self.g.lki.get(&id).map(|l| &*l.chars)
    }

    pub fn shared_chars(&self, id: ObjectId) -> Option<Arc<Characteristics>> {
        if let Some(c) = self.map.get(&id) {
            return Some(c.clone());
        }
        match self.g.objects.get(&id) {
            Some(o) => Some(self.beside.get(&id).unwrap_or(self.g.db.base_of(o)).clone()),
            None => self.g.lki.get(&id).map(|l| l.chars.clone()),
        }
    }

    pub fn object(&self, id: ObjectId) -> Option<&'a Object> {
        self.g
            .objects
            .get(&id)
            .or_else(|| self.g.lki.get(&id).map(|l| &l.object))
    }

    /// What is attached to it, or was as it left.
    pub(crate) fn attached_to(&self, id: ObjectId) -> Vec<ObjectId> {
        match self.g.lki.get(&id) {
            Some(l) if !self.g.battlefield.contains(&id) => l.attached.clone(),
            _ => {
                let on_it = |a: &&ObjectId| self.g.objects[*a].attached_to == Some(id);
                self.g.battlefield.iter().filter(on_it).copied().collect()
            }
        }
    }

    /// Controller; for cards outside the battlefield and stack, the owner.
    pub fn controller(&self, id: ObjectId) -> Option<PlayerId> {
        if let Some(c) = self.map.get(&id) {
            return Some(c.controller);
        }
        if let Some(i) = self.g.stack.iter().find(|i| i.id == id) {
            return Some(i.controller);
        }
        if let Some(g) = self.as_spell(id) {
            return Some(g.you);
        }
        if let Some(o) = self.g.objects.get(&id) {
            return Some(o.controller);
        }
        if let Some(l) = self.g.lki.get(&id) {
            return Some(l.chars.controller);
        }
        // An ability that was countered.
        self.g.past.iter().find(|i| i.id == id).map(|i| i.controller)
    }

    /// Whether this is what the object turned into as it left the battlefield.
    fn has_become(&self, was: Option<ObjectId>, id: ObjectId) -> bool {
        let gone = was.and_then(|w| self.g.lki.get(&w));
        gone.is_some_and(|l| l.object.zone == Zone::Battlefield && l.became == Some(id))
    }

    /// The attacks of this combat that an object can be part of. For what has
    /// left the battlefield it is how it was then (rule 603.10a).
    fn fights(&self, id: ObjectId) -> impl Iterator<Item = &'a crate::combat::Attacker> {
        let gone = !self.g.objects.contains_key(&id);
        let of = move |x: &'a crate::combat::Combat| if gone { x.gone.iter() } else { x.attackers.iter() };
        self.g.combat.iter().flat_map(of)
    }

    /// What fought with this attacker as `gone` left the battlefield, for what
    /// is about the ones it fought with: "each creature blocking it".
    fn fought(&self, gone: ObjectId, attacker: ObjectId) -> Option<&'a crate::combat::Attacker> {
        let combat = self.g.combat.as_ref().filter(|_| !self.g.objects.contains_key(&gone))?;
        combat.gone.iter().rfind(|a| a.id == attacker)
    }

    fn attacks(&self, id: ObjectId) -> impl Iterator<Item = &'a crate::combat::Attacker> {
        self.fights(id).filter(move |a| a.id == id)
    }

    pub fn matches(&self, id: ObjectId, f: &Filter, pov: Pov) -> bool {
        let here = self.map.get(&id).map(|c| &**c);
        let (Some(c), Some(o)) = (here.or_else(|| self.chars(id)), self.object(id)) else {
            // An ability on the stack is no object of its own, but it has targets.
            return match f {
                Filter::All(all) => all.iter().all(|f| self.matches(id, f, pov)),
                Filter::AnyOf(all) => all.iter().any(|f| self.matches(id, f, pov)),
                Filter::SingleTarget | Filter::WithTargets | Filter::TargetsOnly(_) | Filter::Targets(_) => {
                    self.on_stack(id).is_some_and(|i| self.is_like(i, f, pov))
                }
                _ => false,
            };
        };
        let here = here.is_some();
        self.fits(Found { id, c, o, here }, f, pov)
    }

    /// The same for an object that was looked up already.
    pub(crate) fn fits(&self, it: Found, f: &Filter, pov: Pov) -> bool {
        let Found { id, c, o, here } = it;
        let controller = || if here { Some(c.controller) } else { self.controller(id) };
        match f {
            Filter::Any => true,
            Filter::This => pov.source == Some(id),
            // "When this dies, return another card": the card that this became
            // in the graveyard is no other one.
            Filter::Other => pov.source != Some(id) && (here || !self.has_become(pov.source, id)),
            Filter::Host => pov.source.and_then(|s| self.object(s)).and_then(|s| s.attached_to) == Some(id),
            Filter::Giver => pov.ctx.and_then(|c| c.giver) == Some(id),
            Filter::Type(t) => c.types.contains(t),
            Filter::Supertype(t) => c.supertypes.contains(t),
            Filter::Subtype(s) => c.is_a(s),
            Filter::Color(_) if self.dealing && c.restricted(Restriction::ColorlessDamage) => false,
            Filter::Colorless if self.dealing && c.restricted(Restriction::ColorlessDamage) => true,
            Filter::Color(x) => c.colors.contains(x),
            Filter::Colorless => c.colors.is_empty(),
            Filter::NoAbilities => c.keywords.is_empty() && c.abilities.is_empty() && !c.more_abilities,
            Filter::XInCost => c.x_in_cost,
            Filter::HasAdventure => c.has_adventure,
            Filter::Keyword(k) => c.keywords.contains(k),
            Filter::HasKeyword(name) => {
                // Landcycling and the like are cycling, too (rule 702.29f).
                let cycling = |a: &Arc<Ability>| matches!(&**a, Ability::Activated(a) if a.cycling);
                // Some stand on the card as a cost: kicker, awaken.
                let card = || self.g.db.card(o.shown().map_or(o.face(), |c| c.card));
                c.has_named(name)
                    || name == "cycling" && c.abilities.iter().any(cycling)
                    || card().has_cost_called(name)
            }
            Filter::Token => o.token,
            Filter::Tapped => o.tapped,
            Filter::Attacking => self.attacks(id).next().is_some(),
            Filter::Blocking => self.fights(id).any(|a| a.blockers.contains(&id)),
            Filter::Unblocked => {
                self.g.combat.as_ref().is_some_and(|x| x.blocks_declared) && self.attacks(id).any(|a| !a.blocked)
            }
            Filter::Blocked => self.attacks(id).any(|a| a.blocked),
            Filter::Blocks(s) => {
                let of = self.simple_objects(s, pov);
                (self.fights(id)).any(|a| a.blockers.contains(&id) && of.contains(&a.id))
                    || of
                        .iter()
                        .any(|a| self.fought(*a, *a).is_some_and(|a| a.blockers.contains(&id)))
            }
            Filter::BlockedBy(s) => {
                let by = self.simple_objects(s, pov);
                (self.attacks(id)).any(|a| a.blockers.iter().any(|b| by.contains(b)))
                    || by
                        .iter()
                        .any(|b| self.fought(*b, id).is_some_and(|a| a.blockers.contains(b)))
            }
            Filter::BandedWith(s) => {
                let with = self.simple_objects(s, pov);
                let band = self.attacks(id).find_map(|a| a.band);
                let mut all = self.g.combat.iter().flat_map(|c| &c.attackers);
                band.is_some() && all.any(|a| a.band == band && a.id != id && with.contains(&a.id))
            }
            Filter::Controller(w) => controller().is_some_and(|p| w.is(p, pov.you)),
            Filter::Owner(w) => w.is(o.owner, pov.you),
            Filter::ControlledBy(s) => controller().is_some_and(|p| self.simple_players(s, pov).contains(&p)),
            Filter::AttackingPlayer(s) | Filter::AttackingNear(s) => {
                let near = matches!(f, Filter::AttackingNear(_));
                let who = self.simple_players(s, pov);
                (self.attacks(id)).any(|a| {
                    let near = near && self.is_player_or_walker(a.defender);
                    who.contains(&a.defending) && (near || a.defender.player().is_some())
                })
            }
            Filter::AttackingA(f) => {
                let mut what = self.attacks(id).filter_map(|a| a.defender.object());
                what.any(|o| self.matches(o, f, pov))
            }
            Filter::ProtectedBy(s) => {
                let who = self.simple_players(s, pov);
                c.is(CardType::Battle) && o.protector.is_some_and(|p| who.contains(&p))
            }
            Filter::OwnedBy(s) => self.simple_players(s, pov).contains(&o.owner),
            // A permanent that is not a creature has no power, whatever is
            // printed on it (rule 208.3).
            Filter::PowerAtLeast(n) => self.power(o, c).is_some_and(|p| p >= self.simple_value(n, pov)),
            Filter::PowerAtMost(n) => self.power(o, c).is_some_and(|p| p <= self.simple_value(n, pov)),
            Filter::ToughnessAtMost(n) => self.toughness(o, c).is_some_and(|p| p <= self.simple_value(n, pov)),
            // Something without a power has none that could be greater.
            Filter::MoreToughnessThanPower => self.power(o, c).is_some() && self.toughness(o, c) > self.power(o, c),
            Filter::MoreThanBasePower => c.base_power.is_some() && self.power(o, c) > c.base_power,
            Filter::BasePower(n) => self.power(o, c).is_some() && c.base_power == Some(*n),
            Filter::BaseToughness(n) => self.toughness(o, c).is_some() && c.base_toughness == Some(*n),
            Filter::Odd(of) => match of {
                Quality::Power => self.power(o, c),
                Quality::Toughness => self.toughness(o, c),
                _ => Some(self.mana_value(id) as i32),
            }
            .is_some_and(|n| n % 2 != 0),
            // Basic land types mean a mana ability in every zone (rule 305.6).
            Filter::HasActivated => {
                let basic = |t: &(&str, Color)| c.subtypes.contains(t.0);
                c.is(CardType::Land) && BASIC_LAND_TYPES.iter().any(basic)
                    || c.abilities.iter().any(|a| matches!(**a, Ability::Activated(_)))
            }
            Filter::ActivatedAtLeast(n) => {
                let basic = BASIC_LAND_TYPES.iter().filter(|t| c.subtypes.contains(t.0));
                let basic = if c.is(CardType::Land) { basic.count() } else { 0 };
                let its = c.abilities.iter().filter(|a| matches!(***a, Ability::Activated(_)));
                basic + its.count() >= *n as usize
            }
            Filter::HasTapAbility => {
                let basic = |t: &(&str, Color)| c.subtypes.contains(t.0);
                let taps = |a: &Activated| a.cost.contains(&Cost::Tap);
                c.is(CardType::Land) && BASIC_LAND_TYPES.iter().any(basic)
                    || c.abilities
                        .iter()
                        .any(|a| matches!(&**a, Ability::Activated(a) if taps(a)))
            }
            Filter::HasManaAbility => {
                let basic = |t: &(&str, Color)| c.subtypes.contains(t.0);
                c.is(CardType::Land) && BASIC_LAND_TYPES.iter().any(basic)
                    || c.abilities.iter().any(|a| match &**a {
                        Ability::Activated(a) => a.is_mana_ability(),
                        Ability::Triggered(t) => t.is_mana_ability(),
                        _ => false,
                    })
            }
            Filter::HasOtherAbility => c.abilities.iter().any(|a| AbilityKind::ActivatedNotMana.is(a)),
            Filter::CouldAttack => self.g.turn_start.able_to_attack.contains(&id),
            Filter::CouldBeTargetOf(s) => {
                let of = self.simple_objects(s, pov).into_iter();
                of.filter_map(|x| self.on_stack(x))
                    .any(|i| self.could_aim_at(i, Target::Object(id)))
            }
            Filter::RepeatsManaSymbol => {
                let card = self.g.db.card(o.face());
                let halves: Vec<&ManaCost> = match card.layout.is_joined() {
                    true if o.face().side() == 0 => card.faces.iter().filter_map(|f| f.cost.as_ref()).collect(),
                    _ => card.cost.iter().collect(),
                };
                ManaCost::repeats(&halves)
            }
            Filter::ManaCosts(these) => {
                let cost = &self.g.db.card(o.face()).cost;
                cost.as_ref().is_some_and(|c| these.contains(c))
            }
            Filter::Where(is) => {
                let of_its_own = || EffectCtx::new(pov.source.unwrap_or(id), pov.you);
                let ctx = pov.ctx.cloned().unwrap_or_else(of_its_own);
                self.condition(is, &ctx.whose(Target::Object(id)))
            }
            Filter::OddAsChosen(_) => self.fits(it, &self.settled_filter(f, pov), pov),
            Filter::ManaValueAtLeast(n) => self.mana_value(id) as i32 >= self.simple_value(n, pov),
            Filter::ManaValueAtMost(n) => self.mana_value(id) as i32 <= self.simple_value(n, pov),
            Filter::Named(n) => {
                c.name.split(" // ").any(|name| name == n) || c.every_creature_name && self.g.db.is_common(n)
            }
            Filter::HasCounter(k) => o.counters.get(k).is_some_and(|n| *n > 0),
            Filter::FaceDown => o.face_down.is_some() || self.guise.is_some_and(|g| g.id == id && g.hidden),
            Filter::CardType(t) => self.g.db.card(o.card.on_side(o.side)).is(*t),
            Filter::HasLockedDoor => !self.g.doors(id, false).is_empty(),
            Filter::DoubleFaced => self.g.db.is_double_faced(o.card),
            Filter::Transformed => {
                let back = o.side == 1 && self.g.db.is_double_faced(o.card);
                back && o.face_down.is_none() && o.below().next().is_none()
            }
            Filter::Marked(word) => c.marks.contains(word),
            Filter::Chosen(topic) => self.fits(it, &self.chosen_filter(*topic, pov), pov),
            Filter::ControlledByPlayer(p) => controller() == Some(*p),
            Filter::InZone(z) => o.zone == *z,
            Filter::ExiledWithThis => {
                let by_it = o.zone == Zone::Exile && o.exiled_by.is_some() && o.exiled_by == pov.source;
                by_it && self.g.is_linked(&o.exiled_through, pov.ctx)
            }
            Filter::ExiledBy(w) => o.zone == Zone::Exile && o.exiled_for.is_some_and(|p| w.is(p, pov.you)),
            Filter::HasCounters => o.counters.values().any(|n| *n > 0),
            Filter::Goaded => c.is_goaded(),
            Filter::HadToAttack => self.attacks(id).any(|a| a.had_to),
            Filter::HasDealtDamage => o.dealt_damage,
            Filter::HasDealtCombatDamage => o.dealt_combat_damage,
            Filter::RingBearer => {
                let of = controller().map(|p| self.g.player(p).status.ring_bearer);
                of == Some(Some(id))
            }
            Filter::Commander => o.commander.is_some(),
            Filter::Is(s) => {
                let these = self.simple_objects(s, pov);
                // The card in the graveyard is still "the creature that died".
                let became = |old: &ObjectId| self.g.lki.get(old).is_some_and(|l| l.became == Some(id));
                these.contains(&id) || o.zone != Zone::Battlefield && these.iter().any(became)
            }
            Filter::OnBattlefield => o.zone == Zone::Battlefield && self.g.objects.contains_key(&id),
            Filter::NewlyControlled => o.sick,
            Filter::SummoningSick => o.sick && c.is_creature() && !c.has(&Keyword::Haste),
            Filter::CastFrom(zones) => {
                let from = match self.as_spell(id) {
                    Some(_) => Some(o.zone),
                    None => o.cast.from,
                };
                from.is_some_and(|z| zones.contains(&z))
            }
            Filter::MayBeCast(by) => self.g.permissions.iter().any(|x| x.object == id && x.by == *by),
            Filter::CastAsNumber(n) => self.cast_as_number(id) == Some(*n),
            Filter::BeganUntapped => self.g.turn_start.untapped.contains(&id),
            Filter::WasExiledWithThis => o.was_exiled_by.is_some() && o.was_exiled_by == pov.source,
            Filter::CreatedWithThis => o.created_by.is_some() && o.created_by == pov.source,
            Filter::Was(s) => {
                let became = |old: ObjectId| {
                    let next = |old: &ObjectId| self.g.lki.get(old).and_then(|l| l.became);
                    std::iter::successors(Some(old), next).any(|x| x == id)
                };
                self.simple_objects(s, pov).into_iter().any(became)
            }
            Filter::HasEnchant(f) => c.enchant.as_ref() == Some(&**f),
            Filter::Drafted { with, by } => self.is_drafted(o, c, *by, pov.you, with),
            Filter::CouldProduce(t) => self.could_produce(id).contains(t),
            Filter::FirstEachTurn(f) => self.fits(it, f, pov) && self.first_each_turn(id, f),
            Filter::SingleTarget
            | Filter::WithTargets
            | Filter::TargetsOnly(_)
            | Filter::Targets(_)
            | Filter::ActivatedAbility
            | Filter::TriggeredAbility
            | Filter::AbilityCalled(_) => self.on_stack(id).is_some_and(|i| self.is_like(i, f, pov)),
            Filter::CastAs(way) => self.cast_info(o).way == *way,
            Filter::Modal => self.cast_info(o).modes > 0,
            Filter::Paid(name) => {
                // A kicked spell can have a kicker that something gave it.
                let info = self.cast_info(o);
                info.times_paid(name) > 0 || name == "kicker" && info.times_paid("sticker kicker") > 0
            }
            Filter::Shares { what, with, another } => {
                let mut with = self.simple_objects(with, pov).into_iter();
                with.any(|other| !(*another && other == id) && self.share(id, other, *what))
            }
            Filter::HasAttached(f) => self.attached_to(id).iter().any(|a| self.matches(*a, f, pov)),
            Filter::AttachedTo(s) => {
                let to = o.attached_to;
                to.is_some_and(|to| self.simple_objects(s, pov).contains(&to))
                    || o.on_player.is_some_and(|p| self.simple_players(s, pov).contains(&p))
            }
            Filter::CouldEnchant(s) => {
                let mut hosts = self.simple_objects(s, pov).into_iter();
                // What is gone counts as it last was.
                let gone = |to: ObjectId| {
                    let enchant = self.g.db.card(o.face()).enchant.as_ref();
                    let fits = |f: &Filter| self.matches(to, f, Pov::new(pov.you, id)) && !self.repels(to, id);
                    !self.g.objects.contains_key(&to) && enchant.is_some_and(fits)
                };
                hosts.any(|to| self.g.can_enchant(id, pov.you, to) || gone(to))
            }
            Filter::EnchantableBy(s) => {
                let mut auras = self.simple_objects(s, pov).into_iter();
                auras.any(|a| {
                    let on = |o: &Object| self.g.db.card(o.face()).subtypes.iter().any(|s| s == "Equipment");
                    match self.object(a).is_some_and(on) {
                        true if self.g.cache.contains_key(&a) => self.g.can_hold(id, a),
                        // It is only about to enter.
                        true => c.is_creature() && !self.repels(id, a),
                        false => self.g.can_enchant(a, pov.you, id),
                    }
                })
            }
            Filter::Paired => o.paired_with.is_some(),
            Filter::Stickered(kind) => self.is_stickered(o, *kind),
            Filter::Noted => {
                let by = pov.source.and_then(|s| self.object(s));
                by.is_some_and(|by| by.noted.contains(&id))
            }
            Filter::AttachedToOwn => {
                let mine = |id| self.controller(id);
                o.attached_to.is_some_and(|to| mine(to) == mine(id))
            }
            Filter::Keeps(_) => true,
            Filter::Under {
                what,
                at_least,
                directly,
            } => {
                let yard = &self.g.player(o.owner).graveyard;
                let Some(at) = yard.iter().position(|x| *x == id) else {
                    return false;
                };
                let mut above = yard[at + 1..].iter().map(|x| self.matches(*x, what, pov));
                match directly {
                    true => above.next() == Some(true),
                    false => above.filter(|is| *is).count() >= *at_least as usize,
                }
            }
            Filter::OutsideIdentity => self.outside_identity(pov.you).iter().any(|x| c.colors.contains(x)),
            Filter::ThisTurn(t) => {
                // A card that was put into a graveyard is a new object there, and so
                // is the permanent that a spell became.
                let went = matches!(**t, Trigger::Moves { .. } | Trigger::CastsSpell { .. });
                let is_now = |old: ObjectId| {
                    let was = self.g.lki.get(&old);
                    was.is_some_and(|l| l.became == Some(id) || l.others.contains(&id))
                };
                self.happened(t, pov)
                    .filter_map(|a| a.that)
                    .any(|that| that == id || went && is_now(that))
            }
            Filter::All(v) => v.iter().all(|f| self.fits(it, f, pov)),
            Filter::AnyOf(v) => v.iter().any(|f| self.fits(it, f, pov)),
            Filter::Not(f) => !self.fits(it, f, pov),
        }
    }

    /// How a spell or permanent was cast, also while it is still being cast.
    pub(crate) fn cast_info(&self, o: &'a Object) -> &'a CastInfo {
        if let Some(c) = self.being_cast.filter(|c| c.source == o.id) {
            return &c.cast;
        }
        let item = self.g.stack.iter().find(|i| i.is_spell() && i.id == o.id);
        item.map_or(&o.cast, |i| &i.ctx.cast)
    }

    fn power(&self, o: &Object, c: &Characteristics) -> Option<i32> {
        c.power.filter(|_| c.is_creature() || o.zone != Zone::Battlefield)
    }
    fn toughness(&self, o: &Object, c: &Characteristics) -> Option<i32> {
        c.toughness.filter(|_| c.is_creature() || o.zone != Zone::Battlefield)
    }

    /// Mana value; on the stack, X counts as its chosen value (rule 202.3e).
    pub fn mana_value(&self, id: ObjectId) -> u32 {
        let base = self.chars(id).map_or(0, |c| c.mana_value);
        let spells = self.g.stack.iter().chain(&self.g.past).filter(|i| i.is_spell());
        let x = { spells }.find(|i| i.id == id).map_or(0, |i| {
            let face = self.object(id).map(|o| self.g.db.card(o.face()));
            face.and_then(|f| f.cost.as_ref()).map_or(0, |c| c.x * i.ctx.x)
        });
        base + x + self.guise.filter(|g| g.id == id).map_or(0, |g| g.more)
    }
}
