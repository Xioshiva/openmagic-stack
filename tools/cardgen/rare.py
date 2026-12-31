"""Keywords and words of a single set or block: splice, waterbend, firebending, expend, detain, licids."""
import re

import conditions
import costs
import effects as fx
import keywords
import phrases
from conditions import at_least
from doing import act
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


@fx.rule(r"detain (.+)")
def r_detain(m, c, p):
    s = fx.on_battlefield(fx.objects(m[1], c), c, m[0])
    c.it = s
    return [act("detain", s)]


@fx.rule(r"end the (turn|combat phase)")
def r_end(m, c, p):
    return [{"end": m[1].lower().split()[0]}]


@fx.rule(r"the player whose turn it is may end the turn")
def r_may_end(m, c, p):
    return [{"may": {"who": {"players_who": ["each_player", {"turn_of": "whom"}]}, "do": [{"end": "turn"}]}}]


@fx.rule(r"~ is an aura on (target creature) until (" + MANA + ") is paid")
def r_licid(m, c, p):
    gives = ["lose_this_ability", {"set_types": ["enchantment"]}, {"add_subtype": "Aura"}, {"enchants": {"type": "creature"}}]
    return [{"modify": {"what": "this", "gives": gives, "until": {"until_paid": check_mana(m[2].upper())}}},
            {"attach": {"what": "this", "to": fx.objects(m[1], c)}}]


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


@trigger(r"(you|an opponent|a player) faces? a dilemma")
def t_dilemma(m):
    who = {"you": "you", "an opponent": "opponent", "a player": "each_player"}[m[1]]
    return event({"does": {"who": who, "word": DILEMMA}}, {"it": "this"})


DILEMMA = "faces a dilemma"
FACED = {"happened": {"does": {"who": "you", "word": DILEMMA}}}


@conditions.rule(r"you(?:'ve)? faced a dilemma this turn")
def c_dilemma(m, c):
    return at_least(FACED, 1)


@phrases.NUMBERS.append
def dilemmas(t, c):
    return FACED if re.fullmatch(r"dilemmas? you've faced this turn", t) else None


@trigger(r"you cast a spell using teamwork")
def t_teamwork(m):
    return event({"casts_spell": {"what": {"paid": "teamwork"}}}, {"it": "that", "about_spell": True})


@fx.rule(r"unattach (?:all equipment from (.+)|(~|it|enchanted equipment|that equipment))")
def r_unattach(m, c, p):
    if m[2]:
        s = fx.on_battlefield(fx.objects(m[2], c), c, m[0])
        if isinstance(s, dict) and "Equipment" not in str(c.targets[s["target"]]["what"]):
            s = "picked"  # "You may attach an Equipment you control to that creature. If you do, unattach it ..."
        return [{"unattach": s}]
    return [{"unattach": {"each": {"all": [{"subtype": "Equipment"}, {"attached_to": fx.objects(m[1], c)}]}}}]
