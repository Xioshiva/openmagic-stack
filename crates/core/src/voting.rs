//! Players vote (rule 701.38).

use crate::card::*;
use crate::decision::*;
use crate::effects::EffectCtx;
use crate::event::Event;
use crate::game::*;
use crate::types::*;
use serde::{Deserialize, Serialize};

/// Who voted, and for what.
pub type Votes = Vec<(PlayerId, Choice)>;

/// The players who vote, one after the other.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Voting {
    ctx: EffectCtx,
    what: VoteFor,
    /// They only choose, each of them once.
    #[serde(default)]
    no_vote: bool,
    secret: bool,
    optional: bool,
    /// Who has not finished, the one who votes now first.
    pub waiting: Vec<PlayerId>,
    /// Votes that this player still has, and more that they need not use.
    /// Empty before their turn.
    left: Option<(u32, u32)>,
    votes: Votes,
    /// The player was asked whether to vote once more at all, because somebody
    /// else chooses how.
    offered: bool,
}

impl Voting {
    /// Votes that were made stay.
    pub fn leaves(&mut self, p: PlayerId) {
        if self.waiting.first() == Some(&p) {
            self.left = None;
            self.offered = false;
        }
        self.waiting.retain(|q| *q != p);
    }
}

impl Game {
    /// Everybody votes, the controller first and then in turn order; or `only`
    /// these players choose.
    pub(crate) fn begin_voting(
        &mut self,
        what: VoteFor,
        only: Option<Vec<PlayerId>>,
        (secret, optional): (bool, bool),
        ctx: EffectCtx,
    ) {
        let mut waiting: Vec<PlayerId> = self.players.iter().filter(|p| !p.lost).map(|p| p.id).collect();
        let first = waiting.iter().position(|p| *p >= ctx.controller).unwrap_or(0);
        waiting.rotate_left(first);
        if let Some(only) = &only {
            waiting.retain(|p| only.contains(p));
        }
        let voting = Voting {
            ctx,
            what,
            no_vote: only.is_some(),
            secret,
            optional,
            waiting,
            left: None,
            votes: vec![],
            offered: false,
        };
        self.go_on_voting(voting, None);
    }

    pub(crate) fn go_on_voting(&mut self, mut v: Voting, answer: Option<Choice>) {
        let offered = std::mem::take(&mut v.offered);
        let (must, may) = v.left.unwrap_or_default();
        match answer {
            None => {}
            Some(Choice::Yes) if offered => v.left = Some((1, may - 1)),
            Some(Choice::No | Choice::Done) => v.left = Some((0, 0)),
            Some(vote) => {
                let player = v.waiting[0];
                v.left = Some((must.saturating_sub(1), if must > 0 { may } else { may - 1 }));
                self.vote(player, vote, &mut v);
            }
        }
        while let Some(&player) = v.waiting.first() {
            let (must, may) = *v
                .left
                .get_or_insert_with(|| if v.no_vote { (1, 0) } else { self.votes_of(player) });
            let options = self.ballot(player, &v);
            if must + may == 0 || options.is_empty() {
                v.waiting.remove(0);
                v.left = None;
                continue;
            }
            let chooser = if v.no_vote {
                player
            } else {
                self.decided_by(player, PlayerRule::VotesChosenByYou)
            };
            if must == 0 && chooser != player {
                v.offered = true;
                let kind = DecisionKind::May {
                    triggered: v.ctx.is_trigger(),
                    source: v.ctx.source,
                    effects: vec![],
                };
                return self.ask(player, kind, vec![Choice::Yes, Choice::No], Task::Voting(Box::new(v)));
            }
            let can_stop = must == 0 || v.optional;
            if let ([only], false) = (&options[..], can_stop) {
                let only = only.clone();
                v.left = Some((must - 1, may));
                self.vote(player, only, &mut v);
                continue;
            }
            let then = match self.agenda.last() {
                Some(Task::Effects { queue, .. }) => queue.iter().cloned().collect(),
                _ => vec![],
            };
            let kind = DecisionKind::Vote {
                source: v.ctx.source,
                player,
                votes: if v.secret { vec![] } else { v.votes.clone() },
                then,
            };
            let mut options = options;
            options.extend(can_stop.then_some(Choice::Done));
            return self.ask(chooser, kind, options, Task::Voting(Box::new(v)));
        }
        if v.secret {
            for (player, vote) in v.votes.iter().cloned() {
                self.events.push(Event::Voted { player, vote });
            }
        }
        if let Some(Task::Effects { ctx, .. }) = self.agenda.last_mut() {
            ctx.votes = v.votes.clone();
        }
        if !v.no_vote {
            self.emit(Event::VotingFinished { votes: v.votes });
        }
    }

    fn vote(&mut self, player: PlayerId, vote: Choice, v: &mut Voting) {
        if !v.secret {
            let vote = vote.clone();
            self.events.push(Event::Voted { player, vote });
        }
        v.votes.push((player, vote));
    }

    /// What this player can vote for.
    fn ballot(&self, player: PlayerId, v: &Voting) -> Vec<Choice> {
        let players = || self.players.iter().filter(|p| !p.lost).map(|p| p.id);
        match &v.what {
            VoteFor::Words(w) => w.iter().cloned().map(Choice::Word).collect(),
            VoteFor::Objects(s) => {
                let all = self.look().objects(s, &v.ctx);
                all.into_iter().map(Choice::Object).collect()
            }
            VoteFor::Numbers(a, b) => {
                let n = |x: &Value| self.look().value(x, &v.ctx).max(0) as u32;
                (n(a)..=n(b)).map(Choice::Number).collect()
            }
            VoteFor::Players => players().map(Choice::Player).collect(),
            VoteFor::OtherPlayers => players().filter(|p| *p != player).map(Choice::Player).collect(),
        }
    }

    /// How many times the player votes, and how many times more they may.
    fn votes_of(&self, player: PlayerId) -> (u32, u32) {
        let look = self.look();
        let more = |optional: bool| {
            let rules = look.rules_of(player);
            rules.filter(|r| r.rule == PlayerRule::ExtraVote { optional }).count() as u32
        };
        (1 + more(false), more(true))
    }
}

/// How many votes there are for this.
pub(crate) fn count_votes(votes: &[(PlayerId, Choice)], what: &Choice) -> i32 {
    votes.iter().filter(|(_, v)| v == what).count() as i32
}

/// The numbers that got votes.
pub(crate) fn numbers_voted(votes: &[(PlayerId, Choice)]) -> impl Iterator<Item = (PlayerId, i32)> + '_ {
    votes.iter().filter_map(|(p, v)| match v {
        Choice::Number(n) => Some((*p, *n as i32)),
        _ => None,
    })
}

/// What got votes, once each, or only what got the most.
pub(crate) fn voted(votes: &[(PlayerId, Choice)], most: bool) -> Vec<Target> {
    let top = votes.iter().map(|(_, v)| count_votes(votes, v)).max().unwrap_or(0);
    let mut out: Vec<Target> = vec![];
    for (_, v) in votes {
        let t = match v {
            Choice::Object(id) => Target::Object(*id),
            Choice::Player(p) => Target::Player(*p),
            _ => continue,
        };
        if !out.contains(&t) && (!most || count_votes(votes, v) == top) {
            out.push(t);
        }
    }
    out
}

/// The opponents of this player who voted for something that the player voted
/// for as well, or did not vote for.
pub(crate) fn opponents_who_voted(votes: &[(PlayerId, Choice)], you: PlayerId, alike: bool) -> Vec<Target> {
    let mine = |v: &Choice| votes.iter().any(|(p, w)| *p == you && w == v);
    let mut out = vec![];
    for (p, v) in votes {
        if *p != you && mine(v) == alike && !out.contains(&Target::Player(*p)) {
            out.push(Target::Player(*p));
        }
    }
    out
}
