"""What the words before did: "creatures destroyed this way", "the life lost
this way", "if a land card was discarded this way".

The engine knows what the latest effect of a kind did (`moved`, `affected`), so
these words are read only if they are about that effect."""
import json
import pathlib
import re

import conditions
import effects as fx
import phrases
from conditions import QUANTITY, at_least, compare, none, quantity
from phrases import fail
from words import Unsupported, all_of, exact_noun

# Effects that move something, and what the text calls that.
MOVERS = {"destroy": "destroyed", "exile": "exiled", "exile_until_leaves": "exiled", "return_to_hand": "returned", "mill": "milled",
          "sacrifice": "sacrificed", "sacrifice_objects": "sacrificed", "controller_sacrifices": "sacrificed",
          "counter": "countered", "counter_into": "countered",
          "discard": "discarded", "discard_cards": "discarded", "put_into_graveyard": "put", "put_on_library": "shuffled"}
# Effects that do so much to somebody.
DOERS = {"damage": "dealt", "damage_divided": "dealt", "lose_life": "lost", "gain_life": "gained", "draw": "drawn"}
BURIES = ("destroyed", "sacrificed", "discarded", "milled", "put")

WAY = r"(?: this way)"
VERB = (r"(?P<verb>destroyed|countered|sacrificed|discarded|milled|exiled(?: from (?:your|their|that player's) (?:hand|graveyard|library))?|"
        r"returned(?: to (?:your|its owner's|their owners'|their owner's) hands?)?|"
        r"put into (?:a|your|their|its owner's|their owners'|that player's) graveyards?(?: from the battlefield)?)")
WHOSE = r"(?: (?P<whose>you|they|that player) controlled)?"
BY = r"(?: (?P<by>you|they|that player|the player|he or she|a player|each player))?"
THING = re.compile(r"(?:the |all |each )?(?P<what>[^\"]+?)" + WHOSE + r"(?: that (?:was|were)| that's been)?" + BY + " " + VERB + WAY)
CARDS = re.compile(r"\bcards?\b")


ACTIONS = {a["name"]: a["is"] for a in json.loads((pathlib.Path(__file__).parents[2] / "crates/core/src/actions.json").read_text())}


def inner(e, each=False):
    """The names of the effects in it, in the order in which they happen, and
    whether they happen once for each of several players or things."""
    for x in e if isinstance(e, list) else [e]:
        k = x if isinstance(x, str) else next(iter(x))
        v = {} if isinstance(x, str) else x[k]
        if k == "action":
            yield from inner(ACTIONS[v if isinstance(v, str) else next(iter(v))], each)
            continue
        if k in ("if", "may", "pay", "for_each", "repeat"):
            many = each or k in ("for_each", "repeat") or v.get("who", "you") != "you"
            for part in ("do", "then", "otherwise", "else"):
                yield from inner(v.get(part, []), many)
            continue
        yield k, each


def latest(c, kinds):
    """What the latest effect of these kinds did, or "unknown" if the engine
    doesn't tell the rest of the text."""
    for e in reversed(c.acts):
        found = [(k, each) for k, each in inner(e) if k in kinds]
        if found:
            k, each = found[-1]
            return "unknown" if each else kinds[k]
    return None


# Effects that leave `last` as it is.
QUIET = {"gain_life", "lose_life", "damage", "draw", "put_counters", "modify", "tap", "untap", "add_mana", "shuffle"}


def still_last(c):
    """Whether `last` is what the latest effect that moved something moved."""
    for e in reversed(c.acts):
        for k, _ in reversed(list(inner(e))):
            if k in MOVERS:
                return True
            if k not in QUIET:
                return False
    return False


def by_you(c, kinds):
    """Whether only you did it."""
    for e in reversed(c.acts):
        for d in reversed(list(fx.walk(e))):
            for k in d:
                if k in kinds:
                    return not isinstance(d[k], dict) or d[k].get("who", "you") == "you"
    return True


def of(who, card, c):
    """Those of this player, or nothing if they are the only ones."""
    if who == "you":
        return [] if by_you(c, MOVERS) else [{"owner": "you"} if card else {"controller": "you"}]
    who = c.they or fail("player", who)
    return [{"owned_by" if card else "controlled_by": who}]


def zone_of(verb):
    m = re.search(r"from \S+(?: player's)? (hand|graveyard|library)", verb)
    return m and m[1]


def moved(verb, c):
    """The selector for what "destroyed this way" is about, or None."""
    word = verb.split()[0]
    did = latest(c, MOVERS)
    if did is None:
        # It was a cost.
        return "paid" if c.cost == word and c.paid else None
    if word == "put":
        return {"moved_to": "graveyard"} if did in BURIES else None
    return "moved" if did == word else None


def those(t, c, now=False):
    """ "creatures you controlled that were destroyed this way" as a selector.
    With `now` it is about the cards that they are now."""
    m = THING.fullmatch(t)
    if not m:
        return None
    s = moved(m["verb"], c)
    if s is None:
        return None
    what = m["what"]
    if re.search(r"\b(?:this way|opponents?|players?)\b", what):
        fail("this way", t)
    card = CARDS.search(what)
    f = exact_noun(what, "stack" if m["verb"] == "countered" else "graveyard" if card else "battlefield", c=c)
    more = []
    if m["whose"]:
        more = [{"controller": "you"} if m["whose"] == "you" else {"controlled_by": c.they or fail("player", t)}]
    if m["by"] in ("you", "they", "that player", "the player", "he or she"):
        # "The cards you discarded this way", when others did so, too.
        more += of(m["by"], card, c)
    if m["verb"] == "returned to your hand":
        more.append({"owner": "you"})
    if zone_of(m["verb"]):
        more.append({"in_zone": zone_of(m["verb"])})
    if now:
        if s == "paid" or latest(c, MOVERS) == "sacrificed" or more or not still_last(c):
            fail("this way", t)
        where = [{"in_zone": "graveyard"}] if s != "moved" else []
        if "your graveyard" in m["verb"] and latest(c, MOVERS) != "milled":
            where.append({"owner": "you"})
        s = "last"
        f = all_of([f] + where)
    elif card and s != "paid" and latest(c, MOVERS) in ("destroyed", "sacrificed"):
        f = all_of([f, {"not": "token"}] + more)
    else:
        f = all_of([f] + more)
    return s if f == "any" else {"among": {"those": s, "what": f}}


# ---- Numbers ----

DAMAGED = r"(?:that (?:was|were) )?dealt damage"


def affected(t, c):
    """ "opponents who drew a card this way", "creatures dealt damage this way" """
    did = latest(c, DOERS)
    if re.fullmatch(r"(?:each )?(?:opponents?|players?) " + DAMAGED + WAY, t) and did == "dealt":
        return {"except": ["affected", {"each": "any"}]}
    if re.fullmatch(r"(?:each )?(?:opponents?|players?) who (?:drew a card|drew cards|drew one or more cards)" + WAY, t) and did == "drawn":
        return "affected"
    if re.fullmatch(r"(?:each )?(?:opponents?|players?) who lost life" + WAY, t) and did == "lost":
        return "affected"
    m = re.fullmatch(r"(?:each )?(.+?) " + DAMAGED + WAY, t)
    if m and did == "dealt":
        return {"among": {"those": "damaged", "what": exact_noun(m[1], c=c)}}
    return None


QUALITIES = r"(power|toughness|mana value)"


@phrases.NUMBERS.append
def number(t, c):
    if "this way" not in t:
        return None
    t = re.sub(r"^(?:the )?(?:total )?number of ", "", t)
    did = latest(c, DOERS)
    if re.fullmatch(r"(?:the )?(?:amount of |total )?life (?:you |they )?lost" + WAY, t):
        return {"done_to": "affected"} if did == "lost" else None
    if re.fullmatch(r"(?:the )?(?:amount of |total )?life (?:you )?gained" + WAY, t):
        return {"done_to": "affected"} if did == "gained" else None
    if re.fullmatch(r"(?:the )?(?:amount of |total )?damage dealt" + WAY, t):
        return {"done_to": "affected"} if did == "dealt" else None
    if re.fullmatch(r"(?:the )?(?:amount of )?excess damage dealt(?: to (?:that|the) \w+)?" + WAY, t):
        return {"excess_on": "affected"} if did == "dealt" else None
    if re.fullmatch(r"cards? (?:you |they )?(?:drawn|drew)" + WAY, t):
        return {"done_to": "affected"} if did == "drawn" else None
    if re.fullmatch(r"the greatest number of cards a player discarded" + WAY, t):
        return {"alike": {"of": "moved", "what": "owner"}} if latest(c, MOVERS) == "discarded" else None
    m = re.fullmatch(r"(?:the )?(?:total )?" + QUALITIES + r" of (.+)", t)
    if m:
        s = those(m[2], c)
        return s and {m[1].replace(" ", "_") + "_of": s}
    m = re.fullmatch(r"(?:the )?(?:greatest|highest) " + QUALITIES + r" among (.+)", t)
    if m:
        s = those(m[2], c)
        return s and {"greatest": {"of": s, "what": m[1].replace(" ", "_")}}
    m = re.fullmatch(r"(?:different )?(card type|color|mana value|name)s? among (.+)", t)
    if m:
        s = those(m[2], c)
        return s and {"kinds": {"of": s, "what": m[1].replace(" ", "_")}}
    s = affected(t, c) or those(t, c)
    return s and {"count_sel": s}


# ---- Objects ----

@phrases.GROUPS.append
def all_those(t, c):
    """ "all creature cards exiled this way", "each creature dealt damage this way" """
    m = re.fullmatch(r"(?:each|all)(?: of)?(?: the)? (.+" + WAY + ")", t)
    if not m:
        return None
    s = affected(m[1], c)
    if s is None:
        s = those(m[1], c, now=True)
    if s is None or s == "affected":
        return None
    c.moved, c.it = None, s
    return s


@phrases.CHOSEN.append
def one_of_those(t, c):
    """ "a creature card put into a graveyard this way" """
    from picking import pick
    m = re.fullmatch(r"(?:(up to )?(" + phrases.N + r"|x)|(any number of)|one of the) (.+" + WAY + ")", t)
    if not m or c.picks is None or c.picks:
        return None
    s = those(m[4], c, now=True)
    if s is None:
        return None
    n = phrases.value(m[2], c) if m[2] else 1
    source, f = (s["among"]["those"], s["among"]["what"]) if isinstance(s, dict) else (s, "any")
    c.picks.append(pick(source, f, count=n, up_to=bool(m[1]), any_number=bool(m[3])))
    c.counted = bool(m[1] or m[3])
    c.moved, c.it = None, "picked"
    return "picked"


# ---- Conditions ----

@conditions.rule(QUANTITY + r"(?P<what>[^\"]+?)" + WHOSE + r" (?:(?:is|are|was|were) (?:" + VERB + r"|put into (?P<exile>exile))|(?P<dies>dies|die))" + WAY)
def c_moved(m, c):
    verb = m["verb"] or ("exiled" if m["exile"] else "put into a graveyard")
    what = ("other " if m["q"] == "another" else "") + m["what"]
    s = those(f"{what}{' ' + m['whose'] + ' controlled' if m['whose'] else ''} {verb} this way", c) or fail("condition", m[0])
    return compare({"count_sel": s}, *quantity(m["q"]))


@conditions.rule(r"(?P<who>you|they|that player|the player) (?P<no>didn't |don't |did not |doesn't )?(?P<verb>sacrifice|discard|exile|mill|destroy|return)(?:s|d|ed)? "
                 + QUANTITY + r"(?P<what>[^\"]+?)(?P<hand> to (?:your|its owner's) hand)?" + WAY)
def c_did(m, c):
    if m["hand"] and m["verb"] != "return":
        fail("condition", m[0])
    verb = {"return": "returned", "sacrifice": "sacrificed", "discard": "discarded", "exile": "exiled", "mill": "milled", "destroy": "destroyed"}[m["verb"]]
    if m["q"] == "another" or m["who"] != "you" and verb in ("exiled", "destroyed", "returned"):
        fail("condition", m[0])
    by = " " + m["who"] if verb in ("sacrificed", "discarded", "milled") else ""
    s = those(f"{m['what']}{by} {verb} this way", c) or fail("condition", m[0])
    r = compare({"count_sel": s}, *quantity(m["q"]))
    return none(r) if m["no"] else r


@conditions.rule(r"(?:it|(~)|(?:that|the) (?:creature|permanent|artifact|enchantment|land|token|planeswalker|card|spell)) (?:(?:is|was) (destroyed|exiled|sacrificed|discarded|countered|put into a graveyard)|dies)" + WAY)
def c_it_moved(m, c):
    if m[1] and not c.targets:
        # "Destroy this creature unless you pay ..."
        if not any(d.get("destroy") == "this" for e in c.acts for d in fx.walk(e)):
            fail("condition", m[0])
    elif any("max" in t for t in c.targets) or len(c.targets) != 1:
        fail("condition", m[0])
    s = moved(m[2] or "put into a graveyard", c) or fail("condition", m[0])
    return at_least({"count_sel": s}, 1)


@conditions.rule(r"(?:an?|one or more) (?P<what>[^\"]+?)s? (?:is|are|was|were) dealt damage" + WAY)
def c_damaged(m, c):
    s = affected(f"{m['what']} dealt damage this way", c) or fail("condition", m[0])
    return at_least({"count_sel": s}, 1)


@conditions.rule(r"excess damage (?:is|was) dealt(?: to (?:an?|that|the) (?:permanent|creature|planeswalker)(?: or planeswalker| or creature)?)?" + WAY)
def c_excess(m, c):
    if latest(c, DOERS) != "dealt":
        fail("condition", m[0])
    return at_least({"excess_on": "affected"}, 1)


WHEN = re.compile(r"when ((?:you|a|an|one or more|that|the|excess)\b.+?" + WAY + r"), (.+)", re.I)


# Words that ask what something was.
ASKS = {"controller_of", "owner_of", "power_of", "toughness_of", "mana_value_of", "create_copy", "same_name_as", "count_sel", "kinds"}


def uses(e, what, key=None):
    """Whether these effects ask what "that" was, and whether they do something with it."""
    if e == what:
        return key in ASKS, key not in ASKS
    was = now = False
    for k, v in e.items() if isinstance(e, dict) else ((key, x) for x in e) if isinstance(e, list) else ():
        a, b = uses(v, what, key if k in ("of", "among", "those") else k)
        was, now = was or a, now or b
    return was, now


MOVED_ONE = re.compile(r"\b(?:discard|sacrifice|exile|mill)s? an? |^an? .+ (?:is|was) (?:discarded|sacrificed|exiled|milled|destroyed) ", re.I)


def only_one(c):
    """Whether the latest effect that moved something moved one thing at most."""
    for e in reversed(c.acts):
        for d in reversed(list(fx.walk(e))):
            for k in set(d) & set(MOVERS):
                v = d[k]
                if isinstance(v, dict) and "target" in v:
                    return c.targets[v["target"]].get("max", 1) == 1
                if isinstance(v, dict) and "top_cards" in v:
                    return v["top_cards"].get("count", 1) == 1 and v["top_cards"].get("who", "you") == "you"
                return isinstance(v, dict) and k in ("discard", "mill", "sacrifice") and v.get("count", 1) == 1 and "each" not in str(v.get("who")) or v == "this"
    return False


@fx.SENTENCES.append
def when(t, c, p, before):
    """ "When you discard a nonland card this way, ..." """
    m = WHEN.fullmatch(t)
    if not m or not before:
        return None
    cond = conditions.condition(m[1], c)
    if not MOVED_ONE.search(m[1]) or not only_one(c):
        return [{"if": {"is": cond, "then": [fx.reflexive(m[2], c, p)]}}]
    # "That card" and "its mana value" are about the one that was discarded.
    saved = c.save()
    c.it, c.moved, c.last = "moved", None, "moved"
    out = fx.reflexive(m[2], c, p)
    if uses(out, "moved")[1]:
        c.load(saved)
        c.it, c.moved, c.last = "last" if still_last(c) else fail("unclear", t), None, "moved"
        out = fx.reflexive(m[2], c, p)
        if uses(out, "last")[0] and latest(c, MOVERS) not in ("discarded", "milled"):
            fail("unclear", t)
    return [{"if": {"is": cond, "then": [out]}}]


@phrases.GROUPS.append
def the_chosen(t, c):
    """ "each creature chosen this way" """
    if re.fullmatch(r"(?:each|all|the) (?:creature|permanent|card|land|artifact)s? chosen this way", t) and c.last == "chosen" and c.it in ("last", "picked"):
        c.moved = None
        return c.it
    return None
