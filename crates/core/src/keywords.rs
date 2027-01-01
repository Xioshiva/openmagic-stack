//! Keywords that are only short for ordinary abilities, costs and ways to cast
//! a card (rule 702). They are written down in `keywords.json`.

use crate::card::*;
use crate::special::SpecialAction;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value as Json;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, OnceLock};

/// A keyword from `keywords.json`, such as `"exalted"`, `{"bushido": 2}` or
/// `{"suspend": {"number": 4, "cost": "{1}"}}`.
#[derive(Clone)]
pub struct NamedKeyword {
    pub name: String,
    pub number: Option<Value>,
    pub cost: Option<Costs>,
    pub filter: Option<Filter>,
    parts: Arc<Parts>,
}

/// What a keyword stands for.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct Parts {
    pub abilities: Vec<Arc<Ability>>,
    pub optional_costs: Vec<OptionalCost>,
    pub ways: Vec<Way>,
    pub special: Vec<SpecialWay>,
}

/// Something that can be done with a card in the hand instead of casting it,
/// whenever it could be cast (rule 116.2f).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SpecialWay {
    pub action: SpecialAction,
    #[serde(default)]
    pub when: Moment,
    pub cost: Costs,
    pub then: Vec<Effect>,
}

/// When something can be done with a card in the hand.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Moment {
    /// Whenever the card could be cast.
    #[default]
    CouldBeCast,
    YourTurn,
    /// Whenever a sorcery could be cast.
    Sorcery,
    /// Whenever an instant could be cast.
    Instant,
}

/// An entry of `keywords.json`. Wherever `"$number"`, `"$cost"` or `"$filter"`
/// stands in `is`, the keyword puts its own.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    /// What it has to come with.
    #[serde(default)]
    takes: Vec<Takes>,
    /// What it does, in our own words.
    text: String,
    #[serde(default)]
    is: Json,
}

/// What a keyword comes with, as in "Bushido 2" and "Echo {1}{R}".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Takes {
    Number,
    Cost,
    Filter,
}

fn table() -> &'static BTreeMap<String, Entry> {
    static CELL: OnceLock<BTreeMap<String, Entry>> = OnceLock::new();
    CELL.get_or_init(|| {
        let all: Vec<Entry> = serde_json::from_str(include_str!("keywords.json")).expect("checked by a test");
        all.into_iter().map(|e| (e.name.clone(), e)).collect()
    })
}

/// Explains a keyword that is written down as data.
#[derive(Clone, Copy, Debug)]
pub struct KeywordInfo {
    pub name: &'static str,
    /// What it has to come with: "number", "cost" and "filter".
    pub takes: &'static [Takes],
    /// What it does, in a sentence or two.
    pub text: &'static str,
}

/// All keywords that are written down as data, by name.
pub fn keyword_table() -> impl Iterator<Item = KeywordInfo> {
    table().values().map(|e| KeywordInfo {
        name: &e.name,
        takes: &e.takes,
        text: &e.text,
    })
}

/// A keyword that needs nothing else. It is always the same one, so that its
/// abilities can be told from others.
pub(crate) fn plain_keyword(name: &str) -> Option<Keyword> {
    static CELL: OnceLock<BTreeMap<&'static str, NamedKeyword>> = OnceLock::new();
    let all = CELL.get_or_init(|| {
        let plain = table().iter().filter(|(_, e)| e.takes.is_empty());
        let new = |name: &str| NamedKeyword::new(name, None, None, None).expect("checked by a test");
        plain.map(|(name, _)| (name.as_str(), new(name))).collect()
    });
    all.get(name).map(|k| Keyword::Named(Box::new(k.clone())))
}

fn fill(json: &Json, with: &BTreeMap<&str, Json>) -> Json {
    match json {
        Json::String(s) => match s.strip_prefix('$') {
            Some(name) => with.get(name).cloned().unwrap_or(Json::Null),
            None => json.clone(),
        },
        // A cost with several parts becomes several entries.
        Json::Array(list) => {
            let one = |j: &Json| match (j.as_str(), fill(j, with)) {
                (Some("$cost"), Json::Array(parts)) => parts,
                (_, filled) => vec![filled],
            };
            Json::Array(list.iter().flat_map(one).collect())
        }
        Json::Object(fields) => {
            let fields = fields.iter().map(|(k, v)| (k.clone(), fill(v, with)));
            Json::Object(fields.collect())
        }
        _ => json.clone(),
    }
}

impl NamedKeyword {
    /// Fails if there is no such keyword, or if it needs something else.
    pub fn new(name: &str, number: Option<Value>, cost: Option<Costs>, filter: Option<Filter>) -> Result<Self, String> {
        let Some(e) = table().get(name) else {
            return Err(format!("unknown keyword {name:?}"));
        };
        let given = [
            (Takes::Number, number.is_some()),
            (Takes::Cost, cost.is_some()),
            (Takes::Filter, filter.is_some()),
        ];
        for (what, there) in given {
            if e.takes.contains(&what) != there {
                return Err(match there {
                    true => format!("the keyword {name:?} takes no {what:?}"),
                    false => format!("the keyword {name:?} needs a {what:?}"),
                });
            }
        }
        let json = |v: serde_json::Result<Json>| v.map_err(|e| e.to_string());
        let mut with = BTreeMap::new();
        if let Some(n) = &number {
            with.insert("number", json(serde_json::to_value(n))?);
        }
        if let Some(c) = &cost {
            with.insert("cost", json(serde_json::to_value(&c.0))?);
        }
        if let Some(f) = &filter {
            with.insert("filter", json(serde_json::to_value(f))?);
        }
        let mut parts: Parts = match &e.is {
            Json::Null => Parts::default(),
            is => serde_json::from_value(fill(is, &with)).map_err(|e| format!("{name}: {e}"))?,
        };
        for a in &mut parts.abilities {
            if let Ability::Activated(a) = Arc::make_mut(a) {
                a.called = name.into();
            }
        }
        Ok(NamedKeyword {
            name: name.into(),
            number,
            cost,
            filter,
            parts: Arc::new(parts),
        })
    }

    pub(crate) fn parts(&self) -> &Parts {
        &self.parts
    }

    /// The abilities that it stands for.
    pub fn abilities(&self) -> &[Arc<Ability>] {
        &self.parts.abilities
    }
}

impl PartialEq for NamedKeyword {
    fn eq(&self, o: &Self) -> bool {
        self.name == o.name && self.number == o.number && self.cost == o.cost && self.filter == o.filter
    }
}

/// Shows what it stands for, because some checks look for words in this text.
impl fmt::Debug for NamedKeyword {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:?}", self.name)?;
        let mut args = f.debug_list();
        args.entries(&self.number).entries(&self.cost).entries(&self.filter);
        args.entry(&self.parts).finish()
    }
}

/// Several arguments, by name.
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Arguments {
    #[serde(skip_serializing_if = "Option::is_none")]
    number: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cost: Option<Costs>,
    #[serde(skip_serializing_if = "Option::is_none")]
    filter: Option<Filter>,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Form {
    Word(String),
    With(BTreeMap<String, Json>),
}

impl Serialize for NamedKeyword {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::Error;
        let json = match (&self.number, &self.cost, &self.filter) {
            (None, None, None) => return Form::Word(self.name.clone()).serialize(s),
            (Some(n), None, None) => serde_json::to_value(n),
            (None, Some(c), None) => serde_json::to_value(c),
            (None, None, Some(f)) => serde_json::to_value(f),
            _ => serde_json::to_value(Arguments {
                number: self.number.clone(),
                cost: self.cost.clone(),
                filter: self.filter.clone(),
            }),
        };
        let json = json.map_err(S::Error::custom)?;
        Form::With([(self.name.clone(), json)].into()).serialize(s)
    }
}

impl Serialize for Keyword {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Keyword::Named(k) => k.serialize(s),
            _ => Keyword::serialize(self, s),
        }
    }
}

impl<'de> Deserialize<'de> for Keyword {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let form = Form::deserialize(d)?;
        let name = match &form {
            Form::Word(name) => Some(name),
            Form::With(map) => map.keys().next(),
        };
        if name.is_some_and(|n| table().contains_key(n)) {
            return read(form)
                .map(|k| Keyword::Named(Box::new(k)))
                .map_err(D::Error::custom);
        }
        let json = serde_json::to_value(form).map_err(D::Error::custom)?;
        Keyword::deserialize(json).map_err(|e| {
            let text = e.to_string();
            // The list of all variants would leave out the keywords in the table.
            D::Error::custom(match text.split_once(", expected one of") {
                Some((what, _)) => what.replace("variant", "keyword"),
                None => text,
            })
        })
    }
}

impl<'de> Deserialize<'de> for NamedKeyword {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        read(Form::deserialize(d)?).map_err(D::Error::custom)
    }
}

fn read(form: Form) -> Result<NamedKeyword, String> {
    let (name, args) = match form {
        Form::Word(name) => return NamedKeyword::new(&name, None, None, None),
        Form::With(map) => {
            let mut all = map.into_iter();
            match (all.next(), all.next()) {
                (Some(one), None) => one,
                _ => return Err("a keyword is a word, or an object with one entry".into()),
            }
        }
    };
    let takes = table().get(&name).map_or(&[][..], |e| &e.takes);
    let wrong = |e: serde_json::Error| format!("{name}: {e}");
    let a = match takes {
        [Takes::Number] => Arguments {
            number: Some(serde_json::from_value(args).map_err(wrong)?),
            ..Arguments::default()
        },
        [Takes::Cost] => Arguments {
            cost: Some(serde_json::from_value(args).map_err(wrong)?),
            ..Arguments::default()
        },
        [Takes::Filter] => Arguments {
            filter: Some(serde_json::from_value(args).map_err(wrong)?),
            ..Arguments::default()
        },
        _ => serde_json::from_value(args).map_err(wrong)?,
    };
    NamedKeyword::new(&name, a.number, a.cost, a.filter)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every entry can be read with something in each place.
    #[test]
    fn all_keywords_are_correct() {
        let mut wrong = vec![];
        for (name, e) in table() {
            let takes = |t| e.takes.contains(&t);
            let k = NamedKeyword::new(
                name,
                takes(Takes::Number).then_some(Value::N(2)),
                takes(Takes::Cost)
                    .then(|| Costs(vec![Cost::Mana("{1}{R}".parse().unwrap()), Cost::PayLife(Value::N(2))])),
                takes(Takes::Filter).then(|| Filter::Type(crate::types::CardType::Artifact)),
            );
            let k = match k {
                Ok(k) => Keyword::Named(Box::new(k)),
                Err(e) => {
                    wrong.push(e);
                    continue;
                }
            };
            let text = serde_json::to_string(&k).unwrap();
            assert_eq!(serde_json::from_str::<Keyword>(&text).unwrap(), k, "{text}");
            let Keyword::Named(k) = k else { unreachable!() };
            assert!(
                !format!("{k:?}").contains("Null"),
                "{name} uses something that it does not take"
            );
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
