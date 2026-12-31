"""Power, toughness and life totals that are doubled: "double the power and
toughness of each creature you control until end of turn"."""
import re

from effects import PL, on_battlefield, rule
from phrases import fail, group, objects, player, value

TIMES = {"double": 2, "triple": 3}
STATS = r"(power and toughness|power|toughness)"
EACH = r"((?:each|all) .+?|creatures .+?)"


def multiplied(s, stats, how, c, whole):
    s = on_battlefield(s, c, whole)
    e = {"what": s, **{k: True for k in stats.lower().split(" and ")}}
    if how != 2:
        e["times"] = how
    return [{"multiply_pt": e}]


@rule(r"(double|triple) the " + STATS + r" of (.+?) until end of turn")
def r_double_of(m, c, p):
    return multiplied(whose(m[3], c), m[2], TIMES[m[1].lower()], c, m[0])


@rule(r"(double|triple) (.+?)(?:'s|s') " + STATS + r"( x times)? until end of turn(?: and (.+))?")
def r_double(m, c, p):
    if m[5]:
        fail("effect", m[0])
    s = objects("it", c) if m[2].lower() == "it" else whose(m[2], c)
    how = TIMES[m[1].lower()]
    if m[4]:
        how = {"power": [how, value("x", c)]}
        fail("X times", m[0])
    return multiplied(s, m[3], how, c, m[0])


@rule(r"(double|triple) its " + STATS + r" until end of turn")
def r_double_its(m, c, p):
    return multiplied(objects("it", c), m[2], TIMES[m[1].lower()], c, m[0])


def whose(t, c):
    if re.match(r"(?:creatures|permanents) ", t, re.I):
        return group(t, c)
    return objects(t, c)


@rule(r"double (your|(?:target player|target opponent|that player|(?:its|that \w+'s) controller|each player)'s) life total")
def r_double_life(m, c, p):
    who = "you" if m[1].lower() == "your" else player(m[1][:-2], c)
    if who == "each_player":
        fail("effect", m[0])
    e = {"amount": {"life_of": who}}
    if who != "you":
        e["who"] = who
    return [{"gain_life": e}]
