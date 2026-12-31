"""More events for "when" and "whenever": what is caused by somebody, how many
attack whom, what leaves without dying, cards that are played, milled or
exiled."""
import re

import conditions
import triggers
from conditions import condition
from phrases import HOST, N, Ctx, fail
from triggers import AT, ORDINALS, WHO, P, about, event, plain, steps, subject
from triggers import rule
from words import Unsupported, all_of, any_of, exact_noun, number

A = r"^(?:an? |the )"
ACTIVE = {"players_who": ["each_player", {"turn_of": "whom"}]}
OPPONENTS = r"(?:one or more (?:of your )?opponents|your opponents)"
AWAY = ["hand", "library", "exile", "command"]  # everywhere but the graveyard
MORE = {"one_or_more": True}
ALL = {"one_or_more": True, "players_too": True}  # once for everybody together


def things(t):
    """ "~", "another creature", "one or more creatures": the filter, and whether
    it is about all of them together."""
    m = re.fullmatch(r"(?:(~)(?: and/or|,? and) )?one or more (.+)", t)
    if m:
        f = exact_noun(m[2])
        return (any_of(["this", f]) if m[1] else f), True
    return subject(t), False


def moved(t, w, where="battlefield", **more):
    """Something moves from the battlefield, or onto it."""
    f, group = things(t)
    w = {"moves": {"what": f, **w}}
    if group:
        return event(w, {"it": None, "amount": True}, **MORE, **more)
    a = about(f, "leaves" if where == "battlefield" else None)
    return event(w, a if f == "this" else {**a, "they": "that_player"}, **more)


def also(f, *more):
    return all_of([f, *more])


# ---- From the battlefield ----

@rule(r"(.+?) (?:dies or is|die or are|is) put into (?:a graveyard or )?(exile|the command zone)(?: from the battlefield)?")
def e_gone(m):
    dies = "die" in m[0] or "graveyard or" in m[0]
    if not dies and "from the battlefield" not in m[0]:
        fail("trigger", m[0])
    to = [*(["graveyard"] if dies else []), "command" if "command" in m[2] else "exile"]
    return moved(m[1], {"from": "battlefield", "to": to if len(to) > 1 else to[0]})


@rule(r"(.+?) (?:is|are) exiled from the battlefield")
def e_exiled(m):
    return moved(m[1], {"from": "battlefield", "to": "exile"})


@rule(r"(.+?) leaves? the battlefield without dying")
def e_alive(m):
    return moved(m[1], {"from": "battlefield", "to": AWAY})


@rule(r"(.+?) (?:is|are) returned to (your|a player's|its owner's|their owners?'s?) hands?(?: from the battlefield)?|(one or more .+?) are returned to hand")
def e_returned(m):
    t = m[1] or m[3]
    if re.search(r"\bcards?\b", t):
        fail("trigger", m[0])
    e, a = moved(t, {"from": "battlefield", "to": "hand"})
    if m[2] == "your":
        w = e["when"]["moves"]
        w["what"] = also(w["what"], {"owner": "you"})
    elif m[2] == "a player's":
        a["they"] = {"owner_of": "that"}
    return e, a


@rule(r"(.+?) (?:is|are) put into (a|your|an opponent's|its owner's) graveyards?(?: from the battlefield)?")
def e_dead(m):
    if re.search(r"\bcards?\b", m[1]) or m[1] == "~" and "from the" not in m[0]:
        fail("trigger", m[0])
    whose = {"your": [{"owner": "you"}], "an opponent's": [{"owner": "opponent"}]}.get(m[2], [])
    f = subject(m[1])
    a = about(f, "dies", they="that_player")
    if m[2] in ("an opponent's", "a"):
        a["they"] = {"owner_of": "that"} if m[2] == "an opponent's" else None
    return event({"dies": also(f, *whose)}, a)


@rule(r"~ is put into your (graveyard|hand) from your (library|graveyard)")
def e_card_moves(m):
    return event({"moves": {"what": "this", "from": m[2], "to": m[1]}}, {"it": "this"}, **{"from": m[1]})


@rule(r"(an? .+? card) is put into your graveyard from your hand or library")
def e_from_hand_or_library(m):
    f = also(exact_noun(re.sub(A, "", m[1]), "graveyard"), {"not": "token"}, {"owner": "you"})
    return event({"moves": {"what": f, "from": ["hand", "library"], "to": "graveyard"}}, {"it": "that"})


@rule(r"one or more (.*?cards) are put into graveyards from anywhere")
def e_cards_buried(m):
    f = also(exact_noun(m[1], "graveyard"), {"not": "token"})
    return event({"moves": {"what": f, "to": "graveyard"}}, {"it": None, "amount": True}, **MORE)


@rule(r"(one or more|an?) (.*?cards?) leaves? (an opponent's|a) graveyard")
def e_leaves_theirs(m):
    f = also(exact_noun(m[2], "graveyard"), {"not": "token"}, *([{"owner": "opponent"}] if "opp" in m[3] else []))
    more = MORE if m[1].startswith("one") else {}
    return event({"moves": {"what": f, "from": "graveyard"}}, {"it": None, "amount": bool(more)}, **more)


ZONES = {"your library": ("library", True), "your graveyard": ("graveyard", True), "your hand": ("hand", True), "graveyards": ("graveyard", False),
         "the battlefield": ("battlefield", False), "a graveyard": ("graveyard", False), "libraries": ("library", False)}


@rule(r"(one or more|an?) (.*?cards?) (?:is|are) put into exile(?: from (.+?))?")
def e_cards_exiled(m):
    from_, own = [], set()
    for z in re.split(r" and/or | or ", m[3]) if m[3] else []:
        zone, mine = ZONES.get(z) or fail("trigger", m[0])
        from_.append(zone)
        own.add(mine)
    if len(own) > 1:
        fail("trigger", m[0])
    f = also(exact_noun(m[2], "exile"), {"not": "token"}, *([{"owner": "you"}] if own == {True} else []))
    w = {"what": f, **({"from": from_ if len(from_) > 1 else from_[0]} if from_ else {}), "to": "exile"}
    if m[1].startswith("one"):
        return event({"moves": w}, {"it": None, "amount": True}, **MORE)
    return event({"moves": w}, {"it": "that"})


@rule(r"your commander is put into the command zone from anywhere")
def e_commander_back(m):
    return event({"moves": {"what": all_of(["commander", {"owner": "you"}]), "to": "command"}}, {"it": None})


# ---- Onto the battlefield ----

INTO = {"your graveyard": "graveyard", "a graveyard": "graveyard", "your hand": "hand", "exile": "exile",
        "anywhere other than your hand": ["library", "graveyard", "exile", "command", "stack"]}


@rule(r"(.+?) enters? (?:the battlefield )?from (your graveyard|a graveyard|your hand|exile|anywhere other than your hand)")
def e_enters_from(m):
    e, a = moved(m[1], {"from": INTO[m[2]], "to": "battlefield"}, "elsewhere")
    if m[2].startswith("your"):  # A card is put from the graveyard or hand of its owner.
        w = e["when"]["moves"]
        w["what"] = also(w["what"], {"owner": "you"})
    return e, a


@rule(r"(.+?) enters tapped")
def e_enters_tapped(m):
    f = subject(m[1])
    return event({"enters": also(f, "tapped")}, about(f, they=None if f == "this" else "that_player"))


@rule(r"(an? .+?) enters (?:the battlefield )?under (your|an opponent's) control")
def e_enters_under(m):
    f = subject(m[1])
    if "'controller'" in str(f):
        fail("trigger", m[0])
    return event({"enters": also(f, {"controller": "you" if m[2] == "your" else "opponent"})}, {"it": "that", "they": "that_player"})


@rule(r"(~ and/or one or more other .+?) enter")
def e_enter_together(m):
    return event({"enters": things(m[1])[0]}, {"it": None, "amount": True}, **MORE)


@rule(r"~ dies under your control")
def e_dies_here(m):
    return plain("~ dies")


# ---- Playing ----

FROM = {"exile": "exile", "your graveyard": "graveyard", "a graveyard": "graveyard", "your library": "library", "your hand": "hand",
        "anywhere other than your hand": ["library", "graveyard", "exile", "command"]}
FROM_ = r"(?: from (" + "|".join(FROM) + "))?"


def plays(who, land, spell, zone=None):
    """ "you play a land or cast a spell from exile": two events."""
    zone = FROM[zone] if zone else None
    cards = {}, {}
    for w, f in zip(cards, (land, spell)):
        if WHO[who] != "you":
            w["who"] = WHO[who]
        if f != "any":
            w["what"] = f
    if zone:
        cards[0]["from"] = zone
        cards[1]["what"] = all_of([*([spell] if spell != "any" else []), {"cast_from": zone if isinstance(zone, list) else [zone]}])
    they = "that_player" if WHO[who] != "you" else None
    return [event({"plays_land": cards[0]}, {"it": "that", "they": they}), event({"casts_spell": cards[1]}, {"it": "that", "they": they})]


@rule(P + r" plays? an? (.*?)land" + FROM_ + r" or casts? an? (.*?spell(?: with .+?)?)" + FROM_)
def e_plays(m):
    if m[3] and not m[5]:
        fail("trigger", m[0])
    land = exact_noun(m[2] + "land")
    return plays(m[1], "any" if land == {"type": "land"} else land, exact_noun(m[4], "stack"), m[5])


@rule(P + r" plays? an? card( with .+?)?" + FROM_)
def e_plays_card(m):
    f = exact_noun("card" + m[2], "stack") if m[2] else "any"
    return plays(m[1], f, f, m[3])


@rule(P + r" plays? an? ((?!card)\w+(?: land)?)")
def e_plays_land(m):
    f = exact_noun(m[2])
    if m[2] not in ("plains", "island", "swamp", "mountain", "forest") and not m[2].endswith(" land"):
        fail("trigger", m[0])
    return event({"plays_land": {**({} if m[1] == "you" else {"who": WHO[m[1]]}), "what": f}},
                 {"it": "that", "they": "that_player" if m[1] != "you" else None})


@rule(P + r" casts? an? (.*?spell) from (a graveyard|exile|your library)")
def e_casts_from(m):
    if m[1] == "you" and m[3] != "your library" or m[1] != "you" and m[3] == "your library":
        fail("trigger", m[0])
    return plays(m[1], "any", exact_noun(m[2], "stack"), m[3])[1]


@rule(r"you cast ~ from (your hand|exile|your graveyard|anywhere other than exile)")
def e_cast_this_from(m):
    from_ = ["hand", "library", "graveyard", "command"] if "other" in m[1] else [FROM[m[1]]]
    return event({"casts_spell": {"what": all_of(["this", {"cast_from": from_}])}}, {"it": "this"}, **{"from": "stack"})


@rule(r"you cast or cycle ~")
def e_cast_or_cycle(m):
    return plain("you cast ~") + plain("you cycle ~")


@rule(r"(an? .*?spell) is cast")
def e_is_cast(m):
    return plain("a player casts " + m[1])


# ---- Damage ----

@rule(r"(.+?) deals? (?:exactly (\d+)|(\d+) or more) (combat |noncombat )?damage(?: to (.+?))?")
def e_much_damage(m):
    to = {"a permanent or player": None}.get(m[5], m[5])
    t = {"another source you control": "a source you control"}.get(m[1], m[1])
    [(e, a)] = plain(f"{t} deals {m[4] or ''}damage" + (f" to {to}" if to else ""))
    w = e["when"]["deals_damage"]
    if t != m[1]:
        w["source"] = all_of(["other", w["source"]])
    w["at_least"] = int(m[2] or m[3])
    if m[2]:
        w["at_most"] = w["at_least"]
    return e, a


@rule(r"(.+?) (?:is|are) dealt (?:(\d+) or more )?(combat |noncombat )?damage(?: by (an? .+?))?")
def e_is_dealt(m):
    if re.fullmatch(P + "|" + OPPONENTS + "|you|one or more of your opponents", m[1]):
        fail("trigger", m[0])
    f, group = things(m[1])
    w = {"what": f}
    if m[4]:
        w["by"] = subject(m[4])
    if m[3]:
        w[m[3].strip() + "_only"] = True
    if m[2]:
        w["at_least"] = int(m[2])
    if group:
        return event({"is_dealt": w}, {"it": None}, **MORE)
    return event({"is_dealt": w}, {**about(f), "amount": True})


@rule(r"damage that would be dealt to (you|an opponent|a player|a creature) is prevented")
def e_prevented(m):
    to = {"you": "you", "an opponent": "opponent"}.get(m[1].lower(), m[1].lower()[2:])
    return event({"damage_prevented": {"to": to}}, {"it": None, "amount": True})


@rule(r"(.+?) (?:is|are) dealt excess (noncombat )?damage")
def e_excess(m):
    f, group = things(m[1])
    w = {"what": f, **({"noncombat_only": True} if m[2] else {})}
    if group:
        return event({"is_dealt_excess": w}, {"it": None}, **MORE)
    return event({"is_dealt_excess": w}, {**about(f), "amount": True, "they": "that_player" if f != "this" else None})


@rule(OPPONENTS + r" are dealt (combat |noncombat )?damage")
def e_opponents_hit(m):
    w = {"source": "any", "to": "opponent", **({m[1].strip() + "_only": True} if m[1] else {})}
    return event({"deals_damage": w}, {"it": None}, **ALL)


@rule(r"an opponent is dealt (?:(\d+) or more )?(combat |noncombat )?damage by (a single source|one or more .+?|an? .+? spell you control)")
def e_opponent_hit_by(m):
    w = {"source": "any", "to": "opponent"}
    if m[2]:
        w[m[2].strip() + "_only"] = True
    if m[1]:
        w["at_least"] = int(m[1])
    a = {"it": None, "they": "that_player", "amount": not m[3].startswith("one")}
    if m[3] == "a single source":
        return event({"deals_damage": w}, a)
    group = m[3].startswith("one")
    w["source"] = exact_noun(m[3][12:]) if group else exact_noun(re.sub(A, "", m[3]), "stack")
    return event({"deals_damage": w}, a, **(MORE if group else {}))


@rule(r"(combat )?damage is dealt to you( or a planeswalker you control)?")
def e_damage_to_you(m):
    only = {"combat_only": True} if m[1] else {}
    out = [event({"deals_damage": {"source": "any", "to": "you", **only}}, {"it": None}, **MORE)]
    if m[2]:
        out.append(event({"is_dealt": {"what": exact_noun("planeswalker you control"), **only}}, {"it": None}, **MORE))
    return out


# ---- Attacks ----

def those_attacking(f, whom):
    """Creatures like this that attack one of these players."""
    near = whom.endswith("a planeswalker you control")
    who = {"you": "you", "an": "each_opponent", "one": "each_opponent", "a": "each_player"}[whom.split()[0]]
    return all_of([f, {"attacking_near" if near else "attacking_player": who}])


def attack_with(who, what, **more):
    w = {**({} if who == "you" else {"who": who})}
    if what != {"type": "creature"}:
        w["what"] = what
    return event({"attack_with": {**w, **more}}, {"it": None, "they": ACTIVE if who != "you" else None, "amount": True})


HOW_MANY = r"(one or more |exactly \w+ |\w+ or more )?"


def how_many(t):
    """ "two or more", "exactly two", nothing."""
    t = (t or "").strip()
    if t in ("", "one or more"):
        return {}
    if t.startswith("exactly"):
        return {"at_least": number(t.split()[1]), "exactly": True}
    return {"at_least": number(t.split()[0])}


@rule(r"(you|an opponent|a player|another player) attacks?(?: (you|you or a planeswalker you control))? with " + HOW_MANY + r"(creatures.*?|.+? creatures.*?)(?: with total power (\d+) or greater)?")
def e_attack_with(m):
    f = exact_noun(m[4])
    if m[2]:
        f = those_attacking(f, m[2])
    more = how_many(m[3])
    if m[5]:
        more["total_power"] = int(m[5])
    return attack_with(WHO[m[1]], f, **more)


@rule(r"(an opponent|a player) attacks you")
def e_attacks_you(m):
    return attack_with(WHO[m[1]], {"attacking_player": "you"})


@rule(r"(two|three|four|five) or more (creatures.*?|.+? creatures.*?) attack")
def e_so_many_attack(m):
    return attack_with("any", exact_noun(m[2]), at_least=number(m[1]))


@rule(r"one or more (.+?) attack (one or more players|you)")
def e_group_attacks(m):
    f = those_attacking(exact_noun(m[1]), "a player" if "player" in m[2] else m[2])
    return attack_with("any", f)


@rule(r"(you|an opponent|a player|another player) attacks? (?:an? )?(player|opponent|another one of your opponents|player or planeswalker) with one or more (.+)")
def e_attack_player_with(m):
    return each_attacked(WHO[m[1]], {"player": "a player", "player or planeswalker": "a player or planeswalker", "opponent": "an opponent"}.get(m[2], m[2]), exact_noun(m[3]))


@rule(r"(you|an opponent|a player|another player) attacks? (another one of your opponents)")
def e_attack_player(m):
    return each_attacked(WHO[m[1]], m[2], None)


def each_attacked(who, whom, f):
    """Once for each player that is attacked."""
    w = {"what": all_of([*([f] if f else []), *([{"controller": who}] if who != "any" and f is None or who == "opponent" else [])]),
         "whom": "opponent" if "opponent" in whom else "any"}
    if f and who == "you":
        w["what"] = all_of([f, {"controller": "you"}])
    if "planeswalker" in whom:
        w["planeswalkers"] = True
    more = dict(MORE)
    return event({"attacks_player": w}, {"it": None, "they": "that_player", "amount": True}, **more)


@rule(r"(an opponent|a player) attacks you and/or one or more planeswalkers you control|an opponent attacks one or more planeswalkers you control|"
      r"(?:a player attacks )?one or more of your opponents(?: are attacked)?")
def e_somebody_attacked(m):
    creature = {"type": "creature"}
    if "of your opponents" in m[0]:
        if m[0].startswith("a player") == m[0].endswith("are attacked"):
            fail("trigger", m[0])
        return attack_with("any", {"attacking_player": "each_opponent"})
    if not m[1]:
        w = {"what": all_of([creature, {"controller": "opponent"}]), "permanent": exact_noun("planeswalker you control")}
        return event({"attacks_a": w}, {"it": None, "they": ACTIVE}, **ALL)
    return attack_with(WHO[m[1]], {"attacking_near": "you"})


@rule(r"an opponent attacks a planeswalker you control with one or more creatures")
def e_walker_attacked(m):
    w = {"what": {"controller": "opponent"}, "permanent": exact_noun("planeswalker you control")}
    return event({"attacks_a": w}, {"it": None, "they": ACTIVE}, **{"one_or_more": True})


@rule(r"(~|equipped creature|enchanted creature) attacks (the monarch|the player with the most life or tied for most life|a player who (.+))")
def e_attacks_such(m):
    f = subject(m[1])
    says = {"t": "that player is the monarch"}.get(m[2][0]) if m[2] == "the monarch" else \
        "that player has the most life or is tied for most life" if m[2].startswith("the player") else \
        "that player " + m[3]
    so = condition(says, Ctx(None, it=f, they="that_player"))
    return event({"attacks_player": {"what": f, "whom": "any"}}, {"it": f, "they": "that_player"}, **{"while": so})


@rule(r"you attack with ~ and another (.+)")
def e_with_another(m):
    f = exact_noun("another " + m[1])
    return event({"attack_with": {"what": f, "this": True}}, {"it": None})


@rule(r"~ and at least (one|two|three) (?!other )(.+?) attack")
def e_with_others(m):
    f = exact_noun("other " + m[2])
    return event({"attack_with": {"what": f, "at_least": number(m[1]), "this": True}}, {"it": "this"})


@rule(r"equipped creature and at least one other creature attack")
def e_host_with_another(m):
    others = {"count": all_of(["attacking", {"not": "host"}])}
    return event({"attacks": "host"}, {"it": "host", "they": "that_player"}, **{"while": {"at_least": [others, 1]}})


@rule(r"one or more (.+?) attack you and aren't blocked")
def e_unblocked_group(m):
    f = those_attacking(exact_noun(m[1]), "you")
    return event({"unblocked": f}, {"it": None, "they": ACTIVE}, **MORE)


@rule(r"(.+?) (blocks|becomes blocked by|blocks or becomes blocked by) one or more (.+)")
def e_blocks_group(m):
    f, other = subject(m[1]), exact_noun(m[3])
    a = {"it": None, "they": None}
    out = [event({"blocks_one": {"who": f, "what": other}}, a, **MORE)] if m[2].startswith("blocks") else []
    return out + ([event({"blocked_by": {"who": f, "by": other}}, a, **MORE)] if "becomes" in m[2] else [])


@rule(r"(an? .*?creature.*?) (blocks or becomes blocked by|blocks) ~")
def e_against_this(m):
    other = subject(m[1])
    a = {"it": "that", "they": None, "pair": "this"}
    out = [event({"blocked_by": {"who": "this", "by": other}}, a)]
    return out + ([event({"blocks_one": {"who": "this", "what": other}}, a)] if "becomes" in m[2] else [])


@rule(r"one or more (.+?) become blocked")
def e_become_blocked(m):
    return event({"becomes_blocked": exact_noun(m[1])}, {"it": None, "amount": True}, **MORE)


# ---- Because of somebody ----

@rule(r"you tap (an|one or more) untapped (.+)")
def e_you_tap(m):
    f = exact_noun(m[2])
    if "'opponent'" not in str(f):
        fail("trigger", m[0])  # Costs tap your own.
    group = m[1] != "an"
    return event({"caused": {"by": "you", "event": {"becomes_tapped": f}}}, {"it": None if group else "that", "amount": group}, **(MORE if group else {}))


@rule(r"a spell or ability you control counters a spell")
def e_counters(m):
    spell = {"not": {"any_of": ["activated_ability", "triggered_ability"]}}
    return event({"caused": {"by": "you", "event": {"countered": spell}}}, {"it": None})


@rule(r"a spell or ability an opponent controls causes you to discard (~|a card|cards)")
def e_made_to_discard(m):
    w = {"caused": {"by": "opponent", "event": {"discards_one": {"what": "this" if m[1] == "~" else "any"}}}}
    if m[1] == "~":
        return event(w, {"it": "this", "they": "that_player"}, **{"from": "graveyard"})
    return event(w, {"it": "that" if m[1] == "a card" else None, "they": "that_player"}, **(MORE if m[1] == "cards" else {}))


@rule(r"a spell or ability an opponent controls destroys an? (.+)")
def e_made_to_go(m):
    return event({"caused": {"by": "opponent", "event": {"destroyed": exact_noun(m[1])}}}, {"it": None, "they": "that_player"})


@rule(r"a spell or ability an opponent controls causes a land to be put into your graveyard from the battlefield")
def e_land_lost(m):
    f = all_of([{"type": "land"}, {"owner": "you"}])
    return event({"caused": {"by": "opponent", "event": {"dies": f}}}, {"it": "that", "they": None})


@rule(r"an? (.*?spell) causes you to gain life")
def e_made_to_gain(m):
    return event({"caused": {"of": exact_noun(m[1], "stack"), "event": {"gains_life": "you"}}}, {"it": None, "amount": True})


@rule(r"(a spell or ability causes )?" + P + r" (?:to )?shuffles? their library")
def e_shuffles(m):
    w = {"shuffles": WHO[m[2]]}
    if bool(m[1]) != (" to shuffle " in m[0]):
        fail("trigger", m[0])
    return event({"caused": {"event": w}} if m[1] else w, {"it": None, "they": "that_player"})


# ---- What players do ----

@rule(P + r" (?:gains? or loses?|loses? or gains?) life")
def e_life_changes(m):
    return [event({k: WHO[m[1]]}, {"it": None, "they": "that_player" if m[1] != "you" else None, "amount": True}) for k in ("gains_life", "loses_life")]


@rule(OPPONENTS + r" loses? life")
def e_opponents_lose(m):
    return event({"loses_life": "opponent"}, {"it": None}, **ALL)


@rule(r"(a player|another player|an opponent) loses the game")
def e_loses(m):
    return event({"loses_game": WHO[m[1]]}, {"it": None, "they": None})


def drawing(who, w, **more):
    return event(w, {"it": None, "they": "that_player" if who != "you" else None}, **more)


@rule(P + r" draws? a card except the first one (?:they|you) draw in each of (?:their|your) draw steps")
def e_draws_more(m):
    return drawing(m[1], {"draws_card": {**({} if m[1] == "you" else {"who": WHO[m[1]]}), "first_of_draw_step": False}})


@rule(r"you draw your first card during each of your draw steps")
def e_draws_first(m):
    return drawing("you", {"draws_card": {"first_of_draw_step": True}})


@rule(P + r" draws? (?:your|their) (first|second|third|fourth|fifth)(?: or (second|third))? card (?:each|in a) turn")
def e_draws_nth(m):
    return [drawing(m[1], {"draws": WHO[m[1]]}, nth=ORDINALS[n]) for n in (m[2], m[3]) if n]


@rule(r"(?:one or more (?P<all>.*?)cards are milled|" + P.replace("(", "(?P<who>", 1) + r" mills? (?P<n>an?|one or more) (?P<what>.*?)cards?)")
def e_mills(m):
    who = WHO[m["who"]] if m["who"] else "any"
    f = exact_noun((m["all"] if m["who"] is None else m["what"]) + "card", "graveyard")
    w = {**({} if who == "you" else {"who": who}), **({"what": f} if f != "any" else {})}
    if m["who"] is None:
        return event({"mills": w}, {"it": None, "amount": True}, **MORE)
    if m["n"] != "one or more":
        return event({"mills": w}, {"it": "that", "they": "that_player" if who != "you" else None})
    return event({"mills": w}, {"it": None, "amount": True}, **MORE)


@rule(P + r" discards? a card or mills? one or more cards")
def e_discards_or_mills(m):
    return plain(f"{m[1]} discards a card") + plain(f"{m[1]} mills one or more cards")


@rule(r"one or more players (discard|sacrifice) one or more (.+)")
def e_all_do(m):
    if m[1] == "discard":
        f = exact_noun(m[2], "graveyard")
        w = {"discards_one": {"who": "any", "what": f}}
    else:
        w = {"sacrifices": {"who": "any", "what": exact_noun(m[2])}}
    return event(w, {"it": None, "amount": True}, **ALL)


@rule(r"you sacrifice (it|~ or an(?:other)? .+)")
def e_sacrifices_this_or(m):
    if m[1] == "it":
        return plain("you sacrifice ~")
    return event({"sacrifices": {"what": things(m[1])[0]}}, {"it": "that"})


@rule(r"you roll your (second|third) die each turn")
def e_rolls_nth(m):
    return event({"rolls_dice": {}}, {"it": None}, nth=ORDINALS[m[1]])


# ---- What permanents do ----

@rule(r"~ becomes crewed")
def e_crewed(m):
    return event({"does": {"what": "this", "word": "crewed"}}, {"it": "this"})


@rule(r"~ (saddles a mount or )?crews a vehicle")
def e_crews(m):
    words = ["saddles"] if m[1] else []
    return [event({"does": {"what": "this", "word": w}}, {"it": "this"}) for w in [*words, "crews"]]


@rule(r"(an? .+? you control) fights")
def e_fights(m):
    return event({"does": {"what": subject(m[1]), "word": "fights"}}, {"it": "that"})


@rule(r"(~|an? aura(?: you control)?) becomes attached to (~|an? .+)")
def e_attached(m):
    w = {"what": subject(m[1]), "to": subject(m[2])}
    return event({"becomes_attached": w}, {"it": "this" if "this" in (w["what"], w["to"]) and w["to"] == "this" else "that"})


@rule(r"~ becomes unattached from (an? .+)")
def e_unattached(m):
    w = {"what": "this"}
    if m[1] != "a permanent":
        w["from"] = subject(m[1])
    return event({"becomes_unattached": w}, {"it": "that"})


@rule(r"(.+?) transforms into an? (.+)")
def e_transforms_into(m):
    f, kind = subject(m[1]), exact_noun(m[2])
    return event({"transforms": all_of([f, kind])}, about(f))


# ---- Steps ----

@triggers.steps_rule
def s_more(low):
    m = re.fullmatch(r"the beginning of each of your (postcombat main phases)", low)
    if m:
        return [triggers.step("postcombat main phase")]
    if low in ("the end of combat on your turn", "end of combat on your turn"):
        return [triggers.step("end_combat")]
    if low == "the beginning of combat on each player's turn":
        return [triggers.step("combat", "any")]
    m = re.fullmatch(r"the beginning of (the chosen player|the monarch)'s (upkeep|draw step|end step|postcombat main phase)", low)
    if m:
        who = {"the monarch": {"players_who": ["each_player", {"has_title": {"who": "whom", "title": "monarch"}}]}}.get(m[1])
        if not who:
            triggers.words.chosen("player")
        return [triggers.step(m[2], "any", **{"while": {"turn_of": who or "chosen_player"}})]
    return None


# ---- When it counts ----

DURING = {"during combat": conditions.COMBAT, "during the declare attackers step": {"during": ["declare_attackers"]},
          "during your untap step": {"all": ["your_turn", {"during": ["untap"]}]},
          "during their turn": {"turn_of": "that_player"}}
for words_, so in DURING.items():
    triggers.LIMITS.append((r"(.+?) " + words_, lambda m, so=so: {"while": so}))
triggers.LIMITS.insert(0, (r"(.+?) for the first time during each of their turns", lambda m: {"nth": 1, "while": {"turn_of": "that_player"}}))

triggers.FIXED.update({"~ enter or attack": "~ enters or attacks", "~ attack or block": "~ attacks or blocks", "~ become tapped": "~ becomes tapped",
                       "~ become untapped": "~ becomes untapped", "~ enters or becomes monstrous": None})


@rule(r"~ (enter or attack|attack or block|become tapped|become untapped)")
def e_plural(m):
    return plain(triggers.FIXED[m[0]])


@rule(r"~ enters or becomes monstrous")
def e_enters_or_monstrous(m):
    return plain("~ enters") + plain("~ becomes monstrous")


__all__ = ["AT", "HOST", "N", "Unsupported", "steps"]


@rule(r"you give a gift")
def e_gives(m):
    from keywords import GIVES
    return event({"does": {"who": "you", "word": GIVES}}, {"it": None})
