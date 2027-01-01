//! What a player can pay for, compared with trying out everything in the order
//! of rules 601.2g and 601.2h: first any mana abilities, then all costs.
//!
//! `PAY_CASES` sets how many random boards are tried, `PAY_SEED` the first one
//! and `PAY_SHOWN` how many mistakes are shown, each made as small as possible.

use crate::table::*;
use rules_core::*;
use serde_json::{json, Value as Json};
use std::collections::HashSet;

const COLORS: [&str; 6] = ["W", "U", "B", "R", "G", "C"];
const U: u8 = 1;
const BLACK: u8 = 2;
const G: u8 = 4;
const COLORLESS: u8 = 5;

/// What an object can do, and what it is.
#[derive(Clone, Default)]
struct Kind {
    name: &'static str,
    artifact: bool,
    creature: bool,
    color: Option<u8>,
    snow: bool,
    in_hand: bool,
    counters: u8,
    makes: Vec<Makes>,
}

/// A mana ability. The amounts are lists of types of mana.
#[derive(Clone, Default)]
struct Makes {
    tap: bool,
    leave: bool,
    life: i32,
    harm: i32,
    counter: bool,
    /// Another creature or artifact that is sacrificed, or a creature that is tapped.
    give: Option<&'static str>,
    tap_creature: bool,
    creatures_only: bool,
    /// The mana can't pay generic costs.
    not_generic: bool,
    /// Mana that it costs.
    price: Option<Symbol>,
    adds: Vec<Vec<u8>>,
}

/// One mana in a pool.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Mana {
    color: u8,
    snow: bool,
    creatures_only: bool,
    not_generic: bool,
}

fn one(colors: &[u8]) -> Vec<Vec<u8>> {
    colors.iter().map(|c| vec![*c]).collect()
}

fn kinds() -> Vec<Kind> {
    let tap = |adds| Makes {
        tap: true,
        adds,
        ..Makes::default()
    };
    let land = |name, makes| Kind {
        name,
        makes,
        ..Kind::default()
    };
    let artifact = |name, makes| Kind {
        name,
        artifact: true,
        makes,
        ..Kind::default()
    };
    let costs = |price, makes| Makes {
        price: Some(price),
        ..makes
    };
    let sacrifice = |what, adds| Makes {
        give: Some(what),
        adds,
        ..Makes::default()
    };
    vec![
        land("Woods", vec![tap(one(&[G]))]),
        Kind {
            snow: true,
            ..land("Drift", vec![tap(one(&[U, G]))])
        },
        land(
            "Reef",
            vec![
                tap(one(&[COLORLESS])),
                Makes {
                    harm: 1,
                    ..tap(one(&[BLACK, G]))
                },
            ],
        ),
        land(
            "Den",
            vec![Makes {
                creatures_only: true,
                ..tap(vec![vec![G, G], vec![U, BLACK]])
            }],
        ),
        artifact("Ring", vec![tap(vec![vec![COLORLESS; 2]])]),
        artifact("Altar", vec![sacrifice("creature", vec![vec![COLORLESS; 2]])]),
        artifact("Mill", vec![sacrifice("artifact", one(&[U]))]),
        artifact(
            "Drum",
            vec![Makes {
                tap_creature: true,
                ..tap(one(&[G, U]))
            }],
        ),
        artifact(
            "Petal",
            vec![Makes {
                leave: true,
                ..tap(one(&[G, U, BLACK]))
            }],
        ),
        artifact(
            "Well",
            vec![Makes {
                life: 2,
                adds: one(&[BLACK]),
                ..Makes::default()
            }],
        ),
        Kind {
            counters: 2,
            ..artifact(
                "Vase",
                vec![Makes {
                    counter: true,
                    adds: one(&[U, BLACK]),
                    ..Makes::default()
                }],
            )
        },
        Kind {
            in_hand: true,
            creature: true,
            ..land(
                "Ape",
                vec![Makes {
                    leave: true,
                    adds: one(&[BLACK]),
                    ..Makes::default()
                }],
            )
        },
        Kind {
            creature: true,
            color: Some(G),
            ..land("Elf", vec![tap(one(&[G]))])
        },
        Kind {
            creature: true,
            color: Some(U),
            ..land("Fish", vec![])
        },
        Kind {
            creature: true,
            ..artifact("Golem", vec![])
        },
        // A Signet, which is a land here, so that nothing sacrifices it.
        land("Signet", vec![costs(Symbol::Any, tap(vec![vec![U, BLACK]]))]),
        land(
            "Graven Ruins",
            vec![
                tap(one(&[COLORLESS])),
                costs(
                    Symbol::Either(U, BLACK),
                    tap(vec![vec![U, U], vec![U, BLACK], vec![BLACK, BLACK]]),
                ),
            ],
        ),
        // Coloured mana, only for symbols.
        land(
            "Spring",
            vec![Makes {
                not_generic: true,
                ..tap(vec![vec![U, BLACK, G]])
            }],
        ),
        land(
            "Brook",
            vec![Makes {
                not_generic: true,
                ..tap(one(&[G, U]))
            }],
        ),
        land(
            "Star",
            vec![costs(
                Symbol::Any,
                Makes {
                    leave: true,
                    ..tap(one(&[G, U, BLACK]))
                },
            )],
        ),
        land(
            "Weaver",
            vec![costs(
                Symbol::Color(G),
                Makes {
                    adds: one(&[U, BLACK]),
                    ..Makes::default()
                },
            )],
        ),
    ]
}

fn symbols(mana: &[u8]) -> String {
    mana.iter().map(|m| format!("{{{}}}", COLORS[*m as usize])).collect()
}

impl Kind {
    fn definition(&self) -> Json {
        let mut types = vec![];
        for (yes, name) in [
            (self.artifact, "artifact"),
            (self.creature, "creature"),
            (!self.artifact && !self.creature, "land"),
        ] {
            types.extend(yes.then_some(name));
        }
        let mut abilities: Vec<Json> = self.makes.iter().map(|m| m.definition(self.in_hand)).collect();
        if self.counters > 0 {
            abilities.push(json!({"enters_with": {"counters": [["charge", self.counters]]}}));
        }
        let mut c = json!({"name": self.name, "types": types, "abilities": abilities});
        if self.creature {
            c = with(c, json!({"power": 1, "toughness": 1}));
        }
        let colors: Vec<&str> = self.color.iter().map(|c| COLORS[*c as usize]).collect();
        c = with(c, json!({"colors": colors}));
        if self.snow {
            c = with(c, json!({"supertypes": ["snow"]}));
        }
        c
    }
}

impl Makes {
    fn definition(&self, in_hand: bool) -> Json {
        let mut cost = vec![];
        if let Some(price) = self.price {
            cost.push(json!({"mana": price.text()}));
        }
        if self.tap {
            cost.push(json!("tap"));
        }
        if self.leave {
            cost.push(json!(if in_hand { "exile_this" } else { "sacrifice_this" }));
        }
        if self.life > 0 {
            cost.push(json!({"pay_life": self.life}));
        }
        if self.counter {
            cost.push(json!({"remove_counters": {"kind": "charge"}}));
        }
        if let Some(what) = self.give {
            cost.push(json!({"sacrifice": {"what": {"type": what}}}));
        }
        if self.tap_creature {
            cost.push(json!({"tap_others": {"what": {"type": "creature"}}}));
        }
        let mana: Vec<String> = self.adds.iter().map(|m| symbols(m)).collect();
        let mut add = json!({"mana": mana});
        if self.creatures_only {
            add = with(add, json!({"rule": {"only": {"spell": {"type": "creature"}}}}));
        }
        if self.not_generic {
            add = with(add, json!({"rule": {"not_generic": true}}));
        }
        let mut effects = vec![json!({"add_mana": add})];
        if self.harm > 0 {
            effects.push(json!({"damage": {"amount": self.harm, "to": "you"}}));
        }
        let from = if in_hand { "hand" } else { "battlefield" };
        json!({"activated": {"cost": cost, "from": from, "do": {"effects": effects}}})
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Symbol {
    Any,
    Color(u8),
    Either(u8, u8),
    /// Two mana, or one of the colour.
    TwoOr(u8),
    /// 2 life, or one of the colour.
    LifeOr(u8),
    Snow,
}

impl Symbol {
    fn text(self) -> String {
        let c = |c: u8| COLORS[c as usize];
        match self {
            Symbol::Any => "{1}".into(),
            Symbol::Color(a) => format!("{{{}}}", c(a)),
            Symbol::Either(a, b) => format!("{{{}/{}}}", c(a), c(b)),
            Symbol::TwoOr(a) => format!("{{2/{}}}", c(a)),
            Symbol::LifeOr(a) => format!("{{{}/P}}", c(a)),
            Symbol::Snow => "{S}".into(),
        }
    }
}

/// The spell that somebody wants to cast.
#[derive(Clone, Debug, Default)]
struct Wish {
    cost: Vec<Symbol>,
    creature: bool,
    convoke: bool,
    improvise: bool,
    delve: bool,
    also: Option<Also>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Also {
    Sacrifice(&'static str),
    Discard,
    Life(i32),
    TapCreature,
}

impl Wish {
    fn definition(&self) -> Json {
        let cost: String = self.cost.iter().map(|s| s.text()).collect();
        let words = [
            (self.convoke, "convoke"),
            (self.improvise, "improvise"),
            (self.delve, "delve"),
        ];
        let words: Vec<&str> = words.iter().filter(|w| w.0).map(|w| w.1).collect();
        let mut c = if self.creature {
            creature("Wish", 1, 1)
        } else {
            json!({"name": "Wish", "types": ["sorcery"], "spell": {"effects": [{"draw": {}}]}})
        };
        c = with(c, json!({"cost": cost, "keywords": words}));
        let also = match self.also {
            None => return c,
            Some(Also::Sacrifice(what)) => json!({"sacrifice": {"what": {"type": what}}}),
            Some(Also::Discard) => json!({"discard": {}}),
            Some(Also::Life(n)) => json!({"pay_life": n}),
            Some(Also::TapCreature) => json!({"tap_others": {"what": {"type": "creature"}}}),
        };
        with(c, json!({"additional_costs": [also]}))
    }
}

/// Where everything is while somebody pays.
#[derive(Clone, PartialEq, Eq, Hash)]
struct State {
    gone: Vec<bool>,
    tapped: Vec<bool>,
    counters: Vec<u8>,
    life: i32,
    hurt: bool,
    /// Type, snow, and whether it is only for creature spells.
    pool: Vec<Mana>,
}

struct Search<'a> {
    objects: &'a [Kind],
    wish: &'a Wish,
    graveyard: usize,
    /// Whether a land that hurts may take the last life.
    may_die: bool,
    seen: HashSet<State>,
}

impl Search<'_> {
    /// Rule 601.2g: any mana abilities, in any order.
    fn possible(&mut self, s: State) -> bool {
        if self.pays(&s) {
            return true;
        }
        if !self.seen.insert(s.clone()) {
            return false;
        }
        for (i, o) in self.objects.iter().enumerate() {
            for m in &o.makes {
                if s.gone[i] || (m.tap && s.tapped[i]) || (m.counter && s.counters[i] == 0) || s.life < m.life {
                    continue;
                }
                let others: Vec<Option<usize>> = match (m.give, m.tap_creature) {
                    (None, false) => vec![None],
                    (give, _) => {
                        let fits = |(j, k): &(usize, &Kind)| {
                            let is = if give == Some("artifact") {
                                k.artifact
                            } else {
                                k.creature
                            };
                            is && !k.in_hand && !s.gone[*j] && (give.is_some() || !s.tapped[*j])
                        };
                        self.objects
                            .iter()
                            .enumerate()
                            .filter(fits)
                            .map(|(j, _)| Some(j))
                            .collect()
                    }
                };
                let paid = self.after_price(&s, m.price);
                let turns = others
                    .iter()
                    .flat_map(|o| paid.iter().map(move |p| (*o, p.clone())))
                    .collect::<Vec<_>>();
                for (other, pool) in turns {
                    let mut next = s.clone();
                    next.pool = pool;
                    next.tapped[i] |= m.tap;
                    next.gone[i] |= m.leave;
                    next.counters[i] -= u8::from(m.counter);
                    next.life -= m.life + m.harm;
                    next.hurt |= m.harm > 0;
                    match other {
                        Some(j) if m.tap_creature => next.tapped[j] = true,
                        Some(j) => next.gone[j] = true,
                        None => {}
                    }
                    for add in &m.adds {
                        let mut next = next.clone();
                        next.pool.extend(add.iter().map(|c| Mana {
                            color: *c,
                            snow: o.snow,
                            creatures_only: m.creatures_only,
                            not_generic: m.not_generic,
                        }));
                        next.pool.sort();
                        if self.possible(next) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    /// What can be left of the mana after paying for a mana ability. Mana for
    /// creature spells can't be spent on it.
    fn after_price(&self, s: &State, price: Option<Symbol>) -> Vec<Vec<Mana>> {
        let Some(price) = price else {
            return vec![s.pool.clone()];
        };
        let pays = |m: &Mana| {
            !m.creatures_only
                && match price {
                    Symbol::Any => !m.not_generic,
                    Symbol::Color(c) => m.color == c,
                    Symbol::Either(a, b) => m.color == a || m.color == b,
                    _ => false,
                }
        };
        let mut out = vec![];
        for i in (0..s.pool.len()).filter(|i| pays(&s.pool[*i])) {
            let mut pool = s.pool.clone();
            pool.remove(i);
            if !out.contains(&pool) {
                out.push(pool);
            }
        }
        out
    }

    /// Rule 601.2h: the costs, in any order. Something can be tapped first and
    /// sacrificed afterwards.
    fn pays(&self, s: &State) -> bool {
        let here = |i: &usize| !s.gone[*i];
        let all = || (0..self.objects.len()).filter(here);
        let on_field = |i: &usize| !self.objects[*i].in_hand;
        match self.wish.also {
            None => self.symbols(s, &self.wish.cost, self.graveyard),
            Some(Also::Life(n)) => {
                let mut s = s.clone();
                s.life -= n;
                self.symbols(&s, &self.wish.cost, self.graveyard)
            }
            Some(Also::Discard) => all().any(|i| !on_field(&i)) && self.symbols(s, &self.wish.cost, self.graveyard),
            Some(Also::Sacrifice(what)) => {
                let is = |i: &usize| {
                    let k = &self.objects[*i];
                    on_field(i) && if what == "artifact" { k.artifact } else { k.creature }
                };
                all().any(|i| is(&i)) && self.symbols(s, &self.wish.cost, self.graveyard)
            }
            Some(Also::TapCreature) => {
                let ready = |i: &usize| on_field(i) && self.objects[*i].creature && !s.tapped[*i];
                all().filter(ready).any(|i| {
                    let mut s = s.clone();
                    s.tapped[i] = true;
                    self.symbols(&s, &self.wish.cost, self.graveyard)
                })
            }
        }
    }

    fn symbols(&self, s: &State, cost: &[Symbol], cards: usize) -> bool {
        if s.life < i32::from(s.hurt && !self.may_die) {
            return false;
        }
        let Some((first, rest)) = cost.split_first() else {
            return true;
        };
        let with_mana = |fits: &dyn Fn(&Mana) -> bool, rest: &[Symbol]| {
            (0..s.pool.len()).any(|i| {
                let m = &s.pool[i];
                if (m.creatures_only && !self.wish.creature) || !fits(m) || (i > 0 && s.pool[i] == s.pool[i - 1]) {
                    return false;
                }
                let mut s = s.clone();
                s.pool.remove(i);
                self.symbols(&s, rest, cards)
            })
        };
        let with_help = |color: Option<u8>| {
            (0..self.objects.len()).any(|i| {
                let k = &self.objects[i];
                if s.gone[i] || s.tapped[i] || k.in_hand {
                    return false;
                }
                let convokes = self.wish.convoke && k.creature && (color.is_none() || k.color == color);
                let improvises = self.wish.improvise && k.artifact && color.is_none();
                if !convokes && !improvises {
                    return false;
                }
                let mut s = s.clone();
                s.tapped[i] = true;
                self.symbols(&s, rest, cards)
            })
        };
        let color = |c: u8| with_mana(&|m| m.color == c, rest) || (c != COLORLESS && with_help(Some(c)));
        match *first {
            Symbol::Any => {
                with_mana(&|m| !m.not_generic, rest)
                    || with_help(None)
                    || (self.wish.delve && cards > 0 && self.symbols(s, rest, cards - 1))
            }
            Symbol::Color(c) => color(c),
            Symbol::Either(a, b) => color(a) || color(b),
            Symbol::TwoOr(c) => color(c) || self.symbols(s, &[&[Symbol::Any; 2], rest].concat(), cards),
            Symbol::LifeOr(c) => {
                let mut less = s.clone();
                less.life -= 2;
                color(c) || self.symbols(&less, rest, cards)
            }
            Symbol::Snow => with_mana(&|m| m.snow, rest),
        }
    }
}

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n
    }
    fn chance(&mut self, of: usize) -> bool {
        self.below(of) == 0
    }
}

/// A player with these objects, life and cards in the graveyard, and the spell.
#[derive(Clone)]
struct Case {
    objects: Vec<Kind>,
    wish: Wish,
    life: i32,
    graveyard: usize,
}

impl Case {
    fn random(r: &mut Random, kinds: &[Kind]) -> Case {
        let objects = (0..1 + r.below(6)).map(|_| kinds[r.below(kinds.len())].clone());
        let objects = objects.collect();
        let symbol = |r: &mut Random| match r.below(12) {
            0..4 => Symbol::Any,
            4 => Symbol::Color(G),
            5 => Symbol::Color(U),
            6 => Symbol::Color(BLACK),
            7 => Symbol::Either(G, BLACK),
            8 => Symbol::TwoOr(U),
            9 | 10 => Symbol::LifeOr(BLACK),
            _ => Symbol::Snow,
        };
        Case {
            objects,
            wish: Wish {
                creature: r.chance(2),
                convoke: r.chance(3),
                improvise: r.chance(3),
                delve: r.chance(4),
                cost: (0..1 + r.below(5)).map(|_| symbol(r)).collect(),
                also: match r.below(10) {
                    0 => Some(Also::Sacrifice("creature")),
                    1 => Some(Also::Sacrifice("artifact")),
                    2 => Some(Also::Discard),
                    3 => Some(Also::Life(2)),
                    4 => Some(Also::TapCreature),
                    _ => None,
                },
            },
            life: if r.chance(2) { 20 } else { 1 + r.below(6) as i32 },
            graveyard: r.below(3),
        }
    }

    /// Whether the rules allow it. Nobody has to die from their own lands.
    fn possible(&self, may_die: bool) -> bool {
        let few = self.objects.len();
        let mut search = Search {
            objects: &self.objects,
            wish: &self.wish,
            graveyard: self.graveyard,
            may_die,
            seen: HashSet::new(),
        };
        search.possible(State {
            gone: vec![false; few],
            tapped: vec![false; few],
            counters: self.objects.iter().map(|k| k.counters).collect(),
            life: self.life,
            hurt: false,
            pool: vec![],
        })
    }

    fn table(&self, kinds: &[Kind]) -> Table {
        let mut cards: Vec<Json> = kinds.iter().map(|k| k.definition()).collect();
        cards.push(self.wish.definition());
        let named = |hand: bool| {
            let these = self.objects.iter().filter(move |k| k.in_hand == hand);
            these.map(|k| k.name).collect::<Vec<_>>()
        };
        let mut hand = named(true);
        hand.push("Wish");
        let mut start = game(cards).field(A, &named(false)).hand(A, &hand).life(A, self.life);
        start.seat(A).graveyard = vec!["Pebble".into(); self.graveyard];
        start.start()
    }

    /// What the engine gets wrong, if anything. It pays in random ways.
    fn mistake(&self, kinds: &[Kind], seed: u64) -> Option<String> {
        let mut t = self.table(kinds);
        if !t.castable("Wish") {
            return self.possible(false).then(|| "cannot be cast".into());
        }
        if !self.possible(true) {
            return Some("can be cast".into());
        }
        let mut r = Random(seed | 1);
        for by_hand in [false, true, true, true] {
            t = self.table(kinds);
            let of = |c: &&Choice| matches!(c, Choice::Cast(id) if t.game.name(*id) == "Wish");
            let c = t.options().iter().find(of).unwrap().clone();
            t.submit(c);
            let mut how = vec![];
            // Somebody who paid all their life has lost by now.
            while t.game.decision().is_some() && t.asked() != "priority" {
                let auto = !by_hand && t.asked() == "pay_mana";
                let n = if auto { 0 } else { r.below(t.options().len()) };
                let c = t.options()[n].clone();
                how.push(t.game.describe(&c));
                t.submit(c);
            }
            let back = |e: &Event| matches!(e, Event::ActionTakenBack { .. });
            if t.log.iter().any(back) || t.life(A) < 0 {
                return Some(format!("gets stuck after {how:?}"));
            }
        }
        None
    }

    /// The same mistake with fewer things.
    fn smaller(&self, kinds: &[Kind], seed: u64) -> Case {
        let mut tries = vec![];
        for i in 0..self.objects.len() {
            let mut c = self.clone();
            c.objects.remove(i);
            tries.push(c);
        }
        for i in 0..self.wish.cost.len() {
            let mut c = self.clone();
            c.wish.cost.remove(i);
            tries.push(c.clone());
            c.wish.cost.insert(i, Symbol::Any);
            tries.extend((self.wish.cost[i] != Symbol::Any).then_some(c));
        }
        for change in [
            |c: &mut Case| c.wish.convoke = false,
            |c: &mut Case| c.wish.improvise = false,
            |c: &mut Case| c.wish.delve = false,
            |c: &mut Case| c.wish.also = None,
            |c: &mut Case| c.life = 20,
            |c: &mut Case| c.graveyard = 0,
        ] {
            let mut c = self.clone();
            change(&mut c);
            tries.extend((c.to_string() != self.to_string()).then_some(c));
        }
        let kind = |c: &Case| c.mistake(kinds, seed).map(|m| m.chars().take(8).collect::<String>());
        let mine = kind(self);
        match tries.into_iter().find(|c| kind(c) == mine) {
            Some(c) => c.smaller(kinds, seed),
            None => self.clone(),
        }
    }
}

impl std::fmt::Display for Case {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let w = &self.wish;
        let cost: String = w.cost.iter().map(|s| s.text()).collect();
        let what = if w.creature { "creature" } else { "sorcery" };
        write!(f, "{cost} {what}")?;
        for (yes, word) in [(w.convoke, "convoke"), (w.improvise, "improvise"), (w.delve, "delve")] {
            if yes {
                write!(f, " {word}")?;
            }
        }
        if let Some(also) = w.also {
            write!(f, " and {also:?}")?;
        }
        let names: Vec<_> = self.objects.iter().map(|k| k.name).collect();
        write!(f, " with {names:?}, life {}, graveyard {}", self.life, self.graveyard)
    }
}

/// Some cases by their words: "{1}{1} improvise" with these objects.
fn check(cases: &[(&str, Option<Also>, &[&str])]) {
    let kinds = kinds();
    let find = |n: &&str| kinds.iter().find(|k| k.name == *n).unwrap().clone();
    let mut wrong = vec![];
    for (spell, also, objects) in cases {
        let symbol = |c: char| match c {
            '1' => Some(Symbol::Any),
            'U' => Some(Symbol::Color(U)),
            'B' => Some(Symbol::Color(BLACK)),
            'G' => Some(Symbol::Color(G)),
            _ => None,
        };
        let case = Case {
            objects: objects.iter().map(find).collect(),
            wish: Wish {
                cost: spell.chars().filter_map(symbol).collect(),
                convoke: spell.contains("convoke"),
                improvise: spell.contains("improvise"),
                also: *also,
                ..Wish::default()
            },
            life: 20,
            graveyard: 0,
        };
        let more = (0..20).find_map(|seed| case.mistake(&kinds, seed));
        wrong.extend(more.map(|m| format!("{case} {m}")));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Rules 601.2g, 601.2h: the engine's own way to pay works. What sacrifices
/// others for mana goes last, and something that can help or give mana does one
/// of them.
#[test]
fn paying_automatically_works() {
    check(&[
        ("{1} improvise", None, &["Petal"]),
        ("{1}{1} improvise", None, &["Petal", "Reef"]),
        ("{1} convoke", None, &["Drum", "Fish"]),
        ("{1}{1}", None, &["Mill", "Altar"]),
        ("{1}{1}", None, &["Mill", "Golem"]),
        ("{1}{1}{1}{1}", None, &["Mill", "Ring"]),
    ]);
}

/// Rules 118.3, 601.2h: nothing that would pay is forgotten.
#[test]
fn every_way_to_pay_is_found() {
    use Also::*;
    check(&[
        // Paying life for mana is possible, but nobody has to.
        ("{G}", None, &["Well", "Reef"]),
        // One creature is tapped for the cost, and the right one helps.
        ("{U} convoke", Some(TapCreature), &["Elf", "Fish"]),
        // A creature that is tapped for the Drum can be sacrificed afterwards.
        ("{1}", Some(Sacrifice("creature")), &["Drum", "Golem"]),
        // The Drum can be tapped for its ability instead of helping.
        ("{G} improvise", None, &["Drum", "Golem"]),
        // The Altar is sacrificed after it was used.
        ("{1}{1}{1}", None, &["Altar", "Mill", "Fish"]),
    ]);
}

/// Rules 601.2g, 601.2h: mana abilities come before the costs, so a creature
/// that is sacrificed for mana cannot be tapped for the cost any more.
#[test]
fn mana_comes_before_the_costs() {
    check(&[
        ("{1}", Some(Also::TapCreature), &["Golem", "Altar"]),
        ("{1}{1}", Some(Also::TapCreature), &["Golem", "Mill"]),
    ]);
}

/// Rules 601.2g, 702.51a: the same for a creature that helped by convoke.
#[test]
fn a_helper_gives_no_mana_afterwards() {
    let kinds = kinds();
    let find = |n: &str| kinds.iter().find(|k| k.name == n).unwrap().clone();
    let case = Case {
        objects: vec![find("Fish"), find("Fish"), find("Altar")],
        wish: Wish {
            cost: vec![Symbol::Any; 3],
            convoke: true,
            ..Wish::default()
        },
        life: 20,
        graveyard: 0,
    };
    let mut t = case.table(&kinds);
    let of = |c: &&Choice| matches!(c, Choice::Cast(id) if t.game.name(*id) == "Wish");
    let c = t.options().iter().find(of).unwrap().clone();
    t.submit(c);
    let helper = t.all_on_field("Fish")[0];
    let helps = |c: &&Choice| matches!(c, Choice::Help { object, .. } if *object == helper);
    let c = t.options().iter().find(helps).unwrap().clone();
    t.submit(c);
    let gives = |c: &Choice| matches!(c, Choice::TapForMana { with: Some(w), .. } if *w == helper);
    assert!(!t.options().iter().any(gives), "it helped already");
}

/// Rule 601.2h: after using what is offered, the rest can still be paid.
#[test]
fn every_offer_leads_somewhere() {
    check(&[
        ("{B}", None, &["Vase", "Mill"]),
        ("{B}", None, &["Well", "Mill"]),
        ("{G}", None, &["Elf", "Altar"]),
        ("{G}", None, &["Drum", "Fish", "Altar"]),
    ]);
}

/// Rules 605.3a, 605.3c: abilities that cost mana can be used while something
/// is paid for, but not for their own cost.
#[test]
fn signets_and_filter_lands_help_to_pay() {
    check(&[
        ("{U}{B}", None, &["Woods", "Signet"]),
        ("{U}{B}{1}{1}", None, &["Ring", "Signet", "Signet"]),
        ("{B}{B}{1}", None, &["Drift", "Graven Ruins", "Woods"]),
        ("{U}{U}{B}", None, &["Woods", "Signet", "Graven Ruins", "Woods"]),
        // One after the other, and only in the right order.
        ("{U}{U}", None, &["Woods", "Signet", "Graven Ruins"]),
        ("{B}", None, &["Woods", "Star"]),
        ("{U}{B}{B}", None, &["Woods", "Woods", "Weaver", "Signet"]),
        // Nothing to begin with.
        ("{1}", None, &["Signet", "Signet"]),
        ("{U}", None, &["Graven Ruins"]),
    ]);
}

/// Mana that can't pay generic costs is for the symbols, and the rest for them.
#[test]
fn mana_for_symbols_only() {
    check(&[
        ("{1}{G}", None, &["Woods", "Spring"]),
        ("{2/G}{G}", None, &["Woods", "Brook"]),
        ("{1}{G}{U}", None, &["Brook", "Woods", "Woods"]),
        ("{U/P}{1}", None, &["Brook", "Drift"]),
        ("{1}", None, &["Spring"]),
        ("{U}{B}", None, &["Spring", "Signet"]),
        ("{G}{G}", None, &["Spring", "Brook"]),
        // It can pay for abilities whose mana is for everything.
        ("{1}{1}", None, &["Spring", "Weaver", "Spring"]),
    ]);
}

/// Picking one by hand pays for it with other mana, and leaves enough for the rest.
#[test]
fn a_signet_that_is_picked_by_hand() {
    let signet = json!({"types": ["artifact"], "abilities": [{"activated": {"cost": [{"mana": "{1}"}, "tap"],
        "do": {"effects": [{"add_mana": {"mana": ["{U}{B}"]}}]}}}]});
    let cards = vec![
        card("Signet", signet),
        mana_rock("Green Rock", "{G}"),
        mana_rock("Blue Rock", "{U}"),
        with(creature("Ox", 2, 2), json!({"cost": "{G}{B}"})),
    ];
    let mut t = game(cards)
        .field(A, &["Signet", "Green Rock", "Blue Rock"])
        .hand(A, &["Ox"])
        .start();
    t.submit(Choice::Cast(t.in_hand(A, "Ox")));
    let signet = t.on_field("Signet");
    let (green, blue) = (t.on_field("Green Rock"), t.on_field("Blue Rock"));
    let of = |t: &Table, id: ObjectId| {
        let uses = |c: &&Choice| matches!(c, Choice::TapForMana { object, .. } if *object == id);
        t.options().iter().find(uses).cloned()
    };
    t.submit(of(&t, signet).expect("it can be used while paying"));
    // The green mana is still needed.
    assert!(t.object("Signet").tapped && t.game.object(blue).unwrap().tapped);
    assert!(!t.game.object(green).unwrap().tapped);
    t.submit(of(&t, green).expect("the rest"));
    t.resolve_all();
    assert!(t.lives("Ox"));
}

/// Something makes mana abilities more expensive.
#[test]
fn mana_abilities_that_cost_more() {
    let tax = json!({"types": ["enchantment"], "abilities": [
        {"change_cost": {"abilities": {"type": "artifact"}, "by": 1}}]});
    let ox = |name: &str, cost: &str| with(creature(name, 2, 2), json!({"cost": cost}));
    let stone = json!({"types": ["land"], "abilities": [
        {"activated": {"cost": ["tap"], "do": {"effects": [{"add_mana": {"mana": ["{C}"]}}]}}}]});
    let cards = || {
        vec![
            card("Tax", tax.clone()),
            card("Stone", stone.clone()),
            mana_rock("Rock", "{C}{C}"),
            mana_rock("Small Rock", "{C}"),
            ox("One", "{1}"),
            ox("Two", "{2}"),
            ox("Three", "{3}"),
        ]
    };
    for (field, can) in [
        (vec!["Stone", "Rock"], 3),
        (vec!["Tax", "Stone", "Rock"], 2),
        (vec!["Tax", "Stone", "Small Rock"], 1),
        (vec!["Tax", "Rock", "Small Rock"], 0),
    ] {
        let t = game(cards()).field(A, &field).hand(A, &["One", "Two", "Three"]).start();
        for (n, name) in ["One", "Two", "Three"].iter().enumerate() {
            assert_eq!(t.castable(name), n < can, "{name} with {field:?}");
        }
    }
}

/// Rules 118.3, 601.2f to 601.2h, 702.51, 702.66, 702.126: a spell can be cast
/// if and only if there is a way to pay for it, and the engine finds one.
#[test]
fn exactly_what_can_be_paid() {
    let number = |name: &str, or: u64| std::env::var(name).ok().and_then(|n| n.parse().ok()).unwrap_or(or);
    let (first, cases) = (number("PAY_SEED", 1), number("PAY_CASES", 2000));
    let kinds = kinds();
    let mut wrong = vec![];
    for seed in first..first + cases {
        let mut r = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let case = Case::random(&mut r, &kinds);
        if case.mistake(&kinds, seed).is_some() {
            let case = case.smaller(&kinds, seed);
            wrong.push(format!("{seed}: {case} {}", case.mistake(&kinds, seed).unwrap()));
        }
    }
    let some = wrong
        .iter()
        .take(number("PAY_SHOWN", 30) as usize)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    assert!(wrong.is_empty(), "{} of {cases} are wrong:\n{some}", wrong.len());
}
