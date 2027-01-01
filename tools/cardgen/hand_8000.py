"""Single lines of cards that are played less often, see by_hand.py."""
import itertools

from hand_cards import *  # noqa: F403

PLANESWALKER = {"type": "planeswalker"}
# The difference between the powers of what was chosen.
APART = {"plus": [{"greatest": {"of": "picked", "what": "power"}}, {"times": [-1, {"least": {"of": "picked", "what": "power"}}]}]}
SLEDGE = when(
    {"enters": "this"}, {"put_counters": {"on": FIRST, "kind": "+1/+1"}},
    {"if": {"is": {"not": {"matches": [FIRST, "this"]}}, "then": [modify(FIRST, {"add_keyword": "trample"}, {"add_ability": when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}},
        {"put_counters": {"on": "this", "kind": "+1/+1", "count": "that_much"}})})]}}, targets=[permanent(CREATURE)])
ANY_ABILITY = {"any_of": ["activated_ability", "triggered_ability"]}
GIVEN_AWAY = {"count": every({"owner": "you"}, THEIRS)}
TO_AN_OPPONENT = [
    {"exile": "this"}, {"choose": {"what": {"player": "each_opponent"}}}, {"put_onto_battlefield": {"what": "last", "under": "chosen_player"}}]
NONLAND_CARDS = {"count_sel": {"among": {"those": "last", "what": {"not": LAND}}}}
NONLAND_PICKED = {"count_sel": {"among": {"those": "picked", "what": {"not": LAND}}}}
TURTLES = {"any_of": [{"subtype": x} for x in ("Mutant", "Ninja", "Turtle")]}
# It dealt damage this turn, to whatever.
DEALT_DAMAGE = {"this_turn": {"any_of": [{"is_dealt": {"what": "any", "source": True}}, {"deals_damage": {"source": "any", "to": "player"}}]}}
# The opponents with less than half of their starting life total.
BELOW_HALF = {"count_sel": players({"not": {"at_least": [{"times": [2, {"life_of": "whom"}]}, "starting_life"]}}, "each_opponent")}
CARD_TYPES = {"kinds": {"of": cards("graveyard"), "what": "card_type"}}
ANYWHERE = ["hand", "graveyard", "exile", "library", "command"]


def exactly(*colors):
    return every(*({"color": x} if x in colors else {"not": {"color": x}} for x in "WUBRG"))


# The ten pairs of colors, and how many of them your permanents are.
PAIRS = [a + b for a, b in itertools.combinations("WUBRG", 2)]
PAIRS_OF_YOURS = {"plus": [{"if": {"is": have(exactly(*x)), "then": 1, "else": 0}} for x in PAIRS]}


def ONE_BACK_ON_TOP(what):
    """You may put such a card from your graveyard on top of your library."""
    return [{"pick": {"from": cards("graveyard"), "what": what, "up_to": True}}, {"put_on_library": {"what": "last"}}]


def those_who(event):
    """The opponents to whom this happened this turn."""
    return players(happened_to(event), "each_opponent")


END = {"step_begins": {"step": "end"}}
COMBAT_OF_ANY = {"step_begins": {"step": "begin_combat", "whose": "any"}}
AGREED = {"at_least": [{"count_sel": "agreed"}, 1]}
DESCENDED = did({"moves": {"what": every(PERMANENT_CARD, {"not": "token"}, {"owner": "you"}), "to": "graveyard"}})
RAISED_FOR_A_TURN = body(
    {"put_onto_battlefield": {"what": {"top_of_graveyard": {"what": CREATURE}}}}, modify("last", {"add_keyword": "haste"}),
    {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"exile": "last"}]}})
def INALLA(zone, there):
    """What she does on the battlefield, and the same in the command zone."""
    return when(
        {"enters": every({"subtype": "Wizard"}, "other", {"not": "token"}, YOURS)},
        {"pay": {"cost": "{1}", "then": [
            {"create_copy": {"of": "that"}}, modify("last", {"add_keyword": "haste"}, until="forever"),
            {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"exile": "last"}]}}]}},
        **{"if": there}, **({"from": zone} if zone else {}))
def CHEAPER_NEXT(n, spells=INSTANT_OR_SORCERY):
    """The next such spell this turn costs so much less."""
    return {"rules_for": {"rules": [{"change_cost": {"spells": spells, "by": {"times": [-1, n]}, "next": True}}]}}


DRIFT = [{"may": {"do": [{"exile": FIRST}, {"if": {"is": "done", "then": [BACK_LATER]}}]}}]
SEVERAL_VALUES = {"any_of": [{"all": [{"chose": "greater"}, {"matches": ["picked", {"mana_value_at_most": 4}]}]},
                             {"all": [{"chose": "not greater"}, {"matches": ["picked", {"mana_value_at_least": 5}]}]}]}
CARDS = {
    "Craig Boone, Novac Guard": {"13abf7": [when(
        {"attack_with": {"at_least": 2}}, {"put_counters": {"on": "this", "kind": "quest", "count": 2}},
        {"if": {"is": "done", "then": [{"when_you_do": body(
            {"may": {"who": {"controller_of": FIRST},
                     "do": [{"damage": {"amount": {"counters_on": {"on": "this", "kind": "quest"}}, "to": {"controller_of": FIRST}}}],
                     "otherwise": [{"damage": {"amount": {"counters_on": {"on": "this", "kind": "quest"}}, "to": FIRST}}]}},
            targets=[permanent(CREATURE, min=0)])}]}})]},
    # The name of the way marks the spell, and only one of these rules is needed for all of them.
    "Chiss-Goria, Forge Tyrant": {"702721": [when(
        {"attacks": "this"}, {"exile": top(5)},
        {"may_play": {"what": "last", "count": 1, "spell": ARTIFACT, "by": "forged", "until": "end_of_turn"}},
        {"if": {"is": {"not": did({"does": {"who": "you", "word": "lights the forge"}})}, "then": [
            {"rules_for": {"rules": [{"spells_gain": {"what": {"cast_as": "forged"}, "gives": [{"add_keyword": {"affinity": ARTIFACT}}]}}]}},
            {"does": {"who": "you", "word": "lights the forge"}}]}})]},
    "Open into Wonder": {"e64cce": body(
        modify(FIRST, {"rule": "cant_be_blocked"}, {"add_ability": when(
            {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"draw": {}})}),
        targets=[permanent(CREATURE, min="x", max="x")])},
    "Dragonlord Kolaghan": {"0730e0": [when(
        {"casts_spell": {"who": "opponent", "what": {"any_of": [CREATURE, PLANESWALKER]}}},
        {"lose_life": {"who": "that_player", "amount": 10}},
        **{"while": {"matches": ["that", {"shares": {"what": "name", "with": cards("graveyard", who="that_player")}}]}})]},
    "Sanctuary Warden": {"cb1e8f": [when(
        {"any_of": [{"enters": "this"}, {"attacks": "this"}]},
        {"pick": {"from": {"each": every({"any_of": [CREATURE, PLANESWALKER]}, YOURS, "has_counters")}, "up_to": True}},
        {"remove_counters": {"from": "picked"}},
        {"if": {"is": {"at_least": ["counters_removed", 1]}, "then": [{"draw": {}}, "create a 1/1 green and white Citizen creature token"]}})]},
    "Plague Reaver": {"136106": [activated(
        [{"discard": {"count": 2}}, "sacrifice_this"],
        {"later": {"when": {"step_begins": {"step": "upkeep", "whose": "any"}}, "if": {"turn_of": FIRST}, "do": [
            {"put_onto_battlefield": {"what": "this", "under": FIRST}}]}},
        targets=[target({"player": "opponent"})])]},
    "Kassandra, Eagle Bearer": {"661292": [when(
        {"deals_damage": {"source": every(CREATURE, YOURS, {"has_attached": every({"subtype": "Equipment"}, {"supertype": "legendary"})}),
                          "to": "player", "combat_only": True}}, {"draw": {}})]},
    "Valentin, Dean of the Vein": {"aa80e1": [{"instead_of_dying": {"what": every(CREATURE, THEIRS, {"not": "token"}), "do": [
        {"when_you_do": body({"pay": {"cost": "{2}", "then": ['create a 1/1 black and green Pest creature token with "When ~ dies, you gain 1 life."']}})}]}}]},
    "Symmetry Matrix": {"640298": [when(
        {"enters": every(CREATURE, YOURS, {"where": {"all": equal({"power_of": "whom"}, {"toughness_of": "whom"})}})},
        {"pay": {"cost": "{1}", "then": [{"draw": {}}]}})]},
    "Amped Raptor": {"526cc9": [when(
        {"enters": "this"}, {"get_counters": {"kind": "energy", "count": 2}},
        {"if": {"is": {"cast_from": "hand"}, "then": [
            {"dig_until": {"until": {"not": LAND}, "exile": True}},
            {"cast": {"what": "last", "cost": [{"pay_counters": {"kind": "energy", "count": {"mana_value_of": "this"}}}]}}]}})]},
    "Outlaws' Merriment": {"87327f": [when(
        {"step_begins": {"step": "upkeep"}},
        {"choose": {"what": {"word": ["Warrior", "Cleric", "Rogue"]}, "random": True}},
        {"if": {"is": {"chose": "Warrior"}, "then": ["create a 3/1 red and white Human Warrior creature token with trample and haste"]}},
        {"if": {"is": {"chose": "Cleric"}, "then": ["create a 2/1 red and white Human Cleric creature token with lifelink and haste"]}},
        {"if": {"is": {"chose": "Rogue"}, "then": [
            'create a 1/2 red and white Human Rogue creature token with haste and "When ~ enters, it deals 1 damage to any target."']}})]},
    "Deep-Cavern Bat": {"0bbf9a": [when(
        {"enters": "this"}, {"look_at": cards("hand", who=FIRST)},
        {"pick": {"from": "last", "what": {"not": LAND}, "up_to": True}}, {"exile_until_leaves": "last"},
        targets=[target({"player": "opponent"})])]},
    "Chance for Glory": {"247f59": body(
        modify({"each": every(CREATURE, YOURS)}, {"add_keyword": "indestructible"}, until="forever"),
        "take an extra turn after this one. At the beginning of that turn's end step, you lose the game")},
    "Elixir": {"11ba7e": [activated(
        [{"mana": "{5}"}, "tap", "exile_this"], {"shuffle_into_library": cards("graveyard", {"not": LAND})},
        {"gain_life": {"amount": {"count_sel": {"moved_to": "library"}}}})]},
    "Armed and Armored": {"67e75d": body(
        modify({"each": every({"subtype": "Vehicle"}, YOURS)}, {"add_type": "artifact"}, {"add_type": "creature"}),
        {"pick": {"from": {"each": every({"subtype": "Dwarf"}, YOURS)}}},
        {"for_each": {"of": "picked", "do": [
            {"pick": {"from": {"each": every({"subtype": "Equipment"}, YOURS)}, "any_number": True}}, {"attach": {"what": "picked", "to": "that"}}]}})},
    "Conclave Sledge-Captain": {"8265ef": [SLEDGE, SLEDGE, SLEDGE]},
    "Shiko and Narset, Unified": {"0440c5": [when(
        {"casts_spell": {"who": "you"}},
        {"if": {"is": {"matches": ["that", {"targets": {"any_of": [{"permanent": "any"}, {"player": "any"}]}}]}, "then": [
            {"copy_spell": {"what": "that", "new_targets": True}}, {"if": {"is": {"not": "done"}, "then": [{"draw": {}}]}}], "else": [{"draw": {}}]}}, nth=2)]},
    "Officious Interrogation": {"1977a3": body(
        {"create_token": {"token": "Clue", "count": {"count": every(CREATURE, {"controlled_by": FIRST})}}},
        targets=[target({"player": "any"}, min=0, max=99)])},
    "Phyrexian Processor": {
        "feaadf": [{"as_enters": [
            {"choose": {"what": {"number": [0, {"life_of": "you"}]}}},
            {"pay": {"cost": [{"pay_life": "chosen_number"}], "else": [{"choose": {"what": {"number": [0, 0]}}}]}}]}],
        "278e66": [activated([{"mana": "{4}"}, "tap"], {"create_token": {
            "token": "0/0 black Phyrexian Minion creature token", "except": [{"set_pt": ["chosen_number", "chosen_number"]}]}})]},
    "Amzu, Swarm's Hunger": {"81aad9": [when(
        {"moves": {"what": {"owner": "you"}, "from": "graveyard"}},
        {"may": {"do": [
            {"does": {"who": "you", "word": ONCE}}, "create a 1/1 black and green Insect creature token",
            {"put_counters": {"on": "last", "kind": "+1/+1", "count": {"greatest": {"of": "those", "what": "mana_value"}}}}]}},
        one_or_more=True, **NOT_YET)]},
    "The Sibsig Ceremony": {"c4784e": [when(
        {"enters": every(CREATURE, YOURS)}, {"destroy": "that"}, "create a 2/2 black Zombie Druid creature token",
        **{"if": {"matches": ["that", {"cast_from": ANYWHERE}]}})]},
    "Parker Luck": {"1c4eaa": [when(
        {"step_begins": {"step": "end"}}, {"reveal": {"together": [top(who=FIRST), top(who=SECOND)]}},
        {"lose_life": {"who": FIRST, "amount": {"mana_value_of": top(who=SECOND)}}},
        {"lose_life": {"who": SECOND, "amount": {"mana_value_of": top(who=FIRST)}}},
        {"return_to_hand": {"together": [top(who=FIRST), top(who=SECOND)]}},
        targets=[target({"player": "any"}), target({"player": "any"}, another=True)])]},
    "Frodo, Sauron's Bane": {"75429a": [activated([{"mana": "{B}{B}{B}"}], {"if": {"is": {"matches": ["this", {"subtype": "Scout"}]}, "then": [modify(
        "this", {"set_creature_types": ["Halfling", "Rogue"]}, {"add_ability": when(
            {"deals_damage": {"source": "this", "to": "player", "combat_only": True}},
            {"if": {"is": {"at_least": [{"tally": {"of": "ring_temptations"}}, 4]}, "then": [{"lose_game": "that_player"}], "else": [{"the_ring_tempts": "you"}]}})},
        until="forever")]}})]},
    "Commander's Insight": {"acdb61": body(
        {"draw": {"who": FIRST, "count": {"plus": ["x", {"tally": {"who": FIRST, "of": "commander_casts"}}]}}}, targets=[target({"player": "any"})])},
    "Spry and Mighty": {"ad7e96": body(
        {"pick": {"from": {"each": every(CREATURE, YOURS)}, "count": 2}},
        {"if": {"is": {"at_least": [{"count_sel": "picked"}, 2]}, "then": [
            modify("picked", {"add_pt": [APART, APART]}, {"add_keyword": "trample"}), {"draw": {"count": APART}}]}})},
    "Ravenous Rotbelly": {"18b6f6": [when(
        {"enters": "this"}, {"pick": {"from": {"each": every({"subtype": "Zombie"}, YOURS)}, "count": 3, "up_to": True}}, {"sacrifice_objects": "picked"},
        {"if": {"is": "done", "then": [{"when_you_do": body({"sacrifice": {"who": "each_opponent", "what": CREATURE, "count": {"count_sel": "moved"}}})}]}})]},
    "Yuna's Whistle": {"9bbedc": body(
        *reveal_until(CREATURE)[:2], {"if": {"is": FOUND, "then": [{"when_you_do": body(
            {"put_counters": {"on": FIRST, "kind": "+1/+1", "count": {"mana_value_of": "last"}}}, targets=[permanent(CREATURE, YOURS)])}]}},
        *reveal_until(CREATURE)[2:])},
    "Locket of Yesterdays": {"2a60ec": [{"change_cost": {"spells": "any", "by": {"times": [
        -1, {"count_sel": cards("graveyard", {"shares": {"what": "name", "with": "that"}})}]}}}]},
    "Rapid Augmenter": {"843ca3": [when(
        {"enters": OTHER_CREATURE}, {"put_counters": {"on": "this", "kind": "+1/+1"}}, modify("this", {"rule": "cant_be_blocked"}),
        **{"if": {"not": {"matches": ["that", {"cast_from": ANYWHERE}]}}})]},
    "Matter Reshaper": {"7a3095": [when(
        {"dies": "this"}, {"reveal": top()},
        {"if": {"is": {"matches": ["last", every(PERMANENT_CARD, {"mana_value_at_most": 3})]},
                "then": [{"may": {"do": [PUT], "otherwise": [{"return_to_hand": "last"}]}}], "else": [{"return_to_hand": "last"}]}})]},
    "Tasigur, the Golden Fang": {"c2ad63": [activated(
        [{"mana": "{2}{G/U}{G/U}"}], {"mill": {"count": 2}}, {"choose": {"what": {"player": "each_opponent"}}},
        {"pick": {"who": "chosen_player", "from": cards("graveyard"), "what": {"not": LAND}}}, {"return_to_hand": "last"})]},
    "Mirrorwing Dragon": {"6e8c5d": [when(
        {"casts_spell": {"who": "any", "what": every(INSTANT_OR_SORCERY, {"targets_only": {"permanent": "this"}})}},
        {"copy_spell": {"who": "that_player", "what": "that", "aimed_at": {"each": every(CREATURE, {"controlled_by": "that_player"}, "other")}}})]},
    "Neerdiv, Devious Diver": {"c5e261": [when(
        {"any_of": [{"casts_spell": {"who": "you", "what": {"all": [{"cast_from": ["graveyard"]}, {"owner": "you"}]}}}, {"activates": {"from": "graveyard"}}]},
        {"draw": {}}, {"put_counters": {"on": "this", "kind": "+1/+1"}})]},
    "Conjurer's Mantle": {"a91b3c": [when(
        {"attacks": "host"}, {"pick": {"from": top(6), "what": {"shares": {"what": "creature_type", "with": "that"}}, "up_to": True, "reveal": True}},
        {"return_to_hand": "last"}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}})]},
    "Sorin the Mirthless": {"20e4e2": [activated(
        [{"loyalty": 1}], {"look_at": top()},
        {"may": {"do": [{"reveal": "last"}, {"return_to_hand": "last"}, {"lose_life": {"amount": {"mana_value_of": "last"}}}]}})]},
    "Back for Seconds": {"fe8451": body(
        {"if": {"is": {"paid": "bargain"}, "then": [
            {"pick": {"from": FIRST, "what": {"mana_value_at_most": 4}, "up_to": True}}, PUT, {"return_to_hand": {"except": [FIRST, "picked"]}}],
            "else": [{"return_to_hand": FIRST}]}},
        targets=[grave(CREATURE, min=0, max=2)])},
    "Ran and Shaw": {"35e425": [when(
        {"enters": "this"}, {"create_copy": {"of": "this", "except": [{"remove_supertype": "legendary"}]}},
        **{"if": {"all": ["was_cast", {"at_least": [{"count_sel": cards("graveyard", {"any_of": [{"subtype": "Dragon"}, {"subtype": "Lesson"}]})}, 3]}]}})]},
    "Ixidron": {"048041": [{"as_enters": [{"turn_face_down": {"each": every(CREATURE, {"not": "token"}, "other")}}]}]},
    "Mordenkainen": {"9af78d": [activated(
        [{"loyalty": -10}], {"pick": {"from": cards("hand"), "all": True}}, {"return_to_hand": cards("library")}, {"shuffle_into_library": "picked"},
        'you get an emblem with "You have no maximum hand size."')]},
    "Pirated Copy": {"16b5dd": [{"enters_as_copy": {"of": CREATURE, "except": [{"add_subtype": "Pirate"}, {"add_ability": when(
        {"deals_damage": {"source": {"any_of": ["this", every(CREATURE, {"shares": {"what": "name", "with": "this"}})]}, "to": "player", "combat_only": True}},
        {"draw": {}})}]}}]},
    "Jace, Reality Sculptor": {"749f07": [activated(
        [{"loyalty": 0}], {"for_each": {"of": "each_opponent", "do": [
            {"exile": {"top_cards": {"who": "that_player", "count": minus({"count_sel": cards("library", who="that_player")}, 1)}}}]}},
        **{"if": {"at_least": [{"counters_on": {"on": {"each": every({"subtype": "Jace"}, YOURS)}, "kind": "loyalty"}}, 25]}})]},
    "Fortune, Loyal Steed": {"ce2412": [when(
        {"attacks": "this"}, {"later": {"when": {"step_begins": {"step": "end_combat", "whose": "any"}}, "do": [
            {"pick": {"from": {"each": every(CREATURE, {"this_turn": {"does": {"what": "any", "word": "saddles", "to": "this"}}})}, "up_to": True}},
            {"exile": {"together": ["this", "picked"]}}, PUT]}},
        **{"while": {"matches": ["this", {"marked": "saddled"}]}})]},
    "Tanazir Quandrix": {"aa2817": [when(
        {"attacks": "this"}, {"may": {"do": [modify({"each": OTHER_CREATURE}, {"set_pt": [{"power_of": "this"}, {"toughness_of": "this"}]})]}})]},
    "The War Doctor": {"6f2825": [
        when({"does": {"what": "other", "word": "phases out"}}, {"put_counters": {"on": "this", "kind": "time"}}, one_or_more=True),
        when({"moves": {"what": every("other", {"not": "token"}), "to": "exile"}}, {"put_counters": {"on": "this", "kind": "time"}}, one_or_more=True)]},
    "Belbe, Corrupted Observer": {"b22d8e": [when(
        {"step_begins": {"step": "postcombat_main", "whose": "any"}},
        {"add_mana": {"who": "that_player", "mana": ["{C}{C}"], "times": {"count_sel": those_who({"loses_life": "any"})}}})]},
    "Pendelhaven": {"c07518": [activated(["tap"], modify(FIRST, {"add_pt": [1, 2]}), targets=[permanent(
        CREATURE, {"where": {"all": [*equal({"power_of": "whom"}, 1), *equal({"toughness_of": "whom"}, 1)]}})])]},
    "Leadership Vacuum": {"ff8f9e": body(
        {"put_into_command_zone": {"each": every("commander", {"controlled_by": FIRST})}}, targets=[target({"player": "any"})]),
        "38c218": body({"draw": {}})},
    "Game Over": {"1efeac": [{"change_cost": {"spells": "this", "by": -2, "if": {"any_player": [
        "each_player", {"at_least": [{"half": {"of": "starting_life"}}, {"life_of": "that_player"}]}]}}}]},
    "Michelangelo, Improviser": {"007b9b": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}},
        {"pick": {"from": cards("hand"), "limit": {"each_of": [CREATURE, LAND]}, "count": 2, "up_to": True}}, PUT)]},
    "Savage Summoning": {"bd682a": body(
        {"rules_for": {"rules": [{"may_play": {"what": CREATURE, "flash": True}}],
                       "until": {"end_of_turn_or": {"casts_spell": {"who": "you", "what": CREATURE}}}}},
        {"rules_for": {"rules": [{"spells_gain": {"what": CREATURE, "next": True, "gives": [
            {"rule": "cant_be_countered"}, {"enters_with": {"counters": [["+1/+1", 1]]}}]}}]}})},
    "Ride the Avalanche": {"c72d38": body(
        {"rules_for": {"rules": [{"may_play": {"flash": True}}], "until": {"end_of_turn_or": {"casts_spell": {"who": "you"}}}}},
        {"later": {"when": {"casts_spell": {"who": "you"}}, "until": "end_of_turn", "targets": [permanent(CREATURE, min=0)], "do": [
            {"put_counters": {"on": FIRST, "kind": "+1/+1", "count": {"mana_value_of": "that"}}}]}})},
    "Sylvan Advocate": {"77be35": [{"static": {
        "affects": {"any_of": ["this", every(LAND, CREATURE, YOURS)]}, "gives": [{"add_pt": [2, 2]}], "if": {"at_least": [{"count": every(LAND, YOURS)}, 6]}}}]},
    "Angrath, the Flame-Chained": {"d950aa": [activated(
        [{"loyalty": -3}], modify(FIRST, "gain_control"), {"untap": FIRST}, modify(FIRST, {"add_keyword": "haste"}),
        {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [
            {"if": {"is": {"not": {"at_least": [{"mana_value_of": FIRST}, 4]}}, "then": [{"sacrifice_objects": FIRST}]}}]}},
        targets=[permanent(CREATURE)])], "f5c3c2": [activated(
        [{"loyalty": -8}], {"lose_life": {"who": "each_opponent", "amount": {"count_sel": cards("graveyard", who="whom")}}})]},
    "Lovisa Coldeyes": {"ea94ed": [{"static": {
        "affects": every(CREATURE, {"any_of": [{"subtype": x} for x in ("Barbarian", "Warrior", "Berserker")]}),
        "gives": [{"add_pt": [2, 2]}, {"add_keyword": "haste"}]}}]},
    "Galvanic Relay": {"91d51b": body(
        {"exile": top()}, {"may_play": {"what": "last", "later": True, "if": "your_turn", "until": "end_of_your_next_turn"}})},
    "Resolute Archangel": {"7eba57": [when(
        {"enters": "this"}, {"set_life": {"who": "you", "to": "starting_life"}},
        **{"if": {"not": {"at_least": [{"life_of": "you"}, "starting_life"]}}})]},
    "Detention Sphere": {"d5cf05": [when(
        {"enters": "this"}, {"may": {"do": [{"exile": {"together": [FIRST, {"each": {"shares": {"what": "name", "with": FIRST}}}]}}]}},
        targets=[permanent({"not": LAND}, {"not": {"named": "Detention Sphere"}})])],
        "35fb60": [when({"leaves": "this"}, {"put_onto_battlefield": {"what": EXILED_WITH_THIS}})]},
    "Harnesser of Storms": {"6ed161": [when(
        {"casts_spell": {"who": "you", "what": {"any_of": [{"not": CREATURE}, {"subtype": "Otter"}]}}},
        {"may": {"do": [{"exile": top()}, {"may_play": {"what": "last", "until": "end_of_turn"}}]}}, once_per_turn=True)]},
    "Aurelia, Exemplar of Justice": {"4cfe3a": [when(
        COMBAT, modify(FIRST, {"add_pt": [2, 0]}),
        {"if": {"is": {"matches": [FIRST, {"color": "R"}]}, "then": [modify(FIRST, {"add_keyword": "trample"})]}},
        {"if": {"is": {"matches": [FIRST, {"color": "W"}]}, "then": [modify(FIRST, {"add_keyword": "vigilance"})]}},
        targets=[permanent(CREATURE, YOURS, min=0)])]},
    "Summary Dismissal": {"8b4c6b": body(
        {"exile": {"on_stack": {"spell": "any"}}}, {"counter": {"on_stack": {"ability": "any"}}})},
    "Early Harvest": {"cb6d91": body({"untap": {"each": every(BASIC_LAND, {"controlled_by": FIRST})}}, targets=[target({"player": "any"})])},
    "Hurkyl's Recall": {"2d2c89": body({"return_to_hand": {"each": every(ARTIFACT, {"owned_by": FIRST})}}, targets=[target({"player": "any"})])},
    "Zedruu the Greathearted": {"67063d": [when(
        {"step_begins": {"step": "upkeep"}}, {"gain_life": {"amount": GIVEN_AWAY}}, {"draw": {"count": GIVEN_AWAY}})]},
    "Wall of Shards": {"fdabcf": [{"keywords": [{"cumulative_upkeep": [{"do": [
        {"choose": {"what": {"player": "each_opponent"}}}, {"gain_life": {"who": "chosen_player", "amount": 1}}]}]}]}]},
    "Kothophed, Soul Hoarder": {"d79dba": [when({"dies": {"not": {"owner": "you"}}}, {"draw": {}}, {"lose_life": {"amount": 1}})]},
    "Koth of the Hammer": {"661085": [activated([{"loyalty": -5}], {"emblem": {
        "abilities": [{"static": {"affects": every({"subtype": "Mountain"}, YOURS), "gives": [{"add_ability": activated(
            ["tap"], {"damage": {"amount": 1, "to": FIRST}}, targets=[target("any_target")])}]}}],
        "text": "Mountains you control can be tapped to deal 1 damage to any target."}})]},
    "Blitzwing, Cruel Tormentor": {"f0cd70": [when(
        {"step_begins": {"step": "end"}},
        {"lose_life": {"who": FIRST, "amount": {"happened_to": {"what": {"loses_life": "any"}, "who": FIRST, "total": True}}}},
        {"if": {"is": {"not": {"at_least": [{"done_to": "affected"}, 1]}}, "then": [{"transform": "this"}]}}, targets=[target({"player": "opponent"})])]},
    "Blitzwing, Adaptive Assailant": {"1e88e6": [when(
        COMBAT, {"choose": {"what": {"word": ["flying", "indestructible"]}, "random": True}},
        *({"if": {"is": {"chose": x}, "then": [modify("this", {"add_keyword": x})]}} for x in ("flying", "indestructible")))]},
    "Pull from Eternity": {"880797": body({"put_into_graveyard": FIRST}, targets=[target({"card_in": {"zone": "exile", "filter": {"not": "face_down"}}})])},
    "Riftsweeper": {"a599d8": [when(
        {"enters": "this"}, {"shuffle_into_library": FIRST}, targets=[target({"card_in": {"zone": "exile", "filter": {"not": "face_down"}}})])]},
    "Agent's Toolkit": {"1a188b": [{"enters_with": {"counters": [["+1/+1", 1], ["flying", 1], ["deathtouch", 1], ["shield", 1]]}}]},
    "Coalition Victory": {"393e8b": body({"if": {"is": {"all": [
        {"at_least": [{"kinds": {"of": {"each": every(LAND, YOURS)}, "what": "basic_land_type"}}, 5]},
        {"at_least": [{"kinds": {"of": {"each": every(CREATURE, YOURS)}, "what": "color"}}, 5]}]}, "then": ["win_game"]}})},
    "Urianger Augurelt": {"8a8f80": [activated(
        ["tap"], {"rules_for": {"rules": [{"may_play": {"from": "exile", "what": "exiled_with_this", "anyones": True, "by": "arcanum"}}]}},
        {"if": {"is": {"not": did({"does": {"who": "you", "what": "this", "word": "plays arcanum"}})}, "then": [
            {"rules_for": {"rules": [{"change_cost": {"spells": "any", "called": "arcanum", "by": -2}}]}},
            {"does": {"who": "you", "what": "this", "word": "plays arcanum"}}]}})]},
    "Skyscribing": {"03e8f2": [{"activated": {
        "cost": [{"mana": "{2}{U}"}, "reveal_this"], "called": "forecast", "once_per_turn": True, "from": "hand",
        "if": {"all": ["your_turn", {"during": ["upkeep"]}]}, "do": body({"draw": {"who": "each_player"}})}}]},
    "Rowan, Scion of War": {"ca7e64": [activated(["tap"], {"rules_for": {"rules": [{"change_cost": {
        "spells": {"any_of": [{"color": "B"}, {"color": "R"}]},
        "by": {"times": [-1, {"happened_to": {"what": {"loses_life": "any"}, "who": "you", "total": True}}]}}}]}}, sorcery_speed=True)]},
    "Cunning Nightbonder": {"068953": [
        {"change_cost": {"spells": {"keyword": "flash"}, "by": -1}}, rules({"spells_cant_be_countered": {"keyword": "flash"}})]},
    "Abaddon the Despoiler": {"a752ba": [{"static": {
        "in": ["stack"], "affects": every(YOURS, {"cast_from": ["hand"]}, {"mana_value_at_most": {"happened_to": {
            "what": {"loses_life": "any"}, "who": "each_opponent", "total": True}}}),
        "gives": [{"add_keyword": "cascade"}], "if": "your_turn"}}]},
    "Spawnsire of Ulamog": {"f7689e": [activated(
        [{"mana": "{20}"}], {"cast": {"what": cards("outside", {"subtype": "Eldrazi"}), "free": True, "count": 99}})]},
    # Cards that come back under the control of somebody else.
    "Sol'Kanar the Tainted": {"677f76": [{"triggered": {"when": {"step_begins": {"step": "end"}}, "do": {"unchosen": "ever", "modes": [
        body({"draw": {}}), body({"lose_life": {"who": "each_opponent", "amount": 2}}, {"gain_life": {"amount": 2}}),
        body({"damage": {"amount": 3, "to": FIRST}}, targets=[permanent({"any_of": [CREATURE, PLANESWALKER]}, "other", min=0)]),
        body(*TO_AN_OPPONENT)]}}}]},
    "Zuko, Conflicted": {"3099f6": [{"triggered": {"when": {"step_begins": {"step": "precombat_main"}}, "do": {
        "effects": [{"lose_life": {"amount": 2}}], "unchosen": "ever", "modes": [
            body({"draw": {}}), body({"put_counters": {"on": "this", "kind": "+1/+1"}}), body({"add_mana": {"mana": ["{R}"]}}), body(*TO_AN_OPPONENT)]}}}]},
    "The Beamtown Bullies": {"e3c5bb": [activated(
        ["tap"], {"put_onto_battlefield": {"what": SECOND, "under": FIRST}}, modify("last", {"add_keyword": "haste"}, until="forever"),
        modify("last", {"combat": "goaded"}, until="your_next_turn"),
        {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"exile": "last"}]}},
        targets=[target({"player_who": {"one_of": players({"turn_of": "whom"}, "each_opponent")}}), grave(CREATURE, {"not": {"supertype": "legendary"}})])]},
    "Yavimaya Dryad": {"89d819": [when(
        {"enters": "this"}, {"may": {"do": [
            {"pick": {"from": cards("library"), "what": {"subtype": "Forest"}, "search": True}},
            {"put_onto_battlefield": {"what": "last", "tapped": True, "under": FIRST}}, {"shuffle": "searched"}]}},
        targets=[target({"player": "any"})])]},
    "Endless Whispers": {"fcdde0": [{"static": {"affects": CREATURE, "gives": [{"add_ability": when(
        {"dies": "this"}, {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [
            {"put_onto_battlefield": {"what": "this", "under": FIRST}}]}}, targets=[target({"player": "opponent"})])}]}}]},
    "Mikey & Don, Party Planners": {"9483a2": [rules(
        {"may_play": {"from": "library", "what": LAND}}, {"may_play": {"from": "library", "what": every({"not": CREATURE}, TURTLES)}},
        {"may_play": {"from": "library", "what": every(CREATURE, TURTLES), "gives": [{"enters_with": {"counters": [["+1/+1", 1]]}}]}})]},
    "Cartouche of Strength": {"bb7354": [when(
        {"enters": "this"}, {"may": {"do": [{"fight": ["host", FIRST]}]}}, targets=[permanent(CREATURE, THEIRS)])]},
    "Leonardo da Vinci": {"eded34": [activated(
        [{"mana": "{2}{U}"}, "tap"], {"draw": {}}, {"discard": {}},
        {"exile": {"among": {"those": "last", "what": every(ARTIFACT, {"in_zone": "graveyard"})}}},
        {"if": {"is": "done", "then": [{"create_copy": {"of": "last", "except": [
            {"set_pt": [0, 2]}, {"add_type": "artifact"}, {"add_type": "creature"}, {"add_subtype": "Thopter"}, {"add_keyword": "flying"}]}}]}})]},
    "Nightmare Unmaking": {"b13fd9": {"modes": [
        body({"exile": {"each": every(CREATURE, {"power_at_least": {"plus": [{"hand_size_of": "you"}, 1]}})}}),
        body({"exile": {"each": every(CREATURE, {"power_at_most": minus({"hand_size_of": "you"}, 1)})}})]}},
    "Foul-Tongue Shriek": {"ddca8b": body(
        {"lose_life": {"who": FIRST, "amount": {"count": every(CREATURE, "attacking", YOURS)}}},
        {"gain_life": {"amount": {"count": every(CREATURE, "attacking", YOURS)}}}, targets=[target({"player": "opponent"})])},
    "Psychic Spiral": {"f7a5cf": body(
        {"shuffle_into_library": cards("graveyard")}, {"mill": {"who": FIRST, "count": {"count_sel": {"moved_to": "library"}}}},
        targets=[target({"player": "any"})])},
    "Public Enemy": {"5c2433": [{"static": {"affects": CREATURE, "gives": [{"combat": {"must_attack": {"player": {"controller_of": "host"}}}}]}}]},
    "Rally the Ancestors": {"077e95": body(
        {"put_onto_battlefield": {"what": cards("graveyard", every(CREATURE, {"mana_value_at_most": "x"}))}},
        {"later": {"when": {"step_begins": {"step": "upkeep"}}, "do": [{"exile": "last"}]}}, {"exile_after": "this"})},
    "Storm Cauldron": {"139b54": [rules({"extra_lands": 1}, who="each_player")]},
    "Niv-Mizzet, Guildpact": {"e522b3": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}},
        {"damage": {"amount": PAIRS_OF_YOURS, "to": FIRST}}, {"draw": {"who": SECOND, "count": PAIRS_OF_YOURS}}, {"gain_life": {"amount": PAIRS_OF_YOURS}},
        targets=[target("any_target"), target({"player": "any"})])]},
    "Nahiri, Heir of the Ancients": {"c8fd23": [activated(
        [{"loyalty": 1}], "create a 1/1 white Kor Warrior creature token", {"for_each": {"of": "last", "do": [
            {"pick": {"from": {"each": every({"subtype": "Equipment"}, YOURS)}, "up_to": True}}, {"attach": {"what": "picked", "to": "that"}}]}})]},
    "Vile Redeemer": {"445105": [when(
        {"casts_spell": {"what": "this"}}, {"pay": {"cost": "{C}", "then": [{"create_token": {
            "token": '1/1 colorless Eldrazi Scion creature token with "Sacrifice ~: Add {C}."',
            "count": {"happened": {"dies": every(CREATURE, YOURS, {"not": "token"})}}}}]}}, **{"from": "stack"})]},
    "Daredevil, Man Without Fear": {"f930f7": [when(
        {"attack_with": {}}, {"may": {"do": [
            {"exile": top()}, {"if": {"is": {"matches": ["last", {"subtype": "Hero"}]}, "then": [modify("this", {"add_pt": [2, 1]})]}},
            {"may_play": {"what": "last", "until": "end_of_turn"}}]}})]},
    "Pit Automaton": {"eead3d": [activated([{"mana": "{2}"}, "tap"], {"later": {
        "when": {"activates": {"who": "you", "called": "exhaust", "not_mana": True}}, "until": "end_of_turn",
        "do": [{"copy_spell": {"what": "that", "new_targets": True}}]}})]},
    "Gate to the Aether": {"1d57fe": [when(
        {"step_begins": {"step": "upkeep", "whose": "any"}}, {"reveal": top(who="that_player")},
        {"if": {"is": {"matches": ["last", {"any_of": [ARTIFACT, CREATURE, ENCHANTMENT, LAND]}]}, "then": [{"may": {"who": "that_player", "do": [PUT]}}]}})]},
    "Arni Metalbrow": {"71cccf": [when(
        {"any_of": [{"attacks": every(CREATURE, YOURS)}, {"enters": every(CREATURE, YOURS, "attacking")}]},
        {"pay": {"cost": "{1}{R}", "then": [
            {"pick": {"from": cards("hand"), "what": every(CREATURE, {"mana_value_at_most": minus({"mana_value_of": "that"}, 1)}), "up_to": True}},
            {"put_onto_battlefield": {"what": "last", "tapped": True, "attacking": True}}]}})]},
    "Tomik, Distinguished Advokist": {"ab0789": [rules({"cant_play": {"in_zone": "graveyard"}}, who="each_opponent")]},
    "Banewhip Punisher": {"b30ae2": [activated(
        [{"mana": "{B}"}, "sacrifice_this"], {"destroy": FIRST}, targets=[permanent(CREATURE, {"has_counter": "-1/-1"})])]},
    "Hide in Plain Sight": {"eaf3db": body(
        {"pick": {"from": top(5), "count": 2}}, {"manifest": {"what": "last", "cloak": True}},
        {"put_on_library": {"what": "rest", "bottom": True, "random": True}})},
    "Gollum's Bite": {"18b52a": [activated(
        [{"mana": "{3}{B}"}, "exile_this"], {"the_ring_tempts": "you"}, **{"from": "graveyard", "sorcery_speed": True})]},
    # "Flash" is also a word of the name.
    "Flash Thompson, Spider-Fan": {
        "bfb3b6": [{"keywords": ["flash"]}],
        "e3dac6": [{"triggered": {"when": {"enters": "this"}, "do": {"choose": 2, "at_least": 1, "modes": [
            body({"tap": FIRST}, targets=[permanent(CREATURE)]), body({"untap": FIRST}, targets=[permanent(CREATURE)])]}}}]},
    "Besmirch": {"cab949": body(
        modify(FIRST, "gain_control", {"add_keyword": "haste"}), {"untap": FIRST}, modify(FIRST, {"combat": "goaded"}, until="your_next_turn"),
        targets=[permanent(CREATURE)])},
    "Wild Pair": {"abc246": [when(
        {"enters": every(CREATURE, YOURS)}, {"may": {"do": [
            {"pick": {"from": cards("library"), "search": True, "what": every(CREATURE, {"where": {"all": equal(
                {"plus": [{"power_of": "whom"}, {"toughness_of": "whom"}]}, {"plus": [{"power_of": "that"}, {"toughness_of": "that"}]})}})}},
            PUT, {"shuffle": "searched"}]}},
        **{"if": {"matches": ["that", {"cast_from": ["hand"]}]}})]},
    "Anya, Merciless Angel": {
        "ed703c": [{"static": {"affects": "this", "gives": [{"add_pt": [{"times": [3, BELOW_HALF]}, {"times": [3, BELOW_HALF]}]}]}}],
        "09c946": [{"static": {"affects": "this", "gives": [{"add_keyword": "indestructible"}], "if": {"at_least": [BELOW_HALF, 1]}}}]},
    "Grenzo, Dungeon Warden": {"8af58f": [activated(
        [{"mana": "{2}"}], {"put_into_graveyard": {"bottom_cards": {}}},
        {"if": {"is": {"matches": ["last", every(CREATURE, {"power_at_most": {"power_of": "this"}})]}, "then": [PUT]}})]},
    "Cellar Door": {"0adf97": [activated(
        [{"mana": "{3}"}, "tap"], {"put_into_graveyard": {"bottom_cards": {"who": FIRST}}},
        {"if": {"is": {"matches": ["last", CREATURE]}, "then": ["create a 2/2 black Zombie creature token"]}}, targets=[target({"player": "any"})])]},
    "Arvinox, the Mind Flail": {
        "b16e41": [{"static": {"affects": "this", "gives": [{"remove_type": "creature"}], "if": {"not": {"at_least": [
            {"count": every(YOURS, {"not": {"owner": "you"}})}, 3]}}}}],
        "f40ec9": [when(
            {"step_begins": {"step": "end"}}, {"exile_face_down": {"what": {"bottom_cards": {"who": "each_opponent"}}, "seen_by": "you"}},
            {"may_play": {"what": "last", "spell": PERMANENT_CARD, "only_cast": True, "any_mana": "color", "until": "forever"}})]},
    "Nicol Bolas, the Arisen": {"ff5183": [activated(
        [{"loyalty": -12}], {"exile": {"top_cards": {"who": FIRST, "count": minus({"count_sel": cards("library", who=FIRST)}, 1)}}},
        targets=[target({"player": "any"})])]},
    "Shield of Kaldra": {"6b3bc2": [{"static": {
        "affects": every({"subtype": "Equipment"}, {"any_of": [{"named": f"{x} of Kaldra"} for x in ("Sword", "Shield", "Helm")]}),
        "gives": [{"add_keyword": "indestructible"}]}}]},
    "Manabond": {"44c00d": [when({"step_begins": {"step": "end"}}, {"may": {"do": [
        {"reveal": cards("hand")}, {"put_onto_battlefield": {"what": cards("hand", LAND)}}, {"discard_cards": cards("hand")}]}})]},
    "Rent Is Due": {"af1c6e": [when({"step_begins": {"step": "end"}}, {"pay": {
        "cost": [{"tap_others": {"what": {"any_of": [CREATURE, {"subtype": "Treasure"}]}, "count": 2}}],
        "then": [{"draw": {}}], "else": [{"sacrifice_objects": "this"}]}})]},
    "Daretti, Ingenious Iconoclast": {"6fad8f": [activated(
        [{"loyalty": -6}], {"create_copy": {"of": FIRST, "count": 3}},
        targets=[target({"any_of": [{"card_in": {"zone": "graveyard", "filter": ARTIFACT}}, {"permanent": ARTIFACT}]})])]},
    "Admiral's Order": {"83ec89": [{"card": {"ways": [{"name": "raid", "cost": "{U}", "if": did({"attack_with": {}})}]}}]},
    "Vengeful Regrowth": {"d4f207": body(
        {"put_onto_battlefield": {"what": FIRST, "tapped": True}},
        {"create_token": {"token": "4/2 green Plant Warrior creature token with reach", "count": {"count_sel": "last"}}},
        targets=[grave(LAND, min=0, max=3)])},
    "Immortal Servitude": {"383de2": body({"put_onto_battlefield": {"what": cards("graveyard", every(CREATURE, MANA_VALUE_X))}})},
    "Transmogrant's Crown": {"1c4f0f": [{"keywords": [{"equip": [{"one_of": ["{2}", "{B}"]}]}]}]},
    "Sunder the Gateway": {"bdc7b8": {"modes": [
        {"targets": [permanent({"any_of": [ARTIFACT, ENCHANTMENT]}, THEIRS, {"not": "token"})], "effects": [{"destroy": FIRST}, "incubate 2"]},
        {"effects": ["incubate 2", {"pick": {"from": {"each": every({"subtype": "Incubator"}, "token", YOURS)}}}, {"transform": "picked"}]}]}},
    "Worship": {"5723ef": [rules("survive_damage", **{"if": have(CREATURE)})]},
    "Treacherous Greed": {"f08e89": [{"card": {"additional_costs": [{"sacrifice": {"what": every(CREATURE, DEALT_DAMAGE)}}]}}]},
    "Krenko's Buzzcrusher": {"76ee3c": [when(
        {"enters": "this"}, {"pick": {"who": "each_player", "chosen_by": "you", "up_to": True, "from": {"each": every(
            LAND, {"not": {"supertype": "basic"}}, {"controlled_by": "that_player"})}}},
        {"destroy": "picked"}, {"for_each": {"of": "moved", "do": [
            {"may": {"who": {"controller_of": "that"}, "do": [
                {"search": {"who": {"controller_of": "that"}, "what": BASIC_LAND, "to": "battlefield", "tapped": True}}]}}]}})]},
    "Genku, Future Shaper": {"49cd0f": [{"triggered": {
        "when": {"leaves": every("other", YOURS, {"not": "token"})}, "do": {"unchosen": "this_turn", "modes": [
            {"effects": ["create a 2/2 white Fox creature token with vigilance"]},
            {"effects": ["create a 1/2 blue Moonfolk creature token with flying"]},
            {"effects": ["create a 1/1 black Rat creature token with lifelink"]}]}}}]},
    "Deathleaper, Terror Weapon": {"e37871": [{"static": {
        "affects": every(CREATURE, YOURS, {"this_turn": {"enters": "any"}}), "gives": [{"add_keyword": "double_strike"}]}}]},
    "Hymn of the Faller": {
        "51b122": body({"surveil": 1}, {"draw": {}}, {"lose_life": {"amount": 1}}),
        "57941a": body({"if": {"is": {"any_of": [did({"leaves": {"not": LAND}}), did({"casts_spell": {"who": "any", "what": {"cast_as": "warp"}}})]},
                               "then": [{"draw": {}}]}})},
    "Krang & Shredder": {
        "20fa27": [when({"any_of": [{"enters": "this"}, {"attacks": "this"}]}, {"for_each": {"of": "each_opponent", "do": [
            {"dig_until": {"who": "that_player", "until": {"not": LAND}, "exile": True}}]}})],
        "6e6338": [when({"step_begins": {"step": "end"}}, {"cast": {"what": EXILED_WITH_THIS, "free": True, "count": 1}}, **{"if": did({"leaves": YOURS})})]},
    "Gahiji, Honored One": {"3a24be": [when(
        {"attacks": every(CREATURE, {"any_of": [{"attacking_player": "each_opponent"}, {"attacking_a": every({"type": "planeswalker"}, THEIRS)}]})},
        modify("that", {"add_pt": [2, 0]}))]},
    "Vault 101: Birthday Party": {"3f7c23": [when(
        {"chapter": [2, 3]},
        {"pick": {"from": {"together": [cards("hand"), cards("graveyard")]}, "what": AURA_OR_EQUIPMENT, "up_to": True}}, PUT,
        {"for_each": {"of": {"among": {"those": "last", "what": {"subtype": "Equipment"}}}, "do": [
            {"pick": {"from": {"each": every(CREATURE, YOURS)}, "up_to": True}}, {"attach": {"what": "that", "to": "picked"}}]}})]},
    # The life goes first, as drawing can change the graveyard.
    "Eldritch Pact": {"1496a6": body(
        {"lose_life": {"who": FIRST, "amount": {"count_sel": cards("graveyard", who=FIRST)}}},
        {"draw": {"who": FIRST, "count": {"count_sel": cards("graveyard", who=FIRST)}}}, targets=[target({"player": "any"})])},
    "Mirror of Life Trapping": {"5de475": [when(
        {"enters": CREATURE}, {"exile": "that"},
        {"put_onto_battlefield": {"what": {"except": [cards("exile", every("exiled_with_this", PERMANENT_CARD), "each_player"), "last"]}}},
        **{"if": {"matches": ["that", {"cast_from": ANYWHERE}]}})]},
    "Apocalypse Hydra": {"c3dd8b": [{"enters_with": {"counters": [["+1/+1", {"if": {
        "is": {"at_least": ["x", 5]}, "then": {"times": [2, "x"]}, "else": "x"}}]]}}]},
    "Iridian Maelstrom": {"873bc7": body({"destroy": {"each": every(CREATURE, {"not": every(*({"color": x} for x in "WUBRG"))})}})},
    "Tangleweave Armor": {"5eb1ed": [{"static": {"affects": "host", "gives": [{"add_pt": [
        {"greatest": {"of": "your_commanders", "what": "mana_value"}}, {"greatest": {"of": "your_commanders", "what": "mana_value"}}]}]}}]},
    "Azure Fleet Admiral": {"d62185": [{"static": {"affects": "this", "gives": [{"blocked_only_by": {"not": {"controlled_by": players(
        {"has_title": {"who": "whom", "title": "monarch"}})}}}]}}]},
    "Gate Colossus": {"74f3ea": [when(
        {"enters": every({"subtype": "Gate"}, YOURS)}, {"may": {"do": [{"put_on_library": {"what": "this"}}]}}, **{"from": "graveyard"})]},
    "Zagras, Thief of Heartbeats": {"128464": [when(
        {"is_dealt": {"what": PLANESWALKER, "by": every(CREATURE, YOURS), "combat_only": True, "source": True}}, {"destroy": "damaged"})]},
    "Tariel, Reckoner of Souls": {"a8366d": [activated(
        ["tap"], {"pick": {"from": cards("graveyard", CREATURE, FIRST), "random": True}}, {"put_onto_battlefield": {"what": "last", "yours": True}},
        targets=[target({"player": "opponent"})])]},
    "Enchanter's Bane": {"8bb810": [when(
        {"step_begins": {"step": "end"}}, {"may": {
            "who": {"controller_of": FIRST}, "do": [{"controller_sacrifices": FIRST}],
            "otherwise": [{"damage": {"amount": {"mana_value_of": FIRST}, "from": FIRST, "to": {"controller_of": FIRST}}}]}},
        targets=[permanent(ENCHANTMENT)])]},
    "Last One Standing": {"318f32": body(
        {"pick": {"from": {"each": CREATURE}, "random": True}}, {"destroy": {"except": [{"each": CREATURE}, "picked"]}})},
    "Serra Avenger": {"3f496e": [{"card": {"cast_if": {"any_of": [{"not": "your_turn"}, {"at_least": [{"tally": {"of": "turns"}}, 4]}]}}}]},
    "Ride Down": {"6074b9": body(
        modify({"each": every(CREATURE, {"blocked_by": FIRST}, {"this_turn": {"blocks_one": {"who": {"is": FIRST}, "what": "any"}}})},
               {"add_keyword": "trample"}), {"destroy": FIRST},
        targets=[permanent(CREATURE, "blocking")])},
    "Lost Days": {"e6cf2e": body(
        {"may": {"who": {"owner_of": FIRST}, "do": [{"put_on_library": {"what": FIRST, "under": 1}}],
                 "otherwise": [{"put_on_library": {"what": FIRST, "bottom": True}}]}}, "create a Clue token",
        targets=[permanent({"any_of": [CREATURE, ENCHANTMENT]})])},
    "Breakthrough": {"606832": body(
        {"draw": {"count": 4}}, {"pick": {"from": cards("hand"), "count": "x"}}, {"discard_cards": {"except": [cards("hand"), "picked"]}})},
    "Keen-Eyed Curator": {"12ba7d": [{"static": {"affects": "this", "gives": [{"add_pt": [4, 4]}, {"add_keyword": "trample"}], "if": {"at_least": [
        {"kinds": {"of": EXILED_WITH_THIS, "what": "card_type"}}, 4]}}}]},
    "Winter, Misanthropic Guide": {"e13b56": [rules(
        {"max_hand_size": {"plus": [7, {"times": [-1, CARD_TYPES]}]}}, who="each_opponent", **{"if": {"at_least": [CARD_TYPES, 4]}})]},
    "Glowspore Shaman": {"a8084a": [when({"enters": "this"}, {"mill": {"count": 3}}, *ONE_BACK_ON_TOP(LAND))]},
    "Sequestered Stash": {"53bf77": [activated([{"mana": "{4}"}, "tap", "sacrifice_this"], {"mill": {"count": 5}}, *ONE_BACK_ON_TOP(ARTIFACT))]},
    "Cultivator of Blades": {"5108ff": [when({"attacks": "this"}, {"may": {"do": [modify(
        {"each": every(CREATURE, "attacking", "other")}, {"add_pt": [{"power_of": "this"}, {"power_of": "this"}]})]}})]},
    "Beyond the Quiet": {"b72b91": body({"exile": {"each": {"any_of": [CREATURE, {"subtype": "Spacecraft"}]}}})},
    "Rebbec, Architect of Ascension": {"c8de81": [{"static": {"affects": every(ARTIFACT, YOURS), "gives": [{"add_keyword": {"protection": {
        "shares": {"what": "mana_value", "with": {"each": every(ARTIFACT, YOURS)}}}}}]}}]},
    "Spell Queller": {"e3d88c": [when({"leaves": "this"}, {"for_each": {"of": EXILED_WITH_THIS, "do": [
        {"cast": {"who": {"owner_of": "that"}, "what": "that", "free": True}}]}})]},
    "Imoen, Mystic Trickster": {"34f72f": [when(
        {"step_begins": {"step": "end"}}, {"draw": {}}, {"if": {"is": {"at_least": [{"tally": {"of": "dungeons"}}, 1]}, "then": [{"draw": {}}]}},
        **{"if": {"has_title": {"who": "you", "title": "initiative"}}})]},
    "Sarulf, Realm Eater": {"1ed0c5": [when(
        {"step_begins": {"step": "upkeep"}}, {"may": {"do": [
            {"remove_all_counters": {"from": "this", "kind": "+1/+1"}},
            {"if": {"is": {"at_least": ["counters_removed", 1]}, "then": [
                {"exile": {"each": every("other", {"not": LAND}, {"mana_value_at_most": "counters_removed"})}}]}}]}},
        **{"if": {"matches": ["this", {"has_counter": "+1/+1"}]}})]},
    "Blessing of Frost": {"149672": body(
        {"distribute_counters": {"among": {"each": every(CREATURE, YOURS)}, "kind": "+1/+1", "count": "snow_spent"}},
        {"draw": {"count": {"count": every(CREATURE, YOURS, {"power_at_least": 4})}}})},
    "Crashing Wave": {"25dc39": body(
        {"tap": FIRST}, {"distribute_counters": {"among": {"each": every(CREATURE, THEIRS, "tapped")}, "kind": "stun", "count": 3}},
        targets=[permanent(CREATURE, min=0, max="x")])},
    "Feast of the Victorious Dead": {"eb360f": [when(
        {"step_begins": {"step": "end"}}, {"gain_life": {"amount": {"happened": {"dies": CREATURE}}}},
        {"distribute_counters": {"among": {"each": every(CREATURE, YOURS)}, "kind": "+1/+1", "count": {"happened": {"dies": CREATURE}}}},
        **{"if": did({"dies": CREATURE})})]},
    "Stumpsquall Hydra": {"b807fb": [when({"enters": "this"}, {"distribute_counters": {
        "among": {"together": ["this", {"each": every("commander", "other")}]}, "kind": "+1/+1", "count": "x"}})]},
    "Vastwood Hydra": {"9859d5": [when({"dies": "this"}, {"may": {"do": [{"distribute_counters": {
        "among": {"each": every(CREATURE, YOURS)}, "kind": "+1/+1", "count": {"counters_on": {"on": "this", "kind": "+1/+1"}}}}]}})]},
    "Invasion of Alara": {"38d4eb": [when(
        {"enters": "this"}, {"dig_until": {"until": every({"not": LAND}, {"mana_value_at_most": 4}), "count": 2, "exile": True}},
        {"cast": {"what": "last", "free": True, "count": 1, "rest": True}}, {"pick": {"from": "rest"}}, {"return_to_hand": "picked"},
        {"put_on_library": {"what": {"except": [{"except": ["dug", "picked"]}, "rest"]}, "bottom": True, "random": True}})]},
    "Awaken the Maelstrom": {
        "743b68": [{"static": {"affects": "this", "gives": [{"set_colors": list("WUBRG")}]}}],
        "faf386": body(
        {"draw": {"who": FIRST, "count": 2}}, {"pick": {"from": cards("hand", ARTIFACT), "up_to": True}}, PUT,
        {"pick": {"from": MINE}}, {"create_copy": {"of": "picked"}},
        {"distribute_counters": {"among": {"each": every(CREATURE, YOURS)}, "kind": "+1/+1", "count": 3}}, {"destroy": SECOND},
        targets=[target({"player": "any"}), permanent(THEIRS)])},
    "Invoke Justice": {"c262d7": body(
        {"put_onto_battlefield": {"what": FIRST}},
        {"distribute_counters": {"among": {"each": every({"any_of": [CREATURE, {"subtype": "Vehicle"}]}, {"controlled_by": SECOND})}, "kind": "+1/+1", "count": 4}},
        targets=[grave(PERMANENT_CARD), target({"player": "any"})])},
    "Augusta, Order Returned": {"95dacc": [when(
        {"attacks": "this"}, {"pick": {"who": "each_player", "from": cards("graveyard", who="that_player")}}, {"exile": "last"},
        {"if": {"is": {"at_least": [NONLAND_CARDS, 1]}, "then": [{"when_you_do": body(
            {"put_counters": {"on": FIRST, "kind": "+1/+1", "count": NONLAND_CARDS}}, targets=[permanent(CREATURE, "attacking")])}]}})]},
    "Ashiok, Nightmare Weaver": {"6f350f": [activated(
        ["loyalty_minus_x"], {"pick": {"from": EXILED_WITH_THIS, "what": every(CREATURE, MANA_VALUE_X)}},
        {"put_onto_battlefield": {"what": "last", "yours": True, "gives": [{"add_subtype": "Nightmare"}]}})],
        "4bbfd8": [activated([{"loyalty": -10}], {"exile": {"together": [cards("hand", who="each_opponent"), cards("graveyard", who="each_opponent")]}})]},
    "The Fifth Doctor": {"275321": [when(
        {"step_begins": {"step": "end"}}, {"pick": {"all": True, "from": {"each": every(
            CREATURE, YOURS, {"not": {"this_turn": {"attacks": "any"}}}, {"not": {"this_turn": {"enters": "any"}}})}}},
        {"put_counters": {"on": "picked", "kind": "+1/+1"}}, {"untap": "picked"})]},
    "Graven Lore": {"f93b57": body({"scry": "snow_spent"}, {"draw": {"count": 3}})},
    "Reap": {"63380d": body({"return_to_hand": SECOND}, targets=[
        target({"player": "opponent"}), grave(min=0, max={"count": every({"color": "B"}, {"controlled_by": FIRST})})])},
    "Marshland Bloodcaster": {"789f82": [activated([{"mana": "{1}{B}"}, "tap"], {"rules_for": {
        "rules": [{"may_play": {"what": {"not": LAND}, "cost": [{"pay_life": {"mana_value_of": "this"}}]}}],
        "until": {"end_of_turn_or": {"casts_spell": {"who": "you"}}}}})]},
    "Phabine, Boss's Confidant": {"c39149": [when(
        COMBAT, {"pick": {"from": top(who="each_player"), "all": True, "reveal": True}},
        {"create_token": {"token": "1/1 green and white Citizen creature token", "count": {"count_sel": {"among": {"those": "picked", "what": LAND}}}}},
        modify({"each": every(CREATURE, YOURS)}, {"add_pt": [NONLAND_PICKED, NONLAND_PICKED]}), {"draw": {"who": "each_player"}})]},
    "Fang, Roku's Companion": {"445e21": [when(
        {"dies": "this"}, {"put_onto_battlefield": {"what": "this", "yours": True, "gives": [{"add_subtype": "Spirit"}]}},
        **{"if": {"not": {"matches": ["this", {"subtype": "Spirit"}]}}})]},
    "Eldrazi Mimic": {"47d82f": [when(
        {"enters": every(CREATURE, YOURS, "other", "colorless")},
        {"may": {"do": [modify("this", {"set_pt": [{"power_of": "that"}, {"toughness_of": "that"}]})]}})]},
    "Plan for All Outcomes": {"048e6d": [when(
        {"enters": "this"}, {"may": {"who": {"owner_of": FIRST}, "do": [{"put_on_library": {"what": FIRST}}],
                                     "otherwise": [{"put_on_library": {"what": FIRST, "bottom": True}}]}},
        targets=[permanent({"not": LAND}, "other", min=0)])]},
    "Expel from Orazca": {"c1d1ba": body(
        {"if": {"is": {"has_title": {"who": "you", "title": "citys_blessing"}}, "then": [
            {"may": {"do": [{"put_on_library": {"what": FIRST}}], "otherwise": [{"return_to_hand": FIRST}]}}], "else": [{"return_to_hand": FIRST}]}},
        targets=[permanent({"not": LAND})])},
    "Shallow Grave": {"028d4c": RAISED_FOR_A_TURN},
    "Corpse Dance": {"028d4c": RAISED_FOR_A_TURN},
    "Desecration Demon": {"f57748": [when(
        COMBAT_OF_ANY, {"may": {"who": "each_opponent", "do": [{"sacrifice": {"who": "that_player", "what": CREATURE}}]}},
        {"if": {"is": AGREED, "then": [{"tap": "this"}, {"put_counters": {"on": "this", "kind": "+1/+1"}}]}})]},
    "Reservoir Kraken": {"ad1fd7": [when(
        COMBAT_OF_ANY, {"pay": {"who": "each_opponent", "cost": [{"tap_others": {"what": CREATURE}}]}},
        {"if": {"is": AGREED, "then": [{"tap": "this"}, 'create a 1/1 blue Fish creature token with "~ can\'t be blocked."']}},
        **{"if": {"matches": ["this", {"not": "tapped"}]}})]},
    "Urborg": {"c7dc12": [activated(
        ["tap"], {"choose": {"what": {"word": ["first strike", "swampwalk"]}}},
        {"if": {"is": {"chose": "first strike"}, "then": [modify(FIRST, {"remove_keyword": "first_strike"})],
                "else": [modify(FIRST, {"remove_keyword": {"landwalk": {"subtype": "Swamp"}}})]}}, targets=[permanent(CREATURE)])]},
    "Hammerheim": {"ffaa6f": [activated(["tap"], modify(FIRST, {"lose_named": "landwalk"}), targets=[permanent(CREATURE)])]},
    "Nethergoyf": {"63b8ea": [{"keywords": [{"escape": [
        {"mana": "{2}{B}"}, {"exile": {"until": {"at_least": [{"kinds": {"of": "last", "what": "card_type"}}, 4]}}}]}]}]},
    "Omen Machine": {
        "6cd6d5": [rules({"draw_limit": 0}, who="each_player")],
        "f87921": [when(
            {"step_begins": {"step": "draw", "whose": "any"}}, {"exile": top(1, who="that_player")},
            {"if": {"is": {"matches": ["last", LAND]}, "then": [{"put_onto_battlefield": {"what": "last", "under": "that_player"}}],
                    "else": [{"cast": {"who": "that_player", "what": "last", "count": 1, "must": True}}]}})]},
    "Wild Evocation": {"0189bf": [when(
        {"step_begins": {"step": "upkeep", "whose": "any"}},
        {"pick": {"from": cards("hand", who="that_player"), "random": True, "reveal": True}},
        {"if": {"is": {"matches": ["last", LAND]}, "then": [{"put_onto_battlefield": {"what": "last", "under": "that_player"}}],
                "else": [{"cast": {"who": "that_player", "what": "last", "count": 1, "must": True}}]}})]},
    "Disa the Restless": {"1fee0e": [when(
        {"deals_damage": {"source": every(CREATURE, YOURS), "to": "player", "combat_only": True}},
        {"create_token": {"token": "Tarmogoyf"}}, one_or_more=True)]},
    "Tarmogoyf Nest": {"c4ba6b": [{"static": {"affects": "host", "gives": [{"add_ability": activated(
        [{"mana": "{1}{G}"}, "tap"], {"create_token": {"token": "Tarmogoyf"}})}]}}]},
    "Assault on Osgiliath": {"0abe6e": body(
        "amass Orcs X", modify({"each": every({"any_of": [{"subtype": "Goblin"}, {"subtype": "Orc"}]}, YOURS)},
                               {"add_keyword": "double_strike"}, {"add_keyword": "haste"}))},
    "Runadi, Behemoth Caller": {"2f1f44": [when(
        {"casts_spell": {"who": "you", "what": every(CREATURE, {"mana_value_at_least": 5})}},
        modify("that", {"enters_with": {"counters": [["+1/+1", "that_much"]]}}, until="forever"), amount=minus({"mana_value_of": "that"}, 4))],
        "0c1141": [{"static": {"affects": every(CREATURE, YOURS, {"where": {"at_least": [{"counters_on": {"on": "whom", "kind": "+1/+1"}}, 3]}}), "gives": [{"add_keyword": "haste"}]}}]},
    "Zoyowa Lava-Tongue": {"3d383e": [when(
        END, {"pay": {"who": "each_opponent", "cost": [{"one_of": [[{"discard": {}}], [{"sacrifice": {"what": "any"}}]]}]}},
        {"damage": {"amount": 3, "to": {"except": ["each_opponent", "agreed"]}}}, **{"if": DESCENDED})]},
    "Osseous Sticktwister": {"b7ad9a": [when(
        END, {"pay": {"who": "each_opponent", "cost": [{"one_of": [[{"sacrifice": {"what": {"not": LAND}}}], [{"discard": {}}]]}]}},
        {"damage": {"amount": {"power_of": "this"}, "to": {"except": ["each_opponent", "agreed"]}}},
        **{"if": {"at_least": [CARD_TYPES, 4]}})]},
    "Arthur, Marigold Knight": {"2b9763": [when(
        {"attacks": "this"}, {"pick": {"from": top(6), "what": CREATURE, "up_to": True}},
        {"put_onto_battlefield": {"what": "picked", "tapped": True, "attacking": True}},
        {"later": {"when": {"step_begins": {"step": "end_combat", "whose": "any"}}, "do": [{"return_to_hand": "last"}]}},
        {"put_on_library": {"what": "rest", "bottom": True, "random": True}},
        **{"while": {"at_least": [{"count": every(CREATURE, "attacking", "other")}, 1]}})]},
    "Mirko, Obsessive Theorist": {"80214a": [when(
        END, {"may": {"do": [{"put_onto_battlefield": {"what": FIRST, "counters": [["finality", 1]]}}]}},
        targets=[grave(CREATURE, {"power_at_most": minus({"power_of": "this"}, 1)})])]},
    "Thorin, Mountain-king": {"182832": [when(
        {"enters": "this"}, {"pick": {"from": SECOND, "all": True}}, {"attach": {"what": FIRST, "to": SECOND}},
        {"if": {"is": "done", "then": [{"when_you_do": body(
            {"damage": {"amount": {"power_of": "picked"}, "to": FIRST, "from": "picked"}}, targets=[permanent(CREATURE, min=0)])}]}},
        targets=[permanent({"subtype": "Equipment"}, YOURS, min=0, max=99), permanent(CREATURE, YOURS)])]},
    "Worldfire": {"b06bf2": body(
        {"exile": {"each": "any"}}, {"exile": {"together": [cards("hand", who="each_player"), cards("graveyard", who="each_player")]}},
        {"set_life": {"who": "each_player", "to": 1}})},
    "Tegwyll's Scouring": {"da8804": [{"card": {"ways": [{"name": "flash", "flash": True, "cost": [
        {"mana": "{4}{B}{B}"}, {"tap_others": {"what": every(CREATURE, {"keyword": "flying"}), "count": 3}}]}]}}]},
    "Final-Word Phantom": {"188110": [rules(
        {"may_play": {"flash": True, "what": {"not": LAND}}}, **{"if": {"all": [{"during": ["end"]}, {"turn_of": "each_opponent"}]}})]},
    "Valgavoth's Onslaught": {"9f0949": body({"repeat": {"times": "x", "do": [
        "manifest_dread", {"put_counters": {"on": "last", "kind": "+1/+1", "count": "x"}}]}})},
    "Ashes of the Abhorrent": {"741868": [rules(
        {"cant_cast": {"from": ["graveyard"]}},
        {"cant_activate": {"what": {"in_zone": "graveyard"}, "mana": True, "cards": True}}, who="each_player")]},
    "Kabira Evangel": {"9e942d": [when(
        {"enters": {"any_of": ["this", every({"subtype": "Ally"}, YOURS)]}},
        {"may": {"do": [{"choose": {"what": "color"}}, modify(
            {"each": every({"subtype": "Ally"}, YOURS)}, {"add_keyword": {"protection": {"chosen": "color"}}})]}})]},
    "Swallowed by Leviathan": {"a17dff": body(
        {"surveil": 2}, {"pay": {"cost": "{1}", "who": {"controller_of": FIRST}, "times": {"count_sel": cards("graveyard")}, "else": [{"counter": FIRST}]}},
        targets=[target({"spell": "any"})])},
    "Osgir, the Reconstructor": {"341813": [activated(
        [{"mana": "{X}"}, "tap", {"exile": {"what": every(ARTIFACT, MANA_VALUE_X)}}], {"create_copy": {"of": "paid", "count": 2}}, sorcery_speed=True)]},
    "Summoner's Sending": {"cf7114": [when(
        END, {"may": {"do": [{"exile": FIRST}]}},
        {"if": {"is": "done", "then": [
            {"pick": {"from": "last", "all": True}}, "create a 1/1 white Spirit creature token with flying",
            {"if": {"is": {"at_least": [{"mana_value_of": "picked"}, 4]}, "then": [{"put_counters": {"on": "last", "kind": "+1/+1"}}]}}]}},
        targets=[target({"card_in": {"zone": "graveyard", "filter": CREATURE}})])]},
    "Opportunistic Dragon": {"a9aef5": [when(
        {"enters": "this"}, modify(FIRST, "gain_control", "lose_all_abilities", {"rule": "cant_attack"}, {"rule": "cant_block"}, until={"while_this": "any"}),
        targets=[permanent({"any_of": [{"subtype": "Human"}, ARTIFACT]}, THEIRS)])]},
    "Yurlok of Scorch Thrash": {
        "f199ec": [rules("mana_burns", who="each_player")],
        "8befbb": [activated([{"mana": "{1}"}, "tap"], {"add_mana": {"who": "each_player", "mana": ["{B}{R}{G}"]}})]},
    "Burning Curiosity": {"21fc97": body(
        {"if": {"is": {"paid": "additional"}, "then": [{"exile": top(3)}], "else": [{"exile": top(2)}]}},
        {"may_play": {"what": "last", "until": "end_of_your_next_turn"}})},
    "Wake the Dead": {"79683a": body(
        {"put_onto_battlefield": {"what": FIRST}},
        {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"sacrifice_objects": "last"}]}},
        targets=[grave(CREATURE, min="x", max="x")])},
    "Immerwolf": {"b66426": [{"static": {"affects": every({"subtype": "Werewolf"}, {"not": {"subtype": "Human"}}, YOURS), "gives": [{"rule": "cant_transform"}]}}]},
    "Tellah, Great Sage": {"429237": [when(
        {"casts_spell": {"who": "you", "what": {"not": CREATURE}}}, "create a 1/1 colorless Hero creature token",
        {"if": {"is": {"at_least": ["that_much", 4]}, "then": [{"draw": {"count": 2}}]}},
        {"if": {"is": {"at_least": ["that_much", 8]}, "then": [
            {"sacrifice_objects": "this"}, {"damage": {"amount": "that_much", "to": "each_opponent"}}]}}, amount={"mana_spent_on": "that"})]},
    "Mosswood Dreadknight": {"8b24b1": [when(
        {"dies": "this"}, {"may_play": {"what": "that", "until": "end_of_your_next_turn", "spell": {"subtype": "Adventure"}}})]},
    "Essence Sliver": {"bbd335": [when(
        {"deals_damage": {"source": {"subtype": "Sliver"}, "to": "anything"}}, {"gain_life": {"who": {"controller_of": "that"}, "amount": "that_much"}})]},
    "Luxurious Locomotive": {
        "88dd42": [when({"attacks": "this"}, {"create_token": {"token": "Treasure", "count": {
            "objects_of": {"does": {"what": CREATURE, "word": "crews", "to": "this"}}}}})],
        "885bd5": [activated(
            [{"tap_others": {"what": CREATURE, "power": 1}}], modify("this", {"add_type": "artifact"}, {"add_type": "creature"}),
            {"does": {"what": "this", "word": "crewed"}}, called="crew", once_per_turn=True)]},
    "Arlinn Kord": {
        "2e966e": [activated([{"loyalty": 1}], modify(
            FIRST, {"add_pt": [2, 2]}, {"add_keyword": "vigilance"}, {"add_keyword": "haste"}), targets=[permanent(CREATURE, min=0)])],
        "483eed": [activated([{"loyalty": 0}], "create a 2/2 green Wolf creature token", {"transform": "this"})]},
    "Enlightened Confidant": {"1bf572": [when(
        END, {"surveil": 1}, {"return_to_hand": {"among": {"those": "last", "what": {"all": [
            {"in_zone": "graveyard"}, {"mana_value_at_most": {"total_of": {"gains_life": "you"}}}]}}}}, **{"if": did({"gains_life": "you"})})]},
    "Dyadrine, Synthesis Amalgam": {
        "2b84c8": [{"enters_with": {"counters": [["+1/+1", "mana_spent"]]}}],
        "c831be": [when({"attack_with": {}}, {"if": {"is": {"at_least": [{"count": every(CREATURE, YOURS, {"has_counter": "+1/+1"})}, 2]}, "then": [
            {"may": {"do": [
                {"pick": {"from": {"each": every(CREATURE, YOURS, {"has_counter": "+1/+1"})}, "count": 2}},
                {"for_each": {"of": "picked", "do": [{"remove_counters": {"from": "that", "kind": "+1/+1"}}]}},
                {"draw": {}}, "create a 2/2 colorless Robot artifact creature token"]}}]}})]},
    "Ertha Jo, Frontier Mentor": {"316821": [when(
        {"activates": {"who": "you"}}, {"copy_spell": {"what": "that", "new_targets": True}},
        **{"while": {"matches": ["that", {"targets": {"any_of": [{"permanent": CREATURE}, {"player": "any"}]}}]}})]},
    "Inalla, Archmage Ritualist": {"dd8dce": [INALLA(None, {"at_least": [{"count": {"is": "this"}}, 1]}),
                                              INALLA("command", {"at_least": [{"count_sel": cards("command", {"is": "this"})}, 1]})]},
    "Angelic Aberration": {"0723aa": [when(
        {"enters": "this"}, {"pick": {"from": {"each": every(CREATURE, YOURS, {"any_of": [
            {k: n} for k in ("base_power", "base_toughness") for n in (-1, 0, 1)]})}, "any_number": True}},
        {"sacrifice_objects": "picked"},
        {"create_token": {"token": "4/4 colorless Eldrazi Angel creature token with flying and vigilance", "count": {"count_sel": "moved"}}})]},
    "Zimone's Hypothesis": {"39d5dd": body(
        {"pick": {"from": {"each": CREATURE}, "up_to": True}}, {"put_counters": {"on": "picked", "kind": "+1/+1"}},
        {"choose": {"what": {"word": ["odd", "even"]}}}, {"return_to_hand": {"each": every(CREATURE, {"odd_as_chosen": "power"})}})},
    "Guidelight Matrix": {
        "cabb30": [activated([{"mana": "{2}"}, "tap"], modify(FIRST, {"mark": "saddled"}), {"does": {"what": FIRST, "word": "saddled"}},
                             targets=[permanent({"subtype": "Mount"}, YOURS)], sorcery_speed=True)],
        "e181d9": [activated([{"mana": "{2}"}, "tap"], modify(FIRST, {"add_type": "artifact"}, {"add_type": "creature"}),
                             targets=[permanent({"subtype": "Vehicle"}, YOURS)])]},
    "The Eagles Are Coming!": {"fca672": body(
        {"return_to_hand": FIRST},
        {"later": {"when": {"step_begins": {"step": "upkeep", "whose": "any"}}, "do": [
            {"create_token": {"token": "4/4 white Bird Soldier creature token with flying", "count": {"count_sel": {"moved_to": "hand"}}}}]}},
        targets=[permanent(CREATURE, {"owner": "you"}, min={"if": {"is": "kicked", "then": 0, "else": 1}}, max={"if": {"is": "kicked", "then": 99, "else": 1}})])},
    "Angel's Trumpet": {"a40937": [when(
        {"step_begins": {"step": "end", "whose": "any"}},
        {"pick": {"from": {"each": every(CREATURE, {"not": "tapped"}, {"controlled_by": "that_player"}, {"not": {"this_turn": {"attacks": "any"}}})}, "all": True}},
        {"tap": "picked"}, {"damage": {"amount": {"count_sel": "picked"}, "to": "that_player"}})]},
    "Experiment Twelve": {"3dfa8d": [when(
        {"turned_face_up": {"any_of": ["this", every(CREATURE, YOURS)]}},
        {"put_counters": {"on": "that", "kind": "+1/+1", "count": {"power_of": "that"}}})]},
    "Venom, Lethal Protector": {"e84dcb": [when(
        {"attacks": "this"}, {"pay": {"cost": [{"sacrifice": {"what": every(CREATURE, "other")}}], "then": [
            {"draw": {"count": {"mana_value_of": "paid"}}},
            {"pick": {"from": cards("hand"), "what": every(PERMANENT_CARD, {"mana_value_at_most": {"mana_value_of": "paid"}}), "up_to": True}},
            {"put_onto_battlefield": {"what": "picked"}}]}})]},
    "Tangle Wire": {"7d67c9": [when(
        {"step_begins": {"step": "upkeep", "whose": "any"}},
        {"pick": {"who": "that_player", "count": {"counters_on": {"on": "this", "kind": "fade"}}, "from": {"each": every(
            {"any_of": [ARTIFACT, CREATURE, LAND]}, {"not": "tapped"}, {"controlled_by": "that_player"})}}},
        {"tap": "picked"})]},
    "Demonic Covenant": {
        "d42b24": [when({"attacks_player": {"what": every({"subtype": "Demon"}, YOURS), "whom": "any"}}, {"draw": {}}, {"lose_life": {"amount": 1}}, one_or_more=True)],
        "f5c154": [when(END, "create a 5/5 black Demon creature token with flying", {"mill": {"count": 2}},
                        {"if": {"is": {"all": [{"at_least": [{"count_sel": "last"}, 2]}] + [
                            {"not": {"all": equal({"count_sel": {"among": {"those": "last", "what": {"type": x}}}}, 1)}}
                            for x in (*PERMANENT_TYPES, "instant", "sorcery", "kindred")]}, "then": [{"sacrifice_objects": "this"}]}})]},
    "Strago and Relm": {"75627c": [activated(
        [{"mana": "{2}{R}"}, "tap"],
        {"dig_until": {"who": FIRST, "until": {"any_of": [{"type": "instant"}, {"type": "sorcery"}, CREATURE]}, "exile": True}},
        {"cast": {"what": "last", "count": 1}},
        {"if": {"is": {"matches": ["last", every({"in_zone": "stack"}, CREATURE)]}, "then": [modify("last", {"add_keyword": "haste"}, {"add_ability": when(
            {"step_begins": {"step": "end", "whose": "any"}}, {"sacrifice_objects": "this"})}, until="forever")]}},
        targets=[target({"player": "opponent"})], sorcery_speed=True)]},
    "Sandman, Shifting Scoundrel": {"1ecef9": [activated(
        [{"mana": "{3}{G}{G}"}], {"put_onto_battlefield": {"what": {"together": ["this", FIRST]}, "tapped": True}}, targets=[grave(LAND)], **{"from": "graveyard"})]},
    "Tom, Bert, and William": {
        "75b3fd": [activated([{"mana": "{1}"}, {"sacrifice": {"what": every(CREATURE, "other")}}], {"draw": {"count": {"power_of": "paid"}}}, {"discard": {}})],
        "fe04f3": [when({"dies": "this"}, {"put_onto_battlefield": {"what": "this", "gives": [{"set_types": ["artifact"]}]}},
                        **{"if": {"matches": ["this", CREATURE]}})]},
    "Tainted Sigil": {"08afe7": [activated(["tap", "sacrifice_this"], {"gain_life": {"amount": {"total_of": {"loses_life": "any"}}}})]},
    "Azor's Gateway": {"c65693": [activated(
        [{"mana": "{1}"}, "tap"], {"draw": {}}, {"pick": {"from": cards("hand")}}, {"exile": "picked"},
        {"if": {"is": {"at_least": [{"kinds": {"of": EXILED_WITH_THIS, "what": "mana_value"}}, 5]}, "then": [
            {"gain_life": {"amount": 5}}, {"untap": "this"}, {"transform": "this"}]}})]},
    "Campsite Cuisine": {
        "9a5b93": [when({"enters": {"any_of": ["this", every(CREATURE, {"supertype": "legendary"}, YOURS)]}}, {"create_token": {"token": "Food"}})],
        "ed4df8": [when(
            {"attack_with": {}}, {"pick": {"from": {"each": every({"subtype": "Food"}, YOURS)}, "any_number": True}}, {"sacrifice_objects": "picked"},
            {"if": {"is": {"at_least": [{"count_sel": "moved"}, 1]}, "then": [{"when_you_do": body(
                modify(FIRST, {"add_pt": [3, 3]}, {"add_keyword": "trample"}, {"add_keyword": "indestructible"}),
                targets=[permanent(CREATURE, "attacking", min=0, max={"count_sel": "moved"})])}]}})]},
    "Vannifar, Evolved Enigma": {"47592f": [{"triggered": {"when": COMBAT, "do": {"modes": [
        body({"pick": {"from": cards("hand")}}, {"manifest": {"what": "picked", "cloak": True}}),
        body({"put_counters": {"on": {"each": every(CREATURE, YOURS, "colorless")}, "kind": "+1/+1"}})]}}}]},
    "Sigarda's Vanguard": {"cf969c": [when(
        {"any_of": [{"enters": "this"}, {"attacks": "this"}]},
        {"pick": {"from": {"each": CREATURE}, "any_number": True, "limit": {"different": "power"}}}, modify("picked", {"add_keyword": "double_strike"}))]},
    "Lhurgoyf": {"2d877b": [{"static": {"affects": "this", "gives": [{"define_pt": [
        {"count_sel": cards("graveyard", CREATURE, who="each_player")}, {"plus": [{"count_sel": cards("graveyard", CREATURE, who="each_player")}, 1]}]}]}}]},
    "Reality Scramble": {"cdc14e": body(
        {"pick": {"from": FIRST, "all": True}}, {"put_on_library": {"what": "picked", "bottom": True}},
        {"dig_until": {"until": {"shares": {"what": "card_type", "with": "moved"}}}},
        {"put_onto_battlefield": {"what": "last"}}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}},
        targets=[permanent({"owner": "you"})])},
    "Gigantoplasm": {"1db84d": [{"enters_as_copy": {"of": CREATURE, "except": [
        {"add_ability": activated([{"mana": "{X}"}], modify("this", {"set_pt": ["x", "x"]}, until="forever"))}]}}]},
    "Gideon Blackblade": {
        "b04a80": [{"static": {"affects": "this", "if": "your_turn", "gives": [
            {"add_type": "creature"}, {"add_subtype": "Human"}, {"add_subtype": "Soldier"}, {"set_pt": [4, 4]}, {"add_keyword": "indestructible"}]}}],
        "27c6c3": [{"change_damage": {"to": {"permanents": "this"}, "if": "your_turn", "prevent": "that_much"}}],
        "9235df": [activated(
            [{"loyalty": 1}], {"choose": {"what": {"word": ["vigilance", "lifelink", "indestructible"]}}},
            *({"if": {"is": {"chose": x}, "then": [modify(FIRST, {"add_keyword": x})]}} for x in ("vigilance", "lifelink", "indestructible")),
            targets=[permanent(OTHER_CREATURE, min=0)])]},
    "Contaminated Drink": {"b8da42": body(
        {"draw": {"count": "x"}}, {"get_counters": {"kind": "rad", "count": {"half": {"of": "x", "rounded_up": True}}}})},
    "Once Upon a Time": {"e228bc": [{"card": {"ways": [{"name": "free", "cost": "{0}", "if": {"not": {"at_least": [{"cast_this_game": None}, 1]}}}]}}]},
    "Arlinn, Embraced by the Moon": {"09538d": [activated([{"loyalty": -6}], {"emblem": {
        "abilities": [{"static": {"affects": every(CREATURE, YOURS), "gives": [{"add_keyword": "haste"}, {"add_ability": activated(
            ["tap"], {"damage": {"amount": {"power_of": "this"}, "to": FIRST}}, targets=[target("any_target")])}]}}],
        "text": "Your creatures have haste and can tap to deal damage equal to their power to any target."}})]},
    "Quest for Ula's Temple": {
        "fea4c2": [when({"step_begins": {"step": "upkeep"}}, {"may": {"do": [{"look_at": top()}, {"if": {"is": {"matches": ["last", CREATURE]}, "then": [
            {"may": {"do": [{"reveal": "last"}, {"put_counters": {"on": "this", "kind": "quest"}}]}}]}}]}})],
        "b3e8ae": [when(
            {"step_begins": {"step": "end", "whose": "any"}},
            {"pick": {"from": cards("hand"), "what": every(CREATURE, {"any_of": [{"subtype": x} for x in ("Kraken", "Leviathan", "Octopus", "Serpent")]}), "up_to": True}},
            {"put_onto_battlefield": {"what": "picked"}}, **{"if": {"at_least": [{"counters_on": {"on": "this", "kind": "quest"}}, 3]}})]},
    "Kaza, Roil Chaser": {"624b13": [activated(["tap"], CHEAPER_NEXT({"count": every({"subtype": "Wizard"}, YOURS)}))]},
    "Elminster": {"88d020": [when({"scries": "you"}, CHEAPER_NEXT("that_much"))]},
    "Extract Brain": {"b18b5c": body(
        {"pick": {"who": FIRST, "from": cards("hand", who=FIRST), "count": "x"}}, {"look_at": "picked"}, {"cast": {"what": "picked", "count": 1}},
        targets=[target({"player": "opponent"})])},
    "Orcus, Prince of Undeath": {"d8372a": [{"triggered": {"when": {"enters": "this"}, "do": {"modes": [
        body(modify({"each": every(CREATURE, "other")}, {"add_pt": [{"times": [-1, "x"]}, {"times": [-1, "x"]}]}), {"lose_life": {"amount": "x"}}),
        body({"put_onto_battlefield": {"what": FIRST}}, modify("last", {"add_keyword": "haste"}),
             targets=[grave(CREATURE, min=0, max="x", limit={"total": {"of": "mana_value", "at_most": "x"}})])]}}}]},
    "Anchor to Reality": {"d5add4": body(
        {"search": {"what": {"any_of": [{"subtype": "Equipment"}, {"subtype": "Vehicle"}]}, "to": "battlefield"}},
        {"if": {"is": {"all": [FOUND, {"at_least": [minus({"mana_value_of": "paid"}, 1), {"mana_value_of": "last"}]}]}, "then": [{"scry": 2}]}})},
    "Jhoira's Timebug": {"fd8f2e": [activated(
        ["tap"], {"if": {"is": {"matches": [FIRST, {"has_counter": "time"}]}, "then": [{"may": {"do": [
            {"choose": {"what": {"word": ["remove", "put"]}}},
            {"if": {"is": {"chose": "remove"}, "then": [{"remove_counters": {"from": FIRST, "kind": "time"}}],
                    "else": [{"put_counters": {"on": FIRST, "kind": "time"}}]}}]}}]}},
        targets=[target({"any_of": [{"permanent": YOURS}, {"card_in": {"zone": "exile", "filter": every(
            {"owner": "you"}, {"has_counter": "time"}, {"has_keyword": "suspend"})}}]})])]},
    "Theorist's Sanctum": {"d4cca0": [{"as_enters": [{"pay": {
        "cost": [{"behold": {"what": {"subtype": "Jace"}}}], "else": [{"enter": {"tapped": True}}]}}]}]},
    "The Creation of Avacyn": {
        "8af5cf": [when({"chapter": [1]}, {"pick": {"from": cards("library"), "search": True}}, {"exile_face_down": {"what": "picked"}}, {"shuffle": "you"})],
        "c4a939": [when({"chapter": [2]}, {"turn_face_up": EXILED_WITH_THIS}, {"lose_life": {"amount": {"mana_value_of": {"among": {"those": EXILED_WITH_THIS, "what": CREATURE}}}}})],
        "57339c": [when({"chapter": [3]}, {"if": {"is": {"at_least": [{"count_sel": {"among": {"those": EXILED_WITH_THIS, "what": {"card_type": "creature"}}}}, 1]}, "then": [
            {"may": {"do": [{"put_onto_battlefield": {"what": EXILED_WITH_THIS}}]}}]}}, {"return_to_hand": EXILED_WITH_THIS})]},
    "Shadow of the Grave": {"d55ce0": body({"return_to_hand": cards("graveyard", {"this_turn": {"discards": "you"}})})},
    "Jaws, Relentless Predator": {"677762": [when(
        {"any_of": [{"sacrifices": {"who": "any", "what": every(ARTIFACT, {"not": CREATURE})}}, {"destroyed": every("on_battlefield", ARTIFACT, {"not": CREATURE})}]},
        {"damage": {"amount": 1, "to": "each_opponent"}})]},
    "Narset, Enlightened Master": {"b25009": [when(
        {"attacks": "this"}, {"exile": top(4)},
        {"may_play": {"what": "last", "free": True, "only_cast": True, "spell": {"not": CREATURE}, "until": "end_of_turn"}})]},
    "Hunting Wilds": {
        "52b2ad": body(
            {"search": {"what": {"subtype": "Forest"}, "to": "battlefield", "tapped": True, "count": 2}},
            {"if": {"is": "kicked", "then": [{"untap": "last"}, modify(
                "last", {"add_type": "creature"}, {"set_colors": ["G"]}, {"set_pt": [3, 3]}, {"add_keyword": "haste"}, until="forever")]}}),
        "fd6523": []},
    "Forging the Tyrite Sword": {"236f70": [when({"chapter": [3]}, {"search": {
        "what": {"any_of": [{"named": "Halvar, God of Battle"}, {"subtype": "Equipment"}]}, "to": "hand"}})]},
    "Slumbering Trudge": {"dd3ce1": [
        {"enters_with": {"counters": [["stun", {"plus": [3, {"times": [-1, "x"]}]}]]}}, {"enters_with": {"tapped": True, "if": {"at_least": [2, "x"]}}}]},
    "Dragonspark Reactor": {"0edc15": [activated(
        [{"mana": "{4}"}, "sacrifice_this"], {"damage": {"amount": {"counters_on": {"on": "this", "kind": "charge"}}, "to": BOTH}},
        targets=[target({"player": "any"}), permanent(CREATURE, min=0)])]},
    "Sorcerous Squall": {"2faa61": body(
        {"mill": {"who": FIRST, "count": 9}},
        {"cast": {"what": cards("graveyard", INSTANT_OR_SORCERY, who=FIRST), "spell": INSTANT_OR_SORCERY, "count": 1, "exile_after": True}},
        targets=[target({"player": "opponent"})])},
    "Ever-Watching Threshold": {"381cb0": [when(
        {"attacks_player": {"what": THEIRS, "whom": "you", "planeswalkers": True}}, {"draw": {}}, one_or_more=True)]},
    "Activated Sleeper": {"9e54f8": [{"enters_as_copy": {
        "of": every(CREATURE, {"this_turn": {"moves": {"what": "any", "from": "battlefield", "to": "graveyard"}}}), "from": "graveyard",
        "except": [{"add_subtype": "Phyrexian"}]}}]},
    "Fix What's Broken": {"ff36ad": body({"put_onto_battlefield": {"what": cards(
        "graveyard", every({"any_of": [ARTIFACT, CREATURE]}, MANA_VALUE_X))}})},
    "Seek the Beast": {"b00aec": body({"exile": top(2)}, {"may_play": {"what": "last", "until": "your_next_end_step"}})},
    "Pawpatch Recruit": {"6e63b5": [when(
        {"becomes_target": {"what": every(CREATURE, YOURS), "by": "opponent"}}, {"put_counters": {"on": FIRST, "kind": "+1/+1"}},
        targets=[permanent(CREATURE, YOURS, {"not": {"is": "aimed"}})])]},
    "Curse of Shaken Faith": {"a7e0b2": [
        when({"casts_spell": {"who": "any"}}, {"damage": {"amount": 2, "to": "enchanted_player"}}, **{"while": {"all": [
            {"are_among": ["that_player", "enchanted_player"]}, {"at_least": [{"tally": {"who": "that_player", "of": "spells_cast"}}, 2]}]}}),
        when({"copies_spell": {"who": "any"}}, {"damage": {"amount": 2, "to": "enchanted_player"}},
             **{"while": {"are_among": ["that_player", "enchanted_player"]}})]},
    "Spinerock Tyrant": {"afb868": [when(
        {"casts_spell": {"who": "you", "what": every(INSTANT_OR_SORCERY, "single_target")}},
        {"may": {"do": [{"copy_spell": {"what": "that", "new_targets": True, "except": [{"add_keyword": "wither"}]}},
                        modify("that", {"add_keyword": "wither"}, until="forever")]}})]},
    "Squee's Revenge": {"6ddfef": body(
        {"choose": {"what": {"number": [0, 100]}}},
        {"repeat": {"times": "chosen_number", "do": [
            {"if": {"is": {"not": {"chose": "lost"}}, "then": [{"flip_coins": {"lose": [{"note": "lost"}]}}]}}]}},
        {"if": {"is": {"not": {"chose": "lost"}}, "then": [{"draw": {"count": {"times": [2, "chosen_number"]}}}]}})},
    "Tithe": {"ee59a2": body(
        {"search": {"what": {"subtype": "Plains"}, "to": "hand", "count": {"if": {"is": {"at_least": [
            {"count": every(LAND, {"controlled_by": FIRST})}, {"plus": [{"count": every(LAND, YOURS)}, 1]}]}, "then": 2, "else": 1}}}},
        targets=[target({"player": "opponent"})])},
    "Slimefoot and Squee": {"363096": [activated(
        [{"mana": "{1}{B}{R}{G}"}, {"sacrifice": {"what": {"subtype": "Saproling"}}}],
        {"put_onto_battlefield": {"what": {"together": ["this", FIRST]}}}, targets=[grave(CREATURE, "other", min=0)], sorcery_speed=True, **{"from": "graveyard"})]},
    "Fear, Fire, Foes!": {"641a86": body(
        {"rules_for": {"who": "each_player", "rules": [{"cant_prevent_damage": "any"}]}},
        {"pick": {"from": {"each": every(CREATURE, {"controlled_by": {"controller_of": FIRST}}, {"not": {"is": FIRST}})}, "all": True}},
        {"damage": {"amount": "x", "to": FIRST}}, {"damage": {"amount": 1, "to": "picked"}}, targets=[permanent(CREATURE)])},
    "Atemsis, All-Seeing": {"757e28": [when(
        {"deals_damage": {"source": "this", "to": "opponent"}}, {"may": {"do": [
            {"reveal": cards("hand")}, {"if": {"is": {"at_least": [{"kinds": {"of": "last", "what": "mana_value"}}, 6]}, "then": [{"lose_game": "that_player"}]}}]}})]},
    "Ginger, Queen of Sweets": {"c1a748": [when(
        {"step_begins": {"step": "upkeep", "whose": "any"}}, {"create_token": {"token": "Gingerbrute"}},
        **{"if": {"has_title": {"title": "monarch"}}})]},
    "Gorbag of Minas Morgul": {"9d6386": [when(
        {"deals_damage": {"source": every({"any_of": [{"subtype": "Goblin"}, {"subtype": "Orc"}]}, YOURS), "to": "player", "combat_only": True}},
        {"may": {"do": [{"sacrifice_objects": "that"}, {"if": {"is": "done", "then": [{"when_you_do": {"modes": [
            body({"draw": {}}), body({"create_token": {"token": "Treasure"}})]}}]}}]}})]},
    "Adrestia": {"f504db": [when(
        {"attacks": "this"}, {"draw": {}}, modify("this", {"add_subtype": "Assassin"}),
        **{"if": {"at_least": [{"objects_of": {"does": {"what": {"subtype": "Assassin"}, "word": "crews", "to": "this"}}}, 1]}})]},
    "Azra Oddsmaker": {"1f27dd": [when(
        COMBAT, {"pay": {"cost": [{"discard": {}}], "then": [
            {"pick": {"from": {"each": CREATURE}}},
            {"later": {"when": {"deals_damage": {"source": {"is": "last"}, "to": "player", "combat_only": True}}, "every": True,
                       "until": "end_of_turn", "do": [{"draw": {"count": 2}}]}}]}})]},
    "Madame Null, Power Broker": {"6e1faf": [when(
        {"enters": OTHER_CREATURE}, {"pay": {"cost": [{"pay_life": {"power_of": "that"}}], "then": [
            {"put_counters": {"on": "that", "kind": "+1/+1", "count": {"power_of": "that"}}}]}})]},
    "Veronica, Dissident Scribe": {"31946f": [when(
        {"discards_one": {"who": "you", "what": {"not": LAND}}}, {"create_token": {"token": "Junk"}}, one_or_more=True, nth=1)]},
    "Black Panther, Wakandan King": {
        "6336b8": [when({"enters": {"any_of": ["this", every(CREATURE, YOURS)]}}, {"put_counters": {"on": FIRST, "kind": "+1/+1"}}, targets=[permanent(LAND, YOURS)])],
        "68f3d8": [activated(
            [{"mana": "{3}"}], {"move_counters": {"from": FIRST, "to": SECOND, "kind": "+1/+1"}},
            {"if": {"is": {"at_least": ["counters_removed", 1]}, "then": [{"gain_life": {"amount": "counters_removed"}}, {"draw": {}}]}},
            targets=[permanent(LAND, YOURS), permanent(CREATURE)])]},
    "Etrata, Deadly Fugitive": {
        "b30c15": [{"static": {"affects": every(CREATURE, "face_down", YOURS), "gives": [{"add_ability": activated(
            [{"mana": "{2}{U}{B}"}], {"turn_face_up": "this"},
            {"if": {"is": {"not": "done"}, "then": [{"exile": "this"}, {"cast": {"what": "last", "count": 1}}]}})}]}}],
        "2d1cd0": [when({"deals_damage": {"source": every({"subtype": "Assassin"}, YOURS), "to": "opponent", "combat_only": True}},
                        {"manifest": {"what": top(1, who="that_player"), "who": "you", "cloak": True}})]},
    "Sin, Spira's Punishment": {"ad7f78": [when(
        {"any_of": [{"enters": "this"}, {"attacks": "this"}]},
        {"repeat": {"times": 1, "do": [
            {"pick": {"from": cards("graveyard"), "what": PERMANENT_CARD, "random": True}}, {"exile": "picked"},
            {"pick": {"from": "last", "all": True}}, {"create_copy": {"of": "picked", "tapped": True}},
            {"if": {"is": {"matches": ["picked", LAND]}, "then": ["again"]}}]}})]},
    "Azog, Moria's Ruin": {"376348": [when(
        {"enters": "this"}, {"destroy": FIRST},
        {"for_each": {"of": {"controller_of": FIRST}, "as_them": True, "do": [
            {"action": {"amass": {"number": {"power_of": FIRST}, "word": "Goblin", "token": "Goblin Army 0/0 B"}}}]}},
        {"if": {"is": {"are_among": ["you", {"controller_of": FIRST}]}, "then": [{"draw": {}}]}}, targets=[permanent(CREATURE, "other", min=0)])]},
    "Taii Wakeen, Perfect Shot": {
        "47a126": [when({"deals_damage": {"source": YOURS, "to": "creature", "noncombat_only": True}}, {"draw": {}},
                        **{"while": {"all": equal("that_much", {"toughness_of": "that"})}})],
        "7c471e": [activated([{"mana": "{X}"}, "tap"], {"change_damage": {"how": {"from": YOURS, "combat": False, "plus": "x"}, "until": "end_of_turn"}})]},
    "Arlinn, the Pack's Hope": {"5fcea7": [activated(
        [{"loyalty": 1}], {"rules_for": {"rules": [{"may_play": {"flash": True, "what": CREATURE}}], "until": "your_next_turn"}},
        modify({"each": every(CREATURE, YOURS)}, {"enters_with": {"counters": [["+1/+1", 1]]}}, until="your_next_turn"))]},
    "Arlinn, the Moon's Fury": {"5220a3": [activated([{"loyalty": 0}], modify(
        "this", {"set_types": ["creature"]}, {"add_subtype": "Werewolf"}, {"set_pt": [5, 5]}, {"add_keyword": "trample"},
        {"add_keyword": "indestructible"}, {"add_keyword": "haste"}))]},
    "Master of Predicaments": {"a79211": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}},
        {"pick": {"from": cards("hand")}},
        {"if": {"is": FOUND, "then": [
            {"choose": {"what": {"word": ["greater", "not greater"]}, "who": "that_player"}},
            {"if": {"is": SEVERAL_VALUES, "then": [{"cast": {"what": "picked", "count": 1}}]}}]}})]},
    "Shirei, Shizo's Caretaker": {"a5a707": [when(
        {"dies": every(CREATURE, {"owner": "you"}, {"power_at_most": 1})},
        {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "if": THERE, "do": [
            {"may": {"do": [{"put_onto_battlefield": {"what": "that"}}]}}]}})]},
    "Prototype Portal": {
        "679582": [when({"enters": "this"}, {"pick": {"from": cards("hand"), "what": ARTIFACT, "up_to": True}}, {"exile": "picked"})],
        "df40a1": [activated([{"its_mana": {"of": EXILED_WITH_THIS, "as_generic": True}}, "tap"], {"create_copy": {"of": EXILED_WITH_THIS}})]},
    "Mutated Cultist": {"900ed4": [when(
        {"casts_spell": {"who": "you", "what": "this"}}, {"remove_all_counters": {"from": FIRST}}, CHEAPER_NEXT("counters_removed", "any"),
        targets=[target({"any_of": [{"permanent": "any"}, {"player": "opponent"}]}, min=0)], **{"from": "stack"})]},
    "Loamcrafter Faun": {"1ef17a": [when(
        {"enters": "this"}, {"pick": {"from": cards("hand"), "what": LAND, "any_number": True}}, {"discard_cards": "picked"},
        {"if": {"is": {"at_least": [{"count_sel": "moved"}, 1]}, "then": [{"when_you_do": body(
            {"return_to_hand": FIRST}, targets=[grave(PERMANENT_CARD, {"not": LAND}, min=0, max={"count_sel": "moved"})])}]}})]},
    "Fisher's Talent": {"c29b73": [when(
        {"step_begins": {"step": "upkeep"}}, {"look_at": top()},
        {"if": {"is": {"matches": ["last", LAND]}, "then": [{"may": {"do": [{"reveal": "last"}, "create a 1/1 blue Fish creature token"]}}]}}, {"draw": {}})]},
    "Malicious Affliction": {"bb2971": [when(
        {"casts_spell": {"who": "you", "what": "this"}}, {"may": {"do": [{"copy_spell": {"what": "this", "new_targets": True}}]}},
        **{"from": "stack", "if": did({"dies": CREATURE})})]},
    "Scourge of Nel Toth": {"bfccff": [{"card": {"ways": [{"name": "from graveyard", "from": "graveyard", "cost": [
        {"mana": "{B}{B}"}, {"sacrifice": {"what": CREATURE, "count": 2}}]}]}}]},
    "Quakebringer": {"cacc98": [
        when({"step_begins": {"step": "upkeep"}}, {"damage": {"amount": 2, "to": "each_opponent"}}),
        when({"step_begins": {"step": "upkeep"}}, {"damage": {"amount": 2, "to": "each_opponent"}},
             **{"from": "graveyard", "while": have({"subtype": "Giant"})})]},
    "Jason Bright, Glowing Prophet": {"ae426f": [when(
        {"dies": every({"any_of": [{"subtype": "Zombie"}, {"subtype": "Mutant"}]}, YOURS)}, {"draw": {}},
        **{"if": {"not": {"all": equal({"power_of": "that"}, {"base_power_of": "that"})}}})]},
    "Furygale Flocking": {"eb0367": body({"for_each": {"of": "each_opponent", "do": [
        "create two 3/3 blue and red Elemental creature tokens with flying",
        modify("last", {"combat": {"must_attack": {"player": "that_player"}}}, {"add_keyword": "haste"})]}})},
    "Astral Drift": {"0004a0": [
        when({"cycles": {"who": "you", "what": "other"}}, *DRIFT, targets=[permanent(CREATURE)]),
        when({"cycles": {"what": "this"}}, *DRIFT, targets=[permanent(CREATURE)], **{"from": "graveyard"})]},
    "Second Sunrise": {"429a99": body({"put_onto_battlefield": {"what": cards("graveyard", every(
        {"any_of": [ARTIFACT, CREATURE, ENCHANTMENT, LAND]}, {"this_turn": {"moves": {"what": "any", "from": "battlefield", "to": "graveyard"}}}), who="each_player")}})},
    "Dream Cache": {"2097fb": body(
        {"draw": {"count": 3}}, {"pick": {"from": cards("hand"), "count": 2}}, {"choose": {"what": {"word": ["top", "bottom"]}}},
        {"if": {"is": {"chose": "top"}, "then": [{"put_on_library": {"what": "picked"}}], "else": [{"put_on_library": {"what": "picked", "bottom": True}}]}})},
    "Starnheim Unleashed": {"4528a7": body({"create_token": {
        "token": "4/4 white Angel Warrior creature token with flying and vigilance", "count": {"if": {"is": {"cast_as": "foretell"}, "then": "x", "else": 1}}}})},
    "Questing Druid": {"19f815": [when(
        {"casts_spell": {"who": "you", "what": {"any_of": [{"color": x} for x in "WUBR"]}}}, {"put_counters": {"on": "this", "kind": "+1/+1"}})]},
}
