"""Banding, attackers that become blocked by an effect, and tokens that enter
blocking."""
import re

import conditions
import effects as fx
import making
import words
from conditions import QUANTITY, at_least, compare, quantity
from phrases import N, fail, known
from words import all_of, counter_kind, exact_noun, number

THIS = r"~|it|that creature|enchanted creature|equipped creature"


def of(t, c, m):
    """The creature that others band with or block."""
    return "this" if t == "~" else known(t, c) if c else words.unsupported(m[0])


words.SUFFIXES.append((re.compile(rf"banded with ({THIS})(?=$|[ ,.])"), lambda m, c: {"banded_with": of(m[1], c, m)}))


@fx.rule(r"(.+?attacking creatures?) becomes? blocked|(attacking creatures) become blocked")
def r_blocked(m, c, p):
    s = {"each": "attacking"} if m[2] else fx.on_battlefield(fx.objects(m[1], c), c, m[0])
    c.it = s
    return [{"become_blocked": s}]


@fx.rule(r"(create .+? tokens?(?: with [^\"]+?| that's a copy of that creature)?) (?:that's|and that's) blocking (.+)")
def r_blocking(m, c, p):
    """ "Create a 1/1 green Saproling token that's blocking target creature" """
    aims = "target" in m[2].lower()
    s = fx.objects(m[2], c)
    out = fx.one(m[1], c, p)
    name, e = next(iter(out[-1].items()))
    if len(out) != 1 or name not in ("create_token", "create_copy") or "attacking" in e or aims and len(c.targets) != 1:
        fail("token", m[0])
    e["attacking"] = {"blocking": s}
    return out


@fx.rule(r"(put .+? onto the battlefield) blocking (that creature)")
def r_put_blocking(m, c, p):
    out = fx.one(m[1], c, p)
    e = out[-1].get("put_onto_battlefield")
    if c.event != "that" or e is None or "attacking" in e:
        fail("blocking", m[0])
    e["attacking"] = {"blocking": "that"}
    return out


@conditions.rule(QUANTITY + r"(.+?) (?:is|are) blocking (it|~|that creature)")
def c_blocked_by(m, c):
    f = all_of([exact_noun(("another " if "other" in m["q"] else "") + m[2], c=c), {"blocks": of(m[3], c, m)}])
    return compare({"count": f}, *quantity(m["q"]))


@conditions.rule(r"at least one other (wall) creature is blocking (that creature) and no non-wall creatures are blocking that creature")
def c_wall(m, c):
    blocks = {"blocks": of(m[2], c, m)}
    wall = {"subtype": m[1].capitalize()}
    return {"all": [at_least({"count": all_of([wall, "other", blocks])}, 1), {"not": at_least({"count": all_of([{"not": wall}, blocks])}, 1)}]}


# ---- Other things that are about a fight ----

words.SUFFIXES.append((re.compile(rf"blocking or blocked by ({THIS})(?=$|[ ,.])"),
                       lambda m, c: words.any_of([{"blocks": of(m[1], c, m)}, {"blocked_by": of(m[1], c, m)}])))
words.SUFFIXES.append((re.compile(rf"blocked by ({THIS})(?=$|[ ,.])"), lambda m, c: {"blocked_by": of(m[1], c, m)}))
words.SUFFIXES.append((re.compile(r"that blocked ~ this turn"), lambda m, c: {"this_turn": {"blocked_by": {"who": "this", "by": "any"}}}))
words.SUFFIXES.append((re.compile(r"(?:it|~) blocked this turn"), lambda m, c: {"this_turn": {"blocks_one": {"who": "this", "what": "any"}}}
                       if c is None or c.it == "this" else words.unsupported(m[0])))
words.SUFFIXES.append((re.compile(r"that blocked or was blocked this turn"),
                       lambda m, c: words.any_of([{"this_turn": {"blocks": "any"}}, {"this_turn": {"becomes_blocked": "any"}}])))


@fx.rule(r"put up to x (\S+) counters on ~ but not more than (" + N + ") in total")
def r_wind_up(m, c, p):
    kind = counter_kind(m[1], m[0])
    room = {"plus": [number(m[2]), {"times": [-1, {"counters_on": {"on": "this", "kind": kind}}]}]}
    most = {"if": {"is": {"at_least": [room, "x"]}, "then": "x", "else": room}}
    return [{"choose": {"what": {"number": [0, most]}}}, {"put_counters": {"on": "this", "kind": kind, "count": "chosen_number"}}]


@fx.rule(r"(.+?) (it|that creature) and ~( to their owners' hands)? at end of combat")
def r_both_at_end(m, c, p):
    """ "Destroy it and ~ at end of combat" """
    from actions import a_end_of_combat  # noqa: F401
    s = known(m[2].lower(), c)
    end = " to its owner's hand" if m[3] else ""
    out = []
    for t in (m[2], "~"):
        c.it = s
        out += fx.one(f"{m[1]} {t}{end} at end of combat", c, p)
    first, second = (x["later"]["do"][0] for x in out)
    name = next(iter(first))
    if list(second) != [name] or not isinstance(first[name], (str, dict)):
        fail("later", m[0])
    out[0]["later"]["do"] = [{name: {"together": [first[name], second[name]]}}]
    return out[:1]


@fx.SENTENCES.append
def at_end(t, c, p, before):
    m = re.fullmatch(r"at end of combat, (.+)", t, re.I)
    if not m:
        return None
    n, keep = len(c.targets), c.it
    out = fx.joined(m[1], c, p)
    if len(c.targets) != n:
        fail("later", m[0])
    c.it = keep
    return [{"later": {"when": {"step_begins": {"step": "end_combat", "whose": "any"}}, "do": out}}]


@fx.rule(r"(destroy|exile) (it|~) and (all .+)")
def r_all_of_them(m, c, p):
    s = known(m[2].lower(), c)
    rest = fx.objects(m[3], c)
    c.it = {"together": [s, rest]}
    return [{m[1].lower(): c.it}]


@fx.rule(r"put an? (\S+) counter on (target creature) or that creature gains (.+)")
def r_counter_or(m, c, p):
    kind = counter_kind(m[1], m[0])
    names = [w for w in re.split(r", or |, | or ", m[3].lower()) if w]
    if not all(w in words.KEYWORDS for w in names):
        fail("choice", m[0])
    s = fx.objects(m[2], c)
    mine = f"{m[1]} counter"
    out = [{"choose": {"what": {"word": [mine, *names]}}},
           {"if": {"is": {"chose": mine}, "then": [{"put_counters": {"on": s, "kind": kind}}]}}]
    return out + [{"if": {"is": {"chose": w}, "then": [{"modify": {"what": s, "gives": [{"add_keyword": words.KEYWORDS[w]}], "until": "forever"}}]}} for w in names]
