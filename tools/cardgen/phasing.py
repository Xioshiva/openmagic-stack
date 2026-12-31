"""Phasing (rule 702.26): "phases out", "can't phase in"."""
import re

import effects as fx
import phrases
import statics
import triggers
from effects import rule
from phrases import fail, objects
from words import exact_noun

TILL = r"( until ~ leaves the battlefield)?"


def gone(s, c, m=None):
    e = {"what": s}
    if m:
        e["until_this_leaves"] = True
    # Nothing finds them any more, but the next words can be about them.
    c.it, c.last, c.moved = "last", "phased", None
    return [{"phase_out": e}]


@rule(r"~ and that creature phase out")
def r_fight(m, c, p):
    if c.event != "that" or c.it not in ("this", "that"):
        fail("unclear", m[0])
    return gone({"together": ["this", "that"]}, c)


@rule(r"(~|it) and ((?:up to one )?(?:other )?target creature(?: you control)?) phase out")
def r_both(m, c, p):
    first = objects(m[1], c)
    return gone({"together": [first, objects(m[2], c)]}, c)


@rule(r"(?:you may )?have any number of them phase out")
def r_some(m, c, p):
    s = objects("them", c)
    return [{"pick": {"from": s, "any_number": True}}] + gone("picked", c)


@rule(r"(?!you may |~ and |simultaneously)(.+?) phases? out" + TILL)
def r_phase_out(m, c, p):
    if re.search(r"^(?:if|when|then)\b|, | and until ", re.sub(r"^target \w+, \w+, or (?=\w+$)", "", m[1], flags=re.I), re.I):
        fail("effect", m[0])
    return gone(objects(m[1], c), c, m[2])


@rule(r"simultaneously, all phased-out creatures phase in and all creatures with phasing phase out")
def r_tide(m, c, p):
    what = {"each": {"all": [{"type": "creature"}, {"has_keyword": "phasing"}]}}
    return [{"phase_out": {"what": what, "back": {"type": "creature"}}}]


@rule(r"(?:up to (?:one|two|three) )?(?:other )?target (.+?) phase out at the beginning of the next end step")
def r_phase_out_later(m, c, p):
    s = objects(m[0][:-len(" phase out at the beginning of the next end step")], c)
    return [{"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": gone(s, c)}}]


@fx.SENTENCES.append
def exiled(t, c, p, before):
    """ "Target creature phases out. If that permanent is black, exile it instead." """
    m = re.fullmatch(r"if that (?:creature|permanent) is (white|blue|black|red|green), exile it instead", t, re.I)
    if not m or before != [{"phase_out": {"what": {"target": 0}}}]:
        return None
    is_ = {"matches": [{"target": 0}, exact_noun(m[1].lower() + " permanent")]}
    before[:] = [{"if": {"is": is_, "then": [{"exile": {"target": 0}}], "else": before[:]}}]
    return []


@fx.SENTENCES.append
def of_each_kind(t, c, p, before):
    """ "That player chooses artifact, creature, ... All nontoken permanents of that type phase out." """
    kinds = {"artifact": "artifact", "creature": "creature", "land": "land", "enchantment": "non-Aura enchantment"}
    if re.fullmatch(r"that player chooses artifact, creature, land, or non-aura enchantment", t, re.I) and c.they == "that_player":
        return [{"choose": {"who": "that_player", "what": {"word": list(kinds)}}}]
    if re.fullmatch(r"all nontoken permanents of that type phase out", t, re.I) and before and "word" in str(before[-1].get("choose")):
        each = lambda k: exact_noun("nontoken " + k.lower())
        return [{"if": {"is": {"chose": k}, "then": [{"phase_out": {"what": {"each": each(v)}}}]}} for k, v in kinds.items()]
    return None


@fx.SENTENCES.append
def tapped(t, c, p, before):
    """ "Tap that creature as it phases in this way." """
    if not re.fullmatch(r"tap that creature as it phases in this way", t, re.I):
        return None
    if not before or not before[-1].get("phase_out", {}).get("until_this_leaves"):
        fail("effect", t)
    before[-1]["phase_out"]["tapped"] = True
    return []


@phrases.NUMBERS.append
def phased(t, c):
    if re.fullmatch(r"(?:the number of )?(?:creatures?|permanents?) that phased out this way", t) and c.last == "phased":
        return {"count_sel": "last"}
    return None


STAYS = {"for as long as you control ~": {"while_this": {"controller": "you"}},
         "for as long as you control this saga": {"while_this": {"controller": "you"}},
         "until the end of your next turn": "end_of_your_next_turn"}


@rule(r"(?:(?P<first>until the end of your next turn), )?(?:it|they) can't phase in(?: (?P<long>.+))?")
def r_stays_away(m, c, p):
    until = STAYS.get((m["first"] or m["long"] or "").lower())
    if not until or c.last != "phased":
        fail("effect", m[0])
    return [{"modify": {"what": "last", "gives": [{"rule": "cant_phase_in"}], "until": until}}]


@statics.rule(r"permanents can't phase in")
def s_nothing_comes_back(m, c, p):
    return [{"rules_for": {"who": "each_player", "rules": ["cant_phase_in"]}}]


@triggers.rule(r"~ phases out or leaves the battlefield")
def e_phases_or_leaves(m):
    return triggers.event({"any_of": [{"does": {"what": "this", "word": "phases out"}}, {"leaves": "this"}]}, {"it": "this"})


@triggers.rule(r"(~|(?:~ or )?another .+?|~ or another .+?|an? .+?|one or more (?:other )?.+?) phases? (in|out)")
def e_phases(m):
    many = m[1].startswith("one or more ")
    what = exact_noun(re.sub(r"^(?:one or more|an?) |^~ or ", "", m[1])) if m[1] != "~" else "this"
    if m[1].startswith("~ or"):
        what = {"any_of": ["this", what]}
    more = {"one_or_more": True} if many else {}
    return triggers.event({"does": {"what": what, "word": "phases " + m[2]}}, {"it": "this" if m[1] == "~" else "that"}, **more)
