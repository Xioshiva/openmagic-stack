"""Static abilities that are more than "X gets +1/+1 and has flying"."""
import re

import costs
from becomes import described
from conditions import condition
from phrases import Ctx, MANA, N, all_of, fail, happened, times, value, count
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


# ---- Something else instead ----

@rule(r"if (~|an? .+|another .+|equipped creature|enchanted creature) would die, exile it instead")
def s_exile_instead(m, c, p):
    t = m[1].lower()
    f = "this" if t == "~" else "host" if t.startswith(("equipped", "enchanted")) else exact_noun(re.sub(r"^an? ", "", t), c=c)
    return [{"exile_instead_of_dying": f}]


@rule(r"if (an? .+|another .+) would die, (?:instead exile (?:it|that card) and (?P<also>.+)|exile it instead\. (?P<when>when you do, .+)|exile that card with (?P<with>an? \S+ counter) on it instead)")
def s_exile_and(m, c, p):
    from effects import joined, reflexive
    f = exact_noun(re.sub(r"^an? ", "", m[1].lower()), c=c)
    n = Ctx(c.tokens, it="that")
    if m["when"]:
        do = [reflexive(re.sub("^when you do, ", "", m["when"], flags=re.I), n, p)]
    else:
        do = joined(m["also"] or f"put {m['with']} on it", n, p)
    if n.targets:
        fail("exile instead", m[0])
    return [{"instead_of_dying": {"what": f, "do": do}}]


# ---- Cards from elsewhere, and other times ----

LOOK = r"you may look at the top card of your library any time"


@rule(LOOK)
def s_look(m, c, p):
    return [{"see_top_card": {}}]


@rule(LOOK + r",? and (you may (?:play|cast) .+ from the top of your library)")
def s_look_and_play(m, c, p):
    return [{"see_top_card": {}}] + (read(m[1], c, p) or fail("line", m[0]))


def as_rule(a):
    """The same as a rule for the player, which can have a condition or a time."""
    name, e = next(iter(a.items()))
    if name == "see_top_card":
        return {"rules_for": {"rules": [{"sees_top_card": e}]}}
    if name == "play_from":
        return {"rules_for": {"rules": [{"may_play": {"from": e["zone"], **({"what": e["what"]} if e["what"] != "any" else {})}}]}}
    return a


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
    if re.search(r"until|^(?:attacking|blocking|tapped|untapped|enchanted|equipped|also attacking|exiled|goaded .+)\b", t):
        fail("line", whole)
    c.it = f if f in ("this", "host") else None
    out = []
    first = re.sub(r",? (?:and )?is$|^is$", "", first)
    if t.lower() == "goaded":
        return [{"static": {"affects": f, "gives": (effects.gives(first, c, p) if first else []) + [{"combat": "goaded"}]}}]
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


@rule(r"you may activate abilities of ((?:other )?creatures you control) as though those creatures had haste")
def s_quick_abilities(m, c, p):
    """Only their controller can activate them, and that is you."""
    return [{"static": {"affects": exact_noun(m[1].lower(), c=c), "gives": [{"rule": "abilities_with_haste"}]}}]


@rule(r"~ is every creature type")
def s_changeling(m, c, p):
    return [{"static": {"affects": "this", "gives": ["every_creature_type"]}}]
