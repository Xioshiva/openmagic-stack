"""Decisions that somebody makes for others, "enter tapped" for a while, and
what something becomes as it enters."""
import re

import effects as fx
import itself
import phrases
import tokens
from conditions import rule as when
from phrases import fail
from players import rules_for
from words import exact_noun

WHILE = {"this turn": "end_of_turn", "this combat": "end_of_combat", "until end of turn": "end_of_turn", "until your next turn": "your_next_turn"}


# ---- "You choose which creatures attack this turn" ----

@fx.rule(r"you choose which creatures (?:(?P<attack>attack)|block) (?P<time>this turn|this combat)(?(attack)| and how those creatures block)")
def r_choose(m, c, p):
    rule = "attacks_chosen_by_you" if m["attack"] else "blocks_chosen_by_you"
    return rules_for([("each_player", [rule], None)], until=WHILE[m["time"].lower()])


# ---- Players that are attacked in this combat ----

@phrases.NUMBERS.append
def attacked(t, c):
    return {"count_sel": "attacked_players"} if re.fullmatch(r"(?:players?|opponents) being attacked", t) else None


@when(r"one or more players being attacked are poisoned")
def c_attacked_poisoned(m, c):
    return {"any_player": ["attacked_players", {"at_least": [{"poison_of": "that_player"}, 1]}]}


# ---- "Permanents enter tapped this turn" ----

@fx.rule(r"(?P<what>[^,]+?) enter tapped (?P<time>this turn|until end of turn|until your next turn)")
def r_enter_tapped(m, c, p):
    f = exact_noun(m["what"].lower(), c=c)
    return [{"modify": {"what": {"each": f}, "gives": [{"enters_with": {"tapped": True}}], "until": WHILE[m["time"].lower()]}}]


# ---- "As ~ enters, it becomes your choice of a 3/3 creature or ..." ----

SHAPE = re.compile(r"(?:an? )?(\d+)/(\d+)(?: (?P<types>[A-Za-z ]+?))?(?: with (?P<has>[a-z, ]+))?")


def shape(t, card_types, also):
    """What it is then, as copiable modifications."""
    m = SHAPE.fullmatch(t) or fail("shape", t)
    out = [{"set_pt": [int(m[1]), int(m[2])]}]
    for w in (m["types"] or "").split():
        if w.lower() not in card_types:
            if not (also and w[0].isupper()):
                fail("shape", t)
            out.append({"add_subtype": w})
    for k in re.split(r", | and ", m["has"]) if m["has"] else ():
        out.append({"add_keyword": tokens.keyword(k)})
    return out


def shapes(d, t):
    also = t.endswith(" in addition to its other types")
    t = t.removesuffix(" in addition to its other types")
    parts = [x for x in re.split(r", or |, | or (?=\d|an? \d)", t) if x]
    return parts, [shape(x, d["types"], also) for x in parts]


@itself.rule(r"as ~ enters(?P<up> or is turned face up)?, it becomes your choice of (?P<all>.+)")
def as_your_choice(conv, m, d, c):
    names, all_ = shapes(d, m["all"])
    names = [re.match(r"(?:an? )?(\d+/\d+)", x)[1] for x in names]
    do = [{"choose": {"what": {"word": names}}}]
    do += [{"if": {"is": {"chose": n}, "then": [{"set_copiable": s}]}} for n, s in zip(names, all_)]
    itself.add(d, {"as_enters": do})
    if m["up"]:
        itself.add(d, {"as_turned_face_up": do})


@itself.rule(r"as ~ enters, flip a coin\. if the coin comes up heads, ~ enters as (?P<heads>an? .+?)\. if it comes up tails, ~ enters as (?P<tails>an? .+)")
def as_the_coin_says(conv, m, d, c):
    heads, tails = (shapes(d, m[k])[1][0] for k in ("heads", "tails"))
    itself.add(d, {"as_enters": [{"flip_coins": {"uncalled": True, "win": [{"set_copiable": heads}], "lose": [{"set_copiable": tails}]}}]})
