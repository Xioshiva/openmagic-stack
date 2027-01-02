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
EQUIPMENT, PLANESWALKER = {"subtype": "Equipment"}, {"type": "planeswalker"}
CREATURE_OR_WALKER = {"any_of": [CREATURE, PLANESWALKER]}
ANY_END = {"step_begins": {"step": "end", "whose": "any"}}
IN_COMBAT = {"during": ["begin_combat", "declare_attackers", "declare_blockers", "first_strike_damage", "combat_damage", "end_combat"]}
UNDER_ATTACK = {"at_least": [{"count": every(CREATURE, {"attacking_player": "you"})}, 1]}
HITS_PLAYER = {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}
HOST_HITS_PLAYER = {"deals_damage": {"source": "host", "to": "player", "combat_only": True}}
STRONGEST = {"power_at_least": {"greatest": {"of": {"each": every(CREATURE, YOURS)}, "what": "power"}}}
GREAT_ESCAPE = [{"its_mana": {}}, {"exile": {"count": 2}}]
COLORS = "WUBRG"


def own(*names, what=CREATURE):
    """You control one with each of these names."""
    return {"all": [have(every(what, {"named": n})) for n in names]}


def instead(condition, then, otherwise):
    """One number or the other."""
    return {"if": {"is": condition, "then": then, "else": otherwise}}


def of_each_color(*filters):
    """Up to one card of each color, each time another one."""
    return [grave({"color": c}, *filters, *({"not": {"is": {"target": m}}} for m in range(n)), min=0) for n, c in enumerate(COLORS)]


def unless_hurt(n, *effects):
    """The controller of the target chooses: so much damage, or this."""
    return body({"may": {"who": {"controller_of": FIRST}, "do": [{"damage": {"amount": n, "to": "that_player"}}], "otherwise": list(effects)}})
EQUIPPED = {"has_attached": {"subtype": "Equipment"}}
CORRUPTED = {"any_player": ["each_opponent", {"at_least": [{"poison_of": "that_player"}, 3]}]}
SKILLED = {"any_of": [{"has_keyword": k} for k in ("first_strike", "double_strike", "vigilance", "haste")]}
DOMAIN = {"kinds": {"of": {"each": every(LAND, YOURS)}, "what": "basic_land_type"}}
HAND_OF_TARGET = cards("hand", who=FIRST)
LANDS_OF_BASIC_TYPES = every(LAND, {"any_of": [{"subtype": s} for s in ("Plains", "Island", "Swamp", "Mountain", "Forest")]})
MINE_OR_THEIRS = permanent(CREATURE_OR_WALKER, {"controller": "opponent"})
EQUAL_PT = {"where": {"all": [{"at_least": [{"power_of": "whom"}, {"toughness_of": "whom"}]}, {"at_least": [{"toughness_of": "whom"}, {"power_of": "whom"}]}]}}


def all_of(*keywords):
    """These keywords, each as a modification."""
    return [{"add_keyword": k} for k in keywords]


def lowest_of(a, b):
    """The smaller one of two numbers."""
    return instead({"at_least": [a, b]}, b, a)


def once_cast(what, *effects):
    """A delayed trigger for the next spell like that in this turn."""
    return {"later": {"when": {"casts_spell": {"who": "you", "what": what}}, "until": "end_of_turn", "do": list(effects)}}
GREATEST_GEAR = {"greatest": {"of": {"among": {"those": {"attached_to": "this"}, "what": EQUIPMENT}}, "what": "mana_value"}}
MOST_TO_DRAIN = instead({"matches": [FIRST, CREATURE]}, {"toughness_of": FIRST}, instead(
    {"matches": [FIRST, PLANESWALKER]}, {"counters_on": {"on": FIRST, "kind": "loyalty"}},
    instead({"matches": [FIRST, {"type": "battle"}]}, "x", {"life_of": FIRST})))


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
        {"repeat": {"times": {"times": [2, number_of("picked")]}, "do": [{"action": "investigate"}]}})]},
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
        {"pick": {"from": cards("hand")}}, shuffled_in("picked", zone="hand"),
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
        shuffled_in("picked", zone="hand"), {"draw": {"count": number_of("picked")}})]},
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
    "Wheel of Sun and Moon": {"49c289": [{"instead_of_graveyard": {
        "what": every({"not": "token"}, {"owned_by": "enchanted_player"}), "to": "library", "at": "bottom"}}]},
    "Sanctifier en-Vec": {"a2af4b": [{"instead_of_graveyard": {"what": {"any_of": [{"color": "B"}, {"color": "R"}]}, "to": "exile"}}]},
    "Mossbridge Troll": {
        "33f25e": [{"static": {"affects": "this", "gives": [{"rule": "always_regenerates"}]}}],
        "983c58": [activated([{"tap_others": {"what": CREATURE, "power": 10}}], modify("this", {"add_pt": [20, 20]}))]},
    # The life that was lost stays with it as its number.
    "Soulgorger Orgg": {
        "9b98a7": [when({"enters": "this"}, {"lose_life": {"amount": minus({"life_of": "you"}, 1)}},
                        {"choose": {"what": {"number": [{"done_to": "you"}, {"done_to": "you"}]}}})],
        "8be99c": [when({"leaves": "this"}, {"gain_life": {"amount": "chosen_number"}})]},
    "Seven of Nine, Unassimilated": {
        "1c17b6": [when({"step_begins": {"step": "precombat_main"}}, {"draw": {}},
                        {"if": {"is": {"not": {"at_least": [LAND_NAMES, 5]}}, "then": [{"discard": {}}]}})],
        "eaac7b": [activated([{"mana": "{6}{U}"}], modify("this", {"set_pt": [7, 9]}, until="forever"), **{"if": {"at_least": [LAND_NAMES, 7]}})]},
    "Whispersteel Dagger": {"eba7bc": [when(HOST_HITS_PLAYER, rules({"may_play": {
        "from": "graveyard", "what": every(CREATURE, {"owned_by": "damaged"}), "anyones": True, "once": True, "any_mana": "color"}}))]},
    "Lucius the Eternal": {"d81654": [when(
        {"dies": "this"}, {"exile": "this"}, {"later": {"when": {"leaves": {"is": FIRST}}, "do": [{"put_onto_battlefield": {"what": "last"}}]}},
        targets=[permanent(CREATURE, THEIRS)])]},
    "Assimilate Essence": {"82dc66": body(
        {"pay": {"who": {"controller_of": FIRST}, "cost": "{4}", "then": ["incubate 2"], "else": [{"counter": FIRST}]}},
        targets=[target({"spell": {"any_of": [CREATURE, {"type": "battle"}]}})])},
    "The Last Ronin": {"b03f98": [when({"chapter": [3]}, {"later": {
        "when": {"attacks_alone": every(CREATURE, YOURS)}, "every": True, "until": "end_of_turn",
        "do": [{"put_counters": {"on": "that", "kind": COUNTER, "count": 3}}, modify("that", *({"add_keyword": k} for k in ("trample", "lifelink", "indestructible")))]}})]},
    "Contested Game Ball": {
        "a8a567": [when({"deals_damage": {"source": "any", "to": "you", "combat_only": True}},
                        {"give_control": {"what": "this", "to": {"controller_of": "that"}}}, {"untap": "this"}, one_or_more=True)],
        "915850": [activated([{"mana": "{2}"}, "tap"], {"draw": {}}, {"put_counters": {"on": "this", "kind": "point"}},
                             {"if": {"is": {"at_least": [{"counters_on": {"on": "this", "kind": "point"}}, 5]}, "then": [
                                 {"sacrifice_objects": "this"}, {"create_token": {"token": "Treasure"}}]}})]},
    "Merciful Mandate": {"6177c5": body(
        {"untap": {"each": every(CREATURE, YOURS)}}, {"if": {"is": IN_COMBAT, "then": [{"may": {"do": [{"end": "combat"}]}}]}})},
    "Qasali Ambusher": {"cd7154": [{"card": {"ways": [{"name": "other cost", "cost": "{0}", "flash": True, "if": {"all": [
        UNDER_ATTACK, have({"subtype": "Forest"}), have({"subtype": "Plains"})]}}]}}]},
    "Conundrum Sphinx": {"e01794": [when(
        {"attacks": "this"},
        # What another player says doesn't count, so the right card is marked before the next one chooses.
        {"for_each": {"of": "each_player", "do": [
            {"choose": {"who": "that_player", "what": {"name": "any"}}},
            {"if": {"is": {"matches": [top(who="that_player"), {"chosen": "name"}]}, "then": [
                modify(top(who="that_player"), {"mark": "named"})]}}]}},
        {"for_each": {"of": "each_player", "do": [
            {"reveal": top(who="that_player")},
            {"if": {"is": {"matches": ["last", {"marked": "named"}]}, "then": [{"return_to_hand": "last"}], "else": [{"put_on_library": {"what": "last", "bottom": True}}]}}]}})]},
    "The Three Seasons": {"78f13a": [when(
        {"chapter": [3]}, {"pick": {"who": "each_player", "chosen_by": "you", "from": cards("graveyard", who="that_player"), "count": 3}},
        {"shuffle_into_library": "picked"})]},
    "Triumph of Gerrard": {
        "3d187b": [when({"chapter": [1, 2]}, {"put_counters": {"on": FIRST, "kind": COUNTER}}, targets=[permanent(CREATURE, YOURS, STRONGEST)])],
        "72b344": [when({"chapter": [3]}, modify(FIRST, *({"add_keyword": k} for k in ("flying", "first_strike", "lifelink"))), targets=[permanent(CREATURE, YOURS, STRONGEST)])]},
    "Possibility Technician": {"b5d264": [when(
        {"enters": {"any_of": ["this", every({"subtype": "Kavu"}, YOURS)]}}, {"exile": top()},
        {"may_play": {"what": "last", "until": "forever", "if": have({"subtype": "Kavu"})}})]},
    "Outpace Oblivion": {"c715a0": [activated([{"mana": "{2}"}, "sacrifice_this"], {"damage": {
        "amount": 2, "to": players({"not": {"at_least": [{"tally": {"of": "speed", "who": "whom"}}, 4]}})}})]},
    "Toluz, Clever Conductor": {
        "57a85d": [when({"discards": "you"}, {"exile": {"among": {"those": "those", "what": {"in_zone": "graveyard"}}}}, one_or_more=True)],
        "1537bc": [when({"dies": "this"}, {"return_to_hand": EXILED_WITH_THIS})]},
    "Power Pack": {"5858ac": [when(
        HITS_PLAYER, {"exile": FIRST}, {"later": {"when": {"step_begins": {"step": "upkeep"}}, "do": [{"cast": {"what": "last", "exile_after": True}}]}},
        targets=[grave(INSTANT_OR_SORCERY, random=True)])]},
    "Sparring Dummy": {"d578d0": [activated(
        ["tap"], {"mill": {"count": 1}}, {"pick": {"from": "last", "what": LAND, "up_to": True}}, {"return_to_hand": "picked"},
        {"if": {"is": some({"among": {"those": "rest", "what": {"subtype": "Lesson"}}}), "then": [{"gain_life": {"amount": 2}}]}})]},
    "Spiny Starfish": {"2b733e": [when(
        ANY_END, {"create_token": {"token": "0/1 blue Starfish creature token", "count": {"happened": {"regenerates": {"what": "this"}}}}},
        **{"if": did({"regenerates": {"what": "this"}})})]},
    "Incite Rebellion": {"898727": body({"damage": {
        "amount": {"count": every(CREATURE, {"controlled_by": {"controller_of": "whom"}})}, "to": {"together": ["each_player", {"each": CREATURE}]}}})},
    "Become the Pilot": {"82dcad": [
        {"static": {"affects": "host", "gives": [{"add_pt": [2, 2]}]}},
        {"static": {"affects": "host", "gives": [{"rule": "cant_be_blocked"}], "if": {"not": {"matches": ["host", {"attacking_near": {"owner_of": "host"}}]}}}}]},
    "Akoum Battlesinger": {"dc4485": [when(
        {"enters": {"any_of": ["this", every({"subtype": "Ally"}, YOURS)]}},
        {"may": {"do": [modify({"each": every(CREATURE, {"subtype": "Ally"}, YOURS)}, {"add_pt": [1, 0]})]}})]},
    "Armored Kincaller": {"0eef52": [when(
        {"enters": "this"}, {"pay": {"cost": [{"reveal": {"what": {"subtype": "Dinosaur"}}}], "then": [{"gain_life": {"amount": 3}}], "else": [
            {"if": {"is": have(every({"subtype": "Dinosaur"}, "other")), "then": [{"gain_life": {"amount": 3}}]}}]}})]},
    "Arni Brokenbrow": {"ff1ba0": [activated(
        [{"mana": "{1}"}], {"may": {"do": [modify("this", {"set_pt": [{"plus": [1, {"greatest": {"of": {"each": OTHER_CREATURE}, "what": "power"}}]}, None]})]}},
        called="boast", once_per_turn=True, **{"if": {"matches": ["this", {"this_turn": {"attacks": "any"}}]}})]},
    "Rohirrim Chargers": {"a17b3a": [when(
        {"does": {"what": every(CREATURE, YOURS), "word": "is exerted"}}, until_found(EQUIPMENT),
        {"put_onto_battlefield": {"what": "last", "attached_to": "that"}}, BACK_HOME)]},
    "Neyam Shai Murad": {"423286": [when(
        HITS_PLAYER, {"may": {"do": [
            {"return_to_hand": FIRST}, {"pick": {"who": "damaged", "from": cards("graveyard", PERMANENT_CARD)}},
            {"put_onto_battlefield": {"what": "picked", "yours": True}}]}},
        targets=[target({"card_in": {"zone": "graveyard", "filter": every(PERMANENT_CARD, {"owned_by": "damaged"})}})])]},
    "Mirror of Fate": {"714bea": [activated(
        ["tap", "sacrifice_this"], {"pick": {"from": cards("exile", {"not": "face_down"}), "count": 7, "up_to": True}},
        {"exile": cards("library")}, {"put_on_library": {"what": "picked"}})]},
    "Savage Swipe": {"168838": body(
        {"if": {"is": {"matches": [FIRST, exactly("power", 2)]}, "then": [modify(FIRST, {"add_pt": [2, 2]})]}}, {"fight": [FIRST, SECOND]},
        targets=[permanent(CREATURE, YOURS), permanent(CREATURE, {"not": YOURS})])},
    "Amulet of Safekeeping": {"c64ad4": [when(
        {"becomes_target": {"what": {"not": "any"}, "by": "opponent", "player": "you"}}, {"counter_unless_pays": {"what": "that", "cost": "{1}"}})]},
    "Reweave": {"dfb042": body(
        {"controller_sacrifices": FIRST}, {"if": {"is": "done", "then": [
            {"dig_until": {"who": {"controller_of": FIRST}, "until": every(PERMANENT_CARD, {"shares": {"what": "card_type", "with": FIRST}})}},
            {"put_onto_battlefield": {"what": "last"}}, {"shuffle": {"controller_of": FIRST}}]}}, targets=[permanent("any")])},
    "Desdemona, Freedom's Edge": {"9663e9": [when(
        {"attacks": "this"}, modify(FIRST, {"add_keyword": {"escape": GREAT_ESCAPE}}),
        targets=[grave(CREATURE, {"any_of": [ARTIFACT, {"mana_value_at_most": 3}]})])]},
    "Sita Varma, Masked Racer": {"382918": [activated(
        [{"mana": "{X}{G}{G}{U}"}], {"put_counters": {"on": "this", "kind": COUNTER, "count": "x"}},
        {"may": {"do": [modify({"each": OTHER_CREATURE}, {"set_pt": [{"power_of": "this"}] * 2})]}}, called="exhaust", only_once=True)]},
    "Nihiloor": {
        "2711fd": [when({"enters": "this"}, {"for_each": {"of": "each_opponent", "do": [
            {"pick": {"from": {"each": every(CREATURE, YOURS, {"not": "tapped"})}, "up_to": True}}, {"tap": "picked"},
            {"if": {"is": "done", "then": [{"when_you_do": body(
                modify(FIRST, "gain_control", until={"while_this": YOURS}),
                targets=[permanent(CREATURE, {"controlled_by": "that_player"}, {"power_at_most": {"power_of": "picked"}})])}]}}]}})],
        "74f914": [when({"attacks": every(CREATURE, YOURS, {"owner": "opponent"})},
                        {"gain_life": {"amount": 2}}, {"lose_life": {"who": {"owner_of": "that"}, "amount": 2}})]},
    "Xander's Pact": {"7214cc": body(
        {"exile": top(who="each_opponent")}, {"may_play": {"what": "last", "only_cast": True, "cost": [{"pay_life": {"mana_value_of": "this"}}]}})},
    "Field of Dreams": {"844c94": [rules({"sees_top_card": {"everyone": True}}, who="each_player")]},
    "Infernal Kirin": {"c9ed91": [when(
        {"casts_spell": {"who": "you", "what": {"any_of": [{"subtype": "Spirit"}, {"subtype": "Arcane"}]}}}, {"reveal": cards("hand", who=FIRST)},
        {"discard_cards": cards("hand", exactly("mana_value", {"mana_value_of": "that"}), who=FIRST)}, targets=[target({"player": "any"})])]},
    "Samurai of the Pale Curtain": {"661b7d": [{"exile_instead_of_dying": "any"}]},
    "Say Its Name": {
        "82ed14": body({"mill": {"count": 3}}, {"pick": {"from": cards("graveyard"), "what": {"any_of": [CREATURE, LAND]}, "up_to": True}}, {"return_to_hand": "picked"}),
        "de66c9": [activated(
            ["exile_this", {"exile": {"what": {"named": "Say Its Name"}, "count": 2}}],
            {"pick": {"from": {"together": [cards("graveyard"), cards("hand"), cards("library")]}, "what": {"named": "Altanak, the Thrice-Called"},
                      "search": True, "library_optional": True}},
            {"put_onto_battlefield": {"what": "last"}}, {"shuffle": "searched"}, sorcery_speed=True, **{"from": "graveyard"})]},
    "Searing Blaze": {"98d740": [], "809fe3": body(
        {"damage": {"amount": instead(did({"enters": every(LAND, YOURS)}), 3, 1), "to": BOTH}},
        targets=[target({"any_of": [{"player": "any"}, {"permanent": PLANESWALKER}]}), permanent(CREATURE, {"controlled_by": {"controller_of": FIRST}})])},
    "Spinal Embrace": {"9ef93b": body(
        {"untap": FIRST}, modify(FIRST, "gain_control", until="forever"), modify(FIRST, {"add_keyword": "haste"}),
        {"later": {"when": ANY_END, "do": [
            {"sacrifice_objects": FIRST}, {"if": {"is": "done", "then": [{"gain_life": {"amount": {"toughness_of": "moved"}}}]}}]}},
        targets=[permanent(CREATURE, {"not": YOURS})])},
    "Tower Worker": {"fac2f9": [activated(
        ["tap"], {"add_mana": {"mana": ["{C}"], "times": instead(own("Mine Worker", "Power Plant Worker"), 3, 1)}})]},
    "Mine Worker": {"133d87": [activated(["tap"], {"gain_life": {"amount": instead(own("Power Plant Worker", "Tower Worker"), 3, 1)}})]},
    "Throne of Empires": {"ac0ce0": [activated([{"mana": "{1}"}, "tap"], {"create_token": {
        "token": "1/1 white Soldier creature token", "count": instead(own("Crown of Empires", "Scepter of Empires", what=ARTIFACT), 5, 1)}})]},
    "Scepter of Empires": {"b08530": [activated(
        ["tap"], {"damage": {"amount": instead(own("Crown of Empires", "Throne of Empires", what=ARTIFACT), 3, 1), "to": FIRST}},
        targets=[target({"any_of": [{"player": "any"}, {"permanent": PLANESWALKER}]})])]},
    "Fire Giant's Fury": {"be313a": body(
        modify(FIRST, {"add_pt": [2, 2]}, {"add_keyword": "trample"}),
        {"later": {"when": {"deals_damage": {"source": {"is": FIRST}, "to": "player", "combat_only": True}}, "every": True, "until": "end_of_turn", "do": [
            {"exile": top("that_much")}, {"may_play": {"what": "last", "until": "end_of_your_next_turn"}}]}},
        targets=[permanent({"subtype": "Giant"}, YOURS)])},
    "Magnigoth Treefolk": {"989ed2": [{"static": {"affects": "this", "gives": [{"add_keyword": {"landwalk": {"subtype": x}}}], "if": have(every(LAND, {"subtype": x}))}}
                                      for x in ("Plains", "Island", "Swamp", "Mountain", "Forest")]},
    "Sauron, Dino Devotee": {"9a6656": [{"triggered": {"when": {"any_of": [{"enters": "this"}, {"attacks": "this"}]}, "do": {"modes": [
        {"effects": [{"gain_life": {"amount": 3}}]},
        {"targets": [permanent(CREATURE, "other")], "effects": [
            {"put_counters": {"on": FIRST, "kind": "saurian"}},
            modify(FIRST, {"set_colors": ["G"]}, {"set_creature_types": ["Dinosaur"]}, {"set_pt": [5, 5]}, until={"while_it": {"has_counter": "saurian"}})]}]}}}]},
    "All Suns' Dawn": {"35369a": body(
        {"return_to_hand": {"together": [{"target": n} for n in range(5)]}}, {"exile": "this"}, targets=of_each_color())},
    "Rogues' Gallery": {"2accec": body({"return_to_hand": {"together": [{"target": n} for n in range(5)]}}, targets=of_each_color(CREATURE))},
    "Getaway Barrel": {"b40978": [when(
        {"dies": "this"}, {"reveal": top(13)}, {"pick": {"from": "last", "what": CREATURE, "random": True}}, {"put_onto_battlefield": {"what": "picked"}}, BACK_HOME)]},
    "Souls of the Faultless": {"2af1bf": [when(
        {"is_dealt": {"what": "this", "combat_only": True}}, {"gain_life": {"amount": "that_much"}},
        {"lose_life": {"who": players({"turn_of": "whom"}), "amount": "that_much"}})]},
    "U.S.S. Farragut, Bold Explorer": {"1453a5": [when(
        {"enters": every(LAND, YOURS)}, {"pick": {"from": cards("hand"), "what": CREATURE, "up_to": True}}, {"put_onto_battlefield": {"what": "last"}},
        {"if": {"is": "done", "then": [modify("last", {"add_keyword": "haste"}, until="forever"), {"later": {"when": ANY_END, "do": [
            {"put_on_library": {"what": "last", "bottom": True}}, {"if": {"is": "done", "then": [{"when_you_do": body({"draw": {}})}]}}]}}]}})]},
    "Spore Cloud": {"643409": body(
        {"tap": {"each": every(CREATURE, "blocking")}}, "prevent all combat damage that would be dealt this turn",
        {"stays_tapped": {"each": every(CREATURE, {"any_of": ["attacking", "blocking"]})}})},
    "Day of the Dragons": {
        "1cc521": [when({"enters": "this"}, {"exile": {"each": every(CREATURE, YOURS)}},
                        {"create_token": {"token": "5/5 red Dragon creature token with flying", "count": number_of("moved")}})],
        "094c6b": [when({"leaves": "this"}, {"sacrifice_objects": {"each": every({"subtype": "Dragon"}, YOURS)}},
                        {"put_onto_battlefield": {"what": EXILED_WITH_THIS, "yours": True}})]},
    "Soul's Grace": {"554fa1": body({"gain_life": {"amount": {"power_of": FIRST}}}, targets=[permanent(CREATURE)])},
    "Steamcore Scholar": {"5180d4": [when({"enters": "this"}, {"draw": {"count": 2}}, {"pay": {
        "cost": [{"discard": {"what": {"any_of": [INSTANT_OR_SORCERY, every(CREATURE, {"has_keyword": "flying"})]}}}], "else": [{"discard": {"count": 2}}]}})]},
    "Swat Away": {"49df1c": [{"change_cost": {"spells": "this", "by": -2, "if": UNDER_ATTACK}}], "e1c747": body(
        {"may": {"who": {"owner_of": FIRST}, "do": [{"put_on_library": {"what": FIRST}}], "otherwise": [{"put_on_library": {"what": FIRST, "bottom": True}}]}},
        targets=[target({"any_of": [{"spell": "any"}, {"permanent": CREATURE}]})])},
    "Jaya Ballard, Task Mage": {"f30f8d": [activated(
        [{"mana": "{1}{R}"}, "tap", {"discard": {}}], {"damage": {"amount": 3, "to": FIRST}},
        modify({"among": {"those": "damaged", "what": CREATURE}}, {"rule": "cant_be_regenerated"}), targets=[target("any_target")])]},
    "Refuse": {"6aec97": body({"damage": {"amount": {"mana_value_of": FIRST}, "to": {"controller_of": FIRST}}}, targets=[target({"spell": "any"})])},
    "Incriminate": {"1ef4aa": body(
        {"pick": {"who": {"controller_of": FIRST}, "from": FIRST}}, {"controller_sacrifices": "picked"},
        targets=[permanent(CREATURE, min=2, max=2, limit={"same": "controller"})])},
    "Cannibalize": {"bd2c2b": body(
        {"pick": {"from": FIRST}}, {"exile": "picked"}, {"put_counters": {"on": "rest", "kind": COUNTER, "count": 2}},
        targets=[permanent(CREATURE, min=2, max=2, limit={"same": "controller"})])},
    "Skyway Robber": {"28a346": [when(
        HITS_PLAYER, {"cast": {"what": cards("exile", every("exiled_with_this", {"any_of": [ARTIFACT, INSTANT_OR_SORCERY]}), who="each_player")}},
        **{"while": {"cast_as": "escape"}})]},
    "Cybernetica Datasmith": {"be5104": [activated(
        [{"mana": "{U}"}, "tap"], {"draw": {"who": FIRST}},
        {"create_token": {"who": SECOND, "token": "4/4 colorless Robot artifact creature token with \"This creature can't block.\""}},
        targets=[target({"player": "any"}), target({"player_who": {"one_of": {"except": ["each_player", FIRST]}}})])]},
    "Turtles in Time": {"3e5114": [], "fbdb4d": body(
        {"return_to_hand": {"each": CREATURE}},
        {"may": {"who": "each_player", "do": [{"shuffle_into_library": {"together": [cards("hand", who="that_player"), cards("graveyard", who="that_player")]}}]}},
        {"draw": {"who": "agreed", "count": 7}}, {"exile": "this"})},
    "Sasaya, Orochi Ascendant": {"58b3e7": [activated(["reveal_hand"], {"if": {"is": some(cards("hand", LAND), 7), "then": [{"transform": "this"}]}})]},
    "Sasaya's Essence": {"4b31c6": [when({"taps_for_mana": {"who": "any", "what": every(LAND, YOURS)}}, {"add_mana": {"of": "produced", "times": {
        "count": every(LAND, YOURS, {"not": {"is": "that"}}, {"shares": {"what": "name", "with": "that"}})}, "mixed": True}})]},
    "Bioessence Hydra": {
        "37c3d5": [{"enters_with": {"counters": [[COUNTER, {"counters_on": {"on": {"each": every(PLANESWALKER, YOURS)}, "kind": "loyalty"}}]]}}],
        "9c2c78": [when({"gets_counters": {"what": every(PLANESWALKER, YOURS), "kind": "loyalty"}},
                        {"put_counters": {"on": "this", "kind": COUNTER, "count": "that_much"}}, one_or_more=True)]},
    "Skeletal Swarming": {"828bf4": [{"static": {"affects": every({"subtype": "Skeleton"}, YOURS), "gives": [
        {"add_keyword": "trample"}, {"rule": "must_attack"}, {"add_pt": [minus({"count": every({"subtype": "Skeleton"}, YOURS)}, 1), 0]}]}}]},
    "Trench Gorger": {"1f0463": [when({"enters": "this"}, {"may": {"do": [
        {"pick": {"from": cards("library"), "what": LAND, "search": True, "any_number": True}}, {"exile": "picked"}, {"shuffle": "searched"},
        modify("this", {"set_pt": [number_of("picked")] * 2}, until="forever")]}})]},
    "Blazing Salvo": {"434857": {**unless_hurt(5, {"damage": {"amount": 3, "to": FIRST}}), "targets": [permanent(CREATURE)]}},
    "Molten Influence": {"1b5936": {**unless_hurt(4, {"counter": FIRST}), "targets": [target({"spell": INSTANT_OR_SORCERY})]}},
    "Dwarven Driller": {"7d3e7c": [{"activated": {"cost": ["tap"], "do": {**unless_hurt(2, {"destroy": FIRST}), "targets": [permanent(LAND)]}}}]},
    "Ultra Magnus, Tactician": {"303dc8": [when(
        {"attacks": "this"}, {"pick": {"from": cards("hand"), "what": every(ARTIFACT, CREATURE), "up_to": True}},
        {"put_onto_battlefield": {"what": "picked", "tapped": True, "attacking": True}},
        {"if": {"is": "done", "then": [{"later": {"when": {"step_begins": {"step": "end_combat", "whose": "any"}}, "do": [{"transform": "this"}]}}]}})]},
    "Ultra Magnus, Armored Carrier": {"17b719": [when(
        {"attacks": "this"}, modify({"each": every(CREATURE, "attacking", YOURS)}, {"add_keyword": "indestructible"}),
        {"if": {"is": {"at_least": [{"power_of": {"each": every(CREATURE, "attacking", YOURS)}}, 8]}, "then": [{"transform": "this"}]}})]},
    # What the gain can't go beyond is counted before the damage.
    "Drain Life": {
        "381541": [{"card": {"additional_costs": [{"x_of": ["B"]}]}}],
        "f9d054": body(
            {"choose": {"what": {"number": [MOST_TO_DRAIN, MOST_TO_DRAIN]}}}, {"damage": {"amount": "x", "to": FIRST}},
            {"gain_life": {"amount": lowest_of({"done_to": "affected"}, "chosen_number")}}, targets=[target("any_target")])},
    "Commander Spock": {"4ee49d": [when(
        {"any_of": [{"enters": "this"}, {"attacks": "this"}]}, {"reveal": top()}, {"pick": {"from": "last"}},
        {"if": {"is": {"matches": ["picked", LAND]},
                "then": [{"may": {"do": [{"put_onto_battlefield": {"what": "picked", "tapped": True}}]}}],
                "else": [{"cast": {"what": "picked", "spell": {"mana_value_at_most": LAND_NAMES}}}]}},
        {"if": {"is": {"matches": [top(), {"is": "picked"}]}, "then": [{"draw": {}}]}})]},
    "Kang the Conqueror": {"dfbc0d": [activated(
        [{"mana": "{5}{U}{U}{U}"}], {"put_counters": {"on": "this", "kind": COUNTER}},
        {"extra_turn_with": {"begins": [rules({"cant_activate": {"what": "any", "called": "power_up", "cards": True}}, who="each_player")]}},
        called="power_up", only_once=True, costs=[{"if": {"matches": ["this", {"this_turn": {"enters": "any"}}]}, "less_cost_of": "this"}])]},
    "Shaun & Rebecca, Agents": {"019125": [activated(["tap"], {"add_mana": {"mana": ["{C}"]}}, {"when_you_do": body({"mill": {"count": 2}})})]},
    "Collision of Realms": {"691ae1": body(
        {"shuffle_into_library": cards("battlefield", CREATURE, "each_player")},
        until_found(CREATURE, who=players(some({"among": {"those": {"moved_to": "library"}, "what": every({"not": "token"}, {"owned_by": "whom"})}}))),
        {"put_onto_battlefield": {"what": "last"}}, BACK_HOME)},
    "Stangg, Echo Warrior": {"5fdda4": [when(
        {"attacks": "this"}, {"create_token": {"token": "legendary 3/4 red and green Human Warrior creature token named Stangg Twin", "tapped": True, "attacking": True}},
        {"pick": {"from": "last", "all": True}},
        {"for_each": {"of": {"attached_to": "this"}, "do": [{"create_copy": {"of": "that", "attached": "picked"}}]}},
        {"later": {"when": ANY_END, "do": [{"sacrifice_objects": {"together": ["picked", "last"]}}]}})]},
    "Absorbing Man": {"26ebc9": [when(
        {"step_begins": {"step": "precombat_main"}}, {"become_copy": {"of": FIRST, "until": "your_next_turn", "except": [
            {"set_name": "Absorbing Man"}, {"add_supertype": "legendary"}, {"set_pt": [4, 4]}, {"add_type": "creature"}, {"add_subtype": "Human"},
            {"add_subtype": "Villain"}, {"add_keyword": "vigilance"}]}},
        targets=[permanent({"any_of": [ARTIFACT, every({"type": "enchantment"}, {"not": {"subtype": "Aura"}}), LAND]}, min=0)])]},
    "Monastery Raid": {"77c4b5": body(
        {"exile": top(instead({"cast_as": "freerunning"}, "x", 2))}, {"may_play": {"what": "last", "until": "end_of_your_next_turn"}})},
    "Viral Spawning": {"9adc7a": [{"in": {"zone": "graveyard", "ability": {"static": {
        "in": ["graveyard"], "affects": "this", "gives": [{"add_keyword": {"flashback": "{2}{G}"}}], "if": CORRUPTED}}}}]},
    "Aetherborn Marauder": {"940a6a": [when({"enters": "this"}, {"move_counters": {
        "from": {"each": every("other", YOURS)}, "to": "this", "kind": COUNTER, "up_to": True}})]},
    "Greenbelt Rampager": {"b5da70": [when(
        {"enters": "this"}, {"if": {"is": {"at_least": [{"player_counters": {"of": "you", "kind": "energy"}}, 2]},
                                    "then": [{"lose_counters": {"who": "you", "kind": "energy", "count": 2}}],
                                    "else": [{"return_to_hand": "this"}, {"get_counters": {"kind": "energy"}}]}})]},
    "Urza's Rage": {"034cca": body(
        {"if": {"is": "kicked", "then": [{"damage": {"amount": 10, "to": FIRST, "for_sure": True}}], "else": [{"damage": {"amount": 3, "to": FIRST}}]}},
        targets=[target("any_target")])},
    "Agonizing Remorse": {"203db4": body(
        {"reveal": HAND_OF_TARGET}, {"pick": {"from": {"together": [cards("hand", {"not": LAND}, who=FIRST), cards("graveyard", who=FIRST)]}}},
        {"exile": "picked"}, {"lose_life": {"amount": 1}}, targets=[target({"player": "opponent"})])},
    "Akim, the Soaring Wind": {"12bddd": [when({"creates": {}}, {"create_token": {"token": "1/1 white Bird creature token with flying"}}, one_or_more=True, nth=1)]},
    "Mercurial Transformation": {"adea26": body(
        {"choose": {"what": {"word": ["1/1 Frog", "4/4 Octopus"]}}},
        *({"if": {"is": {"chose": f"{n}/{n} {kind}"}, "then": [modify(
            FIRST, "lose_all_abilities", {"set_types": ["creature"]}, {"set_creature_types": [kind]}, {"set_colors": ["U"]}, {"set_pt": [n, n]})]}}
          for n, kind in ((1, "Frog"), (4, "Octopus"))), targets=[permanent({"not": LAND})])},
    "Case of the Gateway Express": {"5c73fd": [when(
        {"enters": "this"}, {"damage": {"amount": 1, "from": {"each": every(CREATURE, YOURS)}, "each": True, "to": FIRST}},
        targets=[permanent(CREATURE, {"not": YOURS})])]},
    "Allure of the Unknown": {"fb1776": body(
        {"reveal": top(6)}, {"choose": {"what": {"player": "each_opponent"}}}, {"pick": {"who": "chosen_player", "from": "last", "what": {"not": LAND}, "count": 1}},
        {"exile": "picked"}, {"return_to_hand": "rest"}, {"cast": {"who": "chosen_player", "what": "picked"}})},
    "Starfleet Academy": {"ffdb50": [activated([{"mana": "{5}"}, "tap"], {"add_mana": {
        "mana": ["{W}", "{U}", "{B}", "{R}", "{G}"],
        "times": {"kinds": {"of": {"each": every(CREATURE, YOURS, {"not": {"subtype": "Borg"}})}, "what": "creature_type"}}}})]},
    "Elite Arcanist": {
        "50f079": [when({"enters": "this"}, {"pick": {"from": cards("hand"), "what": {"type": "instant"}, "up_to": True}}, {"exile": "picked"})],
        "4f73e8": [activated([{"its_mana": {"of": EXILED_WITH_THIS, "as_generic": True}}, "tap"], {"copy_cards": {"what": EXILED_WITH_THIS}}, {"cast": {"what": "last"}})]},
    "Faces of the Past": {"000fe5": [when(
        {"dies": CREATURE}, {"choose": {"what": {"word": ["tap", "untap"]}}},
        {"if": {"is": {"chose": "tap"}, "then": [{"tap": {"each": every(CREATURE, {"shares": {"what": "creature_type", "with": "that"}})}}],
                "else": [{"untap": {"each": every(CREATURE, {"shares": {"what": "creature_type", "with": "that"}})}}]}})]},
    "Vesuvan Doppelganger": {"3c9e71": [{"enters_as_copy": {"of": CREATURE, "except": [{"set_colors": ["U"]}, {"add_ability": when(
        {"step_begins": {"step": "upkeep"}}, {"may": {"do": [{"become_copy": {"what": "this", "of": FIRST, "except": [{"set_colors": ["U"]}, "this_ability"]}}]}},
        targets=[permanent(CREATURE)])}]}}]},
    "Boom Box": {"2fa001": [activated([{"mana": "{6}"}, "tap", "sacrifice_this"], {"destroy": {"together": [FIRST, SECOND, {"target": 2}]}},
                                      targets=[permanent(f, min=0) for f in (ARTIFACT, CREATURE, LAND)])]},
    "Path of Mettle": {
        "109827": [when({"enters": "this"}, {"damage": {"amount": 1, "to": {"each": every(CREATURE, {"not": SKILLED})}}})],
        "34d680": [when({"attack_with": {"what": every(CREATURE, SKILLED), "at_least": 2}}, {"transform": "this"})]},
    "Metzali, Tower of Triumph": {"b2ca1c": [activated(
        [{"mana": "{2}{W}"}, "tap"], {"pick": {"from": {"each": every(CREATURE, {"this_turn": {"attacks": "any"}})}, "random": True}}, {"destroy": "picked"})]},
    "Slimefoot's Survey": {"045417": body(
        {"pick": {"from": cards("library"), "what": LANDS_OF_BASIC_TYPES, "search": True, "count": 2, "up_to": True}},
        {"put_onto_battlefield": {"what": "picked", "tapped": True}}, {"shuffle": "searched"},
        {"pick": {"from": top(DOMAIN), "up_to": True}}, BACK_HOME)},
    "Kaust, Eyes of the Glade": {
        "0424f4": [when({"deals_damage": {"source": every(CREATURE, YOURS, {"this_turn": {"turned_face_up": "any"}}), "to": "player", "combat_only": True}}, {"draw": {}})],
        "cc43bc": [activated(["tap"], {"turn_face_up": FIRST}, targets=[permanent(CREATURE, "face_down", "attacking", YOURS)])]},
    "The Fantastic Four": {"8feca2": [{"triggered": {
        "when": {"any_of": [{"enters": "this"}, {"casts_spell": {"who": "you", "what": {"any_of": [
            exactly("power", 4), exactly("mana_value", 4), {"all": [{"toughness_at_most": 4}, {"not": {"toughness_at_most": 3}}]}]}}}]},
        "do": {"modes": [
            {"effects": [{"create_token": {"token": "0/4 colorless Wall creature token with defender"}}]},
            {"effects": [{"damage": {"amount": 3, "to": "each_opponent"}}]},
            {"targets": [permanent(CREATURE)], "effects": [{"put_counters": {"on": FIRST, "kind": COUNTER, "count": 2}}]},
            {"effects": [{"draw": {}}]}], "choose": 1, "unchosen": "this_turn"}}}]},
    "The Neutrinos": {"ae54c8": [when(
        {"attacks": "this"}, {"exile": FIRST}, {"put_onto_battlefield": {"what": "last", "yours": True, "tapped": True, "attacking": True}},
        targets=[permanent(CREATURE, {"owner": "you"}, min=0)])]},
    "Whispering Snitch": {"fb4ea4": [when({"surveils": "you"}, {"damage": {"amount": 1, "to": "each_opponent"}}, {"gain_life": {"amount": 1}}, nth=1)]},
    "Hellish Sideswipe": {"ac1910": body(
        {"destroy": FIRST}, {"if": {"is": {"matches": ["paid", VEHICLE]}, "then": [{"draw": {}}]}}, targets=[permanent({"any_of": [CREATURE, VEHICLE]})])},
    "Xathrid Gorgon": {"481e74": [activated(
        [{"mana": "{2}{B}"}, "tap"], {"put_counters": {"on": FIRST, "kind": "petrification"}},
        modify(FIRST, {"add_keyword": "defender"}, {"set_colors": []}, {"add_type": "artifact"}, {"rule": "cant_activate"}, until="forever"),
        targets=[permanent(CREATURE)])]},
    "Tetsuo, Imperial Champion": {"aff870": [{"triggered": {"when": {"attacks": "this"}, "if": {"matches": ["this", EQUIPPED]}, "do": {"modes": [
        {"targets": [target("any_target")], "effects": [{"damage": {"amount": GREATEST_GEAR, "to": FIRST}}]},
        {"effects": [{"cast": {"what": cards("hand", INSTANT_OR_SORCERY), "spell": every(INSTANT_OR_SORCERY, {"mana_value_at_most": GREATEST_GEAR})}}]}],
        "choose": 1}}}]},
    "Dutiful Knowledge Seeker": {"bdb289": [when({"moves": {"what": "any", "to": "library"}}, {"put_counters": {"on": "this", "kind": COUNTER}}, one_or_more=True)]},
    "Phylactery Lich": {
        "dd74a5": [{"as_enters": [{"pick": {"from": {"each": every(ARTIFACT, YOURS)}}}, {"put_counters": {"on": "picked", "kind": "phylactery"}}]}],
        "789f98": [when({"state": {"not": have({"where": {"at_least": [{"counters_on": {"on": "whom", "kind": "phylactery"}}, 1]}})}}, {"sacrifice_objects": "this"})]},
    "Muse Vortex": {"2324fb": body(
        {"exile": top("x")}, {"cast": {"what": "last", "spell": every(INSTANT_OR_SORCERY, {"mana_value_at_most": "x"}), "count": 1, "rest": True}},
        {"pick": {"from": "rest", "what": INSTANT_OR_SORCERY, "all": True}}, {"return_to_hand": "picked"}, BACK_HOME)},
    "Lymph Sliver": {"e5ef02": [{"static": {"affects": every(CREATURE, {"subtype": "Sliver"}), "gives": [
        {"add_ability": {"change_damage": {"to": {"permanents": "this"}, "prevent": 1}}}]}}]},
    "Aphetto Dredging": {"11ffb8": body({"return_to_hand": FIRST}, targets=[grave(CREATURE, min=0, max=3, limit={"same": "creature_type"})])},
    "Thought Sponge": {
        "49ac06": [{"enters_with": {"counters": [[COUNTER, {"highest": {"among": "each_opponent", "value": {"happened_to": {"what": {"draws": "any"}, "who": "that_player"}}}}]]}}],
        "a71ef2": [when({"dies": "this"}, {"draw": {"count": {"power_of": "this"}}})]},
    "Courier of Comestibles": {"cca908": [when({"enters": "this"}, {"may": {"do": [
        {"pick": {"from": cards("library"), "what": {"subtype": "Food"}, "search": True, "up_to": True, "reveal": True}}, {"return_to_hand": "picked"},
        {"shuffle": "searched"}, {"if": {"is": {"not": some("picked")}, "then": [{"create_token": {"token": "Food"}}]}}],
        "otherwise": [{"create_token": {"token": "Food"}}]}})]},
    "Grozoth": {"180a00": [when({"enters": "this"}, {"may": {"do": [
        {"pick": {"from": cards("library"), "what": exactly("mana_value", 9), "search": True, "any_number": True, "reveal": True}},
        {"return_to_hand": "picked"}, {"shuffle": "searched"}]}})]},
    "Skull Rend": {"c94d7b": body({"damage": {"amount": 2, "to": "each_opponent"}}, {"discard": {"who": "each_opponent", "count": 2, "random": True}})},
    "Skullcage": {"ee285a": [when({"step_begins": {"step": "upkeep", "whose": "opponent"}}, {"if": {
        "is": {"not": {"all": [{"at_least": [{"hand_size_of": "that_player"}, 3]}, {"at_least": [4, {"hand_size_of": "that_player"}]}]}},
        "then": [{"damage": {"amount": 2, "to": "that_player"}}]}})]},
    "Hedonist's Trove": {
        "045dc5": [{"play_from": {"zone": "exile", "what": every("exiled_with_this", LAND)}}],
        "5e5716": [rules({"may_play": {"from": "exile", "what": every("exiled_with_this", {"not": LAND}), "anyones": True, "once": True}})]},
    "Conduit of Storms": {"f9e37c": [when({"attacks": "this"}, {"later": {"when": MAIN, "until": "end_of_turn", "do": [{"add_mana": {"mana": ["{R}"]}}]}})]},
    "Conduit of Emrakul": {"10dfd5": [when({"attacks": "this"}, {"later": {"when": MAIN, "until": "end_of_turn", "do": [{"add_mana": {"mana": ["{C}{C}"]}}]}})]},
    "Medomai's Prophecy": {
        "ce6bbd": [when({"chapter": [3]}, {"if": {"is": {"not": did({"casts_spell": {"who": "you", "what": {"chosen": "name"}}})},
                                                  "then": [once_cast({"chosen": "name"}, {"draw": {"count": 2}})]}})],
        "fa482b": [when({"chapter": [4]}, {"look_at": top(who="each_player")})]},
    "Compel Brutality": {"2036a2": {"modes": [
        {"targets": [permanent(CREATURE, YOURS), MINE_OR_THEIRS], "effects": [{"damage": {"amount": {"power_of": FIRST}, "from": FIRST, "to": SECOND}}]},
        {"targets": [permanent(PLANESWALKER, YOURS), MINE_OR_THEIRS],
         "effects": [{"damage": {"amount": {"counters_on": {"on": FIRST, "kind": "loyalty"}}, "from": FIRST, "to": SECOND}}]}], "choose": 1}},
    "Deem Inferior": {
        "e68a6f": [{"change_cost": {"spells": "this", "by": {"times": [-1, {"happened": {"draws": "you"}}]}}}],
        "06a1f8": body({"choose": {"who": {"owner_of": FIRST}, "what": {"word": ["second from the top", "bottom"]}}},
                       {"if": {"is": {"chose": "bottom"}, "then": [{"put_on_library": {"what": FIRST, "bottom": True}}], "else": [{"put_on_library": {"what": FIRST, "under": 1}}]}},
                       targets=[permanent({"not": LAND})])},
    "Autarch Mammoth": {"722457": [when(
        {"any_of": [{"enters": "this"}, {"attacks": every("this", {"marked": "saddled"})}]}, {"create_token": {"token": "3/3 green Elephant creature token"}})]},
    "Rhuk, Hexgold Nabber": {"4c9924": [when(
        {"any_of": [{"attacks": every(CREATURE, YOURS, "other", EQUIPPED)}, {"dies": every(CREATURE, YOURS, "other", EQUIPPED)}]},
        {"may": {"do": [{"attach": {"what": {"among": {"those": {"attached_to": "that"}, "what": EQUIPMENT}}, "to": "this"}}]}})]},
    "Briarbridge Patrol": {
        "b3d3f7": [when({"deals_damage": {"source": "this", "to": "creature"}}, {"action": "investigate"}, one_or_more=True)],
        "12d0d0": [when(ANY_END, {"pick": {"from": cards("hand"), "what": CREATURE, "up_to": True}}, {"put_onto_battlefield": {"what": "picked"}},
                        **{"if": did({"sacrifices": {"who": "you", "what": {"subtype": "Clue"}}}, 3)})]},
    "Adipose Offspring": {"262337": [when({"enters": "this"}, {"create_token": {
        "token": "2/2 white Alien creature token", "count": instead({"cast_as": "emerge"}, {"toughness_of": "paid"}, 1)}})]},
    "Moonveil Regent": {"d5caad": [when({"casts_spell": {"who": "you"}}, {"may": {"do": [
        {"discard_cards": cards("hand")}, {"draw": {"count": {"kinds": {"of": "that", "what": "color"}}}}]}})]},
}
