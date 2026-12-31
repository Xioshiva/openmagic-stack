"""What some players or permanents can't do or get for a while, costs of special
actions, and the words of a few cards that need rules of their own."""
import re

import casting
import costs
import effects as fx
import itself
import phrases
import players
import statics
from conditions import condition, rule
from phrases import counter_kind, fail
from words import all_of, exact_noun

NEXT = r"(each opponent|that player|target opponent|target player) (can't .+) during (?:that player's|their) next turn"


@fx.rule(NEXT)
def r_next_turn(m, c, p):
    """ "Each opponent can't cast instant or sorcery spells during that player's next turn." """
    who = phrases.player(m[1], c)
    they, c.they = c.they, "that_player"
    if re.fullmatch(r"can't attack you or permanents you control", m[2], re.I):
        found = [("you", [{"cant_be_attacked": {"by": {"controlled_by": "that_player"}, "planeswalkers": True, "battles": True}}], None)]
    else:
        found = players.read("that player " + m[2], c)
    c.they = they
    if any(cond for _, _, cond in found):
        fail("rule for a player", m[0])
    do = [{"rules_for": {**({} if w == "you" else {"who": w}), "rules": r, "until": {"next_turn_of": "that_player"}}} for w, r, _ in found]
    return [{"for_each": {"of": who, "do": do}}]


@fx.rule(r"during any turn you (attacked with .+?|put a lore counter on ~), (you may (?:play|cast) (?:that card|those cards|it|them))((?:,? and) you may spend .+)?")
def r_during_any_turn(m, c, p):
    """ "During any turn you attacked with a token, you may play that card." """
    remains = "they remain" if re.search(r"(those cards|them)$", m[2], re.I) else "it remains"
    out = casting.allowed(f"{m[2]} for as long as {remains} exiled{m[3] or ''}", c, p, [])
    if not out or len(out) != 1 or "may_play" not in out[0]:
        fail("may play", m[0])
    it, c.it = c.it, "this"
    out[0]["may_play"]["if"] = condition(f"you {m[1]} this turn", c)
    c.it = it
    return out


@rule(r"you put an? ([a-z]+) counter on ~ this turn")
def c_put_counter(m, c):
    return {"at_least": [{"happened": {"gets_counters": {"what": "this", "kind": counter_kind(m[1], m[0]), "by": "you"}}}, 1]}


@rule(r"your life total is less than or equal to half your starting life total")
def c_half_the_start(m, c):
    return {"at_least": ["starting_life", {"times": [2, {"life_of": "you"}]}]}


# ---- Special actions ----

@statics.rule(r"(?:plotting cards from your hand costs|(?P<unlock>unlock) costs you pay cost) \{(?P<n>\d+)\} less")
def s_special(m, c, p):
    return [{"rules_for": {"rules": [{"special_action": {"name": "unlock" if m["unlock"] else "plot", "less": int(m["n"])}}]}}]


@statics.rule(r"foretelling cards from your hand costs \{(\d+)\} less(?P<any> and can be done on any player's turn)?")
def s_foretelling(m, c, p):
    return [{"rules_for": {"rules": [{"special_action": {"name": "foretell", "less": int(m[1]), **({"any_turn": True} if m["any"] else {})}}]}}]


# ---- Counters that nobody can put there ----

@statics.rule(r"(.+?) can't have (?:(\S+) )?counters put on (?:it|them)")
def s_no_counters(m, c, p):
    on = {"~": "this", "enchanted creature": "host", "equipped creature": "host"}.get(m[1].lower()) or exact_noun(m[1].lower(), c=c)
    kind = {"kind": counter_kind(m[2], m[0])} if m[2] else {}
    return [{"change_counters": {"on": on, **kind, "times": 0}}]


@statics.rule(r"counters can't be put on (.+)")
def s_nowhere(m, c, p):
    return [{"change_counters": {"on": exact_noun(m[1].lower().replace(", or ", " or ").replace(", ", " or "), c=c), "times": 0}}]


@statics.rule(r"you can't get (poison|rad|energy|experience) counters")
def s_not_you(m, c, p):
    return [{"change_player_counters": {"who": "you", "kind": m[1].lower(), "times": 0}}]


@statics.rule(r"stun counters can't be removed from (.+)")
def s_stays_stunned(m, c, p):
    return [{"static": {"affects": exact_noun(m[1].lower(), c=c), "gives": [{"rule": "keeps_stun_counters"}]}}]


@statics.rule(r"damage isn't removed from (~|.+?) during cleanup steps")
def s_keeps_damage(m, c, p):
    f = "this" if m[1] == "~" else exact_noun(m[1].lower(), c=c)
    return [{"static": {"affects": f, "gives": [{"rule": "keeps_damage"}]}}]


# ---- Face-down permanents ----

@statics.rule(r"(?:as long as enchanted creature is face down, it|(?P<what>.+?)) can't be turned face up(?P<when> during your turn)?")
def s_stays_down(m, c, p):
    if m["what"] and m["what"].lower() == "it" and c.it != "host":
        fail("it", m[0])
    f = "host" if not m["what"] or m["what"].lower() == "it" else all_of([exact_noun(m["what"].lower(), c=c), "face_down"])
    more = {"if": "your_turn"} if m["when"] else {}
    return [{"static": {"affects": f, "gives": [{"rule": "cant_be_turned_face_up"}], **more}}]


@statics.rule(r"as ~ is turned face up, (.+)")
def s_as_it_turns(m, c, p):
    c.it = "this"
    return [{"as_turned_face_up": fx.body(m[1], c, p)}]


@fx.rule(r"it can't have counters put on it for as long as ~ remains on the battlefield")
def r_no_counters(m, c, p):
    never = {"change_counters": {"on": "this", "times": 0}}
    return [{"modify": {"what": phrases.known("it", c), "gives": [{"add_ability": never}], "until": {"while_this": "any"}}}]


@fx.rule(r"that player can't get counters for as long as ~ remains on the battlefield")
def r_player_no_counters(m, c, p):
    return [{"rules_for": {"who": phrases.player("that player", c), "rules": ["cant_get_counters"], "until": {"while_this": "any"}}}]


@itself.rule(r"as ~ enters or is turned face up, (put .+ counters on it(?:, where X is .+)?)")
def as_it_comes(conv, m, d, c):
    """ "As ~ enters or is turned face up, put X +1/+1 counters on it, where X is ..." """
    c.it = "this"
    out = fx.body(m[1], c, conv.quoted)
    if len(out) != 1 or out[0].get("put_counters", {}).get("on") != "this":
        fail("as it enters", m[0])
    e = out[0]["put_counters"]
    itself.add(d, {"as_enters": [{"enter": {"counters": [[e["kind"], e.get("count", 1)]]}}]}, {"as_turned_face_up": out})


@costs.part(r"add ((?:\{[WUBRGC]\})+)")
def c_add_mana(m, c):
    """ "Cumulative upkeep—Add {R}." """
    return {"do": [{"add_mana": {"mana": [m[1].upper()]}}]}


@fx.rule(r"that spell deals damage to (.+?) equal to (.+)")
def r_that_spell(m, c, p):
    """ "Whenever you cast an instant spell, that spell deals damage to each opponent equal to ..." """
    if c.event != "that" or not c.about_spell:
        fail("that spell", m[0])
    out = fx.body(f"~ deals damage to {m[1]} equal to {m[2]}", c, p)
    if len(out) != 1 or "damage" not in out[0] or "from" in out[0]["damage"]:
        fail("that spell", m[0])
    out[0]["damage"]["from"] = "that"
    return out


@rule(r"you attacked with ~ this turn")
def c_attacked_with_this(m, c):
    return {"at_least": [{"objects_of": {"attacks": "this"}}, 1]}
