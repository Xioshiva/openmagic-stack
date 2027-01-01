"""Sentences that say something about the one before them: "The same is true
for first strike and trample", "Otherwise, it gets -2/-2", "This effect
doesn't remove this Aura". Also abilities that something has because
something else has them."""
import copy
import json
import re

import effects as fx
import keywords
import statics
import words
from conditions import none
from phrases import all_of, count, exact_noun, fail, objects
from words import COLORS, KEYWORDS

FOLLOWS = re.compile(r"(.+?)\. (the same is true for .+|otherwise, .+|this effect doesn't remove .+)", re.I)
SAME = re.compile(r"the same is true for (.+)", re.I)


def line(conv, t):
    """Static abilities from two sentences, or None."""
    m = FOLLOWS.fullmatch(t)
    if not m or '"' in t:
        return None
    first, then = conv.static(m[1]), m[2]
    q = SAME.fullmatch(then)
    if q:
        z = re.fullmatch(r"(.+? spells) you control and (.+? cards) you own that aren't on the battlefield", q[1], re.I)
        return first + (everywhere(first, z, t) if z else repeated(first, q[1], t))
    q = re.fullmatch(r"this effect doesn't remove (.+)", then, re.I)
    if q:
        return staying(first, q[1], t)
    return first + otherwise(conv, first, m[1], then, t)


# ---- "The same is true for ..." ----

def names(t):
    return [x for x in re.split(r",? and |, ", t.lower().strip()) if x]


def replace(x, old, new, asked=None):
    """The same with another keyword wherever this one is given or asked for."""
    if isinstance(x, list):
        return [replace(y, old, new, asked) for y in x]
    if not isinstance(x, dict):
        return x
    if x == {"keyword": old}:
        return asked or {"keyword": new}
    return {k: new if k == "add_keyword" and v == old else replace(v, old, new, asked) for k, v in x.items()}


def repeated(effects, t, whole):
    """What was said about one keyword, for each of these."""
    text = json.dumps(effects)
    given = set(re.findall(r'"add_keyword": "(\w+)"', text))
    if len(given) != 1 or len(re.findall(r'"add_keyword"', text)) != 1 or f'"keyword": "{min(given)}"' not in text:
        fail("the same", whole)
    first, out = given.pop(), []
    for k in names(t):
        if k in KEYWORDS and isinstance(KEYWORDS[k], str):
            out += replace(effects, first, KEYWORDS[k])
            if k == "hexproof" and "draft_removed" not in text:  # And "hexproof from white".
                out += [whatever_they_have(e, first, "hexproof_from", whole) for e in effects]
        elif keywords.named(k) is not None:
            out += replace(effects, first, keywords.named(k), {"has_keyword": words.BY_NAME[k]})
        elif k == "protection from any color":
            for x in COLORS.values():
                out += replace(effects, first, {"protection": {"color": x}})
        elif k in ("protection", "landwalk"):
            out += [whatever_they_have(e, first, k, whole) for e in effects]
        else:
            fail("the same", whole)
    return out


def whatever_they_have(e, first, name, whole):
    """ "Protection" is the protection that they have, whatever it is from. """
    found = []

    def walk(x):
        if isinstance(x, dict):
            c = x.get("at_least")
            if c and c[1] == 1 and f'"keyword": "{first}"' in json.dumps(c[0]):
                v = c[0]
                found.append(v["count_sel"] if "count_sel" in v else {"each": v["count"]})
            for y in x.values():
                walk(y)
        elif isinstance(x, list):
            for y in x:
                walk(y)

    walk(e)
    if len(found) != 1:
        fail("the same", whole)
    of = without(found[0], first)

    def change(x):
        if isinstance(x, list):
            return [change(y) for y in x]
        if not isinstance(x, dict):
            return x
        if x == {"add_keyword": first}:
            return {"add_keywords_of": {"of": of, "named": name}}
        return {k: change(v) for k, v in x.items()}

    name_, body = next(iter(e.items()))
    if name_ == "if" and set(body) == {"is", "then"} and len(body["then"]) == 1:
        return change(body["then"][0])
    if name_ == "static" and "at_least" in body.get("if", {}):
        return change({"static": {k: v for k, v in body.items() if k != "if"}})
    fail("the same", whole)


def without(x, keyword):
    """The group without the keyword that was asked for."""
    if isinstance(x, list):
        return [without(y, keyword) for y in x]
    if not isinstance(x, dict):
        return x
    k = {"keyword": keyword}
    out = {}
    for name, v in x.items():
        if v == k:
            v = "any"
        elif name == "all" and k in v:
            return all_of([y for y in v if y != k])
        out[name] = without(v, keyword)
    return out


def sentence(t, c, p, before):
    m = SAME.fullmatch(t)
    if not m or not before:
        return None
    return repeated(before[-1:], m[1], t)


fx.SENTENCES.append(sentence)


def everywhere(first, z, whole):
    """ "The same is true for creature spells you control and creature cards you own that aren't on the battlefield." """
    out = []
    for a in first:
        s = a.get("static")
        if set(a) != {"static"} or not set(s) <= {"affects", "gives", "if"}:
            fail("the same", whole)
        spells, cards = (exact_noun(re.sub(r" (?:spells|cards)$", " card", x.lower()), "hand") for x in (z[1], z[2]))
        out += [{"static": {"in": ["stack"], **s, "affects": all_of([spells, {"controller": "you"}])}},
                {"static": {"in": ["hand", "library", "graveyard", "exile", "command"], **s, "affects": all_of([cards, {"owner": "you"}])}}]
    return [a for i, a in enumerate(out) if a not in out[:i]]


# ---- "Otherwise, ..." ----

def otherwise(conv, first, text, then, whole):
    """ "Enchanted creature gets +2/+2 as long as it's black. Otherwise, it gets -1/-2." """
    conds = [next(iter(a.values())).get("if") for a in first]
    if not conds or None in conds or any(x != conds[0] for x in conds):
        fail("otherwise", whole)
    who = re.match(r"(?:~|enchanted \w+|equipped \w+)(?= (?:gets?|has|is))", text, re.I)
    if not who:
        fail("otherwise", whole)
    out = conv.static(re.sub(r"^otherwise, it ", lambda m: who[0] + " ", then, flags=re.I))
    for a in out:
        name, e = next(iter(a.items()))
        if name != "static" or "if" in e:
            fail("otherwise", whole)
        e["if"] = none(conds[0])
    return out


# ---- "This effect doesn't remove ..." ----

def staying(first, t, whole):
    t = re.sub(r"(?: that are)? already attached to it$", "", t.lower())
    f = "this" if t in ("~", "this aura") else any_kind(t)
    out = copy.deepcopy(first)
    done = 0
    for a in out:
        for g in a.get("static", {}).get("gives", []):
            if isinstance(g, dict) and isinstance(g.get("add_keyword"), dict) and "protection" in g["add_keyword"]:
                k = g["add_keyword"]
                k["protection"] = {"all": [k["protection"], {"keeps": f}]}
                done += 1
    if not done:
        fail("remove", whole)
    return out


def any_kind(t):
    m = re.fullmatch(r"auras and equipment( you control)?", t)
    if m:
        both = {"any_of": [{"subtype": "Aura"}, {"subtype": "Equipment"}]}
        return all_of([both, {"controller": "you"}]) if m[1] else both
    return exact_noun(t)


# ---- "All activated abilities of ..." ----

KINDS = {"activated": ["activated"], "loyalty": ["loyalty"], "triggered": ["triggered"], "activated and triggered": ["activated", "triggered"]}
ABILITIES = re.compile(r"(?:all|each|the) (activated|loyalty|triggered|activated and triggered) abilit(?:y|ies) of (.+?)( except for loyalty abilities)?"
                       r"(?:\. you may spend mana as though it were mana of any (color|type) to activate those abilities)?", re.I)


def abilities_of(t, c):
    """Modifications for "all activated abilities of all creature cards in all graveyards", or None."""
    m = ABILITIES.fullmatch(t.strip())
    if not m:
        return None
    of = whose(m[2].strip(), c)
    kinds = ["activated_not_loyalty" if m[3] and k == "activated" else k for k in KINDS[m[1].lower()]]
    more = {"any_mana": m[4].lower()} if m[4] else {}
    return [{"add_abilities_of": {"of": of, "only": k, **more}} for k in kinds]


def whose(t, c):
    if t == "~":
        return "this"
    if re.match(r"(?:up to \w+ )?target |that ", t, re.I):
        if c.it is None and not t.lower().startswith("target"):
            fail("unclear", t)
        return objects(t, c)
    low = re.sub(r"^(?:all|each)(?: of)? ", "", t.lower())
    m = re.fullmatch(r"(.*?)cards (?:exiled with (?:~|it)|in exile with (\w+) counters on them)", low)
    if m:
        f = exact_noun(m[1] + "card", "exile")
        more = "exiled_with_this" if m[2] is None else {"has_counter": words.counter_kind(m[2], t)}
        return {"cards_in": {"zone": "exile", "who": "each_player", "filter": all_of([f, more])}}
    v = count(re.sub(r" on the battlefield$", "", low), c)
    if isinstance(v, dict) and set(v) == {"count_sel"}:
        return v["count_sel"]
    if isinstance(v, dict) and set(v) == {"count"}:
        return {"each": v["count"]}
    fail("abilities of", t)


# ---- Hexproof that doesn't help ----

AS_THOUGH = r"can be the targets? of spells and abilities you control as though (?:they|it) didn't have hexproof"


@statics.rule(r"(?:(your opponents) and )?(.+?) with hexproof " + AS_THOUGH)
def s_see_through(m, c, p):
    return [{"rules_for": {"rules": ignoring(m, c)}}]


def ignoring(m, c):
    return ["ignores_hexproof_of_opponents"] * bool(m[1]) + [{"ignores_hexproof": exact_noun(m[2].lower(), c=c)}]


@fx.rule(r"(?:until end of turn, )?(?:(your opponents) and )?(.+?) with hexproof " + AS_THOUGH + r"(?: (?:until end of turn|this turn))?")
def r_see_through(m, c, p):
    if not c.spell and "end of turn" not in m[0].lower() and "this turn" not in m[0].lower():
        fail("how long", m[0])
    return [{"rules_for": {"rules": ignoring(m, c)}}]
