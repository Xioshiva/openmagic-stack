"""Cards that are played a lot and that fit nowhere else, mostly one wording for
each of them."""
import copy
import re

import chosen
import conditions
import costs
import effects as fx
import itself
import phrases
import players
import statics
import words
from phrases import KIND, MANA, N, counter_kind, count, fail, known, value
from theirs import half, own
from words import exact_noun, number

UPKEEP = {"step_begins": {"step": "upkeep", "whose": "any"}}


# ---- Later ----

@fx.SENTENCES.append
def some_later(t, c, p, before):
    """ "Its controller may draw up to two cards at the beginning of the next turn's upkeep." """
    m = re.fullmatch(r"(.+? may draw up to .+?) at the beginning of the next turn's upkeep", t, re.I)
    if not m:
        return None
    from often import draw_some
    return fx.later(UPKEEP, draw_some(m[1], c, p, []) or fail("draw", t))


# ---- The same things as before ----

@fx.SENTENCES.append
def those_counted(t, c, p, before):
    """ "Draw a card for each creature you control with a +1/+1 counter on it. Those creatures gain ..." """
    m = re.fullmatch(r"(those (creatures|permanents)) (.+)", t, re.I)
    if not m or c.it is not None or c.moved is not None or c.targets or len(before) != 1:
        return None
    found = [x["count"] for x in fx.walk(before[0]) if "count" in x and isinstance(x["count"], dict) and "count" not in x["count"]]
    if len(found) != 1 or {"type": m[2][:-1]} != found[0] and {"type": m[2][:-1]} not in found[0].get("all", []):
        return None
    c.it = {"each": found[0]}
    return fx.sentence(f"{m[1]} {m[3]}", c, p, before)


@fx.rule(r"(?:you )?move any number of " + KIND + r" counters from (~|it) onto (other creatures|other [a-z]+s you control)")
def r_spread_counters(m, c, p):
    """First onto which ones, and then how many onto each."""
    kind, frm = counter_kind(m[1], m[0]), known(m[2], c)
    f = exact_noun(m[3].lower(), c=c)
    c.it = c.moved = c.last = None
    here = {"counters_on": {"on": frm, "kind": kind}}
    return [{"pick": {"from": {"each": f}, "any_number": True}},
            {"for_each": {"of": "picked", "do": [
                {"choose": {"what": {"number": [0, here]}}},
                {"move_counters": {"from": frm, "to": "that", "kind": kind, "count": "chosen_number"}}]}}]


# ---- Conditions ----

@conditions.rule(r"(?:its|(~|that creature)'s) (power|toughness) is greater than each other creature's (?:power|toughness)(?P<yours> you control)?")
def c_greatest_alone(m, c):
    s = known(m[1] or "it", c)
    v = {m[2] + "_of": s}
    others = [{"type": "creature"}, {"not": {"is": s}}, {m[2] + "_at_least": v}]
    return {"not": {"at_least": [{"count": {"all": others}}, 1]}}


@conditions.rule(r"(" + N + r") or more of those creatures are attacking you(?: and/or (planeswalkers you control))?")
def c_attack_you(m, c):
    if not isinstance(c.when, dict) or "attack_with" not in c.when:
        fail("condition", m[0])
    f = {"attacking_near" if m[2] else "attacking_player": "you"}
    return {"at_least": [{"count_sel": {"among": {"those": "those", "what": f}}}, number(m[1])]}


# ---- Choices ----

@fx.rule(r"choose 1, 2, or (\d) at random")
def r_random_number(m, c, p):
    return [{"choose": {"what": {"number": [1, int(m[1])]}, "random": True}}]


@itself.rule(r"as ~ enters, choose a creature type\. ~ enters with an? " + KIND + r" counter on it for each (.+)")
def i_type_and_counters(conv, m, d, c):
    chosen.as_enters(d, [{"choose": {"what": "creature_type"}},
                         {"enter": {"counters": [[counter_kind(m[1], m[0]), count(m[2], c)]]}}])


# ---- Numbers ----

@phrases.NUMBERS.append
def the_number(t, c):
    """ "Choose 1, 2, or 3 at random. Its controller mills that many cards." """
    last = c.acts[-1] if c.acts else None
    if t == "that many" and isinstance(last, dict) and "number" in str(last.get("choose", {}).get("what")):
        return "chosen_number"
    return None


@phrases.NUMBERS.append
def half_x(t, c):
    """ "Draw half X cards", "five times X damage" """
    m = re.fullmatch(r"half x(?:, rounded (up|down))?", t)
    if m:
        return half(value("x", c), m[1], c)
    m = re.fullmatch(r"(three|four|five|six) times (x|that much)", t)
    return {"times": [number(m[1]), value(m[2], c)]} if m else None


@fx.rule(r"(?:you )?draw half x cards(, rounded (?:up|down))?")
def r_draw_half(m, c, p):
    return [{"draw": {"count": value("half x" + (m[1] or ""), c)}}]


# ---- Where things go ----

@fx.rule(r"put ~ from (?:your hand|exile) onto the battlefield( tapped)?( and attacking)?")
def r_this_enters(m, c, p):
    """An ability of the card there, see `Converter.activated`."""
    if c.it != "this":
        fail("object", m[0])
    e = {"what": "this"}
    if m[1]:
        e["tapped"] = True
    if m[2]:
        e["attacking"] = True
    c.moved, c.it, c.last = None, "last", "moved"
    return [{"put_onto_battlefield": e}]


@fx.rule(r"(destroy|exile|tap|untap|return) ((?:target [^,\"]+, )+)and (target [^,\"]+?)( to (?:their owners' hands|your hand))?")
def r_several(m, c, p):
    """ "Destroy target artifact, target creature, and target land." """
    each = [*m[2].rstrip(", ").split(", "), m[3]]
    s = {"together": [phrases.objects(x, c) for x in each]}
    if bool(m[4]) != (m[1].lower() == "return"):
        fail("object", m[0])
    c.moved, c.it, c.last = None, None, None
    return [{"return_to_hand" if m[4] else m[1].lower(): s}]


@fx.rule(r"choose up to (one|two|three) ([a-z]+?)s?(?:, then |\. )destroy the rest")
def r_spare(m, c, p):
    f = exact_noun(m[2] + "s", c=c)
    c.moved, c.it, c.last = None, None, "moved"
    return [{"pick": {"from": {"each": f}, "count": number(m[1]), "up_to": True}}, {"destroy": "rest"}]


@fx.SENTENCES.append
def two_players(t, c, p, before):
    """ "Two target players each draw a card", "any number of target opponents each sacrifice a creature" """
    m = re.fullmatch(r"((?:up to )?(?:" + N + r")|any number of) target (players|opponents) each (.+)", t, re.I)
    if not m or re.search(r"\btarget\b|\bthe other\b", m[3]):
        return None
    s = phrases.targets(f"{m[1]} target {m[2]}".lower(), c)
    with own(c, s):
        c.they = s
        out = fx.sentence("that player " + fx.third_person(m[3]), c, p, [])
    c.they, c.it, c.moved = s, None, None
    return out


@fx.rule(r"exile each (card that's an? [^.]+?) from your graveyard")
def r_exile_each(m, c, p):
    f = exact_noun(m[1].lower(), "graveyard", c=c)
    c.moved, c.it, c.last = None, "last", "moved"
    return [{"exile": {"cards_in": {"zone": "graveyard", "who": "you", "filter": f}}}]


@fx.rule(r"(?:(?:they|that player|you) )?puts? (?:the exiled cards|all cards exiled with ~) on the bottom of (?:their|your) library in (?:a (random)|any) order")
def r_exiled_under(m, c, p):
    """What was dug up, and also the card that was found if nobody cast it."""
    if "exiled with" in m[0]:
        s = {"cards_in": {"zone": "exile", "who": "each_player", "filter": "exiled_with_this"}}
    elif c.pool and c.pool.get("dug") and c.pool["zone"] == "exile":
        s = "dug"
    else:
        fail("choice", m[0])
    c.moved = c.it = c.last = None
    return [{"put_on_library": {"what": s, "bottom": True, **({"random": True} if m[1] else {})}}]


# ---- Sentences of single cards ----

@fx.SENTENCES.append
def not_again(t, c, p, before):
    """ "You can't cast additional spells this turn." """
    if not re.fullmatch(r"you can't cast additional spells this turn", t, re.I):
        return None
    return fx.sentence("You can't cast spells this turn", c, p, before)


@fx.SENTENCES.append
def more_mana(t, c, p, before):
    """ "If ~ has a +1/+1 counter on it, add three mana of that type instead." """
    m = re.fullmatch(r"if (.+?), add (" + N + r") mana of that type instead", t, re.I)
    if not m or not before or set(before[-1]) != {"add_mana"}:
        return None
    e = before[-1]["add_mana"]
    e["times"] = {"if": {"is": conditions.condition(m[1], c), "then": number(m[2]), "else": e.get("times", 1)}}
    return []


@fx.SENTENCES.append
def pay_if(t, c, p, before):
    """ "You may pay {1}{G} if ~ is attached to a creature you control." """
    m = re.fullmatch(r"(you may pay " + MANA + r") if (.+)", t, re.I)
    if not m:
        return None
    out = fx.sentence(f"If {m[2]}, {m[1]}", c, p, before)
    if re.match(r"~ is attached to ", m[2], re.I):
        c.it, c.moved = "host", None  # "If you do, create a token that's a copy of that creature."
    return out


@fx.SENTENCES.append
def none_made(t, c, p, before):
    """ "If you didn't create a token this way, ...", also if you could not or did not pay. """
    m = re.fullmatch(r"if you didn't create a token this way, (.+)", t, re.I)
    if not m or not before or "if" not in before[-1] or "else" in before[-1]["if"]:
        return None
    inner = before[-1]["if"]["then"]
    if len(inner) != 1 or "pay" not in inner[0] or inner[0]["pay"].get("else") or "create_copy" not in str(inner[0]["pay"].get("then")):
        fail("otherwise", t)
    out = fx.sentence(m[1], c, p, [])
    inner[0]["pay"]["else"] = out
    before[-1]["if"]["else"] = copy.deepcopy(out)
    return []


@fx.SENTENCES.append
def both_until(t, c, p, before):
    """ "Until end of turn, your life total can't change, and permanents you control gain hexproof." """
    m = re.fullmatch(r"(until (?:end of turn|your next turn), )(your life total can't change),? and ([^,\"]+)", t, re.I)
    if not m:
        return None
    return fx.sentence(m[1] + m[2], c, p, before) + fx.sentence(m[1] + m[3], c, p, before)


TIDY = [
    (r"\bconvert (it|~|them)(?!\w)", r"transform \1"),
    (r"(?<=or more instant )and(?= sorcery spells this turn)", "and/or"),
    (r"\b(each opponent|that player) also (discards|loses|sacrifices|mills)\b", r"\1 \2"),
    (r"\b(destroy all creatures), then (create an? x/x [^.]+, where x is the number of creatures destroyed this way)", r"\1. \2"),
    (r"\breturn that card under your control with\b", "return that card to the battlefield under your control with"),
    (r"\bif the player is your opponent and has\b", "if that player is an opponent and has"),
    # The cards were exiled with it, so it is the one that has a back.
    (r"(?<=exiled with ~, )transform it\b", "transform ~"),
    # A die: "that much" is the result.
    (r"\b(if the result is equal to [^.]+?, then it deals )that much damage", r"\1damage equal to the result"),
    (r"\byou may copy the exiled card\. if you do, you may cast the copy", "copy the exiled card. You may cast the copy"),
    (r"(?<!protection from )\beach of your opponents\b", "each opponent"),
    (r"\byou may (discard up to (?:one|two|three|four|five) cards)\. if you do, (draw that many cards)", r"\1, then \2"),
    (r"\b(choose up to [a-z]+ [a-z]+)\. destroy the rest", r"\1, then destroy the rest"),
    # Damage is divided while casting.
    (r"\b(deals x damage divided as you choose among [^.]+?, where x is [^.]+?) as you (?:cast ~|cast this spell|activate this ability)(?=$|\.)", r"\1"),
    (r"\b(exile|mill) cards equal to (its (?:mana value|power|toughness)) from the top of ((?:target player's|target opponent's|its owner's|your) library)\b",
     r"\1 the top x cards of \3, where x is \2"),
]


def tidy(t):
    """Other words for the same, over several sentences."""
    for old, new in TIDY:
        t = re.sub(old, new, t, flags=re.I)
    return t


@fx.SENTENCES.append
def for_each_exiled(t, c, p, before):
    """ "For each card exiled this way, copy it, and you may cast the copy without paying its mana cost." """
    m = re.fullmatch(r"for each card exiled this way, (copy) it, and (you may cast) the copy( without paying its mana cost)?", t, re.I)
    if not m or c.last not in ("moved", "exiled"):
        return None
    out = fx.sentence("Copy those cards", c, p, before)
    return out + fx.sentence(f"{m[2]} any number of the copies{(m[3] or '').replace('its mana cost', 'their mana costs')}", c, p, out)


@fx.rule(r"repeat the following process (" + N + r"|x) times")
def r_process(m, c, p):
    """What follows goes into it, see `effects.body`."""
    return [{"repeat": {"times": value(m[1], c), "do": []}}]


# ---- "If this land would enter, sacrifice two untapped lands instead" ----

GONE = [{"enter": {"instead": "graveyard"}}]


@itself.rule(r"if ~ would enter, (you may )?(discard|sacrifice) (.+?) instead\. if you do, put ~ onto the battlefield\. if you don't, put it into its owner's graveyard")
def i_would_enter(conv, m, d, c):
    """Rule 614.1a. What has to be given up is given up as far as possible."""
    if m[1]:
        chosen.as_enters(d, [{"pay": {"cost": costs.short(costs.parse(f"{m[2]} {m[3]}", c)), "else": GONE}}])
        return
    q = re.fullmatch(r"(an?|two) (.+)", m[3]) or fail("cost", m[3])
    n, f = number(q[1]), words.exact_noun(q[2], c=c)
    what = {"sacrifice": {"what": f, **({"count": n} if n > 1 else {})}}
    if m[2].lower() != "sacrifice":
        fail("cost", m[2])
    chosen.as_enters(d, [what, {"if": {"is": {"not": conditions.at_least({"count_sel": "moved"}, n)}, "then": GONE}}])


@itself.rule(r"if ~ would enter, instead sacrifice (each .+?), then put ~ onto the battlefield")
def i_sacrifice_before(conv, m, d, c):
    chosen.as_enters(d, fx.sentence("sacrifice " + m[1], c, fx.PL, []))


# ---- Out of the fight ----

@fx.rule(r"remove (.+) from combat")
def r_out_of_combat(m, c, p):
    s = phrases.objects(m[1], c)
    c.it, c.moved = s if s not in ("last", "picked") else c.it, None
    return [{"remove_from_combat": s}]


# ---- What was not cast ----

UNCAST = r"if (an? (?:non)?(?:token )?[a-z ]+?) would enter and it wasn't cast, exile it instead"


def unless_cast(t, c, until=None):
    f = exact_noun(re.sub(r"^an? ", "", t.lower()), c=c)
    return players.rules_for([("each_player", [{"exiled_unless_cast": f}], None)], until=until)


@statics.rule(UNCAST)
def s_unless_cast(m, c, p):
    return unless_cast(m[1], c)


@fx.SENTENCES.append
def uncast_this_turn(t, c, p, before):
    m = re.fullmatch(r"until end of turn, " + UNCAST, t, re.I)
    return unless_cast(m[1], c, "end_of_turn") if m else None


@itself.rule(r"if ~ would enter and it wasn't cast or no mana was spent to cast it, exile it instead")
def i_unless_paid(conv, m, d, c):
    chosen.as_enters(d, [{"if": {"is": {"not": {"all": ["was_cast", conditions.at_least("mana_spent", 1)]}}, "then": [{"enter": {"instead": "exile"}}]}}])


# ---- More of the same ----

WHO = {"an opponent": "each_opponent", "a player": "each_player", "you": "you"}


@statics.rule(r"if (an opponent|a player|you) would mill one or more cards, (?:they|you|that player) mills? (?:twice that many cards|that many cards plus (" + N + r")) instead")
def s_mills_more(m, c, p):
    change = {"plus": number(m[2])} if m[2] else {"times": 2}
    return players.rules_for([(WHO[m[1].lower()], [{"change_mill": change}], None)])


@statics.rule(r"if you would proliferate, proliferate twice instead")
def s_proliferates_twice(m, c, p):
    return players.rules_for([("you", ["proliferates_twice"], None)])


@fx.SENTENCES.append
def chosen_to_grow(t, c, p, before):
    """ "Proliferate, then choose any number of permanents you control that had a counter put on them this way." """
    m = re.fullmatch(r"proliferate, then choose any number of (permanents you control) that had a counter put on them this way", t, re.I)
    if not m:
        return None
    f = exact_noun(m[1].lower(), c=c)
    c.it, c.moved, c.last = "picked", None, "chosen"
    return ["proliferate", {"pick": {"from": {"among": {"those": "last", "what": f}}, "count": {"count_sel": "last"}, "up_to": True}}]


# ---- Excess damage ----

@fx.SENTENCES.append
def spills_over(t, c, p, before):
    """ "Excess damage is dealt to that creature's controller instead." """
    m = re.fullmatch(r"(?:if the creature you control has (trample), )?excess damage is dealt to that creature's controller instead", t, re.I)
    if not m:
        return None
    e = before[-1] if before else None
    if not isinstance(e, dict) or "damage" not in e or len(c.targets) > 2:
        fail("damage", t)
    more = {"damage": {**e["damage"], "excess": {"controller_of": "that"}}}
    if not m[1]:
        before[-1] = more
        return []
    source = e["damage"].get("from") or fail("damage", t)
    before[-1] = {"if": {"is": {"matches": [source, {"keyword": "trample"}]}, "then": [more], "else": [e]}}
    return []


# ---- Only for a while ----

@itself.rule(r"as ~ enters, you may have it become a copy of (?:any|an?) (.+?) on the battlefield until end of turn(?:, except (.+))?")
def i_copy_for_now(conv, m, d, c):
    e = {"of": exact_noun(m[1], c=c), "until": "end_of_turn"}
    if m[2]:
        e["except"] = itself.except_(m[2], c, conv)
    itself.add(d, {"enters_as_copy": e})


# ---- Costs on top ----

@statics.rule(r"(spells your opponents cast) that target ~ cost an additional (\d+) life to cast")
def s_costs_life(m, c, p):
    return [{"change_cost": {"spells": "any", "who": "opponent", "targets": "this", "plus": [{"pay_life": int(m[2])}]}}]


# ---- What happens as it transforms ----

@itself.rule(r"as ~ transforms into ~, (.+)")
def i_as_transforms(conv, m, d, c):
    """Like "as ~ enters": before anything can be done in response."""
    b = conv.do(m[1], c)
    if set(b) != {"effects"}:
        fail("as it transforms", m[0])
    itself.add(d, {"as_transforms": b["effects"]})


@fx.rule(r"(its|their) activated abilities can't be activated( unless they're mana abilities)? this turn")
def r_not_activated(m, c, p):
    what = known("it" if m[1].lower() == "its" else "they", c)
    return [{"modify": {"what": what, "gives": [{"rule": "cant_activate_but_mana" if m[2] else "cant_activate"}]}}]


@statics.rule(r"as an additional cost to cast (white|blue|black|red|green) (permanent) spells, you may pay 2 life\. those spells cost \{([WUBRG])\} less to cast "
              r"if you paid life this way\. this effect reduces only the amount of \1 mana you pay")
def s_life_for_one(m, c, p):
    """The same as if one of these symbols in their cost could be paid with life."""
    color = words.COLORS[m[1].lower()]
    if m[3].upper() != color:
        fail("cost change", m[0])
    f = words.all_of([{"color": color}, words.PERMANENT_TYPES])
    return players.rules_for([("you", [{"pays_life_for": {"color": color, "spells": f}}], None)])


@statics.rule(r"if you would copy a spell one or more times, instead copy it that many times plus an additional time\. you may choose new targets for the additional copy")
def s_copies_once_more(m, c, p):
    return players.rules_for([("you", ["copies_spells_once_more"], None)])


@fx.SENTENCES.append
def those_and(t, c, p, before):
    """ "Remove all of them and ...": the counters that were asked for just before."""
    m = re.fullmatch(r"remove (?:all of them|those counters) and (.+)", t, re.I)
    if not m:
        return None
    if not c.lately or c.it != "this":
        fail("counters", t)
    return [{"remove_all_counters": {"from": "this", "kind": c.lately}}] + fx.sentence(m[1], c, p, before)
