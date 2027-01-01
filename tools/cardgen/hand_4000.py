"""Definitions for single lines of cards that are played a little less, see by_hand.py."""
from hand_cards import *  # noqa: F403

ZOMBIE = {"subtype": "Zombie"}
RAD = {"player_counters": {"of": "that_player", "kind": "rad"}}
HIGHEST_LIFE = {"highest": {"among": "each_player", "value": {"life_of": "that_player"}}}
YOUR_LIFE = {"life_of": "you"}
TILL_CAST = lambda what: {"end_of_turn_or": {"casts_spell": {"who": "you", "what": what}}}  # noqa: E731
SORCERY = {"type": "sorcery"}
COUNTERS_HERE = {"counters_on": {"on": "this"}}
# A number is odd: one more than twice its half.
ODD_COUNTERS = {"at_least": [{"plus": [COUNTERS_HERE, {"times": [-2, {"half": {"of": COUNTERS_HERE}}]}]}, 1]}
THIS_LIBRARY = {"count_sel": cards("library", who=FIRST)}
BOBBLEHEADS = {"count": every({"subtype": "Bobblehead"}, YOURS)}


def controls(subtype):
    return have({"subtype": subtype})


def if_(condition, *then, **more):
    return {"if": {"is": condition, "then": list(then), **({"else": list(more["other"])} if more else {})}}


def chosen_keywords(words, what):
    """What was chosen of these abilities, for these until the end of the turn."""
    return [if_({"chose": w}, modify(what, {"add_keyword": w.replace(" ", "_")})) for w in words]


def size(power, toughness):
    """A creature that is this big right now."""
    return {"where": {"all": [*equal({"power_of": "whom"}, power), *equal({"toughness_of": "whom"}, toughness)]}}


def as_(who, *effects):
    """These players do it themselves."""
    return {"for_each": {"of": who, "as_them": True, "do": list(effects)}}


FUNGI = {"count": every(CREATURE, {"any_of": [{"subtype": "Fungus"}, {"subtype": "Saproling"}]}, YOURS)}
OOZES = {"any_of": [{"subtype": "Ooze"}, {"named": "Slime Against Humanity"}]}
SPIRITS_OR_ENCHANTMENTS = {"count": every({"any_of": [{"subtype": "Spirit"}, ENCHANTMENT]}, YOURS)}
FROM_LIBRARY = {"this_turn": {"moves": {"what": "any", "from": "library", "to": "graveyard"}}}
SNOWY_RETURN = [
    {"pick": {"from": cards("graveyard"), "what": every({"any_of": [CREATURE, {"type": "planeswalker"}]}, {"mana_value_at_most": {"spent_of": {"what": "snow"}}})}},
    {"put_onto_battlefield": {"what": "picked"}}]
DRESSED = {"any_of": [{"has_attached": {"subtype": "Aura"}}, {"has_attached": {"subtype": "Equipment"}}]}
NEXT_END = {"step_begins": {"step": "end", "whose": "any"}}
CREATURE_OR_WALKER = {"any_of": [CREATURE, {"type": "planeswalker"}]}
# An artifact, an enchantment or a big creature.
BIG_OR_THING = {"any_of": [ARTIFACT, ENCHANTMENT, every(CREATURE, {"power_at_least": 4})]}
RED_OR_GREEN = every(CREATURE, {"any_of": [{"color": "R"}, {"color": "G"}]})


def while_(affects, condition, *gives):
    return {"static": {"affects": affects, "gives": list(gives), "if": condition}}


CARDS = {
    "Verity Circle": {"54bfc2": [when(
        {"becomes_tapped": every(CREATURE, THEIRS)}, {"may": {"do": [{"draw": {}}]}},
        **{"while": {"not": {"all": [
            {"matches": ["that", "attacking"]}, {"during": ["declare_attackers"]},
            {"not": {"this_step": did({"attacks": "any"})}}]}}})]},
    "Burning-Rune Demon": {"713865": [when(
        {"enters": "this"},
        {"may": {"do": [
            {"pick": {"from": cards("library"), "what": {"not": {"named": "Burning-Rune Demon"}}, "count": 2, "limit": {"different": "name"}, "search": True}},
            if_({"at_least": [{"count_sel": "picked"}, 2]},
                {"reveal": "picked"}, {"choose": {"what": {"player": "each_opponent"}}},
                {"pick": {"from": "picked", "who": "chosen_player"}}, {"return_to_hand": "last"}, {"put_into_graveyard": "rest"}),
            {"shuffle": "searched"}]}})]},
    "Preacher of the Schism": {
        "3a4a81": [when(attacks_player("this", "any"), {"create_token": {"token": "1/1 white Vampire creature token with lifelink"}},
                        **{"while": {"at_least": [{"life_of": "that_player"}, HIGHEST_LIFE]}})],
        "801975": [when({"attacks": "this"}, {"draw": {}}, {"lose_life": {"amount": 1}}, **{"while": {"at_least": [YOUR_LIFE, HIGHEST_LIFE]}})]},
    "Nelly Borca, Impulsive Accuser": {"559385": [when(
        {"deals_damage": {"source": every(CREATURE, THEIRS), "to": "opponent", "combat_only": True}},
        {"draw": {"who": {"together": ["you", ATTACKER]}}}, one_or_more=True, players_too=True)]},
    "Vexing Radgull": {"0e9fd9": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}},
        if_({"at_least": [RAD, 1]}, "proliferate", other=[{"get_counters": {"who": "that_player", "kind": "rad", "count": 2}}]))]},
    "Zurgo, Thunder's Decree": {"41e8fa": [while_(
        every({"subtype": "Warrior"}, "token", YOURS), {"all": ["your_turn", {"during": ["end"]}]},
        {"add_ability": {"static": {"affects": "this", "gives": [{"rule": "cant_be_sacrificed"}]}}})]},
    "Cartographer's Hawk": {"e1e02b": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"return_to_hand": "this"},
        if_("done", {"may": {"do": [{"search": {"what": {"subtype": "Plains"}, "to": "battlefield", "tapped": True}}]}}),
        **{"while": {"at_least": [{"count": every(LAND, {"controlled_by": "that_player"})}, {"plus": [{"count": every(LAND, YOURS)}, 1]}]}})]},
    "Felisa, Fang of Silverquill": {"32fb8f": [when(
        {"dies": every(CREATURE, YOURS, {"not": "token"})},
        {"create_token": {"token": "2/1 white and black Inkling creature token with flying", "tapped": True, "count": {"counters_on": {"on": "that"}}}},
        **{"if": {"at_least": [{"counters_on": {"on": "that"}}, 1]}})]},
    "Grist, the Plague Swarm": {"7e72b7": [activated(
        [{"loyalty": 1}], {"create_token": {"token": "1/1 black and green Insect creature token"}},
        {"pick": {"from": "last", "all": True}}, {"mill": {"count": 2}},
        if_({"at_least": [{"count_sel": {"among": {"those": "last", "what": {"color": "B"}}}}, 1]},
            {"put_counters": {"on": "picked", "kind": "deathtouch"}}))]},
    "Triple Triad": {"240bf0": [when(
        {"step_begins": {"step": "upkeep"}}, {"exile": top(1, "each_player")},
        {"may_play": {"what": {"among": {"those": "last", "what": {"any_of": [
            {"owner": "you"},
            {"mana_value_at_most": {"plus": [{"mana_value_of": {"among": {"those": "last", "what": {"owner": "you"}}}}, -1]}}]}}}, "free": True}})]},
    "Pyre of Heroes": {"86abb2": [activated(
        [{"mana": "{2}"}, "tap", {"sacrifice": {"what": CREATURE}}],
        {"search": {"what": every(CREATURE, {"shares": {"what": "creature_type", "with": "paid"}}, {"mana_value_at_most": {"plus": [1, {"mana_value_of": "paid"}]}},
                                  {"mana_value_at_least": {"plus": [1, {"mana_value_of": "paid"}]}}), "to": "battlefield"}}, sorcery_speed=True)]},
    "Angelic Skirmisher": {"a7c4a0": [when(
        {"step_begins": {"step": "begin_combat", "whose": "any"}}, {"choose": {"what": {"word": ["first strike", "vigilance", "lifelink"]}}},
        *chosen_keywords(["first strike", "vigilance", "lifelink"], {"each": every(CREATURE, YOURS)}))]},
    "Magma Opus": {"d3d591": [activated(
        [{"mana": "{U/R}{U/R}"}, "discard_this"], "Create a Treasure token.", **{"from": "hand"})]},
    "Faramir, Prince of Ithilien": {"9a0feb": [when(
        {"step_begins": {"step": "end"}}, {"choose": {"what": {"player": "each_opponent"}}},
        {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "if": {"turn_of": "chosen_player"}, "do": [
            if_(did(attacks_player({"controlled_by": "chosen_player"}, "you")),
                {"create_token": {"token": "1/1 white Human Soldier creature token", "count": 3}}, other=[{"draw": {}}])]}})]},
    "Frodo, Adventurous Hobbit": {"94b628": [when(
        {"attacks": "this"}, {"the_ring_tempts": "you"},
        if_({"all": [{"matches": ["this", every("ring_bearer", YOURS)]}, {"at_least": [{"tally": {"of": "ring_temptations"}}, 2]}]}, {"draw": {}}),
        **{"if": {"at_least": [{"total_of": {"gains_life": "you"}}, 3]}})]},
    "Finneas, Ace Archer": {"4fb5a3": [when(
        {"attacks": "this"}, {"put_counters": {"on": {"each": every(CREATURE, YOURS, "other", {"any_of": ["token", {"subtype": "Rabbit"}]})}, "kind": "+1/+1"}},
        "If creatures you control have total power 10 or greater, draw a card.")]},
    "Wand of Orcus": {"796459": [when(
        {"any_of": [{"attacks": "host"}, {"blocks": "host"}]},
        modify({"together": ["that", {"each": every(ZOMBIE, YOURS)}]}, {"add_keyword": "deathtouch"}))]},
    "Paladin Class": {"d8a022": [{"change_cost": {"spells": "any", "who": "opponent", "by": 1, "if": "your_turn"}}]},
    "Theater of Horrors": {"725e76": [rules(
        {"may_play": {"from": "exile", "what": "exiled_with_this"}}, **{"if": {"all": ["your_turn", did({"loses_life": "opponent"})]}})]},
    "Ensnaring Bridge": {"f9aba0": [{"static": {
        "affects": every(CREATURE, {"power_at_least": {"plus": [{"hand_size_of": "you"}, 1]}}), "gives": [{"rule": "cant_attack"}]}}]},
    "Reflector Mage": {"e6a5d1": [when(
        {"enters": "this"}, {"choose": {"what": {"name_of": FIRST}}}, {"return_to_hand": FIRST},
        rules({"cant_cast": {"what": {"chosen": "name"}}}, who={"owner_of": FIRST}, until="your_next_turn"), targets=[permanent(CREATURE, THEIRS)])]},
    "Cut Down": {"d0b1b1": body({"destroy": FIRST}, targets=[permanent(
        CREATURE, {"where": {"at_least": [5, {"plus": [{"power_of": "whom"}, {"toughness_of": "whom"}]}]}})])},
    "Transit Mage": {"d02b66": [when(
        {"enters": "this"}, {"may": {"do": [{"search": {"what": every(ARTIFACT, {"mana_value_at_least": 4}, {"mana_value_at_most": 5}), "to": "hand"}}]}})]},
    "Progenitor's Icon": {"871290": [activated(["tap"], rules(
        {"may_play": {"flash": True, "what": {"chosen": "creature_type"}}}, until=TILL_CAST({"chosen": "creature_type"})))]},
    "Quicken": {"65bc84": body(rules({"may_play": {"flash": True, "what": SORCERY}}, until=TILL_CAST(SORCERY))), "38c218": body({"draw": {}})},
    "Sidar Kondo of Jamuraa": {"8f2781": [{"static": {
        "affects": every(CREATURE, THEIRS, {"not": {"any_of": [{"keyword": "flying"}, {"keyword": "reach"}]}}), "gives": [{"blocks_only": {"power_at_least": 3}}]}}]},
    "Sab-Sunen, Luxa Embodied": {
        "acea93": [while_("this", ODD_COUNTERS, {"rule": "cant_attack"}, {"rule": "cant_block"})],
        "a5a681": [when({"step_begins": {"step": "precombat_main"}}, {"put_counters": {"on": "this", "kind": "+1/+1"}}, if_(ODD_COUNTERS, {"draw": {"count": 2}}))]},
    "Doors of Durin": {"1dd1e8": [when(
        {"attack_with": {"at_least": 1}}, {"scry": 2},
        {"may": {"do": [
            {"reveal": top()},
            if_({"matches": ["last", CREATURE]},
                {"put_onto_battlefield": {"what": "last", "tapped": True, "attacking": True}},
                if_(controls("Dwarf"), modify("last", {"add_keyword": "trample"}, until="your_next_turn")),
                if_(controls("Elf"), modify("last", {"add_keyword": "hexproof"}, until="your_next_turn")))]}})]},
    "King Darien XLVIII": {
        "bbc15c": [activated([{"mana": "{3}{G}{W}"}], {"put_counters": {"on": "this", "kind": "+1/+1"}}, "Create a 1/1 white Soldier creature token.")],
        "6b9eed": [activated(["sacrifice_this"], "Creature tokens you control gain hexproof and indestructible until end of turn.")]},
    "Expand the Sphere": {"691d2a": body(
        {"pick": {"from": top(6), "what": LAND, "count": 2, "up_to": True}}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}},
        {"put_onto_battlefield": {"what": "picked", "tapped": True}},
        {"repeat": {"times": {"plus": [2, {"times": [-1, {"count_sel": {"among": {"those": "last", "what": "on_battlefield"}}}]}]}, "do": ["proliferate"]}})},
    "Zurzoth, Chaos Rider": {"1314b4": [when(
        attacks_player(every({"subtype": "Devil"}, YOURS), "any"), {"draw": {"who": {"together": ["you", "those_players"]}}},
        {"discard": {"who": {"together": ["you", "those_players"]}, "random": True}}, one_or_more=True, players_too=True)]},
    "Engulf the Shore": {"c7086f": body({"return_to_hand": {"each": every(CREATURE, {"toughness_at_most": {"count": every({"subtype": "Island"}, YOURS)}})}})},
    "Elspeth Resplendent": {"27d0fd": [activated(
        [{"loyalty": 1}], {"choose": {"what": {"word": ["flying", "first strike", "lifelink", "vigilance"]}}}, {"put_counters": {"on": FIRST, "kind": "+1/+1"}},
        *[if_({"chose": w}, {"put_counters": {"on": FIRST, "kind": w.replace(" ", "_")}}) for w in ("flying", "first strike", "lifelink", "vigilance")],
        targets=[permanent(CREATURE, min=0)])]},
    "Multiclass Baldric": {"f530a9": [
        while_("host", controls(who), {"add_keyword": k})
        for who, k in (("Cleric", "lifelink"), ("Rogue", "deathtouch"), ("Warrior", "haste"), ("Wizard", "flying"))]},
    "Prismari Charm": {"8ee5c8": {"modes": [
        {"effects": [{"surveil": 2}, {"draw": {}}]},
        {"effects": [{"damage": {"amount": 1, "to": FIRST}}], "targets": [target("any_target", max=2)]},
        {"effects": [{"return_to_hand": FIRST}], "targets": [permanent({"not": LAND})]}]}},
    "Surge to Victory": {"adca45": body(
        {"exile": FIRST}, modify({"each": every(CREATURE, YOURS)}, {"add_pt": [{"mana_value_of": "last"}, 0]}),
        {"later": {"when": {"deals_damage": {"source": every(CREATURE, YOURS), "to": "player", "combat_only": True}}, "every": True, "until": "end_of_turn", "do": [
            {"copy_cards": {"what": "last"}}, {"cast": {"what": "last"}}]}},
        targets=[grave(INSTANT_OR_SORCERY)])},
    "Tend the Pests": {"3c7af0": body({"create_token": {
        "token": "1/1 black and green Pest creature token with \"When ~ dies, you gain 1 life.\"", "count": {"power_of": "paid"}}})},
    "Arwen, Mortal Queen": {"332bad": [activated(
        [{"mana": "{1}"}, {"remove_counters": {"kind": "indestructible", "count": 1}}], modify(FIRST, {"add_keyword": "indestructible"}),
        *[{"put_counters": {"on": on, "kind": k}} for on in (FIRST, "this") for k in ("+1/+1", "lifelink")],
        targets=[permanent(CREATURE, another=True)])]},
    "Esper Terra": {
        "bf8fc2": [when(
            {"chapter": [1, 2, 3]}, {"create_copy": {"of": FIRST}}, modify("last", {"add_keyword": "haste"}, until="forever"),
            if_({"matches": ["last", {"subtype": "Saga"}]},
                {"choose": {"what": {"number": [0, 3]}}}, {"put_counters": {"on": "last", "kind": "lore", "count": "chosen_number"}}),
            {"later": {"when": {"step_begins": {"step": "end"}}, "do": [{"sacrifice_objects": "last"}]}},
            targets=[permanent(ENCHANTMENT, YOURS, {"not": {"supertype": "legendary"}})])],
        "8b6dba": [when({"chapter": [4]}, {"add_mana": {"mana": ["{W}{W}{U}{U}{B}{B}{R}{R}{G}{G}"]}}, {"exile": "this"}, {"put_onto_battlefield": {"what": "last"}})]},
    "Doomsday": {"4d7ab0": body(
        {"pick": {"from": {"together": [cards("library"), cards("graveyard")]}, "count": 5, "search": True}}, {"exile": "rest"},
        {"put_on_library": {"what": "picked"}}, {"lose_life": {"amount": {"half": {"of": YOUR_LIFE, "rounded_up": True}}}})},
    "Nicol Bolas, God-Pharaoh": {"80de4c": [activated(
        [{"loyalty": -4}], {"damage": {"amount": 7, "to": FIRST}},
        targets=[target({"any_of": [{"player": "opponent"}, {"permanent": every({"any_of": [CREATURE, {"type": "planeswalker"}]}, THEIRS)}]})])]},
    "Agility Bobblehead": {"0f52d0": [activated(
        [{"mana": "{3}"}, "tap"], modify(FIRST, {"add_keyword": "haste"}, {"blocked_only_by": {"keyword": "haste"}}),
        targets=[permanent(CREATURE, YOURS, min=0, max=BOBBLEHEADS)])]},
    "Evercoat Ursine": {"06d075": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"cast": {"what": WITH_THIS, "play": True, "count": 1}},
        **{"if": {"at_least": [{"count_sel": WITH_THIS}, 1]}})]},
    "Prophet of the Scarab": {"0f5e47": [when({"enters": "this"}, {"draw": {"count": {"if": {
        "is": {"at_least": [{"count": every(ZOMBIE, YOURS)}, {"count_sel": cards("graveyard", ZOMBIE)}]},
        "then": {"count": every(ZOMBIE, YOURS)}, "else": {"count_sel": cards("graveyard", ZOMBIE)}}}}})]},
    "Elenda, Saint of Dusk": {"fe018e": [
        while_("this", {"at_least": [YOUR_LIFE, {"plus": ["starting_life", 1]}]}, {"add_pt": [1, 1]}, {"add_keyword": "menace"}),
        while_("this", {"at_least": [YOUR_LIFE, {"plus": ["starting_life", 10]}]}, {"add_pt": [5, 5]})]},
    "Cache Grab": {"2b5b96": body(
        {"mill": {"count": 4}}, {"pick": {"from": "last", "what": PERMANENT_CARD, "up_to": True}}, {"return_to_hand": "picked"},
        if_({"any_of": [controls("Squirrel"), {"at_least": [{"count_sel": {"among": {"those": "picked", "what": {"subtype": "Squirrel"}}}}, 1]}]},
            "Create a Food token."))},
    "Death's Presence": {"c9cb5f": [when(
        {"dies": every(CREATURE, YOURS)}, {"put_counters": {"on": FIRST, "kind": "+1/+1", "count": {"power_of": "that"}}}, targets=[permanent(CREATURE, YOURS)])]},
    "Kotis, the Fangkeeper": {"9abfa7": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"exile": top("that_much", "that_player")},
        {"cast": {"what": "last", "spell": {"mana_value_at_most": "that_much"}}})]},
    "Angelic Arbiter": {
        "42a100": [rules({"attacks_with_at_most": 0}, who=players(happened_to({"casts_spell": {"who": "any"}}), "each_opponent"))],
        "4ba5f8": [rules({"cant_cast": {}}, who=players(happened_to({"attack_with": {"who": "any", "at_least": 1}}), "each_opponent"))]},
    "Oft-Nabbed Goat": {"411868": [when(
        {"dies": "this"}, {"draw": {"who": {"owner_of": "this"}, "count": {"counters_on": {"on": "this", "kind": "-1/-1"}}}},
        {"lose_life": {"who": {"except": ["each_player", {"owner_of": "this"}]}, "amount": {"counters_on": {"on": "this", "kind": "-1/-1"}}}},
        **{"if": {"at_least": [{"counters_on": {"on": "this", "kind": "-1/-1"}}, 1]}})]},
    "Maralen, Fae Ascendant": {"630c23": [rules({"may_play": {
        "from": "exile", "anyones": True, "free": True, "once": True, "what": every(
            "exiled_with_this", {"not": LAND}, {"this_turn": {"moves": {"what": "any", "to": "exile"}}},
            {"mana_value_at_most": {"count": every({"any_of": [{"subtype": "Elf"}, {"subtype": "Faerie"}]}, YOURS)}})}})]},
    "Champions of Minas Tirith": {"f9bdbc": [when(
        {"step_begins": {"step": "begin_combat", "whose": "opponent"}},
        {"pay": {"who": "that_player", "cost": "{1}", "times": {"hand_size_of": "that_player"}, "else": [
            rules({"cant_be_attacked": {"by": {"controlled_by": "that_player"}}}, until="end_of_combat")]}},
        **{"if": {"has_title": {"title": "monarch"}}})]},
    "Bounty Board": {"cfd49e": [when(
        {"dies": every(CREATURE, {"has_counter": "bounty"})},
        *[{effect: {"who": {"except": ["each_player", {"controller_of": "that"}]}, **n}} for effect, n in (("draw", {}), ("gain_life", {"amount": 2}))])]},
    "March of Progress": {
        "cc48e6": body({"create_copy": {"of": FIRST}}, targets=[permanent(ARTIFACT, CREATURE, YOURS)]),
        "8b87ae": [{"card": {"ways": [{"name": "overload", "cost": "{6}{U}", "spell": body({"create_copy": {"of": {"each": every(ARTIFACT, CREATURE, YOURS)}}})}]}}]},
    "Calix, Destiny's Hand": {"2eec17": [activated(
        [{"loyalty": -3}], if_({"at_least": [{"count_sel": SECOND}, 1]}, {"exile_until": {"what": FIRST, "until": {"leaves": {"is": SECOND}}}}),
        targets=[permanent({"any_of": [CREATURE, ENCHANTMENT]}, {"not": YOURS}), permanent(ENCHANTMENT, YOURS)])]},
    "The Master, Transcendent": {"a014bf": [activated(
        ["tap"], {"put_onto_battlefield": {"what": FIRST, "yours": True, "gives": [{"set_colors": ["G"]}, {"set_creature_types": ["Mutant"]}, {"set_pt": [3, 3]}]}},
        targets=[target({"card_in": {"zone": "graveyard", "filter": every(CREATURE, {"this_turn": {"mills": {"who": "any", "what": "any"}}})}})])]},
    "Orvar, the All-Form": {"37c7c3": [when(
        {"casts_spell": {"who": "you", "what": INSTANT_OR_SORCERY}},
        {"pick": {"from": {"among": {"those": {"targets_of": "that"}, "what": every("on_battlefield", YOURS, "other")}}}}, {"create_copy": {"of": "last"}},
        **{"if": {"at_least": [{"count_sel": {"among": {"those": {"targets_of": "that"}, "what": every("on_battlefield", YOURS, "other")}}}, 1]}})]},
    "Mariposa Military Base": {"12c3bf": [{"as_enters": [{"may": {"do": [{"enter": {"tapped": True}}, {"get_counters": {"kind": "rad", "count": 2}}]}}]}]},
    "Dream Harvest": {"0e2cce": body(
        {"for_each": {"of": "each_opponent", "do": [
            {"dig_until": {"who": "that_player", "until": "any", "count": 5, "by_mana_value": True, "exile": True}},
            {"may_play": {"what": "dug", "free": True, "only_cast": True}}]}})},
    "Greymond, Avacyn's Stalwart": {
        "44da63": [{"as_enters": [{"choose": {"what": {"word": ["first strike", "vigilance", "lifelink"]}, "count": 2}}]}],
        "febba3": [while_(every({"subtype": "Human"}, YOURS), {"chose": w}, {"add_keyword": w.replace(" ", "_")}) for w in ("first strike", "vigilance", "lifelink")]},
    "Star Athlete": {"79bb6d": [when(
        {"attacks": "this"}, {"may": {"who": {"controller_of": FIRST}, "do": [{"controller_sacrifices": FIRST}], "otherwise": [
            {"damage": {"amount": 5, "to": {"controller_of": FIRST}}}]}},
        targets=[permanent({"not": LAND}, min=0)])]},
    "Vial Smasher the Fierce": {"fd42c4": [when(
        {"casts_spell": {"who": "you"}}, {"choose": {"what": {"player": "each_opponent"}, "random": True}},
        {"pick": {"from": {"each": every({"type": "planeswalker"}, {"controlled_by": "chosen_player"})}, "up_to": True}},
        if_({"at_least": [{"count_sel": "picked"}, 1]}, {"damage": {"amount": {"mana_value_of": "that"}, "to": "picked"}},
            other=[{"damage": {"amount": {"mana_value_of": "that"}, "to": "chosen_player"}}]), nth=1)]},
    "Serra the Benevolent": {"438a4e": [activated([{"loyalty": -6}], {"emblem": {
        "abilities": [rules("survive_damage", **{"if": have(CREATURE)})],
        "text": "While you control a creature, damage leaves you with 1 life or more."}})]},
    "Fateful Absence": {"6122fe": body(
        {"destroy": FIRST}, {"create_token": {"token": "Clue", "who": {"controller_of": FIRST}}}, targets=[permanent(CREATURE_OR_WALKER)])},
    "Declaration in Stone": {"01f724": body(
        {"exile": {"together": [FIRST, {"each": every(
            CREATURE, {"controlled_by": {"controller_of": FIRST}}, {"shares": {"what": "name", "with": FIRST}})}]}},
        {"create_token": {"token": "Clue", "who": {"controller_of": FIRST}, "count": {
            "count_sel": {"among": {"those": "moved", "what": every(CREATURE, {"not": "token"})}}}}}, targets=[permanent(CREATURE)])},
    "Unwanted Remake": {"d1218a": body({"destroy": FIRST}, as_({"controller_of": FIRST}, "manifest_dread"), targets=[permanent(CREATURE)])},
    "Fear of Impostors": {"0a624a": [when(
        {"enters": "this"}, {"counter": FIRST}, as_({"controller_of": FIRST}, "manifest_dread"), targets=[target({"spell": "any"})])]},
    "Unidentified Hovership": {"eb45cf": [when({"leaves": "this"}, as_({"owner_of": WITH_THIS}, "manifest_dread"))]},
    "Excise the Imperfect": {"79ef2a": body(
        {"exile": FIRST}, as_({"controller_of": FIRST}, {"create_token": {"token": "Incubator"}},
                              {"put_counters": {"on": "last", "kind": "+1/+1", "count": {"mana_value_of": FIRST}}}),
        targets=[permanent({"not": LAND})])},
    "Zoyowa's Justice": {"0c0052": body(
        {"shuffle_into_library": FIRST}, as_({"owner_of": FIRST}, {"action": {"discover": {"mana_value_of": FIRST}}}),
        targets=[permanent({"any_of": [ARTIFACT, CREATURE]}, {"mana_value_at_least": 1})])},
    "Unexplained Absence": {"042b2a": body(
        {"exile": FIRST}, {"for_each": {"of": "moved", "do": [
            {"manifest": {"what": top(1, {"controller_of": "that"}), "who": {"controller_of": "that"}, "cloak": True}}]}},
        targets=[permanent({"not": LAND}, min=0, max={"count_sel": "each_player"}, limit={"different": "controller"})])},
    "Chain Lightning": {"5e1dfd": body(
        {"damage": {"amount": 3, "to": FIRST}},
        {"pay": {"who": {"together": [FIRST, {"controller_of": FIRST}]}, "cost": "{R}{R}", "then": [
            {"may": {"who": "that_player", "do": [{"copy_spell": {"who": "that_player", "what": "this", "new_targets": True}}]}}]}},
        targets=[target("any_target")])},
    "Cemetery Prowler": {"3bfe76": [{"change_cost": {
        "spells": {"type": t}, "by": -1, "if": {"at_least": [{"count_sel": cards("exile", every("exiled_with_this", {"type": t}), who="each_player")}, 1]}}}
        for t in ("artifact", "battle", "creature", "enchantment", "instant", "kindred", "planeswalker", "sorcery")]},
    "Roar of Resistance": {"6de204": [when(
        {"attack_with": {"who": "any", "at_least": 1}},
        {"pay": {"cost": "{1}{R}", "then": [modify({"each": every(CREATURE, {"attacking_near": "each_opponent"})}, {"add_pt": [2, 0]})]}})]},
    "Crypt Rats": {"91bba5": [activated(
        [{"mana": "{X}"}, {"x_of": ["B"]}], {"damage": {"amount": "x", "to": {"together": [{"each": CREATURE}, "each_player"]}}})]},
    "Soldevi Adnate": {"3e8dd8": [activated(
        ["tap", {"sacrifice": {"what": every(CREATURE, {"any_of": [{"color": "B"}, ARTIFACT]})}}],
        {"add_mana": {"mana": ["{B}"], "times": {"mana_value_of": "paid"}}})]},
    "Dune Chanter": {"9c8eb1": [
        {"static": {"affects": every(LAND, YOURS), "gives": [{"add_subtype": "Desert"}]}},
        {"static": {"in": ["hand", "library", "graveyard", "exile", "command", "stack"], "affects": every(LAND, {"owner": "you"}), "gives": [{"add_subtype": "Desert"}]}}]},
    "Sarkhan the Masterless": {"a3a3c0": [when(
        {"attacks_player": {"what": CREATURE, "whom": "you", "planeswalkers": True}},
        {"damage": {"amount": 1, "from": {"each": every({"subtype": "Dragon"}, YOURS)}, "each": True, "to": "that"}})]},
    "Disorder in the Court": {"6e11dc": body(
        {"exile": FIRST}, {"later": {"when": NEXT_END, "do": [{"put_onto_battlefield": {"what": "last", "tapped": True}}]}},
        {"create_token": {"token": "Clue", "count": "x"}}, targets=[permanent(CREATURE, min="x", max="x")])},
    "Loyal Inventor": {"14ccb9": [when({"enters": "this"}, {"may": {"do": [if_(
        controls("Assassin"), {"search": {"what": ARTIFACT, "to": "hand"}}, other=[{"search": {"what": ARTIFACT, "to": "library"}}])]}})]},
    "Radiant Destiny": {"f1e29b": [
        {"static": {"affects": every(CREATURE, YOURS, {"chosen": "creature_type"}), "gives": [{"add_pt": [1, 1]}]}},
        while_(every(CREATURE, YOURS, {"chosen": "creature_type"}), {"has_title": {"title": "citys_blessing"}}, {"add_keyword": "vigilance"})]},
    "Finale of Promise": {"c41a53": body(
        {"cast": {"what": BOTH, "exile_after": True}},
        if_({"at_least": ["x", 10]}, {"copy_spell": {"what": "last", "count": 2, "new_targets": True}}),
        targets=[grave({"type": t}, {"mana_value_at_most": "x"}, min=0) for t in ("instant", "sorcery")])},
    "The Seedcore": {"75a087": [activated(
        ["tap"], modify(FIRST, {"add_pt": [2, 1]}), targets=[permanent(CREATURE, size(1, 1))],
        **{"if": {"any_player": ["each_opponent", {"at_least": [{"poison_of": "that_player"}, 3]}]}})]},
    "Sword of the Meek": {"0e9c21": [when(
        {"enters": every(CREATURE, YOURS, size(1, 1))}, {"may": {"do": [{"put_onto_battlefield": {"what": "this"}}, {"attach": {"what": "last", "to": "that"}}]}},
        **{"from": "graveyard"})]},
    "Getaway Glamer": {"dd1dec": {"modes": [
        {"cost": "{1}", "targets": [permanent(CREATURE, {"not": "token"})], "effects": [{"exile": FIRST}, BACK_LATER]},
        {"cost": "{2}", "targets": [permanent(CREATURE)], "effects": [
            if_({"not": {"at_least": [{"count": every(CREATURE, {"power_at_least": {"plus": [{"power_of": FIRST}, 1]}})}, 1]}}, {"destroy": FIRST})]}],
        "choose": 2, "at_least": 1}},
    "Make Your Move": {"380859": body({"destroy": FIRST}, targets=[permanent(BIG_OR_THING)])},
    "Exorcise": {"33044e": body({"exile": FIRST}, targets=[permanent(BIG_OR_THING)])},
    "Endurance Bobblehead": {"ec2408": [activated(
        [{"mana": "{3}"}, "tap"], modify(FIRST, {"add_pt": [1, 0]}, {"add_keyword": "indestructible"}),
        targets=[permanent(CREATURE, YOURS, min=0, max=BOBBLEHEADS)], sorcery_speed=True)]},
    "Rielle, the Everwise": {"f1fda5": [when({"discards": "you"}, {"draw": {"count": "that_much"}}, one_or_more=True, nth=1)]},
    "World War Hulk": {"d426dd": [when(
        {"chapter": [1]}, rules({"may_play": {"free": True, "what": RED_OR_GREEN}}, until=TILL_CAST(RED_OR_GREEN)))]},
    "Grimgrin, Corpse-Born": {"78a9b7": [activated(
        [{"sacrifice": {"what": every(CREATURE, "other")}}], {"untap": "this"}, {"put_counters": {"on": "this", "kind": "+1/+1"}})]},
    "Hex Parasite": {"ed99fb": [activated(
        [{"mana": "{X}{B/P}"}], {"remove_counters": {"from": FIRST, "count": "x", "up_to": True}},
        modify("this", {"add_pt": ["counters_removed", 0]}), targets=[permanent("any")])]},
    "Mind Grind": {"5e75f6": {"card": {"additional_costs": ["nonzero_x"]}, **body({"for_each": {"of": "each_opponent", "do": [
        {"dig_until": {"who": "that_player", "until": LAND, "count": "x"}}, {"put_into_graveyard": "dug"}]}})}},
    "Auntie Ool, Cursewretch": {"be6a16": [when(
        {"gets_counters": {"what": CREATURE, "kind": "-1/-1"}},
        if_({"matches": ["that", YOURS]}, {"draw": {}}, other=[{"lose_life": {"who": {"controller_of": "that"}, "amount": 1}}]))]},
    "Gemcutter Buccaneer": {"21a0e5": [{"static": {"affects": every({"subtype": "Treasure"}, YOURS), "gives": [
        {"add_subtype": "Equipment"}, {"add_ability": {"static": {"affects": "host", "gives": [{"add_pt": [2, 0]}]}}},
        {"add_ability": activated([{"mana": "{1}"}], {"attach": {"what": "this", "to": FIRST}}, called="equip", sorcery_speed=True,
                                  targets=[permanent({"subtype": "Pirate"}, CREATURE, YOURS)])},
        {"add_keyword": {"equip": "{3}"}}]}}]},
    "Acererak the Archlich": {
        "1d21db": [when({"enters": "this"}, {"return_to_hand": "this"}, {"venture": {}}, **{"if": {"not": {"completed_dungeon": "Tomb of Annihilation"}}})],
        "6fb277": [when({"attacks": "this"}, {"may": {"who": "each_opponent", "do": [{"sacrifice": {"who": "that_player", "what": CREATURE}}], "otherwise": [
            {"create_token": {"token": "2/2 black Zombie creature token"}}]}})]},
    "Will, Scion of Peace": {"3fc98b": [activated(["tap"], rules({"change_cost": {
        "spells": {"any_of": [{"color": "W"}, {"color": "U"}]}, "by": {"times": [-1, {"total_of": {"gains_life": "you"}}]}}}), sorcery_speed=True)]},
    "Shriekwood Devourer": {"08d980": [when(
        {"attack_with": {"at_least": 1}},
        {"pick": {"from": {"each": LAND}, "count": {"greatest": {"of": "those", "what": "power"}}, "up_to": True}}, {"untap": "picked"})]},
    "Wheel and Deal": {
        "5d0e5f": body({"discard": {"who": FIRST, "count": {"hand_size_of": "whom"}}}, {"draw": {"who": FIRST, "count": 7}},
                       targets=[target({"player": "opponent"}, min=0, max=99)]),
        "38c218": body({"draw": {}})},
    "Owlbear Cub": {"ad4568": [when(
        attacks_player("this", "any"), {"pick": {"from": top(8), "what": CREATURE, "up_to": True}}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}},
        {"put_onto_battlefield": {"what": "picked", "tapped": True, "attacking": {"player": "that_player"}}},
        **{"while": {"at_least": [{"count": every(LAND, {"controlled_by": "that_player"})}, 8]}})]},
    "Winnowing": {"33fa20": body(
        {"pick": {"from": {"each": CREATURE}, "count": {"count_sel": "each_player"}, "limit": {"different": "controller"}}},
        {"controller_sacrifices": {"each": every(CREATURE, {"not": {"is": "picked"}}, {"not": {"where": {"matches": ["whom", {
            "shares": {"what": "creature_type", "with": {"among": {"those": "picked", "what": {"controlled_by": {"controller_of": "whom"}}}}}}]}}})}})},
    "Vren, the Relentless": {"87f97e": [when(NEXT_END, {"create_token": {
        "token": "1/1 black Rat creature token with \"~ gets +1/+1 for each other Rat you control.\"",
        "count": {"happened": {"moves": {"what": every(CREATURE, THEIRS), "from": "battlefield", "to": "exile"}}}}})]},
    "Dawn-Blessed Pennant": {
        "95a7d1": [{"as_enters": [{"choose": {"what": {"creature_types": ["Elemental", "Elf", "Faerie", "Giant", "Goblin", "Kithkin", "Merfolk", "Treefolk"]}}}]}],
        "5279ad": [when({"enters": every(YOURS, {"chosen": "creature_type"})}, {"gain_life": {"amount": 1}})],
        "737b63": [activated([{"mana": "{2}"}, "tap", "sacrifice_this"], {"return_to_hand": FIRST}, targets=[grave({"chosen": "creature_type"})])]},
    "Campfire": {"1cb26d": [activated(
        [{"mana": "{2}"}, "tap", "exile_this"],
        {"return_to_hand": {"among": {"those": "your_commanders", "what": {"any_of": [{"in_zone": "command"}, {"in_zone": "graveyard"}]}}}},
        {"shuffle_into_library": cards("graveyard")})]},
    "Oloro, Ageless Ascetic": {"4d0784": [{"in": {"zone": "command", "ability": when({"step_begins": {"step": "upkeep"}}, {"gain_life": {"amount": 2}})}}]},
    "Counterflux": {"edf78b": [{"card": {"ways": [{"name": "overload", "cost": "{1}{U}{U}{R}", "spell": body(
        {"counter": {"on_stack": {"spell": {"not": YOURS}}}})}]}}]},
    "Glen Elendra's Answer": {"01b8f8": body(
        {"counter": {"on_stack": {"any_of": [{"spell": THEIRS}, {"ability": THEIRS}]}}},
        {"create_token": {"token": "1/1 blue and black Faerie creature token with flying", "count": {"count_sel": "moved"}}})},
    "Kadena's Silencer": {"f4908e": [when({"turned_face_up": "this"}, {"counter": {"on_stack": {"ability": THEIRS}}})]},
    "Whirlwind Denial": {"b6fd27": body({"for_each": {"of": {"on_stack": {"any_of": [{"spell": THEIRS}, {"ability": THEIRS}]}}, "do": [
        {"counter_unless_pays": {"what": "that", "cost": "{4}"}}]}})},
    "Reverse the Polarity": {"b2ddba": {"modes": [
        body({"counter": {"on_stack": {"spell": "any"}}}), body(modify({"each": CREATURE}, "switch_pt")),
        body(modify({"each": CREATURE}, {"rule": "cant_be_blocked"}))]}},
    "Elvish Mariner": {"33ccf1": [when({"scries": "you"}, {"tap": FIRST}, targets=[permanent({"not": LAND}, min=0, max="that_much")])]},
    "Elrond, Master of Healing": {
        "97c100": [when({"scries": "you"}, {"put_counters": {"on": FIRST, "kind": "+1/+1"}}, targets=[permanent(CREATURE, min=0, max="that_much")])],
        "6d6403": [when({"becomes_target": {"what": every(CREATURE, YOURS, {"has_counter": "+1/+1"}), "by": "opponent"}}, {"may": {"do": [{"draw": {}}]}})]},
    "Karn, Living Legacy": {"343975": [activated([{"loyalty": -1}], {"pay": {"cost": [{"mana": "{X}"}], "then": [
        {"pick": {"from": top("x")}}, {"return_to_hand": "picked"}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}}]}})]},
    "Najeela, the Blade-Blossom": {"8bf6a9": [when({"attacks": {"subtype": "Warrior"}}, {"may": {"do": [{"create_token": {
        "token": "1/1 white Warrior creature token", "who": {"controller_of": "that"}, "tapped": True, "attacking": True}}]}})]},
    "Niv-Mizzet, Ghost Counsel": {"68f1c7": [when({"gains_life": "you"}, {"pay": {"cost": [{"pay_life": "that_much"}], "then": [{"draw": {"count": "that_much"}}]}})]},
    "Raul, Trouble Shooter": {"ec1f78": [rules({"may_play": {
        "from": "graveyard", "what": every({"not": LAND}, {"this_turn": {"mills": {"who": "any"}}}), "once": True}}, **{"if": "your_turn"})]},
    "Lantern of Insight": {"844c94": [rules({"sees_top_card": {"everyone": True}}, who="each_player")]},
    "Liesa, Shroud of Dusk": {"400665": [{"change_cost": {
        "spells": "this", "from": ["command"], "by": {"times": [-2, {"command_zone_casts": "this"}]}}},
        {"change_cost": {"spells": "this", "from": ["command"], "plus": [{"pay_life": {"times": [2, {"command_zone_casts": "this"}]}}]}}]},
    "Thieving Amalgam": {"3748db": [when({"step_begins": {"step": "upkeep", "whose": "opponent"}}, {"manifest": {"what": top(1, "that_player")}})]},
    "Radiant Lotus": {"6acef5": [activated(
        ["tap", {"sacrifice": {"what": ARTIFACT, "count": "x"}}, "nonzero_x"], {"choose": {"what": "color"}},
        {"add_mana": {"who": FIRST, "of": "chosen", "times": {"times": [3, "x"]}}}, targets=[target({"player": "any"})])]},
    "Spear of Heliod": {"4ff19d": [activated([{"mana": "{1}{W}{W}"}, "tap"], {"destroy": FIRST}, targets=[
        permanent(CREATURE, {"this_turn": {"deals_damage": {"source": "any", "to": "you"}}})])]},
    "Copycrook": {"6579d8": [{"enters_as_copy": {"of": CREATURE, "except": [{"add_ability": when({"attacks": "this"}, {"action": {"connive": {"what": "this"}}})}]}}]},
    "Kaya the Inexorable": {"ce0a2c": [activated([{"loyalty": -7}], {"emblem": {"text": "At your upkeep, you may cast a legendary spell from your hand, your graveyard or your cards in exile for free.",
        "abilities": [when({"step_begins": {"step": "upkeep"}}, {"cast": {"free": True, "count": 1, "what": {"together": [
            cards("hand", {"supertype": "legendary"}), cards("graveyard", {"supertype": "legendary"}), cards("exile", {"supertype": "legendary"})]}}})]}})]},
    "Shelob, Dread Weaver": {
        "8512a8": [activated([{"mana": "{2}{B}"}, {"put": {"what": every(CREATURE, "exiled_with_this"), "from": "exile", "to": "graveyard", "anyones": True}}],
                             {"put_counters": {"on": "this", "kind": "+1/+1", "count": 2}}, {"draw": {}})],
        "988d1f": [activated([{"mana": "{X}{1}{B}"}], {"put_onto_battlefield": {"what": FIRST, "tapped": True, "yours": True}},
                             targets=[target({"card_in": {"zone": "exile", "filter": every(CREATURE, "exiled_with_this", MANA_VALUE_X)}})])]},
    "Sarkhan's Unsealing": {"a12876": [when(
        {"casts_spell": {"who": "you", "what": every(CREATURE, {"power_at_least": 4}, {"power_at_most": 6})}},
        {"damage": {"amount": 4, "to": FIRST}}, targets=[target("any_target")])]},
    "Chandra, Legacy of Fire": {"c83584": [activated(
        [{"loyalty": 0}], {"pick": {"from": {"each": every(YOURS, {"has_counter": "loyalty"})}, "count": 99, "up_to": True}},
        {"remove_counters": {"from": "picked", "kind": "loyalty", "count": 1}}, {"exile": top({"count_sel": "picked"})}, rules({"may_play": {"what": {"is": "last"}, "from": "exile"}}))]},
    "Vexing Shusher": {"49ea14": [activated([{"mana": "{R/G}"}], modify(FIRST, {"rule": "cant_be_countered"}), targets=[target({"spell": "any"})])]},
    "Mindblade Render": {"9cd33c": [when({"deals_damage": {"source": {"subtype": "Warrior"}, "to": "opponent", "combat_only": True}},
                                         {"draw": {}}, {"lose_life": {"amount": 1}}, one_or_more=True, players_too=True)]},
    "The Mycotyrant": {
        "b89530": [{"static": {"affects": "this", "gives": [{"define_pt": [FUNGI, FUNGI]}]}}],
        "760638": [when({"step_begins": {"step": "end"}}, {"create_token": {"token": "1/1 black Fungus creature token with \"~ can't block.\"", "count": {
            "happened": {"moves": {"what": every(PERMANENT_CARD, {"not": "token"}, {"owner": "you"}), "to": "graveyard"}}}}})]},
    "Nissa of Shadowed Boughs": {
        "d09632": [activated([{"loyalty": 1}], {"untap": FIRST}, {"may": {"do": [modify(
            FIRST, {"add_type": "creature"}, {"add_subtype": "Elemental"}, {"set_pt": [3, 3]}, {"add_keyword": "haste"}, {"add_keyword": "menace"})]}},
            targets=[permanent(LAND, YOURS)])],
        "a26d90": [activated([{"loyalty": -5}], {"pick": {
            "from": {"together": [cards("hand"), cards("graveyard")]}, "what": every(CREATURE, {"mana_value_at_most": {"count": every(LAND, YOURS)}}), "up_to": True}},
            {"put_onto_battlefield": {"what": "picked", "counters": [["+1/+1", 2]]}})]},
    "Michiko Konda, Truth Seeker": {"c5f105": [when({"deals_damage": {"source": THEIRS, "to": "you"}}, {"sacrifice": {"who": {"controller_of": "that"}, "what": "any"}})]},
    "Leonin Shikari": {"bc56dd": [rules({"activates_as_instant": {"called": "equip", "of": "any"}})]},
    "Guiltfeeder": {"19f214": [when({"unblocked": "this"}, {"lose_life": {"who": "that_player", "amount": {"count_sel": cards("graveyard", who="that_player")}}})]},
    "Kamiz, Obscura Oculus": {"a17816": [when(
        {"attack_with": {"at_least": 1}}, modify(FIRST, {"rule": "cant_be_blocked"}), {"action": {"connive": {"what": FIRST}}},
        {"pick": {"from": {"each": every(CREATURE, "attacking", {"not": {"is": FIRST}}, {"not": {"power_at_least": {"power_of": FIRST}}})}}},
        modify("picked", {"add_keyword": "double_strike"}), targets=[permanent(CREATURE, "attacking")])]},
    "Rat King, Verminister": {
        "4b0f2f": [when({"step_begins": {"step": "end"}}, {"create_token": {"token": "1/1 black Rat creature token"}}, {"put_counters": {"on": "this", "kind": "+1/+1"}},
                        **{"if": did({"moves": {"what": YOURS, "from": "battlefield"}})})],
        "cae5cf": [activated(["tap", {"sacrifice": {"what": {"subtype": "Rat"}, "count": 3}}], {"put_onto_battlefield": {"tapped": True, "what": {"together": [
            FIRST, cards("graveyard", {"shares": {"what": "name", "with": FIRST}})]}}}, targets=[grave(CREATURE)])]},
    "Exponential Growth": {"22277c": body({"repeat": {"times": "x", "do": [modify(FIRST, {"add_pt": [{"power_of": FIRST}, 0]})]}}, targets=[permanent(CREATURE)])},
    "Dack Fayden": {"d2abfd": [activated([{"loyalty": -6}], {"emblem": {"text": "When you cast a spell with a permanent as a target: gain control of these permanents.", "abilities": [when(
        {"casts_spell": {"who": "you", "what": {"targets": {"permanent": "any"}}}},
        modify({"among": {"those": {"targets_of": "that"}, "what": "on_battlefield"}}, "gain_control", until="forever"))]}})]},
    "Thassa's Intervention": {"3af460": {"modes": [
        body({"pick": {"from": top("x"), "count": 2, "up_to": True}}, {"return_to_hand": "picked"}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}}),
        body({"counter_unless_pays": {"what": FIRST, "cost": "{X}{X}"}}, targets=[target({"spell": "any"})])]}},
    "Necrogen Rotpriest": {"25df84": [when(
        {"deals_damage": {"source": every(CREATURE, YOURS, {"has_keyword": "toxic"}), "to": "player", "combat_only": True}},
        {"get_counters": {"who": "that_player", "kind": "poison", "count": 1}})]},
    "Havoc Eater": {"d37e2d": [when({"enters": "this"}, modify(FIRST, {"combat": "goaded"}, until="your_next_turn"), {"put_counters": {"on": "this", "kind": "+1/+1", "count": {"power_of": FIRST}}},
        targets=[permanent(CREATURE, THEIRS, min=0, max={"count_sel": "each_opponent"}, limit={"different": "controller"})])]},
    "Lily Bowen, Raging Grandma": {"97be80": [when({"step_begins": {"step": "upkeep"}}, if_(
        {"at_least": [16, {"power_of": "this"}]}, {"double_counters": {"on": "this", "kind": "+1/+1"}}, other=[
            {"remove_counters": {"from": "this", "kind": "+1/+1", "count": minus({"counters_on": {"on": "this", "kind": "+1/+1"}}, 1)}},
            {"gain_life": {"amount": "counters_removed"}}]))]},
    "Vendilion Clique": {"ca8c77": [when({"enters": "this"}, {"look_at": cards("hand", who=FIRST)}, {"pick": {"from": cards("hand", who=FIRST), "what": {"not": LAND}, "up_to": True}},
        if_({"at_least": [{"count_sel": "picked"}, 1]}, {"reveal": "picked"}, {"put_on_library": {"what": "picked", "bottom": True}}, {"draw": {"who": FIRST}}),
        targets=[target({"player": "any"})])]},
    "Slime Against Humanity": {"9e7bc4": body({"create_token": {"token": "0/0 green Ooze creature token with trample"}}, {"put_counters": {
        "on": "last", "kind": "+1/+1", "count": {"plus": [2, {"count_sel": {"together": [cards("exile", OOZES), cards("graveyard", OOZES)]}}]}}})},
    "Hourglass of the Lost": {"07c132": [activated(
        ["tap", {"remove_counters": {"kind": "time", "count": "x"}}, "exile_this"],
        {"put_onto_battlefield": {"what": cards("graveyard", every(PERMANENT_CARD, {"not": LAND}, MANA_VALUE_X))}}, sorcery_speed=True)]},
    "Ajani Unrelenting": {"847858": [activated([{"loyalty": -3}], {"damage": {"amount": 4, "to": {"each": every(CREATURE, {"not": every("token", YOURS)})}}})]},
    "Scion of the Ur-Dragon": {"0cfe0f": [activated(
        [{"mana": "{2}"}], {"pick": {"from": cards("library"), "what": every(PERMANENT_CARD, {"subtype": "Dragon"}), "up_to": True, "search": True}},
        {"put_into_graveyard": "picked"}, if_({"at_least": [IN_GRAVEYARD, 1]}, {"become_copy": {"what": "this", "of": "last", "until": "end_of_turn"}}), {"shuffle": "you"})]},
    "Chocobo Kick": {"29f00f": body({"if": {"is": "kicked", "then": [
        {"damage": {"amount": {"times": [2, {"power_of": FIRST}]}, "to": SECOND, "from": FIRST}}], "else": [
        {"damage": {"amount": {"power_of": FIRST}, "to": SECOND, "from": FIRST}}]}}, targets=[permanent(CREATURE, YOURS), permanent(CREATURE, THEIRS)])},
    "Reconstruct History": {
        "6694ce": body({"return_to_hand": {"together": [{"target": i} for i in range(5)]}},
                       targets=[grave({"type": t}, min=0) for t in ("artifact", "enchantment", "instant", "sorcery", "planeswalker")]),
        "3e5114": body({"exile": "this"})},
    "Combustion Man": {"252bc5": [when({"attacks": "this"}, {"may": {
        "who": {"controller_of": FIRST}, "do": [{"damage": {"amount": {"power_of": "this"}, "to": "that_player"}}], "otherwise": [{"destroy": FIRST}]}},
        targets=[permanent("any")])]},
    "Season of the Bold": {"d782ee": {"modes": [
        body({"create_token": {"token": "Treasure token", "tapped": True}}),
        {**body({"exile": top(2)}, rules({"may_play": {"what": {"is": "last"}, "from": "exile"}}, until="end_of_your_next_turn")), "worth": 2},
        {**body({"later": {"when": {"casts_spell": {"who": "you"}}, "every": True, "until": "end_of_your_next_turn",
                         "do": [{"damage": {"amount": 2, "to": FIRST}}], "targets": [permanent(CREATURE, min=0)]}}), "worth": 3}], "choose": 5, "at_least": 0, "repeat": True}},
    "Sewer Nemesis": {"b13b9b": [when({"casts_spell": {"who": "any", "what": {"controlled_by": "chosen_player"}}}, {"mill": {"who": "that_player", "count": 1}})]},
    "Katilda, Dawnhart Martyr": {
        "260c18": [{"static": {"affects": "this", "gives": [{"define_pt": [SPIRITS_OR_ENCHANTMENTS, SPIRITS_OR_ENCHANTMENTS]}]}}]},
    "Katilda's Rising Dawn": {
        "86ba3d": [{"static": {"affects": "host", "gives": [
            {"add_keyword": "flying"}, {"add_keyword": "lifelink"}, {"add_keyword": {"protection": {"subtype": "Vampire"}}},
            {"add_pt": [SPIRITS_OR_ENCHANTMENTS, SPIRITS_OR_ENCHANTMENTS]}]}}]},
    "Red Death, Shipwrecker": {"6d305d": [activated(
        ["tap"], modify(FIRST, {"combat": "goaded"}, until="your_next_turn"), {"draw": {"who": {"controller_of": FIRST}}}, {"add_mana": {"mana": ["{R}"]}},
        targets=[permanent(CREATURE, THEIRS)])]},
    "Varchild, Betrayer of Kjeldor": {"cffaaf": [{"static": {"affects": every({"subtype": "Survivor"}, THEIRS), "gives": [
        {"rule": "cant_block"}, {"combat": {"cant_attack": {"near": "you"}}}]}}]},
    "Tangled Colony": {"a9f02d": [when({"dies": "this"}, {"create_token": {
        "token": "1/1 black Rat creature token with \"~ can't block.\"", "count": {"total_of": {"is_dealt_damage": "this"}}}})]},
    "Battle for Bretagard": {"df885a": [{"triggered": {"when": {"chapter": [3]}, "do": body(
        {"pick": {"from": {"each": every({"any_of": [ARTIFACT, CREATURE]}, "token", YOURS)}, "count": 99, "up_to": True, "limit": {"different": "name"}}},
        {"create_copy": {"of": "picked"}})}}]},
    "Gerrard's Hourglass Pendant": {"68ef77": [activated([{"mana": "{4}"}, "tap", "exile_this"], {"put_onto_battlefield": {"tapped": True, "what": cards("graveyard", every(
        {"any_of": [ARTIFACT, CREATURE, ENCHANTMENT, LAND]}, {"this_turn": {"moves": {"what": "any", "from": "battlefield", "to": "graveyard"}}}))}})]},
    "Liliana, the Last Hope": {"b64270": [activated([{"loyalty": -7}], {"emblem": {"text": "At your end: create 2/2 black Zombies, two more than you control.", "abilities": [when(
        {"step_begins": {"step": "end"}}, {"create_token": {"token": "2/2 black Zombie creature token", "count": {"plus": [2, {"count": every(ZOMBIE, YOURS)}]}}})]}})]},
    "Discerning Financier": {"bdeecd": [activated(
        [{"mana": "{2}{W}"}], {"choose": {"what": {"player": "each_opponent"}}}, {"give_control": {"what": FIRST, "to": "chosen_player", "until": "forever"}}, {"draw": {}},
        targets=[permanent({"subtype": "Treasure"}, YOURS)])]},
    "Blood for Bones": {"5421e6": body(
        {"pick": {"from": cards("graveyard"), "what": CREATURE}}, {"put_onto_battlefield": {"what": "picked"}},
        {"pick": {"from": cards("graveyard"), "what": CREATURE}}, {"return_to_hand": "picked"})},
    "Yennett, Cryptic Sovereign": {"653313": [when(
        {"attacks": "this"}, {"reveal": top()}, {"cast": {"what": {"among": {"those": "last", "what": {"odd": "mana_value"}}}, "free": True}},
        if_({"not": {"at_least": [{"count_sel": "last"}, 1]}}, {"draw": {}}))]},
    "Altaïr Ibn-La'Ahad": {"75a937": [when(
        {"attacks": "this"}, {"exile": FIRST}, {"put_counters": {"on": "last", "kind": "memory"}},
        {"create_copy": {"of": cards("exile", every(CREATURE, {"has_counter": "memory"})), "tapped": True, "attacking": True}},
        {"later": {"when": {"step_begins": {"step": "end_combat", "whose": "any"}}, "do": [{"exile": "last"}]}}, targets=[grave(CREATURE, {"subtype": "Assassin"}, min=0)])]},
    "Shark Shredder, Killer Clone": {"428746": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}},
        {"put_onto_battlefield": {"what": FIRST, "yours": True, "tapped": True, "attacking": {"player": "that_player"}}},
        targets=[target({"card_in": {"zone": "graveyard", "filter": every(CREATURE, {"owned_by": "that_player"})}}, min=0)])]},
    "Coram, the Undertaker": {"caeaaf": [rules(
        {"may_play": {"from": "graveyard", "anyones": True, "once": True, "what": every(LAND, FROM_LIBRARY)}},
        {"may_play": {"from": "graveyard", "anyones": True, "once": True, "what": every({"not": LAND}, FROM_LIBRARY)}}, **{"if": "your_turn"})]},
    "Summoner's Grimoire": {"c11201": [{"static": {"affects": "host", "gives": [{"add_subtype": "Shaman"}, {"add_ability": when(
        {"attacks": "this"}, {"pick": {"from": cards("hand"), "what": CREATURE, "up_to": True}},
        if_({"matches": ["picked", ENCHANTMENT]}, {"put_onto_battlefield": {"what": "picked", "tapped": True, "attacking": True}},
            other=[{"put_onto_battlefield": {"what": "picked"}}]))}]}}]},
    "Sidequest: Catch a Fish": {"cf5d9c": [when(
        {"step_begins": {"step": "upkeep"}}, {"look_at": top()}, if_({"at_least": [{"count_sel": {"among": {"those": "last", "what": {"any_of": [ARTIFACT, CREATURE]}}}}, 1]}, {
            "may": {"do": [{"reveal": "last"}, {"return_to_hand": "last"}, {"create_token": {"token": "Food token"}}, {"transform": "this"}]}}))]},
    "Ebondeath, Dracolich": {"9a4809": [{"card": {"ways": [{"name": "from graveyard", "from": "graveyard", "if": did(
        {"dies": every(CREATURE, {"not": {"named": "Ebondeath, Dracolich"}})})}]}}]},
    "Abundant Harvest": {"3d31bb": body({"choose": {"what": {"word": ["land", "nonland"]}}}, {"if": {
        "is": {"chose": "land"}, "then": reveal_until(LAND), "else": reveal_until({"not": LAND})}})},
    "Needle Drop": {
        "509fd4": body({"damage": {"amount": 1, "to": FIRST}}, targets=[target({"any_of": [
            {"permanent": every({"any_of": [CREATURE, {"type": "planeswalker"}, {"type": "battle"}]}, {"this_turn": {"is_dealt_damage": "any"}})}, {"player_who": {"one_of": players(happened_to({"deals_damage": {"source": "any", "to": "player"}}))}}]})]),
        "38c218": body({"draw": {}})},
    "Blood on the Snow": {
        "ffa45c": {"modes": [body({"destroy": {"each": CREATURE}}, *SNOWY_RETURN), body({"destroy": {"each": {"type": "planeswalker"}}}, *SNOWY_RETURN)]},
        "670a7d": []},
    "Saffi Eriksdotter": {"5531ee": [activated(["sacrifice_this"], {"later": {
        "when": {"moves": {"what": every({"is": FIRST}, {"owner": "you"}), "from": "battlefield", "to": "graveyard"}}, "until": "end_of_turn",
        "do": [{"put_onto_battlefield": {"what": "that"}}]}}, targets=[permanent(CREATURE)])]},
    "Vraska the Unseen": {"9c4d4e": [activated([{"loyalty": 1}], {"later": {
        "when": {"is_dealt": {"what": "this", "by": CREATURE, "combat_only": True, "source": True}}, "until": "your_next_turn", "every": True, "do": [{"destroy": "that"}]}})]},
    "Demonic Embrace": {"6837bd": [{"card": {"ways": [{"name": "from graveyard", "from": "graveyard", "plus": [{"pay_life": 3}, {"discard": {}}]}]}}]},
    "Steal Enchantment": {"bb9cb7": [{"static": {"affects": "host", "gives": ["gain_control"]}}]},
    "Erebos's Intervention": {"d37380": {"modes": [
        body(modify(FIRST, {"add_pt": [{"times": [-1, "x"]}, {"times": [-1, "x"]}]}), {"gain_life": {"amount": "x"}}, targets=[permanent(CREATURE)]),
        body({"exile": FIRST}, targets=[target({"card_in": {"zone": "graveyard", "filter": "any"}}, min=0, max={"times": [2, "x"]})])]}},
    "Arcum Dagsson": {"277b2e": [activated(
        ["tap"], {"controller_sacrifices": FIRST}, as_({"controller_of": FIRST}, {"may": {"do": [
            {"search": {"what": every(ARTIFACT, {"not": CREATURE}), "to": "battlefield"}}]}}), targets=[permanent(ARTIFACT, CREATURE)])]},
    "Winged Hive Tyrant": {"ef75e3": [{"static": {"affects": every(CREATURE, YOURS, "other", "has_counters"), "gives": [
        {"add_keyword": "flying"}, {"add_keyword": "haste"}]}}]},
    "Cosmic Rebirth": {
        "6ecaea": body(if_({"matches": [FIRST, {"mana_value_at_most": 3}]}, {"may": {"do": [{"put_onto_battlefield": {"what": FIRST}}]}}),
                       {"return_to_hand": {"among": {"those": FIRST, "what": {"in_zone": "graveyard"}}}}, targets=[grave(PERMANENT_CARD)]),
        "e5fb6a": body({"gain_life": {"amount": 3}})},
    "Crawling Barrens": {"374af6": [activated(
        [{"mana": "{4}"}], {"put_counters": {"on": "this", "kind": "+1/+1", "count": 2}},
        {"may": {"do": [modify("this", {"add_type": "creature"}, {"add_subtype": "Elemental"}, {"set_pt": [0, 0]})]}})]},
    "Balan, Wandering Knight": {
        "9fd5f0": [while_("this", {"at_least": [{"count": every({"subtype": "Equipment"}, {"attached_to": "this"})}, 2]}, {"add_keyword": "double_strike"})],
        "20713f": [activated([{"mana": "{1}{W}"}], {"attach": {"what": {"each": every({"subtype": "Equipment"}, YOURS)}, "to": "this"}})]},
    "Caustic Bronco": {"706e73": [when(
        {"attacks": "this"}, {"reveal": top()}, {"return_to_hand": "last"}, if_(
            {"matches": ["this", {"marked": "saddled"}]}, {"lose_life": {"who": "each_opponent", "amount": {"mana_value_of": "last"}}},
            other=[{"lose_life": {"amount": {"mana_value_of": "last"}}}]))]},
    "Oversimplify": {"a47554": body({"exile": {"each": CREATURE}}, as_(
        "each_player", {"create_token": {"token": "0/0 green and blue Fractal creature token"}}, {"put_counters": {"on": "last", "kind": "+1/+1", "count": {
            "power_of": {"among": {"those": "moved", "what": {"controlled_by": "that_player"}}}}}}))},
    "Embodiment of Insight": {
        "9b3574": [{"static": {"affects": every(LAND, CREATURE, YOURS), "gives": [{"add_keyword": "vigilance"}]}}],
        "ac302f": [when({"enters": every(LAND, YOURS)}, {"may": {"do": [modify(
            FIRST, {"add_type": "creature"}, {"add_subtype": "Elemental"}, {"set_pt": [3, 3]}, {"add_keyword": "haste"})]}}, targets=[permanent(LAND, YOURS)])]},
    "Great Hall of the Biblioplex": {"725f1e": [activated([{"mana": "{5}"}], if_({"not": {"matches": ["this", CREATURE]}}, modify(
        "this", {"add_type": "creature"}, {"add_subtype": "Wizard"}, {"set_pt": [2, 4]},
        {"add_ability": when({"casts_spell": {"who": "you", "what": INSTANT_OR_SORCERY}}, modify("this", {"add_pt": [1, 0]}))}, until="forever")))]},
    "Henrika Domnathi": {"6a139d": [{"triggered": {"when": COMBAT, "do": {"unchosen": "ever", "modes": [
        body({"sacrifice": {"who": "each_player", "what": CREATURE}}), body({"draw": {}}, {"lose_life": {"amount": 1}}), body({"transform": "this"})]}}}]},
    "Henrika, Infernal Seer": {"2edb64": [activated([{"mana": "{1}{B}{B}"}], modify(
        {"each": every(CREATURE, YOURS, {"any_of": [{"keyword": "flying"}, {"keyword": "deathtouch"}, {"keyword": "lifelink"}]})}, {"add_pt": [1, 0]}))]},
    "Melek, Izzet Paragon": {"7f135c": [when(
        {"casts_spell": {"who": "you", "what": every(INSTANT_OR_SORCERY, {"cast_from": ["library"]})}}, {"copy_spell": {"what": "that", "new_targets": True}})]},
    "Ancient Cornucopia": {"d449e4": [when(
        {"casts_spell": {"who": "you", "what": {"not": "colorless"}}},
        {"may": {"do": [{"does": {"who": "you", "word": ONCE}}, {"gain_life": {"amount": {"kinds": {"of": "that", "what": "color"}}}}]}}, **NOT_YET)]},
    "Fear of Burning Alive": {"77d84c": [when(
        {"deals_damage": {"source": YOURS, "to": "opponent", "noncombat_only": True}}, {"damage": {"amount": "that_much", "to": FIRST}},
        targets=[permanent(CREATURE, {"controlled_by": "that_player"})], **{"if": {"at_least": [{"kinds": {"of": cards("graveyard"), "what": "card_type"}}, 4]}})]},
    "Aeve, Progenitor Ooze": {"fa88b1": [{"static": {"affects": every("this", "token"), "gives": [{"remove_supertype": "legendary"}]}}]},
    "Archangel Avacyn": {"74e5b3": [when(
        {"dies": every(CREATURE, {"not": {"subtype": "Angel"}}, YOURS)},
        {"later": {"when": {"step_begins": {"step": "upkeep", "whose": "any"}}, "do": [{"transform": "this"}]}})]},
    "Lost in the Maze": {"e49731": [when(
        {"enters": "this"}, {"tap": FIRST}, {"put_counters": {"on": {"among": {"those": FIRST, "what": {"not": YOURS}}}, "kind": "stun"}},
        targets=[permanent(CREATURE, min="x", max="x")])]},
    "Welcome the Dead": {"8afe19": body(
        {"draw": {"count": 2}}, {"discard": {}}, {"lose_life": {"amount": 2}},
        {"create_token": {"token": "2/2 black Zombie Druid creature token", "tapped": True, "count": {"plus": [
            {"happened": {"moves": {"what": {"owner": "you"}, "from": zone, "to": "graveyard"}}} for zone in ("hand", "library")]}}})},
    "Hooded Blightfang": {"5a4a23": [when(
        {"is_dealt": {"what": {"type": "planeswalker"}, "by": every(CREATURE, YOURS, {"keyword": "deathtouch"})}}, {"destroy": "that"})]},
    "Linvala, Shield of Sea Gate": {
        "a22ac4": [when(COMBAT, modify(FIRST, {"rule": "cant_attack"}, {"rule": "cant_block"}, {"rule": "cant_activate"}, until="your_next_turn"),
                        targets=[permanent({"not": LAND}, THEIRS)], **{"if": {"at_least": [{"party": "you"}, 4]}})],
        "8857ee": [activated(["sacrifice_this"], {"choose": {"what": {"word": ["hexproof", "indestructible"]}}},
                             *chosen_keywords(["hexproof", "indestructible"], {"each": every(CREATURE, YOURS)}))]},
    "Killian, Decisive Mentor": {
        "bd2ceb": [when({"enters": every(ENCHANTMENT, YOURS)}, {"tap": FIRST}, modify(FIRST, {"combat": "goaded"}, until="your_next_turn"),
                        targets=[permanent(CREATURE, min=0)])],
        "867c88": [when({"attacks": every(CREATURE, {"has_attached": every({"subtype": "Aura"}, YOURS)})}, {"draw": {}}, one_or_more=True)]},
    "Court of Bounty": {"147fa2": [when({"step_begins": {"step": "upkeep"}}, if_(
        {"has_title": {"title": "monarch"}}, {"pick": {"from": cards("hand"), "what": {"any_of": [CREATURE, LAND]}, "up_to": True}},
        other=[{"pick": {"from": cards("hand"), "what": LAND, "up_to": True}}]), {"put_onto_battlefield": {"what": "picked"}})]},
    "Spider-Man India": {"bdaefa": [when(
        {"casts_spell": {"who": "you", "what": CREATURE}}, {"put_counters": {"on": FIRST, "kind": "+1/+1"}}, modify(FIRST, {"add_keyword": "flying"}),
        targets=[permanent(CREATURE, YOURS)])]},
    "Gix's Command": {"f22a8e": {"choose": 2, "modes": [
        body({"pick": {"from": {"each": CREATURE}, "up_to": True}}, {"put_counters": {"on": "picked", "kind": "+1/+1", "count": 2}}, modify("picked", {"add_keyword": "lifelink"})),
        body({"destroy": {"each": every(CREATURE, {"power_at_most": 2})}}),
        body({"pick": {"from": cards("graveyard"), "what": CREATURE, "count": 2, "up_to": True}}, {"return_to_hand": "picked"}),
        body({"sacrifice": {"who": "each_opponent", "what": every(CREATURE, {"where": {"at_least": [{"power_of": "whom"}, {
            "greatest": {"of": {"each": every(CREATURE, {"controlled_by": {"controller_of": "whom"}})}, "what": "power"}}]}})}})]}},
    "Geralf, the Fleshwright": {
        "f6e31c": [when({"casts_spell": {"who": "you"}}, {"create_token": {"token": "2/2 blue and black Zombie Rogue creature token"}},
                        **{"while": {"all": ["your_turn", did({"casts_spell": {"who": "you"}}, 2)]}})],
        "791e1b": [when({"enters": every(ZOMBIE, YOURS)}, {"put_counters": {"on": "that", "kind": "+1/+1", "count": minus({"happened": {"enters": every(ZOMBIE, YOURS)}}, 1)}})]},
    "Wolverine, Best There Is": {
        "b38ac8": [{"change_damage": {"from": "this", "times": 2}}],
        "0abe2b": [when({"step_begins": {"step": "end", "whose": "any"}}, {"put_counters": {"on": "this", "kind": "+1/+1"}},
                        **{"if": did({"is_dealt": {"what": every(CREATURE, "other"), "by": "this"}})})]},
    "Solstice Revelations": {"e6022c": body(
        {"dig_until": {"until": {"not": LAND}, "exile": True}}, {"pick": {"from": "last"}},
        {"cast": {"free": True, "what": {"among": {"those": "picked", "what": {"not": {"mana_value_at_least": {"count": every({"subtype": "Mountain"}, YOURS)}}}}}}},
        {"return_to_hand": {"among": {"those": "picked", "what": {"in_zone": "exile"}}}})},
    "Bre of Clan Stoutarm": {"4102e8": [when(
        {"step_begins": {"step": "end"}}, {"dig_until": {"until": {"not": LAND}, "exile": True}}, {"pick": {"from": "last"}},
        {"cast": {"free": True, "what": {"among": {"those": "picked", "what": {"mana_value_at_most": {"total_of": {"gains_life": "you"}}}}}}},
        {"return_to_hand": {"among": {"those": "picked", "what": {"in_zone": "exile"}}}}, **{"if": did({"gains_life": "you"})})]},
    "Mizzix of the Izmagnus": {"b1a736": [when(
        {"casts_spell": {"who": "you", "what": every(INSTANT_OR_SORCERY, {"not": {"mana_value_at_most": {"player_counters": {"of": "you", "kind": "experience"}}}})}},
        {"get_counters": {"who": "you", "kind": "experience", "count": 1}})]},
    "Curious Colossus": {"61e0f1": [when({"enters": "this"}, modify(
        {"each": every(CREATURE, {"controlled_by": FIRST})}, "lose_all_abilities", {"add_subtype": "Coward"}, {"set_pt": [1, 1]}, until="forever"),
        targets=[target({"player": "opponent"})])]},
    "Waltz of Rage": {"7091d8": body(
        {"damage": {"amount": {"power_of": FIRST}, "to": {"each": every(CREATURE, {"not": {"is": FIRST}})}, "from": FIRST}},
        {"later": {"when": {"dies": every(CREATURE, YOURS)}, "until": "end_of_turn", "every": True, "do": [
            {"exile": top()}, rules({"may_play": {"what": {"is": "last"}, "from": "exile"}}, until="end_of_your_next_turn")]}}, targets=[permanent(CREATURE, YOURS)])},
    "Koll, the Forgemaster": {
        "6ae802": [when({"dies": every(CREATURE, YOURS, "other", {"not": "token"}, DRESSED)}, {"return_to_hand": "that"})],
        "2f056c": [{"static": {"affects": every(CREATURE, YOURS, "token", DRESSED), "gives": [{"add_pt": [1, 1]}]}}]},
    "Drana, the Last Bloodchief": {"6686f6": [when(
        {"attacks": "this"}, {"pick": {"who": {"defending": "this"}, "from": cards("graveyard"), "what": every(CREATURE, {"not": {"supertype": "legendary"}})}},
        {"put_onto_battlefield": {"what": "picked", "counters": [["+1/+1", 1]], "gives": [{"add_subtype": "Vampire"}]}})]},
    "Tectonic Split": {
        "e16687": [{"card": {"additional_costs": [{"sacrifice": {"what": LAND, "count": {"half": {"of": {"count": every(LAND, YOURS)}, "rounded_up": True}}}}]}}],
        "5a5283": [{"static": {"affects": every(LAND, YOURS), "gives": [{"add_ability": activated(
            ["tap"], {"add_mana": {"mana": ["{W}{W}{W}", "{U}{U}{U}", "{B}{B}{B}", "{R}{R}{R}", "{G}{G}{G}"]}})}]}}]},
    "Transcendent Dragon": {"9e09a9": [when(
        {"enters": "this"}, {"counter_into": {"what": FIRST, "zone": "exile"}}, if_(
            {"at_least": [{"count_sel": "moved"}, 1]}, {"cast": {"what": "last", "free": True}}), targets=[target({"spell": "any"})],
        **{"if": {"matches": ["this", {"cast_from": ["hand", "library", "graveyard", "exile", "command"]}]}})]},
    "Magnus the Red": {"24f0b5": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"create_token": {"token": "3/3 red Spawn creature token"}})]},
    "Dimir Keyrune": {"a9980d": [activated([{"mana": "{U}{B}"}], modify(
        "this", {"add_type": "artifact"}, {"add_type": "creature"}, {"set_creature_types": ["Horror"]}, {"set_colors": ["U", "B"]}, {"set_pt": [2, 2]}, {"rule": "cant_be_blocked"}))]},
    "Legion's Initiative": {"132d81": [activated(
        [{"mana": "{R}{W}"}, "exile_this"], {"exile": {"each": every(CREATURE, YOURS)}}, {"later": {"when": {"step_begins": {"step": "begin_combat", "whose": "any"}}, "do": [
            {"put_onto_battlefield": {"what": "last"}}, modify("last", {"add_keyword": "haste"})]}})]},
    "Liliana's Talent": {"8a9e86": [when({"is_dealt": {"what": "host", "by": CREATURE, "source": True}}, {"destroy": "that"})]},
    "Marcus, Mutant Mayor": {"a5f4c6": [when(
        {"deals_damage": {"source": every(CREATURE, YOURS), "to": "player", "combat_only": True}},
        if_({"matches": ["that", {"has_counter": "+1/+1"}]}, {"draw": {}}, other=[{"put_counters": {"on": "that", "kind": "+1/+1"}}]))]},
    "Etrata, the Silencer": {"a44dd8": [when(
        {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"exile": FIRST}, {"put_counters": {"on": "last", "kind": "hit"}},
        if_({"at_least": [{"count_sel": cards("exile", {"has_counter": "hit"}, who="that_player")}, 3]}, {"lose_game": "that_player"}),
        {"shuffle_into_library": "this"}, targets=[permanent(CREATURE, {"controlled_by": "that_player"})])]},
    "Cacophony Unleashed": {
        "99a53a": [when({"enters": "this"}, {"destroy": {"each": every(CREATURE, {"not": ENCHANTMENT})}},
                        **{"if": {"matches": ["this", {"cast_from": ["hand", "library", "graveyard", "exile", "command"]}]}})],
        "77adda": [when({"enters": every(ENCHANTMENT, YOURS)}, modify(
            "this", {"add_supertype": "legendary"}, {"add_type": "creature"}, {"add_subtype": "Nightmare"}, {"add_subtype": "God"}, {"set_pt": [6, 6]},
            {"add_keyword": "menace"}, {"add_keyword": "deathtouch"}))]},
    "Command the Dreadhorde": {"751b1f": body(
        {"damage": {"amount": {"mana_value_of": FIRST}, "to": "you"}}, {"put_onto_battlefield": {"what": FIRST, "yours": True}},
        targets=[target({"card_in": {"zone": "graveyard", "filter": CREATURE_OR_WALKER}}, min=0, max=99)])},
}
