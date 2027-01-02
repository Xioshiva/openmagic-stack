"""Costs: "{2}, {T}, Sacrifice another creature" -> the parts of a cost."""
import json
import re

from phrases import KIND, MANA, N, Ctx, check_mana, value
from words import Unsupported, all_of, counter_kind, exact_noun, number

PARTS = []


def part(pattern):
    rx = re.compile(pattern, re.I)

    def deco(f):
        PARTS.append((rx, f))
        return f
    return deco


def counted(e, n):
    if n != 1:
        e["count"] = n
    return e


def how_many(word, c):
    return 1 if word.lower() in ("another", "a", "an") else value(word, c)


def noun(t, word="", zone="battlefield", c=None, extra=()):
    f = exact_noun(("another " if re.search(r"\banother|other\b", word) else "") + t, zone, c=c)
    return all_of([f, *extra])


def yours(t):
    """Costs are always paid with your own things."""
    return re.sub(r" you control\b", "", t)


part(r"\{T\}")(lambda m, c: "tap")
part(r"\{Q\}")(lambda m, c: "untap")
part(r"sacrifice ~")(lambda m, c: "sacrifice_this")
part(r"sacrifice that giver")(lambda m, c: {"sacrifice": {"what": "giver"}})
part(r"exile that giver")(lambda m, c: {"exile": {"what": "giver", "from": "battlefield"}})
part(r"unattach that giver")(lambda m, c: {"unattach": {"what": "giver"}})
part(r"unattach ~")(lambda m, c: {"unattach": {"what": "this"}})
part(r"unattach an equipment from (~|a creature you control)")(lambda m, c: {"unattach": {"what": all_of(
    [{"subtype": "Equipment"}, {"attached_to": "this" if m[1] == "~" else {"each": {"all": [{"type": "creature"}, {"controller": "you"}]}}}])}})
part(r"discard ~")(lambda m, c: "discard_this")
part(r"exile ~(?: from your (?:graveyard|hand))?")(lambda m, c: "exile_this")
part(r"return ~ to its owner's hand")(lambda m, c: "return_this")
part(r"discard your hand")(lambda m, c: "discard_hand")
part(r"-X")(lambda m, c: "loyalty_minus_x")
part(r"[+-]?\d+")(lambda m, c: {"loyalty": int(m[0])})


@part(r"(?:pay )?((?:\{(?!E\})[^{}]+\})+)")
def p_mana(m, c):
    return {"mana": check_mana(m[1].upper())}


@part(r"its mana cost(?: reduced by (\{\d+\}))?")
def p_its_mana(m, c):
    return {"its_mana": {"less": m[1]} if m[1] else {}}


@part(r"generic mana equal to its mana value")
def p_its_value(m, c):
    return {"its_mana": {"as_generic": True}}


@part(r"pay (\d+|X) life")
def p_life(m, c):
    return {"pay_life": value(m[1], c)}


@part(r"pay (?:an amount of )?life equal to (.+)")
def p_life_equal(m, c):
    return {"pay_life": value(m[1], c)}


@part(r"sacrifice (" + N + r"|another|X)( other)? (.+)")
def p_sacrifice(m, c):
    f = noun(yours(m[3]), m[1] + (m[2] or ""), c=c)
    return {"sacrifice": counted({"what": f}, how_many(m[1], c))}


@part(r"discard (" + N + r"|another|X) (.*?cards?)( at random)?")
def p_discard(m, c):
    f = exact_noun(m[2], "hand", c=c)
    e = {} if f == "any" else {"what": f}
    if m[3]:
        if f != "any":
            raise Unsupported("cost: " + m[0])
        e["random"] = True
    return {"discard": counted(e, how_many(m[1], c))}


@part(r"((?:sacrifice|discard) .+?) with different names")
def p_different(m, c):
    return [one(m[1], c), "different_names"]


@part(r"reveal (" + N + r"|X) (.*?cards?) from your hand")
def p_reveal(m, c):
    return {"reveal": counted({"what": exact_noun(m[2], "hand", c=c)}, how_many(m[1], c))}


@part(r"exile (" + N + r"|another|X)( other)? (.*?cards?) from your (graveyard|hand)")
def p_exile(m, c):
    f = exact_noun(m[3], m[4].lower(), c=c)
    e = {} if f == "any" else {"what": f}
    if m[4].lower() == "hand":
        e["from"] = "hand"
    return {"exile": counted(e, how_many(m[1], c))}


@part(r"exile (" + N + r"|another|X) (.+? you control)")
def p_exile_permanent(m, c):
    return {"exile": counted({"what": noun(yours(m[2]), m[1], c=c), "from": "battlefield"}, how_many(m[1], c))}


@part(r"exile the top (?:(" + N + r"|X) )?cards? of your library")
def p_exile_top(m, c):
    return {"exile_top": value(m[1] or "one", c)}


@part(r"(?:mill|put) (?:the top )?(" + N + r"|X)? ?cards?(?: of your library into your graveyard)?")
def p_mill(m, c):
    if m[0].lower().startswith("put") != ("library" in m[0]):
        raise Unsupported("cost: " + m[0])
    return {"mill": value(m[1] or "one", c)}


@part(r"return (" + N + r"|another|X) (.+?) you control to (?:its|their) owners?'?s? hands?")
def p_return(m, c):
    return {"return": counted({"what": noun(m[2], m[1], c=c)}, how_many(m[1], c))}


@part(r"tap (" + N + r"|another|X)( other)? untapped (.+?) you control")
def p_tap(m, c):
    return {"tap_others": counted({"what": noun(m[3], m[1] + (m[2] or ""), c=c)}, how_many(m[1], c))}


@part(r"remove (" + N + r"|X)(?: (?!counter)" + KIND + r")? counters? from (~|(?:among )?(?:an? |another )?(.+? you control))")
def p_counters(m, c):
    e = {"kind": counter_kind(m[2], m[0])} if m[2] else {}
    e["count"] = how_many(m[1], c)
    c.counters = True
    if m[3] != "~":
        if m[1].lower() not in ("a", "an", "one") and "among" not in m[3]:
            # Two counters from one creature, not one from each of two.
            raise Unsupported("cost: " + m[0])
        e["from"] = noun(yours(m[4]), "another" if "another" in m[3] else "", c=c)
    return {"remove_counters": e}


@part(r"put (" + N + r"|X) " + KIND + r" counters? on ~")
def p_add(m, c):
    return {"add_counters": counted({"kind": counter_kind(m[2], m[0])}, how_many(m[1], c))}


def one(t, c):
    for rx, f in PARTS:
        m = rx.fullmatch(t)
        if m:
            return f(m, c)
    raise Unsupported("cost: " + t)


VERB = r"(?=\{|sacrifice|discard|pay|remove|exile|tap|return|put|reveal|mill|blight|exert|collect|forage|waterbend|unattach|untap|behold)"


def parse(t, c=None):
    """The parts of a cost."""
    c = c or Ctx(None)
    t = t.strip().rstrip(".")
    out = []
    t = re.sub(r"\b(sacrifice|exile) ~ and (?=(?:" + N + r"|another|any number of) )", r"\1 ~, \1 ", t, flags=re.I)
    t = re.sub(r"\b(exile .+? cards? from your graveyard) and ~", r"\1, exile ~", t, flags=re.I)
    # "Remove three quest counters from ~ and sacrifice it"
    t = re.sub(r"(?<=from ~ and )(sacrifice|exile) it\b", r"\1 ~", t, flags=re.I)
    t = re.sub(r"^(.*\bbehold an? \w+) and exile it$", r"\1 exiling it", t, flags=re.I)
    t, nonzero = re.subn(r"\. x can't be 0$", "", t, flags=re.I)
    m = re.fullmatch(r"(?:pay )?(\{[^ ,]+\}), (\{[^ ,]+\}), or (\{[^ ,]+\})", t, re.I)
    if m:
        return [{"one_of": [x.upper() for x in m.groups()]}]
    # "{3}, {T} or {U}, {T}" is two whole costs.
    m = re.fullmatch(r"(\{[^ ,]+\}), \{T\} or (\{[^ ,]+\}), \{T\}", t, re.I)
    if m:
        return [{"one_of": [x.upper() for x in m.groups()]}, "tap"]
    # A comma or "and" between two verbs separates parts.
    for p in re.split(r"(?:, and |, | and )" + VERB, t, flags=re.I):
        m = re.fullmatch(r"(?:pay )?((?:\{(?!E\})[^{}]+\})+) and (" + N + r" life)", p, re.I)
        if m:
            out += [one(m[1], c), one("pay " + m[2], c)]
            continue
        either = re.split(r"(?:, or | or )" + VERB, p, flags=re.I)
        if len(either) > 1:
            out.append({"one_of": [short(parse(x, c)) for x in either]})
        else:
            e = one(p.strip(), c)
            out += e if isinstance(e, list) else [e]
    return out + ["nonzero_x"] * nonzero


def short(parts):
    """A cost as briefly as the format allows."""
    if len(parts) == 1:
        p = parts[0]
        return p["mana"] if isinstance(p, dict) and "mana" in p else [p]
    return parts


def cost(t, c=None):
    return short(parse(t, c))


def has_x(parts):
    """Whether paying this chooses X."""
    s = json.dumps(parts)
    return '"x"' in s or "{X}" in s or "loyalty_minus_x" in s


# What a cost gives up, for "the sacrificed creature" in the effect.
GIVEN = {"sacrifice": "sacrificed", "discard": "discarded", "exile": "exiled", "reveal": "revealed"}


def given(parts, c):
    """Tells the context what `paid` holds."""
    names = [GIVEN[k] for p in parts if isinstance(p, dict) for k in p if k in GIVEN]
    if len(names) == 1:
        c.last, c.paid, c.gone, c.cost = names[0], True, "paid", names[0]
    if "tap_others" in json.dumps(parts):
        c.tapped = True


def add(base, more):
    """The mana cost of a card and something on top."""
    return ([{"mana": base}] if base else []) + (more if isinstance(more, list) else [{"mana": more}])


def int_or_none(w):
    return number(w)
