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

# Monstrosity X, where X is what was rolled.
MONSTROUS = {"if": {"is": {"not": {"matches": ["this", {"marked": "monstrous"}]}}, "then": [
    {"put_counters": {"on": "this", "kind": "+1/+1", "count": "rolled"}},
    {"modify": {"what": "this", "gives": [{"mark": "monstrous"}], "until": "forever"}}]}}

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
        {"may": {"who": {"controller_of": "that"}, "do": [{"tap": "that"}], "otherwise": [
            "create a 1/1 white Vampire creature token with lifelink"]}})]},
    "Muldrotha, the Gravetide": {"902608": [
        rules(*({"may_play": {"from": "graveyard", "what": {"type": x}, "once": True}} for x in PERMANENT_TYPES), **{"if": "your_turn"})]},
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
        "f2c335": [rules({"activates_as_instant": {"called": "equip"}}, **{"if": "your_turn"})],
        "3c8397": [{"change_cost": {"abilities": "any", "called": "equip", "instead": "{0}", "if": {"all": ["your_turn", {"not": {
            "at_least": [{"happened": {"activates": {"who": "you", "of": "any", "called": "equip"}}}, 1]}}]}}}]},
    "Ezuri's Predation": {"c8bdb4": body(
        {"pick": {"from": {"each": every(CREATURE, THEIRS)}, "all": True}},
        "create a 4/4 green Phyrexian Beast creature token for each creature your opponents control",
        {"fight_each": {"each": "last", "different": "picked"}})},
    "Steel Hellkite": {"c979e5": [{"activated": {"cost": [{"mana": "{X}"}], "once_per_turn": True, "do": body(
        {"destroy": {"each": every({"not": LAND}, {"mana_value_at_least": "x"}, {"mana_value_at_most": "x"}, {"controlled_by": {"players_who": [
            "each_player", {"at_least": [{"happened_to": {"what": {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, "who": "whom"}}, 1]}]}})}})}}]},
    "Full Throttle": {"80e027": [], "561883": body(
        {"extra_phases": ["combat", "combat"]},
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
        targets=[target("any_target", min={"plus": [1, {"times_paid": "multikicker"}]}, max={"plus": [1, {"times_paid": "multikicker"}]})])},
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
        {"damage": {"amount": {"count_sel": "last"}, "to": "each_opponent"}},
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
        **{"if": {"not": {"matches": ["that", {"this_turn": {"casts_spell": {"who": "you", "what": {"cast_from": ["hand"]}}}}]}}})]},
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
    "Tecutlan, the Searing Rift": {
        "89748a": [activated(["tap"], {"add_mana": {"mana": ["{R}"], "rule": {"to": PERMANENT_CARD, "when_spent": body({"action": {"discover": {"mana_value_of": "that"}}})}}})],
        "016292": []},
    "Extraplanar Lens": {"66382f": [when(
        {"taps_for_mana": {"what": every(LAND, {"shares": {"what": "name", "with": cards("exile", "exiled_with_this", "each_player")}})}},
        {"add_mana": {"of": "produced", "who": "that_player"}})]},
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
                        **{"if": {"not": {"at_least": [{"count": {"attacking_player": "you"}}, 1]}}})]},
    "Karazikar, the Eye Tyrant": {"89bb06": [when(
        attacks_player(THEIRS, "opponent"), {"draw": {"who": {"together": ["you", ATTACKER]}}}, {"lose_life": {"who": {"together": ["you", ATTACKER]}, "amount": 1}},
        one_or_more=True)]},
    "Ellie, Brick Master": {"920f14": [when(
        attacks_player("any", "opponent"),
        {"create_token": {"token": "1/1 black Fungus Zombie creature token named Cordyceps Infected", "who": ATTACKER, "tapped": True, "attacking": {"player": "that_player"}}}, one_or_more=True)]},
    "Combat Calligrapher": {"670eb5": [when(
        attacks_player("any", "opponent"),
        {"create_token": {"token": "2/1 white and black Inkling creature token with flying", "who": ATTACKER, "tapped": True, "attacking": {"player": "that_player"}}}, one_or_more=True)]},
    "Suppressor Skyguard": {"85c716": [when(
        attacks_player("any", "you"), {"change_damage": {"how": {"to": "you", "combat": True, "prevent": "that_much"}, "until": "end_of_combat"}}, one_or_more=True,
        **{"if": {"at_least": [{"count_sel": {"except": ["each_opponent", {"together": [ATTACKER, "attacked_players"]}]}}, 1]}})]},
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
}
