"""Abilities that trigger an additional time, or not at all."""
import re

import conditions
import statics
import triggers
from phrases import fail
from words import all_of, any_of, exact_noun

# "a creature entering" -> "a creature enters"
FINITE = {"entering the battlefield": "enters", "entering": "enters", "dying": "dies", "attacking": "attacks", "leaving the battlefield": "leaves the battlefield",
          "being dealt damage": "is dealt damage", "dealing": "deals", "drawing": "draws", "gaining": "gains", "casting": "cast", "copying": "copy"}
PARTS = re.compile(r"\b(" + "|".join(sorted(FINITE, key=len, reverse=True)) + r")\b")


def cause(t):
    """The event in "a creature you control dying causes ..."."""
    if t == "turning a face-down permanent face up":
        return {"turned_face_up": "any"}
    t = re.sub(r"\bentering or leaving the battlefield\b", "entering or leaves the battlefield", t)
    t = PARTS.sub(lambda m: FINITE[m[1]], t)
    t = re.sub(r"^you gains", "you gain", t)
    t = re.sub(r"^(artifacts and creatures|creatures|permanents|lands) (.+)", lambda m: plural(m[1]) + " " + m[2], t)
    found = [e for e, _ in triggers.events("whenever", t)]
    if any(set(e) != {"when"} for e in found):
        fail("cause", t)
    whens = [e["when"] for e in found]
    return whens[0] if len(whens) == 1 else {"any_of": whens}


def plural(t):
    return {"artifacts and creatures": "an artifact or creature", "creatures": "a creature", "permanents": "a permanent", "lands": "a land"}[t]


def sources(t, c):
    """Whose abilities: "a permanent you control", "a Shaman or another Wizard you control"."""
    if t == "~":
        return "this"
    if "spell" in t:
        fail("trigger again", t)  # The engine only looks at permanents.
    if t in ("equipped creature", "enchanted creature"):
        return "host"
    if t == "~ or an equipment attached to it":
        return any_of(["this", {"all": [{"subtype": "Equipment"}, {"attached_to": "this"}]}])
    m = re.fullmatch(r"an? (.+?) or (another .+? you control)", t)
    if m:
        return any_of([all_of([exact_noun(m[1], c=c), {"controller": "you"}]), exact_noun(m[2], c=c)])
    return exact_noun(re.sub(r"^an? ", "", t), c=c)


AGAIN = r"(?:that ability|it) triggers an additional time"


@statics.rule(r"if (?P<why>.+?) causes a triggered ability of (?P<of>an? .+?) to trigger, " + AGAIN)
def s_caused(m, c, p):
    return [{"triggers_again": {"of": sources(m["of"].lower(), c), "by": cause(m["why"].lower())}}]


@statics.rule(r"if a triggered ability of (?P<of>.+?) triggers(?: while (?P<if>.+))?, " + AGAIN)
def s_again(m, c, p):
    e = {"of": sources(m["of"].lower(), c)}
    if m["if"]:
        e["if"] = conditions.condition(m["if"], c)
    return [{"triggers_again": e}]


@statics.rule(r"(?P<why>.+? (?:entering|dying)(?: or dying)?(?: the battlefield)?) don't cause abilities(?: of (?P<of>.+?))? to trigger")
def s_stops(m, c, p):
    e = {"by": cause(m["why"].lower().replace("entering or dying", "entering or dies"))}
    if m["of"]:
        e["of"] = sources(m["of"].lower(), c)
    return [{"stops_triggers": e}]
