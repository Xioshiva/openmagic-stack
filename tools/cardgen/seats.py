"""Where the players sit: "starting with you, each player chooses a creature",
"the player to your left", and what happens to their unspent mana."""
import re

import effects as fx
import phrases
import players
import words
from phrases import fail
from picking import chosen, pick
from words import exact_noun

FIRST = {"you": "you", "the next opponent in turn order": {"left_of": "you"}}


@fx.SENTENCES.append
def around(t, c, p, before):
    """ "Starting with you, each player may choose an artifact. Destroy each
    permanent chosen this way." """
    m = re.fullmatch(r"(?:then )?starting with (you|the next opponent in turn order), each (player|opponent) (?:(may) choose|chooses) (.+)", t, re.I)
    if not m:
        return None
    who = {"starting_with": FIRST[m[1].lower()]}
    if m[2].lower() == "opponent":
        who = {"except": [who, "you"]}
    c.they = "that_player"
    what = m[4].lower()
    apart = re.fullmatch(r"(.+?) that hasn't been chosen|an? (different .+)", what)
    if apart:
        what = apart[1] or "a" + apart[2][len("different"):]
    if c.picks is None:
        c.picks = []
    if " from among permanents " in what:
        w = re.fullmatch(r"(an?|up to one) (.+?) from among (permanents .+)", what) or fail("choice", t)
        c.picks.append(pick({"each": exact_noun(w[3], c=c)}, exact_noun(w[2], c=c), up_to=w[1] == "up to one"))
        what = None
    each = what and one_of_each_among(what, c)
    if each:
        e = each
    elif not what or chosen(what, c) is not None:
        e = c.picks.pop()
    else:
        w = re.fullmatch(r"(an?|up to one) (.+)", what) or fail("choice", t)
        e = pick({"each": exact_noun(w[2], c=c)}, up_to=w[1] == "up to one")
    if m[3]:
        e["pick"]["up_to"] = True
    if apart:
        e["pick"]["apart"] = True
    e["pick"] = {"who": who, **e["pick"]}
    c.they, c.group, c.it, c.moved, c.last = None, True, "picked", None, "chosen"
    return [e]


def one_of_each_among(t, c):
    from keeping import one_of_each
    m = re.fullmatch(r"(an? .+) from among the (permanents) controlled by (the player to their left)", t)
    each = m and one_of_each(m[1])
    return each and pick({"cards_in": {"zone": "battlefield", "who": phrases.player(m[3], c)}}, limit={"each_of": each[1]})


@phrases.PLAYERS.append
def beside(t, c):
    m = re.fullmatch(r"the (?:player|opponent) to (your|their) (left|right)", t)
    if not m:
        return None
    first = "you" if m[1] == "your" else c.they if c.they == "that_player" else fail("player", t)
    s = {m[2] + "_of": first}
    if m[1] == "your":
        c.they = s
    return s


# ---- Unspent mana ----

@phrases.NUMBERS.append
def unspent(t, c):
    m = re.fullmatch(r"(?:the amount of )?unspent (?:(white|blue|black|red|green|colorless) )?mana you have", t)
    if not m:
        return None
    return {"unspent_mana_of": {"kinds": [words.COLORS.get(m[1], "C")]}} if m[1] else {"unspent_mana": "you"}


@fx.rule(r"(?:(each player|target player|that player|they) )?loses? all unspent mana")
def r_lose_mana(m, c, p):
    return [{"lose_mana": phrases.player(m[1] or "you", c)}]


COLORS = {**words.COLORS, "colorless": "C"}


@players.clause(r"if you would lose unspent mana, that mana becomes (white|blue|black|red|green|colorless) instead")
def becomes(m, c):
    return "you", [{"mana_becomes": COLORS[m[1]]}], None


@players.clause(r"a player losing unspent mana causes that player to lose that much life")
def burns(m, c):
    return "each_player", ["mana_burns"], None
