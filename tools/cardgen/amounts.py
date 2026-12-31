"""More or fewer tokens, counters and life than there would be."""
import re

import conditions
import statics
import tokens
from phrases import N, fail
from words import KIND, all_of, any_of, counter_kind, exact_noun, number, type_filter

TIMES = {"twice": 2, "three times": 3, "double": 2}
ORDINARY = r"clue|food|treasure|map|blood|junk|gold|mutagen|lander|powerstone"


# ---- Tokens ----

def of_tokens(t):
    """ "one or more artifact tokens", "a Clue, Food, or Treasure token" """
    m = re.fullmatch(r"one or more (.*?)tokens", t)
    if m:
        what = m[1].strip()
        return "any" if not what else exact_noun(what)
    m = re.fullmatch(r"an? (.+) token", t)
    if m:
        return exact_noun(m[1])
    fail("tokens", t)


def new_tokens(t, was, c, p):
    """What is created instead."""
    low = t.lower()
    m = re.fullmatch(r"(twice|three times) that many of those tokens", low)
    if m:
        return {"times": TIMES[m[1]]}
    m = re.fullmatch(r"those tokens plus an additional (\w+) token", low)
    if m and re.fullmatch(ORDINARY, m[1]):
        return {"also": [tokens.token(m[1] + " token", c, p)]}
    m = re.fullmatch(r"those tokens plus (an additional|an?|that many) (.+? tokens?(?: .+)?)", t, re.I)
    if m:
        e = {"also": [tokens.token(m[2], c, p)]}
        return {**e, "as_many": True} if m[1].lower() == "that many" else e
    m = re.fullmatch(r"(?:that many|an?) (.+? tokens?(?: .+)?)", t, re.I)
    if m and " token and a" not in low:
        return {"into": [tokens.token(m[1], c, p)]}
    if low == "one of each":
        return {"into": [tokens.token(x + " token", c, p) for x in re.findall(ORDINARY, was)]}
    m = re.fullmatch(r"an? (\w+) token and an? (\w+) token", low)
    if m:
        return {"into": [tokens.token(x + " token", c, p) for x in m.groups()]}
    fail("tokens", t)


@statics.rule(r"if (?:(?P<you>you would create|an effect would create) (?P<a>.+? tokens?)(?P<mine> under your control)?|"
              r"(?P<b>one or more .*?tokens) would be created(?P<yours> under your control)?), "
              r"(?:it creates |instead create |create )?(?P<new>.+?)(?: are created)?(?: instead)?")
def s_tokens(m, c, p):
    if bool(m["you"]) and m["you"].lower().startswith("an effect") and not m["mine"]:
        fail("tokens", m[0])
    if "instead" not in m[0].lower():
        fail("tokens", m[0])
    was = (m["a"] or m["b"]).lower()
    e = {} if m["you"] or m["yours"] else {"who": "any"}
    what = of_tokens(was)
    if what != "any":
        e["what"] = what
    return [{"change_tokens": {**e, **new_tokens(m["new"], was, c, p)}}]


# ---- Counters ----

def how_many(t, kind, half):
    """ "twice that many of each of those kinds of", "that many plus one +1/+1" """
    kinds = r"(?: (?:of (?:each of )?those(?: kinds of)?|" + (re.escape(kind) if kind else "(?!)") + r"))?"
    m = re.fullmatch(r"(twice|three times|half) that many" + kinds, t)
    if m:
        if (m[1] == "half") != half:
            fail("counters", t)
        return {"half": True} if half else {"times": TIMES[m[1]]}
    m = re.fullmatch(r"that many plus (" + N + r")(?: additional)?" + kinds, t)
    if m and not half:
        return {"plus": number(m[1])}
    m = re.fullmatch(r"that many" + kinds + r" (?:counters )?minus (" + N + r")", t)
    if m and not half:
        return {"plus": -number(m[1])}
    fail("counters", t)


def places(t, c):
    """What gets them: filters for permanents, and which players."""
    if t == "a permanent or player":
        return "any", "any"
    who = None
    m = re.fullmatch(r"(.+?) or on yourself", t)
    if m:
        t, who = m[1], "you"
    if t == "~":
        return "this", who
    m = re.fullmatch(r"an? ([a-z]+), ([a-z]+), or ([a-z]+) you control", t)
    if m:
        return all_of([any_of([type_filter(x) or exact_noun(x) for x in m.groups()]), {"controller": "you"}]), who
    return exact_noun(re.sub(r"^an? ", "", t), c=c), who


@statics.rule(r"if (?:(?P<by>an effect|you|an opponent) would put one or more (?P<a>(?:\S+ )?)counters on (?P<on>.+?)|"
              r"one or more (?P<b>(?:\S+ )?)counters would be put on (?P<on2>.+?)), "
              r"(?:it puts |they put |put |you put )?(?P<much>(?:twice|three times|half|that many)[^,]*?) counters?(?P<minus> minus one)?"
              r"(?: are put)? on (?:it|that [a-z ]+?|~) instead(?P<half>, rounded down)?")
def s_counters(m, c, p):
    word = (m["a"] or m["b"] or "").strip()
    kind = counter_kind(word, m[0]) if word else None
    on, who = places((m["on"] or m["on2"]).lower(), c)
    e = how_many(m["much"].lower() + (m["minus"] or ""), word, bool(m["half"]))
    if kind:
        e["kind"] = kind
    by = (m["by"] or "").lower()
    if by == "an effect":
        e["not_costs"] = True
    elif by:
        e["by"] = {"you": "you", "an opponent": "opponent"}[by]
    out = [{"change_counters": {"on": on, **e}}]
    if who:
        out.append({"change_player_counters": {"who": who, **e}})
    return out


@statics.rule(r"if you would get one or more (?:counters|(?P<energy>\{E\})), you get (?P<much>twice that many|that many plus one)"
              r"(?: \{E\}| of each of those kinds of counters)? instead")
def s_your_counters(m, c, p):
    e = how_many(m["much"].lower(), "", False)
    if m["energy"]:
        e["kind"] = "energy"
    return [{"change_player_counters": {"who": "you", **e}}]


# ---- Life ----

@statics.rule(r"if (?P<who>you|an opponent|a player) would (?P<way>gain|lose) life(?P<turn> during your turn)?(?P<if> while you have (?P<n>\d+) or less life)?, "
              r"(?:you|they|that player) (?:gains?|loses?) (?:(?P<times>twice|three times) that much life|that much life plus (?P<plus>" + N + r")|(?P<none>no life)) instead")
def s_life(m, c, p):
    who = {"you": "you", "an opponent": "opponent", "a player": "any"}[m["who"].lower()]
    e = {} if who == "you" else {"who": who}
    if m["none"]:
        e["times"] = 0
    elif m["times"]:
        e["times"] = TIMES[m["times"].lower()]
    else:
        e["plus"] = number(m["plus"])
    if m["turn"]:
        e["if"] = "your_turn"
    if m["if"]:
        e["if"] = conditions.compare({"life_of": "you"}, "<=", int(m["n"]))
    return [{"change_life_gain" if m["way"].lower() == "gain" else "change_life_loss": e}]


@statics.rule(r"if (?P<who>you|an opponent) would gain life, (?P<do>draw that many cards|that player loses that much life) instead")
def s_other_life(m, c, p):
    if m["do"].lower().startswith("draw"):
        do = [{"draw": {"count": "that_much"}}]
    else:
        do = [{"lose_life": {"who": "that_player", "amount": "that_much"}}]
    e = {} if m["who"].lower() == "you" else {"who": "opponent"}
    return [{"change_life_gain": {**e, "instead": do}}]
