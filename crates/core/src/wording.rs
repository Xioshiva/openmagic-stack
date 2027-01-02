//! Effects that change the text of a spell or permanent: one word becomes
//! another, or two creatures exchange their text boxes (rule 612).

use crate::card::*;
use crate::chars::*;
use crate::db::CardDb;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::game::*;
use crate::layers::{fixed_numbers, layer_of, Layer};
use crate::subtypes::{subtype_of, CREATURE};
use crate::types::*;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// A colour word, a basic land type or a creature type that became another
/// one everywhere in a text.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewWord {
    /// [`Topic::Color`], [`Topic::LandType`] or [`Topic::CreatureType`].
    pub of: Topic,
    pub from: String,
    pub to: String,
    /// It is about a token that the changed text creates. The text also says
    /// what colours it has and what it is called (rule 612.2a).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub token: bool,
}

/// What is in the text box of a creature.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextBox {
    keywords: Vec<Keyword>,
    abilities: Vec<Arc<Ability>>,
    /// It has abilities that are not in the list.
    more: bool,
}

/// A player is choosing the words.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Rewording {
    pub player: PlayerId,
    objects: Vec<ObjectId>,
    /// The kinds of words that can be replaced.
    kinds: Vec<Topic>,
    from: Option<Choice>,
    /// The new word, if it is not a choice.
    to: Option<String>,
    not: Vec<String>,
    until: Duration,
    ctx: EffectCtx,
}

fn letter(c: Color) -> String {
    format!("{c:?}")
}

/// What stands for a word of this kind in a definition.
fn written(c: &Choice) -> Option<(Topic, String)> {
    match c {
        Choice::Color(c) => Some((Topic::Color, letter(*c))),
        Choice::Word(w) if subtype_of(w) == CardType::Land => Some((Topic::LandType, w.clone())),
        Choice::Word(w) => Some((Topic::CreatureType, w.clone())),
        _ => None,
    }
}

fn words_of(kind: Topic) -> Vec<Choice> {
    match kind {
        Topic::Color => Color::ALL.map(Choice::Color).into(),
        Topic::LandType => BASIC_LAND_TYPES.map(|(w, _)| Choice::Word(w.into())).into(),
        _ => CREATURE.iter().map(|w| Choice::Word(w.to_string())).collect(),
    }
}

/// What is not one of these words even if it looks like one: names, and mana
/// symbols.
const NOT_WORDS: [&str; 6] = ["named", "name", "token", "spent_of", "change_mana", "pays_life_for"];

/// Lists that stand for another word, such as "multicolored".
const LISTS: [&str; 5] = ["any_of", "all", "each_of", "gives", "set_colors"];

pub(crate) const OUTLAWS: [&str; 5] = ["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"];

/// What the text calls "multicolored", "a land of each basic land type" or "an
/// outlaw" is a list of words here, which are not in the text itself.
fn is_one_word(key: &str, list: &Json) -> bool {
    fn has(x: &Json, word: &str) -> bool {
        match x {
            Json::String(s) => s == word,
            Json::Array(all) => all.iter().any(|x| has(x, word)),
            Json::Object(all) => all.values().any(|x| has(x, word)),
            _ => false,
        }
    }
    let Json::Array(all) = list else { return false };
    let every = |words: &[&str]| words.iter().all(|w| has(list, w));
    LISTS.contains(&key)
        && (every(&Color::ALL.map(letter).each_ref().map(|s| &**s))
            || every(&BASIC_LAND_TYPES.map(|(w, _)| w))
            || (all.len() == OUTLAWS.len() && every(&OUTLAWS)))
}

/// Whether a card changes words in the text of others all the time.
pub(crate) fn rewords(card: &CardDef) -> bool {
    let changes = |m: &Modification| *m == Modification::Chosen(ChosenAs::ColorWords);
    card.all_abilities()
        .any(|a| matches!(&**a, Ability::Static(s) if s.gives.iter().any(changes)))
}

impl NewWord {
    /// Every other colour word becomes this one.
    pub(crate) fn all_colors(to: Color) -> impl Iterator<Item = NewWord> {
        let others = Color::ALL.into_iter().filter(move |from| *from != to);
        others.map(move |from| NewWord {
            of: Topic::Color,
            from: letter(from),
            to: letter(to),
            token: false,
        })
    }

    /// Writes the new word into a definition.
    fn rewrite(&self, x: &mut Json) {
        match x {
            Json::String(s) if *s == self.from => *s = self.to.clone(),
            Json::Array(all) => all.iter_mut().for_each(|x| self.rewrite(x)),
            Json::Object(all) => {
                for (key, x) in all.iter_mut() {
                    // "Three white mana" has a word in it, and {W} has none.
                    let in_words = key == "spent_of" && x["word"] == true;
                    if in_words || !NOT_WORDS.contains(&key.as_str()) && !is_one_word(key, x) {
                        self.rewrite(x);
                    }
                    if let ("create_token" | "change_tokens", Json::Object(token)) = (key.as_str(), x) {
                        let except = token.entry("except").or_insert_with(|| json!([]));
                        let new = NewWord {
                            token: true,
                            ..self.clone()
                        };
                        if let Json::Array(except) = except {
                            except.push(json!({ "change_word": new }));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn rewritten<T: Serialize + DeserializeOwned + Clone>(&self, x: &T) -> T {
        let Ok(old) = serde_json::to_value(x) else {
            return x.clone();
        };
        let mut new = old.clone();
        self.rewrite(&mut new);
        match new == old {
            true => x.clone(),
            false => serde_json::from_value(new).unwrap_or_else(|_| x.clone()),
        }
    }

    /// The ability with the new word. It is the same one each time, because
    /// abilities are told apart by where they are.
    fn in_ability(&self, a: &Arc<Ability>) -> Arc<Ability> {
        type Known = HashMap<(usize, NewWord), (Arc<Ability>, Arc<Ability>)>;
        thread_local! {
            static KNOWN: RefCell<Known> = RefCell::default();
        }
        let key = (Arc::as_ptr(a) as usize, self.clone());
        KNOWN.with_borrow_mut(|known| {
            if known.len() > 4_000 {
                known.clear();
            }
            // The old one is kept, too, so that nothing else can take its place.
            let (_, new) = known.entry(key).or_insert_with(|| {
                let new = self.rewritten(&**a);
                (a.clone(), if new == **a { a.clone() } else { Arc::new(new) })
            });
            new.clone()
        })
    }

    pub(crate) fn change(&self, c: &mut Characteristics) {
        // A token that is called something else than its types keeps that name.
        let named_after = c.name.split(' ').all(|w| c.subtypes.contains(w));
        if self.of != Topic::Color && c.subtypes.remove(&self.from) {
            c.subtypes.insert(self.to.clone());
        }
        if self.token {
            if self.of == Topic::CreatureType && named_after {
                let words = c.name.split(' ');
                let words = words.map(|w| if w == self.from { &*self.to } else { w });
                c.name = words.collect::<Vec<_>>().join(" ");
            }
            let color = |w: &str| Color::ALL.into_iter().find(|c| letter(*c) == w);
            if let (Topic::Color, Some(old), Some(new)) = (self.of, color(&self.from), color(&self.to)) {
                if c.colors.remove(&old) {
                    c.colors.insert(new);
                }
            }
        }
        // What a keyword stands for is not in the text, only what it is about.
        let old = std::mem::take(&mut c.keywords);
        let mut fixed = vec![];
        for k in old {
            let new = self.rewritten(&k);
            if new == k {
                fixed.extend(keyword_abilities(&k));
            }
            c.keywords.push(new);
        }
        c.enchant = self.rewritten(&c.enchant);
        for a in &mut c.abilities {
            if !fixed.iter().any(|f| Arc::ptr_eq(f, a)) {
                *a = self.in_ability(a);
            }
        }
    }

    pub(crate) fn in_body(&self, b: &Body) -> Body {
        self.rewritten(b)
    }

    /// The text of a spell that is on the stack.
    pub(crate) fn change_parts(&self, parts: &mut [Part]) {
        for p in parts {
            p.specs = self.rewritten(&p.specs);
            p.effects = self.rewritten(&p.effects);
        }
    }
}

impl TextBox {
    pub(crate) fn replace(&self, c: &mut Characteristics) {
        c.keywords = self.keywords.clone();
        c.abilities = self.abilities.clone();
        c.more_abilities = self.more;
        c.given.clear();
    }
}

impl Game {
    pub(crate) fn change_text(
        &mut self,
        what: &Sel,
        kinds: Vec<Topic>,
        (to, not): (Option<String>, Vec<String>),
        until: Duration,
        ctx: &EffectCtx,
    ) {
        let there = |id: &ObjectId| {
            let zone = self.objects.get(id).map(|o| o.zone);
            matches!(zone, Some(Zone::Battlefield | Zone::Stack))
        };
        let objects: Vec<ObjectId> = self.live(what, ctx).into_iter().filter(there).collect();
        if objects.is_empty() {
            return;
        }
        self.agenda.push(Task::Rewording(Box::new(Rewording {
            player: ctx.controller,
            objects,
            kinds,
            from: None,
            to,
            not,
            until,
            ctx: ctx.clone(),
        })));
    }

    pub(crate) fn go_on_rewording(&mut self, mut r: Rewording, answer: Option<Choice>) {
        let Some(from) = r.from.clone() else {
            if answer.is_some() {
                r.from = answer;
                return self.go_on_rewording(r, None);
            }
            let mut options: Vec<Choice> = r.kinds.iter().flat_map(|k| words_of(*k)).collect();
            // Another word has to take its place.
            options.retain(|o| !matches!(o, Choice::Word(w) if r.to.as_ref() == Some(w)));
            // The words that are there come first.
            let there = self.words_in(&r.objects);
            options.sort_by_key(|o| !written(o).is_some_and(|(_, w)| there.contains(&w)));
            let kind = DecisionKind::Choose {
                source: r.ctx.source,
                topic: Topic::OldWord,
                flips: vec![],
            };
            return self.ask(r.player, kind, options, Task::Rewording(Box::new(r)));
        };
        let Some((of, old)) = written(&from) else { return };
        let to = answer.or_else(|| r.to.clone().map(Choice::Word));
        let Some(to) = to else {
            let mut options = words_of(of);
            options.retain(|o| *o != from && !matches!(o, Choice::Word(w) if r.not.contains(w)));
            let kind = DecisionKind::Choose {
                source: r.ctx.source,
                topic: Topic::NewWord,
                flips: vec![],
            };
            return self.ask(r.player, kind, options, Task::Rewording(Box::new(r)));
        };
        let Some((_, to)) = written(&to) else { return };
        let word = NewWord {
            of,
            from: old,
            to,
            token: false,
        };
        for item in &mut self.stack {
            if item.is_spell() && r.objects.contains(&item.id) {
                // A copy of the spell has the old text (rule 707.2).
                item.printed.get_or_insert_with(|| item.parts.clone());
                word.change_parts(&mut item.parts);
            }
        }
        let gives = vec![Modification::ChangeWord(Box::new(word))];
        self.modify(r.objects, None, gives, r.until, &r.ctx);
    }

    /// The words that permanents put into the text of every spell.
    pub(crate) fn words_around(&self) -> Vec<NewWord> {
        if !self.rewords {
            return vec![];
        }
        let look = self.look();
        let mut out = vec![];
        for (id, c) in self.acting() {
            let gives = c.abilities.iter().filter_map(|a| match &**a {
                Ability::Static(s) => Some(&s.gives),
                _ => None,
            });
            let words = gives
                .flatten()
                .filter(|m| matches!(m, Modification::Chosen(ChosenAs::ColorWords)));
            for m in words {
                out.extend(
                    look.settled_choice(m, Pov::new(c.controller, id))
                        .into_iter()
                        .filter_map(|m| match m.into_owned() {
                            Modification::ChangeWord(w) => Some(*w),
                            _ => None,
                        }),
                );
            }
        }
        // Each of them counts twice: for permanents and for spells.
        let mut once: Vec<NewWord> = vec![];
        for w in out {
            if !once.contains(&w) {
                once.push(w);
            }
        }
        once
    }

    /// Writes the text of a spell again with the words as they are now.
    pub(crate) fn reword_spell(&self, item: &mut StackItem) {
        if !self.rewords || !item.is_spell() {
            return;
        }
        for (p, old) in item.parts.iter_mut().zip(item.printed.iter().flatten()) {
            (p.specs, p.effects) = (old.specs.clone(), old.effects.clone());
        }
        let about = self.floating.iter().filter(|f| f.objects.contains(&item.id));
        for m in about.flat_map(|f| &f.gives) {
            if let Modification::ChangeWord(word) = m {
                word.change_parts(&mut item.parts);
            }
        }
        for word in self.words_around() {
            word.change_parts(&mut item.parts);
        }
    }

    /// A part of the text of this, with the words that effects put into it.
    pub(crate) fn reworded<'a>(&self, id: ObjectId, f: &'a Filter) -> Cow<'a, Filter> {
        let about = self.floating.iter().filter(|x| x.objects.contains(&id));
        about.flat_map(|x| &x.gives).fold(Cow::Borrowed(f), |f, g| match g {
            Modification::ChangeWord(word) => Cow::Owned(word.rewritten(&*f)),
            _ => f,
        })
    }

    /// All strings in the texts of these, and with them the words that can be
    /// replaced.
    fn words_in(&self, objects: &[ObjectId]) -> Vec<String> {
        fn strings(x: &Json, db: &CardDb, out: &mut Vec<String>) {
            match x {
                Json::String(s) => out.push(s.clone()),
                Json::Array(all) => all.iter().for_each(|x| strings(x, db, out)),
                Json::Object(all) => {
                    let in_text = |(k, x): &(&String, &Json)| !NOT_WORDS.contains(&k.as_str()) && !is_one_word(k, x);
                    for (key, x) in all.iter().filter(in_text) {
                        strings(x, db, out);
                        let token = x["token"].as_str().filter(|_| key == "create_token");
                        if let Some(token) = token.and_then(|t| db.find(t)) {
                            let token = db.base(token);
                            out.extend(token.subtypes.iter().cloned());
                            out.extend(token.colors.iter().map(|c| letter(*c)));
                        }
                    }
                }
                _ => {}
            }
        }
        let look = self.look();
        let mut out = vec![];
        let mut words = |text: Json| strings(&text, &self.db, &mut out);
        for c in objects.iter().filter_map(|id| look.chars(*id)) {
            words(json!(c.subtypes));
            words(json!([c.keywords, c.abilities, c.enchant]));
        }
        for item in self.stack.iter().filter(|i| objects.contains(&i.id)) {
            for p in &item.parts {
                words(json!([p.specs, p.effects]));
            }
        }
        out
    }

    /// What its text says, with the effects that changed the text but without
    /// abilities that something gave it (rule 612.3).
    fn text_box(&mut self, id: ObjectId) -> Option<TextBox> {
        let coming = self.arrival(id).map(|a| (a.copies.clone(), a.side));
        let o = self.objects.get(&id)?;
        let mut c: Characteristics = match &coming {
            Some((Some(copied), _)) => (**copied.base(&self.db)).clone(),
            Some((None, side)) if o.zone != Zone::Stack => (**self.db.base(o.card.on_side(*side))).clone(),
            _ => (**self.db.base_of(o)).clone(),
        };
        // They are in the order in which they began.
        for f in self.floating.iter().filter(|f| f.objects.contains(&id)) {
            for g in f.gives.iter().filter(|g| layer_of(g) == Layer::Text) {
                c.modify(g, f.controller, fixed_numbers(g));
            }
        }
        Some(TextBox {
            keywords: c.keywords,
            abilities: c.abilities,
            more: c.more_abilities,
        })
    }

    /// Two creatures get the text box of the other one. Without both of them
    /// nothing happens.
    pub(crate) fn exchange_text(&mut self, what: &[Sel], until: Duration, ctx: &EffectCtx) {
        self.refresh();
        let mut ids: Vec<ObjectId> = vec![];
        for s in what {
            match s {
                Sel::This if self.is_arriving(ctx.source) => ids.push(ctx.source),
                s => ids.extend(self.on_battlefield(s, ctx)),
            }
        }
        ids.dedup();
        let [a, b] = ids[..] else { return };
        let (Some(of_a), Some(of_b)) = (self.text_box(a), self.text_box(b)) else {
            return;
        };
        for (id, text) in [(a, of_b), (b, of_a)] {
            let gives = vec![Modification::TextBox(Arc::new(text))];
            match self.arrival(id) {
                Some(a) => a.gives.push((gives, until.clone())),
                None => self.modify(vec![id], None, gives, until.clone(), ctx),
            }
        }
    }
}
