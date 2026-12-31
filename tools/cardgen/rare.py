"""Keywords and words of a single set or block: splice, waterbend, firebending, expend."""
import re

import conditions
import costs
import effects as fx
import keywords
from conditions import at_least
from phrases import MANA, check_mana
from triggers import event
from triggers import rule as trigger
from words import NAMED, exact_noun


@costs.part(r"waterbend (" + MANA + ")")
def p_waterbend(m, c):
    return {"waterbend": check_mana(m[1].upper())}


@trigger(r"(you|an opponent|a player) expends? (\d+)")
def t_expend(m):
    who = {"you": "you", "an opponent": "opponent", "a player": "each_player"}[m[1]]
    return event({"does": {"who": who, "word": f"expends {m[2]}"}}, {"it": "this" if who == "you" else None})


BENDING = ("waterbend", "earthbend", "firebend", "airbend")


@trigger(r"you waterbend, earthbend, firebend, or airbend")
def t_bend(m):
    does = [{"does": {"who": "you", "word": w + "s"}} for w in BENDING]
    return event({"any_of": does}, {"it": None})


@conditions.rule(r"you've done all four this turn")
def c_all_four(m, c):
    return {"all": [at_least({"happened": {"does": {"who": "you", "word": w + "s"}}}, 1) for w in BENDING]}


@keywords.expanded(r"splice onto (.+?)" + keywords.COST)
def x_splice(self, m, d):
    d["keywords"].append({"splice": {"cost": keywords.cost_of(m, 2), "filter": exact_noun(m[1])}})


def with_value(text, c):
    """ "Firebending X, where X is this creature's power" """
    m = re.fullmatch(r"([a-z ]+) x, where x is ([^\"]+)", text.lower())
    e = m and NAMED.get(m[1])
    if not e or e.get("takes") != ["number"]:
        return None
    return {e["name"]: fx.value(m[2], c)}


@conditions.rule(r"(you|an opponent) controls? enchanted (?:creature|permanent|land|artifact)")
def c_host_controller(m, c):
    return {"matches": ["host", {"controller": m[1].split()[-1]}]}
