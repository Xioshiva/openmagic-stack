"""Soulbond and the creature that something is paired with (rule 702.95)."""
import re

import conditions
import effects as fx
import words
from phrases import exact_noun

PARTNER = {"partner_of": "this"}
PAIR = re.compile(r"as long as ~ is paired with another creature, (?:both|each of those) creatures (get|have|gain|ha|get)s? (.+)", re.I)


def line(conv, t):
    """ "As long as ~ is paired with another creature, both creatures have flying." """
    m = PAIR.fullmatch(t)
    if not m:
        return None
    verb = {"ha": "have"}.get(m[1].lower(), m[1].lower())
    out = conv.static(f"Creatures you control {verb} {m[2]}")
    for a in out:
        a["static"].update({"affects": {"any_of": ["this", {"is": PARTNER}]}, "if": {"matches": ["this", "paired"]}})
    return out


words.SUFFIXES.append((re.compile(r"(?:it's|~ is) paired with(?=$|[ ,.])"), lambda m, c: {"is": PARTNER}))


@conditions.rule(r"(?:(~|it)(?:'s| is) )?paired with (an?(?:other)? .+)")
def c_paired(m, c):
    who = c.it if c.it and m[1] != "~" else "this"
    if m[2] in ("a creature", "another creature"):
        return {"matches": [who, "paired"]}
    return {"matches": [{"partner_of": who}, exact_noun(re.sub("^an? ", "", m[2]), c=c)]}


@fx.SENTENCES.append
def partner_too(t, c, p, before):
    m = re.fullmatch(r"if it's paired with a creature, that creature (?:also )?(gets .+)", t, re.I)
    if not m or c.it is None:
        return None
    one, c.it = c.it, {"partner_of": c.it}
    out = fx.joined("it " + m[1], c, p)
    c.it = one
    return out
