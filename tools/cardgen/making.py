"""Tokens of every kind: what "create ..." describes, several of them at once,
and tokens that enter attached to something."""
import json
import re

import effects as fx
import phrases
import triggers
from phrases import KIND, N, counter_kind, fail, happened, objects, value
from picking import pick
from tokens import ORDINARY_TOKENS, granted
from words import COLORS, KINDS, SUBTYPES, TYPES, Unsupported, all_of, any_of, exact_noun

LETTERS = "WUBRG"
COLOR_LIST = r"(?:(?:white|blue|black|red|green|colorless)(?:, and |, | and )?)+"
HOW_MANY = r"(?:" + N + r"|x|that many)"

# ---- Names ----

# A name that is not the name of the card, although it may begin like it.
HIDE = "\u200b"
NAME = r"((?:[A-Z][\w'-]*)(?:,? (?:[A-Z][\w'-]*|of|the))*)"


def hidden(name):
    return re.sub(r"(\w)(?=\w)", r"\1" + HIDE, name)


def named(t):
    """Marks the names of tokens, so that nobody takes them for the card that
    creates them, and says "this token" where they talk about themselves."""
    out = []
    for line in t.split("\n"):
        for m in list(re.finditer(r"\b[Cc]reates? " + NAME + r", a legendary |\btokens? named " + NAME + r"(?= with|\.| that| attached| \(|$)", line)):
            name = m[1] or m[2]
            short = re.split(r", ", name)[0]
            at = line.index(m[0])
            before, rest = line[:at], line[at:].replace(name, hidden(name), 1)
            own = re.compile(r"(?<![\w-])(?<!creatures named )(?:" + re.escape(name) + "|" + re.escape(short) + r")(?![\w-])")
            # An ability inside the quotes can give another one: "Equipped creature has 'Sacrifice Rock: ...'".
            rest = re.sub(r'"[^"]*"', lambda q: own.sub("this token", re.sub(
                r" '([^\"]+?)'(?=[ ,.\"])", lambda i: " '" + own.sub("that giver", i[1]) + "'", q[0])), rest)
            rest = own.sub("that token", rest)
            line = before + re.sub(r"(?<=\. )that token", "That token", rest)
        out.append(line)
    t = "\n".join(out)
    # The size may stand in the next sentence.
    t = re.sub(r"( tokens?(?: named [^.\"]+?)?(?: that's attacking)?)\. Its power is equal to ([^.]+?),? and its toughness is equal to ([^.]+)\.",
               r"\1 with power equal to \2 and toughness equal to \3.", t)
    return re.sub(r"( (?:creature|enchantment) tokens?(?: named [^.\"]+?)?(?: attached to [^.\"]+)?)\. (?:It has|They have|Those creatures have|Those tokens have|The tokens have|The token has|That token has) ([^.\"]*\"[^\"]+\")", r"\1 with \2", t)


# ---- What a token is ----

def outside_quotes(t, pattern):
    """The first place outside quotes where this stands."""
    for m in re.finditer(pattern, t):
        if t[:m.start()].count('"') % 2 == 0:
            return m
    return None


def make(t, c, p):
    """ "a 1/1 white Cat creature token with lifelink" -> what `create_token` needs. """
    t = re.sub(r"\btokens\b", "token", t.strip(), count=1)
    t = re.sub(r"^colorless snow ", "snow colorless ", t)
    m = outside_quotes(t, r"\btoken\b")
    if not m:
        fail("token", t)
    head, rest = t[:m.start()].strip(), t[m.end():].strip()
    if re.match(r"that's a copy|that are copies", rest):
        fail("token", t)
    e, d = {}, {}
    low = head.lower()
    if low in ORDINARY_TOKENS:
        d = dict(ORDINARY_TOKENS[low])
    else:
        about(head, d, e, c, t)
    tail(rest, d, e, c, p, t)
    if "creature" in d["types"] and "power" not in d:
        text = str(d.get("abilities"))
        if "define_pt" not in text and "except" not in e:
            fail("token", t)
        d["power"] = d["toughness"] = 0
    if ("Aura" in d.get("subtypes", [])) != ("enchant" in d):
        fail("token", t)
    if "Vehicle" in d.get("subtypes", []) and "crew" not in str(d):
        fail("token", t)
    from effects import outside
    if "giver" in str(outside(d.get("abilities", []))):
        fail("token", t)
    d.setdefault("name", " ".join(d.get("subtypes", [])) or None)
    if d["name"] is None:
        fail("token", t)
    return {"token": c.tokens.add(d), **e}


def about(head, d, e, c, whole):
    """ "Voja, a legendary 2/2 green and white Wolf creature" """
    m = re.fullmatch(r"(.+?), an? (legendary .+)", head)
    if m:
        d["name"], head = m[1].replace(HIDE, ""), m[2]
    m = re.fullmatch(r"((?:legendary |snow )*)(?:(\d+|x)/(\d+|x) )?((?:legendary |snow )*)(?:(" + COLOR_LIST + r") ?)?(.*)", head, re.I)
    supers = (m[1] + m[4]).lower().split()
    if supers:
        d["supertypes"] = supers
    d["colors"] = [COLORS[w] for w in re.findall(r"[a-z]+", (m[5] or "").lower()) if w in COLORS]
    if m[2]:
        size = [value(m[i], c) if m[i].lower() == "x" else int(m[i]) for i in (2, 3)]
        if all(isinstance(x, int) for x in size):
            d["power"], d["toughness"] = size
        else:
            d["power"] = d["toughness"] = 0
            e["except"] = [{"set_pt": size}]
    subs, types = [], []
    for w in m[6].replace("Time Lord", "Time_Lord").split():
        w = w.replace("_", " ")
        if w in TYPES:
            types.append(w)
        elif w[0].isupper() and w.lower() in SUBTYPES and not types:
            subs.append(SUBTYPES[w.lower()])
        else:
            fail("token", whole)
    if not types:
        fail("token", whole)
    d["types"] = types
    if subs:
        d["subtypes"] = subs


def tail(t, d, e, c, p, whole):
    """What stands after the word "token"."""
    while t:
        m = re.match(r"named ((?:(?! with |, then | that's | that is | that are | attached to )[^\".])+)", t)
        if m:
            d["name"] = m[1].replace(HIDE, "").strip()
            t = t[m.end():].strip()
            continue
        m = re.fullmatch(r"with power equal to (.+?),? and toughness equal to (.+)", t, re.I)
        if m:
            e["except"] = [{"set_pt": [value(m[1], c), value(m[2], c)]}]
            return
        m = re.fullmatch(r"with (?:base )?power and toughness each equal to (.+)", t, re.I)
        if m:
            v = value(m[1], c)
            e["except"] = [{"set_pt": [v, v]}]
            return
        m = re.fullmatch(r"(with [a-z, ]+?) named ([A-Z][^\".]+)", t)
        if m:
            t = f"named {m[2]} {m[1]}"
            continue
        if t.startswith("with "):
            end = outside_quotes(t, r",? (?:that's|that are|attached to) ")
            what, t = t[5:end.start() if end else len(t)], t[end.start():].strip(", ") if end else ""
            abilities(what, d, c, p)
            continue
        m = re.match(r"(?:that's|that is|that are) ((?:tapped and )?attacking|all colors|every basic land type|" + COLOR_LIST + r")(?=$|[ ,])", t)
        if m:
            t = t[m.end():].strip(", ")
            if m[1] == "every basic land type":
                d["subtypes"] = d.get("subtypes", []) + ["Plains", "Island", "Swamp", "Mountain", "Forest"]
            elif m[1].endswith("attacking"):
                e["attacking"] = True
                if m[1].startswith("tapped"):
                    e["tapped"] = True
            else:
                d["colors"] = list(LETTERS) if m[1] == "all colors" else [COLORS[w] for w in re.findall(r"[a-z]+", m[1]) if w in COLORS]
            continue
        m = re.fullmatch(r"attached to (.+)", t, re.I)
        if m and re.search(r"Aura|Equipment", str(d.get("subtypes"))):
            from effects import objects
            e["attached"] = objects(m[1], c)
            return
        fail("token", whole)


def abilities(t, d, c, p):
    """ 'flying, haste, and "When ~ dies, draw a card."' """
    m = re.match(r"enchant (creature|land|permanent|artifact|player)(?: and |, |$)", t)
    if m:
        if m[1] == "player":
            fail("token", t)
        d["enchant"] = exact_noun(m[1])
        t = t[m.end():]
    if not t:
        return
    kws, more = granted(t, c, p)
    if kws:
        d["keywords"] = d.get("keywords", []) + kws
    if more:
        d["abilities"] = d.get("abilities", []) + more


# ---- Several of them ----

def parts(t, joint):
    """ "a Food token, two Clue tokens, and a 1/1 ... token with haste" -> each of them, or nothing. """
    out, at, last = [], 0, ""
    for m in re.finditer(r"(?:, " + joint + " | " + joint + r" |, )(?=" + HOW_MANY + r" [^\"]*?\btokens?\b)", t, re.I):
        if t[:m.start()].count('"') % 2 == 0 and re.search(r"\btokens?\b", t[at:m.start()]):
            out.append(t[at:m.start()])
            at, last = m.end(), m[0]
    out.append(t[at:])
    if joint not in last or not all(re.search(r"\btokens?\b", x) for x in out):
        return None
    # "..., then ..." and "... and you gain 3 life" are other instructions.
    if any(outside_quotes(x, r", then | and (?:you|it|then|put|draw|gain|lose|that|each|target) ") for x in out):
        return None
    return out


def several(t, c, make_one):
    """ "create a Treasure token and a Food token", "create a Food token or a Treasure token" """
    t = re.sub(r"^your choice of ", "", t, flags=re.I)
    each = parts(t, "or")
    if each:
        made = [make_one(x) for x in each]
        c.made = None
        out = made[-1]
        for e in reversed(made[:-1]):
            out = [{"may": {"do": e, "otherwise": out}}]
        return out
    each = parts(t, "and")
    if each:
        made = [make_one(x)[0] for x in each]
        c.made = None
        return [{"create_together": made}]
    return None


# ---- What is said about them afterwards ----

ENTERS = re.compile(r"(?:the|that|those) tokens? enters? (tapped and attacking|tapped|with (.+?) counters? on (?:it|them)(, rounded (?:up|down))?)", re.I)


@fx.SENTENCES.append
def they_enter(t, c, p, before):
    """ "The token enters tapped and attacking", "The token enters with X +1/+1 counters on it" """
    m = ENTERS.fullmatch(t)
    if not m:
        return None
    if c.last != "tokens" or not before or not isinstance(before[-1], dict):
        fail("token", t)
    name, e = next(iter(before[-1].items()))
    if name not in ("create_token", "create_copy"):
        fail("token", t)
    if m[2]:
        q = re.fullmatch(r"(" + N + r"|x|that many)(?: additional)? " + KIND, m[2], re.I)
        if not q or name != "create_token" or m[3]:
            fail("token", t)
        if q[1].lower() == "x" and c.x is not None:
            # "Other creatures" are those without the token, which is not there yet.
            c.x = json.loads(json.dumps(c.x).replace('"other", ', "").replace(', "other"', ""))
        e["counters"] = [[counter_kind(q[2], t), value(q[1], c)]]
    else:
        e["tapped"] = True
        if "attacking" in m[1]:
            e["attacking"] = True
    return []


@fx.SENTENCES.append
def about_them(t, c, p, before):
    """ "The tokens are goaded", "The token created this way gains haste": "those tokens", "that token". """
    m = re.match(r"the tokens?(?: created this way)? (?=has|have|is|are|gains?|gets?|can't)", t, re.I)
    if not m or c.last != "tokens":
        return None
    return fx.sentence(("those tokens " if m[0].lower().startswith("the tokens") else "that token ") + t[m.end():], c, p, before)


@fx.SENTENCES.append
def as_well(t, c, p, before):
    """ "Also create a Food token." """
    m = re.fullmatch(r"also (create .+)", t, re.I)
    return fx.sentence(m[1], c, p, before) if m else None


@fx.rule(r"(.+?) (gains? .+? until end of turn) and (attacks? this (?:turn|combat) if able|(?:is|are) goaded)")
def r_gains_and_attacks(m, c, p):
    keep = c.save()
    first = fx.one(m[1] + " " + m[2], c, p)
    c.targets[len(keep[0]):], new = [], c.targets[len(keep[0]):]
    second = fx.one(m[1] + " " + m[3], c, p)
    if c.targets[len(keep[0]):] != new:
        fail("modification", m[0])
    return first + second


@fx.rule(r"transform (all .+|an? .+|(?:up to one (?:other )?|another )?target .+)")
def r_transform_all(m, c, p):
    if "target" in m[1]:
        return [{"transform": objects(m[1], c)}]
    f = exact_noun(re.sub(r"^(?:all|an?) ", "", m[1]), c=c)
    if m[1].startswith("all"):
        return [{"transform": {"each": f}}]
    if c.picks is None or c.picks:
        fail("choice", m[0])
    c.picks.append(pick({"each": f}))
    return [{"transform": "picked"}]


# ---- How many there were ----

@phrases.NUMBERS.append
def created(t, c):
    m = re.fullmatch(r"(?:the number of )?((?:\w+ )*?)tokens? you(?:'ve)? created this turn", t)
    if not m:
        return None
    f = [exact_noun(m[1].strip(), c=c)] if m[1] else []
    return happened({"enters": all_of([*f, "token", {"controller": "you"}])})


# ---- Creating as an event ----

@triggers.rule(r"you create or sacrifice (an?) (.*?)tokens?")
def e_created_or_not(m):
    f = [x for x in (exact_noun(m[2].strip()) if m[2].strip() else None, "token") if x]
    return [triggers.event({"enters": all_of([*f, {"controller": "you"}])}, {"it": "that"}),
            triggers.event({"sacrifices": {"what": all_of(f)}}, {"it": "that"})]


@triggers.rule(r"(~ or another|an?) (.+?) (?:is|are) put into a graveyard from the battlefield or is put into exile from the battlefield")
def e_dies_or_exiled(m):
    f = exact_noun(m[2])
    if m[1].startswith("~"):
        f = any_of(["this", f])
    return triggers.event({"moves": {"what": f, "from": "battlefield", "to": ["graveyard", "exile"]}}, {"it": "that"})



@triggers.rule(r"you create (an?|one or more) (.*?)tokens?")
def e_created(m):
    f = all_of([x for x in (exact_noun(m[2].strip()) if m[2].strip() else None, "token", {"controller": "you"}) if x])
    if m[1] == "one or more":
        return triggers.event({"enters": f}, {"it": None, "amount": True}, one_or_more=True)
    return triggers.event({"enters": f}, {"it": "that"})


@triggers.rule(r"(an?|another|one or more) (.+?) (?:is|are) put into (your|an opponent's|a player's) graveyard from the battlefield")
def e_buried(m):
    side = {"your": {"owner": "you"}, "an opponent's": {"owner": "opponent"}, "a player's": None}[m[3]]
    f = all_of([x for x in (exact_noun(("another " if m[1] == "another" else "") + m[2]), side) if x])
    if m[1] == "one or more":
        return triggers.event({"dies": f}, {"it": None, "amount": True}, one_or_more=True)
    return triggers.event({"dies": f}, {"it": "that"})
