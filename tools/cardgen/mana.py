"""Mana that can only be spent on something, and mana that can be spent as
though it were something else."""
import itertools
import re

import effects as fx
import statics
from phrases import MANA, N, check_mana, count, fail, group, known, value
from words import Unsupported, any_of, exact_noun

COLORS = ["{W}", "{U}", "{B}", "{R}", "{G}"]
ANY = r"(?:you may spend mana as though it were mana of any (?P<a>color|type)(?: to (?P<x>.+))?|mana of any (?P<b>type) can be spent to (?P<y>.+))"


# ---- What it can be spent on ----

def spell(t, c):
    """ "an artifact spell", "creature spells of the chosen type" """
    t = re.sub(r"^(?:an?|the) ", "", t)
    t = re.sub(r",? and/or |, and (?=[a-z]+ spells)", " or ", t)
    if t == "your commander":
        return {"all": ["commander", {"owner": "you"}]}
    if not re.search(r"\bspells?\b", t) or re.search(r"\bfrom\b|\bmana costs?\b|\babilit", t):
        fail("mana rule", t)
    try:
        return exact_noun(t, "stack", c)
    except Unsupported:
        parts = re.split(r" or (?:an? )?(?=[a-z -]+ spell)", t)
        if len(parts) == 1:
            raise
        return any_of([exact_noun(x, "stack", c) for x in parts])


def ability(t, c):
    """ "an ability of an artifact source" """
    m = re.fullmatch(r"(?:an ability|abilities)(?: of (.+))?", t)
    if not m:
        fail("mana rule", t)
    if not m[1]:
        return "any"
    of = re.sub(r"^an? ", "", m[1])
    of = re.sub(r" sources?$", "", of) if not re.search(r"^sources? ", of) else re.sub(r"^sources?", "permanent", of)
    return exact_noun(re.sub(r" sources? of ", " permanent of ", of), c=c)


def spend_on(t, c):
    """ "cast creature spells or activate abilities of creatures" """
    out = []
    for x in re.split(r"(?:, or |, and | or | and |, )(?:to )?(?=(?:cast|activate|pay|foretell|unlock|turn|on) )", t.lower()):
        if re.fullmatch(r"(?:to )?unlock (?:a door|doors)", x):
            out.append("unlock")
            continue
        if re.fullmatch(r"(?:to )?turn (?:a permanent|permanents|creatures) face up", x):
            out.append("turn_face_up")
            continue
        m = re.fullmatch(r"(?:to )?(cast|activate) (.+)", x)
        if not m:
            fail("mana rule", t)
        out.append({"spell": spell(m[2], c)} if m[1] == "cast" else {"ability": ability(m[2], c)})
    return out[0] if len(out) == 1 else {"any_of": out}


def rules(before, whole):
    """The rules of the mana that was just added."""
    all_ = [e["add_mana"] for e in fx.walk(before) if "add_mana" in e]
    if not all_:
        fail("mana rule", whole)
    return [e.setdefault("rule", {}) for e in all_]


def gives(t, c, whole):
    """What a spell gets: modifications, and whether they end with the turn."""
    m = re.fullmatch(r"can't be countered(?: by spells or abilities)?", t)
    if m:
        return [{"rule": "cant_be_countered"}], False
    m = re.fullmatch(r"enters with an additional \+1/\+1 counter on it", t)
    if m:
        return [{"enters_with": {"counters": [["+1/+1", 1]]}}], False
    m = re.fullmatch(r"gains ([a-z ]+?)( until end of turn)?", t)
    if m:
        return [{"add_keyword": fx.keyword(m[1])}], bool(m[2])
    fail("mana rule", whole)


def put(before, to, what, whole):
    mods, ends = what
    for r in rules(before, whole):
        if "gives" in r:
            fail("mana rule", whole)
        r["gives"] = mods
        if to != "any":
            r["to"] = to
        if ends:
            r["until"] = "end_of_turn"


def sentence(t, c, p, before):
    low = t.lower()
    m = re.fullmatch(r"spend this mana only to (.+?)(?:, and that spell (.+))?", low)
    if m:
        only = spend_on(m[1], c)
        for r in rules(before, t):
            if "only" in r:
                fail("mana rule", t)
            r["only"] = only
        if m[2]:
            put(before, "any", gives(m[2], c, t), t)
        return []
    if re.fullmatch(r"until end of turn, you don't lose this mana as steps and phases end", low):
        for r in rules(before, t):
            r["keeps"] = True
        return []
    m = re.fullmatch(r"this mana can't be spent to (cast .+)", low)
    if m:
        # Everything that is not a spell is allowed.
        rest = [{"ability": "any"}, "anything_else", "unlock", "turn_face_up"]
        q = re.fullmatch(r"cast spells from your hand", m[1])
        n = re.fullmatch(r"cast (?:a )?non(artifact|creature) spells?", m[1])
        if q:
            rest.insert(0, {"spell": {"not": {"cast_from": ["hand"]}}})
        elif n:
            rest.insert(0, {"spell": {"type": n[1]}})
        elif m[1] != "cast spells":
            fail("mana rule", t)
        for r in rules(before, t):
            if "only" in r:
                fail("mana rule", t)
            r["only"] = {"any_of": rest}
        return []
    m = re.fullmatch(r"if (?:any of )?(?:that|this) mana is spent (?:on|to cast) (an? .+?spell), (?:it|that creature|that spell) (.+)", low)
    if m:
        put(before, spell(m[1], c), gives(m[2], c, t), t)
        return []
    m = re.fullmatch(r"(?:choose a color\. )?add (.+?) of that color(?: (.+))?", low)
    if m and before and before[-1] == {"choose": {"what": "color"}}:
        n = re.fullmatch(r"(?:(" + N + r"|x) mana|an amount of mana)", m[1])
        more = m[2] or ""
        if not n:
            fail("mana", t)
        if n[1] is None:
            if more == "equal to your devotion to that color":
                before.pop()
                return [add(None, of="devotion")]
            q = re.fullmatch(r"equal to (.+)", more)
            v = value(q[1], c) if q else fail("mana", t)
        elif more:
            q = re.fullmatch(r"for each (.+)", more)
            v = count(q[1], c) if q and n[1] == "one" else fail("mana", t)
        else:
            v = value(n[1], c)
        before.pop()
        return [add(COLORS, v)]
    return None


fx.SENTENCES.append(sentence)


def add(mana, times=1, of=None, mixed=False):
    e = {"mana": mana} if mana else {}
    if mixed:
        e["mixed"] = True
    if of:
        e["of"] = of
    if times != 1:
        e["times"] = times
    return {"add_mana": e}


# ---- Which mana ----

@fx.rule(r"add (" + MANA + r"(?:,? or " + MANA + r"|, " + MANA + r")*,? or )?(" + N + r"|x|an amount of) (?:additional )?mana of (.+)")
def r_mana_of(m, c, p):
    of, low = None, m[3].lower()
    v = 1 if m[2].lower() == "an amount of" else value(m[2], c)
    q = re.fullmatch(r"(.+?) equal to (.+)", low)
    if (m[2].lower() == "an amount of") != bool(q):
        fail("mana", m[0])
    if q:
        low, v = q[1], value(q[2], c)
    if re.fullmatch(r"(?:the chosen|either of the chosen|any of the chosen) colors?", low):
        exact_noun("permanent of the chosen color")  # It must have been chosen.
        of = "chosen"
    elif re.fullmatch(r"any (?:one )?color in your commander's color identity", low):
        of = "commander"
    else:
        q = re.fullmatch(r"any (?:one )?(color|type) that (.+?) could produce", low)
        r = re.fullmatch(r"any (?:one )?color among (.+)", low)
        if q:
            what = exact_noun(re.sub(r"^an? ", "", q[2]), c=c)
            of = {"lands_any_type" if q[1] == "type" else "lands": what}
        elif r:
            of = {"colors_of": group(r[1], c)}
        elif re.fullmatch(r"any of (?:(~|it|that creature|enchanted creature|equipped creature)'s|(the exiled card)'s|(the exiled cards)') colors", low):
            of = {"colors_of": known(re.sub(r"^any of |'s? colors$", "", low), c)}
    if of is None:
        fail("mana", m[0])
    first = re.findall(MANA, m[1].upper()) if m[1] else []
    if first and v != 1:
        fail("mana", m[0])
    return [add([check_mana(x) for x in first], v, of)]


@fx.rule(r"add (" + N + r"|x|that much|twice that much) mana in any combination of (colors|\{\w\}(?:,? (?:and/or|or|and) \{\w\}|, \{\w\})*)")
def r_combination(m, c, p):
    n = value(m[1], c)
    each = COLORS if m[2].lower() == "colors" else re.findall(r"\{\w\}", m[2].upper())
    if not isinstance(n, int) or n > 5 and len(each) > 2:
        return [add(each, n, mixed=True)]
    return [add(["".join(x) for x in itertools.combinations_with_replacement(each, n)])]


@fx.rule(r"add (" + N + r"|x|that much|twice that much) (\{[WUBRGC]\})(?: or \1 (\{[WUBRGC]\}))?")
def r_so_many(m, c, p):
    """ "six {G}", "X {G} or X {W}" """
    return [add([x.upper() for x in m.groups()[1:] if x], value(m[1], c))]


@fx.rule(r"add (?P<what>(?P<a>\{\w\}) or (?P<b>\{\w\})|one mana of any color) for each (?P<each>.+)")
def r_for_each(m, c, p):
    """Each of them can be another one."""
    return [add(COLORS if not m["a"] else [m["a"].upper(), m["b"].upper()], count(m["each"], c), mixed=True)]


@fx.rule(r"add two mana of different colors")
def r_two_colors(m, c, p):
    return [add(["".join(x) for x in itertools.combinations(COLORS, 2)])]


@fx.rule(r"for each color among (.+), add one mana of that color")
def r_each_color(m, c, p):
    return [add(None, of={"each_color_of": group(m[1], c)})]


@fx.rule(r"add (\{[^ ]+), then add (\{.+)")
def r_and_more(m, c, p):
    return fx.one("add " + m[1], c, p) + fx.one("add " + m[2], c, p)


# ---- As though it were something else ----

def any_mana(t, c, whole):
    """ "you may spend mana as though it were mana of any color" """
    m = re.fullmatch(ANY, t, re.I)
    if not m:
        fail("any mana", whole)
    return (m["a"] or m["b"]).lower(), (m["x"] or m["y"] or "").lower()


@statics.rule(ANY)
def s_any_mana(m, c, p):
    kind, on = any_mana(m[0], c, m[0])
    e = {"any": kind}
    if on and on != "cast spells":
        e["on"] = spend_on(on, c)
    elif on:
        e["on"] = {"spell": "any"}
    return [{"any_mana": e}]
