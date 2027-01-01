"""The monarch, the initiative, the city's blessing, dungeons, the Ring, day
and night, and commanders."""
import re

import chosen
import effects as fx
import itself
import phrases
from conditions import at_least, compare, none, quantity, QUANTITY
from conditions import rule as when
from effects import PL, rule
from phrases import fail, player
from triggers import P, WHO, event
from triggers import rule as trigger

TITLE = {"the monarch": "monarch", "the initiative": "initiative", "the city's blessing": "citys_blessing", "an enduring story": "enduring_story"}


def has_title(who, title):
    return {"has_title": {"title": title, **({"who": who} if who != "you" else {})}}


def tally(of):
    return {"tally": {"of": of}}


YOURS = {"all": ["commander", {"owner": "you"}]}
BEARER = {"all": ["ring_bearer", {"controller": "you"}]}


MAX_SPEED = at_least(tally("speed"), 4)


# ---- What happens ----

def gain(who, title, c):
    return [{"gain_title": {"title": title, **({"who": who} if who != "you" else {})}}]


@rule(r"(?:" + PL + r" )?becomes? the monarch")
def r_monarch(m, c, p):
    return gain(player(m[1], c) if m[1] else "you", "monarch", c)


@rule(r"(?:" + PL + r" )?takes? the initiative")
def r_initiative(m, c, p):
    return gain(player(m[1], c) if m[1] else "you", "initiative", c)


@rule(r"(?:" + PL + r" )?ventures? into the dungeon")
def r_venture(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    return [{"venture": {"who": who} if who != "you" else {}}]


@rule(r"the ring tempts you")
def r_ring(m, c, p):
    if c.it == "last":
        c.it = None
    return [{"the_ring_tempts": "you"}]


@rule(r"it becomes (day|night)")
def r_time(m, c, p):
    return [{"set_time": m[1].lower()}]


NEITHER = {"all": [none({"time": "day"}), none({"time": "night"})]}


@itself.rule(r"if it's neither day nor night, it becomes day as ~ enters")
def i_day(conv, m, d, c):
    chosen.as_enters(d, [{"if": {"is": NEITHER, "then": [{"set_time": "day"}]}}])


# What ascend does on an instant or sorcery.
ASCEND = {"if": {"is": at_least({"count": {"controller": "you"}}, 10), "then": [{"gain_title": {"title": "citys_blessing"}}]}}


# ---- When it happens ----

@trigger(P + r" (?:becomes? (the monarch)|takes? (the initiative))")
def t_title(m):
    w = {"title": TITLE[m[2] or m[3]]}
    if m[1] != "you":
        w["who"] = WHO[m[1]]
    return event({"gains_title": w}, dict(it="this", they=None if m[1] == "you" else "that_player"))


@trigger(r"the ring tempts you")
def t_ring(m):
    return event({"ring_tempts": "you"}, dict(it=None))


@trigger(r"you choose a creature as your ring-bearer")
def t_bearer(m):
    # It doesn't happen without a creature.
    return event({"ring_tempts": "you"}, dict(it="that"), **{"if": {"matches": ["that", "any"]}})


@trigger(r"you attack with (~ and/or )?your commander")
def t_attack(m):
    what = {"any_of": ["this", YOURS]} if m[1] else YOURS
    return event({"attack_with": {"what": what}}, dict(it=None))


@trigger(r"you cast your commander")
def t_cast(m):
    return event({"casts_spell": {"what": YOURS}}, dict(it="that", about_spell=True))


@trigger(r"you complete a dungeon")
def t_dungeon(m):
    return event({"completes_dungeon": "you"}, dict(it="this"))


@trigger(r"you venture into the dungeon")
def t_venture(m):
    return event({"ventures": "you"}, dict(it="this"))


@trigger(r"day becomes night or night becomes day")
def t_time(m):
    return event("time_changes", dict(it="this"))


# ---- Whether it is so ----

@when(r"(?P<who>you|an opponent|that player|a player|your opponent)(?:'re| are|'s| is) (?:not )?the monarch|(?:(?P<b>you|an opponent|that player) (?:have|has) (?P<t>the initiative|the city's blessing|an enduring story))")
def c_title(m, c):
    who, title = (m["who"], "monarch") if m["who"] else (m["b"], TITLE[m["t"]])
    s = {"you": "you", "an opponent": "each_opponent", "a player": "each_player"}.get(who, c.they) or fail("player", m[0])
    r = has_title(s, title)
    return none(r) if " not " in m[0] else r


@when(r"you (?:aren't the monarch|don't have (the initiative|the city's blessing|an enduring story))")
def c_no_title(m, c):
    return none(has_title("you", TITLE[m[1] or "the monarch"]))


@when(r"there is (no|a) monarch")
def c_monarch(m, c):
    r = has_title("each_player", "monarch")
    return none(r) if m[1] == "no" else r


@when(r"you(?: haven't|(?:'ve| have)) completed (a|" + QUANTITY.replace("<q>", "<n>") + r")\s?dungeons?")
def c_dungeon(m, c):
    r = compare(tally("dungeons"), *quantity(m["n"] or "a"))
    return none(r) if "haven't" in m[0] else r


@when(r"you haven't completed (.+)|you(?:'ve| have) completed ([A-Z].+)")
def c_this_dungeon(m, c):
    fail("condition", m[0])


@when(r"it(?:'s| is) (not )?(day|night|neither day nor night)")
def c_time(m, c):
    r = NEITHER if "nor" in m[2] else {"time": m[2]}
    return none(r) if m[1] else r


@when(r"you chose a creature other than ~ as your ring-bearer")
def c_other_bearer(m, c):
    return {"matches": ["that", "other"]}


@when(r"you control your commander|your commander is on the battlefield")
def c_commander(m, c):
    mine = [{"controller": "you"}] if "control" in m[0] else []
    return at_least({"count": {"all": YOURS["all"] + mine}}, 1)


@when(r"(~|it) is(n't)? your ring-bearer")
def c_bearer(m, c):
    r = {"matches": [phrases.known(m[1], c), BEARER]}
    return none(r) if m[2] else r


@when(r"you have max speed")
def c_speed(m, c):
    return MAX_SPEED


# ---- How often ----

def often(t, c):
    if re.fullmatch(r"times? you(?:'ve| have) cast (?:a|your) commanders? from the command zone this game", t):
        return tally("commander_casts")
    if re.fullmatch(r"dungeons? you(?:'ve| have) completed", t):
        return tally("dungeons")
    m = re.fullmatch(r"times? (it|that creature|that spell)(?:'s| has) been cast from the command zone this game", t)
    if m:
        return {"command_zone_casts": phrases.known(m[1], c)}
    if t == "your speed":
        return tally("speed")
    if re.fullmatch(r"times? the ring has tempted you", t):
        return tally("ring_temptations")
    return None


phrases.NUMBERS.append(often)


@phrases.GROUPS.append
def bearer(t, c):
    if t == "your ring-bearer":
        c.moved, c.it = None, {"each": BEARER}
        return c.it
    return None
