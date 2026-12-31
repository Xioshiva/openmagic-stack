"""Cards that are exiled face down, who may look at them, and "the exiled card"
that some permanent has kept."""
import re

import effects as fx
import players
from permissions import permission, tidy
from phrases import counter_kind, fail
from statics import rule as static
from words import all_of, exact_noun

FACE_DOWN = re.compile(r"(\bexiles?\b(?: (?!face down\b)[^ .\"]+)*?) face down\b(?:( and looks? at (?:it|them))\b)?"
                       r"(?: with an? ([a-z ]+?) counter on it)?", re.I)
WHILE = r"for as long as (?:it|they|that card|those cards) remains? exiled"
CARDS = r"(?:it|them|that card|those cards|the exiled cards?|the cards exiled this way)"
LOOK = re.compile(r"(?:(" + WHILE + r"), )?you may look at (" + CARDS + r")(?: (" + WHILE + r")| any time| at any time)?", re.I)
LOOK_AND_PLAY = re.compile(r"(.*\b)?(you may )look at and (play|cast) (" + CARDS + r"\b.*)", re.I)


def exiled_here(effects):
    """The effects that exile something face up."""
    return [e for e in fx.walk(effects) if "exile" in e]


def let_look(before, t):
    """You may look at what the latest effect exiled face down."""
    all_ = [e["exile_face_down"] for e in fx.walk(before) if "exile_face_down" in e]
    if len(all_) != 1:
        fail("look", t)
    if all_[0].setdefault("seen_by", "you") != "you":
        fail("look", t)


def face_down(t, c, p, before):
    """ "Exile the top card of your library face down." """
    all_ = list(FACE_DOWN.finditer(t))
    if not all_ or '"' in t or re.search(r"\bbattlefield(?: (?:under|its|your|their|owner's|owners'|control))* face down", t, re.I):
        return None
    if len(all_) > 1 or len(re.findall(r"\bexil", t, re.I)) != 1:
        fail("face down", t)
    m = all_[0]
    words = re.sub(r"\bexile one$", "exile one of them", m[1], flags=re.I)
    # Who looks at a card and exiles it then may look at it again (rule 406.3).
    words = re.sub(r"\ba card from the top of your library$", "the top card of your library", words, flags=re.I)
    seen = m[2] or re.search(r"\b(?:look at|search)\b", t, re.I) or c.pool and re.search(r"\b(?:of them|them|those cards|it)$", words)
    if re.search(r"\b(?:looks at|searches)\b", t, re.I):
        fail("face down", t)
    after = t[m.end():]
    if after.lower() == " for each opponent you have":
        words, after = words.replace("the top card", "the top x cards"), ", where x is the number of opponents you have"
    out = fx.sentence(t[:m.start()] + words + after, c, p, before)
    found = exiled_here(out)
    if len(found) != 1:
        fail("face down", t)
    e = {"what": found[0].pop("exile")}
    if seen:
        e["seen_by"] = "you"
    found[0]["exile_face_down"] = e
    if m[3]:
        if found[0] not in out:
            fail("face down", t)
        out.insert(out.index(found[0]) + 1, {"put_counters": {"on": "last", "kind": counter_kind(m[3], t)}})
    return out


def not_cast(t, c, p, before):
    """ "If ..., you may cast the exiled card. Put it into your hand if it wasn't cast this way." """
    if not re.fullmatch(r"put (?:the exiled card|it|that card) into your hand if it wasn't cast this way", t, re.I) or not before or "if" not in before[-1]:
        return None
    e = before[-1]["if"]
    if e.get("else") or len(e["then"]) != 1 or "cast" not in e["then"][0]:
        fail("face down", t)
    card = e["then"][0]["cast"]["what"]
    if card not in ("last", "picked"):
        fail("face down", t)
    back = {"return_to_hand": "picked"}
    e["then"].append({"if": {"is": {"not": {"at_least": [{"count_sel": "last"}, 1]}}, "then": [back]}})
    e["else"] = [back]
    return []


def this_way(t, c, p, before):
    """ "You may play it ... Mana of any type can be spent to cast spells this way." """
    m = (re.fullmatch(r"mana of any (type|color) can be spent to cast (?:(?:a spell|spells) this way|those spells|them)", t, re.I)
         or re.fullmatch(r"if you cast a spell this way, you may spend mana as though it were mana of any (type|color) to cast it", t, re.I))
    if not m:
        return None
    all_ = [e["may_play"] for e in fx.walk(before) if "may_play" in e]
    if len(all_) != 1 or "any_mana" in all_[0]:
        fail("may play", t)
    all_[0]["any_mana"] = m[1].lower()
    return []


# piles.py writes the last one for "each player exiles all cards from their hand".
HANDS = re.compile(r"(?:(target player|target opponent|that player) exiles all cards from their hand|exile all cards from (each player|each opponent)'s hand(?= and draws))"
                   r"(?P<draw>,? (?:and|then) draws (?:(?P<n>seven)|that many) cards)?", re.I)
HANDS_BACK = re.compile(r"at the beginning of the next end step, each player discards their hand and returns to their hand each card they exiled this way", re.I)


def hands(t, c, p, before):
    """ "Each player exiles all cards from their hand and draws seven cards." """
    if HANDS_BACK.fullmatch(t):
        if c.last != "hands":
            fail("unclear", t)
        back = [{"discard": {"who": "each_player", "count": 999}}, {"return_to_hand": "picked"}]
        return [{"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": back}}]
    m = HANDS.fullmatch(t)
    if not m:
        return None
    who = players.who_is(m[1] or m[2], c) if not (m[1] or "").lower().startswith("target") else fx.player(m[1], c)
    if m["draw"] and str(who).startswith("each_") and not m["n"]:
        fail("that many", t)
    c.moved, c.it, c.last = None, "picked", "hands" if m["draw"] else "moved"
    # `picked` stays while they draw.
    out = [{"pick": {"from": {"cards_in": {"zone": "hand", "who": who}}, "all": True}}, {"exile": "last"}]
    if m["draw"]:
        out.append({"draw": {"who": who, "count": fx.value(m["n"], c) if m["n"] else {"count_sel": "picked"}}})
    return out


SCROLL = r"put that many cards from the top of your library into your hand"


@fx.rule(SCROLL)
def e_as_many(m, c, p):
    if not c.counted or c.amount:
        fail("that many", m[0])
    c.moved, c.it, c.last = None, None, "swapped"
    return [{"return_to_hand": {"top_cards": {"count": {"count_sel": "picked"}}}}]


@fx.rule(r"look at the exiled cards and put them on top of your library in any order")
def e_back_on_top(m, c, p):
    if c.last != "swapped":
        fail("unclear", m[0])
    c.moved, c.it, c.last = None, None, "moved"
    return [{"look_at": "picked"}, {"put_on_library": {"what": "picked"}}]


def may_look(t, c, p, before):
    """ "You may look at that card for as long as it remains exiled." """
    m = LOOK.fullmatch(t)
    if m and (m[1] or m[3] or " any time" in t):
        let_look(before, t)
        return []
    m = LOOK_AND_PLAY.fullmatch(t)
    if m:
        let_look(before, t)
        return fx.sentence((m[1] or "") + m[2] + m[3] + " " + m[4], c, p, before)
    return None


# These sentences are read before "You may play that card" and the like.
fx.SENTENCES[:0] = [face_down, hands, not_cast, this_way, may_look]


LOOK_AT = (r"you may look at (?P<what>(?:the )?cards exiled with ~|face-down creatures .+?)(?: any time| at any time)?"
           r"(?:, and (?P<more>you may (?:play|cast) .+? from among) those cards(?P<how>.*))?")


def look_at(m, c):
    t = m["what"].lower()
    if "exiled" not in t and m["more"]:
        fail("line", m[0])
    f = "exiled_with_this" if "exiled" in t else all_of(["face_down", exact_noun(t.replace("face-down ", ""), c=c)])
    out = [("you", [{"may_look_at": f}], None)]
    if m["more"]:
        who, e, cond = permission(m["more"] + " cards exiled with ~" + m["how"], c)
        out.append((who, [{"may_play": tidy(e)}], cond))
    return out


@static(LOOK_AT)
def s_look(m, c, p):
    return players.rules_for(look_at(m, c))


@fx.rule(r"until end of turn, " + LOOK_AT + "|" + LOOK_AT.replace("?P<what>", "").replace("?P<more>", "").replace("?P<how>", "") + " until end of turn")
def r_look(m, c, p):
    t = re.sub(r"^until end of turn, | until end of turn$", "", m[0], flags=re.I)
    return players.rules_for(look_at(re.fullmatch(LOOK_AT, t, re.I), c), until="end_of_turn")


THE_CARD = (r"(?P<verb>return|put) (?P<which>the exiled cards?|(?P<one>a) card(?P<own> you own)? exiled with (?:~|it)) "
            r"(?:to|into|onto) (?P<to>(?:its|their) owners?'?s? hands?|your hand|(?:its|their) owners?'?s? graveyards?|the battlefield)(?P<yours> under your control)?")


@fx.rule(THE_CARD)
def p_the_card(m, c, p):
    """What this permanent exiled some time ago."""
    if c.last in ("moved", "exiled") or c.moved is not None:
        fail("unclear", m[0])
    s = players.in_exile("cards", c)
    if m["own"]:
        s["cards_in"]["who"] = "you"
    to = m["to"].lower()
    if to == "your hand" and not m["own"]:
        fail("exiled cards", m[0])
    out = []
    if m["one"]:
        out, s = [{"pick": {"from": s}}], "last"
    c.moved, c.it, c.last = None, "last", "moved"
    if "battlefield" in to:
        return out + [{"put_onto_battlefield": {"what": s, **({"yours": True} if m["yours"] else {})}}]
    return out + [{"return_to_hand" if "hand" in to else "put_into_graveyard": s}]


@fx.rule(r"turn (the exiled cards?|all cards exiled with (?:~|it)) face up")
def p_turn_up(m, c, p):
    if c.last in ("moved", "exiled"):
        fail("unclear", m[0])
    s = players.in_exile("cards", c)
    c.moved, c.it, c.last = None, "last", "moved"
    # Everybody sees them, and "it" is what was turned up.
    return [{"turn_face_up": s}, {"reveal": s}]
