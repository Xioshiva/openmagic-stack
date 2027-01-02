"""Definitions for single lines of cards, see by_hand.py: cards of rank 14,000 to 20,000."""
from hand_rare import *  # noqa: F403, and with it the short words of hand_cards.py


def if_(condition, *then, otherwise=()):
    return {"if": {"is": condition, "then": list(then), **({"else": list(otherwise)} if otherwise else {})}}


def may(*do, **more):
    return {"may": {"do": list(do), **more}}


def pay(cost, *then, **more):
    return {"pay": {"cost": cost, "then": list(then), **more}}


def put(on, n=1, kind="+1/+1"):
    return {"put_counters": {"on": on, "kind": kind, **({"count": n} if n != 1 else {})}}


def pick(among, what=None, **more):
    return {"pick": {"from": among, **({"what": what} if what else {}), **more}}


def count(*filters):
    return {"count": every(*filters)}


def at_least(value, n=1):
    return {"at_least": [value, n]}


def greatest(of, what="power"):
    return {"greatest": {"of": of, "what": what}}


def each(*filters):
    return {"each": every(*filters)}


def theirs(who, *filters):
    """What this player controls."""
    return {"each": every(*filters, {"controlled_by": who})}


def damage(n, to, **more):
    return {"damage": {"amount": n, "to": to, **more}}


def token(what, **more):
    return {"create_token": {"token": what, **more}}


def among(those, *filters):
    return {"among": {"those": those, "what": every(*filters)}}


def flashback(what, cost):
    """ "gains flashback until end of turn" """
    return modify(what, {"add_keyword": {"flashback": cost}})


SUSPENDED = every({"has_counter": "time"}, {"has_keyword": "suspend"})
SADDLED = {"matches": ["this", {"marked": "saddled"}]}
GRAVE_SPELL = {"card_in": {"zone": "graveyard", "filter": every(INSTANT_OR_SORCERY, {"owner": "you"})}}
X_X = {"set_pt": ["x", "x"]}

def x_is(n):
    """ "If X is 2 ... if X is 4 or more, do all of the above" """
    return {"any_of": [{"all": equal("x", n)}, at_least("x", 4)]}

COMBAT_HIT = {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}
MILLED_ENOUGH = {"at_least": [{"kinds": {"of": cards("graveyard"), "what": "card_type"}}, 4]}
TYPELESS = {"at_least": [{"count_sel": cards("graveyard")}, 7]}
FREE_MV_2 = every(INSTANT_OR_SORCERY, {"mana_value_at_least": 1}, {"mana_value_at_most": 2})
DINOSAURS = greatest(each({"subtype": "Dinosaur"}, YOURS))
ALLIES = every(CREATURE, {"subtype": "Ally"}, YOURS)


def counters_here(n):
    return {"if": at_least({"counters_on": {"on": "this"}}, n)}

def another_opponents(*filters):
    """Of another opponent than the one whose permanent that spell targets."""
    return every(*filters, {"could_be_target_of": "that"}, {"controlled_by": {"except": ["each_opponent", {"controller_of": {"targets_of": "that"}}]}})


EACH_COMBAT = {"step_begins": {"step": "begin_combat", "whose": "any"}}
EQUIPPED = {"has_attached": {"subtype": "Equipment"}}
BASIC_SPHERE_LOCUS = every(LAND, {"any_of": [{"supertype": "basic"}, {"subtype": "Sphere"}, {"subtype": "Locus"}]})
IN_THE_HAND = ["it is in the hand", "it isn't in the hand"]
NAMED_ONES = at_least({"count_sel": cards("hand", {"chosen": "name"})})


def loyalty(n, *effects, targets=None):
    return [activated([{"loyalty": n}], *effects, targets=targets)]


def of_chosen_color(to):
    return [{"choose": {"what": "color"}}, {"change_damage": {"how": {"from": {"chosen": "color"}, "to": to, "prevent": "that_much"}}}]

FRIENDS = {"players_who": ["each_player", {"are_among": ["whom", "chosen_player"]}]}
FOES = {"players_who": ["each_player", {"not": {"are_among": ["whom", "chosen_player"]}}]}
FRIEND_OR_FOE = {"choose": {"what": {"player": "each_player"}, "count": 0, "or_more": True}}
REST_TO_BOTTOM = {"put_on_library": {"what": "rest", "bottom": True, "random": True}}


def as_borg(what):
    """ "assimilate target creature card": it comes to you as a Borg """
    return {"put_onto_battlefield": {"what": what, "yours": True, "counters": [["+1/+1", 1]], "gives": [{"add_type": "artifact"}, {"add_type": "creature"}, {"set_creature_types": ["Borg"]}]}}


def weakens(what, n):
    return modify(what, {"add_pt": [-n, -n]})


def grimdancer(a, b):
    return if_({"chose": f"{a} and {b}"}, {"enter": {"counters": [[a, 1], [b, 1]]}})


def grows_by_grave(k):
    """ "a flying counter on any creature you control if a creature card in your graveyard has flying" """
    return if_(at_least({"count_sel": cards("graveyard", every(CREATURE, {"keyword": k}))}), pick(each(CREATURE, YOURS)), put("picked", 1, k), {"add_up": {"done_to": "picked"}})

def hippo(color, keyword, *theirs):
    return [activated([{"mana": "{%s}" % color}], modify("this", {"add_keyword": keyword}), *theirs, targets=[AN_OPPONENT])]

def stronger(a, b):
    return {"at_least": [{"power_of": a}, {"plus": [{"power_of": b}, 1]}]}


MOUNT_OR_VEHICLE = {"any_of": [{"subtype": "Mount"}, {"subtype": "Vehicle"}]}
DOCTOR = {"subtype": "Doctor"}
LOOK_OR_CAST = {"any_of": [INSTANT_OR_SORCERY, "has_adventure"]}
STUN = {"put_counters": {"on": "picked", "kind": "stun"}}


def beast(p, t, kind, keyword):
    return body(modify(FIRST, {"set_pt": [p, t]}, {"set_creature_types": [kind]}, {"add_keyword": keyword}), targets=[permanent(CREATURE, YOURS)])


def either_way(a, b):
    """The difference, whichever is more."""
    return {"if": {"is": {"at_least": [a, b]}, "then": {"plus": [a, {"times": [-1, b]}]}, "else": {"plus": [b, {"times": [-1, a]}]}}}

def equals_chosen(of):
    return {"where": {"all": equal({of: "whom"}, "chosen_number")}}


def succession(side, chooser="that_player"):
    """Each player gets a permanent of the next one on this side, all at the same time."""
    return {"for_each": {"of": {"starting_with": "you"}, "do": [
        pick(theirs({side: "that_player"}, NONLAND if chooser == "you" else CREATURE, {"not": {"marked": "handed over"}}), who=chooser),
        {"give_control": {"what": "picked", "to": "that_player", "until": "forever"}}, modify("picked", {"mark": "handed over"}, until="forever")]}}


DONE_HANDING = {"unmark": {"what": {"each": {"marked": "handed over"}}, "word": "handed over"}}
SECTORS = ["alpha sector", "beta sector", "gamma sector"]


def in_sector(do):
    """The same with the creatures of the sector of your choice."""
    return [{"choose": {"what": {"word": SECTORS}}}, *(if_({"chose": s}, do(each(CREATURE, {"marked": s}))) for s in SECTORS)]

KEYWORDS = ["flying", "first_strike", "double_strike", "deathtouch", "haste", "hexproof", "indestructible", "lifelink", "menace", "reach", "trample", "vigilance"]
COMMUNICATORS = count(OTHER_CREATURE, {"has_attached": {"subtype": "Communicator"}})

# "the greatest power and/or toughness among other creatures you control"
GREATEST_OF_BOTH = {"if": {"is": {"at_least": [greatest(each(OTHER_CREATURE)), greatest(each(OTHER_CREATURE), "toughness")]}, "then": greatest(each(OTHER_CREATURE)), "else": greatest(each(OTHER_CREATURE), "toughness")}}
ICY = {"matches": ["this", {"has_counter": "ice"}]}
OMENS = {"counters_on": {"on": "this", "kind": "omen"}}
RICHEST = {"players_who": ["each_player", {"at_least": [{"life_of": "whom"}, {"highest": {"among": "each_player", "value": {"life_of": "that_player"}}}]}]}
SMALL = {"where": {"at_least": [5, {"plus": [{"power_of": "whom"}, {"toughness_of": "whom"}]}]}}

EVIDENCE = {"named": "collects evidence"}
PROCESSED = {"put": {"what": {"owner": "opponent"}, "count": 2, "from": "exile", "to": "graveyard", "anyones": True}}


def lying(what="any", who="you"):
    """Cards in a graveyard, without targets."""
    return {"cards_in": {"zone": "graveyard", "who": who, "filter": what}}

def copies_next(n):
    """Copies the next small instant or sorcery spell of this turn."""
    small = every(INSTANT_OR_SORCERY, {"mana_value_at_most": 2})
    return [{"later": {"when": {"casts_spell": {"what": small}}, "until": "end_of_turn", "do": [{"copy_spell": {"what": "that", "count": n}}]}}]

HERE = {"matches": ["this", "on_battlefield"]}
BURIED = {"matches": ["this", {"in_zone": "graveyard"}]}

TOPMOST = among("last", {"mana_value_at_least": {"greatest": {"of": "last", "what": "mana_value"}}})
DELAYED = {"matches": ["last", {"in_zone": "exile"}]}

from hand_more import IN_ITS_MATERIALS, craft

CARDS = {
    "Viashino Heretic": {"8ae682": [activated([{"mana": "{1}{R}"}, "tap"], {"destroy": FIRST}, damage({"mana_value_of": FIRST}, {"controller_of": FIRST}), targets=[permanent(ARTIFACT)])]},
    "Delif's Cone": {"bb2e41": [activated(["tap", "sacrifice_this"], {"later": {"when": {"unblocked": {"is": FIRST}}, "until": "end_of_turn", "do": [
        may({"gain_life": {"amount": {"power_of": "that"}}}, modify("that", {"rule": "no_combat_damage"}))]}}, targets=[permanent(CREATURE, YOURS)])]},
    "Aradesh, the Founder": {"681922": [when({"attacks": every(CREATURE, YOURS)}, modify("that", {"add_keyword": "double_strike"}), if_(at_least({"power_of": "that"}, 4), {"draw": {}}),
        **{"if": {"this_combat": did({"does": {"who": "any", "what": {"is": "that"}, "word": "enlists"}})}})]},
    "Multiple Choice": {"1069b5": body(if_(x_is(1), {"scry": 1}, {"draw": {}})), "4fdee6": body(if_(x_is(2), may({"choose": {"what": {"player": "each_player"}}},
        pick(theirs("chosen_player", CREATURE), who="chosen_player"), {"return_to_hand": "picked"}))), "83ab0f": body(if_(x_is(3), token("4/4 blue and red Elemental creature token"))), "f6ad1f": []},
    "Xira, the Golden Sting": {"e811dd": [when({"attacks": "this"}, put(FIRST, kind="egg"), {"later": {"when": {"dies": {"is": FIRST}}, "if": {"matches": ["that", {"has_counter": "egg"}]},
        "do": [{"draw": {}}, token("1/1 black Insect creature token with flying")]}}, targets=[permanent(CREATURE, "other", {"not": {"has_counter": "egg"}})])]},
    "Izzet Chemister": {"d97ac2": [activated([{"mana": "{1}{R}"}, "tap", "sacrifice_this"], {"cast": {"what": WITH_THIS}})]},
    "Hawkeye, Master Marksman": {"0f2e01": [when({"becomes_tapped": "this"}, pay([{"mana": "{X}"}, {"x_at_most": 3}, "nonzero_x"], {"when_you_do": {"choose": "x", "at_least": 1, "or_none": True, "modes": [
        body(modify(FIRST, {"rule": "cant_block"}), targets=[permanent(CREATURE)]), body(damage(2, FIRST), targets=[ANY_PLAYER]), body({"discard": {}}, {"draw": {}})]}}))]},
    "Kraven the Hunter": {"f85102": [static(every(CREATURE, THEIRS, {"where": at_least({"power_of": "whom"}, greatest(theirs({"controller_of": "whom"}, CREATURE)))}), {"late_mark": "strongest"}),
        when({"dies": every(CREATURE, THEIRS, {"marked": "strongest"})}, {"draw": {}}, put("this"))]},
    "Mimeoplasm, Revered One": {"b1d332": [{"as_enters": [pick(cards("graveyard", CREATURE), count="x", up_to=True), {"exile": "picked"}, {"enter": {"counters": [["+1/+1", {"times": [3, {"count_sel": "picked"}]}]]}}]}],
        "b2fdc2": [activated([{"mana": "{2}"}], {"become_copy": {"of": FIRST, "except": [{"set_pt": [0, 0]}, "this_ability"]}}, targets=[target({"card_in": {"zone": "exile", "filter": every(CREATURE, "exiled_with_this")}})])]},
    "Radiate": {"bd44c8": body({"copy_spell": {"what": FIRST, "new_targets": False, "aimed_at": {"together": [{"each": every({"could_be_target_of": FIRST}, {"not": {"is": {"targets_of": FIRST}}})}, {"except": ["each_player", {"targets_of": FIRST}]}]}}},
        targets=[target({"spell": every(INSTANT_OR_SORCERY, "single_target", {"targets_only": {"any_of": [{"permanent": "any"}, {"player": "any"}]}})})])},
    "Templar Knight": {"a5745a": [activated([{"mana": "{W}"}, {"tap_others": {"what": every(CREATURE, YOURS, "attacking", {"named": "Templar Knight"}), "count": 5}}],
        {"search": {"what": every(ARTIFACT, {"supertype": "legendary"}), "to": "battlefield"}})]},
    "Morality Shift": {"735c2c": body({"note_objects": cards("graveyard")}, {"put_into_graveyard": cards("library")}, {"put_on_library": {"what": cards("graveyard", "noted"), "random": True}}, {"shuffle": "you"})},
    "Magosi, the Waterveil": {"ace531": [activated(["tap", {"remove_counters": {"kind": "eon"}}, "return_this"], {"extra_turn": "you"})]},
    "Dust Animus": {"ad1ea2": [{"enters_with": {"counters": [["+1/+1", 2], ["lifelink", 1]], "if": at_least(count(LAND, YOURS, {"not": "tapped"}), 5)}}]},
    "Amy Pond": {"88cb8e": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, pick(cards("exile", SUSPENDED)), {"remove_counters": {"from": "picked", "kind": "time", "count": "that_much", "up_to": True}})]},
    "Predatory Impetus": {"fd1803": [static("host", {"add_pt": [3, 3]}, {"combat": {"must_be_blocked": "any"}}, {"combat": "goaded"})]},
    "Deliver Unto Evil": {"16f672": body(if_(at_least(count({"type": "planeswalker"}, {"subtype": "Bolas"}, YOURS)), {"return_to_hand": FIRST}, otherwise=[
        {"choose": {"what": {"player": "each_opponent"}}}, pick(FIRST, who="chosen_player", count=2), {"return_to_hand": "rest"}]), targets=[grave(min=0, max=4)]), "3e5114": body({"exile": "this"})},
    "Nazahn, Revered Bladesmith": {"6aa6c5": [when({"enters": "this"}, pick(cards("library"), {"subtype": "Equipment"}, search=True, up_to=True, reveal=True),
        if_({"matches": ["picked", {"named": "Hammer of Nazahn"}]}, {"put_onto_battlefield": {"what": "picked"}}, otherwise=[{"return_to_hand": "picked"}]), {"shuffle": "you"})]},
    "Wolverine, Fierce Fighter": {"2d3b6d": [{"change_damage": {"to": {"permanents": "this"}, "heals": True}}]},
    "Fires of Mount Doom": {"2b6a88": [when({"enters": "this"}, damage(2, FIRST), {"destroy": {"each": every({"subtype": "Equipment"}, {"attached_to": FIRST})}}, targets=[permanent(CREATURE, THEIRS)])],
        "38412c": [activated([{"mana": "{2}{R}"}], {"exile": top()}, {"may_play": {"what": "last"}}, {"later": {"when": {"any_of": [
            {"casts_spell": {"who": "you", "what": {"was": "last"}}}, {"plays_land": {"who": "you", "what": {"was": "last"}}}]}, "until": "end_of_turn", "do": [damage(2, "each_player")]}})]},
    "Veteran Ice Climber": {"954b89": [when({"attacks": "this"}, {"mill": {"who": FIRST, "count": {"power_of": "this"}}}, targets=[target({"player": "any"}, min=0)])]},
    "Stitcher Geralf": {"6e0c07": [activated([{"mana": "{2}{U}"}, "tap"], {"mill": {"who": "each_player", "count": 3}}, pick(among("last", CREATURE, {"in_zone": "graveyard"}), count=2, up_to=True), {"exile": "picked"},
        token("0/0 blue Zombie creature token", **{"except": [{"set_pt": [{"power_of": "picked"}, {"power_of": "picked"}]}]}))]},
    "Gideon, Champion of Justice": {"f4b692": [activated([{"loyalty": 1}], put("this", {"count": every(CREATURE, {"controlled_by": FIRST})}, "loyalty"), targets=[AN_OPPONENT])],
        "1e2435": [activated([{"loyalty": 0}], modify("this", {"add_type": "creature"}, {"set_creature_types": ["Human", "Soldier"]}, {"set_pt": [{"counters_on": {"on": "this", "kind": "loyalty"}}, {"counters_on": {"on": "this", "kind": "loyalty"}}]},
            {"add_keyword": "indestructible"}), {"change_damage": {"how": {"to": {"permanents": "this"}, "prevent": "that_much"}}})]},
    "Cleansing Meditation": {"05f96b": body(if_(at_least({"count_sel": cards("graveyard")}, 7), {"destroy": each(ENCHANTMENT)}, {"put_onto_battlefield": {"what": among("last", {"in_zone": "graveyard"}, {"owner": "you"})}},
        otherwise=[{"destroy": each(ENCHANTMENT)}])), "564e58": []},
    "Curse of the Cabal": {"09077b": [when(EACH_UPKEEP, may({"sacrifice": {"who": "that_player", "what": "any"}}, if_("done", put("this", 2, "time")), who="that_player"),
        **{"from": "exile", "if": {"matches": ["this", {"has_counter": "time"}]}})]},
    "Rinoa, Angel Wing": {"e52b27": [when({"dies": every(CREATURE, YOURS, "attacking")}, may(pick(cards("graveyard", {"was": "those"}, "each_player")), {"does": {"who": "you", "word": ONCE}},
        {"put_onto_battlefield": {"what": "picked", "tapped": True, "counters": [["flying", 1]]}}), **{"one_or_more": True, **NOT_YET})]},
    "Ambitious Augmenter": {"c0a1e3": [when({"dies": "this"}, token("0/0 green and blue Fractal creature token"), {"put_counters_of": {"of": "this", "on": "last"}}, **{"if": {"matches": ["this", "has_counters"]}})]},
    "Laboratory Drudge": {"d17ee3": [when(EACH_END_STEP, if_({"any_of": [did({"casts_spell": {"who": "you", "what": {"cast_from": ["graveyard"]}}}), did({"activates": {"who": "you", "from": "graveyard"}})]}, {"draw": {}}))]},
    "Acorn Catapult": {"fc3b32": [activated([{"mana": "{1}"}, "tap"], damage(1, FIRST), token("1/1 green Squirrel creature token", who=CHOSEN_SIDE), targets=[target("any_target")])]},
    "Karona, False God": {"8af568": [when(EACH_UPKEEP, {"untap": "this"}, {"give_control": {"what": "this", "to": "that_player", "until": "forever"}})],
        "916f21": [when({"attacks": "this"}, {"choose": {"what": "creature_type"}}, modify(each(CREATURE, {"chosen": "creature_type"}), {"add_pt": [3, 3]}))]},
    "Archmage's Newt": {"70a19b": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, if_(SADDLED, flashback(FIRST, "{0}"), otherwise=[flashback(FIRST, [{"its_mana": {}}])]), targets=[target(GRAVE_SPELL)])]},
    "The Pandorica": {"c8a52c": [activated([{"mana": "{1}{W}"}, "tap"], {"untap": FIRST}, {"phase_out": {"what": FIRST, "until": {"any_of": [{"becomes_untapped": "this"}, {"leaves": "this"}]}}},
        targets=[permanent("other", NONLAND)], sorcery_speed=True)]},
    "Scythe of the Wretched": {"76a68d": [when({"dies": every(CREATURE, {"this_turn": {"deals_damage": {"source": "host", "to": "creature"}}})}, {"put_onto_battlefield": {"what": "that", "yours": True}}, {"attach": {"what": "this", "to": "last"}})]},
    "Tide of War": {"938f29": [when({"blocks": CREATURE}, {"flip_coins": {"win": [{"controller_sacrifices": each(CREATURE, "blocking")}], "lose": [{"controller_sacrifices": each(CREATURE, "blocked")}]}}, one_or_more=True)]},
    "Shizuko, Caller of Autumn": {"f00dfb": [when(EACH_UPKEEP, {"add_mana": {"who": "that_player", "mana": ["{G}{G}{G}"], "rule": {"keeps": True}}})]},
    "Whims of the Fates": {"d0920e": body(*({"unmark": {"what": {"each": "any"}, "word": w}} for w in ("first pile", "second pile", "third pile", "later pile")),
        {"for_each": {"of": {"starting_with": "you"}, "as_them": True, "do": [pick(each(YOURS), any_number=True), modify("picked", {"mark": "first pile"}), modify("rest", {"mark": "later pile"}),
            pick(each(YOURS, {"marked": "later pile"}), any_number=True), modify("picked", {"mark": "second pile"}), modify("rest", {"mark": "third pile"})]}},
        {"for_each": {"of": "each_player", "as_them": True, "do": [{"choose": {"what": {"word": ["first pile", "second pile", "third pile"]}, "random": True}},
            *(if_({"chose": w}, {"note_objects": each(YOURS, {"marked": w})}) for w in ("first pile", "second pile", "third pile"))]}}, {"controller_sacrifices": {"each": "noted"}})},
    "No One Left Behind": {"e2d054": [{"change_cost": {"spells": "this", "by": -3, "targets": every(CREATURE, {"mana_value_at_most": 3})}}]},
    "Protean Raider": {"c6deef": [{"enters_as_copy": {"of": CREATURE, "if": did({"attacks": YOURS})}}]},
    "Blazing Shoal": {"ee275e": [{"card": {"ways": [{"name": "other cost", "cost": [{"exile": {"what": every({"color": "R"}, MANA_VALUE_X), "from": "hand"}}]}]}}]},
    "Shadow Urchin": {"9011ea": [when({"dies": every(CREATURE, YOURS, "has_counters")}, {"exile": top({"counters_on": {"on": "that"}})}, {"may_play": {"what": "last", "until": "your_next_end_step"}})]},
    "Highcliff Felidar": {"6b629e": [when({"enters": "this"}, {"for_each": {"of": "each_opponent", "do": [pick(theirs("that_player", CREATURE, {"power_at_least": greatest(theirs("that_player", CREATURE))})), {"note_objects": "picked"}]}}, {"destroy": each("noted")})]},
    "Canyon Vaulter": {"b17f34": [when({"any_of": [{"does": {"what": "this", "word": "crews", "to": {"subtype": "Vehicle"}}}, {"does": {"what": "this", "word": "saddles", "to": {"subtype": "Mount"}}}]}, modify("aimed", {"add_keyword": "flying"}),
        **{"while": {"all": ["your_turn", {"during": ["precombat_main", "postcombat_main"]}]}})]},
    "Decoy Gambit": {"31f1ba": body({"for_each": {"of": FIRST, "do": [may({"draw": {"who": "you"}}, who={"controller_of": "that"}, otherwise=[{"return_to_hand": "that"}])]}},
        targets=[permanent(CREATURE, THEIRS, min=0, max={"count_sel": "each_opponent"}, limit={"different": "controller"})])},
    "Head Games": {"e4241c": body({"put_on_library": {"what": hand_of(FIRST)}}, pick(cards("library", who=FIRST), search=True, count={"count_sel": "moved"}), {"return_to_hand": "picked"}, {"shuffle": FIRST}, targets=[AN_OPPONENT])},
    "Dutiful Replicator": {"7963de": [when({"enters": "this"}, pay("{1}", {"when_you_do": body({"create_copy": {"of": FIRST}}, targets=[permanent("token", YOURS, {"not": {"named": "Dutiful Replicator"}})])}))]},
    "Muad'Dib, Prophet Foretold": {"6f564f": [rules({"may_play": {"from": "library"}}, **{"if": MILLED_ENOUGH})]},
    "Kirtar's Wrath": {"a2fa62": body(*buried(EACH_CREATURE), if_(TYPELESS, token("1/1 white Spirit creature token with flying", count=2))), "42fe27": []},
    "Curse of Chaos": {"5f5683": [when({"attacks_player": {"what": CREATURE, "whom": "any"}}, pay([{"discard": {}}], {"draw": {"who": "that_player"}}, who=ATTACKER),
        **{"one_or_more": True, "while": {"are_among": ["that_player", "enchanted_player"]}})]},
    "Niko Aris": {"7bf83d": [when({"enters": "this"}, token("Shard token", count="x"))], "49ec7e": [activated([{"loyalty": 1}], modify(FIRST, {"rule": "cant_be_blocked"}),
            {"later": {"when": {"deals_damage": {"source": {"is": FIRST}, "to": "anything"}}, "every": True, "until": "end_of_turn", "do": [{"return_to_hand": FIRST}]}}, targets=[permanent(CREATURE, YOURS, min=0)])],
        "1e3d04": [activated([{"loyalty": -1}], token("Shard token"))], "fa4dc9": [activated([{"loyalty": -1}], damage({"times": [2, {"happened": {"draws": "you"}}]}, FIRST), targets=[permanent(CREATURE, "tapped")])]},
    "Corrupted Resolve": {"130838": body(if_(at_least({"poison_of": {"controller_of": FIRST}}), {"counter": FIRST}), targets=[target({"spell": "any"})])},
    "Ashes of the Fallen": {"78f3dc": [static(every(CREATURE, {"owner": "you"}), {"chosen": "add_creature_type"}, **{"in": ["graveyard"]})]},
    "Creative Outburst": {"d3d591": [activated([{"mana": "{U/R}{U/R}"}, "discard_this"], token("Treasure"), **{"from": "hand"})]},
    "Devastating Mastery": {"8192da": body(if_({"cast_as": "other cost"}, {"choose": {"what": {"player": "each_opponent"}}}, pick(theirs("chosen_player", NONLAND), who="chosen_player", count=2, up_to=True), {"return_to_hand": "picked"})),
        "fdb8b4": body({"destroy": each(NONLAND)})},
    "Death Is Irrelevant": {"1c239f": [when(END_STEP, as_borg(FIRST), targets=[target({"card_in": {"zone": "graveyard", "filter": CREATURE}})])]},
    "Parallel Thoughts": {"4c2911": [when({"enters": "this"}, pick(cards("library"), count=7, search=True), {"exile_face_down": {"what": "picked"}}, {"shuffle_pile": "last"}, {"shuffle": "you"})],
        "ccd704": [rules({"instead_of_draw": {"optional": True, "do": [pick(WITH_THIS, random=True), {"return_to_hand": "picked"}]}})]},
    "Sandstorm Crasher": {"bf321d": [{"as_attacks": [may({"action": "exert"}, {"when_you_do": body({"create_copy": {"of": FIRST, "tapped": True, "attacking": True}}, {"later": {"when": EACH_END_STEP, "do": [{"sacrifice_objects": "last"}]}},
        targets=[permanent(CREATURE, YOURS)])})]}]},
    "Barroom Brawl": {"1d284d": body({"fight": [FIRST, SECOND]}, may({"copy_spell": {"what": "this", "who": "that_player"}}, who={"left_of": "you"}), targets=[permanent(CREATURE, YOURS), permanent(CREATURE, {"controlled_by": {"left_of": "you"}})])},
    "Nightmare": {"ae62c2": [static("this", {"define_pt": [count({"subtype": "Swamp"}, YOURS)] * 2})]},
    "Frantic Firebolt": {"c61070": body(damage({"plus": [2, {"count_sel": cards("graveyard", {"any_of": [INSTANT_OR_SORCERY, "has_adventure"]})}]}, FIRST), targets=[permanent(CREATURE)])},
    "Curse of Leeches": {"4df6cc": [{"as_transforms": [{"choose": {"what": {"player": "each_player"}}}, {"attach": {"what": "this", "to": "chosen_player"}}]}]},
    "Surtland Flinger": {"9718e6": [when({"attacks": "this"}, pay([{"sacrifice": {"what": every(CREATURE, "other")}}], {"when_you_do": body(
        damage({"times": [{"if": {"is": {"matches": ["paid", {"subtype": "Giant"}]}, "then": 2, "else": 1}}, {"power_of": "paid"}]}, FIRST), targets=[target("any_target")])}))]},
    "Risona, Asari Commander": {"6350aa": [when(COMBAT_HIT, put("this", kind="indestructible"), **{"if": {"not": {"matches": ["this", {"has_counter": "indestructible"}]}}})],
        "07b857": [when({"deals_damage": {"source": "any", "to": "you", "combat_only": True}}, {"remove_counters": {"from": "this", "kind": "indestructible"}}, one_or_more=True)]},
    "Silvan Reveler": {"2a012a": [when({"enters": "this"}, {"draw": {}}, {"discard": {}}, {"put_onto_battlefield": {"what": among("last", LAND, {"in_zone": "graveyard"}), "tapped": True}})]},
    "Founding the Third Path": {"888c32": [when({"chapter": [1]}, {"cast": {"what": hand_of("you"), "count": 1, "spell": FREE_MV_2}})],
        "1dc9e4": [when({"chapter": [3]}, {"exile": FIRST}, {"copy_cards": {"what": "last"}}, {"cast": {"what": "last", "free": False}}, targets=[target(GRAVE_SPELL)])]},
    "Wurmquake": {"f0a339": body(token("0/0 green Phyrexian Wurm creature token with trample and toxic 1", **{"except": [{"set_pt": ["mana_spent", "mana_spent"]}],
        "count": {"plus": [1, {"count_sel": players(at_least({"poison_of": "whom"}, 3), "each_opponent")}]}}))},
    "Ludevic, Necro-Alchemist": {"b241ce": [when(EACH_END_STEP, if_(did({"loses_life": "opponent"}), may({"draw": {"who": "that_player"}}, who="that_player")))]},
    "End-Blaze Epiphany": {"6b50de": body(damage("x", FIRST), {"later": {"when": {"dies": {"is": FIRST}}, "until": "end_of_turn", "do": [
        {"exile": top({"power_of": "that"})}, pick("last"), {"may_play": {"what": "picked", "until": "end_of_your_next_turn"}}]}}, targets=[permanent(CREATURE)])},
    "Sphinx's Approach": {"b26d72": body({"draw": {"count": 2}}, pay([{"exile": {"what": {"named": "Sphinx's Approach"}, "from": "graveyard", "count": 4}}], {"exile": "this"}, {"search": {"what": every(CREATURE, {"subtype": "Sphinx"}), "to": "battlefield"}}))},
    "Shared Fate": {"c4aa61": [rules({"instead_of_draw": {"do": [{"choose": {"who": "that_player", "what": {"player": {"except": ["each_player", "that_player"]}}}},
            {"exile_face_down": {"what": {"top_cards": {"who": "chosen_player", "count": 1}}, "seen_by": "that_player"}}]}}, who="each_player")],
        "3374ec": [rules({"may_play": {"from": "exile", "what": "exiled_with_this", "anyones": True}}, who="each_player")]},
    "Uncage the Menagerie": {"9683b2": body(pick(cards("library"), every(CREATURE, MANA_VALUE_X), count="x", up_to=True, search=True, reveal=True, limit={"different": "name"}), {"return_to_hand": "picked"}, {"shuffle": "you"})},
    "Triumphant Chomp": {"abe447": body(damage({"if": {"is": at_least(DINOSAURS, 2), "then": DINOSAURS, "else": 2}}, FIRST), targets=[permanent(CREATURE)])},
    "Ajani Vengeant": {"263a79": [activated([{"loyalty": -2}], damage(3, FIRST), {"gain_life": {"amount": 3}}, targets=[target("any_target")])]},
    "Merieke Ri Berit": {"502b63": [activated(["tap"], modify(FIRST, "gain_control", until={"while_this": YOURS}), {"later": {"when": {"any_of": [{"leaves": "this"}, {"becomes_untapped": "this"}]}, "do": buried(FIRST)}}, targets=[permanent(CREATURE)])]},
    "Tectonic Instability": {"9b6c2f": [when({"enters": LAND}, {"tap": theirs({"controller_of": "that"}, LAND)})]},
    "C.A.M.P.": {"d8282e": [when({"taps_for_mana": {"who": "any", "what": "host"}}, put(FIRST), if_({"shares_produced_color": FIRST}, token("Junk")), targets=[permanent(CREATURE, YOURS)])]},
    "Orzhov Charm": {"64dcec": {"modes": [body({"return_to_hand": {"together": [FIRST, each({"subtype": "Aura"}, YOURS, {"attached_to": FIRST})]}}, targets=[permanent(CREATURE, YOURS)]),
        body({"destroy": FIRST}, {"lose_life": {"amount": {"toughness_of": FIRST}}}, targets=[permanent(CREATURE)]),
        body({"put_onto_battlefield": {"what": FIRST}}, targets=[grave(CREATURE, {"mana_value_at_most": 1})])]}},
    "Hall of Gemstone": {"35a1ac": [when(EACH_UPKEEP, {"choose": {"who": "that_player", "what": "color"}}, rules({"change_mana": {"what": LAND, "of": list("WUBRG"), "into_chosen": True}}, who="each_player"))]},
    "Hero of Bretagard": {"d5e8d6": [when({"any_of": [{"moves": {"what": {"owner": "you"}, "from": "hand", "to": "exile"}}, {"caused": {"by": "you", "event": {"moves": {"what": "any", "from": "battlefield", "to": "exile"}}}}]}, put("this", "that_much"), one_or_more=True)],
        "24900c": [static("this", {"add_keyword": "flying"}, {"add_subtype": "Angel"}, **counters_here(5))], "41e877": [static("this", {"add_keyword": "indestructible"}, {"add_subtype": "God"}, **counters_here(10))]},
    "Assimilation Assessor": {"48bf13": [when({"attacks": "this"}, pick({"cards_in": {"zone": "exile", "who": "each_player", "filter": every(CREATURE, "exiled_with_this")}}), as_borg("picked"))]},
    "Long List of the Ents": {"bed9e3": [when({"chapter": [1, 2, 3, 4, 5, 6]}, {"choose": {"what": "new_creature_type"}}, {"later": {"when": {"casts_spell": {"who": "you", "what": every(CREATURE, {"chosen": "creature_type"})}}, "until": "end_of_turn",
        "do": [modify("that", {"enters_with": {"counters": [["+1/+1", 1]]}}, until="forever")]}})]},
    "Battlefield Thaumaturge": {"a390ff": [{"change_cost": {"spells": INSTANT_OR_SORCERY, "by": -1, "for_targets": CREATURE}}]},
    "Aeon Engine": {"4ae290": [activated(["tap", "exile_this"], "reverse_turn_order")]},
    "Kaya, Spirits' Justice": {"488f51": [when({"any_of": [{"moves": {"what": every(CREATURE, YOURS), "from": "battlefield", "to": "exile"}}, {"moves": {"what": every(CREATURE, {"owner": "you"}), "from": "graveyard", "to": "exile"}}]},
        pick(cards("exile", every(CREATURE, {"was": "those"}), "each_player"), up_to=True), if_(at_least({"count_sel": "picked"}), {"become_copy": {"what": FIRST, "of": "picked", "except": [{"add_keyword": "flying"}], "until": "end_of_turn"}}),
        targets=[permanent("token", YOURS)], one_or_more=True)]},
    "Profaner of the Dead": {"ceafe7": [when({"does": {"what": "this", "word": "exploits"}}, {"return_to_hand": each(CREATURE, THEIRS, {"toughness_at_most": {"plus": [{"toughness_of": "aimed"}, -1]}})})]},
    "Retro-Mutation": {"09544a": [static("host", "lose_all_abilities", {"set_creature_types": ["Turtle"]}, {"set_pt": [0, 1]}, {"rule": "cant_attack"})]},
    "Kasla, the Broken Halo": {"cee4b9": [when({"casts_spell": {"who": "you", "what": every("other", {"has_keyword": "convoke"})}}, {"scry": 2}, {"draw": {}})]},
    "Vision, Spectral Synthezoid": {"3b2df2": [rules({"may_play": {"from": "hand", "what": every(NONLAND, {"any_of": [{"not": CREATURE}, {"subtype": "Robot"}]}), "free": True, "once": True}}, **{"if": "your_turn"})]},
    "Wild Mongrel": {"b2d673": [activated([{"discard": {}}], {"choose": {"what": "color"}}, modify("this", {"add_pt": [1, 1]}, {"chosen": "set_color"}))]},
    "Experimental Frenzy": {"2abf9e": [rules({"cant_play": every(LAND, {"in_zone": "hand"})}, {"cant_cast": {"from": ["hand"]}})]},
    "Invisible Woman": {"dc0376": [when({"attack_with": {"who": "you"}}, pay("{R}{G}{W}{U}", {"when_you_do": body(modify(FIRST, {"add_pt": [count(CREATURE, YOURS), 0]}, {"rule": "cant_be_blocked"}), targets=[permanent(CREATURE)])}))]},
    "Creeping Dread": {"98af1f": [when(UPKEEP, {"discard": {"who": "each_player"}}, {"lose_life": {"who": players(at_least({"count_sel": among("moved", {"owned_by": "whom"}, {"shares": {"what": "card_type", "with": among("moved", {"owner": "you"})}})}), "each_opponent"), "amount": 3}})]},
    "General Tazri": {"37fc14": [activated([{"mana": "{W}{U}{B}{R}{G}"}], modify({"each": ALLIES}, {"add_pt": [{"kinds": {"of": {"each": ALLIES}, "what": "color"}}] * 2}))]},
    "Mysterious Limousine": {"23df00": [when({"any_of": [{"enters": "this"}, {"attacks": "this"}]}, {"exile_until_leaves": FIRST}, if_(at_least({"count_sel": among("last", CREATURE, {"in_zone": "exile"})}), {"put_onto_battlefield": {"what": {"except": [WITH_THIS, "last"]}}}),
        targets=[permanent(CREATURE, "other", min=0)])]},
    "Fall from Favor": {"9663ae": [static("host", {"rule": "doesnt_untap"}, **{"if": {"not": {"has_title": {"title": "monarch", "who": {"controller_of": "host"}}}}})]},
    "Mister Hyde, Monster Within": {"d30679": [{"triggered": {"when": UPKEEP, "do": {"modes": [body(put("this")), body(pick(each(CREATURE, YOURS, "has_counters")), {"remove_counters": {"from": "picked"}}, if_("done", {"draw": {}}))]}}}]},
    "Balthier and Fran": {"b07f71": [when({"attacks": {"subtype": "Vehicle"}}, if_({"not": at_least({"happened": EACH_COMBAT}, 2)}, pay("{1}{R}{G}", {"extra_phases": ["combat"]})),
        **{"while": did({"does": {"who": "any", "what": "this", "word": "crews", "to": {"is": "that"}}}), "if": {"not": at_least({"happened": EACH_COMBAT}, 2)}})]},
    "Incinerate": {"239a49": body(damage(3, FIRST), modify({"among": {"those": "damaged", "what": CREATURE}}, NO_REGENERATION), targets=[target("any_target")])},
    "Seraphic Greatsword": {"a2ebeb": [when({"attacks_player": {"what": "host", "whom": "any"}}, token("4/4 white Angel creature token with flying", tapped=True, attacking={"player": "that_player"}),
        **{"while": at_least({"life_of": "that_player"}, {"highest": {"among": "each_player", "value": {"life_of": "whom"}}})})]},
    "Wizened Snitches": {"844c94": [rules({"sees_top_card": {"everyone": True}}, who="each_player")]},
    "Liar's Pendulum": {"c03f20": [activated([{"mana": "{2}"}, "tap"], {"choose": {"what": {"name": "any"}}}, {"choose": {"who": FIRST, "what": {"word": IN_THE_HAND}}}, {"does": {"who": FIRST, "word": "guesses"}},
        may({"reveal": cards("hand")}, if_({"any_of": [{"all": [{"chose": IN_THE_HAND[0]}, {"not": NAMED_ONES}]}, {"all": [{"chose": IN_THE_HAND[1]}, NAMED_ONES]}]}, {"draw": {}})), targets=[AN_OPPONENT])]},
    "Monument to Perfection": {"601e61": [activated([{"mana": "{3}"}, "tap"], {"search": {"what": BASIC_SPHERE_LOCUS, "to": "hand"}})],
        "3e45ec": [activated([{"mana": "{3}"}], modify("this", "lose_all_abilities", {"add_type": "artifact"}, {"add_type": "creature"}, {"set_creature_types": ["Phyrexian", "Construct"]}, {"set_pt": [9, 9]},
            {"add_keyword": "indestructible"}, {"add_keyword": {"toxic": 9}}, until="forever"), **{"if": at_least({"kinds": {"of": each(BASIC_SPHERE_LOCUS, YOURS), "what": "name"}}, 9)})]},
    "Turtle Van": {"624eb4": [when({"attacks": "this"}, put(FIRST), if_({"matches": [FIRST, {"any_of": [{"subtype": x} for x in ("Mutant", "Ninja", "Turtle")]}]}, {"double_counters": {"on": FIRST, "kind": "+1/+1"}}),
        targets=[permanent(CREATURE, {"this_turn": {"does": {"what": "any", "word": "crews", "to": "this"}}})])]},
    "Seifer, Balamb Rival": {"6baba9": [when({"becomes_blocked": every(CREATURE, {"attacking_player": "each_opponent"})}, modify("that", {"add_keyword": "deathtouch"}), **{"while": at_least(count({"blocks": "that"}), 2)})]},
    "Lagrella, the Magpie": {"202513": [when({"enters": "this"}, {"exile_until_leaves": FIRST}, {"later": {"when": {"enters": every(YOURS, {"was": "last"})}, "every": True, "until": "forever", "do": [put("that", 2)]}},
        targets=[permanent(CREATURE, "other", max=99, min=0, limit={"different": "controller"})])]},
    "Ashiok, Wicked Manipulator": {"c91b82": [rules("pays_life_from_library")],
        "4d2668": loyalty(-2, token("1/1 black Nightmare creature token", count=2, **{"except": [{"add_ability": when(COMBAT, put("this"), **{"if": did({"moves": {"what": {"not": "token"}, "to": "exile"}})})}]})),
        "1d3459": loyalty(-7, {"exile": {"top_cards": {"who": FIRST, "count": {"mana_value_of": cards("exile")}}}}, targets=[ANY_PLAYER])},
    "Captain Mar-Vell, Space-Born": {"cd63da": [{"cast_as_instant": {"where": did({"casts_spell": {"who": "opponent"}})}}]},
    "Portal Manipulator": {"9cbc53": [when({"enters": "this"}, {"reselect": {"what": SECOND, "to": FIRST}}, targets=[ANY_PLAYER, permanent(CREATURE, "attacking", {"controlled_by": {"except": ["each_player", FIRST]}}, max=99, min=0)], **DECLARING)]},
    "Jared Carthalion, True Heir": {"2372c2": [when({"enters": "this"}, {"gain_title": {"title": "monarch", "who": FIRST}}, rules({"cant_gain_title": "monarch"}), targets=[AN_OPPONENT])],
        "a08aba": [{"change_damage": {"to": {"permanents": "this"}, "prevent": "that_much", "anyway": True, "then": [put("this", "that_much")], "if": {"has_title": {"title": "monarch", "who": "you"}}}}]},
    "Smelting Vat": {"72d1da": [activated([{"mana": "{1}"}, "tap", {"sacrifice": {"what": every(ARTIFACT, "other")}}], {"reveal": {"top_cards": {"count": 8}}},
        pick("last", every(ARTIFACT, {"not": CREATURE}), count=2, up_to=True, limit={"total": {"of": "mana_value", "at_most": {"mana_value_of": "paid"}}}), {"put_onto_battlefield": {"what": "picked"}},
        {"put_on_library": {"what": "rest", "bottom": True, "random": True}})]},
    "Blink": {"26d09d": [when({"chapter": [1, 3]}, {"shuffle_into_library": FIRST}, {"action": {"investigate": {"who": {"owner_of": FIRST}}}}, targets=[permanent(CREATURE)])],
        "7d206c": [when({"chapter": [2, 4]}, token("2/2 black Alien Angel artifact creature token with first strike and vigilance", **{"except": [{"add_ability": when({"casts_spell": {"who": "opponent", "what": CREATURE}}, modify("this", {"remove_type": "creature"}))}]}))]},
    "Seize the Storm": {"1f4f92": body(token("0/0 red Elemental creature token with trample", **{"except": [{"add_ability": static("this", {"define_pt": [{"plus": [{"count_sel": cards("graveyard", INSTANT_OR_SORCERY)}, {"count_sel": cards("exile", {"has_keyword": "flashback"})}]}] * 2})}]}))},
    "Metamorphic Alteration": {"9876d8": [{"as_enters": [pick(EACH_CREATURE), {"note_copy": "picked"}]}], "c2e07a": [static("host", "become_noted")]},
    "Aegis of the Legion": {"89a41d": [when({"does": {"what": "host", "word": "mentors"}}, put("aimed", kind="shield"))]},
    "Vessel of the All-Consuming": {"dfa8b7": [when({"deals_damage": {"source": "this", "to": "player"}}, {"lose_game": "that_player"}, **{"if": at_least({"happened_to": {"what": {"deals_damage": {"source": "this", "to": "player"}}, "who": "that_player", "total": True}}, 10)})]},
    "Silver Surfer, Galactus's Herald": {"9216fa": [when(COMBAT_HIT, modify(FIRST, {"combat": {"must_attack": {"player": "that_player"}}}, until="end_of_your_next_turn"), targets=[permanent(CREATURE)])]},
    "Shai-Hulud": {"637829": [when({"enters": "this"}, {"destroy": each({"any_of": [ARTIFACT, ENCHANTMENT]})}, pick(cards("library"), {"any_of": [BASIC_LAND, {"subtype": "Desert"}]}, search=True, count={"kinds": {"of": "moved", "what": "controller"}}),
        {"put_onto_battlefield": {"what": "last", "tapped": True}}, {"shuffle": "you"})]},
    "Uphill Battle": {"cd1773": [static(every(CREATURE, THEIRS, {"any_of": [{"cast_from": ["hand", "library", "graveyard", "exile", "command"]}, {"this_turn": {"plays_land": {"who": "opponent"}}}]}), {"enters_with": {"tapped": True}})]},
    "Cut Short": {"021718": body({"destroy": FIRST}, targets=[target({"permanent": {"any_of": [every({"type": "planeswalker"}, {"where": did({"activates": {"who": "any", "of": {"is": "whom"}}})}), every(CREATURE, "tapped")]}})])},
    "Thelon of Havenwood": {"534f1e": [activated([{"mana": "{B}{G}"}, {"put": {"what": {"subtype": "Fungus"}, "from": "graveyard", "to": "exile", "anyones": True}}], put(each({"subtype": "Fungus"}), kind="spore"))]},
    "Mirror-Mad Phantasm": {"c9be8f": [activated([{"mana": "{1}{U}"}], {"shuffle_into_library": "this"}, if_("done", {"dig_until": {"who": {"owner_of": "this"}, "until": {"named": "Mirror-Mad Phantasm"}}},
        {"put_onto_battlefield": {"what": "last", "under": {"owner_of": "this"}}}, {"put_into_graveyard": "rest"}))]},
    "Rosheen, Roaring Prophet": {"b1a71e": [activated(["tap"], pick(cards("hand"), "x_in_cost", any_number=True, reveal=True), {"add_mana": {"mana": ["{C}{C}"], "times": {"count_sel": "last"}, "rule": {"only": "costs_with_x"}}})]},
    "Happily Ever After": {"4de6d6": [when(UPKEEP, "win_game", **{"if": {"all": [at_least({"kinds": {"of": MINE, "what": "color"}}, 5), at_least({"kinds": {"of": {"together": [MINE, cards("graveyard")]}, "what": "card_type"}}, 6),
        at_least({"life_of": "you"}, "starting_life")]}})]},
    "Resistance Reunited": {"361cc7": body(modify(FIRST, {"add_pt": [2, 2]}), targets=[permanent(CREATURE)]), "5b679d": body(modify(each(CREATURE, YOURS, EQUIPPED), {"add_keyword": "indestructible"}))},
    "Crooked Scales": {"cb66fb": [activated([{"mana": "{4}"}, "tap"], {"flip_coins": {"win": [{"destroy": FIRST}], "lose": [pay("{3}", "again", **{"else": [{"destroy": SECOND}]})]}}, targets=[permanent(CREATURE, THEIRS), permanent(CREATURE, YOURS)])]},
    "Chandra Ablaze": {"22930e": loyalty(1, {"discard": {}}, if_({"matches": ["last", {"color": "R"}]}, damage(4, FIRST)), targets=[target("any_target")]), "d158ce": loyalty(-7, {"cast": {"what": cards("graveyard", every(INSTANT_OR_SORCERY, {"color": "R"}))}})},
    "Greatbow Doyen": {"6149ed": [when({"deals_damage": {"source": every({"subtype": "Archer"}, YOURS), "to": "creature"}}, damage("that_much", {"controller_of": "damaged"}, **{"from": "that"}))]},
    "Wolverine, Claws Out": {"d18aac": [static("this", {"rule": "as_though_unblocked"})], "368b80": [when({"attacks": every({"subtype": "Mutant"}, YOURS)}, {"multiply_pt": {"what": "that", "power": True, "times": 2}})]},
    "Dominion Saboteur": {"222cda": [{"enters_as_copy": {"of": {"any_of": [ARTIFACT, CREATURE]}, "except": [{"remove_supertype": "legendary"}], "with": [{"counters_of": "that"}]}}]},
    "Exterminator Magmarch": {"0cc573": [when({"casts_spell": {"what": every(INSTANT_OR_SORCERY, "single_target", {"targets_only": {"permanent": every(NONLAND, THEIRS)}})}}, pick({"each": another_opponents(NONLAND)}),
        {"copy_spell": {"what": "that", "new_targets": False, "aimed_at": "picked"}}, **{"if": at_least({"count": another_opponents(NONLAND)})})]},
    "Great Goblin, Foul-Hearted": {"da8860": [static(every({"subtype": "Army"}, YOURS), {"add_keyword": "trample"})]},
    "Avacyn, Guardian Angel": {"ae64c3": [activated([{"mana": "{1}{W}"}], *of_chosen_color({"permanents": {"is": FIRST}}), targets=[permanent(CREATURE, "other")])],
        "792774": [activated([{"mana": "{5}{W}{W}"}], *of_chosen_color({"players": FIRST, "permanents": {"is": FIRST}}), targets=[PLAYER_OR_WALKER])]},
    "Heart of Kiran": {"ac0984": [{"activated": {"cost": [{"remove_counters": {"kind": "loyalty", "from": {"type": "planeswalker"}}}], "called": "crew", "do": {"effects": [
        modify("this", {"add_type": "artifact"}, {"add_type": "creature"}), {"does": {"word": "crewed"}}]}}}]},
    "Frodo, Determined Hero": {"104f45": [when({"any_of": [{"enters": "this"}, {"attacks": "this"}]}, may({"attach": {"what": FIRST, "to": "this"}}), targets=[permanent({"subtype": "Equipment"}, YOURS, {"mana_value_at_least": 2}, {"mana_value_at_most": 3})])]},
    "Light of Judgment": {"b502c3": body(damage(6, FIRST), pick({"attached_to": FIRST}, {"subtype": "Equipment"}, up_to=True), {"destroy": "picked"}, targets=[permanent(CREATURE)])},
    "Jetsam": {"6cb12c": body({"mill": {"who": "each_opponent", "count": 3}}, {"for_each": {"of": "each_opponent", "do": [{"cast": {"what": cards("graveyard", who="that_player"), "count": 1, "exile_after": True}}]}})},
    "Feather, Radiant Arbiter": {"a0f20b": [when({"casts_spell": {"what": every({"not": CREATURE}, {"targets_only": {"permanent": {"is": "this"}}})}}, pick(each(CREATURE, "other", {"could_be_target_of": "that"}), any_number=True),
        if_(FOUND, pay("{2}", {"copy_spell": {"what": "that", "new_targets": False, "aimed_at": "picked"}}, times={"count_sel": "picked"})))]},
    "Delaying Shield": {"f60875": [{"change_damage": {"to": "you", "becomes": 0, "then": [put("this", "that_much", "delay")]}}],
        "11b1c9": [when(UPKEEP, {"add_up": {"counters_on": {"on": "this", "kind": "delay"}}}, {"remove_all_counters": {"from": "this", "kind": "delay"}}, {"repeat": {"times": {"added_up": "you"}, "do": [pay("{1}{W}", **{"else": [{"lose_life": {"amount": 1}}]})]}})]},
    "Sonar Strike": {"4da19c": body(damage(4, FIRST), if_(have({"subtype": "Bat"}), {"gain_life": {"amount": 3}}), targets=[permanent(CREATURE, {"any_of": ["attacking", "blocking", "tapped"]})])},
    "Quark, Humble Proprietor": {"5896d7": [static(every({"subtype": "Treasure"}, "token", YOURS), {"rule": "cant_be_sacrificed"})]},
    "Ellywick Tumblestrum": {"e8e4e2": loyalty(-7, {"emblem": {"abilities": [static(every(CREATURE, YOURS), {"add_keyword": "trample"}, {"add_keyword": "haste"}, {"add_pt": [{"times": [2, {"tally": {"of": "dungeon_names"}}]}] * 2})]}})},
    "Seeker of Slaanesh": {"ff39a9": [rules({"must_attack_with_one": True}, who="each_opponent")]},
    "Sculpted Sunburst": {"6d4425": body(pick(each(CREATURE, YOURS)), if_("done", {"note_objects": "picked"}, pick(each(CREATURE, {"controlled_by": "that_player"}, {"power_at_most": {"power_of": "last_noted"}}), who="each_opponent"),
        {"exile": {"except": [EACH_CREATURE, {"together": ["last_noted", "picked"]}]}}))},
    "Lo and Li, Twin Tutors": {"a92395": [static(every(CREATURE, {"subtype": "Noble"}, YOURS), {"add_keyword": "lifelink"}), static(every({"subtype": "Lesson"}, YOURS), {"add_keyword": "lifelink"}, **{"in": ["stack"]})]},
    "Zndrsplt's Judgment": {"0405f7": body(FRIEND_OR_FOE, pick(theirs("that_player", CREATURE), who=FRIENDS), {"for_each": {"of": "picked", "do": [{"create_copy": {"of": "that", "who": {"controller_of": "that"}}}]}},
        pick(theirs("that_player", CREATURE), who=FOES), {"return_to_hand": "picked"})},
    "Vault 13: Dweller's Journey": {"36fb39": [when({"chapter": [3]}, pick(WITH_THIS, count=2), {"put_onto_battlefield": {"what": "picked"}}, {"put_on_library": {"what": "rest", "bottom": True}})]},
    "Renowned Weaponsmith": {"be1477": [activated([{"mana": "{U}"}, "tap"], {"search": {"what": {"any_of": [{"named": "Heart-Piercer Bow"}, {"named": "Vial of Dragonfire"}]}, "to": "hand"}})]},
    "Old Fat Spider Can't See Me": {"e87014": [when({"chapter": [2]}, {"change_damage": {"how": {"from": {"is": FIRST}, "prevent": "that_much"}, "until": {"while_this": "any"}}}, targets=[permanent(CREATURE, min=0)])]},
    "Soul Exchange": {"e69844": body({"put_onto_battlefield": {"what": FIRST}}, if_({"matches": ["paid", {"subtype": "Thrull"}]}, put("last", 1, "+2/+2")), targets=[grave(CREATURE)])},
    "Glimpse of Tomorrow": {"0a96f6": body({"shuffle_into_library": {"each": {"owner": "you"}}}, {"reveal": top({"count_sel": "moved"})},
        pick("last", every(PERMANENT_CARD, {"not": {"subtype": "Aura"}}), all=True), {"note_objects": "rest"}, {"put_onto_battlefield": {"what": "picked"}},
        pick(cards("library", "noted"), {"subtype": "Aura"}, all=True), {"put_onto_battlefield": {"what": "picked"}}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}})},
    "Quicksilver, Speedster": {"9505bc": [{"cast_as_instant": {"where": {"matches": ["this", "tapped"]}}}]},
    "Sandman's Quicksand": {"28cff1": body(if_({"cast_as": "mayhem"}, weakens(each(CREATURE, THEIRS), 2), otherwise=[weakens(EACH_CREATURE, 2)]))},
    "Grimdancer": {"5b0492": [{"as_enters": [{"choose": {"what": {"word": ["menace and deathtouch", "menace and lifelink", "deathtouch and lifelink"]}}},
        grimdancer("menace", "deathtouch"), grimdancer("menace", "lifelink"), grimdancer("deathtouch", "lifelink")]}]},
    "Aurelia's Vindicator": {"414c53": [when({"turned_face_up": "this"}, {"exile": FIRST}, targets=[target({"any_of": [{"permanent": every(CREATURE, "other")}, {"card_in": {"zone": "graveyard", "filter": CREATURE}}]}, min=0, max="x")])],
        "f46f79": [when({"leaves": "this"}, {"return_to_hand": WITH_THIS})]},
    "Sarkhan, the Dragonspeaker": {"87e1f7": loyalty(1, modify("this", {"set_types": ["creature"]}, {"set_creature_types": ["Dragon"]}, {"set_colors": ["R"]}, {"set_pt": [4, 4]}, {"add_keyword": "flying"}, {"add_keyword": "indestructible"}, {"add_keyword": "haste"}))},
    "Kraul Harpooner": {"9c3d30": [when({"enters": "this"}, modify("this", {"add_pt": [{"count_sel": cards("graveyard", CREATURE)}, 0]}),
        if_(at_least({"count_sel": FIRST}), may({"fight": ["this", FIRST]})), targets=[permanent(CREATURE, {"not": YOURS}, {"keyword": "flying"}, min=0)])]},
    "Drizzt Do'Urden": {"8836a9": [when({"dies": CREATURE}, put("this", {"plus": [{"power_of": "that"}, {"times": [-1, {"power_of": "this"}]}]}),
        **{"if": {"at_least": [{"power_of": "that"}, {"plus": [{"power_of": "this"}, 1]}]}})]},
    "Evelyn, the Covetous": {"e48934": [when({"enters": {"any_of": ["this", every("other", {"subtype": "Vampire"}, YOURS)]}}, {"exile": {"top_cards": {"who": "each_player", "count": 1}}}, put("last", 1, "collection"))],
        "331401": [rules({"may_play": {"from": "exile", "what": every({"has_counter": "collection"}, {"exiled_by": "you"}), "anyones": True, "once": True, "any_mana": "color"}})]},
    "Kumano Faces Kakkazan": {"f26ed1": [when({"chapter": [2]}, {"rules_for": {"rules": [{"spells_gain": {"what": CREATURE, "gives": [{"enters_with": {"counters": [["+1/+1", 1]]}}], "next": True}}]}})]},
    "Etching of Kumano": {"9bae37": [{"exile_instead_of_dying": every(CREATURE, {"this_turn": {"deals_damage": {"source": YOURS, "to": "creature"}}})}]},
    "Wargling": {"bc85aa": [when({"attacks": "this"}, modify("this", {"add_pt": [1, 0]}), modify(each(CREATURE, YOURS), {"add_keyword": "trample"}), **{"while": at_least(count(CREATURE, YOURS, {"power_at_least": 4}))})]},
    "Nefarious Lich": {"995a81": [{"change_damage": {"to": "you", "becomes": 0, "then": [pick(cards("graveyard"), count="that_much"), {"exile": "picked"}, if_({"not": {"at_least": [{"count_sel": "picked"}, "that_much"]}}, {"lose_game": "you"})]}}]},
    "Curse of Inertia": {"4af477": [when({"attacks_player": {"what": CREATURE, "whom": "any"}}, {"may": {"who": ATTACKER, "do": [{"may": {"who": ATTACKER, "do": [{"tap": FIRST}], "otherwise": [{"untap": FIRST}]}}]}},
        targets=[target({"permanent": "any"}, chosen_by=ATTACKER)], one_or_more=True, **{"while": {"are_among": ["that_player", "enchanted_player"]}})]},
    "Fell Beast's Shriek": {"775939": body(pick(theirs("that_player", CREATURE), who="each_opponent"), {"tap": "picked"}, modify("picked", {"combat": "goaded"}, until="your_next_turn"))},
    "Regna's Sanction": {"14772f": body(FRIEND_OR_FOE, put(each(CREATURE, {"controlled_by": FRIENDS})), pick(theirs("that_player", CREATURE, {"not": "tapped"}), who=FOES), {"tap": each(CREATURE, {"controlled_by": FOES}, {"not": {"is": "picked"}})})},
    "Capricious Hellraiser": {"3ab97e": [when({"enters": "this"}, pick(cards("graveyard"), count=3, random=True), {"exile": "picked"}, pick("last", every({"not": CREATURE}, NONLAND)), {"copy_cards": {"what": "picked"}}, {"cast": {"what": "last"}})]},
    "Phyrexian Devourer": {"001c86": [activated([{"exile_top": 1}], put("this", {"mana_value_of": "paid"}))]},
    "Fishing Pole": {"474a90": [static("host", {"add_ability": activated([{"mana": "{1}"}, "tap", {"tap_others": {"what": "giver"}}], put("giver", 1, "bait"))})]},
    "Sawblade Skinripper": {"1f57ec": [when(END_STEP, damage({"happened": {"sacrifices": {"who": "you", "what": "any"}}}, FIRST), targets=[target("any_target")], **{"if": did({"sacrifices": {"who": "you", "what": "any"}})})]},
    "Spectral Adversary": {"e029e9": [when({"enters": "this"}, pay([{"mana_x_times": "{1}{U}"}, "nonzero_x"], {"when_you_do": body(put("this", "x"), {"phase_out": {"what": FIRST}},
        targets=[permanent("other", {"any_of": [ARTIFACT, CREATURE, ENCHANTMENT]}, min=0, max="x")])}))]},
    "Inscription of Insight": {"b94185": {"choose": {"if": {"is": "kicked", "then": 3, "else": 1}}, "at_least": 1, "modes": [
        body({"return_to_hand": FIRST}, targets=[permanent(CREATURE, min=0, max=2)]), body({"scry": 2}, {"draw": {"count": 2}}),
        body(token("0/0 blue Illusion creature token", who=FIRST, **{"except": [{"set_pt": [{"hand_size_of": FIRST}, {"hand_size_of": FIRST}]}]}), targets=[ANY_PLAYER])]}},
    "Vazi, Keen Negotiator": {"42585f": [when({"any_of": [{"casts_spell": {"who": "opponent"}}, {"activates": {"who": "opponent", "of": "any"}}]}, put(FIRST), {"draw": {}}, targets=[permanent(CREATURE)],
        **{"if": at_least({"spent_of": {"what": "treasure", "on": "that"}})})]},
    "Kathril, Aspect Warper": {"4e351c": [when({"enters": "this"}, *[grows_by_grave(k) for k in ("flying", "first_strike", "double_strike", "deathtouch", "hexproof", "indestructible", "lifelink", "menace", "reach", "trample", "vigilance")],
        put("this", {"added_up": "you"}))]},
    "Break the Spell": {"674cad": body({"destroy": FIRST}, if_(at_least({"count_sel": among("moved", {"any_of": [YOURS, "token"]})}), {"draw": {}}), targets=[permanent(ENCHANTMENT)])},
    "Nullstone Gargoyle": {"457348": [when({"casts_spell": {"who": "any", "what": {"not": CREATURE}}}, {"counter": "that"}, **{"while": {"not": at_least({"happened": {"casts_spell": {"who": "any", "what": {"not": CREATURE}}}}, 2)}})]},
    "Faith's Shield": {"76dd87": body({"choose": {"what": "color"}}, if_({"at_least": [5, {"life_of": "you"}]}, modify(MINE, {"add_keyword": {"protection": {"chosen": "color"}}}), {"rules_for": {"rules": [{"protection": {"chosen": "color"}}]}},
        otherwise=[modify(FIRST, {"add_keyword": {"protection": {"chosen": "color"}}})]), targets=[permanent(YOURS)]), "747f5b": {"effects": []}},
    "Manifold Insights": {"17353f": body({"reveal": top(10)}, pick("last", NONLAND, who={"except": [{"starting_with": "you"}, "you"]}, apart=True), {"return_to_hand": "picked"}, REST_TO_BOTTOM)},
    "Ant-Man, Colony Commander": {"16684b": [when({"gets_counters": {"what": CREATURE, "kind": "+1/+1", "by": "you"}}, token("1/1 green Insect creature token"), once_per_turn=True)]},
    "Abuelo's Awakening": {"2d8eb4": body({"put_onto_battlefield": {"what": FIRST, "counters": [["+1/+1", "x"]], "gives": [{"add_type": "creature"}, {"add_subtype": "Spirit"}, {"add_keyword": "flying"}, {"set_pt": [1, 1]}]}},
        targets=[grave({"any_of": [ARTIFACT, every(ENCHANTMENT, {"not": {"subtype": "Aura"}})]})])},
    "Skyblade's Boon": {"67c938": [activated([{"mana": "{2}{W}"}], {"return_to_hand": "this"}), activated([{"mana": "{2}{W}"}], {"return_to_hand": "this"}, **{"from": "graveyard"})]},
    "Speedway Fanatic": {"c887da": [when({"does": {"who": "any", "what": "this", "word": "crews", "to": {"subtype": "Vehicle"}}}, modify("aimed", {"add_keyword": "haste"}))]},
    "Anafenza, the Foremost": {"ea8adc": [{"instead_of_graveyard": {"what": every(CREATURE, {"not": "token"}, {"owner": "opponent"})}}]},
    "Gimli, Mournful Avenger": {"d8262a": [when({"dies": OTHER_CREATURE}, put("this"), {"does": {"word": "resolves"}}, if_({"all": equal({"happened": {"does": {"what": "this", "word": "resolves"}}}, 3)}, {"when_you_do": body({"fight": ["this", FIRST]}, targets=[permanent(CREATURE, {"not": YOURS}, min=0)])}))]},
    "First Family": {"76a956": body({"draw": {"count": {"kinds": {"of": {"together": [MINE, {"objects_of": {"casts_spell": {"who": "you"}}}]}, "what": "color"}}}},
        {"gain_life": {"amount": {"kinds": {"of": {"together": [MINE, {"objects_of": {"casts_spell": {"who": "you"}}}]}, "what": "color"}}}})},
    "Hurkyl, Master Wizard": {"35d4a6": [when(END_STEP, {"reveal": top(5)}, pick("last", up_to=True, count=7, limit={"each_of": [every({"type": x}, {"where": did({"casts_spell": {"who": "you", "what": every({"not": CREATURE}, {"type": x})}})})
        for x in ("artifact", "battle", "enchantment", "instant", "kindred", "planeswalker", "sorcery")]}), {"return_to_hand": "picked"}, REST_TO_BOTTOM, **{"if": did({"casts_spell": {"who": "you", "what": {"not": CREATURE}}})})]},
    "Essence Reliquary": {"e3fdd1": [activated(["tap"], {"return_to_hand": {"together": [FIRST, each({"subtype": "Aura"}, YOURS, {"attached_to": FIRST})]}}, targets=[permanent("other", YOURS)], **{"if": "your_turn"})]},
    "Chandra's Phoenix": {"ba2b19": [when({"deals_damage": {"source": {"any_of": [every(INSTANT_OR_SORCERY, {"color": "R"}, YOURS), every({"type": "planeswalker"}, {"color": "R"}, YOURS)]}, "to": "opponent"}}, {"return_to_hand": "this"}, **{"from": "graveyard"})]},
    "Selfless Police Captain": {"306d9c": [when({"leaves": "this"}, put(FIRST, {"counters_on": {"on": "this", "kind": "+1/+1"}}), targets=[permanent(CREATURE, YOURS)])]},
    "Triarch Stalker": {"ff5f4e": [static(every(CREATURE, {"attacking_player": "chosen_player"}), {"add_keyword": "menace"})]},
    "Midnight Arsonist": {"d2defb": [when({"enters": "this"}, {"destroy": FIRST}, targets=[permanent(ARTIFACT, {"not": "has_mana_ability"}, min=0, max=count({"subtype": "Vampire"}, YOURS))])]},
    "Cavernous Maw": {"ccf12a": [activated([{"mana": "{2}"}], modify("this", {"add_type": "creature"}, {"add_subtype": "Elemental"}, {"set_pt": [3, 3]}),
        **{"if": at_least({"plus": [count("other", {"subtype": "Cave"}, YOURS), {"count_sel": cards("graveyard", {"subtype": "Cave"})}]}, 3)})]},
    "Kosei, Penitent Warlord": {"a6b6de": [static("this", {"add_ability": when({"deals_damage": {"source": "this", "to": "opponent", "combat_only": True}}, {"draw": {"count": "that_much"}}, damage("that_much", {"except": ["each_opponent", "that_player"]}))},
        **{"if": {"matches": ["this", every(ENCHANTED, EQUIPPED, "has_counters")]}})]},
    "Prince of Thralls": {"80110a": [when({"dies": THEIRS}, pay([{"pay_life": 3}], who={"controller_of": "that"}, **{"else": [{"put_onto_battlefield": {"what": "that", "yours": True}}]}))]},
    "Sailors' Bane": {"56d826": [{"change_cost": {"spells": "this", "by": {"times": [-1, {"count_sel": {"together": [cards(z, {"any_of": [INSTANT_OR_SORCERY, "has_adventure"]}) for z in ("exile", "graveyard")]}}]}}}]},
    "Saw": {"da0aa4": [when({"attacks": "host"}, pay([{"sacrifice": {"what": every("other", {"not": "host"})}}], {"draw": {}}))]},
    "Go Blank": {"2bf8ff": body({"discard": {"who": FIRST, "count": 2}}, {"exile": cards("graveyard", "any", FIRST)}, targets=[ANY_PLAYER])},
    "Follow the Lumarets": {"ce7810": body({"look_at": top(4)}, pick("last", {"any_of": [CREATURE, LAND]}, up_to=True, reveal=True, count={"if": {"is": did({"gains_life": "you"}), "then": 2, "else": 1}}), {"return_to_hand": "picked"}, REST_TO_BOTTOM)},
    "Phelddagrif": {"86eb5b": hippo("G", "trample", token("1/1 green Hippo creature token", who=FIRST)), "a4e6ab": hippo("W", "flying", {"gain_life": {"who": FIRST, "amount": 2}}),
        "cff393": [activated([{"mana": "{U}"}], {"return_to_hand": "this"}, {"may": {"who": FIRST, "do": [{"draw": {"who": FIRST}}]}}, targets=[AN_OPPONENT])]},
    "Haunting Imitation": {"7b541b": body({"reveal": {"top_cards": {"who": "each_player", "count": 1}}}, if_(at_least({"count_sel": among("last", CREATURE)}),
        {"create_copy": {"of": among("last", CREATURE), "except": [{"set_pt": [1, 1]}, {"add_subtype": "Spirit"}, {"add_keyword": "flying"}]}}, otherwise=[{"return_to_hand": "this"}]))},
    "Blood Tyrant": {"8b2e93": [when(UPKEEP, {"lose_life": {"who": "each_player", "amount": 1}}, put("this", {"done_to": "affected"}))]},
    "Sapphire Charm": {"825122": {"modes": [body({"later": {"when": EACH_UPKEEP, "do": [{"draw": {"who": FIRST}}]}}, targets=[ANY_PLAYER]),
        body(modify(FIRST, {"add_keyword": "flying"}), targets=[permanent(CREATURE)]), body({"phase_out": {"what": FIRST}}, targets=[permanent(CREATURE, THEIRS)])]}},
    "Duggan, Private Detective": {"28c5a4": [activated([{"mana": "{1}{G}"}, "tap"], damage({"times": [2, {"power_of": "this"}]}, FIRST), targets=[permanent(CREATURE, "other")], only_once=True)]},
    "Champion of Stray Souls": {"0b8fba": [activated([{"mana": "{5}{B}{B}"}], {"put_on_library": {"what": "this"}}, **{"from": "graveyard"})]},
    "Eriette, the Beguiler": {"ed7d8f": [when({"becomes_attached": {"what": every({"subtype": "Aura"}, YOURS), "to": every(NONLAND, THEIRS)}}, modify("that", "gain_control", until={"while_it": {"has_attached": {"is": "aimed"}}}),
        **{"if": {"at_least": [{"mana_value_of": "aimed"}, {"mana_value_of": "that"}]}})]},
    "Glorfindel, Dauntless Rescuer": {"94c925": [{"triggered": {"when": {"scries": "you"}, "do": {"modes": [body(modify("this", {"add_pt": [1, 1]}, {"combat": {"must_be_blocked": "any"}})), body(modify("this", {"add_pt": [1, 1]}, {"combat": {"max_blockers": 1}}))]}}}]},
    "Spire Mechcycle": {"07c48a": [activated([{"tap_others": {"what": every("other", MOUNT_OR_VEHICLE)}}], modify("this", {"add_type": "creature"}, until="forever"), put("this", count("other", YOURS, MOUNT_OR_VEHICLE)), called="exhaust", only_once=True)]},
    "Vance's Blasting Cannons": {"c7dfa9": [when({"casts_spell": {"who": "you"}}, may({"transform": "this"}), nth=3)]},
    "Pelt Collector": {"66eafc": [when({"any_of": [{"enters": OTHER_CREATURE}, {"dies": OTHER_CREATURE}]}, put("this"), **{"if": stronger("that", "this")})]},
    "Psychic Vortex": {"57d8df": [{"keywords": [{"cumulative_upkeep": [{"do": [{"draw": {}}]}]}]}]},
    "Diabolic Servitude": {"b0c6c9": [when({"enters": "this"}, {"put_onto_battlefield": {"what": FIRST}}, {"note_objects": "last"}, targets=[grave(CREATURE)])],
        "a4bf12": [when({"dies": "noted"}, {"exile": "that"}, {"return_to_hand": "this"})], "4e90fd": [when({"leaves": "this"}, {"exile": each("noted")})]},
    "Once and Future": {"8dc32e": body(if_(at_least({"spent_of": {"what": "G", "word": True}}, 3), {"return_to_hand": {"together": [FIRST, SECOND]}}, otherwise=[{"return_to_hand": FIRST}, {"put_on_library": {"what": SECOND}}]), {"exile": "this"},
        targets=[grave("any"), {**grave("any", min=0), "another": True}]), "51cd20": {"effects": []}},
    "The Book of Vile Darkness": {"3014f6": [activated(["tap", "exile_this", {"exile": {"what": every(ARTIFACT, {"named": "Eye of Vecna"}), "from": "battlefield"}}, {"exile": {"what": every(ARTIFACT, {"named": "Hand of Vecna"}), "from": "battlefield"}}],
        token("Vecna, a legendary 8/8 black Zombie God creature token with indestructible", **{"except": [{"add_abilities_of": {"of": "paid", "only": "triggered"}}]}))]},
    "The Fourteenth Doctor": {"9c6721": [{"enters_as_copy": {"of": every(DOCTOR, {"owner": "you"}, {"this_turn": {"moves": {"what": "any", "from": "library", "to": "graveyard"}}}), "from": "graveyard",
        "with": [{"gives": [{"add_ability": static("this", {"add_keyword": "haste"}, **{"if": did({"enters": "this"})})}]}]}}]},
    "Time Lord Regeneration": {"658377": body(modify(FIRST, {"add_ability": when({"dies": "this"}, {"dig_until": {"until": every(CREATURE, {"subtype": "Time Lord"})}}, {"put_onto_battlefield": {"what": "last"}}, REST_TO_BOTTOM)}), targets=[permanent({"subtype": "Time Lord"}, YOURS)])},
    "Diligent Zookeeper": {"ef759f": [static(every(CREATURE, {"not": {"subtype": "Human"}}, YOURS), {"add_pt": [lowest_of({"kinds": {"of": "that", "what": "creature_type"}}, 10)] * 2})]},
    "Memory Vessel": {"d067db": [activated(["tap", "exile_this"], {"exile": {"top_cards": {"who": "each_player", "count": 7}}}, {"for_each": {"of": "each_player", "do": [{"may_play": {"what": among("last", {"owned_by": "that_player"}), "who": "that_player", "until": {"turn_of": "you"}}}]}},
        {"rules_for": {"who": "each_player", "rules": [{"cant_play": every(LAND, {"in_zone": "hand"})}, {"cant_cast": {"from": ["hand"]}}], "until": "your_next_turn"}}, sorcery_speed=True)]},
    "Feral Encounter": {"b5e556": body({"look_at": top(5)}, pick("last", CREATURE, up_to=True), {"exile": "picked"}, {"may_play": {"what": "last", "only_cast": True}}, REST_TO_BOTTOM,
        {"later": {"when": EACH_COMBAT, "until": "end_of_turn", "do": [damage({"power_of": FIRST}, SECOND, **{"from": FIRST})], "targets": [permanent(CREATURE, YOURS), permanent(CREATURE, {"not": YOURS}, min=0)]}})},
    "Goliath Hatchery": {"40eab1": [when(UPKEEP, pick(each(CREATURE, YOURS)), {"draw": {"count": {"toxic_of": "picked"}}}, **{"if": {"any_player": ["each_opponent", at_least({"poison_of": "that_player"}, 3)]}})]},
    "Murktide Regent": {"511768": [{"enters_with": {"counters": [["+1/+1", {"count_sel": cards("exile", every(INSTANT_OR_SORCERY, "exiled_with_this"), "each_player")}]]}}]},
    "Thassa's Emissary": {"562b42": [when({"deals_damage": {"source": {"any_of": ["this", "host"]}, "to": "player", "combat_only": True}}, {"draw": {}})]},
    "Riches": {"225d6d": body(pick(theirs("that_player", CREATURE), who="each_opponent"), modify("picked", "gain_control", until="forever"))},
    "Mitotic Manipulation": {"b92546": body({"look_at": top(7)}, pick("last", every(PERMANENT_CARD, {"shares": {"what": "name", "with": {"each": "any"}}}), up_to=True), {"put_onto_battlefield": {"what": "picked"}}, {"put_on_library": {"what": "rest", "bottom": True}})},
    "Stream of Thought": {"b26d68": body({"mill": {"who": FIRST, "count": 4}}, pick(cards("graveyard"), count=4, up_to=True), {"shuffle_into_library": "picked"}, targets=[ANY_PLAYER])},
    "Kaya, Ghost Assassin": {"0f5feb": loyalty(0, pick({"together": [{"each": "this"}, FIRST]}), {"exile": "picked"}, {"later": {"when": UPKEEP, "do": [{"put_onto_battlefield": {"what": "last"}}]}}, {"lose_life": {"amount": 2}}, targets=[permanent(CREATURE, min=0)])},
    "The Day of the Doctor": {"7b5fc5": [when({"chapter": [1, 2, 3]}, {"dig_until": {"until": {"supertype": "legendary"}, "exile": True}}, {"may_play": {"what": "last", "until": {"while_this": "any"}}}, REST_TO_BOTTOM)],
        "9b50af": [when({"chapter": [4]}, pick(each(DOCTOR), up_to=True, count=3), may({"exile": {"except": [EACH_CREATURE, "picked"]}}, damage(13, "you")))]},
    "Tapestry Warden": {"87002b": [static(every(CREATURE, YOURS, "more_toughness_than_power"), {"rule": "stations_by_toughness"})]},
    "Breathstealer's Crypt": {"7e3f01": [rules({"instead_of_draw": {"do": [{"draw": {"who": "that_player"}}, {"reveal": "drawn"}, if_(at_least({"count_sel": among("drawn", CREATURE)}), pay([{"pay_life": 3}], who="that_player", **{"else": [{"discard_cards": "drawn"}]}))]}}, who="each_player")]},
    "Bitter Feud": {"e1228b": [{"as_enters": [{"choose": {"what": {"player": "each_player"}, "count": 2}}]}], "5aae26": [{"change_damage": {"from": {"controlled_by": "chosen_player"}, "to": {"players": "chosen_player", "permanents": {"controlled_by": "chosen_player"}}, "times": 2, "across": True}}]},
    "Wicked Slumber": {"257116": body({"tap": FIRST}, pick(FIRST), STUN, pick(FIRST), STUN, targets=[permanent(CREATURE, min=0, max=2)])},
    "Lady Loki, Agent of Chaos": {"6176dc": [when({"casts_spell": {"who": "you", "what": {"first_each_turn": {"any_of": [INSTANT_OR_SORCERY, {"subtype": "Villain"}]}}}}, {"exile": "that"}, {"dig_until": {"until": NONLAND, "exile": True}},
        damage(either_way({"mana_value_of": "that"}, {"mana_value_of": "last"}), "each_opponent"), {"cast": {"what": "last", "count": 1}})]},
    "Gorm the Great": {"91948e": [static("this", {"combat": {"must_be_blocked": "any"}}, {"combat": {"must_be_blocked_by": 2}})]},
    "Seascape Aerialist": {"3b8a3f": [when(ALLY_COMES, may(modify(each(CREATURE, {"subtype": "Ally"}, YOURS), {"add_keyword": "flying"})))]},
    "Trial of Agony": {"8dd097": body(pick(FIRST, who={"controller_of": FIRST}), damage(5, "picked"), modify("rest", {"rule": "cant_block"}), targets=[permanent(CREATURE, THEIRS, min=2, max=2, limit={"same": "controller"})])},
    "Thromok the Insatiable": {"a9da99": [{"keywords": [{"devour": {"number": "chosen_number", "filter": CREATURE}}]}]},
    "Zygon Infiltrator": {"69f063": [activated([{"mana": "{2}{U}"}], {"tap": FIRST}, put(FIRST, 1, "stun"), {"become_copy": {"what": "this", "of": FIRST, "until": {"while": {"matches": [FIRST, "tapped"]}}}}, targets=[permanent(CREATURE, "other")], sorcery_speed=True)]},
    "Seasoned Cryomancer": {"e93d96": [when({"enters": "this"}, {"draw": {"count": 2}}, {"discard": {"count": 2}}, if_(at_least({"count_sel": among("moved", NONLAND)}), {"when_you_do": body({"tap": FIRST}, put(FIRST, 1, "stun"), targets=[permanent(CREATURE, min=0, max={"count_sel": among("moved", NONLAND)})])}))]},
    "Lara Croft, Tomb Raider": {"a71cb7": [when({"attacks": "this"}, {"exile": FIRST}, put("last", 1, "discovery"), {"rules_for": {"rules": [{"may_play": {"from": "exile", "what": {"has_counter": "discovery"}, "anyones": True, "once": True}}]}},
        targets=[target({"card_in": {"zone": "graveyard", "filter": every({"supertype": "legendary"}, {"any_of": [ARTIFACT, LAND]})}}, min=0)])]},
    "Anep, Vizier of Hazoret": {"29f73a": [{"as_attacks": [may({"action": "exert"}, {"when_you_do": body({"exile": top(2)}, {"may_play": {"what": "last", "until": "end_of_your_next_turn"}})})]}]},
    "Legerdemain": {"2389a9": body({"exchange_control": [FIRST, SECOND]}, targets=[permanent({"any_of": [ARTIFACT, CREATURE]}), {**permanent({"any_of": [every(ARTIFACT, {"where": {"matches": [FIRST, ARTIFACT]}}), every(CREATURE, {"where": {"matches": [FIRST, CREATURE]}})]}), "another": True}])},
    "Sigardian Zealot": {"a62e54": [when(COMBAT, pick(EACH_CREATURE, any_number=True, limit={"different": "power"}), modify("picked", {"add_pt": [{"power_of": "this"}, {"power_of": "this"}]}, {"add_keyword": "vigilance"}))]},
    "Stilt-Man, Towering Terror": {"a4d366": [when({"deals_damage": {"source": every({"subtype": "Villain"}, YOURS), "to": "player", "combat_only": True}}, modify(FIRST, "gain_control", {"add_ability": static("this", {"rule": "cant_be_sacrificed"})}, until="end_of_your_next_turn"),
        targets=[permanent({"not": CREATURE}, NONLAND, {"controlled_by": "that_player"})], one_or_more=True)]},
    "Wild Shape": {"da4cf5": {"modes": [beast(1, 3, "Turtle", "hexproof"), beast(1, 5, "Spider", "reach"), beast(3, 3, "Elephant", "trample")]}},
    "Glimpse the Cosmos": {"434ed8": {"effects": [], "card": {"ways": [{"name": "from graveyard", "cost": "{U}", "from": "graveyard", "exile_after": True, "if": at_least(count({"subtype": "Giant"}, YOURS))}]}}, "8f7035": body({"look_at": top(3)}, pick("last"), {"return_to_hand": "picked"}, {"put_on_library": {"what": "rest", "bottom": True}})},
    "Tawnos, Solemn Survivor": {"b8d781": [activated([{"mana": "{1}{W}{U}{B}"}, "tap", {"sacrifice": {"what": every(ARTIFACT, "token"), "count": 2}}, {"exile": {"what": {"any_of": [ARTIFACT, CREATURE]}, "from": "graveyard"}}],
        {"create_copy": {"of": among("paid", {"not": "token"}), "except": [{"add_type": "artifact"}]}}, sorcery_speed=True)]},
    "Mercy Killing": {"d7f1e6": body({"controller_sacrifices": FIRST}, token("1/1 green and white Elf Warrior creature token", who={"controller_of": FIRST}, count={"power_of": FIRST}), targets=[permanent(CREATURE)])},
    "The Five Doctors": {"256864": body(pick({"together": [cards("library"), cards("graveyard")]}, DOCTOR, count=5, up_to=True, reveal=True, search=True, library_optional=True), if_("kicked", {"put_onto_battlefield": {"what": "picked"}}, otherwise=[{"return_to_hand": "picked"}]), {"shuffle": "searched"})},
    "Hearth Elemental": {"41cec3": [{"change_cost": {"spells": "this", "by": {"times": [-1, {"count_sel": cards("graveyard", LOOK_OR_CAST)}]}}}]},
    "Ellie, Vengeful Hunter": {"e86cda": [activated([{"pay_life": 2}, {"sacrifice": {"what": every(CREATURE, "other")}}], damage(2, FIRST), modify("this", {"add_keyword": "indestructible"}), targets=[ANY_PLAYER])]},
    "Kamahl's Summons": {"9c8ac7": body(pick(hand_of("that_player"), CREATURE, who="each_player", any_number=True, reveal=True), {"for_each": {"of": "each_player", "do": [token("2/2 green Bear creature token", who="that_player", count={"count_sel": among("picked", {"owned_by": "that_player"})})]}})},
    "Frantic Scapegoat": {"6469aa": [when({"enters": OTHER_CREATURE}, pick("those", "on_battlefield", up_to=True), if_(at_least({"count_sel": "picked"}), modify("picked", *SUSPECTED, until="forever"), {"unmark": {"what": "this", "word": "suspected"}}), one_or_more=True,
        **{"if": {"matches": ["this", {"marked": "suspected"}]}})]},
    "Spectral Grasp": {"ecca59": [static("host", {"combat": {"cant_attack": {"near": "you"}}})], "8ef2c5": [static("host", {"combat": {"cant_block": {"each": every(CREATURE, YOURS)}}})]},
    "Return of the Mole Man": {"021d2d": [activated([{"mana": "{5}{G}"}, "sacrifice_this"], token("1/1 green Minion creature token named Moloid", count={"count_sel": cards("graveyard", PERMANENT_CARD)}, **{"except": [{"add_ability": when({"attacks": "this"}, may({"mill": {"count": 1}}))}]}), sorcery_speed=True)]},
    "Assimilate the Wounded": {"2ea51d": body(as_borg(FIRST),
        targets=[target({"card_in": {"zone": "graveyard", "filter": every(CREATURE, {"owner": "opponent"}, {"this_turn": {"moves": {"what": "any", "from": "battlefield", "to": "graveyard"}}})}}, min=0, max={"count_sel": "each_opponent"}, limit={"different": "owner"})])},
    "Blood Sun": {"9328da": [static(LAND, "lose_non_mana_abilities")]},
    "Gather Specimens": {"4fbded": body({"emblem": {"abilities": [static(every(CREATURE, THEIRS), {"add_ability": {"enters_with": {"under": {"controller_of": "giver"}}}})], "text": "Creatures that would enter under the control of opponents come to you.", "until": "end_of_turn"}})},
    "Volcano Hellion": {"ae0f75": [when(UPKEEP, pay("{1}", times={"life_of": "you"}, **{"else": [{"sacrifice_objects": "this"}]}), **{"if": {"came_since_upkeep": "this"}})],
        "f3fd9e": [when({"enters": "this"}, {"choose": {"what": {"number": [0, {"plus": [{"life_of": "you"}, {"toughness_of": FIRST}]}]}}}, damage("chosen_number", {"together": ["you", FIRST]}, for_sure=True), targets=[permanent(CREATURE)])]},
    "Synthesis Pod": {"cc25d9": [activated([{"mana": "{1}{U/P}"}, "tap", {"exile": {"what": "any", "from": "stack"}}], {"dig_until": {"who": FIRST, "until": {"where": {"all": equal({"mana_value_of": "whom"}, {"plus": [{"mana_value_of": "paid"}, 1]})}}, }},
        {"exile": "last"}, {"shuffle": FIRST}, {"cast": {"what": "last"}}, targets=[AN_OPPONENT])]},
    "Squall, Gunblade Duelist": {"06f0c6": [{"as_enters": [{"choose": {"what": {"number": [0, 20]}}}]}], "0dbcfb": [when({"attacks_player": {"what": "any", "whom": "opponent"}}, damage({"power_of": "this"}, "that_player"), one_or_more=True,
        **{"if": at_least({"count_sel": among("those", {"any_of": [equals_chosen("power_of"), equals_chosen("toughness_of")]})})})]},
    "Battletide Alchemist": {"ed8721": [{"change_damage": {"to": "player", "prevent": count({"subtype": "Cleric"}, YOURS), "may": True}}]},
    "Hama, the Bloodbender": {"a82a06": [when({"enters": "this"}, {"mill": {"who": FIRST, "count": 3}}, pick(cards("graveyard", every(NONLAND, {"not": CREATURE}), FIRST), up_to=True), {"exile": "picked"},
        {"may_play": {"what": "last", "only_cast": True, "until": {"while_this": YOURS}, "cost": [{"its_mana": {"as_generic": True, "waterbend": True}}], "if": "your_turn"}}, targets=[AN_OPPONENT])]},
    "April O'Neil, Hacktivist": {"338317": [when(END_STEP, {"draw": {"count": {"kinds": {"of": {"objects_of": {"casts_spell": {"who": "you"}}}, "what": "card_type"}}}})]},
    "Elvish Refueler": {"b38695": [static(YOURS, {"more_uses": {"called": "exhaust"}}, **{"if": {"all": ["your_turn", {"not": did({"activates": {"who": "you", "called": "exhaust"}})}]}})]},
    "Brad Boimler, Eager Ensign": {"aad9c3": [when({"becomes_tapped": "this"}, {"emblem": {"abilities": [{"change_counters": {"on": YOURS, "plus": 1}}], "text": "One more counter of each kind on permanents you control.", "until": "end_of_turn"}})]},
    "Dance of Many": {"d6f9cc": [when({"enters": "this"}, {"create_copy": {"of": FIRST}}, {"note_objects": "last"}, targets=[permanent(CREATURE, {"not": "token"})])],
        "b4637d": [when({"leaves": "this"}, {"exile": each("noted")})], "469410": [when({"leaves": "noted"}, {"sacrifice_objects": "this"})]},
    "Titania's Song": {"0dc0c4": [static(every(ARTIFACT, {"not": CREATURE}), "lose_all_abilities", {"add_type": "creature"}, {"set_pt": [{"mana_value_of": "that"}] * 2}, lingers=True)]},
    "Q, Stacking the Deck": {"05b169": [when({"enters": "this"}, {"shuffle": "you"}, {"dig_until": {"until": NONLAND, "exile": True}}, modify("last", {"add_ability": activated([{"exile": {"what": "any", "from": "hand"}}],
        {"copy_cards": {"what": "this"}}, {"cast": {"what": "last", "free": False}}, **{"from": "exile", "if": "your_turn"})}, until="forever"))]},
    "Trove of Temptation": {"a16cee": [rules({"must_attack_with_one": {"near": "you"}}, who="each_opponent")]},
    "Space Beleren": {"deb791": [{"keywords": ["space sculptor"]}], "e96d04": loyalty(1, *(modify(each(CREATURE, {"marked": s}), {"blocked_only_by": {"marked": s}}) for s in SECTORS)),
        "a3442f": loyalty(-1, *in_sector(put)), "159fe1": loyalty(-5, *in_sector(lambda those: {"destroy": those}))},
    "Order of Succession": {"111f90": body({"choose": {"what": {"word": ["left", "right"]}}}, if_({"chose": "left"}, succession("left_of"), otherwise=[succession("right_of")]), DONE_HANDING)},
    "The Face of Boe": {"4e6d48": [activated(["tap"], pick(hand_of("you"), {"has_keyword": "suspend"}, up_to=True), {"cast": {"what": "picked", "free": False, "cost": [{"to_do": {"action": "suspend", "with": "picked"}}]}}, sorcery_speed=True)]},
    "Inniaz, the Gale Force": {"5f0b0f": [when({"attack_with": {"what": every(CREATURE, {"keyword": "flying"}), "at_least": 3}}, succession("right_of", "you"), DONE_HANDING)]},
    "Storyweave": {"e17cc0": {"modes": [body(put(FIRST, 2), targets=[permanent(CREATURE, YOURS)]), body(put(FIRST, 2, "lore"), {"emblem": {"abilities": [static(every(CREATURE, ENCHANTMENT, YOURS), {"enters_with": {"counters": [["+1/+1", 2]]}})],
        "text": "Two more +1/+1 counters on the next enchantment creatures.", "until": {"end_of_turn_or": {"enters": every(CREATURE, ENCHANTMENT, YOURS)}}}}, targets=[permanent({"subtype": "Saga"}, YOURS)])]}},
    "Undiscovered Paradise": {"2d2a9a": [activated(["tap"], {"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"]}}, {"as_you_untap": [{"return_to_hand": "this"}]})]},
    "Parnesse, the Subtle Brush": {"ffa991": [when({"copies_spell": {"who": "you"}}, may({"copy_spell": {"who": FIRST, "what": "that", "new_targets": True}}, who=FIRST), targets=[target({"player": "opponent"}, min=0)])]},
    "The Celestial Toymaker": {"8cc470": [when({"attacks": "this"}, pick(top(3), any_number=True), {"reveal": "last"}, {"note_objects": "last"}, {"choose_pile": {"who": {"defending": "this"}, "face_down": "rest"}}, {"return_to_hand": "last"},
            if_(at_least({"count_sel": among("rest", "noted")}), {"exile": "rest"}, otherwise=[{"exile_face_down": {"what": "rest"}}]))],
        "8993b6": [when(EACH_END_STEP, {"lose_life": {"who": "each_opponent", "amount": {"times": [2, {"happened": {"any_of": [{"does": {"who": "any", "word": w}} for w in ("makes piles", "guesses")]}}]}}})]},
    "Secret Invasion": {"0bb628": [when({"enters": "this"}, {"exile_until_leaves": FIRST}, {"become_copy": {"what": "host", "of": "moved", "until": {"while_this": "any"}}}, targets=[permanent(CREATURE, {"not": "host"}, min=0)])]},
    "Uvilda, Dean of Perfection": {"fe5ba7": [activated(["tap"], pick(hand_of("you"), INSTANT_OR_SORCERY, up_to=True), {"exile": "picked"}, put("last", 3, "refine"), modify("last",
        {"add_ability": when(UPKEEP, {"remove_counters": {"from": "this", "kind": "refine"}}, **{"from": "exile"})},
        {"add_ability": when({"loses_counters": {"what": "this", "kind": "refine", "last": True}}, {"cast": {"what": "this", "free": False, "cost": [{"its_mana": {"less": "{4}"}}]}}, **{"from": "exile"})}, until="forever"))]},
    "Nassari, Dean of Expression": {"b0ca30": [when(UPKEEP, {"exile": {"top_cards": {"who": "each_opponent"}}}, {"may_play": {"what": "last", "only_cast": True, "any_mana": "color"}})]},
    "Halimar Tidecaller": {"8785b6": [when({"enters": "this"}, may({"return_to_hand": FIRST}), targets=[grave({"has_keyword": "awaken"})])]},
    "Wonder Man, Hollywood Hero": {"3b7ff6": [static(YOURS, {"more_uses": {"called": "power_up", "times": 1}})]},
    "Moment of Silence": {"e20139": body({"skip_step": {"who": FIRST, "step": "begin_combat", "this_turn": True}}, targets=[ANY_PLAYER])},
    "Sanar, Innovative First-Year": {"b7f9a5": [when({"step_begins": {"step": "precombat_main"}}, {"dig_until": {"until": NONLAND, "count": {"kinds": {"of": MINE, "what": "color"}}}}, {"reveal": "dug"},
        *(if_(at_least(count({"color": c}, YOURS)), pick("dug", every({"color": c}, {"in_zone": "library"}), up_to=True), {"exile": "picked"}, {"may_play": {"what": "last", "only_cast": True}}) for c in "WUBRG"),
        {"shuffle": "you"})]},
    "Unpredictable Cyclone": {"66f952": [rules({"instead_of_draw": {"cycling": every("other", NONLAND), "do": [{"dig_until": {"until": {"shares": {"what": "card_type", "with": "that"}}, "exile": True}}, {"cast": {"what": "last"}},
        {"put_on_library": {"what": among("dug", {"in_zone": "exile"}), "bottom": True, "random": True}}]}})]},
    "Gift of Perfection": {"4ab7ee": body({"dig_until": {"who": "each_opponent", "until": CREATURE}}, pick("last", CREATURE), as_borg("picked"),
        {"put_on_library": {"what": among("dug", {"in_zone": "library"}), "bottom": True, "random": True}})},
    "Ravager Wurm": {"49dfeb": [{"triggered": {"when": {"enters": "this"}, "do": {"choose": 1, "at_least": 0, "modes": [
        body({"fight": ["this", FIRST]}, targets=[permanent(CREATURE, {"not": YOURS})]), body({"destroy": FIRST}, targets=[permanent(LAND, "has_other_ability")])]}}}]},
    "Bound by Moonsilver": {"b6d2ac": [static("host", {"rule": "cant_attack"}, {"rule": "cant_block"}, {"rule": "cant_transform"})]},
    "Melira, the Living Cure": {"6fbf19": [{"change_player_counters": {"who": "you", "kind": "poison", "becomes": 1, "no_more_this_turn": True}}],
        "63f4e3": [activated(["exile_this"], {"later": {"when": {"moves": {"what": {"is": FIRST}, "from": "battlefield", "to": "graveyard"}}, "until": "end_of_turn", "do": [{"put_onto_battlefield": {"what": "that"}}]}},
        targets=[permanent({"any_of": [CREATURE, ARTIFACT]}, "other")])]},
    "Selective Adaptation": {"09b981": body({"reveal": top(7)}, *(x for k in KEYWORDS for x in (pick(top(7), every({"has_keyword": k}, {"not": {"marked": "chosen for"}})), modify("picked", {"mark": "chosen for"}))),
        pick(top(7), {"marked": "chosen for"}), {"put_onto_battlefield": {"what": "picked"}}, {"return_to_hand": among("rest", {"marked": "chosen for"})}, {"put_into_graveyard": among("rest", {"in_zone": "library"})})},
    "Phyrexian Furnace": {"6bd316": [activated(["tap"], {"exile": {"top_of_graveyard": {"who": FIRST, "bottom": True}}}, targets=[ANY_PLAYER])]},
    "K'Vort-Class Raider": {"6e76d4": [static({"any_of": ["this", every(CREATURE, YOURS)]}, {"add_keyword": "hexproof"}, **{"if": "your_turn"})]},
    "Bell Borca, Spectral Sergeant": {"efc0a4": [], "a9bd5e": [static("this", {"define_pt": [greatest({"objects_of": {"while_here": {"moves": {"what": {"not": "token"}, "to": "exile"}}}}, "mana_value"), 5]})]},
    "Takeno, Samurai General": {"5d485e": [static(every(CREATURE, YOURS, "other", {"subtype": "Samurai"}), {"add_pt": [{"keyword_of": {"of": "that", "named": "bushido"}}, {"keyword_of": {"of": "that", "named": "bushido"}}]})]},
    "Mesmeric Sliver": {"1fe322": [static({"subtype": "Sliver"}, {"add_ability": when({"enters": "this"}, may(*fateseal(1)))})]},
    "Gideon, the Oathsworn": {"c58320": loyalty(-9, {"exile": {"together": ["this", each(CREATURE, THEIRS)]}})},
    "Infinite Reflection": {"92065c": [when({"becomes_attached": {"what": "this", "to": CREATURE}}, {"become_copy": {"what": each(CREATURE, YOURS, {"not": "token"}, {"not": {"is": "that"}}), "of": "that", "until": "forever"}},
            **{"while": {"all": [{"matches": ["this", {"this_turn": {"enters": "any"}}]}, {"not": at_least({"happened": {"becomes_attached": {"what": "this", "to": "any"}}}, 2)}]}})],
        "5e62df": [static(every(CREATURE, YOURS, {"not": "token"}), {"add_ability": {"enters_as_copy": {"of": {"has_attached": "giver"}, "always": True}}})]},
    "Spider-Woman, Secret Agent": {"a95841": [when({"enters": "this"}, {"tap": FIRST}, modify(FIRST, {"rule": "cant_become_untapped"}, until={"while_this": YOURS}), targets=[permanent(CREATURE, THEIRS)])]},
    "Sphinx of the Chimes": {"88157f": [activated([{"discard": {"what": NONLAND, "count": 2}}, {"sharing": "name"}], {"draw": {"count": 4}})]},
    "Blood of the Martyr": {"5e5b48": body({"change_damage": {"how": {"to": "creature", "onto": "you", "may": True}}})},
    "Cathedral Membrane": {"99d323": [when({"dies": "this"}, damage(6, each(CREATURE, {"where": {"this_combat": did({"blocks_one": {"who": "this", "what": {"is": "whom"}}})}})),
        **{"if": {"during": ["begin_combat", "declare_attackers", "declare_blockers", "first_strike_damage", "combat_damage", "end_combat"]}})]},
    "Charisma": {"9dd4f0": [when({"deals_damage": {"source": "host", "to": "creature"}}, modify("that", "gain_control", until={"while_this": "any"}))]},
    "Kaima, the Fractured Calm": {"b20cc3": [when(END_STEP, pick(each(CREATURE, THEIRS, {"has_attached": every({"subtype": "Aura"}, YOURS)}), all=True), modify("picked", {"combat": "goaded"}, until="your_next_turn"), put("this", {"count_sel": "picked"}))]},
    "Compleat Devotion": {"cd4a37": body(modify(FIRST, {"add_pt": [2, 2]}), if_({"matches": [FIRST, {"has_keyword": "toxic"}]}, {"draw": {}}), targets=[permanent(CREATURE, YOURS)])},
    "Korvold, Gleeful Glutton": {"574efa": [{"change_cost": {"spells": "this", "by": {"times": [-1, {"kinds": {"of": {"objects_of": {"sacrifices": {"who": "you", "what": "any"}}}, "what": "card_type"}}]}}}],
        "a24b6e": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, put("this", {"kinds": {"of": cards("graveyard"), "what": "permanent_type"}}), {"draw": {"count": {"kinds": {"of": cards("graveyard"), "what": "permanent_type"}}}})]},
    "Nahiri's Wrath": {"bdf361": body(damage({"mana_value_of": "paid"}, FIRST), targets=[permanent(WALKER_TOO, min=0, max="x")])},
    "Freelance Muscle": {"64bbea": [when({"any_of": [{"attacks": "this"}, {"blocks": "this"}]}, modify("this", {"add_pt": [GREATEST_OF_BOTH, GREATEST_OF_BOTH]}))]},
    "Nahiri, Storm of Stone": {"c36a4c": [static(every(CREATURE, YOURS), {"add_keyword": "first_strike"}, **{"if": "your_turn"}), {"change_cost": {"abilities": "any", "called": "equip", "by": -1, "if": "your_turn"}}]},
    "Nemesis Phoenix": {"e6c9b2": [activated([{"mana": "{2}{R}"}], {"put_onto_battlefield": {"what": "this", "tapped": True, "attacking": True}}, **{"from": "graveyard", "if": every({"during": ["declare_attackers"]},
        at_least({"count_sel": {"players_who": ["each_opponent", at_least(count(CREATURE, YOURS, {"attacking_player": "whom"}))]}}, 2))})]},
    "Blinding Powder": {"a39d7b": [static("host", {"add_ability": activated([{"unattach": {"what": "giver"}}], {"change_damage": {"how": {"combat": True, "to": {"permanents": {"is": "this"}}, "prevent": "that_much"}}})})]},
    "Vhati il-Dal": {"4445ee": [activated(["tap"], {"choose": {"what": {"word": ["power 1", "toughness 1"]}}}, if_({"chose": "power 1"}, modify(FIRST, {"set_pt": [1, None]}), otherwise=[modify(FIRST, {"set_pt": [None, 1]})]), targets=[permanent(CREATURE)])]},
    "Starfleet Communicator": {"25cf82": [static("host", {"add_ability": when({"attacks": "this"}, {"choose": {"what": {"number": [COMMUNICATORS, COMMUNICATORS]}}}, {"draw": {"count": "chosen_number"}},
        pick(hand_of("you"), LAND, up_to=True, count="chosen_number"), {"put_onto_battlefield": {"what": "picked", "tapped": True}})})]},
    "Mind Bomb": {"23c210": body(pick(hand_of("that_player"), who="each_player", up_to=True, count=3), {"for_each": {"of": "each_player", "do": [{"add_up": {"count_sel": among("picked", {"owned_by": "that_player"})}}]}},
        {"discard_cards": "picked"}, damage({"plus": [3, {"times": [-1, {"added_up": "whom"}]}]}, "each_player"))},
    "Barren Glory": {"1d2c2c": [when(UPKEEP, "win_game", **{"if": every({"at_least": [0, count(YOURS, "other")]}, {"at_least": [0, {"hand_size_of": "you"}]})})]},
    "Voracious Dragon": {"9217e9": [when({"enters": "this"}, damage({"times": [2, {"count_sel": among("all_noted", {"subtype": "Goblin"})}]}, FIRST), targets=[target("any_target")])]},
    "Divine Intervention": {"fa7c80": [when({"caused": {"by": "you", "event": {"loses_counters": {"what": "this", "kind": "intervention", "last": True}}}}, "draw_game")]},
    "Knight of Wundagore": {"cd88fe": [when({"gets_counters": {"what": every(CREATURE, "other"), "kind": "+1/+1", "by": "you"}}, put("this"), once_per_turn=True)]},
    "Visions of Dread": {"9587c7": body(pick(cards("graveyard", CREATURE, who=FIRST), who=FIRST), {"put_onto_battlefield": {"what": "picked", "yours": True}}, targets=[AN_OPPONENT])},
    "Intercessor's Arrest": {"789ee4": [static("host", *({"rule": r} for r in ("cant_attack", "cant_block", "cant_crew", "cant_activate_but_mana")))]},
    "Gift of the Deity": {"e08fcc": [static(every("host", {"color": "B"}), {"add_pt": [1, 1]}, {"add_keyword": "deathtouch"})],
        "f656af": [static(every("host", {"color": "G"}), {"add_pt": [1, 1]}, {"combat": {"lures": "any"}})]},
    "Homura, Human Ascendant": {"e36259": [when({"dies": "this"}, {"put_onto_battlefield": {"what": "this", "transformed": True}})]},
    "Fear of Immobility": {"d67aa4": [when({"enters": "this"}, {"tap": FIRST}, if_({"matches": [FIRST, THEIRS]}, {"put_counters": {"on": FIRST, "kind": "stun"}}), targets=[permanent(CREATURE, min=0)])]},
    "Tazri, Stalwart Survivor": {"d2cbf8": [static(every(CREATURE, YOURS), {"add_ability": activated(["tap"], {"add_mana": {"of": {"colors_of": "this"}, "rule": {"only": {"ability": CREATURE}}}}, **{"if": {"matches": ["this", {"activated_at_least": 2}]}})})],
        "751921": [activated([{"mana": "{W}{U}{B}{R}{G}"}, "tap"], {"mill": {"count": 5}}, {"return_to_hand": among("last", CREATURE, "has_other_ability")})]},
    "Goblin Festival": {"28b869": [activated([{"mana": "{2}"}], damage(1, FIRST), {"flip_coins": {"lose": [{"choose": {"what": {"player": "each_opponent"}}}, {"give_control": {"what": "this", "to": "chosen_player", "until": "forever"}}]}}, targets=[target("any_target")])]},
    "The Caves of Androzani": {"9fb6ff": [when({"chapter": [2, 3]}, {"for_each": {"of": {"each": every({"not": {"subtype": "Saga"}}, "has_counters")}, "do": [{"choose": {"what": {"counter_kind": "that"}}}, may({"put_counters": {"on": "that", "kind": "chosen"}})]}})]},
    "Sheriff of Safe Passage": {"3a67a1": [{"enters_with": {"counters": [["+1/+1", {"plus": [1, count(OTHER_CREATURE)]}]]}}]},
    "Cemetery Desecrator": {"5ccb72": [when({"any_of": [{"enters": "this"}, {"dies": "this"}]}, pick(cards("graveyard", {"not": {"is": "this"}}, who="each_player")), {"exile": "picked"}, if_(at_least({"count_sel": "last"}), {"when_you_do": {"modes": [
        body({"remove_counters": {"from": FIRST, "count": {"mana_value_of": "last"}}}, targets=[permanent("any")]),
        body(modify(FIRST, {"add_pt": [{"times": [-1, {"mana_value_of": "last"}]}] * 2}), targets=[permanent(CREATURE, THEIRS)])]}}))]},
    "Expert-Level Safe": {"c15ac7": [activated([{"mana": "{1}"}, "tap"], {"vote": {"for": {"numbers": [1, 3]}, "choosers": {"together": ["you", FIRST]}, "secret": True}},
        if_(at_least({"count_sel": {"voters_of_number": "highest_vote"}}, 2), {"sacrifice_objects": "this"}, {"return_to_hand": WITH_THIS}, otherwise=[{"exile_face_down": {"what": top()}}]), targets=[AN_OPPONENT])]},
    "Confront the Past": {"9a1650": {"modes": [body({"put_onto_battlefield": {"what": FIRST}}, targets=[grave({"type": "planeswalker"}, {"mana_value_at_most": "x"})]),
        body({"remove_counters": {"from": FIRST, "kind": "loyalty", "count": {"times": [2, "x"]}}}, targets=[permanent({"type": "planeswalker"}, THEIRS)])]}},
    "Cloak and Dagger, Entwined": {"920b35": [when({"enters": "this"}, {"reveal": hand_of(FIRST)}, pick({"together": [hand_of(FIRST, NONLAND), SECOND]}, up_to=True), {"exile_until_leaves": "picked"},
        targets=[AN_OPPONENT, permanent(CREATURE, {"controlled_by": FIRST}, min=0)])]},
    "Savior of Ollenbock": {"12b65d": [when({"does": {"what": "this", "word": "trains"}}, {"exile": FIRST}, targets=[target({"any_of": [{"permanent": every(CREATURE, "other")}, {"card_in": {"zone": "graveyard", "filter": CREATURE}}]}, min=0)])],
        "956532": [when({"leaves": "this"}, {"put_onto_battlefield": {"what": WITH_THIS}})]},
    "Due Diligence": {"3081aa": [when({"enters": "this"}, modify(FIRST, {"add_pt": [2, 2]}, {"add_keyword": "vigilance"}), targets=[permanent(CREATURE, YOURS, {"not": "host"})])]},
    "Dr. McCoy, Surly Surgeon": {"8c7492": [{"instead_of_destroying": {"what": every(OTHER_CREATURE, {"has_counter": "+1/+1"}), "healed": True, "do": [{"remove_all_counters": {"from": "that", "kind": "+1/+1"}}]}}]},
    "Devouring Tendrils": {"d62f8e": body(damage({"power_of": FIRST}, SECOND, **{"from": FIRST}), {"later": {"when": {"dies": {"is": SECOND}}, "until": "end_of_turn", "do": [{"gain_life": {"amount": 2}}]}},
        targets=[permanent(CREATURE, YOURS), permanent(WALKER_TOO, {"not": YOURS})])},
    "Cmdr. Troi, Outgoing Empath": {"808962": [activated(["tap"], {"cast": {"who": FIRST, "what": hand_of(FIRST)}}, if_("done", {"copy_spell": {"what": "last", "new_targets": True}}, otherwise=[{"draw": {}}]),
        targets=[target({"player_who": {"one_of": {"players_who": ["each_opponent", {"turn_of": "whom"}]}}})])]},
    "Xathrid Demon": {"bee485": [when(UPKEEP, {"sacrifice": {"what": every(CREATURE, "other")}}, if_(at_least({"count_sel": "moved"}), {"lose_life": {"who": "each_opponent", "amount": {"power_of": "moved"}}},
        otherwise=[{"tap": "this"}, {"lose_life": {"amount": 7}}]))]},
    "Kentaro, the Smiling Cat": {"682b08": [rules({"may_play": {"what": {"subtype": "Samurai"}, "cost": [{"its_mana": {"as_generic": True}}]}})]},
    "Mana Maze": {"c201cc": [rules({"cant_cast": {"what": {"shares": {"what": "color", "with": {"last_of": {"casts_spell": {"who": "any"}}}}}}}, who="each_player")]},
    "Arboria": {"7bde55": [rules({"cant_be_attacked": {"by": "any"}}, who={"players_who": ["each_player", {"not": {"last_turn": {"of": "whom", "is": {"any_of": [
        at_least({"happened_to": {"what": e, "who": "whom"}}) for e in ({"casts_spell": {"who": "any"}}, {"enters": {"not": "token"}})]}}}}]})]},
    "Rise from the Wreck": {"8dfcc5": body({"return_to_hand": {"together": [{"target": n} for n in range(4)]}}, targets=[grave(CREATURE, min=0), grave({"subtype": "Mount"}, min=0), grave({"subtype": "Vehicle"}, min=0), grave(CREATURE, "no_abilities", min=0)])},
    "Portcullis": {"e153c4": [when({"enters": CREATURE}, {"exile": "that"}, {"later": {"when": {"leaves": "this"}, "until": "forever", "do": [{"put_onto_battlefield": {"what": "last"}}]}},
        **{"if": at_least(count(CREATURE, {"not": {"is": "that"}}), 2)})]},
    "Elfhame Sanctuary": {"1d1110": [when(UPKEEP, may(pick(cards("library"), BASIC_LAND, search=True, reveal=True), {"return_to_hand": "picked"}, {"shuffle": "searched"}, {"skip_step": {"who": "you", "step": "draw", "this_turn": True}}))]},
    "Spined Sliver": {"48fe07": [when({"becomes_blocked": {"subtype": "Sliver"}}, modify("that", {"add_pt": [count(CREATURE, {"blocks": "that"})] * 2}))]},
    "Faith Healer": {"5a826b": [activated([{"sacrifice": {"what": ENCHANTMENT}}], {"gain_life": {"amount": {"mana_value_of": "paid"}}})]},
    "Kylox, Visionary Inventor": {"254545": [when({"attacks": "this"}, {"sacrifice": {"what": every(CREATURE, "other"), "any_number": True}}, {"exile": top({"power_of": "moved"})}, {"cast": {"what": "last", "spell": INSTANT_OR_SORCERY, "rest": True}})]},
    "Grand Master of Flowers": {"be3fcc": loyalty(1, modify(FIRST, {"rule": "cant_attack"}, {"rule": "cant_block"}, until="your_next_turn"), targets=[permanent(CREATURE, *({"not": {"has_keyword": k}} for k in ("first_strike", "double_strike", "vigilance")))])},
    "Borderland Explorer": {"6a654c": [when({"enters": "this"}, pick(hand_of("that_player"), who="each_player", up_to=True), {"discard_cards": "picked"}, {"for_each": {"of": {"owner_of": "picked"}, "do": [
        may(pick(cards("library", who="that_player"), BASIC_LAND, who="that_player", search=True, reveal=True), {"return_to_hand": "last"}, {"shuffle": "that_player"}, who="that_player")]}})]},
    "Tatsumasa, the Dragon's Fang": {"880f94": [activated([{"mana": "{6}"}, "exile_this"], token("5/5 blue Dragon Spirit creature token with flying"), {"later": {"when": {"dies": {"is": "last"}}, "until": "forever", "do": [{"put_onto_battlefield": {"what": "this"}}]}})]},
    "Ink-Treader Nephilim": {"2a702b": [when({"casts_spell": {"who": "any", "what": every(INSTANT_OR_SORCERY, {"targets_only": {"permanent": "this"}})}}, {"copy_spell": {"what": "that", "aimed_at": {"each": every(CREATURE, "other")}}})]},
    "Stay Hidden, Stay Silent": {"17a7b8": [activated([{"mana": "{4}{U}{U}"}], {"shuffle_into_library": "host"}, "manifest_dread", sorcery_speed=True)]},
    "Exile": {"3478a9": body({"exile": FIRST}, {"gain_life": {"amount": {"toughness_of": FIRST}}}, targets=[permanent(CREATURE, {"not": {"color": "W"}}, "attacking")])},
    "Etched Slith": {"cf81aa": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, put("this"), {"when_you_do": body(may({"remove_counters": {"from": FIRST, "count": 1}}), targets=[target({"any_of": [{"permanent": "other"}, {"player": "opponent"}]})])})]},
    "Stronghold Arena": {"9d6992": [when({"deals_damage": {"source": every(CREATURE, YOURS), "to": "player", "combat_only": True}}, may({"reveal": top()}, {"return_to_hand": "last"}, {"lose_life": {"amount": {"mana_value_of": "last"}}}), one_or_more=True)]},
    "Serpentine Curve": {"f7cfc6": body(token("0/0 green and blue Fractal creature token"), put("last", {"plus": [1, {"count_sel": {"together": [cards("exile", INSTANT_OR_SORCERY), cards("graveyard", INSTANT_OR_SORCERY)]}}]}))},
    "Ancestral Knowledge": {"b42260": [when({"enters": "this"}, pick(top(10), any_number=True), {"exile": "picked"}, {"put_on_library": {"what": "rest", "ordered": True}})]},
    "Dream Tides": {"29bcd1": [static(CREATURE, {"rule": "doesnt_untap"})],
        "0668e2": [when(EACH_UPKEEP, pick({"each": every(CREATURE, "tapped", {"not": {"color": "G"}}, {"controlled_by": "that_player"})}, who="that_player", any_number=True),
            {"pay": {"who": "that_player", "cost": "{2}", "times": {"count_sel": "picked"}, "then": [{"untap": "picked"}]}})]},
    "Agrus Kos, Wojek Veteran": {"5c1bf7": [when({"attacks": "this"}, modify({"each": every(CREATURE, "attacking", {"color": "R"})}, {"add_pt": [2, 0]}), modify({"each": every(CREATURE, "attacking", {"color": "W"})}, {"add_pt": [0, 2]}))]},
    "Captain Kirk, Boldly Going": {"61824d": [when({"any_of": [{"enters": "this"}, {"attacks": "this"}]}, pick({"together": [cards("library"), cards("graveyard")]}, {"any_of": [BASIC_LAND, {"named": "Starship Enterprise"}]}, search=True, reveal=True),
        {"return_to_hand": "picked"}, {"shuffle": "searched"})]},
    "Haktos the Unscarred": {"c0e5f1": [{"as_enters": [{"choose": {"what": {"number": [2, 4]}, "random": True}}]}],
        "5e19c9": [static("this", {"add_keyword": {"protection": {"any_of": [{"mana_value_at_least": {"plus": ["chosen_number", 1]}}, {"mana_value_at_most": {"plus": ["chosen_number", -1]}}]}}})]},
    "Shatterskull Charger": {"2f7615": [when(END_STEP, {"return_to_hand": "this"}, **{"if": {"not": {"matches": ["this", {"has_counter": "+1/+1"}]}}})]},
    "Archangel of Strife": {"e2e942": [{"as_enters": [{"vote": {"for": {"words": ["war", "peace"]}, "choosers": "each_player"}}, {"for_each": {"of": {"voters": "war"}, "do": [{"choose": {"what": {"player": "that_player"}, "adds": True}}]}}]}],
        "5afe5b": [static(every(CREATURE, {"controlled_by": "chosen_player"}), {"add_pt": [3, 0]})],
        "a76915": [static(every(CREATURE, {"not": {"controlled_by": "chosen_player"}}), {"add_pt": [0, 3]})]},
    "Skyship Weatherlight": {"f0c110": [when({"enters": "this"}, pick(cards("library"), {"any_of": [ARTIFACT, CREATURE]}, any_number=True, search=True), {"exile": "picked"}, {"shuffle": "searched"})],
        "380ee5": [activated([{"mana": "{4}"}, "tap"], pick(WITH_THIS, random=True), {"return_to_hand": "picked"})]},
    "Cherished Hatchling": {"b804f5": [when({"dies": "this"}, {"rules_for": {"rules": [{"may_play": {"what": {"subtype": "Dinosaur"}, "flash": True}}]}}, {"later": {"when": {"casts_spell": {"what": {"subtype": "Dinosaur"}}}, "until": "end_of_turn", "every": True, "do": [
        modify("that", {"add_ability": when({"enters": "this"}, may({"fight": ["this", FIRST]}), targets=[permanent(CREATURE, "other")])}, until="forever")]}})]},
    "Magmablood Archaic": {"f7ad78": [when({"casts_spell": {"what": INSTANT_OR_SORCERY}}, modify(each(CREATURE, YOURS), {"add_pt": [{"colors_spent_on": "that"}, 0]}))]},
    "Borg Queen, Perfection Manifest": {"65de21": [when({"enters": "this"}, as_borg(FIRST), targets=[target({"card_in": {"zone": "graveyard", "filter": every(CREATURE, {"owner": "opponent"})}})])]},
    "Golden Demise": {"9a503b": body(if_(at_least(count(YOURS), 10), {"gain_title": {"title": "citys_blessing"}})),
        "e21fda": body(if_({"has_title": {"title": "citys_blessing"}}, modify(each(CREATURE, THEIRS), {"add_pt": [-2, -2]}), otherwise=[modify(each(CREATURE), {"add_pt": [-2, -2]})]))},
    "Runic Repetition": {"5e7703": body({"return_to_hand": FIRST}, targets=[target({"card_in": {"zone": "exile", "filter": every({"has_keyword": "flashback"}, {"owner": "you"}, {"not": "face_down"})}})])},
    "Loxodon Lifechanter": {"727bd8": [when({"enters": "this"}, may({"set_life": {"to": {"toughness_of": each(CREATURE, YOURS)}}}))]},
    "Hans Eriksson": {"fbf123": [when({"attacks": "this"}, {"reveal": top()}, if_({"matches": ["last", CREATURE]},
        {"put_onto_battlefield": {"what": "last", "tapped": True, "attacking": {"near": {"defending": "this"}}}}, {"when_you_do": body({"fight": ["last", "this"]})}, otherwise=[{"return_to_hand": "last"}]))]},
    "Celestial Convergence": {"c1c230": [when(UPKEEP, {"remove_counters": {"from": "this", "kind": "omen", "count": 1}}, if_({"not": at_least(OMENS)},
        if_(at_least({"count_sel": RICHEST}, 2), "draw_game", otherwise=[{"for_each": {"of": RICHEST, "as_them": True, "do": ["win_game"]}}])))]},
    "Soul Tithe": {"4b9a34": [when({"step_begins": {"step": "upkeep", "whose": "any"}}, {"pay": {"who": {"controller_of": "host"}, "cost": "{1}", "times": {"mana_value_of": "host"}, "else": [{"controller_sacrifices": "host"}]}}, **{"while": {"turn_of": {"controller_of": "host"}}})]},
    "Territory Forge": {"27042d": [when({"enters": "this"}, {"exile": FIRST}, **{"if": "was_cast"}, targets=[permanent({"any_of": [ARTIFACT, LAND]})])],
        "d1afc0": [static("this", {"add_abilities_of": {"of": WITH_THIS, "only": "activated"}})]},
    "Unified Will": {"363d41": body(if_(at_least(count(CREATURE, YOURS), {"plus": [1, count(CREATURE, {"controlled_by": {"controller_of": FIRST}})]}), {"counter": FIRST}), targets=[target({"spell": "any"})])},
    "Mondo Gecko": {"a1f4b6": [activated([{"mana": "{1}"}, {"discard": {}}], {"choose": {"what": "color"}}, modify("this", {"chosen": "set_color"}, {"add_keyword": {"hexproof_from": {"chosen": "color"}}}))]},
    "Meek Attack": {"9d3a0f": [activated([{"mana": "{1}{R}"}], may(pick(cards("hand"), every(CREATURE, SMALL)), {"put_onto_battlefield": {"what": "picked", "gives": [{"add_keyword": "haste"}]}}, {"later": {"when": EACH_END_STEP, "do": [{"sacrifice_objects": "last"}]}}))]},
    "Flame Sweep": {"6b4524": body(damage(2, each(CREATURE, {"not": every(YOURS, {"keyword": "flying"})})))},
    "Binding Negotiation": {"ebd6eb": body({"reveal": hand_of(FIRST)}, pick(hand_of(FIRST, NONLAND), up_to=True), if_(at_least({"count_sel": "picked"}), {"discard_cards": "picked"}, otherwise=[
        pick({"cards_in": {"zone": "exile", "who": FIRST, "filter": {"not": "face_down"}}}, up_to=True), {"put_into_graveyard": "picked"}]), targets=[AN_OPPONENT])},
    "Shredder's Armor": {"e209f4": [activated([{"sacrifice": {"what": every("other", NONLAND)}}], {"attach": {"what": "this", "to": FIRST}}, targets=[permanent(CREATURE, YOURS)], called="equip", sorcery_speed=True, once_per_turn=True)]},
    "Gilt-Leaf Winnower": {"ec00ab": [when({"enters": "this"}, may({"destroy": FIRST}), targets=[permanent(CREATURE, {"not": {"subtype": "Elf"}}, {"where": {"not": {"all": equal({"power_of": "whom"}, {"toughness_of": "whom"})}}})])]},
    "Viper's Kiss": {"aa638a": [static("host", {"add_pt": [-1, -1]}, {"rule": "cant_activate"})]},
    "Woolly Razorback": {"2a043c": [{"change_damage": {"from": "this", "combat": True, "prevent": "that_much", "if": ICY}}, static("this", {"add_keyword": "defender"}, **{"if": ICY})]},
    "Heirloom Mirror": {"fad27b": [activated([{"mana": "{1}"}, "tap", {"pay_life": 1}, {"discard": {}}], {"draw": {}}, {"mill": {"count": 1}}, put("this", 1, "ritual"),
        if_(at_least({"counters_on": {"on": "this", "kind": "ritual"}}, 3), {"remove_all_counters": {"from": "this", "kind": "ritual"}}, {"transform": "this"}), sorcery_speed=True)]},
    "Unscythe, Killer of Kings": {"91d807": [when({"dies": every(CREATURE, {"this_turn": {"deals_damage": {"source": "host", "to": "creature"}}})}, may({"exile": "that"}, if_(at_least({"count_sel": "last"}), token("2/2 black Zombie creature token"))))]},
    "Sigil Captain": {"2a9ce6": [when({"enters": every(CREATURE, YOURS)}, put("that", 2), **{"if": {"all": equal({"power_of": "that"}, 1) + equal({"toughness_of": "that"}, 1)}})]},
    "Airtight Alibi": {"7d984c": [when({"enters": "this"}, {"untap": "host"}, modify("host", {"add_keyword": "hexproof"}), {"unmark": {"what": "host", "word": "suspected"}})],
        "34ef38": [static("host", {"add_pt": [2, 2]}, {"rule": "cant_become_suspected"})]},
    "Spider-Slayer, Hatred Honed": {"93c66a": [when({"deals_damage": {"source": "this", "to": "creature"}}, {"destroy": "that"}, **{"while": {"matches": ["that", {"subtype": "Spider"}]}})]},
    "Wickerfolk Indomitable": {"87d8e8": [{"card": {"ways": [{"name": "from graveyard", "from": "graveyard", "plus": [{"pay_life": 2}, {"sacrifice": {"what": {"any_of": [ARTIFACT, CREATURE]}}}]}]}}]},
    "Immard, the Stormcleaver": {"b5f1de": [when({"any_of": [{"enters": "this"}, {"attacks": "this"}]}, {"choose": {"what": {"word": ["put a counter", "remove a counter"]}}}, if_({"chose": "put a counter"}, put("this", 1, "charge"), otherwise=[
        if_(at_least({"counters_on": {"on": "this", "kind": "charge"}}), {"remove_counters": {"from": "this", "kind": "charge", "count": 1}}, {"when_you_do": {"modes": [
            body(damage(4, FIRST), targets=[target("any_target")]), body(modify("this", {"add_keyword": "lifelink"}, {"add_keyword": "indestructible"}))]}})]))]},
    "Portal of Sanctuary": {"e7bb8a": [activated([{"mana": "{1}"}, "tap"], {"return_to_hand": {"together": [FIRST, among({"attached_to": FIRST}, {"subtype": "Aura"})]}}, targets=[permanent(CREATURE, YOURS)], **{"if": "your_turn"})]},
    "Sudden Salvation": {"cbf9db": body({"put_onto_battlefield": {"what": FIRST, "tapped": True}}, {"draw": {"count": {"count_sel": {"players_who": ["each_opponent", at_least({"count_sel": among("last", "on_battlefield", {"controlled_by": "whom"})})]}}}},
        targets=[target({"card_in": {"zone": "graveyard", "filter": every(PERMANENT_CARD, {"this_turn": {"moves": {"what": "any", "to": "graveyard", "from": "battlefield"}}})}}, min=0, max=3)])},
    "Torment of Venom": {"761b0f": body(put(FIRST, 3, "-1/-1"), {"pay": {"who": {"controller_of": FIRST}, "cost": [{"one_of": [[{"sacrifice": {"what": every(NONLAND, {"not": {"is": FIRST}})}}], [{"discard": {}}]]}], "else": [{"lose_life": {"who": {"controller_of": FIRST}, "amount": 3}}]}},
        targets=[permanent(CREATURE)])},
    "The Curse of Fenric": {"75fdff": [when({"chapter": [1]}, {"destroy": FIRST}, {"for_each": {"of": "moved", "do": [token("3/3 green Mutant creature token with deathtouch", who={"controller_of": "that"})]}},
            targets=[permanent(CREATURE, min=0, max={"count_sel": "each_player"}, limit={"different": "controller"})])],
        "9022ee": [when({"chapter": [2]}, modify(FIRST, "lose_all_abilities", {"set_pt": [6, 6]}, {"add_supertype": "legendary"}, {"set_types": ["creature"]}, {"set_creature_types": ["Horror"]}, {"set_name": "Fenric"}, until="forever"), targets=[permanent(CREATURE, {"not": "token"})])],
        "76d8e5": [when({"chapter": [3]}, {"fight": [FIRST, SECOND]}, targets=[permanent({"subtype": "Mutant"}), permanent(CREATURE, {"named": "Fenric"}, another=True)])]},
    "Leshrac's Sigil": {"29bdeb": [when({"casts_spell": {"who": "opponent", "what": {"color": "G"}}}, pay("{B}{B}", {"look_at": hand_of("that_player")}, pick(hand_of("that_player")), {"discard_cards": "picked"}))]},
    "Insatiable Appetite": {"6f254c": body(may({"sacrifice": {"what": {"subtype": "Food"}}}), if_(at_least({"count_sel": "moved"}), modify(FIRST, {"add_pt": [5, 5]}), otherwise=[modify(FIRST, {"add_pt": [3, 3]})]), targets=[permanent(CREATURE)])},
    "Love on the Battlefield": {"4b1921": [when({"attack_with": {}}, modify("those", {"add_keyword": "first_strike"}), {"draw": {}},
        {"later": {"when": {"deals_damage": {"source": {"is": "those"}, "to": "player", "combat_only": True}}, "until": "end_of_combat", "every": True, "do": [put("that")]}},
        **{"while": {"all": equal({"count_sel": "those"}, 2)}})]},
    "Tajuru Paragon": {"cdff24": [when({"enters": "this"}, {"reveal": top(6)}, pick("last", {"shares": {"what": "creature_type", "with": "this"}}, up_to=True), {"return_to_hand": "picked"}, REST_TO_BOTTOM, **{"if": "kicked"})]},
    "Reincarnation": {"eeb6ef": body({"later": {"when": {"dies": {"is": FIRST}}, "until": "end_of_turn", "do": [pick(cards("graveyard", CREATURE, who={"owner_of": "that"})), {"put_onto_battlefield": {"what": "picked", "under": {"owner_of": "that"}}}]}},
        targets=[permanent(CREATURE)])},
    "Urgent Necropsy": {"75f057": {"effects": [], "card": {"additional_costs": [{"exile": {"mana_value": {"mana_value_of": {"together": [FIRST, SECOND, {"target": 2}, {"target": 3}]}}}}, EVIDENCE]}},
        "cf1827": body({"destroy": {"together": [{"target": n} for n in range(4)]}}, targets=[permanent(ARTIFACT, min=0), permanent(CREATURE, min=0), permanent(ENCHANTMENT, min=0), permanent({"type": "planeswalker"}, min=0)])},
    "Ulamog's Despoiler": {"6cafcb": [{"as_enters": [{"pay": {"cost": [PROCESSED], "then": [{"enter": {"counters": [["+1/+1", 4]]}}]}}]}]},
    "Information Dealer": {"339acf": [activated(["tap"], {"look_at": top(count({"subtype": "Wizard"}))}, {"put_on_library": {"what": "last", "ordered": True}})]},
    "Spoils of Evil": {"439215": body({"add_mana": {"mana": ["{C}"], "times": {"count_sel": cards("graveyard", {"any_of": [ARTIFACT, CREATURE]}, who=FIRST)}}},
        {"gain_life": {"amount": {"count_sel": cards("graveyard", {"any_of": [ARTIFACT, CREATURE]}, who=FIRST)}}}, targets=[AN_OPPONENT])},
    "Light Up the Night": {"9950bd": body(if_({"matches": [FIRST, WALKER_TOO]}, damage({"plus": ["x", 1]}, FIRST), otherwise=[damage("x", FIRST)]), targets=[target("any_target")]),
        "5b5667": {"effects": [], "card": {"ways": [{"name": "flashback", "from": "graveyard", "exile_after": True, "cost": [{"mana": "{3}{R}"}, {"remove_counters": {"kind": "loyalty", "count": "x", "from": every({"type": "planeswalker"}, YOURS)}}, "nonzero_x"]}]}}},
    "Gomazoa": {"b6dd3c": [activated(["tap"], {"put_on_library": {"what": {"together": ["this", {"each": every(CREATURE, {"blocked_by": "this"})}]}, "random": True}}, {"shuffle": {"owner_of": "moved"}})]},
    "Last Stand": {"e43eaa": body({"lose_life": {"who": FIRST, "amount": {"times": [2, count({"subtype": "Swamp"}, YOURS)]}}}, damage(count({"subtype": "Mountain"}, YOURS), SECOND),
        token("1/1 green Saproling creature token", count=count({"subtype": "Forest"}, YOURS)), {"gain_life": {"amount": {"times": [2, count({"subtype": "Plains"}, YOURS)]}}},
        {"choose": {"what": {"number": [count({"subtype": "Island"}, YOURS)] * 2}}}, {"draw": {"count": "chosen_number"}}, {"discard": {"count": "chosen_number"}}, targets=[AN_OPPONENT, permanent(CREATURE)])},
    "Dramatic Accusation": {"bf84b0": [activated([{"mana": "{U}{U}"}], {"shuffle_into_library": "host"})]},
    "Djinn of Wishes": {"66b473": [activated([{"mana": "{2}{U}{U}"}, {"remove_counters": {"kind": "wish"}}], {"reveal": top()}, pick("last", all=True), {"cast": {"what": "picked", "play": True}}, {"exile": among("picked", {"in_zone": "library"})})]},
    "Don't Blink": {"5f57d6": body({"rules_for": {"who": "each_player", "rules": [{"shuffled_instead_of_entering": {"what": CREATURE, "from": ["exile"]}}]}})},
    "The Raven's Warning": {"0878d8": [when({"chapter": [2]}, {"later": {"when": {"deals_damage": {"source": every(CREATURE, YOURS, {"keyword": "flying"}), "to": "player", "combat_only": True}}, "until": "end_of_turn", "every": True, "one_or_more": True, "do": [
        {"look_at": hand_of("that_player")}, {"draw": {}}]}})],
        "afcc49": [when({"chapter": [3]}, pick(cards("outside"), up_to=True), {"put_on_library": {"what": "picked"}})]},
    "Cloudform": {"5232de": [when({"enters": "this"}, modify("this", {"add_subtype": "Aura"}, {"enchants": CREATURE}, until="forever"), {"manifest": {"what": top()}}, {"attach": {"what": "this", "to": "last"}})]},
    "Susan Foreman": {"78477a": []},
    "Jiang Yanggu, Alone": {"1e1c0d": [when({"attacks_player": {"what": every(CREATURE, YOURS), "whom": "any"}}, {"discard": {}}, {"draw": {}}, put("that", {"happened": {"discards": "you"}}),
        **{"while": {"not": at_least(count("attacking", {"attacking_player": "that_player"}), 2)}})]},
    "Harness Infinity": {"469100": body({"return_to_hand": cards("graveyard")}, {"put_into_graveyard": {"except": [cards("hand"), "last"]}}),
        "3e5114": body({"exile": "this"})},
    "Lamplight Phoenix": {"025420": [when({"dies": "this"}, pay([{"exile": {"what": {"not": {"is": "this"}}, "mana_value": 4}}, EVIDENCE], {"exile": "this"}, {"put_onto_battlefield": {"what": "last", "tapped": True}}))]},
    "Celestial Judgment": {"e03e5b": body(pick(each(CREATURE), most=True, limit={"different": "power"}), {"destroy": {"except": [each(CREATURE), "picked"]}})},
    "Rain of Gore": {"d63a3e": [{"change_life_gain": {"who": "any", "by_own": True, "instead": [{"lose_life": {"who": "that_player", "amount": "that_much"}}]}}]},
    "Lens of Clarity": {"7a4c9c": [rules({"sees_top_card": {}}, {"may_look_at": every("face_down", CREATURE, THEIRS)})]},
    "Brightflame": {"181be1": body(damage("x", {"together": [FIRST, {"each": every(CREATURE, {"shares": {"what": "color", "with": FIRST}})}]}), {"gain_life": {"amount": {"done_to": "affected"}}}, targets=[permanent(CREATURE)])},
    "Fabled Hero": {"90e3f1": [when({"casts_spell": {"targets": "this"}}, put("this"))]},
    "Soulblast": {"6436c3": {"effects": [], "card": {"additional_costs": [{"sacrifice": {"what": CREATURE, "count": count(CREATURE, YOURS)}}]}}, "714ded": body(damage({"power_of": "paid"}, FIRST), targets=[target("any_target")])},
    "Trapped in the Tower": {"91343b": [{"card": {"enchant": every(CREATURE, {"not": {"keyword": "flying"}})}}]},
    "Bounty of the Hunt": {"048dc6": body({"counters_divided": {"targets": 0, "kind": "+1/+1"}}, {"for_each": {"of": FIRST, "do": [
        {"later": {"when": {"step_begins": {"step": "cleanup", "whose": "any"}}, "do": [{"remove_counters": {"from": "that", "kind": "+1/+1", "count": {"done_to": "that"}}}]}}]}}, targets=[permanent(CREATURE, min=1, max=3, divide=3)])},
    "Kotose, the Silent Spider": {"385d05": [when({"enters": "this"}, {"exile": FIRST}, {"note_objects": "last"}, pick({"together": [cards(z, who={"owner_of": "last_noted"}) for z in ("graveyard", "hand", "library")]}, {"shares": {"what": "name", "with": "last_noted"}}, any_number=True, search=True),
        {"exile": "picked"}, {"shuffle": {"owner_of": "last_noted"}}, {"may_play": {"what": WITH_THIS, "count": 1, "any_mana": "color", "until": {"while_this": YOURS}}},
        targets=[target({"card_in": {"zone": "graveyard", "filter": every({"owner": "opponent"}, {"not": BASIC_LAND})}})])]},
    "Arcane Artisan": {"c01661": [activated([{"mana": "{2}{U}"}, "tap"], {"draw": {"who": FIRST}}, pick(hand_of(FIRST), who=FIRST), {"exile": "picked"}, if_({"matches": ["last", CREATURE]}, {"create_copy": {"of": "last", "who": FIRST}}), targets=[target({"player": "any"})])],
        "50d231": [when({"leaves": "this"}, {"later": {"when": EACH_END_STEP, "do": [{"exile": {"each": every("token", "created_with_this")}}]}})]},
    "Murasa Sproutling": {"fb58ba": [when({"enters": "this"}, {"return_to_hand": FIRST}, **{"if": "kicked"}, targets=[grave({"has_keyword": "kicker"})])]},
    "Spellpyre Phoenix": {"692659": [when({"enters": "this"}, may({"return_to_hand": FIRST}), targets=[grave(INSTANT_OR_SORCERY, {"has_keyword": "cycling"})])],
        "f88c73": [when(EACH_END_STEP, {"return_to_hand": "this"}, **{"from": "graveyard", "if": at_least({"happened": {"cycles": {"who": "you"}}}, 2)})]},
    "Unleash the Inferno": {"58b899": body(damage(7, FIRST), {"choose": {"what": {"number": [{"excess_on": "affected"}] * 2}}}, if_(at_least("chosen_number"), {"when_you_do": body({"destroy": FIRST}, targets=[permanent({"any_of": [ARTIFACT, ENCHANTMENT]}, THEIRS, {"mana_value_at_most": "chosen_number"})])}),
        targets=[permanent(WALKER_TOO)])},
    "Saproling Burst": {"cfc9a5": [activated([{"remove_counters": {"kind": "fade"}}], token("0/0 green Saproling creature token", **{"except": [{"add_ability": static("this", {"define_pt": [{"counters_on": {"on": {"now": "this"}, "kind": "fade"}}] * 2})}]}))],
        "ad8e26": [when({"leaves": "this"}, modify({"each": every("token", "created_with_this")}, {"rule": "cant_be_regenerated"}), {"destroy": {"each": every("token", "created_with_this")}})]},
    "Pollen Lullaby": {"b4db57": body("prevent_all_combat_damage", {"choose": {"what": {"player": "each_opponent"}}}, {"action": {"clash": "chosen_player"}}, if_({"chose": "won the clash"}, {"keep_tapped": {"who": "chosen_player", "what": CREATURE, "everyones": False}}))},
    "Tears of Rage": {"25bf3f": body({"choose": {"what": {"number": [count(CREATURE, "attacking")] * 2}}}, pick(each(CREATURE, "attacking", YOURS), all=True), modify("picked", {"add_pt": ["chosen_number", 0]}), {"later": {"when": EACH_END_STEP, "do": [{"sacrifice_objects": "picked"}]}})},
    "Summon the School": {"76b50b": [activated([{"tap_others": {"what": {"subtype": "Merfolk"}, "count": 4}}], {"return_to_hand": "this"}, **{"from": "graveyard"})]},
    "Sulu, Heroic Helmsman": {"667690": [static("this", {"crew_times": 3}, {"station_times": 3})]},
    "Fugitive of the Judoon": {"74a36d": [when({"chapter": [3]}, {"pay": {"cost": [{"exile": {"what": every({"subtype": "Human"}, YOURS), "from": "battlefield"}}, {"exile": {"what": every(ARTIFACT, YOURS), "from": "battlefield"}}],
        "then": [{"search": {"what": {"subtype": "Doctor"}, "to": "battlefield"}}]}})]},
    "Cauldron's Gift": {"5a1f30": body(if_(at_least({"spent_of": {"what": "B", "word": True}}, 3), {"mill": {"count": 4}})),
        "e23530": body(pick(lying(CREATURE), up_to=True), {"put_onto_battlefield": {"what": "picked", "counters": [["+1/+1", 1]]}})},
    "Sea Gate Stormcaller": {"1680c5": [when({"enters": "this"}, if_("kicked", *copies_next(2), otherwise=copies_next(1)))]},
    "Telemin Performance": {"86d481": body({"dig_until": {"who": FIRST, "until": CREATURE}}, {"note_objects": "last"}, {"put_into_graveyard": "rest"}, {"put_onto_battlefield": {"what": "all_noted", "yours": True}}, targets=[AN_OPPONENT])},
    "Serene Master": {"58c30c": [when({"blocks": "this"}, {"exchange_power": {"what": ["this", FIRST], "until": "end_of_combat"}}, targets=[permanent(CREATURE, {"blocked_by": "this"})])]},
    "Porcelain Zealot": {"820cc4": [when(COMBAT, if_({"matches": [FIRST, {"has_keyword": "toxic"}]}, modify(FIRST, {"add_pt": [2, 2]}), otherwise=[modify(FIRST, {"add_pt": [1, 1]})]), targets=[permanent(CREATURE, YOURS)])]},
    "Gather the Pack": {"8f8d43": body({"reveal": {"top_cards": {"count": 5}}}, pick("last", CREATURE, up_to=True, count={"if": {"is": at_least({"count_sel": lying(INSTANT_OR_SORCERY)}, 2), "then": 2, "else": 1}}),
        {"return_to_hand": "picked"}, {"put_into_graveyard": "rest"}), "69ad5f": {"effects": []}},
    "Sickening Shoal": {"9f46e9": [{"card": {"ways": [{"name": "other cost", "cost": [{"exile": {"what": every({"color": "B"}, {"all": [{"mana_value_at_least": "x"}, {"mana_value_at_most": "x"}]}), "from": "hand"}}]}]}}],
        "279e15": body(modify(FIRST, {"add_pt": [{"times": [-1, "x"]}, {"times": [-1, "x"]}]}), targets=[permanent(CREATURE)])},
    "Cloaked Cadet": {"d40ab8": [when({"gets_counters": {"what": every({"subtype": "Human"}, YOURS), "kind": "+1/+1"}}, {"draw": {}}, one_or_more=True, once_per_turn=True)]},
    "Nashi, Moon's Legacy": {"a0bed9": [when({"attacks": "this"}, {"exile": FIRST}, {"copy_cards": {"what": "last"}}, {"cast": {"what": "last", "free": False}},
        targets=[target({"card_in": {"zone": "graveyard", "filter": every({"any_of": [{"supertype": "legendary"}, {"subtype": "Rat"}]}, {"owner": "you"})}}, min=0)])]},
    "Ral and the Implicit Maze": {"9dc25b": [when({"chapter": [2]}, may({"discard": {}}, if_("done", {"exile": {"top_cards": {"count": 2}}}, {"may_play": {"what": "last", "until": "end_of_your_next_turn"}})))],
        "3b0b5c": [when({"chapter": [3]}, {"create_token": {"token": "Spellgorger Weird"}})]},
    "Firemane Angel": {"d99719": [when(UPKEEP, if_(HERE, may({"gain_life": {"amount": 1}})), **{"if": HERE}), when(UPKEEP, if_(BURIED, may({"gain_life": {"amount": 1}})), **{"from": "graveyard", "if": BURIED})]},
    "Triton Tactics": {"890fcf": body(modify(FIRST, {"add_pt": [0, 3]}), {"untap": FIRST}, {"later": {"when": {"step_begins": {"step": "end_combat", "whose": "any"}}, "until": "end_of_turn", "do": [
        pick(each(CREATURE, {"this_turn": {"blocks_one": {"who": {"is": FIRST}, "what": "any"}}}), all=True), {"tap": "picked"}, {"stays_tapped": "picked"}]}}, targets=[target(permanent(CREATURE)["what"], min=0, max=2)])},
    "Distended Mindbender": {"5efe38": [when({"casts_spell": {"what": "this"}}, {"reveal": hand_of(FIRST)}, pick(hand_of(FIRST), count=2, most=True, limit={"each_of": [every(NONLAND, {"mana_value_at_most": 3}), {"mana_value_at_least": 4}]}),
        {"discard_cards": "picked"}, targets=[AN_OPPONENT], **{"from": "stack"})]},
    "Panther Pounce": {"5e0398": body({"action": {"investigate": {"who": FIRST}}}, modify(SECOND, {"add_pt": [1, 0]}, {"add_keyword": "flying"}), {"untap": SECOND}, targets=[ANY_PLAYER, permanent(CREATURE)])},
    "Emissary of Grudges": {"46d96e": [{"as_enters": [{"choose": {"what": {"player": "each_opponent"}, "secret": True}}]}], "89e1eb": [activated([{"do": [{"reveal_choice": "this"}]}], if_({"matches": [FIRST, every({"controlled_by": "chosen_player"}, {"targets": {"any_of": [{"player": "you"}, {"permanent": YOURS}]}})]}, {"new_targets": FIRST}),
        targets=[target({"any_of": [{"spell": "any"}, {"ability": "any"}]})], only_once=True, **{"if": at_least({"count_sel": "chosen_player"}, 1)})]},
    "Seeds of Innocence": {"2ca2a3": body(pick(each(ARTIFACT), all=True), modify("picked", {"rule": "cant_be_regenerated"}), {"destroy": "picked"}, {"for_each": {"of": "picked", "do": [{"gain_life": {"who": {"controller_of": "that"}, "amount": {"mana_value_of": "that"}}}]}})},
    "Master's Councillors": {"ae4918": [static("this", {"add_pt": [{"times": [2, {"count_sel": {"players_who": ["each_player", at_least({"count_sel": lying(who="whom")}, 7)]}}]}, 0]})]},
    # How many were drawn is asked first: the counter itself is the last thing that was done then.
    "Communal Brewing": {"4cccf4": [when({"enters": "this"}, {"draw": {"who": FIRST}}, {"put_counters": {"on": "this", "kind": "ingredient", "count": {"done_to": "affected"}}},
        {"put_counters": {"on": "this", "kind": "ingredient"}}, targets=[{"what": {"player": "opponent"}, "min": 0, "max": 99}])]},
    "Genju of the Realm": {"35fec8": [activated([{"mana": "{2}"}], modify("host", {"add_type": "creature"}, {"add_supertype": "legendary"}, {"add_subtype": "Spirit"}, {"set_pt": [8, 12]}, {"add_keyword": "trample"}))]},
    "Fugitive Codebreaker": {"f22f49": [{"keywords": [{"disguise": [{"mana": "{5}{R}"}, {"less_for_it": {"count_sel": lying(INSTANT_OR_SORCERY)}}]}]}]},
    "The Master, Formed Anew": {"796220": [when({"casts_spell": {"what": "this"}}, may(pick(each(CREATURE, YOURS)), {"exile": "picked"}, {"put_counters": {"on": "last", "kind": "takeover"}}), **{"from": "stack"})],
        "dfb0fe": [{"enters_as_copy": {"of": every(CREATURE, {"has_counter": "takeover"}), "from": "exile"}}]},
    "Coiling Stalker": {"2e9d19": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, put(FIRST), targets=[permanent(CREATURE, YOURS, {"not": {"has_counter": "+1/+1"}})])]},
    "Dead-Iron Sledge": {"e9817d": [when({"any_of": [{"blocked_by": {"who": "host", "by": CREATURE}}, {"blocks_one": {"who": "host", "what": CREATURE}}]}, {"destroy": {"together": ["host", "that"]}})]},
    "Rootwater Thief": {"986f33": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, pay("{2}", pick({"cards_in": {"zone": "library", "who": "that_player", "filter": "any"}}, search=True), {"exile": "picked"}, {"shuffle": "that_player"}))]},
    "Dragon Whelp": {"2001aa": [activated([{"mana": "{R}"}], modify("this", {"add_pt": [1, 0]}), if_(at_least({"happened": {"activates": {"of": "this"}}}, 4), {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"sacrifice_objects": "this"}]}}))]},
    "Dragon's Disciple": {"127eb2": [{"as_enters": [{"pay": {"cost": [{"reveal": {"what": {"subtype": "Dragon"}}}], "then": [{"enter": {"counters": [["+1/+1", 1]]}}], "else": [if_(at_least(count({"subtype": "Dragon"}, YOURS), 1), {"enter": {"counters": [["+1/+1", 1]]}})]}}]}]},
    "Vision Charm": {"26328a": {"modes": [body({"mill": {"who": FIRST, "count": 4}}, targets=[ANY_PLAYER]),
        body({"choose": {"what": "land_type"}}, pick(each(LAND, {"chosen": "land_type"}), all=True), {"choose": {"what": "basic_land_type"}}, modify("picked", {"chosen": "set_land_type"})),
        body({"phase_out": {"what": FIRST}}, targets=[permanent(ARTIFACT)])], "choose": 1}},
    "Sizzling Soloist": {"79a9d6": [when({"enters": every(CREATURE, "other", YOURS)}, {"does": {"word": "resolves"}}, modify(FIRST, {"rule": "cant_block"}), if_({"all": equal({"happened": {"does": {"what": "this", "word": "resolves"}}}, 2)},
        modify(FIRST, {"rule": "must_attack"}, until={"while": {"not": {"all": [{"turn_of": {"controller_of": FIRST}}, {"during": ["end_combat"]}]}}})), targets=[permanent(CREATURE, THEIRS)])]},
    "Quarantine Field": {"8a8bbb": [when({"enters": "this"}, {"exile_until_leaves": FIRST}, targets=[target(permanent(NONLAND, THEIRS)["what"], min=0, max={"counters_on": {"on": "this", "kind": "isolation"}})])]},
    "Grip of Amnesia": {"ba28e2": body({"counter_unless_pays": {"what": FIRST, "cost": [{"exile": {"what": "any", "from": "graveyard", "count": {"count_sel": lying(who={"controller_of": FIRST})}}}]}}, targets=[target({"spell": "any"})]), "38c218": body({"draw": {}})},
    "Relic Axe": {"2eb8db": [static("host", {"add_pt": [{"if": {"is": {"matches": ["host", {"subtype": "Warrior"}]}, "then": 2, "else": 1}}, 1]})]},
    "Silver Surfer, Cosmic Voyager": {"8afbcc": [when({"enters": "this"}, {"exile": FIRST}, {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"put_onto_battlefield": {"what": "last", "gives": [{"enters_with": {"tapped": True, "if": {"matches": ["this", LAND]}}}]}}]}},
        targets=[permanent(YOURS, "other", min=0, max=99)])]},
    "Bold Plagiarist": {"e88151": [when({"gets_counters": {"what": every(CREATURE, THEIRS), "by": "opponent"}}, {"for_each": {"of": {"controller_of": "that"}, "as_them": True, "do": [{"put_counters": {"on": "this", "kind": "that", "count": "that_much"}}]}},
        **{"while": {"are_among": ["that_player", {"controller_of": "that"}]}})]},
    "Serum Powder": {"b88ee7": [{"opening_hand": {"any_mulligan": True, "do": [{"exile": hand_of("you")}, {"draw": {"count": {"count_sel": "moved"}}}]}}]},
    "Psychic Battle": {"e5758a": [when({"chooses_targets": {"who": "any", "except_by": {"named": "Psychic Battle"}}}, {"reveal": {"top_cards": {"who": "each_player", "count": 1}}},
        if_({"all": equal({"count_sel": TOPMOST}, 1)}, {"for_each": {"of": {"owner_of": TOPMOST}, "as_them": True, "do": [may({"change_targets": {"of": "that"}})]}}), one_or_more=True)]},
    "Ertai's Meddling": {"9178a6": [{"card": {"additional_costs": ["nonzero_x"]}}], "34417d": body({"exile_spell": {"what": FIRST, "counters": [["delay", "x"]]}}, {"for_each": {"of": {"controller_of": FIRST}, "as_them": True, "do": [
        {"later": {"when": UPKEEP, "until": "forever", "every": True, "if": DELAYED, "do": [{"remove_counters": {"from": "last", "kind": "delay"}}, if_({"matches": ["last", {"not": {"has_counter": "delay"}}]}, {"resume_spell": "last"})]}}]}},
        targets=[target({"spell": "any"})]), "a230ec": {"effects": []}},
    "Word of Command": {"281ddd": body({"look_at": hand_of(FIRST)}, pick(hand_of(FIRST)), {"control_player": {"who": FIRST, "during": "resolving"}},
        {"rules_for": {"who": FIRST, "rules": [{"cant_activate": {"what": NONLAND, "mana": True}}], "until": {"while": {"matches": ["this", {"in_zone": "stack"}]}}}},
        {"cast": {"who": FIRST, "what": "picked", "free": False, "play": True, "must": True}}, {"control_player": {"who": FIRST, "during": "resolving", "spell": "last"}}, targets=[AN_OPPONENT])},
    "Celestial Dawn": {"d1d8eb": [static(every(NONLAND, YOURS), {"set_colors": ["W"]}), {"static": {"in": ["stack"], "affects": YOURS, "gives": [{"set_colors": ["W"]}]}},
        {"static": {"in": ["hand", "library", "graveyard", "exile", "command"], "affects": every(NONLAND, {"owner": "you"}), "gives": [{"set_colors": ["W"]}]}}],
        "aca514": [{"any_mana": {"only": ["W", ["U", "B", "R", "G"]], "others_as_colorless": True}}]},
    "Elesh Norn": {"c9ea43": [when({"any_of": [{"deals_damage": {"source": THEIRS, "to": "you"}}, {"is_dealt": {"what": YOURS, "by": THEIRS, "source": True}}]},
        {"pay": {"cost": "{1}", "who": {"controller_of": "that"}, "else": [{"lose_life": {"amount": 2, "who": {"controller_of": "that"}}}]}})]},
    "The Argent Etchings": {"95548a": [when({"chapter": [1]}, {"repeat": {"times": 5, "do": [{"create_token": {"token": "Incubator"}}, put("last", 2)]}},
        {"transform": {"each": every({"subtype": "Incubator"}, "token", YOURS)}})]},
    "Fblthp, Lost on the Range": {"4cd586": [], "8d0860": [rules({"plots_from_library": {"plot": [{"its_mana": {}}]}})]},
    "Kav Landseeker": {"3f77d4": [when({"enters": "this"}, {"create_token": {"token": "Lander"}},
        {"later": {"when": {"step_begins": {"step": "end"}}, "until": {"next_turn_of": "you"}, "do": [{"sacrifice_objects": "last"}]}})]},
    "Mairsil, the Pretender": {"66e5fd": [static("this", {"add_abilities_of": {"of": cards("exile", {"has_counter": "cage"}), "only": "activated", "once_per_turn": True}})]},
    "Me, the Immortal": {"8c49ab": [{"keeps_counters": {}}]},
    "Ruric Thar, Magecrusher": {"4dca6a": [static("this", {"add_keyword": "hexproof"}, **{"if": {"matches": ["this", {"not": "has_dealt_combat_damage"}]}})]},
    "Tahngarth, First Mate": {"0e5427": [when({"attacks": every(CREATURE, THEIRS)}, may({"give_control": {"what": "this", "to": {"controller_of": "that"}, "until": "end_of_combat"}},
        {"join_attack": {"what": "this", "attacking": {"like": {"each": every(CREATURE, "attacking")}}, "who": "you"}}), one_or_more=True, **{"if": {"matches": ["this", "tapped"]}})]},
    "Tetzin, Gnome Champion": {"12b91d": craft("{4}", ARTIFACT, count=6)},
    "Fire Lord Sozin": {"14f57b": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, pay("{X}", {"when_you_do": body(
        {"put_onto_battlefield": {"what": FIRST, "yours": True}}, targets=[{"what": {"card_in": {"zone": "graveyard", "filter": every(CREATURE, {"owned_by": "that_player"})}}, "min": 0, "max": 99,
                                                                         "limit": {"total": {"of": "mana_value", "at_most": "x"}}}])}))]},
    "Throne of the Grim Captain": {"1fe130": craft("{4}", {"subtype": "Dinosaur"}, 1, *({"exile": {"what": {"subtype": t}, "from": "battlefield", "or_from": "graveyard"}} for t in ("Merfolk", "Pirate", "Vampire")), count=1)},
    "The Grim Captain": {"2100f9": [when({"attacks": "this"}, {"sacrifice": {"who": "each_opponent", "what": NONLAND}}, pick(IN_ITS_MATERIALS, up_to=True),
        {"put_onto_battlefield": {"what": "picked", "yours": True, "tapped": True, "attacking": True}})]},
    "Visage of Dread": {"0d8dd8": craft("{5}{B}", CREATURE, count=2)},
}
