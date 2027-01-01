"""Cards that are played less often, from the 16,000th place on."""
from hand_cards import *  # noqa: F403

VEHICLE = {"subtype": "Vehicle"}
UPKEEP_OF_ANYONE = {"step_begins": {"step": "upkeep", "whose": "any"}}
HELD = {"hand_size_of": "you"}
COUNTER = "+1/+1"
MODIFIED = every(CREATURE, {"any_of": ["has_counters", {"has_attached": {"subtype": "Equipment"}}, {"has_attached": every({"subtype": "Aura"}, "attached_to_own")}]})
NEXT_UPKEEP = {"step_begins": {"step": "upkeep", "whose": "any"}}
LAND_NAMES = {"kinds": {"of": {"each": every(LAND, YOURS)}, "what": "name"}}
BACK_HOME = {"put_on_library": {"what": "rest", "bottom": True, "random": True}}


def crews(*effects, **more):
    """Whenever this crews a Vehicle, which is "aimed"."""
    return when({"does": {"what": "this", "word": "crews", "to": VEHICLE}}, *effects, **more)


def exactly(what, n):
    """With this much power, toughness or mana value."""
    return every({f"{what}_at_least": n}, {f"{what}_at_most": n})


def number_of(of):
    return {"count_sel": of}


def some(of, n=1):
    """There are so many of these."""
    return {"at_least": [number_of(of), n]}


def until_found(what, **more):
    return {"dig_until": {"until": what, **more}}


def up_to_two_cards():
    """Each player may draw two cards, and gains 2 life for each card less."""
    return body(
        {"for_each": {"of": "each_player", "do": [
            {"choose": {"who": "that_player", "what": {"number": [0, 2]}}}, {"draw": {"who": "that_player", "count": "chosen_number"}},
            {"gain_life": {"who": "that_player", "amount": {"times": [2, {"plus": [2, {"times": [-1, {"if": {
                "is": {"at_least": ["chosen_number", 1]}, "then": {"done_to": "affected"}, "else": 0}}]}]}]}}}]}})


EXPLORED = {"at_least": [{"tally": {"of": "dungeons"}}, 1]}
FEROCIOUS = have(every(CREATURE, {"power_at_least": 4}))
HELLBENT = {"not": {"at_least": [HELD, 1]}}
HIT_YOU = {"this_turn": {"deals_damage": {"source": "any", "to": "you"}}}


def from_hand(mana, *effects):
    """Something else to do with the card: pay this and discard it."""
    return [{"activated": {"cost": [{"mana": mana}, "discard_this"], "from": "hand", "do": body(*effects)}}]


CARDS = {
    "Gearshift Ace": {"eb741f": [crews(modify("aimed", {"add_keyword": "first_strike"}))]},
    "Veteran Motorist": {"b29b9b": [crews(modify("aimed", {"add_pt": [1, 1]}))]},
    "Reckless Velocitaur": {"8f246a": [when(
        {"any_of": [{"does": {"what": "this", "word": "saddles", "to": {"subtype": "Mount"}}}, {"does": {"what": "this", "word": "crews", "to": VEHICLE}}]},
        modify("aimed", {"add_pt": [2, 0]}, {"add_keyword": "trample"}),
        **{"while": {"all": ["your_turn", {"during": ["precombat_main", "postcombat_main"]}]}})]},
    "Noetic Scales": {"040645": [when(UPKEEP_OF_ANYONE, {"return_to_hand": {"each": every(
        CREATURE, {"controlled_by": "that_player"}, {"power_at_least": {"plus": [{"hand_size_of": "that_player"}, 1]}})}})]},
    "Desolation": {"97ab4e": [when(
        {"step_begins": {"step": "end", "whose": "any"}},
        {"sacrifice": {"who": players(happened_to({"taps_for_mana": {"who": "any", "what": LAND}})), "what": LAND}},
        {"damage": {"amount": 2, "to": players(some({"among": {"those": "moved", "what": every({"subtype": "Plains"}, {"controlled_by": "whom"})}}))}})]},
    "Noble Quarry": {"038f3b": [{"static": {"affects": {"any_of": ["this", "host"]}, "gives": [{"combat": {"lures": "any"}}]}}]},
    "Urborg Lhurgoyf": {"9d23c1": [{"as_enters": [{"mill": {"count": {"times": [3, {"times_paid": "kicker"}]}}}]}]},
    "Death's Oasis": {"5a209f": [when(
        {"dies": every(CREATURE, {"not": "token"}, YOURS)}, {"mill": {"count": 2}},
        {"pick": {"from": cards("graveyard", every(CREATURE, {"mana_value_at_most": minus({"mana_value_of": "that"}, 1)}))}}, {"return_to_hand": "picked"})]},
    "Liliana, the Necromancer": {"4ae046": [activated(
        [{"loyalty": -7}], {"destroy": FIRST},
        {"pick": {"from": cards("graveyard", CREATURE, who="each_player"), "count": 2, "up_to": True}}, {"put_onto_battlefield": {"what": "picked", "yours": True}},
        targets=[permanent(CREATURE, min=0, max=2)])]},
    "Myr Incubator": {"2e8e28": [activated(
        [{"mana": "{6}"}, "tap", "sacrifice_this"],
        {"pick": {"from": cards("library"), "what": ARTIFACT, "search": True, "any_number": True}}, {"exile": "picked"},
        {"create_token": {"token": "1/1 colorless Myr artifact creature token", "count": number_of("picked")}}, {"shuffle": "searched"})]},
    "Collision Course": {"ef40ee": {"modes": [
        {"targets": [permanent(CREATURE)], "effects": [{"damage": {"amount": {"count": every({"any_of": [CREATURE, VEHICLE]}, YOURS)}, "to": FIRST}}]},
        {"targets": [permanent(ARTIFACT)], "effects": [{"destroy": FIRST}]}], "choose": 1}},
    "Risen Executioner": {"710dce": [
        {"card": {"ways": [{"name": "from graveyard", "from": "graveyard"}]}},
        {"change_cost": {"spells": "this", "from": ["graveyard"], "by": number_of(cards("graveyard", every(CREATURE, "other")))}}]},
    "Callous Oppressor": {"6cf93a": [{"as_enters": [
        {"choose": {"what": {"player": "each_opponent"}}}, {"choose": {"who": "chosen_player", "what": "creature_type"}}]}]},
    "Splinter, Aging Champion": {"b98ab0": [when({"leaves": "this"}, {"draw": {"who": {"together": ["you", FIRST]}}}, targets=[target({"player": "opponent"})])]},
    "Bruse Tarl, Roving Rancher": {"df2b76": [{"static": {"affects": every({"subtype": "Ox"}, YOURS), "gives": [{"add_keyword": "double_strike"}]}}]},
    "Precipitous Drop": {"94607f": [{"static": {
        "affects": "host", "gives": [{"add_pt": [n, n]}], "if": x}} for n, x in ((-5, EXPLORED), (-2, {"not": EXPLORED}))]},
    "Mercadia's Downfall": {"894a19": body({"for_each": {"of": {"each": every(CREATURE, "attacking")}, "do": [
        modify("that", {"add_pt": [{"count": every(LAND, {"not": {"supertype": "basic"}}, {"controlled_by": {"defending": "that"}})}, 0]})]}})},
    "Gibbering Descent": {"85898a": [rules({"skip_step": "upkeep"}, **{"if": {"not": {"at_least": [HELD, 1]}}})]},
    "Killer": {"14f15a": body(
        {"damage": {"amount": 3, "to": {"each": every(CREATURE, {"any_of": [{"is": FIRST}, {"shares": {"what": "creature_type", "with": FIRST}}]})}}},
        targets=[permanent(CREATURE)])},
    "Helmut Zemo, Mastermind": {"11a0aa": [when(
        {"attacks": "this"}, {"cast": {"what": FIRST, "free": False, "exile_after": True}},
        {"if": {"is": "done", "then": [{"put_counters": {"on": "this", "kind": COUNTER}}]}},
        targets=[grave(INSTANT_OR_SORCERY, {"mana_value_at_most": {"power_of": "this"}})])]},
    "Take": {"a87db6": body(
        {"remove_all_counters": {"from": FIRST, "kind": COUNTER}}, {"draw": {"count": "counters_removed"}}, targets=[permanent(CREATURE, YOURS)])},
    "Corrupted Grafstone": {"ba7da5": [activated(["tap"], {"add_mana": {"of": {"colors_of": cards("graveyard")}}})]},
    "Vivien's Stampede": {"fe249f": body(modify({"each": every(CREATURE, YOURS)}, *({"add_keyword": k} for k in ("vigilance", "trample", "melee")))), "f8cbbe": body({"later": {
        "when": {"any_of": [{"step_begins": {"step": "precombat_main", "whose": "any"}}, {"step_begins": {"step": "postcombat_main", "whose": "any"}}]},
        "until": "end_of_turn",
        "do": [{"draw": {"count": {"players_of": {"deals_damage": {"source": "any", "to": "player", "combat_only": True}}}}}]}})},
    "Truce": {"812497": up_to_two_cards()},
    "Temporary Truce": {"812497": up_to_two_cards()},
    "Spirit of Resistance": {"d27bc3": [{"change_damage": {
        "to": "you", "prevent": "that_much", "if": {"at_least": [{"kinds": {"of": MINE, "what": "color"}}, 5]}}}]},
    "Will Riker, First in the Field": {"5d373f": [when(
        COMBAT, until_found(LAND, count=2), {"put_onto_battlefield": {"what": "last"}},
        {"later": {"when": {"step_begins": {"step": "end"}}, "do": [{"sacrifice_objects": "last"}]}}, BACK_HOME)]},
    "Tamiyo Meets the Story Circle": {"8f7253": [when(
        {"chapter": [2]}, {"pick": {"from": cards("hand"), "any_number": True}}, {"discard_cards": "picked"},
        {"repeat": {"times": {"times": [2, number_of("picked")]}, "do": [{"create_token": {"token": "Clue"}}]}})]},
    "Peace in Our Time": {"026694": [when(
        {"step_begins": {"step": "begin_combat", "whose": "any"}},
        {"may": {"who": "that_player", "do": [
            {"draw": {"who": "that_player"}}, rules({"attacks_with_at_most": 0}, who="that_player"), {"put_counters": {"on": "this", "kind": "peace"}}]}})]},
    "Disintegrate": {"c032ff": body(
        {"damage": {"amount": "x", "to": FIRST}},
        {"if": {"is": {"matches": [FIRST, CREATURE]}, "then": [modify(FIRST, {"rule": "cant_be_regenerated"}, {"rule": "exiled_instead_of_dying"})]}},
        targets=[target("any_target")])},
    "Sentinel of Lost Lore": {"83cbf8": [{"triggered": {"when": {"enters": "this"}, "do": {"choose": 3, "at_least": 1, "modes": [
        {"targets": [target({"card_in": {"zone": "exile", "filter": every("has_adventure", {"not": "face_down"}, {"owner": "you"})}})], "effects": [{"return_to_hand": FIRST}]},
        {"targets": [target({"card_in": {"zone": "exile", "filter": every("has_adventure", {"not": "face_down"}, {"not": {"owner": "you"}})}})],
         "effects": [{"put_on_library": {"what": FIRST, "bottom": True}}]},
        {"targets": [target({"player": "any"})], "effects": [{"exile": cards("graveyard", who=FIRST)}]}]}}}]},
    "Cobra Trap": {"50589e": [{"card": {"ways": [{"name": "other cost", "cost": "{G}", "if": did(
        {"caused": {"by": "opponent", "event": {"destroyed": every({"not": CREATURE}, YOURS)}}})}]}}]},
    "Summoning Trap": {"48717a": [{"card": {"ways": [{"name": "other cost", "cost": "{0}", "if": did(
        {"caused": {"by": "opponent", "event": {"countered": every(CREATURE, YOURS)}}})}]}}]},
    "Lethal Throwdown": {
        # A note, because what was on it is gone with it.
        "fe9abb": [{"card": {"additional_costs": [{"one_of": [
            [{"sacrifice": {"what": MODIFIED}}, {"do": [{"note": "modified"}]}],
            [{"sacrifice": {"what": every(CREATURE, {"not": MODIFIED})}}]]}]}}],
        "c43547": body({"destroy": FIRST}, {"if": {"is": {"chose": "modified"}, "then": [{"draw": {}}]}},
                       targets=[permanent({"any_of": [CREATURE, {"type": "planeswalker"}]})])},
    "Molten Rain": {"edf761": body(
        {"if": {"is": {"matches": [FIRST, {"not": {"supertype": "basic"}}]}, "then": [
            {"destroy": FIRST}, {"damage": {"amount": 2, "to": {"controller_of": FIRST}}}], "else": [{"destroy": FIRST}]}}, targets=[permanent(LAND)])},
    "Threaten": {"a82625": body(
        {"untap": FIRST}, modify(FIRST, "gain_control"), modify(FIRST, {"add_keyword": "haste"}), targets=[permanent(CREATURE)])},
    "Jurin, Leading the Charge": {"72da52": [when({"attacks": "this"}, {"for_each": {
        "of": {"each": every(CREATURE, YOURS, {"attacking_player": "each_player"})},
        "do": [modify("that", {"add_pt": [{"count": every(CREATURE, {"controlled_by": {"defending": "that"}})}, 0]})]}})]},
    "Moonlight Bargain": {"b5943f": body(
        {"look_at": top(5)}, {"pick": {"from": "last", "all": True}},
        {"for_each": {"of": "picked", "do": [{"pay": {"cost": [{"pay_life": 2}], "else": [{"put_into_graveyard": "that"}]}}]}},
        {"return_to_hand": {"among": {"those": "picked", "what": {"in_zone": "library"}}}})},
    "The Biblioplex": {"53848d": [activated(
        [{"mana": "{2}"}, "tap"], {"look_at": top()},
        {"if": {"is": {"matches": [top(), INSTANT_OR_SORCERY]}, "then": [
            {"may": {"do": [{"reveal": top()}, {"return_to_hand": top()}], "otherwise": [{"may": {"do": [{"put_into_graveyard": top()}]}}]}}],
            "else": [{"may": {"do": [{"put_into_graveyard": top()}]}}]}},
        **{"if": {"any_of": [{"not": {"at_least": [HELD, 1]}}, {"all": equal(HELD, 7)}]}})]},
    "Assassin's Ink": {"ef2379": [{"change_cost": {"spells": "this", "by": -1, "if": have(x)}} for x in (ARTIFACT, ENCHANTMENT)]},
    "Truth or Tale": {"18d82b": body(
        {"reveal": top(5)}, {"pick": {"from": "last", "any_number": True}}, {"choose": {"what": {"player": "each_opponent"}}},
        {"choose_pile": {"who": "chosen_player"}}, {"pick": {"from": "last"}}, {"return_to_hand": "picked"},
        {"put_on_library": {"what": top({"plus": [5, {"times": [-1, number_of("picked")]}]}), "bottom": True}})},
    "Empty City Ruse": {"5977ce": body(
        {"rules_for": {"who": FIRST, "rules": [{"skip_step": "begin_combat"}], "until": {"next_turn_of": FIRST}}}, targets=[target({"player": "opponent"})])},
    "Predatory Focus": {"bed9dc": body({"may": {"do": [rules({"hits_as_unblocked": CREATURE})]}})},
    "Outmaneuver": {"b751ce": body(rules({"hits_as_unblocked": {"is": FIRST}}, who="each_player"), targets=[permanent(CREATURE, "blocked", min="x", max="x")])},
    "Embodiment of Agonies": {"47d615": [{"enters_with": {"counters": [
        [COUNTER, {"kinds": {"of": cards("graveyard", {"not": LAND}), "what": "mana_cost"}}]]}}]},
    "Elemental Masterpiece": {"d3d591": from_hand("{U/R}{U/R}", "create a Treasure token")},
    "Visionary's Dance": {"c5637c": from_hand(
        "{2}", {"look_at": top(2)}, {"pick": {"from": "last"}}, {"return_to_hand": "picked"}, {"put_into_graveyard": "rest"})},
    "Wither and Bloom": {"97eaa3": [activated(
        [{"mana": "{1}{B}"}, "exile_this"], {"put_counters": {"on": FIRST, "kind": COUNTER}}, targets=[permanent(CREATURE, YOURS)],
        **{"from": "graveyard", "sorcery_speed": True})]},
    "Darigaaz Reincarnated": {
        "755e3d": [{"instead_of_dying": {"what": "this", "do": [{"put_counters": {"on": "that", "kind": "egg", "count": 3}}]}}],
        "259f87": [when(
            {"step_begins": {"step": "upkeep"}}, {"remove_counters": {"from": "this", "kind": "egg"}},
            {"if": {"is": {"matches": ["this", {"not": {"has_counter": "egg"}}]}, "then": [{"put_onto_battlefield": {"what": "this"}}]}},
            **{"from": "exile", "if": {"matches": ["this", {"has_counter": "egg"}]}})]},
    "Giltspire Avenger": {"7e9039": [activated(["tap"], {"destroy": FIRST}, targets=[permanent(CREATURE, HIT_YOU)])]},
    "Reciprocate": {"0046fa": body({"exile": FIRST}, targets=[permanent(CREATURE, HIT_YOU)])},
    "The Fifteenth Doctor": {"d22b19": [when(
        {"any_of": [{"enters": "this"}, {"attacks": "this"}]}, {"mill": {"count": 3}},
        {"pick": {"from": "last", "what": every(ARTIFACT, {"mana_value_at_least": 2}, {"mana_value_at_most": 3}), "up_to": True}}, {"return_to_hand": "picked"})]},
    # Its power as it left, and its toughness once it is back.
    "Vanish into Memory": {"f6a695": body(
        {"exile": FIRST}, {"draw": {"count": {"power_of": FIRST}}},
        {"later": {"when": {"step_begins": {"step": "upkeep"}}, "do": [
            {"put_onto_battlefield": {"what": "last"}},
            {"if": {"is": {"all": ["done", {"matches": ["last", CREATURE]}]}, "then": [{"discard": {"count": {"toughness_of": "last"}}}]}}]}},
        targets=[permanent(CREATURE)])},
    "Crater's Claws": {"ad6263": [], "1b301d": body(
        {"damage": {"amount": {"if": {"is": FEROCIOUS, "then": {"plus": ["x", 2]}, "else": "x"}}, "to": FIRST}}, targets=[target("any_target")])},
    "Demonfire": {
        "40c037": body(
            {"if": {"is": HELLBENT, "then": [{"damage": {"amount": "x", "to": FIRST, "for_sure": True}}], "else": [{"damage": {"amount": "x", "to": FIRST}}]}},
            modify({"among": {"those": "damaged", "what": CREATURE}}, {"rule": "exiled_instead_of_dying"}), targets=[target("any_target")]),
        "57055f": [{"static": {"affects": "this", "gives": [{"rule": "cant_be_countered"}], "if": HELLBENT}}]},
    "Outmuscle": {"449e4b": [], "511b09": body(
        {"put_counters": {"on": FIRST, "kind": COUNTER}}, {"fight": [FIRST, SECOND]},
        {"if": {"is": {"at_least": [{"spent_of": {"what": "G", "word": True}}, 3]}, "then": [modify(FIRST, {"add_keyword": "indestructible"})]}},
        targets=[permanent(CREATURE, YOURS), permanent(CREATURE, {"not": YOURS})])},
    "Arachnoform": {"c9f6a4": [{"static": {"affects": "host", "gives": [{"add_pt": [2, 2]}, {"add_keyword": "reach"}, "every_creature_type"]}}]},
    # Whatever is not in the chosen pile stays at home, also what comes later.
    "Fight or Flight": {"e921ea": [when(
        {"step_begins": {"step": "begin_combat", "whose": "opponent"}},
        {"pick": {"from": {"each": every(CREATURE, {"controlled_by": "that_player"})}, "any_number": True}}, {"choose_pile": {"who": "that_player"}},
        rules({"cant_be_attacked": {"by": {"not": {"is": "last"}}, "planeswalkers": True, "battles": True}}, who="each_player"))]},
    "Lat-Nam's Legacy": {"d71521": body(
        {"pick": {"from": cards("hand")}}, {"shuffle_into_library": "picked"},
        {"if": {"is": "done", "then": [{"later": {"when": NEXT_UPKEEP, "do": [{"draw": {"count": 2}}]}}]}})},
    "Hundred-Handed One": {"e6974e": [{"static": {
        "affects": "this", "gives": [{"add_keyword": "reach"}, {"block_more": 99}], "if": {"matches": ["this", {"marked": "monstrous"}]}}}]},
    "Vraska, the Cutting Glare": {"040a99": [when(
        {"enters": "this"}, {"destroy": FIRST}, {"create_token": {"token": "Treasure", "who": {"controller_of": FIRST}}},
        targets=[permanent(THEIRS)], **{"if": {"at_least": [{"count": every(LAND, YOURS)}, 6]}})]},
    "Ian the Reckless": {"889ba9": [when(
        {"attacks": "this"}, {"may": {"do": [{"damage": {"amount": {"power_of": "this"}, "to": {"together": ["you", FIRST]}}}]}},
        targets=[target("any_target")], **{"if": {"matches": ["this", MODIFIED]}})]},
    "Credit Voucher": {"a90e30": [activated(
        [{"mana": "{2}"}, "tap", "sacrifice_this"], {"pick": {"from": cards("hand"), "any_number": True}},
        {"shuffle_into_library": "picked"}, {"draw": {"count": number_of("picked")}})]},
    "Stabwhisker the Odious": {"ec6c52": [when(
        {"step_begins": {"step": "upkeep", "whose": "opponent"}},
        {"if": {"is": {"not": {"at_least": [{"hand_size_of": "that_player"}, 3]}}, "then": [
            {"lose_life": {"who": "that_player", "amount": {"plus": [3, {"times": [-1, {"hand_size_of": "that_player"}]}]}}}]}})]},
    "Tempt with Glory": {"1a533f": body(
        {"put_counters": {"on": {"each": every(CREATURE, YOURS)}, "kind": COUNTER}},
        {"may": {"who": "each_opponent", "do": [{"put_counters": {"on": {"each": every(CREATURE, {"controlled_by": "that_player"})}, "kind": COUNTER}}]}},
        {"for_each": {"of": "agreed", "do": [{"put_counters": {"on": {"each": every(CREATURE, YOURS)}, "kind": COUNTER}}]}})},
    "Quest for the Holy Relic": {"b865d6": [activated(
        [{"remove_counters": {"kind": "quest", "count": 5}}, "sacrifice_this"],
        {"pick": {"from": cards("library"), "what": {"subtype": "Equipment"}, "search": True}}, {"put_onto_battlefield": {"what": "last"}},
        {"for_each": {"of": "last", "do": [{"pick": {"from": {"each": every(CREATURE, YOURS)}}}, {"attach": {"what": "that", "to": "picked"}}]}},
        {"shuffle": "searched"})]},
    "False Cure": {"8f6cbe": body({"later": {"when": {"gains_life": "any"}, "every": True, "until": "end_of_turn", "do": [
        {"lose_life": {"who": "that_player", "amount": {"times": [2, "that_much"]}}}]}})},
    "Lumbering Battlement": {
        "238f2b": [when({"enters": "this"}, {"pick": {"from": {"each": every(CREATURE, {"not": "token"}, YOURS, "other")}, "any_number": True}},
                        {"exile_until_leaves": "picked"})],
        "e4ec5c": [{"static": {"affects": "this", "gives": [{"add_pt": [{"times": [2, number_of(EXILED_WITH_THIS)]}] * 2}]}}]},
    "Moment of Glory": {"a8bea3": body(
        {"put_counters": {"on": FIRST, "kind": COUNTER}},
        {"if": {"is": {"cast_from": "graveyard"}, "then": [{"put_counters": {"on": {"each": every(CREATURE, YOURS, {"not": {"is": FIRST}})}, "kind": COUNTER}}]}},
        targets=[permanent(CREATURE, YOURS)])},
    "Psychotic Episode": {"1ced9d": body(
        {"reveal": {"together": [cards("hand", who=FIRST), top(who=FIRST)]}}, {"pick": {"from": "last"}},
        {"put_on_library": {"what": "picked", "bottom": True}}, targets=[target({"player": "any"})])},
    "Ecstatic Awakener": {"51a71a": [activated(
        [{"mana": "{2}{B}"}, {"sacrifice": {"what": every(CREATURE, "other")}}], {"draw": {}}, {"transform": "this"}, once_per_turn=True)]},
    "Izzet Staticaster": {"3969d2": [activated(["tap"], {"damage": {"amount": 1, "to": {"each": every(
        CREATURE, {"any_of": [{"is": FIRST}, {"shares": {"what": "name", "with": FIRST}}]})}}}, targets=[permanent(CREATURE)])]},
}
