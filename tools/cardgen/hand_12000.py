"""Definitions for single lines of cards, see by_hand.py: cards of middling popularity."""
import itertools

from hand_cards import *  # noqa: F403
from hand_cards import (ARTIFACT, BASIC_LAND, CREATURE, ENCHANTMENT, INSTANT_OR_SORCERY, LAND, MINE, FIRST, SECOND, PERMANENT_CARD, THEIRS, YOURS, body, cards,
                        equal, every, grave, minus, modify, permanent, rules, target, top, when)

PLAYER = target({"player": "any"})
OPPONENT = target({"player": "opponent"})
THIRD = {"target": 2}

MINE_CREATURES = {"each": every(CREATURE, YOURS)}


def activated(cost, *effects, targets=None, **more):
    """An activated ability; its cost can be mana in words."""
    cost = [cost if cost == "tap" else {"mana": cost}] if isinstance(cost, str) else cost
    return {"activated": {"cost": cost, **more, "do": body(*effects, targets=targets)}}


def count(*filters):
    return {"count": every(*filters)}


def greatest(of, what="power"):
    return {"greatest": {"of": of, "what": what}}


def put(on, n=1, kind="+1/+1"):
    return {"put_counters": {"on": on, "kind": kind, **({"count": n} if n != 1 else {})}}


def if_(condition, *then, otherwise=()):
    return {"if": {"is": condition, "then": list(then), **({"else": list(otherwise)} if otherwise else {})}}


def may(*do, **more):
    return {"may": {"do": list(do), **more}}


def awakened(key):
    """Landfall for a 3/3 land with haste."""
    return {key: [when({"enters": every(LAND, YOURS)}, may(modify(
        FIRST, {"add_type": "creature"}, {"add_subtype": "Elemental"}, {"set_pt": [3, 3]}, {"add_keyword": "haste"})), targets=[permanent(LAND, YOURS)])]}


# How often this ability has resolved this turn, with the effect at its start.
RESOLVES = {"does": {"word": "resolves"}}
TIMES = {"happened": {"does": {"what": "this", "word": "resolves"}}}
HURTS_PLAYER = {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}
AURAS_ON_THIS = count({"subtype": "Aura"}, {"attached_to": "this"})
COLORS = {"white": "W", "blue": "U", "black": "B", "red": "R", "green": "G"}
DISCARDED_BIGGEST = every({"owned_by": "you"}, {"mana_value_at_least": {"greatest": {"of": "moved", "what": "mana_value"}}})
MILLED_CREATURES = {"among": {"those": "last", "what": every(CREATURE, {"in_zone": "graveyard"})}}


def cost_less_for(word, color):
    return {"change_cost": {"spells": {"color": color}, "by": -1, "if": {"chose": word}}}


def second_or_bottom(what):
    """Its owner chooses where it goes in their library."""
    return [{"choose": {"who": {"owner_of": what}, "what": {"word": ["second from the top", "bottom"]}}},
            if_({"chose": "bottom"}, {"put_on_library": {"what": what, "bottom": True}}, otherwise=[{"put_on_library": {"what": what, "under": 1}}])]


def clash(*win, otherwise=()):
    return [{"choose": {"what": {"player": "each_opponent"}}}, {"action": {"clash": "chosen_player"}}, if_({"chose": "won the clash"}, *win, otherwise=otherwise)]


def basics_for(tapped):
    """For each land that is gone, its controller may search for a basic land."""
    lost = {"count_sel": {"among": {"those": "moved", "what": every(LAND, {"controlled_by": "whom"})}}}
    return {"may": {"who": {"players_who": ["each_player", {"at_least": [lost, 1]}]}, "do": [{"pick": {
        "who": "that_player", "from": cards("library", who="that_player"), "what": BASIC_LAND, "search": True, "up_to": True,
        "count": {"count_sel": {"among": {"those": "moved", "what": every(LAND, {"controlled_by": "that_player"})}}}}},
        {"put_onto_battlefield": {"what": "last", **({"tapped": True} if tapped else {})}}, {"shuffle": "searched"}]}}


def each_of_three(n):
    return [when({"attacks": "this"}, {"damage": {"amount": n, "to": {"together": [FIRST, SECOND, THIRD]}}},
                 targets=[permanent(CREATURE, min=0), target({"player": "any"}, min=0), permanent({"type": "planeswalker"}, min=0)])]


MOST_LANDS = {"highest": {"among": "each_player", "value": count(LAND, {"controlled_by": "that_player"})}}
COUNTERED = {"among": {"those": "last", "what": {"in_zone": "library"}}}
SEARCH_INSTANT = [x for n in (3, 2, 1) for x in (
    {"pick": {"from": cards("library"), "what": every({"type": "instant"}, {"mana_value_at_least": n}, {"mana_value_at_most": n}), "search": True, "up_to": True, "reveal": True}},
    {"return_to_hand": "last"})]

CARDS = {
    "Chaotic Transformation": {"204c2f": body(
        {"exile": {"together": [{"target": n} for n in range(5)]}},
        {"for_each": {"of": "moved", "in_chosen_order": True, "do": [
            {"dig_until": {"who": {"controller_of": "that"}, "until": {"shares": {"what": "card_type", "with": "that"}}}},
            {"put_onto_battlefield": {"what": "last"}}, {"shuffle": {"controller_of": "that"}}]}},
        targets=[permanent(t, min=0) for t in (ARTIFACT, CREATURE, ENCHANTMENT, {"type": "planeswalker"}, LAND)])},
    "Procrastinate": {"bfeaf7": body({"tap": FIRST}, put(FIRST, {"times": [2, "x"]}, "stun"), targets=[permanent(CREATURE)])},
    "Face of Divinity": {"a5853e": [{"static": {"affects": "host", "gives": [{"add_keyword": "first_strike"}, {"add_keyword": "lifelink"}],
                                                "if": {"at_least": [count({"subtype": "Aura"}, "other", {"attached_to": "host"}), 1]}}}]},
    "Zimone, All-Questioning": {"739591": [when(
        {"step_begins": {"step": "end"}}, {"create_token": {"token": "Primo, the Indivisible, a legendary 0/0 green and blue Fractal creature token"}},
        put("last", count(LAND, YOURS)), **{"if": {"all": [{"at_least": [{"happened": {"enters": every(LAND, YOURS)}}, 1]}, {"prime": count(LAND, YOURS)}]}})]},
    "Narfi, Betrayer King": {"3d1647": [{"static": {
        "affects": every(CREATURE, "other", YOURS, {"any_of": [{"supertype": "snow"}, {"subtype": "Zombie"}]}), "gives": [{"add_pt": [1, 1]}]}}]},
    "Tales of the Ancestors": {"94ea78": body({"draw": {"who": "each_player", "count": {"plus": [
        {"highest": {"among": "each_player", "value": {"hand_size_of": "that_player"}}}, {"times": [-1, {"hand_size_of": "whom"}]}]}}})},
    "Hollow Marauder": {"d95322": [when(
        {"enters": "this"}, {"discard": {"who": FIRST}},
        {"draw": {"count": {"count_sel": {"players_who": [FIRST, {"not": {"at_least": [{"count_sel": {"among": {
            "those": "moved", "what": every({"owned_by": "whom"}, {"mana_value_at_least": 4})}}}, 1]}}]}}}},
        targets=[target({"player": "opponent"}, min=0, max=99)])]},
    "Fall of the Impostor": {"be2329": [when(
        {"chapter": [3]},
        {"pick": {"from": {"each": every(CREATURE, {"controlled_by": FIRST}, {"power_at_least": greatest({"each": every(CREATURE, {"controlled_by": FIRST})})})}}},
        {"exile": "last"}, targets=[OPPONENT])]},
    "Embodiment of Fury": awakened("ac302f"),
    "Dragon Turtle": {"1bfda4": [when(
        {"enters": "this"}, {"tap": {"together": ["this", FIRST]}}, {"stays_tapped": {"together": ["this", FIRST]}}, targets=[permanent(CREATURE, THEIRS, min=0)])]},
    "Park Heights Maverick": {"32b488": [when(
        {"any_of": [{"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"dies": "this"}]}, "proliferate")]},
    "Urge to Feed": {"e7ff2d": body(
        modify(FIRST, {"add_pt": [-3, -3]}), {"pick": {"from": {"each": every({"subtype": "Vampire"}, CREATURE, YOURS, {"not": "tapped"})}, "any_number": True}},
        {"tap": "picked"}, if_("done", put("picked")), targets=[permanent(CREATURE)])},
    "Ingenious Mastery": {"d623c3": body(if_(
        {"cast_as": "other cost"}, {"draw": {"count": 3}}, {"choose": {"what": {"player": "each_opponent"}}},
        {"create_token": {"token": "Treasure", "count": 2, "who": "chosen_player"}}, {"they_scry": {"who": "chosen_player", "count": 2}},
        otherwise=[{"draw": {"count": "x"}}]))},
    "Awakening of Vitu-Ghazi": {"ebbf32": body(
        put(FIRST, 9), modify(FIRST, {"set_name": "Vitu-Ghazi"}, {"add_supertype": "legendary"}, {"add_type": "creature"}, {"add_subtype": "Elemental"},
                              {"set_pt": [0, 0]}, {"add_keyword": "haste"}, until="forever"), targets=[permanent(LAND, YOURS)])},
    "Nezumi Graverobber": {"a1961a": [activated(
        "{1}{B}", {"exile": FIRST}, if_({"not": {"at_least": [{"count_sel": cards("graveyard", who={"owner_of": FIRST})}, 1]}}, {"transform": "this"}),
        targets=[target({"card_in": {"zone": "graveyard", "filter": {"owner": "opponent"}}})])]},
    "Shaile, Dean of Radiance": {"c7c306": [activated("tap", put({"each": every(CREATURE, {"this_turn": {"enters": YOURS}})}))]},
    "See the Unwritten": {"88ad41": body(
        {"reveal": top(8)}, {"pick": {"from": "last", "what": CREATURE, "up_to": True, "count": {"if": {
            "is": {"at_least": [count(CREATURE, YOURS, {"power_at_least": 4}), 1]}, "then": 2, "else": 1}}}},
        {"put_onto_battlefield": {"what": "last"}}, {"put_into_graveyard": "rest"}), "0f35ba": []},
    "Rekindling Phoenix": {"fffba3": [when({"dies": "this"}, {"create_token": {"token": "0/1 red Elemental creature token", "except": [{"add_ability": when(
        {"step_begins": {"step": "upkeep"}}, {"sacrifice_objects": "this"}, {"put_onto_battlefield": {"what": FIRST}},
        modify("last", {"add_keyword": "haste"}), targets=[grave({"named": "Rekindling Phoenix"})])}]}})]},
    "Ox Drover": {"19b30e": [{"static": {"affects": "this", "gives": [{"blocked_only_by": {"not": {"subtype": "Ox"}}}]}}]},
    "Terrifying Presence": {"73bb4e": body(
        {"change_damage": {"how": {"from": every(CREATURE, {"not": {"is": FIRST}}), "combat": True, "prevent": "that_much"}, "until": "end_of_turn"}},
        targets=[permanent(CREATURE)])},
    "Timber Paladin": {
        "415283": [{"static": {"affects": "this", "gives": [{"set_pt": [3, 3]}], "if": {"all": equal(AURAS_ON_THIS, 1)}}}],
        "502546": [{"static": {"affects": "this", "gives": [{"set_pt": [5, 5]}, {"add_keyword": "vigilance"}], "if": {"all": equal(AURAS_ON_THIS, 2)}}}],
        "614b2b": [{"static": {"affects": "this", "gives": [{"set_pt": [10, 10]}, {"add_keyword": "vigilance"}, {"add_keyword": "trample"}],
                               "if": {"at_least": [AURAS_ON_THIS, 3]}}}]},
    "Mogg Infestation": {"df2214": body(
        {"destroy": {"each": every(CREATURE, {"controlled_by": FIRST})}},
        {"create_token": {"token": "1/1 red Goblin creature token", "who": FIRST, "count": {"times": [2, {"count_sel": {"among": {"those": {"moved_to": "graveyard"}, "what": CREATURE}}}]}}},
        targets=[PLAYER])},
    "Skanos Dragonheart": {"c2d25e": [when(
        {"attacks": "this"}, modify("this", {"add_pt": [greatest({"together": [{"each": every({"subtype": "Dragon"}, "other", YOURS)}, cards("graveyard", {"subtype": "Dragon"})]})] * 2}))]},
    "Ascendant Spirit": {"4b5b8a": [activated("{S}{S}{S}{S}", if_(
        {"matches": ["this", {"subtype": "Angel"}]}, put("this", 2),
        modify("this", {"add_ability": when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"draw": {}})}, until="forever")))]},
    "Gorex, the Tombshell": {"fade54": [when(
        {"any_of": [{"attacks": "this"}, {"dies": "this"}]}, {"pick": {"from": cards("exile", "exiled_with_this", "each_player"), "random": True}}, {"return_to_hand": "last"})]},
    "Amareth, the Lustrous": {"e62e9e": [when(
        {"enters": every("other", YOURS)}, {"pick": {"from": top(), "what": {"shares": {"what": "card_type", "with": "that"}}, "up_to": True, "reveal": True}},
        {"return_to_hand": "last"})]},
    "Ecological Appreciation": {"af7dc7": body(
        {"pick": {"from": {"together": [cards("library"), cards("graveyard")]}, "what": every(CREATURE, {"mana_value_at_most": "x"}), "search": True,
                  "up_to": True, "count": 4, "reveal": True, "limit": {"different": "name"}}},
        {"choose": {"what": {"player": "each_opponent"}}}, {"pick": {"who": "chosen_player", "from": "last", "count": 2}},
        {"put_onto_battlefield": {"what": "rest"}}, {"shuffle_into_library": "picked"}, {"exile_after": "this"})},
    "Open the Omenpaths": {"b9f739": {"choose": 1, "modes": [
        {"effects": [{"add_mana": {"mana": ["{%s}{%s}{%s}{%s}" % (a, a, b, b) for a, b in itertools.combinations("WUBRG", 2)],
                                   "rule": {"only": {"spell": {"any_of": [CREATURE, ENCHANTMENT]}}}}}]},
        {"effects": [modify(MINE_CREATURES, {"add_pt": [1, 0]})]}]}},
    "Dovescape": {"f13725": [when(
        {"casts_spell": {"who": "any", "what": {"not": CREATURE}}}, {"counter": "that"},
        {"create_token": {"token": "1/1 white and blue Bird creature token with flying", "who": "that_player", "count": {"mana_value_of": "that"}}})]},
    "Fight for the Throne": {"ef8aea": body(
        put(FIRST), {"fight": [FIRST, SECOND]},
        {"later": {"when": {"dies": {"is": SECOND}}, "until": "end_of_turn", "if": {"at_least": [count("commander", {"owner": "you"}, YOURS), 1]},
                   "do": [{"gain_title": {"who": "you", "title": "monarch"}}]}},
        targets=[permanent(CREATURE, YOURS), permanent(CREATURE, THEIRS)])},
    "Decree of Annihilation": {"e8b396": body({"exile": {"together": [
        {"each": {"any_of": [ARTIFACT, CREATURE, LAND]}}, cards("graveyard", who="each_player"), cards("hand", who="each_player")]}})},
    "The Great Aurora": {"b0cb17": body(
        {"shuffle_into_library": {"together": [{"each": "any"}, cards("hand", who="each_player")]}},
        {"draw": {"who": "each_player", "count": {"count_sel": {"among": {"those": {"moved_to": "library"}, "what": {"owned_by": "whom"}}}}}},
        {"pick": {"who": "each_player", "from": cards("hand", who="that_player"), "what": LAND, "any_number": True}},
        {"put_onto_battlefield": {"what": "last"}}, {"exile_after": "this"})},
    "Rubble Rouser": {"e5a26d": [activated(
        ["tap", {"exile": {"count": 1}}], {"add_mana": {"mana": ["{R}"]}}, {"when_you_do": body({"damage": {"amount": 1, "to": "each_opponent"}})})]},
    "Sidequest: Hunt the Mark": {"3123d4": [when(
        {"step_begins": {"step": "end"}}, "create a Treasure token",
        if_({"at_least": [count({"subtype": "Treasure"}, YOURS), 3]}, {"transform": "this"}),
        **{"if": {"at_least": [{"happened": {"dies": every(CREATURE, THEIRS)}}, 1]}})]},
    "Cephalid Constable": {"b63f6d": [when(
        HURTS_PLAYER, {"return_to_hand": FIRST}, targets=[permanent({"controlled_by": "that_player"}, min=0, max="that_much")])]},
    "Ashling the Pilgrim": {"48b274": [activated(
        "{1}{R}", RESOLVES, put("this"), if_({"all": equal(TIMES, 3)}, {"remove_all_counters": {"from": "this", "kind": "+1/+1"}},
                                             {"damage": {"amount": "counters_removed", "to": {"together": [{"each": CREATURE}, "each_player"]}}}))]},
    "Invert": {"68b5d7": body(modify(FIRST, "switch_pt"), targets=[permanent(CREATURE, min=0, max=2)])},
    "Invent": {"218d1e": body(
        {"pick": {"from": cards("library"), "what": INSTANT_OR_SORCERY, "search": True, "up_to": True, "count": 2, "reveal": True,
                  "limit": {"each_of": [{"type": "instant"}, {"type": "sorcery"}]}}},
        {"return_to_hand": "last"}, {"shuffle": "searched"})},
    "Exquisite Archangel": {"86ce3b": [rules({"instead_of_losing": {"do": [{"exile": "this"}, {"set_life": {"who": "you", "to": "starting_life"}}]}})]},
    "Lich's Mirror": {"1bbf64": [rules({"instead_of_losing": {"do": [
        {"shuffle_into_library": {"together": [cards("hand"), cards("graveyard"), {"each": {"owner": "you"}}]}}, {"draw": {"count": 7}}, {"set_life": {"who": "you", "to": 20}}]}})]},
    "Super-Adaptoid": {"924fd5": [when(
        {"any_of": [{"enters": "this"}, {"attacks": "this"}]},
        *(if_({"all": [{"matches": [FIRST, {"has_keyword": k}]}, {"not": {"matches": ["this", {"has_keyword": k}]}}]}, put("this", kind=k)) for k in (
            "haste", "flying", "first_strike", "double_strike", "deathtouch", "indestructible", "lifelink", "menace", "reach", "trample", "vigilance")),
        targets=[permanent(CREATURE, "other")])]},
    "Heaven Sent": {"c781c0": [when(
        {"chapter": [3]}, {"damage": {"amount": 1, "to": "each_opponent"}},
        if_({"any_player": ["each_opponent", {"at_least": [0, {"life_of": "that_player"}]}]}, {"draw": {"count": 7}},
            otherwise=[{"exile": "this"}, {"may_play": {"what": "last", "only_cast": True}}]))]},
    "Choice of Damnations": {"09c3af": body(
        {"choose": {"who": FIRST, "what": {"number": [0, {"plus": [{"life_of": FIRST}, count({"controlled_by": FIRST}), 20]}]}}},
        may({"lose_life": {"who": FIRST, "amount": "chosen_number"}}, otherwise=[
            {"pick": {"who": FIRST, "from": {"each": {"controlled_by": FIRST}}, "count": "chosen_number"}},
            {"controller_sacrifices": {"except": [{"each": {"controlled_by": FIRST}}, "picked"]}}]),
        targets=[OPPONENT])},
    "Dark Matter Manipulator": {"f23081": [{"static": {"affects": "this", "gives": [
        {"add_pt": [{"times": [2, {"share": {"of": {"count_sel": cards("graveyard")}, "parts": 7}}]}, 0]}]}}]},
    "Ent's Fury": {"2cd6cd": body(
        if_({"matches": [FIRST, {"power_at_least": 4}]}, put(FIRST)), modify(FIRST, {"add_pt": [1, 1]}), {"fight": [FIRST, SECOND]},
        targets=[permanent(CREATURE, YOURS), permanent(CREATURE, {"not": YOURS})])},
    "Guided Passage": {"358aa5": body(
        {"reveal": cards("library")}, {"choose": {"what": {"player": "each_opponent"}}},
        {"pick": {"who": "chosen_player", "from": cards("library"), "count": 3, "limit": {"each_of": [CREATURE, LAND, every({"not": CREATURE}, {"not": LAND})]}}},
        {"return_to_hand": "last"}, {"shuffle": "you"})},
    "Concerted Defense": {"c367a7": body(
        {"pay": {"who": {"controller_of": FIRST}, "cost": "{1}", "times": {"plus": [1, {"party": "you"}]}, "else": [{"counter": FIRST}]}},
        targets=[target({"spell": {"not": CREATURE}})])},
    # The other card counts these, and nothing else looks at it.
    "Diligent Farmhand": {"bb7b3d": []},
    "Muscle Burst": {"05bbf1": body(modify(FIRST, {"add_pt": [{"plus": [3, {"count_sel": cards(
        "graveyard", {"any_of": [{"named": "Muscle Burst"}, {"named": "Diligent Farmhand"}]}, "each_player")}]}] * 2}), targets=[permanent(CREATURE)])},
    "Cultural Exchange": {"761933": body(
        {"pick": {"from": {"each": every(CREATURE, {"controlled_by": FIRST})}, "up_to": True, "count": count(CREATURE, {"controlled_by": SECOND})}},
        {"pick": {"from": {"each": every(CREATURE, {"controlled_by": SECOND})}, "count": {"count_sel": "picked"}, "more": True}},
        {"exchange_control": [{"among": {"those": "last", "what": {"controlled_by": x}}} for x in (FIRST, SECOND)]},
        targets=[PLAYER, target({"player": "any"}, another=True)])},
    "Moonstone Harbinger": {"72180b": [when(
        {"any_of": [{"gains_life": "you"}, {"loses_life": "you"}]},
        modify({"each": every({"subtype": "Bat"}, YOURS)}, {"add_pt": [1, 0]}, {"add_keyword": "deathtouch"}), **{"while": "your_turn"}, once_per_turn=True)]},
    "Elderscale Wurm": {"4c0d27": [rules({"damage_leaves": 7})]},
    "Dagger Caster": {"a5d984": [when({"enters": "this"}, {"damage": {"amount": 1, "to": {"together": ["each_opponent", {"each": every(CREATURE, THEIRS)}]}}})]},
    "Precursor Golem": {"4659fa": [when(
        {"casts_spell": {"who": "any", "what": every(INSTANT_OR_SORCERY, {"targets_only": {"permanent": {"subtype": "Golem"}}})}},
        {"copy_spell": {"who": "that_player", "what": "that", "new_targets": False, "aimed_at": {"each": every({"subtype": "Golem"}, {"not": {"is": {"targets_of": "that"}}})}}})]},
    "Seal of the Guildpact": {
        "b00eea": [{"as_enters": [{"choose": {"what": {"word": list(COLORS)}, "count": 2}}]}], "ef2af5": [cost_less_for(*x) for x in COLORS.items()]},
    "Cait, Cage Brawler": {"c85deb": [when(
        {"attacks": "this"}, {"draw": {"who": {"together": ["you", {"defending": "this"}]}}}, {"discard": {"who": {"together": ["you", {"defending": "this"}]}}},
        if_({"at_least": [{"count_sel": {"among": {"those": "moved", "what": DISCARDED_BIGGEST}}}, 1]}, put("this", 2)))]},
    "Sinister Waltz": {"8dd098": body(
        {"pick": {"from": FIRST, "count": 2, "random": True}}, {"put_onto_battlefield": {"what": "last"}}, {"put_on_library": {"what": "rest", "bottom": True}},
        targets=[grave(CREATURE, min=3, max=3)])},
    "Plunge into Darkness": {"1de624": {"choose": 1, "modes": [
        {"effects": ["Sacrifice any number of creatures. You gain 3 life for each creature sacrificed this way."]},
        {"effects": [{"pay": {"cost": [{"pay_life": "x"}], "then": [
            {"pick": {"from": top("x")}}, {"return_to_hand": "last"}, {"exile": "rest"}]}}]}]}},
    "Soulfire Grand Master": {"3ad489": [activated("{2}{U/R}{U/R}", rules({"spells_gain": {
        "what": every(INSTANT_OR_SORCERY, {"cast_from": ["hand"]}), "next": True,
        # Only as it resolves, and a spell that exiles itself is still exiled.
        "gives": [{"add_ability": {"as_resolves": [{"modify": {"what": "this", "gives": [{"add_ability": {
            "instead_of_graveyard": {"what": "this", "to": "hand"}}}]}}]}}]}}))]},
    "From the Ashes": {"cd08e0": body(
        {"destroy": {"each": every(LAND, {"not": {"supertype": "basic"}})}},
        basics_for(False))},
    "Chandra, Heart of Fire": {"913512": [activated(
        [{"loyalty": -9}], {"pick": {"from": {"together": [cards("graveyard"), cards("library")]}, "what": every({"color": "R"}, INSTANT_OR_SORCERY),
                                     "search": True, "any_number": True}},
        {"exile": "last"}, {"may_play": {"what": "last", "only_cast": True}}, {"shuffle": "you"}, {"add_mana": {"mana": ["{R}" * 6]}})]},
    # Milling more than one card at once, or cards that go elsewhere, is no end.
    "Helm of Obedience": {"b9a755": [activated([{"mana": "{X}"}, "tap", "nonzero_x"], {"repeat": {"times": 1, "do": [
        {"mill": {"who": FIRST, "count": 1}}, {"for_each": {"of": FIRST, "do": [{"add_up": {"count_sel": {"among": {"those": "last", "what": {"in_zone": "graveyard"}}}}}]}},
        if_({"at_least": [{"count_sel": MILLED_CREATURES}, 1]}, {"pick": {"from": MILLED_CREATURES}}, {"sacrifice_objects": "this"},
            {"put_onto_battlefield": {"what": "picked", "yours": True}},
            otherwise=[if_({"all": [{"at_least": [{"count_sel": "last"}, 1]}, {"not": {"at_least": [{"added_up": FIRST}, "x"]}}]}, "again")])]}}, targets=[OPPONENT])]},
    "Ziatora's Envoy": {"9a25c2": [when(
        HURTS_PLAYER, {"look_at": top()}, {"cast": {"what": top(), "free": True, "play": True, "spell": {"any_of": [LAND, {"mana_value_at_most": "that_much"}]}}},
        if_({"not": "done"}, {"return_to_hand": top()}))]},
    "Fervent Mastery": {"8ad9d4": body(if_(
        {"cast_as": "other cost"}, {"choose": {"what": {"player": "each_opponent"}}},
        {"pick": {"who": "chosen_player", "from": cards("hand", who="chosen_player"), "any_number": True}}, {"discard_cards": "last"},
        {"draw": {"who": "chosen_player", "count": {"count_sel": "moved"}}})),
        "6f5c46": body("Search your library for up to three cards, put them into your hand, shuffle, then discard three cards at random.")},
    "Vislor Turlough": {"b83a0e": [when({"enters": "this"}, may(
        {"choose": {"what": {"player": "each_opponent"}}}, {"give_control": {"what": "this", "to": "chosen_player"}},
        if_("done", modify("this", {"combat": "goaded"}, until={"while_it": {"controlled_by": "chosen_player"}}))))]},
    "Frozen in Ice": {"7d58dc": [{"static": {"affects": "host", "gives": ["lose_all_abilities", {"rule": "cant_become_untapped"}]}}]},
    "Blossombind": {"b05f8c": [{"static": {"affects": "host", "gives": [{"rule": "cant_become_untapped"}]}}, {"change_counters": {"on": "host", "times": 0}}]},
    "Rescue from the Underworld": {"e513d4": body(
        {"later": {"when": {"step_begins": {"step": "upkeep"}}, "do": [{"put_onto_battlefield": {"what": {"together": [FIRST, "paid"]}, "yours": True}}]}},
        {"exile_after": "this"}, targets=[grave(CREATURE)])},
    "Kaya, Orzhov Usurper": {"94533e": [activated(
        [{"loyalty": -5}], {"damage": {"amount": {"count_sel": cards("exile", who=FIRST)}, "to": FIRST}}, {"gain_life": {"amount": {"count_sel": cards("exile", who=FIRST)}}},
        targets=[PLAYER])]},
    "Resplendent Marshal": {"2b1ee9": [when(
        {"any_of": [{"enters": "this"}, {"dies": "this"}]}, {"pick": {"from": cards("graveyard", every(CREATURE, "other")), "up_to": True}}, {"exile": "last"},
        if_("done", {"when_you_do": body(put({"each": every(CREATURE, YOURS, "other", {"shares": {"what": "creature_type", "with": "last"}})}))}))]},
    "Asmoranomardicadaistinaculdacar": {
        "982a5b": [{"card": {"ways": [{"name": "after a discard", "cost": "{B/R}", "if": {"at_least": [{"happened": {"discards": "you"}}, 1]}}]}}],
        "47e26d": [activated([{"sacrifice": {"what": {"subtype": "Food"}, "count": 2}}], {"damage": {"amount": 6, "to": FIRST, "from": FIRST}}, targets=[permanent(CREATURE)])]},
    # Without a creature card of an opponent, you say which of them chooses.
    "Dawnbreak Reclaimer": {"c5a799": [when(
        {"step_begins": {"step": "end"}}, {"pick": {"from": cards("graveyard", CREATURE, "each_opponent")}},
        if_({"at_least": [{"count_sel": "last"}, 1]}, {"choose": {"what": {"player": {"owner_of": "last"}}}}, otherwise=[{"choose": {"what": {"player": "each_opponent"}}}]),
        {"pick": {"who": "chosen_player", "from": cards("graveyard", CREATURE), "more": True}}, may({"put_onto_battlefield": {"what": "last"}}))]},
    "Agrus Kos, Eternal Soldier": {"7053c4": [when(
        {"becomes_target": {"what": "this", "by": "any", "of": every({"any_of": ["activated_ability", "triggered_ability"]}, {"targets_only": {"permanent": "this"}})}},
        {"pay": {"cost": "{1}{R/W}", "then": [{"copy_spell": {"what": "that", "new_targets": False, "aimed_at": {"each": every(CREATURE, YOURS, "other")}}}]}})]},
    "Cloudspire Coordinator": {"773ec8": [activated("tap", {"create_token": {
        "token": '1/1 colorless Pilot creature token with "This token saddles Mounts and crews Vehicles as though its power were 2 greater."',
        "count": {"objects_of": {"enters": every(YOURS, {"any_of": [{"subtype": "Mount"}, {"subtype": "Vehicle"}]})}}}})]},
    "Misfortune Teller": {"05c86d": [when(
        {"any_of": [{"enters": "this"}, HURTS_PLAYER]}, {"exile": FIRST}, if_({"matches": ["moved", CREATURE]}, "create a 2/2 black Rogue creature token"),
        if_({"matches": ["moved", LAND]}, "create a Treasure token"), if_({"not": {"matches": ["moved", {"any_of": [CREATURE, LAND]}]}}, {"gain_life": {"amount": 3}}),
        targets=[target({"card_in": {"zone": "graveyard", "filter": "any"}})])]},
    "Temporal Cleansing": {"06a1f8": body(*second_or_bottom(FIRST), targets=[permanent({"not": LAND})])},
    "Ghired, Conclave Exile": {"4942da": [when(
        {"attacks": "this"}, {"pick": {"from": {"each": every("token", CREATURE, YOURS)}}}, {"create_copy": {"of": "picked", "tapped": True, "attacking": True}})]},
    "Catastrophe": {"4d213a": body(
        {"choose": {"what": {"word": ["lands", "creatures"]}}}, if_({"chose": "lands"}, {"destroy": {"each": LAND}}, otherwise=[
            modify({"each": CREATURE}, {"rule": "cant_be_regenerated"}), {"destroy": {"each": CREATURE}}]))},
    "Kumena's Awakening": {"d953e9": [when({"step_begins": {"step": "upkeep"}}, if_(
        {"has_title": {"who": "you", "title": "citys_blessing"}}, {"draw": {}}, otherwise=[{"draw": {"who": "each_player"}}]))]},
    "March from Velis Vel": {"477818": body(
        {"choose": {"what": "nonbasic_land_type"}}, {"pick": {"from": {"each": every(LAND, YOURS, {"chosen": "land_type"})}, "all": True}},
        {"become_copy": {"what": "picked", "of": FIRST, "until": "end_of_turn"}}, modify("picked", {"add_keyword": "haste"}), targets=[permanent(CREATURE, YOURS)])},
    "Thawing Glaciers": {"e4182e": [activated(
        [{"mana": "{1}"}, "tap"], "Search your library for a basic land card, put that card onto the battlefield tapped, then shuffle.",
        {"later": {"when": {"step_begins": {"step": "cleanup", "whose": "any"}}, "do": [{"return_to_hand": "this"}]}})]},
    "Goldbug, Scrappy Scout": {"fb5265": [when({"attack_with": {"what": {"subtype": "Human"}, "at_least": 1, "this": True}}, {"draw": {}}, {"transform": "this"})]},
    "Flamewar, Brash Veteran": {
        "a750d7": [activated([{"sacrifice": {"what": every(ARTIFACT, "other")}}], put("this"), {"transform": "this"}, sorcery_speed=True)],
        "f898be": [activated([{"mana": "{1}"}, "discard_hand"], {"return_to_hand": cards("exile", every({"owner": "you"}, {"has_counter": "intel"}), "each_player")})]},
    "Flamewar, Streetwise Operative": {"01c872": [when(
        HURTS_PLAYER, {"exile_face_down": {"what": top("that_much")}}, put("last", kind="intel"), {"transform": "this"})]},
    "Jetfire, Ingenious Scientist": {"89c5f0": [activated(
        [{"remove_counters": {"kind": "+1/+1", "count": "x", "from": every(ARTIFACT, YOURS)}}, "nonzero_x"],
        {"add_mana": {"who": FIRST, "mana": ["{C}"], "times": "counters_removed", "rule": {"only": {"any_of": [{"spell": ARTIFACT}, {"ability": "any"}, "anything_else", "unlock", "turn_face_up"]}}}},
        {"transform": "this"}, targets=[PLAYER])]},
    "Jetfire, Air Guardian": {"1491aa": [activated("{U}{U}{U}", {"transform": "this"}, "Adapt 3.")]},
    "Arcee, Acrobatic Coupe": {"59f5b2": [when(
        {"casts_spell": {"targets": every({"any_of": [CREATURE, {"subtype": "Vehicle"}]}, YOURS)}}, put("this", "that_much"), {"transform": "this"},
        amount={"count_sel": {"among": {"those": {"targets_of": "that"}, "what": every({"any_of": [CREATURE, {"subtype": "Vehicle"}]}, YOURS)}}})]},
    "Arbiter of the Ideal": {"142bd0": [when(
        {"becomes_untapped": "this"}, {"reveal": top()}, {"pick": {"from": "last", "what": {"any_of": [ARTIFACT, CREATURE, LAND]}, "up_to": True}},
        {"put_onto_battlefield": {"what": "last", "counters": [["manifestation", 1]], "gives": [{"add_type": "enchantment"}]}})]},
    "Haunt the Network": {"67b0e5": body(
        "Create two 1/1 colorless Thopter artifact creature tokens with flying.", {"lose_life": {"who": FIRST, "amount": count(ARTIFACT, YOURS)}},
        {"gain_life": {"amount": count(ARTIFACT, YOURS)}}, targets=[OPPONENT])},
    "Valiant Rescuer": {"44a63a": [when({"cycles": {"who": "you", "what": "other"}}, "create a 1/1 white Human Soldier creature token", nth=1)]},
    "Druidic Ritual": {"d73955": body(
        # Nobody can choose to mill more cards than there are.
        if_({"at_least": [{"count_sel": cards("library")}, 3]}, may({"mill": {"count": 3}})), {"pick": {"from": cards("graveyard"), "up_to": True, "count": 2, "limit": {"each_of": [CREATURE, LAND]}}}, {"return_to_hand": "last"})},
    "Vraska, Swarm's Eminence": {
        "a568eb": [when({"any_of": [
            {"deals_damage": {"source": every(CREATURE, YOURS, {"has_keyword": "deathtouch"}), "to": "player"}},
            {"is_dealt": {"what": {"type": "planeswalker"}, "by": every(CREATURE, YOURS, {"has_keyword": "deathtouch"}), "source": True}}]}, put("that"))],
        "7cabaa": [activated([{"loyalty": -2}], {"create_token": {"token": "1/1 black Assassin creature token with deathtouch", "except": [{"add_ability": when(
            {"is_dealt": {"what": {"type": "planeswalker"}, "by": "this"}}, {"destroy": "that"})}]}})]},
    "Dark Dabbling": {"0ee754": body({"regenerate": FIRST}, {"draw": {}}, targets=[permanent(CREATURE)]), "dc59f9": body(if_(
        {"at_least": [{"count_sel": cards("graveyard", INSTANT_OR_SORCERY)}, 2]}, {"regenerate": {"each": every(CREATURE, YOURS, {"not": {"is": FIRST}})}}))},
    "New Perspectives": {"7646c5": [{"change_cost": {"abilities": "any", "called": "cycling", "instead": "{0}", "if": {"at_least": [{"hand_size_of": "you"}, 7]}}}]},
    "Spy Network": {"f629f4": body(
        {"look_at": {"together": [cards("hand", who=FIRST), top(1, FIRST), {"each": every(CREATURE, "face_down", {"controlled_by": FIRST})}]}},
        "Look at the top four cards of your library, then put them back in any order.", targets=[PLAYER])},
    "Taeko, the Patient Avalanche": {"791843": [when(
        {"moves": {"what": every(CREATURE, "other", YOURS), "from": "battlefield", "to": ["hand", "library", "exile", "command"]}}, {"scry": 1}, put("this"))]},
    "Rhino, Barreling Brute": {"43262e": [when({"attacks": "this"}, {"draw": {}}, **{"if": {
        "at_least": [{"happened": {"casts_spell": {"who": "you", "what": {"mana_value_at_least": 4}}}}, 1]}})]},
    "Scholarship Sponsor": {"5577d5": [when({"enters": "this"}, {"pick": {
        "who": {"players_who": ["each_player", {"at_least": [minus(MOST_LANDS, 1), count(LAND, {"controlled_by": "whom"})]}]},
        "from": cards("library", who="that_player"), "what": BASIC_LAND, "search": True, "up_to": True,
        "count": {"plus": [MOST_LANDS, {"times": [-1, count(LAND, {"controlled_by": "that_player"})]}]}}},
        {"put_onto_battlefield": {"what": "last", "tapped": True}}, {"shuffle": "searched"})]},
    "Too Evil to Stay Dead": {"12ddbc": body(
        {"put_onto_battlefield": {"what": FIRST}}, targets=[grave(CREATURE, {"any_of": [{"mana_value_at_most": 4}, {"where": {"paid": "teamwork"}}]})])},
    "Braided Net": {"cd2843": [activated(
        ["tap", {"remove_counters": {"kind": "net"}}], {"tap": FIRST}, modify(FIRST, {"rule": "cant_activate"}, until={"while_it": "tapped"}),
        targets=[permanent({"not": LAND}, "other")])]},
    "Braided Quipu": {"abc78a": [activated(
        [{"mana": "{3}{U}"}, "tap"], {"draw": {"count": count(ARTIFACT, YOURS)}}, {"put_on_library": {"what": "this", "under": 2}})]},
    "Gelatinous Cube": {"1efc78": [activated("{X}{B}", {"put_into_graveyard": FIRST}, targets=[target({"card_in": {"zone": "exile", "filter": every(
        "exiled_with_this", CREATURE, {"mana_value_at_least": "x"}, {"mana_value_at_most": "x"})}})])]},
    "Firemind's Foresight": {"44dcfc": body(*SEARCH_INSTANT, {"shuffle": "you"})},
    "Coin of Fate": {"23baa4": [activated(
        [{"mana": "{3}{W}"}, "tap", {"exile": {"what": CREATURE, "count": 2}}, "sacrifice_this"], {"choose": {"what": {"player": "each_opponent"}}},
        {"pick": {"who": "chosen_player", "from": {"among": {"those": "paid", "what": {"in_zone": "exile"}}}}}, {"put_on_library": {"what": "last", "bottom": True}},
        {"put_onto_battlefield": {"what": "rest", "tapped": True}}, {"gain_title": {"who": "you", "title": "monarch"}})]},
    "Embermouth Sentinel": {"46d992": [when({"enters": "this"}, may(
        {"pick": {"from": cards("library"), "what": BASIC_LAND, "search": True, "up_to": True, "reveal": True}},
        if_({"at_least": [count({"subtype": "Dragon"}, YOURS), 1]}, {"put_onto_battlefield": {"what": "last", "tapped": True}}, {"shuffle": "searched"},
            otherwise=[if_({"at_least": [{"count_sel": "last"}, 1]}, {"put_on_library": {"what": "last", "shuffled": True}}, otherwise=[{"shuffle": "searched"}])])))]},
    "Spell Crumple": {"a958fb": body(
        {"counter_into": {"what": FIRST, "zone": "library"}}, {"put_on_library": {"what": COUNTERED, "bottom": True}}, {"put_on_library": {"what": "this", "bottom": True}},
        targets=[target({"spell": "any"})])},
    "Hinder": {"072ada": body(
        {"choose": {"what": {"word": ["top", "bottom"]}}}, {"counter_into": {"what": FIRST, "zone": "library"}},
        if_({"chose": "bottom"}, {"put_on_library": {"what": COUNTERED, "bottom": True}}), targets=[target({"spell": "any"})])},
    "Thranduil's Decree": {"6ed041": body(
        if_({"matches": [FIRST, PERMANENT_CARD]}, {"counter_into": {"what": FIRST, "zone": "exile"}},
            {"may_play": {"what": {"among": {"those": "last", "what": {"in_zone": "exile"}}}, "until": "forever", "free": True, "only_cast": True}},
            otherwise=[{"counter": FIRST}]), targets=[target({"spell": "any"})])},
    "Tadeas, Juniper Ascendant": {"6e2e39": [{"static": {"affects": "this", "gives": [{"add_keyword": "hexproof"}], "if": {"not": {"matches": ["this", "attacking"]}}}}],
        # Whether something may block is seen from the attacker: it is "this".
        "1f8957": [when({"attacks": every(CREATURE, YOURS, {"keyword": "reach"})}, {"untap": "that"}, {"modify": {"what": "that", "gives": [
            {"blocked_only_by": {"not": every(CREATURE, {"power_at_least": {"plus": [{"power_of": "this"}, 1]}})}}], "until": "end_of_combat"}})]},
    "Tempting Wurm": {"bf7d5a": [when(
        {"enters": "this"}, {"pick": {"who": "each_opponent", "from": cards("hand", who="that_player"), "what": {"any_of": [ARTIFACT, CREATURE, ENCHANTMENT, LAND]}, "any_number": True}},
        {"put_onto_battlefield": {"what": "last"}})]},
    "Kaldring, the Rimestaff": {"8158d2": [activated("tap", rules({"may_play": {
        "from": "graveyard", "what": {"is": FIRST}, "gives": [{"enters_with": {"tapped": True}}]}}), targets=[grave({"supertype": "snow"}, PERMANENT_CARD)])]},
    "Spectral Arcanist": {"325c1c": [when({"enters": "this"}, {"cast": {
        "what": cards("graveyard", who="each_player"), "free": True, "exile_after": True,
        "spell": every(INSTANT_OR_SORCERY, {"mana_value_at_most": count({"subtype": "Spirit"}, YOURS)})}})]},
    "Galea, Kindler of Hope": {"e266f7": [
        rules({"may_play": {"from": "library", "what": {"subtype": "Aura"}}}, {"may_play": {"from": "library", "what": {"subtype": "Equipment"}, "by": "from the top"}}),
        when({"casts_spell": {"what": every({"subtype": "Equipment"}, {"cast_as": "from the top"})}}, modify("that", {"add_ability": when(
            {"enters": "this"}, {"attach": {"what": "this", "to": FIRST}}, targets=[permanent(CREATURE, YOURS)])}, until="forever"))]},
    "Whirlpool Whelm": {"a14cbf": body(*clash(
        may({"put_on_library": {"what": FIRST}}, otherwise=[{"return_to_hand": FIRST}]), otherwise=[{"return_to_hand": FIRST}]), targets=[permanent(CREATURE)])},
    "Lockjaw, Slobbering Teleporter": {"0530c1": [when(
        {"step_begins": {"step": "begin_combat"}}, put("this"), if_("done", {"when_you_do": body(
            modify({"together": ["this", FIRST]}, {"rule": "cant_be_blocked"}), targets=[permanent(CREATURE, YOURS, "other", min=0)])}),
        **{"if": {"at_least": [{"happened": {"casts_spell": {"who": "you", "what": {"not": CREATURE}}}}, 1]}})]},
    "Fortified Beachhead": {"4d9d52": [{"as_enters": [if_(
        {"not": {"at_least": [count({"subtype": "Soldier"}, YOURS), 1]}},
        {"pay": {"cost": [{"reveal": {"what": {"subtype": "Soldier"}}}], "else": [{"enter": {"tapped": True}}]}})]}]},
    "Zimone's Experiment": {"09af63": body(
        {"pick": {"from": top(5), "what": {"any_of": [CREATURE, LAND]}, "up_to": True, "count": 2, "reveal": True}},
        {"put_on_library": {"what": "rest", "bottom": True, "random": True}},
        {"put_onto_battlefield": {"what": {"among": {"those": "picked", "what": LAND}}, "tapped": True}},
        {"return_to_hand": {"among": {"those": "picked", "what": every(CREATURE, {"not": LAND})}}})},
    "Pippin's Bravery": {"862566": body(
        {"pay": {"cost": [{"sacrifice": {"what": {"subtype": "Food"}}}], "then": [modify(FIRST, {"add_pt": [4, 4]})], "else": [modify(FIRST, {"add_pt": [2, 2]})]}},
        targets=[permanent(CREATURE)])},
    "Storm, Windrider": {
        "e3d8ce": [rules({"cant_be_attacked": {"by": {"has_keyword": "flying"}}}),
                   {"static": {"affects": every(CREATURE, {"has_keyword": "flying"}), "gives": [{"combat": {"cant_block": {"each": every(CREATURE, {"controlled_by": {"controller_of": "giver"}})}}}]}}],
        "7b2b1f": [when({"casts_spell": {"targets": CREATURE}}, modify({"among": {"those": {"targets_of": "that"}, "what": CREATURE}}, {"add_keyword": "flying"}))]},
    "Galvanoth": {"4916f5": [when({"step_begins": {"step": "upkeep"}}, may(
        {"look_at": top()}, {"cast": {"what": top(), "free": True, "spell": INSTANT_OR_SORCERY}}))]},
    "Dream Pillager": {"40f298": [when(HURTS_PLAYER, {"exile": top("that_much")}, {"may_play": {"what": "last", "only_cast": True}})]},
    "Volatile Arsonist": {"9a9558": each_of_three(1)}, "Dire-Strain Anarchist": {"6f009b": each_of_three(2)},
    "Wave of Vitriol": {"7d9228": body(
        {"controller_sacrifices": {"each": {"any_of": [ARTIFACT, ENCHANTMENT, every(LAND, {"not": {"supertype": "basic"}})]}}}, basics_for(True))},
    "Scattering Stroke": {"bc8d8d": body({"counter": FIRST}, *clash(
        {"later": {"when": {"any_of": [{"step_begins": {"step": "precombat_main"}}, {"step_begins": {"step": "postcombat_main"}}]}, "do": [
            may({"add_mana": {"mana": ["{C}"], "times": {"mana_value_of": FIRST}}})]}}), targets=[target({"spell": "any"})])},
}
