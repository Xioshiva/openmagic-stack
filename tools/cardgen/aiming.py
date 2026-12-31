"""What becomes the target of a spell or ability, and what happens to either:
"whenever a creature you control becomes the target of a spell, ...", "counter
that spell or ability unless its controller pays {2}"."""
import re

import triggers
from phrases import fail
from triggers import event, subject
from triggers import rule as trigger
from words import all_of, exact_noun

SPELL = {"not": {"any_of": ["activated_ability", "triggered_ability"]}}
ABILITY = {"any_of": ["activated_ability", "triggered_ability"]}
BY = {None: "any", "an opponent controls": "opponent", "you control": "you"}
AIMED = r"becomes? the target of (?:an? |another )(.+?)(?: (an opponent controls|you control))?"


def aiming(t):
    """What aims at something: "spell or ability", "Aura spell"."""
    if t == "spell or ability":
        return None
    if t in ("spell", "ability"):
        return SPELL if t == "spell" else ABILITY
    if not re.fullmatch(r"[a-z ,]+ spell", t):
        fail("trigger", t)
    return all_of([exact_noun(t, "stack"), SPELL])


@trigger(r"(.+?) " + AIMED)
def e_target(m):
    who, more = None, {}
    t = m[1]
    q = re.fullmatch(r"you (?:or|(and/or)) (?:at least one |an? )(.+)", t)
    if q:
        who, t = "you", "a " + q[2]
        if q[1]:
            more["one_or_more"] = True
    elif t == "a player or permanent":
        who, t = "any", "a permanent"
    elif t == "you":
        who, t = "you", None
    f = subject(t) if t else {"not": "any"}
    w = {"what": f, "by": BY[m[3]]}
    of = aiming(m[2])
    if of:
        w["of"] = of
    if who:
        w["player"] = who
    # `that` is the spell or ability.
    it = None if who else f if f in ("this", "host") else "aimed"
    return event({"becomes_target": w}, {"it": it, "they": "that_player" if m[3] != "you control" else None, "aimed": True}, **more)


SUBJECT = r"(~|(?:enchanted|equipped) \w+)"


@trigger(SUBJECT + r" (?!becomes the target)([^,]+?)(?:, ([^,]+?))?,? or (becomes the target of .+)")
def e_either(m):
    """ "~ attacks or becomes the target of a spell" """
    out = []
    for verb in m.groups()[1:]:
        if verb:
            out += triggers.plain(m[1] + " " + verb)
    return out
