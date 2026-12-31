"""Votes: "starting with you, each player votes for death or taxes"."""
import re

import effects as fx
import phrases
import theirs
from conditions import at_least, none
from conditions import rule as when
from phrases import fail
from triggers import event
from triggers import rule as trigger
from statics import rule as static
from words import KIND, counter_kind, exact_noun

# "Each player chooses artifact or creature": those are not mere words.
OTHER_CHOICES = {"artifact", "creature", "enchantment", "land", "planeswalker", "battle", "instant", "sorcery", "odd", "even",
                 "white", "blue", "black", "red", "green"}

A_WORD = r"[A-Za-z][A-Za-z' ]*?"


def list_of(t):
    """ "blue, black, red, or green" """
    return [w for w in re.split(r", or |, | or ", t) if w]


def ballot(t, c):
    """What the players vote for, and what the text calls it afterwards."""
    if t in ("a player", "another player"):
        return ("players" if t == "a player" else "other_players"), "players"
    m = re.fullmatch(r"(?:an?|one) (.+)", t)
    if not m:
        return {"words": list_of(t)}, list_of(t)
    if " card in your graveyard" in t:
        what = exact_noun(m[1].replace(" in your graveyard", ""), "graveyard", c=c)
        s = {"cards_in": {"zone": "graveyard", "who": "you", "filter": what}}
    else:
        s = {"each": exact_noun(m[1], c=c)}
    return {"objects": s}, "objects"


@fx.rule(r"(?:starting with you, )?each player (?P<secret>secretly )?votes for (?P<up>up to )?(?P<what>.+?)(?(secret), then those votes are revealed)")
def e_vote(m, c, p):
    if c.targets and any("card" in str(t["what"]) for t in c.targets):
        fail("vote", m[0])
    what, c.votes = ballot(m["what"], c)
    e = {"for": what}
    if m["secret"]:
        e["secret"] = True
    if m["up"]:
        e["optional"] = True
    return [{"vote": e}]


@fx.rule(r"(each opponent|each player) chooses ([A-Za-z]+(?:, [A-Za-z]+)*,? or [A-Za-z]+)")
def e_each_chooses(m, c, p):
    """ "Each opponent chooses money, friends, or secrets." """
    words = list_of(m[2])
    if any(w.lower() in OTHER_CHOICES for w in words):
        fail("choose", m[0])
    c.votes = words
    return [{"vote": {"for": {"words": words}, "choosers": phrases.player(m[1], c)}}]


@theirs.PEOPLE_RULES.append
def who_chose(t, c):
    m = re.fullmatch(r"(?:each )?player who chose (" + A_WORD + ")", t)
    return {"voters": votes(m[1], c)["votes"]} if m else None


def votes(word, c):
    word = re.sub(r"^(?:the number of|for each) ", "", word.lower())
    if isinstance(c.votes, list):
        for w in c.votes:
            if w.lower() == word:
                return {"votes": w}
    fail("vote", word)


@phrases.NUMBERS.append
def count(t, c):
    """ "for each death vote", "the number of security votes" """
    m = re.fullmatch(r"(" + A_WORD + r") votes?", t)
    if m and isinstance(c.votes, list) and m[1].lower() in [w.lower() for w in c.votes]:
        return votes(m[1], c)
    if c.votes == "players" and t in ("vote they received", "votes they received", "vote you received"):
        return {"votes_for": "you" if "you" in t else c.they or fail("vote", t)}
    if t == "opponents who voted for a choice you didn't vote for" and c.when == "players_finish_voting":
        return {"count_sel": "voted_differently"}
    return None


@when(r"(" + A_WORD + r") gets more votes( or the vote is tied)?")
def c_more(m, c):
    mine = votes(m[1], c)
    if len(c.votes) != 2:
        fail("vote", m[0])
    other = {"votes": next(w for w in c.votes if w != mine["votes"])}
    if m[2]:
        return {"at_least": [mine, other]}
    return {"at_least": [mine, {"plus": [other, 1]}]}


@when(r"no \w+ got votes")
def c_none(m, c):
    if c.votes != "objects":
        fail("vote", m[0])
    return none({"at_least": [{"count_sel": "voted"}, 1]})


@phrases.GROUPS.append
def winners(t, c):
    if c.votes == "objects" and re.fullmatch(r"each \w+ with the most votes or tied for most votes", t):
        c.moved, c.it = None, "most_voted"
        return "most_voted"
    return None


def chosen(word, who, what):
    return [{"pick": {"who": {"voters": word}, "from": {"each": {"all": [what, {who: "that_player"}]}}}}]


@fx.rule(r"for each (" + A_WORD + r") vote, the voter chooses a creature they control")
def e_voter_chooses(m, c, p):
    out = chosen(votes(m[1], c)["votes"], "controlled_by", {"type": "creature"})
    c.moved, c.it, c.last = None, "picked", "chosen"
    return out


@fx.rule(r"for each (" + A_WORD + r") vote, choose a permanent owned by the voter and gain control of it")
def e_owned_by_voter(m, c, p):
    of = {"voters": votes(m[1], c)["votes"]}
    do = [{"pick": {"from": {"each": {"owned_by": "that_player"}}}}, {"modify": {"what": "picked", "gives": ["gain_control"], "until": "forever"}}]
    return [{"for_each": {"of": of, "do": do}}]


@fx.rule(r"for each creature with one or more votes, put that many (" + KIND[1:-1] + r") counters on it, then tap it")
def e_each_voted(m, c, p):
    if c.votes != "objects":
        fail("vote", m[0])
    put = {"on": "that", "kind": counter_kind(m[1], m[0]), "count": {"votes_for": "that"}}
    return [{"for_each": {"of": "voted", "do": [{"put_counters": put}, {"tap": "that"}]}}]


@fx.rule(r"for each vote an opponent received, ~ deals (\d+) damage to that player and each creature that player controls")
def e_each_vote(m, c, p):
    if c.votes != "players":
        fail("vote", m[0])
    whom = {"together": ["that_player", {"each": {"all": [{"type": "creature"}, {"controlled_by": "that_player"}]}}]}
    hit = [{"damage": {"amount": int(m[1]), "to": whom}}]
    again = {"repeat": {"times": {"votes_for": "that_player"}, "do": hit}}
    return [{"for_each": {"of": "each_opponent", "do": [again]}}]


@fx.rule(r"for each (" + A_WORD + r") vote, search your library for (an? [a-z ]+? card) and put it onto the battlefield tapped")
def e_each_search(m, c, p):
    one = fx.one(f"search your library for {m[2]}, put it onto the battlefield tapped, then shuffle", c, p)
    if len(one) != 1 or "search" not in one[0]:
        fail("vote", m[0])
    n = votes(m[1], c)
    # Whoever searches finds them all, one after the other.
    return [{"if": {"is": at_least(n, 1), "then": [{"search": {**one[0]["search"], "count": n}}]}}]


@when(r"that player received no votes")
def c_no_votes(m, c):
    if c.votes != "players":
        fail("vote", m[0])
    return none({"at_least": [{"votes_for": c.they or fail("vote", m[0])}, 1]})


@when(r"that player voted for a choice you (voted|didn't vote) for")
def c_alike(m, c):
    if c.when != "players_finish_voting":
        fail("vote", m[0])
    return {"are_among": [c.they or fail("vote", m[0]), "voted_as_you" if m[1] == "voted" else "voted_differently"]}


@fx.rule(r"you and each opponent who voted for a choice you voted for may scry (\d+)")
def e_all_scry(m, c, p):
    if c.when != "players_finish_voting":
        fail("vote", m[0])
    return [{"may": {"who": {"together": ["you", "voted_as_you"]}, "do": [{"they_scry": {"who": "that_player", "count": int(m[1])}}]}}]


@fx.rule(r"chaos ensues|planeswalk")
def e_planes(m, c, p):
    """Without a planar deck neither of them does anything (rules 311, 701.31)."""
    return []


@static(r"while voting, you (may vote|get) an additional (?:time|vote)")
def s_extra(m, c, p):
    return [{"rules_for": {"rules": [{"extra_vote": {"optional": True} if "may" in m[1] else {}}]}}]


@fx.rule(r"you choose how each player votes this turn")
def e_choose(m, c, p):
    return [{"rules_for": {"who": "each_player", "rules": ["votes_chosen_by_you"], "until": "end_of_turn"}}]


@trigger(r"players finish voting")
def t_finish(m):
    return event("players_finish_voting", {})


@fx.SENTENCES.append
def so_many(t, c, p, before):
    """What is done with as many cards as there are votes."""
    m = re.fullmatch(r"(reveal cards from the top of your library until you reveal) an? ([a-z]+) card for each (" + A_WORD + r") vote", t, re.I)
    if m:
        return fx.where(f"{m[1]} X {m[2]} cards", f"the number of {m[3]} votes", c, p, before)
    m = re.fullmatch(r"(?:you may )(put) an? ([a-z]+) card (from your hand onto the battlefield) for each (" + A_WORD + r") vote", t, re.I)
    if m:
        return fx.where(f"{m[1]} up to X {m[2]} cards {m[3]}", f"the number of {m[4]} votes", c, p, before)
    return None


COLORS = {"white": "W", "blue": "U", "black": "B", "red": "R", "green": "G"}


@fx.rule(r"~ gains protection from each color with the most votes or tied for most votes")
def e_protection(m, c, p):
    if not isinstance(c.votes, list) or not set(c.votes) <= set(COLORS):
        fail("vote", m[0])
    out = []
    for w in c.votes:
        most = [{"at_least": [{"votes": w}, {"votes": x}]} for x in c.votes if x != w] + [{"at_least": [{"votes": w}, 1]}]
        gives = {"add_keyword": {"protection": {"color": COLORS[w]}}}
        out.append({"if": {"is": {"all": most}, "then": [{"modify": {"what": "this", "gives": [gives], "until": "forever"}}]}})
    return out


@fx.rule(r"the owner of each (.+? exiled with ~) puts that card on the bottom of their library")
def e_to_the_bottom(m, c, p):
    from players import in_exile
    return [{"put_on_library": {"what": in_exile(m[1].replace(" exiled with ~", ""), c), "bottom": True}}]
