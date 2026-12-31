"""Extra turns, and what is different during them."""
import re

import conditions
import statics
import effects as fx
import players
from phrases import fail

END = {"step_begins": {"step": "end", "whose": "any"}}


def begins(t, c, p):
    """What happens as that turn begins, so that it is true for the whole turn."""
    m = re.fullmatch(r"at the beginning of that turn's end step, (you lose the game)", t, re.I)
    if m:
        return fx.later(END, fx.one(m[1], c, p))
    if re.fullmatch(r"skip the untap step of that turn", t, re.I):
        return [{"skip_step": {"who": "you", "step": "untap"}}]
    m = re.fullmatch(r"during that turn, ([^,]+)", t, re.I)
    if m:
        return players.rules_for(players.read(m[1], c), until="end_of_turn")
    return None


@fx.SENTENCES.append
def that_turn(t, c, p, before):
    """ "Take an extra turn after this one. During that turn, damage can't be prevented." """
    e = before[-1] if before else None
    if not isinstance(e, dict) or not set(e) & {"extra_turn", "extra_turn_with"}:
        return None
    more = begins(t, c, p)
    if more is None:
        return None
    if "extra_turn" in e:
        who = e.pop("extra_turn")
        e["extra_turn_with"] = {**({"who": who} if who != "you" else {}), "begins": []}
    if "who" in e["extra_turn_with"]:
        fail("extra turn", t)
    e["extra_turn_with"]["begins"] += more
    return []


WHO = {"an opponent": "each_opponent", "a player": "each_player", "you": "you"}


@statics.rule(r"if (an opponent|a player|you) would begin an extra turn, (?:that player skips|skip) that turn instead")
def s_no_extra_turns(m, c, p):
    return players.rules_for([(WHO[m[1].lower()], ["skips_extra_turns"], None)])


@statics.rule(r"~ can't (attack|block|attack or block) during extra turns")
def s_not_in_extra_turns(m, c, p):
    gives = [{"rule": "cant_" + k} for k in m[1].lower().split(" or ")]
    return [{"static": {"affects": "this", "gives": gives, "if": "extra_turn"}}]


@conditions.rule(r"it's an extra turn")
def c_extra_turn(m, c):
    return "extra_turn"
