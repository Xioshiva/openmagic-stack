"""Conditions about what happened this turn, last turn or this game."""
import re

import words
from conditions import PLAYER, QUANTITY, THING, about, at_least, both, compare, condition, none, plus, players, quantity, rule
from phrases import KIND, N, fail, happened, known, total
from words import PERMANENT_TYPES, all_of, any_of, counter_kind, exact_noun, number


def often(t, q):
    return compare(happened(t), *quantity(q))


@rule(QUANTITY + r"(.+?) (died|entered|entered the battlefield|left the battlefield|attacked|(?:was|were) put into (?:a graveyard|graveyards) from the battlefield)"
      r"( under your control)? this turn")
def c_happened(m, c):
    if "spell" in m[2]:
        fail("condition", m[0])
    if m["q"] == "another" and c.it != "this" and m[3] == "died" and len(c.targets) == 1:
        # "Destroy target creature. If another creature died this turn, ..."
        f = all_of([exact_noun(m[2].replace("you controlled", "you control"), c=c), none({"is": {"target": 0}})])
        return at_least(happened({"dies": f}), 1)
    f = exact_noun(("another " if m["q"] == "another" else "") + m[2].replace("you controlled", "you control"), c=c)
    if m[4]:
        f = all_of([f, {"controller": "you"}])
    name = {"died": "dies", "attacked": "attacks", "left the battlefield": "leaves"}.get(m[3], "enters" if "entered" in m[3] else "dies")
    if "other" in str(f) and name in ("dies", "leaves") and c.it != "this":
        fail("condition", m[0])
    return often({name: f}, m["q"])


@rule(r"no spells were cast this turn")
def c_no_spells(m, c):
    return none(at_least(happened({"casts_spell": {"who": "any"}}), 1))


@rule(r"(you|that player) (?:haven't|hasn't|didn't) cast an? (.*?spell)( from your hand)? this turn")
def c_did_not_cast(m, c):
    f = [exact_noun(m[2], "stack", c=c)] + ([{"cast_from": ["hand"]}] if m[3] else [])
    w = {"what": all_of(f)} if f != ["any"] else {}
    if m[1] == "you":
        return none(at_least(happened({"casts_spell": w}), 1))
    who = c.they or fail("player", m[0])
    return none(at_least({"happened_to": {"what": {"casts_spell": {"who": "any", **w}}, "who": who}}, 1))


@rule(r"you haven't played a land this turn|you didn't play a land this turn")
def c_no_land(m, c):
    return none(at_least(happened({"plays_land": {}}), 1))


@rule(r"(.+) this (combat)|(you(?:'ve| have) been attacked) this step")
def c_this_combat(m, c):
    if m[3]:
        return {"this_step": at_least(happened({"attacks_player": {"what": "any", "whom": "you"}}), 1)}
    return {"this_combat": condition(m[1] + " this turn", c)}


@rule(r"(" + N + r") or more damage was dealt to (it|~) this turn")
def c_hurt(m, c):
    if known(m[2], c) != "this":
        fail("condition", m[0])
    return at_least(total({"is_dealt_damage": "this"}), number(m[1]))


@rule(THING + r" (?:was|has been|(wasn't)) dealt (noncombat |combat )?damage this turn")
def c_was_dealt(m, c):
    how = m[3] and m[3].strip()
    f = {"deals_damage": {"source": "any", "to": "anything", how + "_only": True}} if how else {"is_dealt_damage": "any"}
    if how:
        fail("condition", m[0])
    r = {"matches": [about(m, c), {"this_turn": f}]}
    return none(r) if m[2] else r


@rule(r"an? (.+?) entered(?: the battlefield)? under an opponent's control this turn")
def c_they_got(m, c):
    return at_least(happened({"enters": all_of([exact_noun(m[1], c=c), {"controller": "opponent"}])}), 1)


@rule(r"an opponent had " + QUANTITY + r"cards put into their graveyard from anywhere this turn")
def c_they_buried(m, c):
    f = {"all": [{"not": "token"}, {"owned_by": "that_player"}]}
    return {"any_player": ["each_opponent", often({"moves": {"what": f, "to": "graveyard"}}, m["q"])]}


@rule(r"you had " + QUANTITY + r"(.+?) enter(?: the battlefield)? under your control this turn")
def c_had_enter(m, c):
    f = exact_noun(("another " if m["q"] == "another" else "") + m[2], c=c)
    return often({"enters": all_of([f, {"controller": "you"}])}, m["q"])


@rule(r"(?:you attacked|you(?:'ve| have) attacked)(?: with " + QUANTITY + r"(.+?))? this turn|you (didn't attack|haven't attacked)(?: with a creature)? this turn")
def c_attacked(m, c):
    if m["q"]:
        # A creature that attacked twice is still one creature.
        who = {"attacks": all_of([exact_noun(m[2], c=c), {"controller": "you"}])}
        return often(who, m["q"]) if m["q"] == "another" else compare({"objects_of": who}, *quantity(m["q"]))
    r = at_least(happened({"attack_with": {}}), 1)
    return none(r) if m[3] else r


EACH = {"opponent": "each_opponent", "any": "each_player", "you": "you"}


def by_one(who, trigger, q, added=False):
    """Whether one of these players did it that often, or that much of it."""
    what = {"happened_to": {"what": trigger, "who": "that_player" if who != "you" else "you", **({"total": True} if added else {})}}
    r = compare(what, *q)
    return r if who == "you" else {"any_player": [EACH[who], r]}


WHO = {"you": "you", "an opponent": "opponent", "one of your opponents": "opponent", "a player": "any", "your team": "you"}


@rule(r"(you|an opponent|a player)(?:'ve|'s| have| has)? (?:cast|(haven't cast|didn't cast|hasn't cast)) (?:both )?" + QUANTITY + r"(.*?spells?) this turn")
def c_cast_this_turn(m, c):
    who = WHO[m[1]]
    q = quantity(m["q"])
    other = m["q"] == "another"
    if " and " in m[4]:
        fail("condition", m[0])
    if other and not c.spell and not c.about_spell:
        if c.it != "this" or m[2] or m[1] != "you":
            fail("condition", m[0])
        # "~ enters with two counters unless you've cast another red spell this turn": it may have been cast itself.
        f = exact_noun(m[4], "stack", c=c)
        so_far = happened({"casts_spell": {"what": f} if f != "any" else {}})
        return {"any_of": [at_least(so_far, 2), {"all": [at_least(so_far, 1), none("was_cast")]}]}
    if who != "you" and q != (">=", 1):
        if m[2] or m[4] not in ("spell", "spells") or other:
            fail("condition", m[0])
        return by_one(who, {"casts_spell": {"who": who}}, q)
    if other and not c.spell:
        # "Whenever you cast a spell, if you've cast another red spell this turn"
        f = all_of([exact_noun(m[4], "stack", c=c), none({"is": "that"})])
        return at_least(happened({"casts_spell": {"what": f}}), 1)
    f = all_of([exact_noun(m[4], "stack", c=c)] + (["other"] if other else []))
    w = {"who": who} if who != "you" else {}
    if f != "any":
        w["what"] = f
    r = compare(happened({"casts_spell": w}), *q)
    return none(r) if m[2] else r


@rule(r"(you|your team|an opponent|a player)(?:'ve| has| have)? (gained|lost|gained or lost|gained and lost) (?:(" + N + r") or more )?life this turn")
def c_life_changed(m, c):
    who, names = WHO[m[1]], [{"gained": "gains_life", "lost": "loses_life"}[w] for w in re.split(" or | and ", m[2])]
    if len(names) > 1 and (m[3] or who != "you"):
        fail("condition", m[0])
    if who != "you":
        n = number(m[3] or "one")
        return by_one(who, {names[0]: who}, (">=", n), True) if n > 1 else at_least(happened({names[0]: who}), 1)
    cs = [at_least(total({n: "you"}), number(m[3] or "one")) for n in names]
    return cs[0] if len(cs) == 1 else {"all" if "and" in m[2] else "any_of": cs}


@rule(r"you didn't (gain|lose) life this turn")
def c_life_kept(m, c):
    return none(at_least(happened({m[1] + "s_life": "you"}), 1))


@rule(r"(an opponent|you|a player) (?:was|were|has been|have been) dealt (?:(" + N + r") or more )?(combat |noncombat )?damage(?: by (an? .+?))? this turn")
def c_was_hit(m, c):
    by = exact_noun(m[4], c=c) if m[4] else "any"
    w = {"source": by, "to": {"an opponent": "opponent", "you": "you", "a player": "player"}[m[1]]}
    if m[3]:
        w[m[3].strip() + "_only"] = True
    if m[2]:
        return by_one(WHO[m[1]], {"deals_damage": w}, (">=", number(m[2])), True)
    return at_least(happened({"deals_damage": w}), 1)


@rule(r"(you|an opponent|a player)(?:'ve| have| has)? (drew|drawn|discarded) " + QUANTITY + r"cards? this turn")
def c_drew(m, c):
    t, q = "discards" if m[2] == "discarded" else "draws", quantity(m["q"])
    if m[1] == "you" or q == (">=", 1):
        return compare(happened({t: WHO[m[1]]}), *q)
    return by_one(WHO[m[1]], {t: WHO[m[1]]}, q)


@rule(r"you created " + QUANTITY + r"(.*?tokens?) this turn")
def c_created(m, c):
    f = exact_noun(m[2], c=c)
    return often({"creates": {} if f == "token" else {"what": f}}, m["q"])


@rule(r"(?:you(?:'ve)? put " + QUANTITY + r"(?:" + KIND + r" )?counters? on (.+)|" + QUANTITY.replace("<q>", "<p>") + r"(?:" + KIND
      + r" )?counters? (?:was|were) put on (.+)) this turn")
def c_countered(m, c):
    q, kind, on = (m["q"], m[2], m[3]) if m["q"] else (m["p"], m[5], m[6])
    if quantity(q) != (">=", 1):
        fail("condition", m[0])
    f = "this" if on == "~" else exact_noun(on, c=c)
    w = {"what": f, **({"kind": counter_kind(kind, m[0])} if kind else {}), **({"by": "you"} if m["q"] else {})}
    return at_least(happened({"gets_counters": w}), 1)


@rule(r"(you've cast " + N + r" or more instant) and (sorcery spells this turn)")
def c_cast_kinds(m, c):
    return condition(f"{m[1]} and/or {m[2]}", c)


@rule(r"you've cast both (an? .+? spell) and (an? .+? spell) this turn")
def c_cast_both(m, c):
    return both(*(at_least(happened({"casts_spell": {"what": exact_noun(re.sub("^an? ", "", x), "stack", c=c)}}), 1) for x in m.groups()))


@rule(r"(?:~ is the first spell you've cast|you've cast another spell named (~)) this game")
def c_this_game(m, c):
    if not c.spell:
        fail("condition", m[0])
    if m[1]:
        # This one was cast, too.
        return at_least({"cast_this_game": words.SELF}, 2)
    return compare({"cast_this_game": None}, "<=", 1)


@rule(r"(?:~|(that creature|it)) dealt damage to (it|that creature) this turn")
def c_hit_it(m, c):
    if m[1]:
        fail("condition", m[0])
    return {"matches": [known(m[2], c), {"this_turn": {"deals_damage": {"source": "this", "to": "creature"}}}]}


@rule(r"(?:" + THING + r"|(an? .+?)) (?:was|has been) dealt excess (noncombat )?damage this turn")
def c_excess(m, c):
    more = {"noncombat_only": True} if m[3] else {}
    if m["it"]:
        return {"matches": [about(m, c), {"this_turn": {"is_dealt_excess": {"what": "any", **more}}}]}
    f = exact_noun(re.sub("^an? ", "", m[2]).replace(" controlled", " controls"), c=c)
    return at_least(happened({"is_dealt_excess": {"what": f, **more}}), 1)


@rule(r"it(?:'s| is) the (first|second|third) time (?:that|this|the|enchanted|equipped) (?:creature|permanent|~) has become (tapped|untapped) this turn")
def c_nth_time(m, c):
    of = c.event if c.event in ("that", "host") else fail("condition", m[0])
    return compare(happened({"becomes_" + m[2]: {"is": of}}), "==", {"first": 1, "second": 2, "third": 3}[m[1]])


@rule(r"you attacked with creatures with total power (" + N + r") or greater this combat")
def c_pack(m, c):
    return at_least("attack_power", number(m[1]))


@rule(r"(that player|an opponent) had " + QUANTITY + r"(.+?) enter(?: the battlefield)? under their control this turn")
def c_they_had_enter(m, c):
    other = m["q"] == "another"
    who = "that_player" if m[1][0] == "a" else c.they or fail("player", m[0])
    f = all_of([exact_noun(m[3], c=c), {"controlled_by": who}] + ([none({"is": "that"})] if other else []))
    if other and (c.event != "that" or m[1][0] == "a"):
        fail("condition", m[0])
    r = often({"enters": f}, m["q"])
    return {"any_player": ["each_opponent", r]} if m[1][0] == "a" else r


@rule(r"(that player|a player|an opponent) attacked you during (?:their|that player's) last turn")
def c_attacked_you(m, c):
    s = "that_player" if m[1][0] == "a" else c.they or fail("player", m[0])
    r = {"last_turn": {"of": s, "is": at_least(happened({"attacks_player": {"what": {"controlled_by": s}, "whom": "you"}}), 1)}}
    return {"any_player": ["each_opponent", r]} if m[1][0] == "a" else r


@rule(r"(it|~) attacked during your last turn")
def c_attacked_before(m, c):
    if known(m[1], c) != "this":
        fail("condition", m[0])
    return {"last_turn": {"of": "you", "is": at_least(happened({"attacks": "this"}), 1)}}


@rule(r"(.+) last turn")
def c_last_turn(m, c):
    # It changes its identity on the way, so "that creature" or "~" are not the same any more.
    r = condition(m[1] + " this turn", c)
    if any(w in str(r) for w in ("'that'", "'this'", "target", "counters_on")):
        fail("condition", m[0])
    return {"last_turn": {"is": r}}


@rule(r"a nonland permanent left the battlefield this turn or a spell was warped this turn")
def c_void(m, c):
    return {"any_of": [at_least(happened({"leaves": none({"type": "land"})}), 1),
                       at_least(happened({"casts_spell": {"who": "any", "what": {"cast_as": "warp"}}}), 1)]}


@rule(r"~ or another (.+?) entered(?: the battlefield)? under your control this turn")
def c_this_or_another(m, c):
    return at_least(happened({"enters": {"any_of": ["this", all_of([exact_noun(m[1], c=c), {"controller": "you"}])]}}), 1)


@rule(r"you(?:'ve| have)? sacrificed " + QUANTITY + r"(.+?) this turn")
def c_sacrificed(m, c):
    f = exact_noun(m[2], c=c)
    return often({"sacrifices": {"what": f} if f != "any" else {}}, m["q"])


@rule(r"an opponent searched their library this turn")
def c_they_searched(m, c):
    return at_least(happened({"searches_library": "opponent"}), 1)


@rule(r"you(?:'ve| have)? (committed a crime|surveilled|scried|scried or surveilled|descended|played a land) this turn")
def c_did(m, c):
    if " or " in m[1]:
        return {"any_of": [at_least(happened({x: "you"}), 1) for x in ("scries", "surveils")]}
    t = {"committed a crime": {"commits_crime": "you"}, "surveilled": {"surveils": "you"}, "scried": {"scries": "you"}, "played a land": {"plays_land": {}},
         "descended": {"moves": {"what": {"all": [PERMANENT_TYPES, {"not": "token"}, {"owner": "you"}]}, "to": "graveyard"}}}[m[1]]
    return at_least(happened(t), 1)


@rule(QUANTITY + r"(.*?cards?) (left your graveyard|(?:was|were) put into your graveyard(?: from anywhere)?) this turn")
def c_graveyard_moved(m, c):
    f = all_of([exact_noun(m[2], "graveyard", c=c), {"not": "token"}, {"owner": "you"}])
    return often({"moves": {"what": f, **({"from": "graveyard"} if "left" in m[3] else {"to": "graveyard"})}}, m["q"])


@rule(QUANTITY + r"cards were put into your graveyard from anywhere other than the battlefield this turn")
def c_buried_elsewhere(m, c):
    f = all_of([{"not": "token"}, {"owner": "you"}])
    return often({"moves": {"what": f, "from": ["library", "hand", "stack", "exile", "command"], "to": "graveyard"}}, m["q"])


@rule(QUANTITY + r"(.+?) (?:was|were) put into (your hand|your graveyard|exile) from (the battlefield|anywhere) this turn|"
      + QUANTITY.replace("<q>", "<p>") + r"(cards?) were put into exile this turn")
def c_put_there(m, c):
    if m["p"]:
        return often({"moves": {"what": none("token"), "to": "exile"}}, m["p"])
    f = all_of([exact_noun(m[2], c=c)] + ([{"owner": "you"}] if "your" in m[3] else []))
    if m[4] == "anywhere":
        fail("condition", m[0])
    return often({"moves": {"what": f, "from": "battlefield", "to": m[3].split()[-1]}}, m["q"])


@rule(QUANTITY + r"(.+?) (?:is|are) (attacking (?:you|one of your opponents|an opponent|that player)(?: or (?:a )?planeswalkers? (?:you|they) controls?)?)")
def c_attacking(m, c):
    f = exact_noun(("another " if m["q"] == "another" else "") + m[2] + " " + m[3], c=c)
    return compare({"count": f}, *quantity(m["q"]))


DID = {"attacked": {"attacks": "this"}, "blocked": {"blocks": "this"}, "attack": {"attacks": "this"}, "block": {"blocks": "this"},
       "entered": {"enters": "this"}, "entered the battlefield": {"enters": "this"}, "enter the battlefield": {"enters": "this"},
       "was blocked": {"becomes_blocked": "this"}, "was dealt damage": {"is_dealt_damage": "this"}, "dealt damage to an opponent": {"deals_damage": {"source": "this", "to": "opponent"}},
       "dealt combat damage to a player": {"deals_damage": {"source": "this", "to": "player", "combat_only": True}},
       "deal damage to an opponent": {"deals_damage": {"source": "this", "to": "opponent"}}}


@rule(r"(?:~|it) (didn't )?(.+?)(?: or (attacked|blocked|block))? this turn")
def c_this_did(m, c):
    if m[0].startswith("it") and c.it != "this" or m[2] not in DID or m[2] == "attack" and not m[1]:
        fail("condition", m[0])
    cs = [at_least(happened(DID[w]), 1) for w in (m[2], m[3]) if w]
    r = cs[0] if len(cs) == 1 else {"any_of": cs}
    return none(r) if m[1] else r


@rule(r"it(?:'s| is) the (first|second|third|fourth|fifth) time")
def c_resolved(m, c):
    """After "if this is the first time this ability has resolved this turn"."""
    if '"resolves"' not in str(c.acts).replace("'", '"'):
        fail("condition", m[0])
    return condition(m[0] + " this ability has resolved this turn", c)


@rule(r"it entered this turn")
def c_it_entered(m, c):
    return {"matches": [known("it", c), {"this_turn": {"enters": "any"}}]}
