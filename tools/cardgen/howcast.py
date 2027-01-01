"""How a spell was cast and what mana paid for it: "if {W} was spent to cast
this spell", "if no mana was spent to cast it", "if it was foretold"."""
import re

import triggers
from conditions import at_least, both, compare, itself, none, plus, quantity, rule
from phrases import MANA, N, NUMBERS, fail, known, value
from triggers import event
from triggers import rule as trigger
from words import COLORS, all_of, any_of, number

# "it" is the spell that was cast, or the card that this is written on.
IT = r"(?P<it>it|~|this spell|that spell|them)"


def paid_for(m, c):
    """None if it is about this card, otherwise the spell on the stack."""
    t = m["it"]
    if t in ("~", "this spell") or t == "it" and c.it in (None, "this") and not (c.about_spell and c.event == "that"):
        return None
    if c.about_spell and c.event == "that" and t in ("it", "that spell") and c.it in ("that", "this", None):
        return "that"
    if t == "them":
        # "Other creatures you control enter with ... for each mana from a Treasure spent to cast them."
        return "that" if c.it == "that" else fail("unclear", m[0])
    return known(t, c)


def spent(what, m, c):
    on = paid_for(m, c)
    if what is None:
        return "mana_spent" if on is None else {"mana_spent_on": on}
    return {"spent_of": {"what": what, **({"on": on} if on else {})}}


@rule(r"(?:at least )?(?P<n>" + N + r")(?P<more> or more)? mana was spent to cast " + IT + r"|(?P<no>no) mana was spent to cast (?P<that>it|~|that spell|this spell)")
def c_mana_spent(m, c):
    if m["no"]:
        m = re.fullmatch(IT, m["that"])
        return none(at_least(spent(None, m, c), 1))
    if "least" not in m[0] and not m["more"]:
        fail("condition", m[0])
    return at_least(spent(None, m, c), number(m["n"]))


@rule(r"(?P<mana>(?:\{[wubrgcs]\})+) was spent to cast " + IT)
def c_kind_spent(m, c):
    syms = re.findall(r"\{(\w)\}", m["mana"].upper())
    return both(*(at_least(spent({"S": "snow"}.get(x, x), m, c), syms.count(x)) for x in sorted(set(syms), key=syms.index)))


@rule(r"(?:at least )?(?P<n>" + N + r")(?: or more)? (?P<color>white|blue|black|red|green|colorless) mana was spent to cast " + IT)
def c_color_spent(m, c):
    if "least" not in m[0] and "more" not in m[0]:
        fail("condition", m[0])
    v = spent({**COLORS, "colorless": "C"}[m["color"]], m, c)
    v["spent_of"]["word"] = True  # And no mana symbol, for effects that change words.
    return at_least(v, number(m["n"]))


@rule(r"no colored mana was spent to cast " + IT)
def c_colorless(m, c):
    return none({"any_of": [at_least(spent(x, m, c), 1) for x in "WUBRG"]})


@rule(r"(?P<no>\{[wubrgcs]\}) wasn't spent to cast " + IT)
def c_not_spent(m, c):
    w = m["no"][1].upper()
    return none(at_least(spent({"S": "snow"}.get(w, w), m, c), 1))


@rule(r"at least (?P<n>" + N + r") mana of the same color was spent to cast " + IT)
def c_same_color(m, c):
    return {"any_of": [at_least(spent(x, m, c), number(m["n"])) for x in "WUBRG"]}


@rule(r"(?P<n>" + N + r") or more colors of mana were spent to cast " + IT)
def c_colors_spent(m, c):
    if paid_for(m, c) is not None:
        fail("condition", m[0])
    return at_least("colors_spent", number(m["n"]))


@rule(r"(?:the (\{.+\})|that) cost was(n't)? paid")
def c_other_cost(m, c):
    """The other cost of "You may pay {1}{B} rather than pay this spell's mana cost"."""
    itself(c, "~")
    if not m[1] and "other cost" not in str(c.acts):
        fail("condition", m[0])
    r = {"cast_as": "other cost"}
    return none(r) if m[2] else r


@rule(r"(it|that creature|that spell) was (?:cast for its (warp) cost|(kicked))")
def c_was_warped(m, c):
    if c.it in (None, "this") and not c.about_spell:
        fail("unclear", m[0])
    return {"matches": [known(m[1], c), {"cast_as": "warp"} if m[2] else {"paid": "kicker"}]}


SOURCE = {"a treasure": "treasure", "treasures": "treasure", "creatures": "creature", "a creature": "creature", "snow sources": "snow",
          "a cave": "cave", "a desert": "desert", "an artifact": "artifact", "an artifact source": "artifact"}
FROM_A = "|".join(sorted(SOURCE, key=len, reverse=True))
THIS_ABILITY = r" (?:was|were) spent to activate this ability"


@rule(r"mana from (?P<of>" + FROM_A + r")" + THIS_ABILITY)
def c_from_ability(m, c):
    return at_least({"spent_of": {"what": SOURCE[m["of"]]}}, 1)


@rule(r"exactly (?P<n>" + N + r") colors of mana" + THIS_ABILITY)
def c_colors_ability(m, c):
    n = number(m["n"])
    return {"all": [at_least("colors_spent", n), none(at_least("colors_spent", n + 1))]}


@rule(r"(?:(?P<n>" + N + r") or more )?mana from (?P<of>" + FROM_A + r") was spent to cast " + IT)
def c_from(m, c):
    return at_least(spent(SOURCE[m["of"]], m, c), number(m["n"] or "one"))


@rule(r"the amount of mana spent to cast " + IT + r" (?:is|was) (less|greater) than its mana value")
def c_paid_less(m, c):
    on = paid_for(m, c)
    a, b = spent(None, m, c), {"mana_value_of": on or "this"}
    return at_least(b, plus(a, 1)) if m[2] == "less" else at_least(a, plus(b, 1))


def n_spent(t, c):
    m = re.fullmatch(r"(?:the amount of )?mana spent to cast " + IT, t)
    if m:
        return spent(None, m, c)
    m = re.fullmatch(r"(?:the amount of )?mana from (?P<of>" + FROM_A + r") (?:that was )?spent to cast " + IT, t)
    if m:
        return spent(SOURCE[m["of"]], m, c)
    m = re.fullmatch(r"(?:the amount of )?(?P<color>\{[wubrgcs]\}|white mana|blue mana|black mana|red mana|green mana) (?:that was )?spent to cast " + IT, t)
    if m:
        w = m["color"].strip("{}").upper()
        return spent({"S": "snow"}.get(w, w) if len(w) == 1 else COLORS[w.lower().split()[0]], m, c)
    return None


NUMBERS.append(n_spent)


# What a cost is called on the cards, and as a way to cast.
WAYS = {"warp": "warp", "sneak": "sneak", "mayhem": "mayhem", "freerunning": "freerunning", "web-slinging": "web-slinging", "ninjutsu": "ninjutsu"}


@rule(r"(?:its|~'s|this spell's|his|her|their|this creature's) (warp|sneak|mayhem|freerunning) cost was(n't)? paid( this turn)?|"
      r"(?:it|~|they|he|she) (?:was|were) cast (?:for its (warp) cost|using (web-slinging|mayhem|sneak|warp|freerunning))")
def c_way(m, c):
    if c.it not in (None, "this"):
        fail("unclear", m[0])
    r = {"cast_as": WAYS[m[1] or m[4] or m[5]]}
    if m[3]:
        # The card remembers how it was cast, but not when.
        r = {"all": [r, {"matches": ["this", {"this_turn": {"enters": "any"}}]}]}
    return none(r) if m[2] else r


@rule(r"(?:it|~|this spell) was(n't)? foretold")
def c_foretold(m, c):
    itself(c, m[0])
    return none({"cast_as": "foretell"}) if m[1] else {"cast_as": "foretell"}


@rule(r"it(?:'s| is) (bargained|kicked)")
def c_will_be(m, c):
    itself(c, m[0].replace("it", "~", 1))
    return "kicked" if m[1] == "kicked" else {"paid": "bargain"}


FROM = r"(a graveyard|your graveyard|exile|your hand|your library)"


def entered(place):
    """What entered from there, as a filter."""
    where = {"moves": {"what": {"owner": "you"} if "your" in place else "any", "from": place.split()[-1], "to": "battlefield"}}
    return {"this_turn": where}


@trigger(r"(.+?) enters from (anywhere other than )?" + FROM + "(?: or (exile))?")
def t_enters_from(m):
    f = triggers.subject(m[1])
    places = [entered(z) for z in (m[3], m[4]) if z]
    from_there = any_of(places)
    return event({"enters": all_of([f, {"not": from_there} if m[2] else from_there])}, triggers.about(f, "enters"))


@rule(r"(?:(?P<some>one or more of them|they)|it|that creature|that permanent) entered (?:or (?:was|were) cast )?from " + FROM
      + r"(?: or (?:you cast it|was cast|were cast|it was cast) from (?P<other>a graveyard|your graveyard|exile|your hand|your library))?")
def c_came_from(m, c):
    """For what caused the trigger. "They" are all of the creatures that entered together."""
    if c.event not in ("this", "that") or m["some"]:
        fail("unclear", m[0])
    zone = m[2].split()[-1]
    f = entered(m[2])
    if m["other"] or "cast from" in m[0]:
        yours = [{"owner": "you"}] if "your" in (m["other"] or m[2]) else []
        yours += [{"controller": "you"}] if "you cast" in m[0] else []
        f = {"any_of": [f, {"all": [{"cast_from": [zone]}, *yours]} if yours else {"cast_from": [zone]}]}
    return {"matches": [c.event, f]}
