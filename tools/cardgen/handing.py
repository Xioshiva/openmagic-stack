"""Permanents that change hands: "target opponent gains control of target
permanent you control", "each player gains control of all creatures they own"."""
import re

import effects as fx
from effects import PL, objects
from phrases import fail, player
from picking import an_opponent
from words import all_of, exact_noun


@fx.rule(r"(an opponent|another player|" + PL + r")(?: of your choice)? gains? control of (?P<what>.+?)(?P<until> until end of turn)?")
def r_gives(m, c, p):
    who, what, first = m[1].lower(), m["what"], []
    if who == "you":
        fail("modification", m[0])
    e = {}
    mine = re.fullmatch(r"(?:all|each) (.+?) they (own|own but don't control)", what)
    if mine and who in ("each player", "each opponent"):
        f = exact_noun(mine[1], c=c)
        e["what"] = {"each": f if who == "each player" else all_of([f, {"owner": "opponent"}])}
    else:
        if who in ("an opponent", "another player"):
            to, first = an_opponent(c)
        else:
            to = player(m[1], c)
        if to in ("each_player", "each_opponent"):
            fail("modification", m[0])
        e["what"], e["to"] = objects(what, c), to
    if m["until"]:
        e["until"] = "end_of_turn"
    return [*first, {"give_control": e}]
