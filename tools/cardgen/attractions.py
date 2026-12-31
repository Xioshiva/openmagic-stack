"""Attractions (rule 718): what it does to visit them, to open them, and the die
that decides which ones are visited."""
import re

import conditions
import effects as fx
import phrases
import triggers
import words
from phrases import N, fail
from triggers import event
from words import number

VISITS, OPENS, CLAIMS = "visits an Attraction", "opens an Attraction", "claims a prize"


def visit(what="any"):
    return {"does": {"who": "you", "word": VISITS, **({"what": what} if what != "any" else {})}}


def tidy(t):
    """ "Visit" is a triggered ability (rule 702.159a). What the prize is stands
    where it is claimed, and `r_claim` says so."""
    prize = re.search(r"\nPrize \u2014 ([^\n]+)", t)
    if prize:
        t = t.replace(prize[0], "")
        t = t.replace("claim the prize!", "you claim the prize, " + prize[1][0].lower() + prize[1][1:])
    t = re.sub(r"^Visit \u2014 Choose (one|two)\.$", "Whenever you visit ~, choose \\1 \u2014", t, flags=re.M)
    return re.sub(r"^Visit \u2014 (\w)", lambda m: "Whenever you visit ~, " + m[1].lower(), t, flags=re.M)


def lights(card):
    """Every version of the card has other numbers lit up."""
    return card.get("attraction_versions") or [card["attraction_lights"]]


# ---- Events ----

@triggers.rule(r"you visit (~|an attraction)")
def e_visit(m):
    return event(visit("this" if m[1] == "~" else "any"), {"it": "this" if m[1] == "~" else "that", "they": None, "amount": True})


@triggers.rule(r"you open an attraction")
def e_open(m):
    return event({"does": {"who": "you", "word": OPENS}}, {"it": "that", "they": None})


@triggers.rule(r"you claim the prize of an attraction")
def e_claim(m):
    return event({"does": {"who": "you", "word": CLAIMS}}, {"it": None, "they": None})


@triggers.rule(r"you roll to visit your attractions(?:, if you roll an? (\d))?")
def e_roll(m):
    n = {"at_least": int(m[1]), "at_most": int(m[1])} if m[1] else {}
    return event({"rolls_dice": {**n, "to_visit": True}}, {"it": "this", "they": None, "amount": True})


# ---- What happens ----

@fx.rule(r"opens? (an|" + N + r") attractions?")
def r_open(m, c, p):
    n = 1 if m[1].lower() == "an" else number(m[1])
    return [{"open_attraction": {"count": n} if n != 1 else {}}]


@fx.rule(r"roll to visit your attractions")
def r_visit(m, c, p):
    return [{"roll_dice": {"sides": 6, "visit": True}}]


@fx.rule(r"you claim the prize, (.+)")
def r_claim(m, c, p):
    out = [{"does": {"who": "you", "word": CLAIMS}}]
    for t in re.split(r", then | and (?=open )", m[1]):
        out += fx.one(t, c, p)
    return out


@fx.rule(r"(target creature gains \w+) until end of turn, or until any player rolls a (\d), whichever comes first")
def r_until_rolled(m, c, p):
    out = fx.one(m[1] + " until end of turn", c, p)
    n = int(m[2])
    out[0]["modify"]["until"] = {"end_of_turn_or": {"rolls_dice": {"who": "any", "at_least": n, "at_most": n}}}
    return out


words.SUFFIXES.append((re.compile(r"(?:that hasn't|that haven't) been phased out with (?:~|this attraction)"), lambda m, c: {"not": "noted"}))


@fx.rule(r"(that creature) phases out until you roll a (\d) or less while rolling to visit your attractions")
def r_ride(m, c, p):
    what = phrases.known(m[1], c)
    until = {"rolls_dice": {"at_most": int(m[2]), "to_visit": True}}
    return [{"note_objects": what}, {"phase_out": {"what": what, "until": until}}]


# ---- What happened ----

@conditions.rule(r"you've visited an attraction this turn")
def c_visited(m, c):
    return {"at_least": [{"happened": visit()}, 1]}


def n_visited(t, c):
    if re.fullmatch(r"(?:the number of )?attractions? you've visited this turn", t.strip(), re.I):
        return {"objects_of": visit()}
    return None


phrases.NUMBERS.append(n_visited)
