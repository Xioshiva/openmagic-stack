"""All cards of a graveyard or a hand at once: "return all land cards from your
graveyard to the battlefield", "each player discards all the cards in their
hand", and cards that were put there this turn."""
import re

import effects as fx
import phrases
import picking
import words
from effects import PL
from phrases import N, fail, player, value
from words import exact_noun

ZONES = r"(?P<whose>your|all|each player's|each opponent's|your opponents'|target player's|target opponent's|that player's|their) (?P<zone>graveyard|hand|library|librarie)s?"
THERE = r"that (?:was|were) put there(?: from (?:the battlefield|anywhere|your library|a library|anywhere other than the battlefield))? this turn"
EVERYBODY = {"all": "each_player", "each player's": "each_player", "each opponent's": "each_opponent", "your opponents'": "each_opponent", "your": "you"}


def tidy(t):
    """The same words in the usual order."""
    # "all creature cards in your graveyard that were put there from anywhere this turn"
    t = re.sub(r"(cards?) (in|from) ((?:your|an?|all|their|an opponent's|your opponents'|that player's) graveyards?|graveyards) (" + THERE + ")", r"\1 \4 \2 \3", t)
    # "target card in a graveyard other than a basic land card"
    t = re.sub(r"\b(card) ((?:in|from) (?:a|your|an opponent's|that player's) graveyard) (other than a basic land card)\b", r"\1 \3 \2", t)
    # "return to your hand all ...", "put onto the battlefield under your control all ..."
    t = re.sub(r"\b(return|put)(s?) ((?:to your hand|(?:to|onto) the battlefield)(?: tapped)?(?: under your control)?) ((?:all|target|up to \w+ target) [^.,]+?)(?=$|[.,])",
               r"\1\2 \4 \3", t, flags=re.I)
    # "At the beginning of your next upkeep, pay {2}{B}. If you don't, you lose the game."
    t = re.sub(r"\b(at the beginning of your next upkeep, )pay ([^ .]+)\. if you don't, ([^.]+)(?=\.|$)", r"\1\3 unless you pay \2", t, flags=re.I)
    # "... a creature of their choice. ... Then repeat this process for an enchantment and a planeswalker."
    m = re.fullmatch(r"(.+? )(an? \w+)( .+?\.) Then repeat this process for (an? \w+) and (an? \w+)\.", t)
    if m:
        again = re.sub(r"^target (?:player|opponent)\b", "that player", m[1], flags=re.I)
        t = " ".join(a + x + m[3] for a, x in ((m[1], m[2]), (again, m[4]), (again, m[5])))
    # "It's a Zombie in addition to its other types."
    t = re.sub(r"\b(?:It's|Each of those (?:creatures|permanents|cards) is|Each of them is) (?=an? [^.\"]+? in addition to its other )", "It is ", t)
    t = re.sub(r"\bit's (?=an? [^.\"]+? in addition to its other )", "it is ", t)
    t = re.sub(r"\bThey're (?=(?:an? )?[^.\"]+? in addition to their other )", "They are ", t)
    # "If it's a land card, ... If it's a nonland card, ..."
    t = re.sub(r"\b(If (?:it|that card)(?:'s| is) an? (non)?(\w+) card, [^.\"]+\.) If (?:it|that card)(?:'s| is) an? (non)?\3 card, ",
               lambda m: m[1] + " If that is not so, " if bool(m[2]) != bool(m[4]) else m[0], t)
    t = t.replace("If you do, shuffle that pile and put it back on top", "Shuffle that pile and put it back on top")
    # "Shuffle your library, then exile the top card."
    t = re.sub(r"\b(shuffle your library, then (?:exile|reveal) the top (?:\w+ )?cards?)(?=$|[.,])", r"\1 of your library", t, flags=re.I)
    t = re.sub(r"\b(shuffle your library, then (?:exile|reveal) cards from the top of) it\b", r"\1 your library", t, flags=re.I)
    # "Each player returns to the battlefield all cards they own exiled with ~."
    t = re.sub(r"\beach player returns (?:to the battlefield )?all cards they own exiled with (~|it)(?: to the battlefield)?(?=$|\.)",
               r"return all cards exiled with ~ to the battlefield under their owners' control", t, flags=re.I)
    t = re.sub(r"\beach player returns (?:to their hand )?all cards they own exiled with (~|it)(?: to their hand)?(?=$|\.)",
               r"return all cards exiled with ~ to their owners' hands", t, flags=re.I)
    # "... may put an artifact card onto the battlefield from their hand."
    t = re.sub(r"\b(puts? an? [^.,]*?cards?) onto the battlefield from (their|your) hand(?=$|[.,])", r"\1 from \2 hand onto the battlefield", t, flags=re.I)
    # "Each player returns all creature cards from their graveyard to the battlefield."
    return re.sub(r"\beach (player|opponent) (return|exile|put)s (all [^.,]+? (?:from|in)) their (graveyard|hand)\b(?!, then)", r"\2 \3 each \1's \4", t, flags=re.I)


def came_there(m, c):
    """Cards that were put into the graveyard this turn."""
    where = re.search(r"from (?:the |your |an? )?(battlefield|library|anywhere)( other than)?", m[0])
    e = {"what": "any", "to": "graveyard"}
    if where and where[1] != "anywhere":
        e["from"] = where[1]
    there = {"this_turn": {"moves": e}}
    if where and where[2]:
        return words.all_of([there, {"not": {"this_turn": {"moves": {**e, "from": "battlefield"}}}}])
    return there


words.SUFFIXES.append((re.compile(r"other than a basic land card(?=$|[ ,.])"), lambda m, c: {"not": {"all": [{"type": "land"}, {"supertype": "basic"}]}}))
words.SUFFIXES.append((re.compile(THERE + r"(?=$|[ ,.])"), came_there))


@phrases.GROUPS.append
def whole_zone(t, c):
    """ "all land cards from your graveyard", "all the cards in your hand" """
    m = re.fullmatch(r"all(?: of)?(?: the)? (?P<what>.*?\bcards?\b.*?) (?:from|in) " + ZONES, t)
    if not m or re.search(r"\b(?:target|graveyards?|hands?|(?<!type chosen )this way)\b", m["what"]):
        return None
    if m["whose"] in ("their", "that player's"):
        who = c.they or fail("group", t)
    elif m["whose"].startswith("target"):
        who = player(m["whose"][:-2], c)
    else:
        who = EVERYBODY[m["whose"]]
    zone = "library" if m["zone"].startswith("librar") else m["zone"]
    s = {"cards_in": {"zone": zone, "who": who, "filter": exact_noun(m["what"], "graveyard", c=c)}}
    c.moved, c.it = None, s
    if m["zone"] != "library" and f" from {m['whose']}" in t:
        c.counted = "moved"  # "Exile all cards from your hand, then draw that many cards"
    return s


@fx.rule(r"(?:" + PL + r" )?discards? (?:(?P<upto>up to )?(?P<n>" + N + r"|x|that many)|(?P<any>any number of)|(?P<more>one or more)) (?P<what>[^.]*?cards?)")
def r_discard_chosen(m, c, p):
    """ "Discard any number of cards", "discard a land card": they choose them."""
    plain = m["what"] in ("card", "cards")
    if plain and m["n"] and not m["upto"] or m["what"].startswith("of "):
        fail("discard", m[0])
    who = player(m[1], c) if m[1] else "you"
    f = "any" if plain else exact_noun(m["what"], "hand", c=c)
    n = value(m["n"], c) if m["n"] else 1
    group = who in ("each_player", "each_opponent")
    source = {"cards_in": {"zone": "hand", "who": "that_player" if group else who}}
    out = picking.pick(source, f, count=n, up_to=bool(m["upto"]), any_number=bool(m["any"] or m["more"]))
    if who != "you":
        out["pick"] = {"who": who, **out["pick"]}
    c.last, c.moved, c.it = "discarded", None, "last"
    if m["upto"] or m["any"] or m["more"]:
        c.counted = "moved"
    return [out, {"discard_cards": "picked"}]


@fx.rule(r"(?P<who>each player|each opponent) sacrifices all (?P<what>[^,\"]+?) they control(?P<more> that .+| with .+)?")
def r_sacrifice_all(m, c, p):
    f = exact_noun((m["what"] + (m["more"] or "")).lower(), c=c)
    who = player(m["who"], c)
    c.moved, c.it, c.last = None, "last", "moved"
    return [{"controller_sacrifices": {"each": f if who == "each_player" else words.all_of([f, {"controller": "opponent"}])}}]


@fx.rule(r"(?P<who>each player|each opponent) exiles all (?P<what>.+? cards) from their graveyard, then sacrifices all (?P<mine>.+?) they control, then puts all cards they exiled this way onto the battlefield")
def r_living_death(m, c, p):
    who = player(m["who"], c)
    cards = exact_noun(m["what"].lower(), "graveyard", c=c)
    mine = exact_noun(m["mine"].lower(), c=c)
    c.it = c.moved = None
    c.last = "moved"
    return [{"exile": {"cards_in": {"zone": "graveyard", "who": who, "filter": cards}}},
            {"controller_sacrifices": {"each": mine if who == "each_player" else words.all_of([mine, {"controller": "opponent"}])}},
            {"put_onto_battlefield": {"what": {"cards_in": {"zone": "exile", "who": "each_player", "filter": "exiled_with_this"}}}}]


@phrases.NUMBERS.append
def n_that_many(t, c):
    """ "Discard your hand, then draw that many cards." """
    if t not in ("that many", "that much") or c.counted != "moved":
        return None
    if c.they == "whom":
        return {"count_sel": {"among": {"those": "moved", "what": {"owned_by": "whom"}}}}
    return {"count_sel": "moved"}
