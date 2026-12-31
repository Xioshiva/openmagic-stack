"""Rooms: permanents with two doors that are unlocked one at a time (rule 709.5),
and what is face down."""
import re

import conditions
import effects as fx
import phrases
from becomes import described
from picking import pick
from phrases import N, fail
from triggers import event
from triggers import rule as trigger
from words import all_of, any_of, exact_noun, number

ROOMS = r"(rooms? you control)"


@trigger(r"you unlock this door")
def t_door(m):
    return event({"unlocks": {"what": "this_door"}}, {"it": "this"})


@trigger(r"you fully unlock an? room")
def t_whole(m):
    return event({"unlocks": {"what": "whole_room"}}, {"it": "that"})


@trigger(r"you turn a permanent face up")
def t_turned(m):
    return event({"does": {"who": "you", "word": "turns a permanent face up"}}, {"it": "that"})


@fx.rule(r"(look at|reveal) (target face-down .+|each face-down .+)")
def r_look(m, c, p):
    return [{m[1].lower().replace(" ", "_"): phrases.objects(m[2], c)}]


ONTO = re.compile(r"\b((?:return|put)s? [^.\"]*?(?:to|onto) the battlefield)((?: under (?:your|its owner's|their owners?'s?) control)?) (?:(face up or )?face down)( and tapped| tapped)?"
                  r"((?: under (?:your|its owner's|their owners?'s?) control)?)", re.I)
PLACED = "put_onto_battlefield"


@fx.SENTENCES.append
def onto_face_down(t, c, p, before):
    """ "Return it to the battlefield face down under your control." """
    m = ONTO.search(t)
    if not m or '"' in t:
        return None
    if ONTO.search(t[m.end():]):
        fail("face down", t)
    tapped = " tapped" if m[4] else ""
    out = fx.sentence(t[:m.start()] + m[1] + tapped + m[2] + m[5] + t[m.end():], c, p, before)
    found = [e for e in fx.walk(out) if PLACED in e]
    if len(found) != 1:
        fail("face down", t)
    down = {PLACED: {**found[0][PLACED], "face_down": []}}
    if m[3]:
        up = {**found[0]}
        found[0].clear()
        found[0]["may"] = {"do": [up], "otherwise": [down]}
    else:
        found[0].update(down)
    return out


@fx.SENTENCES.append
def like_this(t, c, p, before):
    """ "They're 2/2 Cyberman artifact creatures." """
    m = re.fullmatch(r"(?:it's|they're) (?:an? )?(\d+/\d+ .+|forest land)", t, re.I)
    found = [e[PLACED] for e in fx.walk(before) if PLACED in e and e[PLACED].get("face_down") == []] if m else []
    if len(found) != 1:
        return None
    if "/" not in m[1]:
        found[0]["face_down"] = [{"set_types": ["land"]}, {"set_land_types": ["Forest"]}]
        return []
    # It is a 2/2 creature already.
    gives = described(m[1], c, p)
    found[0]["face_down"] = [g for g in gives if g not in ({"set_pt": [2, 2]}, {"add_type": "creature"}, {"set_types": ["creature"]})] or gives
    return []


def doors(t, c):
    """ "unlocked doors among Rooms you control", "different names among unlocked doors of Rooms you control" """
    m = re.fullmatch(r"unlocked doors? (?:among|of) " + ROOMS, t)
    if m:
        return {"unlocked_doors": exact_noun(m[1], c=c)}
    m = re.fullmatch(r"different names among unlocked doors of " + ROOMS, t)
    # Only the doors that are unlocked have their names.
    return {"kinds": {"of": {"each": exact_noun(m[1], c=c)}, "what": "name"}} if m else None


phrases.NUMBERS.append(doors)


@conditions.rule(r"there are (" + N + r") or more ((?:unlocked doors|different names) among .+)")
def c_doors(m, c):
    return conditions.at_least(doors(m[2], c) or fail("condition", m[0]), number(m[1]))


@fx.rule(r"(unlock a locked|lock or unlock a) door of (.+)")
def r_door(m, c, p):
    how = "unlock" if m[1].startswith("unlock") else "either"
    one = re.fullmatch(r"an? (room .+)", m[2].lower())
    if one:
        f = exact_noun(one[1], c=c)
        e = pick({"each": all_of([f, "has_locked_door"]) if how == "unlock" else f})
        c.moved, c.it = None, "picked"
        return [e, {"change_door": {"what": "picked", "how": how}}]
    return [{"change_door": {"what": phrases.objects(m[2], c), "how": how}}]
