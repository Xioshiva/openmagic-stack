"""Battles: who protects them and what attacks them."""

import conditions
import phrases
import statics
import triggers
from conditions import at_least
from phrases import fail, known
from words import all_of, exact_noun

BATTLE = {"type": "battle"}


@conditions.rule(r"(you|an opponent) protects? (it|that battle)")
def c_protected(m, c):
    who = "you" if m[1] == "you" else "each_opponent"
    return {"matches": [known(m[2], c), {"protected_by": who}]}


@conditions.rule(r"(it|~|that creature)(?:'s| is) attacking a battle")
def c_attacking(m, c):
    return {"matches": [known(m[1], c), {"attacking_a": BATTLE}]}


@conditions.rule(r"(?:it|~) attacked a battle this turn")
def c_attacked(m, c):
    return at_least({"happened": {"attacks_a": {"what": "this", "permanent": BATTLE}}}, 1)


@triggers.rule(r"(.+?) attacks (a battle|a planeswalker)")
def e_attacks(m):
    f = triggers.subject(m[1])
    a = triggers.about(f, they="that_player")
    return triggers.event({"attacks_a": {"what": f, "permanent": {"type": m[2][2:]}}}, {**a, "event_word": "attacks"} if f == "this" else a)


@phrases.KINDS.append
def k_protected(what, c):
    if what == "planeswalker that player controls or battle that player protects":
        who = c.they or fail("target", what)
        return [{"permanent": {"any_of": [all_of([{"type": "planeswalker"}, {"controlled_by": who}]), {"protected_by": who}]}}]
    if what == "battle or opponent":
        return [{"permanent": BATTLE}, {"player": "opponent"}]
    return None


@phrases.GROUPS.append
def g_protected(t, c):
    if t == "each opponent and each battle they protect":
        c.it = c.moved = None
        return {"together": ["each_opponent", {"each": {"protected_by": "each_opponent"}}]}
    return None


@statics.rule(r"(?P<if>as long as .+?, )?for each (?P<what>creature you control(?: [^,]+)?|non-\w+ creature you control), "
              r"you may have that creature assign its combat damage as though it weren't blocked")
def s_through(m, c, p):
    r = {"affects": exact_noun(m["what"].lower(), c=c), "gives": [{"rule": "as_though_unblocked"}]}
    if m["if"]:
        r["if"] = conditions.condition(m["if"][len("as long as "):-2].lower(), c)
    return [{"static": r}]
