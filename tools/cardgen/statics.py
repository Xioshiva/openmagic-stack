"""Static abilities that are more than "X gets +1/+1 and has flying"."""
import re

import costs
from becomes import described
from conditions import condition
from phrases import MANA, N, all_of, fail, happened, times, value, count
from words import KEYWORDS, Unsupported, exact_noun, number

RULES = []


def rule(pattern):
    rx = re.compile(pattern, re.I)

    def deco(f):
        RULES.append((rx, f))
        return f
    return deco


def read(t, c, parse):
    """The abilities that a line stands for, or None if no rule knows it."""
    why = None
    for rx, f in RULES:
        m = rx.fullmatch(t)
        if m:
            try:
                return f(m, c, parse)
            except Unsupported as e:
                why = why or e
    if why:
        raise why
    return None


def negative(v):
    return -v if isinstance(v, int) else {"times": [-1, v]}


def when(e, cond):
    if cond is not None:
        e["if"] = cond
    return e


# ---- Costs of spells ----

@rule(r"(?:if (?P<if1>[^,]+), )?~ costs \{(?P<n>\d+|X)\} (?P<way>less|more) to cast(?: if (?P<if2>.+)| for each (?P<each>.+)|, where X is (?P<x>.+))?")
def s_own_cost(m, c, p):
    if (m["n"].upper() == "X") != bool(m["x"]):
        fail("cost change", m[0])
    v = value(m["x"], c) if m["x"] else int(m["n"])
    if m["each"]:
        v = times(count(m["each"], c), v)
    cond = m["if1"] or m["if2"]
    if cond and re.search(r"\btargets?\b", cond):
        fail("cost change", m[0])
    e = {"spells": "this", "by": v if m["way"] == "more" else negative(v)}
    return [{"change_cost": when(e, condition(cond, c) if cond else None)}]


WHOSE = {"you cast": "you", "your opponents cast": "opponent", "opponents cast": "opponent", None: "any"}


@rule(r"(the (?P<nth>first|second) )?(?P<a>.*?)spells?(?P<b> .+?)??(?: (?P<who>you cast|your opponents cast|opponents cast))?(?P<d> .+?)??(?P<each> each turn)?"
      r" costs? \{(?P<n>\d+)\} (?P<way>less|more) to cast(?: for each (?P<for>.+))?")
def s_cost(m, c, p):
    who = WHOSE[m["who"].lower() if m["who"] else None]
    f = exact_noun(m["a"] + "spells" + (m["b"] or "") + (m["d"] or ""), "stack", c=c)
    v = int(m["n"])
    if m["for"]:
        v = times(count(m["for"], c), v)
    e = {"spells": f, "by": v if m["way"] == "more" else negative(v)}
    if who != "you":
        e["who"] = who
    if bool(m["nth"]) != bool(m["each"]):
        fail("cost change", m[0])
    if m["nth"]:
        if who != "you":
            fail("cost change", m[0])
        cast = happened({"casts_spell": {} if f == "any" else {"what": f}})
        k = {"first": 0, "second": 1}[m["nth"].lower()]
        e["if"] = {"not": {"at_least": [cast, 1]}} if k == 0 else {"all": [{"at_least": [cast, k]}, {"not": {"at_least": [cast, k + 1]}}]}
    return [{"change_cost": e}]


# ---- More, or nothing, of something ----

AMOUNT = r"(?:(?P<double>twice that (?:much|many)|double that (?:much|many|damage))|that (?:much|many)(?: life| damage| of those tokens)? plus (?P<plus>" + N + r"))"


def amount(m):
    return {"times": 2} if m["double"] else {"plus": number(m["plus"])}


@rule(r"if (?:an effect would create one or more tokens under your control, it creates|one or more tokens would be created under your control,) "
      + AMOUNT + r"(?: of)?(?: those)?(?: tokens)?(?: are created)?(?: instead)?")
def s_tokens(m, c, p):
    return [{"change_tokens": amount(m)}]


@rule(r"if you would gain life, you gain " + AMOUNT + r"(?: life)? instead")
def s_life(m, c, p):
    return [{"change_life_gain": amount(m)}]


@rule(r"(players|your opponents|you) can't gain life")
def s_no_life(m, c, p):
    who = {"players": "any", "your opponents": "opponent", "you": "you"}[m[1].lower()]
    return [{"change_life_gain": {"who": who, "times": 0}}]


@rule(r"if one or more (?:(\+1/\+1|-1/-1) )?counters would be put on (?:an? (?=.)|(?=another ))(.+?), " + AMOUNT.replace("those tokens", "those counters") +
      r"(?: of)?(?: those| of those kinds of)?(?: (?:\+1/\+1|-1/-1))? counters are put on (?:it|that \w+) instead")
def s_counters(m, c, p):
    e = {"on": exact_noun(m[2], c=c)}
    if m[1]:
        e["kind"] = m[1]
    return [{"change_counters": {**e, **amount(m)}}]


HIT = {"a player": "player", "an opponent": "opponent", "a creature": "creature", "a permanent or player": "anything", "you": "you"}


@rule(r"if (?:an?|(another)) ((?:\w+ )?)(source|creature|permanent)( you control| an opponent controls)? would deal damage to (a player|an opponent|a creature|a permanent or player|you), "
      r"it deals " + AMOUNT + r"(?: damage)?(?: to that (?:player|creature|permanent or player)| to you)? instead")
def s_damage(m, c, p):
    f = []
    if m[2]:
        from words import word_filter, type_filter
        w = m[2].strip().lower()
        f.append(word_filter(w) or type_filter(w) or fail("damage", m[0]))
    if m[3].lower() == "creature":
        f.append({"type": "creature"})
    if m[1]:
        f.append("other")
    if m[4]:
        f.append({"controller": "you" if "you c" in m[4] else "opponent"})
    e = {"to": HIT[m[5].lower()]}
    if f:
        e["from"] = all_of(f)
    return [{"change_damage": {**e, **amount(m)}}]


@rule(r"if (~|an? .+|another .+|equipped creature|enchanted creature) would die, exile it instead")
def s_exile_instead(m, c, p):
    t = m[1].lower()
    f = "this" if t == "~" else "host" if t.startswith(("equipped", "enchanted")) else exact_noun(re.sub(r"^an? ", "", t), c=c)
    return [{"exile_instead_of_dying": f}]


# ---- Cards from elsewhere, and other times ----

@rule(r"you may look at the top card of your library any time")
def s_look(m, c, p):
    return [{"see_top_card": {}}]


@rule(r"play with the top card of your library revealed")
def s_revealed(m, c, p):
    return [{"see_top_card": {"everyone": True}}]


@rule(r"you may (play lands|cast (.*?spells))(?: and cast (.*?spells))? from (the top of your library|your graveyard)")
def s_play_from(m, c, p):
    what = [{"type": "land"}] if m[1].lower() == "play lands" else [exact_noun(m[2], "stack", c=c)]
    if m[3]:
        what.append(exact_noun(m[3], "stack", c=c))
    if m[2]:
        what[0] = all_of([what[0], {"not": {"type": "land"}}])
    f = "any" if "any" in what else what[0] if len(what) == 1 else {"any_of": what}
    return [{"play_from": {"zone": "library" if "library" in m[4].lower() else "graveyard", "what": f}}]


@rule(r"you may cast (.*?spells) as though (?:they|it) had flash")
def s_flash(m, c, p):
    return [{"cast_as_instant": exact_noun(m[1], "stack", c=c)}]


@rule(r"creatures can't attack you( or planeswalkers you control)? unless their controller pays (" + MANA + r") for each "
      r"(?:creature they control that's attacking you(?: or a planeswalker you control)?|of those creatures)")
def s_attack_cost(m, c, p):
    e = {"cost": m[2]}
    if m[1]:
        e["planeswalkers"] = True
    return [{"attack_cost": e}]


# ---- What something is ----

@rule(r"(enchanted (?:creature|land|permanent|artifact)|equipped creature) (is|gets \S+/\S+ and is|loses all abilities and is|has .+? and is|gets \S+/\S+,? and has .+?,? and is) (.+)")
def s_host_is(m, c, p):
    return is_a("host", m[2], m[3], c, p, m[0])


@rule(r"(~) (is|gets \S+/\S+ and is|loses all abilities and is) (.+)")
def s_this_is(m, c, p):
    return is_a("this", m[2], m[3], c, p, m[0])


@rule(r"((?:each |all )?[^\"]+?) (?:are|is) (.+)")
def s_are(m, c, p):
    f = exact_noun(re.sub(r"^(each|all) ", "", m[1].lower()), c=c)
    return is_a(f, "is", m[2], c, p, m[0])


def is_a(f, first, t, c, p, whole):
    import effects
    if re.search(r"until|^(?:attacking|blocking|tapped|untapped|enchanted|equipped|also attacking|exiled|goaded)\b", t):
        fail("line", whole)
    c.it = f if f in ("this", "host") else None
    out = []
    first = re.sub(r",? (?:and )?is$|^is$", "", first)
    if first:
        out += effects.gives(first, c, p)
    q = re.fullmatch(r"also an? (.+)", t)
    if q:
        t = q[1] + " in addition to its other types"
    if t.lower() in ("not a creature", "indestructible"):
        fail("line", whole)
    m = re.fullmatch(r"(.+?)(?:,| and)? (?:and )?(loses all other (?:card types|abilities|creature types)|loses all (?:other )?abilities)", t)
    if m:
        t = m[1]
        if "abilities" in m[2]:
            out.append("lose_all_abilities")
        elif "creature types" not in m[2]:
            fail("becomes", whole)
    out += described(t, c, p)
    # A characteristic-defining ability in every zone (rule 604.3).
    return [{"static": {"affects": f, "gives": out}}]


@rule(r"~ isn't a creature")
def s_not_a_creature(m, c, p):
    return [{"static": {"affects": "this", "gives": [{"remove_type": "creature"}]}}]


@rule(r"([^\"]+?) can't (attack|block|attack or block) unless ([^\"]+)")
def s_unless(m, c, p):
    if "defending player" in m[3].lower() or re.search(r"\bpays?\b|attacks?\b|attacking|blocks?\b", m[3]):
        fail("line", m[0])
    who = m[1].lower()
    f = "this" if who == "~" else "host" if who in ("enchanted creature", "equipped creature") else exact_noun(who, c=c)
    c.it = f if f in ("this", "host") else None
    return [{"static": {"affects": f, "gives": [{"rule": "cant_" + w} for w in m[2].lower().split(" or ")],
                        "if": {"not": condition(m[3], c)}}}]


@rule(r"~ is every creature type")
def s_changeling(m, c, p):
    return [{"static": {"affects": "this", "gives": ["every_creature_type"]}}]
