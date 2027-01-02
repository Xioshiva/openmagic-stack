"""Exchanging control (rule 701.12b), and the rest of "change the target"."""
import re

import effects as fx
import words
from effects import rule
from phrases import fail, objects

ONE = r"(?:~|it|that spell|(?:up to one )?(?:another |other )?target .+?)"


@rule(r"(you may )?exchange control of (two (?:other )?target .+|those (?:permanents|creatures))")
def r_exchange_two(m, c, p):
    s = objects(m[2], c)
    if s == "last" and c.last != "chosen":
        fail("exchange", m[0])
    # One target and what has entered: "a permanent that shares a card type with it".
    if m[2].startswith("those") and c.event == "that" and len(c.targets) == 1 and not c.targets[0].get("max", 1) > 1:
        return offered(m[1], ["that", s], c)
    return offered(m[1], [s], c)


@rule(r"(you may )?exchange control of (" + ONE + r") and (" + ONE + r")")
def r_exchange(m, c, p):
    second = re.sub(r"(with power less than or equal to that creature's power) (an opponent controls)$", r"\2 \1", m[3])
    first = objects(m[2], c)
    if not (m[2] == "~" or "target" in m[2]):
        fail("exchange", m[0])
    # "A card type with it", "that creature's power": the first of the two.
    c.it, c.moved = first, None
    return offered(m[1], [first, objects(second, c)], c)


def offered(may, all, c):
    c.it, c.last, c.moved = "last", "moved", None
    out = [{"exchange_control": all}]
    return [{"may": {"do": out}}] if may else out


@fx.SENTENCES.append
def with_neither(t, c, p, before):
    m = re.fullmatch(r"if you control neither creature, (.+)", t, re.I)
    if not m:
        return None
    if not before or "exchange_control" not in before[-1]:
        fail("exchange", t)
    [both] = before[-1]["exchange_control"]
    return [{"if": {"is": {"matches": [both, {"controller": "opponent"}]}, "then": fx.sentence(m[1], c, p, [])}}]


@fx.SENTENCES.append
def no_exchange(t, c, p, before):
    """What is left if nothing changed hands."""
    m = re.fullmatch(r"if you (?:don't|can't|don't or can't) make an exchange, (.+)", t, re.I)
    if not m:
        return None
    if not before or "exchange_control" not in before[-1]:
        fail("exchange", t)
    return [{"if": {"is": {"not": {"at_least": [{"count_sel": "last"}, 1]}}, "then": fx.sentence(m[1], c, p, [])}}]


# ---- New targets ----


@rule(r"(you may )?change (the|a|any) (targets?) of (target .+?|that spell(?: or ability)?|it)(?: to (~|this creature|enchanted creature))?(?: if able)?")
def r_change_targets(m, c, p):
    e = {"of": objects(m[4], c)}
    if m[5]:
        e["to"] = "host" if "enchanted" in m[5] else "this"
    if m[2].lower() == "any":
        if m[5] or not m[1]:
            fail("target", m[0])
        return [{"new_targets": e["of"]}]
    if m[2].lower() == "a":
        e["one"] = True
    out = [{"change_targets": e}]
    return [{"may": {"do": out}}] if m[1] else out


words.SUFFIXES.append((re.compile(r"you neither own nor control(?=$|[ ,.])"),
                       lambda m, c: {"all": [{"owner": "opponent"}, {"controller": "opponent"}]}))
