"""Counters on several things at once, "each of them", and places in a library
that are not the top or the bottom."""
import re

import effects as fx
import phrases
import words
from effects import PL
from phrases import KIND, N, counter_kind, fail, objects, player, value
from words import all_of, any_of, exact_noun

HOW_MANY = r"(?:" + N + r"|x|that many|twice x)"
NEXT = re.compile(r"(?:, and |, | and )(?=" + HOW_MANY + r" (?:additional )?" + KIND.replace("(", "(?:", 1) + r" counters? on )", re.I)


@fx.SENTENCES.append
def shared_out(t, c, p, before):
    """ "Put a +1/+1 counter on target creature and a +1/+1 counter on ~." """
    m = re.fullmatch(r"put (.+)", t, re.I)
    parts = NEXT.split(m[1]) if m and '"' not in t else []
    if len(parts) < 2 or not re.match(HOW_MANY + r" [^,]+? on ", parts[0], re.I):
        return None
    out = []
    for x in parts:
        out += fx.sentence("put " + re.sub(r"\ba third target\b", "another target", x), c, p, [])
    c.moved, c.it, c.last = None, None, None
    return out


@phrases.GROUPS.append
def each_of_them(t, c):
    m = re.fullmatch(r"(?:each|all|both) of (them|those (?!cards)[a-z]+|the chosen [a-z]+|up to .+)", t)
    return objects(m[1], c) if m and "target" not in t else None


PLACES = ["second", "third", "fourth", "fifth", "sixth", "seventh"]


@fx.rule(r"put (.+?) into (?:its owner's|their owners?'?s?|your) library (?:(" + "|".join(PLACES) + r") from the top|just beneath the top (" + N + r"|x) cards? of that library)")
def r_under(m, c, p):
    what = re.sub(r"^~ from your graveyard$", "~", m[1])
    if "card" in what and "target" not in what and what != "that card":
        fail("library", m[0])
    s = objects(what, c)
    c.moved, c.it = None, None
    if isinstance(s, dict) and "target" in s:
        c.away = ("library", s)
    return [{"put_on_library": {"what": s, "under": PLACES.index(m[2].lower()) + 1 if m[2] else value(m[3], c)}}]


@fx.rule(r"put ((?:up to )?(?:" + N + r"|any number of) target .+? cards? from .+? graveyards?|(?:up to )?(?:" + N + r"|any number of) target cards from .+? graveyards?) "
         r"on (?:the )?(top|bottom) of (?:your|their|their owners?'?s?) librar(?:y|ies) in any order")
def r_in_order(m, c, p):
    s = objects(m[1], c)
    c.moved, c.it = None, None
    return [{"put_on_library": {"what": s, **({"bottom": True} if m[2].lower() == "bottom" else {}), "ordered": True}}]


@fx.rule(r"(?:" + PL + r" )?puts? the cards (?:from|in) (your|their) hand on (?:the )?(top|bottom) of (?:your|their) library(?: in any order)?")
def r_hand_back(m, c, p):
    who = player(m[1] or "you", c)
    if who == "you" and m[2].lower() != "your" or isinstance(who, str) and who.startswith("each_"):
        fail("library", m[0])
    c.moved, c.it, c.last, c.counted = None, "last", "moved", "moved"
    return [{"put_on_library": {"what": {"cards_in": {"zone": "hand", "who": who}}, **({"bottom": True} if m[3].lower() == "bottom" else {})}}]


# ---- "Your choice of a flying counter or a trample counter" ----

ONE = r"(?:(?:an?|two|three) )?" + KIND.replace("(", "(?:", 1) + r"(?: counters?)?"


@fx.rule(r"put (your choice of )?(an? " + ONE + r"(?:, " + ONE + r")*,? or " + ONE + r") on (.+)")
def r_choice_of(m, c, p):
    s = objects(m[3], c)
    if s == "that" and c.about_spell:
        fail("counters", m[0])
    out, options = [], []
    for x in re.split(r", or |, | or ", m[2].lower()):
        q = re.fullmatch(r"(?:(" + N + r") )?(.+?)(?: counters?)?", x)
        k, n = counter_kind(q[2], m[0]), value(q[1], c) if q[1] else 1
        options.append(k)
        out.append({"if": {"is": {"chose": k}, "then": [{"put_counters": {"on": s, "kind": k, **({"count": n} if n != 1 else {})}}]}})
    if len(set(options)) != len(options) or "counter" not in m[2].lower():
        fail("counters", m[0])
    return [{"choose": {"what": {"word": options}}}] + out


# ---- "Return all creatures to their owners' hands except for Krakens." ----

@fx.SENTENCES.append
def all_except(t, c, p, before):
    m = re.fullmatch(r"(return all|destroy all|exile all|tap all) ([^,\"]+?)( to their owners' hands)? except for (.+)", t, re.I)
    if not m or "target" in t:
        return None
    but = any_of([exact_noun(x, c=c) for x in re.split(r", and |, | and ", m[4].lower())])
    s = {"each": all_of([exact_noun(m[2].lower(), c=c), {"not": but}])}
    verb = m[1].lower().split()[0]
    if (verb == "return") != bool(m[3]):
        fail("except", t)
    c.moved, c.it, c.last = None, "last", "moved"
    return [{"return_to_hand" if verb == "return" else verb: s}]


# ---- "Put target creature card from defending player's graveyard onto the battlefield under your control tapped and attacking." ----

HOW = r"(?: tapped| and attacking| attacking| transformed| under your control| under (?:its|their) owners?'?s? control)"


@fx.rule(r"(?:put|return) (.+?) (?:onto|to) the battlefield(" + HOW + "*)")
def r_there(m, c, p):
    low = m[1].lower()
    if not re.search(r"\bcards?\b", low) or re.search(r"\b(?:it|them|that|those|the)\b", low) or re.search(r"\bfrom among\b", low):
        fail("onto the battlefield", m[0])
    s = objects(m[1], c)
    e = {"what": s}
    how = m[2].lower()
    for word, key in (("tapped", "tapped"), ("attacking", "attacking"), ("transformed", "transformed"), ("your control", "yours")):
        if word in how:
            e[key] = True
    if not re.search(r"your (?:hand|graveyard|library)", low) and "control" not in how:
        fail("whose control", m[0])
    c.moved, c.it, c.last = None, "last", "moved"
    return [{"put_onto_battlefield": e}]
