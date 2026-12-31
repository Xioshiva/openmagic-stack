"""Mutate and meld: permanents of more than one card (rules 702.140, 701.42)."""
import json
import re

import conditions
import effects as fx
import itself
import phrases
import words
from phrases import fail
from words import Unsupported, exact_noun


@phrases.NUMBERS.append
def n_mutated(t, c):
    m = re.fullmatch(r"times? (?:~|(it)) has mutated", t)
    if not m or m[1] and c.it != "this":
        return None
    return {"times_mutated": "this"}


# ---- Meld ----

def pair(noun, c):
    """ "~ and a creature named Graf Rats", both yours."""
    f = {"all": [exact_noun(re.sub(r"^an? ", "", noun), c=c), {"owner": "you"}, {"controller": "you"}]}
    if '"named"' not in json.dumps(f):
        fail("condition", noun)
    c.it = {"together": ["this", {"each": f}]}
    return f


MINE = {"all": [{"owner": "you"}, {"controller": "you"}]}


@conditions.rule(r"you both own and control ~ and (an? .+)")
def c_pair(m, c):
    return {"all": [{"matches": ["this", MINE]}, conditions.at_least({"count": pair(m[1], c)}, 1)]}


@conditions.rule(r"~ and (an? .+) are attacking, and you both own and control them")
def c_attacking_pair(m, c):
    f = pair(m[1], c)
    f["all"].append("attacking")
    return {"all": [{"matches": ["this", {"all": ["attacking", *MINE["all"]]}]}, conditions.at_least({"count": f}, 1)]}


@fx.rule(r"exile them, then meld them into (.+)")
def r_meld(m, c, p):
    if not (isinstance(c.it, dict) and c.it.get("together", [0])[0] == "this"):
        fail("meld", m[0])
    one, other = c.it["together"]
    # "~, Gaea Incarnate": the first words are those of the card itself.
    fits = [n for n in c.tokens.melded if n.lower() == m[1].lower() or m[1][0] == "~" and n.lower().endswith(m[1][1:].lower())]
    if len(fits) != 1:
        fail("meld", m[1])
    [into] = fits
    d = c.tokens.melded[into]
    if not isinstance(d, dict):
        fail("meld", f"{into}: {d}")
    c.tokens.defs[into] = d
    c.it, c.moved, c.last = "last", None, "moved"
    return [{"pick": {"from": other}}, {"exile": {"together": [one, "last"]}}, {"meld": {"what": "last", "into": into}}]


@fx.SENTENCES.append
def attacking(t, c, p, before):
    """ "... It enters tapped and attacking." """
    if not re.fullmatch(r"it enters tapped and attacking", t, re.I) or not before:
        return None
    melds = [e["meld"] for e in fx.walk(before[-1]) if "meld" in e]
    if len(melds) != 1:
        return None
    melds[0].update({"tapped": True, "attacking": True})
    return []


def result(conv, card):
    """The definition of what two cards become, or what is wrong with it."""
    parts = [p["name"] for p in card.get("all_parts", []) if p["component"] == "meld_part"]
    try:
        d = conv.card(card)
    except Exception as e:
        return e
    if len(parts) != 2:
        return Unsupported("parts of " + card["name"])
    return {**d, "token": True, "layout": "melded", "melds": sorted(parts), "mana_value": int(card["cmc"])}


# ---- Ways from another place ----

@itself.rule(r"you may cast ~ from your graveyard using its (mutate|blitz|bestow|warp) ability")
def i_from_graveyard(conv, m, d, c):
    conv.other_places.append((m[1].lower(), "graveyard"))


def other_places(conv, d):
    """The same way to cast the card, from there."""
    for name, zone in conv.other_places:
        found = [k[name] for k in d["keywords"] if isinstance(k, dict) and name in k]
        if len(found) != 1:
            fail("keyword", name)
        [way] = words.NAMED[name]["is"]["ways"]
        way = json.loads(json.dumps(way).replace('"$cost"', json.dumps(found[0])))
        d.setdefault("ways", []).append({**way, "from": zone})
