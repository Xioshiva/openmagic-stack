"""Conspiracies (rule 315), which act from the command zone, and what they change
about how the game starts."""
import re

import conditions
import costs
import effects as fx
import itself
import words
from copying import aim
from phrases import N, fail, known
from words import number

BASIC = {"all": [{"supertype": "basic"}, {"type": "land"}]}
BASICS = ["Plains", "Island", "Swamp", "Mountain", "Forest"]


def topics(text):
    """An agenda is about a name, see `chosen.topics`."""
    return {"name"} if re.search(r"^(?:Hidden|Double) agenda\b", text, re.M) else set()


def tidy(t):
    """The same in the words that other rules know."""
    t = t.replace("If multiple players would be the starting player, one of those players is chosen at random.", "")
    t = t.replace("Before drawing your opening hand, choose 1, 2, or 3.", "As ~ enters, choose a number between 1 and 3.")
    return t.replace("with one of the chosen names", "with the chosen name")


words.SUFFIXES.append((re.compile(r"with the other chosen name"), lambda m, c: words.all_of([{"chosen": "name"}, {"not": {"shares": {"what": "name", "with": "that"}}}])))


def begins(d, **fields):
    d.setdefault("beginning", {}).update(fields)


@itself.rule(r"your minimum deck size is reduced by (" + N + ")")
def i_smaller(conv, m, d, c):
    begins(d, smaller_deck=number(m[1]))


@itself.rule(r"draw an additional hand of seven cards as the game begins\. before taking mulligans, shuffle all but one of your hands into your library")
def i_more_hands(conv, m, d, c):
    begins(d, more_hands=1)


@itself.rule(r"you are the starting player")
def i_starts(conv, m, d, c):
    begins(d, starts=True)


@itself.rule(r"your starting deck can't have basic land cards and your starting hand size is (" + N + ")")
def i_realm(conv, m, d, c):
    begins(d, deck={"every": {"not": BASIC}}, hand=number(m[1]))


@itself.rule(r"(exile a card from your hand): this turn, you may play basic lands from outside the game")
def i_lands(conv, m, d, c):
    """In a draft there are as many as somebody needs."""
    begins(d, endless=BASICS)
    may = {"rules_for": {"rules": [{"may_play": {"from": "outside", "what": BASIC}}], "until": "end_of_turn"}}
    itself.add(d, {"activated": {"cost": costs.parse(m[1], c), "from": "command", "do": {"effects": [may]}}})


FIRST = {"your": ("you", "you"), "the": ("any", "each_player"), "each other player's": ("opponent", "that_player")}


@itself.rule(r"at the beginning of (" + "|".join(FIRST) + r") first upkeep, (.+)")
def i_first_upkeep(conv, m, d, c):
    if "conspiracy" not in d["types"]:
        fail("first upkeep", m[0])
    whose, who = FIRST[m[1].lower()]
    c = conv.ctx(they="that_player" if whose == "opponent" else None)
    do = {"effects": fx.body(m[2], c, conv.quoted)}
    if c.targets:
        do["targets"] = c.targets
    when = {"step": "upkeep"} if whose == "you" else {"step": "upkeep", "whose": whose}
    itself.add(d, {"triggered": {"when": {"step_begins": when}, "while": {"first_upkeep": who}, "do": do}})


@conditions.rule(r"(?:it|that spell) targets (an? [^,]+)")
def c_targets(m, c):
    return {"matches": [known("it", c), {"targets": aim(m[1], c)}]}


@conditions.rule(r"every card in your card pool started the game in your library or in the command zone")
def c_pool(m, c):
    return "pool_used"
