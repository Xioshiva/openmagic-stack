"""Turns the sentences of an effect into the engine's targets and effects."""
import json
import re

from words import (COLORS, KEYWORDS, SUBTYPES, TYPES, Unsupported, all_of, any_of, exact_noun, noun_phrase, number,
                   type_filter, word_filter)

N = r"(?:a|an|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fifteen|twenty|\d+)"
KW = "|".join(sorted(KEYWORDS, key=len, reverse=True))
PT = r"([+-](?:\d+|x))/([+-](?:\d+|x))"
# Counters that come with rules of their own, which the engine does not have.
RULE_COUNTERS = set("stun shield finality loyalty defense lore level time rad".split()) | set(KEYWORDS)
MANA = r"(?:\{[^{}]+\})+"

ORDINARY_TOKENS = {
    "treasure": {"name": "Treasure", "types": ["artifact"], "subtypes": ["Treasure"], "colors": [], "abilities": [
        {"activated": {"cost": ["tap", "sacrifice_this"],
                       "do": {"effects": [{"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"]}}]}}}]},
    "food": {"name": "Food", "types": ["artifact"], "subtypes": ["Food"], "colors": [], "abilities": [
        {"activated": {"cost": [{"mana": "{2}"}, "tap", "sacrifice_this"],
                       "do": {"effects": [{"gain_life": {"amount": 3}}]}}}]},
    "clue": {"name": "Clue", "types": ["artifact"], "subtypes": ["Clue"], "colors": [], "abilities": [
        {"activated": {"cost": [{"mana": "{2}"}, "sacrifice_this"], "do": {"effects": [{"draw": {}}]}}}]},
    "gold": {"name": "Gold", "types": ["artifact"], "subtypes": ["Gold"], "colors": [], "abilities": [
        {"activated": {"cost": ["sacrifice_this"],
                       "do": {"effects": [{"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"]}}]}}}]},
    "blood": {"name": "Blood", "types": ["artifact"], "subtypes": ["Blood"], "colors": [], "abilities": [
        {"activated": {"cost": [{"mana": "{1}"}, "tap", {"discard": {}}, "sacrifice_this"],
                       "do": {"effects": [{"draw": {}}]}}}]},
    "map": None, "powerstone": None, "junk": None, "lander": None,
}


class Tokens:
    """Every token definition that some card needs."""

    def __init__(self):
        self.defs = {}

    def add(self, d):
        d = {k: v for k, v in d.items() if v is not None}
        d["token"] = True
        key = d["name"]
        if key.lower() not in ORDINARY_TOKENS:
            pt = f" {d['power']}/{d['toughness']}" if "power" in d else ""
            col = " " + ("".join(d["colors"]) or "C")
            kw = "".join(" " + (k if isinstance(k, str) else "-".join(map(str, *k.items()))) for k in d.get("keywords", []))
            extra = "" if d["types"] == ["creature"] else " " + " ".join(d["types"])
            subs = "" if d["name"] == " ".join(d.get("subtypes", [])) else " " + " ".join(d.get("subtypes", []))
            sup = "".join(" " + s for s in d.get("supertypes", []))
            key = d["name"] + pt + col + sup + extra + subs + kw
            if d.get("abilities"):
                n = 1
                while f"{key} #{n}" in self.defs and self.defs[f"{key} #{n}"]["abilities"] != d["abilities"]:
                    n += 1
                key = f"{key} #{n}"
        d = {"id": key, **d}
        self.defs[key] = d
        return key


class Ctx:
    """What earlier words of the same ability have introduced."""

    def __init__(self, tokens, it=None, they=None, spell=False, amount=False, instants=False, about_spell=False, pair=None):
        self.pair = pair      # the other creature of "~ blocks a creature"; "it" is not clear then
        self.targets = []
        self.tokens = tokens
        self.it = it          # what "it" means
        self.they = they      # what "that player" means
        self.spell = spell
        self.amount = amount  # whether "that much" means something
        self.x = None         # "where X is ..."
        self.has_x = False
        self.moved = None     # `it` was moved by the previous effect, so it is `last` now
        self.last = None      # what `last` holds: "tokens", "moved" ...
        self.instants = instants  # "that spell" is an instant or sorcery
        self.about_spell = about_spell  # `that` is a spell on the stack
        self.paid = False     # a sacrifice was part of the cost
        self.group = False
        self.branch = False   # inside "if ..., ..."

    def target(self, kind, lo=1, hi=1, another=False, divide=None):
        t = {"what": kind}
        if lo != 1:
            t["min"] = lo
        if hi != 1:
            t["max"] = hi
        if another:
            t["another"] = True
        if divide is not None:
            t["divide"] = divide
        self.targets.append(t)
        return {"target": len(self.targets) - 1}


def fail(what, text):
    raise Unsupported(f"{what}: {text}")


# ---- Numbers ----

def value(t, c):
    """ "three", "X", "the number of creatures you control" ... """
    t = t.strip().lower()
    n = number(t)
    if n is not None:
        return n
    if t == "x":
        if c.x is not None:
            return c.x
        c.has_x = True
        return "x"
    if t in ("that much", "that many") and c.amount:
        return "that_much"
    if t.startswith("twice "):
        return {"times": [2, value(t[6:], c)]}
    m = re.fullmatch(r"(.+) plus (one|two|three|\d+)", t) or None
    if m:
        return {"plus": [value(m[1], c), number(m[2])]}
    m = re.fullmatch(r"(one|two|three|\d+) plus (.+)", t)
    if m:
        return {"plus": [number(m[1]), value(m[2], c)]}
    m = re.fullmatch(r"(?:the )?(?:total )?number of (.+)", t)
    if m:
        return count(m[1], c)
    m = re.fullmatch(r"(?:the )?(power|toughness|mana value) of (.+)", t)
    if m:
        return {m[1].replace(" ", "_") + "_of": known(m[2], c)}
    m = re.fullmatch(r"(~|it|that creature|that card|that spell|that permanent|the sacrificed (?:creature|permanent|artifact))(?:'s|s) "
                     r"(power|toughness|mana value)", t)
    if m:
        return {m[2].replace(" ", "_") + "_of": known(m[1], c)}
    if t in ("your life total",):
        return {"life_of": "you"}
    fail("value", t)


def count(t, c):
    """What stands after "the number of" or "for each"."""
    t = t.strip().lower()
    t = re.sub(r"^other ", "other ", t)
    if t in ("card in your hand", "cards in your hand"):
        return {"hand_size_of": "you"}
    if t in ("cards in that player's hand", "card in that player's hand") and c.they:
        return {"hand_size_of": c.they}
    if t in ("opponents you have", "opponent you have", "opponent"):
        return {"count_sel": "each_opponent"}
    m = re.fullmatch(r"(\+1/\+1|-1/-1|[a-z]+) counters? on (~|it|that creature)", t)
    if m:
        return {"counters_on": {"on": known(m[2], c), "kind": m[1]}}
    m = re.fullmatch(r"(.+?) in (your|all|each player's|that player's|each opponent's|your opponents') graveyards?", t)
    if m:
        who = {"your": "you", "all": "each_player", "each player's": "each_player", "that player's": c.they}.get(
            m[2], "each_opponent")
        if who is None:
            fail("count", t)
        return {"count_sel": {"cards_in": {"zone": "graveyard", "who": who, "filter": exact_noun(m[1], "graveyard")}}}
    if t.startswith(("card", "time", "color", "basic land type", "different", "creature that died")):
        fail("count", t)
    return {"count": exact_noun(re.sub(r" on the battlefield$", "", t))}


def times(v, n):
    return v if n == 1 else n if v == 1 else {"times": [n, v]}


def signed(t, c):
    v = value(t[1:], c)
    if t[0] == "+":
        return v
    return -v if isinstance(v, int) else {"times": [-1, v]}


# ---- Who and what ----

def known(t, c):
    """An object that has been mentioned before; no new targets."""
    t = t.strip().lower()
    if t == "~":
        return "this"
    if t in ("enchanted creature", "equipped creature", "enchanted permanent", "enchanted land", "enchanted artifact"):
        return "host"
    if t in ("it", "that creature", "that permanent", "that card", "that land", "that artifact", "that spell", "that token",
             "them", "those creatures", "that enchantment", "they", "itself", "the creature", "the token", "those tokens",
             "those permanents", "the tokens", "those cards", "that planeswalker"):
        if c.last == "sacrificed" and c.paid and t in ("that card", "that creature", "that permanent", "it"):
            fail("unclear", t)
        if c.pair and c.it == "that" and not t.startswith("that"):
            fail("unclear", t)
        if c.it is None or (c.it == "this" and t not in ("it", "they", "itself", "them")):
            fail("unclear", t)
        return c.it
    if t in ("the sacrificed creature", "the sacrificed permanent", "the sacrificed artifact") and c.last == "sacrificed":
        return "last"
    fail("object", t)


def player(t, c):
    t = t.strip().lower()
    simple = {"you": "you", "each opponent": "each_opponent", "each player": "each_player", "your opponents": "each_opponent",
              "each other player": "each_opponent", "target player": "any", "target opponent": "opponent",
              "players": "each_player"}
    if t in simple:
        s = simple[t]
        if t.startswith("target"):
            s = c.target({"player": s})
        if t != "you":
            c.they = s if t.startswith("target") else None
            c.group = not t.startswith("target")
        return s
    if t in ("that player", "they", "defending player", "that opponent", "the player") and c.they:
        return c.they
    m = re.fullmatch(r"(.+?)(?:'s|s'?|s) (controller|owner)", t)
    if m and m[1] in ("it", "that creature", "that permanent", "that spell", "~", "enchanted creature", "that land",
                      "that artifact", "enchanted land", "enchanted permanent", "that card", "that enchantment"):
        c.they = {m[2] + "_of": known(m[1], c)}
        return c.they
    m = re.fullmatch(r"the (controller|owner) of (that .+|enchanted .+)", t)
    if m:
        c.they = {m[1] + "_of": known(m[2], c)}
        return c.they
    fail("player", t)


def target_phrase(t, c):
    """Everything with the word "target". Returns a selector or None."""
    low = t.lower().strip()
    if low == "any target":
        return c.target("any_target")
    if low == "any other target":
        return c.target("any_target", another=True) if c.targets else fail("target", t)
    m = re.fullmatch(r"(?:each of )?(?:(up to )?(" + N + r"|x) (other )?|(another |other )?)target (.+)", low)
    m2 = re.fullmatch(r"any number of target (.+)", low)
    if not m and not m2:
        return None
    if m2:
        lo, hi, other, what = 0, 99, False, m2[1]
    else:
        if m[2] == "x":
            fail("X targets", t)
        n = number(m[2]) if m[2] else 1
        lo, hi, other, what = (0 if m[1] else n), n, bool(m[3] or m[4]), m[5]
    if what in ("creature, player, or planeswalker", "creatures, players, and/or planeswalkers", "targets"):
        return c.target("any_target", lo, hi)
    extra = []
    another = False
    if other:
        if c.targets:
            another = True
        elif c.spell:
            fail("target", t)
        else:
            extra = ["other"]
    m = re.fullmatch(r"(.+?) (?:from|in|of) (your|a|an opponent's|target player's|that player's|target opponent's|graveyards?) ?"
                     r"(?:graveyards?)?", what)
    if m and ("card" in m[1]) and "graveyard" in what:
        side = {"your": [{"owner": "you"}], "a": [], "an opponent's": [{"owner": "opponent"}]}.get(m[2])
        if side is None or m[1].startswith("card named"):
            fail("target", t)
        f = all_of([exact_noun(m[1], "graveyard")] + side + extra)
        return c.target({"card_in": {"zone": "graveyard", "filter": f}}, lo, hi, another)
    if "graveyard" in what or "exile" in what:
        fail("target", t)
    m = re.fullmatch(r"(.*?)spells?( .+)?", what)
    if m:
        if re.search(r"\babilit", what) or "that" in (m[2] or ""):
            fail("target", t)
        return c.target({"spell": all_of([exact_noun(what, "stack")] + extra)}, lo, hi, another)
    if what in ("player", "players", "opponent", "opponents"):
        s = c.target({"player": "any" if what.startswith("player") else "opponent"}, lo, hi, another)
        c.they = s
        return s
    if "ability" in what or "player" in what:
        fail("target", t)
    f = exact_noun(what)
    if "card" in re.findall(r"[a-z]+", what):
        fail("target", t)
    return c.target({"permanent": all_of([f] + extra)}, lo, hi, another)


def objects(t, c):
    """Targets, groups or things mentioned before. Becomes the new "it"."""
    low = t.lower().strip()
    s = target_phrase(low, c)
    if s is None:
        m = re.fullmatch(r"(?:each|all) (.+)", low)
        if m:
            if re.search(r"\b(cards?|spells?|players?|opponents?(?! controls?\b)|tokens? created)\b", m[1]):
                fail("group", t)
            s = {"each": exact_noun(m[1])}
        else:
            s = known(low, c)
            if s in ("this", "host") and s != c.it:
                c.it, c.moved = s, None
            return "last" if c.moved is not None and s == c.moved else s
    c.moved = None
    c.it = s
    return s


def recipient(t, c):
    """Who is dealt damage."""
    low = t.lower().strip()
    if re.search(r"target", low) and low not in ("target player", "target opponent"):
        s = target_phrase(low, c)
        if s is not None:
            c.it = s
            if "player" in low and "planeswalker" in low:
                fail("target", t)
            return [s]
    m = re.fullmatch(r"each creature and each (player|opponent)", low)
    if m:
        return [{"each": {"type": "creature"}}, "each_" + m[1]]
    m = re.fullmatch(r"(any target|target [a-z ]+?) and (" + N + r"|x) damage to (.+)", low)
    if m:
        first = recipient(m[1], c)
        c.second = value(m[2], c)
        return first + [("second", x) for x in recipient(m[3], c)]
    m = re.fullmatch(r"(each .+?) and (each .+|you|~)", low)
    if m:
        return recipient(m[1], c) + recipient(m[2], c)
    try:
        return [player(low, c)]
    except Unsupported:
        if low == "it" and c.it is None:
            raise
        return [objects(low, c)]


# ---- Conditions ----

def condition(t, c):
    t = t.strip().lower()
    at_least = lambda a, b: {"at_least": [a, b]}
    if t in ("it was kicked", "~ was kicked", "this spell was kicked"):
        return "kicked"
    if t in ("it's your turn",):
        return "your_turn"
    if t in ("it's not your turn", "it isn't your turn"):
        return {"not": "your_turn"}
    m = re.fullmatch(r"you control (?:(" + N + r") or more )?(?:(an?|another|no|fewer than \w+) )?(.+)", t)
    if m and not re.search(r"\b(than|with the|greatest)\b", m[3]):
        f, rest = noun_phrase(("another " if m[2] == "another" else "") + m[3])
        if not rest and (m[1] or m[2]) and not (m[1] and m[2]):
            f = {"count": all_of([f, {"controller": "you"}])}
            if m[2] == "no":
                return {"not": at_least(f, 1)}
            if m[2] and m[2].startswith("fewer"):
                n = number(m[2].split()[-1])
                return {"not": at_least(f, n)} if n else fail("condition", t)
            return at_least(f, number(m[1]) if m[1] else 1)
    m = re.fullmatch(r"an opponent controls (?:an?|(" + N + r") or more) (.+)", t)
    if m and not m[1] and " more " not in t and "than" not in t:
        return at_least({"count": all_of([exact_noun(m[2]), {"controller": "opponent"}])}, 1)
    m = re.fullmatch(r"you have (\w+) or (more|less) life", t)
    if m and number(m[1]) is not None:
        n = number(m[1])
        return at_least({"life_of": "you"}, n) if m[2] == "more" else {"not": at_least({"life_of": "you"}, n + 1)}
    m = re.fullmatch(r"you control (\w+) or fewer (.+)", t)
    if m and number(m[1]) is not None:
        return {"not": at_least({"count": all_of([exact_noun(m[2]), {"controller": "you"}])}, number(m[1]) + 1)}
    if t == "you have no cards in hand":
        return {"not": at_least({"hand_size_of": "you"}, 1)}
    m = re.fullmatch(r"you have (\w+) or (more|fewer) cards in hand", t)
    if m and number(m[1]) is not None:
        n = number(m[1])
        return at_least({"hand_size_of": "you"}, n) if m[2] == "more" else {"not": at_least({"hand_size_of": "you"}, n + 1)}
    m = re.fullmatch(r"(?:there are )?(" + N + r") or more (.*?cards?) (?:are )?in your graveyard", t)
    if m:
        return at_least(count(m[2] + " in your graveyard", c), number(m[1]))
    m = re.fullmatch(r"there (?:is|are) (an?|" + N + r" or more) (.+?) counters? on (~|it)", t)
    if m:
        n = number(m[1].split()[0])
        return at_least({"counters_on": {"on": known(m[3], c), "kind": m[2]}}, n)
    m = re.fullmatch(r"(~|it|enchanted creature|equipped creature|that creature) (?:has|had) (no|an?|" + N + r" or more) (\S+) counters? on it", t)
    if m:
        v = {"counters_on": {"on": known(m[1], c), "kind": m[3]}}
        return {"not": at_least(v, 1)} if m[2] == "no" else at_least(v, number(m[2].split()[0]))
    m = re.fullmatch(r"(~|it|enchanted creature|equipped creature|that creature|enchanted permanent|that card)(?: is|'s|'re| was) (not )?(.+)", t)
    if m:
        s = known(m[1], c)
        if s in ("this", "host") and s != c.it:
            c.it, c.moved = s, None
        p = m[3]
        f = None
        if p in ("tapped", "untapped", "attacking", "blocking"):
            f = word_filter(p)
        elif p in COLORS or p in ("legendary", "colorless", "multicolored"):
            f = word_filter(p)
        elif re.match(r"an? ", p):
            f = exact_noun(re.sub(r"^an? ", "", p), "graveyard" if "card" in p else "battlefield")
        if f is not None:
            r = {"matches": [s, f]}
            return {"not": r} if m[2] else r
    m = re.fullmatch(r"x is (\d+) or (more|less)", t)
    if m:
        c.has_x = True
        return at_least("x", int(m[1])) if m[2] == "more" else {"not": at_least("x", int(m[1]) + 1)}
    m = re.fullmatch(r"(~|it|that creature)'s power is (\d+) or greater", t)
    if m:
        return at_least({"power_of": known(m[1], c)}, int(m[2]))
    fail("condition", t)


# ---- Tokens ----

def token(t, c, parse_ability):
    """ "1/1 white Soldier creature token with flying" -> token id. """
    t = re.sub(r"\btokens\b", "token", t.strip())
    low = t.lower()
    m = re.fullmatch(r"(treasure|food|clue|gold|blood|map|powerstone|junk|lander) token", low)
    if m:
        d = ORDINARY_TOKENS[m[1]]
        return c.tokens.add(dict(d)) if d else fail("token", t)
    legend = None
    m = re.fullmatch(r"([A-Z][^,]+), a legendary (.+)", t)
    if m:
        legend, t = m[1], m[2]
    m = re.fullmatch(r"(legendary )?(\d+)/(\d+) ((?:(?:white|blue|black|red|green|colorless)(?:, and |, | and )?)+) "
                     r"([A-Z][A-Za-z' -]*?) ((?:enchantment |artifact |land )*)creature token(?: named ([^\"]+?))?(?: with (.+))?", t)
    if not m:
        fail("token", t)
    if legend or m[1]:
        fail("token", t)
    subs = []
    for w in m[5].split():
        if w.lower() not in SUBTYPES:
            fail("token", t)
        subs.append(SUBTYPES[w.lower()])
    d = {"name": m[7] or " ".join(subs), "types": m[6].split() + ["creature"], "subtypes": subs,
         "colors": [COLORS[w] for w in re.findall(r"[a-z]+", m[4]) if w in COLORS],
         "power": int(m[2]), "toughness": int(m[3])}
    if m[8]:
        kws, abilities = granted(m[8], c, parse_ability)
        if kws:
            d["keywords"] = kws
        if abilities:
            d["abilities"] = abilities
    return c.tokens.add(d)


def split_list(t):
    return [x for x in re.split(r", and |, | and ", t) if x]


def granted(t, c, parse_ability):
    """ 'flying, vigilance, and "{T}: Draw a card."' -> keywords, abilities """
    abilities = []

    def quoted(m):
        kws, abil, extra = parse_ability(m[1])
        if extra:
            fail("granted ability", t)
        abilities.extend(abil)
        kwq.extend(kws)
        return "@"
    kwq = []
    t = re.sub(r'"([^"]+)"', quoted, t.strip().rstrip("."))
    kws = []
    for k in split_list(t.lower()):
        if k == "@":
            continue
        kws.append(keyword(k))
    return kws + kwq, abilities


def keyword(k):
    if k in KEYWORDS:
        return KEYWORDS[k]
    m = re.fullmatch(r"protection from (white|blue|black|red|green)", k) or re.fullmatch(
        r"from (white|blue|black|red|green)", k)
    if m:
        return {"protection": {"color": COLORS[m[1]]}}
    m = re.fullmatch(r"protection from (creatures|artifacts|enchantments|multicolored|monocolored|colorless|everything|[a-z]+)", k)
    if m:
        f = "any" if m[1] == "everything" else word_filter(m[1]) or type_filter(m[1])
        if f and m[1] != "everything":
            return {"protection": f}
    m = re.fullmatch(r"(ward|equip|cycling) (" + MANA + ")", k)
    if m:
        return {m[1]: check_mana(m[2].upper())}
    m = re.fullmatch(r"toxic (\d+)", k)
    if m:
        return {"toxic": int(m[1])}
    fail("keyword", k)


def check_mana(s):
    for sym in re.findall(r"\{([^{}]+)\}", s):
        if not re.fullmatch(r"\d+|X|[WUBRGC]|[WUBRG]/[WUBRG]", sym):
            fail("mana symbol", "{" + sym + "}")
    if s.count("X") and False:
        fail("mana", s)
    return s


# ---- Sentences ----

RULES = []


def rule(pattern):
    rx = re.compile(pattern, re.I)

    def deco(f):
        RULES.append((rx, f))
        return f
    return deco


DUR = r"(?: until end of turn| this turn)"
WHAT = r"(.+?)"


@rule(r"(?:(~|it|that creature|enchanted creature|equipped creature|" + WHAT + r") )?deals? (.+?) damage to (.+)")
def r_damage(m, c, p):
    src, amount, to = m[1], m[3], m[4]
    if amount.startswith("damage"):
        fail("damage", m[0])
    source = None
    if src and src.lower() == "it" and c.spell:
        # In "if this spell was kicked, it deals 5 damage" it is the spell.
        if c.it is not None and not c.branch:
            fail("unclear", m[0])
        src = None
    if src and src.lower() != "~":
        if re.match(r"target ", src, re.I):
            source = objects(src, c)
        else:
            source = known(src, c)
            if source == "this":
                source = None
    low = to.lower()
    div = re.fullmatch(r"(.+?) divided as you choose among (.+)", amount + " " + low)
    if "divided" in low or "divided" in amount:
        fail("damage", m[0])
    v = value(amount, c)
    # "Itself" is what deals the damage.
    to = re.sub(r"\bitself\b", "~", to) if source is None else to
    if "itself" in to:
        fail("unclear", m[0])
    rs = recipient(to, c)
    out = []
    for r in rs:
        e = {"amount": v, "to": r}
        if isinstance(r, tuple):
            e = {"amount": c.second, "to": r[1]}
        if source is not None:
            e["from"] = source
        out.append({"damage": e})
    return out


@rule(r"(?:~|it) deals (" + N + r"|x) damage divided as you choose among (?:(one or two|one, two, or three|any number of)(?: (other))? "
      r"targets?|(one or two|one, two, or three|any number of) target (.+))")
def r_divided(m, c, p):
    if m[0][0] != "~" and c.it != "this":
        fail("unclear", m[0])
    v = value(m[1], c)
    hi = {"one or two": 2, "one, two, or three": 3, "any number of": 99}[(m[2] or m[4]).lower()]
    if m[3]:
        fail("target", m[0])
    kind = {"permanent": exact_noun(m[5])} if m[5] else "any_target"
    s = c.target(kind, 0 if hi == 99 else 1, v if hi == 99 and isinstance(v, int) else hi, divide=v)
    return [{"damage_divided": s["target"]}]


@rule(r"(?:~|it) deals damage equal to (.+?) to (.+)")
def r_damage_equal(m, c, p):
    # "its power" is the source's power here.
    keep = c.it
    if m[1].lower() in ("its power", "its toughness"):
        v = {"power_of" if "power" in m[1] else "toughness_of": "this" if m[0][0] == "~" else known("it", c)}
    else:
        v = value(m[1], c)
    src = None if m[0][0] == "~" else known("it", c)
    c.it = keep
    out = []
    rs = recipient(m[2], c)
    if any(isinstance(x, tuple) for x in rs):
        fail("damage", m[0])
    for r in rs:
        e = {"amount": v, "to": r}
        if src not in (None, "this"):
            e["from"] = src
        out.append({"damage": e})
    return out


@rule(r"(target .+?|enchanted creature|equipped creature|that creature) deals damage equal to its power to (.+)")
def r_bite(m, c, p):
    a = objects(m[1], c)
    b = recipient(m[2].replace("another target", "another target"), c) if m[2].lower() != "itself" else [a]
    c.it = None
    return [{"damage": {"amount": {"power_of": a}, "to": r, "from": a}} for r in b]


def mover(effect):
    def f(m, c, p):
        s = objects(m[1], c)
        c.moved, c.last = (s if s != "last" else c.moved), "moved"
        if isinstance(s, dict) and "each" in s:
            c.moved = None
            c.it = "last"
        return [{effect: s}]
    return f


rule(r"destroy (.+)")(mover("destroy"))


@rule(r"exile (.+)")
def r_exile(m, c, p):
    low = m[1].lower()
    if low.startswith("the top"):
        t = re.fullmatch(r"the top (?:(" + N + r"|x) )?cards? of (your|target player's|that player's|each opponent's|each player's|target opponent's) library", low)
        if not t:
            fail("exile", m[0])
        who = "you" if t[2] == "your" else player(t[2][:-2], c)
        c.moved, c.it, c.last = None, "last", "moved"
        return [{"exile": {"top_cards": {"who": who, "count": value(t[1] or "one", c)}}}]
    if " until " in low or "graveyard" in low and "target" not in low:
        g = re.fullmatch(r"all (?:cards from (?:all graveyards|target player's graveyard)|graveyards)", low)
        if g:
            who = player("target player", c) if "target" in low else "each_player"
            return [{"exile": {"cards_in": {"zone": "graveyard", "who": who, "filter": "any"}}}]
        if low in ("target player's graveyard", "target opponent's graveyard"):
            return [{"exile": {"cards_in": {"zone": "graveyard", "who": player(low[:-12], c), "filter": "any"}}}]
        fail("exile", m[0])
    if low in ("target player's graveyard", "target opponent's graveyard"):
        return [{"exile": {"cards_in": {"zone": "graveyard", "who": player(low[:-12], c), "filter": "any"}}}]
    return mover("exile")(m, c, p)


@rule(r"return (.+?) to (?:its|their|your|that player's) (?:owner's |owners' )?hands?")
def r_bounce(m, c, p):
    low = m[1].lower()
    if "your graveyard" in low and "target" not in low:
        t = re.fullmatch(r"~ from your graveyard", low)
        if t:
            return [{"return_to_hand": "this"}]
        t = re.fullmatch(r"all (.+? cards?) from your graveyard", low)
        if t:
            return [{"return_to_hand": {"cards_in": {"zone": "graveyard", "who": "you", "filter": exact_noun(t[1], "graveyard")}}}]
        fail("return", m[0])
    if re.fullmatch(r"an? .+", low):
        fail("return chosen", m[0])
    return mover("return_to_hand")(m, c, p)


@rule(r"return (.+?) (?:from your graveyard )?to the battlefield( tapped)?(?: under (?:its|their) owners?'?s? control| under (your) control)?( tapped)?")
def r_return(m, c, p):
    low = m[1].lower()
    if "from your graveyard" in m[0].lower() and low == "~":
        s = "this"
    else:
        t = m[0].lower()
        obj = low + (" from your graveyard" if "from your graveyard" in t and "from your" not in low else "")
        if "target" not in obj and "from" in obj:
            fail("return", m[0])
        s = objects(obj, c)
    e = {"what": s}
    if m[2] or m[4]:
        e["tapped"] = True
    if m[3]:
        e["yours"] = True
    c.moved, c.it, c.last = None, "last", "moved"
    return [{"put_onto_battlefield": e}]


@rule(r"put (.+? (?:card|cards) (?:from|in) (?:a|your|an opponent's) graveyard|it|that card|~) onto the battlefield( tapped)?( under your control| under its owner's control)?")
def r_reanimate(m, c, p):
    s = objects(m[1], c)
    e = {"what": s}
    if m[2]:
        e["tapped"] = True
    if m[3] and "your" in m[3]:
        e["yours"] = True
    c.moved, c.it, c.last = None, "last", "moved"
    return [{"put_onto_battlefield": e}]


@rule(r"put (.+?) on (?:the )?(top|bottom) of (?:its owner's|their owner's|your|their owners') (?:library|libraries)")
def r_library(m, c, p):
    if "card" in m[1] and "target" not in m[1]:
        fail("library", m[0])
    s = objects(m[1], c)
    c.moved, c.it = None, None
    e = {"what": s}
    if m[2].lower() == "bottom":
        e["bottom"] = True
    return [{"put_on_library": e}]


@rule(r"shuffle (~|it|that card|target .+?) into (?:its owner's|your|their owner's) library")
def r_shuffle_in(m, c, p):
    s = objects(m[1], c)
    c.moved, c.it = None, None
    return [{"shuffle_into_library": s}]


@rule(r"(tap|untap) (or untap )?(.+)")
def r_tap(m, c, p):
    if m[2]:
        s = objects(m[3], c)
        return [{"may": {"do": [{"tap": s}], "otherwise": [{"untap": s}]}}]
    return [{m[1].lower(): objects(m[3], c)}]


PL = (r"(you|each opponent|each player|each other player|target player|target opponent|that player|they|defending player|"
      r"(?:its|that \w+'s|that \w+s|enchanted \w+'s) (?:controller|owner)|the controller of [a-z ]+?)")


@rule(r"(?:" + PL + r" )?(?:draws?) (.+)")
def r_draw(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    t = m[2].lower()
    q = re.fullmatch(r"(" + N + r"|x|that many) (additional )?cards?( for each .+)?", t)
    e = {}
    if q:
        v = value(q[1], c)
        if q[3]:
            v = times(count(q[3][10:], c), v)
    else:
        q = re.fullmatch(r"cards equal to (.+)", t) or fail("draw", m[0])
        v = value(q[1], c)
    if who != "you":
        e["who"] = who
    if v != 1:
        e["count"] = v
    return [{"draw": e}]


@rule(r"(?:" + PL + r" )?discards? (.+?)( at random)?")
def r_discard(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    e = {}
    if who != "you":
        e["who"] = who
    t = m[2].lower()
    if t in ("their hand", "your hand"):
        e["count"] = {"hand_size_of": who}
        if who in ("each_opponent", "each_player"):
            e["count"] = 999
    else:
        q = re.fullmatch(r"(" + N + r"|x|that many) cards?", t) or fail("discard", m[0])
        v = value(q[1], c)
        if v != 1:
            e["count"] = v
    if m[3]:
        e["random"] = True
    c.last = "discarded"
    return [{"discard": e}]


@rule(r"(?:" + PL + r" )?mills? (" + N + r"|x|that many) cards?")
def r_mill(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    e = {"count": value(m[2], c)}
    if who != "you":
        e["who"] = who
    c.moved = None
    return [{"mill": e}]


@rule(r"(?:" + PL + r" )?(gains?|loses?) (.+?) life( for each .+)?")
def r_life(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    v = value(m[3], c)
    if m[4]:
        v = times(count(m[4][10:], c), v)
    e = {"amount": v}
    if who != "you":
        e["who"] = who
    return [{"gain_life" if m[2].lower().startswith("gain") else "lose_life": e}]


@rule(r"(?:" + PL + r" )?(gains?|loses?) life equal to (.+)")
def r_life_equal(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    e = {"amount": value(m[3], c)}
    if who != "you":
        e["who"] = who
    return [{"gain_life" if m[2].lower().startswith("gain") else "lose_life": e}]


@rule(r"(?:" + PL + r" )?gets? (" + N + r"|x) poison counters?")
def r_poison(m, c, p):
    return [{"poison": {"who": player(m[1] or "you", c), "count": value(m[2], c)}}]


ANY_COLOR = ["{W}", "{U}", "{B}", "{R}", "{G}"]


@rule(r"add (.+)")
def r_mana(m, c, p):
    t = m[1]
    low = t.lower()
    each = re.fullmatch(r"(" + MANA + r") for each (.+)", t, re.I)
    if each:
        return [{"add_mana": {"mana": [check_mana(each[1])], "times": count(each[2], c)}}]
    if low == "one mana of any color":
        return [{"add_mana": {"mana": ANY_COLOR}}]
    q = re.fullmatch(r"(two|three|four|five) mana of any one color", low)
    if q:
        return [{"add_mana": {"mana": ANY_COLOR, "times": number(q[1])}}]
    q = re.fullmatch(r"an amount of (" + MANA + r") equal to (.+)", t, re.I)
    if q:
        return [{"add_mana": {"mana": [check_mana(q[1])], "times": value(q[2], c)}}]
    opts = re.split(r", or |, | or ", t)
    if all(re.fullmatch(r"(?:\{[WUBRGC]\})+", o) for o in opts):
        return [{"add_mana": {"mana": opts}}]
    fail("mana", m[0])


@rule(r"counter (target .+? spells?.*?|target spell.*?|that spell|it)(?: unless its controller pays (" + MANA + r"))?")
def r_counter(m, c, p):
    s = objects(m[1], c)
    if m[2]:
        cost = check_mana(m[2])
        if "X" in cost:
            fail("counter unless X", m[0])
        return [{"counter_unless_pays": {"what": s, "cost": cost}}]
    return [{"counter": s}]


@rule(r"(?:" + PL + r" )?creates? (.+)")
def r_create(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    t = m[2]
    attacking = tapped = False
    for end in (" that's tapped and attacking", " that are tapped and attacking"):
        if t.endswith(end):
            t, attacking, tapped = t[:-len(end)], True, True
    q = re.fullmatch(r"(?:(" + N + r"|x|that many) )(tapped )?(.+?)( for each [^\"]+)?", t, re.I)
    if not q:
        q = re.fullmatch(r"(a number of )(tapped )?(.+? tokens?(?: with [^\"]+?)?) equal to (.+)", t, re.I) or fail("token", t)
        v = value(q[4], c)
    else:
        v = value(q[1], c)
        if q[4]:
            v = times(count(q[4][10:], c), v)
    if attacking and q[2] is None:
        pass
    copy = re.fullmatch(r"tokens? that(?:'s a copy| are copies) of (.+)", q[3], re.I)
    if copy:
        e = {"of": objects(copy[1], c)}
        name = "create_copy"
    else:
        e = {"token": token(q[3], c, p)}
        name = "create_token"
    if v != 1:
        e["count"] = v
    if who != "you":
        e["who"] = who
    if q[2] or tapped:
        e["tapped"] = True
    if attacking:
        e["attacking"] = True
    c.moved, c.it, c.last = None, "last", "tokens"
    return [{name: e}]


@rule(r"put (" + N + r"|x|that many) (\+1/\+1|-1/-1|[a-z]+) counters? on (.+?)( for each .+)?")
def r_counters(m, c, p):
    kind = m[2].lower()
    if kind in RULE_COUNTERS or kind in ("additional", "of"):
        fail(kind + " counter", m[0])
    v = value(m[1], c)
    if m[4]:
        v = times(count(m[4][10:], c), v)
    s = on_battlefield(objects(m[3], c), c, m[0])
    e = {"on": s, "kind": kind}
    if v != 1:
        e["count"] = v
    return [{"put_counters": e}]


@rule(r"put a number of \+1/\+1 counters on (.+?) equal to (.+)")
def r_counters_equal(m, c, p):
    s = objects(m[1], c)
    return [{"put_counters": {"on": s, "kind": "+1/+1", "count": value(m[2], c)}}]


@rule(r"remove (" + N + r") (\+1/\+1|-1/-1|[a-z]+) counters? from (~|it|target .+)")
def r_uncounter(m, c, p):
    e = {"from": objects(m[3], c), "kind": m[2].lower()}
    if m[2].lower() in RULE_COUNTERS:
        fail(m[2] + " counter", m[0])
    if number(m[1]) != 1:
        e["count"] = number(m[1])
    return [{"remove_counters": e}]


def on_battlefield(s, c, text):
    """Spells cannot be changed by effects yet."""
    if s == "that" and c.about_spell or isinstance(s, dict) and "target" in s and "spell" in str(c.targets[s["target"]]["what"]):
        fail("change of a spell", text)
    return s


def gives(t, c, p):
    """ "gets +2/+2 and gains flying" -> modifications """
    out = []
    t = t.strip()
    m = re.match(r"(?:gets?) (?:an additional )?" + PT + r"(?=$| )", t, re.I)
    if m:
        a, b = signed(m[1].lower(), c), signed(m[2].lower(), c)
        t = t[m.end():]
        q = re.match(r" for each (.+?)(?= and (?:has|have|gains?|is)\b|$)", t, re.I)
        if q:
            n = count(q[1], c)
            a, b = (0 if x == 0 else times(n, x) for x in (a, b))
            t = t[q.end():]
        out.append({"add_pt": [a, b]})
    t = re.sub(r"^,? ?and ", "", t.strip())
    m = re.match(r"(?:has|have) base power and toughness (\d+)/(\d+)(?: and (?:has|have|gains?) (?=\w))?", t, re.I)
    if m and m[0].endswith(" "):
        out.append({"set_pt": [int(m[1]), int(m[2])]})
        t = "has " + t[m.end():].strip()
    elif m:
        out.append({"set_pt": [int(m[1]), int(m[2])]})
        t = re.sub(r"^,? ?and ", "", t[m.end():].strip())
    m = re.match(r"loses? all abilities", t, re.I)
    if m:
        out.append("lose_all_abilities")
        t = re.sub(r"^,? ?and ", "", t[m.end():].strip())
    m = re.match(r"(?:has|have|gains?) (.+)", t, re.I)
    if m:
        body = m[1]
        rest = None
        q = re.search(r"(?:,? and )(can't .+|attacks? .+|gets? .+)$", body, re.I)
        if q and '"' not in body[q.start():]:
            rest, body = q[1], body[:q.start()]
        kws, abil = granted(body, c, p)
        out += [{"add_keyword": k} for k in kws] + [{"add_ability": a} for a in abil]
        t = rest or ""
        if re.match(r"gets? ", t, re.I):
            out += gives(t, c, p)
            t = ""
    if t:
        out += restrictions(t)
    if not out:
        fail("modification", t)
    return out


def restrictions(t):
    t = t.lower().strip()
    table = {
        "can't block": ["cant_block"], "can't attack": ["cant_attack"], "can't attack or block": ["cant_attack", "cant_block"],
        "can't be blocked": ["cant_be_blocked"], "attacks each combat if able": ["must_attack"],
        "attack each combat if able": ["must_attack"], "attacks each turn if able": ["must_attack"],
        "doesn't untap during its controller's untap step": ["doesnt_untap"],
        "doesn't untap during your untap step": ["doesnt_untap"], "attacks this turn if able": ["must_attack"],
        "attacks this combat if able": ["must_attack"], "attack this turn if able": ["must_attack"],
        "don't untap during their controllers' untap steps": ["doesnt_untap"],
    }
    if t in table:
        return [{"rule": r} for r in table[t]]
    m = re.fullmatch(r"can't be blocked except by (.+)", t)
    if m and "or more" not in t:
        return [{"blocked_only_by": exact_noun(m[1])}]
    m = re.fullmatch(r"can't be blocked by (.+)", t)
    if m and not re.match(r"more than|(?:one|two) ", m[1]):
        return [{"blocked_only_by": {"not": exact_noun(m[1])}}]
    m = re.fullmatch(r"can block an additional (?:(one|two|three|four) )?creatures?(?: each combat)?", t)
    if m:
        return [{"block_more": number(m[1] or "one")}]
    if t == "can't be countered":
        return [{"rule": "cant_be_countered"}]
    fail("restriction", t)


@rule(r"(.+?) (gets? .+|gains? .+|can't .+|loses? all abilities.*|(?:has|have) .+|attacks? .+)(?: until end of turn| this turn)")
def r_modify(m, c, p):
    subject = re.sub(r"^(.*target .*?) each$", r"\1", m[1])
    if re.match(r"(you|each player|players|your opponents|each opponent|target player|creatures? and)\b", subject, re.I):
        fail("modification", m[0])
    if not re.match(r"(~|it|that|those|they|target|up to|another|each|all|enchanted|equipped|any|one|two|the)\b|~", subject, re.I):
        s = {"each": exact_noun(subject)}
        c.it, c.moved = s, None
    else:
        s = on_battlefield(objects(subject, c), c, m[0])
    each = isinstance(s, dict) and "each" in s
    # "until end of turn" may stand in the middle: "gains haste until end of turn and ..."
    if " until end of turn" in m[2].lower() or " this turn" in m[2].lower():
        fail("modification", m[0])
    keep, c.it = c.it, (None if each else s)
    g = gives(m[2], c, p)
    c.it = keep
    if each and any(isinstance(x, dict) and "rule" in x for x in g) and not all(
            isinstance(x, dict) and "rule" in x for x in g):
        fail("modification", m[0])
    return [{"modify": {"what": s, "gives": g}}]


@rule(r"(~|it|that \w+|they|those tokens|the tokens?) (gains? [a-z, ]+)")
def r_grant_forever(m, c, p):
    """Without a time it lasts as long as the object: "Create a token. It gains haste." """
    s = on_battlefield(objects(m[1], c), c, m[0])
    if s == "this":
        fail("modification", m[0])
    return [{"modify": {"what": s, "gives": gives(m[2], c, p), "until": "forever"}}]


@rule(r"until end of turn, (.+)")
def r_until_first(m, c, p):
    return one(m[1] + " until end of turn", c, p)


@rule(r"until your next turn, (.+)")
def r_next_turn(m, c, p):
    out = one(m[1] + " until end of turn", c, p)
    for e in out:
        if set(e) != {"modify"}:
            fail("until your next turn", m[0])
        e["modify"]["until"] = "your_next_turn"
    return out


@rule(r"(~|it|target .+?) becomes? an? (.+?)( in addition to its other (?:colors and )?types)? until end of turn")
def r_animate(m, c, p):
    s = objects(m[1], c)
    return [{"modify": {"what": s, "gives": animate(m[2], bool(m[3]), c, p)}}]


def animate(t, keeps, c, p):
    m = re.fullmatch(r"(?:(\d+)/(\d+) )?((?:(?:white|blue|black|red|green|colorless)(?: and |, )?)*) ?((?:[A-Z][A-Za-z-]+ )*)(artifact |enchantment )?creature(?: with (.+))?", t)
    if not m or not m[1]:
        fail("becomes", t)
    out = [{"add_type": "creature"}]
    if m[5]:
        out.append({"add_type": m[5].strip()})
    for w in m[4].split():
        if w.lower() not in SUBTYPES:
            fail("becomes", t)
        out.append({"add_subtype": SUBTYPES[w.lower()]})
    cols = [COLORS[w] for w in re.findall(r"[a-z]+", m[3]) if w in COLORS]
    if m[3].strip():
        out.append({"set_colors": cols})
    if m[6]:
        kws, ab = granted(m[6], c, p)
        out += [{"add_keyword": k} for k in kws] + [{"add_ability": a} for a in ab]
    out.append({"set_pt": [int(m[1]), int(m[2])]})
    return out


@rule(r"gain control of (.+?)( until end of turn)?")
def r_control(m, c, p):
    s = objects(m[1], c)
    e = {"what": s, "gives": ["gain_control"]}
    if not m[2]:
        e["until"] = "forever"
    return [{"modify": e}]


@rule(r"(?:" + PL + r" )?sacrifices? (.+)")
def r_sacrifice(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    t = m[2].lower()
    t = re.sub(r" (?:of their choice|of your choice)$", "", t)
    t = re.sub(r" of their choice", "", t)
    if t in ("~", "it", "that creature", "them", "that token", "those tokens", "that permanent", "the token", "the tokens"):
        if who != "you":
            fail("sacrifice", m[0])
        s = known(t, c)
        c.last = "sacrificed"
        return [{"sacrifice_objects": s}]
    q = re.fullmatch(r"(" + N + r"|another|x) (.+)", t) or fail("sacrifice", m[0])
    v = 1 if q[1] == "another" else value(q[1], c)
    f = exact_noun(("another " if q[1] == "another" else "") + q[2])
    e = {"what": f}
    if v != 1:
        e["count"] = v
    if who != "you":
        e["who"] = who
    c.last = "sacrificed"
    c.it = "last"
    c.moved = None
    return [{"sacrifice": e}]


@rule(r"search your library for (?:(up to )?(" + N + r"|x) )?(.+?),? (?:reveal (?:it|them|that card|those cards),? )?(?:and )?"
      r"(?:then )?(put (?:it|them|that card|those cards) (?:onto the battlefield|into your hand|into your graveyard)( tapped)?),?"
      r"(?: and| then|, then)? shuffle(?: your library)?")
def r_search(m, c, p):
    v = value(m[2] or "one", c)
    what = m[3].strip().rstrip(",")
    f = exact_noun(what, "library")
    if not m[1] and v != 1 and f == "any":
        pass
    to = "battlefield" if "battlefield" in m[4] else "hand" if "hand" in m[4] else "graveyard"
    e = {"what": f, "to": to}
    if v != 1:
        e["count"] = v
    if m[5]:
        e["tapped"] = True
    c.it, c.moved, c.last = "last", None, "moved"
    return [{"search": e}]


@rule(r"search your library for an? (.+?),? (?:reveal it,? )?(?:and )?(?:then )?shuffle(?: your library)?,? (?:and|then) put (?:it|that card) on top(?: of it)?")
def r_tutor_top(m, c, p):
    return [{"search": {"what": exact_noun(m[1].rstrip(","), "library"), "to": "library"}}]


@rule(r"(scry|surveil) (\d+|x)")
def r_scry(m, c, p):
    return [{m[1].lower(): value(m[2], c)}]


@rule(r"(.+?) fights? (.+)")
def r_fight(m, c, p):
    a = objects(m[1], c)
    b = objects(m[2], c)
    c.it = None
    return [{"fight": [a, b]}]


@rule(r"switch (.+?)(?:'s|s') power and toughness until end of turn")
def r_switch(m, c, p):
    s = on_battlefield(objects(m[1], c), c, m[0])
    return [{"modify": {"what": s, "gives": ["switch_pt"]}}]


@rule(r"(target .+?|~|it|enchanted creature|that creature) loses? (" + KW + r") until end of turn")
def r_lose_keyword(m, c, p):
    s = on_battlefield(objects(m[1], c), c, m[0])
    return [{"modify": {"what": s, "gives": [{"remove_keyword": KEYWORDS[m[2].lower()]}]}}]


@rule(r"(~|it|target creature you control) connives")
def r_connive(m, c, p):
    s = objects(m[1], c)
    if s not in ("this",) and not isinstance(s, dict):
        fail("unclear", m[0])
    c.moved = None
    return [{"draw": {}}, {"discard": {}},
            {"if": {"is": {"matches": ["last", {"not": {"type": "land"}}]}, "then": [{"put_counters": {"on": s, "kind": "+1/+1"}}]}}]


@rule(r"adapt (\d+)")
def r_adapt(m, c, p):
    has = {"at_least": [{"counters_on": {"on": "this", "kind": "+1/+1"}}, 1]}
    return [{"if": {"is": {"not": has}, "then": [{"put_counters": {"on": "this", "kind": "+1/+1", "count": int(m[1])}}]}}]


@rule(r"reveal the top card of your library, then put it into your hand and (.+)|put the top card of your library into your hand(?: and (.+))?")
def r_top_to_hand(m, c, p):
    fail("effect", m[0])


@rule(r"(target player|each player|you|target opponent)? ?shuffles? (?:their|your) (hand and graveyard|graveyard|hand) into (?:their|your) library(?:, then draws? (" + N + r") cards?)?")
def r_shuffle_all(m, c, p):
    who = player(m[1] or "you", c)
    zones = m[2].lower().split(" and ")
    if len(zones) == 2:
        # One shuffle for each zone; the order of the library is random either way.
        pass
    out = [{"shuffle_into_library": {"cards_in": {"zone": z, "who": who, "filter": "any"}}} for z in zones]
    if m[3]:
        e = {"count": number(m[3])}
        if who != "you":
            e["who"] = who
        out.append({"draw": e})
    c.it = c.moved = None
    return out


@rule(r"regenerate (.+)")
def r_regenerate(m, c, p):
    return [{"regenerate": objects(m[1], c)}]


@rule(r"(?:" + PL + r" )?takes? an extra turn after this one")
def r_turn(m, c, p):
    return [{"extra_turn": player(m[1] or "you", c)}]


@rule(r"prevent all combat damage that would be dealt this turn")
def r_fog(m, c, p):
    return ["prevent_all_combat_damage"]


@rule(r"prevent the next (" + N + r"|x) damage that would be dealt to (.+?) this turn")
def r_prevent(m, c, p):
    rs = recipient(m[2], c)
    return [{"prevent_damage": {"to": r, "amount": value(m[1], c)}} for r in rs]


@rule(r"you win the game")
def r_win(m, c, p):
    return ["win_game"]


@rule(r"" + PL + r" loses? the game")
def r_lose(m, c, p):
    return [{"lose_game": player(m[1], c)}]


@rule(r"copy (target .+? spell.*?|that spell|it)")
def r_copy(m, c, p):
    s = objects(m[1], c)
    if "target" in m[1] and not re.fullmatch(r"target (?:instant|sorcery|instant or sorcery) spell.*", m[1], re.I):
        fail("copy of a permanent spell", m[0])
    if "target" not in m[1] and not c.instants:
        fail("copy of a permanent spell", m[0])
    return [{"copy_spell": {"what": s, "new_targets": False}}]


@rule(r"attach (?:~|(it)) to (.+)")
def r_attach(m, c, p):
    if m[1] and c.it != "this":
        fail("unclear", m[0])
    return [{"attach": {"what": "this", "to": objects(m[2], c)}}]


@rule(r"choose (target .+?)(?: and (target .+))?")
def r_choose_target(m, c, p):
    """The target is chosen as the spell is cast; the text after it says what happens."""
    if "opponent" in m[1].split() or "player" in m[1].split() or m[2]:
        fail("effect", m[0])
    objects(m[1], c)
    return ["nothing"]


@rule(r"investigate")
def r_investigate(m, c, p):
    c.moved = None
    return [{"create_token": {"token": token("Clue token", c, p)}}]


def later(when, effects):
    return [{"later": {"when": when, "do": effects}}]


@rule(r"(.+?) at the beginning of (?:the )?(next end step|your next upkeep|the next turn's upkeep|next turn's upkeep)")
def r_later(m, c, p):
    n = len(c.targets)
    e = one(m[1], c, p)
    if len(c.targets) != n:
        fail("later", m[0])
    w = m[2].lower()
    when = {"step_begins": {"step": "end", "whose": "any"}} if "end" in w else \
        {"step_begins": {"step": "upkeep"}} if "your" in w else {"step_begins": {"step": "upkeep", "whose": "any"}}
    return later(when, e)


@rule(r"at the beginning of the next end step, (.+)")
def r_later2(m, c, p):
    n = len(c.targets)
    e = one(m[1], c, p)
    if len(c.targets) != n:
        fail("later", m[0])
    return later({"step_begins": {"step": "end", "whose": "any"}}, e)


@rule(r"you may play (it|that card|those cards|them) (this turn|until the end of your next turn|until your next end step)")
def r_may_play(m, c, p):
    if c.it != "last" or "next end" in m[2]:
        fail("may play", m[0])
    e = {"what": "last"}
    if "next turn" in m[2]:
        e["until"] = "end_of_your_next_turn"
    return [{"may_play": e}]


@rule(r"(until the end of your next turn|until end of turn), you may play (it|that card|those cards|them)")
def r_may_play2(m, c, p):
    if c.it != "last":
        fail("may play", m[0])
    e = {"what": "last"}
    if "next turn" in m[1]:
        e["until"] = "end_of_your_next_turn"
    return [{"may_play": e}]


def one(t, c, p):
    """One instruction, without "you may", "if" and "then"."""
    t = t.strip().rstrip(".")
    why = None
    for rx, f in RULES:
        m = rx.fullmatch(t)
        if not m:
            continue
        saved = (list(c.targets), c.it, c.they, c.moved, c.last, c.group)
        try:
            return f(m, c, p)
        except Unsupported as e:
            why = why or e
            c.targets[:] = saved[0]
            c.it, c.they, c.moved, c.last, c.group = saved[1:]
    raise why or Unsupported("effect: " + t)


def joined(t, c, p):
    """Instructions joined with "and", "then" or commas."""
    try:
        return one(t, c, p)
    except Unsupported as e:
        first = e
    # Try to split at each joint; both sides have to be understood.
    saved = (list(c.targets), c.it, c.they, c.moved, c.last, c.group)
    for m in re.finditer(r", then |,? and then |, and |, | and ", t):
        if t[:m.start()].count('"') % 2:
            continue
        a, b = t[:m.start()], t[m.end():]
        # "X gets +1/+1 and gains flying until end of turn" has one subject for both parts.
        try:
            left = one(a, c, p)
            if not re.match(r"(?:~|it|you|that|they|each|target|its|draw|gain|lose|put|create|destroy|exile|return|tap|untap|scry|"
                            r"surveil|discard|mill|sacrifice|search|shuffle|counter|up to|copy|attach|investigate|regenerate|deal|prevent|those|defending|"
                            r"enchanted|equipped|add|remove|all|creatures|other|gain)", b, re.I):
                raise Unsupported("joint: " + t)
            subject = None
            if re.match(r"(?:draws?|gains?|loses?|discards?|mills?|creates?|sacrifices?) ", b) and not re.match(
                    r"(?:draw|gain|lose|discard|mill|create|sacrifice) ", b):
                # "Target player draws two cards and loses 2 life."
                s = re.match(PL + " ", a, re.I)
                if not s:
                    raise Unsupported("joint: " + t)
                subject = s[1]
            elif re.match(r"(?:draw|gain|lose|discard|mill|create|sacrifice) ", b) and re.match(PL + " ", a, re.I) \
                    and not re.match(r"you ", a, re.I):
                raise Unsupported("joint: " + t)
            elif re.match(r"gains? |gets? |deals? ", b, re.I) and re.match(r"(gains?|gets?|deals?) (?!\S+ life)", b, re.I):
                raise Unsupported("joint: " + t)
            if subject:
                low = subject.lower()
                if low.startswith("target") or "'s" in low or low.startswith("its"):
                    low = "that player"
                return left + joined(low + " " + b, c, p)
            return left + joined(b, c, p)
        except Unsupported:
            c.targets[:] = saved[0]
            c.it, c.they, c.moved, c.last, c.group = saved[1:]
    raise first


def sentences(t):
    """Splits at full stops outside quotation marks."""
    out, cur, q = [], "", False
    for i, ch in enumerate(t):
        cur += ch
        if ch == '"':
            q = not q
            if not q and cur[-2:-1] == "." and (i + 1 == len(t) or t[i + 1:i + 3].strip()[:1].isupper()):
                out.append(cur.strip())
                cur = ""
        elif ch == "." and not q and (i + 1 == len(t) or t[i + 1] == " "):
            out.append(cur.strip()[:-1])
            cur = ""
    if cur.strip():
        out.append(cur.strip())
    return out


def reword(e, old, new):
    return e


def sentence(t, c, p, before):
    """One sentence. May change `before`, the effects so far."""
    t = t.strip()
    w = re.fullmatch(r"(.+), where X is (.+)", t, re.I)
    if w:
        old = c.x
        # The thing X is about may be a target of this very sentence.
        try:
            c.x = value(w[2], c)
        except Unsupported:
            if not re.search(r"\b(its|that creature's)\b", w[2]):
                raise
            raise
        try:
            return sentence(w[1], c, p, before)
        finally:
            c.x = old
    m = re.fullmatch(r"if (.+?), (.+?) instead", t, re.I) or None
    if m and before:
        cond = condition(m[1], c)
        c.branch = True
        then = instead(m[2], c, p, before[-1])
        c.branch = False
        last = before.pop()
        return [{"if": {"is": cond, "then": then, "else": [last]}}]
    m = re.fullmatch(r"(.+?) instead if (.+)", t, re.I)
    if m and before:
        cond = condition(m[2], c)
        c.branch = True
        then = instead(m[1], c, p, before[-1])
        c.branch = False
        last = before.pop()
        return [{"if": {"is": cond, "then": then, "else": [last]}}]
    m = re.fullmatch(r"(?:then )?if (.+?), (.+)", t, re.I)
    if m and m[1].lower() not in ("you do", "you don't", "you can't", "they do", "they don't", "able", "that player does"):
        # The condition may hold a comma, so try longer ones too.
        parts = t[re.match(r"(?:then )?if ", t, re.I).end():].split(", ")
        for i in range(1, len(parts)):
            try:
                cond = condition(", ".join(parts[:i]), c)
            except Unsupported as e:
                err = e
                continue
            c.branch = cond == "kicked"
            then = sentence(", ".join(parts[i:]), c, p, [])
            c.branch = False
            return [{"if": {"is": cond, "then": then}}]
        raise err
    m = re.fullmatch(r"if you do, (.+)", t, re.I)
    if m:
        if not before or set(before[-1]) != {"may"} or "otherwise" in before[-1]["may"]:
            fail("if you do", t)
        did = before[-1]["may"]["do"]
        then = sentence(m[1], c, p, [])
        did.extend(checked(did, then))
        return []
    if re.fullmatch(r"you may choose new targets for (?:the copy|the copies)", t, re.I):
        if before and "copy_spell" in before[-1]:
            before[-1]["copy_spell"].pop("new_targets")
            return []
        fail("new targets", t)
    m = re.fullmatch(r"you may (.+)", t, re.I)
    if m and not re.match(r"(?:play|cast|choose|look|pay|reveal|have|activate|spend)\b", m[1], re.I):
        return [{"may": {"do": joined(m[1], c, p)}}]
    m = re.fullmatch(r"you may have (~|it|target .+?|that player|target player) (.+)", t, re.I)
    if m:
        verb = re.sub(r"^(\w+)", lambda x: x[1] if x[1].endswith("s") else x[1] + "s", m[2])
        return [{"may": {"do": joined(m[1] + " " + verb, c, p)}}]
    if re.fullmatch(r"(?:it's|they're) still (?:an? )?lands?", t, re.I) or re.fullmatch(r"~ is still a land", t, re.I):
        if before and "modify" in before[-1]:
            return []
    m = re.fullmatch(r"(?:it has|they have) (\"[^\"]+\")", t, re.I)
    if m and before and isinstance(before[-1], dict) and "create_token" in before[-1] and c.last == "tokens":
        _, abilities = granted(m[1], c, p)
        old = c.tokens.defs[before[-1]["create_token"]["token"]]
        d = {k: v for k, v in old.items() if k not in ("id", "token")}
        d["abilities"] = d.get("abilities", []) + abilities
        before[-1]["create_token"]["token"] = c.tokens.add(d)
        return []
    if re.fullmatch(r"then shuffle", t, re.I) and before and "search" in str(before[-1]):
        return []
    t = re.sub(r"^then,? ", "", t, flags=re.I)
    return joined(t, c, p)


def instead(t, c, p, old):
    """ "it deals 4 damage instead": the same with another number. """
    m = re.fullmatch(r"(?:~|it) deals (\S+) damage", t, re.I)
    if m and isinstance(old, dict) and "damage" in old:
        return [{"damage": {**old["damage"], "amount": value(m[1], c)}}]
    if not isinstance(old, dict):
        fail("instead", t)
    keep = len(c.targets)
    out = joined(t, c, p)
    if len(c.targets) != keep:
        fail("instead", t)
    return out


def checked(did, then):
    """ "If you do" only counts when the first part really happened. """
    if len(did) != 1:
        return fail("if you do", str(did))
    e = did[0]
    name = next(iter(e)) if isinstance(e, dict) else e
    if name in ("discard", "sacrifice"):
        if e[name].get("who"):
            fail("if you do", str(did))
        n = e[name].get("count", 1)
        if not isinstance(n, int) or n == 999:
            if name == "discard":
                return then
            fail("if you do", str(did))
        return [{"if": {"is": {"at_least": [{"count_sel": "last"}, n]}, "then": then}}]
    if name in ("destroy", "exile", "return_to_hand", "put_onto_battlefield"):
        return [{"if": {"is": {"at_least": [{"count_sel": "last"}, 1]}, "then": then}}]
    if name in ("draw", "mill", "create_token", "gain_life", "scry"):
        return then
    fail("if you do", str(did))


def innermost(effects):
    """Where the next sentence belongs when it is about the result of an
    effect that sits inside "you may", "if" or "at the beginning of"."""
    home = None
    while effects and isinstance(effects[-1], dict):
        k, v = next(iter(effects[-1].items()))
        if k in ("may", "later") and not v.get("otherwise"):
            home = effects = v["do"]
        elif k == "if" and not v.get("else"):
            home = effects = v["then"]
        else:
            break
    return home


def body(t, c, p):
    """The whole text of an effect."""
    effects = []
    for s in sentences(t):
        more = sentence(s, c, p, effects)
        home = innermost(effects) if '"last"' in json.dumps(more) else None
        if home is None:
            effects += more
        else:
            home += more
    effects = [e for e in effects if e != "nothing"]
    if not effects:
        fail("effect", t)
    return effects


def modes(lines, c_new, p):
    out = []
    for line in lines:
        c = c_new()
        effects = body(line, c, p)
        mode = {"effects": effects}
        if c.targets:
            mode["targets"] = c.targets
        out.append(mode)
    return out
