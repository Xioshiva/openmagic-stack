"""Searches that say more than "put it into your hand, then shuffle": cards that
are split up, found in several zones, or taken from another player's library."""
import json
import re

import conditions
import effects as fx
import picking
import words
from alike import limited
from effects import PL, shuffling
from phrases import N, begin, fail, known, player, value
from picking import MANY, pick, whose
from words import exact_noun

OWNER = r"(your|their|its owner's|its controller's|[a-z]+ (?:player|opponent|creature)'s(?: controller's| owner's)?)"
ZONES = re.compile(OWNER + r" (library|graveyard|hand)(?:, (library|graveyard|hand)(?=,? and))?(?:,? (and/or|and) (library|graveyard|hand))?")
THOSE = r"(?:it|them|that card|the card|those cards|the cards)"
# Where the words about what is searched for end.
END = re.compile(r"(?:,|,? and|,? then|,? and then) (?=(?:then )?(?:reveals?|puts?|exiles?|shuffles?|attach) )")


def searched(c):
    """Whether these cards were found with a `pick` and are still in the library."""
    return c.pool and c.pool.get("search")


def sought(t, c):
    """ "up to four land cards with different names" -> the parts of a `pick`"""
    t = re.sub(r"^exactly ", "", t)
    m = re.fullmatch(MANY + r" (?P<noun>.+)", t, re.I) or fail("search", t)
    what, limit = limited(m["noun"])
    if not re.search(r"\bcards?\b", what):
        fail("search", t)
    e = {"count": value(m["n"], c) if m["n"] else 1, "up_to": bool(m["upto"]), "any_number": bool(m["any"] or m["all"]), "limit": limit}
    kinds = re.split(r" and/or (?=.*\bcards?$)| or an? ", what)
    if len(kinds) > 1 and not all(re.search(r"\bcards?$", x) for x in kinds):
        fail("search", t)
    return words.any_of([exact_noun(x, "library", c=c) for x in kinds]), e


@fx.rule(r"(?:" + PL + r" )?search(?:es)? (" + re.sub(r"\((?!\?)", "(?:", ZONES.pattern) + r") for (.+?)(,? (?:and )?reveals? " + THOSE + ")?")
def s_search(m, c, p):
    who = player(m[1] or "you", c)
    t = m[3]
    if END.search(t):
        fail("search", m[0])
    q = ZONES.fullmatch(m[2].lower()) or fail("search", m[0])
    if q[1] == "their" and who != "you":
        their, first = who, []
    else:
        their, first = whose(q[1], c)
    zones = [z for z in (q[2], q[3], q[5]) if z]
    if zones.count("library") != 1 or len(set(zones)) != len(zones):
        fail("search", m[0])
    several = isinstance(who, str) and who.startswith("each_")
    where = "that_player" if several else their
    source = [{"cards_in": {"zone": z, "who": where}} for z in zones]
    source = {"together": source} if len(source) > 1 else source[0]
    parts = re.split(r",? and (?=an? )|, (?=an? )", t)
    if not all(re.match(r"an? ", x) for x in parts):
        parts = [t]
    out = []
    for i, x in enumerate(parts):
        f, more = sought(x, c)
        if several:
            c.they = who
        e = pick("rest" if i else source, f, search=not i, more=i > 0, reveal=bool(m[4]), library_optional=q[4] == "and/or" and not i,
                 who=who if who != "you" else None, **more)
        if i:
            e["pick"]["up_to"] = True
        out.append(e)
    begin(c, their, "library", "found")
    if who != "you":
        c.they = who
    # Whoever puts their own cards somewhere does it under their own control.
    c.pool = {**c.pool, "search": True, "own": who == their, "both": len(zones) > 1}
    c.shuffles = {"who": their, "optional": q[4] == "and/or"}
    return first + out


@fx.rule(r"(?:" + PL + r" |the player )?shuffles?(?: (?:your|their|that|that player's) library)?")
def s_shuffle(m, c, p):
    if not c.shuffles:
        fail("shuffle", m[0])
    who = c.shuffles["who"] if isinstance(c.shuffles, dict) else "you"
    if m[1] and who != "you" and player(m[1], c) != who or m[1] and who == "you" and m[1].lower() != "you":
        fail("shuffle", m[0])
    if isinstance(c.shuffles, dict) and c.shuffles["optional"]:
        fail("shuffle", m[0])
    return shuffling(c)


@fx.SENTENCES.append
def s_if_searched(t, c, p, before):
    if not re.fullmatch(r"if (?:you search your|they search their) library this way, (?:they )?shuffle", t, re.I):
        return None
    if not isinstance(c.shuffles, dict) or (c.shuffles["who"] == "you") != t.lower().startswith("if you"):
        if c.shuffles is False and before and '"search"' in json.dumps(before[-1]):
            return ["nothing"]
        fail("shuffle", t)
    c.shuffles = False
    return [{"shuffle": "searched"}]


@fx.rule(r"each player who (?:searche[sd]|searched) (?:a|their) library this way shuffles")
def s_all_shuffle(m, c, p):
    if c.shuffles != "each":
        fail("shuffle", m[0])
    c.shuffles = False
    return [{"shuffle": "searched"}]


@fx.rule(r"(?:that player )?shuffles?(?: (?:your|their) library)?,? and puts? (" + THOSE + r") (?:back )?(?:on top(?: of (?:your|their) library)?(?: in any order)?|(second|third|fourth|fifth) from the top)")
def s_on_top(m, c, p):
    if not searched(c) or known(m[1] if "the card" not in m[1] else m[1].replace("the ", "that "), c) != "last" or c.pool["rest"]:
        fail("shuffle", m[0])
    c.shuffles = False
    c.it = c.moved = None
    e = {"what": "last", "shuffled": True}
    if m[2]:
        e["under"] = ["second", "third", "fourth", "fifth"].index(m[2].lower()) + 1
    return [{"put_on_library": e}]


@fx.rule(r"shuffle (the chosen cards?|the rest|" + THOSE + r") into your library(?: and put (the rest|the others?|the chosen cards?) (.+))?")
def s_shuffle_in(m, c, p):
    """The shuffling comes last, because nobody can follow a card through it."""
    if not searched(c) or not isinstance(c.shuffles, dict) or c.shuffles["who"] != "you":
        fail("shuffle", m[0])
    s = "rest" if m[1].lower() == "the rest" else known(m[1], c)
    if s == "rest" and not c.pool["rest"] or s not in ("rest", "last", "picked"):
        fail("shuffle", m[0])
    first = []
    if m[2]:
        d = picking.DEST.fullmatch(m[3].lower()) or fail("shuffle", m[0])
        other = "rest" if s != "rest" else "picked"
        if ("chosen" in m[2]) != (other == "picked"):
            fail("shuffle", m[0])
        first = [picking.goes(other, d, c)]
        s = "picked" if s == "last" else s
    back = [{"put_on_library": {"what": s, "random": True}}] if c.pool["both"] else []
    c.it = c.moved = None
    return first + back + shuffling(c)


@fx.rule(r"reveals? (" + THOSE + ")")
def s_reveal(m, c, p):
    if not searched(c) or not picking.live(c):
        fail("reveal", m[0])
    return [{"reveal": known(m[1], c)}]


@fx.rule(r"(?:" + PL + r" )?exiles? (" + THOSE + r")")
def s_exile(m, c, p):
    if not searched(c) or not picking.live(c):
        fail("exile", m[0])
    s = known(m[2], c)
    c.moved, c.it, c.last = None, "last", "moved"
    c.pool = None
    return [{"exile": s}]


@conditions.rule(r"you search(?:ed)? your library this way")
def c_searched(m, c):
    if not c.shuffles and not searched(c):
        fail("condition", m[0])
    return conditions.at_least({"count_sel": "searched"}, 1)


def plain(effects):
    """The ordinary search is one effect."""
    out = []
    for e in effects:
        if isinstance(e, dict):
            e = {k: {a: plain(b) if isinstance(b, list) else b for a, b in v.items()} if isinstance(v, dict) else v for k, v in e.items()}
        out.append(e)
    for i in range(len(out) - 2):
        short = in_one(*out[i:i + 3])
        if short:
            return out[:i] + [short] + plain(out[i + 3:])
    return out


def in_one(a, b, c):
    how = a.get("pick") if isinstance(a, dict) else None
    if not how or not how.get("search") or set(how) - {"from", "what", "count", "up_to", "reveal", "search", "who"} or not isinstance(b, dict):
        return None
    who = how.get("who", "you")
    if how["from"] != {"cards_in": {"zone": "library", "who": who}} or c != {"shuffle": who}:
        return None
    if how.get("count", 1) != 1 and "what" not in how:
        return None
    e = {"what": how.get("what", "any")}
    if who != "you":
        e = {"who": who, **e}
    if "count" in how:
        e["count"] = how["count"]
    put = b.get("put_onto_battlefield")
    if put and set(put) <= {"what", "tapped"} and put["what"] == "last":
        return {"search": {**e, "to": "battlefield", **({"tapped": True} if put.get("tapped") else {})}}
    if b in ({"return_to_hand": "last"}, {"put_into_graveyard": "last"}):
        return {"search": {**e, "to": "hand" if "return_to_hand" in b else "graveyard"}}
    return None


fx.FINISH.append(plain)
