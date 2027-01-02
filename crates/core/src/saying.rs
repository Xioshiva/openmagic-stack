//! What effects are about to do, in a few words, for the questions that ask a
//! player whether they want that.

use crate::card::*;
use crate::cast::Numbered;
use crate::chars::Look;
use crate::db::mode_texts;
use crate::effects::EffectCtx;
use crate::game::{Game, Task};
use crate::picking::Selecting;
use crate::types::*;
use crate::wording::OUTLAWS;

/// X in a cost, before it is chosen.
const X: i32 = i32::MIN;

fn number(n: i32) -> String {
    if n == X {
        "X".into()
    } else {
        n.to_string()
    }
}

/// "a creature", "another artifact", "3 basic land cards". What a filter says
/// beyond types, colours and the like is left out.
fn some_of(f: &Filter, count: Option<i32>, thing: &str) -> String {
    let w = Words::of(f);
    let all = w.noun(thing);
    let (after, other) = (w.after, if w.other { "other " } else { "" });
    match count {
        Some(1) if w.other => format!("another {all}{after}"),
        Some(1) => format!("{} {all}{after}", article(&all)),
        Some(n) => format!("{} {other}{}{after}", number(n), plural(&all)),
        None => format!("some {other}{}{after}", plural(&all)),
    }
}

fn article(word: &str) -> &'static str {
    match word.chars().next() {
        Some(c) if "aeiouAEIOU8".contains(c) => "an",
        _ => "a",
    }
}

fn plural(word: &str) -> String {
    // "artifacts, creatures or lands", but "artifact or creature cards"
    if let Some((most, last)) = word.rsplit_once(" or ").filter(|w| !w.1.contains(' ')) {
        let most: Vec<String> = most.split(", ").map(plural).collect();
        return format!("{} or {}", most.join(", "), plural(last));
    }
    match word.strip_suffix('y') {
        Some(stem) if !stem.ends_with(['a', 'e', 'o']) => format!("{stem}ies"),
        _ if word.ends_with(['s', 'h']) => word.into(),
        _ if word.ends_with("lf") => format!("{}ves", word.trim_end_matches('f')),
        _ => format!("{word}s"),
    }
}

/// How often a thing is there.
fn times(n: Option<i32>, thing: &str) -> String {
    match n {
        Some(1) => format!("{} {thing}", article(thing)),
        Some(n) => format!("{} {}", number(n), plural(thing)),
        None => plural(thing),
    }
}

/// "A, B and C".
fn list(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// "draw step", and "combat phase" for its first step.
fn a_step(s: Step) -> &'static str {
    match s {
        Step::Untap => "untap step",
        Step::Upkeep => "upkeep step",
        Step::Draw => "draw step",
        Step::PrecombatMain | Step::PostcombatMain => "main phase",
        Step::BeginCombat => "combat phase",
        Step::DeclareAttackers | Step::DeclareBlockers | Step::FirstStrikeDamage => "combat step",
        Step::CombatDamage | Step::EndCombat => "combat step",
        Step::End => "end step",
        Step::Cleanup => "cleanup step",
    }
}

/// "put them into your hand" instead of "put it into your hand".
fn of_several(words: &str) -> String {
    let words = words.replace("its owner's hand", "their owners' hands");
    let them = |w| if w == "it" { "them" } else { w };
    words.split(' ').map(them).collect::<Vec<_>>().join(" ")
}

/// What was picked just before, maybe only if it still is of some kind.
fn is_picked(f: &Filter) -> bool {
    match f {
        Filter::Is(s) => **s == Sel::Picked,
        Filter::All(all) => all.first().is_some_and(is_picked),
        _ => false,
    }
}

/// "A, B or C".
fn one_of(all: &[String]) -> String {
    match all {
        [most @ .., last] if !most.is_empty() => format!("{} or {last}", most.join(", ")),
        _ => all.concat(),
    }
}

/// "Discard 2 cards", "Sacrifice 1 more creature".
pub(crate) fn so_many(verb: &str, thing: &str, left: u32, before: bool, up_to: bool) -> String {
    let things = if left == 1 { thing.into() } else { plural(thing) };
    match (left, before, up_to) {
        (1, false, false) => format!("{verb} {} {thing}.", article(thing)),
        (1, true, false) => format!("{verb} another {thing}."),
        (n, _, true) if n as usize >= 100 => format!("{verb} any number of {things}."),
        (n, false, true) => format!("{verb} up to {n} {things}."),
        (n, true, true) => format!("{verb} up to {n} more {things}."),
        (n, false, false) => format!("{verb} {n} {things}."),
        (n, true, false) => format!("{verb} {n} more {things}."),
    }
}

/// "mana value", "creature type".
fn a_quality(q: Quality) -> String {
    let mut words = String::new();
    for c in format!("{q:?}").chars() {
        if c.is_uppercase() && !words.is_empty() {
            words.push(' ');
        }
        words.extend(c.to_lowercase());
    }
    words
}

/// The parts of what a filter says.
#[derive(Default)]
struct Words {
    other: bool,
    yours: bool,
    before: Vec<String>,
    types: Vec<String>,
    after: String,
}

impl Words {
    fn of(f: &Filter) -> Self {
        let mut w = Words::default();
        w.add(f);
        w
    }

    fn noun(&self, thing: &str) -> String {
        let mut all = [&self.before[..], &self.types[..]].concat();
        if self.types.is_empty() || thing != "permanent" {
            all.push(thing.into());
        }
        all.join(" ")
    }

    fn add(&mut self, f: &Filter) {
        match f {
            Filter::All(all) => all.iter().for_each(|f| self.add(f)),
            Filter::Other => self.other = true,
            Filter::Supertype(s) => self.before.push(format!("{s:?}").to_lowercase()),
            Filter::Color(c) => self.before.push(c.name().into()),
            Filter::Colorless => self.before.push("colorless".into()),
            Filter::Tapped => self.before.push("tapped".into()),
            Filter::Attacking => self.before.push("attacking".into()),
            Filter::Blocking => self.before.push("blocking".into()),
            // "artifact creature", "Goblin creature"
            Filter::Type(CardType::Creature) | Filter::Token => self.types.push(word_of(f)),
            Filter::Type(_) | Filter::Subtype(_) => self.types.insert(0, word_of(f)),
            Filter::AnyOf(all) if all.iter().all(|f| !word_of(f).is_empty()) => {
                let is_noun = |f: &Filter| matches!(f, Filter::Type(_) | Filter::Subtype(_) | Filter::Token);
                let lasting =
                    |f: &Filter| matches!(f, Filter::Type(t) if !matches!(t, CardType::Instant | CardType::Sorcery));
                let words: Vec<String> = all.iter().map(word_of).collect();
                match all.iter().all(is_noun) {
                    true if all.len() > 4 && all.iter().all(lasting) => self.types.insert(0, "permanent".into()),
                    true if OUTLAWS.iter().all(|t| words.iter().any(|w| w == t)) => self.types.push("outlaw".into()),
                    true => self.types.insert(0, one_of(&words)),
                    false => self.before.push(one_of(&words)),
                }
            }
            Filter::Not(f) if matches!(**f, Filter::Keyword(_) | Filter::HasKeyword(_)) => {
                self.after += &format!(" without {}", keyword_of(f));
            }
            Filter::Not(f) if !word_of(f).is_empty() => {
                let word = word_of(f);
                let dash = if word.starts_with(char::is_uppercase) { "-" } else { "" };
                self.before.push(format!("non{dash}{word}"));
            }
            Filter::Controller(Who::You) => self.yours = true,
            Filter::Controller(Who::Opponent) => self.after += " an opponent controls",
            Filter::Not(f) if **f == Filter::Tapped => self.before.push("untapped".into()),
            Filter::ManaValueAtMost(v) => self.with_at("mana value", v, "less"),
            Filter::ManaValueAtLeast(v) => self.with_at("mana value", v, "more"),
            Filter::PowerAtMost(v) => self.with_at("power", v, "less"),
            Filter::PowerAtLeast(v) => self.with_at("power", v, "more"),
            Filter::ToughnessAtMost(v) => self.with_at("toughness", v, "less"),
            Filter::Keyword(_) | Filter::HasKeyword(_) => self.with(&keyword_of(f)),
            Filter::HasCounter(kind) => {
                let counter = format!("{kind} counter");
                self.with(&format!("{} {counter}", article(&counter)));
            }
            Filter::HasCounters => self.with("counters"),
            Filter::Named(name) => self.after += &format!(" named {name}"),
            _ => {}
        }
    }

    /// "with flying and power 3 or more"
    fn with(&mut self, what: &str) {
        let join = if self.after.contains(" with ") { "and" } else { "with" };
        self.after += &format!(" {join} {what}");
    }

    fn with_at(&mut self, what: &str, v: &Value, or: &str) {
        if let Value::N(n) = v {
            self.with(&format!("{what} {n} or {or}"));
        }
    }
}

fn keyword_of(f: &Filter) -> String {
    match f {
        Filter::Keyword(k) => k.name().replace('_', " "),
        Filter::HasKeyword(name) => name.replace('_', " "),
        _ => String::new(),
    }
}

fn word_of(f: &Filter) -> String {
    match f {
        Filter::Type(t) => t.word(),
        Filter::Subtype(s) => s.clone(),
        Filter::Supertype(s) => format!("{s:?}").to_lowercase(),
        Filter::Color(c) => c.name().into(),
        Filter::Token => "token".into(),
        _ => String::new(),
    }
}

/// What a cost asks for, for somebody who may pay it while something resolves.
pub(crate) fn to_pay(c: &Cost) -> String {
    let n = |v: &Value| match v {
        Value::N(n) => Some(*n),
        Value::X => Some(X),
        _ => None,
    };
    let place = |z: &Zone| match z {
        Zone::Hand => "your hand".into(),
        Zone::Graveyard => "your graveyard".into(),
        z => format!("{z:?}").to_lowercase(),
    };
    match c {
        Cost::Mana(_) | Cost::Generic(_) | Cost::ManaXTimes(_) | Cost::ItsMana { .. } => format!("pay {c}"),
        Cost::Sacrifice {
            what,
            count,
            power: None,
        } => format!("sacrifice {}", some_of(what, n(count), "permanent")),
        Cost::Discard { what, count, random } => {
            let how = if *random { " at random" } else { "" };
            format!("discard {}{how}", some_of(what, n(count), "card"))
        }
        Cost::Reveal { what, count } => format!("reveal {}", some_of(what, n(count), "card")),
        Cost::Exile {
            what,
            from,
            count,
            mana_value: None,
            until: None,
            or_from: None,
            top: false,
        } => match from {
            Zone::Battlefield => format!("exile {}", some_of(what, n(count), "permanent")),
            from => format!("exile {} from {}", some_of(what, n(count), "card"), place(from)),
        },
        Cost::Exile {
            what,
            from: Zone::Battlefield,
            count,
            mana_value: None,
            until: None,
            or_from: Some(other),
            ..
        } => {
            let what = some_of(what, n(count), "card");
            format!("exile {what} from the battlefield or {}", place(other))
        }
        Cost::Exile {
            what,
            from,
            mana_value: Some(v),
            until: None,
            or_from: None,
            ..
        } => {
            let least = n(v).map_or("X".into(), number);
            let what = some_of(what, None, "card").replacen("some", "any number of", 1);
            format!(
                "exile {what} with total mana value {least} or more from {}",
                place(from)
            )
        }
        Cost::Behold { what, count, exile, .. } => {
            let how = match (exile, n(count)) {
                (false, _) => "",
                (true, Some(1)) => " and exile it",
                (true, _) => " and exile them",
            };
            format!(
                "behold {}{how}",
                some_of(what, n(count), "permanent").replace(" permanent", "")
            )
        }
        Cost::PromiseOpponent => "promise a gift to an opponent".into(),
        Cost::ExileTop(Value::N(1)) => "exile the top card of your library".into(),
        Cost::ExileTop(v) => format!("exile {} from the top of your library", times(n(v), "card")),
        Cost::RemoveCounters { kind, count, .. } => {
            let kind = kind.as_ref().map_or(String::new(), |k| format!("{k} "));
            format!("remove {}", times(n(count), &format!("{kind}counter")))
        }
        Cost::AddCounters {
            kind, count, on: None, ..
        } => {
            format!("put {} on it", times(n(count), &format!("{kind} counter")))
        }
        Cost::AddCounters {
            kind,
            count,
            on: Some(f),
            ..
        } => {
            let what = times(n(count), &format!("{kind} counter"));
            format!("put {what} on {}", some_of(f, Some(1), "permanent"))
        }
        Cost::Return { what, count } => {
            let what = some_of(what, n(count), "permanent");
            format!(
                "return {what} to {} owner's hand",
                if n(count) == Some(1) { "its" } else { "their" }
            )
        }
        Cost::TapOthers {
            what,
            count,
            power: None,
        } => format!("tap {}", some_of(what, n(count), "permanent")),
        Cost::Unattach { what, count } => format!("unattach {}", some_of(what, n(count), "permanent")),
        Cost::Put {
            what,
            count,
            from,
            to,
            bottom,
            ..
        } => {
            let to = match to {
                Zone::Graveyard => "into the graveyard".into(),
                Zone::Library if *bottom => "on the bottom of the library".into(),
                Zone::Library => "on top of the library".into(),
                to => format!("into {}", place(to)),
            };
            format!("put {} from {} {to}", some_of(what, n(count), "card"), place(from))
        }
        Cost::UntapOthers { what, count } => format!("untap {}", some_of(what, n(count), "permanent")),
        Cost::OneOf(all) => {
            let one = |c: &Costs| all_to_pay(c);
            all.iter().map(one).collect::<Vec<_>>().join(" or ")
        }
        c => c.plain(),
    }
}

/// The effects in a cost, and how often they happen: cumulative upkeep asks for
/// them once for each counter.
pub(crate) fn done_to_pay(costs: &Costs) -> Option<(&[Effect], usize)> {
    let mut all = costs.0.iter().filter_map(|c| match c {
        Cost::Do(all) => Some(&all[..]),
        _ => None,
    });
    all.next().map(|first| (first, 1 + all.count()))
}

pub(crate) fn all_to_pay(costs: &Costs) -> String {
    let shown = |c: &&Cost| {
        !matches!(
            c,
            Cost::Named(_) | Cost::NonzeroX | Cost::XAtMost(_) | Cost::XIsOneOf { .. }
        )
    };
    let most = costs.0.iter().find_map(|c| match c {
        Cost::XAtMost(Value::N(n)) => Some(*n),
        _ => None,
    });
    let limited = |w: String| match most {
        Some(n) if w.contains("{X}") => format!("{w} (X can't be more than {n})"),
        Some(n) => w.replace("any number of times", &format!("up to {n} times")),
        None => w,
    };
    // Cumulative upkeep asks for the same life again and again.
    let life = |c: &Cost| match c {
        Cost::PayLife(Value::N(n)) => Some(*n),
        _ => None,
    };
    let all: i32 = costs.0.iter().filter_map(life).sum();
    let words = costs.0.iter().filter(shown).filter(|c| life(c).is_none()).map(to_pay);
    let mut words: Vec<String> = words.map(limited).filter(|w| !w.is_empty()).collect();
    if all > 0 {
        words.push(to_pay(&Cost::PayLife(Value::N(all))));
    }
    list(&words)
}

/// What is known where a few words are looked for.
struct Saying<'a> {
    game: &'a Game,
    look: Look<'a>,
    ctx: &'a EffectCtx,
    /// The player who reads it.
    reader: PlayerId,
    /// Who does what "you" do.
    asked: PlayerId,
    /// The targets of a part that is still to come.
    targets: Option<&'a [TargetSpec]>,
    /// What was chosen before is on the battlefield.
    permanents: bool,
}

/// What could be said about an effect.
enum Said {
    Words(String),
    /// Nobody would notice it.
    Nothing,
    Unknown,
}

fn say(words: Option<String>) -> Said {
    words.map_or(Said::Unknown, Said::Words)
}

impl Game {
    /// What can still be picked, as far as more is said about it than how many:
    /// "an artifact or a creature" and "with different names".
    pub(crate) fn say_picks(&self, s: &Selecting) -> (Option<String>, Option<String>) {
        let zone = s.open.first().and_then(|id| self.objects.get(id)).map(|o| o.zone);
        let thing = match zone {
            Some(Zone::Battlefield) => "permanent",
            Some(Zone::Stack) => "spell",
            _ => "card",
        };
        let kind = some_of(s.kind.as_ref().unwrap_or(&Filter::Any), Some(1), thing);
        match s.limit.clone() {
            Some(PickLimit::EachOf(_)) => {
                let kinds = self.kinds_left(s);
                let mut kinds: Vec<String> = kinds.iter().map(|k| some_of(k, Some(1), thing)).collect();
                kinds.dedup();
                ((!kinds.is_empty()).then(|| one_of(&kinds)), None)
            }
            Some(PickLimit::Total { of, at_most }) => {
                let most = self.look().value(&at_most, &s.ctx);
                (Some(kind), Some(format!("with total {} {most} or less", a_quality(of))))
            }
            Some(PickLimit::Different(of)) => (Some(kind), Some(format!("with different {}", plural(&a_quality(of))))),
            Some(PickLimit::Same(of)) => {
                let of = a_quality(of);
                (Some(kind), Some(format!("that share {} {of}", article(&of))))
            }
            None if s.gone => (Some("a source of damage".into()), None),
            None => (Some(kind), None),
        }
    }

    /// What a numbered option stands for while something is cast or used.
    pub(crate) fn say_numbered(&self, n: usize) -> Option<String> {
        let Some(Task::Cast(c)) = self.agenda.last() else {
            return None;
        };
        match c.numbered(n)? {
            Numbered::Cost(costs) => Some(all_to_pay(costs)),
            Numbered::Mode(m) if !m.text.is_empty() => Some(m.text.clone()),
            Numbered::Mode(m) => {
                if let Some(text) = self.own_words(&c.ctx, n, c.modes()) {
                    return Some(text);
                }
                let you = c.ctx.controller;
                let saying = Saying {
                    targets: Some(&m.targets),
                    ..self.saying(&c.ctx, (you, you))
                };
                saying.all(&m.effects, false).filter(|w| !w.is_empty())
            }
        }
    }

    /// What the card's own description says about one of its `all` modes.
    fn own_words(&self, ctx: &EffectCtx, mode: usize, all: usize) -> Option<String> {
        let text = match ctx.ability {
            Some(_) => self.text_of(ctx),
            None => self.db.spell_text(self.look().object(ctx.source)?.face())?.into(),
        };
        mode_texts(&text, all)?.get(mode).map(|t| t.to_string())
    }

    fn saying<'a>(&'a self, ctx: &'a EffectCtx, (reader, asked): (PlayerId, PlayerId)) -> Saying<'a> {
        Saying {
            game: self,
            look: self.look(),
            ctx,
            reader,
            asked,
            targets: None,
            permanents: false,
        }
    }

    /// "draw a card, then discard a card", or nothing if there are no words for
    /// it. `who` reads it, and who does it. `chosen` if something has been
    /// chosen before, which is "it" here, and whether that is a permanent.
    pub(crate) fn say_effects(
        &self,
        effects: &[Effect],
        ctx: &EffectCtx,
        who: (PlayerId, PlayerId),
        chosen: Option<bool>,
    ) -> Option<String> {
        let saying = Saying {
            permanents: chosen == Some(true),
            ..self.saying(ctx, who)
        };
        saying.all(effects, chosen.is_some()).filter(|w| !w.is_empty())
    }
}

impl Saying<'_> {
    fn all(&self, effects: &[Effect], mut done: bool) -> Option<String> {
        let mut words: Vec<String> = vec![];
        // Whether what was picked is more than one.
        let mut several = false;
        for e in effects {
            match self.one(e, done) {
                Said::Words(w) if w.is_empty() => {}
                Said::Words(w) if several => words.push(of_several(&w)),
                Said::Words(w) => words.push(w),
                Said::Nothing => continue,
                Said::Unknown if words.is_empty() => return None,
                Said::Unknown => return Some(format!("{}, and more", words.join(", then "))),
            }
            if let Effect::Pick(p) = e {
                several = self.number(&p.count, done).is_some_and(|n| n > 1);
            }
            done = true;
        }
        Some(words.join(", then "))
    }

    fn number(&self, v: &Value, done: bool) -> Option<i32> {
        match v {
            Value::N(n) => Some(*n),
            // It may be chosen with the cost that is being asked about.
            Value::X if self.ctx.x == 0 => None,
            _ if done || self.targets.is_some() => None,
            v => Some(self.look.value(v, self.ctx)),
        }
    }

    /// What these are called. Nothing, if it is not known yet.
    fn things(&self, s: &Sel, done: bool) -> Option<String> {
        match s {
            Sel::Last | Sel::Moved | Sel::MovedTo(_) | Sel::Picked if done => return Some("it".into()),
            Sel::Rest | Sel::Dug if done => return Some("the rest".into()),
            Sel::Except(_, kept) if done && **kept == Sel::Picked => return Some("the rest".into()),
            Sel::This | Sel::That | Sel::Those | Sel::ThatPlayer | Sel::Host | Sel::Aimed | Sel::You => {}
            Sel::EachOpponent => return Some("each opponent".into()),
            Sel::EachPlayer => return Some("each player".into()),
            Sel::Target(i) => {
                if let Some(t) = self.targets {
                    return Some(Saying::target(&t.get(*i)?.what));
                }
            }
            Sel::Each(f) => {
                let w = Words::of(f);
                let (other, yours) = (
                    if w.other { "other " } else { "" },
                    if w.yours { " you control" } else { "" },
                );
                return Some(format!("each {other}{}{}{yours}", w.noun("permanent"), w.after));
            }
            Sel::CardsIn {
                zone: Zone::Exile,
                who,
                filter,
            } if **who == Sel::EachPlayer => {
                let w = Words::of(filter);
                return Some(format!("each {}{} in exile", w.noun("card"), w.after));
            }
            Sel::Together(all) => {
                let all: Option<Vec<String>> = all.iter().map(|s| self.things(s, done)).collect();
                return all.map(|all| list(&all));
            }
            _ if done => return None,
            _ => {}
        }
        let name = |t: &Target| match t {
            Target::Player(p) if *p == self.reader => "you".into(),
            Target::Player(p) => p.to_string(),
            Target::Object(o) => self.game.name_for(self.reader, *o),
        };
        let all = self.look.select(s, self.ctx);
        let mut names: Vec<String> = all.iter().map(name).collect();
        names.dedup();
        match (names.len(), all.len()) {
            (0, _) => None,
            (1, 1) | (2..=3, 2..=3) => Some(list(&names)),
            (_, n) => Some(format!("{n} {}", if names == ["a card"] { "cards" } else { "of them" })),
        }
    }

    fn target(what: &TargetKind) -> String {
        match what {
            TargetKind::AnyTarget => "any target".into(),
            TargetKind::Player(Who::Opponent) => "an opponent".into(),
            TargetKind::Player(_) | TargetKind::PlayerWho(_) => "a player".into(),
            TargetKind::Permanent(f) => some_of(f, Some(1), "permanent"),
            TargetKind::Spell(f) => some_of(f, Some(1), "spell"),
            TargetKind::Ability(_) => "an ability".into(),
            TargetKind::CardIn { zone, filter } => {
                let from = match zone {
                    Zone::Graveyard => "a graveyard",
                    Zone::Hand => "a hand",
                    Zone::Library => "a library",
                    _ => "exile",
                };
                format!("{} from {from}", some_of(filter, Some(1), "card"))
            }
            TargetKind::AnyOf(all) => {
                let mut all: Vec<String> = all.iter().map(Saying::target).collect();
                all.dedup();
                all.join(" or ")
            }
        }
    }

    /// "draw 2 cards", "have Player 2 draw 2 cards".
    fn deed(&self, who: &Sel, verb: &str, what: String) -> Option<String> {
        let all = match self.targets {
            Some(t) if matches!(who, Sel::Target(_)) => {
                let Sel::Target(i) = who else { return None };
                let who = Saying::target(&t.get(*i)?.what);
                return Some(format!("have {who} {verb}{what}"));
            }
            _ => self.look.players(who, self.ctx),
        };
        match &all[..] {
            [] => None,
            [p] if *p == self.asked => Some(format!("{verb}{what}")),
            all => {
                let all = match who {
                    Sel::EachOpponent if all.len() > 1 => "each opponent".into(),
                    Sel::EachPlayer => "each player".into(),
                    _ => list(&all.iter().map(|p| p.to_string()).collect::<Vec<_>>()),
                };
                Some(format!("have {all} {verb}{what}"))
            }
        }
    }

    /// Whether this is something on the battlefield, as far as is known.
    fn is_permanent(&self, s: &Sel, done: bool) -> bool {
        match (s, self.targets) {
            (Sel::Target(i), Some(t)) => t.get(*i).is_some_and(|t| matches!(t.what, TargetKind::Permanent(_))),
            (Sel::Each(_), _) => true,
            (Sel::Last | Sel::Picked | Sel::Except(..), _) if done => self.permanents,
            _ => {
                let all = self.look.objects(s, self.ctx);
                all.iter().any(|o| self.game.battlefield.contains(o))
            }
        }
    }

    fn on(&self, verb: &str, s: &Sel, done: bool, rest: &str) -> Said {
        say(self.things(s, done).map(|w| format!("{verb} {w}{rest}")))
    }

    fn one(&self, e: &Effect, done: bool) -> Said {
        let count = |v: &Value, thing: &str| format!(" {}", times(self.number(v, done), thing));
        let much = |v: &Value| self.number(v, done).map_or(String::new(), |n| format!("{n} "));
        match e {
            Effect::Draw { who, count: n } => say(self.deed(who, "draw", count(n, "card"))),
            Effect::Mill { who, count: n } => say(self.deed(who, "mill", count(n, "card"))),
            Effect::Discard { who, count: n, random } => {
                let how = if *random { " at random" } else { "" };
                say(self.deed(who, "discard", count(n, "card") + how))
            }
            Effect::GainLife { who, amount } => say(self.deed(who, "gain", format!(" {}life", much(amount)))),
            Effect::LoseLife { who, amount } => say(self.deed(who, "lose", format!(" {}life", much(amount)))),
            Effect::SetLife { who, to } => {
                let whose = match &self.look.players(who, self.ctx)[..] {
                    [p] if *p == self.asked => "your".to_string(),
                    [p] => format!("{p}'s"),
                    _ => return Said::Unknown,
                };
                let to = self.number(to, done);
                say(to.map(|to| format!("set {whose} life total to {to}")))
            }
            Effect::GetCounters { who, kind, count: n } => {
                say(self.deed(who, "get", count(n, &format!("{kind} counter"))))
            }
            Effect::Sacrifice {
                who,
                what,
                count: n,
                any_number: false,
                ..
            } => say(self.deed(
                who,
                "sacrifice",
                format!(" {}", some_of(what, self.number(n, done), "permanent")),
            )),
            Effect::SacrificeObjects(s) => self.on("sacrifice", s, done, ""),
            Effect::ControllerSacrifices(s) if done => self.on("sacrifice", s, done, ""),
            Effect::Search {
                who, what, count: n, ..
            } => say(self.deed(
                who,
                "search",
                format!(" for {}", some_of(what, self.number(n, done), "card")),
            )),
            Effect::Shuffle(who) => say(self.deed(who, "shuffle", String::new())),
            Effect::Damage { amount, to, .. } => {
                let to = self.things(to, done);
                say(to.map(|to| format!("deal {}damage to {to}", much(amount))))
            }
            Effect::Destroy(s) => self.on("destroy", s, done, ""),
            Effect::Exile(s) => self.on("exile", s, done, ""),
            Effect::ExileFaceDown { what, .. } => self.on("exile", what, done, " face down"),
            Effect::DiscardCards(s) => self.on("discard", s, done, ""),
            Effect::PhaseOut(p) => self.on("have", &p.what, done, " phase out"),
            Effect::CopyCards { what, into: None, .. } => self.on("copy", what, done, ""),
            Effect::Manifest { what, cloak, .. } => self.on(if *cloak { "cloak" } else { "manifest" }, what, done, ""),
            // What is picked just before this is the first pile.
            Effect::ChoosePile { .. } if done => Said::Words("make them one pile and the rest the other".into()),
            Effect::ChangeDamage { how, .. } if done && is_picked(&how.from) => {
                Said::Words(match (&how.prevent, &how.onto) {
                    (Some(_), _) => "prevent damage from it".into(),
                    (_, Some(_)) => "redirect damage from it".into(),
                    _ => "change the damage it deals".into(),
                })
            }
            Effect::ExileUntilLeaves(s) => {
                let until = format!(" until {} leaves", self.game.name(self.ctx.source));
                self.on("exile", s, done, &until)
            }
            Effect::Tap(s) => self.on("tap", s, done, ""),
            Effect::Untap(s) => self.on("untap", s, done, ""),
            Effect::Transform(s) => self.on("transform", s, done, ""),
            Effect::TurnFaceUp(s) => self.on("turn", s, done, " face up"),
            Effect::TurnFaceDown(s) => self.on("turn", s, done, " face down"),
            Effect::Reveal(s) => self.on("reveal", s, done, ""),
            Effect::LookAt(s) => self.on("look at", s, done, ""),
            Effect::ExtraTurn(who) => say(self.deed(who, "take", " an extra turn".into())),
            Effect::Poison { who, count: n } => say(self.deed(who, "get", count(n, "poison counter"))),
            Effect::MayPlay { what, .. } => self.on("be allowed to play", what, done, ""),
            Effect::ExchangeControl(all) => {
                let all: Option<Vec<String>> = all.iter().map(|s| self.things(s, done)).collect();
                say(all.map(|all| format!("exchange control of {}", list(&all))))
            }
            Effect::RemoveCounters {
                from,
                kind: Some(kind),
                count: n,
                up_to: false,
            } => {
                let what = count(n, &format!("{kind} counter"));
                say(self.things(from, done).map(|from| format!("remove{what} from {from}")))
            }
            Effect::RemoveAllCounters { from, kind } => {
                let kind = kind.as_ref().map_or(String::new(), |k| format!("{k} "));
                self.on(&format!("remove all {kind}counters from"), from, done, "")
            }
            Effect::MoveCounters {
                from,
                to,
                kind: Some(kind),
                count: Some(n),
                up_to: false,
            } => {
                let what = count(n, &format!("{kind} counter"));
                let places = self.things(from, done).zip(self.things(to, done));
                say(places.map(|(from, to)| format!("move{what} from {from} to {to}")))
            }
            Effect::PreventDamage { to, amount } => {
                let to = self.things(to, done);
                say(to.map(|to| format!("prevent the next {}damage to {to}", much(amount))))
            }
            Effect::ExchangeLife(a, b) => {
                let both = self.things(a, done).zip(self.things(b, done));
                say(both.map(|(a, b)| format!("exchange the life totals of {a} and {b}")))
            }
            Effect::NewTargets(s) => self.on("choose new targets for", s, done, ""),
            Effect::ChangeTargets {
                of,
                to: None,
                random: false,
                ..
            } => self.on("change the target of", of, done, ""),
            Effect::Reselect { what, .. } => self.on("choose again what is attacked by", what, done, ""),
            Effect::DigUntil {
                who,
                until,
                count: n,
                by_mana_value: false,
                exile,
                ..
            } => {
                let verb = if *exile { "exile" } else { "reveal" };
                let until = some_of(until, self.number(n, done), "card");
                say(self.deed(who, verb, format!(" cards from the library until there is {until}")))
            }
            Effect::Choose {
                who,
                what,
                random: false,
                ..
            } => {
                let what = match what {
                    ChooseWhat::Player(_) => "a player".into(),
                    ChooseWhat::Number(..) => "a number".into(),
                    ChooseWhat::Color | ChooseWhat::Colors(_) => "a colour".into(),
                    ChooseWhat::CreatureType => "a creature type".into(),
                    ChooseWhat::Name(_) => "a card name".into(),
                    ChooseWhat::Word(all) if all.len() < 4 => all.join(" or "),
                    _ => return Said::Unknown,
                };
                say(self.deed(who, "choose", format!(" {what}")))
            }
            Effect::AddMana { mana, .. } => match &mana[..] {
                [one] => Said::Words(format!("add {one}")),
                _ => Said::Words("add mana".into()),
            },
            Effect::Pick(p) if p.who == Sel::You => {
                let what = some_of(&p.what, self.number(&p.count, done), "card");
                match &p.from {
                    Sel::Each(f) => Said::Words(format!(
                        "choose {}",
                        some_of(f, self.number(&p.count, done), "permanent")
                    )),
                    Sel::DamageSources => Said::Words(format!(
                        "choose {}",
                        some_of(&p.what, self.number(&p.count, done), "source of damage")
                    )),
                    _ if p.search => Said::Words(format!("search for {what}")),
                    _ => Said::Words(format!("choose {what}")),
                }
            }
            Effect::ReturnToHand(s) => match self.is_permanent(s, done) {
                true => self.on("return", s, done, " to its owner's hand"),
                false => self.on("put", s, done, " into your hand"),
            },
            Effect::PutIntoGraveyard(s) => self.on("put", s, done, " into the graveyard"),
            Effect::Enter { tapped: true, .. } => Said::Words("have it enter tapped".into()),
            Effect::Enter {
                instead: Some(Zone::Graveyard),
                ..
            } => self.on("put", &Sel::This, done, " into the graveyard instead"),
            Effect::Enter {
                attached_to: Some(to), ..
            } => say(self
                .things(to, done)
                .map(|to| format!("have it enter attached to {to}"))),
            Effect::PutOntoBattlefield {
                what,
                face_down,
                transformed,
                ..
            } => {
                let how = match (face_down, transformed) {
                    (Some(_), _) => " onto the battlefield face down",
                    (_, true) => " onto the battlefield transformed",
                    _ => " onto the battlefield",
                };
                self.on("put", what, done, how)
            }
            Effect::PutOnLibrary {
                what,
                bottom,
                shuffled,
                under,
                ..
            } => {
                let place = match (bottom, shuffled, under) {
                    (_, true, _) => " into the library and shuffle",
                    (true, ..) => " on the bottom of the library",
                    (_, _, Value::N(0)) => " on top of the library",
                    _ => " into the library, close to the top",
                };
                self.on("put", what, done, place)
            }
            Effect::ShuffleIntoLibrary(s) => self.on("shuffle", s, done, " into the library"),
            Effect::PutCounters { on, kind, count: n } if !matches!(kind.as_str(), "that" | "chosen") => {
                let what = count(n, &format!("{kind} counter"));
                let what = what.trim_start();
                say(self.things(on, done).map(|on| format!("put {what} on {on}")))
            }
            Effect::CreateToken {
                token, count: n, who, ..
            } => {
                let mut name: Vec<&str> = vec![];
                let mut words = token.split(' ');
                let pt = loop {
                    match words.next() {
                        Some(w) if w.contains('/') => break format!("{w} "),
                        Some(w) => name.push(w),
                        None => break String::new(),
                    }
                };
                let token = format!("{pt}{} token", name.join(" "));
                say(self.deed(who, "create", count(n, &token)))
            }
            Effect::CreateCopy { of, .. } => self.on("create a token that is a copy of", of, done, ""),
            Effect::CreateTogether(all) => say(self.all(all, done)),
            Effect::CopySpell { what, .. } => self.on("copy", what, done, ""),
            Effect::Counter(s) => self.on("counter", s, done, ""),
            Effect::CounterUnlessPays { what, cost } => match all_to_pay(cost).strip_prefix("pay ") {
                Some(cost) => self.on("counter", what, done, &format!(" unless its controller pays {cost}")),
                None => Said::Unknown,
            },
            Effect::Cast {
                who,
                what: Sel::CardsIn { zone, filter, .. },
                count: Some(Value::N(1)),
                ..
            } => {
                let zone = format!("{zone:?}").to_lowercase();
                say(self.deed(
                    who,
                    "cast",
                    format!(" {} from the {zone}", some_of(filter, Some(1), "card")),
                ))
            }
            Effect::Cast { what, .. } => self.on("cast", what, done, ""),
            Effect::BecomeCopy { what, of, .. } => say(match (self.things(what, done), self.things(of, done)) {
                (Some(what), Some(of)) => Some(format!("make {what} a copy of {of}")),
                _ => None,
            }),
            Effect::Attach { what, to } => say(match (self.things(what, done), self.things(to, done)) {
                (Some(what), Some(to)) => Some(format!("attach {what} to {to}")),
                _ => None,
            }),
            Effect::Fight(a, b) => say(match (self.things(a, done), self.things(b, done)) {
                (Some(a), Some(b)) => Some(format!("{a} and {b} fight")),
                _ => None,
            }),
            Effect::Modify { what, gives, .. } => say(self.change(what, gives, done)),
            Effect::GiveControl { what, to: None, .. } => self.on("gain control of", what, done, ""),
            Effect::GiveControl { what, to: Some(to), .. } => {
                let both = self.things(to, done).zip(self.things(what, done));
                say(both.map(|(to, what)| format!("give {to} control of {what}")))
            }
            Effect::Pair { what, with } => {
                let both = self.things(what, done).zip(self.things(with, done));
                say(both.map(|(a, b)| format!("pair {a} with {b}")))
            }
            Effect::FlipCard { at, .. } => {
                let what = self.game.name_for(self.reader, self.ctx.source);
                say(self.things(at, done).map(|at| format!("flip {what} towards {at}")))
            }
            Effect::LoseGame(who) => say(self.deed(who, "lose", " the game".into())),
            Effect::WinGame => Said::Words("win the game".into()),
            Effect::SkipTurn(who) => say(self.deed(who, "skip", " the next turn".into())),
            Effect::SkipStep { who, step, .. } => say(self.deed(who, "skip", format!(" the next {}", a_step(*step)))),
            Effect::LoseCounters { who, kind, count: n } => {
                let kind = kind.as_ref().map_or(String::new(), |k| format!("{k} "));
                let what = match n {
                    Some(n) => count(n, &format!("{kind}counter")),
                    None => format!(" all {kind}counters"),
                };
                say(self.deed(who, "lose", what))
            }
            // It says what, and when stands on the card.
            Effect::Later {
                effects,
                targets,
                every: false,
                ..
            } if targets.is_empty() => say(self.all(effects, done).filter(|w| !w.is_empty()).map(|w| w + " later")),
            Effect::Proliferate => Said::Words("proliferate".into()),
            Effect::Again => Said::Words("do it again".into()),
            Effect::FlipCoins { who, coins } => say(self.deed(who, "flip", count(&coins.count, "coin"))),
            Effect::Scry(v) => Said::Words(format!("scry {}", much(v)).trim_end().into()),
            Effect::TheyScry { who, count: n, surveil } => {
                let verb = if *surveil { "surveil" } else { "scry" };
                say(self.deed(who, verb, format!(" {}", much(n)).trim_end().into()))
            }
            Effect::Surveil(v) => Said::Words(format!("surveil {}", much(v)).trim_end().into()),
            Effect::Action(a) => Said::Words(a.name.replace('_', " ")),
            Effect::WhenYouDo(body) if !body.modes.is_empty() => Said::Words("choose what it does".into()),
            Effect::WhenYouDo(body) => {
                let later = Saying {
                    look: self.game.look(),
                    targets: Some(&body.targets),
                    ..*self
                };
                say(later.all(&body.effects, false))
            }
            Effect::May { effects, otherwise, .. } => {
                let (a, b) = (self.all(effects, done), self.all(otherwise, done));
                say(a.map(|a| match b {
                    Some(b) if !b.is_empty() => format!("{a} or {b}"),
                    _ => a,
                }))
            }
            Effect::If {
                condition,
                then,
                otherwise,
            } => {
                // After something has happened it is mostly about whether it has.
                let yes = done || self.targets.is_some() || self.look.condition(condition, self.ctx);
                say(self.all(if yes { then } else { otherwise }, done))
            }
            Effect::Does { .. } | Effect::Note(_) | Effect::NoteObjects(_) | Effect::AddUp(_) => Said::Nothing,
            _ => Said::Unknown,
        }
    }

    /// "4/4 red Dragon creature with flying", for changes of what something is.
    fn kind_it_gets(&self, gives: &[Modification], done: bool) -> Option<String> {
        let lower = |x: String| x.to_lowercase();
        let (mut size, mut colors, mut kinds, mut types, mut with) = (None, vec![], vec![], vec![], vec![]);
        for m in gives {
            match m {
                Modification::SetPt(Some(p), Some(t)) => {
                    size = Some(format!("{}/{}", self.number(p, done)?, self.number(t, done)?))
                }
                Modification::AddColor(c) => colors.push(c.name().into()),
                Modification::SetColors(all) => colors.extend(all.iter().map(|c| c.name().to_string())),
                Modification::AddSubtype(t) => kinds.push(t.clone()),
                Modification::SetCreatureTypes(all) => kinds.extend(all.iter().cloned()),
                Modification::AddType(t) => types.push(lower(format!("{t:?}"))),
                Modification::SetTypes(all) => types.extend(all.iter().map(|t| lower(format!("{t:?}")))),
                Modification::AddKeyword(k) => with.push(serde_json::to_value(k).ok()?.as_str()?.replace('_', " ")),
                _ => return None,
            }
        }
        if kinds.is_empty() && types.is_empty() {
            return None;
        }
        types.reverse();
        let mut words: Vec<String> = size.into_iter().chain(colors).chain(kinds).chain(types).collect();
        if !with.is_empty() {
            words.push(format!("with {}", list(&with)));
        }
        Some(words.join(" "))
    }

    /// "give Hill Giant +2/+2 and flying", for changes that have short words.
    fn change(&self, what: &Sel, gives: &[Modification], done: bool) -> Option<String> {
        match gives {
            [Modification::GainControl] => return Some(format!("gain control of {}", self.things(what, done)?)),
            [Modification::Mark(word)] => {
                let the = if word.ends_with("pile") { "the " } else { "" };
                return Some(format!("make {} {the}{word}", self.things(what, done)?));
            }
            _ => {}
        }
        if let [Modification::AddSupertype(t)] = gives {
            let word = format!("{t:?}").to_lowercase();
            return Some(format!("make {} {word}", self.things(what, done)?));
        }
        if let [Modification::RemoveSupertype(t)] = gives {
            let word = format!("{t:?}").to_lowercase();
            return Some(format!("make {} no longer {word}", self.things(what, done)?));
        }
        if let Some(kind) = self.kind_it_gets(gives, done) {
            return Some(format!("make {} {} {kind}", self.things(what, done)?, article(&kind)));
        }
        let mut more = false;
        let given = gives.iter().filter_map(|m| match m {
            Modification::AddPt(p, t) => Some(format!("{:+}/{:+}", self.number(p, done)?, self.number(t, done)?)),
            Modification::AddKeyword(k) => serde_json::to_value(k).ok()?.as_str().map(|k| k.replace('_', " ")),
            _ => {
                more = true;
                None
            }
        });
        let mut given: Vec<String> = given.collect();
        if given.is_empty() {
            return None;
        }
        if more {
            given.push("more".into());
        }
        Some(format!("give {} {}", self.things(what, done)?, list(&given)))
    }
}
