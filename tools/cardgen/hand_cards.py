"""Definitions for single lines of cards, see by_hand.py."""

CREATURE, LAND, ARTIFACT, ENCHANTMENT = ({"type": x} for x in ("creature", "land", "artifact", "enchantment"))
YOURS, THEIRS = {"controller": "you"}, {"controller": "opponent"}
PERMANENT_TYPES = ["land", "artifact", "creature", "enchantment", "planeswalker", "battle"]
PERMANENT_CARD = {"any_of": [{"type": x} for x in PERMANENT_TYPES]}
BASIC_LAND = {"all": [LAND, {"supertype": "basic"}]}


def when(event, *effects, targets=None, **more):
    """A triggered ability."""
    return {"triggered": {"when": event, **more, "do": body(*effects, targets=targets)}}


def body(*effects, targets=None):
    return {"effects": list(effects), **({"targets": targets} if targets else {})}


def rules(*what, who="you", **more):
    return {"rules_for": {**({"who": who} if who != "you" else {}), "rules": list(what), **more}}


def cards(zone, what="any", who="you"):
    return {"cards_in": {"zone": zone, "who": who, "filter": what}}


def every(*filters):
    return {"all": list(filters)}


def top(n=1, who="you"):
    return {"top_cards": {"who": who, "count": n}}


def minus(v, n):
    return {"plus": [v, -n]}


def target(what, **more):
    return {"what": what, **more}


def permanent(*filters, **more):
    return target({"permanent": filters[0] if len(filters) == 1 else every(*filters)}, **more)


def grave(*filters, **more):
    """A card in your graveyard."""
    return target({"card_in": {"zone": "graveyard", "filter": every(*filters, {"owner": "you"})}}, **more)


def activated(cost, *effects, targets=None, **more):
    return {"activated": {"cost": cost, **more, "do": body(*effects, targets=targets)}}


def equal(a, b):
    return [{"at_least": [a, b]}, {"at_least": [b, a]}]


def attacks_player(what, whom):
    """"Whenever ... attacks ...", once for each player who is attacked."""
    return {"attacks_player": {"what": what, "whom": whom}}


MINE = {"each": YOURS}  # Permanents you control.


def have(f):
    """You control one of these."""
    return {"at_least": [{"count": every(f, YOURS)}, 1]}


def put_stickers(*kinds):
    """You put a sticker of one of these kinds on something."""
    events = [{"does": {"who": "you", "word": f"puts a{'n' * (k[0] == 'a')} {k} sticker"}} for k in kinds]
    return events[0] if len(events) == 1 else {"any_of": events}


FIRST, SECOND = {"target": 0}, {"target": 1}
DREW = {"this_turn": {"draws": "you"}}
VISITED = {"does": {"who": "you", "word": "visits an Attraction", "what": "this"}}
INSTANT_OR_SORCERY = {"any_of": [{"type": "instant"}, {"type": "sorcery"}]}
ATTACKER = {"controller_of": "those"}
OTHER_CREATURE = every(CREATURE, YOURS, "other")
FOUND = {"at_least": [{"count_sel": "last"}, 1]}

COMBAT = {"step_begins": {"step": "begin_combat"}}
BACK_LATER = {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"put_onto_battlefield": {"what": "last"}}]}}
WITH_THIS = cards("exile", "exiled_with_this", who="each_player")
DIED = cards("graveyard", every(CREATURE, {"this_turn": {"moves": {"what": "any", "from": "battlefield", "to": "graveyard"}}}))


def d20(*rows, **more):
    """Rolls it: what happens from one number to another."""
    results = [{"from": a, **({"to": b} if b is not None else {}), "do": list(do)} for a, b, *do in rows]
    return {"roll_dice": {"sides": 20, **more, "results": results}}


def LOYAL(n):
    """ "[+2]" as an effect. """
    if n > 0:
        return {"put_counters": {"on": "this", "kind": "loyalty", "count": n}}
    return {"remove_counters": {"from": "this", "kind": "loyalty", "count": -n}}


# "If an opponent controls more lands than you"
MORE_LANDS = {"any_player": ["each_opponent", {"at_least": [{"count": every(LAND, {"controlled_by": "that_player"})}, {"plus": [{"count": every(LAND, YOURS)}, 1]}]}]}
DELINA = {"create_copy": {"of": FIRST, "tapped": True, "attacking": True, "except": [
    {"remove_supertype": "legendary"}, {"add_ability": when({"step_begins": {"step": "end_combat", "whose": "any"}}, {"exile": "this"})}]}}

OTHER_RED = {"at_least": [{"count": every({"color": "R"}, "other", YOURS)}, 1]}
MANA_VALUE_X = {"all": [{"mana_value_at_least": "x"}, {"mana_value_at_most": "x"}]}
AURA_ON_CREATURE = every({"subtype": "Aura"}, YOURS, {"attached_to": {"each": CREATURE}})
AURA_OR_EQUIPMENT = {"any_of": [{"subtype": "Aura"}, {"subtype": "Equipment"}]}
LIEUTENANT = {"at_least": [{"count": every("commander", {"owner": "you"}, YOURS)}, 1]}
SWAMPS = {"count": every({"subtype": "Swamp"}, YOURS)}
SERPENT = {"count": every(CREATURE, {"chosen": "creature_type"}, {"controlled_by": FIRST})}
# Who controlled the creatures that were exiled finds as many basic lands.
ABANDON = [
    {"pick": {"who": {"controller_of": "moved"}, "from": cards("library", who="that_player"), "what": BASIC_LAND, "search": True,
              "count": {"count_sel": {"among": {"those": "moved", "what": {"controlled_by": "that_player"}}}}}},
    {"put_onto_battlefield": {"what": "last", "tapped": True}}, {"shuffle": "searched"}]
FETCH, PUT = {"pick": {"from": cards("library"), "what": LAND, "search": True}}, {"put_onto_battlefield": {"what": "last"}}

# "Do this only once each turn."
ONCE = "does it this turn"
NOT_YET = {"if": {"not": {"at_least": [{"happened": {"does": {"who": "you", "what": "this", "word": ONCE}}}, 1]}}}
BOTH = {"together": [FIRST, SECOND]}


def difference(who):
    """Between the life totals of these players."""
    life = {"among": who, "value": {"life_of": "that_player"}}
    return {"plus": [{"highest": life}, {"times": [-1, {"lowest": life}]}]}


def did(event, n=1):
    """It happened this turn, so many times."""
    return {"at_least": [{"happened": event}, n]}


def happened_to(event, who="whom"):
    return {"at_least": [{"happened_to": {"what": event, "who": who}}, 1]}


def players(condition, among="each_player"):
    return {"players_who": [among, condition]}


def modify(what, *gives, until=None):
    return {"modify": {"what": what, "gives": list(gives), **({"until": until} if until else {})}}


def twice(who):
    """A counter, and then as many more as there are."""
    return [{"put_counters": {"on": who, "kind": "+1/+1"}}, {"if": {"is": "done", "then": [{"double_counters": {"on": who, "kind": "+1/+1"}}]}}]


def showdown(who):
    goad = modify(who, {"combat": "goaded"}, until="your_next_turn")
    return [{"put_counters": {"on": who, "kind": "double_strike"}}, {"if": {"is": "done", "then": [goad]}}]


def each_apart(*modes):
    """Each mode has its own target player."""
    return {"modes": [{"targets": [target({"player": "any"}, apart=True)], "effects": list(x)} for x in modes], "choose": len(modes), "at_least": 1}

ANY_TARGET_BUT_DINOSAURS = {"any_of": [{"player": "any"}, {"permanent": every(
    {"any_of": [CREATURE, {"type": "planeswalker"}, {"type": "battle"}]}, {"not": {"subtype": "Dinosaur"}})}]}
# "A player it has already attacked this turn"
ATTACKED_BY_THIS = players(happened_to({"attacks_player": {"what": "this", "whom": "any"}}))
MUCH_LIFE = {"at_least": [{"life_of": "you"}, {"plus": ["starting_life", 15]}]}
DEALT_TO_YOU = {"deals_damage": {"source": CREATURE, "to": "you", "combat_only": True}}
MAIN = {"any_of": [{"step_begins": {"step": "precombat_main"}}, {"step_begins": {"step": "postcombat_main"}}]}

BLUE_OR_BLACK_SPELLS = {"only": "spells", "from": {"any_of": [{"color": "U"}, {"color": "B"}]}}
PIRATES = {"deals_damage": {"source": every({"subtype": "Pirate"}, YOURS), "to": "opponent"}}
SPIRITS = [{"card": {"optional_costs": [{"name": "additional", "cost": [{"sacrifice": {"what": {"subtype": "Spirit"}}}], "any_number": True}]}}]


def TOP_ABILITIES(what):
    """The activated abilities of the top card of your library, if it is such a one."""
    return {"static": {"affects": "this", "gives": [{"add_abilities_of": {"of": top(), "only": "activated"}}], "if": {"matches": [top(), what]}}}


def PER_SPIRIT(n):
    """So much, and as much again for each Spirit that was sacrificed."""
    return {"times": [n, {"plus": [1, {"times_paid": "additional"}]}]}


def rise(what):
    """An artifact that becomes a creature, and its counters."""
    return [modify(what, {"add_type": "creature"}, {"set_pt": [0, 0]}, until="forever"), {"put_counters": {"on": what, "kind": "+1/+1", "count": 4}}]


def reveal_until(what):
    """Into your hand, and the rest on the bottom of your library."""
    return [{"dig_until": {"until": what}}, {"return_to_hand": "last"}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}}]


def on_your_turn(who, *keywords):
    return {"static": {"affects": who, "gives": [{"add_keyword": k} for k in keywords], "if": "your_turn"}}


def keeps_one(what, then):
    """Each player chooses one that they control, and the others go."""
    return [{"pick": {"who": "each_player", "from": {"each": every(what, {"controlled_by": "that_player"})}}}, {then: {"except": [{"each": what}, "picked"]}}]


def mobilize(n):
    return when({"attacks": "this"}, {"create_token": {"token": "Warrior 1/1 R", "count": n, "tapped": True, "attacking": True}},
                {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"sacrifice_objects": "last"}]}})


FOREST = have({"subtype": "Forest"})
# "Each other creature that player controls", and the target is one of theirs.
THEIR_OTHERS = every(CREATURE, {"controlled_by": {"controller_of": FIRST}}, {"not": {"is": FIRST}})


def GIVE_LIFE(n):
    """Paid with life for all opponents."""
    return {"do": [{"gain_life": {"who": "each_opponent", "amount": n}}]}


THERE = {"matches": ["this", "on_battlefield"]}


def RISEN(back):
    """A creature that comes back with an Aura, and doesn't stay without it."""
    return [back, modify("this", {"enchants": every(CREATURE, {"is": "last"})}, until="forever"), {"attach": {"what": "this", "to": "last"}},
            {"later": {"when": {"leaves": "this"}, "do": [{"controller_sacrifices": "last"}]}}]


def first_cast(what):
    """The spell is the first of these this turn."""
    return {"matches": ["that", {"all": [what, {"first_each_turn": what}]}]}


# Of the cards that were put there, those that really are.
IN_GRAVEYARD = {"count_sel": {"among": {"those": "last", "what": {"in_zone": "graveyard"}}}}
TREASURE_SPENT = {"where": {"at_least": [{"spent_of": {"what": "treasure", "on": "whom"}}, 1]}}
YOURS_OR_THEIRS = {"any_of": [YOURS, {"controlled_by": FIRST}]}
EXILED_WITH_THIS = cards("exile", "exiled_with_this", who="each_player")
LOST_BY_THEM = {"happened_to": {"what": {"loses_life": "any"}, "who": "that_player", "total": True}}

# Monstrosity X, where X is what was rolled.
MONSTROUS = {"if": {"is": {"not": {"matches": ["this", {"marked": "monstrous"}]}}, "then": [
    {"put_counters": {"on": "this", "kind": "+1/+1", "count": "rolled"}},
    {"modify": {"what": "this", "gives": [{"mark": "monstrous"}], "until": "forever"}}]}}

NO_ATTACK_ON_YOU = {"rules_for": {
    "rules": [{"cant_be_attacked": {"by": {"controlled_by": "that_player"}, "planeswalkers": True, "battles": True}}], "until": {"next_turn_of": "that_player"}}}
CAST_THIS_TURN = every("on_battlefield", {"this_turn": {"enters": "any"}}, {"cast_from": ["hand", "library", "graveyard", "exile", "command"]})


def AS_AN_AURA(on, ability, loses=True):
    """It comes back as an Aura, with this ability."""
    return {"put_onto_battlefield": {"what": "this", "yours": True, "gives": [
        *(["lose_all_abilities"] if loses else []), {"set_types": ["enchantment"]}, {"add_subtype": "Aura"}, {"enchants": on}, {"add_ability": ability}]}}


# Numbers that somebody chose in secret.
HIGHEST_VOTERS, LOWEST_VOTERS = {"voters_of_number": "highest_vote"}, {"voters_of_number": "lowest_vote"}
SECRET_NUMBERS = {"vote": {"for": {"numbers": [0, 100]}, "choosers": "each_player", "secret": True}}
LAST_CREATURE = {"newest": cards("exile", every("exiled_with_this", CREATURE), who="each_player")}
# The player who was chosen last, if there were several.
LAST_CHOSEN = {"newest": "chosen_player"}
ANOTHER_PLAYER = {"except": ["each_player", "chosen_player"]}
DECLARING = {"if": {"during": ["declare_attackers"]}}

NOTED_COLORLESS = {"matches": ["this", {"marked": "noted {C}"}]}

def were_attached(to, what):
    """Auras and Equipment that were attached to it as it left."""
    return {"among": {"those": {"attached_to": to}, "what": what}}


def reselect(who):
    return {"may": {"do": [{"reselect": {"what": who}}]}}


def everywhere(*gives):
    """For all cards, spells and permanents."""
    zones = [{}, {"in": ["stack"]}, {"in": ["hand", "library", "graveyard", "exile", "command"]}]
    return [{"static": {**z, "affects": "any", "gives": list(gives)}} for z in zones]


def another_player(*effects):
    """Chooses one who wasn't chosen before, if there is one."""
    return {"if": {"is": {"at_least": [{"count_sel": ANOTHER_PLAYER}, 1]}, "then": [
        {"choose": {"what": {"player": ANOTHER_PLAYER}, "adds": True}}, *effects]}}


def only_color(c):
    """Of other colours, too, or of others only."""
    return {"any_of": [{"color": x} for x in "WUBRG" if x != c]}


CARDS = {
    "Arcbond": {"9227d7": body(
        {"later": {"when": {"is_dealt_damage": {"is": FIRST}}, "until": "end_of_turn", "every": True, "do": [
            {"damage": {"amount": "that_much", "from": "that", "to": {"together": [{"except": [{"each": CREATURE}, "that"]}, "each_player"]}}}]}},
        targets=[permanent(CREATURE)])},
    "Fraying Sanity": {"672c71": [when(
        {"step_begins": {"step": "end", "whose": "any"}},
        {"mill": {"who": "enchanted_player", "count": {"happened": {"moves": {"what": every({"not": "token"}, {"owned_by": "enchanted_player"}), "to": "graveyard"}}}}})]},
    "Desperate Measures": {"533192": body(
        {"modify": {"what": FIRST, "gives": [{"add_pt": [1, -1]}]}},
        {"later": {"when": {"dies": {"is": FIRST}}, "if": {"are_among": [{"controller_of": "that"}, "you"]}, "until": "end_of_turn", "do": [{"draw": {"count": 2}}]}},
        targets=[permanent(CREATURE)])},
    "Angrath, Minotaur Pirate": {"cd94a9": [activated(
        [{"loyalty": -11}],
        {"pick": {"from": {"each": every(CREATURE, {"controlled_by": FIRST})}, "all": True}}, {"destroy": "picked"},
        {"damage": {"amount": {"power_of": "picked"}, "to": FIRST}}, targets=[target({"player": "opponent"})])]},
    # "If a source would deal damage ...": once for each source.
    "Nine Lives": {"26e855": [{"change_damage": {"to": "you", "prevent": "that_much", "then": [
        {"for_each": {"of": "that", "do": [{"put_counters": {"on": "this", "kind": "incarnation"}}]}}]}}]},
    "Ironscale Hydra": {"5002a4": [{"change_damage": {"from": CREATURE, "to": {"permanents": "this"}, "combat": True, "prevent": "that_much", "then": [
        {"for_each": {"of": "that", "do": [{"put_counters": {"on": "this", "kind": "+1/+1"}}]}}]}}]},
    # Both sacrifice at the same time, and whoever did draws.
    "Infernal Offering": {"c6b27d": body(
        {"choose": {"what": {"player": "each_opponent"}}}, {"sacrifice": {"who": {"together": ["you", "chosen_player"]}, "what": CREATURE}},
        {"draw": {"who": {"players_who": ["each_player", {"at_least": [{"count_sel": {"among": {"those": "moved", "what": every(CREATURE, {"controlled_by": "whom"})}}}, 1]}]},
                  "count": 2}}),
        "e20037": body(
            {"choose": {"what": {"player": "each_opponent"}}},
            {"pick": {"from": cards("graveyard"), "what": CREATURE}}, {"put_onto_battlefield": {"what": "picked"}},
            {"pick": {"who": "chosen_player", "from": cards("graveyard", who="chosen_player"), "what": CREATURE}}, {"put_onto_battlefield": {"what": "picked"}})},
    # "When you do" is about each token, if there are more of them.
    "Ajani, Nacatl Avenger": {"ab2f27": [activated(
        [{"loyalty": 0}], "create a 2/1 white Cat Warrior creature token",
        {"for_each": {"of": "last", "do": [{"if": {"is": OTHER_RED, "then": [{"when_you_do": body(
            {"if": {"is": OTHER_RED, "then": [{"damage": {"amount": {"count": every(CREATURE, YOURS)}, "to": FIRST}}]}}, targets=[target("any_target")])}]}}]}})]},
    "Trouble in Pairs": {"d92a99": [
        when({"attack_with": {"who": "opponent", "what": every(CREATURE, {"attacking_player": "you"}), "at_least": 2}}, {"draw": {}}),
        when({"draws": "opponent"}, {"draw": {}}, nth=2),
        when({"casts_spell": {"who": "opponent"}}, {"draw": {}}, nth=2)]},
    "Myr Battlesphere": {"87761f": [when(
        {"attacks": "this"},
        {"pick": {"from": {"each": every({"subtype": "Myr"}, YOURS, {"not": "tapped"})}, "any_number": True}},
        {"tap": "picked"},
        {"modify": {"what": "this", "gives": [{"add_pt": [{"count_sel": "picked"}, 0]}]}},
        {"damage": {"amount": {"count_sel": "picked"}, "to": {"attacked_by": "this"}}})]},
    "Reality Shift": {"0256e2": body(
        {"exile": FIRST}, {"manifest": {"what": top(who={"controller_of": FIRST}), "who": {"controller_of": FIRST}}},
        targets=[permanent(CREATURE)])},
    "Agadeem's Awakening": {"d5be73": body(
        {"put_onto_battlefield": {"what": FIRST}},
        targets=[grave(CREATURE, {"mana_value_at_most": "x"}, min=0, max=99, limit={"different": "mana_value"})])},
    "Birgi, God of Storytelling": {"550f61": [
        {"static": {"affects": every(CREATURE, YOURS), "gives": [{"rule": "boast_twice"}], "if": "your_turn"}}]},
    "Dauthi Voidwalker": {"552ac6": [{"activated": {"cost": ["tap", "sacrifice_this"], "do": body(
        {"pick": {"from": cards("exile", every({"has_counter": "void"}, {"owner": "opponent"}), "each_player")}},
        {"may_play": {"what": "last", "free": True}})}}]},
    "Scrap Trawler": {"a6d715": [when(
        {"dies": {"any_of": ["this", every(ARTIFACT, YOURS, "other")]}}, {"return_to_hand": FIRST},
        targets=[grave(ARTIFACT, {"mana_value_at_most": minus({"mana_value_of": "that"}, 1)})])]},
    "Tainted Pact": {"0ef8d0": body({"repeat": {"times": 1, "do": [
        {"exile": top()},
        {"if": {"is": {"all": [FOUND, {"not": {"at_least": [{"alike": {"of": cards("exile", "exiled_with_this", "each_player"), "what": "name"}}, 2]}}]},
                "then": [{"may": {"do": [{"return_to_hand": "last"}], "otherwise": ["again"]}}]}}]}})},
    "Sword of Hearth and Home": {"de803f": [when(
        {"deals_damage": {"source": "host", "to": "player", "combat_only": True}},
        {"exile": FIRST},
        {"pick": {"from": cards("library"), "what": BASIC_LAND, "search": True, "more": True}},
        {"put_onto_battlefield": {"what": "last", "yours": True}}, {"shuffle": "you"},
        targets=[permanent(CREATURE, {"owner": "you"}, min=0)])]},
    "Throne of Eldraine": {"dd93d4": [{"activated": {"cost": [{"mana": "{3}"}, "tap", "only_chosen_color"], "do": body({"draw": {"count": 2}})}}]},
    "Moraug, Fury of Akoum": {"a6be82": [when(
        {"enters": every(LAND, YOURS)}, {"extra_combat": {"begins": [{"untap": {"each": every(CREATURE, YOURS)}}]}},
        **{"if": {"all": ["your_turn", {"during": ["precombat_main", "postcombat_main"]}]}})]},
    "Chain of Vapor": {"3bc729": body(
        {"return_to_hand": FIRST},
        {"pay": {"who": {"controller_of": FIRST}, "cost": [{"sacrifice": {"what": LAND}}],
                 "then": [{"copy_spell": {"who": {"controller_of": FIRST}, "what": "this", "new_targets": True}}]}},
        targets=[permanent({"not": LAND})])},
    "Mechanized Production": {"f981e9": [when(
        {"step_begins": {"step": "upkeep"}}, {"create_copy": {"of": "host"}},
        {"if": {"is": {"at_least": [{"alike": {"of": {"each": every(ARTIFACT, YOURS)}, "what": "name"}}, 8]}, "then": ["win_game"]}})]},
    "Kodama of the East Tree": {"8d0e3a": [when(
        {"enters": every("other", YOURS)},
        {"pick": {"from": cards("hand", every(PERMANENT_CARD, {"mana_value_at_most": {"mana_value_of": "that"}})), "up_to": True}},
        {"put_onto_battlefield": {"what": "last"}},
        **{"if": {"not": {"matches": ["that", {"this_turn": {"caused": {"by": "any", "of": "this", "event": {"enters": "any"}}}}]}}})]},
    "Sakashima of a Thousand Faces": {"6f353f": [{"enters_as_copy": {"of": every(CREATURE, "other", YOURS), "except": [
        {"add_ability": rules({"no_legend_rule": YOURS})}, {"add_keyword": "partner"}]}}]},
    "K'rrik, Son of Yawgmoth": {"7208a3": [rules({"pays_life_for": {"color": "B"}})]},
    "Charismatic Conqueror": {"94fb66": [when(
        {"enters": every({"any_of": [ARTIFACT, CREATURE]}, THEIRS, {"not": "tapped"})},
        {"if": {"is": {"not": {"matches": ["that", {"all": ["on_battlefield", {"not": "tapped"}]}]}}, "then": ["create a 1/1 white Vampire creature token with lifelink"], "else": [
            {"may": {"who": {"controller_of": "that"}, "do": [{"tap": "that"}], "otherwise": [
                "create a 1/1 white Vampire creature token with lifelink"]}}]}})]},
    "Muldrotha, the Gravetide": {"902608": [
        rules(*({"may_play": {"from": "graveyard", "what": every({"type": x}, {"not": LAND}) if x != "land" else LAND, "once": True}} for x in PERMANENT_TYPES),
              **{"if": "your_turn"})]},
    "City of Traitors": {"d1e005": [when({"plays_land": {"who": "you", "what": "other"}}, {"sacrifice_objects": "this"})]},
    "Ugin, the Ineffable": {"02314e": [{"activated": {"cost": [{"loyalty": 1}], "do": body(
        {"exile_face_down": {"what": top(), "seen_by": "you"}}, {"pick": {"from": "last", "all": True}},
        "create a 2/2 colorless Spirit creature token",
        {"later": {"when": {"leaves": {"is": "last"}}, "do": [{"return_to_hand": "picked"}]}})}}]},
    "Well of Lost Dreams": {"0ddf46": [when(
        {"gains_life": "you"}, {"choose": {"what": {"number": [0, "that_much"]}}},
        {"pay": {"cost": "{1}", "times": "chosen_number", "then": [{"draw": {"count": "chosen_number"}}]}})]},
    "The Black Gate": {"62d0fd": [{"activated": {"cost": [{"mana": "{1}{B}"}, "tap"], "do": body(
        {"choose": {"what": {"player": {"players_who": ["each_player", {"at_least": [{"life_of": "whom"}, {"greatest": {"of": "each_player", "what": "life"}}]}]}}}},
        {"modify": {"what": FIRST, "gives": [{"blocked_only_by": {"not": {"controlled_by": "chosen_player"}}}]}},
        targets=[permanent(CREATURE)])}}]},
    "Forge Anew": {
        "f2c335": [rules({"activates_as_instant": {"called": "equip"}}, **{"if": "your_turn"})],},
    "Ezuri's Predation": {"c8bdb4": body(
        {"pick": {"from": {"each": every(CREATURE, THEIRS)}, "all": True}},
        "create a 4/4 green Phyrexian Beast creature token for each creature your opponents control",
        {"fight_each": {"each": "last", "different": "picked"}})},
    "Steel Hellkite": {"c979e5": [{"activated": {"cost": [{"mana": "{X}"}], "once_per_turn": True, "do": body(
        {"destroy": {"each": every({"not": LAND}, {"mana_value_at_least": "x"}, {"mana_value_at_most": "x"}, {"controlled_by": {"players_who": [
            "each_player", {"at_least": [{"happened_to": {"what": {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, "who": "whom"}}, 1]}]}})}})}}]},
    "Full Throttle": {"80e027": [], "561883": body(
        {"if": {"is": {"during": ["precombat_main", "postcombat_main"]}, "then": [{"extra_phases": ["combat", "combat"]}]}},
        {"later": {"when": {"step_begins": {"step": "begin_combat", "whose": "any"}}, "every": True, "until": "end_of_turn",
                   "do": [{"untap": {"each": every(CREATURE, {"this_turn": {"attacks": "any"}})}}]}})},
    "Hedge Shredder": {"985565": [when(
        {"moves": {"what": every(LAND, {"owner": "you"}), "from": "library", "to": "graveyard"}},
        {"put_onto_battlefield": {"what": "those", "tapped": True, "yours": True}}, one_or_more=True)]},
    "Liberator, Urza's Battlethopter": {"43607a": [when(
        {"casts_spell": {"who": "you"}}, {"put_counters": {"on": "this", "kind": "+1/+1"}},
        **{"if": {"at_least": [{"mana_spent_on": "that"}, {"plus": [{"power_of": "this"}, 1]}]}})]},
    "Peer into the Abyss": {"7b3c8d": body(
        {"draw": {"who": FIRST, "count": {"half": {"of": {"count_sel": cards("library", who=FIRST)}, "rounded_up": True}}}},
        {"lose_life": {"who": FIRST, "amount": {"half": {"of": {"life_of": FIRST}, "rounded_up": True}}}},
        targets=[target({"player": "any"})])},
    "Urza's Saga": {
        "f81828": [when({"chapter": [1]}, {"modify": {"what": "this", "until": "forever", "gives": [{"add_ability": activated(["tap"], {"add_mana": {"mana": ["{C}"]}})}]}})],
        "67417f": [when({"chapter": [2]}, {"modify": {"what": "this", "until": "forever", "gives": [{"add_ability": activated(
            [{"mana": "{2}"}, "tap"], "create a 0/0 colorless Construct artifact creature token with \"~ gets +1/+1 for each artifact you control.\"")}]}})],
        "9bee7d": [when({"chapter": [3]}, {"search": {"what": every(ARTIFACT, {"mana_costs": ["{0}", "{1}"]}), "to": "battlefield"}})]},
    "Sylvan Library": {"7fa6e5": [when(
        {"step_begins": {"step": "draw"}},
        {"may": {"do": [
            {"draw": {"count": 2}}, {"pick": {"from": cards("hand", DREW), "count": 2}},
            {"for_each": {"of": "picked", "in_chosen_order": True, "do": [
                {"pay": {"cost": [{"pay_life": 4}], "else": [{"put_on_library": {"what": "that"}}]}}]}}]}})]},
    "Great Train Heist": {"3b1c3a": {
        "modes": [
            {"cost": "{2}{R}", "effects": [
                {"untap": {"each": every(CREATURE, YOURS)}},
                {"if": {"is": {"all": ["your_turn", {"during": ["begin_combat", "declare_attackers", "declare_blockers", "first_strike_damage", "combat_damage", "end_combat"]}]},
                        "then": [{"extra_phases": ["combat"]}]}}]},
            {"cost": "{2}", "effects": [{"modify": {"what": {"each": every(CREATURE, YOURS)}, "gives": [{"add_pt": [1, 0]}, {"add_keyword": "first_strike"}]}}]},
            {"cost": "{R}", "targets": [target({"player": "opponent"})], "effects": [
                {"later": {"when": {"deals_damage": {"source": every(CREATURE, YOURS), "to": "player", "combat_only": True}}, "every": True, "until": "end_of_turn",
                           "if": {"are_among": ["that_player", FIRST]}, "do": ["create a tapped Treasure token"]}}]}],
        "choose": 3, "at_least": 1}},
    "Plumb the Forbidden": {
        "a737dc": [{"card": {"optional_costs": [{"name": "additional", "cost": [{"sacrifice": {"what": CREATURE}}], "any_number": True}]}},
                   when({"casts_spell": {"what": "this"}}, {"copy_spell": {"what": "this", "count": {"times_paid": "additional"}}},
                        **{"from": "stack", "if": {"paid": "additional"}})],
        "3fc2b7": body({"draw": {}}, {"lose_life": {"amount": 1}})},
    "Alexios, Deimos of Kosmos": {
        "9d9138": [{"static": {"affects": "this", "gives": [{"rule": "must_attack"}, {"rule": "cant_be_sacrificed"}, {"combat": {"cant_attack": {"player": {"owner_of": "this"}}}}]}}],
        "28baa5": [when({"step_begins": {"step": "upkeep", "whose": "any"}},
                        {"give_control": {"what": "this", "to": "that_player"}}, {"untap": "this"}, {"put_counters": {"on": "this", "kind": "+1/+1"}},
                        {"modify": {"what": "this", "gives": [{"add_keyword": "haste"}]}})]},
    "Endurance": {"e4446b": [when(
        {"enters": "this"}, {"put_on_library": {"what": cards("graveyard", who=FIRST), "bottom": True, "random": True}},
        targets=[target({"player": "any"}, min=0)])]},
    "Explore the Vastlands": {"e3bde8": body(
        {"pick": {"who": "each_player", "from": top(5, "that_player"), "limit": {"each_of": [LAND, INSTANT_OR_SORCERY]}, "count": 2, "up_to": True, "reveal": True}},
        {"return_to_hand": "last"}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}},
        {"gain_life": {"who": "each_player", "amount": 3}})},
    "Palant\u00edr of Orthanc": {"75284f": [when(
        {"step_begins": {"step": "end"}}, {"put_counters": {"on": "this", "kind": "influence"}}, {"scry": 2},
        {"may": {"who": FIRST, "do": [{"draw": {}}], "otherwise": [
            {"mill": {"count": {"counters_on": {"on": "this", "kind": "influence"}}}},
            {"lose_life": {"who": FIRST, "amount": {"mana_value_of": "last"}}}]}},
        targets=[target({"player": "opponent"})])]},
    "Sephara, Sky's Blade": {"90d4c7": [{"card": {"ways": [{"name": "other cost", "cost": [
        {"mana": "{W}"}, {"tap_others": {"what": every(CREATURE, YOURS, {"keyword": "flying"}), "count": 4}}]}]}}]},
    "All Will Be One": {"b5f864": [when(
        {"any_of": [{"gets_counters": {"what": "any", "by": "you"}}, {"player_gets_counters": {"who": "any", "by": "you"}}]},
        {"damage": {"amount": "that_much", "to": FIRST}},
        targets=[target({"any_of": [{"player": "opponent"}, {"permanent": every({"any_of": [CREATURE, {"type": "planeswalker"}]}, THEIRS)}]})], one_or_more=True)]},
    "Priest of Forgotten Gods": {"1f61d2": [activated(
        ["tap", {"sacrifice": {"what": every(CREATURE, "other"), "count": 2}}],
        {"lose_life": {"who": FIRST, "amount": 2}}, {"sacrifice": {"who": FIRST, "what": CREATURE}},
        {"add_mana": {"mana": ["{B}{B}"]}}, {"draw": {}}, targets=[target({"player": "any"}, min=0, max=99)])]},
    "Carpet of Flowers": {"04c860": [when(
        {"any_of": [{"step_begins": {"step": "precombat_main"}}, {"step_begins": {"step": "postcombat_main"}}]},
        {"may": {"do": [
            {"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"], "times": {"count": every({"subtype": "Island"}, {"controlled_by": FIRST})}}},
            {"modify": {"what": "this", "gives": [{"mark": "added mana"}]}}]}},
        targets=[target({"player": "opponent"})], **{"if": {"not": {"matches": ["this", {"marked": "added mana"}]}}})]},
    "Shatterskull Smashing": {"730582": body(
        {"damage_divided": 0},
        targets=[permanent({"any_of": [CREATURE, {"type": "planeswalker"}]}, min=0, max=2,
                           divide={"if": {"is": {"at_least": ["x", 6]}, "then": {"times": [2, "x"]}, "else": "x"}})])},
    "Drown in the Loch": {"7a8421": {"modes": [
        {"targets": [target({"spell": {"where": {"at_least": [{"count_sel": cards("graveyard", who={"controller_of": "whom"})}, {"mana_value_of": "whom"}]}}})],
         "effects": [{"counter": FIRST}]},
        {"targets": [permanent(CREATURE, {"where": {"at_least": [{"count_sel": cards("graveyard", who={"controller_of": "whom"})}, {"mana_value_of": "whom"}]}})],
         "effects": [{"destroy": FIRST}]}]}},
    "Comet Storm": {"dc8d2f": body(
        {"damage": {"amount": "x", "to": FIRST}},
        targets=[target("any_target", min={"plus": [1, {"times_paid": "kicker"}]}, max={"plus": [1, {"times_paid": "kicker"}]})])},
    "Baleful Mastery": {
        "c139db": [],
        "565543": body(
            {"if": {"is": {"cast_as": "other cost"}, "then": [{"choose": {"what": {"player": "each_opponent"}}}, {"draw": {"who": "chosen_player"}}]}},
            {"exile": FIRST}, targets=[permanent({"any_of": [CREATURE, {"type": "planeswalker"}]})])},
    "Sneak Attack": {"477b05": [activated(
        [{"mana": "{R}"}],
        {"may": {"do": [
            {"pick": {"from": cards("hand", CREATURE)}}, {"put_onto_battlefield": {"what": "last"}},
            {"modify": {"what": "last", "until": "forever", "gives": [{"add_keyword": "haste"}]}},
            {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"sacrifice_objects": "last"}]}}]}})]},
    "Treasure Nabber": {"65c7a9": [when(
        {"taps_for_mana": {"who": "opponent", "what": ARTIFACT}},
        {"modify": {"what": "that", "gives": ["gain_control"], "until": "end_of_your_next_turn"}})]},
    "Meren of Clan Nel Toth": {"e1c85d": [when(
        {"step_begins": {"step": "end"}},
        {"if": {"is": {"at_least": [{"player_counters": {"of": "you", "kind": "experience"}}, {"mana_value_of": FIRST}]},
                "then": [{"put_onto_battlefield": {"what": FIRST}}], "else": [{"return_to_hand": FIRST}]}},
        targets=[grave(CREATURE)])]},
    "Westvale Abbey": {"3faa73": [activated(
        [{"mana": "{5}"}, "tap", {"sacrifice": {"what": CREATURE, "count": 5}}], {"transform": "this"}, {"untap": "this"})]},
    "Valakut Exploration": {"fdda18": [when(
        {"step_begins": {"step": "end"}},
        {"put_into_graveyard": cards("exile", "exiled_with_this", "each_player")},
        {"damage": {"amount": IN_GRAVEYARD, "to": "each_opponent"}},
        **{"if": {"at_least": [{"count_sel": cards("exile", "exiled_with_this", "each_player")}, 1]}})]},
    "Fell the Mighty": {"86501f": body(
        {"destroy": {"each": every(CREATURE, {"power_at_least": {"plus": [{"power_of": FIRST}, 1]}})}}, targets=[permanent(CREATURE)])},
    "Temple of Power": {"9afa0b": [activated(
        [{"mana": "{2}{R}"}, "tap"], {"transform": "this"}, sorcery_speed=True,
        **{"if": {"at_least": [{"total_of": {"deals_damage": {"source": every({"color": "R"}, YOURS), "to": "anything", "noncombat_only": True}}}, 4]}})]},
    "Stitch Together": {
        "eaae1e": body(
            {"if": {"is": {"at_least": [{"count_sel": cards("graveyard")}, 7]}, "then": [{"put_onto_battlefield": {"what": FIRST}}], "else": [{"return_to_hand": FIRST}]}},
            targets=[grave(CREATURE)]),
        "688e7b": []},
    "Ulamog, the Defiler": {
        "22a6e3": [when({"casts_spell": {"what": "this"}},
                        {"exile": top({"half": {"of": {"count_sel": cards("library", who=FIRST)}, "rounded_up": True}}, FIRST)},
                        targets=[target({"player": "opponent"})], **{"from": "stack"})],
        "c07e5f": [{"enters_with": {"counters": [["+1/+1", {"greatest": {"of": cards("exile", who="each_player"), "what": "mana_value"}}]]}}],
        "10c474": [{"keywords": [{"annihilator": {"counters_on": {"on": "this", "kind": "+1/+1"}}}]}]},
    "Chainer, Nightmare Adept": {"dc3403": [when(
        {"enters": every(CREATURE, YOURS, {"not": "token"})},
        {"modify": {"what": "that", "gives": [{"add_keyword": "haste"}], "until": "your_next_turn"}},
        **{"if": {"not": {"matches": ["that", {"cast_from": ["hand"]}]}}})]},
    "Morophon, the Boundless": {"e9eadf": [{"change_cost": {"spells": {"chosen": "creature_type"}, "less": "{W}{U}{B}{R}{G}", "only_colored": True}}]},
    "Void Winnower": {"bcf2b4": [{"static": {"affects": every(CREATURE, THEIRS, {"not": {"odd": "mana_value"}}), "gives": [{"rule": "cant_block"}]}}]},
    "Goblin Welder": {"d94b3f": [activated(
        ["tap"],
        {"if": {"is": {"all": [{"at_least": [{"count_sel": FIRST}, 1]}, {"at_least": [{"count_sel": SECOND}, 1]}]},
                "then": [{"controller_sacrifices": FIRST}, {"put_onto_battlefield": {"what": SECOND}}]}},
        targets=[permanent(ARTIFACT), target({"card_in": {"zone": "graveyard", "filter": every(ARTIFACT, {"owned_by": {"controller_of": FIRST}})}})])]},
    "Tergrid, God of Fright": {"a0a735": [when(
        {"any_of": [{"sacrifices": {"who": "opponent", "what": {"not": "token"}}}, {"discards_one": {"who": "opponent", "what": PERMANENT_CARD}}]},
        {"may": {"do": [{"put_onto_battlefield": {"what": {"among": {"those": "that", "what": {"in_zone": "graveyard"}}}, "yours": True}}]}})]},
    "Desynchronization": {"606367": body({"return_to_hand": {"each": every(
        {"not": LAND}, {"not": {"any_of": [ARTIFACT, {"supertype": "legendary"}, {"subtype": "Saga"}]}})}})},
    "Tecutlan, the Searing Rift": {"016292": [{"when_mana_spent": {
        "on": PERMANENT_CARD, "do": body({"action": {"discover": {"mana_value_of": "that"}}})}}]},
    "Extraplanar Lens": {"66382f": [when(
        {"taps_for_mana": {"what": every(LAND, {"shares": {"what": "name", "with": cards("exile", "exiled_with_this", "each_player")}})}},
        {"add_mana": {"of": "produced", "who": {"controller_of": "that"}}})]},
    "Call the Coppercoats": {"397306": body(
        {"create_token": {"token": "1/1 white Human Soldier creature token", "count": {"count": every(CREATURE, {"controlled_by": FIRST})}}},
        targets=[target({"player": "opponent"}, min=0, max=99)])},
    "The Aetherspark": {"47fa7c": [{"static": {"affects": "this", "if": {"matches": ["host", CREATURE]}, "gives": [{"combat": {"max_attackers": 0}}, {"add_ability": when(
        {"deals_damage": {"source": "host", "combat_only": True, "to": "anything"}}, {"put_counters": {"on": "this", "kind": "loyalty", "count": "that_much"}},
        **{"while": "your_turn"})}]}}]},
    "Moonsilver Key": {"ee5688": [activated(
        [{"mana": "{1}"}, "tap", "sacrifice_this"],
        {"search": {"what": {"any_of": [every(ARTIFACT, "has_mana_ability"), BASIC_LAND]}, "to": "hand"}})]},
    "Firemane Commando": {"64ee63": [when(
        {"attack_with": {"who": "opponent", "at_least": 2}},
        {"if": {"is": {"not": {"at_least": [{"count_sel": {"among": {"those": "those", "what": {"attacking_player": "you"}}}}, 1]}}, "then": [{"draw": {"who": ATTACKER}}]}})]},
    "Wedding Ring": {
        "c68658": [when({"draws": "opponent"}, {"draw": {}}, **{"while": {"all": [
            {"turn_of": "that_player"}, {"at_least": [{"count": every(ARTIFACT, {"named": "Wedding Ring"}, {"controlled_by": "that_player"})}, 1]}]}})],
        "b661ac": [when({"gains_life": "opponent"}, {"gain_life": {"amount": "that_much"}}, **{"while": {"all": [
            {"turn_of": "that_player"}, {"at_least": [{"count": every(ARTIFACT, {"named": "Wedding Ring"}, {"controlled_by": "that_player"})}, 1]}]}})]},
    "Colossal Grave-Reaver": {"3b4734": [when(
        {"moves": {"what": every(CREATURE, {"owner": "you"}), "from": "library", "to": "graveyard"}},
        {"pick": {"from": "those", "what": {"in_zone": "graveyard"}}}, {"put_onto_battlefield": {"what": "last", "yours": True}}, one_or_more=True)]},
    "Jarad, Golgari Lich Lord": {"29bed2": [activated(
        [{"sacrifice": {"what": {"subtype": "Swamp"}}}, {"sacrifice": {"what": {"subtype": "Forest"}}}], {"return_to_hand": "this"}, **{"from": "graveyard"})]},
    "Insurrection": {"5c7f6d": body(
        {"untap": {"each": CREATURE}}, {"modify": {"what": {"each": CREATURE}, "gives": ["gain_control", {"add_keyword": "haste"}]}})},
    "Delina, Wild Mage": {"8fbb1a": [when(
        {"attacks": "this"},
        {"repeat": {"times": 1, "do": [{"roll_dice": {"sides": 20, "results": [
            {"from": 1, "to": 14, "do": [DELINA]},
            {"from": 15, "to": 20, "do": [DELINA, {"may": {"do": ["again"]}}]}]}}]}},
        targets=[permanent(CREATURE, YOURS)])]},
    "Scheming Symmetry": {"20f508": body(
        {"pick": {"who": FIRST, "from": cards("library", who="that_player"), "search": True}}, {"shuffle": FIRST}, {"put_on_library": {"what": "last"}},
        targets=[target({"player": "any"}, min=2, max=2)])},
    "Ancient Brass Dragon": {"c489f6": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}},
        {"roll_dice": {"sides": 20}},
        {"when_you_do": body({"put_onto_battlefield": {"what": FIRST, "yours": True}}, targets=[target(
            {"card_in": {"zone": "graveyard", "filter": CREATURE}}, min=0, max=99, limit={"total": {"of": "mana_value", "at_most": "rolled"}})])})]},
    "The Eternal Wanderer": {"cd0361": [activated(
        [{"loyalty": 1}], {"exile": FIRST},
        {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "if": {"turn_of": {"owner_of": "last"}}, "do": [{"put_onto_battlefield": {"what": "last"}}]}},
        targets=[permanent({"any_of": [ARTIFACT, CREATURE]}, min=0)])]},
    "Talion, the Kindly Lord": {"4300b2": [when(
        {"casts_spell": {"who": "opponent", "what": {"where": {"any_of": [{"all": equal({x: "whom"}, "chosen_number")} for x in ("mana_value_of", "power_of", "toughness_of")]}}}},
        {"lose_life": {"who": "that_player", "amount": 2}}, {"draw": {}})]},
    "Breena, the Demagogue": {"90b8e6": [when(
        attacks_player("any", "opponent"), {"draw": {"who": ATTACKER}},
        {"pick": {"from": {"each": every(CREATURE, YOURS)}}}, {"put_counters": {"on": "picked", "kind": "+1/+1", "count": 2}},
        one_or_more=True, **{"if": {"at_least": [{"count_sel": {"players_who": [
            {"except": ["each_opponent", "that_player"]}, {"at_least": [{"life_of": "that_player"}, {"plus": [{"life_of": "whom"}, 1]}]}]}}, 1]}})]},
    "Seize the Spotlight": {"479924": body(
        {"vote": {"for": {"words": ["fame", "fortune"]}, "choosers": "each_opponent"}},
        {"for_each": {"of": {"voters": "fame"}, "do": [
            {"pick": {"from": {"each": every(CREATURE, {"controlled_by": "that_player"})}}},
            {"modify": {"what": "last", "gives": ["gain_control", {"add_keyword": "haste"}]}}, {"untap": "last"}]}},
        {"for_each": {"of": {"voters": "fortune"}, "do": [{"draw": {}}, "create a Treasure token"]}})},
    "Claim Jumper": {"045d22": [when(
        {"enters": "this"},
        {"repeat": {"times": 1, "do": [
            {"may": {"do": [{"pick": {"from": cards("library"), "what": {"subtype": "Plains"}, "search": True}}, {"put_onto_battlefield": {"what": "last", "tapped": True}}]}}]}},
        {"if": {"is": MORE_LANDS, "then": [
            {"may": {"do": [{"pick": {"from": cards("library"), "what": {"subtype": "Plains"}, "search": True}}, {"put_onto_battlefield": {"what": "last", "tapped": True}}]}}]}},
        {"shuffle": "searched"}, **{"if": MORE_LANDS})]},
    "Echoing Assault": {"72775d": [when(
        attacks_player(YOURS, "any"), {"create_copy": {"of": FIRST, "except": [{"set_pt": [1, 1]}], "tapped": True, "attacking": {"player": "that_player"}}},
        {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"sacrifice_objects": "last"}]}},
        targets=[permanent(CREATURE, {"not": "token"}, {"attacking_player": "that_player"})], one_or_more=True)]},
    "Primal Amulet": {"9b38f3": [when(
        {"casts_spell": {"what": INSTANT_OR_SORCERY}}, {"put_counters": {"on": "this", "kind": "charge"}},
        {"if": {"is": {"at_least": [{"counters_on": {"on": "this", "kind": "charge"}}, 4]}, "then": [
            {"may": {"do": [{"remove_all_counters": {"from": "this", "kind": "charge"}}, {"transform": "this"}]}}]}})]},
    "Lulu, Stern Guardian": {"532329": [when(
        attacks_player("any", "you"), {"put_counters": {"on": FIRST, "kind": "stun"}},
        targets=[permanent(CREATURE, {"attacking_player": "you"})], one_or_more=True)]},
    "Cunning Rhetoric": {"9129e1": [when(
        {"attack_with": {"who": "opponent", "what": {"attacking_near": "you"}}},
        {"exile": top(1, ATTACKER)}, {"may_play": {"what": "last", "until": "forever", "any_mana": "color"}})]},
    "Mirkwood Trapper": {
        "7a8888": [when(attacks_player("any", "you"), {"modify": {"what": FIRST, "gives": [{"add_pt": [-2, 0]}]}}, targets=[permanent(CREATURE, "attacking")], one_or_more=True)],
        "452248": [when({"attack_with": {"who": "any"}},
                        {"pick": {"from": {"each": every(CREATURE, "attacking")}, "who": ATTACKER}}, {"modify": {"what": "picked", "gives": [{"add_pt": [2, 0]}]}},
                        **{"if": {"not": {"at_least": [{"count_sel": {"among": {"those": "those", "what": {"attacking_player": "you"}}}}, 1]}}})]},
    "Karazikar, the Eye Tyrant": {"89bb06": [when(
        attacks_player(THEIRS, "opponent"), {"draw": {"who": {"together": ["you", ATTACKER]}}}, {"lose_life": {"who": {"together": ["you", ATTACKER]}, "amount": 1}},
        one_or_more=True)]},
    "Ellie, Brick Master": {"6b0bab": [when(
        attacks_player("any", "opponent"),
        {"create_token": {"token": "1/1 black Fungus Zombie creature token named Cordyceps Infected", "who": ATTACKER, "tapped": True, "attacking": {"player": "that_player"}}}, one_or_more=True)]},
    "Combat Calligrapher": {"670eb5": [when(
        attacks_player("any", "opponent"),
        {"create_token": {"token": "2/1 white and black Inkling creature token with flying", "who": ATTACKER, "tapped": True, "attacking": {"player": "that_player"}}}, one_or_more=True)]},
    "Suppressor Skyguard": {"85c716": [when(
        attacks_player("any", "you"), {"change_damage": {"how": {"to": "you", "combat": True, "prevent": "that_much"}, "until": "end_of_combat"}}, one_or_more=True,
        **{"if": {"at_least": [{"count_sel": {"except": ["each_opponent", {"together": [ATTACKER, "attacked_players"]}]}}, 1]}})]},
    "Rain of Riches": {"b17fa8": [rules({"spells_gain": {"what": every(TREASURE_SPENT, {"first_each_turn": TREASURE_SPENT}),
                                                         "gives": [{"add_keyword": "cascade"}]}})]},
    "Kozilek, the Great Distortion": {"795819": [activated(
        [{"discard": {"what": MANA_VALUE_X}}], {"counter": FIRST}, targets=[target({"spell": MANA_VALUE_X})])]},
    "Sting, the Glinting Dagger": {"353092": [{"static": {"affects": "host", "gives": [{"add_keyword": "first_strike"}], "if": {"matches": ["host", {"any_of": [
        {x: {"each": {"any_of": [{"subtype": "Goblin"}, {"subtype": "Orc"}]}}} for x in ("blocks", "blocked_by")]}]}}}]},
    "Demonic Counsel": {
        "f05d68": [],
        "953742": body({"if": {"is": {"at_least": [{"kinds": {"of": cards("graveyard"), "what": "card_type"}}, 4]},
                               "then": ["search your library for a card, put it into your hand, then shuffle"],
                               "else": ["search your library for a Demon card, reveal it, put it into your hand, then shuffle"]}})},
    "Multiversal Passage": {"0bf0a5": [{"as_enters": [
        {"choose": {"what": "basic_land_type"}}, {"pay": {"cost": [{"pay_life": 2}], "else": [{"enter": {"tapped": True}}]}}]}]},
    "Winds of Abandon": {
        "ed7b97": body({"exile": FIRST}, *ABANDON, targets=[permanent(CREATURE, {"not": YOURS})]),
        "00e8af": [{"card": {"ways": [{"name": "overload", "cost": "{4}{W}{W}", "spell": body({"exile": {"each": every(CREATURE, {"not": YOURS})}}, *ABANDON)}]}}]},
    "Matzalantli, the Great Door": {"1833b2": [activated(
        [{"mana": "{4}"}, "tap"], {"transform": "this"}, **{"if": {"at_least": [{"kinds": {"of": cards("graveyard"), "what": "permanent_type"}}, 4]}})]},
    "Arwen, Weaver of Hope": {"2cf48b": [{"static": {"affects": every(CREATURE, YOURS, "other"), "gives": [
        {"enters_with": {"counters": [["+1/+1", {"toughness_of": "giver"}]]}}]}}]},
    "Fists of Flame": {"5a2282": body(
        {"draw": {}}, {"modify": {"what": FIRST, "gives": [{"add_keyword": "trample"}, {"add_pt": [{"happened": {"draws": "you"}}, 0]}]}}, targets=[permanent(CREATURE)])},
    "Sage's Reverie": {
        "a98d47": [when({"enters": "this"}, {"draw": {"count": {"count": AURA_ON_CREATURE}}})],
        "1750b2": [{"static": {"affects": "host", "gives": [{"add_pt": [{"count": AURA_ON_CREATURE}, {"count": AURA_ON_CREATURE}]}]}}]},
    "Forgotten Cellar": {"6dc7fe": [when(
        {"unlocks": {"what": "this_door"}},
        rules({"may_play": {"from": "graveyard", "what": {"not": LAND}}}, {"exiled_instead_of_graveyard": {"not": "token"}}))]},
    "The Council of Four": {
        "4d048d": [when({"draws": "any"}, {"draw": {}}, **{"nth": 2, "while": {"turn_of": "that_player"}})],
        "c70c96": [when({"casts_spell": {"who": "any"}}, "create a 2/2 white Knight creature token", **{"nth": 2, "while": {"turn_of": "that_player"}})]},
    "Singularity Rupture": {"a10fea": body(
        {"destroy": {"each": CREATURE}}, {"mill": {"who": FIRST, "count": {"half": {"of": {"count_sel": cards("library", who="whom")}}}}},
        targets=[target({"player": "any"}, min=0, max=99)])},
    "Auton Soldier": {"1179d7": [{"enters_as_copy": {"of": every(CREATURE, "other"), "except": [
        {"remove_supertype": "legendary"}, {"add_type": "artifact"}, {"add_keyword": "myriad"}]}}]},
    "Emeria Shepherd": {"56dd69": [when(
        {"enters": every(LAND, YOURS)},
        {"if": {"is": {"matches": ["that", {"subtype": "Plains"}]},
                "then": [{"may": {"do": [{"put_onto_battlefield": {"what": FIRST}}], "otherwise": [{"may": {"do": [{"return_to_hand": FIRST}]}}]}}],
                "else": [{"may": {"do": [{"return_to_hand": FIRST}]}}]}},
        targets=[grave(PERMANENT_CARD, {"not": LAND})])]},
    "Rise of the Witch-king": {"e6015b": body(
        {"sacrifice": {"who": "each_player", "what": CREATURE}},
        {"if": {"is": {"at_least": [{"count_sel": {"among": {"those": "moved", "what": YOURS}}}, 1]}, "then": [
            {"pick": {"from": cards("graveyard", every(PERMANENT_CARD, {"not": {"is": "last"}})), "up_to": True}}, {"put_onto_battlefield": {"what": "picked"}}]}})},
    "One with the Multiverse": {"d7b696": [rules(
        {"may_play": {"what": every({"not": LAND}, {"any_of": [{"in_zone": "hand"}, {"in_zone": "library"}]}), "free": True, "once": True}}, **{"if": "your_turn"})]},
    "Eladamri, Korvecdal": {"942c77": [activated(
        [{"mana": "{G}"}, "tap", {"tap_others": {"what": CREATURE, "count": 2}}],
        {"pick": {"from": {"together": [cards("hand"), top()]}, "reveal": True}},
        {"put_onto_battlefield": {"what": {"among": {"those": "picked", "what": CREATURE}}}}, **{"if": "your_turn"})]},
    "Thunderfoot Baloth": {"8c87c2": [
        {"static": {"affects": "this", "gives": [{"add_pt": [2, 2]}], "if": LIEUTENANT}},
        {"static": {"affects": every(CREATURE, "other", YOURS), "gives": [{"add_pt": [2, 2]}, {"add_keyword": "trample"}], "if": LIEUTENANT}}]},
    "Overpowering Attack": {"2e3a90": body(
        {"untap": {"each": every(CREATURE, YOURS, {"this_turn": {"attacks": "any"}})}},
        {"if": {"is": {"all": ["your_turn", {"during": ["precombat_main", "postcombat_main"]}]}, "then": [{"extra_phases": ["combat", "main"]}]}})},
    "Akiri, Fearless Voyager": {"6db47a": [activated(
        [{"mana": "{W}"}],
        {"pick": {"from": {"each": every(CREATURE, YOURS, {"has_attached": {"subtype": "Equipment"}})}, "up_to": True}},
        {"for_each": {"of": "picked", "do": [
            {"pick": {"from": {"each": every({"subtype": "Equipment"}, {"attached_to": "that"})}}}, {"unattach": "picked"},
            {"if": {"is": "done", "then": [{"tap": "that"}, {"modify": {"what": "that", "gives": [{"add_keyword": "indestructible"}]}}]}}]}})]},
    "Food Chain": {"216801": [activated(
        [{"exile": {"what": CREATURE, "from": "battlefield"}}],
        {"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"], "times": {"plus": [1, {"mana_value_of": "paid"}]}, "rule": {"only": {"spell": CREATURE}}}})]},
    "Single Combat": {"64eb09": body(
        "each player chooses a creature or planeswalker they control, then sacrifices the rest",
        rules({"cant_cast": {"what": {"any_of": [CREATURE, {"type": "planeswalker"}]}}}, who="each_player", until="end_of_your_next_turn"))},
    "Teferi, Master of Time": {
        "c605cd": [rules({"activates_as_instant": {"called": "loyalty", "of": "this"}})],
        "ab45ac": [activated([{"loyalty": -10}], {"extra_turn": "you"}, {"extra_turn": "you"})]},
    "Liliana of the Dark Realms": {
        "5ed697": [activated(
            [{"loyalty": -3}], {"choose": {"what": {"word": ["+X/+X", "-X/-X"]}}},
            {"if": {"is": {"chose": "+X/+X"}, "then": [{"modify": {"what": FIRST, "gives": [{"add_pt": [SWAMPS, SWAMPS]}]}}],
                    "else": [{"modify": {"what": FIRST, "gives": [{"add_pt": [{"times": [-1, SWAMPS]}, {"times": [-1, SWAMPS]}]}]}}]}},
            targets=[permanent(CREATURE)])],
        "812b3e": [activated([{"loyalty": -6}], {"emblem": {"text": "Swamps you control have \"tap: add {B}{B}{B}{B}\".", "abilities": [{"static": {
            "affects": every({"subtype": "Swamp"}, YOURS), "gives": [{"add_ability": activated(["tap"], {"add_mana": {"mana": ["{B}{B}{B}{B}"]}})}]}}]}})]},
    "Glimpse the Impossible": {"778ad1": body(
        {"exile": top(3)}, {"may_play": {"what": "last", "until": "end_of_turn"}},
        {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [
            {"put_into_graveyard": {"among": {"those": "last", "what": {"in_zone": "exile"}}}},
            {"create_token": {"token": "0/1 colorless Eldrazi Spawn creature token with \"Sacrifice ~: Add {C}.\"", "count": IN_GRAVEYARD}}]}})},
    "PuPu UFO": {"c54267": [activated([{"mana": "{3}"}], {"modify": {"what": "this", "gives": [{"set_pt": [{"count": every({"subtype": "Town"}, YOURS)}, None]}]}})]},
    "Brudiclad, Telchor Engineer": {"480d79": [when(
        {"step_begins": {"step": "begin_combat"}}, "create a 2/1 blue Phyrexian Myr artifact creature token",
        {"pick": {"from": {"each": every("token", YOURS)}, "up_to": True}},
        {"for_each": {"of": "picked", "do": [{"become_copy": {"what": {"except": [{"each": every("token", YOURS)}, "that"]}, "of": "that"}}]}})]},
    "Summon: Primal Odin": {"10361e": [when({"chapter": [2]}, {"modify": {"what": "this", "until": "forever", "gives": [{"add_ability": when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"lose_game": "that_player"})}]}})]},
    "Dragonhawk, Fate's Tempest": {"304097": [when(
        {"any_of": [{"enters": "this"}, {"attacks": "this"}]},
        {"exile": top({"count": every(CREATURE, YOURS, {"power_at_least": 4})})}, {"may_play": {"what": "last", "until": "your_next_end_step"}},
        {"later": {"when": {"step_begins": {"step": "end"}}, "do": [
            {"damage": {"amount": {"times": [2, {"count_sel": {"among": {"those": "last", "what": {"in_zone": "exile"}}}}]}, "to": "each_opponent"}}]}})]},
    "Leyline Tyrant": {"b74b51": [when(
        {"dies": "this"}, {"pay": {"cost": [{"mana_x_times": "{R}"}], "then": [{"when_you_do": body({"damage": {"amount": "x", "to": FIRST}}, targets=[target("any_target")])}]}})]},
    "Imposter Mech": {"0f854b": [{"enters_as_copy": {"of": every(CREATURE, THEIRS), "except": [
        {"set_types": ["artifact"]}, {"add_subtype": "Vehicle"}, {"add_keyword": {"crew": 3}}]}}]},
    "Sword of Light and Shadow": {"841495": [when(
        {"deals_damage": {"source": "host", "to": "player", "combat_only": True}},
        {"gain_life": {"amount": 3}}, {"may": {"do": [{"return_to_hand": FIRST}]}}, targets=[grave(CREATURE, min=0)])]},
    "Deep Gnome Terramancer": {"61a91e": [when(
        {"enters": every(LAND, THEIRS, {"not": {"this_turn": {"plays_land": {"who": "any"}}}})},
        {"may": {"do": [
            {"does": {"who": "you", "word": ONCE}}, {"pick": {"from": cards("library"), "what": {"subtype": "Plains"}, "search": True}},
            {"put_onto_battlefield": {"what": "last", "tapped": True}}, {"shuffle": "searched"}]}}, one_or_more=True, **NOT_YET)]},
    "Gonti, Night Minister": {
        "0e3c29": [when({"casts_spell": {"who": "any"}}, {"create_token": {"token": "Treasure", "who": "that_player"}},
                        **{"while": {"not": {"are_among": [{"owner_of": "that"}, "that_player"]}}})],
        "81f1f6": [when(
            {"deals_damage": {"source": CREATURE, "to": "opponent", "combat_only": True}},
            {"exile_face_down": {"what": top(who="that_player"), "seen_by": {"controller_of": "that"}}},
            {"may_play": {"what": "last", "who": {"controller_of": "that"}, "until": "forever", "any_mana": "type"}})]},
    "Plargg and Nassari": {"1e8700": [when(
        {"step_begins": {"step": "upkeep"}},
        {"dig_until": {"who": "each_player", "until": {"not": LAND}, "exile": True}},
        {"choose": {"what": {"player": "each_opponent"}}},
        {"pick": {"who": "chosen_player", "from": "last"}},
        {"cast": {"what": {"among": {"those": "rest", "what": {"not": LAND}}}, "count": 2}})]},
    "Brainstealer Dragon": {"859467": [when(
        {"enters": every({"not": LAND}, YOURS, {"owner": "opponent"})}, {"lose_life": {"who": {"owner_of": "that"}, "amount": {"mana_value_of": "that"}}})]},
    "Wrathful Red Dragon": {"da3121": [when(
        {"is_dealt_damage": every({"subtype": "Dragon"}, YOURS)}, {"damage": {"amount": "that_much", "from": "that", "to": FIRST}},
        targets=[target({"any_of": [{"player": "any"}, {"permanent": every(
            {"any_of": [CREATURE, {"type": "planeswalker"}, {"type": "battle"}]}, {"not": {"subtype": "Dragon"}})}]})])]},
    "Nine-Lives Familiar": {"2bc738": [when(
        {"dies": "this"},
        {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [
            {"put_onto_battlefield": {"what": "that", "yours": True, "counters": [["revival", minus({"counters_on": {"on": "this", "kind": "revival"}}, 1)]]}}]}},
        **{"if": {"matches": ["this", {"has_counter": "revival"}]}})]},
    "Zul Ashur, Lich Lord": {"fec958": [activated(
        ["tap"], {"may_play": {"what": FIRST, "until": "end_of_turn", "only_cast": True}}, targets=[grave({"subtype": "Zombie"}, CREATURE)])]},
    "Pact of the Serpent": {"f1b658": body(
        {"choose": {"what": "creature_type"}}, {"draw": {"who": FIRST, "count": SERPENT}}, {"lose_life": {"who": FIRST, "amount": SERPENT}},
        targets=[target({"player": "any"})])},
    "Squee, the Immortal": {"8c6753": [{"card": {"ways": [{"name": "from graveyard", "from": "graveyard"}, {"name": "from exile", "from": "exile"}]}}]},
    "Not of This World": {"5b5ad2": [{"change_cost": {"spells": "this", "by": -7, "targets": {"targets": {"permanent": every(CREATURE, YOURS, {"power_at_least": 7})}}}}]},
    "Nexus of Fate": {"bbacff": [{"instead_of_graveyard": {"what": "this", "to": "library"}}]},
    "Gogo, Mysterious Mime": {"ef231f": [when(
        {"step_begins": {"step": "begin_combat"}},
        {"may": {"do": [
            {"become_copy": {"what": "this", "of": FIRST, "until": "end_of_turn", "except": [{"set_name": "Gogo, Mysterious Mime"}]}},
            {"modify": {"what": {"together": ["this", FIRST]}, "gives": [{"add_pt": [2, 0]}, {"add_keyword": "haste"}, {"rule": "must_attack"}]}}]}},
        targets=[permanent(CREATURE, YOURS, "other")])]},
    "Quilled Greatwurm": {
        "bf4c1d": [when({"deals_damage": {"source": every(CREATURE, YOURS), "combat_only": True, "to": "anything"}},
                        {"put_counters": {"on": "that", "kind": "+1/+1", "count": "that_much"}}, **{"while": "your_turn"})],
        "b89de7": [{"card": {"ways": [{"name": "from graveyard", "from": "graveyard", "plus": [{"remove_counters": {"count": 6, "from": every(CREATURE, YOURS)}}]}]}}]},
    "Oblivion Sower": {"a8c21b": [when(
        {"casts_spell": {"what": "this"}}, {"exile": top(4, FIRST)},
        {"pick": {"from": cards("exile", every(LAND, {"not": "face_down"}), FIRST), "any_number": True}}, {"put_onto_battlefield": {"what": "picked", "yours": True}},
        targets=[target({"player": "opponent"})], **{"from": "stack"})]},
    "Lim-D\u00fbl's Vault": {"c57a27": body(
        {"repeat": {"times": 1, "do": [
            {"pick": {"from": top(5), "all": True}}, {"look_at": "picked"},
            {"pay": {"cost": [{"pay_life": 1}], "then": [{"put_on_library": {"what": "picked", "bottom": True, "ordered": True}}, "again"]}}]}},
        {"shuffle": "you"}, {"put_on_library": {"what": "picked", "ordered": True}})},
    "Perch Protection": {
        "b0bfc5": [{"card": {"optional_costs": [{"name": "gift", "cost": ["promise_opponent"]}]}}],
        "645228": body(
            {"if": {"is": {"paid": "gift"}, "then": [{"extra_turn": "promised"}, {"does": {"who": "you", "word": "gives a gift"}}]}},
            "create four 2/2 blue Bird creature tokens with flying",
            {"if": {"is": {"paid": "gift"}, "then": [
                {"phase_out": {"what": {"each": YOURS}}},
                rules("cant_gain_life", "cant_lose_life", {"protection": "any"}, until="your_next_turn")]}},
            {"exile": "this"}),
        "3e5114": []},
    "The Immortal Sun": {"151e8f": [rules({"cant_activate": {"what": {"type": "planeswalker"}, "called": "loyalty"}}, who="each_player")]},
    "Halvar, God of Battle": {
        "3917bf": [{"static": {"affects": every(CREATURE, YOURS, {"has_attached": AURA_OR_EQUIPMENT}), "gives": [{"add_keyword": "double_strike"}]}}],
        "5acd7b": [when(
            {"step_begins": {"step": "begin_combat", "whose": "any"}}, {"may": {"do": [{"attach": {"what": FIRST, "to": SECOND}}]}},
            targets=[permanent(AURA_OR_EQUIPMENT, {"attached_to": {"each": every(CREATURE, YOURS)}}), permanent(CREATURE, YOURS)])]},
    "Alandra, Sky Dreamer": {"b7f037": [when(
        {"draws": "you"}, {"modify": {"what": {"together": ["this", {"each": every({"subtype": "Drake"}, YOURS)}]}, "gives": [
            {"add_pt": [{"hand_size_of": "you"}, {"hand_size_of": "you"}]}]}}, nth=5)]},
    "Twilight Diviner": {"711a1f": [when(
        {"enters": every(CREATURE, "other", YOURS, {"any_of": [{"cast_from": ["graveyard"]}, {"this_turn": {"moves": {"what": "any", "from": "graveyard", "to": "battlefield"}}}]})},
        {"pick": {"from": "those"}}, {"create_copy": {"of": "picked"}}, one_or_more=True, once_per_turn=True)]},
    "Animist's Awakening": {
        "f8b994": body(
            {"reveal": top("x")}, {"pick": {"from": top("x"), "what": LAND, "all": True}}, {"put_onto_battlefield": {"what": "picked", "tapped": True}},
            {"if": {"is": {"at_least": [{"count_sel": cards("graveyard", INSTANT_OR_SORCERY)}, 2]}, "then": [{"untap": "last"}]}},
            {"put_on_library": {"what": "rest", "bottom": True, "random": True}}),
        "01f440": []},
    "Gwenom, Remorseless": {"316210": [when(
        {"attacks": "this"}, rules({"sees_top_card": {}}, {"may_play": {"from": "library", "what": LAND}},
                                   {"may_play": {"from": "library", "what": {"not": LAND}, "cost": [{"pay_life": {"mana_value_of": "this"}}]}}))]},
    "Kozilek, the Broken Reality": {"ec4c05": [when(
        {"casts_spell": {"what": "this"}},
        {"pick": {"who": FIRST, "from": cards("hand", who="that_player"), "count": 2}},
        {"for_each": {"of": FIRST, "do": [
            {"manifest": {"what": {"among": {"those": "picked", "what": {"owned_by": "that_player"}}}, "who": "that_player"}}, {"add_up": {"count_sel": "last"}}]}},
        {"draw": {"count": {"added_up": FIRST}}}, targets=[target({"player": "any"}, min=0, max=2)], **{"from": "stack"})]},
    "Agitator Ant": {"7f2fa8": [when(
        {"step_begins": {"step": "end"}},
        {"pick": {"who": "each_player", "from": {"each": every(CREATURE, {"controlled_by": "that_player"})}, "up_to": True}},
        {"for_each": {"of": "picked", "do": [
            {"put_counters": {"on": "that", "kind": "+1/+1", "count": 2}},
            {"if": {"is": "done", "then": [{"modify": {"what": "that", "gives": [{"combat": "goaded"}], "until": "your_next_turn"}}]}}]}})]},
    "Inscription of Abundance": {"4c95f1": {"modes": [
        {"targets": [permanent(CREATURE)], "effects": [{"put_counters": {"on": FIRST, "kind": "+1/+1", "count": 2}}]},
        {"targets": [target({"player": "any"})], "effects": [
            {"gain_life": {"who": FIRST, "amount": {"greatest": {"of": {"each": every(CREATURE, {"controlled_by": FIRST})}, "what": "power"}}}}]},
        {"targets": [permanent(CREATURE, YOURS), permanent(CREATURE, {"not": YOURS})], "effects": [{"fight": [FIRST, SECOND]}]}],
        "choose": {"if": {"is": "kicked", "then": 3, "else": 1}}, "at_least": {"if": {"is": "kicked", "then": 0, "else": 1}}}},
    "Mimic Vat": {"ef0f6d": [when(
        {"dies": every(CREATURE, {"not": "token"})},
        {"may": {"do": [{"exile": "that"}, {"if": {"is": FOUND, "then": [
            {"put_into_graveyard": {"except": [cards("exile", "exiled_with_this", "each_player"), "last"]}}]}}]}})]},
    "Tinybones, Bauble Burglar": {
        "7b8146": [when({"discards_one": {"who": "opponent", "what": "any"}}, {"exile": {"among": {"those": "that", "what": {"in_zone": "graveyard"}}}}, {"put_counters": {"on": "last", "kind": "stash"}})],
        "84ee7b": [rules({"may_play": {"from": "exile", "what": every({"has_counter": "stash"}, {"not": {"owner": "you"}}), "anyones": True, "any_mana": "type"}}, **{"if": "your_turn"})]},
    "Armored Skyhunter": {"5dd5ab": [when(
        {"attacks": "this"}, {"pick": {"from": top(6), "what": AURA_OR_EQUIPMENT, "up_to": True}}, {"put_onto_battlefield": {"what": "picked"}},
        {"put_on_library": {"what": "rest", "bottom": True, "random": True}},
        {"for_each": {"of": {"among": {"those": "picked", "what": every({"subtype": "Equipment"}, "on_battlefield")}}, "do": [
            {"may": {"do": [{"pick": {"from": {"each": every(CREATURE, YOURS)}}}, {"attach": {"what": "that", "to": "picked"}}]}}]}})]},
    "Tempt with Discovery": {"b3a0ab": body(
        FETCH, PUT, {"may": {"who": "each_opponent", "do": [{"pick": {"who": "that_player", "from": cards("library", who="that_player"), "what": LAND, "search": True}}, PUT]}},
        {"for_each": {"of": "agreed", "do": [FETCH, PUT]}}, {"shuffle": "searched"})},
    "The Last Agni Kai": {"c00506": body(
        {"fight": [FIRST, SECOND]}, {"add_mana": {"mana": ["{R}"], "times": {"excess_on": SECOND}}}, targets=[permanent(CREATURE, YOURS), permanent(CREATURE, THEIRS)]),
        "fcf092": body(rules({"keeps_mana": ["R"]}, until="end_of_turn"))},
    "Volatile Stormdrake": {
        "931bb4": [{"keywords": ["flying", {"hexproof_from": {"any_of": ["activated_ability", "triggered_ability"]}}]}],
        "d1f2b1": [when(
            {"enters": "this"}, {"exchange_control": ["this", FIRST]},
            {"if": {"is": "done", "then": [
                {"get_counters": {"kind": "energy", "count": 4}},
                {"pay": {"cost": [{"pay_counters": {"kind": "energy", "count": {"mana_value_of": FIRST}}}], "else": [{"sacrifice_objects": FIRST}]}}]}}, targets=[permanent(CREATURE, THEIRS)])]},
    "Sunforger": {"7d2118": [activated(
        [{"mana": "{R}{W}"}, {"unattach": {"what": "this"}}],
        {"pick": {"from": cards("library"), "what": every({"any_of": [{"color": "R"}, {"color": "W"}]}, {"type": "instant"}, {"mana_value_at_most": 4}), "search": True}},
        {"cast": {"what": "picked"}}, {"shuffle": "you"})]},
    "Port Razer": {"8686c3": [{"static": {"affects": "this", "gives": [{"combat": {"cant_attack": {"player": ATTACKED_BY_THIS}}}]}}]},
    "Bloodthirster": {"8686c3": [{"static": {"affects": "this", "gives": [{"combat": {"cant_attack": {"player": ATTACKED_BY_THIS}}}]}}]},
    "Gix, Yawgmoth Praetor": {"a534da": [activated(
        [{"mana": "{4}{B}{B}{B}"}, {"discard": {"count": "x"}}],
        {"exile": top("x", FIRST)}, {"cast": {"what": "last", "play": True}}, targets=[target({"player": "opponent"})])]},
    "Nashi, Moon Sage's Scion": {"f40617": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}},
        {"exile": top(1, "each_player")}, {"may_play": {"what": "last", "count": 1, "cost": [{"pay_life": {"mana_value_of": "this"}}]}})]},
    # "Those cards": Flameskull is one of them.
    "Flameskull": {"beddd9": [when(
        {"dies": "this"}, {"exile": "this"},
        {"if": {"is": {"at_least": [{"count_sel": "moved"}, 1]}, "then": [
            {"pick": {"from": "last", "all": True}}, {"exile": top()},
            {"may_play": {"what": {"together": ["picked", "last"]}, "count": 1, "until": "end_of_your_next_turn"}}]}})]},
    "Locke, Treasure Hunter": {"ff95e3": [when(
        {"attacks": "this"}, {"mill": {"who": "each_player", "count": 1}}, {"pick": {"from": "last", "all": True}},
        {"if": {"is": {"at_least": [{"count_sel": {"among": {"those": "picked", "what": LAND}}}, 1]}, "then": ["create a Treasure token"]}},
        {"may_play": {"what": "picked", "count": 1, "only_cast": True}})]},
    "Hit the Mother Lode": {"dacb99": body(
        {"dig_until": {"until": every({"not": LAND}, {"mana_value_at_most": 10}), "exile": True}},
        {"if": {"is": FOUND, "then": [{"add_up": {"plus": [10, {"times": [-1, {"mana_value_of": "last"}]}]}}]}},
        {"cast": {"what": "last", "spell": {"mana_value_at_most": 10}}}, {"return_to_hand": {"except": ["dug", "rest"]}},
        {"put_on_library": {"what": "rest", "bottom": True, "random": True}}, {"does": {"who": "you", "word": "discovers", "amount": 10}},
        {"create_token": {"token": "Treasure token", "tapped": True, "count": {"added_up": "you"}}})},
    "Winter's Chill": {
        "41ef54": [{"card": {"additional_costs": [{"x_at_most": {"count": every({"supertype": "snow"}, LAND, YOURS)}}]}}],
        "c3fdf9": body({"for_each": {"of": FIRST, "do": [{"pay": {"who": {"controller_of": "that"}, "cost": "{2}", "else": [
            {"pay": {"who": {"controller_of": "that"}, "cost": "{1}", "then": [
                {"change_damage": {"how": {"to": {"permanents": {"is": "that"}}, "combat": True, "prevent": "that_much"}, "until": "end_of_combat"}},
                {"change_damage": {"how": {"from": {"is": "that"}, "combat": True, "prevent": "that_much"}, "until": "end_of_combat"}}],
                "else": [{"later": {"when": {"step_begins": {"step": "end_combat", "whose": "any"}}, "do": [{"destroy": "that"}]}}]}}]}}]}},
            targets=[permanent(CREATURE, "attacking", min="x", max="x")])},
    "Open the Way": {"98681c": [{"card": {"additional_costs": [{"x_at_most": {"count_sel": "each_player"}}]}}]},
    "Soul Immolation": {"7586a3": [{"card": {"additional_costs": [
        {"add_counters": {"kind": "-1/-1", "count": "x", "on": CREATURE}}, {"named": "blights"},
        {"x_at_most": {"greatest": {"of": {"each": every(CREATURE, YOURS)}, "what": "toughness"}}}]}}]},
    "Mortarion, Daemon Primarch": {"9d29b3": [when({"step_begins": {"step": "end"}}, {"pay": {
        "cost": [{"mana": "{X}"}, {"x_at_most": {"total_of": {"loses_life": "you"}}}],
        "then": [{"create_token": {"token": "2/2 black Astartes Warrior creature token with menace", "count": "x"}}]}})]},
    "Shanna, Purifying Blade": {"2901eb": [when({"step_begins": {"step": "end"}}, {"pay": {
        "cost": [{"mana": "{X}"}, {"x_at_most": {"total_of": {"gains_life": "you"}}}], "then": [{"draw": {"count": "x"}}]}})]},
    "Mister Negative": {"64c888": [when(
        {"enters": "this"}, {"may": {"do": [{"exchange_life": ["you", FIRST]}, {"draw": {"count": {"done_to": "you"}}}]}},
        targets=[target({"player": "opponent"})])]},
    "Profane Transfusion": {"2c54c3": body(
        {"exchange_life": [FIRST, SECOND]},
        {"create_token": {"token": "0/0 colorless Horror artifact creature token", "except": [{"set_pt": [difference(BOTH), difference(BOTH)]}]}},
        targets=[target({"player": "any"}), target({"player": "any"}, another=True)])},
    "Psychic Transfer": {"16c338": body(
        {"if": {"is": {"at_least": [5, difference({"together": ["you", FIRST]})]}, "then": [{"exchange_life": ["you", FIRST]}]}},
        targets=[target({"player": "any"})])},
    "Mikey & Mona, Mutant Sitters": {"e50fbe": [{"triggered": {"when": {"enters": "this"}, "do": each_apart(
        [{"pick": {"who": FIRST, "from": {"each": every(CREATURE, {"controlled_by": FIRST})}}}, {"put_counters": {"on": "picked", "kind": "+1/+1", "count": 2}}],
        [{"pick": {"who": FIRST, "from": cards("graveyard", {"any_of": [CREATURE, LAND]}, FIRST)}}, {"return_to_hand": "picked"}])}}]},
    "Casey & Raph, Hotheads": {"078eb8": [{"triggered": {"when": {"enters": "this"}, "do": each_apart(
        [{"exile": top(1, FIRST)}, {"may_play": {"what": "last", "who": FIRST, "free": True, "until": "your_next_end_step"}}],
        [{"create_token": {"token": "Treasure token", "who": FIRST, "count": 2}}])}}]},
    "Hellkite Courser": {"107912": [when(
        {"enters": "this"}, {"may": {"do": [
            {"pick": {"from": cards("command", every("commander", {"owner": "you"}))}}, {"put_onto_battlefield": {"what": "last"}},
            {"modify": {"what": "last", "until": "forever", "gives": [{"add_keyword": "haste"}]}},
            {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [
                {"put_into_command_zone": {"among": {"those": "last", "what": "on_battlefield"}}}]}}]}})]},
    # The revealed card is the one that is asked about.
    "Counterbalance": {"fd4add": [when(
        {"casts_spell": {"who": "opponent"}},
        {"may": {"do": [{"reveal": top()}, {"if": {"is": {"matches": ["last", {"shares": {"what": "mana_value", "with": "that"}}]}, "then": [{"counter": "that"}]}}]}})]},
    "Emrakul's Evangel": {"ea9f18": [activated(
        ["tap", "sacrifice_this", {"sacrifice": {"what": every(CREATURE, "other", {"not": {"subtype": "Eldrazi"}}), "count": "x"}}],
        {"create_token": {"token": "3/2 colorless Eldrazi Horror creature token", "count": {"plus": [1, {"count_sel": {"among": {"those": "paid", "what": CREATURE}}}]}}})]},
    # It also triggers if nothing was tapped, with X = 0.
    "Teferi Akosa of Zhalfir": {"d0a8b6": [activated(
        [{"loyalty": -3}], {"pick": {"from": {"each": every(CREATURE, {"not": "tapped"}, YOURS)}, "any_number": True}}, {"tap": "picked"},
        {"does": {"word": "taps any number"}},
        {"when_you_do": body({"shuffle_into_library": FIRST}, targets=[
            permanent({"not": LAND}, THEIRS, {"mana_value_at_most": {"count_sel": "picked"}})])})]},
    # "If you do" is about saying yes (rule 118.12): the artifact may be regenerated.
    "Floral Spuzzem": {"9f24ef": [when(
        {"unblocked": "this"},
        {"may": {"do": [{"destroy": FIRST}, {"modify": {"what": "this", "gives": [{"rule": "no_combat_damage"}]}}]}},
        targets=[permanent(ARTIFACT, {"controlled_by": "that_player"})])]},
    "Amy Rose": {"012bab": [when(
        {"attacks": "this"}, {"attach": {"what": FIRST, "to": "this"}}, {"modify": {"what": SECOND, "gives": [{"add_pt": [{"power_of": "this"}, 0]}]}},
        targets=[permanent({"subtype": "Equipment"}, min=0), permanent(CREATURE, "attacking", "other", min=0, another=True)])]},
    "Powerbalance": {"8e7618": [when(
        {"casts_spell": {"who": "opponent"}},
        {"may": {"do": [{"reveal": top()}, {"cast": {"what": "last", "free": True, "spell": {"shares": {"what": "mana_value", "with": "that"}}}}]}})]},
    "Settle the Wreckage": {"73d266": body(
        {"exile": {"each": every(CREATURE, "attacking", {"controlled_by": FIRST})}},
        {"may": {"who": FIRST, "do": [
            {"pick": {"who": FIRST, "from": cards("library", who=FIRST), "what": BASIC_LAND, "search": True, "count": {"count_sel": "moved"}}},
            {"put_onto_battlefield": {"what": "last", "tapped": True}}, {"shuffle": "searched"}]}},
        targets=[target({"player": "any"})])},
    "Temple of the Dragon Queen": {"8def06": [{"as_enters": [
        {"if": {"is": {"not": {"at_least": [{"count": every({"subtype": "Dragon"}, YOURS)}, 1]}}, "then": [
            {"pay": {"cost": [{"reveal": {"what": {"subtype": "Dragon"}}}], "else": [{"enter": {"tapped": True}}]}}]}}]}]},
    "Momentous Fall": {"d980c3": body({"draw": {"count": {"power_of": "paid"}}}, {"gain_life": {"amount": {"toughness_of": "paid"}}})},
    "The Lord of Pain": {"3d59ee": [when(
        {"casts_spell": {"who": "any"}}, {"damage": {"amount": {"mana_value_of": "that"}, "to": FIRST}}, nth=1,
        targets=[target({"player_who": {"one_of": {"except": ["each_player", "that_player"]}}})])]},
    "Wrathful Raptors": {"c03180": [when(
        {"is_dealt_damage": every({"subtype": "Dinosaur"}, YOURS)}, {"damage": {"amount": "that_much", "from": "that", "to": FIRST}},
        targets=[target(ANY_TARGET_BUT_DINOSAURS)])]},
    "Fangs of Kalonia": {
        "fed51c": body(*twice(FIRST), targets=[permanent(CREATURE, YOURS)]),
        "82d432": body(*twice({"each": every(CREATURE, YOURS)}))},
    "Rakdos, Lord of Riots": {"baa48e": [{"card": {"cast_if": did({"loses_life": "opponent"})}}]},
    "Ancient Bronze Dragon": {"e0b085": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"roll_dice": {"sides": 20}},
        {"when_you_do": body({"put_counters": {"on": FIRST, "kind": "+1/+1", "count": "rolled"}}, targets=[permanent(CREATURE, min=0, max=2)])})]},
    "Ashiok, Dream Render": {"a4b891": [rules("cant_make_themselves_search", who="each_opponent")]},
    "Mari, the Killing Quill": {"9e61c9": [{"static": {
        "affects": every({"any_of": [{"subtype": x} for x in ("Assassin", "Mercenary", "Rogue")]}, YOURS),
        "gives": [{"add_keyword": "deathtouch"}, {"add_ability": when(
            {"deals_damage": {"source": "this", "to": "player", "combat_only": True}},
            {"may": {"do": [
                {"pick": {"from": cards("exile", every({"has_counter": "hit"}, {"owned_by": "that_player"}), "each_player")}},
                {"remove_counters": {"from": "picked", "kind": "hit"}},
                {"if": {"is": {"at_least": ["counters_removed", 1]}, "then": [{"draw": {}}, {"create_token": {"token": "Treasure token", "count": 2}}]}}]}})}]}}]},
    "Tamiyo, Field Researcher": {"a2c60c": [activated(
        [{"loyalty": 1}], {"later": {"when": {"deals_damage": {"source": {"is": FIRST}, "to": "anything", "combat_only": True}},
                                     "until": "your_next_turn", "every": True, "do": [{"draw": {}}]}},
        targets=[permanent(CREATURE, min=0, max=2)])]},
    "Gilded Drake": {"938bf2": [when(
        {"enters": "this"}, {"exchange_control": ["this", FIRST]},
        {"if": {"is": {"not": {"at_least": [{"count_sel": "last"}, 1]}}, "then": [{"sacrifice_objects": "this"}]}},
        targets=[permanent(CREATURE, THEIRS, min=0, resolves_without=True)])]},
    "Urza's Bauble": {"ce127d": [activated(
        ["tap", "sacrifice_this"], {"pick": {"from": cards("hand", who=FIRST), "random": True}}, {"look_at": "picked"},
        "you draw a card at the beginning of the next turn's upkeep", targets=[target({"player": "any"})])]},
    "Mana Sculpt": {"ede890": body(
        {"counter": FIRST}, {"if": {"is": {"at_least": [{"count": every({"subtype": "Wizard"}, YOURS)}, 1]}, "then": [
            {"later": {"when": MAIN, "do": [{"add_mana": {"mana": ["{C}"], "times": {"mana_spent_on": FIRST}}}]}}]}},
        targets=[target({"spell": "any"})])},
    "Spectacular Showdown": {"cdaf18": body(*showdown(FIRST), targets=[permanent(CREATURE)]), "473029": body(*showdown({"each": CREATURE}))},
    "Witch-king of Angmar": {"a908f3": [when(
        DEALT_TO_YOU, {"sacrifice": {"who": "each_opponent", "what": CREATURE, "among": {"each": every(CREATURE, {"this_turn": DEALT_TO_YOU})}}}, "the Ring tempts you", one_or_more=True)]},
    "Ethersworn Canonist": {"ae4cca": [rules({"cant_cast": {"what": {"not": ARTIFACT}, "limit": 1}}, who="each_player")]},
    "Expel the Interlopers": {"b79fcb": body(
        {"choose": {"what": {"number": [0, 10]}}}, {"destroy": {"each": every(CREATURE, {"power_at_least": "chosen_number"})}})},
    "Court of Cunning": {"300f05": [when(
        {"step_begins": {"step": "upkeep"}},
        {"mill": {"who": FIRST, "count": {"if": {"is": {"has_title": {"who": "you", "title": "monarch"}}, "then": 10, "else": 2}}}},
        targets=[target({"player": "any"}, min=0, max=99)])]},
    "Aetherspouts": {"bb3b4f": body(
        {"pick": {"who": {"owner_of": {"each": every(CREATURE, "attacking")}},
                  "from": {"each": every(CREATURE, "attacking", {"owned_by": "that_player"})}, "any_number": True}},
        {"put_on_library": {"what": "picked"}}, {"put_on_library": {"what": "rest", "bottom": True}})},
    "Eclipsed Realms": {
        "95a7d1": [{"as_enters": [{"choose": {"what": {"creature_types": ["Elemental", "Elf", "Faerie", "Giant", "Goblin", "Kithkin", "Merfolk", "Treefolk"]}}}]}],
        "3a34db": [activated(["tap"], {"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"], "rule": {
            "only": {"any_of": [{"spell": {"chosen": "creature_type"}}, {"ability": {"chosen": "creature_type"}}]}}}})]},
    "Tishana's Tidebinder": {"807b7b": [when(
        {"enters": "this"}, {"counter": FIRST},
        {"if": {"is": {"matches": ["last", {"any_of": [ARTIFACT, CREATURE, {"type": "planeswalker"}]}]}, "then": [
            modify("last", "lose_all_abilities", until={"while_this": "any"})]}},
        targets=[target({"ability": "any"}, min=0)])]},
    "Domri, Anarch of Bolas": {"c2c643": [activated(
        [{"loyalty": 1}], {"add_mana": {"mana": ["{R}", "{G}"]}}, rules({"spells_cant_be_countered": CREATURE}, until="end_of_turn"))]},
    "Repulsive Mutation": {"6e952c": body(
        {"put_counters": {"on": FIRST, "kind": "+1/+1", "count": "x"}},
        {"pay": {"who": {"controller_of": SECOND}, "cost": "{1}", "times": {"greatest": {"of": {"each": every(CREATURE, YOURS)}, "what": "power"}},
                 "else": [{"counter": SECOND}]}},
        targets=[permanent(CREATURE, YOURS), target({"spell": "any"}, min=0)])},
    "Kozilek's Unsealing": {"750f6f": [when(
        {"casts_spell": {"what": every(CREATURE, {"mana_value_at_least": 4}, {"mana_value_at_most": 6})}},
        'create two 0/1 colorless Eldrazi Spawn creature tokens with "Sacrifice ~: Add {C}."')]},
    "Lich-Knights' Conquest": {"a4b555": body(
        {"pick": {"from": {"each": every({"any_of": [ARTIFACT, ENCHANTMENT, "token"]}, YOURS)}, "any_number": True}}, {"sacrifice_objects": "picked"},
        {"pick": {"from": cards("graveyard", CREATURE), "count": {"count_sel": "moved"}}}, {"put_onto_battlefield": {"what": "last"}})},
    "Magewright's Stone": {"3d9fe0": [activated([{"mana": "{1}"}, "tap"], {"untap": FIRST}, targets=[permanent(CREATURE, "has_tap_ability")])]},
    "Lost Monarch of Ifnir": {"b456f5": [when(
        {"step_begins": {"step": "postcombat_main"}}, {"mill": {"count": 3}}, "you may return a creature card from your graveyard to your hand",
        **{"nth": 1, "if": did({"deals_damage": {"source": {"subtype": "Zombie"}, "to": "player", "combat_only": True}})})]},
    "Dance of the Manse": {"773f3d": body(
        {"if": {"is": {"at_least": ["x", 6]}, "then": [{"put_onto_battlefield": {"what": FIRST, "gives": [{"add_type": "creature"}, {"set_pt": [4, 4]}]}}],
                "else": [{"put_onto_battlefield": {"what": FIRST}}]}},
        targets=[grave({"any_of": [ARTIFACT, every(ENCHANTMENT, {"not": {"subtype": "Aura"}})]}, {"mana_value_at_most": "x"}, min=0, max="x")])},
    "The Warring Triad": {"6de331": [activated(
        ["tap", {"mill": 1}], {"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"], "who": FIRST}}, targets=[target({"player": "any"})])]},
    "Angel of Destiny": {"7f5e60": [when(
        {"step_begins": {"step": "end"}}, {"lose_game": ATTACKED_BY_THIS}, **{"if": MUCH_LIFE})]},
    "Sovereign Okinec Ahau": {"d47590": [when(
        {"attacks": "this"}, {"for_each": {"of": {"each": every(CREATURE, YOURS, "more_than_base_power")}, "do": [{"put_counters": {
            "on": "that", "kind": "+1/+1", "count": {"plus": [{"power_of": "that"}, {"times": [-1, {"base_power_of": "that"}]}]}}}]}})]},
    "Lifeblood Hydra": {"366b84": [when({"dies": "this"}, {"gain_life": {"amount": {"power_of": "that"}}}, {"draw": {"count": {"power_of": "that"}}})]},
    "Doppelgang": {"4a2586": body(
        {"for_each": {"of": FIRST, "do": [{"create_copy": {"of": "that", "count": "x"}}]}}, targets=[target({"permanent": "any"}, min="x", max="x")])},
    "Maze's End": {"dbff17": [activated(
        [{"mana": "{3}"}, "tap", "return_this"], "search your library for a Gate card, put it onto the battlefield, then shuffle",
        {"if": {"is": {"at_least": [{"kinds": {"of": {"each": every({"subtype": "Gate"}, YOURS)}, "what": "name"}}, 10]}, "then": ["you win the game"]}})]},
    "Ajani, Strength of the Pride": {
        "95a31c": [activated([{"loyalty": 1}], {"gain_life": {"amount": {"plus": [{"count": every({"type": t}, YOURS)} for t in ("creature", "planeswalker")]}}})],
        "ff7853": [activated([{"loyalty": 0}], {"if": {"is": MUCH_LIFE, "then": [
            {"exile": {"together": ["this", {"each": every({"any_of": [ARTIFACT, CREATURE]}, THEIRS)}]}}]}})]},
    "Keen Duelist": {"761b6a": [when(
        {"step_begins": {"step": "upkeep"}}, {"reveal": {"together": [top(), top(who=FIRST)]}},
        {"lose_life": {"amount": {"mana_value_of": top(who=FIRST)}}}, {"lose_life": {"who": FIRST, "amount": {"mana_value_of": top()}}},
        {"return_to_hand": {"together": [top(), top(who=FIRST)]}}, targets=[target({"player": "opponent"})])]},
    "Render Silent": {"684c2f": body({"counter": FIRST}, rules({"cant_cast": {}}, who={"controller_of": FIRST}), targets=[target({"spell": "any"})])},
    "Tiamat": {"68461c": [when(
        {"enters": "this"}, {"pick": {"from": cards("library"), "what": every({"subtype": "Dragon"}, {"not": {"named": "Tiamat"}}), "search": True, "count": 5,
                                      "up_to": True, "reveal": True, "limit": {"different": "name"}}},
        {"return_to_hand": "last"}, {"shuffle": "you"}, **{"if": "was_cast"})]},
    "Thundermane Dragon": {"e2e084": [rules({"may_play": {
        "from": "library", "what": every(CREATURE, {"power_at_least": 4}, {"not": LAND}), "gives": [{"add_keyword": "haste"}]}})]},
    "Lavinia, Azorius Renegade": {"95a657": [rules({"cant_cast": {"what": every(
        {"not": CREATURE}, {"mana_value_at_least": {"plus": [{"count": every(LAND, {"controlled_by": "that_player"})}, 1]}})}}, who="each_opponent")]},
    "Splash Portal": {"57421b": body(
        {"exile": FIRST}, {"put_onto_battlefield": {"what": "last"}},
        {"if": {"is": {"matches": ["last", {"any_of": [{"subtype": x} for x in ("Bird", "Frog", "Otter", "Rat")]}]}, "then": [{"draw": {}}]}},
        targets=[permanent(CREATURE, YOURS)])},
    "Treasure Map": {"b1d511": [activated(
        [{"mana": "{1}"}, "tap"], {"scry": 1}, {"put_counters": {"on": "this", "kind": "landmark"}},
        {"if": {"is": {"at_least": [{"counters_on": {"on": "this", "kind": "landmark"}}, 3]}, "then": [
            {"remove_counters": {"from": "this", "kind": "landmark", "count": {"counters_on": {"on": "this", "kind": "landmark"}}}},
            {"transform": "this"}, "create three Treasure tokens"]}})]},
    "Witch's Oven": {"09c5d2": [activated(
        ["tap", {"sacrifice": {"what": CREATURE}}],
        {"if": {"is": {"at_least": [{"toughness_of": "paid"}, 4]}, "then": ["create two Food tokens"], "else": ["create a Food token"]}})]},
    "Nuclear Fallout": {"95e6c6": body(
        modify({"each": CREATURE}, {"add_pt": [{"times": [-2, "x"]}, {"times": [-2, "x"]}]}), {"get_counters": {"who": "each_player", "kind": "rad", "count": "x"}})},
    "Autumn's Veil": {"df0b22": body(
        rules({"cant_be_countered": {"what": {"spell": "any"}, "by": BLUE_OR_BLACK_SPELLS}}),
        modify({"each": every(CREATURE, YOURS)}, {"cant_be_target_of": BLUE_OR_BLACK_SPELLS}))},
    "Light-Paws, Emperor's Voice": {"12b6eb": [when(
        {"enters": every({"subtype": "Aura"}, YOURS)},
        {"may": {"do": [
            {"pick": {"from": cards("library"), "search": True, "what": every(
                {"subtype": "Aura"}, {"mana_value_at_most": {"mana_value_of": "that"}},
                {"not": {"shares": {"what": "name", "with": {"each": every({"subtype": "Aura"}, YOURS)}}}})}},
            {"put_onto_battlefield": {"what": "last", "attached_to": "this"}}, {"shuffle": "you"}]}},
        **{"if": {"matches": ["that", {"cast_from": ["hand", "graveyard", "exile", "library", "command"]}]}})]},
    "Ramos, Dragon Engine": {"192995": [when(
        {"casts_spell": {}}, {"put_counters": {"on": "this", "kind": "+1/+1", "count": {"kinds": {"of": "that", "what": "color"}}}})]},
    "Continue?": {"fa89ba": body({"put_onto_battlefield": {"what": FIRST}}, targets=[grave(
        CREATURE, {"this_turn": {"moves": {"what": "any", "from": "battlefield", "to": "graveyard"}}}, min=0, max=4)])},
    "Forth Eorlingas!": {"7153f4": body("create X 2/2 red Human Knight creature tokens with trample and haste"), "013d47": body(
        {"later": {"when": {"deals_damage": {"source": every(CREATURE, YOURS), "to": "player", "combat_only": True}}, "until": "end_of_turn", "every": True,
                   "do": ["you become the monarch"]}})},
    "Windgrace's Judgment": {"a88cec": body(
        {"destroy": FIRST}, targets=[permanent({"not": LAND}, THEIRS, min=0, max=99, limit={"different": "controller"})])},
    "Crawling Sensation": {"b4d0df": [when(
        {"moves": {"what": every(LAND, {"not": "token"}, {"owner": "you"}), "to": "graveyard"}}, "create a 1/1 green Insect creature token",
        one_or_more=True, nth=1)]},
    "Riverchurn Monument": {"83014a": [activated(
        [{"mana": "{2}{U}{U}"}, "tap"], {"mill": {"who": FIRST, "count": {"count_sel": cards("graveyard", who="whom")}}},
        targets=[target({"player": "any"}, min=0, max=99)], called="exhaust", only_once=True)]},
    "Hazel of the Rootbloom": {"01c36c": [when(
        {"step_begins": {"step": "end"}},
        {"create_copy": {"of": FIRST, "count": {"if": {"is": {"matches": [FIRST, {"subtype": "Squirrel"}]}, "then": 2, "else": 1}}}},
        targets=[permanent("token", YOURS)])]},
    "Rottenmouth Viper": {"c7662b": [when(
        {"any_of": [{"enters": "this"}, {"attacks": "this"}]}, {"put_counters": {"on": "this", "kind": "blight"}},
        {"repeat": {"times": {"counters_on": {"on": "this", "kind": "blight"}}, "do": [
            {"pay": {"who": "each_opponent", "cost": [{"one_of": [[{"sacrifice": {"what": {"not": LAND}}}], [{"discard": {}}]]}],
                     "else": [{"lose_life": {"who": "that_player", "amount": 4}}]}}]}})]},
    "Conspicuous Snoop": {"41da85": [TOP_ABILITIES({"subtype": "Goblin"})]},
    "Skill Borrower": {"1e3f2b": [TOP_ABILITIES({"any_of": [ARTIFACT, CREATURE]})]},
    "Crown of Convergence": {
        "c38db2": [{"static": {"affects": every(CREATURE, YOURS, {"shares": {"what": "color", "with": top()}}), "gives": [{"add_pt": [1, 1]}],
                               "if": {"matches": [top(), CREATURE]}}}],
        "24d7ac": [activated([{"mana": "{G}{W}"}], {"put_on_library": {"what": top(), "bottom": True}})]},
    "Vampire Nocturnus": {"9f03a4": [{"static": {
        "affects": {"any_of": ["this", every({"subtype": "Vampire"}, CREATURE, YOURS)]}, "gives": [{"add_pt": [2, 1]}, {"add_keyword": "flying"}],
        "if": {"matches": [top(), {"color": "B"}]}}}]},
    "Serra Paragon": {"423959": [rules({"may_play": {
        "from": "graveyard", "what": {"any_of": [LAND, every(PERMANENT_CARD, {"mana_value_at_most": 3})]}, "once": True, "gives": [{"add_ability": when(
            {"dies": "this"}, {"exile": "that"}, "you gain 2 life")}]}}, **{"if": "your_turn"})]},
    "On Wings of Gold": {"a2cf97": [{"static": {
        "affects": every(CREATURE, YOURS, {"any_of": [{"subtype": "Zombie"}, "token"]}), "gives": [{"add_pt": [1, 1]}, {"add_keyword": "flying"}]}}]},
    "Dalkovan Encampment": {"a26a56": [activated(
        [{"mana": "{2}{W}"}, "tap"], {"later": {"when": {"attack_with": {}}, "until": "end_of_turn", "every": True, "do": [
            "create two 1/1 red Warrior creature tokens that are tapped and attacking",
            {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"sacrifice_objects": "last"}]}}]}})]},
    "Malcolm, Keen-Eyed Navigator": {"07d335": [when(
        PIRATES, {"create_token": {"token": "Treasure token", "count": {"count_sel": "those_players"}}}, one_or_more=True, players_too=True)]},
    "Breeches, Brazen Plunderer": {"6b4c45": [when(
        PIRATES, {"exile": top(who="those_players")}, {"may_play": {"what": "last", "until": "end_of_turn", "any_mana": "color"}}, one_or_more=True, players_too=True)]},
    "Spider-Punk": {"7806a6": [rules({"cant_be_countered": {"what": {"any_of": [{"spell": "any"}, {"ability": "any"}]}}}, who="each_player")]},
    "One Ring to Rule Them All": {"98a499": [when(
        {"chapter": [1]}, "the Ring tempts you", {"mill": {"who": "each_player", "count": {"power_of": {"each": every("ring_bearer", YOURS)}}}})]},
    "Yuna, Grand Summoner": {
        "4925d7": [activated(["tap"], {"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"]}}, {"later": {
            "when": {"casts_spell": {"what": CREATURE}}, "until": "end_of_turn", "do": [modify("that", {"enters_with": {"counters": [["+1/+1", 2]]}}, until="forever")]}},
            called="grand summon")],
        "5f07e6": [when(
            {"dies": every("other", YOURS)}, "you may put that many +1/+1 counters on target creature", amount={"counters_on": {"on": "that"}},
            **{"if": {"matches": ["that", "has_counters"]}})]},
    "Summon: Leviathan": {"cddce7": [when(
        {"chapter": [2, 3]}, {"later": {"when": {"attacks": {"any_of": [{"subtype": x} for x in ("Kraken", "Leviathan", "Merfolk", "Octopus", "Serpent")]}},
                                        "until": "end_of_turn", "every": True, "do": [{"draw": {}}]}})]},
    "Ensnared by the Mara": {"f84c64": body({"for_each": {"of": "each_opponent", "do": [{"may": {
        "who": "that_player",
        "do": [{"dig_until": {"who": "that_player", "until": {"not": LAND}, "exile": True}}, {"may": {"do": [{"cast": {"what": "last", "free": True}}]}}],
        "villainous": True, "otherwise": [{"exile": top(4, "that_player")}, {"damage": {"amount": {"mana_value_of": "last"}, "to": "that_player"}}]}}]}})},
    "Blitzball": {"31b85b": [activated(
        ["tap", "sacrifice_this"], {"draw": {"count": 2}},
        **{"if": did({"deals_damage": {"source": every(CREATURE, {"supertype": "legendary"}), "to": "opponent", "combat_only": True}})})]},
    "Bumi, Unleashed": {"63ef15": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, "untap all lands you control",
        {"extra_combat": {"only": every(LAND, CREATURE)}})]},
    "Last Night Together": {"c4dfe0": body(
        {"untap": FIRST}, {"put_counters": {"on": FIRST, "kind": "+1/+1", "count": 2}},
        modify(FIRST, *({"add_keyword": x} for x in ("vigilance", "indestructible", "haste"))),
        {"if": {"is": {"during": ["precombat_main", "postcombat_main"]}, "then": [{"extra_combat": {"only": {"is": FIRST}}}]}},
        targets=[permanent(CREATURE, min=2, max=2)])},
    "Quest for Renewal": {"b85c60": [{"static": {
        "affects": "this", "gives": [{"add_ability": {"untaps_each_turn": every(CREATURE, YOURS)}}],
        "if": {"at_least": [{"counters_on": {"on": "this", "kind": "quest"}}, 4]}}}]},
    "Godo, Bandit Warlord": {"a9cbb7": [when(
        {"attacks": "this"}, {"untap": {"together": ["this", {"each": every({"subtype": "Samurai"}, YOURS)}]}}, {"extra_phases": ["combat"]}, nth=1)]},
    "Hope of Ghirapur": {"40ef96": [activated(
        ["sacrifice_this"], rules({"cant_cast": {"what": {"not": CREATURE}}}, who=FIRST, until="your_next_turn"),
        targets=[target({"player_who": {"one_of": players(happened_to({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}))}})])]},
    "Teferi, Temporal Pilgrim": {"8986c9": [activated(
        [{"loyalty": -12}], {"pick": {"who": FIRST, "from": {"each": {"controlled_by": FIRST}}}}, {"return_to_hand": "picked"},
        {"shuffle_into_library": {"each": every({"not": LAND}, {"controlled_by": FIRST})}}, targets=[target({"player": "opponent"})])]},
    "Bane of Bala Ged": {"4cad33": [when(
        {"attacks": "this"}, {"pick": {"who": {"defending": "this"}, "from": {"each": {"controlled_by": {"defending": "this"}}}, "count": 2}}, {"exile": "picked"})]},
    "Satoru, the Infiltrator": {"087edd": [when(
        {"enters": {"any_of": ["this", every(CREATURE, YOURS, "other", {"not": "token"})]}}, {"draw": {}}, one_or_more=True,
        **{"if": {"not": {"at_least": [{"mana_spent_on": "those"}, 1]}}})]},
    "Dargo, the Shipwrecker": {
        "2f9927": [{"card": {"optional_costs": [{"name": "additional", "cost": [{"sacrifice": {"what": {"any_of": [ARTIFACT, CREATURE]}}}], "any_number": True}]}}],
        "8a8916": [
            {"change_cost": {"spells": "this", "by": {"times": [-2, {"times_paid": "additional"}]}}},
            {"change_cost": {"spells": "this", "by": {"times": [-2, {"happened": {"sacrifices": {"what": {"any_of": [ARTIFACT, CREATURE]}}}}]}}}]},
    "Torgaar, Famine Incarnate": {"07565a": [when(
        {"enters": "this"}, {"set_life": {"who": FIRST, "to": {"half": {"of": "starting_life"}}}}, targets=[target({"player": "any"}, min=0)])]},
    "Devouring Greed": {
        "1cbbda": SPIRITS,
        "260582": body({"lose_life": {"who": FIRST, "amount": PER_SPIRIT(2)}}, {"gain_life": {"amount": PER_SPIRIT(2)}}, targets=[target({"player": "any"})])},
    "Devouring Rage": {"1cbbda": SPIRITS, "489544": body(modify(FIRST, {"add_pt": [PER_SPIRIT(3), 0]}), targets=[permanent(CREATURE)])},
    "Hunted by The Family": {"bcae68": body({"for_each": {"of": FIRST, "do": [{"may": {
        "who": {"controller_of": "that"},
        "do": [modify("that", "lose_all_abilities", {"set_types": ["creature"]}, {"set_creature_types": ["Human"]}, {"set_colors": ["W"]}, {"set_pt": [1, 1]}, until="forever")],
        "villainous": True, "otherwise": [{"create_copy": {"of": "that"}}]}}]}}, targets=[permanent(CREATURE, {"not": YOURS}, min=0, max=4)])},
    "The Master, Gallifrey's End": {"ef8f93": [when(
        {"dies": every(ARTIFACT, CREATURE, YOURS, {"not": "token"})},
        {"may": {"do": [{"exile": "that"}, {"if": {"is": FOUND, "then": [
            {"choose": {"what": {"player": {"players_who": ["each_opponent", {"not": {"any_player": ["each_opponent", {"at_least": [
                {"life_of": "that_player"}, {"plus": [{"life_of": "whom"}, 1]}]}]}}]}}}},
            {"may": {"who": "chosen_player", "do": [{"lose_life": {"who": "chosen_player", "amount": 4}}], "villainous": True, "otherwise": [{"create_copy": {"of": "last"}}]}}]}}]}})]},
    "Sycorax Commander": {"eb29a1": [when(
        {"enters": "this"}, {"for_each": {"of": "each_opponent", "do": [{"may": {
            "who": "that_player",
            "do": [{"discard": {"who": "that_player", "count": {"hand_size_of": "that_player"}}}, {"draw": {"who": "that_player", "count": minus({"count_sel": "moved"}, 1)}}],
            "villainous": True, "otherwise": [{"damage": {"amount": {"hand_size_of": "that_player"}, "to": "that_player"}}]}}]}})]},
    # ---- Stickers ----
    "Ambassador Blorpityblorpboop": {"23fede": [when({"step_begins": {"step": "begin_combat", "whose": "any"}}, {"may": {"do": [{"modify": {
        "what": "this", "gives": [{"set_pt": [{"stickers": {"on": MINE, "count": "power"}}, {"stickers": {"on": MINE, "count": "toughness"}}]}], "until": "forever"}}]}})]},
    "Done for the Day": {"54ca6e": [when(
        {"step_begins": {"step": "end"}},
        {"may": {"do": [{"may": {"do": [{"get_counters": {"kind": "ticket"}}], "otherwise": [{"create_token": {"token": "Treasure"}}]}}]}},
        {"if": {"is": {"all": [have({"subtype": x}) for x in ("Employee", "Performer", "Robot")]},
                "then": ["Put a sticker on a nonland permanent you own."]}},
        **{"if": have({"any_of": [{"subtype": x} for x in ("Employee", "Performer", "Robot")]})})]},
    # Another ability for art stickers instead of asking what kind it was: only one of them triggers.
    "Goblin Airbrusher": {"491627": [when(put_stickers("name", "ability", "power and toughness"), {"create_token": {"token": "Treasure"}}),
                                     when(put_stickers("art"), {"create_token": {"token": "Treasure", "count": 2}})]},
    "Wee Champion": {"ceffb0": [when(put_stickers("name", "ability", "power and toughness"), {"modify": {"what": "this", "gives": [{"add_pt": [1, 1]}]}}),
                                when(put_stickers("art"), {"put_counters": {"on": "this", "kind": "+1/+1"}})]},
    "Last Voyage of the _____": {
        "a578e2": [when(
            {"enters": "this"}, {"put_sticker": {"on": "this", "kinds": ["name"]}},
            {"modify": {"what": "this", "gives": [{"add_subtype": "Aura"}, {"enchants": CREATURE}], "until": "forever"}},
            {"pick": {"from": cards("graveyard", CREATURE)}}, {"put_onto_battlefield": {"what": "last"}}, {"attach": {"what": "this", "to": "last"}})],
        "5d20a3": [when({"leaves": "this"}, {"sacrifice_objects": "host"})]},
    '"Name Sticker" Goblin': {
        "a7190f": [when(
            {"moves": {"what": "this", "from": ["hand", "library", "stack", "command"], "to": "battlefield"}},
            {"roll_dice": {"sides": 20, "results": [
                {"from": a, **({"to": b} if b else {}), "do": [{"add_mana": {"mana": ["{R}" * n]}}]} for a, b, n in ((1, 6, 4), (7, 14, 5), (15, None, 6))]}},
            **{"if": {"all": [{"at_least": [{"count": "this"}, 1]}, {"not": {"at_least": [{"count": every(CREATURE, YOURS, {"named": '"Name Sticker" Goblin'})}, 10]}}]}})]},
    "_____ _____ Rocketship": {"4e2a54": [when(
        {"attacks": "this"}, {"choose": {"what": {"word": list("abcdefghijklmnopqrstuvwxyz")}}},
        {"modify": {"what": "this", "gives": [{"add_pt": [{"stickers": {"on": "this", "kind": "name", "begins_as_chosen": True}}] * 2}]}})]},
    "Wolf in _____ Clothing": {"e6eebd": [when(
        {"enters": "this"}, {"put_sticker": {"on": "this", "kinds": ["name"]}},
        {"if": {"is": FOUND, "then": [{"when_you_do": body(
            {"modify": {"what": FIRST, "gives": [{"add_pt": [-1, -1]}]}},
            targets=[permanent(CREATURE, min=0, max={"stickers": {"on": "last", "kind": "name", "newest": True, "count": "vowels"}})])}]}})]},
    # What the ability stickers say.
    "Eldrazi Guacamole Tightrope": {"59b639": [{"in": {"zone": "graveyard", "ability": rules({"may_play": {"from": "graveyard", "what": "this", "plus": [{"pay_life": 2}]}})}}]},
    "Misunderstood Trapeze Elf": {"bcfed1": [when({"casts_spell": {}}, {"modify": {"what": "this", "gives": [{"add_pt": [{"generic_of": "that"}] * 2}]}})]},
    "Notorious Sliver War": {"097c4f": [{"keywords": [{"protection": every(CREATURE, {"where": {"at_least": [{"kinds": {"of": "whom", "what": "creature_type"}}, 2]}})}]}]},
    "Unhinged Beast Hunt": {"9ff710": [when({"attacks": "this"}, {"tap": {"each": every(CREATURE, THEIRS, {"any_of": [
        {"shares": {"what": x, "with": "this"}} for x in ("power", "toughness")]})}})]},
    "Unique Charmed Pants": {"7770ed": [when(
        {"attacks": "this"}, {"modify": {"what": "this", "gives": [{"add_pt": [{"plus": [{"kinds": {"of": "this", "what": x}} for x in ("supertype", "card_type", "subtype")]}, 0]}]}},
        **{"if": {"not": {"matches": ["this", {"subtype": "Brushwagg"}]}}})]},
    "Weird Angel Flame": {
        "708cac": [when({"casts_spell": {"targets": "this"}}, {"put_counters": {"on": "this", "kind": "+1/+1", "count": 2}})],
        "32156f": [{"keywords": [{"protection": {"not": {"odd": "mana_value"}}}]}]},
    # ---- Attractions ----
    "Swinging Ship": {"1cd14a": [when(VISITED, {"extra_combat": {
        "after_first": True, "begins": [{"untap": {"each": every(CREATURE, {"this_turn": {"attacks": "any"}})}}]}})]},
    "Tunnel of Love": {"4d5a2a": [when(
        VISITED,
        "Choose an opponent.",
        {"pick": {"who": "chosen_player", "from": {"each": every(CREATURE, {"controlled_by": "chosen_player"})}}},
        {"pick": {"from": {"each": every(CREATURE, YOURS)}, "more": True}},
        {"may": {"do": [
            {"exile": "last"},
            {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"put_onto_battlefield": {"what": "last"}}]}},
        ], "otherwise": [{"fight": [{"among": {"those": "last", "what": YOURS}}, {"among": {"those": "last", "what": {"controlled_by": "chosen_player"}}}]}]}})]},
    "Myra the Magnificent": {"c85e6e": [activated(
        [{"mana": "{X}"}, "tap"],
        {"pick": {"from": {"each": every({"subtype": "Attraction"}, YOURS, {"not": {"has_counter": "midway"}})}}},
        {"put_counters": {"on": "picked", "kind": "midway"}},
        {"exile": FIRST},
        {"later": {"when": {"does": {**VISITED["does"], "what": {"is": "picked"}}}, "every": True, "until": "forever", "do": [
            {"copy_cards": {"what": "last"}}, {"cast": {"what": "last"}}]}},
        targets=[grave(INSTANT_OR_SORCERY, {"mana_value_at_most": "x"}, {"mana_value_at_least": "x"})])]},
    "The Valeyard": {"31dba7": [rules("faces_choices_again", who="each_opponent")]},
    "This Is How It Ends": {"24ed30": body(
        {"shuffle_into_library": FIRST}, {"may": {
            "who": {"owner_of": FIRST}, "do": [{"lose_life": {"who": {"owner_of": FIRST}, "amount": 5}}], "villainous": True, "otherwise": [
                {"pick": {"who": {"owner_of": FIRST}, "from": {"each": every(CREATURE, {"owned_by": {"owner_of": FIRST}})}}},
                {"shuffle_into_library": "picked"}]}}, targets=[permanent(CREATURE)])},
    # An empty library ends it before anything is said about the card.
    "Vexing Arcanix": {"14232a": [activated(
        [{"mana": "{3}"}, "tap"], {"choose": {"who": FIRST, "what": {"name": "any"}}},
        {"if": {"is": {"at_least": [{"count_sel": cards("library", who=FIRST)}, 1]}, "then": [
            {"reveal": top(who=FIRST)}, {"if": {"is": {"matches": ["last", {"chosen": "name"}]}, "then": [{"return_to_hand": "last"}], "else": [
                {"put_into_graveyard": "last"}, {"damage": {"amount": 2, "to": FIRST}}]}}]}}, targets=[target({"player": "any"})])]},
    "Triumph of Saint Katherine": {"ed2f18": [when(
        {"dies": every("this", {"owner": "you"})},
        {"if": {"is": {"all": [{"at_least": [{"count_sel": cards("graveyard", {"is": "this"})}, 1]}, {"at_least": [{"count_sel": cards("library")}, 6]}]}, "then": [
            {"exile_face_down": {"what": {"together": ["this", top(6)]}}}, {"put_on_library": {"what": "last", "random": True}}]}})]},
    # -- more of the most played
    "Shadowheart, Dark Justiciar": {"3e0799": [activated(
        [{"mana": "{1}{B}"}, "tap", {"sacrifice": {"what": every(CREATURE, "other")}}], {"draw": {"count": {"power_of": "paid"}}})]},
    "Zada, Hedron Grinder": {"ecd85a": [when(
        {"casts_spell": {"what": every(INSTANT_OR_SORCERY, {"targets_only": {"permanent": "this"}})}},
        {"copy_spell": {"what": "that", "new_targets": False, "aimed_at": {"each": OTHER_CREATURE}}})]},
    "Atraxa, Grand Unifier": {"294555": [when(
        {"enters": "this"}, {"reveal": top(10)}, {"pick": {"from": "last", "up_to": True, "count": 9, "limit": {"each_of": [
            {"type": x} for x in ("artifact", "battle", "creature", "enchantment", "instant", "kindred", "land", "planeswalker", "sorcery")]}}},
        {"return_to_hand": "last"}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}})]},
    "Kaalia of the Vast": {"e5e34b": [when(
        attacks_player("this", "opponent"),
        {"pick": {"from": cards("hand"), "what": every(CREATURE, {"any_of": [{"subtype": x} for x in ("Angel", "Demon", "Dragon")]}), "up_to": True}},
        {"put_onto_battlefield": {"what": "picked", "tapped": True, "attacking": {"player": "that_player"}}})]},
    "Ozai, the Phoenix King": {"644edc": [{"static": {
        "affects": "this", "gives": [{"add_keyword": "flying"}, {"add_keyword": "indestructible"}], "if": {"at_least": [{"unspent_mana": "you"}, 6]}}}]},
    "Demon of Fate's Design": {"e7bfb0": [activated(
        [{"mana": "{2}{B}"}, {"sacrifice": {"what": every(ENCHANTMENT, "other")}}], modify("this", {"add_pt": [{"mana_value_of": "paid"}, 0]}))]},
    "Deadbridge Chant": {"7308ac": [when(
        {"step_begins": {"step": "upkeep"}}, {"pick": {"from": cards("graveyard"), "random": True}},
        {"if": {"is": {"matches": ["last", CREATURE]}, "then": [{"put_onto_battlefield": {"what": "last"}}], "else": [{"return_to_hand": "last"}]}})]},
    "Axgard Armory": {"56eefe": [activated(
        [{"mana": "{1}{R}{R}{W}"}, "tap", "sacrifice_this"],
        {"pick": {"from": cards("library"), "search": True, "up_to": True, "count": 2, "reveal": True, "limit": {
            "each_of": [{"subtype": "Aura"}, {"subtype": "Equipment"}]}}},
        {"return_to_hand": "last"}, {"shuffle": "you"})]},
    "Nissa's Pilgrimage": {
        "ec10bf": body(
            {"pick": {"from": cards("library"), "what": every(BASIC_LAND, {"subtype": "Forest"}), "search": True, "up_to": True, "reveal": True, "count": {"if": {
                "is": {"at_least": [{"count_sel": cards("graveyard", INSTANT_OR_SORCERY)}, 2]}, "then": 3, "else": 2}}}},
            {"pick": {"from": "last"}}, {"put_onto_battlefield": {"what": "last", "tapped": True}}, {"return_to_hand": "rest"}, {"shuffle": "you"}),
        "e813a6": body()},
    "Flow State": {"5cc6f8": body(
        {"look_at": top(3)}, {"pick": {"from": "last", "count": {"if": {"is": {"all": [
            {"at_least": [{"count_sel": cards("graveyard", {"type": "instant"})}, 1]}, {"at_least": [{"count_sel": cards("graveyard", {"type": "sorcery"})}, 1]},
            {"at_least": [{"count_sel": cards("graveyard", INSTANT_OR_SORCERY)}, 2]}]}, "then": 2, "else": 1}}}},
        {"return_to_hand": "last"}, {"put_on_library": {"what": "rest", "bottom": True}})},
    "Victory Chimes": {"ea2bb1": [activated(["tap"], {"choose": {"what": {"player": "each_player"}}}, {"add_mana": {"who": "chosen_player", "mana": ["{C}"]}})]},
    "Rose Room Treasurer": {"4a1994": [when(
        {"enters": OTHER_CREATURE},
        {"does": {"word": "resolves"}}, {"if": {
            "is": {"at_least": [2, {"happened": {"does": {"what": "this", "word": "resolves"}}}]}, "then": ["create a Treasure token"], "else": [
            {"pay": {"cost": "{X}", "then": [{"when_you_do": body({"damage": {"amount": "x", "to": FIRST}}, targets=[target("any_target")])}]}}]}})]},
    "Angel of Serenity": {"fe6ca6": [when(
        {"enters": "this"}, {"may": {"do": [{"exile": FIRST}]}},
        targets=[target({"any_of": [{"permanent": every(CREATURE, "other")}, {"card_in": {"zone": "graveyard", "filter": CREATURE}}]}, min=0, max=3)])]},
    "Screaming Nemesis": {"a0c656": [when(
        {"is_dealt_damage": "this"}, {"damage": {"amount": "that_much", "to": FIRST}},
        {"rules_for": {"who": "affected", "rules": ["cant_gain_life"], "until": "forever"}},
        targets=[target({"any_of": [{"player": "any"}, {"permanent": every({"any_of": [CREATURE, {"type": "planeswalker"}, {"type": "battle"}]}, "other")}]})])]},
    "The Wise Mothman": {"9291f6": [when(
        {"mills": {"who": "any", "what": {"not": LAND}}}, {"put_counters": {"on": FIRST, "kind": "+1/+1"}},
        targets=[permanent(CREATURE, min=0, max="that_much")], one_or_more=True, players_too=True)]},
    "Rise and Shine": {
        "a0d980": body(*rise(FIRST), targets=[permanent(ARTIFACT, {"not": CREATURE}, YOURS)]),
        "35deeb": body({"pick": {"from": {"each": every(ARTIFACT, {"not": CREATURE}, YOURS)}, "all": True}}, *rise("picked"))},
    "Baldin, Century Herdmaster": {"0fee45": [when(
        {"attacks": "this"}, modify(FIRST, {"add_pt": [0, {"hand_size_of": "you"}]}), targets=[permanent(CREATURE, min=0, max=100)])]},
    "Florian, Voldaren Scion": {"cb91d0": [when(
        {"step_begins": {"step": "postcombat_main"}}, {"look_at": top({"total_of": {"loses_life": "opponent"}})}, {"pick": {"from": "last"}},
        {"put_on_library": {"what": "rest", "bottom": True, "random": True}}, {"exile": "picked"}, {"may_play": {"what": "last"}})]},
    "Transmute Artifact": {"d5db04": body(
        {"sacrifice": {"what": ARTIFACT}}, {"if": {"is": "done", "then": [
            {"pick": {"from": cards("library"), "what": ARTIFACT, "search": True}},
            {"if": {"is": {"at_least": [{"mana_value_of": "moved"}, {"mana_value_of": "last"}]}, "then": [{"put_onto_battlefield": {"what": "last"}}], "else": [
                {"pay": {"cost": "{1}", "times": {"plus": [{"mana_value_of": "last"}, {"times": [-1, {"mana_value_of": "moved"}]}]},
                         "then": [{"put_onto_battlefield": {"what": "last"}}], "else": [{"put_into_graveyard": "last"}]}}]}},
            {"shuffle": "you"}]}})},
    "Phyresis Outbreak": {"8bf5d7": body(
        "each opponent gets a poison counter", {"for_each": {"of": {"each": every(CREATURE, THEIRS)}, "do": [
            modify("that", {"add_pt": [{"times": [-1, {"poison_of": {"controller_of": "that"}}]}] * 2})]}})},
    "Dina's Guidance": {"466a1c": body(
        {"pick": {"from": cards("library"), "what": CREATURE, "search": True, "reveal": True}},
        {"may": {"do": [{"return_to_hand": "last"}], "otherwise": [{"put_into_graveyard": "last"}]}}, {"shuffle": "you"})},
    "Teferi, Temporal Archmage": {"7fc4fc": [activated([{"loyalty": -10}], {"emblem": {"abilities": [
        rules({"activates_as_instant": {"called": "loyalty", "of": every({"type": "planeswalker"}, YOURS)}})]}})]},
    "Diluvian Primordial": {"038f7e": [when(
        {"enters": "this"}, {"cast": {"what": FIRST, "exile_after": True}},
        targets=[target({"card_in": {"zone": "graveyard", "filter": every(INSTANT_OR_SORCERY, {"owner": "opponent"})}},
                        min=0, max={"count_sel": "each_opponent"}, limit={"different": "owner"})])]},
    "Preston, the Vanisher": {"166ec3": [when(
        {"enters": every(CREATURE, "other", {"not": "token"}, YOURS)},
        {"create_copy": {"of": "that", "except": [{"set_pt": [0, 1]}, {"set_colors": ["W"]}, {"set_creature_types": ["Illusion"]}]}},
        **{"if": {"not": {"matches": ["that", {"cast_from": ["hand", "graveyard", "exile", "library", "command"]}]}}})]},
    "Spinner of Souls": {"59bb38": [when({"dies": every(CREATURE, "other", {"not": "token"}, YOURS)}, {"may": {"do": reveal_until(CREATURE)}})]},
    "Heirloom Blade": {"b0b2c8": [when({"dies": "host"}, {"may": {"do": reveal_until(every(CREATURE, {"shares": {"what": "creature_type", "with": "that"}}))}})]},
    "Firion, Wild Rose Warrior": {"de22f9": [when(
        {"enters": every({"subtype": "Equipment"}, {"not": "token"}, YOURS)},
        {"create_copy": {"of": "that", "except": [{"add_ability": {"change_cost": {"abilities": "this", "called": "equip", "by": -2}}}]}},
        {"later": {"when": {"step_begins": {"step": "upkeep", "whose": "any"}}, "do": [{"sacrifice_objects": "last"}]}})]},
    "Sorin, Ravenous Neonate": {"c9623f": [activated(
        [{"loyalty": -6}], modify(FIRST, "gain_control", {"add_subtype": "Vampire"}, until="forever"),
        {"if": {"is": {"at_least": [{"count": every({"color": "W"}, YOURS, "other", {"not": {"is": FIRST}})}, 1]}, "then": [
            {"put_counters": {"on": FIRST, "kind": "lifelink"}}]}}, targets=[permanent(CREATURE)])]},
    "Court of Ardenvale": {"390231": [when(
        {"step_begins": {"step": "upkeep"}}, {"if": {"is": {"has_title": {"who": "you", "title": "monarch"}}, "then": [
            {"put_onto_battlefield": {"what": FIRST}}], "else": [{"return_to_hand": FIRST}]}}, targets=[grave(PERMANENT_CARD, {"mana_value_at_most": 3})])]},
    "Felothar the Steadfast": {"c9cfc4": [activated(
        [{"mana": "{3}"}, "tap", {"sacrifice": {"what": every(CREATURE, "other")}}],
        {"draw": {"count": {"toughness_of": "paid"}}}, {"discard": {"count": {"power_of": "paid"}}})]},
    "Firespitter Whelp": {"49ada7": [when(
        {"casts_spell": {"what": {"any_of": [{"not": CREATURE}, {"subtype": "Dragon"}]}}}, {"damage": {"amount": 1, "to": "each_opponent"}})]},
    "Apex of Power": {
        "08157b": body({"exile": top(7)}, {"may_play": {"what": "last", "only_cast": True}}),
        "578206": body({"if": {"is": {"cast_from": "hand"}, "then": [{"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"], "times": 10}}]}})},
    "Cactus Preserve": {"0091e0": [activated([{"mana": "{3}"}], modify(
        "this", {"add_type": "creature"}, {"set_colors": ["G"]}, {"add_subtype": "Plant"}, {"add_keyword": "reach"},
        {"set_pt": [{"greatest": {"of": "your_commanders", "what": "mana_value"}}] * 2}))]},
    "Stargaze": {"5a493b": body(
        {"look_at": top({"times": [2, "x"]})}, {"pick": {"from": "last", "count": "x"}}, {"return_to_hand": "last"}, {"put_into_graveyard": "rest"},
        {"lose_life": {"amount": "x"}})},
    "Reins of Power": {"f0db26": body(
        {"untap": {"each": every(CREATURE, YOURS_OR_THEIRS)}}, {"pick": {"from": {"each": every(CREATURE, YOURS)}, "all": True}},
        modify({"each": every(CREATURE, {"controlled_by": FIRST})}, "gain_control"), {"give_control": {"what": "picked", "to": FIRST, "until": "end_of_turn"}},
        modify({"each": every(CREATURE, YOURS_OR_THEIRS)}, {"add_keyword": "haste"}), targets=[target({"player": "opponent"})])},
    "Eriette of the Charmed Apple": {"417031": [{"static": {
        "affects": every(CREATURE, {"has_attached": every({"subtype": "Aura"}, YOURS)}), "gives": [{"combat": {"cant_attack": {"near": "you"}}}]}}]},
    "Dion, Bahamut's Dominant": {"a4a290": [on_your_turn({"any_of": ["this", every({"subtype": "Knight"}, YOURS)]}, "flying")]},
    "Yuna, Hope of Spira": {"402698": [on_your_turn({"any_of": ["this", every(CREATURE, ENCHANTMENT, YOURS)]}, "trample", "lifelink", {"ward": "{2}"})]},
    "Unsettled Mariner": {"e9958b": [when(
        {"becomes_target": {"what": YOURS, "by": "opponent", "player": "you"}}, {"counter_unless_pays": {"what": "that", "cost": "{1}"}})]},
    "Unlicensed Hearse": {"b30760": [{"static": {"affects": "this", "gives": [{"define_pt": [{"count_sel": EXILED_WITH_THIS}] * 2}]}}]},
    "Divine Reckoning": {"d332eb": body(*keeps_one(CREATURE, "destroy"))},
    "Consuming Tide": {"661bcb": body(
        *keeps_one({"not": LAND}, "return_to_hand"),
        {"draw": {"count": {"count_sel": players({"at_least": [{"hand_size_of": "whom"}, {"plus": [{"hand_size_of": "you"}, 1]}]}, among="each_opponent")}}})},
    "Dance with Calamity": {"a9a0f2": body(
        {"shuffle": "you"}, {"repeat": {"times": 1, "do": [{"if": {
            "is": {"at_least": [{"count_sel": top()}, 1]}, "then": [{"may": {"do": [{"exile": top()}, "again"]}}]}}]}},
        {"if": {"is": {"at_least": [13, {"mana_value_of": EXILED_WITH_THIS}]}, "then": [{"cast": {"what": EXILED_WITH_THIS}}]}})},
    "Stonehewer Giant": {"d80b3c": [activated(
        [{"mana": "{1}{W}"}, "tap"], {"pick": {"from": cards("library"), "what": {"subtype": "Equipment"}, "search": True}}, PUT,
        {"for_each": {"of": "last", "do": [{"pick": {"from": {"each": every(CREATURE, YOURS)}}}, {"attach": {"what": "that", "to": "picked"}}]}},
        {"shuffle": "you"})]},
    "Heartwood Storyteller": {"087f59": [when(
        {"casts_spell": {"who": "any", "what": {"not": CREATURE}}},
        {"may": {"who": {"except": ["each_player", "that_player"]}, "do": [{"draw": {"who": "that_player"}}]}})]},
    "Bronzebeak Foragers": {"d0428e": [activated(
        [{"mana": "{X}{W}"}], {"put_into_graveyard": FIRST}, {"gain_life": {"amount": "x"}},
        targets=[target({"card_in": {"zone": "exile", "filter": every("exiled_with_this", MANA_VALUE_X)}})])]},
    "Indulgent Tormentor": {"e36372": [when(
        {"step_begins": {"step": "upkeep"}},
        {"pay": {"who": FIRST, "cost": [{"one_of": [[{"sacrifice": {"what": CREATURE}}], [{"pay_life": 3}]]}], "else": [{"draw": {}}]}},
        targets=[target({"player": "opponent"})])]},
    "Subtlety": {"49241a": [when(
        {"enters": "this"}, {"may": {"who": {"owner_of": FIRST}, "do": [{"put_on_library": {"what": FIRST}}], "otherwise": [
            {"put_on_library": {"what": FIRST, "bottom": True}}]}},
        targets=[target({"spell": {"any_of": [CREATURE, {"type": "planeswalker"}]}}, min=0)])]},
    "Spell Stutter": {"feddc1": body(
        {"pay": {"who": {"controller_of": FIRST}, "cost": "{1}", "times": {"plus": [2, {"count": every({"subtype": "Faerie"}, YOURS)}]}, "else": [{"counter": FIRST}]}},
        targets=[target({"spell": "any"})])},
    "Vivien, Champion of the Wilds": {"c284e6": [activated(
        [{"loyalty": -2}], {"look_at": top(3)}, {"pick": {"from": "last"}}, {"put_on_library": {"what": "rest", "bottom": True}},
        {"exile_face_down": {"what": "picked", "seen_by": "you"}},
        {"may_play": {"what": {"among": {"those": "last", "what": CREATURE}}, "until": "forever", "only_cast": True}})]},
    "Alania, Divergent Storm": {"7bd566": [when(
        {"casts_spell": {}}, {"may": {"do": [{"draw": {"who": FIRST}}, {"copy_spell": {"what": "that"}}]}}, targets=[target({"player": "opponent"})],
        **{"if": {"any_of": [first_cast({"type": "instant"}), first_cast({"type": "sorcery"}), first_cast(every({"subtype": "Otter"}, "other"))]}})]},
    "Scion of Draco": {"cc3cf1": [
        {"static": {"affects": every(CREATURE, YOURS, {"color": c}), "gives": [{"add_keyword": k}]}}
        for c, k in zip("WUBRG", ("vigilance", "hexproof", "lifelink", "first_strike", "trample"))]},
    "Orochi Soul-Reaver": {"39bd91": [when(
        {"deals_damage": {"source": every(CREATURE, YOURS), "to": "player", "combat_only": True}},
        "create a Treasure token", {"manifest": {"what": top(who="that_player")}}, one_or_more=True)]},
    "Elder Brain": {"a10d80": [when(
        attacks_player("this", "any"), {"exile": cards("hand", who="that_player")}, {"may_play": {"what": "last", "until": "forever", "any_mana": "color"}},
        {"draw": {"who": "that_player", "count": {"count_sel": "moved"}}})]},
    "Angelic Field Marshal": {"139be8": [
        {"static": {"affects": "this", "gives": [{"add_pt": [2, 2]}], "if": LIEUTENANT}},
        {"static": {"affects": every(CREATURE, YOURS), "gives": [{"add_keyword": "vigilance"}], "if": LIEUTENANT}}]},
    "Liliana's Contract": {"f7f391": [when(
        {"step_begins": {"step": "upkeep"}}, "you win the game",
        **{"if": {"at_least": [{"kinds": {"of": {"each": every({"subtype": "Demon"}, YOURS)}, "what": "name"}}, 4]}})]},
    "Amalia Benavides Aguirre": {"175187": [when(
        {"gains_life": "you"}, {"action": "explore"},
        {"if": {"is": {"all": equal({"power_of": "this"}, 20)}, "then": [{"destroy": {"each": every(CREATURE, "other")}}]}})]},
    "Ajani's Chosen": {"2eb477": [when(
        {"enters": every(ENCHANTMENT, YOURS)}, "create a 2/2 white Cat creature token",
        {"if": {"is": {"matches": ["that", {"subtype": "Aura"}]}, "then": [{"may": {"do": [{"attach": {"what": "that", "to": "last"}}]}}]}})]},
    "Turnabout": {"94f1c8": body(
        {"choose": {"what": {"card_type": ["artifact", "creature", "land"]}}},
        {"may": {"do": [{"tap": {"each": every({"chosen": "card_type"}, {"controlled_by": FIRST})}}], "otherwise": [
            {"untap": {"each": every({"chosen": "card_type"}, {"controlled_by": FIRST})}}]}}, targets=[target({"player": "any"})])},
    "Radagast of Rhosgobel": {"a07eb8": [
        "The first creature spell you cast each turn costs {2} less to cast.",
        rules({"may_play": {"what": CREATURE, "flash": True}}, **{"if": {"not": did({"casts_spell": {"what": CREATURE}})}})]},
    "Rampaging Yao Guai": {"f856c6": [when(
        {"enters": "this"}, {"destroy": FIRST},
        targets=[permanent({"any_of": [ARTIFACT, ENCHANTMENT]}, min=0, max=99, limit={"total": {"of": "mana_value", "at_most": "x"}})])]},
    "Stormtide Leviathan": {"3f9c70": [{"static": {
        "affects": every(CREATURE, {"not": {"keyword": "flying"}}, {"not": {"keyword": {"landwalk": {"subtype": "Island"}}}}), "gives": [{"rule": "cant_attack"}]}}]},
    "Rite of the Raging Storm": {"b89c03": [{"static": {
        "affects": every(CREATURE, {"named": "Lightning Rager"}), "gives": [{"combat": {"cant_attack": {"near": "you"}}}]}}]},
    "Soul's Majesty": {"505ef7": body({"draw": {"count": {"power_of": FIRST}}}, targets=[permanent(CREATURE, YOURS)])},
    "Wall of Reverence": {"24013e": [when(
        {"step_begins": {"step": "end"}}, {"may": {"do": [{"gain_life": {"amount": {"power_of": FIRST}}}]}}, targets=[permanent(CREATURE, YOURS)])]},
    "Eidolon of Countless Battles": {"314fd0": [{"static": {"affects": {"any_of": ["this", "host"]}, "gives": [
        {"add_pt": [{"plus": [{"count": every(CREATURE, YOURS)}, {"count": every({"subtype": "Aura"}, YOURS)}]}] * 2}]}}]},
    "Breaching Dragonstorm": {"dded27": [when(
        {"enters": "this"}, {"dig_until": {"until": {"not": LAND}, "exile": True}}, {"cast": {"what": "last", "spell": {"mana_value_at_most": 8}, "rest": True}},
        {"return_to_hand": "rest"})]},
    "Ignite the Future": {"b7c254": body(
        {"exile": top(3)}, {"if": {"is": {"cast_from": "graveyard"}, "then": [{"may_play": {"what": "last", "until": "end_of_your_next_turn", "free": True}}],
                                   "else": [{"may_play": {"what": "last", "until": "end_of_your_next_turn"}}]}})},
    "Sanctum of Eternity": {"d8bdd8": [activated(
        [{"mana": "{2}"}, "tap"], {"return_to_hand": FIRST}, targets=[permanent("commander", {"owner": "you"})], **{"if": "your_turn"})]},
    "Avenger of the Fallen": {"e1b175": [mobilize({"count_sel": cards("graveyard", CREATURE)})]},
    "Infantry Shield": {"805956": [{"static": {"affects": "host", "gives": [{"add_keyword": "menace"}, {"add_ability": mobilize({"power_of": "this"})}]}}]},
    "Bello, Bard of the Brambles": {"d71eec": [{"static": {
        "affects": every(YOURS, {"mana_value_at_least": 4}, {"any_of": [
            every(ARTIFACT, {"not": {"subtype": "Equipment"}}), every(ENCHANTMENT, {"not": {"subtype": "Aura"}})]}),
        "gives": [{"add_type": "creature"}, {"add_subtype": "Elemental"}, {"set_pt": [4, 4]}, {"add_keyword": "indestructible"}, {"add_keyword": "haste"},
                  {"add_ability": when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"draw": {}})}],
        "if": "your_turn"}}]},
    "Calix, Guided by Fate": {"62040e": [when(
        {"deals_damage": {"source": {"any_of": ["this", every(CREATURE, YOURS, {"has_attached": {"subtype": "Aura"}})]}, "to": "player", "combat_only": True}},
        {"may": {"do": [{"does": {"who": "you", "word": ONCE}}, {"pick": {"from": {"each": every(ENCHANTMENT, YOURS, {"not": {"supertype": "legendary"}})}}},
                        {"create_copy": {"of": "picked"}}]}}, **NOT_YET)]},
    "Martial Impetus": {"5125ae": [when(
        {"attacks": "host"}, modify({"each": every(CREATURE, {"attacking_player": "each_opponent"}, {"not": "host"})}, {"add_pt": [1, 1]}))]},
    "Laughing Jasper Flint": {"381758": [when(
        {"step_begins": {"step": "upkeep"}},
        {"exile": top({"count": every({"any_of": [{"subtype": x} for x in ("Assassin", "Mercenary", "Pirate", "Rogue", "Warlock")]}, YOURS)}, who=FIRST)},
        {"may_play": {"what": "last", "only_cast": True, "any_mana": "type"}}, targets=[target({"player": "opponent"})])]},
    "Aang, Swift Savior": {"b3d19e": [when(
        {"enters": "this"}, {"action": {"airbend": FIRST}}, targets=[target({"any_of": [{"permanent": every(CREATURE, "other")}, {"spell": "any"}]}, min=0)])]},
    "Time Stretch": {"a34305": body({"repeat": {"times": 2, "do": [{"extra_turn": FIRST}]}}, targets=[target({"player": "any"})])},
    "Foil": {"01e8c3": [{"card": {"ways": [{"name": "other cost", "cost": [{"discard": {"what": {"subtype": "Island"}}}, {"discard": {}}]}]}}]},
    "Vizier of the Menagerie": {"8a35c4": [rules({"may_play": {"what": CREATURE, "any_mana": "type"}})]},
    "Titania, Nature's Force": {"8f4a0e": [rules({"may_play": {"from": "graveyard", "what": every(LAND, {"subtype": "Forest"})}})]},
    "Summon: Valefor": {"8a1601": [when({"chapter": [1]}, {"pick": {"who": "each_opponent", "from": {"each": every(CREATURE, {"controlled_by": "that_player"}, {
        "mana_value_at_least": {"greatest": {"of": {"each": every(CREATURE, {"controlled_by": "that_player"})}, "what": "mana_value"}}})}}}, {"return_to_hand": "picked"})]},
    "The Millennium Calendar": {
        "90b77a": [when({"becomes_untapped": YOURS}, {"put_counters": {"on": "this", "kind": "time", "count": "that_much"}}, one_or_more=True,
                        **{"while": {"all": ["your_turn", {"during": ["untap"]}]}})],
        "55b3d0": [when({"state": {"at_least": [{"counters_on": {"on": "this", "kind": "time"}}, 1000]}}, {"sacrifice_objects": "this"},
                        {"lose_life": {"who": "each_opponent", "amount": 1000}})]},
    "Benthic Anomaly": {"e34ac6": [when(
        {"casts_spell": {"what": "this"}}, {"pick": {"who": "each_opponent", "chosen_by": "you", "from": {"each": every(CREATURE, {"controlled_by": "that_player"})}}},
        {"pick": {"from": "last"}}, {"create_copy": {"of": "last", "except": [
            {"set_pt": [{"power_of": {"together": ["last", "rest"]}}, {"toughness_of": {"together": ["last", "rest"]}}]},
            {"set_colors": []}, {"set_types": ["creature"]}, {"set_creature_types": ["Eldrazi"]}]}}, **{"from": "stack"})]},
    "Scroll of Fate": {"d17a4c": [activated(["tap"], {"pick": {"from": cards("hand")}}, {"manifest": {"what": "picked"}})]},
    "The Gitrog, Ravenous Ride": {"b71ed6": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}},
        {"pay": {"cost": [{"sacrifice": {"what": every(CREATURE, {"this_turn": {"does": {"what": "any", "word": "saddles", "to": "this"}}})}}], "then": [
            {"draw": {"count": {"power_of": "paid"}}}, {"pick": {"from": cards("hand"), "what": LAND, "up_to": True, "count": {"power_of": "paid"}}},
            {"put_onto_battlefield": {"what": "picked", "tapped": True}}]}})]},
    "Chandra, Hope's Beacon": {"577714": [activated([{"loyalty": 1}], {"exile": top(5)}, {"may_play": {
        "what": {"among": {"those": "last", "what": INSTANT_OR_SORCERY}}, "until": "end_of_your_next_turn", "only_cast": True, "count": 1}})]},
    "Hordewing Skaab": {"3422ef": [when(
        {"deals_damage": {"source": every({"subtype": "Zombie"}, YOURS), "to": "opponent", "combat_only": True}},
        {"may": {"do": [{"draw": {"count": {"count_sel": "those_players"}}}, {"discard": {"count": {"count_sel": "those_players"}}}]}}, one_or_more=True, players_too=True)]},
    "Lolth, Spider Queen": {"6f87d7": [activated([{"loyalty": -8}], {"emblem": {"abilities": [when(
        {"deals_damage": {"source": every(CREATURE, YOURS), "to": "opponent", "combat_only": True}},
        {"lose_life": {"who": "that_player", "amount": {"plus": [8, {"times": [-1, LOST_BY_THEM]}]}}},
        one_or_more=True, **{"if": {"at_least": [7, LOST_BY_THEM]}})]}})]},
    "Necrodominance": {"820858": [when(
        {"step_begins": {"step": "end"}}, {"pay": {"cost": [{"pay_life": "x"}], "then": [{"draw": {"count": "x"}}]}})]},
    "Birthing Ritual": {"afe855": [when(
        {"step_begins": {"step": "end"}}, {"look_at": top(7)}, {"pay": {
            "cost": [{"sacrifice": {"what": CREATURE}}], "then": [
                {"pick": {"from": top(7), "what": every(CREATURE, {"mana_value_at_most": {"plus": [1, {"mana_value_of": "paid"}]}}), "up_to": True}},
                {"put_on_library": {"what": "rest", "bottom": True, "random": True}}, {"put_onto_battlefield": {"what": "picked"}}],
            "else": [{"put_on_library": {"what": top(7), "bottom": True, "random": True}}]}},
        **{"if": {"at_least": [{"count": every(CREATURE, YOURS)}, 1]}})]},
    "Skyshroud Cutter": {"39a349": [{"card": {"ways": [{"name": "other cost", "if": FOREST, "cost": [GIVE_LIFE(5)]}]}}]},
    "Reverent Silence": {"d1b9d4": [{"card": {"ways": [{"name": "other cost", "if": FOREST, "cost": [GIVE_LIFE(6)]}]}}]},
    "Invigorate": {"9f5276": [{"card": {"ways": [{"name": "other cost", "if": FOREST, "cost": [
        "promise_opponent", {"do": [{"gain_life": {"who": "promised", "amount": 3}}]}]}]}}]},
    "Doubling Cube": {"30ce70": [activated([{"mana": "{3}"}, "tap"], *(
        {"add_mana": {"mana": ["{%s}" % k], "times": {"unspent_mana_of": {"kinds": [k]}}}} for k in "WUBRGC"))]},
    "Judgment of Alexander": {"c936e1": body({"change_damage": {"how": {"from": {"all": [{"controller": "opponent"}]}, "to": "you", "prevent": "that_much", "then": [
        {"if": {"is": {"matches": ["that", CREATURE]}, "then": [{"when_you_do": body({"damage": {
            "amount": {"power_of": "whom"}, "to": "that", "from": {"each": every(CREATURE, "commander", YOURS)}, "each": True}})}]}}]}}})},
    "Dead Man's Chest": {"d48ba5": [when(
        {"dies": "host"}, {"exile": top({"power_of": "that"}, who={"owner_of": "that"})},
        {"may_play": {"what": "last", "until": "forever", "only_cast": True, "any_mana": "type"}})]},
    "Mnemonic Betrayal": {
        "8862e8": body({"exile": cards("graveyard", who="each_opponent")}, {"may_play": {"what": "last", "only_cast": True, "any_mana": "type"}},
                       {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"put_into_graveyard": "last"}]}}),
        "3e5114": body({"exile": "this"})},
    "Reno and Rude": {"476c6e": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"exile": top(who="that_player")}, {"pick": {"from": "last", "all": True}},
        {"pay": {"cost": [{"sacrifice": {"what": every({"any_of": [CREATURE, ARTIFACT]}, "other")}}], "then": [{"may_play": {"what": "picked", "any_mana": "type"}}]}})]},
    "Black Widow, Super Spy": {"73956e": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"dig_until": {"who": "that_player", "until": {"not": LAND}, "exile": True}},
        {"may": {"do": [{"put_counters": {"on": "this", "kind": "+1/+1"}}], "otherwise": [{"may_play": {"what": "last", "only_cast": True, "any_mana": "type"}}]}})]},
    "Null Summoner": {"265160": [rules(
        {"may_play": {"from": "exile", "what": every("exiled_with_this", {"not": LAND}), "anyones": True, "any_mana": "type"}},
        **{"if": {"at_least": [{"count_sel": cards("graveyard")}, 7]}})]},
    "Summon: Esper Valigarmanda": {
        "0b88d9": [when({"chapter": [1]}, {"for_each": {"of": "each_player", "do": [
            {"pick": {"from": cards("graveyard", INSTANT_OR_SORCERY, "that_player")}}, {"exile": "picked"}]}})],
        "05803c": [when({"chapter": [2, 3, 4]}, {"add_mana": {"mana": ["{R}"], "times": {"counters_on": {"on": "this", "kind": "lore"}}}},
                        {"cast": {"what": cards("exile", "exiled_with_this", "each_player"), "spell": INSTANT_OR_SORCERY, "count": 1, "free": False, "any_mana": "type"}})]},
    "Taster of Wares": {"bf2858": [when(
        {"enters": "this"}, {"pick": {"who": FIRST, "from": cards("hand", who=FIRST), "count": {"count": every({"subtype": "Goblin"}, YOURS)}}}, {"reveal": "picked"},
        {"pick": {"from": "picked"}}, {"exile": "picked"},
        {"if": {"is": {"matches": ["last", INSTANT_OR_SORCERY]}, "then": [
            {"may_play": {"what": "last", "until": {"while_this": YOURS}, "only_cast": True, "any_mana": "type"}}]}}, targets=[target({"player": "opponent"})])]},
    "Vulcan Mind-Meld": {"f330ff": body(
        {"exile_face_down": {"what": top(), "seen_by": FIRST}}, {"may_play": {"who": FIRST, "what": "last", "until": "forever", "any_mana": "type"}},
        {"exile_face_down": {"what": top(2, who=FIRST), "seen_by": "you"}}, {"may_play": {"what": "last", "until": "forever", "any_mana": "type"}},
        targets=[target({"player": "opponent"})])},
    "Gonti, Canny Acquisitor": {"90c4ed": [when(
        {"deals_damage": {"source": every(CREATURE, YOURS), "to": "player", "combat_only": True}}, {"exile_face_down": {"what": top(who="that_player"), "seen_by": "you"}},
        {"may_play": {"what": "last", "until": "forever", "any_mana": "type"}}, one_or_more=True)]},
    "Tasha, the Witch Queen": {
        "2b4e07": [activated([{"loyalty": 1}], {"draw": {}}, {"exile": FIRST}, {"put_counters": {"on": "last", "kind": "page"}}, targets=[target(
            {"card_in": {"zone": "graveyard", "filter": every(INSTANT_OR_SORCERY, {"owner": "opponent"})}}, min=0, max=99, limit={"different": "owner"})])],
        "fdd3f2": [activated([{"loyalty": -3}], {"cast": {"what": cards("exile", {"has_counter": "page"}, "each_player"), "count": 1}})]},
    "Braids, Arisen Nightmare": {"f07ba7": [when(
        {"step_begins": {"step": "end"}}, {"pay": {"cost": [{"sacrifice": {"what": {"any_of": [ARTIFACT, CREATURE, ENCHANTMENT, LAND, {"type": "planeswalker"}]}}}], "then": [
            {"may": {"who": "each_opponent", "do": [{"sacrifice": {"who": "that_player", "what": {"shares": {"what": "card_type", "with": "paid"}}}}]}},
            {"for_each": {"of": {"except": ["each_opponent", "agreed"]}, "do": [{"lose_life": {"who": "that_player", "amount": 2}}, {"draw": {}}]}}]}})]},
    "Alpha Brawl": {"84188f": body(
        {"damage": {"amount": {"power_of": FIRST}, "from": FIRST, "to": {"each": THEIR_OTHERS}}},
        {"damage": {"amount": {"power_of": "whom"}, "from": {"each": THEIR_OTHERS}, "to": FIRST, "each": True}}, targets=[permanent(CREATURE, THEIRS)])},
    "Graceful Takedown": {"01311e": body(
        {"damage": {"amount": {"power_of": "whom"}, "from": BOTH, "to": {"target": 2}, "each": True}},
        targets=[permanent(CREATURE, {"has_attached": {"subtype": "Aura"}}, YOURS, min=0, max=99), permanent(CREATURE, YOURS, min=0, another=True),
                 permanent(CREATURE, THEIRS)])},
    "Sarkhan the Mad": {
        "6c5421": [activated([{"loyalty": 0}], {"reveal": top()}, {"return_to_hand": top()}, {"damage": {"amount": {"mana_value_of": "last"}, "to": "this"}})],
        "ca3d13": [activated([{"loyalty": -2}], {"controller_sacrifices": FIRST},
                             {"create_token": {"token": "5/5 red Dragon creature token with flying", "who": {"controller_of": FIRST}}}, targets=[permanent(CREATURE)])]},
    "Ghired's Belligerence": {"201dc6": body(
        {"damage_divided": 0}, {"later": {"when": {"dies": {"is": "damaged"}}, "every": True, "until": "end_of_turn", "do": [{"action": "populate"}]}},
        targets=[permanent(CREATURE, min=0, max=99, divide="x")])},
    "Aurelia's Fury": {"8ac775": body(
        {"damage_divided": 0}, {"tap": {"among": {"those": "damaged", "what": CREATURE}}},
        {"rules_for": {"who": {"except": ["damaged", {"each": "any"}]}, "rules": [{"cant_cast": {"what": {"not": CREATURE}}}]}},
        targets=[target("any_target", min=0, max=99, divide="x")])},
    "Avacyn's Judgment": {"eb125a": body(
        {"damage_divided": 0}, targets=[target("any_target", min=0, max=99, divide={"if": {"is": {"cast_as": "madness"}, "then": "x", "else": 2}})])},
    "Mythos of Vadrok": {"d771bd": body(
        {"damage_divided": 0}, {"if": {"is": {"all": [{"at_least": [{"spent_of": {"what": k}}, 1]} for k in "WU"]}, "then": [
            modify(FIRST, *({"rule": r} for r in ("cant_attack", "cant_block", "cant_activate")), until="your_next_turn")]}},
        targets=[target({"permanent": {"any_of": [CREATURE, {"type": "planeswalker"}]}}, min=0, max=5, divide=5)])},
    "Pollen Remedy": {"0ee664": body(
        {"prevent_divided": 0}, targets=[target("any_target", min=0, max=99, divide={"if": {"is": "kicked", "then": 6, "else": 3}})])},
    "Sundering Stroke": {"0ce2d6": body(
        {"if": {"is": {"at_least": [{"spent_of": {"what": "R", "word": True}}, 7]}, "then": [{"damage": {"amount": 7, "to": FIRST}}], "else": [{"damage_divided": 0}]}},
        targets=[target("any_target", max=3, divide=7)])},
    "Animate Dead": {"5778e6": [when({"enters": "this"}, *RISEN({"put_onto_battlefield": {"what": "host", "yours": True}}), **{"if": THERE})]},
    "Dance of the Dead": {
        "82e942": [when({"enters": "this"}, *RISEN({"put_onto_battlefield": {"what": "host", "yours": True, "tapped": True}}), **{"if": THERE})]},
    "Necromancy": {"52fcba": [{"card": {"ways": [{"name": "flash", "flash": True}]}}, {"as_enters": [{"if": {"is": {"all": ["cast_off_time", {"cast_as": "flash"}]}, "then": [
        {"later": {"when": {"step_begins": {"step": "cleanup", "whose": "any"}}, "do": [{"controller_sacrifices": "this"}]}}]}}]}], "9eb0c9": [when(
        {"enters": "this"}, modify("this", {"add_subtype": "Aura"}, until="forever"), *RISEN({"put_onto_battlefield": {"what": FIRST, "yours": True}}),
        targets=[target({"card_in": {"zone": "graveyard", "filter": CREATURE}})], **{"if": THERE})]},
    "Spellweaver Volute": {"1558d6": [when(
        {"casts_spell": {"what": {"type": "sorcery"}}}, {"copy_cards": {"what": "host"}}, {"cast": {"what": "last"}},
        {"if": {"is": FOUND, "then": [{"exile": "host"}, {"pick": {"from": cards("graveyard", {"type": "instant"}, "each_player")}}, {"attach": {"what": "this", "to": "last"}}]}})]},
    # ---- Dice and coins ----
    "Bag of Devouring": {"f2cd35": [activated(
        [{"mana": "{3}"}, "tap", "sacrifice_this"], {"roll_dice": {"sides": 10}},
        {"pick": {"from": WITH_THIS, "up_to": True, "count": "rolled"}}, {"return_to_hand": "picked"})]},
    "Berserker's Frenzy": {"7755d5": body(d20(
        (1, 14, {"pick": {"from": {"each": CREATURE}, "any_number": True}}, {"modify": {"what": "picked", "gives": [{"rule": "must_block"}]}}),
        (15, None, "You choose which creatures block this turn and how those creatures block."), count=2, keep=1))},
    "Celebr-8000": {"be47af": [when(
        COMBAT, {"roll_dice": {"sides": 6, "count": 2}},
        {"modify": {"what": "this", "gives": [{"add_pt": [{"rolls_of": 1}] * 2}]}},
        *({"if": {"is": {"at_least": [{"rolls_of": n}, 1]}, "then": [{"modify": {"what": "this", "gives": [{"add_keyword": k}]}}]}}
          for n, k in enumerate(("menace", "vigilance", "lifelink", "flying", "indestructible"), 2)),
        {"if": {"is": {"at_least": ["alike_rolls", 2]}, "then": [{"modify": {"what": "this", "gives": [{"add_keyword": "double_strike"}]}}]}})]},
    "Centaur of Attention": {
        "08adc1": [when({"enters": "this"}, {"roll_dice": {"sides": 6, "count": 5, "store": True}})],
        "3b3a56": [when(COMBAT, {"reroll_stored": "this"})],
        "801507": [{"static": {"affects": "this", "gives": [{"add_pt": [{"alike_stored": "this"}] * 2}]}}]},
    "Chaos Dragon": {"ba7aa1": [when(
        COMBAT, {"roll_dice": {"who": "each_player", "sides": 20}},
        rules({"cant_be_attacked": {"by": "this", "planeswalkers": True}}, who={"except": ["last", "you"]}, until="end_of_combat"))]},
    "Clay Golem": {"aea1e6": [activated([{"mana": "{6}"}, {"do": [{"roll_dice": {"sides": 8}}]}], MONSTROUS)]},
    "Comet, Stellar Pup": {"4f0f6c": [activated([{"loyalty": 0}], {"roll_dice": {"sides": 6, "results": [
        {"from": 1, "to": 2, "do": [LOYAL(2), "Create two 1/1 green Squirrel creature tokens. They gain haste until end of turn."]},
        {"from": 3, "to": 3, "do": [LOYAL(-1), "Return a card with mana value 2 or less from your graveyard to your hand."]},
        {"from": 4, "to": 5, "do": [
            {"choose": {"what": {"word": ["creature", "player"]}}},
            {"if": {"is": {"chose": "player"},
                    "then": [{"choose": {"what": {"player": "each_player"}}}, {"damage": {"amount": {"counters_on": {"on": "this", "kind": "loyalty"}}, "to": "chosen_player"}}],
                    "else": [{"pick": {"from": {"each": CREATURE}}}, {"damage": {"amount": {"counters_on": {"on": "this", "kind": "loyalty"}}, "to": "picked"}}]}},
            LOYAL(-2)]},
        {"from": 6, "do": [LOYAL(1), "You may activate ~'s loyalty ability two more times this turn."]}]}})]},
    "Danse Macabre": {"e919fd": body(
        {"sacrifice": {"who": "each_player", "what": every(CREATURE, {"not": "token"})}},
        d20(*((a, b, {"pick": {"from": "moved", "what": CREATURE, **more}}, {"put_onto_battlefield": {"what": "picked", "yours": True}})
              for a, b, more in ((1, 14, {}), (15, None, {"count": 2, "up_to": True}))),
            plus={"toughness_of": {"among": {"those": "moved", "what": YOURS}}}))},
    "Desperate Gambit": {"9a7b27": body(
        {"pick": {"from": {"together": [MINE, cards("stack")]}, "what": YOURS}},
        {"flip_coins": {
            "win": [{"change_damage": {"how": {"from": {"is": "picked"}, "times": 2}, "next": True}}],
            "lose": [{"change_damage": {"how": {"from": {"is": "picked"}, "prevent": "that_much"}, "next": True}}]}})},
    "Druid of the Emerald Grove": {"785f35": [when(
        {"enters": "this"},
        {"pick": {"from": cards("library"), "what": BASIC_LAND, "count": 2, "up_to": True, "search": True, "reveal": True}},
        d20((0, 9, {"return_to_hand": "last"}, {"shuffle": "you"}),
            (10, 19, {"pick": {"from": "last"}}, {"put_onto_battlefield": {"what": "picked", "tapped": True}}, {"return_to_hand": "rest"}, {"shuffle": "you"}),
            (20, None, {"put_onto_battlefield": {"what": "last", "tapped": True}}, {"shuffle": "you"})))]},
    "Ebony Fly": {"d739e0": [activated([{"mana": "{4}"}], {"roll_dice": {"sides": 6}}, {"may": {"do": [{"modify": {"what": "this", "gives": [
        {"add_type": "artifact"}, {"add_type": "creature"}, {"set_creature_types": ["Insect"]}, {"set_pt": ["rolled", "rolled"]}, {"add_keyword": "flying"}]}}]}})]},
    "Fighting Chance": {"0cc372": body(
        {"flip_coins": {"each": {"each": every(CREATURE, "blocking")}}},
        {"change_damage": {"how": {"combat": True, "from": {"is": "picked"}, "prevent": "that_much"}}})},
    "Gaea's Liege": {
        "f4e8dc": [{"static": {"affects": "this", "gives": [{"define_pt": [{"if": {
            "is": {"matches": ["this", "attacking"]},
            "then": {"count": every({"subtype": "Forest"}, {"controlled_by": {"defending": "this"}})},
            "else": {"count": every({"subtype": "Forest"}, YOURS)}}}] * 2}]}}],
        "370d82": [activated(["tap"], {"modify": {"what": FIRST, "gives": [{"set_land_types": ["Forest"]}], "until": {"while_this": "any"}}}, targets=[permanent(LAND)])]},
    "Commander Liara Portyr": {"de373b": [when(
        {"attack_with": {}},
        rules({"change_cost": {"spells": "any", "from": ["exile"], "by": {"times": [-1, {"count_sel": "attacked_players"}]}}}),
        {"exile": top({"count_sel": "attacked_players"})}, {"may_play": {"what": "last", "only_cast": True}})]},
    "Grave Endeavor": {"b063c1": body(
        {"roll_dice": {"sides": 10, "count": 2, "choose": True}},
        {"pick": {"from": cards("graveyard"), "what": CREATURE}}, {"put_onto_battlefield": {"what": "picked", "counters": [["+1/+1", "rolled"]]}},
        {"lose_life": {"who": "each_opponent", "amount": "other_roll"}}, {"gain_life": {"amount": "other_roll"}})},
    "Journey to the Lost City": {"40686e": [when(
        {"step_begins": {"step": "upkeep"}}, {"exile": top(4)},
        d20((1, 9, {"pick": {"from": "last", "what": LAND, "up_to": True}}, {"put_onto_battlefield": {"what": "picked"}}),
            (10, 19, {"pick": {"from": "last", "what": CREATURE, "all": True}}, "Create a 2/2 green Wolf creature token.",
             {"put_counters": {"on": "last", "kind": "+1/+1", "count": {"count_sel": "picked"}}}),
            (20, None, {"put_onto_battlefield": {"what": cards("exile", every(PERMANENT_CARD, "exiled_with_this"), who="each_player")}}, {"sacrifice_objects": "this"})))]},
    "Lae'zel's Acrobatics": {"59a831": body(
        {"exile": {"each": every(CREATURE, YOURS, {"not": "token"})}},
        d20((1, 9, BACK_LATER), (10, None, {"put_onto_battlefield": {"what": "last"}}, {"exile": "last"}, BACK_LATER)))},
    "Mr. House, President and CEO": {
        "f94b9e": [when({"rolls_dice": {"at_least": 4}}, "Create a 3/3 colorless Robot artifact creature token.",
                        {"if": {"is": {"at_least": ["rolled", 6]}, "then": ["Create a Treasure token."]}})],
        "791c59": [activated([{"mana": "{4}"}, "tap"], {"roll_dice": {"sides": 6, "count": {"plus": [{"spent_of": {"what": "treasure"}}, 1]}}})]},
    "Neverwinter Hydra": {"224dce": [{"as_enters": [{"roll_dice": {"sides": 6, "count": "x"}}, {"enter": {"counters": [["+1/+1", "rolled"]]}}]}]},
    "Power of Persuasion": {"dc5274": {**body(
        d20((1, 9, {"return_to_hand": FIRST}), (10, 19, "Its owner puts it on their choice of the top or bottom of their library."),
            (20, None, {"modify": {"what": FIRST, "gives": ["gain_control"], "until": "end_of_your_next_turn"}})),
        targets=[permanent(CREATURE, THEIRS)]), "it": FIRST}},
    # "Do this only once each turn": the word for it is the one that the converter uses.
    "Priority Boarding": {"b12577": [when(
        {"rolls_dice": {}},
        {"may": {"do": [
            {"does": {"who": "you", "what": "this", "word": "does it this turn"}}, {"reveal": top()},
            {"if": {"is": {"all": [FOUND, {"not": {"at_least": [{"mana_value_of": "last"}, "rolled"]}}]}, "then": [
                {"when_you_do": body({"may": {"do": [{"exile": "last"}, {"may_play": {"what": "last"}}]}})}]}}]}},
        **{"if": {"not": {"at_least": [{"happened": {"does": {"who": "you", "what": "this", "word": "does it this turn"}}}, 1]}}})]},
    "Revivify": {"1aa87f": body(
        d20((1, 14, {"return_to_hand": DIED}), (15, None, {"put_onto_battlefield": {"what": DIED}}), plus={"count_sel": DIED}))},
    "The Deck of Many Things": {"b95024": [activated(
        [{"mana": "{2}"}, "tap"],
        d20((0, 0, {"discard": {"count": {"hand_size_of": "you"}}}),
            (1, 9, {"pick": {"from": cards("graveyard"), "random": True}}, {"return_to_hand": "picked"}), (10, 19, {"draw": {"count": 2}}),
            (20, None, {"pick": {"from": cards("graveyard", CREATURE, who="each_player")}}, {"put_onto_battlefield": {"what": "picked", "yours": True}},
             {"later": {"when": {"dies": {"is": "last"}}, "until": "forever", "do": [{"lose_game": {"owner_of": "that"}}]}}),
            plus={"times": [-1, {"hand_size_of": "you"}]}))]},
    "Thunderwave": {"17599f": body(d20(
        (1, 9, {"damage": {"amount": 3, "to": {"each": CREATURE}}}),
        (10, 19, {"pick": {"from": {"each": CREATURE}, "up_to": True}}, {"damage": {"amount": 3, "to": {"except": [{"each": CREATURE}, "picked"]}}}),
        (20, None, {"damage": {"amount": 6, "to": {"each": every(CREATURE, THEIRS)}}})))},
    "Vedalken Squirrel-Whacker": {
        "be8d20": [{"as_enters": [
            {"roll_dice": {"sides": 6}}, {"set_copiable": [{"set_pt": ["rolled", None]}]}, {"roll_dice": {"sides": 6}}, {"set_copiable": [{"set_pt": [None, "rolled"]}]}]}],
        "b75957": [{"change_rolls": {"cost": [], "how": "exchange", "sides": 6}}]},
    "Wand of Wonder": {"97b079": [activated(
        [{"mana": "{4}"}, "tap"], {"roll_dice": {"sides": 20}},
        {"dig_until": {"who": "each_opponent", "until": INSTANT_OR_SORCERY, "exile": True}}, {"shuffle_into_library": "rest"},
        {"cast": {"what": {"except": ["dug", "rest"]}, "spell": INSTANT_OR_SORCERY, "count": {"if": {
            "is": {"at_least": ["rolled", 20]}, "then": 3, "else": {"if": {"is": {"at_least": ["rolled", 10]}, "then": 2, "else": 1}}}}}})]},
    "Wild Endeavor": {"969cb4": body(
        {"roll_dice": {"sides": 4, "count": 2, "choose": True}},
        {"create_token": {"token": "3/3 green Beast creature token", "count": "rolled"}},
        {"search": {"what": BASIC_LAND, "to": "battlefield", "count": "other_roll", "tapped": True}})},
    "Wizard's Spellbook": {"aef8fb": [activated(
        ["tap"], {"exile": FIRST},
        d20((1, 9, {"copy_cards": {"what": "last"}}, {"cast": {"what": "last", "free": False}}),
            (10, 19, {"copy_cards": {"what": "last"}}, {"cast": {"what": "last", "free": False, "cost": "{1}"}}),
            (20, None, {"copy_cards": {"what": WITH_THIS}}, {"cast": {"what": "last"}})),
        targets=[target({"card_in": {"zone": "graveyard", "filter": INSTANT_OR_SORCERY}})], sorcery_speed=True)]},
    "Wyll's Reversal": {"0356bb": body(
        d20((1, 14, {"new_targets": FIRST}), (15, None, {"new_targets": FIRST}, {"copy_spell": {"what": FIRST}}),
            plus={"greatest": {"of": {"each": every(CREATURE, YOURS)}, "what": "power"}}),
        targets=[target({"any_of": [{"spell": "with_targets"}, {"ability": "with_targets"}]})])},
    "Norn's Decree": {
        "5f5799": [when({"deals_damage": {"source": every(CREATURE, THEIRS), "to": "you", "combat_only": True}},
                         {"poison": {"who": {"controller_of": "that"}}}, one_or_more=True)],
        "1c1e7a": [when({"attack_with": {"who": "any"}}, {"draw": {"who": "that_player"}},
                         **{"if": {"any_player": ["attacked_players", {"at_least": [{"poison_of": "that_player"}, 1]}]}})]},
    "Daybreak Coronet": {"5d54ff": [{"card": {"enchant": every(CREATURE, {"has_attached": every({"subtype": "Aura"}, "other")})}}]},
    "Mardu Siegebreaker": {"a154c2": [when(
        {"attacks": "this"},
        {"for_each": {"of": "each_opponent", "do": [{"create_copy": {"of": EXILED_WITH_THIS, "tapped": True, "attacking": {"player": "that_player"}}}]}},
        {"later": {"when": {"step_begins": {"step": "end"}}, "do": [{"sacrifice_objects": "last"}]}})]},
    "Sphinx's Tutelage": {"2f9ff8": [when(
        {"draws": "you"},
        {"repeat": {"times": 1, "do": [{"mill": {"who": FIRST, "count": 2}}, {"if": {
            "is": {"at_least": [{"alike": {"of": {"among": {"those": "last", "what": {"not": LAND}}}, "what": "color"}}, 2]}, "then": ["again"]}}]}},
        targets=[target({"player": "opponent"})])]},
    "The Second Doctor": {"a5e434": [when(
        {"step_begins": {"step": "end"}},
        {"may": {"who": "each_player", "do": [{"draw": {"who": "that_player"}}]}},
        {"for_each": {"of": {"players_who": ["agreed", {"are_among": ["whom", "each_opponent"]}]}, "do": [NO_ATTACK_ON_YOU]}})]},
    "Willie Lumpkin, Postman": {"cce691": [when(
        {"deals_damage": {"source": "this", "to": "opponent", "combat_only": True}}, {"draw": {}},
        {"may": {"who": "that_player", "do": [{"draw": {"who": "that_player"}}, {"for_each": {"of": "that_player", "do": [NO_ATTACK_ON_YOU]}}]}})]},
    # Once for all damage that is dealt to one of them at the same time.
    "Sower of Discord": {
        "e1228b": [{"as_enters": [{"choose": {"what": {"player": "each_player"}, "count": 2}}]}],
        "7ef881": [when({"deals_damage": {"source": "any", "to": "player"}},
                        {"lose_life": {"who": {"except": ["chosen_player", "that_player"]}, "amount": "that_much"}},
                        **{"while": {"are_among": ["that_player", "chosen_player"]}, "one_or_more": True})]},
    "Kefka, Dancing Mad": {"f801ad": [when(
        {"step_begins": {"step": "end"}},
        {"pick": {"who": "each_opponent", "from": cards("graveyard", who="that_player"), "random": True}}, {"exile": "picked"},
        {"cast": {"what": "last", "rest": True}},
        {"for_each": {"of": "last", "do": [{"lose_life": {"who": {"owner_of": "that"}, "amount": {"mana_value_of": "that"}}}]}})]},
    "Rashmi, Eternities Crafter": {"386578": [when(
        {"casts_spell": {}}, {"reveal": top()},
        {"cast": {"what": "last", "spell": {"mana_value_at_most": minus({"mana_value_of": "that"}, 1)}, "rest": True}},
        {"return_to_hand": "rest"}, nth=1)]},
    "Retether": {"6a8427": body({"put_onto_battlefield": {"what": cards("graveyard", {"subtype": "Aura"}), "attached_to": {"each": CREATURE}}})},
    "Ghyrson Starn, Kelermorph": {"cc494f": [when(
        {"deals_damage": {"source": every("other", YOURS), "to": "anything", "at_least": 1, "at_most": 1}}, {"damage": {"amount": 2, "to": "damaged"}})]},
    "Palace Jailer": {"ac702e": [when(
        {"enters": "this"}, {"exile_until": {"what": FIRST, "until": {"gains_title": {"who": "opponent", "title": "monarch"}}}},
        targets=[permanent(CREATURE, THEIRS)])]},
    "Noble Heritage": {"d9485c": [{"static": {"affects": every(CREATURE, "commander", {"owner": "you"}), "gives": [{"add_ability": when(
        {"any_of": [{"enters": "this"}, {"step_begins": {"step": "upkeep"}}]},
        {"may": {"who": "each_player", "do": [
            {"pick": {"who": "that_player", "from": {"each": every(CREATURE, {"controlled_by": "that_player"})}}},
            {"put_counters": {"on": "picked", "kind": "+1/+1", "count": 2}}]}},
        {"for_each": {"of": {"players_who": ["agreed", {"all": [
            {"are_among": ["whom", "each_opponent"]}, {"at_least": [{"count": every(CREATURE, {"controlled_by": "whom"})}, 1]}]}]},
            "do": [rules({"protection": {"controlled_by": "that_player"}}, until="your_next_turn")]}})}]}}]},
    "Tevesh Szat, Doom of Fools": {
        "5a3a42": [activated(
            [{"loyalty": 1}], {"pay": {"cost": [{"sacrifice": {"what": every({"any_of": [CREATURE, {"type": "planeswalker"}]}, "other")}}], "then": [
                {"draw": {"count": 2}}, {"if": {"is": {"matches": ["paid", "commander"]}, "then": [{"draw": {}}]}}]}})],
        "3c49fb": [activated(
            [{"loyalty": -10}], {"give_control": {"what": {"each": "commander"}, "until": "forever"}},
            {"put_onto_battlefield": {"what": cards("command", "commander", who="each_player"), "yours": True}})]},
    "The Irencrag": {"53f6c4": [when(
        {"enters": every(CREATURE, {"supertype": "legendary"}, YOURS)},
        {"may": {"do": [modify(
            "this", "lose_all_abilities", {"set_name": "Everflame, Heroes' Legacy"}, {"add_supertype": "legendary"}, {"set_types": ["artifact"]},
            {"set_subtypes": ["Equipment"]}, {"add_keyword": {"equip": "{3}"}},
            {"add_ability": {"static": {"affects": "host", "gives": [{"add_pt": [3, 3]}]}}}, until="forever")]}})]},
    "Slippery Bogbonder": {"1904b8": [when(
        {"enters": "this"}, {"put_counters": {"on": FIRST, "kind": "hexproof"}},
        {"move_counters": {"from": {"except": [{"each": every(CREATURE, YOURS)}, FIRST]}, "to": FIRST, "up_to": True}},
        targets=[permanent(CREATURE)])]},
    "Emrakul, the World Anew": {
        "8bb111": [{"keywords": ["flying", {"protection": {"any_of": [{"in_zone": "stack"}, CAST_THIS_TURN]}}]}],
        "0718fd": [{"keywords": [{"madness": "{C}{C}{C}{C}{C}{C}"}]}]},
    "Caesar, Legion's Emperor": {"d3b614": [when(
        {"attack_with": {"at_least": 1}},
        {"pay": {"cost": [{"sacrifice": {"what": every(CREATURE, "other")}}], "then": [{"when_you_do": {"modes": [
            body("create two 1/1 red and white Soldier creature tokens with haste that are tapped and attacking"),
            body({"draw": {}}, {"lose_life": {"amount": 1}}),
            body({"damage": {"amount": {"count": every(CREATURE, "token", YOURS)}, "to": FIRST}}, targets=[target({"player": "opponent"})])], "choose": 2}}]}})]},
    # A player may also discard an empty hand.
    "Snort": {"358cc4": body(
        {"may": {"who": "each_player", "do": [{"discard_cards": cards("hand", who="that_player")}, {"draw": {"who": "that_player", "count": 5}}]}},
        {"damage": {"amount": 5, "to": {"players_who": ["agreed", {"are_among": ["whom", "each_opponent"]}]}}})},
    "Fevered Visions": {"af4313": [when(
        {"step_begins": {"step": "end", "whose": "any"}}, {"draw": {"who": "that_player"}},
        {"if": {"is": {"all": [{"are_among": ["that_player", "each_opponent"]}, {"at_least": [{"hand_size_of": "that_player"}, 4]}]},
                "then": [{"damage": {"amount": 2, "to": "that_player"}}]}})]},
    "Neyith of the Dire Hunt": {"459d00": [when(
        {"any_of": [{"does": {"what": every(CREATURE, YOURS), "word": "fights"}}, {"becomes_blocked": every(CREATURE, YOURS)}]}, {"draw": {}}, one_or_more=True)]},
    "Knollspine Dragon": {"b78a90": [when(
        {"enters": "this"}, {"may": {"do": [{"discard_cards": cards("hand")}, {"draw": {"count": {"happened_to": {
            "what": {"deals_damage": {"source": "any", "to": "player"}}, "who": FIRST, "total": True}}}}]}}, targets=[target({"player": "opponent"})])]},
    "Senu, Keen-Eyed Protector": {"63909c": [when(
        {"unblocked": every(CREATURE, {"supertype": "legendary"}, YOURS)}, {"put_onto_battlefield": {"what": "this", "attacking": True}}, **{"from": "exile"})]},
    "Lozhan, Dragons' Legacy": {"764808": [when(
        {"casts_spell": {"what": {"any_of": [{"subtype": "Adventure"}, {"subtype": "Dragon"}]}}},
        {"damage": {"amount": {"mana_value_of": "that"}, "to": FIRST}},
        targets=[target({"any_of": [{"player": "any"}, {"permanent": every(
            {"any_of": [CREATURE, {"type": "planeswalker"}, {"type": "battle"}]}, {"not": "commander"})}]})])]},
    "Within Range": {"3583a5": [when(
        {"attack_with": {"at_least": 1}}, {"for_each": {"of": "each_opponent", "do": [
            {"lose_life": {"who": "that_player", "amount": {"count": every(CREATURE, {"attacking_player": "that_player"})}}}]}})]},
    "Conspiracy Theorist": {"e85025": [when(
        {"discards_one": {"what": {"not": LAND}}},
        {"pick": {"from": {"among": {"those": "those", "what": {"in_zone": "graveyard"}}}, "up_to": True}},
        {"exile": "picked"}, {"may_play": {"what": "last", "only_cast": True}}, one_or_more=True)]},
    "Moonmist": {"a33197": body(
        {"transform": {"each": {"subtype": "Human"}}},
        {"change_damage": {"how": {"combat": True, "from": every(CREATURE, {"not": {"any_of": [{"subtype": "Werewolf"}, {"subtype": "Wolf"}]}}), "prevent": "that_much"}}})},
    "Gilgamesh, Master-at-Arms": {"91c487": [when(
        {"any_of": [{"enters": "this"}, {"attacks": "this"}]},
        {"pick": {"from": top(6), "what": {"subtype": "Equipment"}, "any_number": True}}, {"put_onto_battlefield": {"what": "picked"}},
        {"if": {"is": FOUND, "then": [{"when_you_do": body(
            {"pick": {"from": "last", "up_to": True}},
            {"for_each": {"of": "picked", "do": [
                {"pick": {"from": {"each": every({"subtype": "Samurai"}, YOURS)}}}, {"attach": {"what": "that", "to": "picked"}}]}})}]}},
        {"put_on_library": {"what": "rest", "bottom": True, "random": True}})]},
    "Composer of Spring": {"c975ed": [when(
        {"enters": every(ENCHANTMENT, YOURS)},
        {"if": {"is": {"at_least": [{"count": every(ENCHANTMENT, YOURS)}, 6]},
                "then": [{"pick": {"from": cards("hand"), "what": {"any_of": [CREATURE, LAND]}, "up_to": True}}],
                "else": [{"pick": {"from": cards("hand"), "what": LAND, "up_to": True}}]}},
        {"put_onto_battlefield": {"what": "picked", "tapped": True}})]},
    "Tezzeret, Betrayer of Flesh": {"f9b2cc": [{"change_cost": {
        "abilities": ARTIFACT, "by": -2, "if": {"not": did({"activates": {"who": "you", "of": ARTIFACT}})}}}]},
    "Professor Hojo": {
        "1e1b0a": [{"change_cost": {
            "abilities": "any", "from": ["battlefield", "hand", "graveyard", "exile", "command"], "targets": every(CREATURE, YOURS), "by": -2,
            "if": {"all": ["your_turn", {"not": did({"activates": {"who": "you", "of": "any", "targets": every(CREATURE, YOURS)}})}]}}}],
        "4fa44a": [when({"becomes_target": {"what": every(CREATURE, YOURS), "by": "any", "of": "activated_ability"}}, {"draw": {}},
                        one_or_more=True, once_per_turn=True)]},
    "The Tomb of Aclazotz": {"472936": [activated(["tap"], rules(
        {"may_play": {"from": "graveyard", "what": CREATURE, "once": True, "gives": [
            {"enters_with": {"counters": [["finality", 1]]}}, {"add_subtype": "Vampire"}]}}))]},
    "Captain N'ghathrod": {"d4e257": [when(
        {"step_begins": {"step": "end"}}, {"put_onto_battlefield": {"what": FIRST, "yours": True}},
        targets=[target({"card_in": {"zone": "graveyard", "filter": every({"any_of": [ARTIFACT, CREATURE]}, {"owner": "opponent"}, {
            "this_turn": {"moves": {"what": "any", "from": "library", "to": "graveyard"}}})}})])]},
    "Tato Farmer": {"c473c7": [activated(
        ["tap"], {"put_onto_battlefield": {"what": FIRST, "yours": True, "tapped": True}},
        targets=[target({"card_in": {"zone": "graveyard", "filter": every(LAND, {"this_turn": {"mills": {"who": "any", "what": "any"}}})}})])]},
    "Descendants' Fury": {"7e26e2": [when(
        {"deals_damage": {"source": every(CREATURE, YOURS), "to": "player", "combat_only": True}},
        {"pay": {"cost": [{"sacrifice": {"what": every(CREATURE, {"is": "those"})}}], "then": [
            {"dig_until": {"until": every(CREATURE, {"shares": {"what": "creature_type", "with": "paid"}})}}, {"put_onto_battlefield": {"what": "last"}},
            {"put_on_library": {"what": "rest", "bottom": True, "random": True}}]}}, one_or_more=True)]},
    "Garnet, Princess of Alexandria": {"59450d": [when(
        {"attacks": "this"}, {"pick": {"from": {"each": every({"subtype": "Saga"}, YOURS, {"has_counter": "lore"})}, "any_number": True}},
        {"remove_counters": {"from": "picked", "kind": "lore", "count": 1}},
        {"put_counters": {"on": "this", "kind": "+1/+1", "count": "counters_removed"}})]},
    "Vraska, the Silencer": {"fc46fa": [when(
        {"dies": every(CREATURE, {"not": "token"}, THEIRS)},
        {"pay": {"cost": "{1}", "then": [{"put_onto_battlefield": {"what": "that", "tapped": True, "yours": True, "gives": [
            {"set_types": ["artifact"]}, {"set_subtypes": ["Treasure"]},
            {"add_ability": activated(["tap", "sacrifice_this"], {"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"]}})}]}}]}})]},
    "Myrkul, Lord of Bones": {"43338b": [when(
        {"dies": every(CREATURE, "other", {"not": "token"}, YOURS)},
        {"may": {"do": [{"exile": "that"}, {"if": {"is": {"at_least": [{"count_sel": "moved"}, 1]}, "then": [
            {"create_copy": {"of": "moved", "except": [{"set_types": ["enchantment"]}]}}]}}]}})]},
    "Bronzehide Lion": {"12d420": [when({"dies": "this"}, AS_AN_AURA(
        every(CREATURE, YOURS), activated([{"mana": "{G}{W}"}], modify("host", {"add_keyword": "indestructible"}))))]},
    "Harold and Bob, First Numens": {"2ed59e": [when({"dies": "this"}, AS_AN_AURA(
        every({"subtype": "Forest"}, YOURS), {"static": {"affects": "host", "gives": [{"add_ability": activated(
            ["tap"], {"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"], "times": 3}}, {"get_counters": {"kind": "rad", "count": 2}})}]}}),
        **{"if": {"matches": ["this", CREATURE]}})]},
    "Old-Growth Troll": {"21629d": [when({"dies": "this"}, AS_AN_AURA(
        every({"subtype": "Forest"}, YOURS), {"static": {"affects": "host", "gives": [
            {"add_ability": activated(["tap"], {"add_mana": {"mana": ["{G}{G}"]}})},
            {"add_ability": activated([{"mana": "{1}"}, "tap", "sacrifice_this"], "create a tapped 4/4 green Troll Warrior creature token with trample")}]}},
        loses=False), **{"if": {"matches": ["this", CREATURE]}})]},
    "Mathemagics": {"d63d7e": body({"draw": {"who": FIRST, "count": {"power_of_two": "x"}}}, targets=[target({"player": "any"})])},
    "World at War": {"54bc81": body({"extra_combat": {"after_second_main": True, "begins": [{"untap": {"each": every(CREATURE, {"this_turn": {"attacks": "any"}})}}]}})},
    "Banefire": {
        "ad6263": body({"if": {"is": {"at_least": ["x", 5]}, "then": [{"damage": {"amount": "x", "to": FIRST, "for_sure": True}}],
                               "else": [{"damage": {"amount": "x", "to": FIRST}}]}}, targets=[target("any_target")]),
        "88126b": [{"static": {"affects": "this", "gives": [{"rule": "cant_be_countered"}], "if": {"at_least": ["x", 5]}}}]},
    "Creative Technique": {"a00b7e": body(
        {"shuffle": "you"}, {"dig_until": {"until": {"not": LAND}}}, {"pick": {"from": "last", "all": True}}, {"exile": "picked"},
        {"put_on_library": {"what": {"among": {"those": "dug", "what": {"in_zone": "library"}}}, "bottom": True, "random": True}},
        {"cast": {"what": "picked"}})},
    "Gift of Doom": {"5c1ada": [{"as_turned_face_up": [
        {"pick": {"from": {"each": CREATURE}, "what": {"enchantable_by": "this"}, "up_to": True}}, {"attach": {"what": "this", "to": "picked"}}]}]},
    "Cecil, Dark Knight": {"705242": [when(
        {"deals_damage": {"source": "this", "to": "anything"}}, {"lose_life": {"amount": "that_much"}},
        {"if": {"is": {"at_least": ["starting_life", {"times": [2, {"life_of": "you"}]}]}, "then": [{"untap": "this"}, {"transform": "this"}]}})]},
    "Suncleanser": {"7908b8": [{"triggered": {"when": {"enters": "this"}, "do": {"modes": [
        body({"remove_all_counters": {"from": FIRST}},
             modify(FIRST, {"rule": "cant_get_counters"}, until={"while_this": "any"}), targets=[permanent(CREATURE)]),
        body({"lose_counters": {"who": FIRST}}, rules("cant_get_counters", who=FIRST, until={"while_this": "any"}), targets=[target({"player": "opponent"})])]}}}]},
    "Robber of the Rich": {"fac673": [when(
        {"attacks": "this"}, {"exile": top(who={"defending": "this"})},
        {"may_play": {"what": "last", "only_cast": True, "any_mana": "color", "until": "forever", "if": {
            "at_least": [{"objects_of": {"attacks": every({"subtype": "Rogue"}, YOURS)}}, 1]}}},
        **{"if": {"at_least": [{"hand_size_of": {"defending": "this"}}, {"plus": [{"hand_size_of": "you"}, 1]}]}})]},
    "Wheel of Misfortune": {"cacf49": body(
        SECRET_NUMBERS, {"damage": {"amount": "highest_vote", "to": HIGHEST_VOTERS}},
        {"discard": {"who": {"except": ["each_player", LOWEST_VOTERS]}, "count": 999}}, {"draw": {"who": {"except": ["each_player", LOWEST_VOTERS]}, "count": 7}})},
    "Menacing Ogre": {"2d70dc": [when(
        {"enters": "this"}, SECRET_NUMBERS, {"lose_life": {"who": HIGHEST_VOTERS, "amount": "highest_vote"}},
        {"if": {"is": {"are_among": ["you", HIGHEST_VOTERS]}, "then": [{"put_counters": {"on": "this", "kind": "+1/+1", "count": 2}}]}})]},
    "Echoes of Eternity": {"fe9e97": [{"triggers_again": {"of": every("colorless", "other", YOURS), "spells": every("colorless", YOURS)}}]},
    "Call Forth the Tempest": {"23843b": body({"damage": {
        "amount": {"total_of": {"casts_spell": {"what": "other"}}}, "to": {"each": every(CREATURE, THEIRS)}}})},
    "The Great Work": {"185258": [when(
        {"chapter": [3]}, rules({"may_play": {"from": "graveyard", "what": INSTANT_OR_SORCERY, "anyones": True, "exile_after": True}}),
        {"exile": "this"}, {"put_onto_battlefield": {"what": "last"}})]},
    "Mycosynth Lattice": {
        "766805": everywhere({"set_colors": []}),
        "c6f24e": [{"any_mana": {"any": "color", "everyone": True}}]},
    "Painter's Servant": {"bc770c": everywhere({"chosen": "add_color"})},
    "Barracks of the Thousand": {"16aaa1": [{"when_mana_spent": {
        "on": {"any_of": [ARTIFACT, CREATURE]}, "do": body(
            "create a white Gnome Soldier artifact creature token with \"~'s power and toughness are each equal to the number of artifacts and/or creatures you control.\"")}}]},
    "Firebender Ascension": {"554468": [when(
        {"causes_trigger": {"by": {"attacks": every(CREATURE, YOURS)}}}, {"put_counters": {"on": "this", "kind": "quest"}},
        {"if": {"is": {"at_least": [{"counters_on": {"on": "this", "kind": "quest"}}, 4]}, "then": [{"may": {"do": [{"copy_spell": {"what": "that", "new_targets": True}}]}}]}})]},
    "Aboleth Spawn": {"6ccc26": [when(
        {"causes_trigger": {"by": {"enters": every(CREATURE, THEIRS)}}}, {"may": {"do": [{"copy_spell": {"what": "that", "new_targets": True}}]}})]},
    "Aminatou's Augury": {"df28f2": body(
        {"exile": top(8)}, {"pick": {"from": "last", "what": LAND, "up_to": True}}, {"put_onto_battlefield": {"what": "last"}},
        *({"may_play": {"what": "rest", "spell": {"type": t}, "count": 1, "free": True, "only_cast": True}}
          for t in ["artifact", "battle", "creature", "enchantment", "instant", "kindred", "planeswalker", "sorcery"]))},
    "Zack Fair": {"4d5e1d": [activated(
        [{"mana": "{1}"}, "sacrifice_this"], modify(FIRST, {"add_keyword": "indestructible"}), {"put_counters_of": {"of": "this", "on": FIRST}},
        {"pick": {"from": were_attached("this", {"subtype": "Equipment"})}}, {"attach": {"what": "picked", "to": FIRST}}, targets=[permanent(CREATURE, YOURS)])]},
    "Hateful Eidolon": {"4e98b7": [when(
        {"dies": every(CREATURE, {"has_attached": {"subtype": "Aura"}})}, {"draw": {"count": {"count_sel": were_attached("that", every({"subtype": "Aura"}, YOURS))}}})]},
    "Fumble": {"a9c587": body(
        {"return_to_hand": FIRST}, modify(were_attached(FIRST, AURA_OR_EQUIPMENT), "gain_control", until="forever"),
        {"pick": {"from": {"each": every(CREATURE, {"not": {"is": FIRST}})}, "what": {"where": {"not": {"at_least": [
            {"count_sel": were_attached(FIRST, every({"subtype": "Aura"}, {"not": {"could_enchant": "whom"}}))}, 1]}}}}}, {"attach": {"what": were_attached(FIRST, AURA_OR_EQUIPMENT), "to": "picked"}},
        targets=[permanent(CREATURE)])},
    "Murderous Spoils": {"a66187": body(
        modify(FIRST, {"rule": "cant_be_regenerated"}), {"destroy": FIRST}, modify(were_attached(FIRST, {"subtype": "Equipment"}), "gain_control", until="forever"),
        targets=[permanent(CREATURE, {"not": {"color": "B"}})])},
    "Unbound Flourishing": {
        "bd3a13": [when({"casts_spell": {"what": every(PERMANENT_CARD, "x_in_cost")}}, {"double_x": "that"})],
        "9dd828": [when({"any_of": [{"casts_spell": {"what": every(INSTANT_OR_SORCERY, "x_in_cost")}},
                                    {"activates": {"who": "you", "not_mana": True, "x_in_cost": True}}]}, {"copy_spell": {"what": "that", "new_targets": True}})]},
    "Lifestream's Blessing": {"191029":
        {"card": {"counted_as_cast": [{"greatest": {"of": {"each": every(CREATURE, YOURS)}, "what": "power"}}]},
         **body({"draw": {"count": {"counted_as_cast": 0}}},
                {"if": {"is": {"cast_from": "exile"}, "then": [{"gain_life": {"amount": {"times": [2, {"counted_as_cast": 0}]}}}]}})}},
    "Emet-Selch of the Third Seat": {"ceba5e": [when(
        {"loses_life": "opponent"}, {"cast": {"what": FIRST, "free": False, "exile_after": True}}, {"if": {"is": "done", "then": [{"does": {"who": "you", "word": ONCE}}]}},
        targets=[grave(INSTANT_OR_SORCERY)], one_or_more=True, **NOT_YET)]},
    "Planetarium of Wan Shi Tong": {"f3c323": [when(
        {"any_of": [{"scries": "you"}, {"surveils": "you"}]}, {"look_at": top()}, {"cast": {"what": top()}},
        {"if": {"is": "done", "then": [{"does": {"who": "you", "word": ONCE}}]}}, **NOT_YET)]},
    "Weathered Sentinels": {"6d6c9f": [{"static": {"affects": "this", "gives": [{"combat": {"attacks_despite_defender": {"player": players(
        {"last_turn": {"of": "whom", "is": did({"attacks_player": {"what": "any", "whom": "you"}})}})}}}]}}]},
    "Duplicant": {"198665": [{"static": {
        "affects": "this", "gives": [{"set_pt": [{"power_of": LAST_CREATURE}, {"toughness_of": LAST_CREATURE}]}, {"set_creature_types_of": LAST_CREATURE},
                                     {"add_subtype": "Shapeshifter"}], "if": {"at_least": [{"count_sel": LAST_CREATURE}, 1]}}}]},
    "Misleading Signpost": {"d69603": [when({"enters": "this"}, reselect(FIRST), targets=[permanent(CREATURE, "attacking")], **DECLARING)]},
    "Portal Mage": {"d69603": [when({"enters": "this"}, reselect(FIRST), targets=[permanent(CREATURE, "attacking")], **DECLARING)]},
    "Tuvok, Chief Tactical Officer": {"42b60d": [when(
        {"enters": "this"}, {"for_each": {"of": FIRST, "do": [reselect("that")]}}, targets=[permanent(CREATURE, "attacking", min=0, max=2)], **DECLARING)]},
    "Windshaper Planetar": {"85c476": [when(
        {"enters": "this"}, {"for_each": {"of": {"each": every(CREATURE, "attacking")}, "do": [reselect("that")]}}, **DECLARING)]},
    "Capricopian": {"9ec1d5": [activated(
        [{"mana": "{2}"}], {"put_counters": {"on": "this", "kind": "+1/+1"}}, {"may": {"do": [{"reselect": {"what": "this", "players": True}}]}},
        **{"by": {"attacked_by": "this"}, "if": {"during": ["declare_attackers"]}})]},
    "Biomancer's Familiar": {"196211": [activated(["tap"], modify(FIRST, {"mark": "adapts freely"}), targets=[permanent(CREATURE)])]},
    "Derevi, Empyrial Tactician": {"6e9736": [activated(
        [{"mana": "{1}{G}{W}{U}"}], {"put_onto_battlefield": {"what": "this"}}, **{"from": "command"})]},
    "Lathiel, the Bounteous Dawn": {"e69a94": [when(
        {"step_begins": {"step": "end", "whose": "any"}}, {"counters_divided": {"targets": 0, "kind": "+1/+1"}},
        targets=[permanent(CREATURE, "other", min=0, max={"total_of": {"gains_life": "you"}}, divide={"total_of": {"gains_life": "you"}}, divide_less=True)],
        **{"if": did({"gains_life": "you"})})]},
    "Xantcha, Sleeper Agent": {
        "224f26": [{"static": {"affects": "this", "gives": [{"rule": "must_attack"}, {"combat": {"cant_attack": {"near": {"owner_of": "this"}}}}]}}],
        "c1ccde": [activated([{"mana": "{3}"}], {"lose_life": {"who": {"controller_of": "this"}, "amount": 2}}, {"draw": {}}, by="each_player")]},
    "Pendant of Prosperity": {"0c0ead": [activated(
        [{"mana": "{2}"}, "tap"], "draw a card, then you may put a land card from your hand onto the battlefield", {"draw": {"who": {"owner_of": "this"}}},
        {"pick": {"who": {"owner_of": "this"}, "from": cards("hand", who={"owner_of": "this"}), "what": LAND, "up_to": True}}, {"put_onto_battlefield": {"what": "last"}})]},
    "Gluntch, the Bestower": {"6ab284": [when(
        {"step_begins": {"step": "end"}}, {"choose": {"what": {"player": "each_player"}}},
        {"pick": {"who": "chosen_player", "from": {"each": every(CREATURE, {"controlled_by": "chosen_player"})}}},
        {"put_counters": {"on": "picked", "kind": "+1/+1", "count": 2}},
        another_player({"draw": {"who": LAST_CHOSEN}}, another_player({"create_token": {"token": "Treasure", "count": 2, "who": LAST_CHOSEN}})))]},
    "Oscorp Industries": {"2c1165": [{"in": {"zone": "graveyard", "ability": {"rules_for": {
        "rules": [{"may_play": {"from": "graveyard", "what": "this"}}], "if": did({"discards_one": {"what": "this"}})}}}}]},
    "Geode Golem": {"d92181": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"cast": {"what": cards("command", every("commander", {"owner": "you"})), "count": 1}})]},
    "Master Biomancer": {"73b42f": [{"static": {"affects": every(CREATURE, "other", YOURS), "gives": [
        {"enters_with": {"counters": [["+1/+1", {"power_of": "giver"}]], "gives": [{"add_subtype": "Mutant"}]}}]}}]},
    "The Great Synthesis": {"eda35d": [when(
        {"chapter": [1]}, {"draw": {"count": {"hand_size_of": "you"}}}, rules("no_max_hand_size", until={"while_this": YOURS}))]},
    "Selective Obliteration": {"173cfa": body(
        {"vote": {"for": {"words": ["white", "blue", "black", "red", "green"]}, "choosers": "each_player"}},
        {"exile": {"together": [{"each": every({"controlled_by": {"voters": name}}, only_color(c))}
                                for name, c in [("white", "W"), ("blue", "U"), ("black", "B"), ("red", "R"), ("green", "G")]]}})},
    "Stinging Study": {"cd5cd6": body(
        {"pick": {"from": {"together": [{"each": every("commander", {"owner": "you"})}, cards("command", every("commander", {"owner": "you"}))]}}},
        {"draw": {"count": {"mana_value_of": "picked"}}}, {"lose_life": {"amount": {"mana_value_of": "picked"}}})},
    "Transmutation Font": {"094082": [activated(
        [{"mana": "{3}"}, "tap", {"sacrifice": {"what": every(ARTIFACT, "token"), "count": 3}}, "different_names"],
        "search your library for an artifact card, put it onto the battlefield, then shuffle", sorcery_speed=True)]},
    "The Masamune": {"735846": [{"static": {"affects": "host", "gives": [{"add_ability": {"triggers_again": {
        "of": "this", "emblems": True, "by": {"dies": CREATURE}}}}]}}]},
    "Prisoner's Dilemma": {"36c572": body(
        {"vote": {"for": {"words": ["silence", "snitch"]}, "choosers": "each_opponent", "secret": True}},
        {"if": {"is": {"not": {"at_least": [{"votes": "snitch"}, 1]}}, "then": [{"damage": {"amount": 4, "to": "each_opponent"}}], "else": [
            {"if": {"is": {"not": {"at_least": [{"votes": "silence"}, 1]}}, "then": [{"damage": {"amount": 8, "to": "each_opponent"}}],
                    "else": [{"damage": {"amount": 12, "to": {"voters": "silence"}}}]}}]}})},
    "The Master, Multiplied": {"db9e2e": [rules({"spared_by_triggers": every(CREATURE, "token", YOURS)})]},
    "Library of Leng": {"8c5db6": [rules("discards_on_library")]},
    "Nowhere to Run": {"84eafa": [
        rules({"ignores_hexproof": every(CREATURE, THEIRS)}, who="each_player"), {"stops_triggers": {
            "by": {"becomes_target": {"what": "any", "by": "any"}}, "of": every(CREATURE, THEIRS), "ward": True}}]},
    "Flesh Duplicate": {"0681cf": [{"enters_as_copy": {
        "of": CREATURE, "except": [{"add_keyword": {"vanishing": 3}}], "unless": {"has_keyword": "vanishing"}}}]},
    "Jeweled Amulet": {
        "d46be7": [activated(
            [{"mana": "{1}"}, "tap"], {"put_counters": {"on": "this", "kind": "charge"}}, {"unmark": {"what": "this", "word": "noted {C}"}},
            {"if": {"is": {"at_least": [{"spent_of": {"what": "C"}}, 1]}, "then": [modify("this", {"mark": "noted {C}"}, until="forever")]}},
            *({"if": {"is": {"at_least": [{"spent_of": {"what": x}}, 1]}, "then": [{"choose": {"what": {"colors": [x]}}}]}} for x in "WUBRG"),
            **{"if": {"not": {"matches": ["this", {"has_counter": "charge"}]}}})],
        "577068": [
            activated(["tap", {"remove_counters": {"kind": "charge", "count": 1}}], {"add_mana": {"mana": ["{C}"]}}, **{"if": NOTED_COLORLESS}),
            activated(["tap", {"remove_counters": {"kind": "charge", "count": 1}}], {"add_mana": {"of": "chosen"}}, **{"if": {"not": NOTED_COLORLESS}})]},
    # Other than the ones before, other than the one that was destroyed.
    "In Oketra's Name": {"0a83b0": body(
        modify({"each": every({"subtype": "Zombie"}, YOURS)}, {"add_pt": [2, 1]}),
        modify({"each": every(CREATURE, YOURS, {"not": {"subtype": "Zombie"}})}, {"add_pt": [1, 1]}))},
    "Feast of Worms": {"1056a7": body(
        {"destroy": FIRST}, {"if": {"is": {"matches": [FIRST, {"supertype": "legendary"}]}, "then": [
            {"sacrifice": {"what": every(LAND, {"not": {"is": FIRST}}), "who": {"controller_of": FIRST}}}]}},
        targets=[permanent(LAND)])},
    "Artificial Evolution": {"262fc3": body(
        {"change_text": {"what": FIRST, "words": ["creature_type"], "not": ["Wall"]}}, targets=[target({"any_of": [{"spell": "any"}, {"permanent": "any"}]})])},
    "Exchange of Words": {"0b6400": [when({"enters": "this"}, {"exchange_text": {
        "what": [FIRST], "until": {"while_this": "any"}}}, targets=[permanent(CREATURE, min=2, max=2)])]},
    "Deadpool, Trading Card": {"75604b": [{"as_enters": [{"may": {"do": [
        {"pick": {"from": {"each": every(CREATURE, "other")}}}, {"exchange_text": {"what": ["this", "picked"]}}]}}]}]},
    "Balduvian Shaman": {"73c1dc": [activated(
        ["tap"], {"change_text": {"what": FIRST, "words": ["color"]}},
        modify(FIRST, {"add_keyword": {"cumulative_upkeep": "{1}"}}, until="forever"),
        targets=[permanent(ENCHANTMENT, {"color": "W"}, YOURS, {"not": {"has_keyword": "cumulative_upkeep"}})])]},
    # Once from the battlefield, and once from the command zone.
    "Edgar Markov": {"67ae6a": [when(
        {"casts_spell": {"what": every({"subtype": "Vampire"}, "other")}}, "create a 1/1 black Vampire creature token", **more, **{"if": {"at_least": [x, 1]}}) for more, x in (
            ({}, {"count": {"is": "this"}}), ({"from": "command"}, {"count_sel": cards("command", {"is": "this"})}))]},
    "Mjölnir, Hammer of Thor": {"40fd34": [activated(
        [{"mana": "{1}"}], {"attach": {"what": "this", "to": FIRST}}, called="equip", sorcery_speed=True,
        targets=[permanent(CREATURE, {"supertype": "legendary"}, {"not": {"subtype": "Villain"}}, {"any_of": [{"color": "W"}, {"color": "R"}]}, YOURS)])]},
    "Titan's Presence": {"c55bce": body(
        {"if": {"is": {"at_least": [{"power_of": "paid"}, {"power_of": FIRST}]}, "then": [{"exile": FIRST}]}}, targets=[permanent(CREATURE)])},
    "Master of Cruelties": {"4d3408": [when(
        {"unblocked": "this"}, {"set_life": {"who": "that_player", "to": 1}}, modify("this", {"rule": "no_combat_damage"}, until="end_of_combat"),
        **{"while": {"matches": ["this", {"attacking_player": "each_player"}]}})]},
    "Illusionist's Gambit": {"c647cc": body(
        {"pick": {"from": {"each": every(CREATURE, "attacking")}, "all": True}}, {"remove_from_combat": "picked"}, {"untap": "picked"},
        {"extra_phases": ["combat"]}, {"later": {"when": {"step_begins": {"step": "begin_combat", "whose": "any"}}, "do": [
            modify("picked", {"rule": "must_attack"}, {"combat": {"cant_attack": {"near": "you"}}}, until="end_of_combat")]}})},
}
