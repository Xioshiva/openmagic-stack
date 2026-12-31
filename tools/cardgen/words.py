"""Vocabulary and noun phrases: "another creature you control" -> a filter."""
import re


class Unsupported(Exception):
    """The text has something that the converter or the engine cannot express."""


NUM = {w: i for i, w in enumerate(
    "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen "
    "sixteen seventeen eighteen nineteen twenty".split())}
NUM.update({"a": 1, "an": 1})
COLORS = {"white": "W", "blue": "U", "black": "B", "red": "R", "green": "G"}
TYPES = {"artifact", "battle", "creature", "enchantment", "instant", "kindred", "land", "planeswalker", "sorcery"}
SUPER = {"basic", "legendary", "snow", "world"}
KEYWORDS = {k: k.replace(" ", "_") for k in (
    "deathtouch,defender,double strike,first strike,flash,flying,haste,hexproof,indestructible,lifelink,menace,"
    "prowess,reach,shroud,trample,vigilance,wither,infect").split(",")}
IRREGULAR = {"elves": "Elf", "wolves": "Wolf", "dwarves": "Dwarf", "werewolves": "Werewolf", "mercenaries": "Mercenary",
             "allies": "Ally", "faeries": "Faerie", "zombies": "Zombie", "mice": "Mouse", "harpies": "Harpy",
             "pegasi": "Pegasus", "fungi": "Fungus", "homunculi": "Homunculus", "octopuses": "Octopus",
             "cyclopes": "Cyclops", "thalakos": "Thalakos", "heroes": "Hero", "foxes": "Fox", "phoenixes": "Phoenix"}
# Creature types that no card has, only tokens.
TOKEN_ONLY = ("Army Balloon Camarid Caribou Deserter Germ Graveborn Orb Pentavite Pincher Prism Reflection Sand Saproling "
              "Scion Serf Servo Spawn Splinter Survivor Tentacle Tetravite Triskelavite").split()
# Subtypes are filled in from the card file, see `learn_subtypes`.
SUBTYPES = {}
# The card being converted, for "named ~".
SELF = None


def learn_subtypes(cards):
    for c in cards:
        for f in c.get("card_faces") or [c]:
            line = f.get("type_line", "")
            if "\u2014" not in line or "Plane " in line:
                continue
            left, right = line.split("\u2014")[:2]
            if "Time" in right:  # "Time Lord", the only two-word type
                right = right.replace("Time Lord", "")
                SUBTYPES["time lord"] = "Time Lord"
            for s in right.split("//")[0].split():
                SUBTYPES[s.lower()] = s
    for s in TOKEN_ONLY:
        SUBTYPES.setdefault(s.lower(), s)
    for low, s in list(SUBTYPES.items()):
        SUBTYPES.setdefault(low + "s", s)
    SUBTYPES.update({k: v for k, v in IRREGULAR.items() if v.lower() in SUBTYPES})


def number(w):
    """A plain number word, or None."""
    w = w.lower()
    if w in NUM:
        return NUM[w]
    return int(w) if w.isdigit() else None


def all_of(fs):
    flat = []
    for f in fs:
        flat += f["all"] if isinstance(f, dict) and "all" in f else [f]
    out = []
    for f in flat:
        if f != "any" and f not in out:
            out.append(f)
    return "any" if not out else out[0] if len(out) == 1 else {"all": out}


def any_of(fs):
    return fs[0] if len(fs) == 1 else {"any_of": fs}


PERMANENT_TYPES = any_of([{"type": t} for t in ("artifact", "battle", "creature", "enchantment", "land", "planeswalker")])
MULTI = {"any_of": [{"all": [{"color": a}, {"color": b}]} for i, a in enumerate("WUBRG") for b in "WUBRG"[i + 1:]]}

SUFFIXES = [
    (r"you control", lambda m: {"controller": "you"}),
    (r"you own", lambda m: {"owner": "you"}),
    (r"you don't control", lambda m: {"controller": "opponent"}),
    (r"(?:an opponent controls|your opponents control|opponents control)", lambda m: {"controller": "opponent"}),
    (r"with (?:power|base power) (\d+) or greater", lambda m: {"power_at_least": int(m[1])}),
    (r"with power (\d+) or less", lambda m: {"power_at_most": int(m[1])}),
    (r"with toughness (\d+) or less", lambda m: {"toughness_at_most": int(m[1])}),
    (r"with toughness (\d+) or greater",
     lambda m: {"all": [{"type": "creature"}, {"not": {"toughness_at_most": int(m[1]) - 1}}]}),
    (r"with mana value (\d+) or greater", lambda m: {"mana_value_at_least": int(m[1])}),
    (r"with mana value (\d+) or less", lambda m: {"mana_value_at_most": int(m[1])}),
    (r"with mana value (\d+)", lambda m: {"all": [{"mana_value_at_least": int(m[1])}, {"mana_value_at_most": int(m[1])}]}),
    (r"with an? (\+1/\+1|-1/-1|[a-z]+) counter on (?:it|them)", lambda m: {"has_counter": m[1]}),
    (r"with \+1/\+1 counters? on (?:it|them)", lambda m: {"has_counter": "+1/+1"}),
    (r"with no (\+1/\+1|-1/-1|[a-z]+) counters? on (?:it|them)", lambda m: {"not": {"has_counter": m[1]}}),
    (r"with (%s)" % "|".join(KEYWORDS), lambda m: {"keyword": KEYWORDS[m[1]]}),
    (r"without (%s)" % "|".join(KEYWORDS), lambda m: {"not": {"keyword": KEYWORDS[m[1]]}}),
    (r"that's (white|blue|black|red|green)", lambda m: {"color": COLORS[m[1]]}),
    (r"(?:that's|that are) colorless", lambda m: "colorless"),
    (r"(?:that's|that are) tapped", lambda m: "tapped"),
    (r"(?:that isn't|that's not|that aren't) (white|blue|black|red|green)", lambda m: {"not": {"color": COLORS[m[1]]}}),
    (r"other than ~", lambda m: "other"),
    (r"named ~", lambda m: {"named": SELF}),
]
SUFFIXES = [(re.compile(p + r"(?=$|[ ,.])"), f) for p, f in SUFFIXES]


def word_filter(w):
    """A single describing word, or None."""
    if w in COLORS:
        return {"color": COLORS[w]}
    if w in SUPER:
        return {"supertype": w}
    if w in ("tapped", "attacking", "blocking", "colorless", "token"):
        return w
    if w == "untapped":
        return {"not": "tapped"}
    if w == "multicolored":
        return MULTI
    if w == "monocolored":
        return {"not": {"any_of": [MULTI, "colorless"]}}
    if w == "historic":
        return any_of([{"type": "artifact"}, {"supertype": "legendary"}, {"subtype": "Saga"}])
    if w.startswith("non"):
        inner = word_filter(w[3:].lstrip("-"))
        inner = inner or type_filter(w[3:].lstrip("-"))
        return {"not": inner} if inner else None
    return None


def type_filter(w):
    """A type word, singular or plural, or None."""
    s = {"sorceries": "sorcery"}.get(w, w[:-1] if w.endswith("s") else w)
    if s in TYPES:
        return {"type": s}
    if w in SUBTYPES:
        return {"subtype": SUBTYPES[w]}
    return None


# "Artifacts and enchantments" is a group of both kinds. "Artifact and creature" could be anything else.
AND = re.compile(r"s and (?!other)[a-z-]+s$|[a-z] and [a-z]+ (?:cards|spells)\b")


def noun_phrase(text, zone="battlefield"):
    """Reads a noun phrase without its article. Returns (filter, rest)."""
    s = text
    low = s.lower()
    pre = []
    i = 0

    def eat(pattern):
        nonlocal i
        m = re.compile(pattern).match(low, i)
        if m:
            i = m.end()
        return m

    if eat(r"(?:another|other) "):
        pre.append("other")
    # Describing words, possibly in a list: "attacking or blocking", "white or black".
    while True:
        m = re.compile(r"([a-z'-]+),? (?:or|and/or) ([a-z'-]+) (?=[a-z])").match(low, i)
        if m and word_filter(m[1]) and word_filter(m[2]):
            pre.append(any_of([word_filter(m[1]), word_filter(m[2])]))
            i = m.end()
            continue
        m = re.compile(r"((?:non[a-z-]+, )+)(non[a-z-]+) ").match(low, i)
        if m:
            parts = [word_filter(w) for w in m[1].rstrip(", ").split(", ") + [m[2]]]
            if None in parts:
                raise Unsupported("noun: " + text)
            pre += parts
            i = m.end()
            continue
        m = re.compile(r"([a-z'-]+)(?= [a-z~])").match(low, i)
        f = word_filter(m[1]) if m else None
        if f is None or (m[1] == "token"):
            break
        pre.append(f)
        i = m.end() + 1
    # The nouns.
    nouns = []
    kind = None
    while True:
        m = re.compile(r"[a-z'-]+").match(low, i)
        if not m:
            break
        w = m[0]
        if w == "time" and low.startswith("time lord", i):
            nouns.append([{"subtype": "Time Lord"}])
            i += len("time lords" if low.startswith("time lords", i) else "time lord")
            continue
        here = None
        if w in ("permanent", "permanents"):
            here = "any" if zone == "battlefield" else PERMANENT_TYPES
        elif w in ("card", "cards", "spell", "spells"):
            if kind or (not nouns and w.startswith("card") and zone == "battlefield"):
                break
            kind = w.rstrip("s")
            i = m.end()
            if not nouns:
                nouns.append(["any"])
            if i < len(low) and low[i] == " ":
                i += 1
            break
        elif w in ("token", "tokens"):
            here = "token"
        else:
            here = type_filter(w)
        if here is None:
            break
        if not nouns:
            nouns.append([])
        nouns[-1].append(here)
        i = m.end()
        j = re.compile(r"(?:, or |, and/or |, and | or | and/or | and |, )(?=([a-z'-]+))").match(low, i)
        if j and (type_filter(j[1]) or j[1] in ("permanent",) or (word_filter(j[1]) and "non" not in j[1])) \
                and (j[0] != " and " or AND.match(low, i - 1)):
            # A list of nouns; a describing word here belongs to the next noun only.
            i = j.end()
            nouns.append([])
            while True:
                n = re.compile(r"([a-z'-]+) ").match(low, i)
                f = word_filter(n[1]) if n else None
                if f is None or f == "token":
                    break
                nouns[-1].append(f)
                i = n.end()
            continue
        if i < len(low) and low[i] == " ":
            i += 1
            continue
        break
    if not nouns or not all(nouns):
        raise Unsupported("noun: " + text)
    # "Goblin creature" needs both words; with several nouns the lead words cover all of them.
    main = any_of([all_of(n) for n in nouns])
    out = [main] + pre
    rest = low[i:].strip()
    changed = True
    while changed and rest:
        changed = False
        for rx, f in SUFFIXES:
            m = rx.match(rest)
            if m:
                got = f(m)
                if len(nouns) > 1 and m[0].startswith(("with", "that", "other")) and "mana value" not in m[0]:
                    # "artifact or creature with flying": only creatures have flying.
                    if "keyword" not in str(got):
                        raise Unsupported("noun: " + text)
                    out[0] = any_of([all_of(n) for n in nouns[:-1]] + [all_of(nouns[-1] + [got])])
                else:
                    out.append(got)
                rest = rest[m.end():].strip()
                changed = True
                break
    return all_of(out), rest


def exact_noun(text, zone="battlefield"):
    f, rest = noun_phrase(text, zone)
    if rest:
        raise Unsupported("noun: " + text)
    return f
