"""Longer descriptions of what permanents are and have: "is a colorless Forest
land", "loses all abilities, has base power and toughness 1/1 and gains all
creature types", "becomes a legendary 0/0 Elemental creature with haste named
Vitu-Ghazi". Used where the shorter rules in effects.py, actions.py and
statics.py give up."""
import re

import effects as fx
import words
from becomes import BASIC
from losing import lost
from phrases import all_of, any_of, fail, objects, value
from tokens import granted, split_list
from words import COLORS, SUBTYPES, SUPER, TYPES, Unsupported, exact_noun, kind_of

VERBS = r"(?:gets?|has|have|gains?|is|are|isn't|aren't|becomes?|loses?|can't|doesn't|don't|attacks?|blocks?|must|assigns?|can attack as though)"
SPLIT = re.compile(r"(?:,? and |, )(?:it |they )?(?=" + VERBS + r" )", re.I)
NEXT = r"(?=$|,? and |, )"
BASE = [
    (re.compile(r"(?:base )?power and (?:base )?toughness (\d+|X)/(\d+|X)" + NEXT, re.I), lambda m, c: [value(m[1], c), value(m[2], c)]),
    (re.compile(r"(?:base )?power and (?:base )?toughness each equal to (.+)", re.I), lambda m, c: [value(m[1], c)] * 2),
    (re.compile(r"base power (\d+|X) and base toughness (\d+|X)" + NEXT, re.I), lambda m, c: [value(m[1], c), value(m[2], c)]),
    (re.compile(r"base power (\d+|X)" + NEXT, re.I), lambda m, c: [value(m[1], c), None]),
    (re.compile(r"base toughness (\d+|X)" + NEXT, re.I), lambda m, c: [None, value(m[1], c)]),
]


class Quotes:
    """Takes quoted abilities out of a text and puts them back."""

    def __init__(self, t):
        self.all = []
        self.text = re.sub(r'"[^"]*"', self.out, t)

    def out(self, m):
        self.all.append(m[0])
        return f"\u00a7{len(self.all) - 1}\u00a7"

    def back(self, t):
        return re.sub("\u00a7(\\d+)\u00a7", lambda m: self.all[int(m[1])], t)


def read(t, c, p, keeps=False):
    """Modifications for a chain such as "loses all abilities and is a 1/1 Frog"."""
    q = Quotes(t.strip().rstrip("."))
    out, parts = [], SPLIT.split(q.text)
    others = [x.lower() for x in parts if re.match(r"loses? all (?:of its )?other ", x, re.I)]
    replaces = any("card types" in x for x in others)
    for x in parts:
        verb, _, rest = x.partition(" ")
        verb = verb.lower()
        if verb in ("has", "have", "gain", "gains"):
            out += having(rest, c, p, q)
        elif verb in ("isn't", "aren't"):
            kind = re.fullmatch(r"(?:an? )?(\w+?)s?", rest.lower())
            if not kind or kind[1] not in TYPES:
                fail("modification", x)
            out.append({"remove_type": kind[1]})
        elif verb in ("is", "are", "become", "becomes"):
            out += being(rest, c, p, q, keeps and not replaces, replaces)
        elif verb in ("lose", "loses"):
            for y in lost(re.sub(r"^all of its ", "all ", rest.lower())) if x.lower() not in others else lost_others(rest.lower(), out):
                # What it gains stays.
                out.insert(0, y) if y == "lose_all_abilities" else out.append(y)
        elif verb in ("get", "gets"):
            out += fx.gives(q.back(x), c, p)
        else:
            out += fx.restrictions(q.back(x), c)
    return out


def lost_others(t, before):
    """ "Loses all other abilities, card types, and creature types": what it is now replaces them."""
    out = []
    for x in re.split(r",? and (?:all other )?|, (?:all other )?", re.sub(r"^all (?:of its )?other ", "", t)):
        if x == "abilities":
            out.append("lose_all_abilities")
        elif x == "creature types":
            if "set_creature_types" not in str(before):
                out.append({"set_creature_types": []})
        elif x not in ("card types", "types"):
            fail("loses", t)
    return out


def having(t, c, p, q):
    """ "Base power and toughness 5/3, trample and all creature types" """
    out, pt = [], None
    m = re.fullmatch(r"(.*?)(?:,? and |, )((?:base )?(?:power|toughness) .+)", t, re.I)
    if m and not re.match(r"(?:base )?power", t, re.I):
        t, more = m[2], m[1]
    else:
        more = ""
    for rx, f in BASE:
        m = rx.match(t)
        if m:
            pt, t = f(m, c), re.sub(r"^(?:,? and |, )", "", t[m.end():])
            break
    if more:
        if t:
            fail("modification", t)
        t = more
    words_ = []
    if t.lower() == "no abilities":
        return ["lose_all_abilities"]
    for x in split_list(t):
        low = x.lower()
        if low in ("all creature types", "every creature type"):
            out.append("every_creature_type")
        elif low in ("all basic land types", "every basic land type"):
            out += [{"add_subtype": y} for y in BASIC.values()]
        else:
            words_.append(x)
    if words_:
        kws, abilities = granted(q.back(", ".join(words_)), c, p)
        out += [{"add_keyword": k} for k in kws] + [{"add_ability": a} for a in abilities]
    if pt:
        out.append({"set_pt": pt})
    if not out:
        fail("modification", t)
    return out


ADDS = re.compile(r"(.+?) in addition to (?:its|their) other (colors and types|types and colors|types|creature types|land types|colors)(?: and (?:its|their) other types)?(?: with (.+))?", re.I)
STILL = re.compile(r"(.+?) (?:that's still an?|that are still) (?:lands?|planeswalkers?|enchantments?|artifacts?)", re.I)


def being(t, c, p, q, keeps, replaces):
    """ "A legendary 6/6 Nightmare God creature with menace and deathtouch" """
    whole, out, more_colors = t, [], False
    if t.lower() == "goaded":
        return [{"combat": "goaded"}]
    m = re.search(r" named ([A-Z][^\u00a7]*)$", t)
    if m:
        out.append({"set_name": m[1]})
        t = t[:m.start()]
    m = STILL.fullmatch(t)
    if m:
        t, keeps = m[1], True
    m = ADDS.fullmatch(t)
    if m:
        t, keeps, more_colors = m[1] + (f" with {m[3]}" if m[3] else ""), True, "color" in m[2]
    m = re.fullmatch(r"(.+?) with (.+)", t)
    gifts = None
    if m:
        t, gifts = m[1], m[2]
    t = re.sub(r"^(?:an?|the) (?=.)", "", t)
    if t.lower() == "every nonbasic land type":
        return out + [{"add_subtype": x} for x in sorted(words.KINDS["land"] - set(BASIC.values()))]
    if t.lower() == "all colors":
        return out + [{"set_colors": list("WUBRG")}]
    m = re.match(r"(\d+|X)/(\d+|X) ", t)
    pt = None
    if m:
        pt, t = [value(m[1], c), value(m[2], c)], t[m.end():]
    colors, subs, types, supers = [], [], [], []
    for w in re.sub(r",? and |, ", " ", t).split():
        low = w.lower()
        if low in COLORS:
            colors.append(COLORS[low])
        elif low == "colorless":
            colors.append(None)
        elif low in TYPES or low.rstrip("s") in TYPES and w[0].islower():
            types.append(low if low in TYPES else low[:-1])
        elif low in SUPER:
            supers.append(low)
        elif low in SUBTYPES and w[0].isupper():
            subs.append(SUBTYPES[low])
        else:
            fail("becomes", whole)
    # "An artifact creature" stays what it was (rule 205.1b).
    if keeps or types == ["artifact", "creature"] and not replaces:
        out += [{"add_type": x} for x in types]
    elif types:
        out.append({"set_types": types})
    out += [{"add_supertype": x} for x in supers]
    kinds = {}
    for x in subs:
        kinds.setdefault(kind_of(x), []).append(x)
    for kind, names in kinds.items():
        if keeps:
            out += [{"add_subtype": x} for x in names]
        elif kind == "land":
            if types not in ([], ["land"]):
                fail("becomes", whole)
            out.append({"set_land_types": names})
        elif kind == "creature":
            out.append({"set_creature_types": names})
        elif types and kind in types:
            out.append({"set_subtypes": names})
        else:
            fail("becomes", whole)
    if colors:
        out += [{"add_color": x} for x in colors if x] if more_colors else [{"set_colors": [x for x in colors if x]}]
    if gifts:
        out += having(gifts, c, p, q)
    if pt:
        out.append({"set_pt": pt})
    if not out:
        fail("becomes", whole)
    return out


# ---- As effects ----

START = r"(?:~|it|that |those |they|target |up to |another |each |all |enchanted |equipped |any |one |two )"


def subject(t, c, whole):
    t = re.sub(r" each$", "", t)
    if re.match(r"(you|each player|players|your opponents|each opponent|target (?:player|opponent)$)\b", t, re.I) or re.search(r"\bcards?\b|\bspells?\b", t, re.I):
        fail("modification", whole)
    if re.match(START, t, re.I):
        return fx.on_battlefield(objects(t, c), c, whole)
    s = fx.group_of(t.lower(), c)
    c.it, c.moved = s, None
    return s


LASTS = {"until end of turn": None, "this turn": None, "until your next turn": "your_next_turn", "until the end of your next turn": "end_of_your_next_turn"}
CHAIN = r"(?:(?:gets?|has|have|gains?|is|are|isn't|becomes?|loses?|assigns?) .+)"


@fx.rule(r"(?P<who>[^\"]+?) (?P<what>" + CHAIN[:-1] + r"?))(?: (?P<until>" + "|".join(LASTS) + r"))?")
def r_chain(m, c, p):
    what, until = m["what"], m["until"]
    plain = re.sub(r'"[^"]*"', "", what)
    if re.search(r"\b(?:until|this turn|for as long as|cop(?:y|ies) of|chosen|your choice|the same|instead|life|(?<!you )control|counters?|mana(?! value))\b", plain, re.I):
        fail("modification", m[0])
    stays = "in addition to" in plain and re.match(r"(?:it|they|that \w+|those \w+)$", m["who"], re.I)
    if re.match(r"(?:is|are|has|have) (?!base)", what, re.I) and not stays and not until and not re.search(r" (?:becomes?|gains?|loses?) ", what, re.I):
        fail("modification", m[0])  # It says how things are, not what happens.
    c.beyond = c.it
    s = subject(m["who"], c, m[0])
    each = isinstance(s, dict) and bool({"each", "except", "together"} & set(s))
    if not until and (each or s == "this" and not re.match(r"becomes?|loses?", what, re.I) or re.match(r"gets? \S+$", what, re.I)):
        fail("how long", m[0])
    keep = c.it
    if each:
        c.it = "that"
    try:
        g = read(what, c, p)
    finally:
        c.it, c.beyond = keep, None
    e = {"what": s, "gives": fx.others(g, s)}
    until = LASTS[until.lower()] if until else "forever"
    return [{"modify": e if until is None else {**e, "until": until}}]


EACH_PART = re.compile(r"(?:, and |, | and )(?=(?:up to (?:one|two|three) )?(?:(?:an)?other )?target [^,]+ (?:gets?|gains?|has|have|becomes?|loses?) )", re.I)


def for_all_parts(t, c, p, before):
    """ "Until end of turn, target creature gets +3/+3, up to one other target
    creature gets +2/+2, ...": the time is for all of them."""
    m = re.fullmatch(r"(until end of turn|until your next turn), ([^\"]+)", t, re.I)
    parts = EACH_PART.split(m[2]) if m else []
    if len(parts) < 2 or not all(re.match(r"(?:~|(?:up to |another |other )?.*?\btarget) ", x, re.I) for x in parts):
        return None
    out = []
    for x in parts:
        out += fx.sentence(x + " " + m[1].lower(), c, p, [])
    these = [e["modify"]["what"] for e in out if "modify" in e]
    if len(these) == len(parts):
        c.it, c.moved = {"together": these}, None
    return out


fx.SENTENCES.insert(0, for_all_parts)


# ---- As static abilities ----

STATIC = re.compile(r"(?P<who>[^\"]+?) (?P<what>" + CHAIN + r")", re.I)


def line(t, c, p):
    """Static abilities, or None if this is something else."""
    m = STATIC.fullmatch(t)
    if not m:
        return None
    saved = c.save()
    try:
        return static(m, c, p)
    except Unsupported:
        c.load(saved)
        return None


def static(m, c, p):
    who, what = m["who"].lower(), m["what"]
    plain = re.sub(r'"[^"]*"', "", what)
    if re.search(r"\b(?:until|this turn|as long as|unless|cop(?:y|ies) of|chosen|your choice|instead|life|(?<!you )control|during|if)\b", plain, re.I):
        fail("line", m[0])
    if re.match(r"(?:is|are) (?:attacking|blocking|tapped|untapped|enchanted|equipped|also attacking|exiled)\b", what, re.I):
        fail("line", m[0])
    if who == "~":
        f = "this"
    elif who == "it":
        f = c.it if c.it in ("this", "host") else fail("unclear", m[0])
    elif re.fullmatch(r"(?:enchanted|equipped|fortified) (?:creature|permanent|land|artifact|planeswalker)", who):
        f = "host"
    elif re.match(r"(you|players?|each player|your|opponents?|spells?|cards?|enchanted|equipped|a |an |the |that|if|as|whenever|when|at)\b", who) or re.search(r"\b(?:cards?|spells?)\b", who):
        fail("line", m[0])
    else:
        f = group(who, c)
    c.it = f if f in ("this", "host") else "that"
    g = fx.others(read(what, c, p), f, static=True)
    return [{"static": {"affects": f, "gives": g}}]


def group(t, c):
    """ "Creatures and Vehicles you control" """
    t = re.sub(r"^(?:each|all) ", "", t)
    try:
        return exact_noun(t, c=c)
    except Unsupported:
        m = re.fullmatch(r"(\w+) and (\w+)( (?:you|your opponents) control)", t)
        if not m:
            raise
        return any_of([exact_noun(x + m[3], c=c) for x in (m[1], m[2])])


@fx.SENTENCES.append
def two_times(t, c, p, before):
    """ "Target creature can't block this turn and becomes a Coward ... until end of turn." """
    m = re.fullmatch(r"([^\"]+?) (can't [a-z ]+? this turn) and ((?:becomes?|gets?|gains?|loses?) [^\"]+ until end of turn)", t, re.I)
    if not m:
        return None
    return fx.sentence(f"{m[1]} {m[2]}", c, p, []) + fx.sentence("It " + re.sub(r"^(become|get|gain|lose)(?= )", r"\1s", m[3]), c, p, [])
