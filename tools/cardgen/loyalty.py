"""Loyalty abilities (rule 606): when and how often they can be activated, and
what copies them."""
import re

import effects as fx
import phrases
from conditions import rule as when
from phrases import exact_noun, fail
from players import SUBJECT, TIME, at_time, clause, who_is
from statics import rule as static

OFTEN = {"called": "loyalty"}
AT_ANY_TIME = r"(?: on any player's turn)? any time you could cast an instant"


def whose(t, c):
    """Which permanents these are the abilities of."""
    return "this" if t in ("~", "its", "~'s") else exact_noun(t, c=c)


@static(r"you may activate (?:the )?(?:loyalty abilities of (?P<of>.+?)|(?P<its>its|~'s) loyalty abilities)" + AT_ANY_TIME)
def s_any_time(m, c, p):
    return [{"rules_for": {"rules": [{"activates_as_instant": {**OFTEN, "of": whose((m["of"] or "~").lower(), c)}}]}}]


@fx.rule(r"you may activate (?:the )?loyalty abilities of (?P<of>.+?)" + AT_ANY_TIME + r" until end of turn")
def r_any_time(m, c, p):
    return [{"rules_for": {"rules": [{"activates_as_instant": {**OFTEN, "of": whose(m["of"].lower(), c)}}], "until": "end_of_turn"}}]


@fx.rule(r"you may activate the loyalty abilities of (?P<of>.+?) twice this turn rather than only once")
def r_twice(m, c, p):
    return [{"modify": {"what": {"each": whose(m["of"].lower(), c)}, "gives": [{"rule": "loyalty_twice"}]}}]


@fx.rule(r"for each (?P<of>planeswalker .+?), you may activate one of its loyalty abilities once this turn as though none of its loyalty abilities have been activated this turn")
def r_once_more(m, c, p):
    return [{"modify": {"what": {"each": whose(m["of"].lower(), c)}, "gives": [{"more_loyalty": 1}]}}]


@static(r"(?:planeswalkers' )?loyalty abilities you activate cost an additional \[\+(\d+)\] to activate")
def s_costs_more(m, c, p):
    return [{"change_cost": {"abilities": {"type": "planeswalker"}, **OFTEN, "plus": [{"loyalty": int(m[1])}]}}]


@clause(SUBJECT + r" can't activate (?:planeswalkers' )?loyalty abilities" + TIME)
def p_none(m, c):
    return who_is(m[1], c), [{"cant_activate": OFTEN}], at_time(m["time"])


@clause(SUBJECT + r" can't activate abilities that aren't mana abilities or loyalty abilities" + TIME)
def p_only_loyalty(m, c):
    return who_is(m[1], c), [{"cant_activate": {"cards": True, "except_called": "loyalty"}}], at_time(m["time"])


@when(r"you(?P<not> didn't activate|'ve activated| activated) a loyalty ability(?: of a planeswalker)? this turn")
def c_activated(m, c):
    did = {"at_least": [phrases.happened({"activates": OFTEN}), 1]}
    return {"not": did} if "didn't" in m["not"] else did


@when(r"you removed (\w+) or more loyalty counters to activate it")
def c_removed(m, c):
    return {"at_least": [{"removed_for": "that"}, fx.number(m[1]) or fail("condition", m[0])]}


@fx.SENTENCES.append
def copies(t, c, p, before):
    """ "Copy the next loyalty ability you activate this turn when you activate it", "When you next cast
    an instant spell, cast a sorcery spell, or activate a loyalty ability this turn, copy that spell or
    ability twice" """
    m = re.fullmatch(r"copy the next loyalty ability you activate this turn when you activate it", t, re.I)
    if m:
        whens, times = {"activates": OFTEN}, 1
    else:
        m = re.fullmatch(r"when you next cast an instant spell, cast a sorcery spell, or activate a loyalty ability this turn, copy that spell or ability( twice)?", t, re.I)
        if not m:
            return None
        whens = {"any_of": [{"casts_spell": {"what": {"any_of": [{"type": "instant"}, {"type": "sorcery"}]}}}, {"activates": OFTEN}]}
        times = 2 if m[1] else 1
    copy = {"what": "that", **({"count": times} if times != 1 else {}), "new_targets": False}
    return [{"later": {"when": whens, "until": "end_of_turn", "do": [{"copy_spell": copy}]}}]
