""" "For each player, choose friend or foe." The friends are the players that
were chosen, and the foes are the others."""
import re

import theirs
from effects import rule

FRIENDS = {"are_among": ["whom", "chosen_player"]}


def tidy(t):
    t = re.sub(r"\bthe first player\b", "that player", re.sub(r"\bThe first player\b", "That player", t))
    return re.sub(r"\bEach (friend|foe) ", r"Each player who is a \1 ", re.sub(r"\bto each (friend|foe) ", r"to each player who is a \1 ", t))


@rule(r"for each player, choose friend or foe")
def r_friends(m, c, p):
    return [{"choose": {"what": {"player": "each_player"}, "count": 0, "or_more": True}}]


@theirs.PEOPLE_RULES.append
def friends(t, c):
    m = re.fullmatch(r"(?:each )?player who is a (friend|foe)", t)
    if m:
        return {"players_who": ["each_player", FRIENDS if m[1] == "friend" else {"not": FRIENDS}]}
    return None
