//! Keyword actions that are only short for other effects, such as "populate"
//! and "bolster 2" (rule 701). They are written down in `actions.json`.

use crate::card::{Effect, Sel, Value};
use crate::types::{ObjectId, Target};
use serde::ser::SerializeMap;
use serde::{de, Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value as Json};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::OnceLock;

/// A keyword action, such as `"populate"`, `{"bolster": 2}` or
/// `{"connive": {"what": {"target": 0}, "number": 2}}`.
#[derive(Clone)]
pub struct NamedAction {
    pub name: String,
    /// Everything it comes with, by name.
    with: Map<String, Json>,
    effects: Vec<Effect>,
}

/// An entry of `actions.json`. Wherever `"$number"` or another name stands in
/// `is`, the action puts what it comes with.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    /// What it comes with, and what that is if a card does not say it. `null`
    /// means that every card has to.
    #[serde(default)]
    takes: Map<String, Json>,
    /// What it does, in our own words.
    text: String,
    is: Json,
}

fn table() -> &'static BTreeMap<String, Entry> {
    static CELL: OnceLock<BTreeMap<String, Entry>> = OnceLock::new();
    CELL.get_or_init(|| {
        let all: Vec<Entry> = serde_json::from_str(include_str!("actions.json")).expect("checked by a test");
        all.into_iter().map(|e| (e.name.clone(), e)).collect()
    })
}

/// Explains a keyword action.
#[derive(Clone, Copy, Debug)]
pub struct ActionInfo {
    pub name: &'static str,
    /// What it comes with, and what that is if a card does not say it.
    pub takes: &'static Map<String, Json>,
    /// What it does, in a sentence or two.
    pub text: &'static str,
}

/// All keyword actions, by name.
pub fn action_table() -> impl Iterator<Item = ActionInfo> {
    table().values().map(|e| ActionInfo {
        name: &e.name,
        takes: &e.takes,
        text: &e.text,
    })
}

fn fill(json: &Json, with: &Map<String, Json>) -> Json {
    match json {
        Json::String(s) => match s.strip_prefix('$') {
            Some(name) => with.get(name).cloned().unwrap_or(Json::Null),
            None => json.clone(),
        },
        Json::Array(list) => list.iter().map(|j| fill(j, with)).collect(),
        Json::Object(fields) => {
            let fields = fields.iter().map(|(k, v)| (k.clone(), fill(v, with)));
            Json::Object(fields.collect())
        }
        _ => json.clone(),
    }
}

impl NamedAction {
    /// `with` is what it comes with: all of it by name, or the only thing it
    /// takes by itself.
    pub fn new(name: &str, with: Option<Json>) -> Result<Self, String> {
        let Some(e) = table().get(name) else {
            let all: Vec<&str> = table().keys().map(|k| &**k).collect();
            return Err(format!("unknown keyword action {name:?}, there are {}", all.join(", ")));
        };
        let mut all = e.takes.clone();
        match with {
            None => {}
            Some(one) if e.takes.len() == 1 => {
                let name = e.takes.keys().next().unwrap().clone();
                all.insert(name, one);
            }
            Some(Json::Object(given)) => {
                for (k, v) in given {
                    if all.insert(k.clone(), v).is_none() {
                        return Err(format!("{name} takes no {k:?}"));
                    }
                }
            }
            Some(_) => return Err(format!("{name} takes {:?}", e.takes.keys().collect::<Vec<_>>())),
        }
        if let Some((what, _)) = all.iter().find(|(_, v)| v.is_null()) {
            return Err(format!("{name} needs a {what:?}"));
        }
        Self::with(e, all)
    }

    fn with(e: &Entry, all: Map<String, Json>) -> Result<Self, String> {
        let effects = serde_json::from_value(fill(&e.is, &all)).map_err(|err| format!("{}: {err}", e.name))?;
        Ok(NamedAction {
            name: e.name.clone(),
            with: all,
            effects,
        })
    }

    /// The same action with a fixed number, objects and players. What it does
    /// may change what "that creature" or "the number of artifacts" means.
    pub(crate) fn settled(&self, number: impl Fn(&Value) -> i32, select: impl Fn(&Sel) -> Vec<Target>) -> Self {
        let settle = |name: &str, json: &Json| -> Option<Json> {
            match name {
                "number" if !json.is_number() => Some(number(&serde_json::from_value(json.clone()).ok()?).into()),
                "what" | "who" if json != "you" => {
                    let all = select(&serde_json::from_value(json.clone()).ok()?);
                    serde_json::to_value(Sel::These(all)).ok()
                }
                _ => None,
            }
        };
        let one = |(k, v): (&String, &Json)| (k.clone(), settle(k, v).unwrap_or_else(|| v.clone()));
        let all = self.with.iter().map(one).collect();
        let e = table().get(&self.name);
        e.and_then(|e| Self::with(e, all).ok()).unwrap_or_else(|| self.clone())
    }

    pub fn effects(&self) -> &[Effect] {
        &self.effects
    }

    /// Which objects do it, if it is settled.
    pub(crate) fn by(&self) -> Vec<ObjectId> {
        let what = self.with.get("what").cloned();
        match what.map(serde_json::from_value) {
            Some(Ok(Sel::These(all))) => all.into_iter().filter_map(Target::object).collect(),
            _ => vec![],
        }
    }

    /// The same done by only one of them.
    pub(crate) fn only_by(&self, id: ObjectId) -> Self {
        self.settled(|_| 0, |_| vec![Target::Object(id)])
    }
}

impl PartialEq for NamedAction {
    fn eq(&self, o: &Self) -> bool {
        self.name == o.name && self.with == o.with
    }
}

/// Shows what it stands for, because some checks look for words in this text.
impl fmt::Debug for NamedAction {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:?} {:?}", self.name, self.effects)
    }
}

impl Serialize for NamedAction {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let e = table().get(&self.name);
        let mut with = self.with.clone();
        with.retain(|k, v| e.and_then(|e| e.takes.get(k)) != Some(v));
        if with.is_empty() {
            return s.serialize_str(&self.name);
        }
        let mut map = s.serialize_map(Some(1))?;
        match (e, with.values().next()) {
            (Some(e), Some(only)) if e.takes.len() == 1 => map.serialize_entry(&self.name, only)?,
            _ => map.serialize_entry(&self.name, &with)?,
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for NamedAction {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let made = match Json::deserialize(d)? {
            Json::String(name) => NamedAction::new(&name, None),
            Json::Object(map) if map.len() == 1 => {
                let (name, with) = map.into_iter().next().unwrap();
                NamedAction::new(&name, Some(with))
            }
            _ => Err("a keyword action is a word, or an object with one entry".into()),
        };
        made.map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every entry can be read with something in each place.
    #[test]
    fn all_actions_are_correct() {
        let mut wrong = vec![];
        for (name, e) in table() {
            let mut with = Map::new();
            for (k, v) in &e.takes {
                let some = match &**k {
                    "number" => Json::from(2),
                    "what" => serde_json::json!({"target": 0}),
                    "who" => "each_opponent".into(),
                    "word" | "token" => "Orc".into(),
                    _ => panic!("{name} takes {k:?}"),
                };
                assert!(v.is_null() || *v != some);
                with.insert(k.clone(), some);
                let Json::String(text) = serde_json::to_string(&e.is).unwrap().into() else {
                    unreachable!()
                };
                // Some do nothing by themselves, and only say who does it.
                assert!(
                    text == "[]" || text.contains(&format!("\"${k}\"")),
                    "{name} does not use {k:?}"
                );
            }
            let with = match with.len() {
                0 => None,
                1 => with.into_iter().next().map(|(_, v)| v),
                _ => Some(Json::Object(with)),
            };
            match NamedAction::new(name, with) {
                Ok(a) => {
                    let text = serde_json::to_string(&a).unwrap();
                    assert_eq!(serde_json::from_str::<NamedAction>(&text).unwrap(), a, "{text}");
                    assert!(!text.contains('$'), "{name} uses something that it does not take");
                }
                Err(e) => wrong.push(e),
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
