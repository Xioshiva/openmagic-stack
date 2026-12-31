"""Two targets with different descriptions in one sentence: "destroy target
creature and target land", "choose target creature you control and target
creature you don't control. ... Then those creatures fight each other"."""
import json
import re

import effects as fx
import phrases
from phrases import fail

SOME = r"(?:up to (?:one|two|x) )?(?:other |another )?"
TWO = re.compile(r"(" + SOME + r"target .+?) and (" + SOME + r"target .+)")
PLACE = re.compile(r".+? cards? ((?:from|in) (?:your|a) graveyard.*)")


def two(t, c):
    """The two selections that these words are about, or None."""
    m = TWO.fullmatch(t)
    if not m:
        return None
    a, b = m[1], m[2]
    place = PLACE.fullmatch(b)
    if place and re.search(r"\bcards?$", a):
        a += " " + place[1]  # "up to one target instant card and up to one target sorcery card from your graveyard"
    first = phrases.target_phrase(a, c)
    second = two(b, c) or [phrases.target_phrase(b, c)]
    if first is None or None in second:
        fail("target", t)
    return [first, *second]


def both(t, c):
    n = len(c.targets)
    found = two(t, c)
    if not found:
        return None
    if any('"player' in json.dumps(x["what"]).replace('"chosen_player"', "") for x in c.targets[n:]):
        fail("target", t)
    c.it, c.moved = {"together": found}, None
    if len(found) == 2 and all(isinstance(x, dict) and "target" in x for x in found):
        c.both = [x["target"] for x in found]
    return c.it


phrases.GROUPS.append(both)


@fx.rule(r"choose (" + SOME + r"target [^,.]+? and " + SOME + r"target [^,.]+)")
def r_choose_both(m, c, p):
    s = both(m[1].lower(), c)
    if s is None or len(s["together"]) != 2 or any(x.get("max", 1) != 1 for x in c.targets):
        fail("target", m[0])
    c.both = [x["target"] for x in s["together"]]
    return ["nothing"]


THE = re.compile(r"\b(?:the|that) (?:chosen )?(creature|permanent|artifact|land) (you control|an opponent controls|you don't control)\b", re.I)


def which(m, c):
    """The one of the two targets that these words mean."""
    side = "you" if m[2].lower() == "you control" else "opponent"
    fits = [i for i in c.both if json.dumps({"controller": side}) in json.dumps(c.targets[i]["what"]) or
            side == "opponent" and json.dumps({"not": {"controller": "you"}}) in json.dumps(c.targets[i]["what"])]
    return {"target": fits[0]} if len(fits) == 1 else fail("unclear", m[0])


def about_both(t, c, p, before):
    """What happens to one of them, or between them."""
    if not c.both:
        return None
    a, b = ({"target": i} for i in c.both)
    t = re.sub(r"^then,? ", "", t, flags=re.I)
    if re.fullmatch(r"(?:those|the chosen) creatures fight each other", t, re.I):
        c.it = c.moved = None
        return [{"fight": [a, b]}]
    m = re.fullmatch(r"each of those creatures deals damage equal to its (power|toughness) to the other", t, re.I)
    if m:
        c.it = c.moved = None
        return [{"damage": {"amount": {m[1].lower() + "_of": x}, "to": y, "from": x}} for x, y in ((a, b), (b, a))]
    m = re.fullmatch(THE.pattern + r" deals damage equal to its (power|toughness) to " + THE.pattern, t, re.I)
    if m:
        x, y = which(m, c), which(THE.search(t, m.end(2)), c)
        c.it = c.moved = None
        return [{"damage": {"amount": {m[3].lower() + "_of": x}, "to": y, "from": x}}]
    found = list(THE.finditer(t))
    if not found:
        return None
    if len({x[2].lower() for x in found}) != 1:
        fail("unclear", t)
    pair, one = c.both, which(found[0], c)
    c.both, c.it, c.moved = None, one, None
    words = found[0][1].lower()
    first = THE.sub(lambda m: "that " + words, t, count=1)
    out = fx.sentence(THE.sub("it", first), c, p, before)
    if any("target" in x for x in fx.walk(out) if x.get("target", one["target"]) not in pair):
        fail("unclear", t)
    c.both, c.it, c.moved = pair, None, None
    return out


fx.SENTENCES.insert(0, about_both)
