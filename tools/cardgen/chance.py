"""Flipping coins and rolling dice (rules 705, 706)."""
import copy
import re

import effects as fx
import phrases
from conditions import compare
from conditions import rule as when
from effects import PL, rule
from phrases import N, count, fail, player, times, value
from triggers import P, WHO, event
from triggers import rule as trigger
from statics import rule as static
from words import number

# "1\u20149 | Draw a card." and "20 | ...", one line of a table.
ROW = re.compile(r"(\d+)(?:[\u2014\u2013-](\d+)|(\+))? \| (.+)")


def about_one(who, e):
    if who != "you":
        e["who"] = who
    return e


# ---- Coins ----

@rule(r"(?:" + PL + r" )?flips? (" + N + r"|x|that many) coins?( until (?:you|they|that player) loses? a flip| for each (?P<each>.+))?")
def a_flip(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    if who in ("each_player", "each_opponent"):
        fail("each player flips", m[0])
    e, n = about_one(who, {}), value(m[2], c)
    if m["each"]:
        n = times(count(m["each"], c), n)
    if n != 1:
        e["count"] = n
    if m[3] and not m["each"]:
        e["until_lose"] = True
    c.rolled, c.flips = "coins", n
    return [{"flip_coins": e}]


def latest(before, name):
    """The last instruction of this kind, wherever it stands."""
    for home, i in fx.places(before):
        if name in home[i]:
            return home[i][name]
    return None


FLIP = re.compile(r"(if|when) (you|they|that player|the player) (win|wins|lose|loses) the flip, (.+)|(otherwise), (.+)", re.I)
EACH = re.compile(r"for each flip you (win|won|lose|lost), (.+)", re.I)


def after_flip(t, c, p, before):
    """ "If you win the flip, ...", "When you lose the flip, ...", "Otherwise, ..." """
    m = EACH.fullmatch(t)
    if m and before:
        e, way = latest(before, "flip_coins"), "win" if m[1].lower().startswith("w") else "lose"
        if e is None or "who" in e or way in e:
            fail("flip", t)
        saved = c.save()
        do = fx.sentence(m[2], c, p, [])
        made = [do[0][k] for k in ("create_token", "create_copy") if k in do[0]] if len(do) == 1 else []
        if m[1].lower() == "won" and e is latest(before[-1:], "flip_coins") and made and "count" not in made[0]:
            # All at once, so that "those tokens" are all of them.
            made[0]["count"] = "rolled"
            return do
        e[way] = do
        c.load(saved)
        return []
    m = FLIP.fullmatch(t)
    if not m or not before:
        return None
    e = latest(before, "flip_coins")
    if m[5]:
        # "Otherwise" is about the flip only right after "if you win the flip".
        if e is None or latest(before[-1:], "flip_coins") is not e or ("win" in e) == ("lose" in e):
            return None
        way, text = ("lose" if "win" in e else "win"), m[6]
    else:
        if e is None or c.flips != 1 or (m[2].lower() == "you") != ("who" not in e):
            fail("flip", t)
        way, text = ("win" if m[3].lower().startswith("win") else "lose"), m[4]
    if way in e:
        fail("flip", t)
    before_it = c.it
    if m[1] and m[1].lower() == "when":
        e[way] = [fx.reflexive(text, c, p)]
    else:
        e[way] = fx.sentence(text, c, p, [])
    # "It" can be what the other result named, but not what came out of it.
    c.moved = c.last = None
    if c.it == "last":
        c.it = before_it
    return []


fx.SENTENCES.append(after_flip)


@trigger(P + r" (wins?|loses?) a coin flip")
def t_flip(m):
    return event({"flips_coin": {"who": WHO[m[1]], "won": m[2].startswith("win")}}, dict(it="this", they=they(m[1])))


def they(who):
    return None if who == "you" else "that_player"


# ---- Dice ----

DIE = r"(?:d(?P<d>\d+)|(?P<w>[a-z]+)-sided (?:die|dice))"


@rule(r"(?:" + PL + r" )?rolls? (?P<n>" + N + r"|x) " + DIE + r"(?P<choose>,? (?:and|then) choose one (?:result|of (?:them|those results)))?(?P<plus> and adds? (?P<v>.+))?")
def a_roll(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    if who in ("each_player", "each_opponent"):
        fail("each player rolls", m[0])
    sides = int(m["d"]) if m["d"] else number(m["w"]) or fail("die", m[0])
    e, n = about_one(who, {"sides": sides}), value(m["n"], c)
    if n != 1:
        e["count"] = n
    if m["plus"]:
        e["plus"] = value(m["v"], c)
    if m["choose"]:
        e["choose"] = True
    c.rolled, c.flips = "one" if n == 1 or m["choose"] else "dice", 0
    return [{"roll_dice": e}]


def after_roll(t, c, p, before):
    """ "When you do, ..." after a roll. """
    m = re.fullmatch(r"when you do, (.+)", t, re.I)
    if not m or not before or latest(before[-1:], "roll_dice") is None:
        return None
    return [fx.reflexive(m[1], c, p)]


fx.SENTENCES.append(after_roll)


def table(effects, lines, c, p):
    """The rows below "roll a d20": what happens for each result."""
    e = latest(effects[-1:], "roll_dice")
    if e is None or c.rolled != "one":
        fail("table", lines[0])
    rows, last = [], 0
    for x in lines:
        m = ROW.fullmatch(x) or fail("table", x)
        low = int(m[1])
        if low != last + 1:
            fail("table", x)
        row = {"from": low}
        if not m[3]:
            last = row["to"] = int(m[2] or low)
        # Every row starts from what was said before the roll.
        c1 = copy.copy(c)
        row["do"] = fx.body(m[4], c1, p)
        c.has_x |= c1.has_x
        rows.append(row)
    if rows[-1].get("to") == e["sides"]:
        # More than the highest number, if something is added.
        del rows[-1]["to"]
    e["results"] = rows


@trigger(P + r" rolls? (one or more dice|a die|an? (?P<n>\d+)(?P<more> or higher)?|a natural (?P<top>\d+)|(?:a die's|its|the) highest natural result)")
def t_roll(m):
    e = {"who": WHO[m[1]]}
    more = {}
    if m["n"]:
        e["at_least"] = int(m["n"])
        if not m["more"]:
            e["at_most"] = int(m["n"])
    elif "natural" in m[2]:
        if m["top"]:
            e["natural"] = int(m["top"])
        else:
            e["highest"] = True
    elif "one or more" in m[2]:
        more["one_or_more"] = True
    return event({"rolls_dice": e}, dict(it="this", they=they(m[1]), amount=not more), **more)


@static(r"if you would (?:roll one or more dice, instead roll that many dice plus one and ignore the lowest roll|(flip) a coin, instead flip two coins and ignore one)")
def s_luck(m, c, p):
    return [{"roll_extra": "coins" if m[1] else "dice"}]


# ---- What came out ----

def result(t, c):
    """The words for a number that was just rolled, or None."""
    rolled = getattr(c, "rolled", None)
    if t in ("the result", "that result", "the chosen result", "the total", "the total result", "the total of those results") and rolled in ("one", "dice"):
        if (rolled == "dice") != ("total" in t):
            fail("value", t)
        return "rolled"
    if t in ("flip you won", "flips you won", "flip you win", "flips you win", "coin flip you win", "flip won") and rolled == "coins":
        return "rolled"
    return None


@when(r"the (total )?result is (?P<n>\d+)(?P<how> or (?:less|lower|more|greater|higher))?")
def c_result(m, c):
    how = m["how"] or ""
    return compare(result(f"the {m[1] or ''}result", c) or fail("condition", m[0]), "<=" if how.endswith(("less", "lower")) else ">=" if how else "==", int(m["n"]))


@when(r"the result is (?:(equal to)|(less than or equal to|equal to or less than)|(greater than or equal to|equal to or greater than)|(less than)|(greater than)) (.+)")
def c_result_like(m, c):
    r = result("the result", c) or fail("condition", m[0])
    v = value(m[6], c)
    more, less = {"at_least": [r, v]}, {"at_least": [v, r]}
    return {"all": [more, less]} if m[1] else less if m[2] else more if m[3] else {"not": more} if m[4] else {"not": less}


@when(r"you (win|lose|won|lost) (both|all|two|three|one or more|two or more|three or more|four or more|five or more)(?: of (?:the|those))? flips")
def c_flips(m, c):
    if getattr(c, "rolled", None) != "coins":
        fail("condition", m[0])
    win = m[1] in ("win", "won")
    n = c.flips if m[2] in ("both", "all") else number(m[2].split()[0])
    if not isinstance(n, int) or not isinstance(c.flips, int):
        fail("condition", m[0])
    exact = m[2] in ("two", "three") and n != c.flips
    at_least = {"at_least": ["rolled", n]} if win else {"not": {"at_least": ["rolled", c.flips - n + 1]}}
    if exact:
        fail("condition", m[0])
    return at_least


phrases.NUMBERS.append(result)
