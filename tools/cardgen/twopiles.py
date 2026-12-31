"""More kinds of piles: a face-down one and a face-up one, permanents in two
piles, and cards that are shuffled together so that nobody knows which is which."""
import re

import effects as fx
from phrases import N, begin, exact_noun, fail, group, known, player, target_phrase, value
from picking import DEST, an_opponent, choose_pile, goes, pick, top

CHOICE = r"(?P<who>your|their|an opponent's|that player's) choice"
MANY = r"(?:(" + N + r"|x|x plus one) )?cards?"


def in_piles(c, face_down=None):
    c.pool = {**(c.pool or {"who": "you", "zone": "exile", "mark": None}), "rest": True, "face_down": face_down}
    c.last, c.it, c.moved = "piles", None, None


@fx.rule(r"(?:(target opponent|that player|they|you) )?(looks? at|reveals?) the top " + MANY + r" of your library and separates? them into (a face-down pile and a face-up pile|two piles|two face-down piles)")
def p_look_and_separate(m, c, p):
    who = player((m[1] or "you").lower(), c)
    n = {"plus": ["x", 1]} if (m[3] or "").lower() == "x plus one" else value(m[3] or "one", c)
    begin(c, "you", "library")
    by = {"who": who} if who != "you" else {}
    if m[2].lower().startswith("reveal"):
        if m[4] != "two piles":
            fail("piles", m[0])
        in_piles(c)
        return [{"reveal": top("you", n)}, pick("last", any_number=True, **by)]
    out = [pick(top("you", n), any_number=True, **by)]
    if m[4] == "two piles":
        fail("piles", m[0])
    up = "face-up" in m[4]
    in_piles(c, "rest" if up else "both")
    return out + ([{"reveal": "last"}] if up else [])


@fx.rule(r"separates? all (.+?) into two piles")
def p_separate_all(m, c, p):
    t = m[1].lower()
    q = re.fullmatch(r"(.+?) (target player|that player) controls", t)
    if q:
        player(q[2], c)
        s = {"each": exact_noun(f"{q[1]} that player controls", c=c)}
    else:
        s = group(t, c)
    out = [pick(s, any_number=True)]
    in_piles(c)
    return out


@fx.rule(r"(.+ from (?:graveyards|your graveyard)) and separate them into two piles")
def p_exile_and_separate(m, c, p):
    out = fx.joined(m[1], c, p)
    if not (out and isinstance(out[-1], dict) and "exile" in out[-1]):
        fail("piles", m[0])
    in_piles(c)
    return out + [pick("moved", any_number=True)]


@fx.SENTENCES.append
def separated(t, c, p, before):
    """ "An opponent separates those cards into two piles", after they were exiled."""
    if c.pool or not re.fullmatch(r"an opponent separates those cards into two piles", t, re.I):
        return None
    if not (before and isinstance(before[-1], dict) and "exile" in before[-1]):
        return None
    who, first = an_opponent(c)
    in_piles(c)
    return first + [pick("moved", any_number=True, who=who)]


@fx.rule(r"(destroy|exile) (?:all \w+ in )?the pile of " + CHOICE + r"(?: and return the other (?P<to>.+))?")
def p_of_choice(m, c, p):
    first = choose_pile(m["who"].lower(), c)
    out = first + [{m[1].lower(): "last"}]
    if m["to"]:
        d = DEST.fullmatch(re.sub("^to the b", "onto the b", m["to"].lower())) or fail("piles", m[0])
        # What is exiled is `last`, but the other pile stays the `rest`.
        out.append(goes("rest", d, c))
    c.it = "last" if m[1].lower() == "destroy" else None
    c.last, c.moved = "moved", None
    return out


@fx.rule(r"that player sacrifices all \w+ in the pile of their choice")
def p_sacrifice_pile(m, c, p):
    out = choose_pile("their", c) + [{"controller_sacrifices": "last"}]
    c.last, c.moved, c.it = "moved", None, None
    return out


@fx.rule(r"put all cards from the pile of " + CHOICE + r" (?P<a>.+?) and the rest (?P<b>.+)")
def p_put_pile_of_choice(m, c, p):
    a, b = DEST.fullmatch(m["a"].lower()), DEST.fullmatch(m["b"].lower())
    if not a or not b:
        fail("piles", m[0])
    out = choose_pile(m["who"].lower(), c)
    c.pool = {**c.pool, "who": "each_player", "own": True}
    out += [goes("last", a, c), goes("rest", b, c)]
    for e in out:
        if a["yours"] and "put_onto_battlefield" in e:
            e["put_onto_battlefield"]["yours"] = True
    c.moved, c.it, c.last, c.pool = None, None, "moved", None
    return out


@fx.rule(r"you may play lands and cast spells from one of those piles")
def p_play_pile(m, c, p):
    out = choose_pile("you", c)
    c.last, c.it, c.moved, c.pool = "moved", None, None, None
    return out + [{"cast": {"what": "last", "play": True, "rest": True}}]


@fx.SENTENCES.append
def for_free(t, c, p, before):
    if re.fullmatch(r"if you cast a spell this way, you cast it without paying its mana cost", t, re.I) and before and \
            isinstance(before[-1], dict) and before[-1].get("cast", {}).get("play"):
        return []


@fx.rule(r"exile one of those piles")
def p_exile_one(m, c, p):
    out = choose_pile("you", c) + [{"exile": "last"}]
    c.last = "other pile"
    return out


@fx.SENTENCES.append
def search_pile(t, c, p, before):
    if c.last != "other pile" or not re.fullmatch(r"search the other pile for a card, put it into your hand, then shuffle the rest of that pile into your library", t, re.I):
        return None
    c.last, c.it, c.moved, c.pool = "moved", None, None, None
    out = [pick("rest"), {"return_to_hand": "last"}, {"shuffle": "you"}]
    if before and isinstance(before[-1], dict) and "if" in before[-1]:
        before[-1]["if"]["then"] += out
        return []
    return out


# ---- Piles that are shuffled ----

@fx.rule(r"exile (.+?) in a face-down pile(?:, shuffle that pile, then (manifest|cloak) (?:those cards|them))?")
def p_mix(m, c, p):
    t = m[1].lower()
    first = []
    some = re.fullmatch(r"any number of face-up (creatures you control) with disguise", t)
    q = re.fullmatch(r"(.+?) and the top " + MANY + r" of your library", t)
    if some:
        first = [pick({"each": {"all": [exact_noun(some[1], c=c), {"has_keyword": "disguise"}, {"not": "face_down"}]}}, any_number=True)]
        what = "last"
    elif q:
        one = target_phrase(q[1], c) if q[1].startswith("target ") else known(q[1], c)
        what = {"together": [one, top("you", value(q[2] or "one", c))]}
    elif t.startswith("all "):
        r = re.fullmatch(r"all (.+) from (target player's) graveyard", t) or fail("exile", m[0])
        what = {"cards_in": {"zone": "graveyard", "who": player(r[2][:-2], c), "filter": exact_noun(r[1], "graveyard", c=c)}}
    else:
        fail("exile", m[0])
    out = first + [{"exile_face_down": {"what": what}}]
    c.last, c.it, c.moved = "face-down pile", None, None
    if m[2]:
        out += [{"shuffle_pile": "last"}, {"manifest": {"what": "last", **({"cloak": True} if m[2].lower() == "cloak" else {})}}]
        c.last, c.it = "moved", "last"
    return out


@fx.SENTENCES.append
def back_on_top(t, c, p, before):
    """The pile is there if anything was exiled."""
    if c.last != "face-down pile" or not re.fullmatch(r"shuffle that pile and put it back on top of your library", t, re.I):
        return None
    c.last, c.it, c.moved = "moved", None, None
    return [{"put_on_library": {"what": "last", "random": True}}]


@fx.SENTENCES.append
def enter_tapped(t, c, p, before):
    if t.lower() != "they enter tapped" or not (before and isinstance(before[-1], dict) and "manifest" in before[-1]):
        return None
    before[-1] = {"manifest": {**before[-1]["manifest"], "tapped": True}}
    return []
