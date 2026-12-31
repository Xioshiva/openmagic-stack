"""Mana that can only be spent on something, and mana that can be spent as
though it were something else."""
import itertools
import re

import effects as fx
import statics
from phrases import MANA, N, check_mana, count, fail, group, known, value
from words import Unsupported, all_of, any_of, counter_kind, exact_noun

COLORS = ["{W}", "{U}", "{B}", "{R}", "{G}"]
ANY = r"(?:you may spend mana as though it were mana of any (?P<a>color|type)(?: to (?P<x>.+))?|mana of any (?P<b>type) can be spent to (?P<y>.+))"


# ---- What it can be spent on ----

def spell(t, c):
    """ "an artifact spell", "creature spells of the chosen type" """
    t = re.sub(r"^(?:an?|the) ", "", t)
    t = re.sub(r",? and/or |, and (?=[a-z]+ spells)", " or ", t)
    if t == "your commander":
        return {"all": ["commander", {"owner": "you"}]}
    m = re.fullmatch(r"(.+?) from (your graveyard|a graveyard|exile|anywhere other than your hand)", t)
    if m:
        zones = {"exile": ["exile"], "anywhere other than your hand": ["graveyard", "exile", "library", "command"]}.get(m[2], ["graveyard"])
        return all_of([spell(m[1], c), {"cast_from": zones}] + [{"owner": "you"}] * (m[2] == "your graveyard"))
    m = re.fullmatch(r"a face-down (.+)", "a " + t)
    if m:
        return all_of(["face_down", spell(m[1], c)])
    plain = re.sub(r"with(?:out)? \{x\} in (?:its|their) mana costs?|with no abilities", "", t)
    if not re.search(r"\bspells?\b", t) or re.search(r"\bfrom\b|\bmana costs?\b|\babilit", plain):
        fail("mana rule", t)
    try:
        return exact_noun(t, "stack", c)
    except Unsupported:
        parts = re.split(r" or (?!greater|less)(?:an? )?(?=[a-z -]*spell)", t)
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
    for x in re.split(r"(?:, or |, and | or | and |, )(?:to )?(?=(?:cast|activate|pay|foretell|unlock|turn|on|gain) )", t.lower()):
        if re.fullmatch(r"(?:to )?unlock (?:a door|doors)", x):
            out.append("unlock")
            continue
        if re.fullmatch(r"(?:to )?turn (?:a permanent|permanents|creatures) face up", x):
            out.append("turn_face_up")
            continue
        if re.fullmatch(r"(?:to )?foretell (?:a card from your hand|cards)", x):
            out.append("foretell")
            continue
        m = re.fullmatch(r"(?:to )?activate (?:(?:an |a )?(equip|power-up)(?: ability| abilities))", x) or re.fullmatch(r"(?:to )?gain a (class level)", x)
        if m:
            out.append({"ability_called": re.sub("[ -]", "_", m[1])})
            continue
        m = re.fullmatch(r"(?:to )?pay an? (disturb) cost", x)
        if m:
            out.append({"spell": {"cast_as": m[1]}})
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
    m = re.fullmatch(r"enters with a number of additional \+1/\+1 counters on it equal to the number of (.+)", t)
    if m:
        return [{"enters_with": {"counters": [["+1/+1", count(m[1], fx.Ctx(None, it="this"))]]}}], False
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


WHEN_SPENT = re.compile(r"when (?:that mana is spent|you spend this mana) to (cast (?:an? .+?|your commander)(?<! or activate an ability))( or activate an ability)?, (.+)", re.I | re.S)


def when_spent(m, c, p, before):
    """ "When you spend this mana to cast ..., ...": an ability that triggers then."""
    n = c.fresh()
    n.acts, n.it, n.event, n.they, n.about_spell = [], "that", "that", None, True
    to = spend_on(m[1].lower(), c)["spell"]
    n.instants = to in [{"type": "instant"}, {"type": "sorcery"}, {"any_of": [{"type": "instant"}, {"type": "sorcery"}]}]
    b = {"effects": fx.sentence(m[3], n, p, [])}
    if n.targets:
        b["targets"] = n.targets
    rule, = rules(before, m[0])
    if "when_spent" in rule or n.has_x and n.x is None:
        fail("mana rule", m[0])
    if to != "any":
        rule["to"] = to
    if m[2]:
        rule["to_abilities"] = "any"
    rule["when_spent"] = b
    c.reflex, n.reflex = (n, b), None
    return []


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
    m = re.fullmatch(r"until end of (turn|combat), you don't lose this mana as steps(?: and phases)? end", low)
    if m:
        for r in rules(before, t):
            r["keeps" if m[1] == "turn" else "in_combat"] = True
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
    if re.fullmatch(r"spend this mana only on costs that contain \{x\}", low):
        for r in rules(before, t):
            if "only" in r:
                fail("mana rule", t)
            r["only"] = "costs_with_x"
        return []
    if re.fullmatch(r"this mana can't be spent to pay generic mana costs", low):
        for r in rules(before, t):
            r["not_generic"] = True
        return []
    m = re.fullmatch(r"if (?:(?:any of )?(?:that|this) mana is spent (?:on|to cast)|you spend this mana to cast) (an? .+?spell(?: with .+?)?|your commander), (?:it|that creature|that spell) (.+)", low)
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


@lambda f: fx.SENTENCES.insert(0, f)
def first(t, c, p, before):
    m = WHEN_SPENT.fullmatch(t)
    return when_spent(m, c, p, before) if m else None


def add(mana, times=1, of=None, mixed=False):
    e = {"mana": mana} if mana else {}
    if mixed:
        e["mixed"] = True
    if of:
        e["of"] = of
    if times != 1:
        e["times"] = times
    return {"add_mana": e}


# ---- What a spell gets, and the permanent that it becomes ----

@fx.rule(r"(?P<it>it|that creature|that spell|that planeswalker) enters with (?P<n>an|" + N + r"|x) additional (?P<k>\S+) counters? on it(?: for each (?P<each>.+?))?(?: and (?P<also>gains .+))?")
def r_enters_with(m, c, p):
    """ "When you next cast a creature spell this turn, that creature enters with an additional +1/+1 counter on it." """
    if c.it != "that" or not c.about_spell:
        fail("enters", m[0])
    n = 1 if m["n"].lower() == "an" else value(m["n"], c)
    if m["each"]:
        n = count(m["each"], c) if n == 1 else fail("enters", m[0])
    out = [{"modify": {"what": "that", "gives": [{"enters_with": {"counters": [[counter_kind(m["k"], m[0]), n]]}}], "until": "forever"}}]
    return out + (fx.one("it " + m["also"], c, p) if m["also"] else [])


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
