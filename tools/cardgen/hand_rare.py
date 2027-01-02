"""More definitions for single lines, of cards that are seldom played. See by_hand.py."""
from itertools import permutations

import words
from first_printed import ANTIQUITIES, ARABIAN_NIGHTS, HOMELANDS
from hand_cards import *

def common(c):
    """This is the most common colour among all permanents, or tied for it."""
    return {"all": [{"at_least": [{"count": {"color": c}}, 1]}, *({"at_least": [{"count": {"color": c}}, {"count": {"color": o}}]} for o in "WUBRG" if o != c)]}


def static(affects, *gives, **more):
    return {"static": {"affects": affects, "gives": list(gives), **more}}


def djinn(c):
    """The Djinns that are weaker while their colour is common."""
    return [static("this", {"add_pt": [-2, -2]}, **{"if": common(c)})]


def meets(who, what="any"):
    """Once for each creature that this one blocks or that blocks it, which is `that`."""
    return {"any_of": [{"blocks_one": {"who": who, "what": what}}, {"blocked_by": {"who": who, "by": what}}]}


def raise_dead(event, *effects, **more):
    return when(event, *effects, **{"from": "graveyard"}, **more)


NO_REGENERATION = {"rule": "cant_be_regenerated"}
THRESHOLD = {"at_least": [{"count_sel": cards("graveyard")}, 7]}
UPKEEP, EACH_UPKEEP = {"step_begins": {"step": "upkeep"}}, {"step_begins": {"step": "upkeep", "whose": "any"}}
END_STEP, EACH_END_STEP = {"step_begins": {"step": "end"}}, {"step_begins": {"step": "end", "whose": "any"}}
HOSTS_UPKEEP = {"while": {"turn_of": {"controller_of": "host"}}}
FACING_THIS = every(CREATURE, {"any_of": [{"blocks": "this"}, {"blocked_by": "this"}]})
LOSES_THREE = {"lose_life": {"who": FIRST, "amount": 3}}
IN_COMBAT = ["begin_combat", "declare_attackers", "declare_blockers", "first_strike_damage", "combat_damage", "end_combat"]
BEFORE_ATTACKS = {"all": ["your_turn", {"during": ["upkeep", "draw", "precombat_main", "begin_combat"]}]}
JIHAD = {"at_least": [{"count": every({"not": "token"}, {"chosen": "color"}, {"chosen": "player"})}, 1]}
FOUR_TIMES = {"if": {"is": {"at_least": [{"happened": {"activates": {"of": "this"}}}, 4]}, "then": [
    {"later": {"when": EACH_END_STEP, "do": [{"sacrifice_objects": "this"}]}}]}}
NAMESAKES = {"count_sel": cards("graveyard", {"shares": {"what": "name", "with": "that"}}, "each_player")}
KICKED_ONCE = {"if": {"is": "kicked", "then": 1, "else": 0}}
REGENERATES = activated([{"pay_life": 3}], {"regenerate": "this"})
DRAINS = when({"deals_damage": {"source": "this", "to": "anything"}}, {"gain_life": {"amount": "that_much"}})


def volver(cost, n, ability):
    paid = {"paid": f"kicker {cost}"}
    return [{"enters_with": {"counters": [["+1/+1", n]], "if": paid}}, static("this", {"add_ability": ability}, **{"if": paid})]

def in_vain(*kinds):
    """These can be blocked as though they didn't have landwalk of this kind."""
    return [static(CREATURE, {"combat": {"walks_in_vain": {"subtype": k}}}) for k in kinds]


def symbols(color, of):
    return {"mana_symbols": {"of": of, "colors": [color]}}


def haunting(*effects, targets=None):
    """ "When this enters or the creature it haunts dies" """
    return [when({"enters": "this"}, *effects, targets=targets), *haunted(*effects, targets=targets)]


def haunted(*effects, targets=None):
    return [when({"dies": "host"}, *effects, targets=targets, **{"from": "exile"})]


def this_way(what, *effects):
    """ "When it regenerates this way" """
    return {"later": {"when": {"regenerates": {"what": what, "this_way": True}}, "until": "end_of_turn", "do": list(effects)}}


def on_loss(what, *effects, **more):
    """ "When you lose control of it" """
    return {"later": {"when": {"loses_control": {"what": what}}, "do": list(effects), **more}}


def any_player(cost, *then, otherwise=()):
    """ "Any player may ... If a player does" """
    return [{"pay": {"who": "each_player", "cost": cost}}, {"if": {"is": SOMEBODY, "then": list(then)} if then else {"is": {"not": SOMEBODY}, "then": list(otherwise)}}]


def may_be_hurt(amount, *otherwise, targets=None):
    """ "Any player may have this deal 5 damage to them. If no one does" """
    return body({"may": {"who": "each_player", "do": [{"damage": {"amount": amount, "to": "that_player"}}]}},
                {"if": {"is": {"not": SOMEBODY}, "then": list(otherwise)}}, targets=targets)


def one_of(*words, what="this", until="end_of_turn"):
    """Your choice of one of these, as pairs of a word and a modification."""
    return [{"choose": {"what": {"word": [w for w, _ in words]}}}, *(
        {"if": {"is": {"chose": w}, "then": [modify(what, m, until=until) if "do" not in m else m["do"]]}} for w, m in words)]


def since_upkeep(event):
    return {"last_turn": {"of": "you", "since": "its_start", "is": did(event)}}


SOMEBODY = {"at_least": [{"count_sel": "agreed"}, 1]}
CAST_THIS = {"casts_spell": {"who": "you", "what": "this"}}
SHADOWS, NO_SHADOW = {"mark": "blocks shadow"}, {"mark": "ignores shadow"}
CAN_BE_DESTROYED = {"not": {"keyword": "indestructible"}}
ANOTHER = {"not": {"is": "this"}}
# "You've controlled this continuously since the beginning of the turn."
YOURS_ALL_TURN = {"all": [{"not": did({"enters": "this"})}, {"not": did({"loses_control": {"who": "opponent", "what": {"is": "this"}}})}]}
# "Defending player": whose turn it isn't, in a game where everybody is attacked.
DEFENDING_PLAYER = players({"all": [{"not": {"turn_of": "that_player"}}, {"during": IN_COMBAT}]})
UNCOPIED = [static("this", {"rule": "cant_be_copied"})]
HAUNT = [{"keywords": ["haunt"]}]
MONO = permanent(CREATURE, {"not": {"color": "W"}}, {"not": {"color": "B"}})
SPIRIT = {"create_token": {"token": "1/1 white Spirit creature token with flying"}}
STEAL = [{"untap": FIRST}, modify(FIRST, "gain_control", {"add_keyword": "haste"}), on_loss({"is": FIRST}, {"tap": FIRST})]
EACH_CREATURE = {"each": CREATURE}
BIT_BY_THIS = every(CREATURE, {"this_turn": {"deals_damage": {"source": "this", "to": "creature"}}})
DIED_BITTEN = cards("graveyard", {"this_turn": {"moves": {"what": BIT_BY_THIS, "from": "battlefield", "to": "graveyard"}}}, "each_player")
NO_DAMAGE_NOW = modify("this", {"rule": "no_combat_damage"})
ONTO_LIBRARY = {"put_on_library": {"what": "this"}}
BASIC_TYPES = ["Plains", "Island", "Swamp", "Mountain", "Forest"]
SINCE_YOU = {"since": "its_end", "of": "you"}

def island(who):
    """These players control an Island."""
    return players({"at_least": [{"count": every({"subtype": "Island"}, {"controlled_by": "whom"})}, 1]}, who)


def one_or_more(color):
    """ "One or more target creatures become red until end of turn." """
    return body(modify(FIRST, {"set_colors": [color]}), targets=[permanent(CREATURE, max=99)])


def old_names(names):
    """ "Nontoken permanents with a name originally printed in this expansion" """
    return every({"not": "token"}, {"any_of": [{"named": n} for n in names]})


def as_colors(ask):
    """This is true for one of the colors."""
    return {"any_of": [ask(c) for c in "WUBRG"]}


def discards_unless(cost):
    return {"pay": {"who": FIRST, "cost": [{"pay_life": cost}], "else": [{"discard_cards": "picked"}]}}


def leak(host):
    """ "That player may pay any amount of mana. This deals 2 damage to that player. Prevent that much of it." """
    pays = {"controller_of": host}
    return [when(EACH_UPKEEP, {"pay": {"who": pays, "cost": "{X}", "then": [
        {"prevent_damage": {"to": pays, "amount": {"if": {"is": {"at_least": ["x", 2]}, "then": 2, "else": "x"}}}}]}}, {"damage": {"amount": 2, "to": pays}}, **HOSTS_UPKEEP)]


BEFORE_THE_END = {"during": ["begin_combat", "declare_attackers", "declare_blockers", "first_strike_damage", "combat_damage"]}
DEFENDERS = {"defending": "this"}

def become(who, p, t, until="end_of_turn"):
    """ "Its base power and toughness become" """
    return modify(who, {"set_pt": [p, t]}, until=until)


def blocked_or_blocked_by(who):
    """ "creatures that blocked or were blocked by it this turn" """
    return {"each": every(CREATURE, {"this_turn": meets({"is": who})})}




AT_END_OF_COMBAT = {"step_begins": {"step": "end_combat", "whose": "any"}}
HOSTS_PLAYER = {"controller_of": "host"}
CHOSEN_COLORS = {"count": every({"chosen": "color"}, {"not": "token"}, {"controlled_by": "chosen_player"})}
ONLY_MOST_COMMON = {"at_least": [1, {"plus": [{"if": {"is": {"at_least": [
    {"count": every({"color": c}, {"not": "token"}, {"controlled_by": "chosen_player"})}, CHOSEN_COLORS]}, "then": 1, "else": 0}} for c in "WUBRG"]}]}
BEFORE_BLOCKS = {"not": {"during": ["declare_blockers", "first_strike_damage", "combat_damage", "end_combat", "postcombat_main", "end", "cleanup"]}}
PIN_COUNTERS = {"counters_on": {"on": "this", "kind": "pin"}}
FALLEN_CREATURES = cards("graveyard", CREATURE)

SUSPECTED = [{"mark": "suspected"}, {"add_keyword": "menace"}, {"add_ability": static("this", {"rule": "cant_block"})}]
SNOW = {"supertype": "snow"}
HOSTS_IGNORED = {"not": happened_to({"does": {"who": "any", "what": "this", "word": "ignores this"}}, "whom")}

ACTIVE = {"players_who": ["each_player", {"turn_of": "whom"}]}
HOST_HEEDS = {"not": {"at_least": [{"happened_to": {"what": {"does": {"who": "any", "what": "this", "word": "ignores this"}}, "who": {"controller_of": "host"}}}, 1]}}
PERMANENTS = {"count": {"controlled_by": "whom"}}
MOST_PERMANENTS = {"not": {"any_player": [{"except": ["each_player", "whom"]}, {"at_least": [{"count": {"controlled_by": "that_player"}}, PERMANENTS]}]}}
DAMPED = ["cant_play_lands", {"cant_cast": {"what": {"any_of": [ARTIFACT, CREATURE, ENCHANTMENT]}}}]


def herald(card, *colors):
    """Shards of Alara: three creatures for a legend."""
    return [activated([{"mana": "{2}{%s}" % colors[1]}, "tap", *({"sacrifice": {"what": every(CREATURE, {"color": c})}} for c in colors)],
                           {"search": {"what": {"named": card}, "to": "battlefield"}})]


def bites(n, cost):
    """ "loses 2 life at the beginning of their next draw step unless they pay {2} before that" """
    return {"later": {"when": {"step_begins": {"step": "draw", "whose": "any"}}, "if": {"turn_of": "that_player"}, "do": [{"lose_life": {"who": "that_player", "amount": n}}],
                      "unless": {"who": "that_player", "cost": cost}}}


def pay_to_ignore(cost):
    """ "may pay ... for that player to ignore this effect until end of turn" """
    return {"may_do": {"cost": cost, "do": [{"does": {"who": "you", "what": "this", "word": "ignores this"}}]}}


def heeding(who, *conditions):
    """Those of these players who don't ignore it."""
    return players({"all": [HOSTS_IGNORED, *conditions]}, who)

ANY_PLAYER = target({"player": "any"})
AN_OPPONENT = target({"player": "opponent"})
THIRD = {"target": 2}
SLEIGHT = {"counters_on": {"on": "this", "kind": "sleight"}}
THEIR_CREATURES = {"each": every(CREATURE, {"controlled_by": FIRST})}
NONLAND = {"not": LAND}


def spent(color):
    return {"at_least": [{"spent_of": {"what": color}}, 1]}


def hand_of(who, what="any"):
    return cards("hand", what, who)


def even(n):
    return {"at_least": [n, {"times": [2, {"half": {"of": n, "rounded_up": True}}]}]}


NONLANDS_SHOWN = {"count_sel": {"among": {"those": "last", "what": NONLAND}}}
SEER = [{"draw": {}}, {"reveal": "drawn"}, {"discard_cards": {"among": {"those": "drawn", "what": NONLAND}}}]
BURNT = modify({"among": {"those": FIRST, "what": CREATURE}}, NO_REGENERATION, {"rule": "exiled_instead_of_dying"})
RUINED = [("artifacts", "artifact"), ("creatures", "creature"), ("lands", "land")]
ROHGAHHS = {"together": ["this", {"each": {"named": "Kobolds of Kher Keep"}}]}


def set_aside(word):
    """The cards of the target player in exile with which that was done this turn."""
    return cards("exile", {"this_turn": {"does": {"who": "any", "what": "any", "word": word}}}, FIRST)


def genju(p, t, color, kind, *more):
    """The enchanted land becomes a creature for a while."""
    return activated([{"mana": "{2}"}], modify("host", {"add_type": "creature"}, {"add_subtype": kind}, {"set_colors": [color]}, {"set_pt": [p, t]}, *more))


GENJU_BACK = when({"dies": "host"}, {"may": {"do": [{"return_to_hand": "this"}]}})


def bounce(kind):
    """ "Target player returns a creature they control to its owner's hand" """
    return [{"pick": {"who": FIRST, "from": {"each": every(kind, {"controlled_by": FIRST})}}}, {"return_to_hand": "picked"}]


PLAYER_OR_WALKER = target({"any_of": [{"player": "any"}, {"permanent": {"type": "planeswalker"}}]})
NAMED_LIKE_A_SPELL = {"where": {"at_least": [{"happened": {"casts_spell": {"who": "any", "what": {"shares": {"what": "name", "with": "whom"}}}}}, 1]}}
HURT_SOMETHING = {"where": {"at_least": [{"happened": {"deals_damage": {"source": {"is": "whom"}, "to": "anything"}}}, 1]}}
OWN_OR_CLOSE = {"any_of": [
    every(ENCHANTMENT, YOURS), every({"subtype": "Aura"}, {"attached_to": {"each": YOURS}}),
    every({"subtype": "Aura"}, {"attached_to": {"each": every(CREATURE, "attacking", THEIRS)}})]}
MULTICOLORED = words.MULTI
ONE_ONE = every({"power_at_least": 1}, {"power_at_most": 1}, {"toughness_at_most": 1}, {"not": {"toughness_at_most": 0}})
MORE_POWER = {"power_at_least": {"plus": [{"power_of": "this"}, 1]}}
AIMED_AT = every(THEIRS, {"has_counter": "aim"})
DOOM = {"counters_on": {"on": "this", "kind": "doom"}}


def remembered(a):
    """Its target is "that player" of another ability of the card."""
    a["triggered"]["do"]["target_is_chosen"] = True
    return a


def buried(what):
    """ "Destroy them. They can't be regenerated." """
    return [modify(what, NO_REGENERATION), {"destroy": what}]


def pairs_of(color):
    """ "for each {U}{U} spent to cast it" """
    return {"share": {"of": {"spent_of": {"what": color}}, "parts": 2}}


def up_to_graves(n):
    """Up to so many target cards in any graveyards."""
    return target({"card_in": {"zone": "graveyard", "filter": "any"}}, min=0, max=n)


MOB = {"if": {"is": "your_turn", "then": {"plus": [2, {"count": every({"subtype": "Swamp"}, THEIRS)}]}, "else": 2}}
WEAKEST = [{"pick": {"from": {"each": every(CREATURE, {"power_at_most": {"least": {"of": EACH_CREATURE, "what": "power"}}})}, "what": CAN_BE_DESTROYED}}, *buried("picked")]


def above(n, directly=False):
    """ "If this card is in your graveyard with three or more creature cards above it" """
    return {"matches": ["this", {"under": {"what": CREATURE, "directly": True} if directly else {"what": CREATURE, "at_least": n}}]}

CHOSEN_VALUE = every({"mana_value_at_least": "chosen_number"}, {"mana_value_at_most": "chosen_number"})


def natures_wrath(kind, color):
    what = {"any_of": [{"subtype": kind}, {"color": color}]}
    return when({"enters": what}, {"sacrifice": {"who": "that_player", "what": what}})

TAKEN = ("flying", "first_strike", "double_strike", "deathtouch", "haste", "hexproof", "indestructible", "lifelink", "reach", "trample", "vigilance")
WHOSE_TURN = {"players_who": ["each_player", {"turn_of": "whom"}]}


def until_cast(*mana):
    """ "Exile this card from your hand: Target land gains ... until this card is cast from exile. You may cast this card for as long as it remains exiled." """
    return [activated([{"mana": "{2}"}, "exile_this"], modify(FIRST, {"add_ability": activated(["tap"], {"add_mana": {"mana": list(mana)}})}, until={"until": {"casts_spell": {"who": "any", "what": "was_exiled_with_this"}}}),
                      {"may_play": {"what": WITH_THIS, "until": "forever", "only_cast": True}}, targets=[permanent(LAND)], **{"from": "hand"})]


def fateseal(n):
    return [{"choose": {"what": {"player": "each_opponent"}}}, {"pick": {"from": top(n, "chosen_player"), "any_number": True}},
            {"put_on_library": {"what": "picked", "bottom": True, "ordered": True}}, {"put_on_library": {"what": "rest", "ordered": True}}]

GREATEST_POWER = {"power_at_least": {"greatest": {"of": EACH_CREATURE, "what": "power"}}}
FEDERATION = {"kinds": {"of": {"each": every(CREATURE, YOURS, {"not": {"subtype": "Borg"}})}, "what": "creature_type"}}
WALKER_TOO = {"any_of": [CREATURE, {"type": "planeswalker"}]}


KLINGONS = {"any_of": [{"subtype": "Klingon"}, {"subtype": "Warrior"}]}
CAST_NOW = {"happened": {"casts_spell": {"who": "you"}}}


def typecycling(cost, kind):
    return activated([{"mana": cost}, "discard_this"], {"search": {"what": {"subtype": kind}, "to": "hand"}}, **{"cycling": True, "from": "hand"})


def three_colors(who="whom"):
    return {"where": {"all": equal({"kinds": {"of": who, "what": "color"}}, 3)}}


def equipped_pair(other, keyword):
    """ "It gets an additional +0/+2 and has ... as long as an Equipment named ... is attached to a creature you control." """
    return [static("host", {"add_pt": [2, 0]}), static("host", {"add_pt": [0, 2]}, {"add_keyword": keyword}, **{"if": {"at_least": [
        {"count": every({"named": other}, {"subtype": "Equipment"}, {"attached_to": {"each": every(CREATURE, YOURS)}})}, 1]}})]

MANA_VALUE_OF_THAT = every({"mana_value_at_least": {"mana_value_of": "that"}}, {"mana_value_at_most": {"mana_value_of": "that"}})
SPIRIT_OR_ARCANE = {"any_of": [{"subtype": "Spirit"}, {"subtype": "Arcane"}]}
DOMAIN = {"kinds": {"of": {"each": every(LAND, YOURS)}, "what": "basic_land_type"}}


EIGHT_BURIED = {"any_player": ["each_opponent", {"at_least": [{"count_sel": cards("graveyard", "any", "that_player")}, 8]}]}


def may_play_last(**more):
    return {"may_play": {"what": "last", **more}}


def reveals_and_discards(n):
    """ "Target player reveals a number of cards from their hand ... You choose one of them. That player discards that card." """
    return [{"pick": {"who": FIRST, "from": hand_of(FIRST), "count": n, "reveal": True}}, {"pick": {"from": "picked"}}, {"discard_cards": "picked"}]


ATTACKS_ALONE = every(CREATURE, "attacking", {"where": {"not": {"at_least": [{"count": "attacking"}, 2]}}})
IT_MOVED = {"at_least": [{"count_sel": "moved"}, 1]}
STOLEN = [modify(FIRST, "gain_control", until="forever")]
SPHERE = {"mana_value_at_most": {"counters_on": {"on": "this", "kind": "void"}}}


def graveyard_or_battlefield(amount):
    """ "~ deals X damage to target creature or planeswalker" """
    return body({"damage": {"amount": amount, "to": FIRST}}, targets=[permanent(WALKER_TOO)])


SPELL_MASTERY = {"at_least": [{"count_sel": cards("graveyard", INSTANT_OR_SORCERY)}, 2]}
DELIRIUM = {"at_least": [{"kinds": {"of": cards("graveyard"), "what": "card_type"}}, 4]}
HASTY_STEAL = [{"untap": FIRST}, modify(FIRST, "gain_control", {"add_keyword": "haste"})]
MORPHS = {"any_of": [{"has_keyword": "morph"}, {"has_keyword": "megamorph"}]}
FLYING = {"keyword": "flying"}
ALLY_COMES = {"enters": {"any_of": ["this", every("other", {"subtype": "Ally"}, YOURS)]}}


def owners_top_or_bottom(what, top_at=None):
    """ "Its owner puts it on their choice of the top or bottom of their library." """
    return {"may": {"who": {"owner_of": what}, "do": [{"put_on_library": {"what": what, **(top_at or {})}}], "otherwise": [{"put_on_library": {"what": what, "bottom": True}}]}}

ENCHANTED = {"has_attached": {"subtype": "Aura"}}
ON_A_CREATURE = every({"subtype": "Aura"}, {"attached_to": {"each": CREATURE}})
POWERS = ("flying", "first_strike", "double_strike", "deathtouch", "haste", "hexproof", "indestructible", "lifelink", "menace", "reach", "trample", "vigilance")


def rule_this_way(what, **more):
    return {"rules_for": {"who": what, **more}}


def lowest_of(a, b):
    return {"if": {"is": {"at_least": [a, b]}, "then": b, "else": a}}

# The player who was chosen, or whoever controls the planeswalker that was chosen
CHOSEN_SIDE = {"together": [FIRST, {"controller_of": FIRST}]}
AGE = {"counters_on": {"on": "this", "kind": "age"}}
TWO_ALIKE = [{"tap_others": {"what": every(CREATURE, YOURS), "count": 2}}, {"sharing": "creature_type"}]
TURN_OF_TARGET = {"next_turn_of": FIRST}


def saves_the_land():
    """ "If enchanted land would be destroyed, instead sacrifice this Aura and that land gains indestructible until end of turn." """
    return {"instead_of_destroying": {"what": "host", "do": [{"sacrifice_objects": "this"}, modify("that", {"add_keyword": "indestructible"})]}}


def upkeep_word(word, *effects, **more):
    """ "Whenever this creature's cumulative upkeep is paid" """
    return when({"does": {"who": "any", "what": "this", "word": word}}, *effects, **more)

NOT_AIMED_AT = {"cant_be_target_of": {"only": "spells_and_activated"}}

MORE_COUNTERS = {"change_counters": {"on": every(CREATURE, YOURS), "kind": "+1/+1", "plus": 1}}
RED_CREATURES = {"each": every(CREATURE, {"color": "R"})}
MOUNTAIN_TAPPED = {"taps_for_mana": {"what": {"subtype": "Mountain"}}}
WHILE_ON_TOP = {"end_of_turn_or": {"any_of": [{"moves": {"what": {"is": "picked"}, "from": "library"}}, {"moves": {"what": {"owner": "you"}, "to": "library"}}, {"shuffles": "you"}]}}
MAGNETS = every(CREATURE, {"has_counter": "magnet"})
ENCHANTS_CREATURES = every({"subtype": "Aura"}, {"has_enchant": CREATURE})
OPENS_LANDS = every(LAND, {"any_of": [SNOW, {"could_produce": "C"}]})
SECRET = {"do": [{"reveal_choice": "this"}]}


def noted(name, by="name"):
    """ "a name you noted for cards named ~" """
    return {"drafted": {"with": name, "by": by}}


def grows_by_notes(name):
    return [{"enters_with": {"counters": [["+1/+1", {"draft_number": name}]]}}]


def drafted_exile(name):
    return cards("exile", noted(name, "exiled"))

"""The rarest cards, third part."""
DESTROYED_LANDS = every(LAND, {"not": "token"})
SNOW_LANDS = every(LAND, {"supertype": "snow"})
SNOW_ON_IT = {"if": {"is": {"matches": ["host", "attacking"]}, "then": {"count": every(SNOW_LANDS, {"controlled_by": {"defending": "host"}})},
                     "else": {"count": every(SNOW_LANDS, {"controlled_by": {"controller_of": "host"}})}}}
GROUND_OF_DEFENDERS = every(CREATURE, {"not": {"keyword": "flying"}}, {"controlled_by": "that_player"})


def pile(name, of):
    """For each attacker: "left" or "right"."""
    return {"if": {"is": {"chose": name}, "then": [modify("that", {"blocked_only_by": {"any_of": [{"keyword": "flying"}, {"is": of}]}}, until="end_of_combat")]}}

RED_SPELL = {"all": [INSTANT_OR_SORCERY, {"color": "R"}]}
SORCERIES_CAST = {"casts_spell": {"who": "any", "what": {"type": "sorcery"}}}

def assimilate(what):
    """It is a Borg artifact creature with a counter under your control from now on (rule 701.72)."""
    return [modify(what, "gain_control", {"add_type": "artifact"}, {"add_type": "creature"}, {"set_creature_types": ["Borg"]}, until="forever"), {"put_counters": {"on": what, "kind": "+1/+1"}}]


EACH_KICKER = [f"kicker {{{c}}}" for c in "WUBRG"]
TIMES_ADDED = {"times_paid": "additional mana"}
FIRST_MAIN, EACH_MAIN = {"step_begins": {"step": "precombat_main"}}, {"any_of": [{"step_begins": {"step": "precombat_main"}}, {"step_begins": {"step": "postcombat_main"}}]}
CREATURE_ON_TOP = {"matches": [{"top_of_graveyard": {"count": 1}}, CREATURE]}
OWNED_CREATURE = every(CREATURE, {"owner": "you"})


CHOSEN_BEFORE = [{"card": {"color_as_commander": True}}, static("this", {"chosen": "set_color"})]

ELSEWHERE = {"among": {"those": "this", "what": {"not": {"in_zone": "graveyard"}}}}
STAKES = [{"card": {"only_for_ante": True}}]
STAKES_BODY = {"effects": [], "card": {"only_for_ante": True}}
OWN_TOP = {"ante": {"what": top()}}


def top_at_stake(who, *otherwise):
    """This player may ante the top card of their library."""
    return {"may": {"who": who, "do": [{"ante": {"who": who, "what": top(who=who)}}], "otherwise": list(otherwise)}}

CARDS = {
    "Erayo, Soratami Ascendant": {"121ef6": [when({"casts_spell": {"who": "any"}}, {"transform": "this"}, **{
        "while": {"all": equal({"happened": {"casts_spell": {"who": "any"}}}, 4)}})]},
    "Fastbond": {"e46a26": [when({"plays_land": {"who": "you"}}, {"damage": {"amount": 1, "to": "you"}}, **{"if": did({"plays_land": {"who": "you"}}, 2)})]},
    "Trade Secrets": {"ad8332": body({"repeat": {"times": 1, "do": [
        {"draw": {"who": FIRST, "count": 2}}, {"choose": {"what": {"number": [0, 4]}}}, {"draw": {"count": "chosen_number"}},
        {"may": {"who": FIRST, "do": ["again"]}}]}}, targets=[target({"player": "opponent"})])},
    "Jihad": {"94500b": [static(every(CREATURE, {"color": "W"}), {"add_pt": [2, 1]}, **{"if": JIHAD})],
              "7bf805": [when({"state": {"not": JIHAD}}, {"sacrifice_objects": "this"})]},
    "Cinder Crawler": {"ab7826": [activated([{"mana": "{R}"}], modify("this", {"add_pt": [1, 0]}), **{"if": {"matches": ["this", "blocked"]}})]},
    "Groffskithur": {"a6650a": [when({"becomes_blocked": "this"}, {"may": {"do": [{"return_to_hand": FIRST}]}}, targets=[grave({"named": "Groffskithur"})])]},
    "Ruham Djinn": {"7fbefd": djinn("W")},
    "Goham Djinn": {"5c5a48": djinn("B")},
    "Halam Djinn": {"e575f1": djinn("R")},
    "Sulam Djinn": {"8979b3": djinn("G")},
    "Zanam Djinn": {"7c341a": djinn("U")},
    "Heroic Defiance": {"3138c8": [static("host", {"add_pt": [3, 3]}, **{"if": {"not": {"any_of": [
        {"all": [{"matches": ["host", {"color": c}]}, common(c)]} for c in "WUBRG"]}}})]},
    "Sea Troll": {"36a0d0": [activated([{"mana": "{U}"}], {"regenerate": "this"}, **{"if": {"any_of": [
        did({"blocks_one": {"who": "this", "what": {"color": "U"}}}), did({"blocked_by": {"who": "this", "by": {"color": "U"}}})]}})]},
    "Bone Shaman": {"9a5de8": [activated([{"mana": "{B}"}], modify("this", {"add_ability": static(
        every(CREATURE, {"this_turn": {"deals_damage": {"source": "this", "to": "creature"}}}), NO_REGENERATION)}))]},
    "Cylian Sunsinger": {"a81451": [activated([{"mana": "{R}{G}{W}"}], modify(
        {"each": every(CREATURE, {"any_of": ["this", {"shares": {"what": "name", "with": "this"}}]})}, {"add_pt": [3, 3]}))]},
    "Melting": {"e36426": [static(LAND, {"remove_supertype": "snow"})]},
    "Tombfire": {"8d8095": body({"exile": cards("graveyard", {"has_keyword": "flashback"}, FIRST)}, targets=[target({"player": "any"})])},
    "Sheltering Prayers": {"c4d309": [static(every(BASIC_LAND, {"where": {"at_least": [3, {"count": every(LAND, {"controlled_by": {"controller_of": "whom"}})}]}}),
                                       {"add_keyword": "shroud"})]},
    "Heroism": {"4d44fe": [activated([{"sacrifice": {"what": every(CREATURE, {"color": "W"})}}], {"for_each": {
        "of": {"each": every(CREATURE, "attacking", {"color": "R"})}, "do": [{"pay": {"who": {"controller_of": "that"}, "cost": "{2}{R}", "else": [
            {"change_damage": {"how": {"from": {"is": "that"}, "combat": True, "prevent": "that_much"}}}]}}]}})]},
    "Graxiplon": {"12f41a": [static("this", {"rule": "cant_be_blocked"}, **{"if": {"not": {"any_player": [{"defending": "this"}, {"at_least": [
        {"alike": {"of": {"each": every(CREATURE, {"controlled_by": "that_player"})}, "what": "creature_type"}}, 3]}]}}})]},
    "Word of Blasting": {"b060c3": body(
        modify(FIRST, NO_REGENERATION), {"destroy": FIRST}, {"damage": {"amount": {"mana_value_of": FIRST}, "to": {"controller_of": FIRST}}},
        targets=[permanent({"subtype": "Wall"})])},
    "Melira's Keepers": {"0df08a": [{"change_counters": {"on": "this", "times": 0}}]},
    "Selfless Exorcist": {"147df2": [activated(["tap"], {"exile": FIRST}, {"damage": {"amount": {"power_of": "last"}, "from": "last", "to": "this"}},
                                         targets=[target({"card_in": {"zone": "graveyard", "filter": CREATURE}})])]},
    "Tribal Golem": {"93f272": [static("this", {"add_keyword": k}, **{"if": have({"subtype": s})}) for k, s in (
        ("trample", "Beast"), ("haste", "Goblin"), ("first_strike", "Soldier"), ("flying", "Wizard"))] + [
        static("this", {"add_ability": activated([{"mana": "{B}"}], {"regenerate": "this"})}, **{"if": have({"subtype": "Zombie"})})]},
    "Cut the Tethers": {"012c27": body({"for_each": {"of": {"each": {"subtype": "Spirit"}}, "do": [
        {"pay": {"who": {"owner_of": "that"}, "cost": "{3}", "else": [{"return_to_hand": "that"}]}}]}})},
    "Kjeldoran Pride": {"7afafa": [activated([{"mana": "{2}{U}"}], {"attach": {"what": "this", "to": FIRST}}, targets=[permanent(CREATURE, {"not": "host"})])]},
    "Mammoth Harness": {"40839f": [when(meets("host", CREATURE), modify("that", {"add_keyword": "first_strike"}))]},
    "Brutal Suppression": {"771fad": [{"change_cost": {"abilities": every({"not": "token"}, {"subtype": "Rebel"}), "who": "any", "plus": [{"sacrifice": {"what": LAND}}]}}]},
    "Kamahl's Sledge": {"cfc483": body({"if": {
        "is": THRESHOLD, "then": [{"damage": {"amount": 4, "to": {"together": [FIRST, {"controller_of": FIRST}]}}}],
        "else": [{"damage": {"amount": 4, "to": FIRST}}]}}, targets=[permanent(CREATURE)]), "e61938": body()},
    "Haunting Apparition": {"4ba887": [static("this", {"define_pt": [{"plus": [1, {"count_sel": cards(
        "graveyard", every(CREATURE, {"color": "G"}), "chosen_player")}]}, None]})]},
    "Zealots en-Dal": {"3fe1a7": [when(UPKEEP, {"gain_life": {"amount": 1}}, **{"if": {"not": have(every({"not": LAND}, {"not": {"color": "W"}}))}})]},
    "Earthen Goo": {"58e54b": [{"keywords": [{"cumulative_upkeep": "{R/G}"}]}]},
    "Krovikan Whispers": {"4e7cc7": [{"keywords": [{"cumulative_upkeep": "{U/B}"}]}]},
    "Hint of Insanity": {"689fbc": body(
        {"reveal": cards("hand", who=FIRST)},
        {"discard_cards": cards("hand", every({"not": LAND}, {"shares": {"what": "name", "with": cards("hand", who=FIRST), "another": True}}), FIRST)},
        targets=[target({"player": "any"})])},
    "Thelon's Curse": {"dfe401": [when(
        EACH_UPKEEP, {"pick": {"who": "that_player", "from": {"each": every(CREATURE, {"color": "U"}, "tapped", {"controlled_by": "that_player"})}, "any_number": True}},
        {"if": {"is": {"at_least": [{"count_sel": "picked"}, 1]}, "then": [
            {"pay": {"who": "that_player", "cost": "{U}", "times": {"count_sel": "picked"}, "then": [{"untap": "picked"}]}}]}})]},
    "Hollow Warrior": {"50819a": [static("this", *({"combat": {k: {"cost": [{"tap_others": {"what": every(CREATURE, {"not": "attacking"}, {"not": "blocking"})}}]}}}
                                             for k in ("attack_cost", "block_cost")))]},
    "Spitting Slug": {"85e9a0": [when({"any_of": [{"blocks": "this"}, {"becomes_blocked": "this"}]}, {"pay": {
        "cost": "{1}{G}", "then": [modify("this", {"add_keyword": "first_strike"})], "else": [modify({"each": FACING_THIS}, {"add_keyword": "first_strike"})]}})]},
    "Storm Elemental": {"db722f": [activated(
        [{"mana": "{U}"}, {"exile_top": 1}], {"if": {"is": {"matches": ["paid", every(LAND, {"supertype": "snow"})]}, "then": [modify("this", {"add_pt": [1, 1]})]}})]},
    "Grizzled Wolverine": {"b2ac5a": [activated([{"mana": "{R}"}], modify("this", {"add_pt": [2, 0]}), once_per_turn=True, **{
        "if": {"all": [{"during": ["declare_blockers"]}, {"at_least": [{"count": {"blocks": "this"}}, 1]}]}})]},
    "Elvish Healer": {"f44d91": [activated(["tap"], {"prevent_damage": {"to": FIRST, "amount": {
        "if": {"is": {"matches": [FIRST, every(CREATURE, {"color": "G"})]}, "then": 2, "else": 1}}}}, targets=[target("any_target")])]},
    "Dwarven Shrine": {"586f51": [when({"casts_spell": {"who": "any"}}, {"damage": {"amount": {"times": [2, NAMESAKES]}, "to": "that_player"}})]},
    "Cabal Shrine": {"0cf82f": [when({"casts_spell": {"who": "any"}}, {"discard": {"who": "that_player", "count": NAMESAKES}})]},
    "Scarred Puma": {"d867cc": [static("this", {"combat": {"attacks_only_with": {"what": every(CREATURE, {"any_of": [{"color": "B"}, {"color": "G"}]})}}})]},
    "Orcish Conscripts": {"60f2d0": [static("this", {"combat": {"attacks_only_with": {"count": 2}}})],
                          "ff2482": [static("this", {"combat": {"blocks_only_with": {"count": 2}}})]},
    "Rakavolver": {"ebad71": volver("{1}{W}", 2, DRAINS)},
    "Necravolver": {"4b3b8a": volver("{W}", 1, DRAINS)},
    "Degavolver": {"fd7689": volver("{1}{B}", 2, REGENERATES)},
    "Anavolver": {"5535ed": volver("{B}", 1, REGENERATES)},
    "Righteous Indignation": {"860aad": [when({"blocked_by": {"who": {"any_of": [{"color": "B"}, {"color": "R"}]}, "by": CREATURE}}, modify("that", {"add_pt": [1, 1]}))]},
    "Erithizon": {"2b4185": [when({"attacks": "this"}, {"put_counters": {"on": FIRST, "kind": "+1/+1"}}, targets=[permanent(CREATURE, chosen_by={"defending": "this"})])]},
    "North Star": {"147e46": [activated([{"mana": "{4}"}, "tap"], {"rules_for": {"rules": [{"may_play": {"what": {"not": LAND}, "any_mana": "type", "once": True}}]}})]},
    "Savaen Elves": {"ef469f": [activated([{"mana": "{G}{G}"}, "tap"], {"destroy": FIRST}, targets=[permanent({"subtype": "Aura"}, {"attached_to": {"each": LAND}})])]},
    "Miracle Worker": {"b7bf6a": [activated(["tap"], {"destroy": FIRST}, targets=[permanent({"subtype": "Aura"}, {"attached_to": {"each": every(CREATURE, YOURS)}})])]},
    "Jungle Wurm": {"5cde02": [when({"becomes_blocked": "this"}, modify("this", {"add_pt": [{"times": [-1, minus({"count": {"blocks": "this"}}, 1)]}] * 2}))]},
    "Johtull Wurm": {"f696bf": [when({"becomes_blocked": "this"}, modify("this", {"add_pt": [
        {"times": [-n, minus({"count": {"blocks": "this"}}, 1)]} for n in (2, 1)]}))]},
    "Magma Burst": {"121a7b": body({"damage": {"amount": 3, "to": BOTH}}, targets=[target("any_target"), target("any_target", another=True, min=KICKED_ONCE, max=KICKED_ONCE)])},
    "Steamflogger Boss": {"501238": []},
    "Electryte": {"063793": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}},
                            {"damage": {"amount": {"power_of": "this"}, "to": {"each": every(CREATURE, "blocking")}}})]},
    "Sideswipe": {"14603d": body({"new_targets": FIRST}, targets=[target({"spell": {"subtype": "Arcane"}})])},
    "Hungering Yeti": {"d54bc3": [{"card": {"ways": [{"name": "flash", "flash": True, "if": have({"any_of": [{"color": "G"}, {"color": "U"}]})}]}}]},
    "Inquisition": {"562ddb": body({"reveal": cards("hand", who=FIRST)}, {"damage": {"amount": {"count_sel": cards("hand", {"color": "W"}, FIRST)}, "to": FIRST}},
                             targets=[target({"player": "any"})])},
    "Scarwood Hag": {"0708ca": [activated(["tap"], modify(FIRST, {"remove_keyword": {"landwalk": {"subtype": "Forest"}}}), targets=[permanent(CREATURE)])]},
    "Unerring Sling": {"b48e1f": [activated([{"mana": "{3}"}, "tap", {"tap_others": {"what": CREATURE}}], {"damage": {"amount": {"power_of": "paid"}, "to": FIRST}},
                                      targets=[permanent(CREATURE, {"keyword": "flying"}, {"any_of": ["attacking", "blocking"]})])]},
    "Yare": {"10968f": body(modify(FIRST, {"add_pt": [3, 0]}, {"block_more": 2}), targets=[permanent(CREATURE, {"controlled_by": DEFENDING_PLAYER})])},
    "Rock Jockey": {"d5357d": [{"card": {"cast_if": {"not": did({"plays_land": {"who": "you"}})}}}],
                    "24504f": [rules("cant_play_lands", **{"if": {"all": ["was_cast", {"matches": ["this", {"this_turn": {"enters": "any"}}]}]}})]},
    "Street Sweeper": {"78b3e4": [when({"attacks": "this"}, {"destroy": {"each": every({"subtype": "Aura"}, {"attached_to": FIRST})}}, targets=[permanent(LAND)])]},
    "Tangle Kelp": {"a2fd5a": [static("host", {"rule": "doesnt_untap"}, **{"if": {
        "last_turn": {"of": {"controller_of": "host"}, "is": {"matches": ["host", {"this_turn": {"attacks": "any"}}]}}}})]},
    "Brine Hag": {"58d3da": [when({"dies": "this"}, modify({"each": every(CREATURE, {"this_turn": {"is_dealt": {"what": "this", "source": True}}})}, {"set_pt": [0, 2]}, until="forever"))]},
    "Kjeldoran Guard": {"c490d5": [activated(["tap"], modify(FIRST, {"add_pt": [1, 1]}), {"later": {
        "when": {"leaves": {"is": FIRST}}, "until": "end_of_turn", "do": [{"sacrifice_objects": "this"}]}}, targets=[permanent(CREATURE)], **{"if": {"all": [
            {"during": IN_COMBAT}, {"not": {"any_player": [DEFENDING_PLAYER, {"at_least": [{"count": every(LAND, {"supertype": "snow"}, {"controlled_by": "that_player"})}, 1]}]}}]}})]},
    "Ironclaw Curse": {"66f540": [static("host", {"blocks_only": {"not": {"power_at_least": {"toughness_of": "this"}}}})]},
    "Reign of Terror": {"ec05e8": body(
        {"choose": {"what": {"colors": ["G", "W"]}}}, {"pick": {"from": {"each": every(CREATURE, {"chosen": "color"})}, "all": True}},
        modify("picked", NO_REGENERATION), {"destroy": "picked"}, {"lose_life": {"amount": {"times": [2, {"count_sel": {"moved_to": "graveyard"}}]}}})},
    "Stabilizer": {"efbb0e": [rules({"cant_activate": {"what": "any", "cards": True, "called": "cycling"}}, who="each_player")]},
    "Coastal Wizard": {"b6e0c7": [activated(["tap"], {"return_to_hand": {"together": ["this", FIRST]}}, targets=[permanent(CREATURE, "other")], **{"if": BEFORE_ATTACKS})]},
    "Mindreaver": {"1386e6": [activated([{"mana": "{U}{U}"}, "sacrifice_this"], {"counter": FIRST}, targets=[
        target({"spell": {"shares": {"what": "name", "with": EXILED_WITH_THIS}}})])]},
    "Raiding Party": {"9819c8": [activated([{"sacrifice": {"what": {"subtype": "Orc"}}}],
        {"pick": {"who": "each_player", "from": {"each": every(CREATURE, {"color": "W"}, {"not": "tapped"}, {"controlled_by": "that_player"})}, "any_number": True}},
        {"tap": "picked"},
        {"pick": {"who": "each_player", "from": {"each": {"subtype": "Plains"}}, "up_to": True,
                  "count": {"times": [2, {"count_sel": {"among": {"those": "last", "what": {"controlled_by": "that_player"}}}}]}}},
        {"destroy": {"except": [{"each": {"subtype": "Plains"}}, "picked"]}})]},
    "Stunted Growth": {"3c8d10": body({"pick": {"who": FIRST, "from": cards("hand", who=FIRST), "count": 3}}, {"put_on_library": {"what": "picked"}}, targets=[target({"player": "any"})])},
    "Paroxysm": {"156a0a": [when(EACH_UPKEEP, {"reveal": top(who={"controller_of": "host"})}, {"if": {
        "is": {"matches": ["last", LAND]}, "then": [{"destroy": "host"}], "else": [modify("host", {"add_pt": [3, 3]})]}}, **HOSTS_UPKEEP)]},
    "Stomping Slabs": {"94fae4": body(
        {"reveal": top(7)}, {"if": {"is": {"at_least": [{"count_sel": {"among": {"those": "last", "what": {"named": "Stomping Slabs"}}}}, 1]}, "then": [{"note": "found"}]}},
        {"put_on_library": {"what": "last", "bottom": True}}, {"if": {"is": {"chose": "found"}, "then": [{"damage": {"amount": 7, "to": FIRST}}]}}, targets=[target("any_target")])},
    "Superior Numbers": {"b9e2fe": body({"damage": {"amount": {"plus": [{"count": every(CREATURE, YOURS)}, {"times": [-1, {"count": every(CREATURE, {"controlled_by": SECOND})}]}]}, "to": FIRST}},
                                  targets=[permanent(CREATURE), target({"player": "opponent"})])},
    "Reap Intellect": {"491b4b": body(
        {"reveal": cards("hand", who=FIRST)}, {"pick": {"from": "last", "what": {"not": LAND}, "count": "x", "up_to": True}}, {"exile": "picked"},
        {"for_each": {"of": "last", "do": [
            {"pick": {"from": {"together": [cards("graveyard", who=FIRST), cards("hand", who=FIRST), cards("library", who=FIRST)]},
                      "what": {"shares": {"what": "name", "with": "that"}}, "any_number": True, "search": True}}, {"exile": "picked"}]}},
        {"shuffle": FIRST}, targets=[target({"player": "opponent"})])},
    "Soul Scourge": {"e43a07": [remembered(when({"enters": "this"}, LOSES_THREE, targets=[target({"player": "any"})]))],
                     "1123fb": [when({"leaves": "this"}, {"gain_life": {"who": "chosen_player", "amount": 3}})]},
    "Unforge": {"895505": body({"pick": {"from": {"each": every(CREATURE, {"has_attached": {"is": FIRST}})}, "all": True}}, {"destroy": FIRST},
                         {"damage": {"amount": 2, "to": "picked"}}, targets=[permanent({"subtype": "Equipment"})])},
    "Fire and Brimstone": {"50c92a": body({"damage": {"amount": 4, "to": FIRST}}, {"damage": {"amount": 4, "to": "you"}}, targets=[target({"player_who": {
        "one_of": players(happened_to({"attack_with": {"who": "any", "what": CREATURE, "at_least": 1}}))}})])},
    "Storm of Steel": {"1afea5": body({"damage": {"amount": 2, "to": FIRST}}, targets=[target("any_target", max=2)])},
    "Thunderblade Charge": {"de0dd0": body({"damage": {"amount": 3, "to": FIRST}}, targets=[target("any_target")]), "c9cb20": [raise_dead(
        {"deals_damage": {"source": every(CREATURE, YOURS), "to": "player", "combat_only": True}}, {"pay": {"cost": "{2}{R}{R}{R}", "then": [{"cast": {"what": "this"}}]}},
        one_or_more=True)]},
    "Steeling Stance": {"505fca": body(modify({"each": every(CREATURE, YOURS)}, {"add_pt": [1, 1]})), "d66006": [activated(
        [{"mana": "{W}"}, "reveal_this"], modify(FIRST, {"add_pt": [1, 1]}), targets=[permanent(CREATURE)], once_per_turn=True, **{
            "from": "hand", "if": {"all": ["your_turn", {"during": ["upkeep"]}]}})]},
    "Torrent of Lava": {"5696e4": body({"damage": {"amount": "x", "to": {"each": every(CREATURE, {"not": {"keyword": "flying"}})}}}), "b42876": [{"in": {
        "zone": "stack", "ability": static(CREATURE, {"add_ability": activated(["tap"], {"change_damage": {
            "how": {"from": {"is": "giver"}, "to": {"permanents": {"is": "this"}}, "prevent": "that_much"}, "amount": 1}})})}}]},
    "Grim Reminder": {"1ace8e": body(
        {"pick": {"from": cards("library"), "what": {"not": LAND}, "search": True, "reveal": True}},
        {"lose_life": {"amount": 6, "who": players(happened_to({"casts_spell": {"who": "any", "what": {"shares": {"what": "name", "with": "picked"}}}}), "each_opponent")}},
        {"shuffle": "you"}), "fc60be": [activated([{"mana": "{B}{B}"}], {"return_to_hand": "this"}, **{
            "from": "graveyard", "if": {"all": ["your_turn", {"during": ["upkeep"]}]}})]},
    "Farrelite Priest": {"b966a2": [activated([{"mana": "{1}"}], {"add_mana": {"mana": ["{W}"]}}, FOUR_TIMES)]},
    "Venarian Gold": {"cf5eb1": [when(EACH_UPKEEP, {"remove_counters": {"from": "host", "kind": "sleep"}}, **HOSTS_UPKEEP)]},
    "Bellowing Fiend": {"8c6070": [when({"deals_damage": {"source": "this", "to": "creature"}}, {"damage": {"amount": 3, "to": {"controller_of": "that"}}}, {"damage": {"amount": 3, "to": "you"}})]},
    "Goblin Flotilla": {"5e1b8b": [when({"step_begins": {"step": "begin_combat", "whose": "any"}}, {"pay": {"cost": "{R}", "else": [
        {"later": {"when": meets("this", CREATURE), "every": True, "until": "end_of_combat", "do": [modify("that", {"add_keyword": "first_strike"})]}}]}})]},
    "Elder Spawn": {"4aef6d": [when(UPKEEP, {"pay": {"cost": [{"sacrifice": {"what": {"subtype": "Island"}}}], "else": [
        {"sacrifice_objects": "this"}, {"damage": {"amount": 6, "to": "you"}}]}})]},
    "Search the City": {"0ab0d3": [when(
        {"any_of": [{k: {"who": "you", "what": {"shares": {"what": "name", "with": EXILED_WITH_THIS}}}} for k in ("casts_spell", "plays_land")]},
        {"pick": {"from": cards("exile", every("exiled_with_this", {"shares": {"what": "name", "with": "that"}}), "each_player"), "up_to": True}}, {"return_to_hand": "picked"},
        {"if": {"is": {"at_least": [0, {"count_sel": EXILED_WITH_THIS}]}, "then": [{"sacrifice_objects": "this"}, {"if": {"is": "done", "then": [{"extra_turn": "you"}]}}]}})]},
    "Dinosaur Hunter": {"4b36c7": [when({"deals_damage": {"source": "this", "to": "creature"}}, {"destroy": "that"}, **{"while": {"matches": ["that", {"subtype": "Dinosaur"}]}})]},
    "Erg Raiders": {"e4e3b8": [when(END_STEP, {"if": {"is": YOURS_ALL_TURN, "then": [{"damage": {"amount": 2, "to": "you"}}]}},
                              **{"if": {"not": {"matches": ["this", {"this_turn": {"attacks": "any"}}]}}})]},
    "Kumano's Blessing": {"ffba8d": [{"exile_instead_of_dying": every(CREATURE, {"this_turn": {"deals_damage": {"source": "host", "to": "creature"}}})}]},
    "Elkin Bottle": {"e6f450": [activated([{"mana": "{3}"}, "tap"], {"exile": top()}, {"may_play": {"what": "last", "until": "your_next_upkeep"}})]},
    "Laquatus's Disdain": {"40a54c": body({"counter": FIRST}, targets=[target({"spell": {"cast_from": ["graveyard"]}})]), "38c218": body({"draw": {}})},
    "Blazing Effigy": {"ce97d7": [when({"dies": "this"}, {"damage": {"amount": {"plus": [3, {"total_of": {"is_dealt": {"what": "this", "by": every(
        "other", {"named": "Blazing Effigy"})}}}]}, "to": FIRST}}, targets=[permanent(CREATURE)])]},
    "Dracoplasm": {"29534b": [{"as_enters": [{"sacrifice": {"what": CREATURE, "any_number": True}}, {"set_copiable": [
        {"set_pt": [{"power_of": "moved"}, {"toughness_of": "moved"}]}]}]}]},
    "Lost Hours": {"5cd0e0": body({"reveal": cards("hand", who=FIRST)}, {"pick": {"from": "last", "what": {"not": LAND}}}, {"put_on_library": {"what": "picked", "under": 2}},
                            targets=[target({"player": "any"})])},
    "Dread Wight": {"00791b": [when(
        {"step_begins": {"step": "end_combat", "whose": "any"}}, {"pick": {"from": {"each": FACING_THIS}, "all": True}},
        {"put_counters": {"on": "picked", "kind": "paralyzation"}}, {"tap": "picked"},
        modify("picked", {"rule": "doesnt_untap"}, until={"while_it": {"has_counter": "paralyzation"}}),
        modify("picked", {"add_ability": activated([{"mana": "{4}"}], {"remove_counters": {"from": "this", "kind": "paralyzation"}})}, until="forever"))]},
    "Wretched Banquet": {"b917d3": body({"if": {"is": {"at_least": [{"least": {"of": {"each": CREATURE}, "what": "power"}}, {"power_of": FIRST}]}, "then": [{"destroy": FIRST}]}},
                                  targets=[permanent(CREATURE)])},
    "Cunning": {"46de66": [when({"any_of": [{"attacks": "host"}, {"blocks": "host"}]}, {"later": {
        "when": {"step_begins": {"step": "cleanup", "whose": "any"}}, "do": [{"sacrifice_objects": "this"}]}})]},
    "Talara's Bane": {"b27fb9": body(
        {"reveal": cards("hand", who=FIRST)}, {"pick": {"from": "last", "what": every(CREATURE, {"any_of": [{"color": "G"}, {"color": "W"}]})}},
        {"gain_life": {"amount": {"toughness_of": "picked"}}}, {"discard_cards": "picked"}, targets=[target({"player": "opponent"})])},
    "Soul Nova": {"6209cf": body({"exile": {"together": [FIRST, {"each": every({"subtype": "Equipment"}, {"attached_to": FIRST})}]}}, targets=[permanent(CREATURE, "attacking")])},
    "Jungle Patrol": {"04ea41": [activated([{"mana": "{1}{G}"}, "tap"], {"create_token": {"token": "0/1 green Wall creature token with defender", "except": [{"set_name": "Wood"}]}})],
                      "063be3": [activated([{"sacrifice": {"what": every("token", {"named": "Wood"})}}], {"add_mana": {"mana": ["{R}"]}})]},
    "Undertow": {"8afeb9": in_vain("Island")},
    "Crevasse": {"2c8378": in_vain("Mountain")},
    "Quagmire": {"f0ea7b": in_vain("Swamp")},
    "Deadfall": {"53f332": in_vain("Forest")},
    "Great Wall": {"3f0109": in_vain("Plains")},
    "Ur-Drago": {"f0ea7b": in_vain("Swamp")},
    "Gosta Dirk": {"8afeb9": in_vain("Island")},
    "Lord Magnus": {"3f0109": in_vain("Plains"), "53f332": in_vain("Forest")},
    "Staff of the Ages": {"700162": [static(CREATURE, {"combat": {"walks_in_vain": None}})]},
    "Street Savvy": {"3da1c8": [static("host", {"add_pt": [0, 2]}, {"combat": "blocks_walkers"})]},
    "Heartwood Dryad": {"8ad18f": [static("this", SHADOWS)]},
    "Wall of Diffusion": {"8ad18f": [static("this", SHADOWS)]},
    "Aetherflame Wall": {"142eb2": [static("this", NO_SHADOW)]},
    "Aether Web": {"5d5935": [static("host", {"add_pt": [1, 1]}, {"add_keyword": "reach"}, NO_SHADOW)]},
    "Graven Dominator": {"172d44": HAUNT, "c76418": haunting(modify({"each": every(CREATURE, "other")}, {"set_pt": [1, 1]}))},
    "Exhumer Thrull": {"172d44": HAUNT, "435eed": haunting({"return_to_hand": FIRST}, targets=[grave(CREATURE)])},
    "Orzhov Euthanist": {"172d44": HAUNT, "f5cdad": haunting({"destroy": FIRST}, targets=[permanent(CREATURE, {"this_turn": {"is_dealt_damage": "any"}})])},
    "Absolver Thrull": {"172d44": HAUNT, "66c43f": haunting({"destroy": FIRST}, targets=[permanent(ENCHANTMENT)])},
    "Belfry Spirit": {"172d44": HAUNT, "2d93ec": haunting({"create_token": {"token": "1/1 black Bat creature token with flying", "count": 2}})},
    "Blind Hunter": {"172d44": HAUNT, "61aec0": haunting({"lose_life": {"who": FIRST, "amount": 2}}, {"gain_life": {"amount": 2}}, targets=[target({"player": "any"})])},
    "Orzhov Pontiff": {"172d44": HAUNT, "78c039": [{"triggered": {"when": w, **m, "do": {"choose": 1, "modes": [
        {"text": "Creatures you control get +1/+1 until end of turn.", **body(modify({"each": every(CREATURE, YOURS)}, {"add_pt": [1, 1]}))},
        {"text": "Creatures you don't control get -1/-1 until end of turn.", **body(modify({"each": every(CREATURE, {"not": YOURS})}, {"add_pt": [-1, -1]}))}]}}}
        for w, m in (({"enters": "this"}, {}), ({"dies": "host"}, {"from": "exile"}))]},
    "Seize the Soul": {"6c17e6": body({"destroy": FIRST}, SPIRIT, targets=[MONO]), "172d44": HAUNT, "e3916e": haunted({"destroy": FIRST}, SPIRIT, targets=[MONO])},
    "Benediction of Moons": {"5732d0": body({"gain_life": {"amount": {"count_sel": "each_player"}}}), "172d44": HAUNT,
                             "21232a": haunted({"gain_life": {"amount": {"count_sel": "each_player"}}})},
    "Cry of Contrition": {"25c73d": body({"discard": {"who": FIRST}}, targets=[target({"player": "any"})]), "172d44": HAUNT,
                          "7c1d16": haunted({"discard": {"who": FIRST}}, targets=[target({"player": "any"})])},
    "Duplicity": {"b09f76": [when(UPKEEP, {"may": {"do": [{"exile_face_down": {"what": cards("hand")}}, {"return_to_hand": {
        "except": [cards("exile", every("exiled_with_this", {"owner": "you"}), "each_player"), "last"]}}]}})],
        "e33d37": [when({"loses_control": {"what": "this"}}, {"put_into_graveyard": WITH_THIS})]},
    "Gustha's Scepter": {
        "649068": [activated(["tap"], {"pick": {"from": cards("hand")}}, {"exile_face_down": {"what": "picked", "seen_by": "you"}})],
        "c6bca7": [activated(["tap"], {"pick": {"from": cards("exile", every("exiled_with_this", {"owner": "you"}), "each_player")}}, {"return_to_hand": "picked"})],
        "e33d37": [when({"loses_control": {"what": "this"}}, {"put_into_graveyard": WITH_THIS})]},
    "Matopi Golem": {"d347a1": [activated([{"mana": "{1}"}], {"regenerate": "this"}, this_way("this", {"put_counters": {"on": "this", "kind": "-1/-1"}}))]},
    "Skeleton Scavengers": {"83c75f": [activated(
        [{"mana": "{0}"}], {"regenerate": "this"}, this_way("this", {"put_counters": {"on": "this", "kind": "+1/+1"}}),
        costs=[{"abilities": "any", "by": {"counters_on": {"on": "this", "kind": "+1/+1"}}}])]},
    "Soldevi Sentry": {"b39966": [activated([{"mana": "{1}"}], {"regenerate": "this"}, this_way("this", {"may": {"who": FIRST, "do": [{"draw": {"who": FIRST}}]}}),
                                      targets=[target({"player": "opponent"})])]},
    "Debt of Loyalty": {"fa8ce7": body({"regenerate": FIRST}, this_way({"is": FIRST}, modify(FIRST, "gain_control", until="forever")), targets=[permanent(CREATURE)])},
    "Fiery Bombardment": {"9b65c2": [activated([{"mana": "{2}"}, {"sacrifice": {"what": CREATURE}}], {"damage": {"amount": symbols("R", "paid"), "to": FIRST}},
                                         targets=[target("any_target")])]},
    "Phosphorescent Feast": {"d8e5e8": body({"pick": {"from": cards("hand"), "any_number": True, "reveal": True}}, {"gain_life": {"amount": {"times": [2, symbols("G", "picked")]}}})},
    "Heartlash Cinder": {"cb982f": [when({"enters": "this"}, modify("this", {"add_pt": [symbols("R", MINE), 0]}))]},
    "Outrage Shaman": {"0a144c": [when({"enters": "this"}, {"damage": {"amount": symbols("R", MINE), "to": FIRST}}, targets=[permanent(CREATURE)])]},
    "Umbra Stalker": {"47c805": [static("this", {"define_pt": [symbols("B", cards("graveyard"))] * 2})]},
    "Primalcrux": {"572b46": [static("this", {"define_pt": [symbols("G", MINE)] * 2})]},
    "Sanity Grinding": {"3ed83b": body({"reveal": top(10)}, {"mill": {"who": FIRST, "count": symbols("U", "last")}}, {"put_on_library": {"what": "picked", "bottom": True}},
                                 targets=[target({"player": "opponent"})])},
    "Light from Within": {"df0ccc": [static(every(CREATURE, YOURS), {"add_pt": [symbols("W", "that")] * 2})]},
    "Springjack Shepherd": {"d6933b": [when({"enters": "this"}, {"create_token": {"token": "0/1 white Goat creature token", "count": symbols("W", MINE)}})]},
    "Namor the Sub-Mariner": {"f3f12a": [when({"casts_spell": {"who": "you", "what": every({"not": CREATURE}, {"where": {"at_least": [symbols("U", "whom"), 1]}})}},
                                                {"create_token": {"token": "1/1 blue Merfolk creature token", "count": symbols("U", "that")}})]},
    "Omnath, Locus of All": {"e121be": [when(
        {"step_begins": {"step": "precombat_main"}}, {"look_at": top()},
        {"if": {"is": {"at_least": [{"mana_symbols": {"of": "last"}}, 3]}, "then": [{"may": {"do": [
            {"reveal": "last"}, {"add_mana": {"of": {"colors_of": "picked"}, "times": 3, "mixed": True}}]}}]}}, {"return_to_hand": "picked"})]},
    "Rage Extractor": {"568326": [when({"casts_spell": {"who": "you", "what": {"where": {"at_least": [{"mana_symbols": {"of": "whom", "phyrexian": True}}, 1]}}}},
                                         {"damage": {"amount": {"mana_value_of": "that"}, "to": FIRST}}, targets=[target("any_target")])]},
    "Stromgald Spy": {"eca019": [when({"unblocked": "this"}, {"may": {"do": [
        {"rules_for": {"who": {"defending": "this"}, "rules": ["hand_revealed"], "until": {"while_this": "on_battlefield"}}}, NO_DAMAGE_NOW]}})]},
    "Revelation": {"e55563": [rules("hand_revealed", who="each_player")]},
    "Wandering Eye": {"e55563": [rules("hand_revealed", who="each_player")]},
    "Telepathy": {"b23dee": [rules("hand_revealed", who="each_opponent")]},
    "Seer's Vision": {"b23dee": [rules("hand_revealed", who="each_opponent")]},
    "Enduring Renewal": {"fc1b40": [rules("hand_revealed")], "97fd8f": [rules({"instead_of_draw": {"do": [
        {"reveal": top()}, {"if": {"is": {"matches": ["last", CREATURE]}, "then": [{"put_into_graveyard": "last"}], "else": [{"draw": {}}]}}]}})]},
    "Zur's Weirding": {"e55563": [rules("hand_revealed", who="each_player")], "88c917": [rules({"instead_of_draw": {"do": [
        {"reveal": top(who="that_player")}, {"pay": {"who": {"except": ["each_player", "that_player"]}, "cost": [{"pay_life": 2}]}},
        {"if": {"is": SOMEBODY, "then": [{"put_into_graveyard": "picked"}], "else": [{"draw": {"who": "that_player"}}]}}]}}, who="each_player")]},
    "Ogre Geargrabber": {"a5a387": [when({"attacks": "this"}, modify(FIRST, "gain_control"), {"attach": {"what": FIRST, "to": "this"}},
                                   on_loss({"is": FIRST}, {"unattach": FIRST}), targets=[permanent({"subtype": "Equipment"}, THEIRS)])]},
    "Seraph": {"dcbd1f": [when({"dies": BIT_BY_THIS}, {"later": {"when": EACH_END_STEP, "do": [
        {"put_onto_battlefield": {"what": "that", "yours": True}}, on_loss("this", {"sacrifice_objects": "last"})]}})]},
    "Krovikan Vampire": {"bb8ebc": [when(EACH_END_STEP, {"put_onto_battlefield": {"what": DIED_BITTEN, "yours": True}}, on_loss("this", {"sacrifice_objects": "last"}),
                                   **{"if": {"at_least": [{"count_sel": DIED_BITTEN}, 1]}})]},
    "Magus of the Unseen": {"2916f6": [activated([{"mana": "{1}{U}"}, "tap"], *STEAL, targets=[permanent(ARTIFACT, THEIRS)])]},
    "Ray of Command": {"0d74ac": body(*STEAL, targets=[permanent(CREATURE, THEIRS)])},
    "Stolen Uniform": {"1b8af2": body(modify(SECOND, "gain_control"), {"attach": {"what": SECOND, "to": FIRST}}, on_loss(
        {"is": SECOND}, {"if": {"is": {"matches": [SECOND, {"attached_to": {"each": every(CREATURE, YOURS)}}]}, "then": [{"unattach": SECOND}]}}, until="end_of_turn"),
        targets=[permanent(CREATURE, YOURS), permanent({"subtype": "Equipment"})])},
    "Coffin Queen": {"25451a": [activated([{"mana": "{2}{B}"}, "tap"], {"put_onto_battlefield": {"what": FIRST, "yours": True}}, {"later": {
        "when": {"any_of": [{"becomes_untapped": "this"}, {"loses_control": {"what": "this"}}]}, "do": [{"exile": "last"}]}},
        targets=[target({"card_in": {"zone": "graveyard", "filter": CREATURE}})])]},
    "Khârn the Betrayer": {
        "530d84": [when({"loses_control": {"what": "this"}}, {"draw": {"count": 2}})],
        "b50437": [{"change_damage": {"to": {"permanents": "this"}, "prevent": "that_much", "then": [
            {"choose": {"what": {"player": "each_opponent"}}}, {"give_control": {"what": "this", "to": "chosen_player"}}]}}]},
    "Choreographed Sparks": {"e115b6": UNCOPIED, "59aa8d": {"choose": 2, "at_least": 1, "modes": [
        {"text": "Copy target instant or sorcery spell you control. You may choose new targets for the copy.",
         **body({"copy_spell": {"what": FIRST, "new_targets": True}}, targets=[target({"spell": every(INSTANT_OR_SORCERY, YOURS)})])},
        {"text": "Copy target creature spell you control. The copy has haste and is sacrificed at the beginning of the end step.",
         **body({"copy_spell": {"what": FIRST, "except": [{"add_keyword": "haste"}, {"add_ability": when(EACH_END_STEP, {"sacrifice_objects": "this"})}]}},
                targets=[target({"spell": every(CREATURE, YOURS)})])}]}},
    "Display of Power": {"e115b6": UNCOPIED, "bc9df4": body({"copy_spell": {"what": FIRST, "new_targets": True}}, targets=[target({"spell": INSTANT_OR_SORCERY}, min=0, max=99)])},
    "See Double": {"e115b6": UNCOPIED, "f7ef45": {"at_least": 1, "choose": {"if": {
        "is": {"any_player": ["each_opponent", {"at_least": [{"count_sel": cards("graveyard", who="that_player")}, 8]}]}, "then": 2, "else": 1}}, "modes": [
        {"text": "Copy target spell. You may choose new targets for the copy.", **body({"copy_spell": {"what": FIRST, "new_targets": True}}, targets=[target({"spell": "any"})])},
        {"text": "Create a token that is a copy of target creature.", **body({"create_copy": {"of": FIRST}}, targets=[permanent(CREATURE)])}]}},
    "Gogo, Master of Mimicry": {"859739": [activated([{"mana": "{X}{X}"}, "nonzero_x", "tap"], {"copy_spell": {"what": FIRST, "count": "x", "new_targets": True}},
                                               targets=[target({"ability": YOURS})], called="uncopyable")]},
    "Jodah's Avenger": {"5ee722": [activated([{"mana": "{0}"}], modify("this", {"add_pt": [-1, -1]}), *one_of(
        ("double strike", {"add_keyword": "double_strike"}), ("protection from red", {"add_keyword": {"protection": {"color": "R"}}}),
        ("vigilance", {"add_keyword": "vigilance"}), ("shadow", {"add_keyword": "shadow"})))]},
    "Argothian Wurm": {"01f71f": [when({"enters": "this"}, *any_player([{"sacrifice": {"what": LAND}}], ONTO_LIBRARY))]},
    "Shivan Wumpus": {"01f71f": [when({"enters": "this"}, *any_player([{"sacrifice": {"what": LAND}}], ONTO_LIBRARY))]},
    "Prowling Pangolin": {"eb2b6a": [when({"enters": "this"}, *any_player([{"sacrifice": {"what": CREATURE, "count": 2}}], {"sacrifice_objects": "this"}))]},
    "Brain Gorgers": {"42ca0b": [when(CAST_THIS, *any_player([{"sacrifice": {"what": CREATURE}}], {"counter": "this"}), **{"from": "stack"})]},
    "Carrion Rats": {"2960de": [when({"any_of": [{"attacks": "this"}, {"blocks": "this"}]}, *any_player([{"exile": {"from": "graveyard"}}], NO_DAMAGE_NOW))]},
    "Carrion Wurm": {"cb87b5": [when({"any_of": [{"attacks": "this"}, {"blocks": "this"}]}, *any_player([{"exile": {"from": "graveyard", "count": 3}}], NO_DAMAGE_NOW))]},
    "Dash Hopes": {"0538b4": [when(CAST_THIS, *any_player([{"pay_life": 5}], {"counter": "this"}), **{"from": "stack"})],
                   "8bf5da": body({"counter": FIRST}, targets=[target({"spell": "any"})])},
    "Phantasmagorian": {"5dbe8a": [when(CAST_THIS, *any_player([{"discard": {"count": 3}}], {"counter": "this"}), **{"from": "stack"})]},
    "Temporal Extortion": {"f3d0b7": [when(CAST_THIS, *any_player([{"pay_life": {"half": {"of": {"life_of": "that_player"}, "rounded_up": True}}}], {"counter": "this"}), **{"from": "stack"})],
                           "591e46": body({"extra_turn": "you"})},
    "Book Burning": {"2297e7": may_be_hurt(6, {"mill": {"who": FIRST, "count": 6}}, targets=[target({"player": "any"})])},
    "Breaking Point": {"de62bf": may_be_hurt(6, modify(EACH_CREATURE, NO_REGENERATION), {"destroy": EACH_CREATURE})},
    "Browbeat": {"8e7e11": may_be_hurt(5, {"draw": {"who": FIRST, "count": 3}}, targets=[target({"player": "any"})])},
    "Worms of the Earth": {
        "764352": [rules({"cant_enter": {"what": LAND}}, who="each_player")],
        "4e28aa": [when(EACH_UPKEEP, *any_player([{"one_of": [[{"sacrifice": {"what": LAND, "count": 2}}], [{"do": [{"damage": {"amount": 5, "to": "that_player"}}]}]]}], {"destroy": "this"}))]},
    "Rhystic Circle": {"e95941": [activated([{"mana": "{1}"}], *any_player([{"mana": "{1}"}], otherwise=[
        {"pick": {"from": {"together": [{"each": "any"}, cards("stack", who="each_player")]}}},
        {"change_damage": {"how": {"from": {"is": "picked"}, "to": "you", "prevent": "that_much"}, "next": True}}]))]},
    "Glittering Lion": {"2eb8dd": [activated([{"mana": "{3}"}], modify("this", {"lose_ability": {"change_damage": {"to": {"permanents": "this"}, "prevent": "that_much"}}}), by="each_player")]},
    "Glittering Lynx": {"39569c": [activated([{"mana": "{2}"}], modify("this", {"lose_ability": {"change_damage": {"to": {"permanents": "this"}, "prevent": "that_much"}}}), by="each_player")]},
    "Wall of Vipers": {"92c77a": [activated([{"mana": "{3}"}], {"destroy": {"together": ["this", FIRST]}}, targets=[permanent(CREATURE, {"blocked_by": "this"})], by="each_player")]},
    "Purging Scythe": {"99e79c": [when(UPKEEP, {"pick": {"from": {"each": every(CREATURE, {"toughness_at_most": {"least": {"of": EACH_CREATURE, "what": "toughness"}}})}}},
                                 {"damage": {"amount": 2, "to": "picked"}})]},
    "Wiitigo": {"7c5c98": [when(UPKEEP, {"if": {
        "is": since_upkeep({"any_of": [{"blocks": "this"}, {"becomes_blocked": "this"}]}), "then": [{"put_counters": {"on": "this", "kind": "+1/+1"}}],
        "else": [{"remove_counters": {"from": "this", "kind": "+1/+1"}}]}})]},
    "Shape of the Wiitigo": {"cc9acf": [when(UPKEEP, {"if": {
        "is": since_upkeep({"any_of": [{"attacks": "host"}, {"blocks": "host"}]}), "then": [{"put_counters": {"on": "host", "kind": "+1/+1"}}],
        "else": [{"remove_counters": {"from": "host", "kind": "+1/+1"}}]}})]},
    "Premature Burial": {"66e118": body({"destroy": FIRST}, targets=[permanent(CREATURE, {"not": {"color": "B"}}, {"where": {
        "last_turn": {**SINCE_YOU, "is": {"matches": ["whom", {"this_turn": {"enters": "any"}}]}}}})])},
    "Flay": {"b59b28": body({"discard": {"who": FIRST, "random": True}}, {"pay": {"who": FIRST, "cost": "{1}", "else": [{"discard": {"who": FIRST, "random": True}}]}},
                      targets=[target({"player": "any"})])},
    "Homarid Warrior": {"c14076": [activated([{"mana": "{U}"}], modify("this", {"add_keyword": "shroud"}), {"stays_tapped": "this"}, {"tap": "this"})]},
    "Surge of Righteousness": {"e902d6": body({"destroy": FIRST}, {"gain_life": {"amount": 2}}, targets=[
        permanent(CREATURE, {"any_of": [{"color": "B"}, {"color": "R"}]}, {"any_of": ["attacking", "blocking"]})])},
    "Tizerus Charger": {"51182e": [{"as_enters": [{"if": {"is": {"cast_as": "escape"}, "then": [
        {"choose": {"what": {"word": ["+1/+1", "flying"]}}},
        *({"if": {"is": {"chose": k}, "then": [{"enter": {"counters": [[k, 1]]}}]}} for k in ("+1/+1", "flying"))]}}]}]},
    "Duskwalker": {"62d99f": [{"enters_with": {"counters": [["+1/+1", 2]], "if": "kicked"}}, static("this", {"add_keyword": "fear"}, **{"if": "kicked"})]},
    "Tainted Specter": {"8e0189": [activated([{"mana": "{1}{B}{B}"}, "tap"], {"pay": {
        "who": FIRST, "cost": [{"put": {"what": "any", "from": "hand", "to": "library"}}], "else": [{"discard": {"who": FIRST}}, {"if": {
            "is": "done", "then": [{"damage": {"amount": 1, "to": {"together": [EACH_CREATURE, "each_player"]}}}]}}]}},
        targets=[target({"player": "any"})], sorcery_speed=True)]},
    "Glamer Spinners": {"78adf9": [when({"enters": "this"}, {"pick": {"from": {"each": every({"controlled_by": {"controller_of": FIRST}}, {"not": {"is": FIRST}})}, "what": {"where": {"not": {"at_least": [
                                          {"count": every({"subtype": "Aura"}, {"attached_to": FIRST}, {"not": {"could_enchant": "whom"}})}, 1]}}}}},
                                      {"attach": {"what": {"each": every({"subtype": "Aura"}, {"attached_to": FIRST})}, "to": "picked"}}, targets=[permanent("any")])]},
    "Cephalid Shrine": {"2aa2f9": [when({"casts_spell": {"who": "any"}}, {"pay": {"who": "that_player", "cost": "{1}", "times": NAMESAKES, "else": [{"counter": "that"}]}})]},
    "Cocoon": {"a58bd0": [when(UPKEEP, {"if": {"is": {"matches": ["this", {"has_counter": "pupa"}]}, "then": [{"remove_counters": {"from": "this", "kind": "pupa"}}], "else": [
        {"sacrifice_objects": "this"}, {"put_counters": {"on": "host", "kind": "+1/+1"}}, modify("host", {"add_keyword": "flying"}, until="forever")]}})]},
    "Fulgent Distraction": {"0a8c1d": body({"tap": FIRST}, {"unattach": {"each": every({"subtype": "Equipment"}, {"attached_to": FIRST})}}, targets=[permanent(CREATURE, min=2, max=2)])},
    "Goblin Ski Patrol": {"8cb34a": [activated([{"mana": "{1}{R}"}], modify("this", {"add_pt": [2, 0]}, {"add_keyword": "flying"}, until="forever"),
                                         {"later": {"when": EACH_END_STEP, "do": [{"controller_sacrifices": "this"}]}}, only_once=True, **{
                                             "if": have(every({"subtype": "Mountain"}, {"supertype": "snow"}))})]},
    "Agent of Acquisitions": {"5de905": [], "9da5b1": []},
    "Personal Incarnation": {"7c29d4": [activated([{"mana": "{0}"}], {"change_damage": {"how": {"to": {"permanents": "this"}, "onto": {"owner_of": "this"}}, "amount": 1}},
                                               by={"owner_of": "this"})]},
    "Haunting Echoes": {"f1313f": body(
        {"exile": cards("graveyard", {"not": BASIC_LAND}, FIRST)},
        {"pick": {"from": cards("library", who=FIRST), "what": {"shares": {"what": "name", "with": "last"}}, "all": True, "search": True}},
        {"exile": "picked"}, {"shuffle": FIRST}, targets=[target({"player": "any"})])},
    "Kookus": {"5f5d2f": [when(UPKEEP, {"damage": {"amount": 3, "to": "you"}}, modify("this", {"rule": "must_attack"}), **{
        "if": {"not": have(every(CREATURE, {"named": "Keeper of Kookus"}))}})]},
    "Wood Elemental": {"811fcb": [{"as_enters": [{"sacrifice": {"what": every({"subtype": "Forest"}, {"not": "tapped"}), "any_number": True}},
                                             modify("this", {"set_pt": [{"count_sel": "moved"}] * 2}, until="forever")]}], "ffb664": []},
    "Planar Overlay": {"d99034": body({"pick": {"who": "each_player", "from": {"each": every(LAND, {"controlled_by": "that_player"})}, "count": 5,
                                          "limit": {"each_of": [{"subtype": t} for t in BASIC_TYPES]}}}, {"return_to_hand": "picked"})},
    "Flowstone Sculpture": {"c83606": [activated([{"mana": "{2}"}, {"discard": {}}], *one_of(
        ("+1/+1 counter", {"do": {"put_counters": {"on": "this", "kind": "+1/+1"}}}),
        *((say, {"add_keyword": k}) for say, k in (("flying", "flying"), ("first strike", "first_strike"), ("trample", "trample"))), until="forever"))]},
    "Infinite Authority": {"67728b": [when(meets("host", every(CREATURE, {"toughness_at_most": 3})), {"later": {
        "when": {"step_begins": {"step": "end_combat", "whose": "any"}}, "do": [{"destroy": "that"}, {"if": {"is": "done", "then": [
            {"later": {"when": EACH_END_STEP, "do": [{"put_counters": {"on": "host", "kind": "+1/+1"}}]}}]}}]}})]},
    "Runed Arch": {"83e79e": [activated([{"mana": "{X}"}, "tap", "sacrifice_this"], modify(FIRST, {"rule": "cant_be_blocked"}), targets=[
        permanent(CREATURE, {"power_at_most": 2}, min="x", max="x")])]},
    "Arctic Nishoba": {"cdf024": [{"keywords": [{"cumulative_upkeep": "{G/W}"}]}]},
    "Barbarian Guides": {"54d7ae": [activated(
        [{"mana": "{2}{R}"}, "tap"], {"choose": {"what": "land_type"}}, modify(FIRST, {"add_keyword": {"landwalk": every({"supertype": "snow"}, {"chosen": "land_type"})}}),
        {"later": {"when": EACH_END_STEP, "do": [{"return_to_hand": FIRST}]}}, targets=[permanent(CREATURE, YOURS)])]},
    "Vampire Slayer": {"48f5ab": [when({"deals_damage": {"source": "this", "to": "creature"}}, {"destroy": "that"}, **{"while": {"matches": ["that", {"subtype": "Vampire"}]}})]},
    "Taste of Paradise": {"1ab6f6": [{"card": {"optional_costs": [{"name": "more", "cost": "{1}{G}", "any_number": True}]}}],
                          "de0791": body({"gain_life": {"amount": {"plus": [3, {"times": [3, {"times_paid": "more"}]}]}}})},
    "Coalborn Entity": {"231a97": [activated([{"mana": "{2}{R}"}], {"damage": {"amount": 1, "to": FIRST}}, targets=[target({"any_of": [
        {"permanent": every(CREATURE, "token")}, {"player": "any"}, {"permanent": {"type": "planeswalker"}}]})])]},
    "Planeswalker's Scorn": {"4a8dbb": [activated(
        [{"mana": "{3}{B}"}], {"pick": {"from": cards("hand", who=FIRST), "random": True, "reveal": True}},
        modify(SECOND, {"add_pt": [{"times": [-1, {"mana_value_of": "picked"}]}] * 2}), targets=[target({"player": "opponent"}), permanent(CREATURE)], sorcery_speed=True)]},
    "Sandstone Deadfall": {"7e7da7": [activated(["tap", {"sacrifice": {"what": LAND, "count": 2}}, "sacrifice_this"], {"destroy": FIRST}, targets=[permanent(CREATURE, "attacking")])]},
    "Essence Flare": {"502080": [when(EACH_UPKEEP, {"put_counters": {"on": "host", "kind": "-0/-1"}}, **HOSTS_UPKEEP)]},
    "Tundra Kavu": {"9be639": [activated(["tap"], *one_of(*((t, {"set_land_types": [t]}) for t in ("Plains", "Island")), what=FIRST), targets=[permanent(LAND)])]},
    "Shower of Coals": {"a4c2a1": body({"damage": {"amount": {"if": {"is": THRESHOLD, "then": 4, "else": 2}}, "to": FIRST}},
                                                         targets=[target("any_target", min=0, max=3)]), "1a4379": body()},
    "Deepwood Elder": {"d5599c": [activated([{"mana": "{X}{G}{G}"}, "tap", {"discard": {}}], modify(FIRST, {"set_land_types": ["Forest"]}), targets=[permanent(LAND, min="x", max="x")])]},
    "Vibrating Sphere": {"2bff34": [static(every(CREATURE, YOURS), {"add_pt": [0, -2]}, **{"if": {"not": "your_turn"}})]},
    "Worldheart Phoenix": {"d26de0": [{"card": {"ways": [{"name": "from graveyard", "from": "graveyard", "cost": "{W}{U}{B}{R}{G}"}]}},
                                            {"enters_with": {"counters": [["+1/+1", 2]], "if": {"cast_as": "from graveyard"}}}]},
    "Crashing Boars": {"2699d2": [when({"attacks": "this"}, {"pick": {"who": DEFENDERS, "from": {"each": every(CREATURE, {"controlled_by": DEFENDERS}, {"not": "tapped"})}}},
                                 modify("picked", {"combat": {"must_block": "this"}}))]},
    "Nakaya Shade": {"fd9c29": [activated([{"mana": "{B}"}], *any_player([{"mana": "{2}"}], otherwise=[modify("this", {"add_pt": [1, 1]})]))]},
    "Aegis of the Meek": {"589d2c": [activated([{"mana": "{1}"}, "tap"], modify(FIRST, {"add_pt": [1, 2]}), targets=[
        permanent(CREATURE, {"power_at_least": 1}, {"power_at_most": 1}, {"toughness_at_most": 1}, {"not": {"toughness_at_most": 0}})])]},
    "Autumn Willow": {"46a5f9": [activated([{"mana": "{G}"}], {"rules_for": {"who": FIRST, "rules": [{"ignores_shroud": "this"}], "until": "end_of_turn"}},
                                        targets=[target({"player": "any"})])]},
    "Dwarven Sea Clan": {"783361": [activated(["tap"], {"later": {"when": {"step_begins": {"step": "end_combat", "whose": "any"}}, "until": "end_of_turn", "do": [
        {"damage": {"amount": 2, "to": FIRST}}]}}, targets=[permanent(CREATURE, {"any_of": ["attacking", "blocking"]}, {"controlled_by": island("each_player")})],
        **{"if": BEFORE_THE_END})]},
    "Pompous Gadabout": {"d06e5d": [static("this", {"blocked_only_by": {"not": {"named": ""}}})]},
    "Research": {"4f8fac": body({"pick": {"from": cards("outside"), "count": 4, "up_to": True}}, {"shuffle_into_library": "picked"})},
    "Development": {"e8c088": body({"repeat": {"times": 3, "do": [{"may": {"who": "each_opponent", "do": [{"draw": {}}]}}, {"if": {"is": {"not": SOMEBODY}, "then": [
        {"create_token": {"token": "3/1 red Elemental creature token"}}]}}]}})},
    "Rhystic Shield": {"8743fb": body(modify({"each": every(CREATURE, YOURS)}, {"add_pt": [0, 1]}), *any_player(
        [{"mana": "{2}"}], otherwise=[modify({"each": every(CREATURE, YOURS)}, {"add_pt": [0, 2]})]))},
    "Deep Water": {"def436": [activated([{"mana": "{U}"}], {"rules_for": {"rules": [{"change_mana": {"what": every(LAND, YOURS), "into": ["U"]}}], "until": "end_of_turn"}})]},
    "Dwarven Song": {"efb7c6": one_or_more("R")},
    "Sylvan Paradise": {"8efa87": one_or_more("G")},
    "Sea Kings' Blessing": {"d27872": one_or_more("U")},
    "Heaven's Gate": {"162c33": one_or_more("W")},
    "Touch of Darkness": {"baf036": one_or_more("B")},
    "Winnow": {"810386": body({"if": {"is": {"at_least": [{"count": every({"shares": {"what": "name", "with": FIRST}}, {"not": {"is": FIRST}})}, 1]}, "then": [{"destroy": FIRST}]}},
                               targets=[permanent({"not": LAND})]), "38c218": body({"draw": {}})},
    "Knight of the Mists": {"593ce9": [when({"enters": "this"}, {"pay": {"cost": "{U}", "else": [modify(FIRST, NO_REGENERATION), {"destroy": FIRST}]}},
                                          targets=[permanent({"subtype": "Knight"})])]},
    "City in a Bottle": {
        "7b2521": [when({"state": {"at_least": [{"count": every("other", old_names(ARABIAN_NIGHTS))}, 1]}}, {"controller_sacrifices": {"each": every("other", old_names(ARABIAN_NIGHTS))}})],
        "811c0c": [rules({"cant_cast": {"what": old_names(ARABIAN_NIGHTS)}}, {"cant_play": old_names(ARABIAN_NIGHTS)}, who="each_player")]},
    "Golgothian Sylex": {"885033": [activated([{"mana": "{1}"}, "tap"], {"controller_sacrifices": {"each": old_names(ANTIQUITIES)}})]},
    "Apocalypse Chime": {"7e7e01": [activated([{"mana": "{2}"}, "tap", "sacrifice_this"], modify({"each": old_names(HOMELANDS)}, NO_REGENERATION), {"destroy": {"each": old_names(HOMELANDS)}})]},
    "Chrome Replicator": {"42e69e": [when({"enters": "this"}, {"create_token": {"token": "4/4 colorless Construct artifact creature token"}}, **{"if": {
        "at_least": [{"alike": {"of": {"each": every({"not": LAND}, {"not": "token"}, YOURS)}, "what": "name"}}, 2]}})]},
    "Merfolk Assassin": {"d1c989": [activated(["tap"], {"destroy": FIRST}, targets=[permanent(CREATURE, {"keyword": {"landwalk": {"subtype": "Island"}}})])]},
    "Mount Velus Manticore": {"893ba2": [when({"step_begins": {"step": "begin_combat"}}, {"may": {"do": [{"discard": {}}, {"when_you_do": body(
        {"damage": {"amount": {"kinds": {"of": "last", "what": "card_type"}}, "to": FIRST}}, targets=[target("any_target")])}]}})]},
    "Common Cause": {"780a09": [static(every(CREATURE, {"not": ARTIFACT}), {"add_pt": [2, 2]}, **{"if": as_colors(
        lambda c: {"not": {"at_least": [{"count": every(CREATURE, {"not": ARTIFACT}, {"not": {"color": c}})}, 1]}})})]},
    "Giant Slug": {"758739": [activated([{"mana": "{5}"}], {"later": {"when": UPKEEP, "do": [
        {"choose": {"what": "basic_land_type"}}, modify("this", {"add_keyword": {"landwalk": {"chosen": "land_type"}}})]}})]},
    "Giant Albatross": {"f3fe1d": [when({"dies": "this"}, {"pay": {"cost": "{1}{U}", "then": [
        {"for_each": {"of": {"each": every(CREATURE, {"this_turn": {"is_dealt": {"what": "this", "source": True}}})}, "do": [
            {"pay": {"who": {"controller_of": "that"}, "cost": [{"pay_life": 2}], "else": [modify("that", NO_REGENERATION), {"destroy": "that"}]}}]}}]}})]},
    "Prison Barricade": {"ed35f1": [{"enters_with": {"counters": [["+1/+1", 1]], "if": "kicked"}}, static("this", {"rule": "ignores_defender"}, **{"if": "kicked"})]},
    "Flash Conscription": {"92c6de": body({"untap": FIRST}, modify(FIRST, "gain_control", {"add_keyword": "haste"}), {"if": {
        "is": {"at_least": [{"spent_of": {"what": "W"}}, 1]}, "then": [modify(FIRST, {"add_ability": when(
            {"deals_damage": {"source": "this", "to": "anything", "combat_only": True}}, {"gain_life": {"amount": "that_much"}})})]}}, targets=[permanent(CREATURE)])},
    "Azra Bladeseeker": {"97de7a": [when({"enters": "this"}, {"may": {"do": [{"discard": {}}]}}, {"if": {"is": "done", "then": [{"draw": {}}]}})]},
    "Descendant of Masumaro": {"ae7207": [when(UPKEEP, {"put_counters": {"on": "this", "kind": "+1/+1", "count": {"hand_size_of": "you"}}},
                                         {"remove_counters": {"from": "this", "kind": "+1/+1", "count": {"hand_size_of": FIRST}}}, targets=[target({"player": "opponent"})])]},
    "Perish the Thought": {"00c46b": body({"reveal": cards("hand", who=FIRST)}, {"pick": {"from": "last"}}, {"shuffle_into_library": "picked"}, targets=[target({"player": "opponent"})])},
    "Temper": {"a8c2a7": body({"change_damage": {"how": {"to": {"permanents": {"is": FIRST}}, "prevent": "that_much", "then": [
        {"put_counters": {"on": FIRST, "kind": "+1/+1", "count": "that_much"}}]}, "amount": "x"}}, targets=[permanent(CREATURE)])},
    "Preferred Selection": {"7f2034": [when(UPKEEP, {"look_at": top(2)}, {"pay": {"cost": ["sacrifice_this", {"mana": "{2}{G}{G}"}], "then": [
        {"pick": {"from": top(2)}}, {"return_to_hand": "picked"}], "else": [{"pick": {"from": top(2)}}, {"put_on_library": {"what": "picked", "bottom": True}}]}})]},
    "Fold into Aether": {"224419": body({"counter": FIRST}, {"if": {"is": "done", "then": [
        {"pick": {"who": {"controller_of": FIRST}, "from": cards("hand", CREATURE, {"controller_of": FIRST}), "up_to": True}}, {"put_onto_battlefield": {"what": "picked"}}]}},
        targets=[target({"spell": "any"})])},
    "Hunting Kavu": {"571d22": [activated([{"mana": "{1}{R}{G}"}, "tap"], {"exile": {"together": ["this", FIRST]}}, targets=[
        permanent(CREATURE, {"not": {"keyword": "flying"}}, {"attacking_player": "you"})])]},
    "Errant Minion": {"c23d15": leak("host")},
    "Power Leak": {"3b4201": leak("host")},
    "Urza's Miter": {"c72a49": [when({"moves": {"what": every(ARTIFACT, YOURS), "from": "battlefield", "to": "graveyard"}}, {"pay": {"cost": "{3}", "then": [{"draw": {}}]}}, **{
        "if": {"matches": ["that", {"not": {"this_turn": {"sacrifices": {"who": "any"}}}}]}})]},
    "Rhystic Syphon": {"68d202": body({"pay": {"who": FIRST, "cost": "{3}", "else": [{"lose_life": {"who": FIRST, "amount": 5}}, {"gain_life": {"amount": 5}}]}},
                                targets=[target({"player": "any"})])},
    "Thelon's Chant": {"604c39": [when({"enters": {"subtype": "Swamp"}}, {"pay": {
        "who": {"controller_of": "that"}, "cost": [{"add_counters": {"kind": "-1/-1", "on": CREATURE}}], "else": [{"damage": {"amount": 3, "to": {"controller_of": "that"}}}]}})]},
    "Disappear": {"4bcf13": [activated([{"mana": "{U}"}], {"return_to_hand": {"together": ["host", "this"]}})]},
    "Lava Storm": {"673c46": body({"choose": {"what": {"word": ["attackers", "blockers"]}}}, *(
        {"if": {"is": {"chose": w}, "then": [{"damage": {"amount": 2, "to": {"each": every(CREATURE, f)}}}]}} for w, f in (("attackers", "attacking"), ("blockers", "blocking"))))},
    "Escaped Shapeshifter": {"6ef1d7": [static("this", {"add_keyword": k}, **{"if": {"at_least": [
        {"count": every(CREATURE, THEIRS, {"keyword": k}, {"not": {"named": "Escaped Shapeshifter"}})}, 1]}})
        for k in ("flying", "first_strike", "trample", *({"protection": {"color": c}} for c in "WUBRG"))]},
    "Reflecting Mirror": {"e476d1": [activated([{"mana": "{X}"}, "tap"], {"change_targets": {"of": FIRST, "only": {"player": "any"}}}, targets=[target({"spell": every(
        "single_target", {"targets": {"player": "you"}}, {"where": {"all": equal("x", {"times": [2, {"mana_value_of": "whom"}]})}})})])]},
    "Barbarian Bully": {"19e26b": [activated([{"discard": {"random": True}}], *[{"may": {"who": "each_player", "do": [{"damage": {"amount": 4, "to": "that_player"}}]}},
        {"if": {"is": {"not": SOMEBODY}, "then": [modify("this", {"add_pt": [2, 2]})]}}], once_per_turn=True)]},
    "Viscerid Drone": {
        "2cc914": [activated(["tap", {"sacrifice": {"what": CREATURE}}, {"sacrifice": {"what": {"subtype": "Swamp"}}}],
                                                            modify(FIRST, NO_REGENERATION), {"destroy": FIRST}, targets=[permanent(CREATURE, {"not": ARTIFACT})])],
        "fc454c": [activated(["tap", {"sacrifice": {"what": CREATURE}}, {"sacrifice": {"what": every({"subtype": "Swamp"}, {"supertype": "snow"})}}],
                                                                 modify(FIRST, NO_REGENERATION), {"destroy": FIRST}, targets=[permanent(CREATURE)])]},
    "Stalking Yeti": {"f24ebb": [when({"enters": "this"}, {"damage": {"amount": {"power_of": "this"}, "to": FIRST}}, {"damage": {"amount": {"power_of": FIRST}, "to": "this", "from": FIRST}},
                                    targets=[permanent(CREATURE, THEIRS)], **{"if": {"matches": ["this", "on_battlefield"]}})]},
    "Tropical Storm": {"caafc6": body({"damage": {"to": {"each": every(CREATURE, {"any_of": [{"keyword": "flying"}, {"color": "U"}]})}, "amount": {"plus": [
        {"if": {"is": {"matches": ["whom", {"keyword": "flying"}]}, "then": "x", "else": 0}}, {"if": {"is": {"matches": ["whom", {"color": "U"}]}, "then": 1, "else": 0}}]}}})},
    "Song of Serenity": {"3c2fff": [static(every(CREATURE, {"has_attached": {"subtype": "Aura"}}), {"rule": "cant_attack"}, {"rule": "cant_block"})]},
    "Wand of Ith": {"ff1339": [activated([{"mana": "{3}"}, "tap"], {"pick": {"from": cards("hand", who=FIRST), "random": True, "reveal": True}}, {"if": {
        "is": {"matches": ["picked", LAND]}, "then": [discards_unless(1)], "else": [discards_unless({"mana_value_of": "picked"})]}}, targets=[target({"player": "any"})], **{"if": "your_turn"})]},
    "Barrin's Unmaking": {"13826f": body({"if": {"is": as_colors(lambda c: {"all": [{"matches": [FIRST, {"color": c}]}, common(c)]}), "then": [{"return_to_hand": FIRST}]}},
                                   targets=[permanent("any")])},
    "Eternal Flame": {"7801ca": body({"damage": {"amount": {"count": every({"subtype": "Mountain"}, YOURS)}, "to": FIRST}},
                               {"damage": {"amount": {"half": {"of": {"count": every({"subtype": "Mountain"}, YOURS)}, "rounded_up": True}}, "to": "you"}},
                               targets=[target({"any_of": [{"player": "opponent"}, {"permanent": {"type": "planeswalker"}}]})])},
    "Splintering Wind": {"67aa3e": [activated(
        [{"mana": "{2}{G}"}], {"damage": {"amount": 1, "to": FIRST}},
        {"create_token": {"token": "1/1 green Splinter creature token with flying", "except": [{"add_keyword": {"cumulative_upkeep": "{G}"}}]}},
        {"later": {"when": {"leaves": {"is": "last"}}, "do": [{"damage": {"amount": 1, "to": {"together": ["you", {"each": every(CREATURE, YOURS)}]}, "from": "that"}}]}}, targets=[permanent(CREATURE)])]},
    "Harvest Mage": {"352965": [activated([{"mana": "{G}"}, "tap", {"discard": {}}], {"rules_for": {"rules": [
        {"change_mana": {"what": LAND, "into": list("WUBRG"), "only_one": True}}], "until": "end_of_turn"}})]},
    "Spiritual Focus": {"e58f5d": [when({"caused": {"by": "opponent", "event": {"discards_one": {"what": "any"}}}}, {"gain_life": {"amount": 2}}, {"may": {"do": [{"draw": {}}]}})]},
    "Emberwilde Djinn": {"72206b": [when(EACH_UPKEEP, {"pay": {"who": "that_player", "cost": [{"one_of": [[{"mana": "{R}{R}"}], [{"pay_life": 2}]]}], "then": [
        {"give_control": {"what": "this", "to": "that_player"}}]}})]},
    "Call to Arms": {
        "e3b00d": [{"as_enters": [{"choose": {"what": "color"}}, {"choose": {"what": {"player": "each_opponent"}}}]}],
        "a60870": [static(every(CREATURE, {"color": "W"}), {"add_pt": [1, 1]}, **{"if": ONLY_MOST_COMMON})],
        "a58c2c": [when({"state": {"not": ONLY_MOST_COMMON}}, {"sacrifice_objects": "this"})]},
    "Mad Dog": {"88087a": [when(END_STEP, {"sacrifice_objects": "this"}, **{"if": {"all": [
        {"not": did({"attacks": "this"})}, *YOURS_ALL_TURN["all"]]}})]},
    "Maelstrom Djinn": {"1e2611": [when({"turned_face_up": "this"}, {"put_counters": {"on": "this", "kind": "time", "count": 2}},
                                      modify("this", {"add_keyword": {"vanishing": 0}}, until="forever"))]},
    "Imperial Edict": {"7fff78": body({"pick": {"who": FIRST, "from": {"each": every(CREATURE, {"controlled_by": FIRST})}}}, {"destroy": "picked"}, targets=[target({"player": "opponent"})])},
    "Mind Whip": {"59eae0": [when(EACH_UPKEEP, {"pay": {"who": HOSTS_PLAYER, "cost": "{3}", "else": [{"damage": {"amount": 2, "to": HOSTS_PLAYER}}, {"tap": "host"}]}}, **HOSTS_UPKEEP)]},
    "Undercover Butler": {"eb70ae": [when({"attacks_player": {"what": "this", "whom": "any"}}, modify("this", {"rule": "cant_be_blocked"}), **{
        "while": {"at_least": [{"life_of": "that_player"}, {"greatest": {"of": "each_player", "what": "life"}}]}})]},
    "Farrel's Mantle": {"998548": [when({"unblocked": "host"}, {"may": {"who": HOSTS_PLAYER, "do": [
        {"damage": {"amount": {"plus": [{"power_of": "host"}, 2]}, "to": FIRST, "from": "host"}}, modify("host", {"rule": "no_combat_damage"})]}},
        targets=[permanent(CREATURE, {"not": {"is": "host"}})])]},
    "Roots": {"91343b": [{"card": {"enchant": every(CREATURE, {"not": {"keyword": "flying"}})}}]},
    "Scab-Clan Giant": {"03b88d": [when({"enters": "this"}, {"fight": ["this", FIRST]}, targets=[permanent(CREATURE, THEIRS, random=True)])]},
    "Wild Might": {"9d6030": body(modify(FIRST, {"add_pt": [1, 1]}), *any_player([{"mana": "{2}"}], otherwise=[modify(FIRST, {"add_pt": [4, 4]})]), targets=[permanent(CREATURE)])},
    "Curse Artifact": {"8aa0db": [when(EACH_UPKEEP, {"pay": {"who": HOSTS_PLAYER, "cost": [{"sacrifice": {"what": {"is": "host"}}}], "else": [
        {"damage": {"amount": 2, "to": HOSTS_PLAYER}}]}}, **HOSTS_UPKEEP)]},
    "Domineer": {"ae1dae": [static("host", "gain_control")]},
    "Ether Well": {"5d10cf": body({"if": {"is": {"matches": [FIRST, {"color": "R"}]}, "then": [
        {"may": {"do": [{"put_on_library": {"what": FIRST, "bottom": True}}], "otherwise": [{"put_on_library": {"what": FIRST}}]}}],
        "else": [{"put_on_library": {"what": FIRST}}]}}, targets=[permanent(CREATURE)])},
    "Dichotomancy": {"a80e68": body({"for_each": {"of": {"each": every("tapped", {"not": LAND}, {"controlled_by": FIRST})}, "do": [
        {"pick": {"from": cards("library", every({"shares": {"what": "name", "with": "that"}}, {"not": {"marked": "found"}}), FIRST), "up_to": True, "search": True}},
        {"modify": {"what": "last", "gives": [{"mark": "found"}]}}]}},
        {"put_onto_battlefield": {"what": cards("library", {"marked": "found"}, FIRST), "yours": True}}, {"shuffle": FIRST}, targets=[target({"player": "opponent"})])},
    "Glyph of Doom": {"577f9d": body({"later": {"when": AT_END_OF_COMBAT, "until": "end_of_turn", "do": [
        {"destroy": {"each": every(CREATURE, {"this_turn": {"blocks_one": {"who": {"is": FIRST}}}})}}]}}, targets=[permanent(CREATURE, {"subtype": "Wall"})])},
    "Venomous Breath": {"a4e894": body({"later": {"when": AT_END_OF_COMBAT, "until": "end_of_turn", "do": [{"destroy": blocked_or_blocked_by(FIRST)}]}}, targets=[permanent(CREATURE)])},
    "Arsenal Thresher": {"cce011": [{"as_enters": [{"pick": {"from": cards("hand", ARTIFACT), "any_number": True, "reveal": True, "what": ANOTHER}},
                                             {"enter": {"counters": [["+1/+1", {"count_sel": "picked"}]]}}]}]},
    "Skullknocker Ogre": {"c9bb78": [when({"deals_damage": {"source": "this", "to": "opponent"}}, {"discard": {"who": "that_player", "random": True}},
                                    {"if": {"is": "done", "then": [{"draw": {"who": "that_player"}}]}})]},
    "Ransack": {"3d323e": body({"pick": {"from": top(5, FIRST), "any_number": True}}, {"put_on_library": {"what": "picked", "bottom": True}}, {"put_on_library": {"what": "rest"}},
                         targets=[target({"player": "any"})])},
    "Champion's Drake": {"07583a": [static("this", {"add_pt": [3, 3]}, **{"if": have(every(
        CREATURE, {"where": {"at_least": [{"counters_on": {"on": "whom", "kind": "level"}}, 3]}}))})]},
    "Gremlin Infestation": {"0342fc": [when(END_STEP, {"damage": {"amount": 2, "to": HOSTS_PLAYER}})],
                            "e5b1f2": [when({"moves": {"what": "host", "from": "battlefield", "to": "graveyard"}}, {"create_token": {"token": "2/2 red Gremlin creature token"}})]},
    "Skullscorch": {"e6a629": body({"may": {"who": FIRST, "do": [{"damage": {"amount": 4, "to": FIRST}}], "otherwise": [{"discard": {"who": FIRST, "count": 2, "random": True}}]}},
                             targets=[target({"player": "any"})])},
    "Chain of Silence": {"350f16": body({"change_damage": {"how": {"from": {"is": FIRST}, "prevent": "that_much"}}}, {"pay": {
        "who": {"controller_of": FIRST}, "cost": [{"sacrifice": {"what": LAND}}], "then": [{"may": {"who": {"controller_of": FIRST}, "do": [
            {"copy_spell": {"who": {"controller_of": FIRST}, "what": "this", "new_targets": True}}]}}]}}, targets=[permanent(CREATURE)])},
    "Nalathni Dragon": {"2001aa": [activated([{"mana": "{R}"}], modify("this", {"add_pt": [1, 0]}), FOUR_TIMES)]},
    "Acidic Dagger": {"41779b": [activated(
        [{"mana": "{4}"}, "tap"], {"later": {"when": {"deals_damage": {"source": {"is": FIRST}, "to": "creature", "combat_only": True}}, "every": True, "until": "end_of_turn", "do": [
            {"if": {"is": {"not": {"matches": ["that", {"subtype": "Wall"}]}}, "then": [{"destroy": "that"}]}}]}},
        {"later": {"when": {"leaves": {"is": FIRST}}, "until": "end_of_turn", "do": [{"sacrifice_objects": "this"}]}}, targets=[permanent(CREATURE)], **{"if": BEFORE_BLOCKS})]},
    "Faunsbane Troll": {"2e996a": [activated([{"mana": "{1}"}, {"sacrifice": {"what": every({"subtype": "Aura"}, {"attached_to": "this"})}}],
                                          modify(FIRST, {"rule": "exiled_instead_of_dying"}), {"fight": ["this", FIRST]}, targets=[permanent(CREATURE, {"not": YOURS})], sorcery_speed=True)]},
    "Eye of Yawgmoth": {"29843c": [activated([{"mana": "{3}"}, "tap", {"sacrifice": {"what": CREATURE}}], {"reveal": top({"power_of": "paid"})}, {"pick": {"from": "last"}},
                                       {"return_to_hand": "picked"}, {"exile": "rest"})]},
    "Swimmer in Nightmares": {"a9681e": [static("this", {"add_pt": [3, 0]}, **{"if": {"any_player": ["each_player", {"at_least": [
        {"count_sel": cards("graveyard", who="that_player")}, 10]}]}})]},
    "Wall of Tombstones": {"cc20f5": [when(UPKEEP, become("this", None, {"plus": [1, {"count_sel": FALLEN_CREATURES}]}, until="forever"))]},
    "Banshee": {"a9c4fb": [activated([{"mana": "{X}"}, "tap"], {"damage": {"amount": {"half": {"of": "x"}}, "to": FIRST}}, {"damage": {"amount": {"half": {"of": "x", "rounded_up": True}}, "to": "you"}},
                               targets=[target("any_target")])]},
    "Voodoo Doll": {"c2cea9": [activated([{"mana": "{0}"}, "tap"], {"damage": {"amount": PIN_COUNTERS, "to": FIRST}}, targets=[target("any_target")],
                                      costs=[{"abilities": "any", "by": {"times": [2, PIN_COUNTERS]}}])],
                    "d12f4f": [when(END_STEP, {"destroy": "this"}, {"damage": {"amount": PIN_COUNTERS, "to": "you"}}, **{"if": {"matches": ["this", {"not": "tapped"}]}})]},
    "Touch of the Eternal": {"8c6592": [when(UPKEEP, {"set_life": {"to": {"count": YOURS}}})]},
    "Sworn Defender": {"376f15": [activated([{"mana": "{1}"}], become("this", minus({"toughness_of": FIRST}, 1), {"plus": [1, {"power_of": FIRST}]}), targets=[permanent(FACING_THIS)])]},
    "Urborg Panther": {"4712a9": [activated([{"mana": "{B}"}, "sacrifice_this"], {"destroy": FIRST}, targets=[permanent(CREATURE, {"blocks": "this"})])],
                       "f33ba0": [activated([{"sacrifice": {"what": every(CREATURE, {"named": "Feral Shadow"})}}, {"sacrifice": {"what": every(CREATURE, {"named": "Breathstealer"})}},
                                                "sacrifice_this"], {"search": {"what": {"named": "Spirit of the Night"}, "to": "battlefield"}})]},
    "Lairwatch Giant": {"75b391": [when({"blocks": "this"}, modify("this", {"add_keyword": "first_strike"}), **{"while": {"at_least": [{"count": {"blocked_by": "this"}}, 2]}})]},
    "Puppet Master": {"3ddc24": [when({"dies": "host"}, {"return_to_hand": "that"}, {"if": {"is": "done", "then": [{"pay": {"cost": "{U}{U}{U}", "then": [{"return_to_hand": "this"}]}}]}})]},
    "Aether Burst": {"4cd3eb": body({"return_to_hand": FIRST}, targets=[permanent(CREATURE, min=0, max={"plus": [1, {"count_sel": cards("graveyard", {"named": "Aether Burst"}, "each_player")}]})])},
    "Veteran's Voice": {"26e1e6": [activated([{"tap_others": {"what": {"has_attached": "this"}}}], modify(FIRST, {"add_pt": [2, 1]}), targets=[permanent(CREATURE, {"not": {"is": "host"}})], **{
        "if": {"matches": ["host", {"not": "tapped"}]}})]},
    "Shapeshifter": {"ca8932": [{"as_enters": [{"choose": {"what": {"number": [0, 7]}}}]}], "19a04e": [when(UPKEEP, {"may": {"do": [{"choose": {"what": {"number": [0, 7]}}}]}})],
                     "af6383": [static("this", {"define_pt": ["chosen_number", {"plus": [7, {"times": [-1, "chosen_number"]}]}]})]},
    "Dead Ringers": {"c5f7f1": body({"if": {"is": {"not": as_colors(lambda c: {"all": [
        {"at_least": [{"count_sel": {"among": {"those": FIRST, "what": {"color": c}}}}, 1]}, {"at_least": [{"count_sel": {"among": {"those": FIRST, "what": {"not": {"color": c}}}}}, 1]}]})},
        "then": [modify(FIRST, NO_REGENERATION), {"destroy": FIRST}]}}, targets=[permanent(CREATURE, {"not": {"color": "B"}}, min=2, max=2)])},
    "Consuming Ferocity": {
        "440c5b": [{"card": {"enchant": every(CREATURE, {"not": {"subtype": "Wall"}})}}],
        "890432": [when(UPKEEP, {"put_counters": {"on": "host", "kind": "+1/+0"}}, {"if": {"is": {"at_least": [{"counters_on": {"on": "host", "kind": "+1/+0"}}, 3]}, "then": [
            {"damage": {"amount": {"power_of": "host"}, "to": HOSTS_PLAYER, "from": "host"}}, modify("host", NO_REGENERATION), {"destroy": "host"}]}})]},
    "Bifurcate": {"ff8b5f": body({"search": {"what": every(PERMANENT_CARD, {"shares": {"what": "name", "with": FIRST}}), "to": "battlefield"}}, targets=[permanent(CREATURE, {"not": "token"})])},
    "Inventive Wingsmith": {"9a47a4": [when(END_STEP, {"put_counters": {"on": "this", "kind": "flying"}}, **{"if": {"all": [
        {"not": did({"casts_spell": {"who": "you", "what": {"cast_from": ["hand"]}}})}, {"matches": ["this", {"not": {"has_counter": "flying"}}]}]}})]},
    "Ouphe Vandals": {"414efe": [activated([{"mana": "{G}"}, "sacrifice_this"], {"counter": FIRST}, {"destroy": "last"}, targets=[target({"ability": every("activated_ability", ARTIFACT)})])]},
    "Goblin Brawler": {"7b9c88": [static("this", {"cant_be_attached": {"subtype": "Equipment"}})]},
    "Consecrate Land": {"59a647": [static("host", {"add_keyword": "indestructible"}, {"cant_be_attached": every({"subtype": "Aura"}, "other")})]},
    "Anti-Magic Aura": {"ba65f7": [static("host", {"cant_be_target_of": {"only": "spells"}}, {"cant_be_attached": every({"subtype": "Aura"}, "other")})]},
    "Gurzigost": {"d90807": [when(UPKEEP, {"pay": {"cost": [{"put": {"what": "any", "count": 2, "from": "graveyard", "to": "library", "bottom": True}}], "else": [{"sacrifice_objects": "this"}]}})],
                  "f9e56e": [activated([{"mana": "{G}{G}"}, {"discard": {}}], {"may": {"do": [modify("this", {"rule": "as_though_unblocked"})]}})]},
    "Feint": {"5d795a": body({"tap": {"each": every(CREATURE, {"blocks": FIRST})}}, *({"change_damage": {"how": {"from": f, "combat": True, "prevent": "that_much"}}} for f in (
        {"is": FIRST}, {"blocks": FIRST})), targets=[permanent(CREATURE, "attacking")])},
    "Civilized Scholar": {"8df881": [activated(["tap"], {"draw": {}}, {"discard": {}}, {"if": {"is": {"matches": ["last", CREATURE]}, "then": [{"untap": "this"}, {"transform": "this"}]}})]},
    "Homicidal Brute": {"c0acba": [when(END_STEP, {"tap": "this"}, {"transform": "this"}, **{"if": {"not": did({"attacks": "this"})}})]},
    "Riptide Mangler": {"051284": [activated([{"mana": "{1}{U}"}], become("this", {"power_of": FIRST}, None, until="forever"), targets=[permanent(CREATURE)])]},
    "Ichneumon Druid": {"be4b6c": [when({"casts_spell": {"who": "opponent", "what": every({"type": "instant"}, {"not": {"first_each_turn": {"type": "instant"}}})}},
                                  {"damage": {"amount": 4, "to": "that_player"}})]},
    "Hand to Hand": {"23f4ef": [rules({"cant_cast": {"what": {"type": "instant"}}}, {"cant_activate": {"cards": True}}, who="each_player", **{"if": {"during": IN_COMBAT}})]},
    "Psychic Purge": {"983832": [when({"caused": {"by": "opponent", "event": {"discards_one": {"what": "this"}}}}, {"lose_life": {"who": "that_player", "amount": 5}}, **{"from": "graveyard"})],
                      "48de39": body({"damage": {"amount": 1, "to": FIRST}}, targets=[target("any_target")])},
    "Desecrator Hag": {"667d27": [when({"enters": "this"}, {"pick": {"from": FALLEN_CREATURES, "what": {"power_at_least": {"greatest": {"of": FALLEN_CREATURES, "what": "power"}}}}},
                                 {"return_to_hand": "picked"})]},
    "Rune Snag": {"05e17a": body({"pay": {"who": {"controller_of": FIRST}, "cost": "{2}", "times": {"plus": [1, {"count_sel": cards("graveyard", {"named": "Rune Snag"}, "each_player")}]},
                                    "else": [{"counter": FIRST}]}}, targets=[target({"spell": "any"})])},
    "Structural Collapse": {"069233": body({"sacrifice": {"who": FIRST, "what": ARTIFACT}}, {"sacrifice": {"who": FIRST, "what": LAND}}, {"damage": {"amount": 2, "to": FIRST}},
                                     targets=[target({"player": "any"})])},
    "Retribution": {"38d2e8": body({"pick": {"chosen_by": {"controller_of": FIRST}, "from": FIRST}}, {"controller_sacrifices": "picked"}, {"put_counters": {"on": "rest", "kind": "-1/-1"}},
                             targets=[permanent(CREATURE, THEIRS, min=2, max=2, limit={"same": "controller"})])},
    "Telekinesis": {"4e2df2": body({"tap": FIRST}, {"change_damage": {"how": {"from": {"is": FIRST}, "combat": True, "prevent": "that_much"}}},
                             {"stays_tapped_for": {"what": FIRST, "times": 2}}, targets=[permanent(CREATURE)])},
    "Frankenstein's Monster": {"f5fe63": [{"as_enters": [{"if": {"is": {"at_least": [{"count_sel": FALLEN_CREATURES}, "x"]}, "then": [
        {"pick": {"from": FALLEN_CREATURES, "count": "x"}}, {"exile": "picked"}, {"repeat": {"times": "x", "do": [{"choose": {"what": {"word": ["+2/+0", "+1/+1", "+0/+2"]}}}, *(
            {"if": {"is": {"chose": k}, "then": [{"enter": {"counters": [[k, 1]]}}]}} for k in ("+2/+0", "+1/+1", "+0/+2"))]}}],
        "else": [{"enter": {"instead": "graveyard"}}]}}]}]},
    "Flash": {"4e3e9e": body({"pick": {"from": cards("hand", CREATURE), "up_to": True}}, {"put_onto_battlefield": {"what": "picked"}}, {"if": {"is": "done", "then": [
        {"pay": {"cost": [{"its_mana": {"of": "last", "less": "{2}"}}], "else": [{"sacrifice_objects": "last"}]}}]}})},
    "Tariff": {"95ae1e": body({"for_each": {"of": "each_player", "do": [
        {"pick": {"who": "that_player", "from": {"each": every(CREATURE, {"controlled_by": "that_player"})}, "what": {"mana_value_at_least": {"greatest": {
            "of": {"each": every(CREATURE, {"controlled_by": "that_player"})}, "what": "mana_value"}}}}},
        {"pay": {"who": "that_player", "cost": [{"its_mana": {"of": "picked"}}], "else": [modify("picked", {"mark": "unpaid"}, until="forever")]}}]}},
        {"controller_sacrifices": {"each": {"marked": "unpaid"}}}, {"unmark": {"what": {"each": {"marked": "unpaid"}}, "word": "unpaid"}})},
    # Everybody decides first, then the damage is dealt at once (rule 101.4).
    "Lim-D\u00fbl's Hex": {"d4d58a": [when(UPKEEP, {"pay": {"who": "each_player", "cost": [{"one_of": ["{B}", "{3}"]}], "else": [{"damage": {"amount": 1, "to": "that_player"}}]}})]},
    "Ice Cave": {"50972c": [when({"casts_spell": {"who": "any"}}, {"pay": {"who": {"except": ["each_player", "that_player"]}, "cost": [{"its_mana": {"of": "that"}}]}},
                           {"if": {"is": SOMEBODY, "then": [{"counter": "that"}]}})]},
    "Merseine": {"8fd46b": [activated([{"its_mana": {"of": "host"}}], {"remove_counters": {"from": "this", "kind": "net"}}, by={"controller_of": "host"})]},
    "Goblin Test Pilot": {"a3184d": [activated(["tap"], {"damage": {"amount": 2, "to": FIRST}}, targets=[target("any_target", random=True)])]},
    "Knight Rampager": {"f90b66": [when({"dies": "this"}, {"damage": {"amount": 4, "to": FIRST}}, targets=[target({"player": "opponent"}, random=True)])]},
    "Witch Hunt": {"cabef1": [when(END_STEP, {"give_control": {"what": "this", "to": FIRST}}, targets=[target({"player": "opponent"}, random=True)])]},
    "Shape Stealer": {"906d19": [when(meets("this"), become("this", {"power_of": "that"}, {"toughness_of": "that"}))]},
    "Sentinel": {"e5b2fa": [activated([{"mana": "{0}"}], become("this", None, {"plus": [1, {"power_of": FIRST}]}, until="forever"), targets=[permanent(FACING_THIS)])]},
    "Mirkwood Meditator": {"9c5980": [when({"enters": every(LAND, YOURS)}, {"may": {"do": [become("this", 4, 2)]}})]},
    "Exuberant Wolfbear": {"b3d9ef": [when({"attacks": "this"}, {"may": {"do": [become(FIRST, {"power_of": "this"}, {"toughness_of": "this"})]}}, targets=[permanent({"subtype": "Human"}, YOURS)])]},
    "Unruly Krasis": {"7b39ff": [when({"attacks": "this"}, {"may": {"do": [become(FIRST, {"power_of": "this"}, {"power_of": "this"})]}}, targets=[permanent(CREATURE, YOURS, "other")])]},
    "Master of Winds": {"c05f99": [when({"casts_spell": {"who": "you", "what": {"any_of": [{"type": "instant"}, {"type": "sorcery"}, {"subtype": "Wizard"}]}}}, {"may": {"do": one_of(
        ("4/1", {"set_pt": [4, 1]}), ("1/4", {"set_pt": [1, 4]}))}})]},
    "Galion, Elvenking's Butler": {"6098c1": [when({"attacks": "this"}, become(FIRST, {"power_of": "this"}, {"toughness_of": "this"}), targets=[permanent(CREATURE, YOURS, "other", min=0)])]},
    "Moon Girl and Devil Dinosaur": {"a9ab18": [when({"draws": "you"}, modify("this", {"set_pt": [6, 6]}, {"add_keyword": "trample"}), nth=2)]},
    "Tidal Flats": {"50d577": [activated([{"mana": "{U}{U}"}], {"for_each": {"of": {"each": every(CREATURE, "attacking", {"not": {"keyword": "flying"}})}, "do": [
        {"pay": {"who": {"controller_of": "that"}, "cost": "{1}", "else": [modify({"each": every(CREATURE, YOURS, {"blocks": "that"})}, {"add_keyword": "first_strike"})]}}]}})]},
    "Pure Intentions": {
        "7b16d6": body({"later": {"when": {"caused": {"by": "opponent", "event": {"discards_one": {"what": "any"}}}}, "every": True, "until": "end_of_turn", "do": [{"return_to_hand": "that"}]}}),
        "0083e4": [when({"caused": {"by": "opponent", "event": {"discards_one": {"what": "this"}}}}, {"later": {"when": EACH_END_STEP, "do": [{"return_to_hand": "this"}]}}, **{"from": "graveyard"})]},
    "Happy Hogan, Bodyguard": {"f97119": [when({"enters": "this"}, {"choose": {"who": {"owner_of": FIRST}, "what": {"word": ["second from the top", "bottom"]}}},
        {"if": {"is": {"chose": "bottom"}, "then": [{"put_on_library": {"what": FIRST, "bottom": True}}], "else": [{"put_on_library": {"what": FIRST, "under": 1}}]}}, targets=[permanent(CREATURE, THEIRS)])]},
    "Guiding Spirit": {"8db139": [activated(["tap"], {"if": {"is": {"matches": [{"top_of_graveyard": {"who": FIRST}}, CREATURE]}, "then": [
        {"put_on_library": {"what": {"top_of_graveyard": {"who": FIRST}}}}]}}, targets=[target({"player": "any"})])]},
    "Goatnapper": {"ed7c10": [when({"enters": "this"}, {"untap": FIRST}, modify(FIRST, "gain_control", {"add_keyword": "haste"}), targets=[permanent({"subtype": "Goat"})])]},
    "Thraben Exorcism": {"431b40": body({"exile": FIRST}, targets=[permanent({"any_of": [{"subtype": "Spirit"}, every(CREATURE, {"has_keyword": "disturb"}), ENCHANTMENT]})])},
    "Absolving Lammasu": {
        "4b548e": [when({"enters": "this"}, {"unmark": {"what": {"each": every(CREATURE, {"marked": "suspected"})}, "word": "suspected"}})],
        "8fdba2": [when({"dies": "this"}, {"gain_life": {"amount": 3}}, modify(FIRST, *SUSPECTED, until="forever"), targets=[permanent(CREATURE, THEIRS, min=0)])]},
    "Hail Storm": {"6a74b3": body({"damage": {"amount": 2, "to": {"each": every(CREATURE, "attacking")}}}, {"damage": {"amount": 1, "to": {"together": ["you", {"each": every(CREATURE, YOURS)}]}}})},
    "Keldon Battlewagon": {"ff0b79": [activated([{"tap_others": {"what": CREATURE}}], modify("this", {"add_pt": [{"power_of": "paid"}, 0]}))]},
    "Impelled Giant": {"9dec5c": [activated([{"tap_others": {"what": every(CREATURE, {"color": "R"}, "other")}}], modify("this", {"add_pt": [{"power_of": "paid"}, 0]}))]},
    "Wooden Stake": {"ed3fc5": [when(meets("host", {"subtype": "Vampire"}), modify("that", NO_REGENERATION), {"destroy": "that"})]},
    "Guard Dogs": {"4176b3": [activated([{"mana": "{2}{W}"}, "tap"], {"pick": {"from": MINE}}, {"if": {"is": {"matches": [FIRST, {"shares": {"what": "color", "with": "picked"}}]}, "then": [
        {"change_damage": {"how": {"from": {"is": FIRST}, "combat": True, "prevent": "that_much"}}}]}}, targets=[permanent(CREATURE)])]},
    "Scrying Glass": {"b0f96a": [activated([{"mana": "{3}"}, "tap"], {"choose": {"what": {"number": [1, 60]}}}, {"choose": {"what": "color"}}, {"reveal": cards("hand", who=FIRST)},
        {"if": {"is": {"all": equal({"count_sel": cards("hand", {"chosen": "color"}, FIRST)}, "chosen_number")}, "then": [{"draw": {}}]}}, targets=[target({"player": "opponent"})])]},
    "Riptide Chronologist": {"c1f7cf": [activated([{"mana": "{U}"}, "sacrifice_this"], {"choose": {"what": "creature_type"}}, {"untap": {"each": every(CREATURE, {"chosen": "creature_type"})}})]},
    "Hoshi Sato, Exolinguist": {"3bdb9f": [when({"enters": "this"}, {"pick": {"from": top({"kinds": {"of": {"each": every(CREATURE, YOURS, {"not": {"subtype": "Borg"}})}, "what": "creature_type"}})}},
        {"return_to_hand": "last"}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}})]},
    "Tephraderm": {
        "1c5f05": [when({"is_dealt": {"what": "this", "by": CREATURE, "source": True}}, {"damage": {"amount": "that_much", "to": "that"}})],
        "64e764": [when({"is_dealt": {"what": "this", "by": {"in_zone": "stack"}, "source": True}}, {"damage": {"amount": "that_much", "to": {"controller_of": "that"}}})]},
    "Sphinx's Herald": {"53f5fc": herald("Sphinx Sovereign", "W", "U", "B")},
    "Demon's Herald": {"e3831f": herald("Prince of Thralls", "U", "B", "R")},
    "Dragon's Herald": {"968433": herald("Hellkite Overlord", "B", "R", "G")},
    "Halfdane": {"f35616": [when(UPKEEP, become("this", {"power_of": FIRST}, {"toughness_of": FIRST}, until="end_of_your_next_upkeep"), targets=[permanent(CREATURE, "other")])]},
    "Planeswalker's Favor": {"00d698": [activated([{"mana": "{3}{G}"}], {"pick": {"from": cards("hand", who=FIRST), "random": True}}, {"reveal": "picked"},
        modify(SECOND, {"add_pt": [{"mana_value_of": "picked"}, {"mana_value_of": "picked"}]}), targets=[target({"player": "opponent"}), permanent(CREATURE)])]},
    "Bazaar of Wonders": {"0dec5c": [when({"casts_spell": {"who": "any"}}, {"if": {"is": {"any_of": [
        {"at_least": [{"count_sel": cards("graveyard", {"shares": {"what": "name", "with": "that"}}, "each_player")}, 1]},
        {"at_least": [{"count": every({"not": "token"}, {"shares": {"what": "name", "with": "that"}})}, 1]}]}, "then": [{"counter": "that"}]}})]},
    "Icy Prison": {
        "833652": [when({"enters": "this"}, {"exile": FIRST}, targets=[permanent(CREATURE)])],
        "d9c819": [when(UPKEEP, *any_player("{3}", otherwise=[{"sacrifice_objects": "this"}]))],
        "e811f7": [when({"leaves": "this"}, {"put_onto_battlefield": {"what": WITH_THIS}})]},
    "Mist Dragon": {
        "cd9fc7": [activated([{"mana": "{0}"}], modify("this", {"add_keyword": "flying"}, until="forever"))],
        "8c94c2": [activated([{"mana": "{0}"}], modify("this", {"remove_keyword": "flying"}, until="forever"))]},
    "Tek": {"bc23f9": [static("this", g, **{"if": have(every(LAND, {"subtype": s}))}) for s, g in (
        ("Plains", {"add_pt": [0, 2]}), ("Island", {"add_keyword": "flying"}), ("Swamp", {"add_pt": [2, 0]}), ("Mountain", {"add_keyword": "first_strike"}), ("Forest", {"add_keyword": "trample"}))]},
    "Gravebane Zombie": {"e8ce03": [{"instead_of_graveyard": {"what": "this", "to": "library", "dying": True, "at": "top"}}]},
    "Nissa's Chosen": {"ec8457": [{"instead_of_graveyard": {"what": "this", "to": "library", "dying": True, "at": "bottom"}}]},
    "Mind Extraction": {"f8090b": body({"reveal": cards("hand", who=FIRST)}, {"discard_cards": cards("hand", {"shares": {"what": "color", "with": "paid"}}, FIRST)}, targets=[target({"player": "any"})])},
    "Arcum's Sleigh": {"1cc655": [activated([{"mana": "{2}"}, "tap"], modify(FIRST, {"add_keyword": "vigilance"}), targets=[permanent(CREATURE)], **{"if": {"all": [{"during": IN_COMBAT}, {"any_player": [
        "each_player", {"all": [{"not": {"turn_of": "that_player"}}, {"at_least": [{"count": every(LAND, SNOW, {"controlled_by": "that_player"})}, 1]}]}]}]}})]},
    "Tahngarth's Glare": {"6ff235": body({"put_on_library": {"what": top(3, FIRST), "ordered": True}}, {"put_on_library": {"what": top(3), "by": FIRST}}, targets=[target({"player": "opponent"})])},
    "Wicked Guardian": {"5e557f": [when({"enters": "this"}, {"if": {"is": have(every(CREATURE, "other")), "then": [{"may": {"do": [
        {"pick": {"from": {"each": OTHER_CREATURE}}}, {"damage": {"amount": 2, "to": "picked"}}, {"draw": {}}]}}]}})]},
    "Hustle": {"4d8665": body(modify(FIRST, {"rule": "must_attack"}, {"rule": "must_block"}), targets=[permanent(CREATURE)])},
    "Bustle": {"9422aa": body(modify({"each": every(CREATURE, YOURS)}, {"add_pt": [2, 2]}, {"add_keyword": "trample"}), {"pick": {"from": {"each": every(CREATURE, YOURS, "face_down")}, "up_to": True}}, {"turn_face_up": "picked"})},
    "Forgotten Lore": {"2c6548": body({"pick": {"who": FIRST, "from": cards("graveyard", {"not": "noted"})}}, {"note_objects": "picked"}, {"if": {"is": {"at_least": [{"count_sel": cards("graveyard", {"not": "noted"})}, 1]}, "then": [
        {"pay": {"cost": "{G}", "then": ["again"]}}]}}, {"return_to_hand": "picked"}, targets=[target({"player": "opponent"})])},
    "Psychic Theft": {"ea5384": body({"reveal": cards("hand", who=FIRST)}, {"pick": {"from": cards("hand", INSTANT_OR_SORCERY, FIRST)}}, {"exile": "picked"}, {"may_play": {"what": "last", "until": "forever", "only_cast": True}},
        {"later": {"when": EACH_END_STEP, "do": [{"return_to_hand": "last"}]}}, targets=[target({"player": "any"})])},
    "Flaming Gambit": {"b2fe73": body({"if": {"is": {"at_least": [{"count": every(CREATURE, {"controlled_by": {"controller_of": FIRST}})}, 1]}, "then": [{"may": {"who": {"controller_of": FIRST}, "do": [
        {"pick": {"who": {"controller_of": FIRST}, "from": {"each": every(CREATURE, {"controlled_by": {"controller_of": FIRST}})}}}, {"damage": {"amount": "x", "to": "picked"}}],
        "otherwise": [{"damage": {"amount": "x", "to": FIRST}}]}}], "else": [{"damage": {"amount": "x", "to": FIRST}}]}}, targets=[target({"any_of": [{"player": "any"}, {"permanent": {"type": "planeswalker"}}]})])},
    "Deep Spawn": {
        "a5415f": [when(UPKEEP, {"pay": {"cost": [{"mill": 2}], "else": [{"sacrifice_objects": "this"}]}})],
        "c86fd9": [activated([{"mana": "{U}"}], modify("this", {"add_keyword": "shroud"}), {"stays_tapped": "this"}, {"tap": "this"})]},
    "Soldevi Sage": {"e58d60": [activated(["tap", {"sacrifice": {"what": LAND, "count": 2}}], {"draw": {"count": 3}}, {"pick": {"from": {"among": {"those": "last", "what": {"in_zone": "hand"}}}}}, {"discard_cards": "picked"})]},
    "Snow Hound": {"4f43d2": [activated([{"mana": "{1}"}, "tap"], {"return_to_hand": {"together": ["this", FIRST]}}, targets=[permanent(CREATURE, YOURS, {"any_of": [{"color": "G"}, {"color": "U"}]})])]},
    "Shifty Doppelganger": {"42b439": [activated([{"mana": "{3}{U}"}, "exile_this"], {"pick": {"from": cards("hand", CREATURE), "up_to": True}}, {"put_onto_battlefield": {"what": "picked"}}, {"if": {"is": "done", "then": [
        modify("last", {"add_keyword": "haste"}), {"later": {"when": EACH_END_STEP, "do": [{"sacrifice_objects": "last"}, {"if": {"is": "done", "then": [{"put_onto_battlefield": {"what": "this", "yours": True}}]}}]}}]}})]},
    "Guerrilla Tactics": {"97283d": [when({"caused": {"by": "opponent", "event": {"discards_one": {"what": "this"}}}}, {"damage": {"amount": 4, "to": FIRST}}, targets=[target("any_target")], **{"from": "graveyard"})]},
    "Scarwood Bandits": {"160cf6": [activated([{"mana": "{2}{G}"}, "tap"], {"pay": {"who": "each_opponent", "cost": "{2}"}}, {"if": {"is": {"not": SOMEBODY}, "then": [
        modify(FIRST, "gain_control", until={"while_this": "any"})]}}, targets=[permanent(ARTIFACT)])]},
    "Misfortune": {"9c5378": body({"choose": {"what": {"player": "each_opponent"}}}, {"choose": {"who": "chosen_player", "what": {"word": ["counters and life for you", "-1/-1 counters and damage for me"]}}},
        {"if": {"is": {"chose": "counters and life for you"}, "then": [{"put_counters": {"on": {"each": every(CREATURE, YOURS)}, "kind": "+1/+1"}}, {"gain_life": {"amount": 4}}],
                "else": [{"put_counters": {"on": {"each": every(CREATURE, {"controlled_by": "chosen_player"})}, "kind": "-1/-1"}}, {"damage": {"amount": 4, "to": "chosen_player"}}]}})},
    "Form of the Dinosaur": {"cc64f9": [when(UPKEEP, {"damage": {"amount": 15, "to": FIRST}}, {"damage": {"amount": {"power_of": FIRST}, "to": "you", "from": FIRST}}, targets=[permanent(CREATURE, THEIRS)])]},
    "Bloodfire Enforcers": {"dd5944": [static("this", {"add_keyword": "first_strike"}, {"add_keyword": "trample"}, **{"if": {"all": [{"at_least": [{"count_sel": cards("graveyard", {"type": t})}, 1]} for t in ("instant", "sorcery")]}})]},
    "Gargantuan Gorilla": {
        "44b2bb": [when(UPKEEP, {"pay": {"cost": [{"sacrifice": {"what": {"subtype": "Forest"}}}], "then": [{"if": {"is": {"matches": ["paid", SNOW]}, "then": [modify("this", {"add_keyword": "trample"})]}}],
                                     "else": [{"sacrifice_objects": "this"}, {"damage": {"amount": 7, "to": "you"}}]}})],
        "5d451d": [activated(["tap"], {"damage": {"amount": {"power_of": "this"}, "to": FIRST}}, {"damage": {"amount": {"power_of": FIRST}, "to": "this", "from": FIRST}}, targets=[permanent(CREATURE, "other")])]},
    "Lightning Surge": {
        "67957e": body({"if": {"is": THRESHOLD, "then": [{"damage": {"amount": 6, "to": FIRST, "for_sure": True}}], "else": [{"damage": {"amount": 4, "to": FIRST}}]}}, targets=[target("any_target")]),
        "a94469": []},
    "Thought Dissector": {"3b043f": [activated([{"mana": "{X}"}, "tap"], {"dig_until": {"who": FIRST, "until": ARTIFACT, "at_most": "x"}}, {"if": {"is": {"at_least": [{"count_sel": "last"}, 1]}, "then": [
        {"put_onto_battlefield": {"what": "last", "yours": True}}, {"sacrifice_objects": "this"}]}}, {"put_into_graveyard": "rest"}, targets=[target({"player": "opponent"})])]},
    "Blademane Baku": {"2a5658": [activated([{"mana": "{1}"}, {"remove_counters": {"kind": "ki", "count": "x"}}], modify("this", {"add_pt": [{"times": [2, "x"]}, 0]}))]},
    "Tornado": {"0746ad": [activated([{"mana": "{2}{G}"}, {"pay_life": {"times": [3, {"counters_on": {"on": "this", "kind": "velocity"}}]}}], {"destroy": FIRST}, {"put_counters": {"on": "this", "kind": "velocity"}}, targets=[permanent("any")], once_per_turn=True)]},
    "Ydwen Efreet": {"26e8ba": [when({"blocks": "this"}, {"flip_coins": {"lose": [{"stop_blocking": "this"}, modify("this", {"rule": "cant_block"})]}})]},
    "False Orders": {"49f8f1": body({"stop_blocking": FIRST}, {"may": {"do": [{"pick": {"from": {"each": every(CREATURE, "attacking")}}}, {"blocks_now": {"what": FIRST, "whom": "picked"}}]}},
        targets=[permanent(CREATURE, {"not": {"controlled_by": ACTIVE}})])},
    "Balduvian Warlord": {"b27b44": [activated(["tap"], {"stop_blocking": FIRST}, {"pick": {"from": {"each": every(CREATURE, "attacking")}}}, {"blocks_now": {"what": FIRST, "whom": "picked"}},
        targets=[permanent(CREATURE, "blocking")], **{"if": {"during": ["declare_blockers"]}})]},
    "Tourach's Chant": {"c6666c": [when({"enters": {"subtype": "Forest"}}, {"if": {"is": {"at_least": [{"count": every(CREATURE, {"controlled_by": {"controller_of": "that"}})}, 1]}, "then": [
        {"may": {"who": {"controller_of": "that"}, "do": [{"pick": {"who": {"controller_of": "that"}, "from": {"each": every(CREATURE, {"controlled_by": {"controller_of": "that"}})}}}, {"put_counters": {"on": "picked", "kind": "-1/-1"}}],
                 "otherwise": [{"damage": {"amount": 3, "to": {"controller_of": "that"}}}]}}], "else": [{"damage": {"amount": 3, "to": {"controller_of": "that"}}}]}})]},
    "Barrin's Spite": {"f67647": body({"pick": {"chosen_by": {"controller_of": FIRST}, "from": FIRST}}, {"controller_sacrifices": "picked"}, {"return_to_hand": "rest"},
        targets=[permanent(CREATURE, min=2, max=2, limit={"same": "controller"})])},
    "Gideon's Defeat": {"9ad99e": body({"if": {"is": {"matches": [FIRST, every({"type": "planeswalker"}, {"subtype": "Gideon"})]}, "then": [{"exile": FIRST}, {"gain_life": {"amount": 5}}], "else": [{"exile": FIRST}]}},
        targets=[permanent(CREATURE, {"color": "W"}, {"any_of": ["attacking", "blocking"]})])},
    "Delif's Cube": {"06347d": [activated([{"mana": "{2}"}, "tap"], {"later": {"when": {"unblocked": {"is": FIRST}}, "until": "end_of_turn", "do": [
        modify("that", {"rule": "no_combat_damage"}), {"put_counters": {"on": "this", "kind": "cube"}}]}}, targets=[permanent(CREATURE, YOURS)])]},
    "Scalpelexis": {"72e97c": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"exile": top(4, "that_player")}, {"if": {"is": {"at_least": [{"alike": {"of": "last", "what": "name"}}, 2]}, "then": ["again"]}})]},
    "Arcum's Weathervane": {
        "2d5376": [activated([{"mana": "{2}"}, "tap"], modify(FIRST, {"remove_supertype": "snow"}, until="forever"), targets=[permanent(LAND, SNOW)])],
        "115dbf": [activated([{"mana": "{2}"}, "tap"], modify(FIRST, {"add_supertype": "snow"}, until="forever"), targets=[permanent(BASIC_LAND, {"not": SNOW})])]},
    "Skeletonize": {"f1bf2e": body({"damage": {"amount": 3, "to": FIRST}}, {"later": {"when": {"dies": every(CREATURE, {"is": "damaged"})}, "until": "end_of_turn", "do": [
        {"create_token": {"token": "1/1 black Skeleton creature token", "except": [{"add_ability": activated([{"mana": "{B}"}], {"regenerate": "this"})}]}}]}}, targets=[permanent(CREATURE)])},
    "Search for Survivors": {"e18d32": body({"pick": {"from": cards("graveyard"), "random": True}}, {"if": {"is": {"matches": ["picked", CREATURE]}, "then": [{"put_onto_battlefield": {"what": "picked"}}], "else": [{"exile": "picked"}]}})},
    "Order of the Alabaster Host": {"078f3a": [when({"blocked_by": {"who": "this", "by": CREATURE}}, modify("that", {"add_pt": [-1, -1]}))]},
    "Drake Familiar": {"2d3360": [when({"enters": "this"}, {"pick": {"from": {"each": ENCHANTMENT}, "up_to": True}}, {"return_to_hand": "picked"}, {"if": {"is": {"not": "done"}, "then": [{"sacrifice_objects": "this"}]}})]},
    "Graceful Antelope": {"86b6d2": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"may": {"do": [modify(FIRST, {"set_land_types": ["Plains"]}, until={"while_this": "any"})]}}, targets=[permanent(LAND)])]},
    "Essence Filter": {"63f405": body(*[{"choose": {"what": {"word": ["all enchantments", "all nonwhite enchantments"]}}}, {"if": {"is": {"chose": "all enchantments"}, "then": [{"destroy": {"each": ENCHANTMENT}}],
        "else": [{"destroy": {"each": every(ENCHANTMENT, {"not": {"color": "W"}})}}]}}])},
    "Sirocco": {"dd3d0a": body({"reveal": cards("hand", who=FIRST)}, {"for_each": {"of": cards("hand", every({"color": "U"}, {"type": "instant"}), FIRST), "do": [
        {"pay": {"who": FIRST, "cost": [{"pay_life": 4}], "else": [{"discard_cards": "that"}]}}]}}, targets=[target({"player": "any"})])},
    "Waylay": {"148aa2": body({"create_token": {"token": "2/2 white Knight creature token", "count": 3}}, {"later": {"when": {"step_begins": {"step": "cleanup", "whose": "any"}}, "do": [{"exile": "last"}]}})},
    "Hooded Horror": {"1d2cc9": [static("this", {"rule": "cant_be_blocked"}, **{"if": {"all": [{"matches": ["this", "attacking"]}, {"at_least": [{"count": every(CREATURE, {"controlled_by": DEFENDERS})}, {"highest": {
        "among": "each_player", "value": {"count": every(CREATURE, {"controlled_by": "that_player"})}}}]}]}})]},
    "Mirror Golem": {"3a7508": [static("this", {"add_keyword": {"protection": {"shares": {"what": "card_type", "with": WITH_THIS}}}})]},
    "Glass Asp": {"c317bf": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, bites(2, "{2}"))]},
    "Nafs Asp": {"7d5c2b": [when({"deals_damage": {"source": "this", "to": "player"}}, bites(1, "{1}"))]},
    "Sabertooth Cobra": {"c098f4": [when({"deals_damage": {"source": "this", "to": "player"}}, {"poison": {"who": "that_player"}}, {"later": {"when": {"step_begins": {"step": "upkeep", "whose": "any"}}, "if": {"turn_of": "that_player"}, "do": [
        {"poison": {"who": "that_player"}}], "unless": {"who": "that_player", "cost": "{2}"}}})]},
    "Quenchable Fire": {"e4c04b": body({"damage": {"amount": 3, "to": FIRST}}, {"later": {"when": UPKEEP, "do": [{"damage": {"amount": 3, "to": FIRST}}], "unless": {"who": {"controller_of": FIRST}, "cost": "{U}"}}},
        targets=[target({"any_of": [{"player": "any"}, {"permanent": {"type": "planeswalker"}}]})])},
    "Rock Hydra": {"da7284": [{"change_damage": {"to": {"permanents": "this"}, "if": {"at_least": [{"counters_on": {"on": "this", "kind": "+1/+1"}}, 1]}, "prevent": {"counters_on": {"on": "this", "kind": "+1/+1"}},
        "then": [{"remove_counters": {"from": "this", "kind": "+1/+1", "count": "that_much"}}], "anyway": True}}]},
    "Dermoplasm": {"b3ca67": [when({"turned_face_up": "this"}, {"pick": {"from": cards("hand", every(CREATURE, {"any_of": [{"has_keyword": "morph"}, {"has_keyword": "megamorph"}]})), "up_to": True}},
        {"put_onto_battlefield": {"what": "picked"}}, {"if": {"is": "done", "then": [{"return_to_hand": "this"}]}})]},
    "Sengir Nosferatu": {"dabe66": [activated([{"mana": "{1}{B}"}, "exile_this"], {"create_token": {"token": "1/2 black Bat creature token with flying", "except": [{"add_ability": activated([{"mana": "{1}{B}"}, "sacrifice_this"],
        {"pick": {"from": cards("exile", {"named": "Sengir Nosferatu"}, "each_player")}}, {"put_onto_battlefield": {"what": "picked"}})}]}})]},
    "All Good Things...": {
        "a34095": [when({"chapter": [1, 2, 3]}, {"draw": {"count": 2}}, {"pick": {"from": cards("hand")}}, {"exile": "picked"})],
        "d370f5": [when({"chapter": [4]}, {"if": {"is": {"at_least": [{"alike": {"of": WITH_THIS, "what": "card_type"}}, {"count_sel": WITH_THIS}]}, "then": [{"gain_life": {"amount": 10}}]}})]},
    "Phyrexian Grimoire": {"04f73e": [activated([{"mana": "{4}"}, "tap"], {"pick": {"who": FIRST, "from": {"top_of_graveyard": {"count": 2}}}}, {"exile": "picked"}, {"return_to_hand": "rest"}, targets=[target({"player": "opponent"})])]},
    "Soldevi Digger": {"4b40d7": [activated([{"mana": "{2}"}], {"put_on_library": {"what": {"top_of_graveyard": {}}, "bottom": True}})]},
    "Mistmoon Griffin": {"b5054d": [when({"dies": "this"}, {"exile": "that"}, {"put_onto_battlefield": {"what": {"top_of_graveyard": {"what": CREATURE}}}})]},
    "Circling Vultures": {
        "fe72bd": [{"keywords": ["discard at any time"]}],
        "f2c7f9": [when(UPKEEP, {"pay": {"cost": [{"exile": {"what": CREATURE, "from": "graveyard", "top": True}}], "else": [{"sacrifice_objects": "this"}]}})]},
    "Leonin Arbiter": {"432c3c": [rules("cant_search", who=heeding("each_player")), rules(pay_to_ignore("{2}"), who="each_player")]},
    "Damping Engine": {"238709": [rules(*DAMPED, who=heeding("each_player", MOST_PERMANENTS)), rules(pay_to_ignore([{"sacrifice": {"what": "any"}}]), who=players(MOST_PERMANENTS))]},
    "Volrath's Curse": {"7e12df": [static("host", {"rule": "cant_attack"}, {"rule": "cant_block"}, {"rule": "cant_activate"}, **{"if": HOST_HEEDS}), rules(pay_to_ignore([{"sacrifice": {"what": "any"}}]), who={"controller_of": "host"})]},
    "Guardian Angel": {"210508": body({"prevent_damage": {"to": FIRST, "amount": "x"}}, {"rules_for": {"rules": [{"may_do": {"cost": "{1}", "do": [{"prevent_damage": {"to": FIRST, "amount": 1}}]}}], "until": "end_of_turn"}}, targets=[target("any_target")])},
    "Imprison": {
        "2f7ce0": [when({"activates": {"who": "any", "of": "host", "not_mana": True, "with_tap": True}}, {"pay": {"cost": "{1}", "then": [{"counter": "that"}], "else": [{"destroy": "this"}]}})],
        "47c4bc": [when({"any_of": [{"attacks": "host"}, {"blocks": "host"}]}, {"pay": {"cost": "{1}", "then": [{"tap": "host"}, {"stop_blocking": "host"}], "else": [{"destroy": "this"}]}})]},
    "Artifact Possession": {"7bc60a": [when({"any_of": [{"becomes_tapped": "host"}, {"activates": {"who": "any", "of": "host", "with_tap": False}}]}, {"damage": {"amount": 2, "to": {"controller_of": "host"}}})]},
    "Haunting Wind": {"553460": [when({"becomes_tapped": ARTIFACT}, {"damage": {"amount": 1, "to": {"controller_of": "that"}}}), when({"activates": {"who": "any", "of": ARTIFACT, "with_tap": False}}, {"damage": {"amount": 1, "to": {"controller_of": "aimed"}}})]},
    "Powerleech": {"8fea5f": [when({"any_of": [{"becomes_tapped": every(ARTIFACT, THEIRS)}, {"activates": {"who": "opponent", "of": ARTIFACT, "with_tap": False}}]}, {"gain_life": {"amount": 1}})]},
    "Channel": {"07a17e": body({"rules_for": {"rules": [{"may_do": {"cost": [{"pay_life": 1}], "do": [{"add_mana": {"mana": ["{C}"]}}]}}], "until": "end_of_turn"}})},
    "Chromatic Armor": {
        "b10b4c": [{"change_damage": {"from": {"chosen": "color"}, "to": {"permanents": "host"}, "prevent": "that_much"}}],
        "75df05": [activated([{"mana": "{0}"}], {"put_counters": {"on": "this", "kind": "sleight"}}, {"choose": {"what": "color"}}, costs=[{"abilities": "any", "by": SLEIGHT}])]},
    "Angel's Herald": {"e2efe1": herald("Empyrial Archangel", "G", "W", "U")},
    "Behemoth's Herald": {"20a22e": herald("Godsire", "R", "G", "W")},
    "Insubordination": {"9378b3": [when(EACH_END_STEP, {"if": {"is": {"not": {"matches": ["host", {"this_turn": {"attacks": "any"}}]}}, "then": [{"damage": {"amount": 2, "to": {"controller_of": "host"}}}]}}, **HOSTS_UPKEEP)]},
    "Rhystic Scrying": {"1823af": body({"draw": {"count": 3}}, *any_player("{2}", {"discard": {"count": 3}}))},
    "Incite": {"a0c7d8": body(modify(FIRST, {"set_colors": ["R"]}, {"rule": "must_attack"}), targets=[permanent(CREATURE)])},
    "Rogue Skycaptain": {"e32cb3": [when(UPKEEP, {"put_counters": {"on": "this", "kind": "wage"}}, {"pay": {"cost": "{2}", "times": {"counters_on": {"on": "this", "kind": "wage"}}, "else": [
        {"remove_all_counters": {"from": "this", "kind": "wage"}}, {"choose": {"what": {"player": "each_opponent"}}}, {"give_control": {"what": "this", "to": "chosen_player"}}]}})]},
    "Linessa, Zephyr Mage": {"13faa8": [activated([{"discard": {"what": {"named": "Linessa, Zephyr Mage"}}}], *(e for kind in (CREATURE, ARTIFACT, ENCHANTMENT, LAND) for e in bounce(kind)), targets=[ANY_PLAYER])]},
    "Combo Attack": {"76dc92": body({"for_each": {"of": FIRST, "do": [{"damage": {"amount": {"power_of": "that"}, "to": SECOND, "from": "that"}}]}}, targets=[permanent(CREATURE, YOURS, min=2, max=2), permanent(CREATURE)])},
    "Pale Moon": {"139a51": body({"rules_for": {"who": "each_player", "rules": [{"change_mana": {"what": every(LAND, {"not": {"supertype": "basic"}}), "into": ["C"]}}], "until": "end_of_turn"}})},
    "Saavik, Stoic Student": {"31bce0": [when({"enters": "this"}, {"damage": {"amount": {"kinds": {"of": {"each": every(CREATURE, YOURS, {"not": {"subtype": "Borg"}})}, "what": "creature_type"}}, "to": FIRST}},
        targets=[permanent(CREATURE, THEIRS, {"any_of": ["attacking", "blocking"]})])]},
    "Serpentine Spike": {"895a80": body(*(e for i in range(3) for e in ({"damage": {"amount": 2 + i, "to": {"target": i}}}, modify({"among": {"those": "damaged", "what": CREATURE}}, {"rule": "exiled_instead_of_dying"}))),
        targets=[permanent(CREATURE), permanent(CREATURE, another=True), permanent(CREATURE, another=True)])},
    "Specter's Shriek": {"8cc336": body({"reveal": hand_of(FIRST)}, {"pick": {"from": hand_of(FIRST, NONLAND), "up_to": True}}, {"exile": "picked"}, {"if": {"is": {"matches": ["last", {"not": {"color": "B"}}]}, "then": [
        {"pick": {"from": hand_of("you")}}, {"exile": "picked"}]}}, targets=[AN_OPPONENT])},
    "Valakut Fireboar": {"eead38": [when({"attacks": "this"}, modify("this", "switch_pt"))]},
    "Visions": {"0296c2": body({"look_at": top(5, FIRST)}, {"may": {"do": [{"shuffle": FIRST}]}}, targets=[ANY_PLAYER])},
    "Friendly Fire": {"7ff061": body({"pick": {"from": hand_of({"controller_of": FIRST}), "random": True}}, {"reveal": "picked"}, {"damage": {"amount": {"mana_value_of": "picked"}, "to": {"together": [FIRST, {"controller_of": FIRST}]}}}, targets=[permanent(CREATURE)])},
    "Soulquake": {"f82ae3": body({"return_to_hand": {"together": [{"each": CREATURE}, cards("graveyard", CREATURE, "each_player")]}})},
    "Longhorn Firebeast": {"b38b18": [when({"enters": "this"}, {"may": {"who": "each_opponent", "do": [{"damage": {"amount": 5, "to": "that_player"}}]}}, {"if": {"is": SOMEBODY, "then": [{"sacrifice_objects": "this"}]}})]},
    "Memory Theft": {"746813": body({"reveal": hand_of(FIRST)}, {"pick": {"from": hand_of(FIRST, NONLAND)}}, {"discard_cards": "picked"}, {"pick": {"from": cards("exile", "has_adventure", FIRST), "up_to": True}}, {"put_into_graveyard": "picked"}, targets=[AN_OPPONENT])},
    "Rakdos Augermage": {"cf08e5": [activated(["tap"], {"reveal": hand_of("you")}, {"pick": {"who": FIRST, "from": hand_of("you")}}, {"discard_cards": "picked"}, {"reveal": hand_of(FIRST)}, {"pick": {"from": hand_of(FIRST)}}, {"discard_cards": "picked"},
        targets=[AN_OPPONENT], sorcery_speed=True)]},
    "Strip Bare": {"9e7e32": body({"destroy": {"each": every({"any_of": [{"subtype": "Aura"}, {"subtype": "Equipment"}]}, {"attached_to": FIRST})}}, targets=[permanent(CREATURE)])},
    "Soul Sculptor": {"761b07": [activated([{"mana": "{1}{W}"}, "tap"], modify(FIRST, {"set_types": ["enchantment"]}, "lose_all_abilities", until={"until": {"casts_spell": {"who": "any", "what": CREATURE}}}), targets=[permanent(CREATURE)])]},
    "Canker Abomination": {"b9ad5c": [{"as_enters": [{"choose": {"what": {"player": "each_opponent"}}}, {"enter": {"counters": [["-1/-1", {"count": every(CREATURE, {"controlled_by": "chosen_player"})}]]}}]}]},
    "Repel Intruders": {"8d5f15": body({"if": {"is": spent("W"), "then": [{"create_token": {"token": "1/1 white Kithkin Soldier creature token", "count": 2}}]}}, {"if": {"is": spent("U"), "then": [{"counter": FIRST}]}}, targets=[target({"spell": CREATURE}, min=0)])},
    "Acolyte of the Inferno": {"01aee9": [when({"blocked_by": {"who": "this", "by": CREATURE}}, {"damage": {"amount": 2, "to": "that"}})]},
    "Justice": {"83fba1": [when({"deals_damage": {"source": every({"color": "R"}, {"any_of": [CREATURE, {"in_zone": "stack"}]}), "to": "anything"}}, {"damage": {"amount": "that_much", "to": {"controller_of": "that"}}})]},
    "Infernal Denizen": {
        "140147": [when(UPKEEP, {"if": {"is": {"at_least": [{"count": every({"subtype": "Swamp"}, YOURS)}, 2]}, "then": [{"sacrifice": {"what": {"subtype": "Swamp"}, "count": 2}}], "else": [
            {"tap": "this"}, {"choose": {"what": {"player": "each_opponent"}}}, {"pick": {"who": "chosen_player", "from": {"each": every(CREATURE, YOURS)}, "up_to": True}},
            {"give_control": {"what": "picked", "to": "chosen_player", "until": {"while_this": "any"}}}]}})]},
    "Wicked Akuba": {"688225": [activated([{"mana": "{B}"}], {"lose_life": {"who": FIRST, "amount": 1}}, targets=[target({"player_who": {"one_of": players(happened_to({"deals_damage": {"source": "this", "to": "player"}}))}})])]},
    "Erosion": {"c8781f": [when(EACH_UPKEEP, {"pay": {"who": {"controller_of": "host"}, "cost": [{"one_of": [[{"mana": "{1}"}], [{"pay_life": 1}]]}], "else": [{"destroy": "host"}]}}, **HOSTS_UPKEEP)]},
    "Volrath's Laboratory": {
        "123fea": [{"as_enters": [{"choose": {"what": "color"}}, {"choose": {"what": "creature_type"}}]}],
        "38765b": [activated([{"mana": "{5}"}, "tap"], {"create_token": {"token": "2/2 colorless Shapeshifter creature token", "except": [{"chosen": "set_color"}, {"chosen": "set_creature_type"}]}})]},
    "Suppress": {"629186": body({"exile_face_down": {"what": hand_of(FIRST), "seen_by": FIRST}}, {"later": {"when": EACH_END_STEP, "if": {"all": [{"turn_of": FIRST}, {"not": {"at_least": [{"happened": CAST_THIS}, 1]}}]}, "do": [{"return_to_hand": "last"}]}}, targets=[ANY_PLAYER])},
    "Test of Faith": {"aaee1c": body({"change_damage": {"how": {"to": {"permanents": {"is": FIRST}}, "prevent": "that_much", "then": [{"put_counters": {"on": FIRST, "kind": "+1/+1", "count": "that_much"}}]}, "amount": 3}}, targets=[permanent(CREATURE)])},
    "Thirsting Axe": {"e8e299": [when(END_STEP, {"sacrifice_objects": "host"}, **{"if": {"all": [{"at_least": [{"count_sel": "host"}, 1]}, {"not": did({"deals_damage": {"source": "host", "to": "creature", "combat_only": True}})}]}})]},
    "Harvest Wurm": {"a58862": [when({"enters": "this"}, {"pay": {"cost": [{"put": {"what": BASIC_LAND, "from": "graveyard", "to": "hand"}}], "else": [{"sacrifice_objects": "this"}]}})]},
    "Clergy of the Holy Nimbus": {"33f25e": [static("this", {"rule": "always_regenerates"})],
                                  "3dd781": [activated([{"mana": "{1}"}], modify("this", NO_REGENERATION), by="each_opponent")]},
    "Three Wishes": {"b16054": body({"exile_face_down": {"what": top(3), "seen_by": "you"}}, {"may_play": {"what": "last", "until": "your_next_turn"}}, {"later": {"when": UPKEEP, "do": [{"put_into_graveyard": "last"}]}})},
    "Temporary Insanity": {"d9850c": body({"untap": FIRST}, modify(FIRST, "gain_control", {"add_keyword": "haste"}), targets=[permanent(CREATURE, {"not": {"power_at_least": {"count_sel": cards("graveyard")}}})])},
    "Evershrike": {"fc0a81": [activated([{"mana": "{X}{W/B}{W/B}"}], {"put_onto_battlefield": {"what": "this"}}, {"pick": {"from": cards("hand", every({"subtype": "Aura"}, {"mana_value_at_most": "x"})), "up_to": True}},
        {"put_onto_battlefield": {"what": "picked", "attached_to": {"became": "this"}}}, {"if": {"is": {"not": "done"}, "then": [{"exile": {"became": "this"}}]}}, **{"from": "graveyard"})]},
    "Pitchstone Wall": {"a5c46f": [when({"discards_one": {"what": "any"}}, {"pay": {"cost": ["sacrifice_this"], "then": [{"return_to_hand": "that"}]}})]},
    "Monsoon": {"04c008": [when(EACH_END_STEP, {"pick": {"from": {"each": every({"subtype": "Island"}, {"not": "tapped"}, {"controlled_by": "that_player"})}, "all": True}}, {"tap": "picked"}, {"damage": {"amount": {"count_sel": "picked"}, "to": "that_player"}})]},
    "Wei Assassins": {"9052f8": [when({"enters": "this"}, {"pick": {"who": FIRST, "from": THEIR_CREATURES}}, {"destroy": "picked"}, targets=[AN_OPPONENT])]},
    "Imperial Mask": {"d11f26": []},
    "Natural Emergence": {"6beef0": [static(every(LAND, YOURS), {"add_type": "creature"}, {"set_pt": [2, 2]}, {"add_keyword": "first_strike"})]},
    "Hedron Alignment": {"b77cf2": [when(UPKEEP, {"pay": {"cost": ["reveal_hand"], "then": [{"if": {"is": {"all": [
        *({"at_least": [{"count_sel": cards(z, {"named": "Hedron Alignment"})}, 1]} for z in ("exile", "hand", "graveyard")), {"at_least": [{"count": every({"named": "Hedron Alignment"}, {"owner": "you"})}, 1]}]}, "then": ["win_game"]}}]}})]},
    "Steam Vines": {"1c323e": [when({"becomes_tapped": "host"}, {"destroy": "that"}, {"damage": {"amount": 1, "to": {"controller_of": "that"}}}, {"pick": {"who": {"controller_of": "that"}, "from": {"each": LAND}}}, {"attach": {"what": "this", "to": "picked"}})]},
    "Wizard Mentor": {"47dc56": [activated(["tap"], {"return_to_hand": {"together": ["this", FIRST]}}, targets=[permanent(CREATURE, YOURS)])]},
    "Lady Sun": {"b6e0c7": [activated(["tap"], {"return_to_hand": {"together": ["this", FIRST]}}, targets=[permanent(CREATURE, "other")], **{"if": BEFORE_ATTACKS})]},
    "Leeches": {"5f2cf8": body({"damage": {"amount": {"poison_of": FIRST}, "to": FIRST}}, {"lose_counters": {"who": FIRST, "kind": "poison"}}, targets=[ANY_PLAYER])},
    "Rag Man": {"68afdb": [activated([{"mana": "{B}{B}{B}"}, "tap"], {"reveal": hand_of(FIRST)}, {"pick": {"from": hand_of(FIRST, CREATURE), "random": True}}, {"discard_cards": "picked"}, targets=[AN_OPPONENT], **{"if": "your_turn"})]},
    "Glyph of Delusion": {"7cb147": body({"put_counters": {"on": SECOND, "kind": "glyph", "count": {"power_of": SECOND}}}, modify(SECOND,
        {"add_ability": static("this", {"rule": "doesnt_untap"}, **{"if": {"matches": ["this", {"has_counter": "glyph"}]}})}, {"add_ability": when(UPKEEP, {"remove_counters": {"from": "this", "kind": "glyph"}})}, until="forever"),
        targets=[permanent({"subtype": "Wall"}), permanent(CREATURE, {"this_turn": {"blocks_one": {"who": {"is": FIRST}, "what": "any"}}})])},
    "Mindbender Spores": {"5fdb99": [when({"blocks_one": {"who": "this", "what": CREATURE}}, {"put_counters": {"on": "that", "kind": "fungus", "count": 4}}, modify("that",
        {"add_ability": static("this", {"rule": "doesnt_untap"}, **{"if": {"matches": ["this", {"has_counter": "fungus"}]}})}, {"add_ability": when(UPKEEP, {"remove_counters": {"from": "this", "kind": "fungus"}})}, until="forever"))]},
    "Corrosion": {
        "a0de4b": [when(UPKEEP, {"put_counters": {"on": {"each": every(ARTIFACT, {"controlled_by": FIRST})}, "kind": "rust"}},
                    {"pick": {"from": {"each": every(ARTIFACT, {"where": {"at_least": [{"counters_on": {"on": "whom", "kind": "rust"}}, {"mana_value_of": "whom"}]}})}, "all": True}},
                    modify("picked", NO_REGENERATION), {"destroy": "picked"}, targets=[AN_OPPONENT])]},
    "Jabari's Influence": {"2ed4da": body(modify(FIRST, "gain_control", until="forever"), {"put_counters": {"on": FIRST, "kind": "-1/-0"}},
        targets=[permanent(CREATURE, {"not": ARTIFACT}, {"not": {"color": "B"}}, {"this_turn": {"attacks_player": {"what": "any", "whom": "you"}}})])},
    "Vampiric Embrace": {"0ffe38": [when({"dies": every(CREATURE, {"this_turn": {"deals_damage": {"source": "host", "to": "creature"}}})}, {"put_counters": {"on": "host", "kind": "+1/+1"}})]},
    "Doorman": {"9b58c9": [activated(["tap"], modify(FIRST, {"blocked_only_by": {"not": {"any_of": [{"power_at_most": 2}, {"subtype": "Wall"}]}}}), targets=[permanent(CREATURE)])]},
    "Walking Sponge": {"24445b": [activated(["tap"], *one_of(("flying", {"remove_keyword": "flying"}), ("first strike", {"remove_keyword": "first_strike"}), ("trample", {"remove_keyword": "trample"}), what=FIRST), targets=[permanent(CREATURE)])]},
    "Rally the Horde": {"8f28b9": body(*[e for _ in range(3) for e in ({"exile": top()}, {"note_objects": "last"})], {"if": {"is": {"matches": ["last", NONLAND]}, "then": ["again"]}},
        {"create_token": {"token": "1/1 red Warrior creature token", "count": {"count_sel": cards("exile", every("noted", NONLAND))}}})},
    "Cornered Market": {
        "ed6204": [rules({"cant_cast": {"what": {"shares": {"what": "name", "with": {"each": {"not": "token"}}}}}}, who="each_player")],
        "0ef099": [rules({"cant_play": every(LAND, {"not": {"supertype": "basic"}}, {"shares": {"what": "name", "with": {"each": {"not": "token"}}}})}, who="each_player")]},
    "Rivals' Duel": {"0e5211": body({"fight": [FIRST, SECOND]}, targets=[permanent(CREATURE), permanent(CREATURE, {"not": {"shares": {"what": "creature_type", "with": FIRST}}}, another=True)])},
    "Gaea's Balance": {"b939d7": body({"pick": {"from": cards("library"), "count": 5, "search": True, "limit": {"each_of": [every(LAND, {"subtype": t}) for t in BASIC_TYPES]}, "up_to": True}}, {"put_onto_battlefield": {"what": "picked"}}, {"shuffle": "you"})},
    "Heightened Awareness": {"2a1cb6": [{"as_enters": [{"discard_cards": hand_of("you")}]}]},
    "Nightsnare": {"a73b05": body({"reveal": hand_of(FIRST)}, {"pick": {"from": hand_of(FIRST, NONLAND), "up_to": True}}, {"if": {"is": {"at_least": [{"count_sel": "picked"}, 1]}, "then": [{"discard_cards": "picked"}], "else": [{"discard": {"who": FIRST, "count": 2}}]}}, targets=[AN_OPPONENT])},
    "Rise": {"7be161": body({"return_to_hand": {"together": [FIRST, SECOND]}}, targets=[target({"card_in": {"zone": "graveyard", "filter": CREATURE}}), permanent(CREATURE)])},
    "Fall": {"61561c": body({"pick": {"from": hand_of(FIRST), "count": 2, "random": True, "reveal": True}}, {"discard_cards": {"among": {"those": "picked", "what": NONLAND}}}, targets=[ANY_PLAYER])},
    "Dwarven Catapult": {"9acd1a": body({"damage": {"amount": {"share": {"of": "x", "parts": {"count_sel": THEIR_CREATURES}}}, "to": THEIR_CREATURES}}, targets=[AN_OPPONENT])},
    "Cleansing Beam": {"262700": body({"damage": {"amount": 2, "to": {"together": [FIRST, {"each": every(CREATURE, {"shares": {"what": "color", "with": FIRST}})}]}}}, targets=[permanent(CREATURE)])},
    "Deadly Wanderings": {"78a08a": [static(every(CREATURE, YOURS), {"add_pt": [2, 0]}, {"add_keyword": "deathtouch"}, {"add_keyword": "lifelink"}, **{"if": {"all": equal({"count": every(CREATURE, YOURS)}, 1)}})]},
    "Soul Strings": {"1f97f1": body({"pay": {"who": "each_player", "cost": "{1}", "times": "x"}}, {"if": {"is": {"not": SOMEBODY}, "then": [{"return_to_hand": FIRST}]}}, targets=[grave(CREATURE, min=2, max=2)])},
    "Jötun Owl Keeper": {"3bd0d7": [{"keywords": [{"cumulative_upkeep": [{"one_of": [[{"mana": "{W}"}], [{"mana": "{U}"}]]}]}]}]},
    "Scarab of the Unseen": {"66bd1d": [activated(["tap", "sacrifice_this"], {"return_to_hand": {"each": every({"subtype": "Aura"}, {"attached_to": FIRST})}}, {"later": {"when": EACH_UPKEEP, "do": [{"draw": {}}]}}, targets=[permanent({"owner": "you"})])]},
    "Quicksmith Rebel": {"50b9ba": [when({"enters": "this"}, modify(FIRST, {"add_ability": activated(["tap"], {"damage": {"amount": 2, "to": FIRST}}, targets=[target("any_target")])}, until={"while_this": YOURS}), targets=[permanent(ARTIFACT, YOURS)])]},
    "Roiling Horror": {"c7732f": [static("this", {"define_pt": [{"plus": [{"life_of": "you"}, {"times": [-1, {"greatest": {"of": "each_opponent", "what": "life"}}]}]}] * 2})]},
    "Word of Undoing": {"786e35": body({"return_to_hand": {"together": [FIRST, {"each": every({"subtype": "Aura"}, {"color": "W"}, {"owner": "you"}, {"attached_to": FIRST})}]}}, targets=[permanent(CREATURE)])},
    "Winter Blast": {"57ba6e": body({"tap": FIRST}, {"damage": {"amount": 2, "to": {"among": {"those": FIRST, "what": {"keyword": "flying"}}}}}, targets=[permanent(CREATURE, min="x", max="x")])},
    "Krovikan Horror": {"4de3d3": [when(EACH_END_STEP, {"may": {"do": [{"return_to_hand": "this"}]}}, **{"from": "graveyard", "if": above(1, True)})]},
    "Death Spark": {"ea2505": [when(UPKEEP, {"pay": {"cost": "{1}", "then": [{"return_to_hand": "this"}]}}, **{"from": "graveyard", "if": above(1, True)})]},
    "Nether Shadow": {"e5dca7": [when(UPKEEP, {"may": {"do": [{"put_onto_battlefield": {"what": "this"}}]}}, **{"from": "graveyard", "if": above(3)})]},
    "Kemba's Legion": {"494671": [static("this", {"block_more": {"count": every({"subtype": "Equipment"}, {"attached_to": "this"})}})]},
    "Blessed Reincarnation": {"a218d9": body({"exile": FIRST}, {"dig_until": {"who": {"controller_of": FIRST}, "until": CREATURE}}, {"put_onto_battlefield": {"what": "last"}}, {"shuffle": {"controller_of": FIRST}}, targets=[permanent(CREATURE, THEIRS)])},
    "Chaos Lord": {"8782ae": [when(UPKEEP, {"if": {"is": even({"count": "any"}), "then": [{"give_control": {"what": "this", "to": FIRST}}]}}, targets=[AN_OPPONENT])],
                   "ae9bdf": [static("this", {"rule": "attacks_with_haste"}, **{"if": {"not": {"matches": ["this", {"this_turn": {"enters": "any"}}]}}})]},
    "Cyclone": {"97bafe": [when(UPKEEP, {"put_counters": {"on": "this", "kind": "wind"}}, {"pay": {"cost": "{G}", "times": {"counters_on": {"on": "this", "kind": "wind"}},
        "then": [{"damage": {"amount": {"counters_on": {"on": "this", "kind": "wind"}}, "to": {"together": [EACH_CREATURE, "each_player"]}}}], "else": [{"sacrifice_objects": "this"}]}})]},
    "Stangg": {"31b902": [when({"enters": "this"}, {"create_token": {"token": "Stangg Twin, a legendary 3/4 red and green Human Warrior creature token"}},
        {"later": {"when": {"leaves": "this"}, "do": [{"exile": "last"}]}}, {"later": {"when": {"leaves": {"is": "last"}}, "do": [{"sacrifice_objects": "this"}]}})]},
    "Phantasmal Mount": {"d85896": [activated(["tap"], modify(FIRST, {"add_pt": [1, 1]}, {"add_keyword": "flying"}),
        {"later": {"when": {"leaves": "this"}, "until": "end_of_turn", "do": [{"sacrifice_objects": FIRST}]}},
        {"later": {"when": {"leaves": {"is": FIRST}}, "until": "end_of_turn", "do": [{"sacrifice_objects": "this"}]}}, targets=[permanent(CREATURE, YOURS, {"toughness_at_most": 2})])]},
    "Excavator": {"7cbc8b": [activated(["tap", {"sacrifice": {"what": BASIC_LAND}}], *({"if": {"is": {"matches": ["paid", {"subtype": x}]}, "then": [modify(FIRST, {"add_keyword": {"landwalk": {"subtype": x}}})]}} for x in BASIC_TYPES),
        targets=[permanent(CREATURE)])]},
    "Living Inferno": {"a754e1": [activated(["tap"], {"damage_divided": 0}, {"damage": {"amount": {"power_of": "whom"}, "to": "this", "from": FIRST, "each": True}},
        targets=[permanent(CREATURE, min=0, max=99, divide={"power_of": "this"})])]},
    "Fathom Trawl": {"e4758d": body({"dig_until": {"until": NONLAND, "count": 3}}, {"return_to_hand": "last"}, {"put_on_library": {"what": "rest", "bottom": True}})},
    "Ghost-Lit Drifter": {"4f1936": [activated([{"mana": "{X}{U}"}, "discard_this"], modify(FIRST, {"add_keyword": "flying"}), targets=[permanent(CREATURE, min="x", max="x")], **{"from": "hand", "called": "channel"})]},
    "Temporal Distortion": {"3fb475": [when(EACH_UPKEEP, {"remove_all_counters": {"from": {"each": {"controlled_by": "that_player"}}, "kind": "hourglass"}})]},
    "War Barge": {"e7060e": [activated([{"mana": "{3}"}], modify(FIRST, {"add_keyword": {"landwalk": {"subtype": "Island"}}}),
        {"later": {"when": {"leaves": "this"}, "until": "end_of_turn", "do": [modify(FIRST, NO_REGENERATION), {"destroy": FIRST}]}}, targets=[permanent(CREATURE)])]},
    "Dreams of the Dead": {"fa0806": [activated([{"mana": "{1}{U}"}], {"put_onto_battlefield": {"what": FIRST, "gives": [{"add_keyword": {"cumulative_upkeep": "{2}"}}, {"rule": "exiled_instead_of_leaving"}]}},
        targets=[grave(CREATURE, {"any_of": [{"color": "W"}, {"color": "B"}]})])]},
    "Storied Veteran": {"a20bf7": [{"card": {"ways": [{"name": "from graveyard", "from": "graveyard"}]}}, {"enters_with": {"counters": [["finality", 1]], "if": {"cast_as": "from graveyard"}}}]},
    "Circle of Affliction": {"d4ed8e": [when({"deals_damage": {"source": {"chosen": "color"}, "to": "you"}}, {"pay": {"cost": "{1}", "then": [{"lose_life": {"who": FIRST, "amount": 1}}, {"gain_life": {"amount": 1}}]}}, targets=[ANY_PLAYER])]},
    "Explosive Revelation": {"a46e79": body({"dig_until": {"until": NONLAND}}, {"damage": {"amount": {"mana_value_of": "last"}, "to": FIRST}}, {"return_to_hand": "last"}, {"put_on_library": {"what": "rest", "bottom": True}}, targets=[target("any_target")])},
    "Hiveheart Shaman": {"c0e752": [when({"attacks": "this"}, {"search": {"what": every(BASIC_LAND, {"not": {"shares": {"what": "subtype", "with": {"each": every(LAND, YOURS)}}}}), "to": "battlefield"}})]},
    "Akron Legionnaire": {"d0926d": [static(every(CREATURE, YOURS, {"not": {"named": "Akron Legionnaire"}}, {"not": ARTIFACT}), {"rule": "cant_attack"})]},
    "Rhystic Lightning": {"236d02": body({"pay": {"who": {"controller_of": FIRST}, "cost": "{2}", "then": [{"damage": {"amount": 2, "to": FIRST}}], "else": [{"damage": {"amount": 4, "to": FIRST}}]}}, targets=[target("any_target")])},
    "Catacomb Dragon": {"2ec50d": [when({"blocked_by": {"who": "this", "by": every(CREATURE, {"not": ARTIFACT}, {"not": {"subtype": "Dragon"}})}},
        modify("that", {"add_pt": [{"times": [-1, {"half": {"of": {"power_of": "that"}}}]}, 0]}))]},
    "Woodvine Elemental": {"5f8719": [when({"attacks": "this"}, {"reveal": top(1, "each_player")}, modify({"each": every(CREATURE, YOURS, "attacking")}, {"add_pt": [NONLANDS_SHOWN] * 2}), {"draw": {"who": "each_player"}})]},
    "Last Rites": {"91aed4": body({"pick": {"from": cards("hand"), "any_number": True}}, {"discard_cards": "picked"}, {"reveal": hand_of(FIRST)}, {"pick": {"from": hand_of(FIRST, NONLAND), "count": {"count_sel": "moved"}}}, {"discard_cards": "picked"}, targets=[ANY_PLAYER])},
    "Game Preserve": {"7ca798": [when(UPKEEP, {"reveal": top(1, "each_player")}, {"if": {"is": {"not": {"at_least": [{"count_sel": {"among": {"those": "last", "what": {"not": CREATURE}}}}, 1]}}, "then": [{"put_onto_battlefield": {"what": "last"}}]}})]},
    "Carry Away": {"a6da32": [when({"enters": "this"}, {"unattach": "host"})], "dbcfe6": [static("host", "gain_control")]},
    "Blinding Beam": {"7a68b3": {"modes": [{"targets": [permanent(CREATURE, min=2, max=2)], "effects": [{"tap": FIRST}]}, {"targets": [ANY_PLAYER], "effects": [{"keep_tapped": {"who": FIRST, "what": CREATURE, "everyones": True}}]}], "choose": 1}},
    "Struggle for Sanity": {"9ca05a": body({"reveal": hand_of(FIRST)}, {"repeat": {"times": {"hand_size_of": FIRST}, "do": [
        {"pick": {"who": FIRST, "from": hand_of(FIRST)}}, {"exile": "picked"}, {"does": {"what": "last", "word": "keeps this card"}},
        {"pick": {"from": hand_of(FIRST)}}, {"exile": "picked"}, {"does": {"what": "last", "word": "takes this card"}}]}},
        {"return_to_hand": set_aside("keeps this card")}, {"put_into_graveyard": set_aside("takes this card")}, targets=[AN_OPPONENT])},
    "Aggression": {"70da4c": [when(EACH_END_STEP, {"if": {"is": {"not": {"matches": ["host", {"this_turn": {"attacks": "any"}}]}}, "then": [{"destroy": "host"}]}}, **HOSTS_UPKEEP)]},
    "Sindbad": {"df1f12": [activated(["tap"], *SEER)]},
    "Fa'adiyah Seer": {"df1f12": [activated(["tap"], *SEER)]},
    "Pipsqueak, Rebel Strongarm": {"0fc43a": [static("this", {"combat": {"attacks_only_with": {}}}, **{"if": {"not": {"matches": ["this", {"has_counter": "+1/+1"}]}}})]},
    "Shimatsu the Bloodcloaked": {"0c96da": [{"as_enters": [{"sacrifice": {"what": "any", "any_number": True}}, {"enter": {"counters": [["+1/+1", {"count_sel": "moved"}]]}}]}]},
    "Genju of the Fens": {"ce8fea": [genju(2, 2, "B", "Spirit", {"add_ability": activated([{"mana": "{B}"}], modify("this", {"add_pt": [1, 1]}))})], "e52161": [GENJU_BACK]},
    "Genju of the Falls": {"4f0d9c": [genju(3, 2, "U", "Spirit", {"add_keyword": "flying"})], "e7a372": [GENJU_BACK]},
    "Withering Gaze": {"3a28e4": body({"reveal": hand_of(FIRST)}, {"draw": {"count": {"count_sel": hand_of(FIRST, {"any_of": [{"subtype": "Forest"}, {"color": "G"}]})}}}, targets=[AN_OPPONENT])},
    "Parallectric Feedback": {"6aec97": body({"damage": {"amount": {"mana_value_of": FIRST}, "to": {"controller_of": FIRST}}}, targets=[target({"spell": "any"})])},
    "Hammer of Bogardan": {"485835": [activated([{"mana": "{2}{R}{R}{R}"}], {"return_to_hand": "this"}, **{"from": "graveyard", "if": {"all": ["your_turn", {"during": ["upkeep"]}]}})]},
    "Repeating Barrage": {"8b9877": [activated([{"mana": "{3}{R}{R}"}], {"return_to_hand": "this"}, **{"from": "graveyard", "if": did({"attack_with": {"at_least": 1}})})]},
    "Startled Awake": {"f28411": [activated([{"mana": "{3}{U}{U}"}], {"put_onto_battlefield": {"what": "this", "transformed": True}}, **{"from": "graveyard", "sorcery_speed": True})]},
    "Perilous Predicament": {"3d2998": body({"pick": {"who": "each_opponent", "from": {"each": every(ARTIFACT, CREATURE, {"controlled_by": "that_player"})}}},
        {"pick": {"who": "each_opponent", "from": {"each": every({"not": ARTIFACT}, CREATURE, {"controlled_by": "that_player"})}, "more": True}}, {"controller_sacrifices": "picked"})},
    "Giant Trap Door Spider": {"571d22": [activated([{"mana": "{1}{R}{G}"}, "tap"], {"exile": {"together": ["this", FIRST]}}, targets=[permanent(CREATURE, {"not": {"keyword": "flying"}}, {"attacking_player": "you"})])]},
    "Spellshift": {"66b798": body({"counter": FIRST}, {"dig_until": {"who": {"controller_of": FIRST}, "until": INSTANT_OR_SORCERY}}, {"cast": {"who": {"controller_of": FIRST}, "what": "last", "free": True}}, {"shuffle": {"controller_of": FIRST}},
        targets=[target({"spell": INSTANT_OR_SORCERY})])},
    "Gabriel Angelfire": {"156a3b": [when(UPKEEP, *one_of(*((k, {"add_keyword": k.replace(" ", "_")}) for k in ("flying", "first strike", "trample")), ("rampage 3", {"add_keyword": {"rampage": 3}}), until="your_next_upkeep"))]},
    "Brand of Ill Omen": {"14c750": [rules({"cant_cast": {"what": CREATURE}}, who=HOSTS_PLAYER)]},
    "Whipkeeper": {"e3e901": [activated(["tap"], {"damage": {"amount": {"total_of": {"is_dealt_damage": {"is": FIRST}}}, "to": FIRST}}, targets=[permanent(CREATURE)])]},
    "Cytoshape": {"01f2e7": body({"pick": {"from": {"each": every(CREATURE, {"not": {"supertype": "legendary"}})}}}, {"become_copy": {"what": FIRST, "of": "picked", "until": "end_of_turn"}}, targets=[permanent(CREATURE)])},
    "Simple": {"3b7312": body({"destroy": {"each": AURA_OR_EQUIPMENT}})},
    "Pyrrhic Revival": {"b14edc": body({"put_onto_battlefield": {"what": cards("graveyard", CREATURE, "each_player"), "counters": [["-1/-1", 1]]}})},
    "Bloodcrazed Hoplite": {"90e3f1": [when({"casts_spell": {"who": "you", "targets": "this"}}, {"put_counters": {"on": "this", "kind": "+1/+1"}})]},
    "Shipwreck Sifters": {"346cb7": [when({"discards_one": {"what": {"any_of": [{"subtype": "Spirit"}, {"has_keyword": "disturb"}]}}}, {"put_counters": {"on": "this", "kind": "+1/+1"}})]},
    "Extrapolate the Impossible": {"e2474f": body({"may": {"do": [{"pick": {"from": cards("outside"), "count": 2, "limit": {"different": "name"}, "reveal": True}}, {"if": {"is": {"at_least": [{"count_sel": "picked"}, 2]}, "then": [
        {"choose": {"what": {"player": "each_opponent"}}}, {"pick": {"who": "chosen_player", "from": "picked"}}, {"return_to_hand": "picked"}]}}]}})},
    "Monstrous War-Leech": {"01be40": [{"as_enters": [{"if": {"is": "kicked", "then": [{"mill": {"count": 4}}]}}]}]},
    "Mesa Lynx": {"f6c013": [static("this", {"add_pt": [0, 2]}, **{"if": {"not": "your_turn"}})]},
    "Venser's Diffusion": {"d15c70": body({"return_to_hand": FIRST}, targets=[target({"any_of": [{"permanent": NONLAND}, {"card_in": {"zone": "exile", "filter": every({"has_counter": "time"}, {"has_keyword": "suspend"})}}]})])},
    "Carbonize": {"a001f0": body({"damage": {"amount": 3, "to": FIRST}}, BURNT, targets=[target("any_target")])},
    "Scorching Lava": {"4fa321": body({"damage": {"amount": 2, "to": FIRST}}, {"if": {"is": "kicked", "then": [BURNT]}}, targets=[target("any_target")])},
    "Rite of Ruin": {"06bb2c": body({"choose": {"what": {"word": [", ".join(x for x, _ in o) for o in permutations(RUINED)]}}}, *(
        {"if": {"is": {"chose": ", ".join(x for x, _ in o)}, "then": [{"sacrifice": {"who": "each_player", "what": {"type": k}, "count": i + 1}} for i, (_, k) in enumerate(o)]}} for o in permutations(RUINED)))},
    "Rohgahh of Kher Keep": {"7e1436": [when(UPKEEP, {"pay": {"cost": "{R}{R}{R}", "else": [{"tap": ROHGAHHS}, {"choose": {"what": {"player": "each_opponent"}}}, {"give_control": {"what": ROHGAHHS, "to": "chosen_player"}}]}})]},
    "Forget": {"d2e58f": body({"discard": {"who": FIRST, "count": 2}}, {"draw": {"who": FIRST, "count": {"count_sel": "moved"}}}, targets=[ANY_PLAYER])},
    "Sutured Ghoul": {"07cde1": [{"as_enters": [{"pick": {"from": FALLEN_CREATURES, "any_number": True, "what": ANOTHER}}, {"exile": "picked"}]}], "72cda3": [static("this", {"define_pt": [{"power_of": WITH_THIS}, {"toughness_of": WITH_THIS}]})]},
    "Laquatus's Champion": {"dc15a0": [remembered(when({"enters": "this"}, {"lose_life": {"who": FIRST, "amount": 6}}, targets=[ANY_PLAYER]))],
                            "290c5c": [when({"leaves": "this"}, {"gain_life": {"who": "chosen_player", "amount": 6}})]},
    "Noxious Grasp": {"c9f312": body({"destroy": FIRST}, {"gain_life": {"amount": 1}}, targets=[permanent({"any_of": [CREATURE, {"type": "planeswalker"}]}, {"any_of": [{"color": "G"}, {"color": "W"}]})])},
    "Culling Scales": {"242fda": [when(UPKEEP, {"destroy": FIRST}, targets=[permanent(NONLAND, {"mana_value_at_most": {"least": {"of": {"each": NONLAND}, "what": "mana_value"}}})])]},
    "Identity Crisis": {"de448f": body({"exile": {"together": [hand_of(FIRST), cards("graveyard", "any", FIRST)]}}, targets=[ANY_PLAYER])},
    "Howling Galefang": {"baaee5": [static("this", {"add_keyword": "haste"}, **{"if": {"at_least": [{"count_sel": cards("exile", "has_adventure")}, 1]}})]},
    "Crimson Hellkite": {"a6c497": [activated([{"mana": "{X}"}, {"x_of": ["R"]}, "tap"], {"damage": {"amount": "x", "to": FIRST}}, targets=[permanent(CREATURE)])]},
    "Rumbling Ruin": {"b877d8": [when({"enters": "this"}, modify({"each": every(CREATURE, THEIRS, {"power_at_most": {"counters_on": {"on": {"each": every(CREATURE, YOURS)}, "kind": "+1/+1"}}})}, {"rule": "cant_block"}))]},
    "Razorgrass Invoker": {"10c83a": [activated([{"mana": "{8}"}], modify({"together": ["this", FIRST]}, {"add_pt": [3, 3]}), targets=[permanent(CREATURE, "other", min=0)])]},
    "Inferno Trap": {"5bb253": [{"card": {"ways": [{"name": "other cost", "cost": "{R}", "if": {"at_least": [{"objects_of": {"deals_damage": {"source": CREATURE, "to": "you"}}}, 2]}}]}}]},
    "Skophos Maze-Warden": {"6de7b4": [when({"becomes_target": {"what": every(CREATURE, "other"), "by": "any", "of": every(LAND, YOURS, {"named": "Labyrinth of Skophos"})}}, {"may": {"do": [{"fight": ["this", "aimed"]}]}})]},
    "Homicidal Seclusion": {"d3f851": [static(every(CREATURE, YOURS), {"add_pt": [3, 1]}, {"add_keyword": "lifelink"}, **{"if": {"all": equal({"count": every(CREATURE, YOURS)}, 1)}})]},
    "Creepy Puppeteer": {"6a42c1": [when({"attacks": "this"}, {"may": {"do": [become({"each": every(CREATURE, "attacking", "other", YOURS)}, 4, 3)]}}, **{"if": {"all": equal({"count": every(CREATURE, "attacking", "other", YOURS)}, 1)}})]},
    "Keldon Twilight": {"e1cd89": [when(EACH_END_STEP, {"sacrifice": {"who": "that_player", "what": every(CREATURE, {"not": "newly_controlled"})}}, **{"if": {"not": did({"attacks": CREATURE})}})]},
    "Basalt Golem": {"c2d409": [when({"blocked_by": {"who": "this", "by": CREATURE}}, {"later": {"when": AT_END_OF_COMBAT, "do": [{"controller_sacrifices": "that"},
        {"if": {"is": {"at_least": [{"count_sel": "moved"}, 1]}, "then": [{"create_token": {"token": "0/2 colorless Wall artifact creature token with defender", "who": {"controller_of": "that"}}}]}}]}})]},
    "Kudzu": {"185b92": [when({"becomes_tapped": "host"}, {"destroy": "that"}, {"may": {"who": {"controller_of": "that"}, "do": [{"pick": {"who": {"controller_of": "that"}, "from": {"each": LAND}}}, {"attach": {"what": "this", "to": "picked"}}]}})]},
    "Tamanoa": {"7c0a52": [when({"deals_damage": {"source": every(YOURS, {"not": CREATURE}), "to": "anything"}}, {"gain_life": {"amount": "that_much"}})]},
    "Brace for Impact": {"a3550d": body({"change_damage": {"how": {"to": {"permanents": {"is": FIRST}}, "prevent": "that_much", "then": [{"put_counters": {"on": FIRST, "kind": "+1/+1", "count": "that_much"}}]}}}, targets=[permanent(CREATURE, MULTICOLORED)])},
    "Giant Shark": {"4322c4": [when(meets("this", every(CREATURE, {"this_turn": {"is_dealt_damage": "any"}})), modify("this", {"add_pt": [2, 0]}, {"add_keyword": "trample"}))]},
    "Twinning Glass": {"7a9f10": [activated([{"mana": "{1}"}, "tap"], {"may": {"do": [{"cast": {"what": cards("hand", NAMED_LIKE_A_SPELL), "free": True, "count": 1}}]}})]},
    "Genju of the Fields": {"8378b1": [genju(2, 5, "W", "Spirit", {"add_ability": DRAINS})], "64dcfa": [GENJU_BACK]},
    "Heretic's Punishment": {"f3fe3f": [activated([{"mana": "{3}{R}"}], {"mill": {"count": 3}}, {"damage": {"amount": {"greatest": {"of": "last", "what": "mana_value"}}, "to": FIRST}}, targets=[target("any_target")])]},
    "Void Stalker": {"292d59": [activated([{"mana": "{2}{U}"}, "tap"], {"shuffle_into_library": {"together": ["this", FIRST]}}, targets=[permanent(CREATURE)])]},
    "Trial": {"24232a": body({"return_to_hand": {"each": every(CREATURE, {"any_of": [{"blocks": FIRST}, {"blocked_by": FIRST}]})}}, targets=[permanent(CREATURE)])},
    "Exert Influence": {"717a7a": body({"if": {"is": {"at_least": ["colors_spent", {"power_of": FIRST}]}, "then": [modify(FIRST, "gain_control", until="forever")]}}, targets=[permanent(CREATURE)])},
    "Fell Shepherd": {"7b3371": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"may": {"do": [{"return_to_hand": DIED}]}})]},
    "Remove Enchantments": {"97db3d": body({"return_to_hand": {"each": every(OWN_OR_CLOSE, {"owner": "you"})}}, {"destroy": {"each": OWN_OR_CLOSE}})},
    "Old Man of the Sea": {"6a80d8": [activated(["tap"], modify(FIRST, "gain_control", until={"while_it": every({"power_at_most": {"power_of": "this"}}, {"where": {"matches": ["this", "tapped"]}})}),
        targets=[permanent(CREATURE, {"power_at_most": {"power_of": "this"}})])]},
    "Burning of Xinye": {"d19a71": body({"pick": {"from": {"each": every(LAND, YOURS)}, "count": 4, "what": CAN_BE_DESTROYED}}, {"destroy": "picked"}, {"pick": {"who": FIRST, "from": {"each": every(LAND, {"controlled_by": FIRST})}, "count": 4, "what": CAN_BE_DESTROYED}}, {"destroy": "picked"},
        {"damage": {"amount": 4, "to": EACH_CREATURE}}, targets=[AN_OPPONENT])},
    "Bioplasm": {"064092": [when({"attacks": "this"}, {"exile": top()}, {"if": {"is": {"matches": ["last", CREATURE]}, "then": [modify("this", {"add_pt": [{"power_of": "last"}, {"toughness_of": "last"}]})]}})]},
    "Eye of Singularity": {"d77ec9": [when({"enters": "this"}, *buried({"each": every({"not": BASIC_LAND}, {"shares": {"what": "name", "with": {"each": "any"}, "another": True}})}))],
                           "e1d299": [when({"enters": {"not": BASIC_LAND}}, *buried({"each": every({"shares": {"what": "name", "with": "that"}}, {"not": {"is": "that"}})}))]},
    "Greener Pastures": {"506fcd": [when(EACH_UPKEEP, {"create_token": {"token": "1/1 green Saproling creature token", "who": "that_player"}}, **{"if": {"not": {"any_player": [{"except": ["each_player", ACTIVE]},
        {"at_least": [{"count": every(LAND, {"controlled_by": "that_player"})}, {"count": every(LAND, {"controlled_by": ACTIVE})}]}]}}})]},
    "Unnatural Hunger": {"3d526b": [when(EACH_UPKEEP, {"pay": {"who": HOSTS_PLAYER, "cost": [{"sacrifice": {"what": every(CREATURE, {"not": "host"})}}], "else": [{"damage": {"amount": {"power_of": "host"}, "to": HOSTS_PLAYER}}]}}, **HOSTS_UPKEEP)]},
    "Sacellum Godspeaker": {"b589bf": [activated(["tap"], {"pick": {"from": cards("hand", every(CREATURE, {"power_at_least": 5})), "any_number": True, "reveal": True}}, {"add_mana": {"mana": ["{G}"], "times": {"count_sel": "picked"}}})]},
    "Antagonism": {"646434": [when(EACH_END_STEP, {"if": {"is": {"not": {"any_player": [{"except": ["each_player", ACTIVE]}, happened_to({"deals_damage": {"source": "any", "to": "player"}}, "that_player")]}},
        "then": [{"damage": {"amount": 2, "to": "that_player"}}]}})]},
    "Pendelhaven Elder": {"8c9118": [activated(["tap"], modify({"each": every(CREATURE, YOURS, ONE_ONE)}, {"add_pt": [1, 2]}))]},
    "Omen of Fire": {"579704": body({"return_to_hand": {"each": {"subtype": "Island"}}}, {"sacrifice": {"who": "each_player", "what": {"any_of": [{"subtype": "Plains"}, {"color": "W"}]}, "count": {"count": every({"color": "W"}, {"controlled_by": "whom"})}}})},
    "Mishra's War Machine": {"f5b0b8": [when(UPKEEP, {"pay": {"cost": [{"discard": {}}], "else": [{"damage": {"amount": 3, "to": "you"}}, {"if": {"is": {"at_least": [{"count_sel": "damaged"}, 1]}, "then": [{"tap": "this"}]}}]}})]},
    "Skulking Killer": {"34df0c": [when({"enters": "this"}, {"if": {"is": {"not": {"at_least": [{"count": every(CREATURE, {"controlled_by": {"controller_of": FIRST}})}, 2]}}, "then": [modify(FIRST, {"add_pt": [-2, -2]})]}}, targets=[permanent(CREATURE, THEIRS)])]},
    "Mist of Stagnation": {"79076f": [when(EACH_UPKEEP, {"pick": {"who": "that_player", "from": {"each": "any"}, "count": {"count_sel": cards("graveyard", "any", "that_player")}}}, {"untap": "picked"})]},
    "Executioner's Swing": {"f17241": body(modify(FIRST, {"add_pt": [-5, -5]}), targets=[permanent(CREATURE, HURT_SOMETHING)])},
    "Saproling Infestation": {"233f06": [when({"casts_spell": {"who": "any", "what": {"paid": "kicker"}}}, {"create_token": {"token": "1/1 green Saproling creature token"}})]},
    "Hexgold Slash": {"9b77d4": body({"damage": {"amount": {"if": {"is": {"matches": [FIRST, {"has_keyword": "toxic"}]}, "then": 4, "else": 2}}, "to": FIRST}}, targets=[permanent(CREATURE)])},
    "Hellfire": {"bcfe90": body({"destroy": {"each": every(CREATURE, {"not": {"color": "B"}})}}, {"damage": {"amount": {"plus": [{"count_sel": {"moved_to": "graveyard"}}, 3]}, "to": "you"}})},
    "Nether Spirit": {"b61f49": [raise_dead(UPKEEP, {"may": {"do": [{"put_onto_battlefield": {"what": "this"}}]}}, **{"if": {"all": equal({"count_sel": FALLEN_CREATURES}, 1)}})]},
    "Demonic Hordes": {"75a0e4": [when(UPKEEP, {"pay": {"cost": "{B}{B}{B}", "else": [{"tap": "this"}, {"choose": {"what": {"player": "each_opponent"}}}, {"pick": {"who": "chosen_player", "from": {"each": every(LAND, YOURS)}}}, {"sacrifice_objects": "picked"}]}})]},
    "Devouring Hellion": {"889dd5": [{"as_enters": [{"sacrifice": {"what": {"any_of": [CREATURE, {"type": "planeswalker"}]}, "any_number": True}}, {"enter": {"counters": [["+1/+1", {"times": [2, {"count_sel": "moved"}]}]]}}]}]},
    "Recursive Recruitment": {"a23a18": body({"create_token": {"token": "2/2 colorless Wizard Soldier creature token named Cadet", "count": 2}}, {"if": {"is": {"cast_from": "graveyard"}, "then": [
        {"put_counters": {"on": "last", "kind": "+1/+1", "count": {"share": {"of": {"count_sel": cards("graveyard")}, "parts": 3}}}}]}})},
    "Part Water": {"6eb0ad": body(modify(FIRST, {"add_keyword": {"landwalk": {"subtype": "Island"}}}), targets=[permanent(CREATURE, min="x", max="x")])},
    "Torrent Sculptor": {"391d9e": [when({"enters": "this"}, {"pick": {"from": cards("graveyard", INSTANT_OR_SORCERY)}}, {"exile": "picked"},
        {"put_counters": {"on": "this", "kind": "+1/+1", "count": {"half": {"of": {"mana_value_of": "last"}, "rounded_up": True}}}})]},
    "Flamethrower Sonata": {"22be82": body({"discard": {}}, {"if": {"is": {"matches": ["moved", INSTANT_OR_SORCERY]}, "then": [{"when_you_do": {"effects": [{"damage": {"amount": {"mana_value_of": "moved"}, "to": FIRST}}],
        "targets": [permanent({"any_of": [CREATURE, {"type": "planeswalker"}]}, THEIRS)]}}]}}, {"draw": {}})},
    "Rage Forger": {"3d0e96": [when({"attacks": every(CREATURE, YOURS, {"has_counter": "+1/+1"})}, {"may": {"do": [{"damage": {"amount": 1, "to": FIRST, "from": "that"}}]}}, targets=[PLAYER_OR_WALKER])]},
    "Hundred-Battle Veteran": {"640373": [static("this", {"add_pt": [2, 4]}, **{"if": {"at_least": [{"kinds": {"of": {"each": every(CREATURE, YOURS)}, "what": "counter"}}, 3]}})],
        "a20bf7": [{"card": {"ways": [{"name": "from graveyard", "from": "graveyard"}]}}, {"enters_with": {"counters": [["finality", 1]], "if": {"cast_as": "from graveyard"}}}]},
    "Bladecoil Serpent": {"a8964b": [when({"enters": "this"}, {"draw": {"count": pairs_of("U")}})], "db723b": [when({"enters": "this"}, {"discard": {"who": "each_opponent", "count": pairs_of("B")}})],
        "8a37bd": [when({"enters": "this"}, {"if": {"is": {"at_least": [pairs_of("R"), 1]}, "then": [modify("this", {"add_pt": [pairs_of("R"), 0]}, {"add_keyword": "trample"}, {"add_keyword": "haste"})]}})]},
    "Okk": {"e50547": [static("this", {"combat": {"attacks_only_with": {"what": every(CREATURE, MORE_POWER)}}})], "a08ad4": [static("this", {"combat": {"blocks_only_with": {"what": every(CREATURE, MORE_POWER)}}})]},
    "Ashen Ghoul": {"61a4dd": [activated([{"mana": "{B}"}], {"put_onto_battlefield": {"what": "this"}}, **{"from": "graveyard", "if": {"all": ["your_turn", {"during": ["upkeep"]}, above(3)]}})]},
    "Release": {"5befc2": body({"pick": {"who": "each_player", "from": {"each": {"controlled_by": "that_player"}}, "most": True,
        "limit": {"each_of": [{"type": k} for k in ("artifact", "creature", "enchantment", "land", "planeswalker")]}}}, {"controller_sacrifices": "picked"})},
    "Ashnod's Cylix": {"972e7e": [activated([{"mana": "{3}"}, "tap"], {"pick": {"who": FIRST, "from": top(3, FIRST)}}, {"exile": "rest"}, targets=[ANY_PLAYER])]},
    "Camel": {"be55e8": [{"change_damage": {"from": {"subtype": "Desert"}, "to": {"permanents": {"any_of": ["this", every(CREATURE, {"banded_with": "this"})]}}, "if": {"matches": ["this", "attacking"]}, "prevent": "that_much"}}]},
    "Multani's Presence": {"ef2204": [when({"countered": every(YOURS, {"cast_from": ["hand", "library", "graveyard", "exile", "command"]})}, {"draw": {}})]},
    "Ogre Marauder": {"f50450": [when({"attacks": "this"}, {"pay": {"who": {"defending": "this"}, "cost": [{"sacrifice": {"what": CREATURE}}], "else": [modify("this", {"add_ability": static("this", {"rule": "cant_be_blocked"})})]}})]},
    "Flames of the Blood Hand": {"ddbf4a": body({"damage": {"amount": 4, "to": FIRST, "for_sure": True}}, {"rules_for": {"who": {"together": [FIRST, {"controller_of": FIRST}]}, "rules": ["cant_gain_life"], "until": "end_of_turn"}}, targets=[PLAYER_OR_WALKER])},
    "Quirion Dryad": {"19f815": [when({"casts_spell": {"who": "you", "what": {"any_of": [{"color": c} for c in "WUBR"]}}}, {"put_counters": {"on": "this", "kind": "+1/+1"}})]},
    "Marrow Chomper": {"d46907": [when({"enters": "this"}, {"gain_life": {"amount": {"times": [2, "chosen_number"]}}})]},
    "Tar Fiend": {"456b8d": [when({"enters": "this"}, {"discard": {"who": FIRST, "count": "chosen_number"}}, targets=[ANY_PLAYER])]},
    "Skullmulcher": {"36c1ec": [when({"enters": "this"}, {"draw": {"count": "chosen_number"}})]},
    "Hellkite Hatchling": {"2732d4": [static("this", {"add_keyword": "flying"}, {"add_keyword": "trample"}, **{"if": {"at_least": ["chosen_number", 1]}})]},
    "Miles O'Brien, Transporter Ops": {"69615a": [when(EACH_END_STEP, {"draw": {}}, **{"if": did({"moves": {"what": {"owner": "you"}, "from": "battlefield", "to": "hand"}})})]},
    "Predator's Gambit": {"66c6e4": [static("host", {"add_keyword": "intimidate"}, **{"if": {"not": {"at_least": [{"count": every(CREATURE, {"controlled_by": HOSTS_PLAYER})}, 2]}}})]},
    "Haphazard Bombardment": {"ecee7d": [when({"enters": "this"}, {"pick": {"from": {"each": every({"not": ENCHANTMENT}, THEIRS)}, "count": 4}}, {"put_counters": {"on": "picked", "kind": "aim"}})],
        "41325a": [when(END_STEP, {"pick": {"from": {"each": AIMED_AT}, "random": True, "what": CAN_BE_DESTROYED}}, {"destroy": "picked"}, **{"if": {"at_least": [{"count": AIMED_AT}, 2]}})]},
    "T'Pring, Never Parted": {"57d8bc": [when({"enters": "this"}, {"may": {"do": [{"fight": [FIRST, SECOND]}, {"later": {"when": {"dies": {"is": BOTH}}, "until": "end_of_turn", "every": True, "do": [{"draw": {}}]}}]}},
        targets=[permanent(CREATURE, YOURS, "other"), permanent(CREATURE, THEIRS)])]},
    "Warden of the Wall": {"faba9b": [static("this", {"set_types": ["artifact", "creature"]}, {"add_subtype": "Gargoyle"}, {"set_pt": [2, 3]}, {"add_keyword": "flying"}, **{"if": {"not": "your_turn"}})]},
    "Swift Silence": {"a069d2": body({"counter": cards("stack", "other", "each_player")}, {"draw": {"count": {"count_sel": "moved"}}})},
    "Tsabo's Assassin": {"c455d6": [activated(["tap"], {"if": {"is": as_colors(lambda c: {"all": [common(c), {"matches": [FIRST, {"color": c}]}]}), "then": [modify(FIRST, NO_REGENERATION), {"destroy": FIRST}]}}, targets=[permanent(CREATURE)])]},
    "Imminent Doom": {"ad7ee5": [when({"casts_spell": {"who": "you", "what": {"all": [{"mana_value_at_least": DOOM}, {"mana_value_at_most": DOOM}]}}}, {"damage": {"amount": {"mana_value_of": "that"}, "to": FIRST}}, {"put_counters": {"on": "this", "kind": "doom"}}, targets=[target("any_target")])]},
    "Venomous Fangs": {"08abe6": [when({"deals_damage": {"source": "host", "to": "creature"}}, {"destroy": "that"})]},
    "Relive the Past": {"c274a1": body({"put_onto_battlefield": {"what": {"together": [FIRST, SECOND, THIRD]}, "gives": [{"add_type": "creature"}, {"add_subtype": "Elemental"}, {"set_pt": [5, 5]}]}},
        targets=[grave(ARTIFACT, min=0), grave(LAND, min=0), grave(ENCHANTMENT, {"not": {"subtype": "Aura"}}, min=0)])},
    "Reins of the Vinesteed": {"0c7045": [when({"dies": "host"}, {"may": {"do": [{"pick": {"from": {"each": every(CREATURE, {"shares": {"what": "creature_type", "with": "that"}})}, "what": {"enchantable_by": "this"}}}, {"put_onto_battlefield": {"what": "this", "attached_to": "picked"}}]}})]},
    "Eelectrocute": {"d16ac6": [{"card": {"ways": [{"name": "from graveyard", "from": "graveyard", "exile_after": True, "if": did({"rolls_dice": {"who": "you", "natural": 6}})}]}}]},
    "Lingering Death": {"b06af5": [when(EACH_END_STEP, {"controller_sacrifices": "host"}, **HOSTS_UPKEEP)]},
    "Mystic Decree": {"efb5f5": [static(CREATURE, {"remove_keyword": "flying"}, {"remove_keyword": {"landwalk": {"subtype": "Island"}}})]},
    "Wild Swing": {"742fbd": body({"pick": {"from": FIRST, "random": True}}, {"destroy": "picked"}, targets=[permanent({"not": ENCHANTMENT}, min=3, max=3)])},
    "Naya Soulbeast": {"69397a": [when(CAST_THIS, {"reveal": top(1, "each_player")}, modify("this", {"enters_with": {"counters": [["+1/+1", {"mana_value_of": "last"}]]}}, until="forever"), **{"from": "stack"})]},
    "Metamorphose": {"b3f39d": body({"put_on_library": {"what": FIRST}}, {"may": {"who": {"controller_of": FIRST}, "do": [{"pick": {"who": {"controller_of": FIRST}, "from": hand_of({"controller_of": FIRST}, {"any_of": [ARTIFACT, CREATURE, ENCHANTMENT, LAND]})}},
        {"put_onto_battlefield": {"what": "picked"}}]}}, targets=[permanent(THEIRS)])},
    "Cyclops Gladiator": {"afd84a": [when({"attacks": "this"}, {"may": {"do": [{"damage": {"amount": {"power_of": "this"}, "to": FIRST}}, {"damage": {"amount": {"power_of": FIRST}, "to": "this", "from": FIRST}}]}}, targets=[permanent(CREATURE, {"controlled_by": {"defending": "this"}})])]},
    "Grisly Sigil": {"91a038": body({"if": {"is": {"matches": [FIRST, {"this_turn": {"is_dealt": {"what": "any", "noncombat_only": True}}}]}, "then": [{"damage": {"amount": 3, "to": FIRST}}, {"gain_life": {"amount": 3}}],
        "else": [{"damage": {"amount": 1, "to": FIRST}}, {"gain_life": {"amount": 1}}]}}, targets=[permanent({"any_of": [CREATURE, {"type": "planeswalker"}]})])},
    "Whiteout": {"f44f21": [activated([{"sacrifice": {"what": every(LAND, SNOW)}}], {"return_to_hand": "this"}, **{"from": "graveyard"})]},
    "Amplifire": {"e12c31": [when(UPKEEP, {"dig_until": {"until": CREATURE}}, modify("this", {"set_pt": [{"times": [2, {"power_of": "last"}]}, {"times": [2, {"toughness_of": "last"}]}]}, until="your_next_turn"), {"put_on_library": {"what": "dug", "bottom": True, "random": True}})]},
    "Ballroom Brawlers": {"1c083b": [when({"attacks": "this"}, *one_of(("first strike", {"add_keyword": "first_strike"}), ("lifelink", {"add_keyword": "lifelink"}), what={"together": ["this", FIRST]}), targets=[permanent(CREATURE, YOURS, "other", min=0)])]},
    "Gaze of the Gorgon": {"69257a": body({"regenerate": FIRST}, {"later": {"when": AT_END_OF_COMBAT, "until": "end_of_turn", "do": [{"destroy": blocked_or_blocked_by(FIRST)}]}}, targets=[permanent(CREATURE)])},
    "East-Mark Cavalier": {"0a7530": [when({"is_dealt": {"what": {"any_of": [{"subtype": "Goblin"}, {"subtype": "Orc"}]}, "by": "this"}}, {"destroy": "that"})]},
    "Baleful Stare": {"6ec96e": body({"reveal": hand_of(FIRST)}, {"draw": {"count": {"count_sel": hand_of(FIRST, {"any_of": [{"subtype": "Mountain"}, {"color": "R"}]})}}}, targets=[AN_OPPONENT])},
    "Reveka, Wizard Savant": {"6441c0": [activated(["tap"], {"damage": {"amount": 2, "to": FIRST}}, {"stays_tapped": "this"}, targets=[target("any_target")])]},
    "So Tiny": {"d1943e": [static("host", {"add_pt": [{"if": {"is": {"at_least": [{"count_sel": cards("graveyard", "any", HOSTS_PLAYER)}, 7]}, "then": -6, "else": -2}}, 0]})]},
    "Those Old Scientists": {"406bcd": [when({"chapter": [3]}, {"shuffle_into_library": FIRST}, targets=[up_to_graves(2)])]},
    "Turn the Earth": {"959af6": body({"shuffle_into_library": FIRST}, {"gain_life": {"amount": 2}}, targets=[up_to_graves(3)])},
    "Gaze of Pain": {"aa20cf": body({"later": {"when": {"unblocked": every(CREATURE, YOURS)}, "every": True, "until": "end_of_turn", "targets": [permanent(CREATURE)], "do": [
        {"may": {"do": [{"damage": {"amount": {"power_of": "that"}, "to": FIRST, "from": "that"}}, modify("that", {"rule": "no_combat_damage"})]}}]}})},
    "Turtle Tracks": {"650206": body({"may": {"who": FIRST, "do": [{"search": {"who": "that_player", "what": BASIC_LAND, "to": "battlefield"}}]}}, targets=[target({"player": "any"}, min=0, max=99)])},
    "Grim Captain's Call": {"1e52ae": body(*(x for k in ("Pirate", "Vampire", "Dinosaur", "Merfolk") for x in ({"pick": {"from": cards("graveyard", {"subtype": k})}}, {"return_to_hand": "picked"})))},
    "MACH-1, Swooping Scoundrel": {"a071cd": [when({"any_of": [{"enters": "this"}, {"gains_life": "you"}]}, {"surveil": 1}, **{"once_per_turn": True})]},
    "Tezzeret's Gatebreaker": {"b17f67": [when({"enters": "this"}, {"pick": {"from": top(5), "what": {"any_of": [{"color": "U"}, ARTIFACT]}, "up_to": True, "reveal": True}}, {"return_to_hand": "picked"}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}})]},
    "Choking Sands": {"5eae89": body({"destroy": FIRST}, {"if": {"is": {"matches": [FIRST, {"not": {"supertype": "basic"}}]}, "then": [{"damage": {"amount": 2, "to": {"controller_of": FIRST}}}]}}, targets=[permanent(LAND, {"not": {"subtype": "Swamp"}})])},
    "Salt Vampire": {"eeec80": [when({"enters": "this"}, {"look_at": hand_of(FIRST)}, {"pick": {"from": hand_of(FIRST, NONLAND), "up_to": True}}, {"exile": "picked"},
        {"if": {"is": {"at_least": [{"count_sel": "moved"}, 1]}, "then": [{"draw": {"who": FIRST}}]}}, targets=[AN_OPPONENT])]},
    "Angry Mob": {"6a3194": [static("this", {"define_pt": [MOB, MOB]})]},
    "Dominaria's Judgment": {"bd985c": body(*({"if": {"is": have({"subtype": k}), "then": [modify({"each": every(CREATURE, YOURS)}, {"add_keyword": {"protection": {"color": c}}})]}} for k, c in zip(BASIC_TYPES, "WUBRG")))},
    "Landscaper Colos": {"583b46": [when({"enters": "this"}, {"put_on_library": {"what": FIRST, "bottom": True}}, targets=[target({"card_in": {"zone": "graveyard", "filter": {"owner": "opponent"}}})])]},
    "Purifying Dragon": {"12eb4f": [when({"attacks": "this"}, {"damage": {"amount": {"if": {"is": {"matches": [FIRST, {"subtype": "Zombie"}]}, "then": 2, "else": 1}}, "to": FIRST}}, targets=[permanent(CREATURE, {"controlled_by": {"defending": "this"}})])]},
    "Crown of the Ages": {"4c74ee": [activated([{"mana": "{4}"}, "tap"], {"pick": {"from": {"each": every(CREATURE, {"enchantable_by": FIRST}, {"not": {"has_attached": {"is": FIRST}}})}}}, {"attach": {"what": FIRST, "to": "picked"}},
        targets=[permanent({"subtype": "Aura"}, {"attached_to": EACH_CREATURE})])]},
    "Revealing Wind": {"c127f4": body("prevent_all_combat_damage", {"may": {"do": [{"look_at": {"each": every(CREATURE, "face_down", {"any_of": ["attacking", "blocking"]})}}]}})},
    "Liability": {"a4f6e3": [when({"dies": {"not": "token"}}, {"lose_life": {"who": {"owner_of": "that"}, "amount": 1}})]},
    "Magnanimous Magistrate": {"6e2eb5": [when({"dies": every(CREATURE, YOURS, "other", {"not": "token"})}, {"pay": {"cost": [{"remove_counters": {"kind": "reprieve", "count": {"mana_value_of": "that"}}}], "then": [{"put_onto_battlefield": {"what": "that"}}]}},
        **{"if": {"matches": ["that", {"mana_value_at_least": 1}]}})]},
    "Disciple of Phenax": {"71f19f": [when({"enters": "this"}, {"pick": {"who": FIRST, "from": hand_of(FIRST), "count": {"devotion": ["B"]}, "reveal": True}}, {"pick": {"from": "picked"}}, {"discard_cards": "picked"}, targets=[ANY_PLAYER])]},
    "Liliana's Defeat": {"0685cd": body({"destroy": FIRST}, {"if": {"is": {"matches": [FIRST, every({"type": "planeswalker"}, {"subtype": "Liliana"})]}, "then": [{"lose_life": {"who": {"controller_of": FIRST}, "amount": 3}}]}},
        targets=[permanent({"color": "B"}, {"any_of": [CREATURE, {"type": "planeswalker"}]})])},
    "Nettling Imp": {"187d47": [activated(["tap"], modify(FIRST, {"rule": "must_attack"}), {"later": {"when": EACH_END_STEP, "if": {"not": {"matches": [FIRST, {"this_turn": {"attacks": "any"}}]}}, "do": [{"destroy": FIRST}]}},
        targets=[permanent(CREATURE, {"not": {"subtype": "Wall"}}, {"controlled_by": ACTIVE}, {"not": "newly_controlled"})], **{"if": {"all": [{"not": "your_turn"}, {"during": ["upkeep", "draw", "precombat_main", "begin_combat"]}]}})]},
    "Aura Barbs": {"9e72a3": body({"for_each": {"of": {"each": ENCHANTMENT}, "do": [{"damage": {"amount": 2, "from": "that", "to": {"controller_of": "that"}}}]}},
        {"for_each": {"of": {"each": every({"subtype": "Aura"}, {"attached_to": EACH_CREATURE})}, "do": [{"damage": {"amount": 2, "from": "that", "to": {"each": {"has_attached": {"is": "that"}}}}}]}})},
    "Jean-Luc, Mon Capitaine": {"9cca65": [static(every({"subtype": "Faerie"}, YOURS), {"enters_with": {"counters": [["+1/+1", {"kinds": {"of": {"each": every(CREATURE, YOURS, {"not": {"subtype": "Borg"}})}, "what": "creature_type"}}]]}})]},
    "Neverending Torment": {"a2ffd9": body({"pick": {"from": cards("library", "any", FIRST), "count": {"hand_size_of": "you"}, "search": True}}, {"exile": "picked"}, {"shuffle": FIRST}, targets=[ANY_PLAYER])},
    "Weathered Bodyguards": {"e037da": [{"change_damage": {"from": every(CREATURE, "unblocked"), "to": "you", "combat": True, "onto": "this", "if": {"matches": ["this", {"not": "tapped"}]}}}]},
    "Cone of Flame": {"786f6d": body(*({"damage": {"amount": i + 1, "to": {"target": i}}} for i in range(3)), targets=[target("any_target"), target("any_target", another=True), target("any_target", another=True)])},
    "Stronghold Gambit": {"db581b": body({"pick": {"who": "each_player", "from": cards("hand", "any", "that_player")}}, {"reveal": "picked"}, {"put_onto_battlefield": {"what": {"among": {"those": "picked", "what": every(CREATURE,
        {"mana_value_at_most": {"least": {"of": {"among": {"those": "picked", "what": CREATURE}}, "what": "mana_value"}}})}}}})},
    "Proclamation of Rebirth": {"850a27": [activated([{"mana": "{5}{W}"}], {"put_onto_battlefield": {"what": FIRST}}, targets=[grave(CREATURE, {"mana_value_at_most": 1})],
        **{"called": "forecast", "once_per_turn": True, "from": "hand", "if": {"all": ["your_turn", {"during": ["upkeep"]}]}})]},
    "Arashin War Beast": {"e58bb3": [when({"is_dealt": {"what": every(CREATURE, "blocking"), "by": "this", "combat_only": True}}, {"manifest": {"what": top()}}, **{"one_or_more": True})]},
    "Drop of Honey": {"d3bde4": [when(UPKEEP, *WEAKEST)]},
    "Porphyry Nodes": {"d3bde4": [when(UPKEEP, *WEAKEST)]},
    "Minion of the Wastes": {"feaadf": [{"as_enters": [{"choose": {"what": {"number": [0, {"life_of": "you"}]}}}, {"lose_life": {"amount": "chosen_number"}}]}], "f32e13": [static("this", {"define_pt": ["chosen_number", "chosen_number"]})]},
    "Infectious Rage": {"220c25": [when({"dies": "host"}, {"pick": {"from": {"each": every(CREATURE, {"enchantable_by": "this"})}, "random": True}}, {"put_onto_battlefield": {"what": "this", "attached_to": "picked"}})]},
    "Expedition Lookout": {"71259a": [static("this", {"rule": "ignores_defender"}, {"rule": "cant_be_blocked"}, **{"if": {"any_player": ["each_opponent", {"at_least": [{"count_sel": cards("graveyard", "any", "that_player")}, 8]}]}})]},
    "Aura Graft": {"654b94": body(modify(FIRST, "gain_control", until="forever"), {"pick": {"from": {"each": {"all": [{"enchantable_by": FIRST}, {"not": {"has_attached": {"is": FIRST}}}]}}}}, {"attach": {"what": FIRST, "to": "picked"}},
        targets=[permanent({"subtype": "Aura"}, {"attached_to": {"each": "any"}})])},
    "Sovereigns of Lost Alara": {"7e2e0e": [when({"attacks_alone": every(CREATURE, YOURS)}, {"may": {"do": [{"pick": {"from": cards("library", {"could_enchant": "that"}), "search": True}}, {"put_onto_battlefield": {"what": "picked", "attached_to": "that"}}, {"shuffle": "you"}]}})]},
    "Auratouched Mage": {"deca11": [when({"enters": "this"}, {"pick": {"from": cards("library"), "search": True, "reveal": True, "what": {"could_enchant": "this"}}}, {"if": {"is": {"matches": ["this", "on_battlefield"]},
        "then": [{"put_onto_battlefield": {"what": "picked", "attached_to": "this"}}], "else": [{"return_to_hand": "picked"}]}}, {"shuffle": "you"})]},
    "Bruna, Light of Alabaster": {"12ef8b": [when({"any_of": [{"attacks": "this"}, {"blocks": "this"}]}, {"pick": {"from": {"each": {"could_enchant": "this"}}, "any_number": True}}, {"attach": {"what": "picked", "to": "this"}},
        {"pick": {"from": {"together": [cards("graveyard", {"could_enchant": "this"}), cards("hand", {"could_enchant": "this"})]}, "any_number": True}}, {"put_onto_battlefield": {"what": "picked", "attached_to": "this"}})]},
    "Sigil Blessing": {"db12c1": body(modify(FIRST, {"add_pt": [3, 3]}), modify({"each": every(CREATURE, YOURS, {"not": {"is": FIRST}})}, {"add_pt": [1, 1]}), targets=[permanent(CREATURE, YOURS)])},
    "Juxtapose": {"a6a694": body(*(x for k in (CREATURE, ARTIFACT) for x in ({"pick": {"who": {"together": ["you", FIRST]}, "from": {"each": every(k, {"controlled_by": "that_player"},
        {"mana_value_at_least": {"greatest": {"of": {"each": every(k, {"controlled_by": "that_player"})}, "what": "mana_value"}}})}}}, {"exchange_control": ["picked"]})), targets=[ANY_PLAYER])},
    "Quantum Reduction": {"9cb51c": [{"card": {"ways": [{"name": "flash", "flash": True, "cost": [{"mana": "{1}{U}"}, {"tap_others": {"what": CREATURE, "count": 0, "power": 2}}]}]}}]},
    "Planeswalker's Mischief": {"923668": [activated([{"mana": "{3}{U}"}], {"pick": {"from": hand_of(FIRST), "random": True, "reveal": True}}, {"if": {"is": {"matches": ["picked", INSTANT_OR_SORCERY]}, "then": [
        {"exile": "picked"}, {"may_play": {"what": "last", "free": True, "until": "forever", "only_cast": True}},
        {"later": {"when": EACH_END_STEP, "do": [{"return_to_hand": "last"}]}}]}}, targets=[AN_OPPONENT], **{"sorcery_speed": True})]},
    "Case File Auditor": {"783c10": [when({"any_of": [{"enters": "this"}, {"becomes": {"what": every({"subtype": "Case"}, YOURS), "word": "solved"}}]}, {"pick": {"from": top(6), "what": ENCHANTMENT, "up_to": True, "reveal": True}},
        {"return_to_hand": "picked"}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}})], "d61461": [{"any_mana": {"any": "color", "on": {"spell": {"subtype": "Case"}}}}]},
    "Bronze Horse": {"235e5b": [{"change_damage": {"from": {"targets": {"permanent": {"is": "this"}}}, "to": {"permanents": "this"}, "prevent": "that_much", "if": have(OTHER_CREATURE)}}]},
    "Regenerate": {"9e2437": body({"regenerate": FIRST}, targets=[permanent(CREATURE)])},
    "Hedron Blade": {"3f119d": [when({"blocked_by": {"who": "host", "by": every(CREATURE, "colorless")}}, modify("host", {"add_keyword": "deathtouch"}), **{"one_or_more": True})]},
    "Mask of the Mimic": {"70b231": body({"pick": {"from": cards("library", {"shares": {"what": "name", "with": FIRST}}), "search": True}}, {"put_onto_battlefield": {"what": "picked"}}, {"shuffle": "you"}, targets=[permanent(CREATURE, {"not": "token"})])},
    "Grave Consequences": {"36dd9b": body({"pick": {"who": "each_player", "from": cards("graveyard", "any", "that_player"), "any_number": True}}, {"exile": "picked"},
        {"for_each": {"of": "each_player", "do": [{"lose_life": {"who": "that_player", "amount": {"count_sel": cards("graveyard", "any", "that_player")}}}]}}), "38c218": body({"draw": {}})},
    "Time to Reflect": {"ac461f": body({"exile": FIRST}, targets=[permanent(CREATURE, {"this_turn": meets("any", {"subtype": "Zombie"})})])},
    "Moonring Mirror": {"b09f76": [when(UPKEEP, {"may": {"do": [{"exile_face_down": {"what": hand_of("you")}}, {"return_to_hand": {"except": [cards("exile", "exiled_with_this"), "last"]}}]}})]},
    "Invasive Surgery": {"79337c": body({"counter": FIRST}, targets=[target({"spell": {"type": "sorcery"}})]), "c9c57c": body({"if": {"is": {"at_least": [{"kinds": {"of": cards("graveyard"), "what": "card_type"}}, 4]}, "then": [
        {"pick": {"from": {"together": [cards(z, "any", {"controller_of": FIRST}) for z in ("graveyard", "hand", "library")]}, "what": {"shares": {"what": "name", "with": FIRST}}, "search": True, "any_number": True}},
        {"exile": "last"}, {"shuffle": {"controller_of": FIRST}}]}})},
    "La Forge, Thoughtful as Ever": {"2cf848": [activated(["tap"], {"create_token": {"token": "1/1 blue Faerie creature token with flying", "count": {"count": every(YOURS, {"this_turn": {"gets_counters": {"what": "any", "by": "you"}}})}}})]},
    "Pack Hunt": {"ce61d9": body({"pick": {"from": cards("library", {"shares": {"what": "name", "with": FIRST}}), "count": 3, "up_to": True, "search": True, "reveal": True}}, {"return_to_hand": "picked"}, {"shuffle": "you"}, targets=[permanent(CREATURE)])},
    "Widespread Panic": {"fbd255": [when({"caused": {"event": {"shuffles": "any"}}}, {"pick": {"who": "that_player", "from": hand_of("that_player")}}, {"put_on_library": {"what": "picked"}})]},
    "Devout Decree": {"d21d3c": body({"exile": FIRST}, {"scry": 1}, targets=[permanent({"any_of": [CREATURE, {"type": "planeswalker"}]}, {"any_of": [{"color": "B"}, {"color": "R"}]})])},
    "Stadium Vendors": {"30d0c2": [when({"enters": "this"}, {"choose": {"what": {"player": "each_player"}}}, {"add_mana": {"who": "chosen_player", "mana": ["{%s}{%s}" % (c, c) for c in "WUBRG"]}})]},
    "Living Lore": {"5c803b": [{"as_enters": [{"pick": {"from": cards("graveyard", INSTANT_OR_SORCERY)}}, {"exile": "picked"}]}], "198437": [static("this", {"define_pt": [{"mana_value_of": WITH_THIS}] * 2})],
        "3db33f": [when({"deals_damage": {"source": "this", "to": "anything", "combat_only": True}}, {"may": {"do": [{"sacrifice_objects": "this"}, {"cast": {"what": WITH_THIS, "free": True}}]}})]},
    "Shuriken": {"2903ac": [static("host", {"add_ability": activated(["tap", {"unattach": {"what": {"is": "giver"}}}], {"damage": {"amount": 2, "to": FIRST, "from": "giver"}},
        {"if": {"is": {"not": {"matches": ["this", {"subtype": "Ninja"}]}}, "then": [{"give_control": {"what": "giver", "to": {"controller_of": FIRST}, "until": "forever"}}]}}, targets=[permanent(CREATURE)])})]},
    "Blaze of Glory": {"37d06f": body(modify(FIRST, {"block_more": 99}, {"combat": {"must_block": {"each": "attacking"}}}), targets=[permanent(CREATURE, {"controlled_by": DEFENDING_PLAYER})])},
    "Booby Trap": {"f5380c": [rules({"instead_of_draw": {"do": [{"draw": {"who": "that_player"}}, {"reveal": "drawn"}]}}, who="chosen_player")], "f28dca": [when({"draws": "any"}, {"sacrifice_objects": "this"}, {"if": {"is": "done", "then": [{"damage": {"amount": 10, "to": "chosen_player"}}]}}, **{"while": {"all": [{"matches": ["that", {"chosen": "name"}]}, {"are_among": ["that_player", "chosen_player"]}]}})]},
    "Proft, Sinister Mastermind": {"fbadb2": [{"card": {"cast_if": THRESHOLD}}]},
    "Magus of the Mind": {"99c454": [activated([{"mana": "{U}"}, "tap", "sacrifice_this"], {"shuffle": "you"}, {"exile": top({"plus": [1, {"happened": {"casts_spell": {"who": "any"}}}]})}, {"may_play": {"what": "last", "free": True}})]},
    "Nature's Wrath": {"4d1d0b": [natures_wrath("Island", "U")], "6b90ab": [natures_wrath("Swamp", "B")]},
    "Spara's Adjudicators": {"955a87": until_cast("{G}", "{W}", "{U}")},
    "Masked Bandits": {"f4f7bc": until_cast("{B}", "{R}", "{G}")},
    "Retaliate": {"281e17": body({"destroy": {"each": every(CREATURE, {"where": {"at_least": [{"happened": {"deals_damage": {"source": {"is": "whom"}, "to": "you"}}}, 1]}})}})},
    "Expel the Unworthy": {"3e06e6": body({"exile": FIRST}, {"gain_life": {"who": {"controller_of": FIRST}, "amount": {"mana_value_of": FIRST}}}, targets=[permanent(CREATURE, {"any_of": [{"mana_value_at_most": 3}, {"where": "kicked"}]})])},
    "Void": {"15177c": body({"choose": {"what": {"number": [0, 20]}}}, {"destroy": {"each": every({"any_of": [ARTIFACT, CREATURE]}, CHOSEN_VALUE)}}, {"reveal": hand_of(FIRST)},
        {"discard_cards": hand_of(FIRST, every(NONLAND, CHOSEN_VALUE))}, targets=[ANY_PLAYER])},
    "Minion of Leshrac": {"a55f1e": [when(UPKEEP, {"pay": {"cost": [{"sacrifice": {"what": every(CREATURE, "other")}}], "else": [{"damage": {"amount": 5, "to": "you"}}, {"if": {"is": {"at_least": [{"done_to": "you"}, 1]}, "then": [{"tap": "this"}]}}]}})]},
    "Slow Motion": {"cfc638": [when(EACH_UPKEEP, {"pay": {"who": HOSTS_PLAYER, "cost": "{2}", "else": [{"controller_sacrifices": "host"}]}}, **HOSTS_UPKEEP)]},
    "Mark of Eviction": {"0c321d": [when(UPKEEP, {"return_to_hand": {"together": ["host", {"each": every({"subtype": "Aura"}, {"attached_to": "host"})}]}})]},
    "Wormfang Drake": {"b53964": [when({"enters": "this"}, {"pay": {"cost": [{"exile": {"what": every(CREATURE, "other"), "from": "battlefield"}}], "else": [{"sacrifice_objects": "this"}]}})]},
    "Agency Outfitter": {"aa9418": [when({"enters": "this"}, {"may": {"do": [{"pick": {"from": {"together": [cards(z) for z in ("graveyard", "hand", "library")]}, "what": {"any_of": [{"named": n} for n in ("Magnifying Glass", "Thinking Cap")]},
        "count": 2, "up_to": True, "limit": {"different": "name"}, "search": True}}, {"put_onto_battlefield": {"what": "picked"}}, {"shuffle": "searched"}]}})]},
    "Brothers Yamazaki": {"334d04": [rules({"no_legend_rule": {"named": "Brothers Yamazaki"}}, who="each_player", **{"if": {"all": equal({"count": {"named": "Brothers Yamazaki"}}, 2)}})],
        "100723": [static(every({"named": "Brothers Yamazaki"}, CREATURE, "other"), {"add_pt": [2, 2]}, {"add_keyword": "haste"})]},
    "Dawnglow Infusion": {"3b0994": body(*({"if": {"is": spent(c), "then": [{"gain_life": {"amount": "x"}}]}} for c in "GW"))},
    "Bösium Strip": {"be2f93": [activated([{"mana": "{3}"}, "tap"], {"rules_for": {"rules": [{"may_play": {"from": "graveyard", "what": every(INSTANT_OR_SORCERY, {"is": {"top_of_graveyard": {"who": "you"}}}), "exile_after": True}}]}})]},
    "Gate Smasher": {"85ce5a": [static("this", {"attached_only_to": every(CREATURE, {"not": {"toughness_at_most": 3}})})]},
    "Danitha, Spear of Agony": {"42a7a2": [when({"casts_spell": {"what": {"any_of": [{"targets": {"player": "opponent"}}, {"targets": {"permanent": every(CREATURE, THEIRS)}}]}}}, {"put_counters": {"on": "this", "kind": "+1/+1"}})]},
    "Ruin in Their Wake": {"3af991": body({"pick": {"from": cards("library", BASIC_LAND), "search": True, "reveal": True}}, {"if": {"is": have({"named": "Wastes"}), "then": [
        {"may": {"do": [{"put_onto_battlefield": {"what": "picked", "tapped": True}}], "otherwise": [{"return_to_hand": "picked"}]}}], "else": [{"return_to_hand": "picked"}]}}, {"shuffle": "you"})},
    "Quicksilver Dragon": {"46e05b": [activated([{"mana": "{U}"}], {"if": {"is": {"matches": [FIRST, every("single_target", {"targets": {"permanent": {"is": "this"}}})]}, "then": [
        {"pick": {"from": {"each": every(CREATURE, "other")}}}, {"change_targets": {"of": FIRST, "to": "picked"}}]}}, targets=[target({"spell": "any"})])]},
    "The Fall of Kroog": {"d6ae44": body({"destroy": SECOND}, {"damage": {"amount": 3, "to": FIRST}}, {"damage": {"amount": 1, "to": THEIR_CREATURES}}, targets=[AN_OPPONENT, permanent(LAND, {"controlled_by": FIRST})])},
    "Terminal Criticism": {"43b21a": body({"destroy": FIRST}, {"gain_life": {"amount": 1}}, targets=[permanent({"any_of": [CREATURE, {"type": "planeswalker"}]}, {"any_of": [{"color": "U"}, {"color": "R"}]})])},
    "Aether Rift": {"537209": [when(UPKEEP, {"discard": {"random": True}}, {"if": {"is": {"at_least": [{"count_sel": {"among": {"those": "moved", "what": CREATURE}}}, 1]}, "then": [
        {"pay": {"who": "each_player", "cost": [{"pay_life": 5}]}}, {"if": {"is": {"not": SOMEBODY}, "then": [{"put_onto_battlefield": {"what": {"among": {"those": "moved", "what": CREATURE}}}}]}}]}})]},
    "Imaginary Threats": {"818ee0": body(modify({"each": every(CREATURE, {"controlled_by": FIRST})}, {"rule": "must_attack"}), {"keep_tapped": {"who": FIRST, "what": CREATURE}}, targets=[AN_OPPONENT])},
    "Corpseweft": {"8c6575": [activated([{"mana": "{1}{B}"}, {"exile": {"what": CREATURE, "from": "graveyard", "count": "x"}}, "nonzero_x"], {"create_token": {"token": "0/0 black Zombie Horror creature token", "except": [{"set_pt": [{"times": [2, "x"]}] * 2}], "tapped": True}})]},
    "Descendant of Soramaro": {"21ac45": [activated([{"mana": "{1}{U}"}], {"put_on_library": {"what": top({"hand_size_of": "you"}), "ordered": True}})]},
    "Blow Your House Down": {"bf92be": body(modify(FIRST, {"rule": "cant_block"}), {"destroy": {"among": {"those": FIRST, "what": {"subtype": "Wall"}}}}, targets=[permanent(CREATURE, min=0, max=3)])},
    "Crowd of True Believers": {"b9ce86": [activated(["tap"], modify(FIRST, {"add_pt": [1, 0]}), {"gain_life": {"amount": 1}}, targets=[permanent(CREATURE, YOURS, "attacking", {"where": {"at_least": [1, {"count": every(CREATURE, "attacking")}]}})])]},
    "Gideon's Triumph": {"b51803": body({"sacrifice": {"who": FIRST, "what": every(CREATURE, {"this_turn": {"any_of": [{"attacks": "any"}, {"blocks": "any"}]}}), "count": {"if": {"is": have({"subtype": "Gideon"}), "then": 2, "else": 1}}}}, targets=[AN_OPPONENT])},
    "Astral Confrontation": {"2e9e64": [{"change_cost": {"spells": "this", "by": -1, "times": {"count_sel": players({"at_least": [{"count": every("attacking", YOURS, {"attacking_player": "whom"})}, 1]}, "each_opponent")}}}]},
    "Snarl Song": {"eb7773": body({"create_token": {"token": "0/0 green and blue Fractal creature token", "count": 2}}, {"put_counters": {"on": "last", "kind": "+1/+1", "count": "colors_spent"}}, {"gain_life": {"amount": "colors_spent"}})},
    "Thought Prison": {"86337e": [when({"casts_spell": {"who": "any", "what": {"any_of": [{"shares": {"what": q, "with": WITH_THIS}} for q in ("color", "mana_value")]}}}, {"damage": {"amount": 2, "to": "that_player"}})]},
    "Coralhelm Chronicler": {"4ab873": [when({"enters": "this"}, {"pick": {"from": top(5), "what": {"has_keyword": "kicker"}, "up_to": True, "reveal": True}}, {"return_to_hand": "picked"}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}})]},
    "Tribble Cluster": {"dab1f1": [when({"dies": "this"}, {"create_token": {"token": "1/1 white Tribble creature token with \"This token can't block.\"", "count": {"power_of": "this"}}})]},
    "Arrow Storm": {"031f72": [], "67957e": body({"if": {"is": {"at_least": [{"happened": {"attack_with": {}}}, 1]}, "then": [{"damage": {"amount": 5, "to": FIRST, "for_sure": True}}], "else": [{"damage": {"amount": 4, "to": FIRST}}]}}, targets=[target("any_target")])},
    "Cerebral Eruption": {"d5f314": body({"reveal": top(1, FIRST)}, {"damage": {"amount": {"mana_value_of": "last"}, "to": {"together": [FIRST, THEIR_CREATURES]}}}, {"if": {"is": {"matches": ["last", LAND]}, "then": [{"return_to_hand": "this"}]}}, targets=[AN_OPPONENT])},
    "Mishra's Domination": {"5805c7": [static("host", {"add_pt": [2, 2]}, **{"if": {"matches": ["host", YOURS]}}), static("host", {"rule": "cant_block"}, **{"if": {"not": {"matches": ["host", YOURS]}}})]},
    "Spin into Myth": {"071375": body({"put_on_library": {"what": FIRST}}, *fateseal(2), targets=[permanent(CREATURE)])},
    "Bind the Monster": {"f31ced": [when({"enters": "this"}, {"tap": "host"}, {"damage": {"amount": {"power_of": "host"}, "to": "you", "from": "host"}})]},
    "Elemental Expressionist": {"e27ec6": [when({"any_of": [{"casts_spell": {"what": INSTANT_OR_SORCERY, "copies": True}}]}, modify(FIRST, {"rule": "exiled_instead_of_leaving"}, {"add_ability": when({"moves": {"what": "this", "from": "battlefield", "to": "exile"}}, {"create_token": {"token": "4/4 blue and red Elemental creature token"}})}),
        targets=[permanent(CREATURE, YOURS)])]},
    "Flourishing Grapple": {"b12575": body(modify(FIRST, "lose_all_abilities"), {"damage": {"amount": {"power_of": SECOND}, "to": FIRST, "from": SECOND}}, targets=[permanent({"any_of": [CREATURE, {"type": "planeswalker"}]}, THEIRS, {"any_of": [{"color": "R"}, {"color": "W"}]}), permanent(CREATURE, YOURS)])},
    "Krovikan Sorcerer": {"4ffe85": [activated(["tap", {"discard": {"what": {"color": "B"}}}], {"draw": {"count": 2}}, {"pick": {"from": "drawn"}}, {"discard_cards": "picked"})]},
    "Specter of Mortality": {"4e910a": [when({"enters": "this"}, {"pick": {"from": cards("graveyard", CREATURE), "any_number": True}}, {"exile": "picked"}, {"if": {"is": {"at_least": [{"count_sel": "moved"}, 1]}, "then": [
        {"when_you_do": body(modify({"each": every(CREATURE, "other")}, {"add_pt": [{"times": [-1, {"count_sel": "moved"}]}] * 2}))}]}})]},
    "Selective Snare": {"ff2ef3": body({"return_to_hand": FIRST}, targets=[permanent(CREATURE, min="x", max="x", limit={"same": "creature_type"})])},
    "Hubris": {"127a3a": body({"return_to_hand": {"together": [FIRST, {"each": every({"subtype": "Aura"}, {"attached_to": FIRST})}]}}, targets=[permanent(CREATURE)])},
    "Aspect of Wolf": {"9beee1": [static("host", {"add_pt": [{"half": {"of": {"count": every({"subtype": "Forest"}, YOURS)}, **({"rounded_up": True} if up else {})}} for up in (False, True)]})]},
    "Norritt": {"f0dc0d": [activated(["tap"], modify(FIRST, {"rule": "must_attack"}), {"later": {"when": EACH_END_STEP, "if": {"not": {"matches": [FIRST, {"this_turn": {"attacks": "any"}}]}}, "do": [{"destroy": FIRST}]}},
        targets=[permanent(CREATURE, {"not": {"subtype": "Wall"}}, {"controlled_by": ACTIVE}, {"not": "newly_controlled"})], **{"if": {"during": ["upkeep", "draw", "precombat_main", "begin_combat"]}})]},
    "Mister Immortal": {"dc5509": [activated([{"mana": "{2}{G}"}], {"put_onto_battlefield": {"what": "this", "tapped": True}}, **{"from": z}) for z in ("graveyard", "exile")]},
    "Groom's Finery": {"285af4": [static("host", {"add_pt": [2, 0]}), static("host", {"add_pt": [0, 2]}, {"add_keyword": "deathtouch"}, **{"if": {"at_least": [{"count": every({"named": "Bride's Gown"}, {"subtype": "Equipment"}, {"attached_to": {"each": every(CREATURE, YOURS)}})}, 1]}})]},
    "Junkyo Bell": {"69bf02": [when(UPKEEP, {"may": {"do": [modify(FIRST, {"add_pt": [{"count": every(CREATURE, YOURS)}] * 2}), {"later": {"when": EACH_END_STEP, "do": [{"sacrifice_objects": FIRST}]}}]}}, targets=[permanent(CREATURE, YOURS)])]},
    "Wave of Indifference": {"2f5351": body(modify(FIRST, {"rule": "cant_block"}), targets=[permanent(CREATURE, min="x", max="x")])},
    "Govern the Guildless": {"4c79c7": [activated([{"mana": "{1}{U}"}], {"choose": {"what": "color", "or_more": True}}, modify(FIRST, {"chosen": "set_color"}), targets=[permanent(CREATURE)],
        **{"called": "forecast", "once_per_turn": True, "from": "hand", "if": {"all": ["your_turn", {"during": ["upkeep"]}]}})]},
    "Alaborn Zealot": {"d39b8b": [when({"blocks_one": {"who": "this", "what": CREATURE}}, {"destroy": {"together": ["this", "that"]}})]},
    "Alpine Houndmaster": {"570d69": [when({"enters": "this"}, {"may": {"do": [{"pick": {"from": cards("library", {"any_of": [{"named": n} for n in ("Alpine Watchdog", "Igneous Cur")]}), "count": 2, "up_to": True,
        "limit": {"different": "name"}, "search": True, "reveal": True}}, {"return_to_hand": "picked"}, {"shuffle": "you"}]}})]},
    "Reflective Golem": {"47c046": [when({"casts_spell": {"what": every(INSTANT_OR_SORCERY, {"targets_only": {"permanent": {"is": "this"}}})}}, {"pay": {"cost": "{2}", "then": [{"copy_spell": {"what": "that", "new_targets": True}}]}})]},
    "Enchantment Alteration": {"93ed6e": body({"pick": {"from": {"each": every({"enchantable_by": FIRST}, {"not": {"has_attached": {"is": FIRST}}}, {"any_of": [
        every(k, {"where": {"at_least": [{"count": every(k, {"has_attached": {"is": FIRST}})}, 1]}}) for k in (CREATURE, LAND)]})}}}, {"attach": {"what": FIRST, "to": "picked"}},
        targets=[permanent({"subtype": "Aura"}, {"attached_to": {"each": {"any_of": [CREATURE, LAND]}}})])},
    "Magnetic Mountain": {"cb6e72": [when(EACH_UPKEEP, {"pick": {"who": "that_player", "from": {"each": every(CREATURE, {"color": "U"}, "tapped", {"controlled_by": "that_player"})}, "any_number": True}},
        {"pay": {"who": "that_player", "cost": "{4}", "times": {"count_sel": "picked"}, "then": [{"untap": "picked"}]}})]},
    "Gnostro, Voice of the Crags": {"be9807": [{"activated": {"cost": ["tap"], "do": {"modes": [body({"scry": CAST_NOW}), body({"damage": {"amount": CAST_NOW, "to": FIRST}}, targets=[permanent(CREATURE)]), body({"gain_life": {"amount": CAST_NOW}})]}}}]},
    "Moonhold": {"4c6533": body({"if": {"is": spent("R"), "then": [{"rules_for": {"who": FIRST, "rules": ["cant_play_lands"]}}]}}, {"if": {"is": spent("W"), "then": [{"rules_for": {"who": FIRST, "rules": [{"cant_cast": {"what": CREATURE}}]}}]}}, targets=[ANY_PLAYER])},
    "Thijarian Witness": {"e41d0b": [when({"dies": every(CREATURE, "other", {"marked": "fights alone"})}, {"exile": "that"}, {"action": "investigate"}),
        static(every(CREATURE, {"any_of": [{"all": [how, {"where": {"at_least": [1, {"count": every(CREATURE, how)}]}}]} for how in ("attacking", "blocking")]}), {"mark": "fights alone"})]},
    "Shadows' Verdict": {"6e49b2": body({"exile": {"together": [{"each": every(WALKER_TOO, {"mana_value_at_most": 3})}, cards("graveyard", every(WALKER_TOO, {"mana_value_at_most": 3}), "each_player")]}})},
    "Bogbrew Witch": {"0e32a0": [activated([{"mana": "{2}"}, "tap"], {"search": {"what": {"any_of": [{"named": "Festering Newt"}, {"named": "Bubbling Cauldron"}]}, "to": "battlefield", "tapped": True}})]},
    "Natural Balance": {"e7a2f5": body({"for_each": {"of": players({"at_least": [{"count": every(LAND, {"controlled_by": "whom"})}, 6]}, "each_player"), "do": [
        {"sacrifice": {"who": "that_player", "what": LAND, "count": minus({"count": every(LAND, {"controlled_by": "that_player"})}, 5)}}]}},
        {"for_each": {"of": players({"at_least": [4, {"count": every(LAND, {"controlled_by": "whom"})}]}, "each_player"), "do": [{"may": {"who": "that_player", "do": [
            {"pick": {"who": "that_player", "from": cards("library", BASIC_LAND, "that_player"), "count": {"plus": [5, {"times": [-1, {"count": every(LAND, {"controlled_by": "that_player"})}]}]}, "up_to": True, "search": True}},
            {"put_onto_battlefield": {"what": "picked"}}, {"shuffle": "that_player"}]}}]}})},
    "Fry": {"4ee7dc": body({"damage": {"amount": 5, "to": FIRST}}, targets=[permanent(WALKER_TOO, {"any_of": [{"color": "W"}, {"color": "U"}]})])},
    "The Promise of Kahless": {"225148": body({"pay": {"cost": [{"sacrifice": {"what": KLINGONS}}], "then": [{"put_onto_battlefield": {"what": cards("graveyard", every(CREATURE, KLINGONS, {"not": {"is": "paid"}}))}}]}})},
    "Swindler's Scheme": {"42fe0b": [when({"casts_spell": {"who": "opponent", "what": {"cast_from": ["hand"]}}}, {"may": {"do": [{"pick": {"from": top(), "all": True, "reveal": True}},
        {"if": {"is": {"matches": ["picked", {"shares": {"what": "card_type", "with": "that"}}]}, "then": [{"counter": "that"}, {"cast": {"who": "that_player", "what": "picked", "free": True}}]}}]}})]},
    "Silumgar Scavenger": {"896f5c": [when({"dies": OTHER_CREATURE}, {"put_counters": {"on": "this", "kind": "+1/+1"}}, {"if": {"is": {"at_least": [{"happened": {"does": {"what": "this", "word": "exploits", "to": {"is": "that"}}}}, 1]},
        "then": [modify("this", {"add_keyword": "haste"})]}})]},
    "To the Slaughter": {"85ddb8": body({"if": {"is": {"at_least": [{"kinds": {"of": cards("graveyard"), "what": "card_type"}}, 4]}, "then": [{"sacrifice": {"who": FIRST, "what": CREATURE}}, {"sacrifice": {"who": FIRST, "what": {"type": "planeswalker"}}}],
        "else": [{"sacrifice": {"who": FIRST, "what": WALKER_TOO}}]}}, targets=[ANY_PLAYER]), "22bec4": []},
    "Firespout": {"dc8406": body({"if": {"is": spent("R"), "then": [{"damage": {"amount": 3, "to": {"each": every(CREATURE, {"not": {"keyword": "flying"}})}}}]}},
        {"if": {"is": spent("G"), "then": [{"damage": {"amount": 3, "to": {"each": every(CREATURE, {"keyword": "flying"})}}}]}})},
    "Barrel Down Sokenzan": {"e35b6a": body({"pick": {"from": {"each": every({"subtype": "Mountain"}, YOURS)}, "any_number": True}}, {"return_to_hand": "picked"}, {"damage": {"amount": {"times": [2, {"count_sel": "moved"}]}, "to": FIRST}}, targets=[permanent(CREATURE)])},
    "Kianne, Dean of Substance": {"260dfe": [activated([{"mana": "{4}{G}"}], {"create_token": {"token": "0/0 green and blue Fractal creature token"}}, {"put_counters": {"on": "last", "kind": "+1/+1", "count": {"kinds": {"of": cards("exile", every(NONLAND, {"has_counter": "study"})), "what": "mana_value"}}}})]},
    "Imbraham, Dean of Theory": {"b20eb3": [activated([{"mana": "{X}{U}{U}"}, "tap"], {"exile": top("x")}, {"put_counters": {"on": "last", "kind": "study"}}, {"pick": {"from": cards("exile", {"has_counter": "study"}), "up_to": True}}, {"return_to_hand": "picked"})]},
    "Backslide": {"06143a": body({"turn_face_down": FIRST}, targets=[permanent(CREATURE, {"any_of": [{"has_keyword": "morph"}, {"has_keyword": "megamorph"}]})])},
    "Apathy": {"39e89d": [when(EACH_UPKEEP, {"pay": {"who": HOSTS_PLAYER, "cost": [{"discard": {"what": "any", "random": True}}], "then": [{"untap": "host"}]}}, **HOSTS_UPKEEP)]},
    "Wormfang Crab": {"4830f6": [when({"enters": "this"}, {"choose": {"what": {"player": "each_opponent"}}}, {"pick": {"who": "chosen_player", "from": {"each": every(YOURS, "other")}}}, {"exile": "picked"})]},
    "Bride's Gown": {"edfe12": equipped_pair("Groom's Finery", "first_strike")},
    "Bison Whistle": {"d0324d": [activated([{"mana": "{1}"}, "tap"], {"look_at": top()}, {"if": {"is": {"matches": ["last", {"subtype": "Bison"}]}, "then": [{"may": {"do": [{"put_onto_battlefield": {"what": "last"}}]}}]}},
        {"if": {"is": {"matches": ["last", every({"in_zone": "library"}, CREATURE)]}, "then": [{"may": {"do": [{"reveal": "last"}, {"return_to_hand": "last"}]}}]}},
        {"if": {"is": {"matches": ["last", every({"in_zone": "library"}, {"not": CREATURE})]}, "then": [{"may": {"do": [{"put_into_graveyard": "last"}]}}]}})]},
    "Infinite Diversity": {"4a13f4": body({"exile": FIRST}, {"copy_cards": {"what": "last", "count": FEDERATION}}, {"cast": {"what": "last", "free": True, "count": 99}}, {"exile": "this"}, targets=[grave(INSTANT_OR_SORCERY)])},
    "Overtaker": {"3ee3d1": [activated([{"mana": "{3}{U}"}, "tap", {"discard": {"what": "any"}}], {"untap": FIRST}, modify(FIRST, "gain_control", {"add_keyword": "haste"}), targets=[permanent(CREATURE)])]},
    "Sword-Point Diplomacy": {"796c57": body({"pick": {"from": top(3), "all": True, "reveal": True}}, {"for_each": {"of": "picked", "do": [{"pay": {"who": "each_opponent", "cost": [{"pay_life": 3}]}}, {"if": {"is": {"not": SOMEBODY}, "then": [{"return_to_hand": "that"}]}}]}},
        {"exile": {"among": {"those": "picked", "what": {"in_zone": "library"}}}})},
    "Klaw, Sonic Subjugator": {"229c43": [when({"enters": "this"}, {"pick": {"who": FIRST, "from": hand_of(FIRST), "count": {"plus": [1, {"count_sel": FALLEN_CREATURES}]}, "reveal": True}}, {"pick": {"from": "picked"}}, {"discard_cards": "picked"}, targets=[ANY_PLAYER])]},
    "Doomsday Specter": {"ce6caf": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"look_at": hand_of("that_player")}, {"pick": {"from": hand_of("that_player")}}, {"discard_cards": "picked"})]},
    "Worlds Within Worlds": {"91dd37": body({"exile": EACH_CREATURE}, {"pick": {"who": "each_player", "from": cards("hand", CREATURE, "that_player"), "any_number": True}}, {"put_onto_battlefield": {"what": "picked"}}, {"return_to_hand": WITH_THIS}, {"exile": "this"})},
    "Nourishing Shoal": {"9bb6c0": [{"card": {"ways": [{"name": "other cost", "cost": [{"exile": {"what": every({"color": "G"}, MANA_VALUE_X), "from": "hand"}}]}]}}]},
    "Vizkopa Confessor": {"a029b7": [when({"enters": "this"}, {"choose": {"what": {"number": [0, {"life_of": "you"}]}}}, {"lose_life": {"amount": "chosen_number"}}, {"pick": {"who": FIRST, "from": hand_of(FIRST), "count": "chosen_number", "reveal": True}},
        {"pick": {"from": "picked"}}, {"exile": "picked"}, targets=[AN_OPPONENT])]},
    "Musician": {"80346b": [activated(["tap"], {"put_counters": {"on": FIRST, "kind": "music"}}, {"if": {"is": {"not": {"matches": [FIRST, {"marked": "pays for music"}]}}, "then": [modify(FIRST, {"mark": "pays for music"}, {"add_ability": when(UPKEEP,
        {"pay": {"cost": "{1}", "times": {"counters_on": {"on": "this", "kind": "music"}}, "else": [{"destroy": "this"}]}})}, until="forever")]}}, targets=[permanent(CREATURE)])]},
    "Silence the Believers": {"4cb813": body({"exile": {"together": [FIRST, {"each": every({"subtype": "Aura"}, {"attached_to": FIRST})}]}}, targets=[permanent(CREATURE, min=0, max=99)])},
    "Rocket Launcher": {"d897e9": [activated([{"mana": "{2}"}], {"damage": {"amount": 1, "to": FIRST}}, {"later": {"when": EACH_END_STEP, "do": [{"destroy": "this"}]}}, targets=[target("any_target")], **{"if": {"matches": ["this", {"not": "newly_controlled"}]}})]},
    "Blade of the Swarm": {"0b338e": [{"triggered": {"when": {"enters": "this"}, "do": {"modes": [body({"put_counters": {"on": "this", "kind": "+1/+1", "count": 2}}),
        body({"put_on_library": {"what": FIRST, "bottom": True}}, targets=[target({"card_in": {"zone": "exile", "filter": {"has_keyword": "warp"}}})])]}}}]},
    "Grimoire Thief": {"fb79fe": [activated([{"mana": "{U}"}, "sacrifice_this"], {"turn_face_up": WITH_THIS}, {"counter": cards("stack", {"shares": {"what": "name", "with": WITH_THIS}}, "each_player")})]},
    "Harsh Justice": {"1d5587": body({"later": {"when": {"deals_damage": {"source": every(CREATURE, "attacking"), "to": "you", "combat_only": True}}, "every": True, "until": "end_of_turn", "do": [
        {"damage": {"amount": "that_much", "from": "that", "to": {"controller_of": "that"}}}]}})},
    "Wish": {"8b05f7": body({"rules_for": {"rules": [{"may_play": {"from": "outside", "once": True}}]}})},
    "Captain Jonathan Archer": {"868a42": [activated([{"mana": "{G}"}, "tap"], modify(FIRST, {"add_pt": [FEDERATION, FEDERATION]}), targets=[permanent(CREATURE, YOURS)], **{"sorcery_speed": True})]},
    "Eliminate the Impossible": {"592b66": body({"action": "investigate"}, modify({"each": every(CREATURE, THEIRS)}, {"add_pt": [-2, 0]}), {"unmark": {"what": {"each": every(CREATURE, THEIRS, {"marked": "suspected"})}, "word": "suspected"}})},
    "Rowdy Crew": {"918260": [when({"enters": "this"}, {"draw": {"count": 3}}, {"discard": {"count": 2, "random": True}}, {"if": {"is": {"at_least": [{"alike": {"of": "moved", "what": "card_type"}}, 2]}, "then": [{"put_counters": {"on": "this", "kind": "+1/+1", "count": 2}}]}})]},
    "Homing Lightning": {"08463a": body({"damage": {"amount": 4, "to": {"together": [FIRST, {"each": every(CREATURE, {"shares": {"what": "name", "with": FIRST}})}]}}}, targets=[permanent(CREATURE)])},
    "Sweep Away": {"5ffb45": body({"if": {"is": {"matches": [FIRST, "attacking"]}, "then": [{"may": {"do": [{"put_on_library": {"what": FIRST}}], "otherwise": [{"return_to_hand": FIRST}]}}], "else": [{"return_to_hand": FIRST}]}}, targets=[permanent(CREATURE)])},
    "Thought Distortion": {"291c39": body({"reveal": hand_of(FIRST)}, {"exile": {"together": [cards(z, every({"not": CREATURE}, NONLAND), FIRST) for z in ("hand", "graveyard")]}}, targets=[AN_OPPONENT])},
    "Rescuer Sphinx": {"064049": [{"as_enters": [{"may": {"do": [{"pick": {"from": {"each": every(NONLAND, YOURS, "other")}}}, {"return_to_hand": "picked"}, {"enter": {"counters": [["+1/+1", 1]]}}]}}]}]},
    "Moku, Meandering Drummer": {"275935": [when({"casts_spell": {"what": {"not": CREATURE}}}, {"pay": {"cost": "{1}", "then": [modify("this", {"add_pt": [2, 1]}), modify({"each": every(CREATURE, YOURS)}, {"add_keyword": "haste"})]}})]},
    "Acrobatic Cheerleader": {"b12f43": [when({"step_begins": {"step": "postcombat_main"}}, {"put_counters": {"on": "this", "kind": "flying"}}, **{"if": {"matches": ["this", "tapped"]}, "only_once": True})]},
    "Lava Blister": {"3daf53": body({"may": {"who": {"controller_of": FIRST}, "do": [{"damage": {"amount": 6, "to": "that_player"}}], "otherwise": [{"destroy": FIRST}]}}, targets=[permanent(LAND, {"not": {"supertype": "basic"}})])},
    "The Wrath of Khan": {"6beeb7": [when({"chapter": [1]}, {"damage": {"amount": 4, "to": FIRST}}, {"later": {"when": {"step_begins": {"step": "begin_combat", "whose": "any"}}, "until": "end_of_turn", "do": [
        modify(FIRST, "gain_control"), {"untap": FIRST}, modify(FIRST, {"add_keyword": "haste"})]}}, targets=[permanent(CREATURE, THEIRS)])]},
    "Genju of the Cedars": {"e29073": [genju(4, 4, "G", "Spirit")], "9e974a": [GENJU_BACK]},
    "Genju of the Spires": {"a1c219": [genju(6, 1, "R", "Spirit")], "7bec89": [GENJU_BACK]},
    "Clay Champion": {"e2e9b3": [{"enters_with": {"counters": [["+1/+1", {"times": [3, {"half": {"of": {"spent_of": {"what": "G"}}}}]}]]}}],
        "ceb418": [when({"enters": "this"}, {"put_counters": {"on": FIRST, "kind": "+1/+1", "count": {"half": {"of": {"spent_of": {"what": "W"}}}}}}, targets=[permanent(CREATURE, YOURS, "other", min=0, max=2)])]},
    "Geistblast": {"1fe76e": [activated([{"mana": "{2}{U}"}, "exile_this"], {"copy_spell": {"what": FIRST, "new_targets": True}}, targets=[target({"spell": every(INSTANT_OR_SORCERY, YOURS)})], **{"from": "graveyard"})]},
    "Hum of the Radix": {"efee02": [{"change_cost": {"spells": ARTIFACT, "who": "any", "by": {"count": every(ARTIFACT, {"controlled_by": "that_player"})}}}]},
    "Rakish Revelers": {"e83e91": until_cast("{R}", "{G}", "{W}")},
    "Reckoner Shakedown": {"dfd727": body({"reveal": hand_of(FIRST)}, {"pick": {"from": hand_of(FIRST, NONLAND), "up_to": True}}, {"discard_cards": "picked"}, {"if": {"is": {"not": {"at_least": [{"count_sel": "picked"}, 1]}}, "then": [
        {"pick": {"from": {"each": every({"any_of": [CREATURE, {"subtype": "Vehicle"}]}, YOURS)}}}, {"put_counters": {"on": "picked", "kind": "+1/+1", "count": 2}}]}}, targets=[AN_OPPONENT])},
    "Meeting of the Five": {"a6afc0": body({"exile": top(10)}, {"may_play": {"what": "last", "spell": three_colors(), "only_cast": True}}, {"add_mana": {"mana": ["{W}{W}{U}{U}{B}{B}{R}{R}{G}{G}"], "rule": {"only": {"spell": three_colors()}}}})},
    "Pale Recluse": {"1580a2": [typecycling("{2}", "Forest"), typecycling("{2}", "Plains")]},
    "Sanctum Plowbeast": {"0ff0b0": [typecycling("{2}", "Plains"), typecycling("{2}", "Island")]},
    "Bone Dancer": {"1f4d4a": [when({"unblocked": "this"}, {"may": {"do": [{"put_onto_battlefield": {"what": {"top_of_graveyard": {"who": {"defending": "this"}, "count": 1, "what": CREATURE}}, "yours": True}}, {"if": {"is": {"at_least": [{"count_sel": "moved"}, 1]}, "then": [NO_DAMAGE_NOW]}}]}})]},
    "Shining Shoal": {"eb66c8": [{"card": {"ways": [{"name": "other cost", "cost": [{"exile": {"what": every({"color": "W"}, MANA_VALUE_X), "from": "hand"}}]}]}}]},
    "Hazoret's Favor": {"66d591": [when({"step_begins": {"step": "begin_combat"}}, {"may": {"do": [modify(FIRST, {"add_pt": [2, 0]}, {"add_keyword": "haste"}), {"later": {"when": EACH_END_STEP, "do": [{"sacrifice_objects": FIRST}]}}]}}, targets=[permanent(CREATURE, YOURS)])]},
    "Jadeheart Attendant": {"3dc8c2": [when({"enters": "this"}, {"gain_life": {"amount": {"mana_value_of": WITH_THIS}}})]},
    "Breaking Wave": {"3f2035": body({"pick": {"from": {"each": every(CREATURE, "tapped")}, "all": True}}, {"tap": {"each": every(CREATURE, {"not": "tapped"})}}, {"untap": "picked"})},
    "Dominion Infiltration": {"dc4c81": body({"create_copy": {"of": FIRST, "except": [{"add_keyword": "changeling"}]}}, modify("last", {"add_keyword": "haste"}, until="forever"), {"later": {"when": EACH_END_STEP, "do": [{"exile": "last"}]}}, targets=[permanent(CREATURE, THEIRS, min="x", max="x")])},
    "Sarek, Federation Ambassador": {"adf59c": [when({"step_begins": {"step": "begin_combat"}}, {"draw": {"count": {"share": {"of": FEDERATION, "parts": 5}}}}, {"if": {"is": {"at_least": [{"count_sel": "drawn"}, 3]}, "then": [{"put_counters": {"on": {"each": every(CREATURE, YOURS)}, "kind": "+1/+1", "count": 2}}]}})]},
    "Joraga Bard": {"98c535": [when({"enters": every(YOURS, {"any_of": ["this", {"subtype": "Ally"}]})}, {"may": {"do": [modify({"each": every(CREATURE, {"subtype": "Ally"}, YOURS)}, {"add_keyword": "vigilance"})]}})]},
    "Idol of Endurance": {"d5aadf": [when({"enters": "this"}, {"exile_until_leaves": cards("graveyard", every(CREATURE, {"mana_value_at_most": 3}))})],
        "00744f": [activated([{"mana": "{1}{W}"}, "tap"], {"rules_for": {"rules": [{"may_play": {"from": "exile", "what": every("exiled_with_this", CREATURE), "free": True, "once": True}}]}})]},
    "Hazezon Tamar": {"dc4cef": [when({"enters": "this"}, {"later": {"when": UPKEEP, "do": [{"create_token": {"token": "1/1 red, green, and white Sand Warrior creature token", "count": {"count": every(LAND, YOURS)}}}]}})]},
    "Wojek Embermage": {"5d30d0": [activated(["tap"], {"damage": {"amount": 1, "to": {"together": [FIRST, {"each": every(CREATURE, {"shares": {"what": "color", "with": FIRST}})}]}}}, targets=[permanent(CREATURE)])]},
    "Flame Channeler": {"592042": [when({"deals_damage": {"source": every({"in_zone": "stack"}, YOURS), "to": "anything"}}, {"transform": "this"})]},
    "Embodiment of Flame": {"2b13c0": [when({"deals_damage": {"source": every({"in_zone": "stack"}, YOURS), "to": "anything"}}, {"put_counters": {"on": "this", "kind": "flame"}}, **{"one_or_more": True})]},
    "Alexander, Ship's Fool": {"34a037": [activated(["tap"], {"pick": {"from": top(1, "each_player"), "all": True, "reveal": True}}, {"draw": {"who": "each_player"}}, {"choose": {"what": {"player": "each_opponent"}, "random": True}},
        {"damage": {"amount": {"greatest": {"of": "picked", "what": "mana_value"}}, "to": "chosen_player"}})]},
    "Petals of Insight": {"7ef873": body({"pick": {"from": top(3), "all": True}}, {"may": {"do": [{"put_on_library": {"what": "picked", "bottom": True, "ordered": True}}, {"return_to_hand": "this"}], "otherwise": [{"draw": {"count": 3}}]}})},
    "Jagged Poppet": {"97af83": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"discard": {"who": "that_player", "count": "that_much"}}, **{"if": {"not": {"at_least": [{"hand_size_of": "you"}, 1]}}})]},
    "Might Makes Right": {"3cfda3": [when({"step_begins": {"step": "begin_combat"}}, modify(FIRST, "gain_control", {"add_keyword": "haste"}), {"untap": FIRST}, targets=[permanent(CREATURE, THEIRS)],
        **{"if": {"not": {"at_least": [{"count": every(CREATURE, {"not": YOURS}, GREATEST_POWER)}, 1]}}})]},
    "Dimensional Breach": {"424114": body({"exile": {"each": "any"}}, {"later": {"when": EACH_UPKEEP, "every": True, "until": "forever", "if": {"at_least": [{"count_sel": {"among": {"those": "last", "what": every({"in_zone": "exile"}, {"owned_by": WHOSE_TURN})}}}, 1]}, "do": [
        {"pick": {"who": WHOSE_TURN, "from": {"among": {"those": "last", "what": every({"in_zone": "exile"}, {"owned_by": "that_player"})}},
            "what": {"any_of": [{"not": {"subtype": "Aura"}}, {"could_enchant": {"together": [{"each": "any"}, "each_player"]}}]}}}, {"put_onto_battlefield": {"what": "picked"}}]}})},
    "Phyrexian Splicer": {"9b9b2e": [{"activated": {"cost": [{"mana": "{2}"}, "tap"], "do": {"modes": [body(modify(FIRST, {"remove_keyword": k}), modify(SECOND, {"add_keyword": k}), targets=[permanent(CREATURE, {"has_keyword": k}), permanent(CREATURE, another=True)])
        for k in ("flying", "first_strike", "trample", "shadow")]}}}]},
    "Spiteful Returned": {"33e470": [when({"attacks": {"any_of": ["this", "host"]}}, {"lose_life": {"who": {"defending": "that"}, "amount": 2}})]},
    "Restore the Peace": {"fb1e05": body({"return_to_hand": {"each": every(CREATURE, HURT_SOMETHING)}})},
    "Unification": {"ab8323": [when({"chapter": [1]}, {"draw": {"who": {"owner_of": FIRST}, "count": 2}}, {"shuffle_into_library": FIRST}, targets=[permanent(CREATURE, min=0)])]},
    "Initiates of the Ebon Hand": {"d31430": [activated([{"mana": "{1}"}], {"add_mana": {"mana": ["{B}"]}}, FOUR_TIMES)]},
    "Maddening Imp": {"a2fafb": [activated(["tap"], {"pick": {"from": {"each": every(CREATURE, {"not": {"subtype": "Wall"}}, {"controlled_by": ACTIVE})}, "all": True}}, modify("picked", {"rule": "must_attack"}),
        {"later": {"when": EACH_END_STEP, "do": [{"destroy": {"among": {"those": "picked", "what": {"not": {"this_turn": {"attacks": "any"}}}}}}]}}, **{"if": {"all": [{"not": "your_turn"}, {"during": ["upkeep", "draw", "precombat_main"]}]}})]},
    "Armament of Nyx": {"0046b2": [static("host", {"add_keyword": "double_strike"}, **{"if": {"matches": ["host", ENCHANTMENT]}}), {"change_damage": {"from": "host", "prevent": "that_much", "if": {"not": {"matches": ["host", ENCHANTMENT]}}}}]},
    "Sins of the Past": {"af7211": body({"may_play": {"what": FIRST, "free": True, "only_cast": True, "exile_after": True}}, {"exile": "this"}, targets=[grave(INSTANT_OR_SORCERY)])},
    "Dragon Man, Reformed Robot": {"2c5343": [static("this", {"define_pt": [{"greatest": {"of": {"together": [{"each": every({"not": CREATURE}, YOURS)}, cards("graveyard", {"not": CREATURE})]}, "what": "mana_value"}}, 5]})]},
    "Twist Allegiance": {"b5fca4": body({"pick": {"from": {"each": every(CREATURE, YOURS)}, "all": True}}, {"give_control": {"what": THEIR_CREATURES, "to": "you", "until": "end_of_turn"}}, {"give_control": {"what": "picked", "to": FIRST, "until": "end_of_turn"}},
        {"untap": {"each": every(CREATURE, {"any_of": [YOURS, {"controlled_by": FIRST}]})}}, modify({"each": every(CREATURE, {"any_of": [YOURS, {"controlled_by": FIRST}]})}, {"add_keyword": "haste"}), targets=[AN_OPPONENT])},
    "Master Symmetrist": {"d9d085": [when({"attacks": every(CREATURE, YOURS, {"where": {"all": equal({"power_of": "whom"}, {"toughness_of": "whom"})}})}, modify("that", {"add_keyword": "trample"}))]},
    "Reparations": {"35f97d": [when({"casts_spell": {"who": "opponent", "what": {"any_of": [{"targets": {"player": "you"}}, {"targets": {"permanent": every(CREATURE, YOURS)}}]}}}, {"may": {"do": [{"draw": {}}]}})]},
    "Skyfire Kirin": {"ac2ae7": [when({"casts_spell": {"what": SPIRIT_OR_ARCANE}}, {"may": {"do": [modify(FIRST, "gain_control")]}}, targets=[permanent(CREATURE, MANA_VALUE_OF_THAT)])]},
    "Celestial Kirin": {"ce6038": [when({"casts_spell": {"what": SPIRIT_OR_ARCANE}}, {"destroy": {"each": MANA_VALUE_OF_THAT}})]},
    "Telim'Tor's Edict": {"3bfb9c": body({"exile": FIRST}, {"later": {"when": EACH_UPKEEP, "do": [{"draw": {}}]}}, targets=[permanent({"any_of": [YOURS, {"owner": "you"}]})]), "fec6a2": []},
    "Pharika's Spawn": {"4c0c5f": [{"enters_with": {"counters": [["+1/+1", 2]], "if": {"cast_as": "escape"}}}, when({"enters": "this"}, {"sacrifice": {"who": "each_opponent", "what": every(CREATURE, {"not": {"subtype": "Gorgon"}})}}, **{"if": {"cast_as": "escape"}})]},
    "Nature's Resurgence": {"50ccfc": body({"draw": {"who": "each_player", "count": {"count_sel": cards("graveyard", CREATURE, "whom")}}})},
    "Aladdin's Lamp": {"87669b": [activated([{"mana": "{X}"}, "nonzero_x", "tap"], {"rules_for": {"rules": [{"instead_of_draw": {"once": True, "do": [{"pick": {"from": top("x")}}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}}, {"draw": {}}]}}]}})]},
    "Holistic Wisdom": {"b5027d": [activated([{"mana": "{2}"}, {"exile": {"what": "any", "from": "hand"}}], {"if": {"is": {"matches": [FIRST, {"shares": {"what": "card_type", "with": "paid"}}]}, "then": [{"return_to_hand": FIRST}]}}, targets=[grave("any")])]},
    "Remorseless Punishment": {"245f3f": body({"repeat": {"times": 2, "do": [{"pay": {"who": FIRST, "cost": [{"one_of": [[{"discard": {"what": "any", "count": 2}}], [{"sacrifice": {"what": {"any_of": [CREATURE, {"type": "planeswalker"}]}}}]]}], "else": [{"lose_life": {"who": FIRST, "amount": 5}}]}}]}}, targets=[AN_OPPONENT])},
    "Shape Anew": {"84ed10": body({"controller_sacrifices": FIRST}, {"dig_until": {"who": {"controller_of": FIRST}, "until": ARTIFACT}}, {"put_onto_battlefield": {"what": "last"}}, {"shuffle": {"controller_of": FIRST}}, targets=[permanent(ARTIFACT)])},
    "Shattered Seraph": {"573798": until_cast("{W}", "{U}", "{B}")},
    "Mob Mentality": {"e026a4": [when({"attack_with": {"what": every(CREATURE, {"not": {"subtype": "Wall"}})}}, modify("host", {"add_pt": [{"count": every(CREATURE, "attacking")}, 0]}),
        **{"while": {"not": {"at_least": [{"count": every(CREATURE, YOURS, {"not": {"subtype": "Wall"}}, {"not": "attacking"})}, 1]}}})]},
    "Earthbind": {"184c92": [when({"enters": "this"}, {"damage": {"amount": 2, "to": "host"}}, modify("this", {"add_ability": static("host", {"remove_keyword": "flying"})}, until="forever"), **{"if": {"matches": ["host", {"keyword": "flying"}]}})]},
    "Sudden Setback": {"b02d52": body({"may": {"who": {"owner_of": FIRST}, "do": [{"put_on_library": {"what": FIRST}}], "otherwise": [{"put_on_library": {"what": FIRST, "bottom": True}}]}}, targets=[target({"any_of": [{"spell": "any"}, {"permanent": NONLAND}]})])},
    "Guinan, Ancient Advisor": {"fd1c97": [activated([{"mana": "{1}"}, "tap"], {"pick": {"from": {"each": every(CREATURE, YOURS, {"this_turn": {"enters": "any"}})}, "all": True}}, {"put_counters": {"on": "picked", "kind": "+1/+1"}},
        {"if": {"is": {"at_least": [{"count_sel": "picked"}, 2]}, "then": [{"draw": {}}]}})]},
    "Mire's Toll": {"369998": body(*reveals_and_discards({"count": every({"subtype": "Swamp"}, YOURS)}), targets=[ANY_PLAYER])},
    "Riptide Replicator": {"16d0df": [activated([{"mana": "{4}"}, "tap"], {"create_token": {"token": "0/0 colorless Shapeshifter creature token", "except": [{"chosen": "set_color"}, {"chosen": "set_creature_type"}, {"set_pt": [{"counters_on": {"on": "this", "kind": "charge"}}] * 2}]}})]},
    "Hunted Nightmare": {"76d79a": [when({"enters": "this"}, {"pick": {"who": FIRST, "from": THEIR_CREATURES}}, {"put_counters": {"on": "picked", "kind": "deathtouch"}}, targets=[AN_OPPONENT])]},
    "Brilliance Unleashed": {"d5d9f5": {"choose": 2, "at_least": 1, "modes": [body({"damage": {"amount": 5, "to": FIRST}}, targets=[permanent(CREATURE)]), body({"if": {"is": {"matches": [FIRST, CREATURE]}, "then": [{"put_onto_battlefield": {"what": FIRST}}],
        "else": [{"put_onto_battlefield": {"what": FIRST, "gives": [{"set_types": ["artifact", "creature"]}, {"set_creature_types": ["Robot"]}, {"set_pt": [3, 3]}, {"add_keyword": "flying"}]}}]}}, targets=[grave(ARTIFACT)])]}},
    "Igneous Pouncer": {"6084c5": [typecycling("{2}", "Swamp"), typecycling("{2}", "Mountain")]},
    "Void Maw": {"469b1c": [activated([{"put": {"what": "exiled_with_this", "from": "exile", "to": "graveyard", "anyones": True}}], modify("this", {"add_pt": [2, 2]}))]},
    "Clash of Elements": {"dfd122": body({"may": {"who": {"owner_of": FIRST}, "do": [{"put_on_library": {"what": FIRST}}, {"damage": {"amount": 2, "to": "that_player"}}], "otherwise": [{"put_on_library": {"what": FIRST, "bottom": True}}]}}, targets=[permanent(NONLAND)])},
    "Kor, Cause of Vengeance": {"d4f1a5": [when({"attack_with": {}}, {"pay": {"cost": [{"sacrifice": {"what": every(CREATURE, "other")}}], "then": [{"draw": {}}, modify({"each": every(YOURS, KLINGONS)}, {"add_pt": [2, 2]})]}})]},
    "Refute Destiny": {"48b423": body({"exile": FIRST}, {"surveil": 1}, targets=[permanent(WALKER_TOO, {"any_of": [{"color": "G"}, {"color": "U"}]})])},
    "Bortuk Bonerattle": {"3dfb63": [when({"enters": "this"}, {"if": {"is": {"at_least": [DOMAIN, {"mana_value_of": FIRST}]}, "then": [{"put_onto_battlefield": {"what": FIRST}}], "else": [{"return_to_hand": FIRST}]}}, targets=[grave(CREATURE)], **{"if": "was_cast"})]},
    "Avenging Arrow": {"4e4717": body({"destroy": FIRST}, targets=[permanent(CREATURE, HURT_SOMETHING)])},
    "Maelstrom Muse": {"8d4689": [when({"attacks": "this"}, {"rules_for": {"rules": [{"change_cost": {"spells": INSTANT_OR_SORCERY, "by": {"times": [-1, {"power_of": "this"}]}, "next": True}}]}})]},
    "Darigaaz, the Igniter": {"2fc933": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"pay": {"cost": "{2}{R}", "then": [{"choose": {"what": "color"}}, {"reveal": hand_of("that_player")},
        {"damage": {"amount": {"count_sel": hand_of("that_player", {"chosen": "color"})}, "to": "that_player"}}]}})]},
    "Vortex Elemental": {"1985e0": [activated([{"mana": "{U}"}], {"shuffle_into_library": {"together": ["this", {"each": FACING_THIS}]}})]},
    "Dawn Evangel": {"ce62ce": [when({"dies": every(CREATURE, {"has_attached": every({"subtype": "Aura"}, YOURS)})}, {"return_to_hand": FIRST}, targets=[grave(CREATURE, {"mana_value_at_most": 2})])]},
    "Quicksmith Spy": {"4697d4": [when({"enters": "this"}, modify(FIRST, {"add_ability": activated(["tap"], {"draw": {}})}, until={"while_this": YOURS}), targets=[permanent(ARTIFACT, YOURS)])]},
    "Dismantle": {"7b4dd0": body({"destroy": FIRST}, {"if": {"is": {"matches": [FIRST, "has_counters"]}, "then": [{"pick": {"from": {"each": every(ARTIFACT, YOURS)}}}, {"choose": {"what": {"word": ["+1/+1", "charge"]}}},
        *({"if": {"is": {"chose": k}, "then": [{"put_counters": {"on": "picked", "kind": k, "count": {"counters_on": {"on": FIRST}}}}]}} for k in ("+1/+1", "charge"))]}}, targets=[permanent(ARTIFACT)])},
    "Aven Shrine": {"d10fe2": [when({"casts_spell": {"who": "any"}}, {"gain_life": {"who": "that_player", "amount": NAMESAKES}})]},
    "Enigmatic Incarnation": {"34d428": [when(END_STEP, {"pay": {"cost": [{"sacrifice": {"what": every(ENCHANTMENT, "other")}}], "then": [{"pick": {"from": cards("library", every(CREATURE, {"mana_value_at_least": {"plus": [1, {"mana_value_of": "paid"}]}},
        {"mana_value_at_most": {"plus": [1, {"mana_value_of": "paid"}]}})), "search": True}}, {"put_onto_battlefield": {"what": "picked"}}, {"shuffle": "you"}]}})]},
    "Mind Carver": {"3d75fd": [static("host", {"add_pt": [1, 0]}, **{"if": {"not": EIGHT_BURIED}}), static("host", {"add_pt": [3, 1]}, **{"if": EIGHT_BURIED})]},
    "Weight of Spires": {"4e1ecb": body({"damage": {"amount": {"count": every(LAND, {"not": {"supertype": "basic"}}, {"controlled_by": {"controller_of": FIRST}})}, "to": FIRST}}, targets=[permanent(CREATURE)])},
    "Piercing Rays": {"327851": [activated([{"mana": "{2}{W}"}], {"tap": FIRST}, targets=[permanent(CREATURE, {"not": "tapped"})], **{"called": "forecast", "once_per_turn": True, "from": "hand", "if": {"all": ["your_turn", {"during": ["upkeep"]}]}})]},
    "Favor of the Mighty": {"3f4a54": [static(every(CREATURE, {"mana_value_at_least": {"greatest": {"of": EACH_CREATURE, "what": "mana_value"}}}), *({"add_keyword": {"protection": {"color": c}}} for c in "WUBRG"))]},
    "Cleansing": {"f8b992": body({"for_each": {"of": {"each": LAND}, "do": [{"pay": {"who": "each_player", "cost": [{"pay_life": 1}]}}, {"if": {"is": {"not": SOMEBODY}, "then": [{"destroy": "that"}]}}]}})},
    "Scotty, Miracle Worker": {"4331d2": [rules({"may_play": {"from": "graveyard", "what": INSTANT_OR_SORCERY, "plus": [{"return": {"what": every(CREATURE, {"not": {"is": "this"}})}}], "exile_after": True}}, **{"if": {"all": ["your_turn", {"during": ["precombat_main", "postcombat_main"]}]}})]},
    "Nightmare Incursion": {"375c20": body({"pick": {"from": cards("library", "any", FIRST), "count": {"count": every({"subtype": "Swamp"}, YOURS)}, "up_to": True, "search": True}}, {"exile": "picked"}, {"shuffle": FIRST}, targets=[ANY_PLAYER])},
    "Sheoldred's Restoration": {"7ceacc": body({"put_onto_battlefield": {"what": FIRST}}, {"if": {"is": "kicked", "then": [{"gain_life": {"amount": {"mana_value_of": FIRST}}}], "else": [{"lose_life": {"amount": {"mana_value_of": FIRST}}}]}}, {"exile": "this"}, targets=[grave(CREATURE)]), "3e5114": []},
    "Vulshok Battlemaster": {"cd6253": [when({"enters": "this"}, {"attach": {"what": {"each": {"subtype": "Equipment"}}, "to": "this"}})]},
    "Laccolith Rig": {"5f59df": [when({"becomes_blocked": "host"}, {"may": {"do": [{"damage": {"amount": {"power_of": "host"}, "from": "host", "to": FIRST}}, modify("host", {"rule": "no_combat_damage"})]}}, targets=[permanent(CREATURE)])]},
    "Storm the Citadel": {"f9d649": body(modify({"each": every(CREATURE, YOURS)}, {"add_pt": [2, 2]}, {"add_ability": when({"deals_damage": {"source": "this", "to": "player_or_planeswalker", "combat_only": True}}, {"destroy": FIRST},
        targets=[permanent({"any_of": [ARTIFACT, ENCHANTMENT]}, {"controlled_by": "that_player"})])}))},
    "Skirk Drill Sergeant": {"544fea": [when({"dies": {"any_of": ["this", {"subtype": "Goblin"}]}}, {"pay": {"cost": "{2}{R}", "then": [{"reveal": top()}, {"if": {"is": {"matches": ["last", every(PERMANENT_CARD, {"subtype": "Goblin"})]}, "then": [{"put_onto_battlefield": {"what": "last"}}], "else": [{"put_into_graveyard": "last"}]}}]}})]},
    "Unagi's Spray": {"ce114a": body(modify(FIRST, {"add_pt": [-4, 0]}), {"if": {"is": have({"any_of": [{"subtype": k} for k in ("Fish", "Octopus", "Otter", "Seal", "Serpent", "Whale")]}), "then": [{"draw": {}}]}}, targets=[permanent(CREATURE)])},
    "Siren's Call": {"989631": body({"pick": {"from": {"each": every(CREATURE, {"controlled_by": ACTIVE})}, "all": True}}, modify("picked", {"rule": "must_attack"}),
        {"later": {"when": EACH_END_STEP, "do": [{"destroy": {"among": {"those": {"each": every(CREATURE, {"controlled_by": ACTIVE})}, "what": every({"not": {"subtype": "Wall"}}, {"not": {"this_turn": {"attacks": "any"}}}, {"not": "newly_controlled"})}}}]}}), "2b1d44": []},
    "Origin of Black Widow": {"59e5ac": [when({"chapter": [3]}, {"lose_life": {"who": "each_opponent", "amount": {"count_sel": cards("graveyard", CREATURE, "whom")}}})]},
    "Ardent Dustspeaker": {"cf36a7": [when({"attacks": "this"}, {"pay": {"cost": [{"put": {"what": INSTANT_OR_SORCERY, "from": "graveyard", "to": "library", "bottom": True}}], "then": [{"exile": top(2)}, may_play_last()]}})]},
    "Avenging Druid": {"bcad19": [when({"deals_damage": {"source": "this", "to": "opponent"}}, {"may": {"do": [{"dig_until": {"until": LAND}}, {"put_onto_battlefield": {"what": "last"}}, {"put_into_graveyard": "rest"}]}})]},
    "Laquatus's Creativity": {"fb9d09": body({"draw": {"who": FIRST, "count": {"hand_size_of": FIRST}}}, {"discard": {"who": FIRST, "count": {"count_sel": "drawn"}}}, targets=[ANY_PLAYER])},
    "Memory Vampire": {"6e8336": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"mill": {"who": FIRST, "count": "that_much"}}, {"pay": {"cost": [{"exile": {"mana_value": 9}}, {"named": "collects evidence"}], "then": [
        {"when_you_do": body({"cast": {"what": FIRST, "free": True}}, targets=[target({"card_in": {"zone": "graveyard", "filter": every(NONLAND, {"owned_by": "that_player"})}})])}]}}, targets=[target({"player": "any"}, min=0, max=99)])]},
    "Blightsower Thallid": {"2b353d": [when({"any_of": [{"transforms": "this"}, {"dies": "this"}]}, {"create_token": {"token": "1/1 green Phyrexian Saproling creature token"}})]},
    "Parasitic Implant": {"993a68": [when(UPKEEP, {"controller_sacrifices": "host"}, {"create_token": {"token": "1/1 colorless Phyrexian Myr artifact creature token"}})]},
    "Ezri Dax, Newly Joined": {"20a0a7": [{"enters_as_copy": {"of": every(CREATURE, {"owner": "you"}, {"this_turn": {"moves": {"what": "any", "from": "battlefield", "to": "graveyard"}}}), "from": "graveyard",
        "except": [{"set_name": "Ezri Dax, Newly Joined"}, {"add_supertype": "legendary"}, {"add_subtype": "Trill"}]}}]},
    "Touch of Moonglove": {"732ce0": body(modify(FIRST, {"add_pt": [1, 0]}, {"add_keyword": "deathtouch"}), {"later": {"when": {"dies": every(CREATURE, {"this_turn": {"deals_damage": {"source": {"is": FIRST}, "to": "creature"}}})}, "every": True, "until": "end_of_turn",
        "do": [{"lose_life": {"who": {"controller_of": "that"}, "amount": 2}}]}}, targets=[permanent(CREATURE, YOURS)])},
    "Offspring's Revenge": {"74b897": [when({"step_begins": {"step": "begin_combat"}}, {"exile": FIRST}, {"create_copy": {"of": "last", "except": [{"set_pt": [1, 1]}]}}, modify("last", {"add_keyword": "haste"}, until="your_next_turn"),
        targets=[grave(CREATURE, {"any_of": [{"color": c} for c in "RWB"]})])]},
    "Time Reaper": {"af438b": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"put_on_library": {"what": FIRST, "bottom": True}}, {"if": {"is": {"at_least": [{"count_sel": "moved"}, 1]}, "then": [{"gain_life": {"amount": 3}}]}},
        targets=[target({"card_in": {"zone": "exile", "filter": every({"owned_by": "that_player"}, {"not": "face_down"})}})])]},
    "Burn Away": {"95c1d2": body({"damage": {"amount": 6, "to": FIRST}}, {"later": {"when": {"dies": {"is": FIRST}}, "until": "end_of_turn", "do": [{"exile": cards("graveyard", "any", {"controller_of": FIRST})}]}}, targets=[permanent(CREATURE)])},
    "Hellion Eruption": {"25e837": body({"sacrifice_objects": {"each": every(CREATURE, YOURS)}}, {"create_token": {"token": "4/4 red Hellion creature token", "count": {"count_sel": "moved"}}})},
    "Talon of Pain": {"daf2b0": [when({"deals_damage": {"source": every(YOURS, "other"), "to": "opponent"}}, {"put_counters": {"on": "this", "kind": "charge"}})]},
    "Splitting the Powerstone": {"241c0c": body({"create_token": {"token": "Powerstone", "count": 2, "tapped": True}}, {"if": {"is": {"matches": ["paid", {"supertype": "legendary"}]}, "then": [{"draw": {}}]}})},
    "Loxodon Peacekeeper": {"6e1a19": [when(UPKEEP, {"choose": {"what": {"player": players({"at_least": [{"least": {"of": "each_player", "what": "life"}}, {"life_of": "whom"}]}, "each_player")}}}, {"give_control": {"what": "this", "to": "chosen_player", "until": "forever"}})]},
    "Undergrowth": {"e986aa": body({"if": {"is": {"paid": "additional"}, "then": [{"change_damage": {"how": {"from": {"not": {"color": "R"}}, "combat": True, "prevent": "that_much"}}}], "else": ["prevent_all_combat_damage"]}})},
    "Festering Newt": {"afbe65": [when({"dies": "this"}, {"if": {"is": have({"named": "Bogbrew Witch"}), "then": [modify(FIRST, {"add_pt": [-4, -4]})], "else": [modify(FIRST, {"add_pt": [-1, -1]})]}}, targets=[permanent(CREATURE, THEIRS)])]},
    "Lumaret's Favor": {"f7c0f1": [when(CAST_THIS, {"if": {"is": did({"gains_life": "you"}), "then": [{"copy_spell": {"what": "this", "new_targets": True}}]}}, **{"from": "stack"})]},
    "Turf War": {"8524f3": [when({"enters": "this"}, {"put_counters": {"on": FIRST, "kind": "contested"}},
        targets=[permanent(LAND, max={"count_sel": "each_player"}, as_many_as_possible=True, limit={"different": "controller"})])],
        "4f2b8f": [when({"deals_damage": {"source": CREATURE, "to": "player", "combat_only": True}}, {"pick": {"who": "that_player", "chosen_by": {"controller_of": "that"}, "from": {"each": every(LAND, {"has_counter": "contested"}, {"controlled_by": "that_player"})}}},
            {"give_control": {"what": "picked", "to": {"controller_of": "that"}, "until": "forever"}}, {"untap": "picked"}, **{"if": {"at_least": [{"count": every(LAND, {"has_counter": "contested"}, {"controlled_by": "that_player"})}, 1]}})]},
    "Haunted Plate Mail": {"2aeadd": [activated([{"mana": "{0}"}], modify("this", {"set_types": ["artifact", "creature"]}, {"set_subtypes": []}, {"add_subtype": "Spirit"}, {"set_pt": [4, 4]}), **{"if": {"not": have(CREATURE)}})]},
    "Glistening Deluge": {"375803": body(modify(EACH_CREATURE, {"add_pt": [-1, -1]}), modify({"each": every(CREATURE, {"any_of": [{"color": "G"}, {"color": "W"}]})}, {"add_pt": [-2, -2]}))},
    "Eaten by Spiders": {"80bf3c": body({"destroy": {"together": [FIRST, {"each": every({"subtype": "Equipment"}, {"attached_to": FIRST})}]}}, targets=[permanent(CREATURE, {"keyword": "flying"})])},
    "Kang, Suspicious Captain": {"608bb5": [when({"enters": "this"}, modify({"together": ["this", FIRST]}, {"combat": "goaded"}, until={"while_this": YOURS}), targets=[permanent(CREATURE, THEIRS)])]},
    "Capricious Efreet": {"1f7633": [when(UPKEEP, {"pick": {"from": {"together": [FIRST, SECOND]}, "random": True}}, {"destroy": "picked"}, targets=[permanent(NONLAND, YOURS), permanent(NONLAND, {"not": YOURS}, min=0, max=2)])]},
    "Kitsune Mystic": {"c33592": [when(EACH_END_STEP, {"transform": "this"}, **{"if": {"at_least": [{"count": every({"subtype": "Aura"}, {"attached_to": "this"})}, 2]}})]},
    "Autumn-Tail, Kitsune Sage": {"10d90b": [activated([{"mana": "{1}"}], {"pick": {"from": {"each": every(CREATURE, {"enchantable_by": FIRST}, {"not": {"has_attached": {"is": FIRST}}})}}}, {"attach": {"what": FIRST, "to": "picked"}}, targets=[permanent({"subtype": "Aura"}, {"attached_to": EACH_CREATURE})])]},
    "Halo-Charged Skaab": {"5bc3ed": [when({"enters": "this"}, {"mill": {"who": "each_player", "count": 2}}, {"pick": {"from": cards("graveyard", {"any_of": [INSTANT_OR_SORCERY, {"type": "battle"}]}), "up_to": True}}, {"put_on_library": {"what": "picked"}})]},
    "Kitesail Skirmisher": {"447436": [when({"attacks": "this"}, modify(FIRST, {"add_keyword": "flying"}), targets=[permanent(CREATURE, "other", {"attacking_player": {"attacked_by": "this"}})])]},
    "Animate Wall": {"b2c44b": [static("host", {"rule": "ignores_defender"})]},
    "Withering Wisps": {"4e46e1": [activated([{"mana": "{B}"}], {"damage": {"amount": 1, "to": {"together": [EACH_CREATURE, "each_player"]}}}, **{"if": {"at_least": [{"count": every(YOURS, SNOW, {"subtype": "Swamp"})}, {"plus": [1, {"happened": {"activates": {"of": "this"}}}]}]}})]},
    "Boros Battleshaper": {"06b3c0": [when({"step_begins": {"step": "begin_combat", "whose": "any"}}, modify(FIRST, {"rule": "must_attack"}, {"rule": "must_block"}, until="end_of_combat"), modify(SECOND, {"rule": "cant_attack"}, {"rule": "cant_block"}, until="end_of_combat"),
        targets=[permanent(CREATURE, min=0), permanent(CREATURE, min=0)])]},
    "Master of the Veil": {"46b108": [when({"turned_face_up": "this"}, {"may": {"do": [{"turn_face_down": FIRST}]}}, targets=[permanent(CREATURE, {"any_of": [{"has_keyword": "morph"}, {"has_keyword": "megamorph"}]})])]},
    "Meletis Charlatan": {"481d83": [activated([{"mana": "{2}{U}"}, "tap"], {"copy_spell": {"who": {"controller_of": FIRST}, "what": FIRST, "new_targets": True}}, targets=[target({"spell": INSTANT_OR_SORCERY})])]},
    "Glamorous Outlaw": {"ebe8e2": until_cast("{U}", "{B}", "{R}")},
    "Jester's Scepter": {"0ce295": [activated([{"mana": "{2}"}, "tap", {"put": {"what": "exiled_with_this", "from": "exile", "to": "graveyard", "anyones": True}}],
        {"if": {"is": {"matches": [FIRST, {"shares": {"what": "name", "with": {"became": "paid"}}}]}, "then": [{"counter": FIRST}]}}, targets=[target({"spell": "any"})])]},
    "Wakandan Royal Guard": {"496d35": [when({"enters": "this"}, {"put_counters": {"on": FIRST, "kind": "+1/+1", "count": {"if": {"is": {"matches": [FIRST, every("other", {"subtype": "Hero"})]}, "then": 2, "else": 1}}}}, targets=[permanent(CREATURE)])]},
    "Morbid Bloom": {"b6dea6": body({"exile": FIRST}, {"create_token": {"token": "1/1 green Saproling creature token", "count": {"toughness_of": "last"}}}, targets=[target({"card_in": {"zone": "graveyard", "filter": CREATURE}})])},
    "Spike Cannibal": {"921340": [when({"enters": "this"}, {"move_counters": {"from": {"each": every(CREATURE, "other")}, "to": "this", "kind": "+1/+1"}})]},
    "Heliod's Emissary": {"445b01": [when({"any_of": [{"attacks": "this"}, {"attacks": "host"}]}, {"tap": FIRST}, targets=[permanent(CREATURE, THEIRS)])]},
    "Sarpadian Empires, Vol. VII": {"4ebde3": [{"as_enters": [{"choose": {"what": {"word": ["white Citizen", "blue Camarid", "black Thrull", "red Goblin", "green Saproling"]}}}]}],
        "b40789": [activated([{"mana": "{3}"}, "tap"], *({"if": {"is": {"chose": f"{c} {k}"}, "then": [{"create_token": {"token": f"1/1 {c} {k} creature token"}}]}}
            for c, k in (("white", "Citizen"), ("blue", "Camarid"), ("black", "Thrull"), ("red", "Goblin"), ("green", "Saproling"))))]},
    "Polymorphous Rush": {"0f570d": body({"pick": {"from": EACH_CREATURE}}, {"become_copy": {"what": FIRST, "of": "picked", "until": "end_of_turn"}}, targets=[permanent(CREATURE, YOURS, min=0, max=99)])},
    "Triad of Fates": {"7a2eef": [activated([{"mana": "{W}"}, "tap"], {"exile": FIRST}, {"put_onto_battlefield": {"what": "last"}}, targets=[permanent(CREATURE, {"has_counter": "fate"})])],
        "88eab1": [activated([{"mana": "{B}"}, "tap"], {"exile": FIRST}, {"draw": {"who": {"controller_of": FIRST}, "count": 2}}, targets=[permanent(CREATURE, {"has_counter": "fate"})])]},
    "Vivien's Invocation": {"d74d02": body({"pick": {"from": top(7), "what": CREATURE, "up_to": True}}, {"put_onto_battlefield": {"what": "picked"}},
        {"if": {"is": {"at_least": [{"count_sel": "last"}, 1]}, "then": [{"when_you_do": body({"damage": {"amount": {"power_of": "last"}, "from": "last", "to": FIRST}}, targets=[permanent(CREATURE, THEIRS)])}]}},
        {"put_on_library": {"what": "rest", "bottom": True, "random": True}})},
    "Rambling Possum": {"a833ec": [when({"attacks": "this"}, modify("this", {"add_pt": [1, 2]}), {"pick": {"from": {"each": every(CREATURE, {"this_turn": {"does": {"what": "any", "word": "saddles", "to": "this"}}})}, "any_number": True}}, {"return_to_hand": "picked"},
        **{"while": {"matches": ["this", {"marked": "saddled"}]}})]},
    "Meddle": {"0d0de1": body({"if": {"is": {"matches": [FIRST, every("single_target", {"targets_only": {"permanent": CREATURE}})]}, "then": [{"change_targets": {"of": FIRST, "only": {"permanent": CREATURE}}}]}}, targets=[target({"spell": "any"})])},
    "Mageta the Lion": {"7b5de4": [activated([{"mana": "{2}{W}{W}"}, "tap", {"discard": {"count": 2}}], *buried({"each": every(CREATURE, {"not": {"is": "this"}})}))]},
    "Gruesome Menagerie": {"1a485a": body(*({"pick": {"from": cards("graveyard", every(CREATURE, {"mana_value_at_least": n}, {"mana_value_at_most": n})), "more": n > 1}} for n in (1, 2, 3)), {"put_onto_battlefield": {"what": "picked"}})},
    "Custodi Soulcaller": {"51f3db": [when({"attacks": "this"}, {"put_onto_battlefield": {"what": FIRST}}, targets=[grave(CREATURE, {"mana_value_at_most": {"count_sel": "attacked_players"}})])]},
    "Disciple of Caelus Nin": {"02de53": [when({"enters": "this"}, {"pick": {"who": {"starting_with": "you"}, "from": {"each": {"controlled_by": "that_player"}}, "count": 5, "up_to": True}}, {"phase_out": {"what": {"except": [{"each": {"not": {"is": "this"}}}, "picked"]}}})]},
    "Elkin Lair": {"2d32a0": [when(EACH_UPKEEP, {"pick": {"who": "that_player", "from": hand_of("that_player"), "random": True}}, {"exile": "picked"}, {"may_play": {"who": "that_player", "what": "last"}}, {"later": {"when": EACH_END_STEP, "do": [{"put_into_graveyard": "last"}]}})]},
    "Maze's Mantle": {"4746e4": [when({"enters": "this"}, modify("host", {"add_keyword": "hexproof"}), **{"if": {"matches": ["host", {"has_keyword": "toxic"}]}})]},
    "Flame Discharge": {"997255": {**graveyard_or_battlefield({"if": {"is": {"as_cast": 0}, "then": {"plus": ["x", 2]}, "else": "x"}}), "card": {"as_cast": [{"at_least": [{"count": every(CREATURE, YOURS, words.MODIFIED)}, 1]}]}}},
    "Ace, Fearless Rebel": {"589ce5": [when({"attacks": "this"}, {"pay": {"cost": [{"sacrifice": {"what": ARTIFACT}}], "then": [{"when_you_do": body({"put_counters": {"on": "this", "kind": "+1/+1"}}, {"fight": ["this", FIRST]},
        targets=[permanent(CREATURE, {"controlled_by": {"defending": "this"}}, min=0)])}]}})]},
    "Seasinger": {"82491b": [activated(["tap"], modify(FIRST, "gain_control", until={"while_this": every(YOURS, "tapped")}), targets=[permanent(CREATURE, {"controlled_by": players({"at_least": [{"count": every({"subtype": "Island"}, {"controlled_by": "whom"})}, 1]}, "each_player")})])]},
    "Dancing Sword": {"db0a79": [when({"dies": "host"}, {"may": {"do": [modify("this", {"set_types": ["artifact", "creature"]}, {"set_subtypes": []}, {"add_subtype": "Construct"}, {"set_pt": [2, 1]}, {"add_keyword": "flying"}, {"add_keyword": {"ward": "{1}"}}, until="forever")]}})]},
    "Voidpouncer": {"44e407": [{"enters_with": {"counters": [["+1/+1", 2], ["trample", 1]], "if": "kicked"}}, static("this", {"add_keyword": "haste"}, **{"if": "kicked"})]},
    "Inspire Awe": {"ff2b0b": body({"change_damage": {"how": {"from": {"not": every(CREATURE, {"any_of": [ENCHANTMENT, {"has_attached": {"subtype": "Aura"}}]})}, "combat": True, "prevent": "that_much"}}}, {"scry": 2})},
    "Carrionette": {"5d8447": [activated([{"mana": "{2}{B}{B}"}], {"pay": {"who": {"controller_of": FIRST}, "cost": "{2}", "else": [{"exile": {"together": ["this", FIRST]}}]}}, targets=[permanent(CREATURE)], **{"from": "graveyard"})]},
    "Olag, Ludevic's Hubris": {"ba4855": [{"as_transforms": [{"pick": {"from": cards("exile", every(CREATURE, "exiled_with_this"), "each_player")}}, {"become_copy": {"what": "this", "of": "picked", "until": "forever", "except": [{"set_name": "Olag, Ludevic's Hubris"}, {"set_pt": [4, 4]},
        {"add_supertype": "legendary"}, {"add_color": "U"}, {"add_color": "B"}, {"add_subtype": "Zombie"}]}}, {"put_counters": {"on": "this", "kind": "+1/+1", "count": {"count_sel": cards("exile", every(CREATURE, "exiled_with_this"), "each_player")}}}]}]},
    "Red Guardian, Super-Soldier": {"c69460": [when({"enters": "this"}, {"destroy": FIRST}, targets=[permanent(CREATURE, THEIRS, HURT_SOMETHING)])]},
    "Yotia Declares War": {"4283ae": [when({"chapter": [2]}, {"pick": {"from": {"each": every(ARTIFACT, YOURS, {"not": "tapped"})}, "any_number": True}}, {"tap": "picked"},
        {"if": {"is": {"at_least": [{"count_sel": "picked"}, 1]}, "then": [{"when_you_do": body({"damage": {"amount": {"count_sel": "picked"}, "to": FIRST}}, targets=[permanent(WALKER_TOO)])}]}})]},
    "Sands of Time": {"4072ae": [when(EACH_UPKEEP, {"pick": {"who": "that_player", "from": {"each": every({"any_of": [ARTIFACT, CREATURE, LAND]}, "tapped", {"controlled_by": "that_player"})}, "all": True}},
        {"tap": {"each": every({"any_of": [ARTIFACT, CREATURE, LAND]}, {"not": "tapped"}, {"controlled_by": "that_player"})}}, {"untap": "picked"})]},
    "Grinning Totem": {"a745b4": [activated([{"mana": "{2}"}, "tap", "sacrifice_this"], {"pick": {"from": cards("library", "any", FIRST), "search": True}}, {"exile": "picked"}, {"shuffle": FIRST}, {"may_play": {"what": "last", "until": "your_next_upkeep"}},
        {"later": {"when": UPKEEP, "do": [{"put_into_graveyard": "last"}]}}, targets=[AN_OPPONENT])]},
    "Deadly Dancer": {"422bdf": [when({"transforms": "this"}, {"add_mana": {"mana": ["{R}{R}"], "rule": {"keeps": True}}})], "9ef0d7": [activated([{"mana": "{R}{R}"}], modify({"together": ["this", FIRST]}, {"add_pt": [1, 0]}), targets=[permanent(CREATURE, "other")])]},
    "Ensign Pavel Chekov": {"60592d": [when({"enters": "this"}, {"exile": {"top_cards": {"who": "each_opponent", "count": {"kinds": {"of": {"each": every(LAND, YOURS)}, "what": "name"}}}}},
        {"for_each": {"of": "each_opponent", "do": [{"pick": {"from": {"among": {"those": "last", "what": every(LAND, {"owned_by": "that_player"})}}}}, {"may_play": {"what": "picked", "until": "forever"}}]}})]},
    "Kaervek's Torch": {"b319c6": [{"in": {"zone": "stack", "ability": {"change_cost": {"spells": "any", "targets": {"is": "this"}, "who": "any", "by": 2}}}}]},
    "Double Negative": {"05e3c3": body({"counter": FIRST}, targets=[target({"spell": "any"}, min=0, max=2)])},
    "Elvish Soultiller": {"5fdbfb": [when({"dies": "this"}, {"choose": {"what": "creature_type"}}, {"shuffle_into_library": cards("graveyard", every(CREATURE, {"chosen": "creature_type"}))})]},
    "Eidolon of Obstruction": {"6b8673": [{"change_cost": {"abilities": every({"type": "planeswalker"}, THEIRS), "called": "loyalty", "who": "any", "by": 1}}]},
    "Lagonna-Band Trailblazer": {"90e3f1": [when({"casts_spell": {"what": {"targets": {"permanent": "this"}}}}, {"put_counters": {"on": "this", "kind": "+1/+1"}})]},
    "Sudden Reclamation": {"2f1fb8": body({"mill": {"count": 4}}, {"pick": {"from": cards("graveyard", CREATURE)}}, {"pick": {"from": cards("graveyard", LAND), "more": True}}, {"return_to_hand": "picked"})},
    "Goblin Tinkerer": {"870438": [activated([{"mana": "{R}"}, "tap"], {"destroy": FIRST}, {"damage": {"amount": {"mana_value_of": FIRST}, "from": FIRST, "to": "this"}}, targets=[permanent(ARTIFACT)])]},
    "Welcome to the Fold": {"5377f1": body({"if": {"is": {"at_least": [{"if": {"is": {"cast_as": "madness"}, "then": "x", "else": 2}}, {"toughness_of": FIRST}]}, "then": STOLEN}}, targets=[permanent(CREATURE)])},
    "Lava Burst": {"641ac2": body({"if": {"is": {"matches": [FIRST, CREATURE]}, "then": [{"damage": {"amount": "x", "to": FIRST, "for_sure": True}}], "else": [{"damage": {"amount": "x", "to": FIRST}}]}}, targets=[target("any_target")])},
    "Lightform": {"5232de": [when({"enters": "this"}, modify("this", {"add_subtype": "Aura"}, {"enchants": CREATURE}, until="forever"), {"manifest": {"what": top()}}, {"attach": {"what": "this", "to": "last"}})]},
    "Ballista Wielder": {"8e2344": [activated([{"mana": "{2}{R}"}], {"damage": {"amount": 1, "to": FIRST}}, modify({"among": {"those": "damaged", "what": CREATURE}}, {"rule": "cant_block"}), targets=[target("any_target")])]},
    "Jhessian Zombies": {"9d5d4e": [typecycling("{2}", "Island"), typecycling("{2}", "Swamp")]},
    "Tribal Forcemage": {"826249": [when({"turned_face_up": "this"}, {"choose": {"what": "creature_type"}}, modify({"each": every(CREATURE, {"chosen": "creature_type"})}, {"add_pt": [2, 2]}, {"add_keyword": "trample"}))]},
    "God-Pharaoh's Faithful": {"6a45f3": [when({"casts_spell": {"what": {"any_of": [{"color": c} for c in "UBR"]}}}, {"gain_life": {"amount": 1}})]},
    "Soulflayer": {"fd37ba": [{"as_enters": [*({"if": {"is": {"at_least": [{"count_sel": cards("exile", every(CREATURE, {"keyword": k}, "exiled_with_this"), "each_player")}, 1]},
        "then": [modify("this", {"mark": f"took {k}"}, until="forever")]}} for k in TAKEN), modify("this", {"add_keywords_of": {"of": cards("exile", every(CREATURE, "exiled_with_this"), "each_player"), "named": "hexproof_from"}}, until="forever")]},
        *(static("this", {"add_keyword": k}, **{"if": {"matches": ["this", {"marked": f"took {k}"}]}}) for k in TAKEN)]},
    "Grip of Phyresis": {"ac533c": body(*STOLEN, {"create_token": {"token": "0/0 black Phyrexian Germ creature token"}}, {"attach": {"what": FIRST, "to": "last"}}, targets=[permanent({"subtype": "Equipment"})])},
    "Split the Party": {"5fd87d": body({"pick": {"from": THEIR_CREATURES, "count": {"half": {"of": {"count_sel": THEIR_CREATURES}, "rounded_up": True}}}}, {"return_to_hand": "picked"}, targets=[ANY_PLAYER])},
    "Ion Storm": {"b439a3": [activated([{"mana": "{1}{R}"}, {"one_of": [[{"remove_counters": {"from": YOURS, "kind": k}}] for k in ("+1/+1", "charge")]}], {"damage": {"amount": 2, "to": FIRST}}, targets=[target("any_target")])]},
    "All Hallow's Eve": {"d4a968": body({"exile": "this"}, {"put_counters": {"on": "last", "kind": "scream", "count": 2}}),
        "943c7f": [when(UPKEEP, {"remove_counters": {"from": "this", "kind": "scream"}}, {"if": {"is": {"not": {"matches": ["this", {"has_counter": "scream"}]}}, "then": [{"put_into_graveyard": "this"}, {"put_onto_battlefield": {"what": cards("graveyard", CREATURE, "each_player")}}]}},
            **{"from": "exile", "if": {"matches": ["this", {"has_counter": "scream"}]}})]},
    "Mangara's Tome": {"edfe59": [when({"enters": "this"}, {"pick": {"from": cards("library"), "count": 5, "search": True}}, {"exile_face_down": {"what": "picked"}}, {"shuffle_pile": "last"}, {"shuffle": "you"})],
        "7a115b": [activated([{"mana": "{2}"}], {"rules_for": {"rules": [{"instead_of_draw": {"once": True, "do": [{"pick": {"from": cards("exile", "exiled_with_this", "each_player"), "random": True}}, {"return_to_hand": "picked"}]}}]}})]},
    "Reversal of Fortune": {"0e7932": body({"reveal": hand_of(FIRST)}, {"pick": {"from": hand_of(FIRST, INSTANT_OR_SORCERY), "up_to": True}}, {"copy_cards": {"what": "picked"}}, {"cast": {"what": "last", "free": True}}, targets=[AN_OPPONENT])},
    "Blood Lust": {"317c7f": body(modify(FIRST, {"add_pt": [4, {"if": {"is": {"at_least": [{"toughness_of": FIRST}, 5]}, "then": -4, "else": {"plus": [1, {"times": [-1, {"toughness_of": FIRST}]}]}}}]}), targets=[permanent(CREATURE)])},
    "Casting of Bones": {"a3c816": [when({"dies": "host"}, {"draw": {"count": 3}}, {"pick": {"from": {"among": {"those": "drawn", "what": {"in_zone": "hand"}}}}}, {"discard_cards": "picked"})]},
    "Phyrexian Purge": {"77d904": [{"change_cost": {"spells": "this", "each_target": True, "plus": [{"pay_life": 3}]}}]},
    "Soul Ransom": {"ea0d89": [activated([{"discard": {"count": 2}}], {"controller_sacrifices": "this"}, {"draw": {"who": {"controller_of": "this"}, "count": 2}}, **{"by": "each_opponent"})]},
    "Idris, Soul of the TARDIS": {"306ef1": [static("this", {"add_abilities_of": {"of": cards("exile", "exiled_with_this", "each_player"), "only": "activated"}}, {"add_abilities_of": {"of": cards("exile", "exiled_with_this", "each_player"), "only": "triggered"}},
        {"add_pt": [{"mana_value_of": cards("exile", "exiled_with_this", "each_player")}] * 2})]},
    "Loyal Sentry": {"57be85": [when({"blocks_one": {"who": "this", "what": CREATURE}}, {"destroy": {"together": ["that", "this"]}})]},
    "Innocent Traveler": {"e7311c": [when(UPKEEP, {"pay": {"who": "each_opponent", "cost": [{"sacrifice": {"what": CREATURE}}]}}, {"if": {"is": {"not": SOMEBODY}, "then": [{"transform": "this"}]}})]},
    "Voltstorm Angel": {"58aa47": [when({"step_begins": {"step": "begin_combat"}}, {"pay": {"cost": [{"pay_counters": {"kind": "energy", "count": 2}}], "then": [{"when_you_do": {"modes": [body(modify("this", {"add_keyword": "vigilance"}, {"add_keyword": "lifelink"})),
        body(modify({"each": every(CREATURE, "other", YOURS)}, {"add_pt": [1, 1]}))]}}]}})]},
    "Lantern Flare": {"f23795": {**body({"damage": {"amount": {"count": every(CREATURE, YOURS)}, "to": FIRST}}, {"gain_life": {"amount": {"count": every(CREATURE, YOURS)}}}, targets=[permanent(WALKER_TOO)])},
        "44a43f": body({"damage": {"amount": "x", "to": FIRST}}, {"gain_life": {"amount": "x"}}, targets=[permanent(WALKER_TOO)])},
    "Acquisitions Expert": {"f801f8": [when({"enters": "this"}, *reveals_and_discards({"party": "you"}), targets=[AN_OPPONENT])]},
    "Favorable Destiny": {"f614fa": [static("host", {"add_keyword": "shroud"}, **{"if": {"at_least": [{"count": every(CREATURE, {"controlled_by": {"controller_of": "host"}}, {"not": {"is": "host"}})}, 1]}})]},
    "Balancing Act": {"c66021": body({"pick": {"from": {"each": {"controlled_by": "that_player"}}, "who": "each_player", "count": {"lowest": {"among": "each_player", "value": {"count": {"controlled_by": "that_player"}}}}}},
        {"controller_sacrifices": {"except": [cards("battlefield", "any", "each_player"), "picked"]}},
        {"discard": {"who": "each_player", "count": {"plus": [{"hand_size_of": "whom"}, {"times": [-1, {"lowest": {"among": "each_player", "value": {"hand_size_of": "that_player"}}}]}]}}})},
    "Overlaid Terrain": {"932e85": [{"as_enters": [{"sacrifice_objects": {"each": every(LAND, YOURS)}}]}]},
    "Stubborn Burrowfiend": {"f83b98": [when({"becomes": {"what": "this", "word": "saddled"}}, {"mill": {"count": 2}}, modify("this", {"add_pt": [{"count_sel": FALLEN_CREATURES}] * 2}), **{"once_per_turn": True})]},
    "Creeping Chill": {"86a9cf": body({"damage": {"amount": 3, "to": "each_opponent"}}, {"gain_life": {"amount": 3}}), "76a5dd": [when({"moves": {"what": "this", "from": "library", "to": "graveyard"}}, {"pay": {"cost": ["exile_this"], "then": [{"damage": {"amount": 3, "to": "each_opponent"}}, {"gain_life": {"amount": 3}}]}}, **{"from": "graveyard"})]},
    "Skull Skaab": {"a23cdc": [when({"does": {"what": every(CREATURE, YOURS), "word": "exploits", "to": {"not": "token"}}}, {"create_token": {"token": "2/2 black Zombie creature token"}})]},
    "Beckoning Will-o'-Wisp": {"c91f23": [when({"step_begins": {"step": "begin_combat"}}, {"choose": {"what": {"player": "each_opponent"}}})], "daf0a7": [static(every(CREATURE, {"attacking_player": "chosen_player"}), {"add_pt": [1, 0]})]},
    "Second Chance": {"4e0b63": [when(UPKEEP, {"sacrifice_objects": "this"}, {"extra_turn": "you"}, **{"if": {"at_least": [5, {"life_of": "you"}]}})]},
    "Undercity Upheaval": {"7914d9": body({"counters_divided": {"targets": 0, "kind": "+1/+1"}}, modify({"each": every(CREATURE, YOURS)}, {"add_keyword": "vigilance"}), targets=[permanent(CREATURE, YOURS, min=0, max=99, divide={"count_sel": FALLEN_CREATURES})])},
    "Strax, Sontaran Nurse": {"846b0d": [activated([{"mana": "{2}"}, "tap", {"sacrifice": {"what": ARTIFACT}}], {"choose": {"what": {"player": "each_player"}, "random": True}}, {"when_you_do": body({"fight": ["this", FIRST]}, targets=[permanent(CREATURE, "other", {"controlled_by": "chosen_player"})])})]},
    "Sphere of Annihilation": {"58b63c": [when(UPKEEP, {"exile": {"together": ["this", {"each": every(WALKER_TOO, SPHERE)}, cards("graveyard", every(WALKER_TOO, SPHERE), "each_player")]}})]},
    "Night Dealings": {"c9d0f0": [when({"deals_damage": {"source": YOURS, "to": "opponent"}}, {"put_counters": {"on": "this", "kind": "theft", "count": "that_much"}})],
        "8104af": [activated([{"mana": "{2}{B}{B}"}, {"remove_counters": {"kind": "theft", "count": "x"}}], {"search": {"what": every(NONLAND, *MANA_VALUE_X["all"]) if "all" in MANA_VALUE_X else every(NONLAND, MANA_VALUE_X), "to": "hand"}})]},
    "Viper, Cruel Conspirator": {"9ff1b1": [activated([{"mana": "{B}"}], modify(FIRST, {"add_pt": [1, 1]}), targets=[permanent(ATTACKS_ALONE)])],
        "9de9ce": [activated([{"mana": "{B}"}], *one_of(("deathtouch", {"add_keyword": "deathtouch"}), ("lifelink", {"add_keyword": "lifelink"}), what=FIRST), targets=[permanent(ATTACKS_ALONE)])]},
    "Entrails Feaster": {"23301c": [when(UPKEEP, {"pick": {"from": cards("graveyard", CREATURE, "each_player"), "up_to": True}}, {"exile": "picked"}, {"if": {"is": IT_MOVED, "then": [{"put_counters": {"on": "this", "kind": "+1/+1"}}], "else": [{"tap": "this"}]}})]},
    "Otherworldly Escort": {"702a24": [when({"dies": "this"}, {"put_onto_battlefield": {"what": "this", "counters": [["charge", 4]], "gives": [{"set_creature_types": ["Spirit", "Detective"]}]}}, **{"if": {"not": {"matches": ["this", {"subtype": "Spirit"}]}}})],
        "30aa32": [activated([{"mana": "{1}{W}"}, "tap", {"remove_counters": {"kind": "charge"}}], {"destroy": FIRST}, targets=[permanent(CREATURE, {"where": {"at_least": [{"happened": {"deals_damage": {"source": {"is": "whom"}, "to": "you"}}}, 1]}})])]},
    "Liege of the Hollows": {"d5e55a": [when({"dies": "this"}, {"pay": {"who": {"starting_with": "you"}, "cost": [{"mana": "{X}"}], "then": [{"add_up": "x"}]}}, {"create_token": {"who": "each_player", "token": "1/1 green Squirrel creature token", "count": {"added_up": "whom"}}})]},
    "Jiang Yanggu": {"7225f1": [activated([{"loyalty": -1}], {"if": {"is": {"not": have(every(CREATURE, {"named": "Mowu"}))}, "then": [{"create_token": {"token": "Mowu, a legendary 3/3 green Dog creature token"}}]}})]},
    "Henry Wu, InGen Geneticist": {"1f6eea": [when({"does": {"what": every(CREATURE, YOURS), "word": "exploits", "to": {"not": {"subtype": "Human"}}}}, {"draw": {}}, {"if": {"is": {"at_least": [{"power_of": "aimed"}, 3]}, "then": [{"create_token": {"token": "Treasure"}}]}})]},
    "Unnatural Aggression": {"b4b0b3": body({"fight": [FIRST, SECOND]}, modify(SECOND, {"rule": "exiled_instead_of_dying"}), targets=[permanent(CREATURE, YOURS), permanent(CREATURE, THEIRS)])},
    "Artificer's Hex": {"418ad0": [when(UPKEEP, {"destroy": {"each": every(CREATURE, {"has_attached": {"is": "host"}})}}, **{"if": {"at_least": [{"count": every(CREATURE, {"has_attached": {"is": "host"}})}, 1]}})]},
    "Magma Pummeler": {"924a3a": [{"change_damage": {"to": {"permanents": "this"}, "if": {"matches": ["this", {"has_counter": "+1/+1"}]}, "prevent": "that_much", "anyway": True, "then": [{"remove_counters": {"from": "this", "kind": "+1/+1", "count": "that_much"}},
        {"when_you_do": body({"damage": {"amount": "counters_removed", "to": FIRST}}, targets=[target("any_target")])}]}}]},
    "Thunderkin Awakener": {"0d6536": [when({"attacks": "this"}, {"put_onto_battlefield": {"what": FIRST, "tapped": True, "attacking": True}}, {"later": {"when": EACH_END_STEP, "do": [{"sacrifice_objects": "last"}]}},
        targets=[grave(every(CREATURE, {"subtype": "Elemental"}), {"toughness_at_most": {"plus": [{"toughness_of": "this"}, -1]}})])]},
    "Thicket Elemental": {"53674d": [when({"enters": "this"}, {"may": {"do": [{"dig_until": {"until": CREATURE}}, {"put_onto_battlefield": {"what": "last"}}, {"shuffle": "you"}]}}, **{"if": "kicked"})]},
    "Herd Migration": {"8216d5": body({"create_token": {"token": "3/3 green Beast creature token", "count": DOMAIN}}), "2f6182": [activated([{"mana": "{1}{G}"}, "discard_this"], {"search": {"what": BASIC_LAND, "to": "hand"}}, {"gain_life": {"amount": 3}}, **{"from": "hand"})]},
    "Repopulate": {"1851f2": body({"shuffle_into_library": cards("graveyard", CREATURE, FIRST)}, targets=[ANY_PLAYER])},
    "Flameblade Angel": {"a514a0": [when({"any_of": [{"deals_damage": {"source": THEIRS, "to": "you"}}, {"is_dealt": {"what": YOURS, "by": THEIRS, "source": True}}]}, {"may": {"do": [{"damage": {"amount": 1, "to": {"controller_of": "that"}}}]}})]},
    "Covenant of Minds": {"f4f1b2": body({"reveal": top(3)}, {"may": {"who": FIRST, "do": [{"return_to_hand": "last"}], "otherwise": [{"put_into_graveyard": "last"}, {"draw": {"count": 5}}]}}, targets=[AN_OPPONENT])},
    "Wirefly Hive": {"75f84e": [activated([{"mana": "{3}"}, "tap"], {"flip_coins": {"win": [{"create_token": {"token": "2/2 colorless Insect artifact creature token with flying named Wirefly"}}], "lose": [{"destroy": {"each": {"named": "Wirefly"}}}]}})]},
    "Ultimate Nullification": {"7208ac": body({"exile": {"together": [EACH_CREATURE, cards("graveyard", "any", "each_player")]}}, {"put_on_library": {"what": "this", "bottom": True}})},
    "Swallow Whole": {"7ca815": body({"exile": FIRST}, {"put_counters": {"on": "paid", "kind": "+1/+1"}}, targets=[permanent(CREATURE, "tapped")])},
    "Lost in the Woods": {"d0f2e0": [when({"attacks_player": {"what": CREATURE, "whom": "you", "planeswalkers": True}}, {"reveal": top()}, {"if": {"is": {"matches": ["last", {"subtype": "Forest"}]}, "then": [{"remove_from_combat": "that"}]}}, {"put_on_library": {"what": top(), "bottom": True}})]},
    "Livio, Oathsworn Sentinel": {"f0795c": [activated([{"mana": "{1}{W}"}], {"may": {"who": {"controller_of": FIRST}, "do": [{"exile": FIRST}, {"put_counters": {"on": "last", "kind": "aegis"}}]}}, targets=[permanent(CREATURE, "other")])],
        "8c3af5": [activated([{"mana": "{2}{W}"}, "tap"], {"put_onto_battlefield": {"what": cards("exile", {"has_counter": "aegis"}, "each_player")}})]},
    "Combadge": {"a88b1f": [static("host", {"add_ability": when({"attacks": "this"}, modify("this", {"rule": "cant_be_blocked"}), **{"while": have(every(CREATURE, "other", {"has_attached": {"subtype": "Communicator"}}))})})]},
    "Distant Memories": {"4d44f4": body({"pick": {"from": cards("library"), "search": True}}, {"exile": "picked"}, {"shuffle": "you"}, {"may": {"who": "each_opponent", "do": [{"return_to_hand": "last"}]}}, {"if": {"is": {"not": SOMEBODY}, "then": [{"draw": {"count": 3}}]}})},
    "Aether Gust": {"4ed236": body(owners_top_or_bottom(FIRST), targets=[target({"any_of": [{"spell": {"any_of": [{"color": "R"}, {"color": "G"}]}}, {"permanent": {"any_of": [{"color": "R"}, {"color": "G"}]}}]})])},
    "Flesh": {"5762f0": body({"exile": FIRST}, {"put_counters": {"on": SECOND, "kind": "+1/+1", "count": {"power_of": "last"}}}, targets=[target({"card_in": {"zone": "graveyard", "filter": CREATURE}}), permanent(CREATURE)])},
    "Yannik, Scavenging Sentinel": {"202dca": [when({"enters": "this"}, {"pick": {"from": {"each": every(CREATURE, "other", YOURS)}}}, {"exile_until_leaves": "picked"}, {"if": {"is": {"at_least": [{"count_sel": "moved"}, 1]}, "then": [
        {"when_you_do": body({"counters_divided": {"targets": 0, "kind": "+1/+1"}}, targets=[permanent(CREATURE, min=0, max=99, divide={"power_of": "moved"})])}]}})]},
    "Simic Guildmage": {"c467f9": [activated([{"mana": "{1}{G}"}], {"move_counters": {"from": FIRST, "to": SECOND, "kind": "+1/+1", "count": 1}}, targets=[permanent(CREATURE), permanent(CREATURE, {"controlled_by": {"controller_of": FIRST}}, another=True)])],
        "7b4379": [activated([{"mana": "{1}{U}"}], {"pick": {"from": {"each": every({"enchantable_by": FIRST}, {"not": {"has_attached": {"is": FIRST}}}, {"controlled_by": {"controller_of": {"each": {"has_attached": {"is": FIRST}}}}})}}}, {"attach": {"what": FIRST, "to": "picked"}},
            targets=[permanent({"subtype": "Aura"}, {"attached_to": {"each": "any"}})])]},
    "Write into Being": {"c20e04": body({"pick": {"from": top(2)}}, {"manifest": {"what": "picked"}}, {"choose": {"what": {"word": ["top", "bottom"]}}}, {"if": {"is": {"chose": "top"}, "then": [{"put_on_library": {"what": "rest"}}], "else": [{"put_on_library": {"what": "rest", "bottom": True}}]}})},
    "Chain of Plasma": {"c13fc5": body({"damage": {"amount": 3, "to": FIRST}}, {"pay": {"who": {"together": [FIRST, {"controller_of": FIRST}]}, "cost": [{"discard": {}}], "then": [{"may": {"who": "that_player", "do": [{"copy_spell": {"what": "this", "who": "that_player", "new_targets": True}}]}}]}}, targets=[target("any_target")])},
    "Invader Parasite": {"cf160e": [when({"enters": every(LAND, THEIRS, {"shares": {"what": "name", "with": cards("exile", "exiled_with_this", "each_player")}})}, {"damage": {"amount": 2, "to": {"controller_of": "that"}}})]},
    "Halls of Mist": {"7d8cd6": [static(every(CREATURE, {"where": {"last_turn": {"of": {"controller_of": "whom"}, "is": {"at_least": [{"happened": {"attacks": {"is": "whom"}}}, 1]}}}}), {"rule": "cant_attack"})]},
    "Prismatic Boon": {"99d55a": body({"choose": {"what": "color"}}, modify(FIRST, {"add_keyword": {"protection": {"chosen": "color"}}}), targets=[permanent(CREATURE, min="x", max="x")])},
    "Woodcaller Automaton": {"49e864": [when({"enters": "this"}, {"untap": FIRST}, modify(FIRST, {"add_type": "creature"}, {"add_subtype": "Treefolk"}, {"add_keyword": "haste"}, {"set_pt": [{"power_of": "this"}, {"toughness_of": "this"}]}, until="forever"), targets=[permanent(LAND, YOURS)], **{"if": "was_cast"})]},
    "Wake to Slaughter": {"471bba": body({"choose": {"what": {"player": "each_opponent"}}}, {"pick": {"who": "chosen_player", "from": FIRST}}, {"return_to_hand": "picked"}, {"put_onto_battlefield": {"what": "rest", "yours": True}}, modify("last", {"add_keyword": "haste"}, until="forever"),
        {"later": {"when": EACH_END_STEP, "do": [{"exile": "last"}]}}, targets=[grave(CREATURE, min=0, max=2)])},
    "Radiant, Serra Archangel": {"15a9d2": [activated([{"tap_others": {"what": every(CREATURE, "other", FLYING)}}], {"choose": {"what": "color"}}, modify("this", {"add_keyword": {"protection": {"chosen": "color"}}}))]},
    "Revival Experiment": {"2ba547": body({"pick": {"from": cards("graveyard"), "limit": {"each_of": [{"type": k} for k in ("artifact", "battle", "creature", "enchantment", "land", "planeswalker")]}, "count": 6, "up_to": True}}, {"put_onto_battlefield": {"what": "picked"}},
        {"lose_life": {"amount": {"times": [3, {"count_sel": "moved"}]}}}, {"exile": "this"})},
    "Calibrated Blast": {"758a05": body({"dig_until": {"until": NONLAND}}, {"if": {"is": {"at_least": [{"count_sel": "last"}, 1]}, "then": [{"when_you_do": body({"damage": {"amount": {"mana_value_of": "last"}, "to": FIRST}}, targets=[target("any_target")])}]}},
        {"put_on_library": {"what": "dug", "bottom": True, "random": True}})},
    "Latulla's Orders": {"37da36": [when({"deals_damage": {"source": "host", "to": "player", "combat_only": True}}, {"may": {"do": [{"destroy": FIRST}]}}, targets=[permanent(ARTIFACT, {"controlled_by": "that_player"})])]},
    "Arcanum Wings": {"0e3dae": [activated([{"mana": "{2}{U}"}], {"pick": {"from": cards("hand", every({"subtype": "Aura"}, {"could_enchant": "host"})), "up_to": True}},
        {"if": {"is": {"all": [{"at_least": [{"count_sel": "picked"}, 1]}, {"matches": ["this", every("on_battlefield", {"owner": "you"})]}]}, "then": [
        {"put_onto_battlefield": {"what": "picked", "attached_to": "host"}}, {"return_to_hand": "this"}]}}, **{"called": "aura swap"})]},
    "Lullmage's Domination": {"edbac1": [{"change_cost": {"spells": "this", "targets": every(CREATURE, {"controlled_by": players({"at_least": [{"count_sel": cards("graveyard", "any", "whom")}, 8]}, "each_player")}), "by": -3}}]},
    "Bringer of the Red Dawn": {"9b5a2d": [when(UPKEEP, {"may": {"do": HASTY_STEAL}}, targets=[permanent(CREATURE)])]},
    "Kaboom!": {"21c330": body({"for_each": {"of": FIRST, "do": [{"dig_until": {"until": NONLAND}}, {"damage": {"amount": {"mana_value_of": "last"}, "to": {"together": ["that", "that_player"]}}}, {"put_on_library": {"what": "dug", "bottom": True, "ordered": True}}]}},
        targets=[target({"any_of": [{"player": "any"}, {"permanent": {"type": "planeswalker"}}]}, min=0, max=99)])},
    "Knight of the Holy Nimbus": {"33f25e": [static("this", {"rule": "always_regenerates"})], "3936d0": [activated([{"mana": "{2}"}], modify("this", NO_REGENERATION), **{"by": "each_opponent"})]},
    "Guild Feud": {"11bad2": [when(UPKEEP, {"pick": {"who": {"together": [FIRST, "you"]}, "from": {"top_cards": {"who": "that_player", "count": 3}}, "what": CREATURE, "up_to": True, "reveal": True}}, {"put_onto_battlefield": {"what": "picked"}}, {"put_into_graveyard": "rest"},
        {"fight": [{"among": {"those": "picked", "what": {"controlled_by": FIRST}}}, {"among": {"those": "picked", "what": YOURS}}]}, targets=[AN_OPPONENT])]},
    "Miasma Demon": {"8cbe5d": [when({"enters": "this"}, {"pick": {"from": cards("hand"), "any_number": True}}, {"discard_cards": "picked"}, {"if": {"is": {"at_least": [{"count_sel": "picked"}, 1]}, "then": [
        {"when_you_do": body(modify(FIRST, {"add_pt": [-2, -2]}), targets=[permanent(CREATURE, min=0, max={"count_sel": "picked"})])}]}})]},
    "Blind with Anger": {"4b92a7": body(*HASTY_STEAL, targets=[permanent(CREATURE, {"not": {"supertype": "legendary"}})])},
    "Din of the Fireherd": {"44c7f8": body({"create_token": {"token": "5/5 black and red Elemental creature token"}}, {"sacrifice": {"who": FIRST, "what": CREATURE, "count": {"count": every(CREATURE, YOURS, {"color": "B"})}}},
        {"sacrifice": {"who": FIRST, "what": LAND, "count": {"count": every(CREATURE, YOURS, {"color": "R"})}}}, targets=[AN_OPPONENT])},
    "Rites of Initiation": {"40cc21": body({"choose": {"what": {"number": [0, {"hand_size_of": "you"}]}}}, {"discard": {"count": "chosen_number", "random": True}}, modify({"each": every(CREATURE, YOURS)}, {"add_pt": ["chosen_number", 0]}))},
    "Sift Through Sands": {"9677d9": body({"draw": {"count": 2}}, {"discard": {}}, {"if": {"is": {"all": [did({"casts_spell": {"what": {"named": n}}}) for n in ("Peer Through Depths", "Reach Through Mists")]},
        "then": [{"may": {"do": [{"search": {"what": {"named": "The Unspeakable"}, "to": "battlefield"}}]}}]}}), "d9a9ec": []},
    "Seedling Charm": {"2bc3bb": {"modes": [body({"return_to_hand": FIRST}, targets=[permanent({"subtype": "Aura"}, {"attached_to": EACH_CREATURE})]), body({"regenerate": FIRST}, targets=[permanent(CREATURE, {"color": "G"})]),
        body(modify(FIRST, {"add_keyword": "trample"}), targets=[permanent(CREATURE)])]}},
    "Valley Rannet": {"ce682c": [typecycling("{2}", "Mountain"), typecycling("{2}", "Forest")]},
    "Highland Berserker": {"3b9e68": [when(ALLY_COMES, {"may": {"do": [modify({"each": every(CREATURE, {"subtype": "Ally"}, YOURS)}, {"add_keyword": "first_strike"})]}})]},
    "Nick Fury, Spymaster": {"c140d3": [when({"attacks_alone": every(CREATURE, YOURS)}, {"draw": {}}, {"pick": {"from": cards("hand", every(CREATURE, {"mana_value_at_most": 3})), "up_to": True}}, {"put_onto_battlefield": {"what": "picked", "tapped": True, "attacking": True}},
        modify("last", {"add_keyword": "indestructible"}))]},
    "Bloodbraid Marauder": {"52d5c2": [static("this", {"add_keyword": "cascade"}, **{"in": ["stack"], "if": DELIRIUM})]},
    "Synchronized Eviction": {"6ddf60": [{"change_cost": {"spells": "this", "by": -2, "if": {"at_least": [{"alike": {"of": {"each": every(CREATURE, YOURS)}, "what": "creature_type"}}, 2]}}}], "71e9f8": body({"put_on_library": {"what": FIRST, "under": 1}}, targets=[permanent(NONLAND)])},
    "Bala Ged Thief": {"f07bde": [when(ALLY_COMES, *reveals_and_discards({"count": every({"subtype": "Ally"}, YOURS)}), targets=[ANY_PLAYER])]},
    "Nyla, Shirshu Sleuth": {"1863a3": [when({"enters": "this"}, {"exile": FIRST}, {"if": {"is": {"at_least": [{"count_sel": "last"}, 1]}, "then": [{"lose_life": {"amount": {"mana_value_of": "last"}}}, {"create_token": {"token": "Clue", "count": {"mana_value_of": FIRST}}}]}}, targets=[grave(CREATURE, min=0)])],
        "3e4492": [when(END_STEP, {"return_to_hand": FIRST}, targets=[target({"card_in": {"zone": "exile", "filter": "exiled_with_this"}})], **{"if": {"not": have({"subtype": "Clue"})}})]},
    "Dragonlord's Prerogative": {"9d4be8": [static("this", {"rule": "cant_be_countered"}, **{"if": {"any_of": [{"paid": "additional"}, {"as_cast": 0}]}}), {"card": {"as_cast": [have({"subtype": "Dragon"})]}}]},
    "Ghastlord of Fugue": {"e4fea1": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"reveal": hand_of("that_player")}, {"pick": {"from": hand_of("that_player")}}, {"exile": "picked"})]},
    "Adamaro, First to Desire": {"0c8f2a": [static("this", {"define_pt": [{"highest": {"among": "each_opponent", "value": {"hand_size_of": "that_player"}}}] * 2})]},
    "Captured by the Consulate": {"b3fca5": [when({"casts_spell": {"who": "opponent", "what": "any"}}, {"if": {"is": {"matches": ["that", "single_target"]}, "then": [{"change_targets": {"of": "that", "to": "host"}}]}})]},
    "Dragonstorm Forecaster": {"ea714d": [activated([{"mana": "{2}"}, "tap"], {"search": {"what": {"any_of": [{"named": "Dragonstorm Globe"}, {"named": "Boulderborn Dragon"}]}, "to": "hand"}})]},
    "Arcbound Wanderer": {"f381f5": [{"keywords": [{"modular": "colors_spent"}]}]},
    "Total War": {"8be235": [when({"attack_with": {"who": "any", "what": CREATURE}}, {"destroy": {"each": every(CREATURE, {"controlled_by": "that_player"}, {"not": "tapped"}, {"not": {"subtype": "Wall"}}, {"not": {"this_turn": {"attacks": "any"}}}, {"not": "newly_controlled"})}})]},
    "Evil's Thrall": {"8911ac": body({"if": {"is": have(every({"subtype": "Villain"}, {"mana_value_at_least": {"plus": [1, {"mana_value_of": FIRST}]}})), "then": [modify(FIRST, "gain_control", until="end_of_your_next_turn")], "else": [modify(FIRST, "gain_control")]}},
        {"untap": FIRST}, modify(FIRST, {"add_keyword": "haste"}), targets=[permanent(CREATURE)])},
    "Chief Montgomery Scott": {"0064b6": [activated([{"mana": "{6}"}, "tap"], {"pick": {"from": cards("hand", {"any_of": [CREATURE, {"subtype": "Spacecraft"}]}), "up_to": True}}, {"put_onto_battlefield": {"what": "picked", "counters": [
        [kind, {"if": {"is": {"matches": ["picked", f]}, "then": {"kinds": {"of": {"each": every(LAND, YOURS)}, "what": "name"}}, "else": 0}}] for kind, f in (("+1/+1", CREATURE), ("charge", {"subtype": "Spacecraft"}))]}})]},
    "Lich": {"2081c1": [{"as_enters": [{"lose_life": {"amount": {"life_of": "you"}}}]}]},
    "Fairgrounds Trumpeter": {"8abdc5": [when(EACH_END_STEP, {"put_counters": {"on": "this", "kind": "+1/+1"}}, **{"if": did({"gets_counters": {"what": YOURS, "kind": "+1/+1"}})})]},
    "False Peace": {"a28df7": body({"rules_for": {"who": FIRST, "rules": [{"skip_step": "begin_combat"}], "until": {"next_turn_of": FIRST}}}, targets=[ANY_PLAYER])},
    "Kodama of the Center Tree": {"806410": [{"keywords": [{"soulshift": {"count": every({"subtype": "Spirit"}, YOURS)}}]}]},
    "Voq, Torchbearer": {"54d752": [{"enters_as_copy": {"of": CREATURE, "from": "graveyard", "except": [{"add_subtype": "Klingon"}, {"add_subtype": "Spy"}, {"add_keyword": "menace"}]}}]},
    "Exquisite Firecraft": {"e1b8c0": [static("this", {"rule": "cant_be_countered"}, **{"if": SPELL_MASTERY})]},
    "Zealous Persecution": {"5dd32a": body(modify({"each": every(CREATURE, YOURS)}, {"add_pt": [1, 1]}), modify({"each": every(CREATURE, THEIRS)}, {"add_pt": [-1, -1]}))},
    "Biomantic Mastery": {"56adfb": body({"draw": {"count": {"count": every(CREATURE, {"controlled_by": FIRST})}}}, {"draw": {"count": {"count": every(CREATURE, {"controlled_by": SECOND})}}}, targets=[ANY_PLAYER, target({"player": "any"}, another=True)])},
    "Crown of Empires": {"6e0f52": [activated([{"mana": "{3}"}, "tap"], {"if": {"is": {"all": [have(every(ARTIFACT, {"named": n})) for n in ("Scepter of Empires", "Throne of Empires")]}, "then": [modify(FIRST, "gain_control", until="forever")], "else": [{"tap": FIRST}]}}, targets=[permanent(CREATURE)])]},
    "Evolving Door": {"cde263": [activated([{"mana": "{1}"}, "tap", {"sacrifice": {"what": CREATURE}}], {"pick": {"from": cards("library", every(CREATURE, {"where": {"all": equal({"kinds": {"of": "whom", "what": "color"}}, {"plus": [1, {"kinds": {"of": "paid", "what": "color"}}]})}})), "search": True}},
        {"exile": "picked"}, {"shuffle": "you"}, {"cast": {"what": "last", "free": False}}, **{"sorcery_speed": True})]},
    "Weaver of Lies": {"dd5670": [when({"turned_face_up": "this"}, {"turn_face_down": FIRST}, targets=[permanent(CREATURE, "other", MORPHS, min=0, max=99)])]},
    "Doubling Chant": {"a75f0f": body({"for_each": {"of": {"each": every(CREATURE, YOURS)}, "do": [{"pick": {"from": cards("library", every(CREATURE, {"shares": {"what": "name", "with": "that"}}, {"not": "noted"})), "up_to": True, "search": True}}, {"note_objects": "picked"}]}},
        {"put_onto_battlefield": {"what": cards("library", "noted")}}, {"shuffle": "you"})},
    "Mohiam, Imperial Truthsayer": {"2589f7": [when(END_STEP, {"pay": {"cost": "{2}", "then": [{"when_you_do": body({"exile": {"top_cards": {"who": FIRST, "count": 1}}}, {"for_each": {"of": {"among": {"those": "last", "what": NONLAND}}, "do": [
        {"lose_life": {"who": {"owner_of": "that"}, "amount": {"mana_value_of": "that"}}}, {"action": {"plot": "that"}}]}}, targets=[target({"player": "any"}, min=2, max=2)])}]}})]},
    "Corruption of Towashi": {"e5c838": [when({"any_of": [{"transforms": YOURS}, {"enters": every(YOURS, "transformed")}]}, {"may": {"do": [{"draw": {}}, {"does": {"who": "you", "what": "this", "word": ONCE}}]}}, **NOT_YET)]},
    "Flamebreak": {"d60dd3": body({"damage": {"amount": 3, "to": {"together": [{"each": every(CREATURE, {"not": FLYING})}, "each_player"]}}}, modify({"among": {"those": "damaged", "what": CREATURE}}, NO_REGENERATION))},
    "Sigardian Paladin": {"42f321": [static("this", {"add_keyword": "trample"}, {"add_keyword": "lifelink"}, **{"if": did({"gets_counters": {"what": CREATURE, "kind": "+1/+1", "by": "you"}})})]},
    "Flame-Wreathed Phoenix": {"5af66f": [when({"enters": "this"}, modify("this", {"add_keyword": "haste"}, {"add_ability": when({"dies": "this"}, {"return_to_hand": "this"})}, until="forever"), **{"if": {"not": {"matches": ["this", {"marked": "tribute"}]}}})]},
    "Power Plant Worker": {"be9fc2": [activated([{"mana": "{3}"}], {"if": {"is": {"all": [have(every(CREATURE, {"named": n})) for n in ("Mine Worker", "Tower Worker")]}, "then": [{"put_counters": {"on": "this", "kind": "+1/+1", "count": 2}}], "else": [modify("this", {"add_pt": [2, 2]})]}}, **{"once_per_turn": True})]},
    "Cinderheart Giant": {"8457e4": [when({"dies": "this"}, {"pick": {"from": {"each": every(CREATURE, THEIRS)}, "random": True}}, {"damage": {"amount": 7, "to": "picked"}})]},
    "Storm Herald": {"710126": [when({"enters": "this"}, {"pick": {"from": cards("graveyard", every({"subtype": "Aura"}, {"could_enchant": {"each": every(CREATURE, YOURS)}})), "any_number": True}}, {"for_each": {"of": "picked", "do": [{"pick": {"from": {"each": every(CREATURE, YOURS, {"enchantable_by": "that"})}}},
        {"put_onto_battlefield": {"what": "that", "attached_to": "picked", "yours": True}}, modify("last", {"rule": "exiled_instead_of_leaving"}, until="forever"), {"later": {"when": END_STEP, "do": [{"exile": "last"}]}}]}})]},
    "Nivix, Aerie of the Firemind": {"c54c57": [activated([{"mana": "{2}{U}{R}"}, "tap"], {"exile": top()}, {"may_play": {"what": "last", "until": "your_next_turn", "only_cast": True, "spell": INSTANT_OR_SORCERY}})]},
    "Nantuko Shrine": {"b358f9": [when({"casts_spell": {"who": "any"}}, {"create_token": {"who": "that_player", "token": "1/1 green Squirrel creature token", "count": NAMESAKES}})]},
    "Indrik Umbra": {"667b6b": [static("host", {"add_pt": [4, 4]}, {"add_keyword": "first_strike"}, {"combat": {"lures": CREATURE}})]},
    "Alex Wilder, Runaway": {"3b8efa": [when({"enters": {"any_of": ["this", every(CREATURE, "other", YOURS)]}}, modify("that", {"add_pt": [2, 0]}, {"add_keyword": "haste"}), **{"if": {"matches": ["that", {"cast_from": ["graveyard", "exile", "library", "command"]}]}})]},
    "The Guardian of Forever": {"19087f": [activated([{"mana": "{4}"}, {"sacrifice": {"what": every(CREATURE, "other", {"not": "token"})}}], {"later": {"when": EACH_END_STEP, "do": [{"put_onto_battlefield": {"what": "paid"}}]}})]},
    "Mudslide": {"57325e": [when(EACH_UPKEEP, {"pick": {"who": "that_player", "from": {"each": every(CREATURE, "tapped", {"not": FLYING}, {"controlled_by": "that_player"})}, "any_number": True}}, {"if": {"is": {"at_least": [{"count_sel": "picked"}, 1]}, "then": [
        {"pay": {"who": "that_player", "cost": "{2}", "times": {"count_sel": "picked"}, "then": [{"untap": "picked"}]}}]}})]},
    "Traumatic Revelation": {"b9cd31": body({"reveal": hand_of(FIRST)}, {"pick": {"from": hand_of(FIRST, {"any_of": [CREATURE, {"type": "battle"}]}), "up_to": True}}, {"if": {"is": {"at_least": [{"count_sel": "picked"}, 1]}, "then": [{"discard_cards": "picked"}],
        "else": [{"create_token": {"token": "Incubator"}}, {"put_counters": {"on": "last", "kind": "+1/+1", "count": 3}}]}}, targets=[AN_OPPONENT])},
    "Meandering Towershell": {"16fde3": [when({"attacks": "this"}, {"exile": "this"}, {"later": {"when": {"step_begins": {"step": "declare_attackers"}}, "do": [{"put_onto_battlefield": {"what": "last", "yours": True, "tapped": True, "attacking": True}}], "if": {"not": {"at_least": [{"happened": {"attacks": "this"}}, 1]}}}})]},
    "Corpse Cobble": {"fe14f8": body({"create_token": {"token": "0/0 blue and black Zombie creature token with menace", "except": [{"set_pt": [{"power_of": "paid"}] * 2}]}})},
    "Bomb Squad": {"2454f0": [when({"gets_counters": {"what": CREATURE, "kind": "fuse", "reaches": 4}}, {"remove_all_counters": {"from": "that", "kind": "fuse"}}, {"destroy": "that"}, {"damage": {"amount": 4, "from": "that", "to": {"controller_of": "that"}}})]},
    "Gandalf, Wandering Wizard": {"4867a3": [activated([{"mana": "{6}"}], {"shuffle_into_library": "this"}, {"draw": {"who": {"owner_of": "this"}, "count": 3}})]},
    "Hold for Ransom": {"c924f7": [static("host", {"rule": "cant_attack"}, {"rule": "cant_block"}, {"add_ability": activated([{"mana": "{7}"}], {"controller_sacrifices": "giver"}, {"draw": {"who": {"controller_of": "giver"}}}, **{"sorcery_speed": True})})]},
    "Roots of Life": {"4d813e": [{"as_enters": [{"choose": {"what": {"word": ["Island", "Swamp"]}}}]}], "43da43": [when({"becomes_tapped": every(LAND, THEIRS, {"subtype": k})}, {"gain_life": {"amount": 1}}, **{"while": {"chose": k}}) for k in ("Island", "Swamp")]},
    "Lightning Coils": {"5dafbb": [when(UPKEEP, {"remove_all_counters": {"from": "this", "kind": "charge"}}, {"create_token": {"token": "3/1 red Elemental creature token with haste", "count": "counters_removed"}}, {"later": {"when": EACH_END_STEP, "do": [{"exile": "last"}]}},
        **{"if": {"at_least": [{"counters_on": {"on": "this", "kind": "charge"}}, 5]}})]},
    "Churning Reservoir": {"0c9a2c": [activated([{"mana": "{2}"}, "tap"], {"create_token": {"token": "1/1 red Phyrexian Goblin creature token"}}, **{"if": {"any_of": [did({"loses_counters": {"what": YOURS, "kind": "oil"}}), did({"moves": {"what": {"has_counter": "oil"}, "from": "battlefield", "to": "graveyard"}})]}})]},
    "Trickster's Stratagem": {"dd1daf": body(owners_top_or_bottom(FIRST, {"under": 1}), {"action": {"connive": {"what": SECOND}}}, targets=[permanent(CREATURE, THEIRS), permanent(CREATURE, YOURS, min=0)])},
    "Assembled Alphas": {"228632": [when({"any_of": [{"blocks_one": {"who": "this", "what": CREATURE}}, {"blocked_by": {"who": "this", "by": CREATURE}}]}, {"damage": {"amount": 3, "to": {"together": ["that", {"controller_of": "that"}]}}})]},
    "Koya, Death from Above": {"ceb9cb": [when({"enters": "this"}, {"exile": FIRST}, {"later": {"when": EACH_END_STEP, "do": [{"pay": {"cost": "{3}{B}", "else": [{"put_onto_battlefield": {"what": "last"}}]}}]}}, targets=[permanent(CREATURE, "other", min=0)])]},
    "Nadu, Winged Wisdom": {"16d2db": [static(every(CREATURE, YOURS), {"add_ability": when({"becomes_target": {"what": "this", "by": "any"}}, {"reveal": top()}, {"if": {
        "is": {"matches": ["last", LAND]}, "then": [{"put_onto_battlefield": {"what": "last"}}], "else": [{"return_to_hand": "last"}]}}, times_per_turn=2)})]},
    "Liquid Fire": {"dc0150": [{"card": {"additional_costs": [{"do": [{"choose": {"what": {"number": [0, 5]}}}]}]}}],
        "b64c19": body({"damage": {"to": {"together": [FIRST, {"controller_of": FIRST}]}, "amount": {
            "if": {"is": {"matches": ["whom", "on_battlefield"]}, "then": "chosen_number", "else": {"plus": [5, {"times": [-1, "chosen_number"]}]}}}}}, targets=[permanent(CREATURE)])},
    "Kaervek's Hex": {"3f48cb": body({"damage": {"to": {"each": every(CREATURE, {"any_of": [{"color": "G"}, {"not": {"color": "B"}}]})}, "amount": {"plus": [
        {"if": {"is": {"matches": ["whom", {"color": "B"}]}, "then": 0, "else": 1}}, {"if": {"is": {"matches": ["whom", {"color": "G"}]}, "then": 1, "else": 0}}]}}})},
    "Devout Harpist": {"914980": [activated(["tap"], {"destroy": FIRST}, targets=[permanent(ON_A_CREATURE)])]},
    "Piety Charm": {"84101f": {"modes": [body({"destroy": FIRST}, targets=[permanent(ON_A_CREATURE)]), body(modify(FIRST, {"add_pt": [2, 2]}), targets=[permanent(CREATURE, {"subtype": "Soldier"})]),
                                         body(modify({"each": every(CREATURE, YOURS)}, {"add_keyword": "vigilance"}))]}},
    "Dralnu's Pet": {"54370d": [{"card": {"kicker": [{"mana": "{2}{B}"}, {"discard": {"what": CREATURE}}]}}],
        "796f12": [{"enters_with": {"gives": [{"add_keyword": "flying"}], "counters": [["+1/+1", {"mana_value_of": "paid"}]], "if": "kicked"}}]},
    "Mangara's Equity": {"41d17c": [{"as_enters": [{"choose": {"what": {"colors": ["B", "R"]}}}]}], "4d4ebc": [
        when({"deals_damage": {"source": every(CREATURE, {"chosen": "color"}), "to": "you"}}, {"damage": {"amount": "that_much", "to": "that"}}),
        when({"is_dealt": {"what": every(CREATURE, YOURS, {"color": "W"}), "by": every(CREATURE, {"chosen": "color"}), "source": True}}, {"damage": {"amount": "that_much", "to": "that"}})]},
    "Knollspine Invocation": {"fea56f": [activated([{"mana": "{X}"}, {"discard": {"what": MANA_VALUE_X}}], {"damage": {"amount": "x", "to": FIRST}}, targets=[target("any_target")])]},
    "Lost in Thought": {"99e4af": [static("host", {"rule": "cant_attack"}, {"rule": "cant_block"}, {"rule": "cant_activate"}, **{"if": HOST_HEEDS}),
        {"rules_for": {"who": HOSTS_PLAYER, "rules": [pay_to_ignore([{"exile": {"what": "any", "from": "graveyard", "count": 3}}])]}}]},
    "Roar of Jukai": {"d7b971": [{"keywords": [{"splice": {"filter": {"subtype": "Arcane"}, "cost": [{"do": [
        {"choose": {"what": {"player": "each_opponent"}}}, {"gain_life": {"who": "chosen_player", "amount": 5}}]}]}}]}]},
    "Equipoise": {"f8e6c2": [when(UPKEEP, {"for_each": {"of": FIRST, "do": [step for kind in (LAND, ARTIFACT, CREATURE) for step in (
        {"pick": {"from": {"each": every(kind, {"controlled_by": "that_player"})}, "count": {"highest": {"among": "you", "value": {"plus": [
            {"count": every(kind, {"controlled_by": FIRST})}, {"times": [-1, {"count": every(kind, YOURS)}]}]}}}}}, {"phase_out": {"what": "picked"}})]}}, targets=[ANY_PLAYER])]},
    "Case of the Gorgon's Kiss": {"f5a82e": [{"when": {"at_least": [{"happened": {"moves": {"what": every(CREATURE, {"not": "token"}), "to": "graveyard"}}}, 3]}}]},
    "Case of the Burning Masks": {"878b97": [{"when": {"at_least": [{"objects_of": {"deals_damage": {"source": YOURS, "to": "anything"}}}, 3]}}]},
    "Dust": {"0d1e9c": body({"exile": FIRST}, targets=[permanent(CREATURE, {"has_counter": "-1/-1"}, min=0, max=99)])},
    "Wall of Dust": {"d20916": [when({"blocks_one": {"who": "this", "what": CREATURE}}, modify("that", {"rule": "cant_attack"}, until={"next_turn_of": {"controller_of": "that"}}))]},
    "Dubious Challenge": {"d54491": body({"look_at": top(10)}, {"pick": {"from": "last", "what": CREATURE, "up_to": True, "count": 2}}, {"exile": "picked"}, {"shuffle": "you"},
        {"pick": {"who": FIRST, "from": "last", "up_to": True}}, {"put_onto_battlefield": {"what": "picked", "under": FIRST}},
        {"put_onto_battlefield": {"what": "rest", "yours": True}}, targets=[AN_OPPONENT])},
    "Shaman's Trance": {"03d07c": body(rule_this_way({"except": ["each_player", "you"]}, rules=[{"cant_play": every(LAND, {"in_zone": "graveyard"})}, {"cant_cast": {"from": ["graveyard"]}}]),
        rule_this_way("you", rules=["others_graveyards"]))},
    "Sword of the Ages": {"3ac830": [activated(["tap", "sacrifice_this", {"sacrifice": {"what": CREATURE, "count": "x"}}], {"damage": {"amount": {"power_of": {"among": {"those": "paid", "what": CREATURE}}}, "to": FIRST}},
        {"exile": {"together": ["this", "paid"]}}, targets=[target("any_target")])]},
    "Giant Oyster": {"972dec": [activated(["tap"], modify(FIRST, {"rule": "doesnt_untap"}, until={"while_this": "tapped"}),
        {"later": {"when": {"step_begins": {"step": "draw"}}, "every": True, "until": {"while_this": "tapped"}, "do": [{"put_counters": {"on": FIRST, "kind": "-1/-1"}}]}},
        {"later": {"when": {"any_of": [{"leaves": "this"}, {"becomes_untapped": "this"}]}, "do": [{"remove_all_counters": {"from": FIRST, "kind": "-1/-1"}}]}}, targets=[permanent(CREATURE, "tapped")])]},
    "Necromancer's Magemark": {"9c7dde": [{"instead_of_graveyard": {"what": every(CREATURE, YOURS, ENCHANTED), "to": "hand", "dying": True}}]},
    "Canal Courier": {"d03af6": [when({"attacks": "this"}, modify("this", {"rule": "cant_be_blocked"}, until="end_of_combat"), **{"while": {"all": [
        {"matches": ["this", {"attacking_player": "each_player"}]}, {"at_least": [{"count": every(CREATURE, "other", {"attacking_player": {"except": ["each_player", {"defending": "this"}]}})}, 1]}]}})]},
    "Interdict": {"38c218": body({"draw": {}}), "c0abf4": body({"counter": FIRST}, modify("last", {"rule": "cant_activate"}), targets=[target({"ability": every("activated_ability", {"any_of": [ARTIFACT, CREATURE, ENCHANTMENT, LAND]})})])},
    "Spark Rupture": {"6c2899": [static(every({"type": "planeswalker"}, {"has_counter": "loyalty"}), "lose_all_abilities", {"set_types": ["creature"]},
                                      {"set_pt": [{"counters_on": {"on": "whom", "kind": "loyalty"}}, {"counters_on": {"on": "whom", "kind": "loyalty"}}]})]},
    "Odric, Blood-Cursed": {"4b8af6": [when({"enters": "this"}, {"create_token": {"token": "Blood token", "count": {"plus": [
        {"if": {"is": have(every(CREATURE, {"has_keyword": k} if k == "hexproof" else {"keyword": k})), "then": 1, "else": 0}} for k in POWERS]}}})]},
    "Revoke Demise": {"e983c0": [{"change_cost": {"spells": "this", "targets": every(CREATURE, {"mana_value_at_most": 3}), "by": -2}}]},
    "Lethal Exploit": {"538dba": {"card": {"counted_as_cast": [{"count": every(CREATURE, YOURS, words.MODIFIED)}]}, **body(
        modify(FIRST, {"add_pt": [-2, -2]}, {"add_pt": [{"times": [-1, {"counted_as_cast": 0}]}, {"times": [-1, {"counted_as_cast": 0}]}]}), targets=[permanent(CREATURE)])}},
    "Price of Betrayal": {"5738fa": body({"remove_counters": {"from": FIRST, "count": 5, "up_to": True}}, targets=[target({"any_of": [
        {"permanent": {"any_of": [ARTIFACT, CREATURE, {"type": "planeswalker"}]}}, {"player": "opponent"}]})])},
    "Caller of the Hunt": {"f1257e": [{"card": {"additional_costs": [{"do": [{"choose": {"what": "creature_type"}}]}]}}],
                           "65e6f9": [static("this", {"define_pt": [{"count": every(CREATURE, {"chosen": "creature_type"})}, {"count": every(CREATURE, {"chosen": "creature_type"})}]})]},
    "Charmed Pendant": {"5aeab5": [activated(["tap", {"mill": 1}], {"add_mana": {"of": {"symbols_of": "paid"}}})]},
    "Well-Laid Plans": {"609837": [{"change_damage": {"from": CREATURE, "to": {"permanents": every(CREATURE, {"not": {"is": "that"}}, {"shares": {"what": "color", "with": "that"}})}, "prevent": "that_much"}}]},
    "Stand or Fall": {"f78553": [when(COMBAT, {"for_each": {"of": "each_opponent", "do": [
        {"pick": {"from": {"each": every(CREATURE, {"controlled_by": "that_player"})}, "any_number": True}}, {"choose_pile": {"who": "that_player"}},
        # What comes later is in no pile either.
        modify({"each": every(CREATURE, {"controlled_by": "that_player"}, {"not": {"is": "last"}})}, {"rule": "cant_block"})]}})]},
    "Illusionary Terrain": {"85f3e1": [{"as_enters": [{"choose": {"what": {"word": [f"{a} to {b}" for a in BASIC_TYPES for b in BASIC_TYPES if a != b]}}}]}],
        "ccf714": [static(every(BASIC_LAND, {"subtype": a}), {"set_land_types": [b]}, **{"if": {"chose": f"{a} to {b}"}}) for a in BASIC_TYPES for b in BASIC_TYPES if a != b]},
    "Bill Potts": {"18819c": [when({"any_of": [
        {"casts_spell": {"what": every(INSTANT_OR_SORCERY, {"targets_only": {"permanent": {"is": "this"}}})}}, {"activates": {"targets": "this", "not_mana": True}}]},
        {"copy_spell": {"what": "that", "new_targets": True}}, once_per_turn=True, **{"while": {"matches": ["that", {"targets_only": {"permanent": {"is": "this"}}}]}})]},
    "Clarion Ultimatum": {"d036eb": body({"pick": {"from": {"each": YOURS}, "count": 5}}, {"for_each": {"of": "picked", "do": [
        {"pick": {"from": cards("library", every({"shares": {"what": "name", "with": "that"}}, {"not": "noted"})), "search": True, "up_to": True}}, {"note_objects": "picked"}]}},
        {"put_onto_battlefield": {"what": cards("library", "noted"), "tapped": True}}, {"shuffle": "you"})},
    "Mirror-Shield Hoplite": {"f01d4a": [when({"becomes_target": {"what": every(CREATURE, YOURS), "by": "any", "of": {"ability_called": "backup"}}}, {"copy_spell": {"what": "that", "new_targets": True}}, once_per_turn=True)]},
    "Gauntlets of Chaos": {"ea45f2": [activated([{"mana": "{5}"}, "sacrifice_this"], {"exchange_control": [FIRST, SECOND]}, {"if": {"is": {"all": [
        {"matches": [FIRST, THEIRS]}, {"matches": [SECOND, YOURS]}]}, "then": [{"destroy": {"each": every({"subtype": "Aura"}, {"attached_to": BOTH})}}]}}, targets=[
        permanent({"any_of": [ARTIFACT, CREATURE, LAND]}, YOURS), permanent(THEIRS, {"any_of": [every(k, {"where": {"matches": [FIRST, k]}}) for k in (ARTIFACT, CREATURE, LAND)]})])]},
    "No Quarter": {"4b9d54": [when({"blocked_by": {"who": CREATURE, "by": CREATURE}}, {"destroy": "that"}, **{"while": {"at_least": [{"power_of": "aimed"}, {"plus": [{"power_of": "that"}, 1]}]}})],
                   "21496c": [when({"blocks_one": {"who": CREATURE, "what": CREATURE}}, {"destroy": "that"}, **{"while": {"at_least": [{"power_of": "aimed"}, {"plus": [{"power_of": "that"}, 1]}]}})]},
    "Protective Sphere": {"7d74af": [activated([{"mana": "{1}"}, {"pay_life": 1}], {"pick": {"from": {"together": [{"each": "any"}, cards("stack", "any", "each_player")]}, "what": as_colors(lambda c: every({"color": c}, {"where": spent(c)}))}},
        {"change_damage": {"how": {"from": {"is": "picked"}, "to": "you", "prevent": "that_much"}}})]},
    "Soul Echo": {"40e9be": [when(UPKEEP, {"if": {"is": {"matches": ["this", {"has_counter": "echo"}]}, "then": [{"may": {"who": FIRST, "do": [
        {"change_damage": {"how": {"from": "any", "to": "you", "becomes": 0, "then": [{"remove_counters": {"from": "this", "kind": "echo", "count": "that_much"}}]}, "until": "your_next_upkeep"}}]}}],
        "else": [{"sacrifice_objects": "this"}]}}, targets=[AN_OPPONENT])]},
    "Shambling Swarm": {"0e6081": [when({"dies": "this"}, {"counters_divided": {"targets": 0, "kind": "-1/-1"}}, {"for_each": {"of": FIRST, "do": [{"later": {"when": EACH_END_STEP, "do": [
        {"remove_counters": {"from": "that", "kind": "-1/-1", "count": {"done_to": "that"}}}]}}]}}, targets=[permanent(CREATURE, min=1, max=3, divide=3)])]},
    "Traveling Plague": {"39c1d5": [when({"leaves": "host"}, {"put_onto_battlefield": {"what": "this", "under": {"controller_of": "that"}}})]},
    "Exiled Doomsayer": {"b4ddc0": [{"rules_for": {"who": "each_player", "rules": [{"special_action": {"name": "morph", "less": -2}}]}}]},
    "Second Guess": {"5e005b": body({"counter": FIRST}, targets=[target({"spell": {"cast_as_number": 2}})])},
    "Rumbling Aftershocks": {"22a851": [when({"casts_spell": {"what": {"paid": "kicker"}}}, {"may": {"do": [{"damage": {"amount": {"times_paid_for": {"cost": "kicker", "of": "that"}}, "to": FIRST}}]}}, targets=[target("any_target")])]},
    "Enthralling Hold": {"cdc1bf": [{"card": {"enchant_at_first": "tapped"}}]},
    "Dream Leash": {"2a215d": [{"card": {"enchant_at_first": "tapped"}}]},
    "The Fallen": {"b8562c": [when(UPKEEP, {"damage": {"amount": 1, "to": {"except": [{"hurt_by": "this"}, "you"]}}})]},
    "Diseased Vermin": {"c7e5ed": [when(UPKEEP, {"damage": {"amount": {"counters_on": {"on": "this", "kind": "infection"}}, "to": FIRST}}, targets=[target({"player_who": {"one_of": {"except": [{"hurt_by": "this"}, "you"]}}})])]},
    "Shah of Naar Isle": {"8c0b14": [upkeep_word("pays its echo cost", {"for_each": {"of": "each_opponent", "do": [
        {"choose": {"who": "that_player", "what": {"number": [0, 3]}}}, {"draw": {"who": "that_player", "count": "chosen_number"}}]}})]},
    "Balduvian Fallen": {"a5a6bc": [upkeep_word("pays its cumulative upkeep", modify("this", {"add_pt": ["that_much", 0]}))]},
    "Heart of Bogardan": {"41dadc": [upkeep_word("doesn't pay its cumulative upkeep", {"damage": {"amount": {"plus": [{"times": [2, AGE]}, -2]}, "to": {"together": [
        FIRST, {"each": every(CREATURE, {"controlled_by": CHOSEN_SIDE})}]}}}, targets=[target({"any_of": [{"player": "any"}, {"permanent": {"type": "planeswalker"}}]})])]},
    "Hibernation's End": {"85dc64": [when({"does": {"who": "you", "what": "this", "word": "pays its cumulative upkeep"}}, {"may": {"do": [
        {"search": {"what": every(CREATURE, {"mana_value_at_least": AGE}, {"mana_value_at_most": AGE}), "to": "battlefield"}}]}})]},
    "Thick-Skinned Goblin": {"7873fa": [static(YOURS, {"mark": "free echo"})]},
    "Bargaining Table": {"711b16": [activated([{"mana": "{X}"}, {"x_is_one_of": {"among": "each_opponent", "value": {"count_sel": hand_of("whom")}}}, "tap"], {"draw": {}})]},
    "Spoils of War": {"1a7eb3": [{"card": {"additional_costs": [{"x_is_one_of": {"among": "each_opponent", "value": {"count_sel": cards("graveyard", {"any_of": [ARTIFACT, CREATURE]}, "whom")}}}]}}],
        "f6d188": body({"counters_divided": {"targets": 0, "kind": "+1/+1"}}, targets=[permanent(CREATURE, min=0, max=99, divide="x")])},
    "Crackling Emergence": {"db7db7": [saves_the_land()]},
    "Harmonious Emergence": {"db7db7": [saves_the_land()]},
    "Pyramids": {"609738": [{"activated": {"cost": [{"mana": "{2}"}], "do": {"modes": [
        body({"destroy": FIRST}, targets=[permanent({"subtype": "Aura"}, {"attached_to": {"each": LAND}})]),
        body(modify(FIRST, {"add_ability": {"instead_of_destroying": {"what": "this", "healed": True, "do": [modify("this", "lose_this_ability")]}}}), targets=[permanent(LAND)])]}}}]},
    "Weight of Conscience": {"035c5d": [activated(TWO_ALIKE, {"exile": "host"})]},
    "Illuminated Folio": {"c59466": [activated([{"mana": "{1}"}, "tap", {"reveal": {"what": "any", "count": 2}}, {"sharing": "color"}], {"draw": {}})]},
    "Voltaic Visionary": {"dad5cd": [when({"any_of": [{"plays_land": {"what": "was_exiled_with_this"}}, {"casts_spell": {"what": "was_exiled_with_this"}}]}, {"transform": "this"})]},
    "Mindstorm Crown": {"b8c5a1": [when(UPKEEP, {"if": {"is": {"at_least": [{"hand_at_turn_start": "you"}, 1]}, "then": [{"damage": {"amount": 1, "to": "you"}}], "else": [{"draw": {}}]}})]},
    "Foul Emissary": {"55260a": [when({"does": {"what": "this", "word": "is sacrificed for emerge"}}, {"create_token": {"token": "3/2 colorless Eldrazi Horror creature token"}})]},
    "Agent Maria Hill": {"fe1d8b": [when({"does": {"what": "this", "word": "is tapped for", "to": {"has_keyword": "teamwork"}}}, {"put_counters": {"on": "this", "kind": "+1/+1"}}, {"draw": {}})]},
    "Vodalian War Machine": {"492ad8": [when({"dies": "this"}, {"destroy": {"each": every({"subtype": "Merfolk"}, {"this_turn": {"does": {"what": "any", "word": "is tapped for", "to": "this"}}})}})]},
    "Dragon Hunter": {"e6695b": [static("this", {"combat": {"reach_against": {"subtype": "Dragon"}}})]},
    "Spikeshell Harrier": {"838930": [when({"enters": "this"}, {"return_to_hand": FIRST}, {"if": {"is": {"not": {"at_least": [
        {"highest": {"among": {"except": ["each_player", {"controller_of": FIRST}]}, "value": {"tally": {"who": "whom", "of": "speed"}}}}, {"tally": {"who": {"controller_of": FIRST}, "of": "speed"}}]}},
        "then": [{"slow_down": {"controller_of": FIRST}}]}}, targets=[permanent({"any_of": [CREATURE, {"subtype": "Vehicle"}]}, THEIRS)])]},
    "Essence of the Wild": {"d91e43": [static(every(CREATURE, YOURS), {"add_ability": {"enters_as_copy": {"of": "giver", "always": True}}})]},
    "Bewitching Leechcraft": {"b68bef": [static("host", {"add_ability": {"instead_of_untapping": {"what": "this", "do": [
        {"remove_counters": {"from": "that", "kind": "+1/+1"}}, {"if": {"is": "done", "then": [{"untap": "that"}]}}]}}})]},
    "Freyalise's Winds": {"fa3d33": [{"instead_of_untapping": {"what": {"has_counter": "wind"}, "do": [{"remove_all_counters": {"from": "that", "kind": "wind"}}]}}]},
    "Fasting": {"61db8d": [{"rules_for": {"who": "you", "rules": [{"may_skip_step": {"step": "draw", "do": [{"gain_life": {"amount": 2}}]}}]}}]},
    "Time Vault": {"f83262": [{"rules_for": {"who": "you", "if": {"matches": ["this", "tapped"]}, "rules": [{"may_skip_turn": {"do": [{"untap": "this"}]}}]}}]},
    "Taunt": {"80e4e2": body(modify({"each": every(CREATURE, {"controlled_by": FIRST})}, {"combat": {"must_attack": {"player": "you"}}}, until=TURN_OF_TARGET), targets=[ANY_PLAYER])},
    "Oracle en-Vec": {"daa9a2": [activated(["tap"], {"pick": {"who": FIRST, "from": {"each": every(CREATURE, {"controlled_by": FIRST})}, "any_number": True}},
        modify("picked", {"rule": "must_attack"}, until=TURN_OF_TARGET),
        modify({"each": every(CREATURE, {"controlled_by": FIRST}, {"not": {"is": "picked"}})}, {"rule": "cant_attack"}, until=TURN_OF_TARGET),
        {"for_each": {"of": "picked", "do": [{"later": {"when": {"step_begins": {"step": "end", "whose": "opponent"}}, "if": {"turn_of": FIRST},
            "do": [{"if": {"is": {"not": {"matches": ["that", {"this_turn": {"attacks": "any"}}]}}, "then": [{"destroy": "that"}]}}]}}]}}, targets=[AN_OPPONENT], **{"if": "your_turn"})]},
    "Atalya, Samite Master": {"494b3d": [{"activated": {"cost": [{"mana": "{X}"}, {"x_of": ["W"]}, "tap"], "do": {"modes": [
        body({"prevent_damage": {"to": FIRST, "amount": "x"}}, targets=[permanent(CREATURE)]), body({"gain_life": {"amount": "x"}})]}}}]},
    "Konda's Banner": {"b471c3": [static("this", {"attached_only_to": every(CREATURE, {"supertype": "legendary"})})]},
    "O-Naginata": {"76fc2a": [static("this", {"attached_only_to": every(CREATURE, {"power_at_least": 3})})]},
    "Marooned": {"3a834c": [static("host", {"rule": "doesnt_untap"}, {"mark": "stranded"})]},
    "Cycle of Life": {"39d04c": [activated(["return_this"], modify(FIRST, {"set_pt": [0, 1]}, until="your_next_upkeep"),
        {"later": {"when": UPKEEP, "do": [{"put_counters": {"on": FIRST, "kind": "+1/+1"}}]}}, targets=[permanent(CREATURE, {"this_turn": {"casts_spell": {"who": "you"}}})])]},
    "H.M.S. Bounty, Unlikely Timeship": {"06da63": [when({"deals_damage": {"source": "this", "to": "player", "combat_only": True}}, {"draw": {}}, {"if": {"is": {"all": [
        {"at_least": [{"count": every({"subtype": "Whale"}, YOURS)}, 1]}, {"not": {"at_least": [{"tally": {"of": "extra_turns"}}, 1]}}]}, "then": [{"extra_turn": "you"}]}})]},
    "Jack of Hearts, Volatile Hero": {"bdf7ec": [when({"dies": "this"}, {"damage": {"amount": {"power_of": "this"}, "to": {"each": CREATURE}}})], "751d65": [
        {"activated": {"cost": [{"mana": "{4}{R}{R}"}], "called": "power_up", "only_once": True, "costs": [{"if": {"matches": ["this", {"this_turn": {"enters": "any"}}]}, "less_cost_of": "this"}],
                       "do": {"effects": [{"discard": {"count": {"hand_size_of": "you"}}}, {"draw": {"count": 3}}, {"put_counters": {"on": "this", "kind": "+1/+1", "count": 2}}]}}}]},
    "Soul Burn": {"4f88b0": [{"card": {"additional_costs": [{"x_of": ["B", "R"]}]}}],
        "56d6b3": body({"add_up": {"if": {"is": {"matches": [FIRST, CREATURE]}, "then": {"toughness_of": FIRST}, "else": {"if": {
            "is": {"matches": [FIRST, "on_battlefield"]}, "then": {"counters_on": {"on": FIRST, "kind": "loyalty"}}, "else": {"life_of": FIRST}}}}}},
            {"damage": {"amount": "x", "to": FIRST}}, {"gain_life": {"amount": lowest_of(lowest_of({"done_to": FIRST}, {"added_up": "you"}), {"plus": [{"spent_of": {"what": "B"}}, -1]})}}, targets=[target("any_target")])},
    "Orcish Farmer": {"d08d44": [activated(["tap"], modify(FIRST, {"set_land_types": ["Swamp"]}, until={"untap_step_of": {"controller_of": FIRST}}), targets=[permanent(LAND)])]},
    "Runesword": {"3f790c": [activated([{"mana": "{3}"}, "tap"], modify(FIRST, {"add_pt": [2, 0]}, {"mark": "bears the Runesword"}),
        {"later": {"when": {"leaves": {"is": FIRST}}, "until": "end_of_turn", "do": [{"sacrifice_objects": "this"}]}},
        modify({"each": every(CREATURE, {"this_turn": {"is_dealt": {"what": "any", "by": {"marked": "bears the Runesword"}}}})}, {"rule": "cant_be_regenerated"}, {"rule": "exiled_instead_of_dying"}), targets=[permanent(CREATURE, "attacking")])]},
    "Peace Talks": {"5943d8": body(modify({"each": CREATURE}, {"rule": "cant_attack"}, until="end_of_next_turn"), modify({"each": "any"}, NOT_AIMED_AT, until="end_of_next_turn"),
        {"rules_for": {"who": "each_player", "rules": [NOT_AIMED_AT], "until": "end_of_next_turn"}})},
    "Rasputin Dreamweaver": {"5d521e": [when(UPKEEP, {"put_counters": {"on": "this", "kind": "dream"}}, **{"if": {"matches": ["this", "began_untapped"]}})],
                             "c80bc5": [static("this", {"max_counters": {"kind": "dream", "count": 7}})]},
    "Wall of Shadows": {"4d244c": [static("this", {"cant_be_target_of": {"aimed_only_at": {"subtype": "Wall"}}})]},
    "Leovold's Operative": {"5de905": [], "24f4c7": []},
    "Lore Seeker": {"7abf72": []},
    "Illusionary Informant": {"5de905": [], "51b813": []},
    "Cogwork Spy": {"a247c8": []},
    "Cogwork Librarian": {"5de905": [], "2b17e8": []},
    "Archdemon of Paliano": {"5de905": [], "3c8791": []},
    "Whispergear Sneak": {"5de905": [], "fdccde": []},
    "Deal Broker": {"5de905": [], "7c8c88": []},
    "Canal Dredger": {"5de905": [], "befb9b": []},
    "Prairie Dog": {"8fc6c2": [activated([{"mana": "{4}{W}"}], {"emblem": {"abilities": [MORE_COUNTERS], "text": "One more +1/+1 counter on creatures you control.", "until": "end_of_turn"}})]},
    "Chaos Moon": {"2a45b2": [when({"step_begins": {"step": "upkeep", "whose": "any"}}, {"if": {"is": even({"count": "any"}), "then": [
        modify(RED_CREATURES, {"add_pt": [-1, -1]}), {"rules_for": {"who": "each_player", "rules": [{"change_mana": {"what": {"subtype": "Mountain"}, "into": ["C"]}}]}}],
        "else": [modify(RED_CREATURES, {"add_pt": [1, 1]}), {"later": {"when": MOUNTAIN_TAPPED, "until": "end_of_turn", "every": True, "do": [{"add_mana": {"mana": ["{R}"], "who": "that_player"}}]}}]}})]},
    "False Dawn": {"22362b": body({"rules_for": {"rules": [{"change_mana": {"of": list("WUBRG"), "into": ["W"], "any_way": True}}]}},
        {"emblem": {"abilities": [{"any_mana": {"only": ["W", ["U", "B", "R", "G"]]}}], "text": "White mana pays for any color.", "until": "end_of_turn"}}, {"draw": {}}), "38c218": []},
    "Temporal Aperture": {"ccd686": [activated([{"mana": "{5}"}, "tap"], {"shuffle": "you"}, {"reveal": top()}, {"pick": {"from": top()}},
        {"rules_for": {"rules": [{"sees_top_card": {"everyone": True}}], "until": WHILE_ON_TOP}}, {"may_play": {"what": "picked", "free": True, "until": WHILE_ON_TOP}})]},
    "Tetravus": {"4cd257": [when(UPKEEP, {"choose": {"what": {"number": [0, {"counters_on": {"on": "this", "kind": "+1/+1"}}]}}}, {"remove_counters": {"from": "this", "kind": "+1/+1", "count": "chosen_number"}},
        {"create_token": {"token": '1/1 colorless Tetravite artifact creature token with flying and "~ can\'t be enchanted."', "count": "chosen_number"}})],
        "c1e453": [when(UPKEEP, {"pick": {"from": {"each": every("token", "created_with_this")}, "any_number": True}}, {"exile": "picked"}, {"put_counters": {"on": "this", "kind": "+1/+1", "count": {"count_sel": "moved"}}})]},
    "Dual Nature": {"6ae25b": [when({"enters": every(CREATURE, {"not": "token"})}, {"create_copy": {"of": "that", "who": {"controller_of": "that"}}})],
        "451a1f": [when({"leaves": every(CREATURE, {"not": "token"})}, {"exile": {"each": every("token", {"shares": {"what": "name", "with": "that"}})}})],
        "8d01e4": [when({"leaves": "this"}, {"exile": {"each": every("token", "created_with_this")}})]},
    "Rootwater Shaman": {"253b4a": [{"rules_for": {"rules": [{"may_play": {"what": ENCHANTS_CREATURES, "flash": True}}]}}]},
    "Tallowisp": {"acb16b": [when({"casts_spell": {"what": SPIRIT_OR_ARCANE}}, {"may": {"do": [{"search": {"what": ENCHANTS_CREATURES, "to": "hand"}}]}})]},
    "Break the Ice": {"5b20d3": body({"destroy": FIRST}, targets=[permanent(OPENS_LANDS)]), "8ffcb8": body({"destroy": {"each": OPENS_LANDS}})},
    "Fatal Lore": {"1d75ed": {"opponent_chooses": True, "modes": [body({"draw": {"count": 3}}), body(modify(FIRST, NO_REGENERATION), {"destroy": FIRST},
        {"choose": {"who": "that_player", "what": {"number": [0, 3]}}}, {"draw": {"who": "that_player", "count": "chosen_number"}}, targets=[permanent(CREATURE, {"controlled_by": "that_player"}, min=0, max=2)])]}},
    "Library of Lat-Nam": {"585c09": {"opponent_chooses": True, "modes": [body({"later": {"when": {"step_begins": {"step": "upkeep", "whose": "any"}}, "do": [{"draw": {"count": 3}}]}}), body({"search": {"what": "any", "to": "hand"}})]}},
    "Sunglasses of Urza": {"f01ed0": [{"any_mana": {"only": ["W", ["R"]]}}]},
    "Imperiosaur": {"ff3967": [{"only_mana_from": {"from": "basic_land"}}]},
    "Security Rhox": {"4c1000": [{"card": {"ways": [{"name": "other cost", "cost": "{R}{G}"}]}}, {"only_mana_from": {"from": "treasure", "as": "other cost"}}]},
    "Memory Crystal": {"d26784": [{"change_cost": {"spells": "any", "who": "any", "by": -2, "of_extra": "buyback"}}]},
    "Ogre Battlecaster": {"6e7370": [when({"attacks": "this"}, {"cast": {"what": FIRST, "free": False, "plus": [{"mana": "{R}{R}"}]}}, {"exile_after": "last"},
        {"if": {"is": FOUND, "then": [{"when_you_do": {"effects": [modify("this", {"add_pt": [{"mana_value_of": "last"}, 0]})]}}]}}, targets=[grave(INSTANT_OR_SORCERY, {"owner": "you"})])]},
    "Kylox's Voltstrider": {"38d96a": [when({"attacks": "this"}, {"cast": {"what": WITH_THIS, "spell": INSTANT_OR_SORCERY, "count": 1, "free": False}}, {"bottom_after": "last"})]},
    "Fossil Find": {"121221": body({"pick": {"from": cards("graveyard"), "random": True}}, {"return_to_hand": "picked"}, {"reorder_graveyard": "you"})},
    "Viashino Bey": {"1ce5a9": [static(every(CREATURE, YOURS), {"combat": {"attacks_if": "this"}})]},
    "Ekundu Cyclops": {"319d9b": [static("this", {"combat": {"attacks_if": every(CREATURE, YOURS)}})]},
    "Magnetic Web": {"7ba0c6": [static(MAGNETS, {"combat": {"attacks_if": MAGNETS}})], "4eea80": [when({"attacks": MAGNETS}, modify({"each": MAGNETS}, {"combat": {"must_block": "that"}}))]},
    "Jötun Grunt": {"76428b": [{"keywords": [{"cumulative_upkeep": [{"put": {"count": 2, "from": "graveyard", "to": "library", "bottom": True, "anyones": True}}, "same_owner"]}]}]},
    "Guardian Archon": {"46d96e": [{"as_enters": [{"choose": {"what": {"player": "each_opponent"}, "secret": True}}]}], "abdbd4": [activated([SECRET],
        {"rules_for": {"rules": [{"protection": {"chosen": "player"}}], "until": "end_of_turn"}}, modify(FIRST, {"add_keyword": {"protection": {"chosen": "player"}}}), targets=[permanent(YOURS)], only_once=True, **{"if": {"at_least": [{"count_sel": "chosen_player"}, 1]}})]},
    "A Killer Among Us": {"4b42aa": [when({"enters": "this"}, {"create_token": {"token": "1/1 white Human creature token"}}, {"create_token": {"token": "1/1 blue Merfolk creature token"}}, {"create_token": {"token": "1/1 red Goblin creature token"}},
        {"choose": {"what": {"word": ["Human", "Merfolk", "Goblin"]}, "secret": True}})],
        "0d3c8b": [activated(["sacrifice_this", SECRET], {"if": {"is": {"any_of": [{"all": [{"chose": x}, {"matches": [FIRST, {"subtype": x}]}]} for x in ("Human", "Merfolk", "Goblin")]},
            "then": [{"put_counters": {"on": FIRST, "kind": "+1/+1", "count": 3}}, modify(FIRST, {"add_keyword": "deathtouch"})]}}, targets=[permanent(CREATURE, "token", "attacking")], **{"if": {"any_of": [{"chose": x} for x in ("Human", "Merfolk", "Goblin")]}})]},
    "Call to the Void": {"5ff1aa": body({"pick": {"who": "each_player", "from": {"each": every(CREATURE, {"controlled_by": "that_player"})}}}, {"pick": {"who": "each_player", "from": {"each": every(CREATURE, {"not": {"controlled_by": "that_player"}})}, "more": True}}, {"destroy": "picked"})},
    "Retriever Phoenix": {"5da96f": [{"in": {"zone": "graveyard", "ability": static("this", {"mark": "returns instead of learning"}, **{"in": ["graveyard"]})}}]},
    "Noble Banneret": {"5de905": [], "6b2407": [], "eb1f6d": [static({"any_of": ["this", every(CREATURE, YOURS, noted("Noble Banneret"))]}, {"add_pt": [1, 1]}, {"add_keyword": "lifelink"}, **{"if": {"at_least": [{"count": every(CREATURE, YOURS, noted("Noble Banneret"))}, 1]}})]},
    "Pyretic Hunter": {"df6d25": [], "df7454": grows_by_notes("Pyretic Hunter")},
    "Lurking Automaton": {"df6d25": [], "df7454": grows_by_notes("Lurking Automaton")},
    "Garbage Fire": {"df6d25": [], "73580e": body({"damage": {"amount": {"draft_number": "Garbage Fire"}, "to": FIRST}}, targets=[permanent(CREATURE)])},
    "Paliano Vanguard": {"5de905": [], "ee7075": [], "26fcb6": [static(every(OTHER_CREATURE, noted("Paliano Vanguard", "creature_type")), {"add_pt": [1, 1]})]},
    "Cogwork Grinder": {"5de905": [], "1ca281": [], "ee097e": [{"enters_with": {"counters": [["+1/+1", {"draft_removed": {"with": "Cogwork Grinder"}}]]}}]},
    "Custodi Peacekeeper": {"df6d25": [], "6ad323": [activated([{"mana": "{W}"}, "tap"], {"tap": FIRST}, targets=[permanent(CREATURE, {"power_at_most": {"draft_number": "Custodi Peacekeeper"}})])]},
    "Animus of Predation": {"5de905": [], "961baf": [], "639bbe": [static("this", {"add_keyword": k}, **{"if": {"at_least": [{"draft_removed": {"with": "Animus of Predation", "what": every(CREATURE, {"keyword": k})}}, 1]}}) for k in POWERS if k != "trample"]},
    "Smuggler Captain": {"5de905": [], "f38f02": [], "2f56b8": [when({"enters": "this"}, {"may": {"do": [{"search": {"what": noted("Smuggler Captain"), "to": "hand"}}]}})]},
    "Spire Phantasm": {"140824": [], "c92257": [when({"enters": "this"}, {"draw": {}}, **{"if": {"at_least": [{"draft_number": "Spire Phantasm"}, 1]}})]},
    "Volatile Chimera": {"10d978": [], "d89f00": [activated([{"mana": "{1}{R}"}], {"pick": {"from": drafted_exile("Volatile Chimera"), "random": True}}, {"become_copy": {"of": "picked", "what": "this", "except": ["this_ability"]}})]},
    "Caller of the Untamed": {"3e958a": [], "65d742": [activated([{"mana": "{X}"}, "tap"], {"pick": {"from": drafted_exile("Caller of the Untamed"), "what": MANA_VALUE_X}}, {"create_copy": {"of": "picked"}})]},
    "Cogwork Tracker": {"274780": [], "2c8330": [static("this", {"combat": {"must_attack": {"player": {"noted_players": "Cogwork Tracker"}}}})]},
    "Regicide": {"999a76": [], "90f051": body({"destroy": FIRST}, targets=[permanent(CREATURE, noted("Regicide", "color"))])},
    "Arcane Savant": {"0009b4": [], "30aaa6": [when({"enters": "this"}, {"pick": {"from": drafted_exile("Arcane Savant")}}, {"copy_cards": {"what": "picked"}}, {"cast": {"what": "last"}})]},
    "Aether Searcher": {"e85eea": [], "575b97": [when({"enters": "this"}, {"may": {"do": [{"pick": {"from": {"together": [cards("hand"), cards("library")]}, "what": noted("Aether Searcher"), "search": True, "library_optional": True}}, {"cast": {"what": "picked"}}, {"shuffle": "searched"}]}})]},
    "Paliano, the High City": {"999a76": [], "838e58": [activated(["tap"], {"add_mana": {"of": {"noted_colors": "Paliano, the High City"}}})]},
    "Nameless Race": {"180ca9": [{"as_enters": [{"choose": {"what": {"number": [0, lowest_of({"life_of": "you"}, {"plus": [
        {"count": every({"color": "W"}, {"not": "token"}, THEIRS)}, {"count_sel": cards("graveyard", {"color": "W"}, "each_opponent")}]})]}}}, {"lose_life": {"amount": "chosen_number"}}]}],
                      "f32e13": [static("this", {"define_pt": ["chosen_number", "chosen_number"]})]},
    "Arcum's Whistle": {"289d45": [activated([{"mana": "{3}"}, "tap"], {"pay": {"who": {"controller_of": FIRST}, "cost": [{"its_mana": {"of": FIRST, "as_generic": True}}], "else": [
        modify(FIRST, {"rule": "must_attack"}), {"later": {"when": EACH_END_STEP, "if": {"not": {"matches": [FIRST, {"this_turn": {"attacks": "any"}}]}}, "do": [{"destroy": FIRST}]}}]}},
        targets=[permanent(CREATURE, {"not": {"subtype": "Wall"}}, {"controlled_by": ACTIVE}, {"not": "newly_controlled"})],
        **{"if": {"during": ["upkeep", "draw", "precombat_main", "begin_combat"]}})]},
    "Kira Nerys, Firebrand": {"f0599b": [static(every(CREATURE, YOURS), {"add_ability": {"as_enters": [{"enter": {"tapped": True, "attacking": True}}]}},
                                                      **{"if": {"at_least": [{"count": every(CREATURE, YOURS, "attacking")}, 1]}})]},
    "Tyrannical Pitlord": {"b6bfe2": [{"as_enters": [{"pick": {"from": {"each": every(CREATURE, YOURS, ANOTHER)}}}, {"note_objects": "picked"}]}],
                           "8c8c9f": [static("noted", {"add_pt": [3, 3]}, {"add_keyword": "flying"})],
                           "e6e694": [when({"leaves": "this"}, {"sacrifice_objects": {"each": "noted"}})]},
    "Advancing the Spirit": {"b6a96b": [{"change_cost": {"abilities": "any", "called": "power_up", "instead": "{0}", "if": every(
        "your_turn", {"not": did({"activates": {"called": "power_up"}})})}}]},
    "Raging River": {"d7eb81": [when({"attack_with": {"what": CREATURE, "at_least": 1}},
        {"pick": {"who": {"defending": {"each": every("attacking", YOURS)}}, "from": {"each": GROUND_OF_DEFENDERS}, "any_number": True}},
        {"for_each": {"of": {"each": every("attacking", YOURS)}, "do": [{"choose": {"what": {"word": ["left", "right"]}}}, pile("left", "picked"), pile("right", "rest")]}})]},
    "Bludgeon Brawl": {"db84cc": [static(every(ARTIFACT, {"not": CREATURE}, {"not": {"subtype": "Equipment"}}), {"add_subtype": "Equipment"},
        {"add_keyword": {"equip": [{"its_mana": {"as_generic": True}}]}}, {"add_ability": static("host", {"add_pt": [{"mana_value_of": "this"}, 0]})})]},
    "Bend or Break": {"e68f6f": body(
        {"for_each": {"of": "each_player", "do": [{"pick": {"who": "that_player", "from": {"each": every(DESTROYED_LANDS, {"controlled_by": "that_player"})}, "any_number": True}}, modify("picked", {"mark": "first pile"})]}},
        {"for_each": {"of": "each_player", "do": [{"choose": {"who": "that_player", "what": {"player": {"except": ["each_player", "that_player"]}}}},
            {"pick": {"from": {"each": every(DESTROYED_LANDS, {"controlled_by": "that_player"})}, "what": {"marked": "first pile"}, "all": True}},
            {"choose_pile": {"who": "chosen_player"}}, modify("last", {"mark": "broken"}), modify("rest", {"mark": "bent"})]}},
        {"destroy": {"each": {"marked": "broken"}}}, {"tap": {"each": {"marked": "bent"}}}, {"unmark": {"what": {"each": LAND}, "word": "first pile"}}, {"unmark": {"what": {"each": LAND}, "word": "bent"}})},
    "Shrouded Lore": {"93b6f9": body({"pick": {"who": FIRST, "from": cards("graveyard", {"not": "noted"})}}, {"note_objects": "picked"}, {"if": {"is": {"at_least": [{"count_sel": cards("graveyard", {"not": "noted"})}, 1]}, "then": [
        {"pay": {"cost": "{B}", "then": ["again"]}}]}}, {"return_to_hand": "picked"}, targets=[AN_OPPONENT])},
    "Next of Kin": {"6765aa": [when({"dies": "host"}, {"may": {"do": [
        {"pick": {"from": {"together": [cards("hand"), cards("command", {"owner": "you"})]}, "what": every(CREATURE, {"mana_value_at_most": minus({"mana_value_of": "that"}, 1)})}},
        {"put_onto_battlefield": {"what": "picked"}}, {"if": {"is": "done", "then": [{"later": {"when": EACH_END_STEP, "do": [{"put_onto_battlefield": {"what": "this", "yours": True, "attached_to": "last"}}]}}]}}]}})]},
    "Back from the Brink": {"47b31d": [activated([{"exile": {"what": CREATURE, "from": "graveyard", "count": 1}}, "plus_its_cost"], {"create_copy": {"of": "paid"}}, sorcery_speed=True)]},
    "Benthic Explorers": {"70958e": [activated(["tap", {"untap_others": {"what": every(LAND, THEIRS), "count": 1}}], {"add_mana": {"of": {"lands_any_type": {"is": "paid"}}}})]},
    "Rageform": {"5232de": [when({"enters": "this"}, modify("this", {"add_subtype": "Aura"}, {"enchants": CREATURE}, until="forever"), {"manifest": {"what": top()}}, {"attach": {"what": "this", "to": "last"}})]},
    "Snowblind": {"00ab85": [static("host", {"add_pt": [{"times": [-1, SNOW_ON_IT]}, {"times": [-1, lowest_of(SNOW_ON_IT, minus({"toughness_of": "host"}, 1))]}]})]},
    "Pardic Firecat": {"d0bb47": [{"in": {"zone": "graveyard", "ability": {"static": {"in": ["graveyard"], "affects": "this", "gives": [{"mark": "counts as Flame Burst"}]}}}}]},
    "Flame Burst": {"3052fe": body({"damage": {"amount": {"plus": [2, {"count_sel": cards("graveyard", {"any_of": [{"named": "Flame Burst"}, {"marked": "counts as Flame Burst"}]}, "each_player")}]}, "to": FIRST}}, targets=[target("any_target")])},
    "Cyclopean Tomb": {"8dba82": [activated([{"mana": "{2}"}, "tap"], {"put_counters": {"on": FIRST, "kind": "mire"}}, {"note_objects": FIRST}, modify(FIRST, {"set_land_types": ["Swamp"]}, until={"while_it": {"has_counter": "mire"}}),
        targets=[permanent(LAND, {"not": {"subtype": "Swamp"}})], **{"if": {"all": ["your_turn", {"during": ["upkeep"]}]}})],
                       "d8cd9e": [when({"dies": "this"}, {"later": {"when": UPKEEP, "every": True, "until": "forever", "do": [
                           {"pick": {"from": {"each": every(LAND, "noted", {"not": {"marked": "drained"}}, {"has_counter": "mire"})}}}, {"remove_all_counters": {"from": "picked", "kind": "mire"}}, modify("picked", {"mark": "drained"}, until="forever")]}})]},
    "Glyph of Reincarnation": {"8d58b7": body(modify({"each": every(CREATURE, {"this_turn": {"blocks_one": {"who": {"is": FIRST}}}})}, NO_REGENERATION),
        {"destroy": {"each": every(CREATURE, {"this_turn": {"blocks_one": {"who": {"is": FIRST}}}})}},
        {"for_each": {"of": {"moved_to": "graveyard"}, "do": [{"pick": {"from": cards("graveyard", CREATURE, {"controller_of": "that"})}}, {"put_onto_battlefield": {"what": "picked", "under": {"owner_of": "picked"}}}]}},
        targets=[permanent({"subtype": "Wall"})])},
    "Takklemaggot": {"39e8c8": [when({"dies": "host"}, {"pick": {"who": {"controller_of": "that"}, "from": {"each": CREATURE}, "what": {"enchantable_by": "this"}}},
        {"if": {"is": {"at_least": [{"count_sel": "picked"}, 1]}, "then": [{"put_onto_battlefield": {"what": "this", "yours": True, "attached_to": "picked"}}], "else": [
            {"put_onto_battlefield": {"what": "this", "yours": True, "gives": [{"set_subtypes": []}, {"add_ability": when(EACH_UPKEEP, {"damage": {"amount": 1, "to": {"now": {"controller_of": "that"}}}},
                                                                                                                   **{"while": {"turn_of": {"now": {"controller_of": "that"}}}})}]}}]}})]},
    "Tawnos's Coffin": {"078b30": [activated([{"mana": "{3}"}, "tap"], {"exile": {"together": [FIRST, {"among": {"those": {"attached_to": FIRST}, "what": {"subtype": "Aura"}}}]}},
        {"later": {"when": {"any_of": [{"leaves": "this"}, {"becomes_untapped": "this"}]}, "until": "forever", "do": [
            {"put_onto_battlefield": {"what": FIRST, "tapped": True}}, {"if": {"is": "done", "then": [{"put_counters_of": {"of": FIRST, "on": "last"}},
                {"put_onto_battlefield": {"what": {"among": {"those": {"attached_to": FIRST}, "what": {"subtype": "Aura"}}}, "attached_to": "last"}}]}}]}}, targets=[permanent(CREATURE)])]},
    "Primitive Justice": {"442898": {"effects": [], "card": {"optional_costs": [{"name": "red", "cost": "{1}{R}", "any_number": True}, {"name": "green", "cost": "{1}{G}", "any_number": True}]}},
                          "f2a452": body({"destroy": FIRST}, {"destroy": SECOND}, {"destroy": THIRD}, {"repeat": {"times": {"times_paid": "green"}, "do": [{"gain_life": {"amount": 1}}]}}, targets=[
                              permanent(ARTIFACT), permanent(ARTIFACT, min={"times_paid": "red"}, max={"times_paid": "red"}, another=True), permanent(ARTIFACT, min={"times_paid": "green"}, max={"times_paid": "green"}, another=True)])},
    "Quarum Trench Gnomes": {"de0eab": [activated(["tap"], modify(FIRST, {"add_ability": {"change_mana": {"who": "any", "what": "this", "of": ["W"], "into": ["C"]}}}, until="forever"), targets=[permanent({"subtype": "Plains"})])]},
    "Doc Aurlock, Grizzled Genius": {"d4577b": [{"change_cost": {"spells": {"owner": "you"}, "from": ["graveyard"], "by": -2}}, {"change_cost": {"spells": "any", "from": ["exile"], "by": -2}}]},
    "Samite Ministration": {"4706e2": body({"pick": {"from": {"together": [{"each": "any"}, {"cards_in": {"zone": "stack", "who": "each_player"}}]}}}, {"change_damage": {"how": {"from": {"is": "picked"}, "to": "you", "prevent": "that_much", "then": [
        {"if": {"is": {"all": [{"at_least": ["that_much", 1]}, {"matches": ["that", {"any_of": [{"color": "B"}, {"color": "R"}]}]}]}, "then": [{"when_you_do": body({"gain_life": {"amount": "that_much"}})}]}}]}}})},
    "Ogre Enforcer": {"f7520c": [static("this", {"rule": "survives_shared_damage"})]},
    "Cunning Giant": {"f6db3c": [static("this", {"rule": "may_hit_creature"})]},
    "Silhouette": {"84f385": body({"change_damage": {"how": {"to": {"players": FIRST}, "aimed": True, "prevent": "that_much"}}}, targets=[permanent(CREATURE)])},
    "Suffocation": {"d4d216": {"effects": [], "card": {"cast_if": did({"deals_damage": {"source": RED_SPELL, "to": "you"}})}},
                    "effcc4": body({"damage": {"amount": 4, "to": {"controller_of": {"last_of": {"deals_damage": {"source": RED_SPELL, "to": "you"}}}}}}),
                    "fec6a2": body({"later": {"when": EACH_UPKEEP, "do": [{"draw": {}}]}})},
    "Ghostly Flame": {"ec088e": [static({"any_of": [{"color": "B"}, {"color": "R"}]}, {"rule": "colorless_damage"}, **{"in": ["battlefield", "stack"]})]},
    "Minamo's Meddling": {"86704a": body({"counter": FIRST}, {"reveal": hand_of({"controller_of": FIRST})},
                                   {"discard_cards": hand_of({"controller_of": FIRST}, {"shares": {"what": "name", "with": {"spliced_onto": FIRST}}})}, targets=[target({"spell": "any"})])},
    "Adarkar Unicorn": {"dbb89c": [activated(["tap"], {"add_mana": {"mana": ["{U}", "{C}{U}"], "rule": {"only": {"ability_called": "cumulative_upkeep"}}}})]},
    "Snowfall": {"bb17c6": [when({"taps_for_mana": {"who": "any", "what": {"subtype": "Island"}}}, {"may": {"who": {"controller_of": "that"}, "do": [
        {"if": {"is": {"matches": ["that", SNOW]}, "then": [{"add_mana": {"who": {"controller_of": "that"}, "mana": ["{U}{U}"], "rule": {"only": {"ability_called": "cumulative_upkeep"}}}}],
                "else": [{"add_mana": {"who": {"controller_of": "that"}, "mana": ["{U}"], "rule": {"only": {"ability_called": "cumulative_upkeep"}}}}]}}]}})]},
    "Jandor's Ring": {"d187d5": [activated([{"mana": "{2}"}, "tap", {"discard": {"what": {"is": {"last_of": {"draws": "you"}}}}}], {"draw": {}})]},
    "Butcher Orgg": {"f41992": [static("this", {"rule": "divides_damage"})]},
    "Backdraft": {"cdd655": body({"choose": {"what": {"player": players(happened_to(SORCERIES_CAST, "whom"))}}},
                           {"damage": {"amount": {"half": {"of": {"greatest": {"of": {"among": {"those": {"objects_of": SORCERIES_CAST}, "what": {"controlled_by": "chosen_player"}}}, "what": "damage_dealt"}}}}, "to": "chosen_player"}})},
    "Drought": {"746452": [{"change_cost": {"spells": "any", "who": "any", "plus": [{"sacrifice": {"what": {"subtype": "Swamp"}}}], "each_symbol": "B"}}],
                "6bbfb0": [{"change_cost": {"abilities": "any", "who": "any", "plus": [{"sacrifice": {"what": {"subtype": "Swamp"}}}], "each_symbol": "B"}}]},
    "Whippoorwill": {"c36d49": [activated([{"mana": "{G}{G}"}, "tap"], modify(FIRST, NO_REGENERATION, {"rule": "damage_for_sure"}),
                                    {"later": {"when": {"dies": {"is": FIRST}}, "until": "end_of_turn", "do": [{"exile": "that"}]}}, targets=[permanent(CREATURE)])]},
    "General Jarkeld": {"285685": [activated(["tap"], {"swap_blocks": FIRST}, targets=[permanent(CREATURE, "attacking", "blocked", min=2, max=2)], **{"if": {"during": ["declare_blockers"]}})]},
    "Sorrow's Path": {"c248b4": [activated(["tap"], {"swap_blocks": FIRST}, targets=[permanent(CREATURE, "blocking", THEIRS, min=2, max=2, limit={"same": "controller"})])],
                      "e80184": [when({"becomes_tapped": "this"}, {"damage": {"amount": 2, "to": {"together": ["you", {"each": every(CREATURE, YOURS)}]}}})]},
    "Johan": {"7e2000": [when(COMBAT, {"may": {"do": [modify("this", {"add_ability": static("this", {"rule": "cant_attack"})},
                                                      {"add_ability": static(every(CREATURE, YOURS), {"rule": "attacks_untapped"}, **{"if": {"matches": ["this", {"not": "tapped"}]}})}, until="end_of_combat")]}})]},
    "Qarsi Deceiver": {"475862": [activated(["tap"], {"add_mana": {"mana": ["{C}"], "rule": {"only": {"any_of": [{"spell": every(CREATURE, "face_down")}, "turn_face_up"]}}}})]},
    "Blue, Loyal Raptor": {"887fbc": [static(every({"subtype": "Dinosaur"}, YOURS, "other"), {"enters_with": {"kinds_on": "giver"}})]},
    "Spy Kit": {"9766fc": [static("host", {"add_pt": [1, 1]}, "every_creature_name")]},
    "Beamsplitter Mage": {"b8fcc7": [when({"casts_spell": {"what": every(INSTANT_OR_SORCERY, {"targets_only": {"permanent": "this"}})}},
                                    {"pick": {"from": {"each": every(OTHER_CREATURE, {"could_be_target_of": "that"})}}}, {"copy_spell": {"what": "that", "new_targets": False, "aimed_at": "picked"}},
                                    **{"if": {"at_least": [{"count": every(OTHER_CREATURE, {"could_be_target_of": "that"})}, 1]}})]},
    "Cover of Winter": {"ba57ff": [{"change_damage": {"from": CREATURE, "to": {"players": "you", "permanents": every(CREATURE, YOURS)}, "combat": True, "per_source": True,
                                                             "prevent": {"counters_on": {"on": "this", "kind": "age"}}}}]},
    "Serene Sleuth": {"6617f0": [when(COMBAT, {"create_token": {"token": "Clue", "count": {"count": every(CREATURE, YOURS, "goaded")}}}, {"no_longer_goaded": {"each": every(CREATURE, YOURS)}})]},
    "Defensive Formation": {"846aac": [{"rules_for": {"rules": ["assigns_attackers_damage"]}}]},
    "Season of the Witch": {"a6a0b2": [when(EACH_END_STEP, {"destroy": {"each": every(CREATURE, {"not": "tapped"}, "could_attack", {"not": {"this_turn": {"attacks": "any"}}})}})]},
    "Cultivator Drone": {"89cbcc": [activated(["tap"], {"add_mana": {"mana": ["{C}"], "rule": {"only": {"any_of": [{"spell": "colorless"}, {"ability": "colorless"}, "costs_with_colorless"]}}}})]},
    "Sharkey, Tyrant of the Shire": {"96b12b": [static(every(LAND, THEIRS), {"rule": "cant_activate_but_mana"})],
                                     "547052": [static("this", {"add_abilities_of": {"of": {"each": every(LAND, THEIRS)}, "only": "activated_not_mana", "any_mana": "type"}})],
                                     "7e77cc": []},
    "Keen-Eared Sentry": {"64b60e": [{"rules_for": {"who": "each_opponent", "rules": [{"venture_limit": 1}]}}]},
    "Cellar Door": {"0adf97": [activated([{"mana": "{3}"}, "tap"], {"put_into_graveyard": {"bottom_cards": {"who": FIRST}}},
                                   {"if": {"is": {"at_least": [{"count_sel": {"among": {"those": "moved", "what": CREATURE}}}, 1]}, "then": [{"create_token": {"token": "2/2 black Zombie creature token"}}]}}, targets=[ANY_PLAYER])]},
    "Loot, the Anomaly": {"a3b37e": [static("this", {"rule": "damage_by_absolute_power"})]},
    "Tsabo's Web": {"97c09b": [static(every(LAND, "has_other_ability"), {"rule": "doesnt_untap"})]},
    "Rhystic Cave": {"824b80": [activated(["tap"], {"choose": {"what": "color"}}, *any_player("{1}", otherwise=[{"add_mana": {"of": "chosen"}}]), instant_speed=True)]},
    "Psychic Rebuttal": {"ecfd3c": body({"counter": FIRST}, {"if": {"is": {"all": ["done", {"at_least": [{"count_sel": cards("graveyard", INSTANT_OR_SORCERY)}, 2]}]}, "then": [{"may": {"do": [{"copy_spell": {"what": FIRST, "new_targets": True}}]}}]}},
                                         targets=[target({"spell": every(INSTANT_OR_SORCERY, {"targets": {"player": "you"}})})]), "99cee5": {"effects": []}},
    "Swirl the Mists": {"08de9a": [{"as_enters": [{"choose": {"what": "color"}}]}],
                        "44f8b2": [static("any", {"chosen": "color_words"}), static("any", {"chosen": "color_words"}, **{"in": ["stack"]})]},
    "Firestorm Phoenix": {"885bfc": [{"instead_of_graveyard": {"what": "this", "to": "hand", "dying": True, "then": [{"for_each": {"of": {"owner_of": "that"}, "as_them": True, "do": [
        {"rules_for": {"rules": [{"cant_cast": {"what": {"is": "that"}}}, {"reveals": {"is": "that"}}], "until": "your_next_turn"}}]}}]}}]},
    "Grifter's Blade": {"ff3e82": [{"as_enters": [{"pick": {"from": {"each": every(CREATURE, YOURS, {"enchantable_by": "this"})}}}, {"enter": {"attached_to": "picked"}}]}]},
    "Goblin Artisans": {"459b10": [activated(["tap"], {"flip_coins": {"win": [{"draw": {}}], "lose": [{"counter": FIRST}]}}, targets=[target({"spell": every(ARTIFACT, YOURS, {"not": {"is": {
        "targets_of": {"on_stack": {"ability": every(CREATURE, "other", {"named": "Goblin Artisans"})}}}}})})])]},
    "Elemental Resonance": {"e7cac7": [when(FIRST_MAIN, {"add_mana": {"of": {"cost_of": "host"}}})]},
    "Guardian Beast": {"f9e4ea": [static(every(ARTIFACT, {"not": CREATURE}, YOURS), {"cant_be_attached": {"keeps": {"subtype": "Aura"}}}, {"add_keyword": "indestructible"}, {"rule": "keeps_controller"},
                                   **{"if": {"matches": ["this", {"not": "tapped"}]}})]},
    "Chorus of the Conclave": {"712d17": [{"rules_for": {"rules": [{"may_add_cost": {"what": CREATURE, "cost": {"name": "additional mana", "cost": "{1}", "any_number": True}}}]}},
                                         static(CREATURE, {"enters_with": {"counters": [["+1/+1", TIMES_ADDED]]}})]},
    "Equinox": {"4accd7": [static("host", {"add_ability": activated(["tap"], {"if": {"is": {"would_destroy": {"spell": FIRST, "what": every(LAND, YOURS)}}, "then": [{"counter": FIRST}]}},
                                                                       targets=[target({"spell": "any"})])})]},
    "Emblazoned Golem": {"aec38d": [{"card": {"optional_costs": [{"name": n, "cost": n[7:]} for n in EACH_KICKER]}}], "57bb37": [],
                         "3490e2": [{"enters_with": {"counters": [["+1/+1", {"times_paid": "kicker"}]]}}]},
    "Volrath's Shapeshifter": {"c06b5f": [static("this", {"full_text_of": {"top_of_graveyard": {"count": 1}}}, {"add_ability": activated([{"mana": "{2}"}], {"discard": {}})}, **{"if": CREATURE_ON_TOP})]},
    "Camouflage": {"83a68a": {"effects": [], "card": {"cast_if": {"all": ["your_turn", {"during": ["declare_attackers"]}]}}},
                   "41af85": body({"rules_for": {"who": "each_player", "rules": ["blocks_in_piles"]}})},
    "Pygmy Hippo": {"ed6047": [when({"unblocked": "this"}, {"may": {"do": [
        {"use_mana_of": {"who": {"defending": "this"}, "what": LAND}},
        {"lose_mana": {"defending": "this"}}, modify("this", {"rule": "no_combat_damage"}),
        {"later": {"when": EACH_MAIN, "until": "end_of_turn", "do": [{"add_mana": {"mana": ["{C}"], "times": {"added_up": "each_player"}}}]}}]}})]},
    "Ice Cauldron": {"16d979": [activated([{"mana": "{X}"}, "tap"], {"may": {"do": [{"pick": {"from": cards("hand", {"not": LAND})}}, {"exile": "picked"}, {"note_objects": "last"},
                                                                  {"may_play": {"what": "last", "until": "forever", "only_cast": True}}]}}, {"put_counters": {"on": "this", "kind": "charge"}}, "note_mana",
                                      **{"if": {"not": {"at_least": [{"counters_on": {"on": "this", "kind": "charge"}}, 1]}}})],
                     "40df4e": [activated(["tap", {"remove_counters": {"kind": "charge"}}], {"add_mana": {"of": "noted", "rule": {"only": {"spell": {"was": "last_noted"}}}}})]},
    "Land Equilibrium": {"0e0d0a": [{"after_entering": {"what": LAND, "by": "opponent", "if": {"at_least": [{"count": every(LAND, {"controlled_by": "that_player"})}, {"count": every(LAND, YOURS)}]},
                                                   "do": [{"sacrifice": {"who": "that_player", "what": LAND}}]}}]},
    "Piracy": {"4e57db": body({"rules_for": {"rules": [{"taps_others": {"what": LAND, "only": {"spell": "any"}}}]}})},
    "The Holodeck": {"86f235": [{"rules_for": {"rules": [{"may_play": {"from": z, "what": PERMANENT_CARD, "once": True, "in_all": True}} for z in ["outside", "graveyard"]], "if": "your_turn"}}]},
    "The Best of Both Worlds": {"f93d69": [when({"chapter": [1]}, *assimilate(FIRST), {"note_objects": FIRST}, targets=[permanent(CREATURE, {"not": ARTIFACT}, THEIRS)])],
                                "32e8ad": [when({"chapter": [3]}, {"exile": {"each": "noted"}}, {"put_onto_battlefield": {"what": "moved"}})]},
    "Close Encounter": {"86e53b": {"effects": [], "card": {"additional_costs": [{"behold": {"what": {"all": [CREATURE, {"any_of": ["on_battlefield", {"marked": "warped"}]}]}, "from": "exile"}}]}},
                        "125e08": body({"damage": {"amount": {"power_of": "paid"}, "to": FIRST}}, targets=[permanent(CREATURE)])},
    "Drain Power": {"16146a": body({"use_mana_of": {"who": FIRST, "what": LAND}}, {"take_mana": FIRST}, targets=[ANY_PLAYER])},
"Lightning Storm": {
 "19bf03": body({"damage": {"amount": {"plus": [3, {"counters_on": {"on": "this", "kind": "charge"}}]}, "to": FIRST}}, targets=[target("any_target")]),
 "8ce444": [activated([{"discard": {"what": LAND}}], {"put_counters": {"on": "this", "kind": "charge", "count": 2}}, {"new_targets": "this"}, by="each_player", **{"from": "stack"})],
},
"The Prismatic Piper": {
 "7d4543": CHOSEN_BEFORE,
},
"Faceless One": {
 "7d4543": CHOSEN_BEFORE,
},
"Illusionary Mask": {
 "92ba0d": [activated([{"mana": "{X}"}], {"cast": {"what": cards("hand"), "count": 1, "masked": True}}, sorcery_speed=True)],
},
"Amulet of Quoz": {
 "90423d": STAKES,
 "a2f245": [activated(["tap", "sacrifice_this"], top_at_stake(FIRST, {"flip_coins": {"win": [{"lose_game": FIRST}], "lose": [{"lose_game": "you"}]}}),
                        targets=[AN_OPPONENT], **{"if": {"all": ["your_turn", {"during": ["upkeep"]}]}})],
},
"Bronze Tablet": {
 "90423d": STAKES,
 "13eec4": [activated([{"mana": "{4}"}, "tap"], {"exile": {"together": ["this", FIRST]}}, {"note_objects": "last"},
   {"pay": {"who": {"owner_of": FIRST}, "cost": [{"pay_life": 10}], "then": [{"put_into_graveyard": "this"}],
            "else": [{"change_owner": {"what": "this", "to": {"owner_of": FIRST}}}, {"change_owner": {"what": FIRST}}]}},
   targets=[permanent({"not": "token"}, {"owner": "opponent"})])],
},
"Contract from Below": {
 "90423d": STAKES_BODY,
 "b027fd": body({"discard_cards": cards("hand")}, OWN_TOP, {"draw": {"count": 7}}),
},
"Darkpact": {
 "90423d": STAKES_BODY,
 "1d2019": body({"change_owner": {"what": FIRST}}, OWN_TOP, {"if": {"is": "done", "then": [{"put_on_library": {"what": FIRST}}]}},
   targets=[target({"card_in": {"zone": "ante", "filter": "any"}})]),
},
"Demonic Attorney": {
 "90423d": STAKES_BODY,
 "b37c4f": body({"ante": {"who": "each_player", "what": top(who="each_player")}}),
},
"Jeweled Bird": {
 "90423d": STAKES,
 "870359": [activated(["tap"], {"ante": {"what": "this"}}, {"if": {"is": "done", "then": [{"put_into_graveyard": {"except": [cards("ante"), "last"]}}, {"draw": {}}]}})],
},
"Rebirth": {
 "90423d": STAKES_BODY,
 "5b43af": body({"for_each": {"of": "each_player", "as_them": True, "do": [{"may": {"do": [OWN_TOP, {"set_life": {"to": 20}}]}}]}}),
},
"Tempest Efreet": {
 "90423d": STAKES,
 "da4322": [activated(["tap", "sacrifice_this"], {"pay": {"who": FIRST, "cost": [{"pay_life": 10}], "else": [
   {"pick": {"from": cards("hand", who=FIRST), "random": True, "reveal": True}},
   {"if": {"is": {"at_least": [{"count_sel": "picked"}, 1]}, "then": [{"change_owner": {"what": "this", "to": FIRST}}, {"change_owner": {"what": "picked"}}, {"put_into_graveyard": ELSEWHERE}]}}]}},
   targets=[AN_OPPONENT])],
},
"Timmerian Fiends": {
 "90423d": STAKES,
 "9d5e61": [activated([{"mana": "{B}{B}{B}"}, "sacrifice_this"], top_at_stake({"owner_of": FIRST},
   {"change_owner": {"what": "this", "to": {"owner_of": FIRST}}}, {"change_owner": {"what": FIRST}}, {"put_into_graveyard": {"together": [FIRST, ELSEWHERE]}}),
   targets=[permanent(ARTIFACT)])],
},
"Shahrazad": {
 "6e17e4": body("play_subgame", {"lose_life": {"who": "last", "amount": {"half": {"of": {"life_of": "whom"}, "rounded_up": True}}}}),
},
"Chaos Orb": {
 "d3b827": [activated([{"mana": "{1}"}, "tap"], {"if": {"is": {"matches": ["this", "on_battlefield"]}, "then": [
   {"pick": {"from": {"each": every({"not": "token"}, "other")}}}, {"flip_card": {"at": "picked", "what": {"not": "token"}}}, {"destroy": "last"}]}}, {"destroy": "this"})],
},
"Falling Star": {
 "ea59b7": body({"pick": {"from": {"each": CREATURE}}}, {"flip_card": {"at": "picked", "what": CREATURE}}, {"damage": {"amount": 3, "to": "last"}}, {"tap": "damaged"}),
},
}
