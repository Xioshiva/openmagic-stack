"""Wordings of cards that are played a lot and that fit nowhere else: "untap up
to three lands", "draw a card unless that player pays {1}", "each creature deals
1 damage to its controller"."""
import json
import re

import effects as fx
import statics
from phrases import N, count, fail, known, player, times, value
from theirs import own
from triggers import event, subject
from triggers import rule as trigger
from words import all_of, exact_noun, number

UNTAPPED = {"not": "tapped"}


@fx.rule(r"(un)?tap up to (" + N + r"|x) (.+)")
def r_tap_some(m, c, p):
    """Without targets: they are chosen as it resolves."""
    if "target" in m[3].lower():
        fail("target", m[0])
    pick = {"from": {"each": exact_noun(m[3].lower(), c=c)}, "count": value(m[2], c), "up_to": True}
    c.it, c.moved, c.last = "last", None, "chosen"
    return [{"pick": pick}, {("untap" if m[1] else "tap"): "last"}]


@fx.SENTENCES.append
def offer_or_tax(t, c, p, before):
    """ "You may draw a card unless that player pays {1}": they decide first (rule 608.2)."""
    m = re.fullmatch(r"(you may .+) unless " + fx.ASKED + r" (pays?|discards?|sacrifices?) (.+)", t, re.I)
    if not m or '"' in t:
        return None
    main = fx.may(m[1], c, p)
    if main is None or len(main) != 1 or c.targets:
        fail("payment", t)
    who = fx.asked(m[2], c)
    if who == "you":
        fail("payment", t)
    parts, n = fx.payment(m[3] + " " + m[4], c)
    e = fx.pay(who, parts, n, c)
    e["pay"]["else"] = main
    c.it = c.moved = c.last = None
    return [e]


@fx.SENTENCES.append
def and_they(t, c, p, before):
    """ "You draw a card and target opponent may draw a card": two sentences in one."""
    m = re.fullmatch(r"((?:you|target|each|~|it)\b[^,\"]+?) and ((?:target|that) (?:opponent|player) may .+)", t, re.I)
    if not m or re.search(r"\b(may|if|unless|until|choose)\b", m[1], re.I):
        return None
    return fx.sentence(m[1], c, p, before) + fx.sentence(m[2], c, p, before)


@fx.SENTENCES.append
def for_a_turn_and(t, c, p, before):
    """ "It gets +1/+1 until end of turn and deals 1 damage to each opponent." """
    m = re.fullmatch(r"(~|it|that creature) ((?:gets?|gains?) [^\"]+? until end of turn) and (deals|fights|creates|draws) ([^\"]+)", t, re.I)
    if not m:
        return None
    first = fx.sentence(m[1] + " " + m[2], c, p, before)
    # The same subject, whatever the first half was about.
    return first + fx.sentence(f"{m[1]} {m[3]} {m[4]}", c, p, before)


@fx.rule(r"each (.+?) deals (?:(" + N + r"|x) damage|damage) to (its controller|itself)(?: equal to its (power|toughness|mana value))?")
def r_each_deals(m, c, p):
    f = exact_noun(m[1].lower(), c=c)
    if (m[2] is None) != (m[4] is not None):
        fail("damage", m[0])
    n = value(m[2], c) if m[2] else {m[4].lower().replace(" ", "_") + "_of": "that"}
    to = {"controller_of": "that"} if "controller" in m[3].lower() else "that"
    c.it = c.moved = c.last = None
    return [{"for_each": {"of": {"each": f}, "do": [{"damage": {"amount": n, "to": to, "from": "that"}}]}}]


@fx.rule(r"put your commander into your hand from the command zone")
def r_commander(m, c, p):
    """With two commanders, one of them."""
    c.it, c.moved, c.last = "last", None, "chosen"
    return [{"pick": {"from": {"cards_in": {"zone": "command", "who": "you", "filter": "commander"}}}}, {"return_to_hand": "last"}]


@fx.rule(r"the next (?:(.+?) )?spell you cast this turn (can't be countered|costs (\{\d+\}) (less|more) to cast(?: for each (.+))?)")
def r_next_spell(m, c, p):
    f = exact_noun(m[1].lower() + " spell", "stack", c=c) if m[1] else "any"
    if m[3]:
        by = int(m[3][1:-1]) * (-1 if m[4].lower() == "less" else 1)
        by = times(count(m[5], c), by) if m[5] else by
        return [{"rules_for": {"rules": [{"change_cost": {"spells": f, "by": by, "next": True}}]}}]
    return [{"rules_for": {"rules": [{"spells_gain": {"what": f, "gives": [{"rule": "cant_be_countered"}], "next": True}}]}}]


# ---- Cards that go to a graveyard, and permanents that enter untapped ----

@trigger(r"(~|an? .+?|another .+?) enters? untapped")
def e_untapped(m):
    f = subject(m[1])
    single = f == "this"
    return event({"enters": all_of([f, UNTAPPED])}, {"it": "this" if single else "that", "they": None if single else "that_player"})


@trigger(r"~ is put into a graveyard from anywhere")
def e_buried(m):
    """This works in the graveyard, where the card is then (rule 603.6c)."""
    return event({"moves": {"what": "this", "to": "graveyard"}}, {"it": "this"}, **{"from": "graveyard"})


@statics.rule(r"(.+?) enters? untapped")
def s_untapped(m, c, p):
    from instead import others_enter
    return [others_enter(m[1], {"untapped": True}, c, m[0])]


# ---- "Up to" as many cards ----

def draw_some(t, c, p, before):
    """ "Its controller may draw up to two cards": they say how many."""
    m = re.fullmatch(r"(?:then )?(?:(.+?) )?(?:may )?draws? up to (" + N + r"|x) cards", t, re.I)
    if not m:
        return None
    who = fx.asked(m[1], c) if m[1] else "you"
    if fx.is_group(who):
        whom, one = {"for_each": {"of": who}}, "that_player"
    else:
        whom, one = None, who
    e = {"what": {"number": [0, value(m[2], c)]}}
    draw = {"count": "chosen_number"}
    if one != "you":
        e["who"] = draw["who"] = one
    out = [{"choose": e}, {"draw": draw}]
    c.it = c.moved = c.last = None
    if whom:
        whom["for_each"]["do"] = out
        return [whom]
    return out


fx.SENTENCES.append(draw_some)


@trigger(r"(.+? (?:dies|enters|cards?[^,]*?|battlefield|graveyard)), or ((?:~|an?|another|one or more) .+)")
def e_listed(m):
    """ "Another creature dies, or a creature card leaves your graveyard" """
    from triggers import plain
    return plain(m[1]) + plain(m[2])


@fx.rule(r"reveal (it|that card) and put it into your hand")
def r_show_and_take(m, c, p):
    s = known(m[1], c)
    if s not in ("last", "picked") or '"put_onto_battlefield"' in json.dumps(c.acts):
        fail("choice", m[0])
    return [{"reveal": s}, {"return_to_hand": s}]


@fx.SENTENCES.append
def only_that(t, c, p, before):
    """ "Return it to the battlefield. It's an enchantment": and no creature any more (rule 205.1a)."""
    m = re.fullmatch(r"it's an? (enchantment|artifact|land)", t, re.I)
    if not m or '"put_onto_battlefield"' not in json.dumps((fx.innermost(before) or before)[-1:]):
        return None
    return [{"modify": {"what": "last", "gives": [{"set_types": [m[1].lower()]}], "until": "forever"}}]


@fx.SENTENCES.append
def not_buried(t, c, p, before):
    """ "If a card would be put into your graveyard from anywhere this turn, exile that card instead." """
    m = re.fullmatch(r"if a (card|card or token) would be put into your graveyard(?: from anywhere)? this turn, (?:exile (?:that card|it) instead|instead exile it)", t, re.I)
    if not m:
        return None
    f = {"not": "token"} if m[1].lower() == "card" else "any"
    return [{"rules_for": {"rules": [{"exiled_instead_of_graveyard": f}]}}]


# ---- "Discards a card for each Swamp you control" ----

WORDS = {1: "", 2: "two times ", 3: "three times ", 4: "four times ", 5: "five times "}


def many(noun):
    """ "creature of their choice" -> "creatures of their choice" """
    first, *rest = re.split(r"(?= of | from | they | you | other than )", noun, maxsplit=1)
    return (first if first.endswith("s") else first + "s") + "".join(rest)


@lambda f: fx.SENTENCES.insert(0, f)
def so_many(t, c, p, before):
    """The same as "discards X cards, where X is the number of Swamps you control"."""
    q = re.fullmatch(r"([^\"]+?)(?:,|,? and) then ((?:\S+ ){0,3}?(?:discards?|sacrifices?|mills?|exiles?|return|investigates?) [^,\"]+ for each [^,\"]+)", t, re.I)
    if q and "for each" not in q[1]:
        first, meant = fx.sentence(q[1], c, p, before), c.meant
        second = fx.sentence(q[2], c, p, [])
        c.meant = meant  # an X in the first part is the one of the spell
        return first + second
    q = re.fullmatch(r"((?:each |target )(?:\w+ )?\w+|you) ((?:discards?|sacrifices?|mills?|exiles?) [^,\"]+? for each [^,\"]+?) and "
                     r"((?:discards?|sacrifices?|mills?|exiles?|draws?|loses?) [^,\"]+ for each [^,\"]+)", t, re.I)
    if q and "target" not in q[1]:
        return fx.sentence(f"{q[1]} {q[2]}", c, p, before) + fx.sentence(f"{q[1]} {q[3]}", c, p, [])
    m = re.fullmatch(r"(?:then )?([^,]*?)\b(discards?|sacrifices?|mills?|exiles?|return) (an?|" + N + r") (?!target)([^,\"]+?) for each ([^,\"]+)", t, re.I)
    if m and " or " not in m[4] and "for each" not in m[5]:
        n = 1 if m[3].lower() in ("a", "an") else number(m[3])
        if n in WORDS and not re.match(r"(?:for each|when|whenever|if|unless) ", m[1], re.I):
            return fx.where(f"{m[1]}{m[2]} X {many(m[4])}", WORDS[n] + "the number of " + m[5], c, p, before)
    m = re.fullmatch(r"(?:then )?([^,]*?)(investigates?|proliferates?)(?: (once|twice))? for each ([^,\"]+)", t, re.I)
    if m:
        return fx.where(f"{m[1]}{m[2]} X times", ("two times " if (m[3] or "").lower() == "twice" else "") + "the number of " + m[4], c, p, before)
    return None


# ---- Scrying of others ----

@fx.rule(fx.PL + r" (?:each )?(scry|scries|surveils?) (" + N + r"|x)")
def r_they_scry(m, c, p):
    who = player(m[1], c)
    if who == "you":
        fail("scry", m[0])
    c.last = None
    return [{"they_scry": {"who": who, "count": value(m[3], c), **({"surveil": True} if m[2][:2].lower() == "su" else {})}}]


@fx.rule(r"((?:.+ )?deals? (?:" + N + r"|x) damage to (?!.*\bdivided\b).+?) for each (.+)")
def r_damage_for_each(m, c, p):
    """ "~ deals 2 damage to any target for each creature you control" """
    out = fx.one(m[1], c, p)
    if not all(isinstance(e, dict) and "damage" in e for e in out):
        fail("damage", m[0])
    with own(c, out[0]["damage"]["to"]):
        n = count(m[2].lower(), c)
    return [{"damage": {**e["damage"], "amount": times(n, e["damage"]["amount"])}} for e in out]
