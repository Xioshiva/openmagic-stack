"""What it costs to attack and to block, and how many creatures can."""
import re

import costs
import effects as fx
import statics
from phrases import MANA, N, fail, number, value
from players import LASTS, clause, rules_for
from statics import rule as static
from words import exact_noun

MINE = r"you|you or planeswalkers you control|planeswalkers you control"
# Paying once for each creature needs no words in the definition.
THESE = (r"of those creatures|(?:\w+ )?creature they control that's (?:attacking|blocking)(?: (?:you|a planeswalker you control|it)(?: or a planeswalker you control)?)?|"
         r"(?:attacking|blocking) creature they control")
PRICE = (r"(?P<does>pays? (?P<mana>" + MANA + r")|pays? (?P<life>" + N + r") life|sacrifices? (?P<gone>[^,]+?)(?: of their choice)?|"
         r"returns? (?P<back>.+? you control) to its owner's hand)(?: for each (?P<each>[^,]+))?(?:, where x is (?P<x>[^\"]+))?")
WHO = r"(?:their controller|its controller|you|defending player) "


def toll(m, c):
    """What is paid for one creature, which is "that"."""
    if m["life"]:
        cost = [{"pay_life": number(m["life"])}]
    elif m["mana"]:
        cost = m["mana"]
    elif m["gone"]:
        cost = costs.short(costs.parse("sacrifice " + m["gone"], c))
    else:
        cost = costs.short(costs.parse("return " + m["back"] + " to its owner's hand", c))
    times = None
    if m["each"] and not re.fullmatch(THESE, m["each"], re.I):
        times = fx.count(m["each"], c)
    if m["mana"] and "{X}" in m["mana"].upper():
        if m["mana"].upper() != "{X}" or times:
            fail("cost", m[0])
        cost, times = "{1}", value(m["x"] or "x", c)
    elif m["x"]:
        fail("cost", m[0])
    return {"cost": cost, **({"times": times} if times is not None else {})}


def about(t, c):
    """Which creatures it is about. "It" is one of them from now on."""
    t = re.sub(r"^(?:each|all) ", "", t.lower())
    f = "this" if t == "~" else "host" if t in ("enchanted creature", "equipped creature") else exact_noun(t, c=c)
    c.it = "this" if f == "this" else "that"
    return f


def attack_toll(m, c):
    f = about(m["what"], c)
    e = toll(m, c)
    if f != {"type": "creature"}:
        e["by"] = f
    who = m["who"].lower()
    if "planeswalkers" in who:
        e["planeswalkers"] = True
    if not who.startswith("you"):
        e["player"] = False
    return e


@static(r"(?P<what>[^\"]*?creatures?(?: with [^\"]+?)?) can't attack (?P<who>" + MINE + r") unless " + WHO + PRICE)
def s_attack_you(m, c, p):
    return [{"attack_cost": attack_toll(m, c)}]


@fx.rule(r"(?P<time>until your next turn|this turn|until end of turn), (?P<what>[^\"]*?creatures) can't attack(?: (?P<who>" + MINE + r"))? unless their controller " + PRICE)
def r_attack(m, c, p):
    until = LASTS[m["time"].lower()]
    if m["who"]:
        e, who = attack_toll(m, c), "you"
    else:
        f = about(m["what"], c)
        e, who = {**toll(m, c), "planeswalkers": True, "battles": True}, "each_player"
        if f != {"type": "creature"}:
            e["by"] = f
    c.it = None
    return rules_for([(who, [{"attack_cost": e}], None)], until=until)


@fx.rule(r"(?P<time>until your next turn|this turn|until end of turn), creatures can't block unless their controller " + PRICE)
def r_block(m, c, p):
    c.it = "that"
    e = toll(m, c)
    c.it = None
    return rules_for([("each_player", [{"block_cost": e}], None)], until=LASTS[m["time"].lower()])


@static(r"(?P<what>~|[^\"]*?creatures?(?: with [^\"]+?)?) can't (?P<how>attack|block|attack or block)(?: (?P<whom>creatures [^\"]+?))? unless " + WHO + PRICE)
def s_pays(m, c, p):
    f = about(m["what"], c)
    e, gives = toll(m, c), []
    if "attack" in m["how"].lower():
        gives.append({"combat": {"attack_cost": e}})
    if "block" in m["how"].lower():
        gives.append({"combat": {"block_cost": {**e, **({"what": exact_noun(m["whom"].lower(), c=c)} if m["whom"] else {})}}})
    if m["whom"] and len(gives) > 1:
        fail("line", m[0])
    return [{"static": {"affects": f, "gives": gives}}]


@static(r"enchanted creature can't be blocked unless defending player " + PRICE)
def s_blocked_pays(m, c, p):
    c.it = "that"
    return [{"static": {"affects": {"type": "creature"}, "gives": [{"combat": {"block_cost": {**toll(m, c), "what": "host"}}}]}}]


# ---- How many ----

@static(r"no more than (" + N + r") creatures? can (attack|block)(?: (you|~))? each combat")
def s_no_more(m, c, p):
    n, whom = number(m[1]), (m[3] or "").lower()
    if whom and m[2].lower() == "block":
        fail("line", m[0])
    if whom == "~":
        return [{"static": {"affects": "this", "gives": [{"combat": {"max_attackers": n}}]}}]
    if whom:
        return [{"rules_for": {"rules": [{"max_attackers": n}]}}]
    return [{"rules_for": {"who": "each_player", "rules": [{"attacks_with_at_most" if m[2].lower() == "attack" else "blocks_in_all": n}]}}]


@fx.rule(r"(each opponent|that player|defending player|they) can't block with more than (" + N + r") creatures? this combat")
def r_blocks_with(m, c, p):
    from players import who_is
    return rules_for([(who_is(m[1], c), [{"blocks_with_at_most": number(m[2])}], None)], until="end_of_combat")
