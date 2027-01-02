"""What all players do one after the other: "starting with you, each player may
pay any amount of mana" (join forces), "each player may put a permanent card
onto the battlefield. Repeat this process until no one does"."""
import json
import re

import chosen
import effects as fx
import phrases
from conditions import at_least
from phrases import fail, known, value
from theirs import own

ONE = "one"
NONE = "none"


@fx.rule(r"(?:starting with you, each player|each player starting with you) may pay any amount of (mana|life)")
def r_join_forces(m, c, p):
    c.they, c.group = None, True
    c.added = m[1].lower()
    return [{"pay": {"who": {"starting_with": "you"}, "cost": [{"mana": "{X}"} if c.added == "mana" else {"pay_life": "x"}], "then": [{"add_up": "x"}]}}]


@phrases.NUMBERS.append
def paid(t, c):
    m = re.fullmatch(r"the total amount of (mana|life) paid this way|1 (life) (?:they|that player) paid this way", t)
    if not m:
        return None
    if c.added != (m[1] or m[2]):
        fail("value", t)
    return {"added_up": "each_player" if m[1] else c.they or fail("player", t)}


def again(do, yes):
    """All of it once more if somebody did something."""
    return [{"repeat": {"do": [{"note": NONE}, *do, {"if": {"is": {"chose": ONE}, "then": ["again"]}}]}}]


@fx.SENTENCES.append
def until_nobody(t, c, p, before):
    """ "Repeat this process until no one pays life." """
    m = re.fullmatch(r"repeat this process until no one (pays life|puts a card onto the battlefield)", t, re.I)
    if not m:
        return None
    note = {"note": ONE}
    if m[1].lower() == "pays life":
        if len(before) != 1 or c.added != "life":
            fail("repeat", t)
        before[0]["pay"]["then"].append({"if": {"is": at_least("x", 1), "then": [note]}})
        before[:] = again(before[:], note)
        return []
    if len(before) != 1 or "for_each" not in before[0]:
        fail("repeat", t)
    pick, put = before[0]["for_each"]["do"]
    if "pick" not in pick or "put_onto_battlefield" not in put:
        fail("repeat", t)
    before[0]["for_each"]["do"] = [pick, {"if": {"is": at_least({"count_sel": "picked"}, 1), "then": [put, note]}}]
    before[:] = again(before[:], note)
    return []


@fx.SENTENCES.append
def in_turn(t, c, p, before):
    """ "Starting with you, each player may put a permanent card from their hand
    onto the battlefield": one after the other, not at the same time."""
    m = re.fullmatch(r"starting with you, each player (may put .+ from their hand onto the battlefield)", t, re.I)
    if not m:
        return None
    with own(c, "each_player"):
        c.they = "that_player"
        do = fx.sentence("that player " + m[1], c, p, [])
    c.they, c.group, c.it, c.moved, c.last = None, True, None, None, None
    return [{"for_each": {"of": {"starting_with": "you"}, "do": do}}]


# ---- "A third of their life" ----

def shares(x):
    if isinstance(x, list):
        return [shares(y) for y in x]
    if not isinstance(x, dict):
        return x
    return {("share" if k == "half" else k): {**shares(v), "parts": 3} if k == "half" else shares(v) for k, v in x.items()}


@fx.SENTENCES.append
def thirds(t, c, p, before):
    if not re.search(r"\ba third of ", t, re.I) or re.search(r"\bhalf\b", t, re.I):
        return None
    return shares(fx.sentence(re.sub(r"\ba third of ", "half ", t, flags=re.I), c, p, before))


@fx.rule(r"put (those cards|the chosen cards) onto the battlefield( tapped)? under your control")
def r_yours(m, c, p):
    """ "Each opponent chooses a creature card in their graveyard. Put those cards ..." """
    s = c.it if c.last == "chosen" and c.it in ("picked", "last") else known("those cards", c)
    if isinstance(s, dict) and ("target" not in s or "card_in" not in c.targets[s["target"]]["what"]):
        fail("put", m[0])
    c.it, c.moved, c.last = "last", None, "moved"
    return [{"put_onto_battlefield": {"what": s, "yours": True, **({"tapped": True} if m[2] else {})}}]


# ---- Each of them for themselves ----

@fx.rule(r"(each (?:other )?(?:player|opponent)|that player) chooses (a creature type|a color)")
def r_each_chooses(m, c, p):
    """ "Each player chooses a creature type. ... of a type chosen this way" """
    who = phrases.player(m[1], c)
    c.own_types = m[1].lower().startswith("each")  # "That type" would be another one for each.
    return [{"choose": {"who": who, **chosen.choices(m[2].lower())[0]["choose"]}}]


@fx.rule(r"(?:then )?(each (?:other )?(?:player|opponent)) ([a-z]+ [^\"]+)")
def one_by_one(m, c, p):
    """ "Each player reveals the top card of their library, loses life equal to
    that card's mana value, then puts it into their hand": it does not matter
    that they do it one after the other."""
    if c.targets or not re.search(r"\b(they|their)\b", m[2]) or m[2].startswith("may "):
        fail("for each player", m[0])
    parts = re.split(r",? then |, (?=(?:loses|gains|discards|sacrifices|draws|mills|exiles|returns|puts|creates) )", m[2])
    if len(parts) > 1 and "that many" not in m[2]:
        # All of them do the first thing before anybody does the next.
        state = c.save()
        try:
            return [e for x in parts for e in fx.sentence(f"{m[1].lower()} {x}", c, p, [])]
        except fx.Unsupported:
            c.load(state)
    who = phrases.player(m[1], c)
    n = len(c.targets)
    before_ = c.they, c.group
    c.they, c.group, c.it, c.moved, c.last, c.pool = "that_player", False, None, None, None, None
    try:
        do = fx.sentence("that player " + m[2], c, p, [])
    finally:
        c.they, c.group = before_
    if len(c.targets) != n:
        fail("for each player", m[0])
    c.it = c.moved = c.last = c.pool = None
    return [{"for_each": {"of": who, "do": do}}]
