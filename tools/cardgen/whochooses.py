"""Targets that somebody else chooses: "target creature of an opponent's
choice", "that player chooses target ...". And players who are told apart by
what they have: "target player who controls more lands than you do"."""
import re

import conditions
import effects as fx
import phrases
import theirs
import words
from effects import PL, rule
from phrases import fail, player
from words import all_of

CHOICE = re.compile(r"^((?:(?!\band target ).)*?\b(?:target (?!player\b|opponent\b)|any target\b)(?:(?!\band target )[^,.])*?) of (your|their|an opponent's|that player's|that opponent's) choice\b(.*)$")
CHOSEN = {"controlled_by": "chosen_player"}


def whoever(t, c):
    """The player who chooses, and whether it can be one of several."""
    t = t.lower().replace("'s", "")
    if t == "an opponent":
        return "each_opponent", True
    if t == "their":
        t = "they"
    s = player(t, c)
    if c.asker is not None and s == "that_player":
        s = c.asker  # Targets are chosen before anybody is asked.
    if c.group or isinstance(s, str) and s.startswith("each_"):
        fail("chooser", t)
    return s, False


def narrowed(c, i, f):
    """The target has to match this as well."""
    kind = c.targets[i]["what"]
    if set(kind) != {"permanent"}:
        fail("chooser", str(kind))
    c.targets[i]["what"] = {"permanent": f if kind["permanent"] == "any" else all_of([kind["permanent"], f])}


@phrases.AIMED.append
def of_choice(t, c):
    m = CHOICE.match(t.lower().strip())
    if not m:
        return None
    who, several = (None, False) if m[2] == "your" else whoever(m[2], c)
    rest, theirs_ = m[3], " they control" in m[3]
    if theirs_:
        rest = rest.replace(" they control", "", 1)
    they = c.they
    s = phrases.targets(m[1] + rest, c)
    if s is None or "target" not in s:
        return None
    if theirs_:
        narrowed(c, s["target"], CHOSEN if several else {"controlled_by": who or fail("chooser", t)})
    if who:
        c.targets[s["target"]]["chosen_by"] = who
        if several:
            they = "chosen_player"
    c.they = they
    return s


THEIRS = {" they control": lambda who: {"controlled_by": who}, " another player controls": lambda who: {"not": {"controlled_by": who}},
          " one of their opponents controls": lambda who: {"not": {"controlled_by": who}}}


@rule(r"(?:" + PL + r"|(an opponent)) chooses? (target (?!player\b|opponent\b).+)")
def r_chooses(m, c, p):
    """ "Its controller chooses target creature one of their opponents controls." """
    who, several = whoever(m[2] or m[1] or "you", c)
    t = m[3].lower()
    more = [f for w, f in THEIRS.items() if w in t]
    for w in THEIRS:
        t = t.replace(w, "", 1)
    s = phrases.targets(t, c)
    if s is None or "target" not in s:
        fail("choice", m[0])
    for f in more:
        narrowed(c, s["target"], f("chosen_player" if several else who))
    c.targets[s["target"]]["chosen_by"] = who
    c.they = "chosen_player" if several else who
    c.it, c.moved, c.last = s, None, None
    return ["nothing"]


@rule(PL + r" (puts?|taps?|untaps?) ((?:[^.\"]+ on )?target (?!player\b|opponent\b).+ of (?:their|that player's|his or her) choice)")
def r_theirs(m, c, p):
    """ "That player puts a flood counter on target non-Island land they control
    of their choice": it does not matter who puts it there."""
    c.they, first = player(m[1], c), len(c.targets)
    out = fx.sentence(re.sub(r"s$", "", m[2]) + " " + m[3], c, p, [])
    if len(c.targets) != first + 1 or "chosen_by" not in c.targets[-1]:
        fail("choice", m[0])
    return out


# ---- "Target player who ..." ----

def those(group, t, c, but=None):
    with theirs.own(c, group):
        return {"players_who": [{"except": [group, but]} if but else group, conditions.condition("that player " + t, c)]}


@phrases.KINDS.append
def who_kinds(what, c):
    if what == "opponent whose turn it is":
        return [{"player_who": {"one_of": {"players_who": ["each_opponent", {"turn_of": "whom"}]}}}]
    m = re.fullmatch(r"(player|opponent) (?:who (.+?)|other than (~'s owner|its controller|that player))( as you activate this ability)?", what)
    if not m:
        return None
    group = {"player": "each_player", "opponent": "each_opponent"}[m[1]]
    if m[3]:
        they = c.they
        s = {"except": [group, player(m[3], c) if m[3] != "~'s owner" else {"owner_of": "this"}]}
        c.they = they
    else:
        s = those(group, re.sub(r" than you do$", " than you", m[2]), c)
    return [{"player_who": {"one_of": s, **({"at_first": True} if m[4] else {})}}]


@rule(r"that player chooses target player (?:who (controls more .+?|has more (?:life|cards in hand)) than they do|whose (graveyard has fewer creature cards) in it than their graveyard does) and is their opponent")
def r_oath(m, c, p):
    """The Oaths: "the first player" is the one who chooses."""
    first = c.they or fail("player", m[0])
    if m[2]:
        cards = lambda who: {"count_sel": {"cards_in": {"zone": "graveyard", "who": who, "filter": {"type": "creature"}}}}
        s = {"players_who": [{"except": ["each_player", first]}, conditions.at_least(cards(first), conditions.plus(cards("whom"), 1))]}
    else:
        t = m[1]
        with theirs.own(c, "each_player"):
            q = re.fullmatch(r"controls more (.+)", t)
            v = (lambda who, f=words.exact_noun(q[1], c=c): conditions.has(who, f)) if q else (lambda who: conditions.amount(t[9:], who, c))
            s = {"players_who": [{"except": ["each_player", first]}, conditions.at_least(v("whom"), conditions.plus(v(first), 1))]}
    c.second_player = c.target({"player_who": {"one_of": s}})
    c.targets[-1]["chosen_by"] = first
    c.they = first
    return ["nothing"]


@phrases.GROUPS.append
def second(t, c):
    return c.second_player if t == "the second player" else None


# ---- "The player with the most life" ----

MOST = re.compile(r"the player (?:with the most (life|cards in hand)|who (?:has the most (cards in hand|life)|controls the most (.+)))")


@fx.SENTENCES.append
def the_most(t, c, p, before):
    """Only after "if a player has more life than each other player", so that
    there is one. The effect goes through all players, because the condition
    compares each of them, `that_player`, with the others, `whom`."""
    m = re.fullmatch(MOST.pattern + r" (gains control of ~)", t, re.I)
    if not m:
        return None
    what = m[1] or m[2]
    said = f"a player has more {what} than each other player" if what else f"a player controls more {m[3]} than each other player"
    if said.lower() not in ((c.words or "").lower(), (c.asked or "").lower()):
        fail("player", t)
    they, c.they = c.they, "that_player"
    try:
        cond = conditions.condition("that player" + said[8:], c)
        return [{"for_each": {"of": "each_player", "do": [{"if": {"is": cond, "then": fx.sentence("that player " + m[4], c, p, before)}}]}}]
    finally:
        c.they = they
