"""Lines about the card itself: how it enters, and how it can be cast.

A rule gets the converter, the match, the definition `d` and a context, and
adds to the definition."""
import re

import costs
import keywords
import words
from becomes import described
from conditions import condition
from phrases import N, RULE_COUNTERS, count, fail, times, value
from words import Unsupported, all_of, exact_noun, number

RULES = []


def rule(pattern):
    rx = re.compile(pattern, re.I)

    def deco(f):
        RULES.append((rx, f))
        return f
    return deco


def read(conv, t, d):
    """Whether a rule understood the line."""
    why = None
    for rx, f in RULES:
        m = rx.fullmatch(t.strip().rstrip("."))
        if not m:
            continue
        saved = {k: (list(v) if isinstance(v, list) else v) for k, v in d.items()}
        try:
            f(conv, m, d, conv.ctx())
            return True
        except Unsupported as e:
            why = why or e
            d.clear()
            d.update(saved)
    if why:
        raise why
    return False


def add(d, *abilities):
    d["abilities"] += abilities


def enters(d, cond=None, **fields):
    if cond is not None:
        fields["if"] = cond
    add(d, {"enters_with": fields})


# ---- Entering ----

@rule(r"~ enters(?: the battlefield)? tapped")
def i_tapped(conv, m, d, c):
    enters(d, tapped=True)


@rule(r"(?:~ enters(?: the battlefield)? tapped (unless|if) (?P<a>.+)|if (?P<b>[^,]+), (?:~|it) enters(?: the battlefield)? tapped)")
def i_tapped_if(conv, m, d, c):
    cond = condition(m["a"] or m["b"], c)
    enters(d, {"not": cond} if m[1] and m[1].lower() == "unless" else cond, tapped=True)


KIND = r"([+-]\d/[+-]\d|[a-z]+)"


@rule(r"(?:if (?P<if1>[^,]+), )?(?:~|it) enters(?: the battlefield)? (?P<tap>tapped )?(?:and )?with (?P<n>an? additional|" + N + r"|x|twice x|a number of|an additional|" + N +
      r" additional) " + KIND + r" counters? on it(?: (?P<how>for each|equal to) (?P<v>.+?))?(?: (?P<w>if|unless) (?P<if2>.+?))?(?:, where X is (?P<x>.+?))?"
      r"(?: and with (?P<kw>[a-z, ]+))?")
def i_counters(conv, m, d, c):
    kind = m[4].lower()
    if kind in RULE_COUNTERS or kind in ("additional",):
        fail(kind + " counter", m[0])
    if m["x"]:
        c.x = value(m["x"], c)
    if m["how"] and m["how"].lower() == "equal to":
        if m["n"].lower() != "a number of":
            fail("counters", m[0])
        v = value(m["v"], c)
    else:
        v = value(re.sub(r" additional$", "", m["n"].lower()), c)
        if m["how"]:
            v = times(count(m["v"], c), v)
    if c.has_x and not conv.x_cost and not m["x"]:
        fail("X without a cost", m[0])
    cond = condition(m["if1"] or m["if2"], c) if m["if1"] or m["if2"] else None
    fields = {"counters": [[kind, v]]}
    if m["tap"]:
        fields["tapped"] = True
    enters(d, {"not": cond} if m["w"] and m["w"].lower() == "unless" else cond, **fields)
    if m["kw"]:
        if cond != "kicked" and "paid" not in str(cond):
            fail("enters with", m[0])
        gives = [{"add_keyword": keywords.plain_keyword(k)} for k in re.split(r", and |, | and ", m["kw"].lower())]
        add(d, {"static": {"affects": "this", "gives": gives, "if": cond}})


@rule(r"you may have ~ enter( tapped)? as a copy of (?:any|an?) (.+?)(?: on the battlefield| (?:in|from) (a|any|your) graveyard)?(?:, except (.+))?")
def i_copy(conv, m, d, c):
    where = m[3].lower() if m[3] else None
    f = exact_noun(m[2], "graveyard" if where else "battlefield", c=c)
    if m[1]:
        fail("copy", m[0])
    e = {"of": f}
    if where:
        e["from"] = "graveyard"
        if where == "your":
            e["of"] = all_of([f, {"owner": "you"}])
    if m[4]:
        e["except"] = except_(m[4], c, conv)
    add(d, {"enters_as_copy": f if set(e) == {"of"} else e})


def except_(t, c, conv):
    """ "it's a Zombie in addition to its other types and it has haste" """
    import effects as fx
    out = []
    for part in re.split(r",? and (?=its? |it's|they're|they have|the token)|, (?=it|the)", t):
        part = part.strip()
        if re.fullmatch(r"(?:it has|they have) this ability", part, re.I):
            out.append("this_ability")
            continue
        m = re.fullmatch(r"(?:it isn't|the token isn't|they aren't|the tokens aren't|it's not) legendary", part, re.I)
        if m:
            out.append({"remove_supertype": "legendary"})
            continue
        m = re.fullmatch(r"(?:it's|they're|it is|the token is|the token's) (?:also )?((?:an? )?\S+/\S+)", part, re.I)
        if m:
            pt = re.sub(r"^an? ", "", m[1]).split("/")
            if not all(x.isdigit() for x in pt):
                fail("copy", t)
            out.append({"set_pt": [int(x) for x in pt]})
            continue
        m = re.fullmatch(r"(?:it's|they're|it is|the token is|the token's) (.+)", part, re.I)
        if m:
            out += described(m[1], c, conv.quoted)
            continue
        m = re.fullmatch(r"(?:it|they|the token|the tokens) ((?:has|have|gains?|gets?) .+)", part, re.I)
        if m:
            c.it = None
            out += fx.gives(m[1], c, conv.quoted)
            continue
        m = re.fullmatch(r"its name is (.+)", part, re.I)
        if m:
            out.append({"set_name": words.SELF if m[1] == "~" else m[1]})
            continue
        fail("copy", t)
    return out


# ---- Costs of casting it ----

@rule(r"as an additional cost to cast ~, (you may )?(.+)")
def i_additional(conv, m, d, c):
    if m[1]:
        # What later words call it: "if this spell's additional cost was paid", "if you sacrificed a creature this way".
        keywords.option(d, "additional", costs.cost(m[2], c))
    else:
        d.setdefault("additional_costs", []).extend(costs.parse(m[2], c))


def way(d, name, cost, cond=None, **more):
    if cond is not None:
        more["if"] = cond
    keywords.way(d, name, cost, **more)


@rule(r"(?:if (.+?), )?you may (.+?) rather than pay ~'s mana cost")
def i_instead(conv, m, d, c):
    cond = condition(m[1], c) if m[1] else None
    way(d, "other cost", costs.cost(m[2], c), cond)


@rule(r"if (.+?), you may cast ~ without paying its mana cost")
def i_free(conv, m, d, c):
    way(d, "free", "{0}", condition(m[1], c))


@rule(r"(?:~ has flash (?:as long as|if) (.+)|you may cast ~ as though it had flash (?:if|as long as) (.+)|as long as (.+), ~ has flash)")
def i_flash(conv, m, d, c):
    t = m[1] or m[2] or m[3]
    q = re.fullmatch(r"you pay (\{\d+\}) more to cast it", t, re.I)
    if q:
        way(d, "flash", costs.add(d["cost"], q[1]), flash=True)
    elif re.search(r"\btargets?\b|\bpay\b", t):
        fail("flash", m[0])
    else:
        cond = condition(t, c)
        if c.has_x:
            fail("flash", m[0])  # X is not chosen yet.
        way(d, "flash", None, cond, flash=True)


@rule(r"you may cast ~ from (your graveyard|exile)(?: (?:as long as|if) (.+?)| by (.+?) in addition to paying its other costs)?")
def i_from(conv, m, d, c):
    where = {"your graveyard": "graveyard", "exile": "exile"}[m[1].lower()]
    cost = None
    if m[3]:
        words = re.sub(r"^(\w+)ing\b", lambda x: {"pay": "pay", "exil": "exile", "sacrific": "sacrifice", "discard": "discard", "remov": "remove",
                                                "return": "return", "tapp": "tap"}.get(x[1].lower(), "?"), m[3])
        cost = costs.add(d["cost"], costs.parse(words, c))
    way(d, "from " + where, cost, condition(m[2], c) if m[2] else None, **{"from": where})


@rule(r"if (?:~ was cast from (?:a graveyard|your graveyard)|you cast ~ from your graveyard), exile it(?: as it resolves)?")
def i_exile(conv, m, d, c):
    fail("effect", m[0])
