"""Kinds of counters: "choose a counter on target permanent. Put another counter of
that kind on it", "for each kind of counter on target permanent"."""
import re

import conditions
import effects as fx
import phrases
from phrases import fail, group, known, target_phrase
from words import all_of, counter_kind

CHOSEN = "chosen"
ON = r"(target permanent or player|target [^\",]+|~|it|that \w+)"
THERE = r"(it|~|that (?:permanent|creature|artifact|enchantment|permanent or player)|either of those tokens|each other creature you control|target permanent you control)"


def on(t, c):
    s = target_phrase(t, c) if "target" in t.lower() else known(t, c)
    if not isinstance(s, (dict, str)):
        fail("counters", t)
    return s


def there(t, c):
    """The permanent or player with the counters, or another one."""
    t = t.lower()
    if t.startswith("that "):
        return c.it or fail("counters", t)
    return on(t, c)


@fx.rule(r"choose a (?:kind of )?counter on (?:" + ON + r"|an? (.+?))( you control)?")
def r_choose(m, c, p):
    if m[1]:
        s = c.it = on(m[1] + (m[3] or ""), c)
        c.moved = c.last = None
    elif "kind of" in m[0]:
        # "... on each other creature you control": the counter is on one creature.
        return choose_on_one(m, c)
    else:
        s = group(m[2] + (m[3] or ""), c)
    c.kind = True
    return [{"choose": {"what": {"counter_kind": s}}}]


def choose_on_one(m, c):
    s = group(m[2] + (m[3] or ""), c)
    s = {"each": all_of([s["each"], "has_counters"])}
    c.it, c.moved, c.last, c.kind = "last", None, "chosen", True
    return [{"pick": {"from": s}}, {"choose": {"what": {"counter_kind": "last"}}}]


@fx.rule(r"choose a kind of counter at random that ~ doesn't have on it from among (.+)")
def r_random(m, c, p):
    kinds = [counter_kind(re.sub("^and ", "", k), m[0]) for k in re.split(", ", m[1].lower())]
    c.kind = True
    return [{"choose": {"what": {"new_counter_kind": {"of": kinds, "without": "this"}}, "random": True}}]


@fx.rule(r"put (?:a|another|an additional) counter of that kind on " + THERE + r"(?: if it doesn't have a counter of that kind on it)?")
def r_put(m, c, p):
    if not c.kind:
        fail("counters", m[0])
    t, before = m[1].lower(), []
    if t.startswith("each other"):
        s = {"except": [group("creatures you control", c), c.it]}
    elif t.startswith("either"):
        s, before = "picked", [{"pick": {"from": "last"}}]
    else:
        s = there(t, c)
    put = [*before, {"put_counters": {"on": s, "kind": CHOSEN}}]
    if "if it doesn't" in m[0].lower():
        put = [{"if": {"is": {"not": conditions.at_least({"counters_on": {"on": s, "kind": CHOSEN}}, 1)}, "then": put}}]
    return put


@fx.rule(r"give that (?:permanent or player|player|permanent) another counter of that kind")
def r_give(m, c, p):
    if not c.kind:
        fail("counters", m[0])
    return [{"put_counters": {"on": c.it or fail("counters", m[0]), "kind": CHOSEN}}]


@fx.SENTENCES.append
def another_or_less(t, c, p, before):
    """ "Put another counter of that kind on it or remove one from it" """
    m = re.fullmatch(r"put another counter of that kind on it or remove one from it", t, re.I)
    if not m or not c.kind:
        return None
    s = on("it", c)
    return [{"may": {"do": [{"put_counters": {"on": s, "kind": CHOSEN}}], "otherwise": [{"remove_counters": {"from": s, "kind": CHOSEN}}]}}]


@fx.SENTENCES.append
def this_or_that(t, c, p, before):
    """ "You may put your choice of a +1/+1 counter or a counter of that kind on ~" """
    m = re.fullmatch(r"you may put your choice of an? (\S+) counter or a counter of that kind on (~|it)", t, re.I)
    if not m or not c.kind:
        return None
    s = on(m[2], c)
    other = {"may": {"do": [{"put_counters": {"on": s, "kind": counter_kind(m[1], t)}}]}}
    return [{"may": {"do": [{"put_counters": {"on": s, "kind": CHOSEN}}], "otherwise": [other]}}]


@lambda f: fx.SENTENCES.insert(0, f)
def for_each_kind(t, c, p, before):
    m = re.fullmatch(r"(?:then )?for each kind of counter (?:on|among) (?:" + ON + r"|([^\",]+)), (.+)", t, re.I)
    if not m:
        return None
    if m[1]:
        s = on(m[1], c)
        it, c.it = c.it, s
        c.moved = None
    else:
        s, it = group(m[2], c), c.it
    kind, c.kind = c.kind, True
    try:
        do = fx.sentence(m[3], c, p, [])
    finally:
        c.kind = kind
    c.it, c.moved = (s if m[1] else it), None
    return [{"for_each_kind": {"on": s, "do": do}}]


@fx.rule(r"double the number of each kind of counter you have")
def r_double(m, c, p):
    return [{"double_counters": {"on": "you"}}]


@phrases.NUMBERS.append
def n_kinds(t, c):
    m = re.fullmatch(r"(?:different )?kinds? of counters? (?:on|among) (.+)", t)
    if not m:
        return None
    s = known(m[1], c) if m[1] in ("it", "~") else group(m[1], c)
    return {"kinds": {"of": s, "what": "counter"}}
