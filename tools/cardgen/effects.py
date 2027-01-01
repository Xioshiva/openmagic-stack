"""Turns the sentences of an effect into the engine's targets and effects."""
import copy
import json
import re

import costs
import settled
from becomes import described, still
from conditions import condition
from phrases import each as group_of
from phrases import (KIND, MANA, N, PT, Ctx, all_hit, begin, check_mana, count, counter_kind, fail, known, objects, player, recipient, signed,
                     target_phrase, times, value)
from losing import CANT_HAVE, LOSES, cant_have, lost
from samegroup import mention, settle
from theirs import half, is_group, own
from tokens import Tokens, granted, keyword, token
from words import COLORS, SUBTYPES, TYPES, Unsupported, all_of, any_of, exact_noun, noun_phrase, number, type_filter, word_filter

# ---- Sentences ----

RULES = []


# Other ways to say that something may be done: functions of the effects and
# the context, or None.
OPTIONAL = []
# What is done with the finished effects.
FINISH = []
# More kinds of whole sentences: functions of the text, the context and the effects so far.
SENTENCES = []


def rule(pattern):
    rx = re.compile(pattern, re.I)

    def deco(f):
        RULES.append((rx, f))
        return f
    return deco


DUR = r"(?: until end of turn| this turn)"
WHAT = r"(.+?)"


@rule(r"(?:(~|it|that creature|that giver|enchanted creature|equipped creature|" + WHAT + r") )?deals? (.+?) damage to (.+)")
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
    if source == "host":
        c.it, c.moved = "host", None  # "enchanted creature deals 1 damage to its owner"
    rs = all_hit(recipient(to, c))
    out = []
    for r in rs:
        e = {"amount": v, "to": r}
        if isinstance(r, tuple):
            e = {"amount": c.second, "to": r[1]}
        if source is not None:
            e["from"] = source
        out.append({"damage": e})
    return out


@rule(r"(?:~|it) deals (?:(" + N + r"|x|x plus \d+) damage|damage equal to its (power)) divided as you choose among "
      r"(one or two|one, two, or three|any number of|up to (?:" + N + r"|x)|x) target(?:s| (.+))")
def r_divided(m, c, p):
    if m[0][0] != "~" and c.it != "this":
        fail("unclear", m[0])
    v = {"power_of": "this"} if m[2] else value(m[1], c)
    many = m[3].lower()
    kind = {"permanent": exact_noun(m[4], c=c)} if m[4] else "any_target"
    if many == "any number of":
        lo, hi = 0, v if isinstance(v, int) else 99
    elif many.startswith("up to "):
        lo, hi = 0, value(many[6:], c)
    elif many == "x":
        lo = hi = value("x", c)
    else:
        lo, hi = 1, {"one or two": 2, "one, two, or three": 3}[many]
    s = c.target(kind, lo, hi, divide=v)
    return [{"damage_divided": s["target"]}]


@rule(r"~ deals x damage divided evenly, rounded down, among (any number of targets|all .+)")
def r_evenly(m, c, p):
    s = c.target("any_target", 0, 99) if m[1].lower().startswith("any") else objects(m[1], c)
    return [{"damage": {"amount": {"share": {"of": "x", "parts": {"count_sel": s}}}, "to": s}}]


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
    rs = all_hit(recipient(m[2], c))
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
    return [{"damage": {"amount": {"power_of": a}, "to": r, "from": a}} for r in all_hit(b)]


DEALERS = r"(?:each (?!other player|player|opponent)|(?:up to |any number of |one or |two |three )[^.]*?\btarget |target [^.]+? and (?:up to )?\w* ?(?:other )?target )[^.]*?|they|each of (?:those|them)[^.]*?"


@rule(r"(?!each of the )(" + DEALERS + r") (?:each )?deals? damage equal to (?:its|their) (power|toughness) to (.+)")
def r_bites(m, c, p):
    """ "Each creature you control deals damage equal to its power to ..." """
    who, it = m[1].lower(), c.it
    shared = [i for i, t in enumerate(c.targets) if "divide" in t]
    if who.startswith("each of") and len(shared) == 1:
        a = {"target": shared[0]}  # What damage was divided among.
    else:
        a = objects(who if who != "they" else "them", c)
    if isinstance(a, dict) and "each" in a:
        c.it = it  # "That creature" is what was mentioned before.
    if a in ("this", "that") or m[3].lower() in ("itself", "themselves"):
        fail("damage", m[0])
    b = all_hit(recipient(m[3], c))
    c.it = None
    return [{"damage": {"amount": {m[2].lower() + "_of": "whom"}, "to": r, "from": a, "each": True}} for r in b]


def mover(effect):
    def f(m, c, p):
        s = objects(m[1], c)
        c.moved, c.last = (s if s != "last" else c.moved), "moved"
        c.swept = isinstance(s, dict) and "each" in s
        if c.swept:
            c.moved = None
            c.it = "last"
        return [{effect: s}]
    return f


rule(r"destroy (.+)")(mover("destroy"))


@rule(r"(?:transform|flip) (~|it|target .+|enchanted \w+)")
def r_transform(m, c, p):
    return [{"transform": objects(m[1], c)}]


@rule(r"exile (~|it|that \w+), then return (?:it|them|that card) to the battlefield( tapped)?(?: and)?( transformed)?(?: under (?:its|their) (owner|owner's|owners'|owners) control| under (your) control)?( transformed)?")
def r_flicker(m, c, p):
    return flicker(objects(m[1], c), m[2], m[3] or m[6], m[5] or not m[4], c)


@rule(r"return (~|it) to the battlefield( tapped)?(?: and)? transformed(?: under (?:its owner's|(your)) control)?")
def r_return_transformed(m, c, p):
    what = objects(m[1], c)
    out = flicker(what, m[2], True, m[3] or "control" not in m[0], c)[1:]
    out[0]["put_onto_battlefield"]["what"] = what
    return out


def flicker(s, tapped, turned, yours, c):
    e = {"what": "last"}
    for name, on in (("tapped", tapped), ("transformed", turned), ("yours", yours)):
        if on:
            e[name] = True
    c.moved, c.it, c.last = None, "last", "moved"
    return [{"exile": s}, {"put_onto_battlefield": e}]


@rule(r"exile (.+)")
def r_exile(m, c, p):
    low = m[1].lower()
    if low.startswith("the top"):
        t = re.fullmatch(r"the top (?:(" + N + r"|x) )?cards? of (your|target player's|that player's|each opponent's|each player's|target opponent's) library", low)
        if not t:
            fail("exile", m[0])
        who = "you" if t[2] == "your" else player(t[2][:-2], c)
        n = value(t[1] or "one", c)
        begin(c, who, "exile", "moved")
        return [{"exile": {"top_cards": {"who": who, "count": n}}}]
    if low == "that card from your graveyard" and c.it == "that" and c.event_word == "discards":
        low = "that card"
        return [{"exile": known(low, c)}]
    if " until " in low or "graveyard" in low and "target" not in low:
        if low in ("all opponents' graveyards", "each opponent's graveyard"):
            return [{"exile": {"cards_in": {"zone": "graveyard", "who": "each_opponent", "filter": "any"}}}]
        g = re.fullmatch(r"all (?:cards from (?:all graveyards|target player's graveyard)|graveyards)", low)
        if g:
            who = player("target player", c) if "target" in low else "each_player"
            return [{"exile": {"cards_in": {"zone": "graveyard", "who": who, "filter": "any"}}}]
        if low in ("target player's graveyard", "target opponent's graveyard"):
            return [{"exile": {"cards_in": {"zone": "graveyard", "who": player(low[:-12], c), "filter": "any"}}}]
        if " until " in low:
            fail("exile", m[0])
    if low in ("target player's graveyard", "target opponent's graveyard"):
        return [{"exile": {"cards_in": {"zone": "graveyard", "who": player(low[:-12], c), "filter": "any"}}}]
    if low == "any number of target players' graveyards":
        who = c.target({"player": "any"}, 0, 99)
        return [{"exile": {"cards_in": {"zone": "graveyard", "who": who, "filter": "any"}}}]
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
            return [{"return_to_hand": {"cards_in": {"zone": "graveyard", "who": "you", "filter": exact_noun(t[1], "graveyard", c=c)}}}]
    out = mover("return_to_hand")(m, c, p)
    if re.search(r"to its owner's hand$", m[0], re.I) and "target" in out[0]["return_to_hand"]:
        c.away = ("hand", out[0]["return_to_hand"])
    return out


@rule(r"return (.+?) (?:from your graveyard |(?<=~ )from its owner's graveyard )?to the battlefield( tapped)?( and attacking)?(?: under (?:its|their) owners?'?s? control| under (your) control)?( tapped)?")
def r_return(m, c, p):
    low = m[1].lower()
    if "from your graveyard" in m[0].lower() and low == "~":
        s = "this"
    else:
        t = m[0].lower()
        obj = low + (" from your graveyard" if "from your graveyard" in t and "from your" not in low else "")
        s = objects(obj, c)
    e = {"what": s}
    if m[2] or m[5]:
        e["tapped"] = True
    if m[3]:
        e["attacking"] = True
    # Whoever puts it there controls it if nothing else is said (rule 110.2a).
    if m[4] or not re.search(r"control|graveyard", m[0], re.I):
        e["yours"] = True
    c.moved, c.it, c.last = None, "last", "moved"
    return [{"put_onto_battlefield": e}]


@rule(r"put (all .+? cards?\b[^,]*? (?:from|in) (?:your opponents'|that player's|target player's|all) graveyards?|.+? cards? (?:from|in) (?:a|your|an opponent's|that player's|target player's|target opponent's|all) graveyards?|(?:up to|one|two|three)\b.*? target .*?cards from graveyards|it|that card|~) onto the battlefield"
      r"( tapped)?( under your control| under its owner's control)?(?: with an? (additional )?(\S+) counter on it)?")
def r_reanimate(m, c, p):
    every = re.fullmatch(r"all (.+? cards) from all graveyards", m[1], re.I)
    if every:
        c.moved = None
        s = {"cards_in": {"zone": "graveyard", "who": "each_player", "filter": exact_noun(every[1].lower(), "graveyard", c=c)}}
    else:
        s = objects(m[1].lower() if m[1].lower().startswith("all ") else m[1], c)
    e = {"what": s}
    if m[2]:
        e["tapped"] = True
    if m[3] and "your" in m[3]:
        e["yours"] = True
    if m[5]:
        e["counters"] = [[counter_kind(m[5], m[0]), 1]]
    c.moved, c.it, c.last = None, "last", "moved"
    return [{"put_onto_battlefield": e}]


HOST_PLAYER = re.compile(r"(?:target|that|enchanted) (?:player|opponent)|you")


def one_host(low, c):
    """What something is attached to: a permanent, or a player for an Aura like a Curse."""
    return player(low, c) if HOST_PLAYER.fullmatch(low) else objects(low, c)


@rule(r"((?:return|put) .+ (?:to|onto) the battlefield(?: tapped)?(?: transformed)?(?: under (?:your|its owner's) control)?) attached to (.+)")
def r_onto_host(m, c, p):
    """ "Return ~ from your graveyard to the battlefield attached to that creature." """
    host, low = None, m[2].lower()
    if "target" not in low:
        was = c.save()
        host = one_host(low, c)
        chose, c.picks = c.picks, []
        c.load(was)
    out = one(m[1], c, p)
    if host is None:
        was = c.save()
        c.it = c.moved = None
        host, chose = one_host(low, c), []
        kept = list(c.targets)
        c.load(was)
        c.targets[:] = kept
    if not aimed_at_object(host, c) and not HOST_PLAYER.fullmatch(low) or "put_onto_battlefield" not in out[-1]:
        fail("attached to", m[0])
    if chose and re.search(r'"(?:last|picked|rest)"|"pick"', json.dumps(out)) or host == "last" and len(out) > 1:
        fail("attached to", m[0])
    out[-1]["put_onto_battlefield"]["attached_to"] = host
    return chose + out


@rule(r"put (.+?) on (?:the )?(top|bottom) of (?:its owner's|their owner's|your|their owners') (?:library|libraries)")
def r_library(m, c, p):
    if "card" in m[1] and "target" not in m[1] and m[1].lower() != "that card":
        fail("library", m[0])
    s = objects(m[1], c)
    c.moved, c.it = None, None
    if c.shuffles is True:
        # The search has shuffled already, but this is shuffled in as well.
        c.shuffles = {"who": "you", "optional": False}
    if isinstance(s, dict) and c.targets[s.get("target", 0):] and "target" in s and c.targets[s["target"]].get("max", 1) == 1:
        c.away = ("library", s)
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


PL = (r"(you|each opponent|each player|each other player|target player|target opponent|that player|that opponent|they|defending player|enchanted player|that attacking player|each opponent attacking that player|"
      r"(?:its|that \w+'s|that \w+s|enchanted \w+'s|that spell or ability's) (?:controller|owner)|the exiled card's owner|the controller of [a-z ]+?|"
      r"each (?:other )?(?:player|opponent) (?:who|with) [^,.]+?|each player whose coin comes up (?:heads|tails)|each (?:player|opponent) other than (?:target player|target opponent|its controller|its owner|that player)|the (?:player|opponent) to (?:your|their) (?:left|right)|the player (?:with|who (?:has|controls)) the most [a-z ]+?|"
      r"target (?:player|opponent) (?:who [a-z0-9'~ ]+? this turn|other than (?:~'s owner|its controller)|whose turn it is))")


@rule(r"(?:" + PL + r" )?(?:draws?) (.+)")
def r_draw(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    t = m[2].lower()
    q = re.fullmatch(r"(" + N + r"|x|that many) (additional )?cards?( for each .+| (?:plus|minus) (?:one|two|three))?", t)
    e = {}
    with own(c, who):
        if q:
            v = value(q[1], c)
            if q[3] and "for each" in q[3]:
                v = times(count(q[3][10:], c), v)
            elif q[3]:
                sign, n = q[3].split()
                v = {"plus": [v, number(n) * (-1 if sign == "minus" else 1)]}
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
    t = re.sub(r"^all (?:of )?the cards in ", "", m[2].lower())
    if t in ("their hand", "your hand", "that player's hand"):
        e["count"] = {"hand_size_of": who}
        if who in ("each_opponent", "each_player"):
            e["count"] = 999
        c.counted = "moved"
    elif t.startswith("half "):
        with own(c, who):
            e["count"] = value(t, c)
    else:
        q = re.fullmatch(r"(?:(" + N + r"|x|that many) cards?|(?:a number of )?cards equal to (.+))", t) or fail("discard", m[0])
        with own(c, who):
            v = value(q[1] or q[2], c)
        if v != 1:
            e["count"] = v
    if m[3]:
        e["random"] = True
    c.last = "discarded"
    return [{"discard": e}]


@rule(r"(?:" + PL + r" )?mills? (?:(" + N + r"|x|that many|twice (?:that many|x)) cards?|cards equal to (.+)|(half (?:their|your|that player's) library(?:, rounded (?:up|down))?))")
def r_mill(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    with own(c, who):
        e = {"count": value(m[2] or m[3] or m[4], c)}
    if who != "you":
        e["who"] = who
    begin(c, who, "graveyard", "milled", it=False)
    return [{"mill": e}]


@rule(r"(?:" + PL + r" )?(gains?|loses?) (.+?) life( for each .+)?")
def r_life(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    with own(c, who):
        v = value(m[3], c)
        if m[4]:
            v = times(count(m[4][10:], c), v)
    e = {"amount": v}
    if who != "you":
        e["who"] = who
    return [{"gain_life" if m[2].lower().startswith("gain") else "lose_life": e}]


@rule(r"(?:" + PL + r" )?loses? (half (?:their|your) life(?: total)?(?:, rounded (?:up|down))?)")
def r_half_life(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    with own(c, who):
        e = {"amount": value(m[2], c)}
    if who != "you":
        e["who"] = who
    return [{"lose_life": e}]


@rule(r"(?:" + PL + r" )?(gains?|loses?) life equal to (.+)")
def r_life_equal(m, c, p):
    who = player(m[1], c) if m[1] else "you"
    with own(c, who):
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


@rule(r"counter (target .+? spells?.*?|target spell.*?|that spell|the spell|it)(?: unless its controller pays (" + MANA + r"))?")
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
    import making
    def one_kind(x):
        return create(x, who, m, c, p)
    return making.several(m[2], c, one_kind) or one_kind(m[2])


def create(t, who, m, c, p):
    """ "three 1/1 white Soldier creature tokens" """
    import making
    attacking = tapped = False
    t = re.sub(r"^(?=[A-Z][^\".]+?, an? legendary )", "a ", t)
    t = re.sub(r"^half (x|that many) (.+), rounded (up|down)$", r"\1/2-\3 \2", t, flags=re.I)
    # "A token that's a copy of it, except it has haste."
    other = re.fullmatch(r"([^\"]+? tokens? (?:that(?:'s a copy| are copies) of|copies of) [^\"]+?), except (.+)", t, re.I)
    if other:
        t = other[1]
    front = re.fullmatch(r"(.+? )tapped and attacking (tokens? that(?:'s a copy| are copies) of .+)", t, re.I)
    if front:
        t = front[1] + front[2] + " that's tapped and attacking"
    t = re.sub(r" and that(?='s tapped and| are tapped and)", " that", t)
    t = re.sub(r"(?<= ~)(?= tapped and attacking that player$)", " that's", t)
    end = re.search(r" that(?:'s| are) tapped and attacking(?: that (?:player|opponent)( or a planeswalker they control)?)?$", t, re.I)
    if end:
        t, attacking, tapped = t[:end.start()], True, True
        if " that " in end[0][6:]:
            attacking = {"near" if end[1] else "player": c.they or fail("player", m[0])}
    of_those = re.fullmatch(r"(" + N + r"|x|that many) of those tokens", t, re.I)
    if of_those and c.made and not attacking:
        name, e = c.made
        e = {**e, "count": value(of_those[1], c)}
        if e["count"] == 1:
            del e["count"]
        c.moved, c.it, c.last = None, "last", "tokens"
        return [{name: e}]
    how = r"(tapped and attacking |tapped |attacking )?"
    q = re.fullmatch(r"(a number of )" + how + r"(.+? tokens?(?: (?:with|named) .+?)?) equal to ([^\"]+)", t, re.I)
    with own(c, who):
        if q:
            v = value(q[4], c)
        else:
            q = re.fullmatch(r"(twice x|x minus one|x plus one|" + N + r" plus x|(?:x|that many)/2-(?:up|down)|" + N + r"|x|that many) "
                             + how + r"(.+?)( for each [^\"]+)?", t, re.I) or fail("token", t)
            half = re.fullmatch(r"(.+)/2-(up|down)", q[1], re.I)
            v = {"half": {"of": value(half[1], c), **({"rounded_up": True} if half[2] == "up" else {})}} if half else value(q[1], c)
            if q[4]:
                v = times(count(q[4][10:], c), v)
    copy = re.fullmatch(r"tokens? that(?:'s a copy| are copies) of (.+)", q[3], re.I)
    if copy:
        from actions import original
        e = {"of": original(copy[1], c)}
        name = "create_copy"
        if other:
            import itself
            from actions import Reader
            it, moved = c.it, c.moved
            e["except"] = itself.except_(other[2], c, Reader(p))
            c.it, c.moved = it, moved
    else:
        e = making.make(q[3], c, p)
        name = "create_token"
    if v != 1:
        e["count"] = v
    if who != "you":
        e["who"] = who
    how = (q[2] or "").lower()
    if how.startswith("tapped") or tapped:
        e["tapped"] = True
    if attacking or how.endswith("attacking "):
        e["attacking"] = attacking or True
    c.made = (name, e)
    c.moved, c.it, c.last = None, "last", "tokens"
    return [{name: e}]


@rule(r"put a number of " + KIND + r" counters (?:on (.+?) equal to (.+)|equal to (.+?) on (.+))")
def r_counters_equal(m, c, p):
    if m[4]:
        v, s = value(m[4], c), objects(m[5], c)
    else:
        s, v = objects(m[2], c), value(m[3], c)
    return [{"put_counters": {"on": s, "kind": counter_kind(m[1], m[0]), "count": v}}]


@rule(r"(target player|target opponent) puts (\S+ \S+ counters?) on (each .+?) they control")
def r_player_puts_counters(m, c, p):
    return one(f"put {m[2]} on {m[3]} {m[1]} controls", c, p)


@rule(r"remove (" + N + r") " + KIND + r" counters? from (~|it|target .+)")
def r_uncounter(m, c, p):
    e = {"from": objects(m[3], c), "kind": counter_kind(m[2], m[0])}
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
    m = re.match(r"(?:has|have) base power and toughness (\d+|x)/(\d+|x)(?: and (?:has|have|gains?) (?=\w))?", t, re.I)
    if m and m[0].endswith(" "):
        out.append({"set_pt": [value(m[1], c), value(m[2], c)]})
        t = "has " + t[m.end():].strip()
    elif m:
        out.append({"set_pt": [value(m[1], c), value(m[2], c)]})
        t = re.sub(r"^,? ?and ", "", t[m.end():].strip())
    t = re.sub(r"^, ", "", t)
    m = LOSES.match(t)
    if m:
        out += lost(m[1])
        t = re.sub(r"^,? ?(?:and )?", "", t[m.end():].strip())
    m = re.match(r"(?:has|have|gains?) (.+)", t, re.I)
    if m:
        body = m[1]
        rest = None
        q = re.search(r"(?:,? and )(can't .+|attacks? .+|gets? .+|doesn't .+|must be blocked .+|blocks? .+|can (?:attack|block|only) .+|(?:is|are) goaded"
                      r"|(?:its|their) activated .+|loses? .+)$|(?:,? and |, )(loses? .+)$", body, re.I)
        if q and '"' not in body[q.start():]:
            rest, body = q[1] or q[2], body[:q.start()]
        import same
        import stickers
        copied = same.abilities_of(body, c) or stickers.abilities_of(body, c)
        kws, abil = granted(body, c, p) if copied is None else ([], [])
        out += [{"add_keyword": k} for k in kws] + [{"add_ability": a} for a in abil] + (copied or [])
        t = rest or ""
        if re.match(r"(?:gets?|loses?) ", t, re.I):
            more = gives(t, c, p)
            # "Has defender and loses all other abilities": first it loses them.
            out = more + out if "lose_all_abilities" in more else out + more
            t = ""
    if t:
        out += restrictions(t, c)
    if not out:
        fail("modification", t)
    return out


def restrictions(t, c):
    import fighting
    t = t.lower().strip()
    out = fighting.limits(t, c)
    if out:
        return out
    m = CANT_HAVE.fullmatch(t)
    if m:
        return cant_have(m[1])
    table = {
        "can't block": ["cant_block"], "can't attack": ["cant_attack"], "can't attack or block": ["cant_attack", "cant_block"], "can't attack, block, or crew vehicles": ["cant_attack", "cant_block", "cant_crew"],
        "can't be blocked": ["cant_be_blocked"], "attacks each combat if able": ["must_attack"],
        "attack each combat if able": ["must_attack"], "attacks each turn if able": ["must_attack"],
        "doesn't untap during its controller's untap step": ["doesnt_untap"],
        "doesn't untap during your untap step": ["doesnt_untap"], "attacks this turn if able": ["must_attack"],
        "attacks this combat if able": ["must_attack"], "attack this turn if able": ["must_attack"],
        "don't untap during their controllers' untap steps": ["doesnt_untap"],
        "don't untap during your untap step": ["doesnt_untap"],
        "can't phase in": ["cant_phase_in"], "can't phase out": ["cant_phase_out"],
        "can't be sacrificed": ["cant_be_sacrificed"], "can't be sacrificed this turn": ["cant_be_sacrificed"],
    }
    if t in table:
        return [{"rule": r} for r in table[t]]
    m = re.fullmatch(r"can't be blocked except by (.+)", t)
    if m and "or more" not in t:
        return [{"blocked_only_by": exact_noun(m[1], c=c)}]
    m = re.fullmatch(r"can't be blocked by (.+)", t)
    if m and not re.match(r"more than|(?:one|two) ", m[1]):
        return [{"blocked_only_by": {"not": exact_noun(m[1], c=c)}}]
    m = re.fullmatch(r"can block an additional (?:(one|two|three|four) )?creatures?(?: each combat)?", t)
    if m:
        return [{"block_more": number(m[1] or "one")}]
    if t == "can't be countered":
        return [{"rule": "cant_be_countered"}]
    m = re.fullmatch(r"(.+?),? and (?:its|their) activated abilities with \{t\} in their costs can't be activated", t)
    if m:
        return restrictions(m[1], c) + [{"rule": "cant_activate_with_tap"}]
    m = re.fullmatch(r"(?:(.+?),? and )?(?:its|their) activated abilities can't be activated( unless they're mana abilities)?", t)
    if m:
        return (restrictions(m[1], c) if m[1] else []) + [{"rule": "cant_activate_but_mana" if m[2] else "cant_activate"}]
    m = re.fullmatch(r"(.+?)(?:, and |,? and |, )(.+)", t)
    if m and re.match(r"(?:can|attacks?|blocks?|must|doesn't|is goaded|are goaded|has|gets?)\b", m[2]) and '"' not in t:
        first = gives(m[1], c, None) if re.match(r"(?:gets?|has|have|gains?) ", m[1]) else restrictions(m[1], c)
        return first + gives(m[2], c, None)
    fail("restriction", t)


@rule(r"(.+?) (gets? .+|gains? .+|can't .+|loses? .+|(?:has|have) .+|attacks? .+)(?: until end of turn| this turn)")
def r_modify(m, c, p):
    subject = re.sub(r"^(.*target .*?) each$", r"\1", m[1])
    if re.match(r"(you|each player|players|your opponents|each opponent|target player|creatures? and)\b", subject, re.I):
        fail("modification", m[0])
    if not re.match(r"(~|it|that|those|they|target|up to|another|each|all|enchanted|equipped|any|one|two|the)\b|~", subject, re.I):
        s = group_of(subject.lower(), c)
        c.it, c.moved = s, None
    else:
        s = on_battlefield(objects(subject, c), c, m[0])
    each = isinstance(s, dict) and bool({"each", "except", "together"} & set(s))
    # "until end of turn" may stand in the middle as well: "gets +1/+0 until end of turn and can't be blocked this turn".
    m = [m[0], m[1], re.sub(r" (?:until end of turn|this turn)(?= and )", "", m[2])]
    if re.search(r" until end of turn| this turn", re.sub(r'"[^"]*"', "", m[2]), re.I):
        fail("modification", m[0])
    keep, c.it = c.it, (None if each else s)
    g = gives(m[2], c, p)
    c.it = keep
    if each and {"rule": "cant_be_countered"} in g:
        fail("modification", m[0])  # Spells that are cast later as well: see players.py.
    return [{"modify": {"what": s, "gives": others(g, s)}}]


def others(gives, s, static=False):
    """In "for each other creature", other means than the one that gets it, not
    than the source. A static ability calls that one "that"."""
    def fix(x):
        if isinstance(x, list):
            return [fix(y) for y in x]
        if not isinstance(x, dict):
            return x
        f = x.get("count")
        parts = f.get("all", []) if isinstance(f, dict) else [f]
        if "other" not in parts:
            return {k: fix(v) for k, v in x.items()}
        rest = all_of([y for y in parts if y != "other"])
        if s == "host" and "creature" not in json.dumps(rest):
            return x  # another Aura, another Equipment
        if s == "host" or isinstance(s, str) and s != "this" or isinstance(s, dict) and "target" in s:
            return {"count_sel": {"except": [{"each": rest}, s]}}
        if static and '"that"' in json.dumps(rest):
            return {"count_sel": {"except": [{"each": rest}, "that"]}}
        group = s["each"] if "each" in s else s
        mine = group.get("all", [group]) if isinstance(group, dict) else [group]
        if "other" in mine:
            return x  # "for each attacking creature other than ~"
        if not all(y in mine for y in all_of([rest]).get("all", [rest]) if isinstance(rest, dict)):
            fail("other", json.dumps(f))
        return {"plus": [{"count": rest}, -1]}
    if static and any('"that"' in json.dumps(g) for g in gives if set(g) - {"add_pt", "set_pt", "add_ability"}):
        fail("each of them", json.dumps(gives))
    return gives if s == "this" else [
        {"add_pt": fix(g["add_pt"])} if isinstance(g, dict) and "add_pt" in g else g for g in gives]


@rule(r"((?:up to one )?(?:(?:an)?other )?target .+?|~|it|that \w+|they|those tokens|the tokens?) "
      r"(gains? (?:[a-z, ]+|(?:[a-z, ]+ and )?\"[^\"]+\")|loses? [a-z, ]+(?: and gains? \"[^\"]+\")?)")
def r_grant_forever(m, c, p):
    """Without a time it lasts as long as the object: "Create a token. It gains haste." """
    if re.search(r"\blife\b|\buntil\b|this turn|for as long as", m[2]):
        fail("modification", m[0])
    s = on_battlefield(objects(m[1], c), c, m[0])
    if s == "this" and m[2].startswith("gain"):
        fail("modification", m[0])
    return [{"modify": {"what": s, "gives": gives(m[2], c, p), "until": "forever"}}]


@rule(r"until end of turn, (.+)")
def r_until_first(m, c, p):
    """The time is for everything in the sentence: "until end of turn, double its
    power and it gains trample"."""
    def fix(x):
        if isinstance(x, list):
            return [fix(y) for y in x]
        if not isinstance(x, dict):
            return x
        if x.get("until") == "forever" and "gives" in x:
            x = {k: v for k, v in x.items() if k != "until"}
        return {k: fix(v) for k, v in x.items()}
    return fix(one(m[1] + " until end of turn", c, p))


@rule(r"until your next (turn|upkeep), (.+)")
def r_next_turn(m, c, p):
    out = one(m[2] + " until end of turn", c, p)
    for e in out:
        if not set(e) <= {"modify", "rules_for", "become_copy"}:
            fail("until your next turn", m[0])
        next(iter(e.values()))["until"] = "your_next_" + m[1].lower()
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
    if who != "you":
        # The filter is read as the player who sacrifices.
        t = re.sub(r"^(an? )(.+?) (?:they|that player) controls? with the (greatest|least) (power|mana value)$", r"\1\2 with the \3 \4 among \2s they control", t)
        t = re.sub(r"(?<=among )(.+?) (?:they|that player) controls?$", r"\1 you control", t)
        t = re.sub(r"^(an? )(.+?) (?:they|that player) controls? (?=with .+ among )", r"\1\2 ", t)
    if t in ("~", "it", "that creature", "them", "that token", "those tokens", "that permanent", "the token", "the tokens", "that giver"):
        s = known(t, c)
        if who == {"controller_of": s}:
            c.last = "sacrificed"
            return [{"controller_sacrifices": s}]
        if who != "you":
            fail("sacrifice", m[0])
        c.last = "sacrificed"
        return [{"sacrifice_objects": s}]
    q = re.fullmatch(r"half the (.+?)(?: (?:they|you) control)?(?:, rounded (up|down))?", t)
    if q:
        f = exact_noun(q[1], c=c)
        n = {"cards_in": {"zone": "battlefield", "who": "whom" if is_group(who) else who, "filter": f}}
        c.it, c.moved, c.last = "last", None, "sacrificed"
        return [{"sacrifice": {"what": f, "count": half({"count_sel": n}, q[2], c), **({"who": who} if who != "you" else {})}}]
    if who == "you" and re.match(r"(?:all|each) .+ you control", t):
        s = objects(t, c)
        c.it, c.moved, c.last = None, None, "sacrificed"
        return [{"sacrifice_objects": s}]
    q = re.fullmatch(r"(" + N + r"|another|x|that many) (.+)", t) or fail("sacrifice", m[0])
    v = 1 if q[1] == "another" else value(q[1], c)
    f = exact_noun(("another " if q[1] == "another" else "") + q[2], c=c)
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
    f = exact_noun(what, "library", c=c)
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
    return [{"search": {"what": exact_noun(m[1].rstrip(","), "library", c=c), "to": "library"}}]


@rule(r"(scry|surveil) (?:(\d+|x)|a number of cards equal to (.+))")
def r_scry(m, c, p):
    return [{m[1].lower(): value(m[2] or m[3], c)}]


@rule(r"(.+?) fights? (.+)")
def r_fight(m, c, p):
    # "That creature" cannot be the one that fights it.
    other = {"target": 0} if m[2].lower() == "that creature" and len(c.targets) == 1 and "target" in m[1].lower() else None
    a = objects(m[1], c)
    b = other or objects(m[2], c)
    if a == b:
        fail("fight", m[0])
    c.it = None
    return [{"fight": [a, b]}]


@rule(r"switch (.+?)(?:'s|s') power and toughness until end of turn")
def r_switch(m, c, p):
    s = on_battlefield(objects(m[1], c), c, m[0])
    return [{"modify": {"what": s, "gives": ["switch_pt"]}}]


@rule(r"adapt (\d+)")
def r_adapt(m, c, p):
    has = {"at_least": [{"counters_on": {"on": "this", "kind": "+1/+1"}}, 1]}
    # "The next time target creature adapts this turn, it adapts as though it had no +1/+1 counters on it."
    free = {"matches": ["this", {"marked": "adapts freely"}]}
    return [{"if": {"is": {"any_of": [{"not": has}, free]}, "then": [
        {"put_counters": {"on": "this", "kind": "+1/+1", "count": int(m[1])}}, {"unmark": {"what": "this", "word": "adapts freely"}}]}}]


@rule(r"reveal the top card of your library, then put it into your hand and (.+)|put the top card of your library into your hand(?: and (.+))?")
def r_top_to_hand(m, c, p):
    fail("effect", m[0])


@rule(r"(target player|each player|you|target opponent)? ?shuffles? (?:their|your) (hand and graveyard|graveyard|hand) into (?:their|your) library(?:, then draws? (" + N + r") cards?)?")
def r_shuffle_all(m, c, p):
    who = player(m[1] or "you", c)
    these = [{"cards_in": {"zone": z, "who": who, "filter": "any"}} for z in m[2].lower().split(" and ")]
    out = [{"shuffle_into_library": these[0] if len(these) == 1 else {"together": these}}]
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


@rule(r"takes? (two|three) extra turns after this one|takes? an extra turn after this one for each (?P<each>.+)")
def r_extra_turns(m, c, p):
    return [{"extra_turn": "you"}] * number(m[1]) if m[1] else [{"repeat": {"times": count(m["each"], c), "do": [{"extra_turn": "you"}]}}]


@rule(r"(?:" + PL + r" )?takes? an extra turn after this one")
def r_turn(m, c, p):
    return [{"extra_turn": player(m[1] or "you", c)}]


@rule(r"you win the game")
def r_win(m, c, p):
    return ["win_game"]


@rule(r"" + PL + r" loses? the game")
def r_lose(m, c, p):
    return [{"lose_game": player(m[1], c)}]


def aimed_at_object(s, c):
    """Whether this can be on the battlefield, and is not a player."""
    if isinstance(s, dict) and "target" in s:
        return "permanent" in str(c.targets[s["target"]]["what"])
    return s in ("this", "that", "it", "last", "host", "picked")


@rule(r"attach ((?:up to (?:one|two|three|x) )?.+?) to (.+)")
def r_attach(m, c, p):
    low = m[1].lower()
    was = c.save()
    if low in ("~", "that giver"):
        what = "giver" if low == "that giver" else "this"
    else:
        what = objects(low, c)
        if re.search(r"creature|planeswalker|permanent|land", low) or what not in ("this", "that", "last", "picked") and "target" not in what:
            fail("attach", m[0])
    to = m[2].lower()
    if "target" not in to and what not in ("this", "giver"):
        # "attach up to one target Equipment you control to it"
        c.it, c.they, c.moved, c.last, c.group, c.pair, c.pool = was[1:8]
    n = len(c.picks)
    host = one_host(to, c)
    if len(c.picks) > n and what in ("last", "picked") or c.picks and host == "last" or host == what or not aimed_at_object(host, c) and not HOST_PLAYER.fullmatch(to):
        fail("attach", m[0])
    return [{"attach": {"what": what, "to": host}}]


@rule(r"investigate")
def r_investigate(m, c, p):
    c.moved = None
    token("Clue token", c, p)
    return [{"action": "investigate"}]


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


def then_(t, c, p):
    """What happens later, also "sacrifice it unless you pay {2}"."""
    e = unless(t, c, p)
    return joined(t, c, p) if e is None else e


@rule(r"at the beginning of the next end step, (.+)")
def r_later2(m, c, p):
    n = len(c.targets)
    e = then_(m[1], c, p)
    if len(c.targets) != n:
        fail("later", m[0])
    return later({"step_begins": {"step": "end", "whose": "any"}}, e)


def one(t, c, p):
    """One instruction, without "you may", "if" and "then"."""
    t = t.strip().rstrip(".")
    why = None
    for rx, f in RULES:
        m = rx.fullmatch(t)
        if not m:
            continue
        saved = c.save()
        picks, c.picks = c.picks, []
        try:
            out = f(m, c, p)
            c.acts += c.picks + out
            return c.picks + out
        except Unsupported as e:
            why = why or e
            c.load(saved)
        finally:
            c.picks = picks
    m = re.fullmatch(r"you ((?:untap|tap|gain control|return|destroy|exile|put|scry|surveil|manifest|distribute|remove|attach|goad|investigate) .+)", t, re.I)
    if m:
        return one(m[1], c, p)
    raise why or Unsupported("effect: " + t)


def shuffling(c):
    """The shuffling that a search leaves to later words, unless it does it by itself."""
    s, c.shuffles = c.shuffles, False
    if isinstance(s, dict) and s["optional"]:
        fail("shuffle", "after an optional search")
    return [{"shuffle": s["who"]}] if isinstance(s, dict) else ["nothing"]


def joined(t, c, p):
    """Instructions joined with "and", "then" or commas."""
    try:
        return one(t, c, p)
    except Unsupported as e:
        first = e
    if re.match("at the beginning of ", t, re.I):
        raise first  # Everything after it happens then.
    # Try to split at each joint; both sides have to be understood.
    saved = c.save()
    timed = re.match(r"until (?:end of turn|your next turn), ", t, re.I)
    q = re.fullmatch(r"(.+?)(?:, then|,? and then|, and| and|,) shuffles?(?: (?:your|their) library)?", t, re.I)
    if q and "search" in q[1].lower():
        try:
            return joined(q[1], c, p) + shuffling(c)
        except Unsupported:
            c.load(saved)
    for m in re.finditer(r", then |,? and then |, and |, | and ", t):
        if t[:m.start()].count('"') % 2:
            continue
        a, b = t[:m.start()], t[m.end():]
        # "X gets +1/+1 and gains flying until end of turn" has one subject for both parts.
        try:
            left = one(a, c, p)
            if not re.match(r"(?:~|it|you|that|they|each|target|its|draw|gain|lose|put|create|destroy|exile|return|tap|untap|scry|"
                            r"surveil|goad|discard|mill|sacrifice|search|shuffle|counter|reveal|look|choose|separate|up to|copy|attach|investigate|regenerate|deal|prevent|those|defending|"
                            r"enchanted|equipped|add|remove|all|creatures|other|gain|get|proliferate|double|move|flip|roll|distribute|after|there|skip|"
                            r"remove (?:it|~|that creature|them) from combat|amass|populate|clash|bolster|discover|earthbend|airbend|blight|learn|recruit|empower|incubate|manifest|repeat|venture|support|turn)", b, re.I):
                raise Unsupported("joint: " + t)
            subject = None
            if re.match(r"(?:draws?|gains?|loses?|discards?|mills?|creates?|sacrifices?|reveals?|exiles?|puts?|shuffles?|returns?|chooses?|searches|"
                        r"gets (?=\{E\}|.+ (?:poison|rad|ticket) counter)) ?", b) and not re.match(
                    r"(?:draw|gain|lose|discard|mill|create|sacrifice|reveal|exile|put|shuffle|return|choose)\b", b):
                # "Target player draws two cards and loses 2 life."
                s = re.match(PL + " ", a, re.I) or re.match(r"(the owner of (?=target ).+?|target .+?'s owner) (?=shuffles )", a, re.I)
                if not s:
                    raise Unsupported("joint: " + t)
                subject = s[1]
                if " who " in subject:
                    raise Unsupported("joint: " + t)
            elif re.match(r"(?:draw|gain|lose|discard|mill|create|sacrifice) ", b) and re.match(PL + " ", a, re.I) \
                    and not re.match(r"you ", a, re.I):
                raise Unsupported("joint: " + t)
            elif re.match(r"(gains?|gets?|deals?) (?!\S+ life|\{E\}|\S+ (?:energy|experience|poison|rad|ticket) counter)", b, re.I):
                raise Unsupported("joint: " + t)
            if subject:
                low = subject.lower()
                if low.startswith(("target", "its", "the owner")) or "'s" in low:
                    low = "that player"
                b = low + " " + b
            # What the second part calls "this way" can be the first part.
            n = len(c.acts)
            c.acts += left
            mid, done = c.save(), len(c.acts)
            right = joined(b, c, p)
            if timed and '"forever"' in json.dumps(right):
                # "Until end of turn, all creatures become black and all lands become Swamps."
                c.load(mid)
                del c.acts[done:]
                right = joined(timed[0] + b, c, p)
            del c.acts[n:]
            return left + right
        except Unsupported:
            c.load(saved)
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


def filled(x, v, old="@x"):
    """Puts the value of X in, once the words after "where X is" are clear."""
    if isinstance(x, dict):
        return {k: filled(y, v, old) for k, y in x.items()}
    if isinstance(x, list):
        return [filled(y, v, old) for y in x]
    return v if x == old else x


def still_there(x, v, meaning):
    """Fails if X is about "last" and is used after an effect that gives "last"
    another meaning: "Draw X cards. You may put a card with mana value X ..." """
    v = json.dumps(v)
    if '"last"' not in v:
        return
    for effects in [x, *(y for e in walk(x) for k, y in e.items() if k in ("do", "effects", "then", "else", "otherwise") and isinstance(y, list))]:
        used = [i for i, e in enumerate(effects) if v in json.dumps(e)]
        first = next((i for i in used if isinstance(effects[i], dict)), 0)
        if any(isinstance(e, dict) and not set(e) <= {"gain_life", "lose_life", "damage", "modify", "put_counters"}
               for e in effects[first:max(used, default=0)]):
            fail("changes", meaning)


def theirs_is(text, meaning, c, p):
    """X is a different number for each of these players."""
    saved = c.save()
    c.x = "@x"
    try:
        out = sentence(text, c, p, [])
        used = [e for e in out if '"@x"' in json.dumps(e)]
        whose = [isinstance(v, dict) and v.get("who", v.get("to", "you")) for e in used for v in e.values()]
        if used and all(is_group(w) for w in whose):
            with own(c, "each_player"):
                return filled(out, value(meaning, c))
    except Unsupported:
        pass
    c.load(saved)
    return None


def where(text, meaning, c, p, before):
    """ "..., where X is ..." """
    old = c.x
    saved = c.save()
    try:
        try:
            c.x = value(meaning, c)
            n, first, long = len(c.targets), json.dumps(before), len(before)
            out = sentence(text, c, p, before)
            if json.dumps(before) != first and len(before) >= long:
                # "When you do, destroy target creature with toughness X or less, where X is ..."
                before[-1] = filled(before[-1], c.x, "x")
                still_there(before[-1:], c.x, meaning)
            # "With mana value X or less" means the same X.
            c.targets[n:] = filled(c.targets[n:], c.x, "x")
            c.meant = c.x
            out = filled(out, c.x, "x")
            still_there(out, c.x, meaning)
            return out
        except Unsupported:
            if re.search(r"\b(?:they|their|that player|that opponent)\b", meaning) and not before:
                # "Each player creates X tokens, where X is the number of lands they control."
                c.load(saved)
                out = theirs_is(text, meaning, c, p)
                if out:
                    return out
            # It may be about a target of this very sentence.
            if not re.search(r"\b(its|that (?:creature|permanent|spell|card|player|artifact|land)'?s?|the damaged)\b", meaning) or before:
                raise
            c.load(saved)
            c.x = "@x"
            out = sentence(text, c, p, before)
            v = value(meaning, c)
            if '"last"' in json.dumps(v):
                raise
            c.targets[:] = filled(c.targets, v)
            return filled(out, v)
    finally:
        c.x = old


# ---- Choices and payments ----

ASKED = (r"(you|that player|defending player|that attacking player|enchanted player|they|he or she|each opponent|each player|each other player|target player|target opponent|an opponent|(?:its|that \w+'s|enchanted \w+'s) (?:controller|owner)|"
         r"the controller of (?:that|enchanted) \w+|each (?:other )?(?:player|opponent) who (?:(?!may\b)[a-z']+ )+?(?=may ))")


def base_form(t):
    """ "pays {2}" -> "pay {2}" """
    def plain(m):
        w = m[1]
        return {"has": "have", "discards": "discard", "searches": "search"}.get(w, w[:-1])
    t = re.sub(r"^(pays|sacrifices|discards|exiles|returns|taps|removes|puts|mills|reveals|has)\b", plain, t)
    t = re.sub(r" or (sacrifice|discard)s (?=an? |(?:two|three) )", r" or \1 ", t)
    t = re.sub(r"\btheir (hand|graveyard|library)\b", r"your \1", re.sub(r"^(sacrifice .+?) of their choice\b", r"\1", t))
    return re.sub(r"\bthey control\b", "you control", t)


def payment(t, c):
    """The cost in "pay {2}" or "sacrifice a land", and how often it is paid."""
    t, n = t.strip(), 1
    m = re.fullmatch(r"pays? (" + MANA + r") for each (.+)", t, re.I)
    if m:
        t, n = "pay " + m[1], count(m[2], c)
    t = base_form(t)
    if c.it == "this":
        t = re.sub(r"\bit\b", "~", t)
    knows_x = c.has_x
    parts = costs.parse(t, c)
    c.has_x = knows_x  # This is where X is chosen.
    if c.x is not None and costs.has_x(parts):
        # {X} with a known X is {1}, X times.
        if parts != [{"mana": "{X}"}] or n != 1:
            fail("payment", t)
        parts, n = [{"mana": "{1}"}], c.x
    return parts, n


def pay(who, parts, n, c):
    e = {"cost": costs.short(parts)}
    if who != "you":
        e["who"] = who
    if n != 1:
        e["times"] = n
    return {"pay": e}


def paid(parts, c):
    """What the words after the payment can mean."""
    costs.given(parts, c)
    if c.gone == "paid" and c.paid:
        c.it, c.moved = "paid", None
    if costs.has_x(parts):
        c.x = c.x or "x"


def asked(t, c):
    if t.lower() == "an opponent":
        fail("choice", t)
    if " who " in t.lower():
        from theirs import people
        return people(t.strip(), c) or fail("player", t)
    return player(t, c) if t.lower() != "you" else "you"


def unless(t, c, p):
    """ "Sacrifice this unless you pay {2}." """
    t = re.sub(r"^then,? ", "", t, flags=re.I)
    m = re.fullmatch(r"(.+) unless " + ASKED + r" (pays?|sacrifices?|discards?|exiles?|returns?|taps?|removes?|puts?|mills?|reveals?|waterbends?) (.+)", t, re.I)
    if not m or '"' in m[0] or m[2].lower() == "that ability's controller" or re.match(r"for each |at the beginning of ", t, re.I):
        return None  # What is paid later is asked later.
    group = re.fullmatch(r"(each opponent|each player|each other player) (.+)", m[1], re.I)
    if group and re.fullmatch(r"they|that player", m[2], re.I):
        # Each of them pays or not, and it happens only to those who don't.
        saved, c.they = c.save(), "that_player"
        e = unless(f"that player {group[2]} unless that player {m[3]} {m[4]}", c, p)
        if c.targets != saved[0]:
            fail("payment", t)
        e[0]["pay"]["who"] = player(group[1], c)
        c.it = c.moved = c.last = c.pool = None
        return e
    spell = re.fullmatch(r"counter (.+)", m[1], re.I)
    before, saved = len(c.acts), c.save()
    try:
        known = asked(m[2], c)
    except Unsupported:
        known = None
    c.load(saved)
    main = joined(m[1], c, p)
    low = m[2].lower()
    keep = c.it
    if low in ("its controller", "its owner") and c.it is None:
        fail("unclear", t)
    who = asked(m[2], c)
    if known and m[2].lower().startswith("that ") and '"last"' in json.dumps(who):
        who = known  # "Create a token unless that creature's controller pays {3}": not the token.
    if '"that_player"' in json.dumps(main) and who != "that_player":
        if who != "you":
            fail("payment", t)
    # What is paid comes first: "for each card discarded this way" is not about `main`.
    later, c.acts[before:] = c.acts[before:], []
    if who != "you" and re.search(r"\b(?:another|other)\b", m[4]):
        fail("payment", t)  # Other than what was said before, not than this.
    parts, n = payment(m[3] + " " + m[4], c)
    c.acts += later
    c.it = keep
    if spell and len(main) == 1 and n == 1:
        return [{"counter_unless_pays": {"what": main[0]["counter"], "cost": costs.short(parts)}}]
    e = pay(who, parts, n, c)
    e["pay"]["else"] = main
    c.moved = None
    return [e]


def unsure(c):
    """What was just read may not happen."""
    if c.pool:
        c.pool = {**c.pool, "sure": False}


def third_person(t):
    """ "search ..., put it into your hand, then shuffle" -> "searches ..., puts it ..., then shuffles" """
    t = re.sub(r"^(\w+)", lambda x: {"have": "has", "search": "searches", "scry": "scries", "copy": "copies"}.get(x[1], x[1] + "s"), t)
    verbs = "put|reveal|exile|shuffle" if t.startswith("searches") else "create|draw|gain|lose|discard|sacrifice"
    return re.sub(r"(,|\band|\bthen) (" + verbs + r")\b", r"\1 \2s", t)


def may(t, c, p):
    """ "You may ...", "that player may ..." """
    m = re.fullmatch(r"((?:each player|each other player|each opponent) may .+?), then (each (?:other )?(?:player|opponent) who .+)", t, re.I)
    if m:
        out = sentence(m[1], c, p, [])
        return out + sentence(m[2], c, p, [])
    m = re.fullmatch(r"(each player|each other player|each opponent) may (search .+)", t, re.I)
    if m:
        # One after the other; everyone shuffles their own library at the end.
        was, c.they = c.they, "that_player"
        do = joined("that player " + third_person(m[2]), c, p)
        c.they, c.it, c.moved, c.pool = was, None, None, None
        if c.shuffles:
            c.shuffles = "each"
        return [{"may": {"who": player(m[1], c), "do": do}}]
    m = re.fullmatch(ASKED + r" ?\bmay (.+)", t, re.I)
    if not m or re.match(r"(?:play|cast|choose|look|activate|spend|reveal any)\b", m[2], re.I):
        return None
    who, what = m[1].lower(), m[2]
    if who == "you":
        q = re.fullmatch(r"have (~|it|target .+?|that player|target player|target opponent|each opponent|an opponent) (.+)", what, re.I)
        if q:
            verb = re.sub(r"^(\w+)", lambda x: {"have": "has"}.get(x[1], x[1] if x[1].endswith("s") else x[1] + "s"), q[2])
            return [{"may": {"do": joined(q[1] + " " + verb, c, p)}}]
        if not re.match(r"pay\b|reveal\b(?! (?:it|that card) and put it into your hand$)|forage\b|collect evidence\b|blight\b", what, re.I):
            c.offer, c.offered = what, c.save()
            try:
                do = joined(what, c, p)
            except Unsupported:
                if not re.search(r" or " + costs.VERB, what, re.I):
                    raise
                # "You may discard a card or sacrifice a land": paid like a cost.
                parts, n = offered(c)
                e = pay("you", parts, n, c)
                paid(parts, c)
                return [e]
            for f in OPTIONAL:
                out = f(do, c)
                if out:
                    return out
            unsure(c)
            return [{"may": {"do": do}}] if do else []
    whom = asked(m[1], c)
    q = re.fullmatch(r"have (~|it|you|target .+? of (?:their|his or her) choice) (.+)", what, re.I)
    if q and not is_group(whom):
        verb = re.sub(r"^(\w+)", lambda x: x[1] if q[1].lower() == "you" else {"have": "has"}.get(x[1], x[1] if x[1].endswith("s") else x[1] + "s"), q[2])
        c.they, c.asker = "that_player", whom
        return [{"may": {"who": whom, "do": joined(q[1] + " " + verb, c, p)}}]

    def choice():
        """They choose a card, or none."""
        do = joined(m[1] + " " + third_person(what), c, p)
        if ["pick" in e for e in do] != [True, False] or "count" in do[0]["pick"]:
            fail("choice", t)
        do[0]["pick"]["up_to"] = True
        return do
    own_card = re.match(r"(?:put|return|exile) an? (?:[^,]+|(?:\w+, )+or \w+ card) (?:from (?:their|your) (?:hand|graveyard)|they own)\b", what, re.I)
    if is_group(whom) and own_card:
        # Everybody chooses at the same time, or nothing.
        saved = c.save()
        try:
            return choice()
        except Unsupported:
            pass
        c.load(saved)
    q = whom != "you" and re.fullmatch(r"have (you .+)", what, re.I)
    if q:
        do = joined(q[1], c, p)
        unsure(c)
        return [{"may": {"who": whom, "do": do}}]
    if whom != "you" and not re.match(r"pay\b", what, re.I):
        c.they, c.asker = "that_player", whom
        verb = third_person(what)
        saved = c.save()
        try:
            do = joined("that player " + verb, c, p)
            if not any(isinstance(e, dict) and "pick" in e and not e["pick"].get("search") for e in do):
                return [{"may": {"who": whom, "do": do}}]
        except Unsupported:
            pass
        c.load(saved)
    try:
        parts, n = payment(what, c)
    except Unsupported:
        if whom != "you" and own_card:
            return choice()
        raise
    e = pay(whom, parts, n, c)
    if whom != "you":
        c.they = "that_player"
    paid(parts, c)
    return [e]


DID = re.compile(r"(?:then )?(if|when) (you|they|that player|he or she|a player|the player|that opponent)( do| does| did| don't| doesn't| can't| cannot), (.+)", re.I)


def aimed_at_one(who, c):
    """Whether this is a single target player."""
    return isinstance(who, dict) and "target" in who and "player" in c.targets[who["target"]]["what"] and c.targets[who["target"]].get("max", 1) == 1


def picked_before(before):
    """How many things the instruction before needs, if they were chosen."""
    e = before[-2].get("pick") if len(before) > 1 and isinstance(before[-2], dict) else None
    n = e.get("count", 1) if e and not e.get("up_to") and not e.get("any_number") else 1
    return n if isinstance(n, int) else fail("if you do", str(e))


def offered(c):
    """What "you may ..." offered, as a cost."""
    c.load(c.offered)
    return payment(c.offer, c)


def after_choice(t, c, p, before):
    """ "If you do, ...", "When you do, ...", "If you don't, ..." """
    m = DID.fullmatch(t)
    if not m:
        return None
    if not before or not isinstance(before[-1], dict):
        fail("if you do", t)
    if "look_at" in before[-1] and c.glance == len(before) - 1:
        before[-1] = {"may": {"do": [before[-1]]}}
    name, e = next(iter(before[-1].items()))
    no = "n't" in m[3] or "not" in m[3]
    if name == "if" and not e.get("else") and e.get("then") and isinstance(e["then"][-1], dict):
        # "If it's a land card, you may put it onto the battlefield. If you do, ..."
        inner = next(iter(e["then"][-1].values()))
        out = after_choice(t, c, p, e["then"])
        if no:
            other = inner.get("otherwise") or inner.get("else") if isinstance(inner, dict) else None
            if out or len(e["then"]) != 1 or not other:
                fail("if you do", t)
            e["else"] = json.loads(json.dumps(other))
        e["then"] += out
        return []
    if name == "remove_counters" and e["from"] == "this" and isinstance(e.get("kind"), str) and isinstance(e.get("count", 1), int) and not no \
            and set(e) <= {"from", "kind", "count"}:
        # "Remove a hope counter from ~. If you do, ..."
        there = {"at_least": [{"counters_on": {"on": "this", "kind": e["kind"]}}, e.get("count", 1)]}
        out = [reflexive(m[4], c, p)] if m[1].lower() == "when" else sentence(m[4], c, p, [])
        before[-1] = {"if": {"is": there, "then": [before[-1], *out]}}
        return []
    if name == "flip_coins" and ("win" in e or "lose" in e) and not no:
        # "If you win the flip, you may exile ~. If you do, ..."
        latest = e[[k for k in e if k in ("win", "lose")][-1]]
        latest += after_choice(t, c, p, latest)
        return []
    if name == "roll_dice" and m[1].lower() == "when" and m[2].lower() == "you" and not no:
        return [reflexive(m[4], c, p)]
    yours = "who" not in e if name in ("pay", "may") else True
    if name == "counter_unless_pays" and m[2].lower() != "you" and m[1].lower() == "if" and not no:
        # "Counter target spell unless its controller pays {2}. If they do, ..."
        who, do = {"controller_of": e["what"]}, {"counter": e["what"]}
        before[-1] = {"pay": {**pay(who, [{"mana": e["cost"]}], 1, c)["pay"], "then": sentence(m[4], c, p, []), "else": [do]}}
        return []
    if name == "give_control" and m[2].lower() != "you" and not no:
        # Somebody else controls it now.
        out = [reflexive(m[4], c, p)] if m[1].lower() == "when" else sentence(m[4], c, p, [])
        return [{"if": {"is": {"at_least": [{"count_sel": "last"}, 1]}, "then": out}}]
    if name in ("sacrifice", "discard") and m[2].lower() != "you" and m[1].lower() == "if" and e.get("count", 1) == 1 and (name == "sacrifice" or no) \
            and (e.get("who") in ("that_player", "each_opponent", "enchanted_player", {"defending": "this"}, {"defending": "host"}) or aimed_at_one(e.get("who"), c)) \
            and (e["who"] != "each_opponent" or " opponent" not in m[2]):
        if e["who"] == "each_opponent":
            fail("if you do", t)
        cond = {"at_least": [{"count_sel": "last"}, 1]}
        return [{"if": {"is": {"not": cond} if no else cond, "then": sentence(m[4], c, p, [])}}]
    if name == "discard_cards" and e == "last" and no and m[1].lower() == "if" and m[2].lower() != "you":
        # "That player discards a card with that name. If they can't, you draw a card."
        return [{"if": {"is": {"not": {"at_least": [{"count_sel": "last"}, 1]}}, "then": sentence(m[4], c, p, [])}}]
    if (m[2].lower() == "you") != yours:
        fail("if you do", t)
    if name == "modify" and "as_resolves" in str(e["gives"][0].get("add_ability")) and m[1].lower() == "if" and not no:
        # What the spell does as it resolves goes on.
        c.it, c.moved, c.last = "last", None, "moved"
        do = e["gives"][0]["add_ability"]["as_resolves"]
        do += sentence(m[4], c, p, do)
        return []
    if name == "may" and c.offer and "who" not in e and not e.get("otherwise") and len(e["do"]) == 1 and "remove_counters" in e["do"][0]:
        # All of them have to be there.
        if e["do"][0]["remove_counters"]["from"] != "this":
            fail("if you do", t)
        parts, n = offered(c)
        paid(parts, c)
        before[-1] = pay("you", parts, n, c)
        name, e = "pay", before[-1]["pay"]
    if name == "may" and "who" not in e and any(isinstance(x, dict) and "pick" in x for x in e["do"]):
        # The same here: there may be nothing to choose.
        if not c.offer or e.get("otherwise"):
            fail("if you do", t)
        parts, n = offered(c)
        paid(parts, c)
        before[-1] = pay("you", parts, n, c)
        name, e = "pay", before[-1]["pay"]
    if no and name != "cast":
        if m[1].lower() == "when":
            fail("if you do", t)
        keep, c.x = c.x, None
        out = sentence(m[4], c, p, [])
        c.x = keep
        if name == "pay" and not e.get("else"):
            e["else"] = out
        elif name == "may" and not e.get("otherwise"):
            e["otherwise"] = out
            do = e["do"][0].get("if") if len(e["do"]) == 1 and isinstance(e["do"][0], dict) else None
            if do and not do.get("else"):
                # "You may put it onto the battlefield if it's a creature card."
                if before[-1].get("may") is not e:
                    fail("if you do", t)
                before[-1] = {"if": {"is": do["is"], "then": [{"may": {**e, "do": do["then"]}}], "else": json.loads(json.dumps(out))}}
        elif name in ("sacrifice", "discard", "exile", "return_to_hand", "put_onto_battlefield", "pick", "discard_cards") and "who" not in (e if isinstance(e, dict) else {}):
            n = e.get("count", 1) if isinstance(e, dict) else 1
            gone = "moved" if name in ("exile", "return_to_hand") else "last"
            return [{"if": {"is": {"not": {"at_least": [{"count_sel": gone}, max(n, picked_before(before)) if isinstance(n, int) else n]}}, "then": out}}]
        else:
            fail("if you do", t)
        return []
    if name == "may" and not e.get("otherwise"):
        did = e["do"]
        if m[1].lower() == "when":
            did.append(reflexive(m[4], c, p))
            return []
        try:
            if did in ([{"sacrifice_objects": "this"}], [{"sacrifice_objects": "giver"}]) and c.offer and not c.targets and "who" not in e:
                fail("if you do", t)  # As a cost, it is not even asked when it is gone.
            did.extend(checked(did, sentence(m[4], c, p, [])))
        except Unsupported:
            # What you may do is a cost here: it has to be done completely.
            if not c.offer or "who" in e:
                raise
            if c.targets:
                raise
            parts, n = offered(c)
            paid(parts, c)
            before[-1] = pay("you", parts, n, c)
            before[-1]["pay"]["then"] = sentence(m[4], c, p, [])
        return []
    if name == "pay" and not e.get("else"):
        out = [reflexive(m[4], c, p)] if m[1].lower() == "when" else sentence(m[4], c, p, [])
        e["then"] = e.get("then", []) + out
        return []
    if name == "cast":
        return cast_or_not(e, no, m[1].lower() == "when", m[4], c, p)
    if picked_before(before) != 1:
        fail("if you do", t)
    if name == "sacrifice_objects" and e == "this":
        out = sentence(m[4], c, p, []) if m[1].lower() == "if" else [reflexive(m[4], c, p)]
        return [{"if": {"is": {"at_least": [{"count_sel": "last"}, 1]}, "then": out}}]
    if m[1].lower() == "when":
        shown = before[-1].get("pick", {}) if isinstance(before[-1], dict) else {}
        if shown.get("any_number") and shown.get("reveal"):
            return [reflexive(m[4], c, p)]  # Nothing can be revealed, too.
        return checked([before[-1]], [reflexive(m[4], c, p)], when=True)
    return checked([before[-1]], sentence(m[4], c, p, []))


def cast_or_not(e, no, reflex, t, c, p):
    """ "You may cast it. If you do, ..." """
    was = {"at_least": [{"count_sel": "last"}, 1]}
    if no:
        if e["what"] in ("last", "picked"):
            c.moved, c.it, c.last = None, "picked", "moved"
        return [{"if": {"is": {"not": was}, "then": sentence(t, c, p, [])}}]
    return [{"if": {"is": was, "then": [reflexive(t, c, p)] if reflex else sentence(t, c, p, [])}}]


def reflexive(t, c, p):
    """ "When you do, ...": an ability with its own targets."""
    n = c.fresh()
    n.acts = list(c.acts)
    if c.times:
        t, n.x = re.sub(r"\bthat many\b", "X", t), "x"
    b = {"effects": sentence(t, n, p, [])}
    if n.targets:
        b["targets"] = n.targets
    if re.match(r"if .+?, ", t, re.I) and isinstance(b["effects"][0], dict) and "if" in b["effects"][0]:
        b["checked"] = True
    c.has_x |= n.has_x
    c.reflex, n.reflex = (n, b), None
    return {"when_you_do": b}


def checked_first(x):
    """ "When you do, if ..., ...": the condition has to be true as it triggers
    and as it resolves (rule 603.4)."""
    if isinstance(x, list):
        return [checked_first(y) for y in x]
    if not isinstance(x, dict):
        return x
    x = {k: checked_first(v) for k, v in x.items()}
    b = x.get("when_you_do")
    if isinstance(b, dict) and b.pop("checked", False):
        first = b["effects"][0]["if"]
        first["then"] += b["effects"][1:]
        del b["effects"][1:]
        return {"if": {"is": json.loads(json.dumps(first["is"])), "then": [x]}}
    return x


def sentence(t, c, p, before):
    """One sentence. May change `before`, the effects so far."""
    picks, c.picks = c.picks, []
    earlier = c.save()
    try:
        out = one_sentence(t, c, p, before)
        c.earlier = earlier
        c.named = bool(re.match(r"~ |put [^,]+ on ~$", t.strip().rstrip("."), re.I)) or c.named and bool(re.match(r"it |tap it$", t.strip().rstrip("."), re.I))
        if c.picks and not out:
            fail("choice", t)
        c.acts += c.picks + out
        return c.picks + out
    finally:
        c.picks = picks


def one_sentence(t, c, p, before):
    t = re.sub(r"\balso (?=(?:gains?|gets?|deals?|has|have|loses?)\b)", "", t.strip())
    if c.spell:
        # "Destroy target artifact. If this spell was kicked, it deals 3 damage ...": the spell does.
        t = re.sub(r"^((?:then )?if (?:~|this spell) was [a-z ]+?, )it deals ", r"\1~ deals ", t, flags=re.I)
    t = re.sub(r"( until end of turn)( for each [^\"]+)$", r"\2\1", t)
    w = re.fullmatch(r"(.+), where X is (.+)", t, re.I)
    q = w and re.fullmatch(r"(.+?)(, (?:put|reveal)s? (?:them|those cards|it|that card)\b.+)", w[2])
    if q and "search" in w[1].lower():
        return where(w[1] + q[2], q[1], c, p, before)
    if w and not re.match(r"when (?:.+? this way|that mana is spent .+?|you spend this mana .+?), ", w[1], re.I):
        return where(w[1], w[2], c, p, before)
    said, c.said = c.said, None
    # "If the player discards a card this way, ... If the player doesn't discard a card this way, ..."
    q = said and re.fullmatch(r"if (.+?) (?:doesn't|don't) (.+? this way), (.+)", t, re.I)
    if q and re.fullmatch(re.escape(q[1]) + " " + re.sub(r"^(\w+)", r"\1s?", q[2]), said, re.I):
        t = "Otherwise, " + q[3]
    # "The next time they would draw a card this turn, instead they exile the top card of their library. They may play it this turn."
    if before and isinstance(before[-1], dict) and re.match(r"(?:you|they|that player) may play (?:it|that card|those cards)\b", t, re.I) and "instead_of_draw" in str(before[-1].get("rules_for")):
        before[-1]["rules_for"]["rules"][0]["instead_of_draw"]["do"] += sentence(t, c, p, [])
        return []
    out = after_choice(t, c, p, before)
    if out is not None:
        return out
    inside, c.inside = c.inside, None
    if inside is not None and re.match(r"(?:those|they|each of those)\b", t, re.I):
        # "If ..., tap all attacking creatures. Those creatures don't untap ..."
        inside += sentence(t, c, p, [])
        c.inside = inside
        return []
    for f in SENTENCES:
        out = f(t, c, p, before)
        if out is not None:
            return out
    m = re.fullmatch(r"if (.+?), instead (.+)", t, re.I)
    if m and before:
        return in_place(m[1], m[2], c, p, before, True)
    m = re.fullmatch(r"if (.+?), (.+?) instead", t, re.I) or None
    if m and before:
        return in_place(m[1], m[2], c, p, before)
    m = re.fullmatch(r"(.+?) instead if (.+)", t, re.I)
    if m and before:
        return in_place(m[2], m[1], c, p, before)
    m = re.fullmatch(r"(?:then )?if (.+?), (.+)", t, re.I)
    if m and m[1].lower() != "able":
        # The condition may hold a comma, so try longer ones too.
        parts = t[re.match(r"(?:then )?if ", t, re.I).end():].split(", ")
        err = None
        for i in range(1, len(parts)):
            try:
                cond = condition(", ".join(parts[:i]), c)
            except Unsupported as e:
                err = err or e
                continue
            c.branch = settled.of_cost(cond)
            c.compared, c.words = cond, ", ".join(parts[:i])
            c.either = c.it, c.moved, c.last, c.pool
            either = c.either
            then = sentence(", ".join(parts[i:]), c, p, [])
            c.branch = False
            c.either = either
            c.said = ", ".join(parts[:i])
            if isinstance(c.it, dict) and c.it != either[0] and ("each" in c.it or "except" in c.it):
                c.inside = then
            unsure(c)
            return [{"if": {"is": cond, "then": then}}]
        raise err
    m = re.fullmatch(r"otherwise, (.+)", t, re.I)
    if m and before and isinstance(before[-1], dict) and "if" in before[-1] and not before[-1]["if"].get("else"):
        # Everything is still as it was before the other half.
        if c.either:
            c.it, c.moved, c.last, c.pool = c.either
        elif '"last"' in json.dumps(before[-1]):
            c.it = None
        other = before[-1]["if"]["else"] = sentence(m[1], c, p, [])
        then = before[-1]["if"]["then"]
        if len(then) == 1 and isinstance(then[0], dict) and "may" in then[0] and set(then[0]["may"]) == {"do"} and "put_onto_battlefield" in str(then[0]):
            # "If it's a land card, you may put it onto the battlefield.
            # Otherwise, ..." is also for one that stays off the battlefield.
            then[0]["may"]["otherwise"] = copy.deepcopy(other)
        return []
    if NO_REGENERATION.fullmatch(t):
        for home, i in places(before):
            if "destroy" in home[i]:
                home.insert(i, {"modify": {"what": mention(home[i]["destroy"], c), "gives": [{"rule": "cant_be_regenerated"}]}})
                return []
        fail("effect", t)
    t = re.sub(r"^then,? ", "", t, flags=re.I)
    out = unless(t, c, p)
    if out is not None:
        return out
    out = may(t, c, p)
    if out is not None:
        return out
    if re.fullmatch(r"(?:it's|they're|that land is) still (?:an? )?(lands?|planeswalkers?|artifacts?|enchantments?)", t, re.I) or re.fullmatch(r"~ is still a land", t, re.I):
        if before and isinstance(before[-1], dict) and "modify" in before[-1]:
            before[-1]["modify"]["gives"] = still(before[-1]["modify"]["gives"])
            return []
    m = re.fullmatch(r"(?:it has|they have) (\"[^\"]+\")", t, re.I)
    if m and before and isinstance(before[-1], dict) and "create_token" in before[-1] and c.last == "tokens":
        _, abilities = granted(m[1], c, p)
        old = c.tokens.defs[before[-1]["create_token"]["token"]]
        d = {k: v for k, v in old.items() if k not in ("id", "token")}
        d["abilities"] = d.get("abilities", []) + abilities
        before[-1]["create_token"]["token"] = c.tokens.add(d)
        return []
    if t.lower() == "shuffle" and before and "search" in str(before[-1]):
        return shuffling(c)
    m = re.fullmatch(r"([^\"]+? if [^\",]+), and ([^\"]+ if [^\"]+)", t, re.I)
    if m:
        # "These get -1/-0 if {U} was spent, and those get +1/+0 if {R} was spent."
        out = sentence(m[1], c, p, [])
        return out + sentence(m[2], c, p, out)
    saved = c.save()
    try:
        return joined(t, c, p)
    except Unsupported as e:
        m = re.fullmatch(r"(.+?) if (.+)", t, re.I)
        if m and m[1].count('"') % 2 == 0 and not re.match(r"able\b|you do\b|possible\b", m[2], re.I):
            # "Draw a card if you control a Swamp."
            try:
                return only_if(m[1], m[2], c, p)
            except Unsupported:
                c.load(saved)
        for m in re.finditer(r", then ", t):
            a, b = t[:m.start()], t[m.end():]
            if a.count('"') % 2 or not re.match(r"(?:you|they|that player) may |[a-z' ]*\b(?:reveals?|discards?|puts?|chooses?) ", b):
                continue
            c.load(saved)
            try:
                out = sentence(a, c, p, [])
                return out + sentence(b, c, p, out)
            except Unsupported as other:
                e = other if b.startswith("you may") else e
        raise e


def only_if(t, cond, c, p, no=False):
    """ "Draw a card if you control a Swamp." """
    a, then, b = t.rpartition(", then ")
    if then:
        return joined(a, c, p) + only_if(b, cond, c, p, no)
    if re.match(r"it\b.* with that (?:permanent|creature|card)$", cond):
        fail("condition", cond)  # two things, and both would be "it"
    keep, n = c.branch, len(c.targets)
    if re.search(r"\b(?:target|enchanted|equipped) ", t) and re.match(r"(?:it|its|it's|that \w+)\b|no mana was spent to cast it$", cond):
        # "Counter target spell if it's blue": it is the target.
        then = joined(t, c, p)
        after = c.it, c.moved, c.last, c.pool
        c.it, c.moved = {"target": n} if len(c.targets) == n + 1 else c.it, None
        is_ = condition(cond, c)
        either = c.it, None, c.last, c.pool
        c.it, c.moved, c.last, c.pool = after
    elif re.match(r"put (?:one|a|an|up to) .* onto|put one of", t) and re.match(r"it\b|its\b", cond):
        fail("condition", cond)
    else:
        is_ = condition(cond, c)
        either = c.it, c.moved, c.last, c.pool
        then = joined(t, c, p)
    c.branch = keep
    unsure(c)
    c.either = either
    return [{"if": {"is": {"not": is_} if no else is_, "then": then}}]


NO_REGENERATION = re.compile(r"(?:it|they|that creature|those creatures|the creature|a creature destroyed this way) can't be regenerated", re.I)


def walk(x):
    if isinstance(x, dict):
        yield x
        for v in x.values():
            yield from walk(v)
    elif isinstance(x, list):
        for v in x:
            yield from walk(v)


def outside(x):
    """Without the abilities that are given to something."""
    if isinstance(x, dict):
        if isinstance(x.get("pay"), dict) and '{"add_up": "x"}' in json.dumps(x["pay"]):
            return None  # Everybody chooses their own.
        return {k: outside(v) for k, v in x.items() if k != "add_ability"}
    return [outside(v) for v in x] if isinstance(x, list) else x


def in_place(cond, t, c, p, before, whole=False):
    """ "If it was kicked, put two of those cards into your hand instead." With
    `whole` the text says that another sentence stands there instead. """
    start = c.prior[1] if c.prior and c.prior[0] is before else len(before) - 1
    if start == len(before):
        # "You may pay {2}. If you do, draw a card. If ..., draw two cards instead": only if they paid.
        home = innermost(before)
        if home is None or whole or re.match(r"you may ", t, re.I):
            fail("instead", t)
        home += in_place(cond, t, c, p, home)
        return []
    old = [e for e in before[start:] if isinstance(e, dict)]
    if whole and not any("pick" in e and not e["pick"].get("search") for e in old):
        if not old or c.inside is not None:
            fail("instead", t)
        unmoved(c)
        cond = condition(cond, c)
        keep = len(c.targets)
        c.branch = True
        then = sentence(t, c, p, [])
        c.branch = False
        other_target(cond, keep, c, t)
        last = before[start:]
    elif start < len(before) - 1 and any(isinstance(e, dict) and "pick" in e for e in before[start:]):
        # What was chosen there belongs to it.
        keep = len(c.targets)
        c.load(c.prior[2])
        cond = condition(cond, c)
        then = joined(t, c, p)
        other_target(cond, keep, c, t)
        last = before[start:]
    else:
        unmoved(c)
        cond = condition(cond, c)
        last = before[start:]
        if len(last) > 1 and not all("damage" in e for e in last) and "choose" not in last[0]:
            fail("instead", t)
        c.branch = True
        then = instead(t, c, p, before[-1], settled.of_cost(cond))
        c.branch = False
        if "damage" in last[0] and len(then) != len(last):
            fail("instead", t)
    del before[-len(last):]
    return [{"if": {"is": cond, "then": then, "else": last}}]


def other_target(cond, keep, c, t):
    """Another target is chosen instead only if it is clear by then (rule 601.2c)."""
    if len(c.targets) == keep:
        return
    if not settled.of_cost(cond):
        fail("instead", t)
    c.it = c.moved = c.last = c.pool = None


def unmoved(c):
    """What happens instead comes before anything has been moved or found."""
    _, it, _, _, mark, *_ = c.earlier
    if c.it == "last" and not (it == "last" and mark is c.last):
        c.it = None
    c.moved = None


def instead(t, c, p, old, clear=False):
    """ "it deals 4 damage instead": the same with another number. """
    m = re.fullmatch(r"(?:~|it) deals (\S+) damage", t, re.I)
    if m and isinstance(old, dict) and "damage" in old:
        return [{"damage": {**old["damage"], "amount": value(m[1], c)}}]
    if not isinstance(old, dict):
        fail("instead", t)
    if "damage" in old and "source" not in old["damage"]:
        # "~ deals 1 damage to each opponent. If ..., it deals 3 damage to each opponent instead."
        t = re.sub(r"^it deals ", "~ deals ", t, flags=re.I)
    if "search" in old:
        m = re.fullmatch(r"put (?:it|them|that card|those cards) onto the battlefield( tapped)?(?:, then shuffle)?", t, re.I)
        if not m or old["search"].get("to") != "hand":
            fail("instead", t)
        return [{"search": {**old["search"], "to": "battlefield", **({"tapped": True} if m[1] else {})}}]
    keep = len(c.targets)
    out = joined(t, c, p)
    if len(c.targets) != keep:
        if not clear:
            fail("instead", t)
        c.it = c.moved = c.last = c.pool = None
    return out


ALWAYS = ("draw", "gain_life", "lose_life", "scry", "surveil", "modify", "put_counters", "damage", "look_at", "reveal")


def checked(did, then, when=False):
    """ "If you do" only counts when the first part really happened. """
    if len(did) == 2 and isinstance(did[0], dict) and "pick" in did[0] and not did[0]["pick"].get("who") and picked_before(did) == 1 \
            and str(next(iter(did[1].values()))) in ("picked", "{'what': 'picked'}", "{'what': 'picked', 'bottom': True}"):
        # "You may tap an untapped creature you control. If you do, ..."
        return [{"if": {"is": {"at_least": [{"count_sel": "picked"}, 1]}, "then": then}}]
    if len(did) != 1:
        return fail("if you do", str(did))
    e = did[0]
    if isinstance(e, dict) and "when_you_do" in then[0] and next(iter(e)) not in ("draw", "gain_life", "scry", "surveil"):
        when = True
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
    if name in ("destroy", "exile", "return_to_hand"):
        # A token that is gone is not "last".
        return [{"if": {"is": {"at_least": [{"count_sel": "moved"}, 1]}, "then": then}}]
    if name == "pick" and not e[name].get("who") or name in ("put_onto_battlefield", "discard_cards", "exchange_control", "give_control") \
            or when and name in ("mill", "create_token", "create_copy"):
        return [{"if": {"is": {"at_least": [{"count_sel": "last"}, 1]}, "then": then}}]
    if when and name == "put_counters" and e[name]["on"] in ("this", {"target": 0}):
        return [{"if": {"is": {"matches": [e[name]["on"], "on_battlefield"]}, "then": then}}]
    if name in ("mill", "create_token", "create_copy", "action", "roll", "dig_until") or name in ALWAYS and not (when and name in ("modify", "put_counters", "damage")):
        return then
    if name in ("sacrifice_objects", "put_into_graveyard", "put_on_library", "tap", "untap", "attach", "transform"):
        return [{"if": {"is": "done", "then": then}}]
    if name == "remove_counters" and not e[name].get("up_to"):
        return [{"if": {"is": {"at_least": ["counters_removed", e[name].get("count", 1)]}, "then": then}}]
    if name == "if" and not e[name].get("else"):
        # "Then if you have three or more, you may discard a card. If you do, ..."
        inside = e[name]["then"]
        inside += checked(inside[-1:], then)
        return []
    if name == "may" and "who" not in e[name] and not e[name].get("otherwise"):
        inside = e[name]["do"]
        inside += checked(inside[-1:], then)
        return []
    fail("if you do", str(did))


def without_nothing(x):
    """Takes out what only had to be read."""
    if isinstance(x, list):
        return [without_nothing(y) for y in x if y != "nothing"]
    return {k: without_nothing(v) for k, v in x.items()} if isinstance(x, dict) else x


def places(effects):
    """Every instruction with the list it stands in, the last one first."""
    for i in reversed(range(len(effects))):
        e = effects[i]
        if isinstance(e, dict):
            yield effects, i
            for v in next(iter(e.values())).values() if isinstance(next(iter(e.values())), dict) else ():
                if isinstance(v, list) and v and isinstance(v[0], dict):
                    yield from places(v)


def innermost(effects, now=False):
    """Where the next sentence belongs when it is about the result of an
    effect that sits inside "you may", "if" or "at the beginning of". `now`:
    but not inside what happens later."""
    home = None
    while effects and isinstance(effects[-1], dict):
        k, v = next(iter(effects[-1].items()))
        if now and k == "later":
            return effects
        if k in ("may", "later") and not v.get("otherwise"):
            home = effects = v["do"]
        elif k in ("if", "pay") and not v.get("else") and v.get("then"):
            home = effects = v["then"]
        else:
            break
    return home


# What the engine tells the effects after another one.
RESULTS = re.compile(r'"(?:last|moved|moved_to|affected|done_to|excess_on)"')


def at_once(s, more, before):
    """ "It's a Vampire in addition to its other types" is true from the moment it
    enters (rule 611.2e), unlike "it gains haste"."""
    e = before[-1].get("put_onto_battlefield") if before and isinstance(before[-1], dict) else None
    m = more[0].get("modify") if len(more) == 1 and isinstance(more[0], dict) else None
    if not e or not m or m["what"] != "last" or m.get("until") != "forever" or not re.match(r"(?:it|that \w+|they)(?:'s|'re| is| are| has| have) ", s, re.I):
        return False
    e["gives"] = e.get("gives", []) + m["gives"]
    return True


def same_question(effects, more, prior, now):
    """ "If it's a creature card, draw a card. If it's a black card, ...": both
    are about the card that was turned over, as long as the first didn't move it."""
    def about(e):
        return isinstance(e, dict) and "if" in e and isinstance(e["if"]["is"], dict) and "matches" in e["if"]["is"] and e["if"]["is"]["matches"][0]
    if not effects or len(more) != 1 or about(effects[-1]) not in ("last", "picked") or about(more[0]) != about(effects[-1]) or not prior or prior[0] is not effects:
        return False
    was = prior[2]
    return (was[1], was[3], was[4]) == (now[1], now[3], now[4])


@SENTENCES.append
def not_so(t, c, p, before):
    """Two questions of which only one can be true. See `piles.tidy`."""
    if not t.startswith("If that is not so, "):
        return None
    if not before or not isinstance(before[-1], dict) or "if" not in before[-1] or "else" in before[-1]["if"] or not c.prior or c.prior[0] is not before:
        fail("otherwise", t)
    targets, acts = list(c.targets), list(c.acts)
    c.load(c.prior[2])
    c.targets[:], c.acts[:] = targets, acts
    before[-1]["if"]["else"] = sentence(t[19:], c, p, [])
    c.it = c.moved = c.last = None
    return []


EITHER = re.compile(r"(?:that|the) (?:player|opponent) or (?:that|the) planeswalker's controller", re.I)


def body(t, c, p):
    """The whole text of an effect."""
    import staples
    from piles import tidy
    effects, t = [], staples.tidy(tidy(t))
    each = re.search(r" ?\bRound (up|down) each time\.", t)
    if each:
        c.rounding, t = each[1], t[:each.start()] + t[each.end():]
    t, n = EITHER.subn("that player", re.sub(r"controlled by (that player or )by (that planeswalker's controller)", r"\1\2 controls", t))
    c.either_player = n > 0
    outer, all_effects, inner, abilities = c, effects, effects, []
    for s in sentences(t):
        c, effects = outer, inner
        did = DID.fullmatch(s)
        other = did and did[3] != " do" or re.match(r"(?:when|if) you (?:win|lose) the flip", s, re.I)
        while c.reflex and not other:
            # What follows "When you do, ..." is a part of that ability.
            c, b = c.reflex
            effects = b["effects"]
            if not any(b is x for _, x in abilities):
                abilities.append((c, b))
        start, state = len(effects), c.save()
        before_that = c.prior
        more = sentence(s, c, p, effects)
        c.prior = effects, start, state
        # Abilities inside of it can have an X of their own.
        if '"x"' in json.dumps([outside(more), c.targets]) and c.x is None:
            if c.meant is None:
                c.has_x = True
            elif re.search('"(last|picked|rest)"', json.dumps(c.meant)):
                fail("x", s)
            else:
                more, c.targets[:] = filled(more, c.meant, "x"), filled(c.targets, c.meant, "x")
        text = json.dumps(more)
        if same_question(effects, more, before_that, state):
            effects += more
            continue
        # "If you didn't put a card onto the battlefield this way" is also true if they said no.
        never = re.match(r"(?:then )?if (?:you|they|that player|no|nobody) (?:didn't|don't|doesn't|cards?|creatures?|lands?|permanents?)\b.* this way, ", s, re.I)
        first = more[0]["for_each"]["do"][0] if more and isinstance(more[0], dict) and "for_each" in more[0] else more[0] if more else None
        own_choice = isinstance(first, dict) and "pick" in first and not RESULTS.search(json.dumps(first))
        home = innermost(effects) if RESULTS.search(text) and not own_choice and '"agreed"' not in text and not never or '"shuffle"' in text and '"search"' in json.dumps(effects[-1:]) else None
        at = effects if home is None else home
        now = innermost(effects, True) if '"exiled_instead_of_leaving"' in text else None
        if now and "later" in now[-1]:
            # "Exile it at the beginning of the next end step. If it would leave
            # the battlefield, exile it instead": that counts from now on.
            now[-1:] = more + now[-1:]
        elif not at_once(s, more, at):
            at += more
        if more and isinstance(more[-1], dict) and more[-1].get("repeat", {}).get("do") == []:
            inner = more[-1]["repeat"]["do"]  # "Repeat the following process X times."
        if c is not outer and c.targets:
            b["targets"] = c.targets
            outer.has_x |= c.has_x
        if c.reflex:
            # Filling in an X makes a copy of it.
            n, b = c.reflex[0], [x[k] for x in walk(effects) for k in ("when_you_do", "when_spent") if k in x][-1]
            n.targets[:] = b.get("targets", [])
            c.reflex = n, b

    def finished(effects, c):
        effects = settle(without_nothing(effects), c)
        for f in FINISH:
            effects = f(effects)
        return effects
    for n, b in reversed(abilities):
        b["effects"] = finished(b["effects"], n)
    c, effects = outer, finished(all_effects, outer)
    if abilities or c.reflex:
        effects = checked_first(effects)
    if c.shuffles:
        fail("search without shuffling", t)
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
