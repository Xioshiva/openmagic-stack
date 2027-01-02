"""Vocabulary and noun phrases: "another creature you control" -> a filter."""
import itertools
import json
import pathlib
import re


class Unsupported(Exception):
    """The text has something that the converter or the engine cannot express."""


NUM = {w: i for i, w in enumerate(
    "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen "
    "sixteen seventeen eighteen nineteen twenty".split())}
NUM.update({"a": 1, "an": 1, "twenty-five": 25, "thirty": 30, "forty": 40, "fifty": 50})
COLORS = {"white": "W", "blue": "U", "black": "B", "red": "R", "green": "G"}
TYPES = {"artifact", "battle", "creature", "enchantment", "instant", "kindred", "land", "planeswalker", "sorcery"}
# Players in the order of the turns. These can go the other way round, so the next
# one is not always who sits to the left.
FROM_YOU = {"starting_with": "you"}
FROM_NEXT = {"except": [FROM_YOU, "you"]}
NEXT_THEN_YOU = {"together": [FROM_NEXT, "you"]}
# Types of cards that are never cast or played.
OTHER_TYPES = {"conspiracy"}
SUPER = {"basic", "legendary", "snow", "world"}


def read_named():
    """The keywords that the engine has as data: what they take, by the words on a card."""
    path = pathlib.Path(__file__).parents[2] / "crates/core/src/keywords.json"
    other = {"jump_start": "jump-start", "web_slinging": "web-slinging", "doctors_companion": "doctor's companion",
             "friends_forever": "partner\u2014friends forever", "character_select": "partner\u2014character select",
             "father_and_son": "partner\u2014father & son", "survivors": "partner\u2014survivors",
             "can_be_commander": "~ can be your commander", "any_number_in_deck": "a deck can have any number of cards named ~"}
    return {other.get(k["name"], k["name"].replace("_", " ")): k for k in json.loads(path.read_text())}


NAMED = read_named()
KEYWORDS = {k: k.replace(" ", "_") for k in (
    "deathtouch,defender,double strike,first strike,flash,flying,haste,hexproof,indestructible,lifelink,menace,"
    "prowess,reach,shroud,trample,vigilance,wither,infect,banding,convoke,improvise,delve,ascend,storied,daybound,nightbound").split(",")}
KEYWORDS["start your engines!"] = "start_your_engines"
IRREGULAR = {"elves": "Elf", "wolves": "Wolf", "dwarves": "Dwarf", "werewolves": "Werewolf", "mercenaries": "Mercenary",
             "allies": "Ally", "faeries": "Faerie", "zombies": "Zombie", "mice": "Mouse", "harpies": "Harpy",
             "pegasi": "Pegasus", "fungi": "Fungus", "homunculi": "Homunculus", "octopuses": "Octopus",
             "cyclopes": "Cyclops", "thalakos": "Thalakos", "heroes": "Hero", "foxes": "Fox", "phoenixes": "Phoenix"}
# Creature types that no card has, only tokens.
TOKEN_ONLY = ("Army Balloon Camarid Caribou Deserter Germ Graveborn Orb Pentavite Pincher Prism Reflection Sand Saproling "
              "Scion Serf Servo Spawn Splinter Survivor Tentacle Tetravite Triskelavite "
              "Automaton Blinkmoth Brainiac Chicken Llama Naga Reveler Rukh Sculpture Urzan").split()
# Subtypes are filled in from the card file, see `learn_subtypes`.
SUBTYPES = {}
# The card being converted, for "named ~".
SELF = None
# The names of all cards, by how they look in small letters.
NAMES = {}
# What it chooses, like "color" and "creature_type".
TOPICS = set()


PLANESWALKERS = set()


def learn_subtypes(cards):
    for c in cards:
        for f in c.get("card_faces") or [c]:
            NAMES[f["name"].lower()] = f["name"]
            for x in re.findall(r"create ([A-Z][^.\n]{2,40}?), an? legendary ", f.get("oracle_text") or ""):
                NAMES.setdefault(x.lower(), x)  # Of a token.
            line = f.get("type_line", "")
            if "\u2014" not in line or "Plane " in line:
                continue
            left, right = line.split("\u2014")[:2]
            if "Time" in right:  # "Time Lord", the only two-word type
                right = right.replace("Time Lord", "")
                SUBTYPES["time lord"] = "Time Lord"
            for s in right.split("//")[0].split():
                SUBTYPES[s.lower()] = s
                if "Planeswalker" in left and "Artifact" not in left:
                    PLANESWALKERS.add(s)
    for s in (*TOKEN_ONLY, *(s for kind in ("artifact", "enchantment", "land") for s in KINDS[kind])):
        SUBTYPES.setdefault(s.lower(), s)
    for low, s in list(SUBTYPES.items()):
        SUBTYPES.setdefault(low + "s", s)
    SUBTYPES.update({k: v for k, v in IRREGULAR.items() if v.lower() in SUBTYPES})


def read_kinds():
    """Which card type subtypes belong to, from the lists of the engine."""
    path = pathlib.Path(__file__).resolve().parents[2] / "crates/core/src/subtypes.rs"
    lists = re.findall(r"const (\w+): &\[&str\] = &\[(.*?)\];", path.read_text(), re.S)
    return {name.lower(): set(re.findall(r'"([^"]+)"', body)) for name, body in lists}


KINDS = read_kinds()


def kind_of(subtype):
    """The card type that has this subtype."""
    return next((kind for kind, names in KINDS.items() if subtype in names), "creature")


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

KW = "|".join(sorted(KEYWORDS, key=len, reverse=True))
# Also those that other cards look for only by name: "creatures with shadow".
BY_NAME = {k: v["name"] for k, v in NAMED.items() if k != "landwalk"} | {k: k for k in ("cycling", "morph", "disguise", "equip", "ward", "foretell", "plot")}
KW_OR_NAME = "|".join(sorted([*KEYWORDS, *BY_NAME], key=len, reverse=True))


def with_keyword(k):
    return {"keyword": KEYWORDS[k]} if k in KEYWORDS else {"has_keyword": BY_NAME[k]}


STAT = {"power": "power", "toughness": "toughness", "mana value": "mana_value"}
EQUIPPED = {"has_attached": {"subtype": "Equipment"}}
ENCHANTED = {"has_attached": {"subtype": "Aura"}}
# "Modified" (rule 700.9): counters, an Equipment or an Aura of its controller.
MODIFIED = {"any_of": ["has_counters", EQUIPPED, {"has_attached": {"all": [{"subtype": "Aura"}, "attached_to_own"]}}]}


# The only kinds of counters with two words.
KIND = r"([+-]\d/[+-]\d|first strike|double strike|[a-z]+)"
# Counters that come with rules which the engine does not have, and words that are not a kind.
NOT_COUNTERS = set("rad poison energy experience ticket defender flash prowess shroud wither infect additional of or the one a an no any those".split())


def counter_kind(t, whole):
    t = t.lower()
    if t in NOT_COUNTERS:
        raise Unsupported(f"{t} counter: {whole}")
    return t.replace(" ", "_")


def this_turn(trigger):
    return {"this_turn": trigger}


def compare(stat, word, v):
    """ "power" "or less" 3 """
    if word == "or less":
        return {stat + "_at_most": v}
    if stat == "toughness":  # There is only an upper limit for it.
        if not isinstance(v, int):
            raise Unsupported("noun: toughness")
        return {"all": [{"type": "creature"}, {"not": {"toughness_at_most": v - 1}}]}
    return {stat + "_at_least": v}


def compare_value(m, c):
    """ "with power less than or equal to the number of cards in your hand" """
    import phrases
    v = phrases.value(m[3], c or phrases.Ctx(None))
    stat = STAT[m[1]]
    less, same = m[2].startswith("less"), "equal" in m[2]
    if not same:
        v = {"plus": [v, -1 if less else 1]}
    return compare(stat, "or less" if less else "or greater", v)


def compare_same(m, c):
    import phrases
    v = phrases.value(m[2], c or phrases.Ctx(None))
    stat = STAT[m[1]]
    return {"all": [compare(stat, "or less", v), compare(stat, "or greater", v)]}


def named_apart(m, c):
    """ "With a different name than that spell" """
    from phrases import known
    s = known(m[1], c) if c else unsupported(m[0])
    return {"not": {"shares": {"what": "name", "with": s}}}


def relative(m, c):
    """ "with lesser power": than what the ability is about."""
    s = "this" if c is None else "that" if c.event == "that" else c.it
    if s not in ("this", "that", "last") and not (isinstance(s, dict) and "target" in s):
        raise Unsupported("noun: " + m[0])
    stat, most = STAT[m[3]], m[2] == "lesser"
    v = {stat + "_of": s}
    if not m[1]:
        v = {"plus": [v, -1 if most else 1]}
    return {f"{stat}_at_{'most' if most else 'least'}": v}


def greatest(m, c):
    stat = STAT[m[2]]
    most = m[1].lower() in ("the greatest", "the highest")
    v = {"greatest" if most else "least": {"of": {"each": exact_noun(m[3], c=c)}, "what": stat}}
    return compare(stat, "or greater" if most else "or less", v)


def players_things(m, c):
    """ "creature that player controls" """
    import phrases
    if c is None:
        raise Unsupported("noun: " + m[0])
    return {"controlled_by": phrases.player(m[1], c)}


def attached(m, c):
    """ "Equipment attached to that creature" """
    import phrases
    if c is None:
        return {"attached_to": "this" if m[1] == "~" else unsupported(m[0])}
    s = phrases.known(m[1], c)
    if isinstance(s, dict) and "each" in s and m[1].startswith("that "):
        s = "whom"  # "2 damage to each creature for each Aura attached to that creature"
    return {"attached_to": s}


def in_the_way(m, c):
    """ "Creature blocking it", "creature it's blocking" """
    import phrases
    who = m[1] or m[2]
    one = "this" if who == "~" else phrases.known(who, c) if c else unsupported(m[0])
    return {"blocks" if m[1] else "blocked_by": one}


def exactly(n):
    """So many colours and not more."""
    return any_of([{"all": [{"color": a} if a in on else {"not": {"color": a}} for a in "WUBRG"]} for on in itertools.combinations("WUBRG", n)])


def one_or_two(m, table):
    return any_of([table[w] for w in m.groups() if w])


def num(x):
    n = "x" if x == "x" else number(x)
    if n is None:
        raise Unsupported("noun: " + x)
    return n


def the_type():
    """What "the chosen type" is about."""
    found = [t for t in ("creature_type", "card_type", "land_type") if t in TOPICS]
    return found[0] if len(found) == 1 else unsupported("the chosen type")


def chosen(topic):
    return {"chosen": topic} if topic in TOPICS else unsupported("the chosen " + topic)


def odd_or_even(stat):
    return {"odd_as_chosen": stat.replace(" ", "_")} if "word" in TOPICS else unsupported("the chosen quality")


# Whether the card is an instant or a sorcery.
INSTANT = False


def the_chosen(w, c=None):
    if c is not None and c.own_types:
        unsupported("the chosen " + w)
    w = w.replace(" ", "_")
    return chosen(the_type()) if w == "type" else chosen({"basic_land_type": "land_type"}.get(w, w))


def attacks(m, c):
    who = {"you": "you", "that player": c and c.they}.get(m[1], "each_opponent") or unsupported(m[0])
    return {"attacking_near" if m[2] else "attacking_player": who}


SUFFIXES = [
    (r"(?:of|that's|that are) (?:the chosen|that) (color|type|creature type|card type|land type|basic land type)", lambda m, c: the_chosen(m[1], c)),
    (r"(?:that aren't|that isn't|that's not) (?:of )?(?:the chosen|that) (color|type|creature type)", lambda m, c: {"not": the_chosen(m[1], c)}),
    (r"with (?:the chosen|that) name", lambda m, c: chosen("name")),
    (r"the chosen player controls", lambda m, c: chosen("player")),
    (r"with (mana value|power|toughness) of (?:the chosen|that) quality", lambda m, c: odd_or_even(m[1])),
    (r"without (mana value|power|toughness) of (?:the chosen|that) quality", lambda m, c: {"not": odd_or_even(m[1])}),
    (r"enchanted player (?:controls|casts)", lambda m, c: {"controlled_by": "enchanted_player"}),
    (r"you control but don't own", lambda m, c: {"all": [{"controller": "you"}, {"not": {"owner": "you"}}]}),
    (r"you own but don't control", lambda m, c: {"all": [{"owner": "you"}, {"not": {"controller": "you"}}]}),
    (r"you (?:both )?own and control", lambda m, c: {"all": [{"owner": "you"}, {"controller": "you"}]}),
    (r"you control", lambda m, c: {"controller": "you"}),
    (r"you own", lambda m, c: {"owner": "you"}),
    (r"you don't control", lambda m, c: {"controller": "opponent"}),
    (r"you don't own", lambda m, c: {"owner": "opponent"}),
    (r"of a (color|type|creature type) chosen this way", lambda m, c: the_chosen(m[1])),
    (r"that aren't of a (color|type|creature type) chosen this way", lambda m, c: {"not": the_chosen(m[1])}),
    (r"(?:an opponent controls|each opponent controls|your opponents control|opponents control|controlled by your opponents|that one of your opponents controls)", lambda m, c: {"controller": "opponent"}),
    (r"(?:that's |that are )?attacking (you|one of your opponents|your opponents|an opponent|that player)( or (?:a )?planeswalkers? (?:you|they) controls?)?", attacks),
    (r"(that player|defending player|they|that opponent|target player|target opponent) controls?", players_things),
    (r"(?:each )?with toughness greater than (?:its|their) power", lambda m, c: "more_toughness_than_power"),
    (r"(?:each )?with power greater than (?:its|their) base power", lambda m, c: "more_than_base_power"),
    (r"with base power and toughness (\d+)/(\d+)", lambda m, c: {"all": [{"base_power": int(m[1])}, {"base_toughness": int(m[2])}]}),
    (r"with base power (\d+)", lambda m, c: {"base_power": int(m[1])}),
    (r"with base power or toughness (\d+)", lambda m, c: {"any_of": [{"base_power": int(m[1])}, {"base_toughness": int(m[1])}]}),
    (r"with (power|toughness|mana value) (x|\d+) (or less|or greater)", lambda m, c: compare(STAT[m[1]], m[3], num(m[2]))),
    (r"with power or toughness (\d+) or less", lambda m, c: {"any_of": [{"power_at_most": int(m[1])}, {"toughness_at_most": int(m[1])}]}),
    (r"with power or toughness (\d+) or greater",
     lambda m, c: {"any_of": [{"power_at_least": int(m[1])}, compare("toughness", "or greater", int(m[1]))]}),
    (r"with (power|toughness|mana value) (less than or equal to|greater than or equal to|less than|greater than) ([^.]+)", compare_value),
    (r"with (power|mana value) equal to ([^.]+)", compare_same),
    (r"with (equal or )?(lesser|greater) (power|toughness|mana value)", relative),
    (r"with a different name than (that spell|that card|~)", named_apart),
    (r"with (the greatest|the highest|the least|the lowest) (power|toughness|mana value) among ([^.]+)", greatest),
    (r"with (power|mana value) (x|\d+)", lambda m, c: {"all": [compare(STAT[m[1]], w, num(m[2])) for w in ("or less", "or greater")]}),
    (r"with (?:a counter|counters|one or more counters) on (?:it|them)", lambda m, c: "has_counters"),
    (r"with no counters on (?:it|them)", lambda m, c: {"not": "has_counters"}),
    (r"with an? " + KIND + r" counter on (?:it|them)", lambda m, c: {"has_counter": counter_kind(m[1], m[0])}),
    (r"with " + KIND + r" counters? on (?:it|them)", lambda m, c: {"has_counter": counter_kind(m[1], m[0])}),
    (r"with(?:out| no) an? " + KIND + r" counter on (?:it|them)", lambda m, c: {"not": {"has_counter": counter_kind(m[1], m[0])}}),
    (r"with no " + KIND + r" counters? on (?:it|them)", lambda m, c: {"not": {"has_counter": counter_kind(m[1], m[0])}}),
    (r"with (%s) (?:or|and/or) (%s)" % (KW_OR_NAME, KW_OR_NAME), lambda m, c: any_of([with_keyword(w) for w in m.groups()])),
    (r"(?:with|that has|that have) (%s)" % KW_OR_NAME, lambda m, c: with_keyword(m[1])),
    (r"with (toxic|flashback|cycling|morph)(?: abilit(?:y|ies))?", lambda m, c: {"has_keyword": m[1]}),
    (r"with a (flashback|cycling|morph) ability", lambda m, c: {"has_keyword": m[1]}),
    (r"with a mana ability", lambda m, c: "has_mana_ability"),
    (r"without (%s)" % KW_OR_NAME, lambda m, c: {"not": with_keyword(m[1])}),
    (r"(?:that's|that are) (white|blue|black|red|green)(?: or (white|blue|black|red|green))?",
     lambda m, c: any_of([{"color": COLORS[w]} for w in m.groups() if w])),
    (r"(?:that's|that are) both (white|blue|black|red|green) and (white|blue|black|red|green)", lambda m, c: all_of([{"color": COLORS[w]} for w in m.groups()])),
    (r"with a basic land type", lambda m, c: any_of([{"subtype": w} for w in ("Plains", "Island", "Swamp", "Mountain", "Forest")])),
    (r"(?:that's|that are) exactly (one|two|three|four) colors?", lambda m, c: exactly(NUM[m[1]])),
    (r"(?:that isn't|that aren't) exactly (one|two|three|four) colors?", lambda m, c: {"not": exactly(NUM[m[1]])}),
    (r"attacking a battle", lambda m, c: {"attacking_a": {"type": "battle"}}),
    (r"(?:that's|that are) an? ([a-z]+(?:, [a-z]+)*,? (?:or|and/or) [a-z]+)", lambda m, c: any_of([known_type(w) for w in re.split(r",? (?:or|and/or) |, ", m[1])])),
    (r"(?:that's|that are) an? (\w+) or an? (\w+)", lambda m, c: any_of([known_type(w) for w in m.groups()])),
    (r"(?:that's|that are) an? token or an? (\w+)", lambda m, c: any_of(["token", known_type(m[1])])),
    (r"(?:that's|that are) (enchanted|equipped|modified) or (enchanted|equipped|modified)", lambda m, c: any_of([word_filter(w) for w in m.groups()])),
    (r"except for (\w+?)s and (\w+?)s", lambda m, c: {"not": any_of(["token" if w == "token" else known_type(w) for w in m.groups()])}),
    (r"(?:that's|that are) colorless", lambda m, c: "colorless"),
    (r"(?:that's|that are) (?:one or more colors|colored)", lambda m, c: {"not": "colorless"}),
    (r"(?:that's|that are) tapped", lambda m, c: "tapped"),
    (r"(?:that's|that are) (enchanted|equipped|modified)", lambda m, c: word_filter(m[1])),
    (r"(?:that isn't|that's not|that aren't) (enchanted|equipped)", lambda m, c: {"not": word_filter(m[1])}),
    (r"(?:that isn't|that's not|that aren't) (white|blue|black|red|green)", lambda m, c: {"not": {"color": COLORS[m[1]]}}),
    (r"(?:that isn't|that's not|that aren't) (legendary|colorless|attacking|token)", lambda m, c: {"not": word_filter(m[1])}),
    (r"(?:that isn't|that's not) an? ((?:[a-z]+, )*[a-z]+),? or ([a-z]+)", lambda m, c: {"not": any_of([known_type(x) for x in [*m[1].split(", "), m[2]]])}),
    (r"(?:that isn't|that's not) an? ([a-z]+)", lambda m, c: {"not": known_type(m[1])}),
    (r"(?:that's |that are )?attached to (~|it|that creature|that permanent|enchanted creature|equipped creature)", attached),
    (r"attached to (creatures|permanents) you control", lambda m, c: {"attached_to": {"each": exact_noun(m[0][12:])}}),
    (r"(?:(?:that's |that are )?blocking (~|it|that creature|enchanted creature|equipped creature)|(?:that )?(~|it|that creature|equipped creature)(?:'s| is) blocking)", in_the_way),
    (r"other than ~", lambda m, c: "other"),
    (r"other than that giver", lambda m, c: {"not": "giver"}),
    (r"named ~", lambda m, c: {"named": SELF}),
    (r"on the battlefield", lambda m, c: "any"),
    (r"that ha(?:s|ve) an adventure", lambda m, c: "has_adventure"),
    (r"with no abilities", lambda m, c: "no_abilities"),
    (r"with abilities", lambda m, c: {"not": "no_abilities"}),
    (r"with(out)? \{x\} in (?:its|their) mana costs?", lambda m, c: {"not": "x_in_cost"} if m[1] else "x_in_cost"),
    # What happened this turn.
    (r"(?:that was |that were )?dealt damage by ~ this turn", lambda m, c: this_turn({"deals_damage": {"source": "this", "to": "creature"}})),
    (r"(?:that was |that were |that's been |that have been )?dealt damage this turn", lambda m, c: this_turn({"is_dealt_damage": "any"})),
    (r"that entered(?: the battlefield)? this turn", lambda m, c: this_turn({"enters": "any"})),
    (r"that (attacked or blocked|attacked|blocked) this turn",
     lambda m, c: any_of([this_turn({w[:-2] + "s": "any"}) for w in m[1].split(" or ")])),
    (r"that didn't attack this turn", lambda m, c: {"not": this_turn({"attacks": "any"})}),
    (r"that (?:came under|entered under) your control this turn", lambda m, c: unsupported(m[0])),
]
SUFFIXES = [(re.compile(p + r"(?=$|[ ,.])"), f) for p, f in SUFFIXES]


def unsupported(t):
    raise Unsupported("noun: " + t)


def known_type(w):
    return type_filter(w) or unsupported(w)


def word_filter(w):
    """A single describing word, or None."""
    if w in COLORS:
        return {"color": COLORS[w]}
    if w in SUPER:
        return {"supertype": w}
    if w in ("tapped", "attacking", "blocking", "colorless", "token", "goaded", "commander", "blocked", "unblocked"):
        return w
    if w in ("face-down", "double-faced"):
        return w.replace("-", "_")
    if w == "transformed":
        return w
    if w == "untapped":
        return {"not": "tapped"}
    if w == "face-up":
        return {"not": "face_down"}
    if w == "kicked":
        return {"paid": "kicker"}
    if w == "prepared":
        return {"cast_as": "prepared"}  # Only said about spells.
    if w == "blocked" or w == "unblocked":
        return None
    if w in ("suspected", "renowned", "monstrous", "saddled"):
        return {"marked": w}
    if w == "stickered":
        return {"stickered": None}
    if w in ("equipped", "enchanted", "modified"):
        return {"equipped": EQUIPPED, "enchanted": ENCHANTED, "modified": MODIFIED}[w]
    if w == "multicolored":
        return MULTI
    if w == "monocolored":
        return {"not": {"any_of": [MULTI, "colorless"]}}
    if w == "kicked":
        return {"paid": "kicker"}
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
    if w in ("outlaw", "outlaws"):
        return any_of([{"subtype": t} for t in ("Assassin", "Mercenary", "Pirate", "Rogue", "Warlock")])
    if w in SUBTYPES:
        return {"subtype": SUBTYPES[w]}
    return None


def commander_of(rest):
    """Whether the word after "commander" is what it describes."""
    w = re.match(r"[a-z-]+", rest)
    return bool(w and (type_filter(w[0]) or w[0] in ("permanent", "permanents", "spell", "spells")))


# "Artifacts and enchantments" is a group of both kinds. "Artifact and creature" could be anything else.
WHOSE = (r"(?:you (?:control|own|cast|don't control)|(?:an opponent|they|that player|target player|target opponent|defending player|enchanted player) (?:controls?|casts?)"
         r"|(?:your|those) opponents (?:control|cast)|attached to [a-z~ ]+?|with mana value (?:\w+|\d+) or (?:less|greater))")
AND = re.compile(r"(?:s|folk) and (?!other)(?:[a-z-]+ )?[a-z-]+s(?=$| " + WHOSE + r"$)|[a-z] and [a-z]+ (?:cards?|spells?)\b")


def noun_phrase(text, zone="battlefield", c=None):
    """Reads a noun phrase without its article. Returns (filter, rest). `c` is
    what earlier words have introduced, for "creature that player controls"."""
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
        if f is None or (m[1] == "token") or m[1] == "commander" and not commander_of(low[m.end() + 1:]):
            break
        pre.append(f)
        i = m.end() + 1
    # The nouns.
    nouns = []
    kind = None
    described = False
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
        elif w in ("commander", "commanders") and zone == "battlefield":
            here = "commander"
        elif w in ("ring-bearer", "ring-bearers"):
            here = "ring_bearer"
        else:
            here = type_filter(w)
        if here is None:
            break
        if not nouns:
            nouns.append([])
        nouns[-1].append(here)
        i = m.end()
        j = re.compile(r"(?:, or |, and/or |, and | or | and/or | and |, )(?=([a-z'-]+))").match(low, i)
        if j and (type_filter(j[1]) or j[1] in ("permanent", "token", "tokens") or (word_filter(j[1]) and "non" not in j[1])) \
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
                described = True
                i = n.end()
            continue
        if i < len(low) and low[i] == " ":
            i += 1
            continue
        break
    if not nouns or not all(nouns):
        raise Unsupported("noun: " + text)
    # "Goblin creature" needs both words; with several nouns the lead words cover all of them.
    if described or len(nouns) > 1 and any(n[-1] == nouns[0][-1] for n in nouns[1:]):
        # "White creature or blue enchantment", "enchanted creature or enchantment
        # creature": the first words are about the first noun only.
        nouns[0] += [f for f in pre if f != "other"]
        pre = [f for f in pre if f == "other"]
    kinds = [["subtype" in f if isinstance(f, dict) else False for f in n] for n in nouns]
    if len(nouns) > 1 and all(all(k) for k in kinds[:-1]) and kinds[-1][0] and not all(kinds[-1]):
        # "Elf or Soldier creature": both are creatures.
        n = kinds[-1].index(False)
        pre = nouns[-1][n:] + pre
        nouns[-1] = nouns[-1][:n]
    main = any_of([all_of(n) for n in nouns])
    out = [main] + pre
    rest = low[i:].strip()
    changed = True
    while changed and rest:
        changed = False
        if rest.startswith("named ") and not rest.startswith("named ~"):
            got, rest = named(rest[6:])
            out.append(got)
            changed = True
            continue
        for rx, f in SUFFIXES:
            m = rx.match(rest)
            if m:
                got = f(m, c)
                if len(nouns) > 1 and m[0].startswith(("with", "that ", "that's", "other")) and "control" not in m[0] \
                        and not re.search("mana value|counter|exactly|this turn|same|shares?|n't share|single target|chosen name", m[0]):
                    # "artifact or creature with flying": only creatures have flying.
                    if "keyword" not in str(got):
                        raise Unsupported("noun: " + text)
                    out[0] = any_of([all_of(n) for n in nouns[:-1]] + [all_of(nouns[-1] + [got])])
                else:
                    out.append(got)
                rest = rest[m.end():].strip()
                changed = True
                break
    if "other" in pre:
        # "Another permanent that shares a type with it" is another one than "it".
        for f in out:
            s = f.get("shares") if isinstance(f, dict) else None
            if s and s["with"] != "this" and (isinstance(s["with"], str) or "target" in s["with"]):
                out.remove("other")
                s["another"] = True
                break
    return all_of(out), rest


def named(rest):
    """The longest name of a card that the text begins with."""
    for i in [len(rest), *(m.start() for m in reversed(list(re.finditer(r"[ ,.]", rest))))]:
        if rest[:i] in NAMES:
            return {"named": NAMES[rest[:i]]}, rest[i:].strip()
    raise Unsupported("noun: named " + rest)


JOINT = r"(?:, (?:and/or|and|or) |,? and/or | and | or |, )"
LISTED = re.compile(r"(.+?)( " + WHOSE + r"| (?:from|in) (?:your|a) (?:graveyard|hand))?")


def listed(text, zone, c):
    """ "Angel spells and Human spells you cast", "artifact, enchantment, or
    nonbasic land an opponent controls": several nouns that have nothing in
    common but whose they are."""
    m = LISTED.fullmatch(text.lower())
    if not m:
        return None
    joints = re.findall(JOINT, m[1])
    parts = re.split(JOINT, m[1])
    if len(parts) < 2 or re.search(r"\btarget\b|\bexcept\b|\beach\b", text.lower()) or any(not x for x in parts):
        return None
    word = joints[-1].strip(", ")
    if not word or any(x.strip(", ") not in ("", word) for x in joints[:-1]):
        return None
    several = word != "or" and all(re.search(r"(?:s|folk)$", x) for x in parts)
    if word != "or" and not several and (not m[2] or any(re.match(r"an? ", x) for x in parts)):
        return None  # "An instant card and a sorcery card" are two cards.
    if m[2] and re.search(r" (?:that|who|with) ", parts[-1]):
        return None  # "a spell that targets a creature" + "you control"
    if word == "or" and any(x.startswith("all ") for x in parts):
        return None  # a choice
    if any(re.search(kind, " ".join(parts)) and not all(re.search(kind, x) for x in parts) for kind in (r"\bcards?\b", r"\bspells?\b")):
        return None  # "a card from their hand or a permanent they control" are in different places.
    whose = [LISTED.fullmatch(x)[2] for x in parts]
    if any(whose) and not (all(whose[:-1]) and m[2]):
        return None
    heads = [re.sub(r"^(?:all |an? )", "", x) for x in parts]
    if heads[0].startswith("other ") and not any(whose):
        return None if any(x.startswith("other ") for x in heads[1:]) else both_other(heads, m[2] or "", zone, c)
    if any(re.search(r" (?:that|who|with|named|without|other than) ", x) for x in heads[:-1]):
        return None  # "creature that isn't an Insect, Rat, or Spider"
    kind = re.search(r" (creatures?|permanents?|artifacts?)$", heads[-1])
    if kind:
        # "Ninja and Rogue creatures"
        heads = [x + kind[0] if " " not in x and not x.endswith("s") and type_filter(x) and "subtype" in type_filter(x) else x for x in heads]
    out = []
    for i, x in enumerate(heads):
        own = "" if any(whose[:-1]) and i < len(heads) - 1 else m[2] or ""
        f, rest = noun_phrase(x + own, zone, c)
        if rest:
            return None
        plain = re.search(r" (?:with|that|who|named|without|other than|of|from|in|attached|on|you|~) ", " " + x + " ")
        if plain and i == len(heads) - 1 and len(set(y.split()[-1] for y in heads[:-1]) & set(x[:plain.start()].split()[-1:])) == 0 \
                and not re.search(r"\b(?:power|toughness|flying|counters?)\b", x):
            return None  # Is it about all of them?
        if f == "any":
            return None
        out.append(f)
    return any_of(out)


def both_other(heads, whose, zone, c):
    """ "Other Orcs and Goblins you control" """
    f = listed(re.sub(r"^other ", "", " and ".join(heads)) + whose, zone, c)
    return f and all_of([f, "other"])


def exact_noun(text, zone="battlefield", c=None):
    # "A basic land card or a Gate card": what follows is only about the second one.
    two = re.fullmatch(r"([^,]+?\bcard) or (?:an? )?([^,]*?\bcard\b(?! (?:from|in|you) )[^,]*)", text) if zone != "stack" else None
    if two and " with " not in two[1]:
        return any_of([exact_noun(x, zone, c) for x in two.groups()])
    keep = c.save() if c is not None else None
    try:
        f, rest = noun_phrase(text, zone, c)
        if not rest:
            return f
        why = Unsupported("noun: " + text)
    except Unsupported as e:
        why = e
    if c is not None:
        c.load(keep)
    try:
        f = listed(text, zone, c)
    except Unsupported:
        f = None
    if f is None:
        if c is not None:
            c.load(keep)
        raise why
    return f


def shuffled_in(these, who="you", zone="graveyard"):
    """Into the library of this player. If there are none, it is shuffled all the same (rule 701.24d): "none of the
    cards in their graveyard" says whose library it is."""
    return {"shuffle_into_library": {"together": [these, {"cards_in": {"zone": zone, "who": who, "filter": {"not": "any"}}}]}}
