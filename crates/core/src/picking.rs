//! Showing cards, and choosing among cards or permanents without targeting
//! them: "look at the top five cards of your library", "you choose a nonland
//! card from it", "return a land you control to its owner's hand".

use crate::card::*;
use crate::decision::*;
use crate::effects::{EffectCtx, Pick, PickThen};
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};

/// What the next effect does for somebody who looks at cards.
#[derive(Clone, Copy, PartialEq)]
enum Next {
    /// It asks them something while they see the cards.
    Asks,
    /// It also shows them the cards, even if there is nothing to choose.
    Shows,
}

/// Choosing some of these, one at a time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Selecting {
    pub player: PlayerId,
    /// They are searching their own library, and maybe other places with it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub searching: bool,
    pub ctx: EffectCtx,
    /// Everything it is chosen from, and what can still be chosen.
    all: Vec<ObjectId>,
    pub open: Vec<ObjectId>,
    pub picked: Vec<ObjectId>,
    min: u32,
    max: u32,
    pub limit: Option<PickLimit>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    most: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    apart: bool,
    reveal: bool,
    /// What the effect lets them choose, for the words of the question.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<Filter>,
    /// It is a source of damage, which can be gone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    /// The libraries that are searched.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    search: Vec<PlayerId>,
    /// Whether the player still has to say if they are.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    ask: bool,
}

/// Two piles, of which one is chosen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Piles {
    pub player: PlayerId,
    pub source: ObjectId,
    piles: [Vec<ObjectId>; 2],
    #[serde(default)]
    face_down: FaceDownPiles,
}

impl Selecting {
    /// Starts again without what goes when this player leaves. Whether there is
    /// still anything to choose from.
    pub fn without(&mut self, p: PlayerId, gone: &[ObjectId]) -> bool {
        self.searching = false;
        self.search.retain(|q| *q != p);
        self.all.retain(|id| !gone.contains(id));
        if self.max > 0 {
            self.open.append(&mut self.picked);
        }
        self.open.retain(|id| !gone.contains(id));
        !(self.all.is_empty() && self.search.is_empty())
    }
}

impl Piles {
    pub fn without(&mut self, gone: &[ObjectId]) -> bool {
        self.piles
            .iter_mut()
            .for_each(|pile| pile.retain(|id| !gone.contains(id)));
        self.piles.iter().any(|pile| !pile.is_empty())
    }
}

pub(crate) const PILES: [&str; 2] = ["the first pile", "the second pile"];

pub(crate) fn targets(ids: &[ObjectId]) -> Vec<Target> {
    ids.iter().copied().map(Target::Object).collect()
}

impl Game {
    /// Rules 701.22 and 701.25. For 0 cards nothing happens at all.
    pub(crate) fn scry(&mut self, p: PlayerId, n: u32, graveyard: bool) {
        if n == 0 {
            return;
        }
        let change = |n: u32, r: &crate::players::Ruled| match r.rule {
            PlayerRule::ChangeScry { times, plus, surveil } if surveil == graveyard => {
                n.saturating_mul(times).saturating_add(plus)
            }
            _ => n,
        };
        let n = self.look().rules_of(p).fold(n, change);
        if !graveyard && self.any_rule(p, |r| r.rule == PlayerRule::DrawsInsteadOfScrying) {
            return self.start_drawing(p, n);
        }
        let library = self.player(p).library.iter().rev();
        let cards: Vec<ObjectId> = library.take(n as usize).copied().collect();
        let kind = if graveyard {
            DecisionKind::ToGraveyard
        } else {
            DecisionKind::ToBottom
        };
        let max = cards.len() as u32;
        let then = PickThen::LookedAt {
            cards: cards.clone(),
            graveyard,
        };
        self.agenda.push(Task::Pick(Pick::new(p, kind, cards, 0, max, then)));
    }

    /// The player may put cards of their graveyard on top, one after the other.
    pub(crate) fn reorder_graveyard(&mut self, p: PlayerId) {
        let cards = self.player(p).graveyard.clone();
        let max = cards.len() as u32;
        if max > 1 {
            let kind = DecisionKind::ToGraveyard;
            self.agenda
                .push(Task::Pick(Pick::new(p, kind, cards, 0, max, PickThen::OnGraveyard)));
        }
    }

    /// Whether the player can't see this card by the rules of its zone.
    fn unseen(&self, p: PlayerId, id: ObjectId) -> bool {
        !self.shown.contains(&(p, id))
            && self.objects.get(&id).is_some_and(|o| match o.zone {
                Zone::Library => true,
                Zone::Hand | Zone::Outside => o.owner != p,
                _ => o.face_down.is_some() && !self.knows(p, id),
            })
    }

    /// The player sees these until the spell or ability is done.
    fn show(&mut self, p: PlayerId, ids: &[ObjectId]) -> bool {
        let new: Vec<_> = ids
            .iter()
            .filter(|id| self.unseen(p, **id))
            .map(|id| (p, *id))
            .collect();
        self.shown.extend(&new);
        !new.is_empty()
    }

    /// Shows the player cards, with nothing to decide but to go on.
    pub(crate) fn look_at(&mut self, s: &Sel, ctx: &EffectCtx) {
        let ids = self.look().objects(s, ctx);
        self.set_last(targets(&ids));
        self.note_picked(None);
        self.note_picked(Some(targets(&ids)));
        let next = self.question_about(s, &ids, ctx);
        let new = next != Some(Next::Shows) && self.show(ctx.controller, &ids);
        for id in &ids {
            let Some(o) = self.objects.get_mut(id) else { continue };
            // Rule 406.3: they may look at it again.
            if o.zone == Zone::Exile && o.face_down.is_some() && !o.seen_by.contains(&ctx.controller) {
                o.seen_by.push(ctx.controller);
            }
        }
        if new && next.is_none() {
            let kind = DecisionKind::Look { source: ctx.source };
            self.ask(ctx.controller, kind, vec![Choice::Done], Task::Seen);
        }
    }

    /// Whether the player who looks at these cards is asked about them right
    /// away. Then they need not say first that they have seen them.
    fn question_about(&self, s: &Sel, ids: &[ObjectId], ctx: &EffectCtx) -> Option<Next> {
        let Some(Task::Effects { queue, .. }) = self.agenda.last() else {
            return None;
        };
        let these = |x: &Sel| matches!(x, Sel::Last | Sel::Picked) || x == s;
        match queue.front()? {
            Effect::PutOnLibrary {
                what,
                random: false,
                shuffled: false,
                under: Value::N(0),
                by: None,
                ..
            } => {
                let back = ids.iter().all(|id| self.objects[id].zone == Zone::Library);
                (these(what) && back && self.have_an_order(ids)).then_some(Next::Asks)
            }
            Effect::May {
                who: Sel::You,
                effects,
                villainous: false,
                ..
            } => self.is_possible(ctx, effects.first()).then_some(Next::Asks),
            Effect::Pick(how) => {
                let simple = how.who == Sel::You && how.chosen_by.is_none() && how.limit.is_none();
                let special = how.all || how.most || how.random || how.more || how.apart || how.search;
                let n = self.look().value(&how.count, ctx).max(0) as usize;
                let open = how.any_number || n > 0 && (how.up_to || how.what == Filter::Any && ids.len() > n);
                (these(&how.from) && simple && !special && open).then_some(Next::Shows)
            }
            _ => None,
        }
    }

    /// Shows cards to everyone.
    pub(crate) fn reveal_all(&mut self, s: &Sel, ctx: &EffectCtx) {
        let ids = self.look().objects(s, ctx);
        self.reveal_these(&ids);
        self.set_last(targets(&ids));
        self.note_picked(None);
        self.note_picked(Some(targets(&ids)));
    }

    fn reveal_these(&mut self, ids: &[ObjectId]) {
        let players: Vec<PlayerId> = self.players.iter().map(|p| p.id).collect();
        for p in players.into_iter().chain([SPECTATOR]) {
            self.show(p, ids);
        }
        for id in ids {
            let Some(o) = self.objects.get(id) else { continue };
            if matches!(o.zone, Zone::Library | Zone::Hand | Zone::Outside) || o.face_down.is_some() {
                self.reveal(o.owner, *id);
            }
        }
    }

    /// See [`Effect::Pick`].
    pub(crate) fn begin_to_pick(&mut self, how: PickSome, ctx: &EffectCtx) {
        if !how.more {
            self.set_last(vec![]);
            self.note_picked(None);
        }
        self.set_rest(vec![]);
        // The controller of two targets is asked only once.
        let mut who: Vec<PlayerId> = vec![];
        for p in self.look().players(&how.who, ctx) {
            if !who.contains(&p) {
                who.push(p);
            }
        }
        // Nobody can choose a card for the battlefield that can't enter it (rule
        // 608.2d), but a search can find it.
        let next = self.agenda.last().and_then(|t| match t {
            Task::Effects { queue, .. } => queue.front(),
            _ => None,
        });
        let enters = !how.search
            && matches!(
                next,
                Some(Effect::PutOntoBattlefield {
                    what: Sel::Picked | Sel::Last,
                    face_down: None,
                    ..
                })
            );
        let each = ctx.each || who.len() > 1 && how.chosen_by.is_none();
        for p in who.into_iter().rev() {
            let ctx = EffectCtx {
                each,
                ..ctx.about(&how.who, p)
            };
            let look = self.look();
            // What is gone can still be a source of damage.
            let gone = how.from == Sel::DamageSources;
            let mut all = match gone {
                true => look.objects(&how.from, &ctx),
                false => look.live(&how.from, &ctx),
            };
            if !how.reveal {
                all.retain(|id| !self.is_arriving(*id));
            }
            // Whoever controls the player can't see those cards (rule 724.4).
            if self.master_of(p) != p {
                all.retain(|id| self.objects.get(id).is_none_or(|o| o.zone != Zone::Outside));
            }
            let mut search = vec![];
            if how.search {
                let mut seen = vec![];
                for whose in look.libraries(&how.from, &ctx) {
                    if let Some(cards) = self.searchable(p, whose, ctx.controller) {
                        search.push(whose);
                        seen.extend(cards);
                    }
                }
                all.retain(|id| self.objects[id].zone != Zone::Library || seen.contains(id));
            }
            let open: Vec<ObjectId> = all
                .iter()
                .copied()
                .filter(|id| look.matches(*id, &how.what, ctx.pov()) && !(enters && self.cant_enter(*id)))
                .collect();
            // Everybody sees what is not hidden, so that is always found.
            let zone = |id: &ObjectId| self.objects.get(id).map(|o| o.zone);
            let hidden = |id: &ObjectId| matches!(zone(id), Some(Zone::Library | Zone::Hand));
            let (open, picked): (Vec<_>, Vec<_>) =
                open.into_iter().partition(|id| !(how.all && how.search) || hidden(id));
            let (secret, open): (Vec<_>, Vec<_>) = open.into_iter().partition(|id| self.secret(p, *id));
            let n = look.value(&how.count, &ctx).max(0) as u32;
            let (min, max) = match &how {
                h if h.all && h.search => (0, u32::MAX),
                h if h.all => (u32::MAX, u32::MAX),
                h if h.most => (1, u32::MAX),
                h if h.any_number => (0, u32::MAX),
                h if !h.up_to && matches!(h.limit, Some(PickLimit::EachOf(_))) => (1, u32::MAX),
                h if h.up_to => (0, n),
                // Nobody has to find a card with a quality (rule 701.23b).
                h if h.search && (h.what != Filter::Any || h.limit.is_some()) => (0, n),
                _ => (n, n),
            };
            let chooser = how.chosen_by.as_ref().map(|by| self.look().players(by, &ctx));
            let mut s = Selecting {
                player: chooser.and_then(|by| by.first().copied()).unwrap_or(p),
                searching: false,
                ctx,
                all,
                open,
                picked,
                min,
                max,
                limit: how.limit.clone(),
                most: how.most,
                apart: how.apart,
                reveal: how.reveal,
                kind: match (&how.what, &how.from) {
                    (Filter::Any, Sel::Each(f) | Sel::CardsIn { filter: f, .. }) => Some(f.clone()),
                    (Filter::Any, _) => None,
                    (f, _) => Some(f.clone()),
                },
                gone,
                ask: how.library_optional && !search.is_empty(),
                search,
            };
            let mut secret = secret;
            self.rng.shuffle(&mut secret);
            s.open.extend(secret);
            if how.random {
                self.rng.shuffle(&mut s.open);
                s.picked = s.open.iter().copied().take(s.max as usize).collect();
                s.max = 0;
            }
            self.agenda.push(Task::Select(s));
        }
    }

    /// Whether the player may stop here.
    fn may_stop(&self, s: &Selecting) -> bool {
        if s.most {
            return self.pickable(s).is_empty();
        }
        let Some(PickLimit::EachOf(kinds)) = &s.limit else {
            return s.picked.len() >= s.min as usize;
        };
        let look = self.look();
        let has = |ids: &[ObjectId], k: &Filter| ids.iter().any(|id| look.matches(*id, k, s.ctx.pov()));
        s.min == 0 || kinds.iter().all(|k| has(&s.picked, k) || !has(&s.open, k))
    }

    /// Of "an artifact, a creature, and a land" what can still be picked.
    pub(crate) fn kinds_left(&self, s: &Selecting) -> Vec<Filter> {
        let Some(PickLimit::EachOf(kinds)) = &s.limit else {
            return vec![];
        };
        let (look, open) = (self.look(), self.pickable(s));
        let left = (0..kinds.len()).filter(|i| {
            // What is picked already stands for the others.
            let mut others = kinds.clone();
            let kind = others.remove(*i);
            open.iter().any(|id| look.matches(*id, &kind, s.ctx.pov()))
                && look.within(&PickLimit::EachOf(others), &s.picked, &s.ctx)
        });
        left.map(|i| kinds[i].clone()).collect()
    }

    /// What can still be picked within the limit.
    fn pickable(&self, s: &Selecting) -> Vec<ObjectId> {
        let look = self.look();
        let mut open = s.open.clone();
        open.retain(|id| {
            let all = || Vec::from_iter(s.picked.iter().chain([id]).copied());
            s.limit.as_ref().is_none_or(|l| look.within(l, &all(), &s.ctx))
        });
        // Only one of those that nobody can tell apart. It is a random one.
        let mut one = false;
        open.retain(|id| !self.secret(s.player, *id) || !std::mem::replace(&mut one, true));
        open
    }

    /// Whether this is an exiled card that the player may not look at. If they
    /// choose it, it is one of those at random (rule 406.4).
    fn secret(&self, p: PlayerId, id: ObjectId) -> bool {
        self.objects.get(&id).is_some_and(|o| o.zone == Zone::Exile) && self.unseen(p, id)
    }

    /// Shows what the player picks from.
    fn show_all_of(&mut self, s: &Selecting) -> bool {
        let mut all = s.all.clone();
        all.retain(|id| !self.secret(s.player, *id));
        self.show(s.player, &all)
    }

    pub(crate) fn select_some(&mut self, mut s: Selecting, mut answer: Option<Choice>) {
        if s.ask {
            let Some(yes) = answer.take() else {
                let kind = DecisionKind::SearchToo { source: s.ctx.source };
                return self.ask(s.player, kind, vec![Choice::Yes, Choice::No], Task::Select(s));
            };
            s.ask = false;
            if yes != Choice::Yes {
                s.search.clear();
                let elsewhere = |id: &ObjectId| self.objects.get(id).is_some_and(|o| o.zone != Zone::Library);
                s.all.retain(elsewhere);
                s.open.retain(elsewhere);
            }
        }
        let before = s.searching;
        for whose in std::mem::take(&mut s.search) {
            self.search(s.player, whose, s.ctx.controller);
            s.searching |= whose == s.player;
        }
        if s.searching && !before && answer.is_none() {
            let offers = self.cast_while_searching(s.player);
            if !offers.is_empty() {
                self.agenda.push(Task::Select(s));
                return self.agenda.extend(offers);
            }
        }
        // What was cast meanwhile is gone.
        if !s.gone {
            s.all.retain(|id| self.objects.contains_key(id));
            s.open.retain(|id| self.objects.contains_key(id));
        }
        let first = answer.is_none();
        if first && s.apart {
            let taken = self.picked_so_far();
            s.open.retain(|id| !taken.contains(id));
        }
        let mut done = false;
        match answer {
            Some(Choice::Object(id)) => {
                s.open.retain(|o| *o != id);
                s.picked.push(id);
            }
            Some(_) => done = true,
            None => {}
        }
        let (mut left, mut open);
        loop {
            left = s.max.saturating_sub(s.picked.len() as u32);
            open = if done || left == 0 { vec![] } else { self.pickable(&s) };
            match open[..] {
                [id] if s.picked.len() < s.min as usize && self.secret(s.player, id) => {
                    s.open.retain(|o| *o != id);
                    s.picked.push(id);
                }
                _ => break,
            }
        }
        if s.limit.is_none() && s.picked.len() + open.len() <= s.min as usize {
            // No choice left.
            s.picked.extend(&open);
        } else if !open.is_empty() {
            self.show_all_of(&s);
            let mut options: Vec<Choice> = open.iter().map(|o| Choice::Object(*o)).collect();
            if self.may_stop(&s) {
                options.push(Choice::Done);
            }
            let kinds = match &s.limit {
                Some(PickLimit::EachOf(all)) => self.kinds_left(&s).len().min(all.len().saturating_sub(s.picked.len())),
                _ => open.len(),
            };
            let kind = DecisionKind::Pick {
                source: s.ctx.source,
                left: left.min(open.len().min(kinds) as u32),
                then: self.what_follows(),
            };
            return self.ask(s.player, kind, options, Task::Select(s));
        }
        // Whoever looks at cards sees them even if none of them can be chosen.
        if first && s.max > 0 && (s.min == 0 || s.picked.is_empty()) && self.show_all_of(&s) {
            let (player, kind) = (s.player, DecisionKind::Look { source: s.ctx.source });
            s.max = 0;
            return self.ask(player, kind, vec![Choice::Done], Task::Select(s));
        }
        if s.reveal {
            self.reveal_these(&s.picked);
        }
        let rest: Vec<ObjectId> = s.all.iter().copied().filter(|id| !s.picked.contains(id)).collect();
        if s.searching && self.takes_what_is_found(s.player, &s.picked) {
            s.picked.clear();
        }
        self.add_last(targets(&s.picked));
        self.note_picked(Some(targets(&s.picked)));
        self.add_rest(targets(&rest));
        if s.apart {
            self.forget_picked_rest();
        }
    }

    /// What the resolving spell or ability does next.
    fn what_follows(&self) -> Vec<Effect> {
        let mut tasks = self.agenda.iter().rev();
        tasks
            .find_map(|t| match t {
                Task::Effects { queue, .. } => Some(queue.iter().cloned().collect()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// See [`Effect::ChoosePile`].
    pub(crate) fn choose_pile(&mut self, who: &Sel, face_down: FaceDownPiles, ctx: &EffectCtx) {
        let Some(player) = self.look().players(who, ctx).first().copied() else {
            return;
        };
        if !std::mem::replace(&mut self.piled, true) {
            self.player_did(ctx.controller, "makes piles", 0);
        }
        let look = self.look();
        let piles = [look.objects(&Sel::Last, ctx), look.objects(&Sel::Rest, ctx)];
        self.agenda.push(Task::Pile(Piles {
            player,
            source: ctx.source,
            piles,
            face_down,
        }));
    }

    pub(crate) fn take_pile(&mut self, p: Piles, answer: Option<Choice>) {
        let Some(answer) = answer else {
            let seen = match p.face_down {
                FaceDownPiles::None => 2,
                FaceDownPiles::Rest => 1,
                FaceDownPiles::Both => 0,
            };
            self.show(p.player, &p.piles[..seen].concat());
            let kind = DecisionKind::ChoosePile {
                source: p.source,
                piles: p.piles.clone(),
                then: self.what_follows(),
            };
            let options = PILES.map(|w| Choice::Word(w.into())).to_vec();
            return self.ask(p.player, kind, options, Task::Pile(p));
        };
        let [mut chosen, mut other] = p.piles;
        if answer == Choice::Word(PILES[1].into()) {
            std::mem::swap(&mut chosen, &mut other);
        }
        self.set_last(targets(&chosen));
        self.set_rest(targets(&other));
    }

    /// The owners of these cards discard them from their hands.
    pub(crate) fn discard_cards(&mut self, s: &Sel, ctx: &EffectCtx) {
        let mut ids = self.look().objects(s, ctx);
        ids.retain(|id| self.objects.get(id).is_some_and(|o| o.zone == Zone::Hand) && !self.is_arriving(*id));
        let of = |p: PlayerId| {
            let mine = ids.iter().copied().filter(|id| self.objects[id].owner == p);
            (p, mine.collect::<Vec<ObjectId>>())
        };
        // The cards are other objects as soon as they are discarded.
        let each: Vec<_> = self.apnap().into_iter().map(of).collect();
        self.discard_and_remember(each);
    }
}
