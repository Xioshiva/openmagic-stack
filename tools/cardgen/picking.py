"""Cards that are looked at or revealed, and choosing without a target: "you
may reveal a creature card from among them", "return a land you control"."""
import json
import re

import conditions
import effects as fx
import phrases
from conditions import at_least
from effects import PL
from phrases import N, begin, counter_kind, fail, known, player, value
from words import Unsupported, exact_noun, shuffled_in

TOP = r"(?:the top (?:(" + N + r"|x) )?cards? of|that many cards from the top of) (your|their|its owner's|its controller's|[a-z]+ (?:player|opponent|creature)'s(?: controller's| owner's)?) library"
HAND = r"(your|their|its owner's|its controller's|an opponent's|each opponent's|[a-z]+ (?:player|opponent|creature)'s(?: controller's| owner's)?) hand"
ORDER = r"(?: in (any|a random) order)?"
DEST = re.compile(
    r"(?:into (?P<owner>your|their|that player's|its owner's|their owners?'s?) (?P<zone>hand|graveyard)s?"
    r"|onto the battlefield(?P<tapped> tapped)?(?P<attacking> and attacking)?(?P<yours> under your control)?(?P<tapped2> tapped)?"
    r"(?: with (?P<counters>.+? counters?) on (?:it|them))?"
    r"|(?:back )?on (?:the )?(?P<end>top|bottom)(?: of (?P<library>your|their|that player's|its owner's|the|that) library)?" + ORDER.replace("(any", "(?P<order>any") +
    r"|back" + ORDER.replace("(any", "(?P<back>any") + r")$")
REST = re.compile(r"(?:the rest|the others?|the (?:other|remaining) cards?|(?:the rest|all) of the other cards|the rest of (?:them|those cards|the (?:revealed )?cards|the cards revealed this way)|"
                  r"(?:all|the) (?:other )?(?:revealed |exiled )?(?:instant and sorcery )?cards (?:(?:revealed|exiled) this way )?(?:that weren't|not|that you didn't)(?: put| cast)?(?: onto the battlefield| into your hand)?(?: this way)?|"
                  r"(?:all|the) other (?:revealed cards|cards revealed this way|cards))")
WHOLE = re.compile(r"(?:them|it|(?:each of )?those cards|each of them|that card|the card|the revealed cards?|the cards|all of them|(?:all |the |all the )?cards revealed this way|"
                   r"that [a-z]+ card|those [a-z]+ cards|the chosen cards?|the chosen creatures?)")
AMONG = (r"(?: from among (?:them|those cards|the (?:revealed |milled |exiled )?cards|the cards (?:revealed|milled|exiled) this way|cards (?:revealed|exiled) this way)| (?:revealed|milled|exiled) this way|"
         r" from (?:it|that hand|that player's hand))")
MANY = r"(?:(?P<upto>up to )?(?P<n>" + N + r"|x|that many)|(?P<any>any number of)|(?P<all>all|each))"


# ---- What is there to choose from ----

def whose(t, c):
    """ "your", "target opponent's" -> a selector and the effects before it"""
    t = t.lower()
    if t == "your":
        return "you", []
    if t == "an opponent's":
        return an_opponent(c)
    if t == "a":
        return "each_player", []
    if t == "their":
        return (c.they or fail("player", t)), []
    return player(t[:-2], c), []


def an_opponent(c):
    """You choose one of your opponents."""
    c.they = "chosen_player"
    return "chosen_player", [{"choose": {"what": {"player": "each_opponent"}}}]


def live(c):
    """Whether `last` is still everything that was looked at."""
    return c.pool and c.last is c.pool["mark"] and not c.pool["rest"]


def top(who, n):
    e = {}
    if who != "you":
        e["who"] = who
    if n != 1:
        e["count"] = n
    return {"top_cards": e}


@fx.rule(r"(?:you )?(look at|reveals?) " + TOP)
def p_top(m, c, p):
    who, first = whose(m[3], c)
    n = value("that many" if "that many" in m[0].lower() else m[2] or "one", c)
    begin(c, who, "library")
    return first + [{"look_at" if m[1].lower() == "look at" else "reveal": top(who, n)}]


@fx.rule(PL + r" reveals? the top (?:(" + N + r"|x) )?cards? of (?:their|your) library")
def p_they_reveal(m, c, p):
    who = player(m[1], c)
    n = value(m[2], c) if m[2] else 1
    begin(c, who, "library")
    return [{"reveal": top(who, n)}]


def hand(who):
    return {"cards_in": {"zone": "hand", "who": who}}


@fx.SENTENCES.append
def may_look(t, c, p, before):
    """Knowing more never hurts, so nobody is asked, unless something is done with it."""
    m = re.fullmatch(r"you may (look at .+)", t, re.I)
    if not m:
        return None
    out = fx.joined(m[1], c, p)
    c.glance = len(before) + len(out) - 1
    return out


@fx.SENTENCES.append
def may_reveal(t, c, p, before):
    m = re.fullmatch(r"you may (reveal " + TOP + ")", t, re.I)
    return [{"may": {"do": fx.joined(m[1], c, p)}}] if m else None


@fx.rule(r"(?:" + PL + r" )?reveals? (?:(up to )?(" + N + r"|x|a number of)|(any number of)) (.*?cards?)( at random)? (?:from|in) (?:their|your) hand(?: equal to (.+))?")
def p_reveal_some(m, c, p):
    who = player(m[1] or "you", c)
    n = (m[3] or "").lower()
    if (n == "a number of") != bool(m[7]) or "each_" in str(who):
        fail("reveal", m[0])
    n = 1 if m[4] else value(m[7] or m[3], c)
    f = exact_noun(m[5].lower(), "graveyard", c=c)
    begin(c, who, "hand")
    return [pick(hand(who), f, who=who if who != "you" else None, count=n, up_to=bool(m[2]), any_number=bool(m[4]), random=bool(m[6]), reveal=True)]


@fx.rule(r"(?:" + PL + r" )?(exiles?|manifests?) (?:(that many)|a number of|) ?cards from the top of (?:their|your) library(?: equal to (.+))?")
def p_exile_so_many(m, c, p):
    who = player(m[1] or "you", c)
    if bool(m[3]) == bool(m[4]) or "each_" in str(who):
        fail("exile", m[0])
    n = value(m[3] or m[4], c)
    if m[2].lower().startswith("manifest"):
        if who != "you":
            fail("manifest", m[0])
        return [{"manifest": {"what": top(who, n)}}]
    begin(c, who, "exile", "moved")
    return [{"exile": top(who, n)}]


@fx.rule(PL + r" exiles? the top (?:(" + N + r"|x) )?cards? of (?:their|your) library")
def p_exile_top(m, c, p):
    who = player(m[1], c)
    n = value(m[2], c) if m[2] else 1
    begin(c, who, "exile", "moved")
    return [{"exile": top(who, n)}]


@fx.rule(r"(?:the owner of (target .+?|that .+?)|(target .+?|that \w+|enchanted \w+)'s owner|its owner) shuffles it into their library")
def p_owner_shuffles(m, c, p):
    s = phrases.objects(m[1] or m[2] or "it", c)
    if isinstance(s, dict) and c.targets[s["target"]].get("max", 1) != 1:
        fail("shuffle", m[0])
    c.moved, c.it, c.they = None, None, {"owner_of": s}
    c.away = ("library", s)
    return [{"shuffle_into_library": s}]


@fx.rule(r"(?:" + PL + r" )?shuffles? (.+?) into (your|their|its owner's|their owner's|their owners') librar(?:y|ies)( from your graveyard)?(, then draws? that many cards)?")
def p_shuffle_these(m, c, p):
    """ "Shuffle up to two target cards from your graveyard into your library" """
    who = player(m[1] or "you", c)
    what, own = m[2].lower(), "your" if who == "you" else "their"
    if m[3].lower() == "your" and who != "you" or m[4] and what != "~" or "each_" in str(who) and "target" in what:
        fail("shuffle", m[0])
    if who != "you":
        c.they = who
    out = []
    for x in re.split(r" and ", what):
        q = re.fullmatch(r"(?:all|the) (.*?cards) from " + own + " (hand|graveyard)", x)
        if q:
            out.append({"cards_in": {"zone": q[2], "who": who, "filter": exact_noun(q[1], "graveyard", c=c)}})
        elif x in (own + " graveyard", own + " hand"):
            out.append({"cards_in": {"zone": x.split()[1], "who": who, "filter": "any"}})
        elif x == "~" or "target" in x:
            out.append(phrases.objects(x, c))
        else:
            fail("shuffle", m[0])
    c.moved = c.it = c.last = None
    if len(out) == 1 and "target" in out[0] and m[3].lower() in ("your", "their") and c.targets[out[0]["target"]].get("min", 1) != 1:
        out = [shuffled_in(out[0], who)]
    else:
        out = [{"shuffle_into_library": out[0] if len(out) == 1 else {"together": out}}]
    if m[5]:
        if "each_" in str(who):
            fail("shuffle", m[0])
        out.append({"draw": {**({"who": who} if who != "you" else {}), "count": {"count_sel": "last"}}})
    elif what.startswith("all "):
        c.last = "shuffled"
    return out


@fx.rule(r"(?:you )?look at " + HAND)
def p_look_at_hand(m, c, p):
    who, first = whose(m[1], c)
    begin(c, who, "hand")
    return first + [{"look_at": hand(who)}]


@fx.rule(PL + r" reveals? (?:their|your) hand")
def p_reveal_hand(m, c, p):
    who = player(m[1], c)
    begin(c, who, "hand")
    return [{"reveal": hand(who)}]


# ---- Choosing from it ----

def noun(t, c):
    """A noun with "with total mana value 4 or less" -> filter, limit"""
    limit = None
    m = re.fullmatch(r"(.+?) with total (power|toughness|mana value) (" + N + r"|x) or less", t)
    if m:
        t, limit = m[1], {"total": {"of": m[2].replace(" ", "_"), "at_most": value(m[3], c)}}
    m = re.fullmatch(r"(.+?) with different (name|mana value|power)s", t)
    if m:
        t, limit = m[1], {"different": m[2].replace(" ", "_")}
    if not re.search(r"\bcards?\b", t):
        fail("choice", t)
    return exact_noun(t, "graveyard", c=c), limit


def pick(source, what="any", **more):
    e = {"from": source}
    if what != "any":
        e["what"] = what
    e.update({k: v for k, v in more.items() if v not in (None, False) and (k, v) != ("count", 1)})
    return {"pick": e}


def choices(t, c, may, **more):
    """ "a creature card and/or a land card from among them" -> what to pick"""
    if not c.pool:
        fail("choice", t)
    t = t.lower().strip()
    if "dug" in c.pool and re.search(r"revealed this way|the revealed cards", t):
        source = "dug"
    elif c.pool["rest"]:
        # After digging, the cards that were found are to be had as well.
        source = "dug" if c.pool.get("dug") and not c.pool.get("sure") else "rest"
    elif live(c):
        source = "last"
    else:
        fail("choice", t)
    random = t.endswith(" at random")
    t = re.sub(r" at random$", "", t)
    t = re.sub(r"^any number of those (\w+ cards)$", r"any number of \1 from among them", t) if source == "dug" else t
    m = re.fullmatch(MANY + r"(?: of (?:them|those cards|the revealed cards|the cards))?", t)
    out = []
    if m and not (m["n"] in ("a", "an")):
        out.append(one_pick(m, "any", None, source, c, may, more))
    else:
        t, k = re.subn(AMONG + r"$", "", t)
        q = None if k else re.fullmatch(r"(.+?)" + AMONG + r"( .+)", t)
        if q:
            t, k = q[1] + q[2], 1
        if not k:
            fail("choice", t)
        parts = re.split(r",? and/or (?=an? |up to )|, (?=an? )|,? and (?=an? )", t)
        both = [re.fullmatch(MANY + r" (?P<noun>.+)", x) or fail("choice", t) for x in parts]
        for i, m in enumerate(both):
            f, limit = noun(m["noun"], c)
            out.append(one_pick(m, f, limit, "rest" if i else source, c, may or "and/or" in t, {**more, "more": i > 0}))
    if random:
        if len(out) > 1 or may:
            fail("choice", t)
        out[0]["pick"]["random"] = True
    c.pool = {**c.pool, "rest": True}
    c.moved, c.it, c.last = None, "last", "chosen"
    return out


def one_pick(m, f, limit, source, c, may, more):
    n = value(m["n"], c) if m["n"] else 1
    if limit and not (m["any"] or m["upto"] or may):
        fail("choice", m[0])
    if m["all"]:
        if may:
            fail("choice", m[0])
        return pick(source, f, all=True, **more)
    if m["any"]:
        return pick(source, f, any_number=True, limit=limit, **more)
    if may and not m["upto"] and n != 1:
        fail("choice", m[0])
    return pick(source, f, count=n, up_to=bool(may or m["upto"]), limit=limit, **more)


# ---- What happens to it ----

def goes(s, m, c, many=True):
    """The effect that puts these cards where the text says."""
    yours = c.pool is None or c.pool["who"] == "you"
    owner = m["owner"] or m["library"]
    if owner == "your" and not yours:
        fail("whose", m[0])
    if owner in ("their", "that player's") and yours:
        fail("whose", m[0])
    if m["zone"]:
        return {"return_to_hand" if m["zone"] == "hand" else "put_into_graveyard": s}
    if "battlefield" in m[0]:
        e = {"what": s}
        if m["tapped"] or m["tapped2"]:
            e["tapped"] = True
        if m["attacking"]:
            e["attacking"] = True
        if m["yours"] and not yours:
            e["yours"] = True
        elif not yours and c.pool and not c.pool.get("own"):
            fail("whose", m[0])
        if m["counters"]:
            q = re.fullmatch(r"(" + N + r"|x)(?: additional)? (.+?) counters?", m["counters"]) or fail("counters", m[0])
            e["counters"] = [[counter_kind(q[2], m[0]), value(q[1], c)]]
        return {"put_onto_battlefield": e}
    e = {"what": s}
    if m["end"] == "bottom":
        e["bottom"] = True
    if "random" in (m["order"] or m["back"] or ""):
        e["random"] = True
    return {"put_on_library": e}


VERB = re.compile(r"(puts?|reveals?|exiles?|chooses?|shuffles?) (.+)")
JOINT = re.compile(r", then |,? and then |, and |, | and ")


def part(t, c, may, verb="put", first=True, who=None, rest_too=False):
    """ "put one of them into your hand", "reveal a land card", "the rest into your graveyard" """
    m = VERB.fullmatch(t)
    if m:
        verb, t = m[1].rstrip("s"), m[2]
    elif first:
        fail("choice", t)
    more = {}
    if who:
        more["who"] = who
    if verb == "choose":
        return choices(t, c, may, **more)
    if verb == "shuffle":
        return shuffled(t, c)
    if verb == "reveal":
        q = re.fullmatch(r"(.+?),? and put (?:it|them|that card|those cards|the revealed cards?) (.+)", t)
        if not q:
            return choices(t, c, may, reveal=True, **more)
        d = DEST.fullmatch(q[2]) or fail("choice", t)
        out = choices(q[1], c, may, reveal=True, **more)
        return out + moved(d, c)
    if verb == "exile":
        what, d = t, None
    else:
        for d in (DEST.fullmatch(t[i.end():]) for i in re.finditer(r" ", t)):
            if d:
                break
        else:
            fail("choice", t)
        what = t[:-len(d[0]) - 1]
    if REST.fullmatch(what):
        if not c.pool or not c.pool["rest"] or may:
            fail("the rest", t)
        # After digging the found card may still be there as well.
        rest = "rest" if "dug" not in c.pool or c.pool.get("sure") else "dug"
        out = [{"exile": rest} if d is None else goes(rest, d, c)]
        c.moved, c.it, c.last = None, None, "moved"
        c.pool = {**c.pool, "rest": None}
        return out
    if WHOLE.fullmatch(what):
        if may:
            fail("choice", t)
        if what.startswith("the chosen") and c.last != "chosen" or "revealed" in what and what != "the revealed card" and not live(c) and not c.pool.get("dug"):
            fail("unclear", t)
        if c.pool and c.pool.get("dug") and c.pool["dug"] != 1 and rest_too and re.search("^those cards|^them", what):
            return moved(d or fail("choice", t), c, "last")  # "Put those cards into your hand and the rest ..."
        if c.pool and c.pool.get("dug") and re.search("revealed|^the cards|^all of|^those cards|^them", what):
            # "Until they reveal four land cards, then puts those cards into their graveyard" is about all of them.
            if c.pool["dug"] == 1 or "revealed" in what or d and d["zone"] == "graveyard":
                return moved(d or fail("choice", t), c, "dug")
            what = "those cards" if c.pool["dug"] != 1 and d and d[0].startswith(("onto", "into")) else fail("unclear", t)
        s = known("those cards" if re.search("revealed|chosen|^the card|^all of|^that|^those", what) else what, c)
        if s not in ("last", "picked") or d is None:
            fail("choice", t)
        return moved(d, c, s)
    out = choices(what, c, may, **more)
    return out + ([{"exile": "last"}] if d is None else moved(d, c)) if d is not None else out + exiled(c)


def shuffled(t, c):
    """ "shuffle the rest into your library" """
    m = re.fullmatch(r"(.+?)(?: of the revealed cards)? into (your|their) library", t)
    if not m or not REST.fullmatch(m[1]) or not c.pool or not c.pool["rest"] or (m[2] == "your") != (c.pool["who"] == "you"):
        fail("shuffle", t)
    who, zone, rest = c.pool["who"], c.pool["zone"], c.pool
    if "each_" in str(who):
        fail("shuffle", t)
    c.moved = c.it = c.last = None
    c.pool = {**c.pool, "rest": None}
    # Cards that were only looked at or revealed are in the library already.
    return [{"shuffle": who} if zone == "library" else {"shuffle_into_library": "rest" if "dug" not in rest or rest.get("sure") else "dug"}]


def exiled(c):
    c.moved, c.it, c.last = None, "last", "moved"
    c.pool = {**c.pool, "exiled": True}
    return [{"exile": "last"}]


def moved(d, c, s="last"):
    was = live(c)
    out = [goes(s, d, c)]
    c.moved, c.it, c.last = None, "last", "moved"
    if was or s == "dug":
        c.pool = {**c.pool, "rest": None}
    elif c.pool:
        c.pool = {**c.pool, "sure": True}
    return out


def moves(t, c, may=False, first=True, who=None):
    """One or more of these, joined."""
    saved = c.save()
    why = None
    try:
        return part(t, c, may, first=first, who=who)
    except Unsupported as e:
        why = e
        c.load(saved)
    for m in JOINT.finditer(t):
        a, b = t[:m.start()], t[m.end():]
        if may and not (REST.match(re.sub(r"^(put|exile) ", "", b))):
            continue
        try:
            return part(a, c, may, first=first, who=who, rest_too=bool(re.match(r"(?:put |exile )?the rest\b", b))) + moves(b, c, False, False, who)
        except Unsupported as e:
            why = e if REST.match(b) else why
            c.load(saved)
    raise why


@fx.rule(r"(?:(you|(?:that |the )?player|they|an opponent|target opponent|target player|each player|each opponent) )?((?:puts?|reveals?|exiles?|chooses?|shuffles?) .+)")
def p_moves(m, c, p):
    who = first = None
    low = (m[1] or "you").lower()
    if not c.pool or c.pool["rest"] is None and "last" != c.it:
        fail("choice", m[0])
    if low == "an opponent":
        who, first = an_opponent(c)
    elif low != "you":
        who = player("that player" if low == "the player" else m[1], c)
        if who == c.pool["who"]:
            c.pool = {**c.pool, "own": True}  # They put it there, so it is theirs.
    out = (first or []) + moves(m[2].lower(), c, who=who)
    if low.startswith("each"):
        # Nobody has to choose, so it is the same for all of them together.
        if any("pick" in e and not e["pick"].get("all") for e in out):
            fail("choice", m[0])
        for e in out:
            e.get("pick", {}).pop("who", None)
    return out


@fx.rule(r"put (?:a|the) card you put into your graveyard this way into your hand")
def p_milled(m, c, p):
    if c.event_word != "manifests dread":
        fail("unclear", m[0])
    c.it = c.moved = None
    return [{"return_to_hand": "that"}]


@fx.rule(r"return (.+? from among (?:them|the (?:milled|exiled) cards|those cards)) (?:(to your hand)|(to the battlefield)( tapped)?)")
def p_return(m, c, p):
    """ "Return a permanent card from among them to your hand." """
    to = "into your hand" if m[2] else "onto the battlefield" + (m[4] or "")
    return fx.one(f"put {m[1]} {to}", c, p)


@fx.SENTENCES.append
def may_choose(t, c, p, before):
    """ "You may put a land card from among them onto the battlefield." """
    m = re.fullmatch(r"(?:then,? )?you may ((?:put|reveal|exile|choose) .+)", t, re.I)
    if not m or not c.pool:
        return None
    saved = c.save()
    low = m[1].lower()
    try:
        # "You may put up to one land card ... and up to one Elf card ...": no need to ask twice.
        free = r"(?:up to|any number of)\b"
        return moves(low, c, may=not (re.match(r"put " + free, low) and re.search(r" and " + free, low)))
    except Unsupported:
        c.load(saved)
        return None


@fx.rule(r"put (it|that card|them|those cards|the revealed cards?) (.+)")
def p_put_it(m, c, p):
    """The same without anything to choose from: "exile it, then put it into your hand"."""
    d = DEST.fullmatch(m[2].lower()) or fail("put", m[0])
    if m[0].lower() == "put that card into your hand" and c.last == "moved" and not c.pool:
        return [{"return_to_hand": known(m[1], c)}]
    if d["back"] or "battlefield" in d[0] or not c.pool:
        fail("put", m[0])
    s = known(m[1], c)
    return [goes(s, d, c)]


@fx.rule(r"put (it|that card) (onto the battlefield(?: tapped)?) or (into your hand)")
def p_either(m, c, p):
    s = known(m[1], c)
    here, there = (moved(DEST.fullmatch(d.lower()), c, s) for d in (m[2], m[3]))
    return [{"may": {"do": here, "otherwise": there}}]


# ---- Discarding what was chosen ----

@fx.rule(PL + r" discards? (it|that card|them|those cards|the chosen cards?)")
def p_discard_it(m, c, p):
    who = player(m[1], c)
    if not c.pool or c.pool["zone"] != "hand" or c.last != "chosen" or who != c.pool["who"]:
        fail("discard", m[0])
    c.moved, c.it, c.last = None, "last", "discarded"
    return [{"discard_cards": "last"}]


@fx.rule(PL + r" discards? all ((?:.+? )?cards?\b.*)")
def p_discard_all(m, c, p):
    who = player(m[1], c)
    if not live(c) or c.pool["zone"] != "hand" or who != c.pool["who"]:
        fail("discard", m[0])
    f = exact_noun(m[2].lower().removesuffix(" revealed this way"), "graveyard", c=c)
    c.moved, c.it, c.last = None, "last", "discarded"
    return [{"discard_cards": {"among": {"those": "last", "what": f}}}]


# ---- Counting and asking ----

def revealed(t, c):
    """ "creature card revealed this way" """
    m = re.fullmatch(r"(?:the )?(?:number of )?(.*?cards?)(?: (?:you|that player|they))? (?:revealed|milled|exiled) this way", t)
    if not m or " of " in m[1] or not live(c) and not (c.pool and "dug" in c.pool):
        return None
    f = exact_noun(m[1], "graveyard", c=c)
    those = "last" if live(c) else "dug"
    return {"count_sel": those if f == "any" else {"among": {"those": those, "what": f}}}


@phrases.NUMBERS.append
def n_revealed(t, c):
    if t == "that many" and c.counted is True and not c.amount:
        return {"count_sel": "picked"}
    return revealed(re.sub(r"^the number of ", "", t), c)


@conditions.rule(conditions.QUANTITY + r"(.*?cards?) (?:is|are|was|were) (?:revealed|milled) this way")
def c_revealed(m, c):
    v = revealed(m[2] + " revealed this way", c) or fail("condition", m[0])
    return conditions.compare(v, *conditions.quantity(m["q"]))


@conditions.rule(r"you (didn't |did not |don't |)(?:put|reveal|exile)(?:ed|d)? (?:a|any) cards? (?:into your hand |from among them |onto the battlefield )?(?:this way|from among them)")
def c_picked(m, c):
    if not c.pool or c.last == c.pool["mark"]:
        fail("condition", m[0])
    r = at_least({"count_sel": "picked"}, 1)
    if "pick" not in str(c.acts):
        # Without a choice "picked" is what was looked at.
        if "onto the battlefield" not in m[0]:
            fail("condition", m[0])
        import landed
        r = at_least(landed.arrived("permanent", c), 1)
    return conditions.none(r) if m[1] else r


# ---- Permanents and cards that are chosen without a target ----

CHOSEN = re.compile(r"(?:(?P<upto>up to )?(?P<n>" + N + r"|x) |(?P<other>another) |(?P<any>any number of ))(?P<what>.+?)(?P<random> at random)?")
FROM = re.compile(r"(.*?\bcards?)( (?!at random\b).+?)?(?: at random)? (?:from|in) (your|their|that player's|target player's|target opponent's|a) (hand|graveyard)(?: (?:or|and/or|or their|or your) (hand|graveyard))?( .+)?")


# Other things that are chosen like that: (text, c) -> "picked", or None.
OTHERS = []


def chosen(t, c):
    """ "a land you control", "two cards from your hand" -> `picked`"""
    for f in OTHERS:
        s = f(t, c)
        if s is not None:
            return s
    m = CHOSEN.fullmatch(t)
    if not m or c.picks is None or "target" in t:
        return None
    kept = KEPT.fullmatch(t)
    if kept:
        return chosen_kept(kept, c)
    if c.picks:
        fail("two choices", t)
    what = m["what"]
    q = FROM.fullmatch(what)
    n = value(m["n"], c) if m["n"] else 1
    if q:
        who, first = whose(q[3], c)
        f, limit = noun(q[1] + (q[2] or "") + (q[6] or ""), c)
        source = {"cards_in": {"zone": q[4], "who": who}}
        if q[5]:
            source = {"together": [source, {"cards_in": {"zone": q[5], "who": who}}]}
        if m["other"]:
            fail("choice", t)
    else:
        yours = re.search(r"\b(you control|you own|they control|opponents? controls?|that player controls|you don't control)\b", what)
        if not (yours or m["random"]) or "card" in what or "player" in what or not yours and "opponent" in what:
            return None
        f = exact_noun(("another " if m["other"] else "") + what, c=c)
        source, f, limit = {"each": f}, "any", None
    if limit and not (m["any"] or m["upto"]):
        fail("choice", t)
    c.picks.append(pick(source, f, count=n, up_to=bool(m["upto"]), any_number=bool(m["any"]), limit=limit,
                        random=bool(m["random"] or q and " at random" in t)))
    c.counted = bool(m["any"] or m["upto"])
    c.moved, c.it = None, "picked"
    return "picked"


phrases.CHOSEN.append(chosen)


KEPT = re.compile(r"(an?|(?:up to )?(?:" + N + r")) (.*?cards?)( at random)? (?:that (?:was|were) )?exiled with (~|it)( at random)?")


def chosen_kept(m, c):
    """ "A card exiled with ~": the player may choose one of several."""
    if m[4] == "it" and c.it not in (None, "this"):
        fail("unclear", m[0])
    from players import in_exile
    up_to = m[1].startswith("up to ")
    e = pick(in_exile(m[2], c), "any", count=value(m[1].replace("up to ", ""), c), up_to=up_to, random=bool(m[3] or m[5]))
    c.picks.append(e)
    c.counted, c.moved, c.it = up_to, None, "picked"
    return "picked"


@fx.rule(r"choose (a player|an opponent) at random")
def p_random_player(m, c, p):
    c.they = "chosen_player"
    who = "each_player" if "player" in m[1].lower() else "each_opponent"
    return [{"choose": {"what": {"player": who}, "random": True}}]


@fx.rule(r"choose (.+)")
def p_choose(m, c, p):
    s = chosen(m[1].lower(), c)
    if s is None:
        fail("choice", m[0])
    c.last = "chosen"
    return []


def optional(do, c):
    """ "You may return a land you control": choosing none is the same as not
    doing it."""
    e = do[0].get("pick") if do and isinstance(do[0], dict) else None
    if e is None or len(do) != 2 or set(e) & {"up_to", "all", "random", "who", "count"} or not re.search('"(?:picked|last)"', json.dumps(do[1])):
        return None
    if not e.get("any_number"):
        e["up_to"] = True
    c.offer = None
    return do


fx.OPTIONAL.append(optional)


THEIR = re.compile(r"(?:(target player|target opponent|that player|each (?:other )?(?:player|opponent)(?: who [a-z' ]+?)?|they|an opponent) )?(exile|return|put|choose|tap|untap)s? (.+?)"
                   r"(?: (into .+|onto .+|on (?:the )?(?:top|bottom).*|to (?:its|their) owners?'?s? hands?|to their hand|to the battlefield(?: tapped)?(?: under their control)?))?", re.I)


@fx.rule(THEIR.pattern)
def p_their(m, c, p):
    """ "Each player exiles a card from their graveyard": they choose it."""
    low = (m[1] or "you").lower()
    if low == "you":
        fail("choice", m[0])
    if " who " in low:
        from theirs import people
        who, first = people(low, c) or fail("player", m[1]), []
    else:
        who, first = an_opponent(c) if low == "an opponent" else (player(m[1], c), [])
    many = low.startswith("each")
    if many:
        c.they = "that_player"
    all_of_them = re.fullmatch(r"(?:all|each) (?!of )(.+? cards?(?: of a type chosen this way)?) from their graveyard", m[3].lower())
    if all_of_them:
        # Nobody has to choose.
        s = {"cards_in": {"zone": "graveyard", "who": who, "filter": exact_noun(all_of_them[1], "graveyard", c=c)}}
    else:
        s = chosen(m[3].lower(), c)
        if s is None:
            fail("choice", m[0])
        c.picks[-1]["pick"] = {"who": who, **c.picks[-1]["pick"]}
    c.group = many
    if first:
        c.picks[:0] = first
    verb, to = m[2].lower(), (m[4] or "").lower()
    c.moved, c.it, c.last = None, "last", "moved"
    if verb == "choose" and not to:
        c.last = "chosen"
        return []
    if verb in ("exile", "tap", "untap") and not to:
        return [{verb: s}]
    if verb == "return" and to.endswith(("hand", "hands")):
        return [{"return_to_hand": s}]
    if verb == "return" and to.startswith("to the battlefield"):
        # Under its owner's control, which is the same player.
        if "graveyard" not in m[3].lower():
            fail("choice", m[0])
        verb, to = "put", re.sub(r"^to", "onto", to).replace(" under their control", "")
    d = DEST.fullmatch(to) if verb == "put" else None
    if not d or d["back"]:
        fail("choice", m[0])
    c.pool, pool = None, c.pool
    if d["zone"] or d["end"]:
        out = [{"put_on_library": {"what": s}}] if d["end"] else [{"return_to_hand" if d["zone"] == "hand" else "put_into_graveyard": s}]
        if d["end"] == "bottom":
            out[0]["put_on_library"]["bottom"] = True
        if d["order"] == "a random":
            fail("choice", m[0])
    else:
        out = [goes(s, d, c)]
        if d["yours"]:
            out[0]["put_onto_battlefield"]["yours"] = True
    c.pool = pool
    return out


@fx.rule(r"put (.+?) (from your hand(?: (?:or|and/or) graveyard)?) (onto the battlefield.*|on the bottom.*|on top.*|into your graveyard)")
def p_from_hand(m, c, p):
    s = chosen((m[1] + " " + m[2]).lower(), c) or fail("put", m[0])
    d = DEST.fullmatch(m[3].lower()) or fail("put", m[0])
    pool, c.pool = c.pool, None
    out = [goes(s, d, c)]
    c.pool = pool
    c.moved, c.it, c.last = None, "last", "moved"
    return out


@fx.rule(r"(target player|that player|target opponent|you|they)? ?shuffles?(?: (?:your|their) library)?")
def p_shuffle(m, c, p):
    if c.shuffles:
        fail("shuffle", m[0])
    return [{"shuffle": player(m[1], c) if m[1] else "you"}]


# ---- Two piles ----

def choose_pile(who, c):
    """Somebody chooses one of the two piles, which is `last` then."""
    if c.last != "piles":
        fail("piles", who)
    who, first = an_opponent(c) if who in ("an opponent", "an opponent's") else (("you" if who in ("you", "your") else c.they or fail("player", who)), [])
    e = {"who": who} if who != "you" else {}
    if c.pool.get("face_down"):
        e["face_down"] = c.pool["face_down"]
    c.last = "pile"
    return first + [{"choose_pile": e}]


@fx.rule(r"(?:(an opponent|target opponent|that player|you) )?separates? (?:them|those cards|the revealed cards) into two piles")
def p_piles(m, c, p):
    low = (m[1] or "you").lower()
    if not live(c):
        fail("piles", m[0])
    who, first = an_opponent(c) if low == "an opponent" else (player(low, c), [])
    c.pool = {**c.pool, "rest": True}
    c.last = "piles"
    c.it = c.moved = None
    return first + [pick("last", any_number=True, **({"who": who} if who != "you" else {}))]


@fx.rule(r"(?:(an opponent|target opponent|that player|that opponent|you) )?chooses? one of (?:those|the) piles")
def p_pile(m, c, p):
    low = (m[1] or "you").lower()
    who = "their" if low not in ("an opponent", "you") and player(low, c) else low
    return choose_pile(who, c)


@fx.rule(r"put (one|that) pile (.+?) and the other (.+)")
def p_put_piles(m, c, p):
    if c.last != ("pile" if m[1].lower() == "that" else "piles"):
        fail("piles", m[0])
    a, b = DEST.fullmatch(m[2].lower()), DEST.fullmatch(m[3].lower())
    if not a or not b:
        fail("piles", m[0])
    first = [] if c.last == "pile" else choose_pile("you", c)
    out = first + [goes("last", a, c), goes("rest", b, c)]
    c.moved, c.it, c.last = None, None, "moved"
    c.pool = {**c.pool, "rest": None}
    return out


def tidy(effects):
    """Looking at cards and choosing from them is one step."""
    out = []
    for e in effects:
        if isinstance(e, dict):
            e = {k: {a: tidy(b) if isinstance(b, list) else b for a, b in v.items()} if isinstance(v, dict) else v for k, v in e.items()}
            how = e.get("pick")
            if how and out and isinstance(out[-1], dict) and "look_at" in out[-1] and how["from"] == "last":
                how = {**how, "from": out.pop()["look_at"]}
                e = {"pick": how}
        out.append(e)
    return out


fx.FINISH.append(tidy)


@fx.rule(r"sacrifices? any number of (.+?)( you control)?")
def p_sacrifice_some(m, c, p):
    """ "Sacrifice any number of lands": you choose among yours."""
    if c.picks is None or c.picks:
        fail("choice", m[0])
    other = re.fullmatch(r"other (.+)", m[1])
    if chosen("any number of " + ("other " if other else "") + (other[1] if other else m[1]) + " you control", c) is None:
        fail("sacrifice", m[0])
    c.it, c.last, c.moved, c.counted = "last", "moved", None, "moved"
    return [{"sacrifice_objects": "picked"}]
