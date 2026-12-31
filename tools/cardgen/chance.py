"""Flipping coins and rolling dice (rules 705, 706)."""
import copy
import re

import costs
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
ROW = re.compile(r"(?P<a>\d+)(?:(?:[\u2014\u2013-]| or )(?P<b>\d+)|(?P<more>\+))? (?:\||\u2014) (?P<do>.+)|(?P<most>\d+) or less \| (?P<low>.+)")


def about_one(who, e):
    if who != "you":
        e["who"] = who
    return e


# ---- Coins ----

def flips(who, n, c):
    e = about_one(who, {} if n == 1 else {"count": n})
    c.rolled, c.flips, c.flipped = "coins", n, e
    return [{"flip_coins": e}]


@rule(r"(?:" + PL + r" )?flips? (" + N + r"|x|that many) coins?( until (?:you|they|that player) loses? a flip| for each (?P<each>.+))?")
def a_flip(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    n = value(m[2], c)
    if who in ("each_player", "each_opponent") and n != 1:
        fail("each player flips", m[0])
    if m["each"] and n == 1 and who == "you" and "creature" in m["each"]:
        # One for each of them, and later it matters whose coin it was.
        out = flips("you", 1, c)
        out[0]["flip_coins"]["each"], c.flips = phrases.each(m["each"], c), None
        c.it = None
        return out
    if m["each"]:
        n = times(count(m["each"], c), n)
    out = flips(who, n, c)
    if m[3] and not m["each"]:
        out[0]["flip_coins"]["until_lose"] = True
    return out


@rule(r"you and target opponent each flip a coin")
def both_flip(m, c, p):
    they = player("target opponent", c)
    return flips({"together": ["you", they]}, 1, c)


@rule(r"for each (.+?), flip a coin")
def flip_for_each(m, c, p):
    return a_flip(re.fullmatch(r"(?:(you) )?flip (a) coin(?P<x> for each (?P<each>.+))?", "flip a coin for each " + m[1]), c, p)


def uncalled(c, t):
    """Heads or tails, and nobody wins or loses the flip (rule 705.2)."""
    e = c.flipped if c.rolled == "coins" else None
    if e is None or "until_lose" in e:
        fail("flip", t)
    e["uncalled"] = True
    return e


def whose_coin(t, c):
    """ "each player whose coin comes up tails", "each creature whose coin comes up tails" """
    m = re.fullmatch(r"each (player|creature) whose coin (?:comes|came) up (heads|tails)", t.lower())
    if not m:
        return None
    e = uncalled(c, t)
    if (m[1] == "creature") != ("each" in e) or m[1] == "player" and e.get("who") in (None, "you"):
        fail("flip", t)
    return "picked" if m[2] == "heads" else "rest"


@phrases.PLAYERS.append
def player_whose_coin(t, c):
    s = whose_coin(t, c) if t.startswith("each player whose") else None
    if s:
        c.they, c.group = None, True
    return s


@phrases.GROUPS.append
def creature_whose_coin(t, c):
    return whose_coin(t, c) if t.startswith("each creature whose") else None


def latest(before, name):
    """The last instruction of this kind, wherever it stands."""
    for home, i in fx.places(before):
        if name in home[i]:
            return home[i][name]
    return None


FLIP = re.compile(r"(if|when) (you|they|that player|the player) (win|wins|lose|loses) the flip, (.+)|(otherwise), (.+)", re.I)
HEADS = re.compile(r"if (?:it|the coin) comes up (heads|tails), (.+)", re.I)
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
    m = HEADS.fullmatch(t)
    if m and before:
        e, way = latest(before, "flip_coins"), "win" if m[1].lower() == "heads" else "lose"
        if e is None or c.flips != 1 or way in e or "who" in e:
            fail("flip", t)
        uncalled(c, t)
        saved = c.it
        e[way] = fx.sentence(m[2], c, p, [])
        c.moved = c.last = None
        if c.it == "last":
            c.it = saved
        return []
    m = FLIP.fullmatch(t)
    if not m or not before:
        return None
    if m[4] and c.flipped and "each" in c.flipped:
        # "For each blocking creature, flip a coin. If you win the flip, ... by that creature this turn."
        if m[1].lower() != "if" or m[2].lower() != "you" or not re.search(r"\bthat creature\b", m[4]):
            fail("flip", t)
        c.it = "picked" if m[3].lower().startswith("win") else "rest"
        return fx.sentence(re.sub(r"\bthat creature\b", "those creatures", m[4]), c, p, before)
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
IGNORE = r"(?P<best> and ignore (?:the lower roll|all but the highest roll))?"


@rule(r"(?:" + PL + r" )?rolls? (?P<n>" + N + r"|x) " + DIE + r"(?: for each (?P<each>[a-z ]+?))?" + IGNORE
      + r"(?P<choose>,? (?:and|then) choose one (?:result|of (?:them|those results)))?(?P<plus> and (?P<how>add|subtract)s? (?P<v>.+))?")
def a_roll(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    if who in ("each_player", "each_opponent"):
        fail("each player rolls", m[0])
    sides = int(m["d"]) if m["d"] else number(m["w"]) or fail("die", m[0])
    e, n = about_one(who, {"sides": sides}), value(m["n"], c)
    if m["each"]:
        n = times(count(m["each"], c), n)
    if n != 1:
        e["count"] = n
    if m["best"]:
        if "lower" in m["best"] and n != 2:
            fail("dice", m[0])
        e["keep"] = 1
    if m["plus"]:
        e["plus"] = times(value(m["v"], c), 1 if m["how"].lower() == "add" else -1)
    if m["choose"]:
        e["choose"] = True
    c.rolled, c.flips = "one" if n == 1 or m["choose"] or m["best"] else "dice", 0
    return [{"roll_dice": e}]


@rule(r"roll the planar die")
def a_planar_die(m, c, p):
    return [{"roll_dice": {"sides": 6, "planar": True}}]


@rule(r"the next time (target player|you) would roll one or more dice this turn, instead (?:they|you) roll that many dice plus one and (?:then )?you choose one of those rolls to ignore")
def an_extra_die(m, c, p):
    return [{"extra_die": player(m[1], c)}]



def loyalty_words(t):
    """ "[+2], then ..." is an effect on Comet, not a cost. """
    def put(m):
        n = number(m[3]) if not m[3].isdigit() else int(m[3])
        words = "a loyalty counter" if n == 1 else f"{['', '', 'two', 'three', 'four', 'five'][n]} loyalty counters"
        return (m[1] or "") + (f"put {words} on ~" if m[2] == "+" else f"remove {words} from ~")
    return re.sub(r"(^|, then )\[([+-])(\d)\]", put, t)


@rule(r"you may activate ~'s loyalty ability (\w+) more times this turn")
def more_loyalty(m, c, p):
    return [{"modify": {"what": "this", "gives": [{"more_loyalty": number(m[1])}]}}]


def table(effects, lines, c, p):
    """The rows below "roll a d20": what happens for each result."""
    # "If the result is 0 or less, ..." can stand before the table.
    last = effects[-2:-1] if effects and isinstance(effects[-1], dict) and "if" in effects[-1] else effects[-1:]
    e = latest(last, "roll_dice")
    if e is None or c.rolled != "one":
        fail("table", lines[0])
    rows, last = [], 0
    for x in lines:
        m = ROW.fullmatch(x) or fail("table", x)
        low = int(m["a"] or 0)
        if low and low != last + 1:
            fail("table", x)
        row = {"from": low}
        if not m["more"]:
            last = row["to"] = int(m["b"] or m["most"] or low)
        # Every row starts from what was said before the roll.
        c1 = copy.copy(c)
        row["do"] = fx.body(loyalty_words(re.sub(r"^Trapped! \u2014 ", "", m["do"] or m["low"])), c1, p)
        c.made = c1.made
        c.has_x |= c1.has_x
        rows.append(row)
    if rows[-1].get("to") == e["sides"]:
        # More than the highest number, if something is added.
        del rows[-1]["to"]
    e["results"] = rows


@trigger(P + r" rolls? (one or more dice|a die|an? (?P<n>\d+)(?: or (?P<m>\d+))?(?P<more> or higher)?|a natural (?P<top>\d+)|(?:a die's|its|the) highest natural result)")
def t_roll(m):
    e = {"who": WHO[m[1]]}
    more = {}
    if m["n"]:
        e["at_least"] = int(m["n"])
        if m["m"] and int(m["m"]) != int(m["n"]) + 1:
            fail("trigger", m[0])
        if not m["more"]:
            e["at_most"] = int(m["m"] or m["n"])
    elif "natural" in m[2]:
        if m["top"]:
            e["natural"] = int(m["top"])
        else:
            e["highest"] = True
    elif "one or more" in m[2]:
        more["one_or_more"] = True
    return event({"rolls_dice": e}, dict(it="this", they=they(m[1]), amount=not more, rolled="these" if more else "one"), **more)


@static(r"if you would (?:roll one or more dice, instead roll that many dice plus one and ignore the lowest roll|(flip) a coin, instead flip two coins and ignore one)")
def s_luck(m, c, p):
    return [{"roll_extra": "coins" if m[1] else "dice"}]


@static(r"if you would roll one or more planar dice, instead roll that many planar dice plus one and ignore one")
def s_planar_luck(m, c, p):
    return [{"roll_extra": "planar_dice"}]


@static(r"after you roll a die, you may (?P<cost>.+?)\. if you do, increase or decrease the result by 1(?P<once>\. do this only once each turn)?")
def s_one_more(m, c, p):
    return [{"change_rolls": {"cost": costs.cost(m["cost"], c), "how": "by_one", **({"once_each_turn": True} if m["once"] else {})}}]


@static(r"once each turn, you may pay (\{.+\}) to reroll one or more dice you rolled")
def s_reroll(m, c, p):
    return [{"change_rolls": {"cost": costs.cost(m[1], c), "how": "reroll", "once_each_turn": True}}]


# ---- What came out ----

COUNTED = {"even result": "even_rolls", "even results": "even_rolls", "odd result": "odd_rolls", "odd results": "odd_rolls",
           "different result": "different_rolls", "different results": "different_rolls"}


def result(t, c):
    """The words for a number that was just rolled, or None."""
    rolled = getattr(c, "rolled", None)
    if t == "the other result" and rolled == "one":
        return "other_roll"
    if t in COUNTED and rolled == "dice":
        return COUNTED[t]
    if re.fullmatch(r"coins? that (?:comes?|came) up heads", t) and rolled == "coins" and c.flips is not None:
        uncalled(c, t)
        return "rolled"
    if t == "the result" and rolled == "these":
        return "rolled"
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


@when(r"the roll was (\d+) or higher")
def c_roll(m, c):
    if c.rolled != "one":
        fail("condition", m[0])
    return {"at_least": ["rolled", int(m[1])]}


@when(r"any of those results was (\d+) or higher")
def c_any_roll(m, c):
    if c.rolled not in ("dice", "these"):
        fail("condition", m[0])
    return {"at_least": ["highest_roll", int(m[1])]}


@when(r"you rolled (?:(doubles)|(\d+) exactly (\w+) times)")
def c_rolled(m, c):
    if c.rolled != "dice":
        fail("condition", m[0])
    if m[1]:
        return {"at_least": ["alike_rolls", 2]}
    return compare({"rolls_of": int(m[2])}, "==", number(m[3]) or fail("condition", m[0]))


@when(r"you've rolled (\w+) or more dice this turn")
def c_dice_so_far(m, c):
    return {"at_least": [phrases.happened({"rolls_dice": {}}), number(m[1]) or fail("condition", m[0])]}


@when(r"the result is (?:(equal to)(?! or)|(less than or equal to|equal to or less than)|(greater than or equal to|equal to or greater than)|(less than)|(greater than)) (.+)")
def c_result_like(m, c):
    r = result("the result", c) or fail("condition", m[0])
    v = value(m[6], c)
    more, less = {"at_least": [r, v]}, {"at_least": [v, r]}
    return {"all": [more, less]} if m[1] else less if m[2] else more if m[3] else {"not": more} if m[4] else {"not": less}


@when(r"both coins come up (heads|tails)")
def c_both(m, c):
    if c.flips != 2:
        fail("condition", m[0])
    uncalled(c, m[0])
    return {"at_least": ["rolled", 2]} if m[1] == "heads" else {"not": {"at_least": ["rolled", 1]}}


@fx.SENTENCES.append
def till_both_heads(t, c, p, before):
    """ "Repeat this process until both players' coins come up heads on the same flip." """
    if not re.fullmatch(r"repeat this process until both players' coins come up heads on the same flip", t, re.I):
        return None
    if not before or "flip_coins" not in before[0] or "together" not in str(before[0]["flip_coins"].get("who")):
        fail("flip", t)
    all_, before[:] = list(before), []
    again = {"if": {"is": {"at_least": [{"count_sel": "rest"}, 1]}, "then": ["again"]}}
    return [{"repeat": {"do": [*all_, again]}}]


@static(r"the first time you flip one or more coins each turn, those coins come up heads and you win those flips")
def s_sure(m, c, p):
    return [{"rules_for": {"rules": ["wins_first_flips"]}}]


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
