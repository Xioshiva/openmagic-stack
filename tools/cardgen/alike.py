"""Things that have something in common: "that shares a colour with it", "with
the same name as that creature", "two cards that share a creature type"."""
import re

import conditions
import phrases
import words
from conditions import THING, about, at_least, none
from phrases import N, each, fail, known
from words import all_of, exact_noun, number

QUALITY = {"name": "name", "mana value": "mana_value", "power": "power", "toughness": "toughness", "color": "color",
           "creature type": "creature_type", "card type": "card_type", "permanent type": "permanent_type",
           "basic land type": "basic_land_type"}
STAT = r"(name|mana value|power|toughness)"
KIND = r"(color|creature type|card type|permanent type|land type|basic land type)"
CARD = r"(?:card|creature|permanent|land|spell|artifact|enchantment|token)"
REF = (r"((?:it|~|that " + CARD + r"|the (?:exiled|sacrificed|discarded|chosen|revealed) " + CARD + r"|enchanted (?:creature|permanent|land|artifact)|"
       r"equipped creature|your commander)(?=$|[ ,.])|(?:an?|another) (?:(?!,).)+)")


def quality(word, text):
    if word == "land type":
        word = "basic land type" if "basic land" in text else fail("noun", text)
    return QUALITY[word]


def same_as(t, c):
    """What "it" or "another creature you control or a creature card in your
    graveyard" is, and whether it has to be another one than the thing itself."""
    t = t.strip()
    if t == "your commander":
        return "your_commanders", False
    if not re.match(r"an? |another ", t):
        if c is None:
            return {"~": "this"}.get(t) or ("host" if t.split()[0] in ("enchanted", "equipped") else fail("noun", t)), False
        if t == "the exiled card" and c.last != "exiled" and not c.spell:
            return linked("card", c), False
        if t == "it" and c.pool and c.it in ("last", "picked"):
            # Not the cards that were turned over: they are what is compared.
            return "that" if c.event == "that" else "this" if c.event is None and not c.spell else fail("unclear", t), False
        return known(t, c), False
    out = []
    for x in re.split(r" or (?=an? |another )", t):
        x = re.sub(r"^(?:an?|another) ", "", x)
        m = re.fullmatch(r"(.*cards?) in (your|a|that player's|their) graveyard", x)
        kept = re.fullmatch(r"(.*card) exiled with (?:~|it)", x)
        if m:
            who = {"your": "you", "a": "each_player"}.get(m[2]) or c and c.they or fail("noun", t)
            out.append({"cards_in": {"zone": "graveyard", "who": who, "filter": exact_noun(m[1], "graveyard", c=c)}})
        elif kept:
            out.append(linked(kept[1], c))
        else:
            out.append({"each": exact_noun(x, c=c)})
    return out[0] if len(out) == 1 else {"together": out}, "another" in t


def linked(what, c):
    return {"cards_in": {"zone": "exile", "who": "each_player", "filter": all_of(["exiled_with_this", exact_noun(what, "graveyard", c=c)])}}


def shares(what, ref, c, no=False):
    s, another = same_as(ref, c)
    e = {"what": what, "with": s}
    if another:
        e["another"] = True
    f = {"shares": e}
    return {"not": f} if no else f


for pattern, f in [
    (r"with the same " + STAT + " as " + REF, lambda m, c: shares(quality(m[1], m[0]), m[2], c)),
    (r"(?:that|which) (has|have|doesn't have|don't have) the same " + STAT + " as " + REF,
     lambda m, c: shares(quality(m[2], m[0]), m[3], c, "n't" in m[1])),
    (r"that (shares?|doesn't share|don't share) (?:at least one |an? )" + KIND + " with " + REF,
     lambda m, c: shares(quality(m[2], m[0]), m[3], c, "n't" in m[1])),
]:
    words.SUFFIXES.append((re.compile(pattern + r"(?=$|[ ,.])"), f))


@phrases.GROUPS.append
def and_each_other(t, c):
    """ "that creature and each other creature you control that shares a creature type with it" """
    m = re.fullmatch(r"(that creature|it) and each other (.+ with it)", t)
    if not m:
        return None
    s = phrases.known(m[1], c)
    c.it, c.moved = s, None
    others = {"except": [{"each": exact_noun(m[2], c=c)}, s]}
    c.it = None
    return {"together": [s, others]}


@phrases.GROUPS.append
def and_all_others(t, c):
    """ "target creature and all other creatures with the same name as that creature" """
    m = re.fullmatch(r"(target .+?) and (?:(?:all|each) (?:other )?)(.+? (?:with the same|that shares?) .+)", t)
    if not m or " target " in m[1] or " target " in m[2]:
        return None
    s = phrases.target_phrase(m[1], c)
    if not isinstance(s, dict) or "target" not in s or "permanent" not in str(c.targets[s["target"]]["what"]):
        fail("group", t)
    c.it, c.moved = s, None
    keep, c.they = c.they, {"controller_of": s}
    rest = m[2].replace("its controller controls", "that player controls")
    f = exact_noun(rest, c=c)
    if c.they == {"controller_of": s} and "that player" not in rest:
        c.they = keep
    c.it = {"together": [s, {"each": f}]}
    return c.it


# ---- Sets that have something in common ----

LIMITS = [
    (r" (?:with|that(?: each)? have) different (name|mana value|power)s", lambda m: {"different": QUALITY[m[1]]}),
    (r" (?:each )?controlled by (?:different players|a different player)", lambda m: {"different": "controller"}),
    (r" controlled by the same player", lambda m: {"same": "controller"}),
    (r" with the same name(?! as)(?: as one another| as each other)?", lambda m: {"same": "name"}),
    (r" that share an? " + KIND + "(?! with)", lambda m: {"same": quality(m[1], m.string)}),
    (r" with (?:total|combined) (mana value|power|toughness) (" + N + r") or less", lambda m: {"total": {"of": QUALITY[m[1]], "at_most": number(m[2])}}),
]


def limited(t):
    """The words without what a set of them has to be like together, and that."""
    for rx, f in LIMITS:
        m = re.search(rx + r"(?=$|[ ,.])", t)
        if m:
            return t[:m.start()] + t[m.end():], f(m)
    return t, None


@conditions.rule(THING + r" (shares|doesn't share|has|had|doesn't have|didn't have) (?:an? |at least one )?(?:the same )?(?:" + KIND + " with|" + STAT + " as) " + REF)
def c_shares(m, c):
    if ("share" in m[2]) != bool(m[3]):
        fail("condition", m[0])
    s = about(m, c)
    r = {"matches": [s, shares(quality(m[3] or m[4], m[0]), m[5], c)]}
    return none(r) if "n't" in m[2] else r


@conditions.rule(r"you control (" + N + r") or more (.+)")
def c_alike(m, c):
    t, limit = limited(m[2])
    if not limit or "same" not in limit:
        fail("condition", m[0])
    f = all_of([exact_noun(t, c=c), {"controller": "you"}])
    return at_least({"alike": {"of": {"each": f}, "what": limit["same"]}}, number(m[1]))
