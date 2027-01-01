"""Permanents that are tapped for mana: "whenever you tap a Swamp for mana, add an
additional {B}" and "it produces twice as much of that mana instead"."""
import re

import effects as fx
import statics
from phrases import MANA, N, check_mana, count, fail, player, value
from triggers import P, WHO, event, subject
from triggers import rule as trigger
from words import SUBTYPES, chosen, exact_noun, number

COLORS = ["W", "U", "B", "R", "G"]
SYMBOL = r"\{([WUBRGC])\}"
TAPPED = "taps_for_mana"  # what `event_word` is then


def tapped(what):
    """ "a Swamp", "enchanted Forest", "~" """
    m = re.fullmatch(r"(?:enchanted|fortified) (\w+)", what)
    if m and (m[1] in ("land", "creature", "permanent", "artifact") or m[1] in SUBTYPES):
        return "host"
    return subject(re.sub(r"^another ", "a ", what)) if not what.startswith("another ") else exact_noun(what)


def of_mana(t):
    """What stands after "for": "mana", "{C}", "mana of the chosen color"."""
    m = re.fullmatch(SYMBOL, t, re.I)
    if m:
        return {"type": m[1].upper()}
    if t == "mana of the chosen color":
        chosen("color")
        return "chosen"
    return None if t == "mana" else fail("tapped for mana", t)


def taps(who, what, mana, **more):
    w = {} if who == "any" else {"who": who}
    if what != "any":
        w["what"] = what
    if mana:
        w["mana"] = mana
    about = {"it": what if what in ("this", "host") else "that", "they": None if who == "you" else "that_player", "event_word": TAPPED}
    return event({TAPPED: {**w, **more}}, about)


FOR = r" for (mana(?: of the chosen color)?|\{\w\})"


@trigger(P + r" taps? (~|an? .+?|another .+?)" + FOR)
def t_taps(m):
    return taps(WHO[m[1]], tapped(m[2]), of_mana(m[3]))


@trigger(r"(~|(?:enchanted|fortified) \w+|an? .+?) is tapped" + FOR)
def t_is_tapped(m):
    return taps("any", tapped(m[1]), of_mana(m[2]))


@trigger(r"a land's ability causes you to add one or more mana of the chosen color")
def t_adds(m):
    chosen("color")
    return taps("you", {"type": "land"}, "chosen", in_any_way=True)


# ---- What is added ----

def about_taps(c):
    return c.event_word == TAPPED


@fx.rule(r"(?P<who>that player|its controller|the player|they) (?P<may>may )?adds? (?P<what>.+)")
def r_adds(m, c, p):
    if about_taps(c) and m["who"] == "its controller":
        # With Drain Power or Piracy another player can tap it for mana.
        who = {"controller_of": "that"} if c.they else "you"
    else:
        who = player("that player" if m["who"] == "the player" else m["who"], c)
    out = fx.one("add " + m["what"], c, p)
    for e in out:
        e["add_mana"]["who"] = who
    return [{"may": {"who": who, "do": out}}] if m["may"] else out


@fx.rule(r"add an additional (?P<what>" + MANA + r"(?: for each .+)?|" + N + r" mana .+)")
def r_additional(m, c, p):
    if about_taps(c):
        q = re.fullmatch(r"(" + N + r") mana of that color", m["what"], re.I)
        if q:
            # The colour that the ability triggers for.
            chosen("color")
            return [{"add_mana": times({"of": "chosen"}, number(q[1]))}]
    return fx.one("add " + m["what"], c, p)


def times(e, v):
    return e if v == 1 else {**e, "times": v}


@fx.rule(r"add (?P<n>" + N + r") mana of any type (?:that (?:nonland |artifact |creature )?(?:land|permanent|creature|artifact|artifact token|token)|it) produced(?: for each (?P<each>.+))?")
def r_produced(m, c, p):
    if not about_taps(c):
        fail("mana", m[0])
    n = number(m["n"])
    if m["each"]:
        n = count(m["each"], c) if n == 1 else fail("mana", m[0])
    return [{"add_mana": times({"of": "produced"}, n)}]


# ---- Something else instead ----

INSTEAD = (r"(?:(?P<much>twice|three times) as much of that mana instead"
           r"|(?:(?P<mana>\{\w\})|(?P<none>colorless mana)|mana of (?P<choice>a color of your choice|the chosen color)) instead of any other type(?P<one> and amount)?)")


def change(who, what, m):
    e = {} if who == "you" else {"who": who}
    if what != "any":
        e["what"] = what
    if m["much"]:
        return {"change_mana": {**e, "times": {"twice": 2, "three times": 3}[m["much"].lower()]}}
    if m["choice"] == "the chosen color":
        fail("tapped for mana", m[0])
    e["into"] = COLORS if m["choice"] else ["C"] if m["none"] else [m["mana"][1].upper()]
    if m["one"]:
        e["only_one"] = True
    return {"change_mana": e}


@statics.rule(r"if (?:(?P<who>you|a player|an opponent) taps? (?P<what>an? .+?)|(?P<it>an? .+?) is tapped) for (?P<n>mana|two or more mana), (?:it|that \w+) produces " + INSTEAD)
def s_produces(m, c, p):
    who, what = (WHO[m["who"]], m["what"]) if m["who"] else ("any", m["it"])
    e = change(who.lower(), tapped(what.lower()), m)
    if "two" in m["n"]:
        e["change_mana"]["at_least"] = 2
    return [e]


@statics.rule(r"if tapped for mana, (?P<all>\w+ produce \{\w\}(?:,? (?:and )?\w+ produce \{\w\})*) instead of any other type")
def s_twisted(m, c, p):
    out = []
    for land, mana in re.findall(r"(\w+) produce \{(\w)\}", m["all"]):
        out.append({"change_mana": {"who": "any", "what": exact_noun(land.lower(), c=c), "into": [mana.upper()]}})
    return out
