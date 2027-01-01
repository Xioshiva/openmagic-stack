"""What costs more or less: spells, abilities, equip and other named abilities."""
import re

import costs
import effects as fx
import itself
import keywords
from conditions import condition
from effects import SENTENCES
from phrases import N, count, fail, happened, times, value
from statics import negative, read
from statics import rule as static
from words import Unsupported, all_of, exact_noun

MANA = r"(?P<mana>(?:\{[^{}]+\})+)"
WAY = r"(?P<way>less|more)"
# Names of abilities, and ways to cast a spell.
ABILITIES = ("equip|fortify|cycling|boast|ninjutsu|loyalty|power-up|exhaust|outlast|unearth|embalm|eternalize|reinforce|scavenge|transmute|"
             "crew|saddle|level up|station")
WAYS = "flashback|dash|blitz|escape|evoke|foretell|overload|madness|disturb|spectacle|surge|prowl|jump-start|warp|sneak|web-slinging"


def name(t):
    return re.sub(r"[ -]", "_", t.lower())


def targets(t, c):
    """ "an attacking creature", "a blue spell" """
    t = re.sub(r"^(?:an?|one or more) ", "", t.strip())
    if t == "~":
        return "this"
    if t in ("enchanted creature", "equipped creature", "enchanted permanent"):
        return "host"
    if re.search(r"\b(?:player|opponent|you|ability|abilities|spells?.* that target.*)$|two |card", t):
        fail("cost change", t)
    spell = re.search(r"\bspells?\b", t)
    f = exact_noun(t, "stack" if spell else "battlefield", c=c)
    if spell and f == "any":
        fail("cost change", t)
    return f


def tail(t, e, c):
    """What stands after "less to cast". """
    t = t.strip()
    x = None
    m = re.fullmatch(r"(.*?)[.,]? ?this effect reduces only the amount of (?:colored|white|blue|black|red|green) mana you pay", t, re.I)
    if m:
        t, e["only_colored"] = m[1], True
    m = re.fullmatch(r"(.*?)\.? ?this effect can't reduce the mana in that (?:ability's activation )?cost to less than one mana", t, re.I)
    if m:
        t, e["keeps"] = m[1], 1
    m = re.fullmatch(r"(.*?),? ?unless (?:they're|it's a) mana abilit(?:ies|y)", t, re.I)
    if m:
        t, e["except_mana"] = m[1], True
    m = re.fullmatch(r"(.*?),? where X is (.+)", t, re.I)
    if m:
        t, x = m[1], value(m[2], c)
    if re.fullmatch(r"for each target beyond the first", t, re.I):
        e["each_target"], t = True, ""
    m = re.fullmatch(r"if (?:it|they) targets? (.+)", t, re.I)
    if m:
        e["targets"], t = targets(m[1], c), ""
    each = None
    m = re.fullmatch(r"for each (.+)", t, re.I)
    if m:
        each, t = count(m[1], c), ""
    cond = {"during your turn": "your_turn", "during turns other than yours": {"not": "your_turn"},
            "except during its controller's turn": {"not": {"turn_of": "that_player"}},
            "during your end step": {"all": ["your_turn", {"during": ["end"]}]}}.get(t.lower())
    m = re.fullmatch(r"(?:if|as long as) (.+)", t, re.I)
    if m and re.match(r"it(?:'s| has| is)\b", m[1], re.I) and e.get("spells", "this") != "this":
        # "Each creature spell you cast costs {1} less to cast if it has mutate": it is the spell.
        c.it, old = "that", c.it
        f = condition(m[1], c)
        c.it = old
        if set(f) != {"matches"} or f["matches"][0] != "that":
            fail("cost change", t)
        e["spells"], t = all_of([e["spells"], f["matches"][1]]), ""
    elif m:
        cond = condition(m[1], c)
    elif t and not cond:
        fail("cost change", t)
    if cond:
        e["if"] = {"all": [e["if"], cond]} if "if" in e else cond
    return x, each


def change(e, m, rest, c):
    """The amount and what limits it."""
    x, each = tail(rest, e, c)
    more, mana = m["way"].lower() == "more", fx.check_mana(m["mana"].upper())
    n = re.fullmatch(r"\{(\d+|X)\}", mana)
    if n:
        if n[1] == "X" and x is None and c.x is not None:
            x = c.x  # "Where X is ..." was read before.
        if (n[1] == "X") != (x is not None):
            fail("cost change", m[0])
        v = x if x is not None else int(n[1])
        v = times(each, v) if each is not None else v
        e["by"] = v if more else negative(v)
    else:
        if x is not None or "X" in mana:
            fail("cost change", m[0])
        e["more" if more else "less"] = mana
        if each is not None:
            e["times"] = each
    return e


# ---- The card itself ----

@static(r"(?:(?:if|as long as) (?P<if>[^,]+), |(?P<turn>during your turn|during turns other than yours), )?~ costs " + MANA + " " + WAY + r" to cast(?P<rest>[^\"]*)")
def s_own_cost(m, c, p):
    e = {"spells": "this"}
    c.spell = True
    if m["if"]:
        t = re.fullmatch(r"it targets (.+)", m["if"], re.I)
        if t:
            e["targets"] = targets(t[1], c)
        else:
            e["if"] = condition(m["if"], c)
    if m["turn"]:
        e["if"] = "your_turn" if "your turn" in m["turn"].lower() else {"not": "your_turn"}
    return [{"change_cost": change(e, m, m["rest"], c)}]


@itself.rule(r"as an additional cost to cast ~, you may (.+?) any number of (.+?)\. ~ costs " + MANA + r" less to cast for each .+? this way")
def i_any_number(conv, m, d, c):
    n = re.fullmatch(r"\{(\d+)\}", m["mana"])
    if not n:
        fail("cost change", m[0])
    what = re.sub(r" and/or ", " or ", m[2])
    d.setdefault("optional_costs", []).append({"name": "additional", "cost": costs.cost(f"{m[1]} one {what}", c), "any_number": True})
    d["abilities"].append({"change_cost": {"spells": "this", "by": {"times": [-int(n[1]), {"times_paid": "additional"}]}}})


@itself.rule(r"flashback ((?:\{[^{}]+\})+)\. ~ costs (?P<mana>\{x\}) (?P<way>less) to cast this way(?P<rest>, where x is .+)")
def i_flashback(conv, m, d, c):
    d["flashback"] = costs.cost(m[1].upper(), c)
    d["abilities"].append({"change_cost": change({"spells": "this", "called": "flashback"}, m, m["rest"], c)})


@itself.rule(r"equip ((?:\{[^{}]+\})+)\. (this ability costs .+)")
def i_equip(conv, m, d, c):
    c.aims = True
    rest, changes = of_ability(m[2] + ".", c)
    if rest:
        fail("cost change", m[0])
    keywords.attach(d, costs.parse(m[1].upper(), c), {"all": [{"type": "creature"}, {"controller": "you"}]}, costs=changes)


def of_ability(t, c):
    """The sentences of an activated ability that change its own cost: the rest
    of the text, and the changes."""
    out = []
    while True:
        m = re.search(r"(?:^|(?<=[.\"] ))this ability costs " + MANA + " " + WAY + r" to activate(?P<rest>[^.\"]*)\.(?: |$)", t, re.I)
        if not m:
            return t, out
        out.append(change({}, m, m["rest"], c))
        t = (t[:m.start()] + t[m.end():]).strip()


@static(r"each spell that would cost less than (" + N + r") mana to cast costs (" + N + r") mana to cast")
def s_at_least(m, c, p):
    if m[1] != m[2]:
        fail("cost change", m[0])
    return [{"change_cost": {"spells": "any", "who": "any", "at_least": fx.number(m[1])}}]


OWN = (r"(?:^|(?<=[.\"] ))(?:(?:if|as long as|during) [^.\"]+?, )?~ costs (?:\{[^{}]+\})+ (?:less|more) to cast[^.\"]*\."
       r"(?: this effect [^.]*\.)?(?: |$)")


def of_spell(t, conv):
    """The same for the text of an instant or sorcery."""
    out = []
    t = re.sub(r"(?<=\. )It also costs(?= \{)", "~ costs", t)
    while True:
        m = re.search(OWN, t, re.I)
        if not m:
            return t, out
        out += conv.static(m[0])
        t = (t[:m.start()] + t[m.end():]).strip()


# ---- Spells ----

@static(r"(.+ costs? \{\d+\} less to cast) and can't be countered")
def s_and_safe(m, c, p):
    who = re.match(r"(?!the )(.*?spells.*?) costs? ", m[1], re.I) or fail("cost change", m[0])
    return read(m[1], c, p) + read(who[1] + " can't be countered", c, p)


@static(r"(.+ cost \{\d+\} (?:less|more) to cast) and (abilities .+)")
def s_both(m, c, p):
    return read(m[1], c, p) + read(m[2], c, p)


WHOSE = {"you cast": "you", "you cast but don't own": "you", "your opponents cast": "opponent", "opponents cast": "opponent", None: "any"}
FROM = {"your graveyard": ["graveyard"], "exile": ["exile"], "graveyards": ["graveyard"], "your graveyard or from exile": ["graveyard", "exile"], "graveyards or from exile": ["graveyard", "exile"],
        "anywhere other than your hand": ["graveyard", "exile", "library", "command"], "graveyards or libraries": ["graveyard", "library"],
        "anywhere other than their hands": ["graveyard", "exile", "library", "command"]}


@static(r"(the (?P<nth>first|second) )?(?:each |all )?(?P<a>[^\"]*?)spells?(?P<b> .+?)??(?: (?P<who>you cast but don't own|you cast|your opponents cast|opponents cast))?(?P<d> (?:(?!you cast|opponents cast).)+?)??"
        r"(?P<each> each turn)?(?: from (?P<from>" + "|".join(FROM) + r"))?(?: that targets? (?P<at>.+?))? costs? " + MANA + " " + WAY + r" to cast(?P<rest>[^\"]*)")
def s_cost(m, c, p):
    e = spells(m, c)
    if bool(m["nth"]) != bool(m["each"]):
        fail("cost change", m[0])
    if m["nth"]:
        if e.get("who", "you") != "you":
            fail("cost change", m[0])
        f = e["spells"]
        cast = happened({"casts_spell": {} if f == "any" else {"what": f}})
        k = {"first": 0, "second": 1}[m["nth"].lower()]
        e["if"] = {"not": {"at_least": [cast, 1]}} if k == 0 else {"all": [{"at_least": [cast, k]}, {"not": {"at_least": [cast, k + 1]}}]}
    return [{"change_cost": x} for x in own_graveyard(m["from"], change(e, m, m["rest"], c))]


def own_graveyard(where, e):
    """Not what you cast from the graveyard of somebody else."""
    if "your graveyard" not in (where or "").lower():
        return [e]
    yours = {**e, "spells": all_of([e["spells"], {"owner": "you"}]), "from": ["graveyard"]}
    rest = [z for z in e["from"] if z != "graveyard"]
    return [yours] + ([{**e, "from": rest}] if rest else [])


def spells(m, c):
    who = WHOSE[m["who"].lower() if m["who"] else None]
    words = m["a"] + "spells" + (m["b"] or "") + (m["d"] or "")
    if words.lower().startswith("commander ") or words.lower() == "face-down spells":
        fail("cost change", m[0])
    two = re.fullmatch(r"(\S+) spells and (\S+ spells) you cast", words, re.I)
    who = "you" if two else who
    kinds = [exact_noun(x, "stack", c=c) for x in ([two[1] + " spells", two[2]] if two else [words])]
    e = {"spells": {"any_of": kinds} if two else kinds[0]}
    if who != "you":
        e["who"] = who
    if "own" in (m["who"] or ""):
        e["spells"] = all_of([e["spells"], {"owner": "opponent"}])
    if m["from"]:
        e["from"] = FROM[m["from"].lower()]
    if m["at"]:
        e["targets"] = targets(m["at"], c)
    return e


@static(r"your commander costs " + MANA + " " + WAY + r" to cast(?P<rest>[^\"]*)")
def s_commander(m, c, p):
    rest = m["rest"].replace("for each time it's been cast from", "for each time you've cast your commander from")
    return [{"change_cost": change({"spells": {"all": ["commander", {"owner": "you"}]}}, m, rest, c)}]


# ---- Abilities ----

WHO = r"(?: (?P<who>you|your opponents|opponents|players) activate)?"
ACTS = {"you": "you", "your opponents": "opponent", "opponents": "opponent", "players": "any", None: "any"}


# Also cards that have abilities elsewhere, such as cycling.
ANYWHERE = ["battlefield", "hand", "graveyard", "exile", "command"]


def sources(t, c):
    """Whose abilities: a filter, and the zones if it is not the battlefield."""
    t = re.sub(r"^an? ", "", t.lower())
    if t in ("enchanted creature", "enchanted artifact", "enchanted permanent", "equipped creature"):
        return "host", None
    if t in ("~", "this"):
        return "this", None
    m = re.fullmatch(r"(.+?) in your graveyard", t)
    if m:
        f = exact_noun(m[1], "graveyard", c=c)
        return {"all": [f, {"owner": "you"}]} if f != "any" else {"owner": "you"}, ["graveyard"]
    if t == "sources with the chosen name":
        return exact_noun("permanents with the chosen name", c=c), ANYWHERE
    return exact_noun(t, c=c), None


@static(r"(?:activated )?abilities of (?P<of>.+?)" + WHO + r"(?: that target (?P<at>.+?))? cost " + MANA + " " + WAY + r" to activate(?P<rest>[^\"]*)")
def s_abilities_of(m, c, p):
    e = {}
    e["abilities"], zones = sources(m["of"], c)
    if zones:
        e["from"] = zones
    return [{"change_cost": acted(e, m, c)}]


def acted(e, m, c):
    who = ACTS[m["who"].lower() if m["who"] else None]
    if who != "you":
        e["who"] = who
    if m["at"]:
        e["targets"] = targets(m["at"], c)
    return change(e, m, m["rest"], c)


@static(r"(?:(?:activated )?abilities" + WHO + r"(?P<not> that aren't mana abilities)?(?: that target (?P<at>.+?))?|(?P<host>enchanted (?:creature|artifact|permanent)|equipped creature)'s activated abilities) cost "
        + MANA + " " + WAY + r" to activate(?P<rest>[^\"]*)")
def s_abilities(m, c, p):
    e = {"abilities": "host"} if m["host"] else {"abilities": "any", "from": ANYWHERE}
    if m["not"]:
        e["except_mana"] = True
    return [{"change_cost": acted(e, m, c)}]


@static(r"(?P<name>" + ABILITIES + r") abilities" + WHO + r"(?: of (?P<of>.+?))?(?: that target (?P<at>.+?))? cost " + MANA + " " + WAY + r" to activate(?P<rest>[^\"]*)")
def s_named(m, c, p):
    e = {"abilities": "any", "called": name(m["name"])}
    if m["of"]:
        e["abilities"], zones = sources(m["of"], c)
        if zones:
            fail("cost change", m[0])
    if m["name"].lower() == "loyalty":
        fail("cost change", m[0])
    return [{"change_cost": acted(e, m, c)}]


@static(r"~'s (?P<name>" + ABILITIES + r") abilit(?:y costs|ies cost) " + MANA + " " + WAY + r" to activate(?P<rest>[^\"]*)")
def s_own_named(m, c, p):
    return [{"change_cost": change({"abilities": "this", "called": name(m["name"]), "who": "any"}, m, m["rest"], c)}]


@static(r"(?P<name>" + ABILITIES + "|" + WAYS + r") costs (?P<who>you|your opponents) pay cost " + MANA + " " + WAY + "(?P<rest>[^\"]*)")
def s_costs(m, c, p):
    e = {"abilities" if re.fullmatch(ABILITIES, m["name"], re.I) else "spells": "any", "called": name(m["name"])}
    if m["who"].lower() != "you":
        e["who"] = "opponent"
    return [{"change_cost": change(e, m, m["rest"], c)}]


@static(r"you may pay (?P<cost>\{0\}) rather than pay the (?:(?P<equip>equip) cost of the first equip ability you activate|cycling cost of the first card you cycle) "
        r"(?P<when>each turn|during each of your turns)")
def s_first_for_nothing(m, c, p):
    word = "equip" if m["equip"] else "cycling"
    did = {"activates": {"who": "you", "of": "any", "called": word}} if m["equip"] else {"cycles": {}}
    first = {"not": {"at_least": [{"happened": did}, 1]}}
    cond = first if m["when"].lower() == "each turn" else {"all": ["your_turn", first]}
    return [{"change_cost": {"abilities": "any", "called": word, "instead": m["cost"], "if": cond}}]


# ---- For a while ----

UNTIL = {"this turn": "end_of_turn", "until end of turn": "end_of_turn", "until your next turn": "your_next_turn"}
CASTERS = {"you cast": "you", "your opponents cast": "each_opponent", "opponents cast": "each_opponent", "players cast": "each_player"}


def for_a_while(t, c, p, before):
    """ "Artifact spells you cast this turn cost {1} less to cast." """
    m = re.fullmatch(r"(?:(?P<u1>until your next turn|until end of turn), )?(?P<a>[^\"]*?)spells(?P<b> .+?)??(?: (?P<who>you cast|your opponents cast|opponents cast|players cast|(?P<they>they|that player) casts?))"
                     r"(?: (?P<u2>this turn|until your next turn))?(?P<d> .+?)??(?: from (?P<from>" + "|".join(FROM) + r"))?(?: that target (?P<at>.+?))? cost "
                     + MANA + " " + WAY + r" to cast(?: (?P<u3>until end of turn|this turn|until your next turn))?(?P<rest>,? where X is .+)?", t, re.I)
    if not m:
        return None
    until = [UNTIL[m[k].lower()] for k in ("u1", "u2", "u3") if m[k]]
    if len(until) != 1:
        return None
    # The rule is given to whoever casts the spells.
    who = fx.player(m["they"], c) if m["they"] else CASTERS[m["who"].lower()]
    e = {"spells": exact_noun(m["a"] + "spells" + (m["b"] or "") + (m["d"] or ""), "stack", c=c)}
    if m["from"]:
        e["from"] = FROM[m["from"].lower()]
    if m["at"]:
        e["targets"] = targets(m["at"], c)
    rule = {"rules": [{"change_cost": change(e, m, m["rest"] or "", c)}]}
    if who != "you":
        rule["who"] = who
    if until[0] != "end_of_turn":
        rule["until"] = until[0]
    return [{"rules_for": rule}]


def the_next(t, c, p, before):
    """ "The next creature spell you cast this turn costs {2} less to cast." """
    m = re.fullmatch(r"the next (?P<a>.*?)spell(?P<b> .+?)?? you cast this turn(?P<d> .+?)?? costs " + MANA + " " + WAY + r" to cast", t, re.I)
    if not m or "face-down" in t.lower():
        return None
    e = {"spells": exact_noun(m["a"] + "spell" + (m["b"] or "") + (m["d"] or ""), "stack", c=c)}
    return [{"rules_for": {"rules": [{"change_cost": {**change(e, m, "", c), "next": True}}]}}]


def of_that_name(t, c, p, before):
    """ "Spells with the chosen name cost {1} less to cast this turn." """
    m = re.fullmatch(r"(spells with the chosen name) (cost .+ this turn)", t, re.I)
    return m and for_a_while(f"{m[1]} players cast {m[2]}", c, p, before)


SENTENCES += [for_a_while, the_next, of_that_name]
