"""What becomes the target of a spell or ability, and what happens to either:
"whenever a creature you control becomes the target of a spell, ...", "counter
that spell or ability unless its controller pays {2}"."""
import re

import triggers
from phrases import fail
from statics import rule as static
from triggers import event, subject
from triggers import rule as trigger
from words import COLORS, all_of, exact_noun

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


# ---- What can't be a target ----

OURS = {None: {}, " your opponents control": {"by": "opponent"}, " you control": {"by": "you"}}
WHOSE = r"( your opponents control| you control)?"


def spells(t, c):
    """ "Blue or black spells", "abilities from artifact sources": the field `only`, and what they come from."""
    m = re.fullmatch(r"(?:(.+) )?spells", t)
    if m:
        return "spells", exact_noun(m[1] + " spell", "stack", c=c) if m[1] else None
    m = re.fullmatch(r"abilities(?: from (.+) sources)?", t)
    if m and not re.search(r"\bsources?\b", m[1] or ""):
        return "abilities", colored(m[1]) or exact_noun(m[1], c=c) if m[1] else None
    fail("target", t)


def colored(t):
    m = re.fullmatch(r"(non)?(white|blue|black|red|green)", t)
    f = {"color": COLORS[m[2]]} if m else None
    return {"not": f} if m and m[1] else f


def bans(t, c):
    """Modifications for "can't be the target of ..."."""
    out, whose = [], None
    for x in reversed(re.split(r" or (?=abilities\b)", t)):
        m = re.fullmatch(r"(.+?)" + WHOSE, x)
        # "Spells or abilities your opponents control": both of them.
        whose = m[2] or whose
        only, f = spells(m[1], c)
        out.insert(0, {"only": only, **({"from": f} if f else {}), **OURS[whose]})
    if len(out) == 2 and {**out[0], "only": 0} == {**out[1], "only": 0}:
        out = [{k: v for k, v in out[0].items() if k != "only"}]
    return [{"cant_be_target_of": x} for x in out]


@static(r"cards in graveyards can't be the targets of spells or abilities")
def s_no_cards(m, c, p):
    return [{"rules_for": {"who": "each_player", "rules": [{"cant_target": {"in_zone": "graveyard"}}]}}]


@static(r"while an opponent is choosing targets as part of casting a spell they control or activating an ability they control, that player must choose at least one (\w+) on the battlefield if able")
def s_must_target(m, c, p):
    return [{"rules_for": {"who": "each_opponent", "rules": [{"must_target": exact_noun(m[1], c=c)}]}}]


@static(r"(\w+) on the battlefield and (\w+) cards in graveyards can't be the targets of spells or abilities your opponents control")
def s_no_kind(m, c, p):
    f = exact_noun(m[1], c=c)
    if f != exact_noun(m[2], c=c):
        fail("line", m[0])
    return [{"rules_for": {"who": "each_opponent", "rules": [{"cant_target": all_of([f, {"any_of": ["on_battlefield", {"in_zone": "graveyard"}]}])}]}}]
