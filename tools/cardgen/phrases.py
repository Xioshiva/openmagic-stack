"""Numbers, players and objects: "twice X", "each opponent", "target creature"."""
import copy
import json
import re

import words
from samegroup import mention
from words import KEYWORDS, KIND, Unsupported, all_of, any_of, counter_kind, exact_noun, number

N = r"(?:a|an|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|twenty-five|twenty|thirty|forty|fifty|\d+)"
KW = "|".join(sorted(KEYWORDS, key=len, reverse=True))
PT = r"([+-](?:\d+|x))/([+-](?:\d+|x))"
MANA = r"(?:\{[^{}]+\})+"

def begin(c, who, zone, mark="pool", it=True):
    """The next words can be about these cards, which are `last` now."""
    mark = Mark(mark)
    c.pool = {"who": who, "zone": zone, "mark": mark, "rest": False}
    c.moved, c.last = None, mark
    if it:
        c.it = "last"
    if who != "you" and zone in ("library", "hand"):
        c.they = who


class Mark(str):
    """What `last` holds. A new one for each set of cards, so that others that
    are "moved" as well are not taken for these."""


class Ctx:
    """What earlier words of the same ability have introduced."""

    def __init__(self, tokens, it=None, they=None, spell=False, amount=False, instants=False, about_spell=False, pair=None,
                 aims=False, aimed=False, event_word=None, its_x=False, rolled=None):
        self.event_word = event_word  # "clashes" and the like, if that is what happened
        self.clashed = None   # the condition that somebody won the clash
        self.pair = pair      # the other creature of "~ blocks a creature"; "it" is not clear then
        self.targets = []
        self.tokens = tokens
        self.it = it          # what "it" means
        self.they = they      # what "that player" means
        self.spell = spell
        self.amount = amount  # whether "that much" means something
        self.x = None         # "where X is ..."
        self.meant = None     # the same, for the sentences after it
        self.has_x = False
        self.votes = None     # the words that players voted for, "objects" or "players"
        self.kind = False     # a kind of counter was chosen
        self.locked = None    # a number that is counted as the ability triggers
        self.moved = None     # `it` was moved by the previous effect, so it is `last` now
        self.last = None      # what `last` holds: "tokens", "moved" ...
        self.swept = False    # whether a whole group was destroyed or returned
        self.gone = "last"    # where a sacrificed or discarded object is found: "paid" if it was a cost
        self.instants = instants  # "that spell" is an instant or sorcery
        self.about_spell = about_spell  # `that` is a spell on the stack
        self.paid = False     # a sacrifice was part of the cost
        self.group = False
        self.branch = False   # inside "if ..., ..."
        self.aims = aims      # "it" is a spell with a target that the text talks about as well
        self.aimed = aimed    # `that` is a spell or ability on the stack that targets something
        self.tapped = False   # untapped creatures were tapped as a cost
        self.event = it       # what the trigger is about
        self.shuffles = False  # a search was read, but not the shuffling after it
        self.prior = None     # the effects so far, where the last sentence began, and what everything meant before it
        self.lately = None    # the kind of counter that the latest condition was about
        self.made = None      # the latest "create ...": "two of those tokens"
        self.glance = None    # where the effect of "you may look at" stands
        self.offer = None     # the text of the last "you may ..."
        self.offered = None   # and what everything meant before it
        self.rolled = rolled  # "coins", "dice" or "one" (die): what was flipped or rolled, or "these" dice of a trigger
        self.flips = 0        # how many coins
        self.flipped = None   # the instruction that flips them
        self.its_x = its_x    # the event is a spell with {X}, and X is the X of that spell
        self.times = False    # a cost was paid any number of times
        self.energy = False   # {E} was part of a cost
        self.counters = False  # counters were removed as a cost
        self.counted = False  # a number of things was chosen ("moved": and discarded): "that many"
        self.pool = None      # the cards that were looked at or revealed, see picking.py
        self.inside = None    # the effects of the latest "if ..., ..." about a group
        self.either = None    # what "it" and the like meant before the latest "if ..., ..."
        self.earlier = None   # what everything meant before the latest sentence
        self.said = None      # the words of the condition in the latest sentence
        self.picks = None     # what has to be chosen before the instruction that is being read
        self.elsewhere = False  # the text gives something to cards in the hand or graveyard or to spells
        self.acts = []        # every instruction so far, see thisway.py
        self.rounding = None  # "Round up each time."
        self.again = []       # groups that the text comes back to, see samegroup.py
        self.notes = None     # what the spell remembers from the moment that it was cast, for `as_cast`
        self.prevented = None  # what "it" is after the latest prevention, and that effect, see damage.py
        self.cost = None      # what a cost did: "sacrificed", "discarded" ...
        self.defines = False  # it says what the power and toughness of the card are
        self.when = None      # the event of the trigger
        self.those = False    # which is about several objects at once
        self.compared = None  # the latest condition: "the difference"
        self.words = None     # and its text
        self.linked = None    # "other" if only another ability of the card exiles something: "the exiled card"
        self.reflex = None    # what "when you do, ..." is about, and that ability
        self.beyond = None    # what "that creature" is in what each of a group gets
        self.buried = False   # "if ~ is in your graveyard, ..."
        self.either_player = False  # "that player or that planeswalker's controller" is about a target
        self.asker = None     # who "that player" is in "that player may ..."
        self.added = None     # what every player could pay any amount of
        self.asked = None     # the "if ..." of the trigger
        self.second_player = None  # "the second player" of the Oaths
        self.own_types = False  # each player chose a type or colour of their own
        self.both = None      # two targets that the text tells apart, see pairs.py
        self.attacks = False  # it only happens while ~ attacks: "defending player"
        self.named = False    # the latest sentence is about the card itself and names it
        self.away = None      # what went to a hand or library, where "it" can't be followed

    def save(self):
        """What reading some words may change, to try again another way."""
        return list(self.targets), self.it, self.they, self.moved, self.last, self.group, self.pair, self.pool, self.named, self.away, len(self.acts)

    def load(self, saved):
        self.targets[:] = saved[0]
        self.it, self.they, self.moved, self.last, self.group, self.pair, self.pool, self.named, self.away, acts = saved[1:]
        del self.acts[acts:]

    def fresh(self):
        """For an ability with its own targets that comes from this one."""
        n = copy.copy(self)
        n.targets, n.has_x, n.acts = [], False, []
        about_target = lambda x: isinstance(x, dict) and "target" in json.dumps(x)
        n.it = None if about_target(self.it) else self.it
        n.they = None if about_target(self.they) else self.they
        return n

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


def check_mana(s):
    for sym in re.findall(r"\{([^{}]+)\}", s):
        if not re.fullmatch(r"\d+|X|S|[WUBRGC]|(?:[WUBRG2C]/)?[WUBRG]/[WUBRGP]|[2C]/[WUBRG]", sym):
            fail("mana symbol", "{" + sym + "}")
    return s


# ---- Numbers ----

# More words for numbers: functions of the text and the context, or None.
NUMBERS = []


# Objects that are chosen without a target: functions of the text and the
# context, or None.
CHOSEN = []
# Groups that begin with a target: "target creature and all other ...".
GROUPS = []


def extra(t, c):
    for f in NUMBERS:
        r = f(t, c)
        if r is not None:
            return r
    return None


THIS_TURN = r"(?: this turn)"
EVERY_COLOR = {"white": "W", "blue": "U", "black": "B", "red": "R", "green": "G"}
KINDS = {"card types": "card_type", "colors": "color", "basic land types": "basic_land_type", "names": "name",
         "mana values": "mana_value", "powers": "power", "toughnesses": "toughness"}


def happened(t):
    return {"happened": t}


def total(t):
    return {"total_of": t}


def value(t, c):
    """ "three", "X", "the number of creatures you control" ... """
    t = t.strip().lower()
    n = number(t)
    if n is not None:
        return n
    if t == "x":
        if c.x is not None:
            return c.x
        if c.its_x and c.event == "that":
            return {"x_of": "that"}
        if c.meant is not None:
            return c.meant
        c.has_x = True
        return "x"
    if t in ("that much", "that many", "that amount", "that damage") and c.amount and c.counted != "moved":
        return "that_much"
    r = extra(t, c)
    if r is not None:
        return r
    if t.startswith("twice "):
        return {"times": [2, value(t[6:], c)]}
    m = re.fullmatch(r"(.+) plus (one|two|three|\d+)", t) or None
    if m:
        return {"plus": [value(m[1], c), number(m[2])]}
    m = re.fullmatch(r"(one|two|three|\d+) plus (.+)", t)
    if m:
        return {"plus": [number(m[1]), value(m[2], c)]}
    m = re.fullmatch(r"(.+) minus (one|two|three|\d+)", t)
    if m:
        return {"plus": [value(m[1], c), -number(m[2])]}
    m = re.fullmatch(r"(?:the )?(?:total )?number of (.+)", t)
    if m:
        return count(m[1], c)
    m = re.fullmatch(r"(?:the )?total (power|toughness|mana value) of (.+)", t)
    if m and not m[2].startswith(("the ", "those", "that")):
        return {m[1].replace(" ", "_") + "_of": group(m[2], c)}
    m = re.fullmatch(r"(?:the )?(?:greatest|highest) (power|toughness|mana value) among (.+)", t)
    if m:
        return {"greatest": {"of": group(m[2], c), "what": m[1].replace(" ", "_")}}
    if t == "the power of the creature it targets" and c.aims:
        return {"power_of": {"target": 0}}
    if t == "the greatest mana value of a commander you own on the battlefield or in the command zone":
        mine = {"all": ["commander", {"owner": "you"}]}
        return {"greatest": {"of": {"together": [{"each": mine}, {"cards_in": {"zone": "command", "who": "you", "filter": "commander"}}]},
                             "what": "mana_value"}}
    m = re.fullmatch(r"the total amount of (noncombat )?damage dealt to your opponents this turn", t)
    if m:
        return total({"deals_damage": {"source": "any", "to": "opponent", **({"noncombat_only": True} if m[1] else {})}})
    m = re.fullmatch(r"your devotion to (\w+)(?: and (?:to )?(\w+))?", t)
    if m and all(w in EVERY_COLOR for w in m.groups() if w):
        return {"devotion": [EVERY_COLOR[w] for w in m.groups() if w]}
    m = re.fullmatch(r"(~|it|that creature|enchanted creature|equipped creature)(?:'s|s) base (power|toughness)", t)
    if m:
        return {"base_" + m[2] + "_of": known(m[1], c)}
    m = re.fullmatch(r"(?:the )?(power|toughness|mana value) of (.+)", t)
    if m:
        return {m[1].replace(" ", "_") + "_of": known(m[2], c)}
    m = re.fullmatch(r"(~|it|that creature|that card|that spell|that permanent|the amassed army|the sacrificed (?:creature|permanent|artifact)|"
                     r"the discarded card|the exiled card|the revealed card|enchanted creature|equipped creature)(?:'s|s) (power|toughness|mana value)", t)
    if m:
        what = gone(m[1], c) or known(m[1], c)
        return {m[2].replace(" ", "_") + "_of": as_it_was(what, c) if m[2] == "mana value" else what}
    if t in ("your life total",):
        return {"life_of": "you"}
    if t == "the chosen number" and "number" in words.TOPICS:
        return "chosen_number"
    m = re.fullmatch(r"(?:the )?(?:amount of |total )?life (you|your opponents|you've|an opponent) (gained|lost)" + THIS_TURN, t)
    if m:
        who = "you" if m[1].startswith("you") and "opp" not in m[1] else "opponent"
        return total({m[2].replace("gained", "gains").replace("lost", "loses") + "_life": who})
    m = re.fullmatch(r"(?:the )?(?:amount of |total )?life lost by your opponents" + THIS_TURN, t)
    if m:
        return total({"loses_life": "opponent"})
    if t in ("the amount of mana spent to cast ~", "the amount of mana spent to cast it", "the amount of mana spent to cast this spell") \
            and c.it in (None, "this"):
        return "mana_spent"
    if t in ("the number of times it was kicked", "the number of times ~ was kicked"):
        return {"times_paid": "kicker"}
    fail("value", t)


def group(t, c):
    """ "creatures you control", "cards in your graveyard" as a selector."""
    t = re.sub(r"^other ", "other ", t.strip().lower())
    m = re.fullmatch(r"(.+?) in (your|all|each|each player's|that player's|each opponent's|your opponents') graveyards?", t)
    if m:
        who = {"your": "you", "all": "each_player", "each": "each_player", "each player's": "each_player", "that player's": c.they}.get(
            m[2], "each_opponent")
        if who is None:
            fail("count", t)
        return {"cards_in": {"zone": "graveyard", "who": who, "filter": exact_noun(m[1], "graveyard", c=c)}}
    return {"each": exact_noun(re.sub(r" on the battlefield$", "", t), c=c)}


def count(t, c):
    """What stands after "the number of" or "for each"."""
    t = t.strip().lower()
    r = extra(t, c)
    if r is not None:
        return r
    m = re.fullmatch(r"(.+?) (?:and each|plus the number of) (.+)", t)
    if m:
        return {"plus": [count(m[1], c), count(m[2], c)]}
    if t in ("card in your hand", "cards in your hand"):
        return {"hand_size_of": "you"}
    if t in ("cards in that player's hand", "card in that player's hand", "cards in their hand", "card in their hand") and c.they:
        return {"hand_size_of": c.they}
    if t in ("cards in your opponents' hands", "card in your opponents' hands"):
        return {"hand_size_of": "each_opponent"}
    if t in ("cards in all players' hands", "card in all players' hands"):
        return {"hand_size_of": "each_player"}
    if t in ("opponents you have", "opponent you have", "opponent"):
        return {"count_sel": "each_opponent"}
    if t in ("player", "players in the game", "player in the game"):
        return {"count_sel": "each_player"}
    if t in ("creature in your party", "creatures in your party"):
        return {"party": "you"}
    m = re.fullmatch(r"poison counters? (your opponents have|that player has)", t)
    if m:
        return {"poison_of": "each_opponent" if "your" in m[1] else c.they or fail("count", t)}
    m = re.fullmatch(r"times (?:~|it|this spell) was kicked", t) or re.fullmatch(r"time (?:~|it|this spell) was kicked", t)
    if m:
        return {"times_paid": "kicker"}
    m = re.fullmatch(r"colors? of mana spent to cast (?:~|it|this spell)", t)
    if m and c.it in (None, "this"):
        return "colors_spent"
    m = re.fullmatch(r"mana spent to cast (?:~|it|this spell)", t)
    if m and c.it in (None, "this"):
        return "mana_spent"
    m = re.fullmatch(KIND + r" counters? on (~|it|that creature|enchanted creature|equipped creature|that giver)", t)
    if m:
        return {"counters_on": {"on": known(m[2], c), "kind": counter_kind(m[1], t)}}
    m = re.fullmatch(r"(card type|color|basic land type|mana value|name)s? among (.+)", t) or re.fullmatch(
        r"different (power|mana value|name|color)s? among (.+)", t)
    if m:
        return {"kinds": {"of": group(m[2], c), "what": m[1].replace(" ", "_")}}
    m = re.fullmatch(r"differently named (.+)", t)
    if m:
        return {"kinds": {"of": group(m[1], c), "what": "name"}}
    m = re.fullmatch(r"(?:life|1 life) (you|your opponents)(?:'ve| have)? (gained|lost) this turn", t)
    if m:
        return value(f"life {m[1]} {m[2]} this turn", c)
    m = re.fullmatch(r"(.+?) that attacked this turn", t)
    if m:
        return {"objects_of": {"attacks": exact_noun(m[1], c=c)}}
    m = re.fullmatch(r"(.+?) you attacked with this turn", t)
    if m:
        return {"objects_of": {"attacks": all_of([exact_noun(m[1], c=c), {"controller": "you"}])}}
    if t in ("opponent you attacked this turn", "opponents you attacked this turn"):
        return {"players_of": {"attacks_player": {"what": {"controller": "you"}, "whom": "opponent"}}}
    if re.fullmatch(r"opponents? who (?:was|were) dealt damage this turn", t):
        return {"players_of": {"deals_damage": {"source": "any", "to": "opponent"}}}
    if re.fullmatch(r"cards? you've cycled or discarded this turn", t):
        return happened({"discards": "you"})
    if t in ("colors of the creature it targets", "color of the creature it targets"):
        return {"kinds": {"of": {"target": 0}, "what": "color"}}
    m = re.fullmatch(KIND + r" counters? on the creature it targets", t)
    if m and c.aims:
        return {"counters_on": {"on": {"target": 0}, "kind": counter_kind(m[1], t)}}
    m = re.fullmatch(r"(.+?) that (?:died|was put into a graveyard from the battlefield|were put into graveyards from the battlefield)"
                     r"( under your control)? this turn", t)
    if m:
        f = exact_noun(m[1], c=c)
        return happened({"dies": all_of([f, {"controller": "you"}]) if m[2] else f})
    m = re.fullmatch(r"(cards?) (you|your opponents|that player)(?:'ve| have| has)? (drawn|drew|discarded) this turn", t)
    if m and m[2] != "that player":
        who = "you" if m[2] == "you" else "opponent"
        return happened({"draws" if m[3][0:2] == "dr" else "discards": who})
    m = re.fullmatch(r"(other )?(.*?spells?) (you've cast|you cast|cast|your opponents have cast) this turn", t)
    if m and (not m[1] or c.spell):
        f = all_of([exact_noun(m[2], "stack", c=c)] + (["other"] if m[1] else []))
        w = {"who": {"you": "you", "cast": "any"}.get(m[3].split("'")[0].split()[0], "opponent")}
        if f != "any":
            w["what"] = f
        return happened({"casts_spell": w})
    m = re.fullmatch(r"(.+?) (?:you've sacrificed|you sacrificed) this turn", t)
    if m:
        return happened({"sacrifices": {"what": exact_noun(m[1], c=c)}})
    m = re.fullmatch(r"(.+?) sacrificed this turn", t)
    if m:
        return happened({"sacrifices": {"who": "any", "what": exact_noun(m[1], c=c)}})
    m = re.fullmatch(r"(.+? cards?) put into your graveyard(?: from anywhere)? this turn", t)
    if m:
        return happened({"moves": {"what": all_of([exact_noun(m[1], "graveyard", c=c), {"not": "token"}, {"owner": "you"}]), "to": "graveyard"}})
    if " in " in t and "graveyard" in t:
        return {"count_sel": group(t, c)}
    if t.startswith(("card", "times ", "color ", "colors ", "basic land type", "different", "creature that died")):
        fail("count", t)
    return {"count": exact_noun(re.sub(r" on the battlefield$", "", t), c=c)}


def times(v, n):
    return v if n == 1 else n if v == 1 else {"times": [n, v]}


def signed(t, c):
    v = value(t[1:], c)
    if t[0] == "+":
        return v
    return -v if isinstance(v, int) else {"times": [-1, v]}


# ---- Who and what ----

HOST = ("enchanted creature", "equipped creature", "enchanted permanent", "enchanted land", "enchanted artifact",
        "enchanted enchantment", "enchanted planeswalker", "fortified land")

# "that creature", "each of those lands", "the exiled cards"
MENTIONED = re.compile(r"(?:each of |both of |all of )?(?:them|(?:that|those) (?:creature|permanent|card|land|artifact|spell|token|enchantment|"
                       r"planeswalker|vehicle|aura|equipment|creature or planeswalker|creature or vehicle|source|spirit|goblin|zombie|elf|dragon)s?|"
                       r"the (?:creature|token|permanent|copie|copy|card|exiled card|returned card|milled card|chosen creature|chosen permanent)s?)")


def top_exiled(c):
    """Whether what moved last are cards that went from a library to exile."""
    import thisway
    for e in reversed(c.acts):
        if any(k in thisway.MOVERS or k == "put_onto_battlefield" for k, _ in thisway.inner(e)):
            return "exile" in e and "top_cards" in str(e)
    return False


SEVERAL = re.compile(r"(?:each of |both of |all of )?(?:them|they|those (?!player|opponent)\w+s)")
EXILED = re.compile(r"the exiled (?:cards?|creatures?|permanents?)")


def no_permanent(c):
    """Whether what was picked is a card that did not become a permanent."""
    for i in range(len(c.acts) - 1, -1, -1):
        e = c.acts[i]
        if isinstance(e, dict) and "pick" in e:
            text = json.dumps(c.acts[i:])
            return '"cards_in"' in json.dumps(e) and '"put_onto_battlefield"' not in text and "Aura" not in text
    return False


def known(t, c):
    """An object that has been mentioned before; no new targets."""
    t = t.strip().lower()
    if c.last == "milled" and (t.startswith("the milled") or t in ("that card", "those cards") and c.event != "that"):
        return "last"
    if t == "~":
        return "this"
    if c.those and c.it is None and c.last is None and SEVERAL.fullmatch(t):
        return "those"
    if t in ("they", "them") and c.it == "this" and c.they:
        fail("unclear", t)
    if t == "that giver":
        return "giver"
    if c.aimed and t in ("that spell or ability", "that spell", "that ability") and (t != "that spell" or not c.targets):
        return "that"
    if t == "that spell" and c.about_spell and c.event == "that" and (
            c.it in ("picked", "last", "this") or isinstance(c.it, dict) and "target" in c.it and "spell" not in str(c.targets[c.it["target"]]["what"])):
        return "that"
    if t in HOST or t == "the creature" and c.event == "host":
        return "host"
    if c.it == "picked" and no_permanent(c) and re.fullmatch(r"(?:that|those|the) (?:creature|permanent|land|artifact|enchantment|planeswalker)s?", t):
        # "~ deals 6 damage to target creature. You may exile a card from your graveyard. If you do, ... that creature's controller."
        old = [i for i, x in enumerate(c.targets) if "permanent" in str(x["what"])]
        return {"target": old[0]} if len(old) == 1 and c.event != "that" else fail("unclear", t)
    if t == "that card" and (c.pool or {}).get("dug") and c.last in ("moved", "found") and isinstance(c.it, dict) and "target" in c.it \
            and not re.search("card_in|spell", str(c.targets[c.it["target"]]["what"])):
        # "... until you exile a nonland card. ~ deals damage to any target equal to that card's mana value."
        return "last"
    if c.it == "last" and (c.last in ("pool", "found", "milled", "chosen") or c.last == "moved" and c.targets and top_exiled(c)) and re.fullmatch(
            r"(?:that|those|the) (?:creature|permanent|land|artifact|enchantment|planeswalker)s?", t):
        # A card in a hand or library is no creature, so it is what was mentioned before that.
        old = [i for i, x in enumerate(c.targets) if "permanent" in str(x["what"])]
        return {"target": old[0]} if len(old) == 1 and c.event != "that" else fail("unclear", t)
    if c.it == "last" and not (c.pool or {}).get("search") and "each_" in str(c.pool and c.pool["who"]) and c.last is c.pool["mark"] and t in ("it", "that card", "the card"):
        fail("unclear", t)
    if t in ("the sacrificed creature", "the sacrificed permanent", "the sacrificed artifact") and c.last == "sacrificed" \
            or c.last == "discarded" and (t == "the discarded card" or t == "that card" and not isinstance(c.it, dict)) or t == "the exiled card" and c.last == "exiled" and c.gone == "paid":
        return c.gone
    if EXILED.fullmatch(t) and not (c.last == "exiled" and c.it is not None):
        import thisway
        if c.linked == "other":
            return {"cards_in": {"zone": "exile", "who": "each_player", "filter": "exiled_with_this"}}
        if thisway.latest(c, thisway.MOVERS) == "exiled" and thisway.still_last(c):
            return "last"
        fail("unclear", t)
    if t in ("that permanent or player", "that player or permanent"):
        # "Choose any target. ... ~ deals damage equal to that card's mana value to that permanent or player."
        i = [i for i, x in enumerate(c.targets) if x["what"] == "any_target"]
        return {"target": i[0]} if len(i) == 1 else fail("object", t)
    if t == "the revealed card":
        import shown
        return shown.revealed(c) or fail("unclear", t)
    if t == "the spell" and c.spell:
        old = [i for i, x in enumerate(c.targets) if "spell" in x["what"]]
        return {"target": old[0]} if len(old) == 1 else fail("unclear", t)
    if t in ("the amassed army", "the army you amassed"):
        return "picked" if c.last == "amassed" else fail("unclear", t)
    if re.fullmatch(r"the chosen \w+", t):
        if c.last == "chosen" and c.it in ("last", "picked"):
            return c.it
        if len(c.targets) == 1 and "player" not in str(c.targets[0]["what"]):
            return {"target": 0}
        fail("unclear", t)
    if c.aims == "only" and c.event == "that" and re.fullmatch(r"that (?:creature|permanent|artifact|land|planeswalker)(?: or \w+)?", t) \
            and not (isinstance(c.it, dict) and "target" in c.it) and c.last is None:
        return {"targets_of": "that"}
    if t in ("the token", "the tokens", "that token", "those tokens") and c.last != "tokens" and c.it == "last":
        fail("unclear", t)
    if t in ("that card", "the card") and c.last == "tokens" and c.it == "last":
        # A token is no card.
        old = [i for i, x in enumerate(c.targets) if "card_in" in x["what"] and x.get("max", 1) == 1]
        return {"target": old[0]} if len(old) == 1 else "that" if not c.targets and c.event == "that" and not c.about_spell else fail("unclear", t)
    if t in ("it", "them", "they", "itself") or MENTIONED.fullmatch(t):
        if c.last == "sacrificed" and c.paid and t in ("that card", "that creature", "that permanent", "it") and not isinstance(c.it, dict):
            # "Sacrifice a Food: Put a +1/+1 counter on ~. It gains indestructible until end of turn."
            return "this" if t == "it" and c.it == "this" and c.named else fail("unclear", t)
        if t.startswith("the exiled") and c.last != "exiled" or t.startswith("the milled") and c.last != "milled":
            fail("unclear", t)
        if c.pair and c.it == "that" and not t.startswith("that"):
            fail("unclear", t)
        if c.it == "this" and t.startswith("that ") and c.event == "that" and not c.targets and not c.pair and not c.about_spell:
            return "that"  # "Whenever another creature dies, put a counter on ~. If that creature was ..."
        if c.it is None or (c.it == "this" and t not in ("it", "they", "itself", "them")):
            fail("unclear", t)
        if c.aims and c.it == "that" and t != "that spell":
            fail("unclear", t)
        w = re.fullmatch(r"(?:that|those) (land|creature|artifact|enchantment|planeswalker)s?", t)
        if w and isinstance(c.it, dict) and "target" in c.it:
            # "Whenever a land enters, tap target creature. If that land is an Island, ..."
            types = re.findall(r'"type": "(\w+)"', json.dumps(c.targets[c.it["target"]]))
            if types and w[1] not in types:
                return "that" if c.event == "that" else fail("unclear", t)
        if w and isinstance(c.it, dict) and "each" in c.it and c.event == "that" and w[0].startswith("that "):
            return "that"
        return mention(c.it, c)
    fail("object", t)


def as_it_was(what, c):
    """The mana value of "that card" after it was put onto the battlefield is
    the one it had in the graveyard: a Clone may have become something else."""
    put = c.acts[-1].get("put_onto_battlefield") if what == "last" and c.acts and isinstance(c.acts[-1], dict) else None
    if put and isinstance(put["what"], dict) and "target" in put["what"] and "card_in" in c.targets[put["what"]["target"]]["what"]:
        return put["what"]
    return what


def gone(t, c):
    """What went into a library: its last power, its controller and so on are still known."""
    if t in ("it", "that card", "that creature", "that permanent") and c.it is None and c.away and c.away[0] == "library":
        return c.away[1]
    return None


# Other ways to say who: (text, c) -> a selector, or None.
PLAYERS = []


def player(t, c):
    t = t.strip().lower()
    for f in PLAYERS:
        s = f(t, c)
        if s is not None:
            return s
    simple = {"you": "you", "each opponent": "each_opponent", "each player": "each_player", "your opponents": "each_opponent",
              "each other player": "each_opponent", "target player": "any", "target opponent": "opponent",
              "players": "each_player"}
    if t == "each other player" and (c.they == "that_player" and c.about_spell or c.they == "enchanted_player"):
        but, c.they, c.group = c.they, None, True
        return {"except": ["each_player", but]}  # "Whenever a player casts a spell, each other player ..."
    if t == "each other opponent" and c.they and not c.group:
        # "Whenever ~ deals combat damage to an opponent, it deals that much damage to each other opponent."
        s, c.they, c.group = {"except": ["each_opponent", c.they]}, None, True
        return s
    if t in simple:
        s = simple[t]
        if t.startswith("target"):
            s = c.target({"player": s})
        if t != "you":
            c.they = s if t.startswith("target") else None
            c.group = not t.startswith("target")
        return s
    if t == "that source's controller" and c.they == {"controller_of": "that"}:
        return c.they
    if t.startswith(("target player ", "target opponent ")):
        c.they, c.group = c.target((kinds(t[7:], c) or fail("player", t))[0]), False
        return c.they
    if t == "enchanted player":
        c.they, c.group = "enchanted_player", False
        return "enchanted_player"
    if t == "that attacking player":
        c.they = {"players_who": ["each_player", {"turn_of": "whom"}]}  # Only the active player attacks.
        return c.they
    if t == "the chosen player":
        words.chosen("player")
        return "chosen_player"
    if t in ("that player", "they", "defending player", "that opponent", "the player") and c.they:
        return c.they
    if t == "defending player" and c.attacks:
        return {"defending": "this"}
    if t in ("that player", "that opponent") and c.they is None and not c.group and len(c.targets) == 1 and c.targets[0].get("max", 1) == 1 \
            and '{"controller": "opponent"}' in json.dumps(c.targets[0]["what"].get("permanent") if isinstance(c.targets[0]["what"], dict) else ""):
        # "Destroy target creature an opponent controls. That player ..."
        c.they = {"controller_of": {"target": 0}}
        return c.they
    if t in ("that player", "that opponent") and c.they is None and not c.group and len(c.targets) == 1 and c.targets[0].get("max", 1) == 1:
        # "Return target permanent to its owner's hand. Then that player ..."
        # "Exile target card from an opponent's graveyard. ... that player ..."
        w = c.targets[0]["what"]
        hand = c.away == ("hand", {"target": 0})
        if hand and t == "that player" or isinstance(w, dict) and "card_in" in w and not re.search(r'"(?:owner|owned_by|who)": "you"', json.dumps(w)):
            c.they = {"owner_of": {"target": 0}}
            return c.they
    m = re.fullmatch(r"(.+?)(?:'s|s'?|s) (controller|owner)", t)
    if m and m[1] in ("it", "that creature", "that permanent", "that spell", "~", "enchanted creature", "that land",
                      "that artifact", "enchanted land", "enchanted permanent", "that card", "that enchantment", "that spell or ability", "that ability") or t == "the exiled card's owner":
        c.they = {m[2] + "_of": gone(m[1], c) or known(m[1], c)}
        return c.they
    m = re.fullmatch(r"the (controller|owner) of (that .+|enchanted .+)", t)
    if m:
        c.they = {m[1] + "_of": known(m[2], c)}
        return c.they
    m = re.fullmatch(r"each (player|opponent) other than (.+)", t)
    if m:
        but = player(m[2], c)
        c.they, c.group = None, True
        return {"except": ["each_" + m[1], but]}
    if t.startswith("each ") or t.startswith("the player "):
        import theirs
        s = theirs.people(t, c)
        if s:
            c.they, c.group = None, True
            return s
    fail("player", t)


KINDS = []


def kinds(what, c):
    """What a target can be: the words after "target" as a list of kinds, or None for a permanent."""
    for f in KINDS:
        ks = f(what, c)
        if ks:
            return ks
    player = {"player": "any", "opponent": "opponent"}
    m = re.fullmatch(r"(player|opponent)s?(?: or |s and/or | and/or )(planeswalker|battle)s?", what)
    if m:
        return [{"player": player[m[1]]}, {"permanent": {"type": m[2]}}]
    m = re.fullmatch(r"(player|opponent), (planeswalker), or ((?!.*\bcards?\b).+)", what) or re.fullmatch(r"()()((?!.*(?:\bcards?\b|\bspells?\b)).+?),? or (player|opponent)", what)
    if m:
        kind = m[1] or m[4]
        f = exact_noun(m[3], c=c)
        return [{"player": player[kind]}, {"permanent": any_of([{"type": "planeswalker"}, f]) if m[2] else f}]
    m = re.fullmatch(r"(spell|(.+?) spell)(, activated ability, or triggered ability| or ability|s and/or abilities)", what)
    if m:
        return [{"spell": exact_noun(m[1], "stack", c=c)}, {"ability": "any"}]
    if what in ("activated or triggered ability", "activated and/or triggered abilities"):
        return [{"ability": "any"}]
    m = re.fullmatch(r"activated or triggered ability from an? (.+?) source", what)
    if m:
        return [{"ability": exact_noun(m[1], c=c)}]
    m = re.fullmatch(r"activated ability, triggered ability, or (.+ spell)", what)
    if m:
        return [{"ability": "any"}, {"spell": exact_noun(m[1], "stack", c=c)}]
    m = re.fullmatch(r"(spell|[a-z ]+ spell) or ((?!.*\bspell).+)", what)
    if m:
        whose = re.search(" " + words.WHOSE + "$", m[2])
        return [{"spell": exact_noun(m[1] + (whose[0] if whose else ""), "stack", c=c)}, {"permanent": exact_noun(m[2], c=c)}]
    return None


AIMED = []  # What is said about who chooses a target, see whochooses.py.


def target_phrase(t, c):
    """Everything with the word "target". Returns a selector or None."""
    for f in AIMED:
        s = f(t, c)
        if s is not None:
            return s
    return targets(t, c)


def targets(t, c):
    from alike import limited
    low = re.sub(r"(cards|creatures|permanents) each (?=with )", r"\1 ", t.lower().strip())
    if "target" not in low:
        return None
    t, limit = limited(low)
    single = None
    if "from a single graveyard" in t and not limit:
        t, limit = t.replace("from a single graveyard", "from a graveyard"), {"same": "owner"}
    elif not limit:
        # "Up to three target cards from an opponent's graveyard" are all from the same one.
        single = re.search(r"\b(?:from|in) (?:a|an opponent's|a player's) graveyard\b", t)
        t = t.replace("from a player's graveyard", "from a graveyard")
    s = aim(t, c)
    if single and isinstance(s, dict) and "target" in s and c.targets[s["target"]].get("max", 1) != 1:
        limit = {"same": "owner"}
    if limit and s is not None:
        if "target" not in s or not isinstance(s, dict) or c.targets[s["target"]].get("max", 1) == 1:
            fail("target", low)
        c.targets[s["target"]]["limit"] = limit
    return s


def aim(low, c):
    if low == "any target":
        return c.target("any_target")
    if low == "any other target":
        if not c.targets and c.spell:
            fail("target", low)
        others = {"all": ["other", any_of([{"type": x} for x in ("creature", "planeswalker", "battle")])]}
        return c.target("any_target", another=True) if c.targets else c.target({"any_of": [{"player": "any"}, {"permanent": others}]})
    # "Each of up to two other targets"
    low = re.sub(r"^((?:each of )?(?:up to )?(?:" + N + r"|x) (?:other )?)targets$", r"\1target targets", low)
    m = re.fullmatch(r"(?:each of )?(?:(up to )?(" + N + r"|x) (other )?|(another |other )?)target (.+)", low)
    m2 = re.fullmatch(r"(?:each of )?(any number of|one or two|one, two, or three) (other )?target (.+)", low)
    if not m and not m2:
        return None
    if m2:
        lo, hi = {"a": (0, 99), "one or two": (1, 2)}.get(m2[1] if m2[1][0] == "o" else "a", (1, 3))
        other, what = bool(m2[2]), m2[3]
    else:
        n = value(m[2], c) if m[2] else 1
        if isinstance(n, dict) and '"last"' in json.dumps(n):
            fail("X targets", low)
        lo, hi, other, what = (0 if m[1] else n), n, bool(m[3] or m[4]), m[5]
    if what in ("creature, player, or planeswalker", "creature, planeswalker, or player", "creatures, players, and/or planeswalkers",
                "creatures, planeswalkers, and/or players", "targets"):
        if other and not c.targets:
            fail("target", low)
        return c.target("any_target", lo, hi, other)
    extra = []
    another = False
    if other:
        if c.targets:
            another = True
        elif c.spell:
            fail("target", low)
        else:
            extra = ["other"]
    ks = kinds(what, c)
    if ks:
        if extra and any(set(k) - {"permanent", "player"} for k in ks):
            fail("target", low)
        if extra:
            ks = [{"permanent": all_of(["other", k["permanent"]])} if "permanent" in k else k for k in ks]
        s = c.target(ks[0] if len(ks) == 1 else {"any_of": ks}, lo, hi, another)
        if "player" in ks[0]:
            c.they = {"controller_of": s} if c.either_player and hi == 1 and "planeswalker" in str(ks) else None
        return s
    what = re.sub(r"^(.+? cards?) (from|in) (your|a|an opponent's) graveyard (with mana value [^.]+)$", r"\1 \4 \2 \3 graveyard", what)
    m = re.fullmatch(r"(.+? cards?) exiled with (?:~|(it))", what)
    if m:
        if m[2] and c.it not in (None, "this"):
            fail("unclear", low)
        return c.target({"card_in": {"zone": "exile", "filter": all_of([exact_noun(m[1], "graveyard", c=c), "exiled_with_this"])}}, lo, hi, another)
    m = re.fullmatch(r"(.+?) (?:from|in|of) (your|their|a|an opponent's|your opponents'|target player's|that player's|defending player's|"
                     r"target opponent's|graveyards?) ?(?:graveyards?)?", what)
    if m and ("card" in m[1]) and "graveyard" in what:
        side = {"your": [{"owner": "you"}], "a": [], "an opponent's": [{"owner": "opponent"}], "graveyards": [],
                "your opponents'": [{"owner": "opponent"}]}.get(m[2])
        if m[2] in ("that player's", "defending player's", "their") and c.they:
            side = [{"owned_by": c.they}]
        elif m[2] == "defending player's":
            side = [{"owned_by": player("defending player", c)}]
        if m[2].startswith("target"):
            side = [{"owned_by": player(m[2][:-2], c)}]
        if side is None or m[1].startswith("card named"):
            fail("target", low)
        if extra and c.event == "that":
            # "Whenever a creature dies, return another target creature card ..."
            extra = [{"not": {"is": "that"}}]
        f = all_of([exact_noun(m[1], "graveyard", c=c)] + side + extra)
        return c.target({"card_in": {"zone": "graveyard", "filter": f}}, lo, hi, another)
    if "graveyard" in what or "exile" in what:
        fail("target", low)
    m = re.fullmatch(r"(.*?)spells?( .+)?", what)
    if m:
        if re.search(r"\babilit", what):
            fail("target", low)
        aims = re.fullmatch(r"(.*?\bspells?) that targets? (?!only )(.+)", what)
        if aims:
            from copying import aim as kind
            what, extra = aims[1], extra + [{"targets": kind(aims[2], c)}]
        return c.target({"spell": all_of([exact_noun(what, "stack", c=c)] + extra)}, lo, hi, another)
    if what in ("player", "players", "opponent", "opponents"):
        s = c.target({"player": "any" if what.startswith("player") else "opponent"}, lo, hi, another)
        c.they = s
        return s
    if re.search(r"\bability|(?<!attacking that )player(?! controls)", what):
        fail("target", low)
    f = exact_noun(what, c=c)
    if "card" in re.findall(r"[a-z]+", what.replace("card type", "")):
        fail("target", low)
    return c.target({"permanent": all_of([f] + extra)}, lo, hi, another)


def each(t, c):
    """ "creatures you control", "other creatures" """
    f = exact_noun(t, c=c)
    if not t.startswith("other "):
        return {"each": f}
    # Other than what was chosen before, not than the source.
    but = None
    if c.last == "chosen" or c.it == "picked":
        but = "picked"
    elif c.it == "last" and (c.last == "tokens" or c.last == "moved" and c.spell):
        but = "last"
    elif c.it == "last" and c.last == "moved" and not c.swept:
        fail("unclear", t)
    elif c.spell and len(c.targets) == 1:
        but = {"target": 0}
    if but is None:
        return {"each": f}
    if isinstance(but, dict) and "permanent" not in str(c.targets[0]["what"]):
        fail("group", t)
    return {"except": [{"each": exact_noun(t[6:], c=c)}, but]}


def objects(t, c):
    """Targets, groups or things mentioned before. Becomes the new "it"."""
    low = t.lower().strip()
    for f in GROUPS:
        s = f(low, c)
        if s is not None:
            return s
    s = target_phrase(low, c)
    if s is None:
        m = re.fullmatch(r"(?:each|all) (.+)", low)
        if m:
            if re.search(r"\b(cards?|spells?|players?(?! (?:controls?|owns)\b)|opponents?(?! (?:controls?|owns)\b)|tokens? created)\b", m[1]):
                fail("group", t)
            s = each(m[1], c)
        else:
            for f in CHOSEN:
                s = f(low, c)
                if s is not None:
                    return s
            s = known(low, c)
            if c.pair and low.startswith("that "):
                c.pair = None  # Now it is clear what "it" means.
            if (s in ("this", "host", "giver") or isinstance(s, dict) and "targets_of" in s) and s != c.it:
                c.it, c.moved = s, None
            return "last" if c.moved is not None and s == c.moved else s
    c.moved = None
    c.it = s
    return s


def all_hit(rs):
    """The damage is dealt to all of them together, and only once to what is
    both a creature and a planeswalker."""
    if len(rs) < 2 or any(isinstance(r, tuple) for r in rs):
        return rs
    return [{"together": rs}]


def recipient(t, c):
    """Who is dealt damage."""
    low = t.lower().strip()
    if low == "them" and c.they:
        return [c.they]
    if low == "that player or planeswalker" and c.either_player and c.they:
        return [c.they["controller_of"]]
    m = re.fullmatch(r"(any (?:other )?target|(?:up to one (?:other )?|another )?target [a-z' -]+?|that player or planeswalker) and (" + N + r"|x) damage to (.+)", low)
    if m:
        first = recipient(m[1], c)
        c.second = value(m[2], c)
        return first + [("second", x) for x in recipient(m[3], c)]
    m = re.fullmatch(r"(target (?:player|opponent) or planeswalker) and (each .+)", low)
    if m:
        return recipient(m[1], c) + recipient(m[2], c)
    if re.search(r"target", low) and low not in ("target player", "target opponent") and not re.match(r"target (player|opponent) and each .+ controls?$", low):
        s = target_phrase(low, c)
        if s is not None:
            c.it = s
            if "player" in low or "opponent" in low:
                c.it = None
            return [s]
    m = re.fullmatch(r"the player or planeswalker (~|it|that creature|equipped creature)(?:'s| is) attacking", low)
    if m:
        it, c.they = known(m[1], c), None
        return [{"attacked_by": it}]
    m = re.fullmatch(r"each of (up to )?(" + N + r"|x) (other )?targets", low)
    if m and (c.targets or not m[3]):
        n, c.it = value(m[2], c), None
        return [c.target("any_target", 0 if m[1] else n, n, bool(m[3]))]
    m = re.fullmatch(r"each creature and each (player|opponent)", low)
    if m:
        return [{"each": {"type": "creature"}}, "each_" + m[1]]
    low = re.sub(r"^each of (?=those creatures$|them$)", "", low)
    m = re.fullmatch(r"(each (?:opponent|player)|target (?:opponent|player)) and each (.+) (?:they|that player) controls?", low)
    if m:
        # What someone else than all of them controls.
        whom = player(m[1], c)
        what = m[2].replace(" and ", " or ")
        if m[1].startswith("target"):
            of = {"controlled_by": whom}
        elif m[1].endswith("opponent"):
            of = {"controller": "opponent"}
        else:
            of = "any"
        return [whom, {"each": all_of([x for x in (exact_noun(what, c=c), of) if x != "any"])}]
    m = re.fullmatch(r"(each .+?) and (each .+|you|~)", low)
    if m and "they protect" not in low:
        a, b = recipient(m[1], c), recipient(m[2], c)
        if len(a) == len(b) == 1 and all(isinstance(x, dict) and list(x) == ["each"] for x in a + b):
            return [{"each": {"any_of": [a[0]["each"], b[0]["each"]]}}]  # a creature that is a planeswalker as well is dealt it once
        return a + b
    try:
        return [player(low, c)]
    except Unsupported:
        if low == "it" and c.it is None:
            raise
        return [objects(low, c)]
