"""Cards that do something from the opening hand, before the first turn."""
import effects as fx
import itself
from phrases import fail
from words import KIND, counter_kind

FIRST = {"the first upkeep": {"step_begins": {"step": "upkeep", "whose": "any"}},
         "your first upkeep": {"step_begins": {"step": "upkeep"}},
         "your first main phase of the game": {"step_begins": {"step": "precombat_main"}}}


def adds(d, do, **more):
    itself.add(d, {"opening_hand": {**more, "do": do}})


@itself.rule(r"if (?:~|this card) is in your opening hand(?P<second> and you're not the starting player)?, you may begin the game with (?:~|it|him|her|them) "
             r"on the battlefield(?: with an? " + KIND + r" counter on it)?(?:\. if you do, (?P<then>exile a card from your hand))?")
def i_begins(conv, m, d, c):
    e, more = {"what": "this"}, {}
    kind = m.group(2)
    if kind:
        e["counters"] = [[counter_kind(kind, m[0]), 1]]
    if m["second"]:
        more["if"] = {"not": "starting_player"}
    do = [{"put_onto_battlefield": e}]
    if m["then"]:
        do += fx.body(m["then"], c, conv.quoted)
    adds(d, do, **more)


@itself.rule(r"you may reveal (?:~|this card) from your opening hand\. if you do, (?:at the beginning of (?P<when>[^,]+), (?P<do>.+)"
             r"|(?P<do2>[^,.]+) at the beginning of (?P<when2>[^,.]+)|when each opponent casts their first spell of the game, (?P<first>[^.]+))")
def i_reveals(conv, m, d, c):
    if m["first"]:
        c = conv.ctx(it="that", they="that_player", about_spell=True)
        when = {"casts_spell": {"who": "any", "what": {"controlled_by": "that_player"}}}
    else:
        when = FIRST.get((m["when"] or m["when2"]).lower()) or fail("opening hand", m[0])
    do = fx.body(m["do"] or m["do2"] or m["first"], c, conv.quoted)
    if c.targets:
        fail("opening hand", m[0])
    e = {"later": {"when": when, "do": do}}
    adds(d, [{"reveal": "this"}, {"for_each": {"of": "each_opponent", "do": [e]}} if m["first"] else e])
