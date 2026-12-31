"""Counters: on players, moved, doubled, divided and taken away; proliferate."""
import re

import costs
import phrases
import words
from conditions import PLAYER, QUANTITY, compare, players, quantity
from conditions import rule as when
from effects import PL, rule
from phrases import N, count, fail, objects, player, times, value
from theirs import own
from triggers import P, WHO, about, event, subject
from triggers import rule as trigger
from words import KIND, counter_kind, exact_noun, number

# ---- Players ----

OF_PLAYERS = r"(energy|experience|poison|rad|ticket)"
ENERGY = r"(?P<sym>(?:\{E\})+)|(?P<n>" + N + r"|x|that many|twice that many) \{E\}|an amount of \{E\} equal to (?P<eq>.+?)"


def energy(m, c):
    """How much {E} the words mean."""
    if m["sym"]:
        return len(m["sym"]) // 3
    return value(m["eq"] or m["n"], c)


def gets(who, kind, n):
    if kind == "poison":
        return [{"poison": {"who": who, "count": n}}]
    e = {"kind": kind}
    if who != "you":
        e["who"] = who
    if n != 1:
        e["count"] = n
    return [{"get_counters": e}]


@rule(r"(?:" + PL + r" )?gets? (?:" + ENERGY + r")(?: for each (?P<each>.+))?")
def a_energy(m, c, p):
    who = player(m[1] or "you", c)
    n = energy(m, c)
    if m["each"]:
        n = times(count(m["each"], c), n)
    return gets(who, "energy", n)


@rule(r"(?:" + PL + r" )?gets? (?:(?P<n>" + N + r"|x|another|that many|twice that many) " + OF_PLAYERS + r" counters?(?: for each (?P<each>.+))?"
      r"|a number of " + OF_PLAYERS + r" counters equal to (?P<eq>.+))")
def a_player_counters(m, c, p):
    who = player(m[1] or "you", c)
    kind = (m[3] or m[5]).lower()
    with own(c, who):
        n = value(m["eq"], c) if m["eq"] else 1 if m["n"].lower() == "another" else value(m["n"], c)
        if m["each"]:
            n = times(count(m["each"], c), n)
    return gets(who, kind, n)


@rule(r"give (each player|each opponent|target player|target opponent|that player) (" + N + r"|x) " + OF_PLAYERS + r" counters?")
def a_give(m, c, p):
    return gets(player(m[1], c), m[3].lower(), value(m[2], c))


@rule(PL + r" loses? (?:all|(" + N + r")) " + OF_PLAYERS + r" counters?")
def a_lose(m, c, p):
    e = {"who": player(m[1], c), "kind": m[3].lower()}
    if m[2]:
        e["count"] = number(m[2])
    return [{"lose_counters": e}]


@rule(PL + r" loses? all counters")
def a_lose_all(m, c, p):
    return [{"lose_counters": {"who": player(m[1], c)}}]


def owned(t, c):
    """ "experience counters you have", "{E} you have", "{E} paid this way" """
    t = re.sub(r"^the (?:amount|number) of ", "", t)
    if t in ("{e} paid this way", "energy paid this way"):
        if c.x is None or not c.energy:
            fail("value", t)
        return c.x
    m = re.fullmatch(r"(?:" + OF_PLAYERS + r" counters?|(\{e\})) (you have|that player has|they have|your opponents have|its controller has|that opponent has)", t)
    if not m:
        return None
    if m[3] == "you have":
        who = "you"
    elif m[3] == "your opponents have":
        who = "each_opponent"
    elif m[3] == "its controller has":
        who = {"controller_of": phrases.known("it", c)}
    else:
        who = c.they or fail("count", t)
    kind = m[1] or "energy"
    return {"poison_of": who} if kind == "poison" else {"player_counters": {**({} if who == "you" else {"of": who}), "kind": kind}}


phrases.NUMBERS.append(owned)


@when(PLAYER + r" (?:has|have|had) " + QUANTITY + r"(?:" + OF_PLAYERS.replace("(", "(?P<kind>") + r" counters?|(?P<e>\{e\}))")
def c_player_counters(m, c):
    kind = m["kind"] or "energy"

    def test(s):
        have = {"poison_of": s} if kind == "poison" else {"player_counters": {"of": s, "kind": kind}}
        return compare(have, *quantity(m["q"]))
    return players(m["who"], c, test)


@when(r"(?:its|that \w+'s|the creature's) controller has " + QUANTITY + r"poison counters")
def c_controller_poison(m, c):
    s = {"controller_of": phrases.known("it" if m[0].startswith("its") else m[0].split("'")[0], c)}
    return compare({"poison_of": s}, *quantity(m["q"]))


@when(r"(" + N + r") or more \{e\} (?:was|were) paid this way")
def c_energy_paid(m, c):
    return compare(owned("{e} paid this way", c), ">=", number(m[1]))


@trigger(P + r" gets? one or more (?:\{e\}|" + OF_PLAYERS + r" counters)")
def t_gets(m):
    e = {"kind": m[2] or "energy"}
    if m[1] != "you":
        e["who"] = WHO[m[1]]
    return event({"player_gets_counters": e}, dict(it="this", they=None if m[1] == "you" else "that_player", amount=True), one_or_more=True)


# ---- Proliferate ----

@rule(r"proliferate(?: (twice|three times|again)| (x) times)?")
def a_proliferate(m, c, p):
    if m[2]:
        fail("proliferate", m[0])
    return ["proliferate"] * {"twice": 2, "three times": 3}.get((m[1] or "").lower(), 1)


@trigger(P + r" proliferates?")
def t_proliferate(m):
    return event({"proliferates": WHO[m[1]]}, dict(it="this", they=None if m[1] == "you" else "that_player"))


# ---- Moving, doubling, taking away ----

HOW_MANY = r"(?P<n>an?|all|any number of|up to (?:" + N + r"|x)|x|that many|" + N + r")(?: (?P<kind>(?!counter)" + KIND[1:] + r")? counters?"


def amount(m, c, whole):
    """The fields for "a", "all", "up to two" and the kind of counters."""
    e, n = {}, m["n"].lower()
    if m["kind"]:
        e["kind"] = counter_kind(m["kind"], whole)
    if n.startswith("up to "):
        e["count"], e["up_to"] = value(n[6:], c), True
    elif n == "any number of":
        e["up_to"] = True
    elif n != "all":
        e["count"] = value(n, c)
    return e


def second(t):
    return re.sub(r"^a second target ", "another target ", t, flags=re.I)


@rule(r"move " + HOW_MANY + r" from (?P<a>~|it|that \w+|target .+?|another target .+?|enchanted creature) (?:on)?to (?P<b>.+)")
def a_move(m, c, p):
    e = amount(m, c, m[0])
    a = objects(m["a"], c)
    b = objects(second(m["b"]), c)
    if a == b or isinstance(b, dict) and "each" in b:
        fail("counters", m[0])
    c.last = "counters"
    return [{"move_counters": {"from": a, "to": b, **e}}]


@rule(r"double the number of (?:each kind of|" + KIND + r") counters? on (.+)")
def a_double(m, c, p):
    e = {} if m[1] is None else {"kind": counter_kind(m[1], m[0])}
    s = objects(re.sub(r"^any number of other target ", "any number of target ", m[2]) if c.targets == [] and not c.spell else m[2], c)
    if "any number of other" in m[2]:
        fail("target", m[0])
    return [{"double_counters": {"on": s, **e}}]


@rule(r"remove " + HOW_MANY + r" from (?P<a>~|it|them|that \w+|target .+|up to one (?:other )?target .+|another target .+|enchanted \w+|equipped creature|each .+|all .+)")
def a_remove(m, c, p):
    t = m["a"]
    if re.search(r"\bplayer\b(?!s? controls?)|\bopponent\b(?! controls)|among", t):
        fail("counters", m[0])
    e = amount(m, c, m[0])
    s = objects(t, c)
    if isinstance(s, dict) and "each" in s and "kind" not in e and "count" in e:
        fail("counters", m[0])
    c.last = "counters"
    if set(e) <= {"kind"}:
        return [{"remove_all_counters": {"from": s, **e}}]
    if e.get("count") == 1:
        del e["count"]
    return [{"remove_counters": {"from": s, **e}}]


def removed(t, c):
    """ "counter removed this way" """
    if re.fullmatch(r"(?:the number of )?(?:" + KIND + r" )?counters? (?:re)?moved this way", t):
        if c.last != "counters" and not c.counters:
            fail("value", t)
        return "counters_removed"
    return None


phrases.NUMBERS.append(removed)


@when(r"(" + N + r" or more|an?|no) (?:" + KIND + r" )?counters? (?:was|were|are|is) (?:re)?moved this way")
def c_removed(m, c):
    return compare(removed("counters removed this way", c), *quantity(m[1]))


@rule(r"put (?:its|~'s|that \w+'s|those) counters on (target .+|up to one (?:other )?target .+|~)")
def a_its_counters(m, c, p):
    of = c.it
    if of not in ("this", "that") or c.targets:
        fail("unclear", m[0])
    return [{"put_counters_of": {"of": of, "on": objects(m[1], c)}}]


@rule(r"distribute (" + N + r"|x) " + KIND + r" counters among (?:(one or two|one, two, or three|any number of|up to (?:two|three|four|five))(?: (other))? target (.+))")
def a_distribute(m, c, p):
    v = value(m[1], c)
    low = m[3].lower()
    most = number(low[6:]) if low.startswith("up to") else None
    hi = most or {"one or two": 2, "one, two, or three": 3, "any number of": 99}[low]
    f = {"all": [exact_noun(m[5], c=c), "other"]} if m[4] else exact_noun(m[5], c=c)
    if m[4] and c.spell:
        fail("target", m[0])
    s = c.target({"permanent": words.all_of([f])}, 0 if hi == 99 or most else 1, v if hi == 99 and isinstance(v, int) else hi, divide=v)
    c.it, c.moved = s, None
    return [{"counters_divided": {"targets": s["target"], "kind": counter_kind(m[2], m[0])}}]


# ---- Costs ----

@costs.part(r"pay (?:" + ENERGY + r"|(?P<any>any amount of \{E\}))")
def p_energy(m, c):
    c.energy = True
    return {"pay_counters": costs.counted({"kind": "energy"}, "x" if m["any"] else energy(m, c))}


@costs.part(r"remove (?P<n>any number of|all)(?: (?P<kind>(?!counter)" + KIND[1:] + r")? counters from (?P<on>~|that giver)")
def p_remove(m, c):
    e, n = {}, m["n"].lower()
    if m["kind"]:
        e["kind"] = counter_kind(m["kind"], m[0])
    elif n == "all":
        fail("cost", m[0])
    c.counters = True
    on = "this" if m["on"] == "~" else "giver"
    if on == "giver":
        if n != "all":
            fail("cost", m[0])
        return {"remove_counters": {**e, "count": {"counters_on": {"on": on, **e}}, "from": on}}
    if n == "all":
        return {"remove_counters": {**e, "count": {"counters_on": {"on": on, **e}}}}
    return {"remove_counters": {**e, "count": "x"}}


# ---- Triggers ----

@trigger(r"you put (one or more|an?) (?:" + KIND + r" )?counters? on (.+)")
def t_you_put(m):
    if m[3] == "a permanent or player" and not m[2]:
        return [event({"gets_counters": {"what": "any", "by": "you"}}, {"it": None, "amount": True}, one_or_more=True),
                event({"player_gets_counters": {"who": "any", "by": "you"}}, {"it": None, "amount": True}, one_or_more=True)]
    f = subject(m[3])
    e = {"what": f, "by": "you"}
    if m[2]:
        e["kind"] = counter_kind(m[2], m[0])
    if m[1] != "one or more":
        fail("trigger", m[0])
    return event({"gets_counters": e}, about(f, amount=True), one_or_more=True)


ORDINAL = {w: i + 1 for i, w in enumerate("first second third fourth fifth sixth seventh eighth ninth tenth".split())}
ORDINAL["twelfth"] = 12


@trigger(r"the (\w+) " + KIND + r" counter is put on ~")
def t_nth(m):
    n = ORDINAL.get(m[1]) or fail("trigger", m[0])
    return event({"gets_counters": {"what": "this", "kind": counter_kind(m[2], m[0]), "reaches": n}}, about("this"))

