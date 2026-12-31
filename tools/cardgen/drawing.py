"""What happens instead of drawing a card, and as a card is drawn."""
import json
import re

import effects as fx
import statics
from conditions import condition
from phrases import all_of, begin, fail
from words import exact_noun

SELF = {"you": None, "a player": "each_player", "an opponent": "each_opponent"}
APART = r" except the first (?:one|card) (?:you|they) draw (?:in|during) each of (?:your|their) draw steps"
WOULD = re.compile(r"(?:as long as (?P<state>[^,]+), )?if (?P<who>you|a player|an opponent) would draw (?P<n>a card|one or more cards|two or more cards)"
                   r"(?:(?P<apart>" + APART + r")| while (?P<cond>[^,]+?)| during (?P<step>your draw step))?, (?P<do>.+)", re.I | re.S)
FIRST = re.compile(r"the first time (?P<who>you) would draw a card each turn(?P<apart>" + APART + r")?, (?P<do>.+)", re.I | re.S)
AT_LEAST = {"a card": None, "one or more cards": 1, "two or more cards": 2}


def change(t, c, p):
    """ "You may put a study counter on ~ instead" as the engine's `instead_of_draw`. """
    first, dot, more = t.partition(". ")
    first = first.rstrip(".")
    out = {}
    new, n = re.subn(r"\binstead ?|,? instead$", "", first, count=1, flags=re.I)
    if n != 1 or re.search(r"\binstead\b", new + more, re.I):
        fail("instead of drawing", t)
    first = new.strip()
    m = re.match(r"you may ", first, re.I)
    if m:
        out["optional"], first = True, first[m.end():]
    skips = re.match(r"(?:(?:that player|you|they) )?skips? that draw(?: and |$)", first, re.I)
    if skips:
        first = first[skips.end():]
    text = ". ".join(x for x in (first, more) if x)
    do = fx.body(text[:1].upper() + text[1:], c, p) if text else []
    out["do"] = do
    return out


def line(conv, t):
    """ "If you would draw a card, ... instead." """
    m = WOULD.fullmatch(t)
    once = None if m else FIRST.fullmatch(t)
    if not m and not once:
        return None
    m = m or once
    who = m["who"].lower()
    c = conv.ctx(it="this", they=None if who == "you" else "that_player", amount=m is not once and m["n"].lower() != "a card")
    e = {}
    if once:
        e["first"] = True
    if m["apart"]:
        e["except_first_in_draw_step"] = True
    ifs = []
    if not once:
        n = AT_LEAST[m["n"].lower()]
        if n:
            e["at_least"] = n
        ifs = [condition(x, conv.ctx(it="this")) for x in (m["state"], m["cond"]) if x]
        if m["step"]:
            ifs.append({"all": ["your_turn", {"step": "draw"}]})
    e.update(change(m["do"], c, conv.quoted))
    if c.targets or c.has_x:
        fail("instead of drawing", t)
    rule = {"rules": [{"instead_of_draw": e}]}
    if SELF[who]:
        rule = {"who": SELF[who], **rule}
    if ifs:
        rule["if"] = all_of(ifs)
    return [{"rules_for": rule}]


def for_now(who, e):
    return [{"rules_for": {**({} if who == "you" else {"who": who}), "rules": [{"instead_of_draw": e}], "until": "end_of_turn"}}]


@fx.rule(r"the next time (you|they|that player) would draw a card this turn, (.+)")
def r_next_time(m, c, p):
    you = m[1].lower() == "you"
    who = "you" if you else c.they or fail("player", m[0])
    old, c.they = c.they, "that_player"
    e = change(m[2], c, p)
    c.they = old
    return for_now(who, {"once": True, **e})


@fx.rule(r"until end of turn, if (target player|target opponent) would draw a card, (.+)|if (target player|target opponent) would draw a card, (.+) until end of turn")
def r_this_turn(m, c, p):
    who = fx.objects(m[1] or m[3], c)
    old, c.they = c.they, "that_player"
    e = change(m[2] or m[4], c, p)
    c.they = old
    return for_now(who, e)


@fx.rule(r"choose land or nonland and reveal cards from the top of your library until you reveal a card of the chosen kind")
def r_kind(m, c, p):
    dig = lambda f: [{"dig_until": {"until": f}}]
    begin(c, "you", "library", "found")
    c.pool = {**c.pool, "rest": True, "dug": 1}
    return [{"choose": {"what": {"word": ["land", "nonland"]}}},
            {"if": {"is": {"chose": "land"}, "then": dig({"type": "land"}), "else": dig({"not": {"type": "land"}})}}]


# ---- As a card is drawn ----

SHOWN = re.compile(r"(?P<may>you may )?reveal the first card you draw (?P<when>each turn|on each of your turns)(?: as you draw it)?\. (?P<then>whenever you reveal .+)", re.I | re.S)
THEN = re.compile(r"whenever you reveal (an? [^,]+? card) this way, (.+)", re.I | re.S)


def shown(conv, t):
    """ "Reveal the first card you draw each turn. Whenever you reveal a creature card this way, ..." """
    m = SHOWN.fullmatch(t)
    if not m:
        return None
    do = [{"reveal": "that"}]
    for part in re.split(r"(?<=\.) (?=Whenever you reveal)", m["then"]):
        q = THEN.fullmatch(part) or fail("as it is drawn", t)
        what = exact_noun(re.sub(r"^an? ", "", q[1].lower()), "hand")
        body = conv.do(q[2], conv.ctx(it="that"))
        do.append({"if": {"is": {"matches": ["that", what]}, "then": [{"when_you_do": body}]}})
    if m["may"]:
        do = [{"may": {"do": do}}]
    if m["when"].lower() != "each turn":
        do = [{"if": {"is": "your_turn", "then": do}}]
    return [{"as_drawn": {"first": True, "do": do}}]
