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
}
