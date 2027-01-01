"""Auras on players: "Whenever enchanted player is attacked", "Each opponent
attacking that player does the same"."""
import json
import re

import phrases
import theirs
import triggers
import words
from effects import one, rule as effect
from events import ACTIVE, MORE
from phrases import fail
from triggers import AT, event, plain, rule, steps_rule
from words import exact_noun

SAME = re.compile(r"(?P<do>[^.\n]+)\. Each opponent attacking that player does the same\.")
ON = {"are_among": ["that_player", "enchanted_player"]}
VERBS = {"create": "creates", "draw": "draws", "gain": "gains", "untap": "untaps", "put": "puts"}


def the_same(m):
    """ "Create a Gold token. Each opponent attacking that player does the same." """
    do = re.sub(r"^you ", "", m["do"], flags=re.I)
    verb, rest = do.split(" ", 1)
    if verb.lower() not in VERBS or re.search(r"\byour?\b", rest):
        return m[0]
    return f"{m['do']}. Each opponent attacking that player {VERBS[verb.lower()]} {rest}."


def tidy(t):
    if not re.search(r"^Enchant (?:player|opponent)\b", t, re.M):
        return t
    t = t.replace("nchanted opponent", "nchanted player")
    return re.sub(r"(?<=Whenever enchanted player is attacked, ).+", lambda m: SAME.sub(the_same, m[0]), t)


# ---- When ----

def on_this_player(got):
    """The same events, but only for the enchanted player."""
    out = []
    for e, a in got:
        if a.get("they") != "that_player" or "while" in e:
            fail("trigger", "enchanted player")
        # Still "that player" when the Aura is on somebody else by then.
        out.append(({**e, "while": ON}, a))
    return out


@rule(r"enchanted player is attacked")
def e_attacked(m):
    # Once, no matter how many creatures attack them.
    w = {"what": {"type": "creature"}, "whom": "any"}
    return on_this_player([event({"attacks_player": w}, {"it": None, "they": "that_player", "amount": True}, **MORE)])


@rule(r"(you|a player) attacks? enchanted player(?: with one or more creatures)?")
def e_attack(m):
    f = {"type": "creature"} if m[1] == "a player" else exact_noun("creature you control")
    return on_this_player([event({"attacks_player": {"what": f, "whom": "any"}}, {"it": None, "they": "that_player", "amount": True}, **MORE)])


@rule(r"you attack enchanted player or a planeswalker they control or when they attack you or a planeswalker you control")
def e_truce(m):
    w = {"what": exact_noun("creature you control"), "whom": "any", "planeswalkers": True}
    their = {"attack_with": {"who": "any", "what": {"attacking_near": "you"}}}
    about = {"it": None, "they": "enchanted_player"}
    return [*on_this_player([event({"attacks_player": w}, {"it": None, "they": "that_player"}, **MORE)]),
            event(their, about, **{"while": {"turn_of": "enchanted_player"}})]


@rule(r"enchanted player ((?!is attacked).+)")
def e_does(m):
    if m[1] == "loses the game":
        return on_this_player([event({"loses_game": "any"}, {"it": None, "they": "that_player"})])
    return on_this_player(plain("a player " + m[1]))


@rule(r"(.+) (attacks|deals (?:combat )?damage to) enchanted player")
def e_done_to(m):
    if m[1] in ("you", "a player"):
        fail("trigger", m[0])
    return on_this_player(plain(f"{m[1]} {m[2]} a player"))


@steps_rule
def s_theirs(low):
    m = re.fullmatch(r"the beginning of (?:(each of )?enchanted player's (first )?(.+?)s?( each turn)?|combat on enchanted player's turn)", low)
    if not m:
        return None
    name = m[3] or "combat"
    if name not in triggers.STEP or bool(m[2]) != bool(m[4]):
        fail("trigger", low)
    more = {"nth": 1} if m[2] else {}
    e, _ = triggers.step(name, "any", **{"while": {"turn_of": "enchanted_player"}}, **more)
    return [(e, {**AT, "they": "enchanted_player"})]


# ---- What ----

@theirs.PEOPLE_RULES.append
def attackers(t, c):
    if t in ("each opponent attacking that player", "opponent attacking that player"):
        attacks = {"count": {"all": [{"type": "creature"}, {"controlled_by": "whom"}, {"attacking_player": c.they or fail("player", t)}]}}
        return {"players_who": ["each_opponent", {"at_least": [attacks, 1]}]}
    return None


@effect(r"attach ~ to another one of your opponents chosen at random")
def r_move_on(m, c, p):
    someone = {"except": ["each_opponent", "enchanted_player"]}
    return [{"choose": {"what": {"player": someone}, "random": True}}, {"attach": {"what": "this", "to": "chosen_player"}}]


@effect(r"(.+ deals .+ damage(?: equal to .+)?) to that player or a planeswalker that player controls")
def r_or_planeswalker(m, c, p):
    """Without a planeswalker that is chosen, it is for the player."""
    if len(c.targets) or c.picks:
        fail("damage", m[0])
    whom = c.they or fail("player", m[0])
    walkers = {"cards_in": {"zone": "battlefield", "who": whom, "filter": {"type": "planeswalker"}}}
    out = one(m[1] + " to that player", c, p)
    if len(out) != 1 or json.dumps(out).count(json.dumps({"to": whom})[1:-1]) != 1:
        fail("damage", m[0])
    other = json.loads(json.dumps(out).replace(json.dumps({"to": whom})[1:-1], '"to": "picked"'))
    c.it = c.moved = None
    return [{"pick": {"from": walkers, "up_to": True}}, {"if": {"is": {"at_least": [{"count_sel": "picked"}, 1]}, "then": other, "else": out}}]


def on_them(m, c):
    """ "the number of Curses attached to them" """
    who = "you" if m[1] == "you" else "enchanted_player" if m[1] == "enchanted player" else c and c.they or fail("noun", m[0])
    if c and who == "enchanted_player":
        c.they, c.group = who, False
    return {"attached_to": who}


words.SUFFIXES.append((re.compile(r"(?:that's |that are )?attached to (that player|them|enchanted player|you)(?=$|[ ,.])"), on_them))
words.SUFFIXES.append((re.compile(r"(?:that's |that are )?attacking enchanted player(?=$|[ ,.])"), lambda m, c: {"attacking_player": "enchanted_player"}))


@phrases.NUMBERS.append
def buried(t, c):
    """ "the number of cards put into their graveyard from anywhere this turn" """
    if not re.fullmatch(r"the number of cards put into (?:their|that player's) graveyard from anywhere this turn", t) or not c.they:
        return None
    f = {"all": [{"not": "token"}, {"owned_by": c.they}]}
    return phrases.happened({"moves": {"what": f, "to": "graveyard"}})
