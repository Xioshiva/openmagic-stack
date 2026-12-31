"""Costs that are rarer than those in costs.py: any number of things, beholding,
putting cards somewhere."""
import re

import conditions
from costs import counted, how_many, noun, one, part, yours
from phrases import KIND, N, fail
from words import all_of, counter_kind, exact_noun

LIFE = {"life_of": "you"}


@part(r"sacrifice (any number of|one or more)( other)? (.+)")
def p_sacrifice_any(m, c):
    what = re.sub(r" and/or ", " or ", yours(m[3]))
    return some(m[1], {"sacrifice": {"what": noun(what, m[2] or "", c=c), "count": "x"}})


def some(word, cost):
    """X is the number that the player likes."""
    return [cost, "nonzero_x"] if word.lower() == "one or more" else cost


@part(r"exile (any number of|one or more)( other)? (cards?|.+? cards?) from your (graveyard|hand)")
def p_exile_any(m, c):
    f = exact_noun(m[3], m[4].lower(), c=c)
    e = {"count": "x"} if f == "any" else {"what": f, "count": "x"}
    if m[4].lower() == "hand":
        e["from"] = "hand"
    return some(m[1], {"exile": e})


@part(r"tap (any number of|one or more)( other)? untapped (.+?) you control")
def p_tap_any(m, c):
    return some(m[1], {"tap_others": {"what": noun(m[3], m[2] or "", c=c), "count": "x"}})


@part(r"sacrifice all (.+?) you control")
def p_sacrifice_all(m, c):
    f = noun(m[1], c=c)
    return {"sacrifice": {"what": f, "count": {"count": all_of([f, {"controller": "you"}])}}}


@part(r"remove one or more(?: (?!counter)" + KIND + r")? counters from (~|among (.+? you control))")
def p_remove_some(m, c):
    e = {"kind": counter_kind(m[1], m[0])} if m[1] else fail("cost", m[0])
    e["count"] = "x"
    c.counters = True
    if m[2] != "~":
        e["from"] = noun(yours(m[3]), c=c)
    return [{"remove_counters": e}, "nonzero_x"]


@part(r"put (" + N + r") " + KIND + r" counters? on (an?|another) (.+? you control)")
def p_counters_on(m, c):
    f = noun(yours(m[4]), m[3], c=c)
    return {"add_counters": {**counted({"kind": counter_kind(m[2], m[0])}, how_many(m[1], c)), "on": f}}


@part(r"reveal your hand")
def p_reveal_hand(m, c):
    return "reveal_hand"


@part(r"reveal (" + N + r"|X) (.*?cards?) in your hand")
def p_reveal_in(m, c):
    return one(f"reveal {m[1]} {m[2]} from your hand", c)


@part(r"reveal ~ from your hand")
def p_reveal_this(m, c):
    return "reveal_this"


@part(r"pay half your life(, rounded (up|down))?")
def p_half(m, c):
    return {"pay_life": {"half": {"of": LIFE, **({} if m[2] == "down" else {"rounded_up": True})}}}


@part(r"pay any amount of life")
def p_any_life(m, c):
    return {"pay_life": "x"}


@part(r"pay (any amount of|one or more) (mana|\{[WUBRGCE]\})")
def p_any_mana(m, c):
    what = m[2].upper()
    if what == "{E}":
        c.energy = True
        return some(m[1], {"pay_counters": {"kind": "energy", "count": "x"}})
    if what != "MANA":
        fail("cost", m[0])
    return some(m[1], {"mana": "{X}"})


@part(r"(tap|sacrifice) enchanted (creature|land|artifact|permanent)")
def p_host(m, c):
    return {"tap_others" if m[1].lower() == "tap" else "sacrifice": {"what": {"has_attached": "this"}}}


@part(r"exile the top (?:(" + N + r") )?((?:\w+ )?cards?) of your graveyard")
def p_exile_top(m, c):
    f = exact_noun(m[2], "graveyard", c=c)
    e = {} if f == "any" else {"what": f}
    return {"exile": {**counted(e, how_many(m[1] or "a", c)), "top": True}}


@part(r"put (" + N + r") (.*?cards?) from your hand on top of your library")
def p_on_top(m, c):
    f = exact_noun(m[2], "hand", c=c)
    return {"put": {**counted({} if f == "any" else {"what": f}, how_many(m[1], c)), "from": "hand", "to": "library"}}


@part(r"put (" + N + r") (.*?cards?) from your graveyard on the bottom of your library")
def p_on_bottom(m, c):
    f = exact_noun(m[2], "graveyard", c=c)
    return {"put": {**counted({} if f == "any" else {"what": f}, how_many(m[1], c)), "from": "graveyard", "to": "library", "bottom": True}}


@part(r"put ~ from your graveyard on the bottom of your library")
def p_this_on_bottom(m, c):
    return "this_to_bottom"


@part(r"put (" + N + r") cards? (?:an opponent owns|your opponents own) from exile into (?:that player's graveyard|their owners?'? graveyards?)")
def p_process(m, c):
    return {"put": {**counted({"what": {"owner": "opponent"}}, how_many(m[1], c)), "from": "exile", "to": "graveyard", "anyones": True}}


@part(r"behold (an?|" + N + r") (.+?)( exiling it)?")
def p_behold(m, c):
    return {"behold": {**counted({"what": exact_noun(m[2], "hand", c=c)}, how_many(m[1], c)), **({"exile": True} if m[3] else {})}}


@part(r"discard (an?|another|" + N + r") (cards?) named ~")
def p_discard_namesake(m, c):
    return {"discard": counted({"what": exact_noun("card named ~", "hand", c=c)}, how_many(m[1], c))}


@conditions.rule(r"an? .+ was beheld")
def c_beheld(m, c):
    return {"paid": "additional"}


@part(r"untap (" + N + r") tapped (.+?) you control")
def p_untap(m, c):
    return {"untap_others": counted({"what": noun(m[2], c=c)}, how_many(m[1], c))}
