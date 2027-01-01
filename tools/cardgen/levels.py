"""Abilities that a permanent has only from some moment on: Classes, creatures
that level up, Spacecraft and Planets, Cases, "Max speed" and what is harnessed."""
import re

import by_hand
import costs
import effects as fx
import titles
from conditions import at_least
from phrases import MANA
from triggers import event
from triggers import rule as trigger
from words import Unsupported

CLASS = re.compile(r"(" + MANA + r"): Level (\d+)")
LEVELS = re.compile(r"LEVEL (\d+)(?:-(\d+)|\+)")
STATION = re.compile(r"(\d+)\+ \| (.+)", re.S)
SIZE = re.compile(r"(\d+)/(\d+)")
SOLVE = re.compile(r"To solve \u2014 (.+?)\.?")


def marked(word):
    return {"matches": ["this", {"marked": word}]}


SOLVED, HARNESSED = marked("solved"), marked("harnessed")
# "Solved \u2014 ...": what stands before the dash, and when the ability is there.
WORDS = {"Max speed": titles.MAX_SPEED, "Solved": SOLVED, "\u221e": HARNESSED}


def counters(kind, least, most=None):
    n = {"counters_on": {"on": "this", "kind": kind}}
    parts = [at_least(n, least)] + ([{"not": at_least(n, most + 1)}] if most else [])
    return parts[0] if len(parts) == 1 else {"all": parts}


def both(a, b):
    return a if b is None else {"all": [a, b]}


def gated(conv, t, cond, d, kind):
    """What a line says, but only as long as `cond` is true."""
    alone = {"keywords": [], "abilities": []}
    hand = by_hand.find(d["name"], t)
    if hand is not None:
        by_hand.abilities(conv, hand, alone, kind)
    else:
        conv.line(t, alone, kind)
    if alone["keywords"]:
        alone["abilities"].insert(0, {"static": {"affects": "this", "gives": [{"add_keyword": k} for k in alone["keywords"]]}})
    if not alone["abilities"] or set(alone) != {"keywords", "abilities"}:
        raise Unsupported("line: " + t)
    for a in alone["abilities"]:
        name, e = next(iter(a.items()))
        if name == "activated":
            e = {**e, "if": both(cond, e.get("if"))}
            a = {name: {**{x: v for x, v in e.items() if x != "do"}, "do": e["do"]}}
        elif name == "triggered":
            # "When this Class becomes level 2" says it already.
            word = cond["matches"][1].get("marked") if "matches" in cond else None
            if not (word and e["when"] == {"becomes": {"what": "this", "word": word}}):
                e = {"when": e["when"], "while": both(cond, e.get("while")), **{x: v for x, v in e.items() if x not in ("when", "while")}}
            a = {name: e}
        else:
            a = conv.only_if(a, cond, t)
        d["abilities"].append(a)


def becomes(word):
    return [{"modify": {"what": "this", "gives": [{"mark": word}], "until": "forever"}}]


def level(m, d):
    """ "{1}{R}: Level 2" (rule 716.2a)."""
    n = int(m[2])
    cond = {"not": marked(f"level {n}")}
    if n > 2:
        cond = {"all": [marked(f"level {n - 1}"), cond]}
    d["abilities"].append({"activated": {"cost": costs.parse(m[1]), "called": "class_level", "sorcery_speed": True, "if": cond,
                                         "do": {"effects": becomes(f"level {n}")}}})
    return marked(f"level {n}")


def solve(conv, m, d):
    """ "To solve \u2014 You control three or more artifacts" (rule 719.3a)."""
    c = conv.ctx(it="this")
    hand = by_hand.find(d["name"], m[0])
    cond = {"all": [{"not": SOLVED}, fx.condition(m[1], c) if hand is None else hand[0]["when"]]}
    d["abilities"].append({"triggered": {"when": {"step_begins": {"step": "end", "whose": "you"}}, "if": cond, "do": {"effects": becomes("solved")}}})


def size(cond, power, toughness, *more):
    return {"static": {"affects": "this", "gives": [*more, {"set_pt": [power, toughness]}], "if": cond}}


def read(conv, lines, card, d, kind, problems):
    """Reads what belongs to a level. Returns the other lines."""
    rest, cond, last = [], None, None
    creature = re.search(r"artifact creature at (\d+)\+", card["oracle_text"])
    steps = [m[1] for m in map(STATION.fullmatch, lines) if m]
    creature = creature[1] if creature else steps[0] if len(steps) == 1 and "power" in card else None
    for i, x in enumerate(lines):
        conv.links(x, lines)
        try:
            m = CLASS.fullmatch(x)
            if m:
                cond = level(m, d)
                continue
            m = LEVELS.fullmatch(x)
            if m:
                cond = last = counters("level", int(m[1]), int(m[2]) if m[2] else None)
                continue
            m = SIZE.fullmatch(x)
            if m and last:
                d["abilities"].append(size(last, int(m[1]), int(m[2])))
                last = None
                continue
            m = STATION.fullmatch(x)
            if m:
                cond, x = counters("charge", int(m[1])), m[2]
                if creature == m[1]:
                    d["abilities"].append(size(cond, int(card["power"]), int(card["toughness"]), {"add_type": "creature"}))
                    creature = None
            m = SOLVE.fullmatch(x)
            if m:
                solve(conv, m, d)
            elif cond:
                gated(conv, x, cond, d, kind)
            else:
                rest.append(x)
        except Unsupported as e:
            problems.append(e)
    if "Spacecraft" in d.get("subtypes", []) and "power" in card and (creature or not steps):
        problems.append(Unsupported("station: when it is a creature"))
    return rest


@trigger(r"~ becomes level (\d+)")
def t_level(m):
    return event({"becomes": {"what": "this", "word": "level " + m[1]}}, {"it": "this"})


