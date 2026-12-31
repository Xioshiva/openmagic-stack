"""Cards that wait in exile: suspend and time counters, foretell and plot."""
import re

import conditions
import effects as fx
import given
import itself
import phrases
from doing import act
from phrases import N, fail, objects, value
from triggers import event
from triggers import rule as trigger
from words import KIND, all_of, counter_kind, exact_noun, number

SUSPENDED = {"all": [{"has_counter": "time"}, {"has_keyword": "suspend"}]}
FORETOLD = {"may_be_cast": "foretell"}


def suspended(cond):
    """Whether something works only while the card is suspended, so in exile."""
    here = {"matches": ["this", SUSPENDED]}
    return cond == here or isinstance(cond, dict) and here in cond.get("all", [])


@conditions.rule(r"(?:~|it) is suspended")
def c_suspended(m, c):
    if c.it != "this" and m[0] != "~ is suspended":
        fail("condition", m[0])
    return {"matches": ["this", SUSPENDED]}


# ---- Time counters ----

THAT = r"(?P<what>~|it|them|that (?:card|spell|creature|permanent)|those cards|the (?:exiled|chosen) card)"


@fx.rule(r"exile (?:" + THAT + r"|(?P<some>(?:up to one )?(?:target|an?) .+?))(?: with (?P<n>" + N + r") (?P<k>" + KIND[1:-1] + r") counters? on (?:it|them)"
         r"| with a number of (?P<k2>" + KIND[1:-1] + r") counters on it equal to (?P<eq>its mana value)"
         r"| and put (?P<n3>" + N + r") (?P<k3>" + KIND[1:-1] + r") counters? on (?:it|them))(?P<gains> and it gains suspend)?")
def e_exile_with(m, c, p):
    kind = counter_kind(m["k"] or m["k2"] or m["k3"], m[0])
    if m["some"] and not m["n3"] and kind != "time":
        fail("object", m[0])
    out = fx.one("exile " + (m["what"] or m["some"]), c, p)
    last = fx.objects("it", c)
    n = value(m["eq"], c) if m["eq"] else number(m["n"] or m["n3"])
    e = {"on": last, "kind": kind}
    if n != 1:
        e["count"] = n
    out.append({"put_counters": e})
    if m["gains"]:
        out.append(act("suspend", last))
    return out


GAINS = re.compile(r"(?:(?:then )?if (?:it|that card|the exiled card) doesn't have suspend, )?(?:it|that card) gains suspend", re.I)


def inside(e):
    """What a spell does as it resolves, if the last effect gave it that."""
    try:
        return e["modify"]["gives"][0]["add_ability"]["as_resolves"]
    except (KeyError, TypeError):
        return None


@fx.rule(r"exile (?P<what>it|that (?:card|spell))(?: with (?P<n>" + N + r") (?P<k>" + KIND[1:-1] + r") counters? on it)?"
         r" instead of putting it into (?:your|its owner's|a) graveyard as it resolves")
def e_as_resolves(m, c, p):
    if c.it != "that" or not c.about_spell:
        fail("as it resolves", m[0])
    do = [{"exile": "this"}]
    if m["n"]:
        n = number(m["n"])
        do.append({"put_counters": {"on": "last", "kind": counter_kind(m["k"], m[0]), **({"count": n} if n != 1 else {})}})
    return [{"modify": {"what": "that", "gives": [{"add_ability": {"as_resolves": do}}], "until": "forever"}}]


@fx.SENTENCES.append
def e_gains(t, c, p, before):
    """The action looks for itself whether the card has suspend."""
    if not GAINS.fullmatch(t):
        return None
    if before and inside(before[-1]) is not None:
        inside(before[-1]).append(act("suspend", "last"))
        return []
    s = "last" if c.last == "moved" else c.moved or c.it
    if c.last == "exiled" and c.gone == "paid":
        s = "paid"
    elif s is None or s == "this" or c.last not in ("moved", "found", "chosen"):
        fail("suspend", t)
    return [act("suspend", s)]


@fx.rule(r"(?:each card|cards) exiled this way that (?:doesn't|don't) have suspend gains? suspend")
def e_all_gain(m, c, p):
    if c.last != "moved":
        fail("suspend", m[0])
    return [act("suspend", "last")]


@fx.rule(r"time travel(?:, then time travel|(?P<n> (?:twice|three times)))?")
def e_time_travel(m, c, p):
    c.it = c.moved = c.last = None
    one = act("time_travel")
    n = {" twice": 2, " three times": 3}.get(m["n"], 2 if "then" in m[0] else 1)
    return [one] * n


def cards(who="you", *more):
    return {"cards_in": {"zone": "exile", "who": who, "filter": all_of([SUSPENDED, *more])}}


@phrases.NUMBERS.append
def n_waiting(t, c):
    m = re.fullmatch(r"(?:the number of )?(suspended|foretold) cards? you own(?: in exile)?", t)
    if m:
        return {"count_sel": cards() if m[1] == "suspended" else {"cards_in": {"zone": "exile", "who": "you", "filter": FORETOLD}}}


@phrases.GROUPS.append
def g_waiting(t, c):
    """ "each permanent with a time counter on it and each suspended card" """
    m = re.fullmatch(r"each (permanent[a-z ]*) and each suspended card", t)
    if m:
        c.it, c.moved = "last", None
        return {"together": [{"each": exact_noun(m[1], c=c)}, cards("each_player")]}


@phrases.KINDS.append
def k_waiting(what, c):
    m = re.fullmatch(r"(permanent.*?) or suspended card(?P<own> you own)?", what)
    if m:
        f = all_of([SUSPENDED, {"owner": "you"}]) if m["own"] else SUSPENDED
        return [{"permanent": exact_noun(m[1], c=c)}, {"card_in": {"zone": "exile", "filter": f}}]


@trigger(r"(an?|the last|one or more) " + KIND + r" counters? (?:is|are) removed from ~(?P<away> while it's exiled)?")
def t_removed(m):
    w = {"what": "this", "kind": counter_kind(m[2], m[0])}
    more = {"from": "exile"} if m["away"] else {}
    if m[1] == "the last":
        w["last"] = True
    elif m[1] == "one or more":
        more["one_or_more"] = True
    else:
        more["each_counter"] = True
    return event({"loses_counters": w}, {"it": "this", "amount": m[1] == "one or more"}, **more)


# ---- Foretell and plot ----

@fx.rule(r"(?:it|that card|they|those cards) becomes? plotted")
def e_plotted(m, c, p):
    s = objects("them" if m[0].lower().startswith("th") and "those" not in m[0] else "it", c)
    return [act("plot", s)]


@itself.rule(r"if (?:~|this spell) was kicked, it has (.+)")
def i_kicked(conv, m, d, c):
    has = given.lord(["stack"], {"all": ["this", {"paid": "kicker"}]}, given.gives(m[1], c, conv.quoted))
    itself.add(d, *({"in": {"zone": "stack", "ability": a}} for a in has))


@trigger(r"you foretell a card")
def t_foretell(m):
    return event({"does": {"who": "you", "word": "foretells"}}, {"it": None})


@trigger(r"~ becomes plotted")
def t_plotted(m):
    return event({"does": {"what": "this", "word": "becomes plotted"}}, {"it": "this"}, **{"from": "exile"})
