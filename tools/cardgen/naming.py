"""Cards that name a card: "Choose a nonland card name. Target player reveals
their hand and discards all cards with that name." """
import re

import chosen
import conditions
import effects as fx
import itself
import phrases
import words
from phrases import N, begin, exact_noun, fail, known, player
from picking import DEST, goes, hand, live, pick

NAMED = {"chosen": "name"}


def tidy(t):
    """The same in the words that other rules know."""
    if not re.search(r"\bnames?\b|\bchosen type\b|\bchoose a card type\b", t):
        return t
    t = re.sub(r"\bput all of them with that name into", "put all cards with the chosen name from among them into", t)
    t = re.sub(r"\b([Ss]pells) (with (?:the chosen|that) name|of the chosen type) (you cast|your opponents cast)\b", r"\1 \3 \2", t)
    t = re.sub(r"\b([Ll]ook at an opponent's hand, then choose) any card name", r"\1 a card name", t)
    t = re.sub(r"\bwith the chosen names\b", "with the chosen name", t).replace("Otherwise, the player shuffles", "Otherwise, that player shuffles")
    # "Whenever an opponent casts a spell with the chosen name or activates an ability of a source with the chosen name, that player loses 3 life."
    t = t.replace("all permanents with that name", "all permanents with the same name as that card")
    t = t.replace("you may choose a card type. If you do, ", "you may choose a card type, then ")
    t = t.replace("a permanent of their choice of that type", "a permanent of that type of their choice")
    t = t.replace("an ability of a source with the chosen name", "an ability of a permanent with the chosen name")
    return re.sub(r"^(Whenever an opponent )(casts a spell with the chosen name) or (activates an ability of a permanent with the chosen name)(, .+)$", r"\1\2\4\n\1\3\4", t, flags=re.M)


@conditions.rule(r"(that card|it|the revealed card) has (?:the chosen|that) name")
def c_has_name(m, c):
    c.last = "chosen" if c.pool and c.pool["zone"] == "hand" else c.last
    if m[1] != "it" and c.pool is None and c.last not in ("last", "revealed", "moved"):
        fail("condition", m[0])
    return {"matches": [known("it", c), NAMED]}


def among(what, c, verb="revealed"):
    """ "Cards with the chosen name revealed this way" as a selector."""
    if verb == "revealed" and not live(c):
        return None
    return {"among": {"those": "last", "what": what}}


@phrases.NUMBERS.append
def revealed(t, c):
    """ "for each card of the chosen type revealed this way" """
    m = re.fullmatch(r"((?:[a-z]+ )?cards? (?:with the chosen name|with that name|of the chosen type)) revealed this way", t)
    s = m and among(exact_noun(m[1], "graveyard", c=c), c)
    return s and {"count_sel": s}


@fx.SENTENCES.append
def if_revealed(t, c, p, before):
    """ "If a card with the chosen name is revealed this way, search your library ..." """
    m = re.fullmatch(r"if a card with (?:the chosen|that) name (is revealed|was milled) this way, (.+)", t, re.I)
    if not m:
        return None
    if m[1].endswith("milled"):
        if not (before and isinstance(before[-1], dict) and "mill" in before[-1]):
            return None
        s = {"among": {"those": "moved", "what": NAMED}}
    else:
        s = among(NAMED, c)
    if s is None:
        return None
    c.it, c.pool = s, None
    return [{"if": {"is": {"at_least": [{"count_sel": s}, 1]}, "then": fx.joined(m[2], c, p)}}]


@fx.rule(r"(target player|target opponent|that player) chooses a card name")
def r_they_name(m, c, p):
    who = player(m[1], c)
    c.they = who
    return [{"choose": {"who": who, "what": {"name": "any"}}}]


@fx.rule(r"choose a nonland card name and a number greater than 0")
def r_name_and_number(m, c, p):
    """The number comes when the library is known, see below."""
    c.last = "name and number"
    return chosen.choices("a nonland card name")


@fx.SENTENCES.append
def counted(t, c, p, before):
    """A number that is larger than the library can't be right."""
    m = re.fullmatch(r"(target player) reveals their library", t, re.I)
    if m and c.last == "name and number":
        who = player(m[1].lower(), c)
        library = {"cards_in": {"zone": "library", "who": who}}
        before.append({"choose": {"what": {"number": [1, {"plus": [{"count_sel": library}, 1]}]}}})
        begin(c, who, "library")
        c.they = who
        return [{"reveal": library}]
    m = re.fullmatch(r"if that library contains exactly the chosen number of cards with the chosen name, (.+)", t, re.I)
    if m and live(c):
        n = {"count_sel": {"among": {"those": "last", "what": NAMED}}}
        exactly = {"all": [{"at_least": [n, "chosen_number"]}, {"not": {"at_least": [n, {"plus": ["chosen_number", 1]}]}}]}
        return [{"if": {"is": exactly, "then": fx.joined(m[1], c, p)}}]
    return None


@fx.SENTENCES.append
def dig(t, c, p, before):
    """ "Target player reveals cards from the top of their library until a card with that name is revealed. If it is, ..." """
    m = re.fullmatch(r"(target player) reveals cards from the top of their library until a card with that name is revealed", t, re.I)
    if m:
        c.they = player(m[1].lower(), c)
        return [{"dig_until": {"who": c.they, "until": NAMED}}]
    if re.fullmatch(r"if it is, that player puts the rest of the revealed cards into their graveyard and puts the card with the chosen name on top of their library", t, re.I) \
            and before and "dig_until" in before[-1]:
        # That card is on top as soon as the others are gone.
        return [{"if": {"is": {"at_least": [{"count_sel": "last"}, 1]}, "then": [{"put_into_graveyard": "rest"}]}}]
    return None


@fx.SENTENCES.append
def not_so(t, c, p, before):
    """ "If it doesn't, the player puts it into their graveyard." """
    m = re.fullmatch(r"if it doesn't, (?:the player|that player|they) (puts? it .+)", t, re.I)
    e = before[-1].get("if") if m and before and isinstance(before[-1], dict) else None
    if not e or e["is"] != {"matches": ["last", NAMED]} or "else" in e:
        return None
    return fx.sentence("Otherwise, that player " + m[1], c, p, before)


@fx.rule(r"choose a creature card name, then goad all creatures with a name chosen for ~")
def r_more_names(m, c, p):
    """The names that were chosen before count as well."""
    name = {"choose": {"what": {"name": {"type": "creature"}}, "adds": True}}
    return [name] + fx.joined("goad all creatures with the chosen name", c, p)


@fx.rule(r"exile all other cards revealed this way, and you lose 1 life for each of the exiled cards")
def r_spoils(m, c, p):
    if not c.pool or not c.pool.get("dug"):
        fail("exile", m[0])
    c.pool, c.it, c.moved, c.last = None, None, "exiled", "moved"
    return [{"exile": "rest"}, {"lose_life": {"amount": {"count_sel": "moved"}}}]


@fx.rule(r"exile (target nonland card from a graveyard), all other cards from graveyards with the same name as that card, and all permanents with the same name as that card")
def r_everywhere(m, c, p):
    one = phrases.target_phrase(m[1], c)
    same = {"shares": {"what": "name", "with": one}}
    return [{"exile": {"together": [one, {"cards_in": {"zone": "graveyard", "who": "each_player", "filter": same}}, {"each": same}]}}]


@fx.SENTENCES.append
def may_choose(t, c, p, before):
    m = re.fullmatch(r"you may choose a card type, then (.+)", t, re.I)
    return [{"may": {"do": chosen.choices("a card type") + fx.joined(m[1], c, p)}}] if m else None


@fx.rule(r"that player discards a card with that name")
def r_discard_one(m, c, p):
    if not live(c) or c.pool["zone"] != "hand":
        fail("discard", m[0])
    who = c.pool["who"]
    c.moved, c.it, c.last = None, "last", "discarded"
    return [pick("last", NAMED, who=who), {"discard_cards": "last"}]


@fx.rule(r"that player reveals their hand and exiles all cards with that name from their hand and graveyard")
def r_same_names(m, c, p):
    """The name of the target."""
    if not c.targets or len(c.targets) != 1:
        fail("name", m[0])
    who = {"controller_of": {"target": 0}}
    same = {"shares": {"what": "name", "with": {"target": 0}}}
    zones = [{"cards_in": {"zone": z, "who": who, "filter": same}} for z in ("hand", "graveyard")]
    c.pool, c.it, c.moved, c.last = None, None, "exiled", "moved"
    return [{"reveal": hand(who)}, {"exile": {"together": zones}}]


# ---- As it enters ----

@itself.rule(r"as ~ enters, look at an opponent's hand, then choose (an? .+)")
def i_look_first(conv, m, d, c):
    e = chosen.choices(m[1]) or fail("choice", m[0])
    chosen.as_enters(d, [{"choose": {"what": {"player": "each_opponent"}}}, {"look_at": hand("chosen_player")}] + e)


@itself.rule(r"as ~ enters, you and an opponent each choose (a card name .+)")
def i_both(conv, m, d, c):
    e = chosen.choices(m[1]) or fail("choice", m[0])
    both = {"together": ["you", "chosen_player"]}
    chosen.as_enters(d, [{"choose": {"what": {"player": "each_opponent"}}}, {"choose": {"who": both, **e[0]["choose"]}}])


@itself.rule(r"as ~ enters, each opponent reveals their hand\. you choose the name of a nonland card revealed this way")
def i_a_name_there(conv, m, d, c):
    seen = {"among": {"those": "last", "what": {"not": {"type": "land"}}}}
    chosen.as_enters(d, [{"reveal": hand("each_opponent")}, {"choose": {"what": {"name_of": seen}}}])
