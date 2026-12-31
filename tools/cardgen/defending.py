"""The defending player, where no trigger says who that is: "~ can't be blocked
as long as defending player controls an artifact", "as long as ~ is attacking,
it gets +1/+0 for each creature defending player controls"."""
import re

import conditions
import fighting
from conditions import condition
from phrases import all_of, exact_noun, fail

# Only creatures of the defending player block (rule 509.1a), so this is about
# the player who controls the blocking creature.
UNBLOCKED = re.compile(r"(~|enchanted creature|equipped creature|(?:each )?(?:[a-z ]+ )?creatures? you control) can't be blocked(?: by (creatures? .+?))? (as long as|if|unless) defending player (?!pays )(.+)", re.I)


BOTH = re.compile(r"~ and (enchanted creature|equipped creature|(?:other )?[a-z ]*you control) (?:each )?((?:get|have) .+)", re.I)


def both(conv, t):
    """ "~ and enchanted creature each get +1/+1 ...": one ability, so that nothing gets it twice."""
    m = BOTH.fullmatch(t)
    if not m:
        return None
    who = m[1].lower()
    f = fighting.OWN.get(who) or exact_noun(who)
    out = conv.static("Creatures you control " + m[2])
    for a in out:
        a["static"]["affects"] = {"any_of": ["this", f]}
    return out


def line(conv, t):
    """Static abilities, or None."""
    out = both(conv, t)
    if out:
        return out
    m = UNBLOCKED.fullmatch(t)
    if not m or '"' in t:
        return None
    c = conv.ctx(it=None)
    who = m[1].lower()
    f = fighting.OWN.get(who) or exact_noun(re.sub(r"^each ", "", who), c=c)
    c.they = "whom"
    cond = condition("that player " + m[4], c)
    if m[3].lower() == "unless":
        cond = conditions.none(cond)
    theirs = {"controlled_by": {"players_who": ["each_player", cond]}}
    by = all_of([exact_noun(m[2].lower(), c=c), theirs]) if m[2] else theirs
    if c.targets or c.has_x:
        fail("line", t)
    return [{"static": {"affects": f, "gives": [{"blocked_only_by": {"not": by}}]}}]
