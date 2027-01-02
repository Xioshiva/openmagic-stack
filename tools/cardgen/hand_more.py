"""Definitions for single lines of cards, the third round of them, see by_hand.py."""
from hand_4000 import *  # noqa: F403
from hand_16000 import MODIFIED
from hand_rare import CHOSEN_BEFORE, EACH_END_STEP, SUSPECTED, static

ANY_COLOR = {"add_mana": {"mana": ["{W}", "{U}", "{B}", "{R}", "{G}"]}}
NOT_LAND = {"not": LAND}
DRAGON = {"subtype": "Dragon"}
GOT_ONE = {"marked": "got a counter"}
CAME_FROM_GRAVEYARD = {"any_of": [
    {"this_turn": {"moves": {"what": "any", "from": "graveyard", "to": "battlefield"}}}, {"cast_from": ["graveyard"]}]}
ENTERED_THIS_TURN = {"matches": ["this", {"this_turn": {"enters": "any"}}]}
HISTORIC = {"any_of": [ARTIFACT, {"supertype": "legendary"}, {"subtype": "Saga"}]}
ENDS = {"step_begins": {"step": "end"}}
UPKEEP = {"step_begins": {"step": "upkeep"}}
HITS_PLAYER = {"deals_damage": {"source": "this", "to": "player", "combat_only": True}}
SPENT_ON_IT = {"mana_spent_on": "that"}


# One for each of these abilities that it has, however often.
ITS_KEYWORDS = {"plus": [{"if": {"is": {"matches": ["that", f]}, "then": 1, "else": 0}} for f in (
    *({"has_keyword": k} for k in (
        "flying", "first_strike", "double_strike", "deathtouch", "haste", "hexproof", "indestructible", "lifelink", "menace",
        "protection", "reach", "trample", "vigilance")),
    {"any_of": [{"has_keyword": "partner"}, {"has_keyword": "partner_with"}]})]}


def those(what, sel="moved"):
    """How many of them are like this."""
    return {"count_sel": {"among": {"those": sel, "what": what}}}


def for_each(of, *effects, **more):
    return {"for_each": {"of": of, **more, "do": list(effects)}}


def may(*effects, **more):
    return {"may": {"do": list(effects), **more}}


def pay(cost, *then, **more):
    return {"pay": {"cost": cost, "then": list(then), **more}}


def counters(on, kind="+1/+1", count=1):
    return {"put_counters": {"on": on, "kind": kind, **({"count": count} if count != 1 else {})}}


def dragon_of(color):
    return [{"pick": {"from": {"each": every(DRAGON, YOURS, {"color": color})}}}, counters("picked"),
            modify("picked", {"mark": "got a counter"})]


def calamity(most):
    """Casts an instant or sorcery with at most this mana value from the graveyard or hand."""
    return [{"cast": {"what": {"together": [cards("graveyard"), cards("hand")]}, "count": 1,
                      "spell": every(INSTANT_OR_SORCERY, {"mana_value_at_most": most})}}, {"exile_after": "last"}]


def craft(cost, what, least=1, *more, count=None):
    """Craft with several materials, among permanents and cards in the graveyard."""
    how = {"count": count} if count else {"until": {"at_least": [{"count_sel": "last"}, least]}}
    return [activated([{"mana": cost}, "exile_this", {"exile": {"what": what, "from": "battlefield", "or_from": "graveyard", **how}}, *more],
                      {"put_onto_battlefield": {"what": "this", "transformed": True}}, sorcery_speed=True, called="craft")]


# The player that a creature may attack sits next to its controller. Battles are no longer among what it can attack.
def next_to_it(side):
    return {"are_among": ["that_player", {f"{side}_of": {"controller_of": "that"}}]}


def only_attacks(where):
    return {"combat": {"attacks_only_if": {"all": [{"not": {"matches": ["whom", {"type": "battle"}]}}, where]}}}


ONLY_NEXT = {"static": {"affects": CREATURE, "gives": [
    only_attacks({"any_of": [{"all": [{"chose": w}, next_to_it(w)]} for w in ("left", "right")]})]}}
LEFT_OR_RIGHT = {"choose": {"what": {"word": ["left", "right"]}}}
WALKER = {"type": "planeswalker"}
SAGA = {"subtype": "Saga"}
MADE_NONE = {"not": {"at_least": [{"happened": {"creates": {}}}, 1]}}
IN_ITS_MATERIALS = cards("exile", every("exiled_with_this", CREATURE), who="each_player")

# Opponents whom it didn't attack in your last combat.
NOT_LAST_TIME = players({"not": {"last_combat": {"of": "you", "is": happened_to(
    {"attacks_player": {"what": "this", "whom": "opponent"}})}}}, "each_opponent")
NOTE_LIFE = {"choose": {"what": {"number": [{"life_of": "you"}, {"life_of": "you"}]}}}
TWO_TYPES = {"where": {"at_least": [{"kinds": {"of": "whom", "what": "card_type"}}, 2]}}
MONO = {"where": {"all": equal({"kinds": {"of": "whom", "what": "color"}}, 1)}}

LATE = {"card": {"cast_if": {"any_of": [{"not": "your_turn"}, {"at_least": [{"tally": {"of": "turns"}}, 4]}]}}}
STAKES = {"power_of_two": {"added_up": "each_player"}}
ELSEWHERE = ["graveyard", "library", "exile", "command"]

STILL_THERE = {"matches": ["picked", {"in_zone": "library"}]}
TURNS_DOWN = {"add_ability": when(UPKEEP, may({"turn_face_down": "this"}))}

PLANESWALKER_TYPES = [
    "Abian", "Ajani", "Aminatou", "Angrath", "Arlinn", "Arzakon", "Ashiok", "B.O.B.", "Bahamut", "Basri", "Bolas", "Calix", "Chandra",
    "Comet", "Dack", "Dakkon", "Daretti", "Davriel", "Deb", "Dellian", "Dihada", "Domri", "Dovin", "Duck", "Dungeon", "Dyfed",
    "Ellywick", "Elminster", "Elspeth", "Ersta", "Estrid", "Explainer", "Feroz", "Freyalise", "Garruk", "Gideon", "Greensleeves",
    "Grist", "Guff", "Huatli", "Inzerva", "Jace", "Jared", "Jaya", "Jeska", "Kaito", "Karn", "Kasmina", "Kaya", "Kiora", "Koth",
    "Liliana", "Lolth", "Lukka", "Luxior", "Master", "Minsc", "Monopoly", "Mordenkainen", "Nahiri", "Narset", "Niko", "Nissa",
    "Nixilis", "Oko", "Quintorius", "Ral", "Rowan", "Saheeli", "Samut", "Sarkhan", "Serra", "Sifa", "Sivitri", "Sorin", "Svega",
    "Szat", "Tamiyo", "Tasha", "Teferi", "Teyo", "Tezzeret", "Thomil", "Tibalt", "Tyvar", "Ugin", "Urza", "Venser", "Vivien", "Vraska",
    "Vronos", "Wanderer", "Will", "Windgrace", "Worzel", "Wrenn", "Xenagos", "Yanggu", "Yanling", "Zariel",]
ROOMS_AGAIN = {"triggers_again": {"of": {"not": "any"}, "rooms": True}}
SHARD = {"name": "Shard", "types": ["enchantment"], "subtypes": ["Shard"], "colors": [], "abilities": [
    activated([{"mana": "{2}"}, "sacrifice_this"], {"scry": 1}, {"draw": {}})]}
FORETOLD = {"may_play": {"what": "last", "cost": [{"its_mana": {"less": "{2}"}}], "by": "foretell", "later": True, "until": "forever", "only_cast": True}}
WITH_SPELLS = {"count_sel": players({"at_least": [{"count_sel": cards("graveyard", INSTANT_OR_SORCERY, who="whom")}, 1]})}
CAST_HIGHEST = {"highest": {"among": {"objects_of": {"casts_spell": {"what": INSTANT_OR_SORCERY}}}, "value": {"mana_value_of": "whom"}}}


def guess(kind):
    """The chosen opponent guesses whether the top card of your library is like this."""
    right = [{"remove_from_combat": "this"}]
    wrong = [{"draw": {}}, modify("this", {"rule": "cant_be_blocked"})]
    seen = {"reveal": top()}, {"matches": [top(), kind]}
    return may(seen[0], if_(seen[1], *right, other=wrong), who="chosen_player", otherwise=[seen[0], if_(seen[1], *wrong, other=right)])


SEA_MONSTER = {"any_of": [{"subtype": s} for s in ("Kraken", "Leviathan", "Octopus", "Serpent")]}
FRIENDS = players({"are_among": ["whom", "chosen_player"]})
FOES = players({"not": {"are_among": ["whom", "chosen_player"]}})
CANDLES = {"plus": [{"count_sel": cards(z, {"any_of": [INSTANT_OR_SORCERY, "has_adventure"]})} for z in ("exile", "graveyard")]}
FLOOR = {"if": {"is": {"cast_as": "madness"}, "then": "x", "else": 3}}
IN_HAND = {"hand_size_of": "you"}
BITTEN = {"count_sel": players(happened_to({"deals_damage": {
    "source": {"any_of": [{"is": "this"}, DRAGON]}, "to": "player", "combat_only": True}}), "each_opponent")}
RISEN = [{"set_pt": [1, 1]}, {"add_type": "creature"}, {"add_subtype": "Spirit"}, {"add_keyword": "flying"}]


NONBASIC_LAND_TYPES = {"any_of": [{"subtype": t} for t in (
    "Cave", "Cloud", "Desert", "Gate", "Lair", "Locus", "Mine", "Planet", "Power-Plant", "Sphere", "Tower", "Town", "Urza's")]}
COLORS_ON_IT = {"plus": [{"if": {"is": {"at_least": [{"spent_of": {"what": c, "on": "that"}}, 1]}, "then": 1, "else": 0}} for c in "WUBRG"]}
SURVEILLED = {"this_turn": {"does": {"what": "any", "word": "is surveilled"}}}


def mary(*modes):
    """What she does is random, unless you discarded a card this turn."""
    now = did({"discards": "any"})
    return [{"triggered": {"when": {"attacks": "this"}, "while": {"not": now}, "do": {"modes": list(modes), "random": True}}},
            {"triggered": {"when": {"attacks": "this"}, "while": now, "do": {"modes": list(modes)}}}]


THIS_OR_SPIRIT = {"any_of": ["this", every({"subtype": "Spirit"}, "other", {"not": "token"}, YOURS)]}
WHOSE_TURN = players({"turn_of": "whom"})
GREATER = {"at_least": [{"mana_value_of": "picked"}, {"plus": [{"count": every(ARTIFACT, YOURS)}, 1]}]}
HIS_COUNTERS = ["first strike", "vigilance", "deathtouch", "lifelink"]
GAIN_LAND = [{"pick": {"from": {"each": every(LAND, {"not": YOURS})}}}, modify("picked", "gain_control", until="forever")]
HIGH_BID = {"highest": {"among": "each_player", "value": {"added_up": "whom"}}}
FULL_SPEED = {"if": {"at_least": [{"tally": {"of": "speed"}}, 4]}}

EXCESS = {"total_of": {"is_dealt_excess": {"what": {"is": "that"}}}}
SLIME = {"counters_on": {"on": {"among": {"those": {"now": "this"}, "what": "on_battlefield"}}, "kind": "slime"}}

NAMED_TYPES = {"artifact": ARTIFACT, "creature": CREATURE, "land": LAND}
COMBAT_STEPS = ["begin_combat", "declare_attackers", "declare_blockers", "first_strike_damage", "combat_damage", "end_combat"]
TURTLE_GHOST = {"name": "Ninja Turtle Spirit", "types": ["creature"], "subtypes": ["Ninja", "Turtle", "Spirit"], "colors": ["W"], "power": 1, "toughness": 1}
SPIRITS_ONLY = {"name": "Spirit", "types": ["creature"], "subtypes": ["Spirit"], "colors": [], "power": 1, "toughness": 1, "abilities": [
    static("this", {"blocks_only": {"subtype": "Spirit"}}, {"blocked_only_by": {"subtype": "Spirit"}})]}
SETTLEMENT = {"name": "Settlement", "types": ["enchantment"], "subtypes": ["Aura"], "colors": ["G"], "enchant": LAND, "abilities": [
    static("host", {"add_ability": activated(["tap"], ANY_COLOR)})]}
MARK_OF_THE_RANI = {"name": "Mark of the Rani", "types": ["enchantment"], "subtypes": ["Aura"], "colors": ["R"], "enchant": CREATURE, "abilities": [
    static("host", {"add_pt": [2, 2]}, {"combat": "goaded"})]}
DISCARDED = {"marked": "discarded this way"}
WORST = {"greatest": {"of": "moved", "what": "mana_value"}}
AIMED_AT = {"targets_of": "that"}


def auction(*then):
    """Who bids b has 2b + 2 added up, and who passes one less than the high bidder.
    So nobody is asked about their own bid."""
    own = {"times": [-1, {"added_up": "that_player"}]}
    least = {"half": {"of": HIGH_BID}}
    bid = [{"choose": {"who": "that_player", "what": {"number": [least, {"plus": [least, 20]}]}}},
           {"add_up": {"plus": [{"times": [2, "chosen_number"]}, 2, own]}}, {"note": "topped"}]
    ask = {"may": {"who": "that_player", "do": bid, "otherwise": [{"add_up": {"plus": [HIGH_BID, -1, own]}}]}}
    winner = players({"at_least": [{"added_up": "whom"}, HIGH_BID]})
    return [{"repeat": {"do": [{"note": "the bid stands"}, for_each({"starting_with": "you"}, if_(
        {"not": {"at_least": [{"added_up": "that_player"}, {"plus": [HIGH_BID, -1]}]}}, ask)), if_({"chose": "topped"}, "again")]}},
        {"lose_life": {"who": winner, "amount": {"plus": [{"half": {"of": HIGH_BID}}, -1]}}}, *(t(winner) for t in then)]


def boned(kind):
    """Each opponent who controls more of these than you can't cast them."""
    more = {"at_least": [{"count": every(kind, {"controlled_by": "that_player"})}, {"plus": [{"count": every(kind, YOURS)}, 1]}]}
    return rules("cant_play_lands" if kind == LAND else {"cant_cast": {"what": kind}}, who="each_opponent", **{"if": more})


def of_value(n):
    return every({"mana_value_at_least": n}, {"mana_value_at_most": n})


CARD_TYPES = ["artifact", "creature", "enchantment", "instant", "planeswalker", "sorcery", "battle", "kindred"]
MOST_IN = {"highest": {"among": "each_player", "value": {"added_up": "whom"}}}
STILL_IN = players({"at_least": [{"added_up": "whom"}, MOST_IN]})
NEXT_LANDS = {"word": ["second from the top", "bottom"]}


def into_library(what):
    """Its owner chooses."""
    return [{"choose": {"who": {"owner_of": what}, "what": NEXT_LANDS}}, if_(
        {"chose": "bottom"}, {"put_on_library": {"what": what, "bottom": True}}, other=[{"put_on_library": {"what": what, "under": 1}}])]


CARDS = {
    "Altar of the Wretched": {
        "487c48": [when({"enters": "this"}, pay(
            [{"sacrifice": {"what": every(CREATURE, {"not": "token"})}}], {"draw": {"count": {"power_of": "paid"}}}, {"mill": {"count": {"power_of": "paid"}}}))],
        "59045a": craft("{2}{B}{B}", CREATURE)},
    "Wretched Bonemass": {
        "665c6e": [static("this", {"define_pt": [{"power_of": WITH_THIS}, {"power_of": WITH_THIS}]})],
        "358e82": [static("this", *({"add_keywords_of": {"of": WITH_THIS, "named": k}} for k in (
            "flying", "first_strike", "double_strike", "deathtouch", "haste", "hexproof", "indestructible", "lifelink", "menace",
            "protection", "reach", "trample", "vigilance")))]},
    "Eye of Ojer Taq": {"a0a873": craft("{6}", "any", 2, {"sharing": "card_type"}, count=2)},
    "Apex Observatory": {
        "32ee06": [{"enters_with": {"tapped": True}}, {"as_enters": [{"choose": {"what": {"shared_card_type": WITH_THIS}}}]}],
        "6c87f3": [activated(["tap"], rules({"may_play": {"free": True, "what": {"chosen": "card_type"}}}, until={
            "end_of_turn_or": {"casts_spell": {"who": "you", "what": {"chosen": "card_type"}}}}))]},
    "Ore-Rich Stalactite": {"8e8ce1": craft("{3}{R}{R}", every(INSTANT_OR_SORCERY, {"color": "R"}), 4)},
    "Cosmium Catalyst": {"a7615d": [activated([{"mana": "{1}{R}"}, "tap"], {"pick": {"from": WITH_THIS, "random": True}}, {"cast": {"what": "picked"}})]},
    "Paleontologist's Pick-Axe": {"31afec": craft("{5}", CREATURE)},
    "Dinosaur Headdress": {
        "0e6007": [{"as_attached": [{"pick": {"from": IN_ITS_MATERIALS}}, {"become_copy": {
            "what": "host", "of": "picked", "until": {"until": {"becomes_unattached": {"what": "this"}}}}}]}],
        "34d3d7": []},
    "Saheeli's Lattice": {"412b6e": craft("{4}{R}", {"subtype": "Dinosaur"})},
    "Mastercraft Raptor": {"ac9f8c": [static("this", {"define_pt": [{"power_of": WITH_THIS}, 4]})]},
    "Sunbird Standard": {"921002": craft("{5}", "any")},
    "Sunbird Effigy": {
        "9f6bd3": [static("this", {"define_pt": [{"kinds": {"of": WITH_THIS, "what": "color"}}] * 2})],
        "0bf37c": [activated(["tap"], {"add_mana": {"of": {"each_color_of": WITH_THIS}}})]},
    "The Enigma Jewel": {"292fe2": craft("{8}{U}", every(NOT_LAND, "has_activated"), 4)},
    "Locus of Enlightenment": {"8c7671": [static("this", {"add_abilities_of": {"of": WITH_THIS, "only": "activated", "once_per_turn": True}})]},
    "Sanctuary Blade": {
        "42a61c": [{"as_attached": [{"choose": {"what": "color"}}]}],
        "92fc35": [static("host", {"add_pt": [2, 0]}, {"add_keyword": {"protection": {"chosen": "color"}}})]},
    "Wall of Stolen Identity": {"089960": [{"enters_as_copy": {"of": CREATURE, "except": [
        {"add_subtype": "Wall"}, {"add_keyword": "defender"}], "when_you_do": body(
            {"tap": "that"}, modify("that", {"rule": "doesnt_untap"}, until={"while_this": YOURS}))}}]},
    "Superior Spider-Man": {"a9cf0c": [{"enters_as_copy": {"of": CREATURE, "from": "graveyard", "except": [
        {"set_name": "Superior Spider-Man"}, {"set_pt": [4, 4]}, {"add_subtype": "Spider"}, {"add_subtype": "Human"}, {"add_subtype": "Hero"}],
        "when_you_do": body({"exile": "that"})}}]},
    "Hot Pursuit": {
        "56c7ce": [when({"enters": "this"}, modify(FIRST, *SUSPECTED, until="forever"), modify(FIRST, {"combat": "goaded"}, until={"while_this": "any"}),
                        targets=[permanent(CREATURE, THEIRS)])],
        "126fa6": [when(COMBAT, {"pick": {"from": {"each": every(CREATURE, {"any_of": ["goaded", {"marked": "suspected"}]})}, "all": True}},
                        modify("picked", "gain_control", until="end_of_turn"), {"untap": "picked"}, modify("picked", {"add_keyword": "haste"}),
                        **{"if": {"at_least": ["players_lost", 2]}})]},
    "Rampant Frogantua": {"09f9f9": [static("this", {"add_pt": [{"times": [10, "players_lost"]}] * 2})]},
    "Sanctum Lurker": {
        "00c4e8": [static(every(WALKER, YOURS), {"rule": "lives_without_loyalty"})],
        "72011e": [static(every(WALKER, YOURS), {"add_ability": activated(
            [{"loyalty": 2}], {"damage": {"amount": 1, "to": "each_opponent"}}, {"gain_life": {"amount": 1}})})]},
    "Archon of Coronation": {"e87a37": [rules("damage_costs_no_life", **{"if": {"has_title": {"title": "monarch"}}})]},
    "Phyrexian Unlife": {"289058": [rules("damage_as_infect", **{"if": {"not": {"at_least": [{"life_of": "you"}, 1]}}})]},
    "Everlasting Torment": {"91dc55": [rules("damage_as_wither", who="each_player")]},
    "Pramikon, Sky Rampart": {"5a9e90": [{"as_enters": [LEFT_OR_RIGHT]}], "463133": [ONLY_NEXT]},
    "Mystic Barrier": {"e092f0": [when({"any_of": [{"enters": "this"}, UPKEEP]}, LEFT_OR_RIGHT)], "4d820d": [
        {"static": {**ONLY_NEXT["static"], "if": {"any_of": [{"chose": "left"}, {"chose": "right"}]}}}]},
    "Teyo, Geometric Tactician": {"e822e0": [activated([{"loyalty": -2}], LEFT_OR_RIGHT, if_(
        # Each on its own, because nobody knows what was chosen when this is gone.
        {"chose": "left"}, modify({"each": CREATURE}, only_attacks(next_to_it("left")), until="your_next_turn"),
        other=[modify({"each": CREATURE}, only_attacks(next_to_it("right")), until="your_next_turn")]))]},
    "Topography Tracker": {"5a9b80": [{"change_action": {"action": "explore", "what": every(CREATURE, YOURS), "more": 1}}]},
    "Twists and Turns": {"ad06d7": [{"change_action": {"action": "explore", "what": every(CREATURE, YOURS), "first": [{"scry": 1}]}}]},
    "Kaya, Geist Hunter": {"1e917e": [activated([{"loyalty": -2}], {"emblem": {"abilities": [{"change_tokens": {"times": 2}}], "until": "end_of_turn"}})]},
    "Cosmic Intervention": {"d824b7": body({"emblem": {"abilities": [{"instead_of_dying": {"what": YOURS, "do": [
        {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"put_onto_battlefield": {"what": "that"}}]}}]}}], "until": "end_of_turn"}})},
    "Strong, the Brutish Thespian": {"6dbce1": [rules("gains_life_from_radiation")]},
    "Narci, Fable Singer": {"7d7ebe": [when(
        {"does": {"what": every(SAGA, YOURS), "word": "final chapter resolves"}},
        {"lose_life": {"who": "each_opponent", "amount": {"mana_value_of": "that"}}}, {"gain_life": {"amount": {"mana_value_of": "that"}}})]},
    "Tom Bombadil": {"3cc323": [when(
        {"does": {"what": every(SAGA, YOURS), "word": "final chapter resolves"}}, {"dig_until": {"until": SAGA}},
        {"put_onto_battlefield": {"what": "last"}}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}}, once_per_turn=True)]},
    "Historian's Boon": {"d5aa33": [when(
        {"does": {"what": every(SAGA, YOURS), "word": "final chapter triggers"}},
        {"create_token": {"token": "4/4 white Angel creature token with flying and vigilance"}})]},
    "Esix, Fractal Bloom": {"075770": [{"change_tokens": {
        "may_be": {"copies_of": {"each": every(CREATURE, "other")}}, "if": {"all": ["your_turn", MADE_NONE]}}}]},
    "Mirrormind Crown": {"b8040b": [{"change_tokens": {"may_be": {"copies_of": "host"}, "if": {"all": [
        {"matches": ["host", CREATURE]}, MADE_NONE]}}}]},
    "Moonlit Meditation": {"a0e030": [{"change_tokens": {"may_be": {"copies_of": "host"}, "if": MADE_NONE}}]},
    "Jinnie Fay, Jetmir's Second": {"7f1e16": [{"change_tokens": {"may_be": {"one_of": [
        "2/2 green Cat creature token with haste", "3/1 green Dog creature token with vigilance"]}}}]},
    "Admiral Beckett Brass": {"872847": [when(
        {"step_begins": {"step": "end"}}, modify(FIRST, "gain_control", until="forever"), targets=[permanent(NOT_LAND, {
            "controlled_by": players({"at_least": [{"happened_to": {
                "what": {"deals_damage": {"source": {"subtype": "Pirate"}, "to": "player", "combat_only": True}}, "who": "whom", "different": True}}, 3]})})])]},
    "Lasting Tarfire": {"aefd30": [when(
        {"step_begins": {"step": "end", "whose": "any"}}, {"damage": {"amount": 2, "to": "each_opponent"}},
        **{"if": {"at_least": [{"happened": {"gets_counters": {"what": CREATURE, "by": "you"}}}, 1]}})]},
    "Staff of Eden, Vault's Key": {"01f205": [when({"enters": "this"}, {"put_onto_battlefield": {"what": FIRST, "yours": True}}, targets=[
        target({"card_in": {"zone": "graveyard", "filter": every(PERMANENT_CARD, {"supertype": "legendary"}, {"not": {"named": "Staff of Eden, Vault's Key"}})}})])]},
    "Elven Passage": {"595bba": [activated(
        ["tap", {"pay_life": 1}, "sacrifice_this"], {"pick": {"from": cards("library", BASIC_LAND), "search": True, "up_to": True}},
        {"put_onto_battlefield": {"what": "picked", "tapped": True}}, {"shuffle": "you"},
        pay([{"behold": {"what": {"subtype": "Elf"}}}], {"untap": "picked"}))]},
    "Killing Wave": {"934629": body(for_each("each_player", for_each(
        {"each": every(CREATURE, {"controlled_by": "that_player"})}, {"pay": {
            "who": {"controller_of": "that"}, "cost": [{"pay_life": "x"}], "else": [modify("that", {"mark": "nobody pays for it"})]}})),
        {"controller_sacrifices": {"each": every(CREATURE, {"marked": "nobody pays for it"})}})},
    "Ninja Teen": {
        "756ef3": [{"static": {"in": ["graveyard"], "affects": every(CREATURE, {"owner": "you"}), "gives": [{"add_keyword": {"sneak": "{3}{B}"}}]}}],
        "50ce2d": [rules({"may_play": {"from": "graveyard", "what": CREATURE, "way": "sneak"}})]},
    "Green Sun's Twilight": {"2e751c": body(
        {"reveal": top({"plus": ["x", 1]})}, {"pick": {"from": "last", "up_to": True, "count": 2, "limit": {"each_of": [CREATURE, LAND]}}},
        if_({"at_least": ["x", 5]}, may({"put_onto_battlefield": {"what": "picked"}}, otherwise=[{"return_to_hand": "picked"}]),
            other=[{"return_to_hand": "picked"}]), {"put_on_library": {"what": "rest", "bottom": True, "random": True}})},
    "Havengul Lich": {"cad093": [activated(
        [{"mana": "{1}"}], {"may_play": {"what": FIRST, "only_cast": True}},
        {"later": {"when": {"casts_spell": {"who": "you", "what": {"is": FIRST}}}, "until": "end_of_turn", "do": [
            modify("this", {"add_abilities_of": {"of": "that", "only": "activated"}})]}},
        targets=[target({"card_in": {"zone": "graveyard", "filter": CREATURE}})])]},
    "Vihaan, Goldwaker": {"2d5362": [when(COMBAT, may(modify(
        {"each": every({"subtype": "Treasure"}, YOURS)}, {"set_pt": [3, 3]}, {"add_type": "artifact"}, {"add_type": "creature"},
        {"add_subtype": "Construct"}, {"add_subtype": "Assassin"})))]},
    "Mighty Servant of Leuk-o": {"d67cf5": [when(
        {"does": {"what": "this", "word": "crewed"}}, modify("this", {"add_ability": when(HITS_PLAYER, {"draw": {"count": 2}})}), nth=1,
        **{"if": {"all": equal({"count_sel": {"objects_of": {"does": {"what": CREATURE, "word": "crews", "to": "this"}}}}, 2)}})]},
    "Trickbind": {"913bc8": body(
        {"counter": FIRST}, modify({"among": {"those": "last", "what": {"in_zone": "battlefield"}}}, {"rule": "cant_activate"}),
        targets=[target({"ability": "any"})])},
    "Kinetic Ooze": {"5b508c": [when(
        {"enters": "this"}, {"destroy": FIRST}, if_({"at_least": ["x", 5]}, {"draw": {}}),
        if_({"at_least": ["x", 10]}, {"double_counters": {"on": SECOND, "kind": "+1/+1"}}), targets=[
            permanent({"any_of": [ARTIFACT, ENCHANTMENT]}, {"mana_value_at_most": "x"}, min=0), permanent(CREATURE, "other", min=0, max=99)])]},
    "Kindred Charge": {"5bef0b": body(
        {"choose": {"what": "creature_type"}}, for_each(
            {"each": every(CREATURE, YOURS, {"chosen": "creature_type"})}, {"create_copy": {"of": "that"}},
            modify("last", {"add_keyword": "haste"}, until="forever"),
            {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"exile": "last"}]}}))},
    "The Master of Lake-town": {"e5703a": [when({"dies": "this"}, {"draw": {"count": {"count_sel": players(
        {"at_least": [{"count_sel": cards("graveyard", who="whom")}, 7]})}}})]},
    "River Song's Diary": {
        "4a8700": [when({"casts_spell": {"who": "any", "what": every(INSTANT_OR_SORCERY, {"cast_from": ["hand"]})}}, {"exile_after": "that"})],
        "90e44e": [when(UPKEEP, {"pick": {"from": WITH_THIS, "random": True}}, {"cast": {"what": "picked"}},
                        **{"if": {"at_least": [{"count_sel": WITH_THIS}, 4]}})]},
    "Fiery Gambit": {"be9747": body(
        for_each("you", {"repeat": {"times": 1, "do": [{"flip_coins": {
            "count": 1, "win": [{"note": "won"}, {"add_up": 1}, may("again")], "lose": [{"note": "lost"}]}}]}}),
        if_({"not": {"chose": "lost"}}, {"damage": {"amount": 3, "to": FIRST}},
            if_({"at_least": [{"added_up": "you"}, 2]}, {"damage": {"amount": 6, "to": "each_opponent"}}),
            if_({"at_least": [{"added_up": "you"}, 3]}, {"draw": {"count": 9}}, {"untap": {"each": every(LAND, YOURS)}})),
        targets=[permanent(CREATURE)])},
    "Valki, God of Lies": {
        "244238": [when({"enters": "this"}, {"reveal": cards("hand", who="each_opponent")}, for_each(
            "each_opponent", {"pick": {"from": cards("hand", CREATURE, who="that_player")}}, {"exile_until_leaves": "picked"}))],
        "729b42": [activated([{"mana": "{X}"}], {"pick": {"from": cards("exile", every("exiled_with_this", CREATURE, MANA_VALUE_X), who="each_player")}},
                             {"become_copy": {"what": "this", "of": "picked", "until": "forever"}})]},
    "Tibalt, Cosmic Impostor": {"6c393e": [{"as_enters": [rules(
        {"may_play": {"from": "exile", "what": "exiled_with_this", "anyones": True, "any_mana": "color"}}, until="forever")]}]},
    "Moritte of the Frost": {"711bec": [{"enters_as_copy": {
        "of": YOURS, "except": [{"add_supertype": "legendary"}, {"add_supertype": "snow"}],
        "if_it": [[CREATURE, [{"add_keyword": "changeling"}]]], "with": [{"counters": [["+1/+1", 2]], "if": {"matches": ["this", CREATURE]}}]}}]},
    "Herigast, Erupting Nullkite": {
        "1b5057": [when({"casts_spell": {"what": "this"}}, may({"exile": cards("hand")}, {"draw": {"count": 3}}), **{"from": "stack"})],
        "23573e": [rules({"spells_gain": {"what": CREATURE, "gives": [{"add_keyword": {"emerge": [{"its_mana": {}}]}}]}})]},
    "Crabomination": {"f811c1": [when(
        {"enters": "this"}, {"pick": {"from": top(who=FIRST), "all": True}}, {"pick": {"from": cards("graveyard", who=FIRST), "random": True, "more": True}},
        {"pick": {"from": cards("hand", who=FIRST), "random": True, "more": True}}, {"exile": "last"}, {"cast": {"what": "last", "count": 1}}, targets=[target({"player": "opponent"})])]},
    "Zariel, Archduke of Avernus": {"6c4469": [activated([{"loyalty": -6}], {"emblem": {"abilities": [when(
        {"step_begins": {"step": "end_combat"}}, {"untap": FIRST}, {"extra_phases": ["combat"]}, nth=1, targets=[permanent(CREATURE, YOURS)])]}})]},
    "Hofri Ghostforge": {"380ce0": [when(
        {"dies": every(OTHER_CREATURE, {"not": "token"}, YOURS)}, {"exile": "that"}, {"if": {"is": "done", "then": [
            {"pick": {"from": "last", "all": True}}, {"create_copy": {"of": "that", "except": [{"add_subtype": "Spirit"}, {"add_ability": when(
                {"leaves": "this"}, {"put_into_graveyard": WITH_THIS})}]}},
            {"exiled_with": {"what": "picked", "with": "last"}}]}})]},
    "Jace, Mirror Mage": {
        "ae2067": [when({"enters": "this"}, {"create_copy": {"of": "this", "except": [{"remove_supertype": "legendary"}, {"starting_loyalty": 1}]}},
                        **{"if": "kicked"})],
        "4dbc80": [activated([{"loyalty": 0}], {"draw": {}}, {"reveal": "drawn"}, {"remove_counters": {
            "from": "this", "kind": "loyalty", "count": {"mana_value_of": "last"}}})]},
    "Ochre Jelly": {"ec952e": [when(
        {"dies": "this"}, {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"create_copy": {
            "of": "this", "counters": [["+1/+1", {"half": {"of": {"counters_on": {"on": "this", "kind": "+1/+1"}}}}]]}}]}},
        **{"if": {"at_least": [{"counters_on": {"on": "this", "kind": "+1/+1"}}, 2]}})]},
    "Firkraag, Cunning Instigator": {
        "10483f": [when(attacks_player(every(DRAGON, YOURS), "opponent"), modify(FIRST, {"combat": "goaded"}, until="your_next_turn"),
                        targets=[permanent(CREATURE, {"controlled_by": "that_player"})], one_or_more=True)],
        "af9d49": [when({"deals_damage": {"source": every(CREATURE, "had_to_attack"), "to": "opponent", "combat_only": True}},
                        counters("this"), {"draw": {}})]},
    "Celes, Rune Knight": {"2874a3": [when(
        {"enters": every(OTHER_CREATURE, CAME_FROM_GRAVEYARD)}, counters({"each": every(CREATURE, YOURS)}), one_or_more=True)]},
    "Teferi, Who Slows the Sunset": {
        "dc8853": [activated(
            [{"loyalty": 1}], {"untap": {"among": {"those": {"together": [FIRST, SECOND, {"target": 2}]}, "what": YOURS}}},
            {"tap": {"among": {"those": {"together": [FIRST, SECOND, {"target": 2}]}, "what": {"not": YOURS}}}},
            {"gain_life": {"amount": 2}},
            targets=[permanent(ARTIFACT, min=0), permanent(CREATURE, min=0), permanent(LAND, min=0)])],
        "76a8b6": [activated([{"loyalty": -7}], {"emblem": {
            "text": "Your permanents also untap in the untap steps of your opponents. At the draw step of each opponent, draw a card.",
            "abilities": [{"untaps_each_turn": YOURS}, when({"step_begins": {"step": "draw", "whose": "opponent"}}, {"draw": {}})]}})]},
    "Call the Spirit Dragons": {"090536": [when(
        UPKEEP, {"unmark": {"what": {"each": "any"}, "word": "got a counter"}},
        *(e for c in "WUBRG" for e in dragon_of(c)),
        if_({"at_least": [{"count": GOT_ONE}, 5]}, "win_game"))]},
    "Froghemoth": {"42c14a": [when(
        HITS_PLAYER, {"exile": FIRST}, counters("this", count=those(CREATURE)), {"gain_life": {"amount": those({"not": CREATURE})}},
        targets=[target({"card_in": {"zone": "graveyard", "filter": {"owned_by": "that_player"}}}, min=0, max="that_much")])]},
    "Flameshape": {"fdd808": body(
        {"exile_face_down": {"what": top(2), "seen_by": "you"}},
        {"may_play": {"what": "last", "until": "forever", "if": controls("Wizard")}})},
    "Mikey & Leo, Chaos & Order": {"44eec4": [when(
        {"gets_counters": {"what": every(CREATURE, YOURS), "by": "you"}}, {"draw": {}}, once_per_turn=True)]},
    "Grindstone": {"9f8dfb": [activated(
        [{"mana": "{3}"}, "tap"], {"repeat": {"do": [
            {"mill": {"who": FIRST, "count": 2}}, if_({"at_least": [{"alike": {"of": "moved", "what": "color"}}, 2]}, "again")]}},
        targets=[target({"player": "any"})])]},
    "Espers to Magicite": {"169365": body(
        {"exile": cards("graveyard", who="each_opponent")},
        {"when_you_do": body(
            {"create_copy": {"of": FIRST, "except": [{"set_types": ["artifact"]}]}},
            targets=[target({"card_in": {"zone": "exile", "filter": every(CREATURE, {"is": "last"})}}, min=0)])})},
    "Ajani Resolute": {"44a011": [when({"gains_life": "you"}, counters("this", "loyalty"))]},
    "Blightwing Bandit": {"90e4d4": [when(
        {"casts_spell": {"who": "you"}},
        {"exile_face_down": {"what": top(1, who={"players_who": ["each_opponent", {"turn_of": "whom"}]}), "seen_by": "you"}},
        {"may_play": {"what": "last", "until": "forever", "any_mana": "type"}},
        nth=1, **{"while": {"turn_of": "each_opponent"}})]},
    "Chaos Defiler": {"cbcc57": [when(
        {"any_of": [{"enters": "this"}, {"dies": "this"}]},
        {"pick": {"from": {"each": every(NOT_LAND, THEIRS)}, "count": {"count_sel": "each_opponent"}, "limit": {"different": "controller"}}},
        {"pick": {"from": "last", "what": {"not": {"keyword": "indestructible"}}, "random": True}}, {"destroy": "picked"})]},
    "Asmodeus the Archfiend": {"c4ae4e": [activated(
        [{"mana": "{B}"}], {"return_to_hand": WITH_THIS}, {"lose_life": {"amount": {"count_sel": "moved"}}})]},
    "Osteomancer Adept": {"f471b1": [activated(["tap"], {"rules_for": {"rules": [{"may_play": {
        "from": "graveyard", "what": every(CREATURE, NOT_LAND),
        "plus": [{"one_of": [[{"exile": {"count": 3}}], [{"sacrifice": {"what": {"subtype": "Food"}}}]]}, {"named": "forages"}],
        "gives": [{"enters_with": {"counters": [["finality", 1]]}}]}}]}})]},
    "Valkmira, Protector's Shield": {"a61b71": [when(
        {"becomes_target": {"what": every("other", YOURS), "by": "opponent", "player": "you"}},
        {"counter_unless_pays": {"what": "that", "cost": "{1}"}})]},
    "Echoing Return": {"65ddf8": body(
        {"return_to_hand": {"together": [FIRST, {"except": [cards("graveyard", {"shares": {"what": "name", "with": FIRST}}), FIRST]}]}},
        targets=[grave(CREATURE)])},
    "Inferno of the Star Mounts": {"be08a9": [activated(
        [{"mana": "{R}"}], modify("this", {"add_pt": [1, 0]}),
        if_({"all": equal({"power_of": "this"}, 20)}, {"when_you_do": body({"damage": {"amount": 20, "to": FIRST}}, targets=[target("any_target")])}))]},
    "Reyhan, Last of the Abzan": {"36be4a": [when(
        {"any_of": [{"dies": every(CREATURE, YOURS)}, {"moves": {"what": every(CREATURE, YOURS), "from": "battlefield", "to": "command"}}]},
        may(counters(FIRST, count={"counters_on": {"on": "that", "kind": "+1/+1"}})),
        targets=[permanent(CREATURE)], **{"if": {"at_least": [{"counters_on": {"on": "that", "kind": "+1/+1"}}, 1]}})]},
    "Sarkhan, Dragon Ascendant": {"7e81c1": [when(
        {"enters": "this"}, pay([{"behold": {"what": DRAGON}}], {"create_token": {"token": "Treasure"}}))]},
    "Knowledge Pool": {"7c63a9": [when(
        {"casts_spell": {"who": "any", "what": {"cast_from": ["hand"]}}}, {"exile": "that"},
        if_("done", {"cast": {"who": "that_player", "what": {"except": [WITH_THIS, "last"]}, "free": True, "count": 1}}))]},
    "Piper Wright, Publick Reporter": {"4bc320": [when(HITS_PLAYER, {"repeat": {"times": "that_much", "do": [{"action": "investigate"}]}})]},
    "Kaito Shizuki": {"5e4ce4": [when(ENDS, {"phase_out": {"what": "this"}}, **{"if": ENTERED_THIS_TURN})]},
    "Long River Lurker": {"1abe6d": [when(
        {"enters": "this"}, modify(FIRST, {"rule": "cant_be_blocked"}),
        {"later": {"when": {"deals_damage": {"source": {"is": FIRST}, "to": "anything", "combat_only": True}}, "until": "end_of_turn",
                   "every": True, "do": [may({"exile": FIRST}, {"put_onto_battlefield": {"what": "last"}})]}},
        targets=[permanent(CREATURE, YOURS)])]},
    "Calamity, Galloping Inferno": {"9a4a3a": [when(
        {"attacks": "this"}, {"repeat": {"times": 2, "do": [
            {"pick": {"from": {"each": every(CREATURE, {"not": {"supertype": "legendary"}},
                                             {"this_turn": {"does": {"what": "any", "word": "saddles", "to": "this"}}})}}},
            {"create_copy": {"of": "picked", "tapped": True, "attacking": True}},
            {"later": {"when": NEXT_END, "do": [{"sacrifice_objects": "last"}]}}]}},
        **{"while": {"matches": ["this", {"marked": "saddled"}]}})]},
    "Thunderous Velocipede": {"579b34": [
        {"static": {"affects": every({"any_of": [{"subtype": "Vehicle"}, CREATURE]}, YOURS, "other", size), "gives": [
            {"enters_with": {"counters": [["+1/+1", n]]}}]}}
        for n, size in ((1, {"mana_value_at_most": 4}), (3, {"mana_value_at_least": 5}))]},
    "Chandra, Dressed to Kill": {"7a74d1": [activated(
        [{"loyalty": -7}], {"exile": top(5)}, {"may_play": {"what": "last", "only_cast": True, "spell": {"color": "R"}}},
        {"emblem": {"text": "Whenever you cast a red spell, this deals damage to any target, as much as the mana that was spent on the spell.",
                    "abilities": [when({"casts_spell": {"who": "you", "what": {"color": "R"}}},
                                       {"damage": {"amount": SPENT_ON_IT, "to": FIRST}}, targets=[target("any_target")])]}})]},
    "Disorienting Choice": {"3ac732": body(
        for_each(FIRST, {"may": {"who": {"controller_of": "that"}, "do": [{"exile": "that"}]}}),
        if_({"at_least": [those("on_battlefield", FIRST), 1]},
            {"search": {"what": LAND, "to": "battlefield", "tapped": True, "count": those("on_battlefield", FIRST)}}),
        targets=[permanent({"any_of": [ARTIFACT, ENCHANTMENT]}, THEIRS, min=0, max={"count_sel": "each_opponent"}, limit={"different": "controller"})])},
    "Momo, Friendly Flier": {"daf159": [{"change_cost": {
        "spells": every(CREATURE, {"first_each_turn": every(CREATURE, {"not": {"subtype": "Lemur"}}, {"keyword": "flying"})},
                        {"not": {"subtype": "Lemur"}}, {"keyword": "flying"}), "by": -1, "if": "your_turn"}}]},
    "Yusri, Fortune's Flame": {"c355b7": [when(
        {"attacks": "this"}, {"choose": {"what": {"number": [1, 5]}}},
        {"flip_coins": {"count": "chosen_number", "win": [{"draw": {}}], "lose": [{"damage": {"amount": 2, "to": "you"}}]}},
        if_({"at_least": ["rolled", 5]}, {"rules_for": {"rules": [{"may_play": {"from": "hand", "what": NOT_LAND, "free": True}}]}}))]},
    "Jolted Awake": {"ade337": body(
        {"get_counters": {"kind": "energy", "count": 2}},
        if_({"at_least": [{"count_sel": FIRST}, 1]}, pay(
            [{"pay_counters": {"kind": "energy", "count": {"mana_value_of": FIRST}}}], {"put_onto_battlefield": {"what": FIRST}})),
        targets=[grave({"any_of": [ARTIFACT, CREATURE]}, min=0)])},
    "Sudden Substitution": {"0f518a": body(
        {"exchange_control": [FIRST, SECOND]}, as_({"controller_of": FIRST}, {"new_targets": FIRST}),
        targets=[target({"spell": {"not": CREATURE}}), permanent(CREATURE)])},
    "The Peregrine Dynamo": {"78bc31": [activated(
        [{"mana": "{1}"}, "tap"], {"copy_spell": {"what": FIRST}},
        targets=[target({"ability": every({"supertype": "legendary"}, {"not": "commander"}, "other", YOURS)})])]},
    "Chandra, Chill of Compliance": {"320356": [activated(
        [{"loyalty": 1}], {"surveil": 1}, {"return_to_hand": {"among": {"those": "last", "what": {"not": {"any_of": [CREATURE, LAND]}}}}})]},
    "Tranquil Frillback": {"07ca3f": [when(
        {"enters": "this"}, pay([{"mana_x_times": "{G}"}, "nonzero_x", {"x_at_most": 3}], {"when_you_do": {
            "choose": "x", "at_least": 0, "modes": [
                {"effects": [{"destroy": FIRST}], "targets": [permanent({"any_of": [ARTIFACT, ENCHANTMENT]})]},
                {"effects": [{"exile": cards("graveyard", who=FIRST)}], "targets": [target({"player": "any"})]},
                {"effects": [{"gain_life": {"amount": 4}}]}]}}))]},
    "Vault 12: The Necropolis": {"3e0219": [when({"chapter": [2]}, {"create_token": {
        "token": "2/2 black Zombie Mutant creature token", "count": {"player_counters": {"of": "each_player", "kind": "rad"}}}})]},
    "Cloud, Planet's Champion": {"76aedb": [while_(
        "this", {"all": ["your_turn", {"matches": ["this", {"has_attached": {"subtype": "Equipment"}}]}]},
        {"add_keyword": "double_strike"}, {"add_keyword": "indestructible"})],
        "40bf8c": [{"change_cost": {"abilities": "any", "called": "equip", "targets": "this", "by": -2}}]},
    "Rocco, Street Chef": {"9618c8": [when(
        ENDS, {"exile": top(1, who="each_player")},
        for_each("each_player", {"may_play": {"who": "that_player", "until": "your_next_end_step",
                                              "what": {"among": {"those": "last", "what": {"owned_by": "that_player"}}}}}))]},
    "Summon: Choco/Mog": {"6ab99e": [when({"chapter": [1, 2, 3, 4]}, modify({"each": OTHER_CREATURE}, {"add_pt": [1, 0]}))]},
    "Fallaji Wayfarer": {"e6ecfa": [{"static": {"affects": "this", "gives": [{"set_colors": ["W", "U", "B", "R", "G"]}]}}]},
    "Yuna's Decision": {"0232d1": {"modes": [
        {"effects": [{"sacrifice": {"what": CREATURE}}, if_(
            "done", {"draw": {}}, {"pick": {"from": cards("hand"), "count": 2, "up_to": True, "limit": {"each_of": [CREATURE, LAND]}}},
            {"put_onto_battlefield": {"what": "picked"}})]},
        {"effects": [{"return_to_hand": FIRST}], "targets": [grave(PERMANENT_CARD, max=2)]}]}},
    "Ramses, Assassin Lord": {"76e2b6": [when({"loses_game": "any"}, "win_game", **{"if": {"at_least": [
        {"happened_to": {"what": {"attacks_player": {"what": every({"subtype": "Assassin"}, YOURS), "whom": "any"}}, "who": "that_player"}}, 1]}})]},
    "Self-Destruct": {"20ef72": body(
        {"damage": {"amount": {"power_of": FIRST}, "from": FIRST, "to": {"together": [SECOND, FIRST]}}},
        targets=[permanent(CREATURE, YOURS), target("any_target", another=True)])},
    "Altar of the Pantheon": {"463e5e": [activated(["tap"], ANY_COLOR, if_(
        have({"any_of": [{"subtype": "God"}, {"subtype": "Demigod"}, every(ENCHANTMENT, {"supertype": "legendary"})]}), {"gain_life": {"amount": 1}}))]},
    "Sidisi, Regent of the Mire": {"4b0221": [activated(
        ["tap", {"sacrifice": {"what": every(CREATURE, "other", MANA_VALUE_X)}},
         {"x_is_one_of": {"among": {"each": OTHER_CREATURE}, "value": {"mana_value_of": "whom"}}}],
        {"put_onto_battlefield": {"what": FIRST}}, sorcery_speed=True,
        targets=[grave(CREATURE, {"mana_value_at_least": {"plus": ["x", 1]}}, {"mana_value_at_most": {"plus": ["x", 1]}})])]},
    "Shadow the Hedgehog": {"96df40": [{"static": {"in": ["stack"], "affects": every(
        YOURS, {"where": {"at_least": [{"spent_of": {"what": "artifact", "on": "whom"}}, 1]}}), "gives": [{"add_keyword": "split_second"}]}}]},
    "Make an Example": {"268ea6": body(
        for_each("each_opponent",
                 {"pick": {"who": "that_player", "from": {"each": every(CREATURE, {"controlled_by": "that_player"})}, "any_number": True}},
                 {"choose_pile": {}}, modify("last", {"mark": "an example"})),
        {"controller_sacrifices": {"each": {"marked": "an example"}}})},
    "Omo, Queen of Vesuva": {"320aaa": [when(
        {"any_of": [{"enters": "this"}, {"attacks": "this"}]}, counters(BOTH, "everything"),
        targets=[permanent(LAND, min=0), permanent(CREATURE, min=0)])]},
    "Faerie Artisans": {"fb8160": [when(
        {"enters": every(CREATURE, {"not": "token"}, THEIRS)}, {"create_copy": {"of": "that", "except": [{"add_type": "artifact"}]}},
        {"note_objects": "last"}, {"exile": {"each": every("noted", "token", {"not": {"is": "last"}})}})]},
    "Zenos yae Galvus": {
        "94cbfd": [when(
            {"enters": "this"}, {"pick": {"from": {"each": every(CREATURE, THEIRS)}}}, {"note_objects": "picked"},
            modify({"each": every(CREATURE, "other", {"not": {"is": "picked"}})}, {"add_pt": [-2, -2]}))],
        "79b4e7": [when({"leaves": "noted"}, {"transform": "this"})]},
    "Shinryu, Transcendent Rival": {"111eba": [when(
        {"loses_game": "any"}, "win_game", **{"while": {"are_among": ["that_player", "chosen_player"]}})]},
    "Prishe's Wanderings": {"e9ee6f": body(
        {"pick": {"from": cards("library"), "what": {"any_of": [BASIC_LAND, {"subtype": "Town"}]}, "search": True}},
        {"put_onto_battlefield": {"what": "last", "tapped": True}}, {"shuffle": "searched"},
        if_({"at_least": [{"count_sel": "searched"}, 1]}, {"when_you_do": body(counters(FIRST), targets=[permanent(CREATURE, YOURS)])}))},
    "Secret Arcade": {"bb3e02": [
        {"static": {"affects": every(NOT_LAND, YOURS), "gives": [{"add_type": "enchantment"}]}},
        {"static": {"in": ["stack"], "affects": every(PERMANENT_CARD, YOURS), "gives": [{"add_type": "enchantment"}]}}]},
    "The Golden Throne": {
        "96ae6b": [rules({"instead_of_losing": {"do": [{"exile": "this"}, {"set_life": {"who": "you", "to": 1}}]}})],
        "61872f": [activated(["tap", {"sacrifice": {"what": CREATURE}}], {"add_mana": {**ANY_COLOR["add_mana"], "times": 3, "mixed": True}})]},
    "Nahiri's Lithoforming": {"495cab": body(
        {"sacrifice": {"what": LAND, "count": "x"}}, {"draw": {"count": {"count_sel": "moved"}}},
        {"repeat": {"times": "x", "do": [{"rules_for": {"rules": [{"extra_lands": 1}]}}]}},
        modify({"each": every(LAND, YOURS)}, {"enters_with": {"tapped": True}}))},
    "Fatespinner": {"6e5df5": [when(
        {"step_begins": {"step": "upkeep", "whose": "opponent"}},
        {"choose": {"who": "that_player", "what": {"word": ["draw step", "main phase", "combat phase"]}}},
        *(if_({"chose": w}, {"rules_for": {"who": "that_player", "rules": [{"skip_step": s} for s in steps]}}) for w, steps in (
            ("draw step", ["draw"]), ("main phase", ["precombat_main", "postcombat_main"]), ("combat phase", ["begin_combat"]))))]},
    "Aminatou, the Fateshifter": {"e08302": [activated(
        [{"loyalty": -6}], {"choose": {"what": {"word": ["left", "right"]}}},
        *(if_({"chose": way}, for_each(
            "each_player",
            {"pick": {"who": "you", "from": {"each": every(NOT_LAND, "other", {"not": {"marked": "went around"}},
                                                           {"controlled_by": {way + "_of": "that_player"}})}, "all": True}},
            modify("picked", {"mark": "went around"}), {"give_control": {"what": "picked", "to": "that_player"}})) for way in ("left", "right")),
        {"unmark": {"what": {"each": "any"}, "word": "went around"}})]},
    "Invoke Calamity": {"1be1b7": body(
        *calamity(6), if_(FOUND, *calamity({"plus": [6, {"times": [-1, {"mana_value_of": "last"}]}]})), {"exile": "this"})},
    "Clockspinning": {"d2acea": body(
        {"choose": {"what": {"word": ["remove", "put"]}}}, if_(
            {"chose": "remove"}, {"choose": {"what": {"counter_kind": FIRST}}}, {"remove_counters": {"from": FIRST, "kind": "chosen"}},
            other=[{"choose": {"what": {"counter_kind": FIRST}}}, counters(FIRST, "chosen")]),
        targets=[target({"any_of": [{"permanent": "any"}, {"card_in": {"zone": "exile", "filter": every(
            {"has_counter": "time"}, {"has_keyword": "suspend"})}}]})])},
    "Tavern Brawler": {"69277d": [{"static": {"affects": every(CREATURE, "commander", {"owner": "you"}), "gives": [{"add_ability": when(
        UPKEEP, {"exile": top()}, modify("this", {"add_pt": [{"mana_value_of": "last"}, 0]}), {"may_play": {"what": "last"}})}]}}]},
    "Kitesail Larcenist": {"2f129a": [when(
        {"enters": "this"}, modify(
            FIRST, "lose_all_abilities", {"set_types": ["artifact"]}, {"set_subtypes": ["Treasure"]},
            {"add_ability": activated(["tap", "sacrifice_this"], ANY_COLOR)}, until={"while_this": "on_battlefield"}),
        targets=[permanent({"any_of": [ARTIFACT, CREATURE]}, "other", min=0, max={"count_sel": "each_player"}, limit={"different": "controller"})])]},
    "Swashbuckler Extraordinaire": {"62a567": [when(
        {"attack_with": {}}, pay([{"sacrifice": {"what": {"subtype": "Treasure"}, "count": "x"}}, "nonzero_x"], {"when_you_do": body(
            modify(FIRST, {"add_keyword": "double_strike"}), targets=[permanent(CREATURE, min=0, max="x")])}))]},
    "Sokrates, Athenian Teacher": {"cbcacb": [activated(["tap"], modify(FIRST, {"add_ability": {"change_damage": {
        "from": "this", "to": "player", "combat": True, "prevent": "that_much", "anyway": True,
        "then": [{"draw": {"who": {"together": ["you", "damaged"]}, "count": {"half": {"of": "that_much"}}}}]}}}),
        targets=[permanent(CREATURE)])]},
    "Calamity of the Titans": {"4c69b8": body(
        {"exile": {"each": every(CREATURE_OR_WALKER, {"mana_value_at_most": minus({"mana_value_of": "paid"}, 1)})}})},
    "Sin, Unending Cataclysm": {"0b1848": [{"as_enters": [
        {"pick": {"from": {"each": {"any_of": [ARTIFACT, CREATURE, ENCHANTMENT]}}, "any_number": True}},
        {"remove_all_counters": {"from": "picked"}}, {"enter": {"counters": [["+1/+1", {"times": [2, "counters_removed"]}]]}}]}]},
    "Taigam, Master Opportunist": {"5fba07": [when(
        {"casts_spell": {"who": "you"}}, {"copy_spell": {"what": "that", "new_targets": False}}, {"exile": "that"},
        counters("last", "time", 4), {"action": {"suspend": "last"}}, nth=2)]},
    "Mechtitan Core": {"57833c": [activated(
        [{"mana": "{5}"}, "exile_this", {"exile": {"what": every("other", {"any_of": [every(ARTIFACT, CREATURE), {"subtype": "Vehicle"}]}),
                                                   "from": "battlefield", "count": 4}}],
        {"create_token": {"token": "Mechtitan, a legendary 10/10 Construct artifact creature token with flying, vigilance, trample, "
                          "lifelink, and haste that's all colors"}},
        {"later": {"when": {"leaves": {"is": "last"}}, "do": [{"put_onto_battlefield": {"what": {"except": [WITH_THIS, "this"]}, "tapped": True}}]}})]},
    "Strixhaven Stadium": {
        "588f36": [activated(["tap"], {"add_mana": {"mana": ["{C}"]}}, counters("this", "point"))],
        "d82f26": [when({"deals_damage": {"source": CREATURE, "to": "you", "combat_only": True}},
                        {"remove_counters": {"from": "this", "kind": "point", "count": 1}})],
        "696639": [when(
            {"deals_damage": {"source": every(CREATURE, YOURS), "to": "opponent", "combat_only": True}}, counters("this", "point"),
            if_({"at_least": [{"counters_on": {"on": "this", "kind": "point"}}, 10]},
                {"remove_all_counters": {"from": "this", "kind": "point"}}, {"lose_game": "that_player"}))]},
    "Deadly Brew": {"d474b2": body(
        {"sacrifice": {"who": "each_player", "what": CREATURE_OR_WALKER}},
        if_({"at_least": [those(YOURS), 1]},
            {"pick": {"from": cards("graveyard", every(PERMANENT_CARD, {"not": every({"is": "last"}, {"this_turn": {
                "moves": {"what": YOURS, "from": "battlefield", "to": "graveyard"}}})})), "up_to": True}},
            {"return_to_hand": "picked"}))},
    "Olórin's Searing Light": {
        "7d9c6a": body({"pick": {"who": "each_opponent", "from": {"each": every(CREATURE, {"controlled_by": "that_player"})}, "what": {
            "power_at_least": {"greatest": {"of": {"each": every(CREATURE, {"controlled_by": "that_player"})}, "what": "power"}}}}}, {"exile": "picked"}),
        "06a187": body(if_(
            {"at_least": [{"count_sel": cards("graveyard", INSTANT_OR_SORCERY)}, 2]},
            {"damage": {"amount": {"power_of": {"among": {"those": "moved", "what": {"controlled_by": "whom"}}}}, "to": "each_opponent"}}))},
    "Sothera, the Supervoid": {
        "54cc37": [when({"dies": every(CREATURE, YOURS)}, {"pick": {
            "who": "each_opponent", "from": {"each": every(CREATURE, {"controlled_by": "that_player"})}}}, {"exile": "picked"})],
        "66e211": [when(
            ENDS, {"sacrifice_objects": "this"}, {"pick": {"from": WITH_THIS, "what": CREATURE}},
            {"put_onto_battlefield": {"what": "picked", "yours": True, "counters": [["+1/+1", 2]]}},
            **{"if": {"any_player": ["each_player", {"not": {"at_least": [{"count": every(CREATURE, {"controlled_by": "that_player"})}, 1]}}]}})]},
    "Glacierwood Siege": {"f417fe": [
        {"as_enters": [{"choose": {"what": {"word": ["Temur", "Sultai"]}}}]},
        when({"casts_spell": {"what": INSTANT_OR_SORCERY}}, {"mill": {"who": FIRST, "count": 4}}, targets=[target({"player": "any"})],
             **{"if": {"chose": "Temur"}}),
        rules({"may_play": {"from": "graveyard", "what": LAND}}, **{"if": {"chose": "Sultai"}})]},
    "Monastery Siege": {"e03d52": [
        {"as_enters": [{"choose": {"what": {"word": ["Khans", "Dragons"]}}}]},
        when({"step_begins": {"step": "draw"}}, {"draw": {}}, {"discard": {}}, **{"if": {"chose": "Khans"}}),
        {"change_cost": {"spells": "any", "targets": YOURS, "targets_player": "you", "who": "opponent", "by": 2,
                         "if": {"chose": "Dragons"}}}]},
    "V.A.T.S.": {"57da04": body({"destroy": FIRST}, targets=[permanent(CREATURE, min=0, max=99, limit={"same": "toughness"})])},
    "Displaced Dinosaurs": {"28e0cf": [{"static": {"affects": every(HISTORIC, YOURS), "gives": [{"enters_with": {"gives": [
        {"add_type": "creature"}, {"add_subtype": "Dinosaur"}, {"set_pt": [7, 7]}]}}]}}]},
    "Aang, at the Crossroads": {"9c386f": [when(
        {"leaves": OTHER_CREATURE}, {"later": {"when": {"step_begins": {"step": "upkeep", "whose": "any"}}, "do": [{"transform": "this"}]}})]},
    "Rose, Cutthroat Raider": {"8cef16": [when(
        {"step_begins": {"step": "end_combat"}},
        {"create_token": {"token": "Junk", "count": {"count_sel": {"players_who": ["each_opponent", {"at_least": [
            {"happened_to": {"what": {"attacks_player": {"what": every(CREATURE, YOURS), "whom": "any"}}, "who": "whom"}}, 1]}]}}}},
        **{"if": did({"attack_with": {}})})]},
    "Stolen Strategy": {"b0ca30": [when(
        UPKEEP, {"exile": top(1, who="each_opponent")}, {"may_play": {"what": "last", "only_cast": True, "any_mana": "color"}})]},
    "Everything Comes to Dust": {"fea9b4": body({"exile": {"each": {"any_of": [
        every(CREATURE, {"not": {"shares": {"what": "creature_type", "with": "convoked"}}}), ARTIFACT, ENCHANTMENT]}}})},
    "Damping Sphere": {"4f929e": [{"change_cost": {"spells": "any", "who": "any", "by": {"tally": {"who": "that_player", "of": "spells_cast"}}}}]},
    "Possibility Storm": {"a12b24": [when(
        {"casts_spell": {"who": "any", "what": {"cast_from": ["hand"]}}}, {"exile": "that"},
        {"dig_until": {"who": "that_player", "until": {"shares": {"what": "card_type", "with": "that"}}, "exile": True}},
        {"cast": {"who": "that_player", "what": "last"}}, {"put_on_library": {"what": WITH_THIS, "bottom": True, "random": True}})]},
    "Shadow of Mortality": {"d70564": [{"change_cost": {
        "spells": "this", "by": {"plus": [{"life_of": "you"}, {"times": [-1, "starting_life"]}]},
        "if": {"at_least": [minus("starting_life", 1), {"life_of": "you"}]}}}]},
    "Cloud's Limit Break": {"1a5760": {"modes": [
        {"cost": "{0}", "effects": [{"destroy": FIRST}], "targets": [permanent(CREATURE, "tapped")]},
        {"cost": "{1}", "effects": [{"destroy": FIRST}], "targets": [permanent(CREATURE, "tapped", min=0, max=99, limit={"different": "controller"})]},
        {"cost": "{3}{W}", "effects": [{"destroy": {"each": every(CREATURE, "tapped")}}]}]}},
    "The Unbeatable Squirrel Girl": {
        "08bfbb": [when({"any_of": [{"enters": "this"}, {"attacks": "this"}]}, {"create_token": {"token": "1/1 green Squirrel creature token"}})],
        "6a8129": [activated([{"mana": "{1}{G}{G}{G}"}], {"create_token": {
            "token": "1/1 green Squirrel creature token", "count": {"count": every({"subtype": "Squirrel"}, YOURS)}}})]},
    "Bringer of the Last Gift": {"9b0dd9": [when(
        {"enters": "this"}, {"pick": {"from": cards("graveyard", CREATURE, who="each_player"), "all": True}},
        {"controller_sacrifices": {"each": every(CREATURE, "other")}}, {"put_onto_battlefield": {"what": "picked"}}, **{"if": "was_cast"})]},
    "Tempt with Mayhem": {"0d4c80": body(
        {"may": {"who": "each_opponent", "do": [{"copy_spell": {"who": "that_player", "what": FIRST}}]}},
        {"copy_spell": {"what": FIRST, "count": {"plus": [1, {"count_sel": "agreed"}]}}}, targets=[target({"spell": INSTANT_OR_SORCERY})])},
    "Combat Calligrapher": {
        "bdb8ba": [rules({"cant_be_attacked": {"by": {"subtype": "Inkling"}, "planeswalkers": True}})],
        "670eb5": [when(attacks_player(CREATURE, "opponent"), {"create_token": {
            "token": "2/1 white and black Inkling creature token with flying", "who": ATTACKER, "tapped": True,
            "attacking": {"player": "that_player"}}}, one_or_more=True)]},
    "Trenzalore Clocktower": {
        "31acb4": [activated(["tap"], {"add_mana": {"mana": ["{U}"]}}, counters("this", "time"))],
        "16bd6d": [activated(
            [{"mana": "{1}{U}"}, "tap", {"remove_counters": {"kind": "time", "count": 12}}, "exile_this"],
            {"shuffle_into_library": {"together": [cards("graveyard"), cards("hand")]}}, {"draw": {"count": 7}}, **{"if": controls("Time Lord")})]},
    "Captain Howler, Sea Scourge": {"d315ec": [when(
        {"discards": "you"}, modify(FIRST, {"add_pt": [{"times": [2, "that_much"]}, 0]}),
        {"later": {"when": {"deals_damage": {"source": {"is": FIRST}, "to": "player", "combat_only": True}}, "until": "end_of_turn",
                   "every": True, "do": [{"draw": {}}]}},
        targets=[permanent(CREATURE)], one_or_more=True)]},
    "Shredder, Shadow Master": {"941e85": [when(
        attacks_player("this", "any"),
        for_each({"except": ["each_opponent", "that_player"]}, {"create_copy": {
            "of": "this", "tapped": True, "attacking": {"player": "that_player"}, "except": [{"remove_supertype": "legendary"}]}}),
        {"later": {"when": {"step_begins": {"step": "end_combat", "whose": "any"}}, "do": [{"sacrifice_objects": "last"}]}})]},
    "Esper Origins": {"10dceb": body(
        {"surveil": 2}, {"gain_life": {"amount": 2}},
        if_({"cast_from": "graveyard"}, {"exile": "this"},
            {"put_onto_battlefield": {"what": "last", "transformed": True, "counters": [["finality", 1]]}}))},
    "Kaito, Bane of Nightmares": {
        "f7a167": [while_(
            "this", {"all": ["your_turn", {"matches": ["this", {"has_counter": "loyalty"}]}]},
            {"set_types": ["creature"]}, {"set_creature_types": ["Ninja"]}, {"set_pt": [3, 4]}, {"add_keyword": "hexproof"})],
        "ad64f8": [activated([{"loyalty": 1}], {"emblem": {
            "text": "Your Ninjas get +1/+1.",
            "abilities": [{"static": {"affects": every({"subtype": "Ninja"}, YOURS), "gives": [{"add_pt": [1, 1]}]}}]}})],
        "ccd445": [activated([{"loyalty": 0}], {"surveil": 2}, {"draw": {"count": {"count_sel": {"players_who": [
            "each_opponent", {"at_least": [{"happened_to": {"what": {"loses_life": "any"}, "who": "whom"}}, 1]}]}}}})]},
    "Observed Stasis": {"183ad7": [when(
        {"enters": "this"}, {"remove_from_combat": "host"},
        {"draw": {"count": {"count": every(CREATURE, "tapped", {"controlled_by": {"controller_of": "host"}})}}})]},
    "Toralf, God of Fury": {"98cf9f": [when(
        {"is_dealt_excess": {"what": every(CREATURE_OR_WALKER, THEIRS), "noncombat_only": True}},
        {"damage": {"amount": "that_much", "to": FIRST}},
        targets=[target({"any_of": [{"player": "any"}, {"permanent": every(
            {"any_of": [CREATURE, {"type": "planeswalker"}, {"type": "battle"}]}, {"not": {"is": "that"}})}]})])]},
    "Goldberry, River-Daughter": {
        "72ce70": [activated(["tap"], {"for_each_kind": {"on": FIRST, "do": [if_(
            {"not": {"at_least": [{"counters_on": {"on": "this", "kind": "chosen"}}, 1]}},
            {"move_counters": {"from": FIRST, "to": "this", "kind": "chosen", "count": 1}})]}}, targets=[permanent("other", YOURS)])],
        "9594f8": [activated(
            [{"mana": "{U}"}, "tap"], {"move_counters": {"from": "this", "to": FIRST, "count": 1}},
            if_({"at_least": ["counters_removed", 1]},
                {"move_counters": {"from": "this", "to": FIRST, "count": COUNTERS_HERE, "up_to": True}}, {"draw": {}}),
            targets=[permanent("other", YOURS)])]},
    "Zara, Renegade Recruiter": {"722659": [when(
        {"attacks": "this"}, {"look_at": cards("hand", who={"defending": "this"})},
        {"pick": {"from": "last", "what": CREATURE, "up_to": True}},
        {"put_onto_battlefield": {"what": "picked", "yours": True, "tapped": True, "attacking": {"near": {"defending": "this"}}}},
        {"later": {"when": NEXT_END, "do": [{"return_to_hand": "last"}]}})]},
    "Emrakul, the Exigent Doom": {"f49e11": [activated(
        [{"mana": "{3}"}, "exile_this"],
        modify(FIRST, {"add_ability": activated(["tap"], {"add_mana": {"mana": ["{C}{C}"]}})},
               until={"until": {"casts_spell": {"who": "any", "what": "was_exiled_with_this"}}}),
        {"may_play": {"what": "this", "only_cast": True, "until": "forever"}}, targets=[permanent(LAND)], **{"from": "hand"})]},
    "Cyber Conversion": {"34b530": body(
        {"turn_face_down_as": {"what": FIRST, "looks": [{"add_type": "artifact"}, {"set_creature_types": ["Cyberman"]}]}},
        targets=[permanent(CREATURE)])},
    "Shelob, Child of Ungoliant": {"c64852": [when(
        {"dies": every(CREATURE, "other", {"this_turn": {"deals_damage": {"source": every({"subtype": "Spider"}, YOURS), "to": "creature"}}})},
        {"create_copy": {"of": "that", "except": [
            {"set_types": ["artifact"]}, {"add_subtype": "Food"},
            {"add_ability": activated([{"mana": "{2}"}, "tap", "sacrifice_this"], {"gain_life": {"amount": 3}})}]}})]},
    "Gale, Waterdeep Prodigy": {"45d2b4": [when(
        {"casts_spell": {"what": every(INSTANT_OR_SORCERY, {"cast_from": ["hand"]})}},
        {"cast": {"what": FIRST, "free": False}}, {"exile_after": "last"},
        targets=[grave({"any_of": [every({"type": a}, {"where": {"matches": ["that", {"type": b}]}})
                                   for a, b in (("instant", "sorcery"), ("sorcery", "instant"))]}, min=0)])]},
    "Lightning Runner": {"f42bd1": [when(
        {"attacks": "this"}, {"get_counters": {"kind": "energy", "count": 2}},
        pay([{"pay_counters": {"kind": "energy", "count": 8}}], {"untap": {"each": every(CREATURE, YOURS)}}, {"extra_phases": ["combat"]}))]},
    "Brass Knuckles": {
        "64a39c": [when({"casts_spell": {"what": "this"}}, {"copy_spell": {"what": "this", "new_targets": False}}, **{"from": "stack"})],
        "5b916b": [while_("host", {"at_least": [{"count": every({"subtype": "Equipment"}, {"attached_to": "host"})}, 2]},
                          {"add_keyword": "double_strike"})]},
    "Bigger on the Inside": {"df1bc1": [{"static": {"affects": "host", "gives": [{"add_ability": activated(
        ["tap"], {"add_mana": {"who": FIRST, "mana": ["{W}{W}", "{U}{U}", "{B}{B}", "{R}{R}", "{G}{G}"]}},
        {"rules_for": {"who": FIRST, "rules": [{"spells_gain": {"what": "any", "gives": [{"add_keyword": "cascade"}], "next": True}}]}},
        targets=[target({"player": "any"})])}]}}]},
    "Akroma, Vision of Ixidor": {"105e4b": [when(
        {"step_begins": {"step": "begin_combat", "whose": "any"}},
        for_each({"each": OTHER_CREATURE}, modify("that", {"add_pt": [ITS_KEYWORDS, ITS_KEYWORDS]})))]},
    "O-Kagachi Made Manifest": {"27d24f": [when(
        {"attacks": "this"}, {"pick": {"who": {"defending": "this"}, "from": cards("graveyard", NOT_LAND)}},
        {"return_to_hand": "picked"}, modify("this", {"add_pt": [{"mana_value_of": "moved"}, 0]}))]},
    "Szat's Will": {"7b256b": {
        "choose": {"if": {"is": have("commander"), "then": 2, "else": 1}}, "at_least": 1, "modes": [
            {"effects": [{"sacrifice": {"who": "each_opponent", "what": every(
                CREATURE, {"power_at_least": {"greatest": {"of": {"each": every(CREATURE, YOURS)}, "what": "power"}}})}}]},
            {"effects": [{"exile": cards("graveyard", who="each_opponent")}, {"create_token": {
                "token": "0/1 black Thrull creature token",
                "count": {"greatest": {"of": {"among": {"those": "moved", "what": CREATURE}}, "what": "power"}}}}]}]}},
    "Bloatfly Swarm": {"677c66": [{"change_damage": {
        "to": {"permanents": "this"}, "if": {"at_least": [{"counters_on": {"on": "this", "kind": "+1/+1"}}, 1]},
        "prevent": "that_much", "anyway": True, "then": [
            {"remove_counters": {"from": "this", "kind": "+1/+1", "count": "that_much"}},
            {"get_counters": {"who": "each_player", "kind": "rad", "count": "counters_removed"}}]}}]},
    "Karn, Scion of Urza": {
        "ce18db": [activated(
            [{"loyalty": 1}], {"reveal": top(2)}, {"choose": {"what": {"player": "each_opponent"}}},
            {"pick": {"who": "chosen_player", "from": "last"}}, {"return_to_hand": "picked"}, {"exile": "rest"}, counters("last", "silver"))],
        "8a10ee": [activated(
            [{"loyalty": -1}], {"pick": {"from": cards("exile", {"has_counter": "silver"})}}, {"return_to_hand": "picked"})]},
    "Clackbridge Troll": {"b4340b": [when(
        COMBAT, {"may": {"who": "each_opponent", "do": [{"sacrifice": {"who": "that_player", "what": CREATURE}}]}},
        if_({"at_least": [{"count_sel": "agreed"}, 1]}, {"tap": "this"}, {"gain_life": {"amount": 3}}, {"draw": {}}))]},
    "Squee, Dubious Monarch": {"c75745": [{"card": {"ways": [
        {"name": "from the graveyard", "from": "graveyard", "cost": [{"mana": "{3}{R}"}, {"exile": {"count": 4}}]}]}}]},
    "Timestream Navigator": {"2ddefa": [activated(
        [{"mana": "{2}{U}{U}"}, "tap", "this_to_bottom"], {"extra_turn": "you"}, **{"if": {"has_title": {"title": "citys_blessing"}}})]},
    "Jace, the Perfected Mind": {"5bd669": [activated(
        ["loyalty_minus_x"], {"mill": {"who": FIRST, "count": {"times": [3, "x"]}}}, targets=[target({"player": "any"})])]},
    "Ivora, Insatiable Heir": {"7e44f6": [when({"any_of": [{"enters": "this"}, HITS_PLAYER]}, {"create_token": {"token": "Blood"}})]},
    "Gaea's Blessing": {
        "220b3b": body(shuffled_in(SECOND, FIRST), targets=[
            target({"player": "any"}), target({"card_in": {"zone": "graveyard", "filter": {"owned_by": FIRST}}}, min=0, max=3)]),
        "38c218": body({"draw": {}}),
        "80f45e": [when({"moves": {"what": "this", "from": "library", "to": "graveyard"}},
                        {"shuffle_into_library": cards("graveyard")}, **{"from": "graveyard"})]},
    "Cosima, God of the Voyage": {"598fa2": [when(UPKEEP, may(
        {"exile": "this"}, modify("last", {"add_ability": when(
            {"enters": every(LAND, YOURS)}, may(counters("this", "voyage"), otherwise=[
                # The counters are gone once it has moved.
                {"choose": {"what": {"number": [{"counters_on": {"on": "this", "kind": "voyage"}}] * 2}}},
                {"put_onto_battlefield": {"what": "this", "counters": [["+1/+1", "chosen_number"]]}},
                {"draw": {"count": "chosen_number"}}]), **{"from": "exile", "if": {"matches": ["this", {"in_zone": "exile"}]}})}, until="forever")))]},
    "The Omenkeel": {"4a9a16": [when(
        {"deals_damage": {"source": every({"subtype": "Vehicle"}, YOURS), "to": "player", "combat_only": True}},
        {"exile": top("that_much", who="that_player")},
        {"may_play": {"what": {"among": {"those": "last", "what": LAND}}, "until": "forever"}})]},
    "Nahiri, Forged in Fury": {"e796b8": [when(
        {"attacks": every(CREATURE, YOURS, {"has_attached": {"subtype": "Equipment"}})}, {"exile": top()}, {"may_play": {"what": "last"}},
        {"may_play": {"what": "last", "only_cast": True, "spell": {"subtype": "Equipment"}, "free": True}})]},
    "Pact Weapon": {
        "a8379e": [rules("no_loss_from_life", **{"if": {"matches": ["host", CREATURE]}})],
        "9cd152": [when({"attacks": "host"}, {"draw": {}}, {"reveal": "drawn"},
                        modify("that", {"add_pt": [{"mana_value_of": "last"}, {"mana_value_of": "last"}]}),
                        {"lose_life": {"amount": {"mana_value_of": "last"}}})]},
    "The Infamous Cruelclaw": {"f2c525": [when(
        HITS_PLAYER, {"dig_until": {"until": NOT_LAND, "exile": True}}, {"cast": {"what": "last", "cost": [{"discard": {}}]}})]},
    "Font of Agonies": {"c7ee0d": [when(
        {"does": {"who": "you", "word": "pays life"}}, counters("this", "blood", "that_much"))]},
    "Ulalek, Fused Atrocity": {"d4dbd4": [when(
        {"casts_spell": {"what": {"subtype": "Eldrazi"}}}, pay(
            [{"mana": "{C}{C}"}], {"copy_spell": {"what": {"on_stack": {"spell": YOURS}}}},
            {"copy_spell": {"what": {"on_stack": {"ability": YOURS}}}}))]},
    "Anrakyr the Traveller": {"b58cff": [when({"attacks": "this"}, {"cast": {
        "what": {"together": [cards("hand"), cards("graveyard")]}, "count": 1, "spell": ARTIFACT,
        "cost": {"pay_life": {"mana_value_of": "this"}}}})]},
    "Hylda of the Icy Crown": {"4b4d1e": [when(
        {"caused": {"by": "you", "event": {"becomes_tapped": every(CREATURE, THEIRS)}}}, pay("{1}", {"when_you_do": {"choose": 1, "modes": [
            {"effects": ["create a 4/4 white and blue Elemental creature token"]},
            {"effects": [counters({"each": every(CREATURE, YOURS)})]}, {"effects": [{"scry": 2}, {"draw": {}}]}]}}))]},
    "Meteor Crater": {"13f389": [activated(["tap"], {"add_mana": {"of": {"colors_of": MINE}}})]},
    "Sorceress's Schemes": {"df1d19": body({"return_to_hand": FIRST}, {"add_mana": {"mana": ["{R}"]}}, targets=[target({"any_of": [
        {"card_in": {"zone": "graveyard", "filter": every(INSTANT_OR_SORCERY, {"owner": "you"})}},
        {"card_in": {"zone": "exile", "filter": every({"has_keyword": "flashback"}, {"owner": "you"})}}]})])},
    "Empty the Laboratory": {"eef4fd": body(
        {"sacrifice": {"what": {"subtype": "Zombie"}, "count": "x"}},
        if_({"at_least": [{"count_sel": "moved"}, 1]},
            {"dig_until": {"until": every(CREATURE, {"subtype": "Zombie"}), "count": {"count_sel": "moved"}}},
            {"put_onto_battlefield": {"what": "last"}}, {"put_on_library": {"what": "rest", "bottom": True, "random": True}}))},
    "Colfenor's Urn": {
        "81811c": [when({"dies": every(CREATURE, {"not": {"toughness_at_most": 3}}, {"owner": "you"})}, may({"exile": "that"}))],
        "8fea80": [when({"step_begins": {"step": "end", "whose": "any"}}, {"sacrifice_objects": "this"},
                        if_("done", {"put_onto_battlefield": {"what": WITH_THIS}}), **{"if": {"at_least": [{"count_sel": WITH_THIS}, 3]}})]},
    "Soul Partition": {"589087": body(
        {"exile": FIRST}, if_({"are_among": [{"owner_of": "last"}, "each_opponent"]},
                              {"may_play": {"what": "last", "who": {"owner_of": "last"}, "until": "forever", "plus": "{2}"}},
                              other=[{"may_play": {"what": "last", "who": {"owner_of": "last"}, "until": "forever"}}]),
        targets=[permanent(NOT_LAND)])},
    "Territorial Hellkite": {"ddaf95": [when(
        COMBAT, if_({"at_least": [{"count_sel": NOT_LAST_TIME}, 1]},
                    {"choose": {"what": {"player": NOT_LAST_TIME}, "random": True}},
                    modify("this", {"combat": {"must_attack": {"player": "chosen_player"}}}, until="end_of_combat"), other=[{"tap": "this"}]))]},
    "Case of the Stashed Skeleton": {"30de0f": [when({"enters": "this"}, {"create_token": {"token": "2/1 black Skeleton creature token"}},
                                                     modify("last", *SUSPECTED, until="forever"))]},
    "Leader, Super-Genius": {"958936": [{"change_action": {"action": "connive", "what": every(CREATURE, YOURS), "first": [{"draw": {}}]}}]},
    "Hostile Negotiations": {"c2238b": body(
        {"exile_face_down": {"what": top(3), "seen_by": "you"}}, {"pick": {"from": "last", "all": True}}, {"exile_face_down": {"what": top(3), "seen_by": "you"}},
        {"piles": ["picked", "last"]}, {"choose_pile": {}}, {"turn_face_up": "last"}, {"choose": {"what": {"player": "each_opponent"}}},
        {"choose_pile": {"who": "chosen_player", "face_down": "rest"}}, {"return_to_hand": "last"}, {"put_into_graveyard": "rest"},
        {"lose_life": {"amount": 3}})},
    "Brutal Hordechief": {"d4685b": [activated(
        [{"mana": "{3}{R/W}{R/W}"}], modify({"each": every(CREATURE, THEIRS)}, {"rule": "must_block"}),
        rules("blocks_chosen_by_you", who="each_opponent", until="end_of_turn"))]},
    "Fall of Cair Andros": {"26e625": [when(
        {"is_dealt_excess": {"what": every(CREATURE, THEIRS), "noncombat_only": True}},
        {"action": {"amass": {"number": "that_much", "word": "Orc", "token": "0/0 black Orc Army creature token"}}})]},
    "Imposing Grandeur": {"3a8f1b": body(
        {"may": {"who": "each_player", "do": [{"discard": {"who": "that_player", "count": {"hand_size_of": "that_player"}}}]}},
        {"draw": {"who": "agreed", "count": {"greatest": {"what": "mana_value", "of": {"together": [
            {"each": every("commander", {"owned_by": "whom"})}, cards("command", "commander", who="whom")]}}}}})},
    "Sawhorn Nemesis": {"042803": [{"change_damage": {
        "to": {"players": "chosen_player", "permanents": {"controlled_by": "chosen_player"}}, "times": 2}}]},
    "Ashiok, Nightmare Muse": {"758555": [activated(
        [{"loyalty": -7}], {"cast": {"what": cards("exile", {"not": "face_down"}, who="each_opponent"), "count": 3}})]},
    "Warp World": {"8538e6": body(
        for_each("each_player", {"add_up": {"count_sel": {"each": {"owned_by": "that_player"}}}}),
        {"shuffle_into_library": cards("battlefield", who="each_player")}, {"reveal": top({"added_up": "whom"}, who="each_player")}, {"pick": {"from": "last", "all": True}},
        {"put_onto_battlefield": {"what": {"among": {"those": "picked", "what": {"any_of": [ARTIFACT, CREATURE, LAND]}}}}},
        {"put_onto_battlefield": {"what": {"among": {"those": "picked", "what": every(ENCHANTMENT, {"in_zone": "library"})}}}},
        {"put_on_library": {"what": {"among": {"those": "picked", "what": {"in_zone": "library"}}}, "bottom": True}})},
    "Mog, Moogle Warrior": {"a21f01": [when(
        ENDS, {"pick": {"who": "each_player", "from": {"cards_in": {"zone": "hand", "who": "that_player"}}, "up_to": True}},
        {"discard_cards": "picked"}, {"draw": {"who": {"owner_of": "picked"}}},
        if_({"at_least": [those(CREATURE, "picked"), 1]}, {"create_token": {"token": "1/2 white Moogle creature token with lifelink"}}),
        if_({"at_least": [those({"not": CREATURE}, "picked"), 1]}, counters({"each": every({"subtype": "Moogle"}, YOURS)})))]},
    "Grothama, All-Devouring": {
        "341fdc": [static(every(CREATURE, "other"), {"add_ability": when({"attacks": "this"}, may({"fight": ["this", "giver"]}))})],
        "9790c7": [when({"leaves": "this"}, {"draw": {"who": "each_player", "count": {
            "total_of": {"is_dealt": {"what": "this", "by": {"controlled_by": "whom"}}}}}})]},
    "Xanathar, Guild Kingpin": {"746ddf": [when(
        UPKEEP, rules({"cant_cast": {}}, who=FIRST), rules({"sees_top_card": {"by_you": True}}, who=FIRST),
        rules({"may_play": {"from": "library", "anyones": True, "what": {"owned_by": FIRST}, "any_mana": "color"}}),
        targets=[target({"player": "opponent"})])]},
    "Marchesa, Resolute Monarch": {"5c305b": [when(UPKEEP, {"draw": {}}, {"lose_life": {"amount": 1}}, **{"if": {"not": {"last_turn": {
        "of": "you", "since": "its_end", "is": did({"deals_damage": {"source": "any", "to": "you", "combat_only": True}})}}}})]},
    "The Blue Spirit": {"b202a4": [rules({"may_play": {"what": CREATURE, "flash": True}}, **{"if": {"not": did({"casts_spell": {"what": CREATURE}})}})]},
    "The Aesir Escape Valhalla": {"8c2f96": [when({"chapter": [3]}, {"return_to_hand": {"together": ["this", WITH_THIS]}})]},
    "Irencrag Feat": {"9e937d": body({"add_mana": {"mana": ["{R}{R}{R}{R}{R}{R}{R}"]}}, rules({"cant_cast": {"limit": 1, "from_now": True}}))},
    "Surrak, Elusive Hunter": {"69d56a": [when(
        {"becomes_target": {"what": every(CREATURE, YOURS), "by": "opponent", "spells": True}}, {"draw": {}})]},
    "Sigarda's Splendor": {
        "f29a6b": [{"as_enters": [NOTE_LIFE]}],
        "f8b301": [when(UPKEEP, if_({"at_least": [{"life_of": "you"}, "chosen_number"]}, {"draw": {}}), NOTE_LIFE)]},
    "Botanical Brawler": {"4a7c00": [when(
        {"gets_counters": {"what": every("other", YOURS), "kind": "+1/+1"}}, counters("this"), nth=1)]},
    "Hellish Rebuke": {"a63e45": body(modify({"each": THEIRS}, {"add_ability": when(
        {"deals_damage": {"source": "this", "to": "player"}}, {"sacrifice_objects": "this"}, {"lose_life": {"amount": 2}},
        **{"while": {"are_among": ["that_player", {"now": "you"}]}})}))},
    "Rendmaw, Creaking Nest": {"ee13b4": [when(
        {"any_of": [{"enters": "this"}, {"casts_spell": {"what": TWO_TYPES}}, {"plays_land": {"what": TWO_TYPES}}]},
        {"create_token": {"token": "2/2 black Bird creature token with flying", "who": "each_player", "tapped": True}},
        modify("last", {"combat": "goaded"}, until="forever"))]},
    "Primordial Mist": {"9ddb91": [activated(
        [{"exile": {"what": every("face_down", YOURS), "from": "battlefield"}}], {"may_play": {"what": "paid"}})]},
    "Taskmaster, Mercenary Mimic": {"9fce9b": [when({"step_begins": {"step": "precombat_main"}}, {"become_copy": {
        "of": FIRST, "until": "your_next_turn", "except": [
            {"set_name": "Taskmaster, Mercenary Mimic"}, {"add_supertype": "legendary"}, {"set_types": ["creature"]},
            {"set_creature_types": ["Human", "Mercenary", "Villain"]}]}}, targets=[target(
                {"any_of": [{"permanent": CREATURE}, {"card_in": {"zone": "graveyard", "filter": CREATURE}}]}, min=0)])]},
    "Aggressive Biomancy": {"9fe30c": body({"create_copy": {"of": FIRST, "count": "x", "except": [{"add_ability": when(
        {"enters": "this"}, {"fight": ["this", FIRST]}, targets=[permanent(CREATURE, {"not": YOURS}, min=0)])}]}},
        targets=[permanent(CREATURE, YOURS)])},
    "Emergent Ultimatum": {"4f16ee": body(
        {"pick": {"from": cards("library"), "what": MONO, "search": True, "count": 3, "up_to": True, "limit": {"different": "name"}}},
        {"exile": "last"}, {"choose": {"what": {"player": "each_opponent"}}}, {"pick": {"who": "chosen_player", "from": "last"}},
        {"shuffle_into_library": "picked"}, {"shuffle": "you"}, {"cast": {"what": "rest"}}, {"exile": "this"})},
    "Jace Reawakened": {
        "3f496e": [LATE],
        "eded5b": [activated([{"loyalty": 1}], {"pick": {"from": cards("hand"), "what": every(NOT_LAND, {"mana_value_at_most": 3}), "up_to": True}},
                             {"exile": "picked"}, if_({"at_least": [{"count_sel": "moved"}, 1]}, {"action": {"plot": "last"}}))]},
    "Averna, the Chaos Bloom": {"050e2c": [{"change_action": {"action": "cascade", "what": YOURS, "first": [
        {"pick": {"from": "dug", "what": LAND, "up_to": True}}, {"put_onto_battlefield": {"what": "picked", "tapped": True}}]}}]},
    "Polluted Cistern": {"3062d9": [when(
        {"moves": {"what": every({"owner": "you"}, {"not": "token"}), "from": "library", "to": "graveyard"}},
        {"lose_life": {"who": "each_opponent", "amount": {"kinds": {"of": "those", "what": "card_type"}}}}, one_or_more=True)]},
    "Scriv, the Obligator": {"00010a": [when({"any_of": [{"enters": "this"}, {"attacks": "this"}]}, {"create_token": {
        "attached": FIRST, "token": {"name": "Contract", "types": ["enchantment"], "subtypes": ["Aura"], "colors": ["W"], "enchant": CREATURE,
                                     "abilities": [when({"attacks": "host"}, if_(
                                         {"matches": ["host", {"attacking_player": "each_opponent"}]}, modify("host", {"add_pt": [2, 0]}),
                                         other=[{"lose_life": {"who": {"controller_of": "host"}, "amount": 2}}]))]}}},
        targets=[permanent(CREATURE, THEIRS)])]},
    "Spider-Verse": {"33a509": [when(
        {"casts_spell": {"what": {"not": {"cast_from": ["hand"]}}}},
        may({"does": {"who": "you", "word": "does it this turn"}},
            {"copy_spell": {"what": "that", "new_targets": True, "except": [{"add_keyword": "haste"}]}}),
        **{"if": {"not": did({"does": {"who": "you", "what": "this", "word": "does it this turn"}})}})]},
    "Game of Chaos": {"ce7d45": body(for_each("you", {"repeat": {"times": 1, "do": [{"flip_coins": {
        "count": 1,
        "win": [{"gain_life": {"amount": STAKES}}, {"lose_life": {"who": FIRST, "amount": STAKES}}, {"add_up": 1}, may("again")],
        "lose": [{"lose_life": {"amount": STAKES}}, {"gain_life": {"who": FIRST, "amount": STAKES}}, {"add_up": 1},
                 may("again", who=FIRST)]}}]}}), targets=[target({"player": "opponent"})])},
    "Jace, Architect of Thought": {
        "6a9e88": [activated([{"loyalty": -2}], {"reveal": top(3)}, {"choose": {"what": {"player": "each_opponent"}}},
                             {"pick": {"who": "chosen_player", "from": "last", "any_number": True}}, {"choose_pile": {}},
                             {"return_to_hand": "last"}, {"put_on_library": {"what": "rest", "bottom": True}})],
        "a02016": [activated([{"loyalty": -8}], for_each(
            "each_player", {"pick": {"from": cards("library", who="that_player"), "what": NOT_LAND, "search": True}}, {"exile": "picked"},
            {"shuffle": "that_player"}), {"cast": {"what": {"among": {"those": WITH_THIS, "what": {"this_turn": {
                "moves": {"what": "any", "from": "library", "to": "exile"}}}}}}})]},
    "Homing Sliver": {"1820a7": [{"static": {"in": ["hand"], "affects": {"subtype": "Sliver"}, "gives": [{"add_ability": activated(
        [{"mana": "{3}"}, "discard_this"], {"search": {"what": {"subtype": "Sliver"}, "to": "hand"}}, cycling=True, **{"from": "hand"})}]}}]},
    "Haakon, Stromgald Scourge": {
        "f9b86e": [{"card": {"cast_if": {"matches": ["this", {"in_zone": "graveyard"}]}}}, {"card": {"ways": [{"name": "from graveyard", "from": "graveyard"}]}}],
        "49ea0e": [{"play_from": {"zone": "graveyard", "what": {"subtype": "Knight"}}}]},
    "Brass Infiniscope": {"ec9b70": [activated(["tap"], {"add_mana": {"mana": ["{C}{C}"]}}, {"later": {
        "when": {"casts_spell": {"what": "x_in_cost"}}, "until": "end_of_turn",
        "do": [{"draw": {}}, {"gain_life": {"amount": {"half": {"of": {"x_of": "that"}}}}}]}})]},
    "Magus Lucea Kane": {"3766fe": [activated(["tap"], {"add_mana": {"mana": ["{C}{C}"]}}, {"later": {
        "when": {"any_of": [{"casts_spell": {"what": "x_in_cost"}}, {"activates": {"x_in_cost": True}}]}, "until": "end_of_turn",
        "do": [{"copy_spell": {"what": "that", "new_targets": True}}]}})]},
    "Vincent's Limit Break": {"277fd2": [], "e2c6d5": {"modes": [
        {"cost": cost, "targets": [permanent(CREATURE, YOURS)], "effects": [modify(FIRST, {"add_ability": when(
            {"dies": "this"}, {"put_onto_battlefield": {"what": "that", "tapped": True}})}, {"set_pt": pt})]}
        for cost, pt in (("{0}", [3, 2]), ("{1}", [5, 2]), ("{3}", [7, 2]))]}},
    "Lobelia Sackville-Baggins": {"1ecb63": [when(
        {"enters": "this"}, {"exile": FIRST}, {"create_token": {"token": "Treasure", "count": {"power_of": "moved"}}}, targets=[target(
            {"card_in": {"zone": "graveyard", "filter": every(CREATURE, {"owner": "opponent"}, {"this_turn": {
                "moves": {"what": "any", "from": "battlefield", "to": "graveyard"}}})}})])]},
    "Spider-Man 2099": {
        "2c03a2": [LATE],
        "acdb29": [when(ENDS, {"damage": {"amount": {"power_of": "this"}, "to": FIRST}}, targets=[target("any_target")], **{"if": {"any_of": [
            did({"casts_spell": {"what": {"not": {"cast_from": ["hand"]}}}}), did({"plays_land": {"from": ELSEWHERE}})]}})]},
    "Kotis, Sibsig Champion": {
        "ba3892": [rules({"may_play": {"from": "graveyard", "what": CREATURE, "once": True, "plus": {"exile": {"count": 3}}}}, **{"if": "your_turn"})],
        "500142": [when({"enters": every(CREATURE, YOURS, CAME_FROM_GRAVEYARD)}, counters("this", count=2), one_or_more=True)]},
    "Galactus, Devourer of Worlds": {"0890fe": [static("this", {"combat": {"must_attack": {"player": players({"at_least": [
        {"life_of": "whom"}, {"highest": {"among": "each_opponent", "value": {"life_of": "that_player"}}}]}, "each_opponent")}}},
        **{"if": {"not": have(every(CREATURE, {"named": "Silver Surfer, Galactus's Herald"}))}})]},
    "Tovolar, Dire Overlord": {"5add08": [when(
        UPKEEP, {"set_time": "night"}, {"pick": {"from": {"each": every({"subtype": "Human"}, {"subtype": "Werewolf"}, YOURS)}, "any_number": True}},
        {"transform": "picked"},
        **{"if": {"at_least": [{"count": every({"any_of": [{"subtype": "Wolf"}, {"subtype": "Werewolf"}]}, YOURS)}, 3]}})]},
    "Fumiko the Lowblood": {"b28652": [static("this", {"add_keyword": {"bushido": {"count": every(CREATURE, "attacking")}}})]},
    "Nuka-Nuke Launcher": {"cbd95e": [when({"attacks": "host"}, for_each({"defending": "that"}, {"later": {
        "when": {"casts_spell": {"who": "any", "what": {"controlled_by": "that_player"}}}, "every": True,
        "until": {"end_of_next_turn_of": "that_player"}, "do": [{"get_counters": {"who": "that_player", "kind": "rad", "count": 2}}]}}))]},
    "Endless Detour": {"d99cfc": body({"may": {
        "who": {"owner_of": FIRST}, "do": [{"put_on_library": {"what": FIRST}}], "otherwise": [{"put_on_library": {"what": FIRST, "bottom": True}}]}},
        targets=[target({"any_of": [{"spell": "any"}, {"permanent": NOT_LAND}, {"card_in": {"zone": "graveyard", "filter": "any"}}]})])},
    "Sigurd, Jarl of Ravensthorpe": {"2096f5": [when(
        {"gets_counters": {"what": every(SAGA, YOURS), "kind": "lore", "by": "you"}}, counters(FIRST),
        targets=[permanent(CREATURE, "other", min=0)], each_counter=True)]},
    "Search for Blex": {"a193ef": body(
        {"pick": {"from": top(5), "any_number": True}}, {"return_to_hand": "picked"}, {"put_into_graveyard": "rest"},
        {"lose_life": {"amount": {"times": [3, {"count_sel": "picked"}]}}})},
    "Ketramose, the New Dawn": {
        "64e961": [static("this", {"rule": "cant_attack"}, {"rule": "cant_block"}, **{"if": {"not": {"at_least": [
            {"count_sel": cards("exile", who="each_player")}, 7]}}})],
        "f0f126": [when({"moves": {"what": {"not": "token"}, "from": ["graveyard", "battlefield"], "to": "exile"}},
                        {"draw": {}}, {"lose_life": {"amount": 1}}, one_or_more=True, **{"while": "your_turn"})]},
    "Dragon's Fire": {
        "93b954": [{"card": {"optional_costs": [{"name": "a Dragon", "cost": [{"behold": {"what": DRAGON}}]}]}}],
        "1955ce": body({"damage": {"amount": {"if": {"is": {"paid": "a Dragon"}, "then": {"power_of": "paid"}, "else": 3}}, "to": FIRST}},
                       targets=[permanent({"any_of": [CREATURE, WALKER]})])},
    "Desertion": {"dc45a6": body(if_(
        {"matches": [FIRST, {"any_of": [ARTIFACT, CREATURE]}]}, {"counter_into": {"what": FIRST, "zone": "battlefield"}},
        other=[{"counter": FIRST}]), targets=[target({"spell": "any"})])},
    "Eventide's Shadow": {"bd4ae4": body(
        {"remove_counters": {"from": {"each": "any"}, "count": 9999, "up_to": True}}, {"draw": {"count": "counters_removed"}},
        {"lose_life": {"amount": "counters_removed"}})},
    "Demonlord Belzenlok": {"4054d8": [when({"enters": "this"}, for_each("you", {"repeat": {"times": 1, "do": [
        {"dig_until": {"until": NOT_LAND, "exile": True}}, {"return_to_hand": "last"}, {"add_up": {"count_sel": "last"}},
        if_({"at_least": [{"mana_value_of": "last"}, 4]}, "again")]}}), {"damage": {"amount": {"added_up": "you"}, "to": "you"}})]},
    "Desert Warfare": {
        "e022f2": [when({"any_of": [{"sacrifices": {"what": {"subtype": "Desert"}}}, {"moves": {
            "what": every({"subtype": "Desert"}, {"owner": "you"}), "from": ["hand", "library"], "to": "graveyard"}}]}, {"later": {
                "when": ENDS, "do": [{"put_onto_battlefield": {"what": "that", "yours": True}}]}})],
        "9221a6": [when(COMBAT, {"create_token": {
            "token": "1/1 red, green, and white Sand Warrior creature token", "count": {"count": every({"subtype": "Desert"}, YOURS)}}},
            modify("last", {"add_keyword": "haste"}, until="forever"),
            **{"if": {"at_least": [{"count": every({"subtype": "Desert"}, YOURS)}, 5]}})]},
    "Nature's Chosen": {"5dbe5c": [activated(
        [{"tap_others": {"what": "host"}}], {"untap": FIRST}, targets=[permanent({"any_of": [ARTIFACT, CREATURE, LAND]})], once_per_turn=True,
        **{"if": {"matches": ["host", every({"color": "W"}, {"not": "tapped"})]}})]},
    "Voracious Bibliophile": {"fff724": [when(
        {"casts_spell": {"what": "with_targets"}}, {"draw": {"count": {"count_sel": {"targets_of": "that"}}}})]},
    "Pia's Revolution": {"f4a0a5": [when({"moves": {"what": every(ARTIFACT, {"not": "token"}, {"owner": "you"}), "from": "battlefield", "to": "graveyard"}}, {"may": {
        "who": FIRST, "do": [{"damage": {"amount": 3, "to": FIRST}}], "otherwise": [{"return_to_hand": "that"}]}}, targets=[target({"player": "opponent"})])]},
    "The Mimeoplasm": {"56e49d": [{"as_enters": [if_(
        {"at_least": [{"count_sel": cards("graveyard", {"all": [CREATURE, {"not": {"is": "this"}}]}, who="each_player")}, 2]},
        may({"pick": {"from": cards("graveyard", CREATURE, who="each_player"), "count": 2}}, {"exile": "picked"}, {"pick": {"from": "last"}},
            {"become_copy": {"of": "picked"}}, {"enter": {"counters": [["+1/+1", {"power_of": "rest"}]]}}))]}]},
    "Protection Racket": {"56bedc": [when(UPKEEP, for_each(
        "each_opponent", {"reveal": top()}, {"pick": {"from": "last", "all": True}}, {"pay": {
            "who": "that_player", "cost": [{"pay_life": {"mana_value_of": "picked"}}], "then": [{"exile": "picked"}],
            "else": [{"return_to_hand": "picked"}]}}))]},
    "Illithid Harvester": {"01c03c": [when(
        {"enters": "this"}, {"turn_face_down_as": {"what": FIRST, "looks": [{"set_creature_types": ["Horror"]}]}},
        targets=[permanent(CREATURE, "tapped", {"not": "token"}, min=0, max=99)])]},
    "Starving Revenant": {"cd013f": [when({"enters": "this"}, {"surveil": 2}, {"pick": {"from": "rest", "all": True}},
                                          for_each("picked", {"draw": {}}, {"lose_life": {"amount": 3}}))]},
    "Quicksilver Elemental": {"057383": [{"any_mana": {"only": ["U", ["W", "B", "R", "G"]], "on": {"ability": "this"}}}]},
    "Call for Aid": {"f57856": body(
        {"pick": {"from": {"each": every(CREATURE, {"controlled_by": FIRST})}, "all": True}},
        modify("picked", "gain_control", until="end_of_turn"), {"untap": "picked"},
        modify("picked", {"add_keyword": "haste"}, {"rule": "cant_be_sacrificed"}),
        rules({"cant_be_attacked": {"by": YOURS}}, who=FIRST, until="end_of_turn"), targets=[target({"player": "opponent"})])},
    "Mr. Foxglove": {"bed97f": [when({"attacks": "this"}, {"draw": {"count": {"plus": [
        {"count_sel": cards("hand", who={"defending": "this"})}, {"times": [-1, {"count_sel": cards("hand")}]}]}}},
        if_({"not": {"at_least": [{"count_sel": "drawn"}, 1]}}, {"pick": {"from": cards("hand", CREATURE), "up_to": True}}, {"put_onto_battlefield": {"what": "picked"}}))]},
    "Immortal Obligation": {"67db49": body(
        {"put_onto_battlefield": {"what": FIRST, "counters": [["duty", 1]]}},
        modify("last", {"combat": "goaded"}, {"combat": {"cant_attack": {"near": "you"}}}, {"blocks_only": {"not": YOURS}},
               until={"while_it": {"has_counter": "duty"}}),
        targets=[target({"card_in": {"zone": "graveyard", "filter": every(CREATURE, {"owner": "opponent"})}})])},
    "Mawloc": {"2d5e0b": [when({"enters": "this"}, {"fight": ["this", FIRST]}, modify(FIRST, {"rule": "exiled_instead_of_dying"}),
                                targets=[permanent(CREATURE, THEIRS, min=0)])]},
    "Behemoth of Vault 0": {"f27781": [when(
        {"dies": "this"}, {"pick": {"from": FIRST, "all": True}},
        pay({"pay_counters": {"kind": "energy", "count": {"mana_value_of": FIRST}}}, {"when_you_do": body({"destroy": "picked"})}),
        targets=[permanent(NOT_LAND)])]},
    "Jon Irenicus, Shattered One": {"a2b2ac": [when(
        ENDS, {"give_control": {"what": SECOND, "to": FIRST}}, counters(SECOND, count=2), {"tap": SECOND},
        modify(SECOND, {"combat": "goaded"}, {"add_ability": static("this", {"rule": "cant_be_sacrificed"})}, until="forever"),
        targets=[target({"player": "opponent"}), permanent(CREATURE, YOURS, min=0)])]},
    "Sin Prodder": {"3dd6b2": [when(
        UPKEEP, {"reveal": top()}, {"pick": {"from": "last", "all": True}}, for_each("each_opponent", if_(
            STILL_THERE, may({"put_into_graveyard": "picked"}, {"damage": {"amount": {"mana_value_of": "picked"}, "to": "that_player"}}, who="that_player"))),
        if_(STILL_THERE, {"return_to_hand": "picked"}))]},
    "The Capitoline Triad": {"5c005c": [activated(
        [{"exile": {"what": HISTORIC, "from": "graveyard", "until": {"at_least": [{"mana_value_of": "last"}, 30]}}}],
        {"emblem": {"abilities": [static(every(CREATURE, YOURS), {"set_pt": [9, 9]})], "text": "Creatures you control are 9/9."}})]},
    "Littjara Mirrorlake": {"e76e7f": [activated(
        [{"mana": "{2}{G}{G}{U}"}, "tap", "sacrifice_this"], {"create_copy": {"of": FIRST, "counters": [["+1/+1", 1]]}},
        targets=[permanent(CREATURE, YOURS)], sorcery_speed=True)]},
    "Widespread Brutality": {"47d8eb": body(
        {"action": {"amass": {"number": 2, "word": "Zombie", "token": "0/0 black Zombie Army creature token"}}},
        {"damage": {"amount": {"power_of": "picked"}, "from": "picked", "to": {"each": every(CREATURE, {"not": {"subtype": "Army"}})}}})},
    "Rootweaver Druid": {"d66d95": [when({"enters": "this"}, for_each("each_opponent", may(
        {"pick": {"who": "that_player", "from": cards("library", who="that_player"), "what": BASIC_LAND, "search": True, "count": 3, "up_to": True}},
        {"pick": {"who": "that_player", "from": "last"}}, {"put_onto_battlefield": {"what": "picked", "tapped": True, "yours": True}},
        {"put_onto_battlefield": {"what": "rest", "tapped": True}}, {"shuffle": "that_player"}, who="that_player")))]},
    "Vesuvan Shapeshifter": {"4a4507": [
        {"enters_as_copy": {"of": every(CREATURE, "other"), "except": [TURNS_DOWN], "until": {"while_it": {"not": "face_down"}}}},
        {"as_turned_face_up": [may({"pick": {"from": {"each": every(CREATURE, "other")}}}, {"become_copy": {
            "what": "this", "of": "picked", "except": [TURNS_DOWN], "until": {"while_it": {"not": "face_down"}}}})]}]},
    "Bismuth Mindrender": {"0ef4aa": [when(
        HITS_PLAYER, {"dig_until": {"who": "that_player", "until": NOT_LAND, "exile": True}},
        {"cast": {"what": "last", "cost": {"pay_life": {"mana_value_of": "this"}}}})]},
    "Godsend": {
        "f6cf5e": [when({"any_of": [{"blocks": "host"}, {"becomes_blocked": "host"}]}, {"pick": {
            "from": {"each": every(CREATURE, {"any_of": [{"blocks": "host"}, {"blocked_by": "host"}]})}, "up_to": True}}, {"exile": "picked"})],
        "5a9bb8": [rules({"cant_cast": {"what": {"shares": {"what": "name", "with": WITH_THIS}}}}, who="each_opponent")]},
    "Arna Kennerüd, Skycaptain": {"3d21bf": [when(
        {"attacks": every(CREATURE, YOURS, MODIFIED)}, {"double_counters": {"on": "that"}}, {"pick": {"from": "that", "all": True}}, for_each(
            {"among": {"those": {"attached_to": "that"}, "what": {"not": "token"}}}, {"create_copy": {"of": "that", "attached": "picked"}}))]},
    "Suppression Ray": {"78d585": body(
        {"pick": {"from": {"each": every(CREATURE, {"controlled_by": FIRST}, {"not": "tapped"})}, "all": True}}, {"tap": "picked"},
        pay({"pay_counters": {"kind": "energy", "count": "x"}}, {"pick": {"from": "picked", "count": "x", "up_to": True}}, counters("picked", "stun")),
        targets=[target({"player": "any"})])},
    "Kaito, Dancing Shadow": {"cf1df6": [when(
        {"deals_damage": {"source": every(CREATURE, YOURS), "to": "player", "combat_only": True}},
        {"pick": {"from": "those", "up_to": True}}, {"return_to_hand": "picked"},
        if_("done", modify("this", {"rule": "loyalty_twice"})), one_or_more=True)]},
    "Ugin's Nexus": {"14c85d": [{"instead_of_dying": {"what": "this", "do": [{"extra_turn": "you"}]}}]},
    "Shilgengar, Sire of Famine": {
        "14a463": [activated([{"sacrifice": {"what": OTHER_CREATURE}}], {"create_token": {"token": "Blood", "count": {"if": {
            "is": {"matches": ["paid", {"subtype": "Angel"}]}, "then": {"toughness_of": "paid"}, "else": 1}}}})],
        "35ad1d": [activated(
            [{"mana": "{W/B}{W/B}{W/B}"}, {"sacrifice": {"what": every({"subtype": "Blood"}, "token"), "count": 6}}],
            {"put_onto_battlefield": {"what": cards("graveyard", CREATURE), "counters": [["finality", 1]], "gives": [{"add_subtype": "Vampire"}]}})]},
    "TARDIS": {"9e5d1c": [when(
        {"attacks": "this"}, rules({"spells_gain": {"what": "any", "gives": [{"add_keyword": "cascade"}], "next": True}}),
        **{"if": have({"subtype": "Time Lord"})})]},
    "Sage of Hours": {
        "90e3f1": [when({"casts_spell": {"targets": "this"}}, counters("this"))],
        "590af6": [activated([{"remove_counters": {"kind": "+1/+1", "count": {"counters_on": {"on": "this", "kind": "+1/+1"}}}}], {"repeat": {
            "times": {"share": {"of": "counters_removed", "parts": 5}}, "do": [{"extra_turn": "you"}]}})]},
    "Scarlet Spider, Ben Reilly": {"333fe5": [{"enters_with": {
        "counters": [["+1/+1", {"mana_value_of": "paid"}]], "if": {"cast_as": "web-slinging"}}}]},
    "Soulfire Eruption": {"c96d36": body(for_each(
        FIRST, {"exile": top()}, {"damage": {"amount": {"mana_value_of": "last"}, "to": {"together": ["that", "that_player"]}}},
        {"may_play": {"what": "last", "until": "end_of_your_next_turn"}}, in_your_order=True), targets=[target(
            {"any_of": [{"permanent": {"any_of": [CREATURE, WALKER]}}, {"player": "any"}]}, min=0, max=99)])},
    "Eumidian Wastewaker": {"940660": [when(
        {"attacks": "this"}, {"pick": {"who": {"together": ["you", {"defending": "this"}]}, "from": {"together": [
            {"cards_in": {"zone": "hand", "who": "that_player"}}, {"each": {"controlled_by": "that_player"}}]}}},
        {"discard_cards": {"among": {"those": "picked", "what": {"in_zone": "hand"}}}},
        {"sacrifice_objects": {"among": {"those": "picked", "what": "on_battlefield"}}},
        {"draw": {"count": those(every(LAND, {"not": "token"}), "picked")}})]},
    "The Red Terror": {"502797": [when(
        {"deals_damage": {"source": every({"color": "R"}, YOURS), "to": "anything"}}, counters("this"), players_too=True)]},
    "Kid Loki": {"0fe206": [static(every(CREATURE, YOURS, {"this_turn": {"gets_counters": {"what": "any", "kind": "+1/+1", "by": "you"}}}),
                                   {"add_keyword": "hexproof"})]},
    "Spectral Searchlight": {"2821eb": [activated(
        ["tap"], {"choose": {"what": {"player": "each_player"}}},
        {"add_mana": {"who": "chosen_player", "mana": ["{W}", "{U}", "{B}", "{R}", "{G}"]}})]},
    "Predators' Hour": {"de2113": body(modify({"each": every(CREATURE, YOURS)}, {"add_keyword": "menace"}, {"add_ability": when(
        HITS_PLAYER, {"exile_face_down": {"what": top(who="that_player"), "seen_by": "you"}},
        {"may_play": {"what": "last", "until": "forever", "any_mana": "color"}})}))},
    "Spelltwine": {"e6a63a": body(
        {"exile": {"together": [FIRST, SECOND]}}, {"copy_cards": {"what": "last"}}, {"cast": {"what": "last", "must": True}}, {"exile": "this"},
        targets=[grave(INSTANT_OR_SORCERY), target({"card_in": {"zone": "graveyard", "filter": every(INSTANT_OR_SORCERY, {"owner": "opponent"})}})])},
    "Ral Zarek, Guest Lecturer": {"a500f9": [activated(
        [{"loyalty": -7}], {"flip_coins": {"count": 5, "uncalled": True}}, {"repeat": {"times": "rolled", "do": [{"skip_turn": FIRST}]}},
        targets=[target({"player": "opponent"})])]},
    "Zidane, Tantalus Thief": {"f2fa2f": [when({"loses_control": {"what": "any", "to": "opponent"}}, {"create_token": {"token": "Treasure"}})]},
    "Lich's Mastery": {"0f93d8": [when(
        {"loses_life": "you"}, {"pick": {"from": {"together": [MINE, cards("hand"), cards("graveyard")]}, "count": "that_much"}}, {"exile": "last"})]},
    "Blaster Hulk": {
        "a90f4a": [{"change_cost": {"spells": "this", "by": {"times": [-1, {"total_of": {"player_loses_counters": {"kind": "energy"}}}]}}}],
        "51ebac": [when({"attacks": "this"}, {"get_counters": {"kind": "energy", "count": 2}}, pay(
            {"pay_counters": {"kind": "energy", "count": 8}}, {"when_you_do": body(
                {"damage_divided": 0}, targets=[target("any_target", divide=8, min=0, max=8)])}))]},
    "Curse of Hospitality": {"126d5e": [when(
        {"deals_damage": {"source": CREATURE, "to": "player", "combat_only": True}}, {"exile": top(who="that_player")},
        {"may_play": {"what": "last", "who": {"controller_of": "that"}, "any_mana": "color"}},
        **{"while": {"are_among": ["that_player", "enchanted_player"]}})]},
    "Razorfield Ripper": {"0f1bc0": [{"keywords": [{"reconfigure": {"one_of": [
        {"mana": "{2}"}, {"pay_counters": {"kind": "energy", "count": 3}}]}}]}]},
    "Yidaro, Wandering Monster": {"228f65": [when({"cycles": {"what": "this"}}, if_(
        {"at_least": [{"cycled_this_game": "Yidaro, Wandering Monster"}, 4]}, {"put_onto_battlefield": {"what": "this"}},
        other=[{"shuffle_into_library": "this"}]), **{"from": "graveyard"})]},
    "Grub, Notorious Auntie": {"8f36a7": [when({"attacks": "this"}, pay(
        [{"add_counters": {"kind": "-1/-1", "on": CREATURE}}, {"named": "blights"}], {"create_copy": {
            "of": "paid", "tapped": True, "attacking": True, "except": [{"add_ability": when(
                {"step_begins": {"step": "end", "whose": "any"}}, {"sacrifice_objects": "this"})}]}}))]},
    "Genesis of the Daleks": {
        "67f384": [when({"chapter": [1, 2, 3]}, {"create_token": {
            "token": "3/3 black Dalek artifact creature token with menace", "count": {"counters_on": {"on": "this", "kind": "lore"}}}})],
        "fbf587": [when({"chapter": [4]}, {"may": {"who": FIRST, "villainous": True, "do": [
            {"destroy": {"each": every(CREATURE, {"subtype": "Dalek"})}}, {"lose_life": {"who": "each_opponent", "amount": {
                "power_of": {"objects_of": {"dies": {"subtype": "Dalek"}}}}}}],
            "otherwise": [{"destroy": {"each": every(CREATURE, {"not": {"subtype": "Dalek"}})}}]}}, targets=[target({"player": "opponent"})])]},
    "Midnight Crusader Shuttle": {"7639c6": [when({"attacks": "this"}, {"may": {"who": {"defending": "this"}, "villainous": True, "do": [
        {"sacrifice": {"who": "that_player", "what": CREATURE}}], "otherwise": [
            {"pick": {"from": {"each": every(CREATURE, {"controlled_by": "that_player"})}}},
            modify("picked", "gain_control", until="end_of_turn"),
            if_({"matches": ["picked", YOURS]}, {"tap": "picked"}, {"join_attack": {"what": "picked", "attacking": {"player": "that_player"}}})]}})]},
    "Wayta, Trainer Prodigy": {"ec248b": [activated(
        [{"mana": "{2}{G}"}, "tap"], {"fight": [FIRST, SECOND]}, targets=[permanent(CREATURE, YOURS), permanent(CREATURE, another=True)],
        costs=[{"targets": every(CREATURE, YOURS), "targets_at_least": 2, "by": -2}])]},
    "Ob Nixilis, the Adversary": {"f68d92": [
        {"card": {"optional_costs": [{"name": "casualty", "cost": [{"sacrifice": {"what": CREATURE}}]}]}},
        when({"casts_spell": {"what": "this"}}, {"choose": {"what": {"number": [0, {"power_of": "paid"}]}}}, {"copy_spell": {
            "what": "this", "except": [{"remove_supertype": "legendary"}, {"starting_loyalty": "chosen_number"}]}},
            **{"from": "stack", "if": {"paid": "casualty"}})]},
    "Hulking Metamorph": {"64a347": [{"enters_as_copy": {"of": every({"any_of": [ARTIFACT, CREATURE]}, YOURS), "except": [
        {"add_type": "artifact"}, {"add_type": "creature"}, {"set_pt": [{"power_of": "this"}, {"toughness_of": "this"}]}]}}]},
    "God-Eternal Kefnet": {"559161": [{"as_drawn": {"first": True, "do": [may({"reveal": "that"}, if_(
        {"matches": ["that", INSTANT_OR_SORCERY]}, {"when_you_do": body(
            {"copy_cards": {"what": "that"}}, {"cast": {"what": "last", "cost": [{"its_mana": {"less": "{2}"}}]}})}))]}}]},
    "The Ruinous Powers": {"d9c60a": [
        when(UPKEEP, {"choose": {"what": {"player": "each_opponent"}, "random": True}}, {"exile": top(who="chosen_player")},
             {"may_play": {"what": "last", "any_mana": "color"}}),
        when({"casts_spell": {"what": "was_exiled_with_this"}}, {"lose_life": {"who": {"owner_of": "that"}, "amount": {"mana_value_of": "that"}}})]},
    "Captain America, First Avenger": {
        "c6ea3d": [activated(
            [{"mana": "{3}"}, {"x_is_one_of": {"among": {"each": every({"subtype": "Equipment"}, {"attached_to": "this"})}, "value": {"mana_value_of": "whom"}}},
             {"unattach": {"what": every({"subtype": "Equipment"}, {"attached_to": "this"}, {"mana_value_at_least": "x"}, {"mana_value_at_most": "x"})}}],
            {"damage_divided": 0}, targets=[target("any_target", divide="x", min=1, max={"lowest": {"among": "you", "value": {
                "if": {"is": {"at_least": ["x", 3]}, "then": 3, "else": "x"}}}})])],
        "0ecb24": [when(COMBAT, {"attach": {"what": FIRST, "to": "this"}}, targets=[permanent({"subtype": "Equipment"}, YOURS, min=0)])]},
    "Cryptic Gateway": {"f9188f": [activated(
        [{"tap_others": {"what": CREATURE, "count": 2}}], {"pick": {"from": cards("hand", every(CREATURE, {"where": {"not": {"at_least": [
            {"count_sel": {"among": {"those": "paid", "what": {"not": {"shares": {"what": "creature_type", "with": "whom"}}}}}}, 1]}}})), "up_to": True}},
        {"put_onto_battlefield": {"what": "picked"}})]},
    "Disrupting Shoal": {
        "eb3515": [{"card": {"ways": [{"name": "other cost", "cost": [{"exile": {"what": every({"color": "U"}, MANA_VALUE_X), "from": "hand"}}]}]}}],
        "b49b81": body(if_({"matches": [FIRST, MANA_VALUE_X]}, {"counter": FIRST}), targets=[target({"spell": "any"})])},
    "Imodane, the Pyrohammer": {"b59d23": [when(
        {"is_dealt": {"what": CREATURE, "by": every(INSTANT_OR_SORCERY, YOURS, {"targets_only": {"permanent": CREATURE}}), "source": True, "aimed": True}},
        {"damage": {"amount": "that_much", "to": "each_opponent"}})]},
    "Quintorius, Loremaster": {"0a3176": [activated(
        [{"mana": "{1}{R}{W}"}, "tap", {"sacrifice": {"what": {"subtype": "Spirit"}}}],
        {"may_play": {"what": FIRST, "free": True, "only_cast": True, "bottom_after": True}},
        targets=[target({"card_in": {"zone": "exile", "filter": "exiled_with_this"}})])]},
    "Ratonhnhaké꞉ton": {
        "3084d7": [static("this", {"add_keyword": "hexproof"}, {"rule": "cant_be_blocked"}, **{"if": {"matches": ["this", {"not": "has_dealt_damage"}]}})],
        "05e875": [when(HITS_PLAYER, {"create_token": {"token": "1/1 black Assassin creature token with menace"}}, {"pick": {"from": "last", "all": True}}, {"when_you_do": body(
            {"put_onto_battlefield": {"what": FIRST}}, {"attach": {"what": "last", "to": "picked"}}, targets=[grave({"subtype": "Equipment"})])})]},
    "Unstable Glyphbridge": {"ac552d": [when(
        {"enters": "this"}, {"pick": {"who": "each_player", "chosen_by": "you", "from": {"each": every(
            CREATURE, {"power_at_most": 2}, {"controlled_by": "that_player"})}}},
        {"destroy": {"except": [{"each": CREATURE}, "last"]}}, **{"if": "was_cast"})]},
    "Sandswirl Wanderglyph": {
        "8ecebb": [when({"casts_spell": {"who": "opponent"}}, {"rules_for": {"rules": [
            {"cant_be_attacked": {"by": every(CREATURE, {"controlled_by": "that_player"}), "planeswalkers": True}}]}},
            **{"while": {"turn_of": "that_player"}})],
        "555e78": [rules({"cant_cast": {}}, who=players({"at_least": [{"happened": {
            "attacks_player": {"what": every(CREATURE, {"controlled_by": "whom"}), "whom": "you", "planeswalkers": True}}}, 1]}, "each_opponent"))]},
    "Master of the Wild Hunt": {"527b54": [activated(
        ["tap"], {"pick": {"from": {"each": every(CREATURE, {"subtype": "Wolf"}, {"not": "tapped"}, YOURS)}, "all": True}}, {"tap": "picked"},
        for_each("picked", {"damage": {"from": "that", "amount": {"power_of": "that"}, "to": FIRST}}),
        {"damage_shared": {"from": FIRST, "amount": {"power_of": FIRST}, "among": "picked", "by": {"controller_of": FIRST}}},
        targets=[permanent(CREATURE)])]},
    "Tablet of the Guilds": {
        "b00eea": [{"as_enters": [{"choose": {"what": "color", "count": 2}}]}],
        "06d16b": [when({"casts_spell": {"what": {"chosen": "color"}}}, {"gain_life": {"amount": {"plus": [
            {"if": {"is": {"all": [{"chose": c}, {"matches": ["that", {"color": c}]}]}, "then": 1, "else": 0}} for c in "WUBRG"]}}})]},
    "Grell Philosopher": {"080198": [when({"any_of": [{"enters": "this"}, UPKEEP]}, modify(
        {"each": every({"subtype": "Horror"}, YOURS)}, {"add_abilities_of": {"of": FIRST, "only": "activated", "mana_as": ["U", list("WUBRG")]}},
        until="end_of_turn"), targets=[permanent(ARTIFACT, THEIRS)])]},
    "Stick Together": {"a899ea": body(
        {"pick": {"who": "each_player", "from": {"each": every(CREATURE, {"controlled_by": "that_player"})}, "count": 4, "up_to": True, "limit": {
            "each_of": [{"subtype": t} for t in ("Cleric", "Rogue", "Warrior", "Wizard")]}}},
        {"controller_sacrifices": {"except": [{"each": CREATURE}, "last"]}})},
    "Zilortha, Strength Incarnate": {"181fea": [static(every(CREATURE, YOURS), {"rule": "lethal_by_power"})]},
    "Deification": {
        "b6a46a": [{"as_enters": [{"choose": {"what": {"creature_types": PLANESWALKER_TYPES}}}]}],
        "3dd44a": [static(every(WALKER, YOURS, {"chosen": "creature_type"}), {"add_keyword": "hexproof"})],
        "036aa1": [static(every(WALKER, YOURS, {"chosen": "creature_type"}), {"rule": "keeps_one_loyalty"}, **{"if": have(CREATURE)})]},
    "Hama Pashar, Ruin Seeker": {"04ff32": [ROOMS_AGAIN]},
    "Dungeon Delver": {"b31213": [static(every(CREATURE, "commander", {"owner": "you"}), {"add_ability": ROOMS_AGAIN})]},
    "The Temporal Anchor": {
        "d8615f": [when({"does": {"who": "you", "word": "puts cards on the bottom while scrying"}},
                        {"exile": {"bottom_cards": {"who": "you", "count": "that_much"}}})],
        "bec018": [rules({"may_play": {"from": "exile", "what": "exiled_with_this", "anyones": True}}, **{"if": "your_turn"})]},
    "Market Gnome": {"01b571": [when(
        {"does": {"what": "this", "word": "is exiled for crafting"}}, {"gain_life": {"amount": 1}}, {"draw": {}})]},
    "Koh, the Face Stealer": {
        "10b0b6": [when({"dies": every(CREATURE, "other", {"not": "token"})}, may({"exile": "that"}))],
        "d6b4f6": [activated([{"pay_life": 1}], {"pick": {"from": cards("exile", every("exiled_with_this", CREATURE), who="each_player")}},
                             {"note_objects": "picked"})],
        "d12cfc": [static("this", *({"add_abilities_of": {"of": "last_noted", "only": k}} for k in ("activated", "triggered")))]},
    "Sen Triplets": {"79f18e": [when(
        UPKEEP, {"rules_for": {"who": FIRST, "rules": [{"cant_cast": {}}, {"cant_activate": {"mana": True}}, "hand_revealed"]}},
        {"rules_for": {"rules": [{"may_play": {"from": "hand", "what": {"owned_by": {"now": FIRST}}, "anyones": True}}]}},
        targets=[target({"player": "opponent"})])]},
    "Edgar, Master Machinist": {"3bb4b9": [rules({"may_play": {
        "from": "graveyard", "what": ARTIFACT, "once": True, "gives": [{"enters_with": {"tapped": True}}]}}, **{"if": "your_turn"})]},
    "Skullbriar, the Walking Grave": {"8c49ab": [{"keeps_counters": {}}]},
    "Uba Mask": {
        "479cd8": [rules({"instead_of_draw": {"do": [{"exile": top(who="that_player")}, {"may_play": {
            "what": "last", "who": "that_player", "if": {"matches": [{"each": "this"}, "any"]}}}]}}, who="each_player")],
        "95e14e": []},
    "Niv-Mizzet Reborn": {"6a1f7b": [when(
        {"enters": "this"}, {"reveal": top(10)}, {"pick": {"from": "last", "all": True}}, {"note": "ten"},
        {"pick": {"from": top(10), "limit": {"each_of": [
            every({"color": a}, {"color": b}, *({"not": {"color": c}} for c in "WUBRG" if c not in a + b))
            for a, b in ("WU", "WB", "WR", "WG", "UB", "UR", "UG", "BR", "BG", "RG")]}, "what": {"where": {"all": equal(
                {"kinds": {"of": "whom", "what": "color"}}, 2)}}}},
        {"piles": ["picked", {"except": [top(10), "picked"]}]}, {"return_to_hand": "last"},
        {"put_on_library": {"what": "rest", "bottom": True, "random": True}})]},
    "Karplusan Minotaur": {
        "195798": [{"keywords": [{"cumulative_upkeep": [{"do": [{"flip_coins": {}}]}]}]}],
        "645783": [when({"flips_coin": {"won": False}}, {"damage": {"amount": 1, "to": FIRST}}, targets=[target("any_target", chosen_by="each_opponent")])]},
    "Symbiote Spider-Man": {"9e405d": [activated(
        [{"mana": "{2}{U/B}"}, "exile_this"], counters(FIRST), modify(FIRST, {"add_ability": when(
            HITS_PLAYER, {"pick": {"from": top("that_much")}}, {"return_to_hand": "picked"}, {"put_into_graveyard": "rest"})}, until="forever"),
        targets=[permanent(CREATURE, YOURS)], sorcery_speed=True, **{"from": "graveyard"})]},
    "Niko, Light of Hope": {
        "fe35ea": [when({"enters": "this"}, {"create_token": {"token": SHARD, "count": 2}})],
        "275ede": [activated(
            [{"mana": "{2}"}, "tap"], {"exile": FIRST}, {"become_copy": {"what": {"each": every({"subtype": "Shard"}, YOURS)}, "of": "moved", "until": {"until": {
                "step_begins": {"step": "end", "whose": "any"}}}}},
            {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"put_onto_battlefield": {"what": {"moved_to": "exile"}}}]}},
            targets=[permanent(CREATURE, YOURS, {"not": {"supertype": "legendary"}})])]},
    "Iroh, Tea Master": {"0e87f3": [when(COMBAT, may(
        {"give_control": {"what": SECOND, "to": FIRST}}, {"when_you_do": body(
            {"create_token": {"token": "1/1 white Ally creature token"}},
            counters("last", count={"count": every({"owner": "you"}, THEIRS)}))}),
        targets=[target({"player": "opponent"}), permanent(YOURS)])]},
    "Loki, Lord of Misrule": {"9e1965": [activated(
        [{"mana": "{U}"}, "tap"], {"become_copy": {"what": {"except": [{"each": every(CREATURE, YOURS)}, FIRST]}, "of": FIRST, "until": "end_of_turn",
                                                   "except": [{"remove_supertype": "legendary"}]}},
        targets=[permanent(CREATURE, YOURS)], sorcery_speed=True)]},
    "Lightstall Inquisitor": {"d244b6": [when({"enters": "this"}, for_each("each_opponent", {"pick": {
        "who": "that_player", "from": cards("hand", who="that_player")}}, {"exile": "picked"}, {"may_play": {
            "what": "last", "who": "that_player", "until": "forever", "plus": [{"mana": "{1}"}],
            "gives": [{"enters_with": {"tapped": True, "if": {"matches": ["this", LAND]}}}]}}))]},
    "Panoptic Mirror": {
        "6aa3ad": [activated([{"mana": "{X}"}, "tap"], {"pick": {"from": cards("hand", every(INSTANT_OR_SORCERY, MANA_VALUE_X)), "up_to": True}}, {"exile": "picked"})],
        "b3d23c": [when(UPKEEP, {"pick": {"from": cards("exile", "exiled_with_this", who="each_player"), "up_to": True}},
                        {"copy_cards": {"what": "picked"}}, {"cast": {"what": "last"}})]},
    "Ethereal Valkyrie": {"0fea3d": [when(
        {"any_of": [{"enters": "this"}, {"attacks": "this"}]}, {"draw": {}}, {"pick": {"from": cards("hand")}},
        {"exile_face_down": {"what": "picked", "seen_by": "you"}}, FORETOLD)]},
    "Tombstone Stairwell": {
        "ff36f2": [when({"step_begins": {"step": "upkeep", "whose": "any"}}, {"create_token": {
            "who": "each_player", "token": {"name": "Tombspawn", "types": ["creature"], "subtypes": ["Zombie"], "colors": ["B"], "power": 2, "toughness": 2,
                                            "keywords": ["haste"]},
            "count": {"count_sel": cards("graveyard", CREATURE, who="that_player")}}}, **{"if": {"matches": [{"each": "this"}, "any"]}})],
        "450717": [when({"any_of": [{"step_begins": {"step": "end", "whose": "any"}}, {"leaves": "this"}]},
                        modify({"each": "created_with_this"}, {"rule": "cant_be_regenerated"}), {"destroy": {"each": "created_with_this"}})]},
    "Mysterious Stranger": {"209f15": [when(
        {"enters": "this"}, {"exile": FIRST}, if_(
            {"at_least": [{"count_sel": "last"}, 2]}, {"pick": {"from": "last", "random": True}}, {"copy_cards": {"what": "picked"}}, {"cast": {"what": "last"}}),
        targets=[target({"card_in": {"zone": "graveyard", "filter": INSTANT_OR_SORCERY}}, min=WITH_SPELLS, max=WITH_SPELLS, limit={"different": "owner"})])]},
    "Celeborn the Wise": {"44f7bb": [when({"scries": "you"}, modify("this", {"add_pt": ["that_much", "that_much"]}))]},
    "Balthor the Defiled": {"f8ef41": [activated([{"mana": "{B}{B}{B}"}, "exile_this"], {"put_onto_battlefield": {
        "what": cards("graveyard", every(CREATURE, {"any_of": [{"color": "B"}, {"color": "R"}]}), who="each_player")}})]},
    "Giant Opportunity": {"46de11": body(pay(
        [{"sacrifice": {"what": {"subtype": "Food"}, "count": 2}}], {"create_token": {"token": "7/7 green Giant creature token"}},
        **{"else": [{"create_token": {"token": "Food", "count": 3}}]}))},
    "Call of the Death-Dweller": {"169bed": body(
        {"put_onto_battlefield": {"what": FIRST}}, {"pick": {"from": "last"}}, counters("picked", "deathtouch"),
        {"pick": {"from": {"together": ["picked", "rest"]}}}, counters("picked", "menace"),
        targets=[grave(CREATURE, min=0, max=2, limit={"total": {"of": "mana_value", "at_most": 3}})])},
    "Vulpine Harvester": {"f8d68d": [when({"attacks": every({"subtype": "Phyrexian"}, YOURS)}, if_(
        {"at_least": [{"power_of": "those"}, {"mana_value_of": FIRST}]}, {"put_onto_battlefield": {"what": FIRST}}), targets=[grave(ARTIFACT)], one_or_more=True)]},
    "Phyrexian Dreadnought": {"619de2": [when({"enters": "this"}, pay(
        [{"sacrifice": {"what": CREATURE, "power": 12}}], **{"else": [{"sacrifice_objects": "this"}]}))]},
    "Havengul Mystery": {
        "a5fc83": [when({"transforms": "this"}, {"put_onto_battlefield": {"what": FIRST}}, {"note_objects": "last"}, targets=[grave(CREATURE)])],
        "20e5db": [when({"leaves": {"is": "last_noted"}}, {"transform": "this"})]},
    "Ugin's Insight": {"0b12db": body({"scry": {"highest": {"among": MINE, "value": {"mana_value_of": "whom"}}}}, {"draw": {"count": 3}})},
    "Phytotitan": {"98b353": [when({"dies": "this"}, {"later": {
        "when": {"step_begins": {"step": "upkeep", "whose": "any"}}, "if": {"turn_of": {"owner_of": "this"}},
        "do": [{"put_onto_battlefield": {"what": "this", "tapped": True}}]}})]},
    "Visions of Phyrexia": {"f7e97b": [when(ENDS, {"create_token": {"token": "Powerstone", "tapped": True}}, **{"if": {"not": {"any_of": [
        happened_to({"casts_spell": {"what": {"cast_from": ["exile"]}}}, "you"), happened_to({"plays_land": {"from": ["exile"]}}, "you")]}}})]},
    "Gollum, Scheming Guide": {"6da5f7": [when(
        {"attacks": "this"}, {"pick": {"from": top(2), "all": True}}, {"put_on_library": {"what": "picked", "ordered": True}},
        {"choose": {"what": {"word": ["land", "nonland"]}}}, {"choose": {"what": {"player": "each_opponent"}}},
        if_({"chose": "land"}, guess(LAND), other=[guess(NOT_LAND)]))]},
    "Coveted Falcon": {
        "b643d8": [when({"attacks": "this"}, modify(FIRST, "gain_control", until="forever"), targets=[permanent({"owner": "you"}, {"not": YOURS})])],
        "a22502": [when({"turned_face_up": "this"}, {"give_control": {"what": SECOND, "to": FIRST}}, {"draw": {"count": {
            "count_sel": {"among": {"those": SECOND, "what": {"controlled_by": FIRST}}}}}},
            targets=[target({"player": "opponent"}), permanent(YOURS, min=0, max=99)])]},
    "Sensational Spider-Man": {"0bcc97": [when(
        {"attacks": "this"}, {"tap": FIRST}, counters(FIRST, "stun"), {"repeat": {"times": 3, "do": [
            {"pick": {"from": {"each": {"has_counter": "stun"}}, "up_to": True}}, {"remove_counters": {"from": "picked", "kind": "stun"}},
            if_({"at_least": [{"count_sel": "picked"}, 1]}, {"add_up": 1})]}},
        {"draw": {"count": {"added_up": "you"}}}, targets=[permanent(CREATURE, {"controlled_by": {"defending": "this"}})])]},
    "Guidelight Pathmaker": {"efc66a": [when({"enters": "this"}, may(
        {"pick": {"from": cards("library"), "what": ARTIFACT, "search": True, "reveal": True}},
        if_({"matches": ["picked", {"mana_value_at_most": 2}]}, {"put_onto_battlefield": {"what": "picked"}}, other=[{"return_to_hand": "picked"}]),
        {"shuffle": "you"}))]},
    "Belligerent Yearling": {"d4e94b": [when(
        {"enters": every({"subtype": "Dinosaur"}, "other", YOURS)}, may(modify("this", {"set_pt": [{"power_of": "that"}, None]}, until="end_of_turn")))]},
    "Scrambleverse": {"52963c": body(
        for_each({"each": NOT_LAND}, {"choose": {"what": {"player": "each_player"}, "random": True}}, {"give_control": {"what": "that", "to": "chosen_player"}}),
        {"untap": {"each": NOT_LAND}})},
    "Zurgo and Ojutai": {"a8df15": [when(
        {"deals_damage": {"source": every(DRAGON, YOURS), "to": "player_or_battle", "combat_only": True}}, {"pick": {"from": top(3)}}, {"return_to_hand": "picked"},
        {"put_on_library": {"what": "rest", "bottom": True, "ordered": True}},
        {"pick": {"from": "those", "up_to": True}}, {"return_to_hand": "picked"}, one_or_more=True)]},
    "Nahiri, the Lithomancer": {
        "436f79": [activated([{"loyalty": 2}], {"create_token": {"token": "1/1 white Kor Soldier creature token"}}, for_each("last", may(
            {"pick": {"from": {"each": every({"subtype": "Equipment"}, YOURS)}}}, {"attach": {"what": "picked", "to": "that"}})))],
        "64bffe": [activated([{"loyalty": -10}], {"create_token": {"token": {
            "name": "Stoneforged Blade", "types": ["artifact"], "subtypes": ["Equipment"], "colors": [], "keywords": ["indestructible", {"equip": [{"mana": "{0}"}]}],
            "abilities": [static("host", {"add_pt": [5, 5]}, {"add_keyword": "double_strike"})]}}})]},
    "Archfiend of Spite": {"69dfd0": [when(
        {"is_dealt": {"what": "this", "by": {"controller": "opponent"}, "source": True}}, {"pay": {
            "who": "that_player", "cost": [{"sacrifice": {"what": "any", "count": "that_much"}}], "then": [],
            "else": [{"lose_life": {"who": "that_player", "amount": "that_much"}}]}})]},
    "Vaevictis Asmadi, the Dire": {"da8e60": [when(
        {"attacks": "this"}, {"controller_sacrifices": FIRST}, for_each({"controller_of": "moved"}, {"reveal": top(who="that_player")}, if_(
            {"matches": [top(who="that_player"), PERMANENT_CARD]}, {"put_onto_battlefield": {"what": top(who="that_player")}})),
        targets=[permanent("any", max={"count_sel": "each_player"}, limit={"different": "controller"}, as_many_as_possible=True)])]},
    "The Animus": {
        "93e7fb": [when(ENDS, {"exile": FIRST}, counters("last", "memory"), targets=[target(
            {"card_in": {"zone": "graveyard", "filter": every(CREATURE, {"supertype": "legendary"})}}, min=0)])],
        "9bb723": [activated(["tap"], {"become_copy": {"what": FIRST, "of": SECOND, "until": "your_next_turn"}}, targets=[
            permanent(CREATURE, {"supertype": "legendary"}, YOURS), target({"card_in": {"zone": "exile", "filter": every(CREATURE, {"has_counter": "memory"})}})],
            sorcery_speed=True)]},
    "King Narfi's Betrayal": {
        "9366df": [when({"chapter": [1]}, {"mill": {"who": "each_player", "count": 4}}, for_each("each_player", {"pick": {
            "from": cards("graveyard", {"any_of": [CREATURE, WALKER]}, who="that_player"), "up_to": True}}, {"exile": "picked"}))],
        "1c3d44": [when({"chapter": [2, 3]}, {"may_play": {
            "what": cards("exile", "exiled_with_this", who="each_player"), "only_cast": True, "any_mana": "color"}})]},
    "Standstill": {"ae80d3": [when({"casts_spell": {"who": "any"}}, {"sacrifice_objects": "this"}, if_(
        {"at_least": [{"count_sel": "last"}, 1]}, {"draw": {"who": {"except": ["each_player", "that_player"]}, "count": 3}}))]},
    "Inside Information": {"edf16a": body(
        {"exile": top("x", who=FIRST)}, {"may_play": {"what": "last", "cost": [{"pay_life": {"mana_value_of": "this"}}]}}, targets=[target({"player": "opponent"})])},
    "Fblthp, Impossibly Lost": {"58e2b9": [when(
        {"deals_damage": {"source": "any", "to": "opponent", "combat_only": True}}, {"draw": {"count": 2}},
        if_({"not": {"at_least": [{"count_sel": cards("library")}, 1]}}, "win_game"), {"shuffle_into_library": "this"},
        one_or_more=True, players_too=True, **{"while": "your_turn"})]},
    "Convert to Slime": {
        "bfa866": body({"destroy": {"together": [FIRST, SECOND, {"target": 2}]}}, if_(
            {"at_least": [{"kinds": {"of": cards("graveyard"), "what": "card_type"}}, 4]}, {"create_token": {
                "token": "0/0 green Ooze creature token", "except": [{"set_pt": [{"mana_value_of": "moved"}, {"mana_value_of": "moved"}]}]}}),
            targets=[permanent(ARTIFACT, min=0), permanent(CREATURE, min=0), permanent(ENCHANTMENT, min=0)]),
        "90fdff": []},
    "Bloodspore Thrinax": {"02b6c4": [static(every(CREATURE, "other", YOURS), {"enters_with": {
        "counters": [["+1/+1", {"counters_on": {"on": "giver", "kind": "+1/+1"}}]]}})]},
    "Optimus Prime, Hero": {"1e08e0": [when({"dies": "this"}, {"put_onto_battlefield": {"what": "this", "transformed": True}})]},
    "Optimus Prime, Autobot Leader": {"83b2e8": [when({"attack_with": {}}, {"action": {"bolster": 2}}, modify("picked", {"add_keyword": "trample"}), {"later": {
        "when": {"deals_damage": {"source": {"is": "picked"}, "to": "player", "combat_only": True}}, "until": "end_of_turn",
        "do": [{"transform": "this"}]}})]},
    "Slurrk, All-Ingesting": {"6b3de3": [when(
        {"dies": every(CREATURE, YOURS, {"has_counter": "+1/+1"})}, counters({"each": every(CREATURE, YOURS, {"has_counter": "+1/+1"})}))]},
    "Martha Jones": {"b86e9a": [when({"sacrifices": {"what": {"subtype": "Clue"}}}, modify(
        {"together": ["this", FIRST]}, {"rule": "cant_be_blocked"}), targets=[permanent(CREATURE, "other", min=0)])]},
    "The Ur-Sphinx": {"0f7242": [when(
        {"attacks": every({"subtype": "Sphinx"}, YOURS)}, {"mill": {"who": "each_player", "count": {"count_sel": "those"}}}, {"pick": {"from": "last", "all": True}},
        for_each("each_player", {"cast": {"what": {"among": {"those": "picked", "what": {"owned_by": "that_player"}}}, "count": 1}}), one_or_more=True)]},
    "Power Sink": {"8f2105": body({"pay": {"who": {"controller_of": FIRST}, "cost": [{"mana": "{X}"}], "then": [], "else": [
        {"tap": {"each": every(LAND, "has_mana_ability", {"controlled_by": {"controller_of": FIRST}})}},
        {"lose_mana": {"controller_of": FIRST}}, {"counter": FIRST}]}}, targets=[target({"spell": "any"})])},
    "Curse of Bounty": {"4fc131": [when(attacks_player(CREATURE, "any"), {"untap": {"each": every(NOT_LAND, YOURS)}}, {"untap": {"each": every(
        NOT_LAND, {"controlled_by": players({"at_least": [{"count": every(CREATURE, {"controlled_by": "whom"}, {"attacking_player": "that_player"})}, 1]}, "each_opponent")})}},
        one_or_more=True, **{"while": {"are_among": ["that_player", "enchanted_player"]}})]},
    "Geth's Summons": {
        "62b179": body({"put_onto_battlefield": {"what": FIRST}}, {"put_onto_battlefield": {"what": SECOND, "yours": True}}, targets=[
            grave(CREATURE, min=0), target({"card_in": {"zone": "graveyard", "filter": every(CREATURE, {"owned_by": players(
                {"at_least": [{"player_counters": {"kind": "poison", "of": "whom"}}, 3]}, "each_opponent")})}}, min=0, max=99, limit={"different": "owner"})]),
        "828d11": []},
    "Thieves' Auction": {"ee960b": body({"exile": {"each": {"not": "token"}}}, {"repeat": {"times": {"count_sel": "last"}, "do": [
        for_each({"starting_with": "you"}, {"pick": {"who": "that_player", "from": cards("exile", "exiled_with_this", who="each_player")}},
                 {"put_onto_battlefield": {"what": "picked", "tapped": True, "under": "that_player"}})]}})},
    "Aphelia, Viper Whisperer": {"af4458": [activated([{"mana": "{4}{B}"}], {"emblem": {"until": "end_of_turn", "abilities": [when(
        {"deals_damage": {"source": every({"any_of": [{"subtype": "Gorgon"}, {"subtype": "Snake"}]}, YOURS), "to": "player", "combat_only": True}},
        {"lose_life": {"who": "that_player", "amount": {"half": {"of": {"life_of": "that_player"}, "rounded_up": True}}}}, one_or_more=True)]}})]},
    "Rootha, Mastering the Moment": {"14f016": [when(COMBAT, {"create_token": {
        "token": "0/0 blue and red Elemental creature token with flying and haste", "except": [{"set_pt": [CAST_HIGHEST, CAST_HIGHEST]}]}},
        **{"if": did({"casts_spell": {"what": INSTANT_OR_SORCERY}})})]},
    "Sphinx Ambassador": {"7fbaaf": [when(
        HITS_PLAYER, {"pick": {"from": cards("library", who="that_player"), "search": True}}, {"choose": {"what": {"name": "any"}, "who": "that_player"}},
        if_({"matches": ["picked", every(CREATURE, {"not": {"chosen": "name"}})]}, may({"put_onto_battlefield": {"what": "picked", "yours": True}})),
        {"shuffle": "that_player"})]},
    "Reality Acid": {"9e7cc1": [when({"leaves": "this"}, {"controller_sacrifices": "host"})]},
    "Eternity Vessel": {"9fd710": [when({"enters": every(LAND, YOURS)}, may({"set_life": {"to": {"counters_on": {"on": "this", "kind": "charge"}}}}))]},
    "Roar of the Fifth People": {"845eac": [when({"chapter": [2]}, modify("this", {"add_ability": static(every(CREATURE, YOURS), {
        "add_ability": activated(["tap"], {"add_mana": {"mana": ["{R}", "{G}", "{W}"]}})})}, until="forever"))]},
    "ED-E, Lonesome Eyebot": {"d32960": [when({"attack_with": {}}, counters("this", "quest"), **{"if": {"at_least": [
        {"count": every("attacking", YOURS)}, {"plus": [{"counters_on": {"on": "this", "kind": "quest"}}, 1]}]}})]},
    "Saheeli, Radiant Creator": {"aa3451": [when(COMBAT, pay([{"pay_counters": {"kind": "energy", "count": 3}}], {"when_you_do": body(
        {"create_copy": {"of": FIRST, "except": [{"set_pt": [5, 5]}, {"add_type": "artifact"}, {"add_type": "creature"}, {"add_keyword": "haste"}]}},
        {"later": {"when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"sacrifice_objects": "last"}]}}, targets=[permanent(YOURS)])}))]},
    "Twisted Sewer-Witch": {"453549": [when(
        {"enters": "this"}, {"create_token": {"token": "1/1 black Rat creature token with \"This token can't block.\""}},
        for_each({"each": every({"subtype": "Rat"}, YOURS)}, {"create_token": {"token": "Wicked Role token", "attached": "that"}}))]},
    "Garruk, Curse Breaker": {"c46190": [activated([{"loyalty": -4}], {"emblem": {"until": "your_next_turn", "abilities": [when(
        {"attacks_player": {"what": CREATURE, "whom": "opponent"}}, modify("those", {"add_pt": [2, 2]}, {"add_keyword": "trample"}), one_or_more=True)]}})]},
    "Special Move": {"6c526d": {"choose": 2, "modes": [
        {"targets": [permanent(ARTIFACT)], "effects": [{"destroy": FIRST}]},
        {"targets": [permanent(CREATURE, {"any_of": ["attacking", "blocking"]}, YOURS)], "effects": [counters(FIRST, count=2)]},
        {"targets": [permanent(CREATURE, YOURS), target("any_target", another=True)], "effects": [
            {"damage": {"from": FIRST, "amount": {"power_of": FIRST}, "to": SECOND}}, {"sacrifice_objects": FIRST}]}]}},
    "Clever Conjurer": {"21ed50": [activated(["tap"], {"untap": FIRST}, targets=[permanent({"not": {"named": "Clever Conjurer"}})], sorcery_speed=True)]},
    "Swooping Pteranodon": {"1ba47e": [when(
        {"enters": every({"subtype": "Dinosaur"}, {"keyword": "flying"}, YOURS)}, modify(FIRST, "gain_control"), {"untap": FIRST},
        modify(FIRST, {"add_keyword": "flying"}, {"add_keyword": "haste"}), {"pick": {"from": FIRST, "all": True}}, {"later": {
            "when": {"step_begins": {"step": "end", "whose": "any"}}, "targets": [permanent(LAND)],
            "do": [{"damage": {"from": FIRST, "amount": 3, "to": "picked"}}]}}, targets=[permanent(CREATURE, THEIRS)])]},
    "Fateful Handoff": {"a409f7": body(
        {"draw": {"count": {"mana_value_of": FIRST}}}, {"choose": {"what": {"player": "each_opponent"}}}, {"give_control": {"what": FIRST, "to": "chosen_player"}},
        targets=[permanent({"any_of": [ARTIFACT, CREATURE]}, YOURS)])},
    "Runo Stromkirk": {"4fcec3": [when(UPKEEP, {"look_at": top()}, may({"reveal": "last"}, if_(
        {"matches": ["last", every(CREATURE, {"mana_value_at_least": 6})]}, {"transform": "this"})))]},
    "Krothuss, Lord of the Deep": {"4eebca": [when({"attacks": "this"}, {"create_copy": {
        "of": FIRST, "count": {"if": {"is": {"matches": [FIRST, SEA_MONSTER]}, "then": 2, "else": 1}}, "tapped": True, "attacking": True}},
        targets=[permanent(CREATURE, "attacking", "other")])]},
    "Ob Nixilis of the Black Oath": {"2e3d66": [activated([{"loyalty": -8}], {"emblem": {"abilities": [activated(
        [{"mana": "{1}{B}"}, {"sacrifice": {"what": CREATURE}}], {"gain_life": {"amount": {"power_of": "paid"}}}, {"draw": {"count": {"power_of": "paid"}}})]}})]},
    "Denry Klin, Editor in Chief": {
        "7f3ea0": [{"as_enters": [{"choose": {"what": {"word": ["+1/+1", "first strike", "vigilance"]}}}, *[
            if_({"chose": k}, {"enter": {"counters": [[k, 1]]}}) for k in ("+1/+1", "first strike", "vigilance")]]}],
        "3ac11f": [when({"enters": every(CREATURE, YOURS, {"not": "token"})}, {"put_counters_of": {"of": "this", "on": "that"}},
                        **{"if": {"matches": ["this", "has_counters"]}})]},
    "Avalanche of Sector 7": {"788df2": [when({"activates": {"who": "opponent", "of": every(ARTIFACT, {"controlled_by": "that_player"})}},
                                             {"damage": {"amount": 1, "to": "that_player"}})]},
    "Candlekeep Inspiration": {"b83b3b": body(modify({"each": every(CREATURE, YOURS)}, {"set_pt": [CANDLES, CANDLES]}))},
    "Boxing Ring": {
        "53036b": [when({"enters": every(CREATURE, YOURS)}, {"fight": ["that", FIRST]}, targets=[permanent(
            CREATURE, {"not": YOURS}, {"mana_value_at_most": {"mana_value_of": "that"}}, {"mana_value_at_least": {"mana_value_of": "that"}}, min=0)])],
        "abcf47": [activated(["tap"], "create a Treasure token", **{"if": have(every(
            CREATURE, {"this_turn": {"does": {"what": "any", "word": "fights"}}}))})]},
    "Silver Scrutiny": {"0cb743": [{"card": {"ways": [{"name": "flash", "flash": True, "cost": [{"its_mana": {}}, {"x_at_most": 3}]}]}}]},
    "Elrond of the White Council": {"418e9f": [when(
        {"enters": "this"}, {"vote": {"for": {"words": ["fellowship", "aid"]}, "secret": True}},
        # Whoever votes twice may choose the same creature for both, so once is enough.
        {"pick": {"from": {"each": every(CREATURE, {"controlled_by": "that_player"})}, "who": {"voters": "fellowship"}}},
        modify("picked", "gain_control", {"combat": {"cant_attack": {"player": {"owner_of": "this"}}}}, until="forever"),
        {"repeat": {"times": {"votes": "aid"}, "do": [counters({"each": every(CREATURE, YOURS)})]}})]},
    "From Under the Floorboards": {"f7dd51": body(
        {"create_token": {"token": "Zombie 2/2 B", "tapped": True, "count": FLOOR}}, {"gain_life": {"amount": FLOOR}})},
    "Hand of Vecna": {
        "d52b20": [when({"step_begins": {"step": "begin_combat"}}, {"pick": {"from": {"each": {"any_of": [
            {"is": "host"}, every(CREATURE, YOURS, {"named": "Vecna"})]}}}}, modify("picked", {"add_pt": [IN_HAND, IN_HAND]}))],
        "822a5c": [{"keywords": [{"equip": [{"pay_life": IN_HAND}]}]}]},
    "Khorvath's Fury": {"6d6323": body(
        {"choose": {"what": {"player": "each_player"}, "count": 0, "or_more": True}},
        for_each(FRIENDS, {"discard": {"who": "that_player", "count": 999}},
                 {"draw": {"who": "that_player", "count": {"plus": [1, {"count_sel": "moved"}]}}}),
        for_each(FOES, {"damage": {"amount": {"hand_size_of": "that_player"}, "to": "that_player"}}))},
    "Thrasta, Tempest's Roar": {"e0ba83": [static("this", {"rule": "tramples_over_planeswalkers"})]},
    "Dragon's Approach": {"ec42d6": body(
        {"damage": {"amount": 3, "to": "each_opponent"}},
        pay([{"exile": {"what": {"named": "Dragon's Approach"}, "from": "graveyard", "count": 4}}], {"exile": "this"},
            {"search": {"what": every(CREATURE, DRAGON), "to": "battlefield"}}))},
    "Death in Heaven": {
        "9bfab3": [when({"chapter": [1, 2]}, {"mill": {"count": 2, "who": FIRST}}, {"exile": cards("graveyard", who=FIRST)}, targets=[target({"player": "any"})])],
        "2f87d5": [when({"chapter": [3]}, {"put_onto_battlefield": {
            "what": IN_ITS_MATERIALS, "yours": True,
            "face_down": [{"add_type": "artifact"}, {"set_creature_types": ["Cyberman"]}]}})]},
    "Estinien Varlineau": {"4ffa70": [when({"step_begins": {"step": "postcombat_main"}}, {"draw": {"count": BITTEN}}, {"lose_life": {"amount": BITTEN}})]},
    "Winds of Qal Sisma": {"facaa8": [], "5f6a16": body(if_(
        have(every(CREATURE, {"power_at_least": 4})),
        {"change_damage": {"how": {"from": every(CREATURE, {"controller": "opponent"}), "combat": True, "prevent": "that_much"}}},
        other=["prevent_all_combat_damage"]))},
    "Mutalith Vortex Beast": {"984d97": [when({"enters": "this"}, for_each("each_opponent", {"flip_coins": {
        "win": [{"draw": {}}], "lose": [{"damage": {"amount": 3, "to": "that_player"}}]}}))]},
    "Bygone Marvels": {"7eb55d": [when({"casts_spell": {"what": "this"}}, {"copy_spell": {"what": "this", "count": 2}}, **{
        "from": "stack", "if": {"at_least": [{"count_sel": cards("graveyard", PERMANENT_CARD)}, 8]}})]},
    "Elbrus, the Binding Blade": {"87e32e": [when({"deals_damage": {"source": "host", "to": "player", "combat_only": True}},
                                                 {"unattach": "this"}, {"transform": "this"})]},
    "Leather Armor": {"59c457": [activated([{"mana": "{0}"}], {"attach": {"what": "this", "to": FIRST}}, targets=[permanent(CREATURE, YOURS)],
                                          called="equip", sorcery_speed=True, once_per_turn=True)]},
    "Baba Lysaga, Night Witch": {"c2ddfd": [activated(
        ["tap", {"sacrifice": {"what": "any", "count": "x"}}, {"x_at_most": 3}],
        if_({"at_least": [{"kinds": {"of": "paid", "what": "card_type"}}, 3]}, {"lose_life": {"amount": 3, "who": "each_opponent"}},
            {"gain_life": {"amount": 3}}, {"draw": {"count": 3}}))]},
    "Assimilation Aegis": {"af53c2": [when(
        {"becomes_attached": {"what": "this", "to": CREATURE}}, {"pick": {"from": IN_ITS_MATERIALS}},
        if_({"all": [{"matches": ["this", {"attached_to": "that"}]}, {"at_least": [{"count_sel": "picked"}, 1]}]},
            {"become_copy": {"what": "that", "of": "picked", "until": {"while_it": {"has_attached": "this"}}}}))]},
    "Karai, Future of the Foot": {"f546b7": [when(
        HITS_PLAYER, if_({"all": [{"cast_as": "sneak"}, ENTERED_THIS_TURN]}, {"put_onto_battlefield": {"what": FIRST}}, other=[{"return_to_hand": FIRST}]),
        targets=[grave(CREATURE)])]},
    "Enduring Angel": {"f54e61": [rules({"instead_of_no_life": [{"transform": "this"}, if_(
        "done", {"set_life": {"who": "you", "to": 3}}, other=[{"set_life": {"who": "you", "to": 3}}, {"lose_game": "you"}])]})]},
    "Excava, the Risen Past": {"fb157d": [when({"attacks": "this"}, {"put_onto_battlefield": {
        "what": FIRST, "counters": [["finality", 1]], "gives": RISEN}},
        targets=[grave({"any_of": [ARTIFACT, CREATURE, every(ENCHANTMENT, {"not": {"subtype": "Aura"}})]}, {"mana_value_at_most": 3}, min=0)])]},
    "Tam, the Possibility": {"1bd732": [activated([{"mana": "{W}{U}{B}{R}{G}"}, "tap"], {"repeat": {
        "times": {"kinds": {"of": {"each": every(WALKER, YOURS)}, "what": "planeswalker_type"}}, "do": ["proliferate"]}})]},
    "Abstract Performance": {"6a527b": body(
        {"exile_face_down": {"what": top(4)}}, {"pick": {"from": "last", "all": True}}, {"exile": top(4)}, {"piles": ["last", "picked"]},
        {"choose": {"what": {"player": "each_opponent"}}}, {"choose_pile": {"who": "chosen_player", "face_down": "rest"}},
        {"put_into_graveyard": "last"}, {"pick": {"from": "rest", "all": True}}, {"look_at": "picked"},
        {"cast": {"what": "picked", "count": 1}}, {"return_to_hand": {"among": {"those": "picked", "what": {"in_zone": "exile"}}}})},
    "One with the Kami": {"9d6d2a": [when({"dies": {"any_of": [{"is": "host"}, every(CREATURE, YOURS, MODIFIED)]}},
                                          {"create_token": {"token": "Spirit 1/1 C", "count": {"power_of": "that"}}})]},
    "Sanctum Prelate": {"06f0c6": [{"as_enters": [{"choose": {"what": {"number": [0, 1000]}}}]}], "c371cc": [rules({"cant_cast": {"what": every(
        {"not": CREATURE}, {"mana_value_at_most": "chosen_number"}, {"mana_value_at_least": "chosen_number"})}}, who="each_player")]},
    "Nephalia Academy": {"b80c1e": [rules({"discards_on_library_for": "opponent"})]},
    "Kenessos, Priest of Thassa": {
        "996c69": [rules({"change_scry": {"plus": 1}})],
        "985af0": [activated([{"mana": "{3}{G/U}"}], {"look_at": top()}, {"pick": {"from": "last", "all": True}}, if_(
            {"matches": ["picked", every(CREATURE, SEA_MONSTER)]}, may({"put_onto_battlefield": {"what": "picked"}})),
            if_({"matches": ["picked", {"in_zone": "library"}]}, may({"put_on_library": {"what": "picked", "bottom": True}})))]},
    "Nashi, Searcher in the Dark": {"439a5d": [when(HITS_PLAYER, {"mill": {"count": "that_much"}}, {"pick": {
        "from": "last", "what": {"any_of": [{"supertype": "legendary"}, ENCHANTMENT]}, "count": 999, "up_to": True}}, {"return_to_hand": "last"},
        if_({"not": {"at_least": [{"count_sel": "moved"}, 1]}}, counters("this")))]},
    "Kolodin, Triumph Caster": {"b0dd5e": [when({"enters": every({"subtype": "Mount"}, YOURS)}, modify("that", {"mark": "saddled"}),
                                                {"does": {"what": "that", "word": "saddled"}})]},
    "Wolfcaller's Howl": {"54e02b": [when(UPKEEP, {"create_token": {"token": "Wolf 2/2 G", "count": {"count_sel": players(
        {"at_least": [{"hand_size_of": "whom"}, 4]}, "each_opponent")}}})]},
    "The Eleventh Doctor": {"7a8ee6": [when(HITS_PLAYER, {"pick": {"from": cards("hand"), "up_to": True}}, {"exile": "picked"},
                                            counters("last", "time", {"mana_value_of": "last"}), {"action": {"suspend": "last"}})]},
    "Bumi, King of Three Trials": {"e95528": [{"triggered": {"when": {"enters": "this"}, "do": {
        "choose": {"count_sel": cards("graveyard", {"subtype": "Lesson"})}, "at_least": 0, "modes": [
            body(counters("this", count=3)), body({"they_scry": {"who": FIRST, "count": 3}}, targets=[target({"player": "any"})]),
            body({"action": {"earthbend": {"what": FIRST, "number": 3}}}, targets=[permanent(LAND, YOURS)])]}}}]},
    "Monk Class": {"a89dad": [when(UPKEEP, {"exile": top()}, {"may_play": {
        "what": "last", "until": "forever", "only_cast": True, "if": did({"casts_spell": {}})}})]},
    "Desperate Plea": {"58962f": {"choose": 2, "at_least": 1, "modes": [
        body(if_({"at_least": [{"power_of": "paid"}, {"power_of": FIRST}]}, {"put_onto_battlefield": {"what": FIRST}}), targets=[grave(CREATURE)]),
        body({"destroy": FIRST}, targets=[permanent(CREATURE)])]}},
    "Let the Galaxy Burn": {"3e7bdc": body({"damage": {"amount": {"plus": ["x", 2]}, "to": {"each": every(
        CREATURE, {"not": {"this_turn": {"enters": "any"}}})}}})},
    "Dauntless Bodyguard": {
        "b6bfe2": [{"as_enters": [{"pick": {"from": {"each": every(CREATURE, "other", YOURS)}}}, {"note_objects": "picked"}]}],
        "01c2d4": [activated(["sacrifice_this"], modify({"each": "noted"}, {"add_keyword": "indestructible"}))]},
    "The Parting of the Ways": {"2efbde": [when({"chapter": [1]}, {"exile": top(5)}, for_each(
        {"among": {"those": "last", "what": NOT_LAND}}, counters("that", "time", {"mana_value_of": "that"}), {"action": {"suspend": "that"}}))]},
    "Weatherlight Compleated": {"632d6a": [when({"dies": every(CREATURE, YOURS)}, counters("this", "phyresis"), if_(
        {"at_least": [{"counters_on": {"on": "this", "kind": "phyresis"}}, 7]}, {"draw": {}}, other=[{"scry": 1}]))]},
    "Mishra's Command": {"74f547": {"choose": 2, "modes": [
        body({"pick": {"who": FIRST, "from": cards("hand", who=FIRST), "count": "x", "up_to": True}}, {"discard_cards": "picked"},
             {"draw": {"who": FIRST, "count": {"count_sel": "moved"}}}, targets=[target({"player": "any"})]),
        body({"damage": {"amount": "x", "to": FIRST}}, targets=[permanent(CREATURE)]),
        body({"damage": {"amount": "x", "to": FIRST}}, targets=[permanent(WALKER)]),
        body(modify(FIRST, {"add_pt": ["x", 0]}, {"add_keyword": "haste"}), targets=[permanent(CREATURE)])]}},
    "Lizard, Connors's Curse": {"72b9b7": [when({"enters": "this"}, modify(
        FIRST, "lose_all_abilities", {"set_types": ["creature"]}, {"set_creature_types": ["Lizard"]}, {"set_colors": ["G"]}, {"set_pt": [4, 4]}, until="forever"),
        targets=[permanent(CREATURE, "other", min=0)])]},
    "Stalking Leonin": {
        "868204": [when({"enters": "this"}, {"choose": {"what": {"player": "each_opponent"}, "secret": True}})],
        "4d8afb": [activated([{"do": [{"reveal_choice": "this"}]}], if_({"matches": [FIRST, {"controlled_by": "chosen_player"}]}, {"exile": FIRST}), targets=[
            permanent(CREATURE, {"attacking_player": "you"})], only_once=True, **{"if": {"at_least": [{"count_sel": "chosen_player"}, 1]}})]},
    "Missy": {  # Chaos only ensues where there are planes.
        "2115e8": [when(ENDS, for_each("each_opponent", may(
            for_each({"each": every(ARTIFACT, CREATURE, YOURS)}, {"damage": {"amount": 1, "to": "that_player", "from": "that"}}),
            who="that_player", villainous=True, otherwise=[{"draw": {}}])))]},
    "Mind Funeral": {"2edca7": body({"dig_until": {"who": FIRST, "until": LAND, "count": 4}}, {"put_into_graveyard": "dug"}, targets=[target({"player": "opponent"})])},
    "Lord Jyscal Guado": {"65e311": [when({"step_begins": {"step": "end", "whose": "any"}}, {"action": "investigate"}, **{
        "if": did({"gets_counters": {"what": CREATURE, "by": "you"}})})]},
    "She-Hulk, Wallbreaker": {"793500": [when({"becomes_blocked": every({"subtype": "Hero"}, YOURS)}, counters(
        "that", count={"count": every(CREATURE, {"blocks": "that"})}))]},
    "Dack Fayden, Helping Hand": {"56d0c5": [when(
        {"enters": "this"}, {"dig_until": {"until": CREATURE, "count": {"count_sel": "each_opponent"}}},
        {"put_onto_battlefield": {"what": {"among": {"those": "dug", "what": CREATURE}}}}, {"pick": {"from": "last", "all": True}}, {"shuffle": "you"},
        modify("picked", {"combat": "goaded"}, until="forever"),
        for_each("picked", {"choose": {"what": {"player": players({"not": {"at_least": [{"count_sel": {"among": {
            "those": "picked", "what": {"controlled_by": "whom"}}}}, 1]}}, "each_opponent")}}}, {"give_control": {"what": "that", "to": "chosen_player"}}))]},
    "Living Breakthrough": {"b4d743": [when({"casts_spell": {}}, {"rules_for": {"who": "each_opponent", "until": "your_next_turn", "rules": [
        {"cant_cast": {"what": every({"mana_value_at_most": {"mana_value_of": "that"}}, {"mana_value_at_least": {"mana_value_of": "that"}})}}]}})]},
    "Call Damage Control": {"587eed": {"choose": 2, "at_least": 0, "modes": [
        body({"return_to_hand": FIRST}, targets=[grave(f)]) for f in (ARTIFACT, CREATURE, ENCHANTMENT, LAND)]}},
    "Mogg Assassin": {"67319a": [activated(["tap"], {"flip_coins": {"win": [{"destroy": FIRST}], "lose": [{"destroy": SECOND}]}}, targets=[
        permanent(CREATURE, {"controller": "opponent"}), permanent(CREATURE, chosen_by={"controller_of": FIRST})])]},
    "Heroic Feast": {"b3c162": [when({"gains_life": "you"}, counters(FIRST), targets=[permanent(CREATURE, YOURS, min=0, max="that_much")])]},
    "Hildibrand Manderville": {"8b24b1": [when({"dies": "this"}, {"may_play": {
        "what": "this", "only_cast": True, "spell": {"subtype": "Adventure"}, "until": "end_of_your_next_turn"}})]},
    "Scarlet Witch, Chaotic Avenger": {"753eb9": [when(HITS_PLAYER, {"look_at": top(2)}, {"exile_face_down": {"what": "last", "seen_by": "you"}}, {"cast": {
        "what": cards("exile", "exiled_with_this", who="each_player"), "count": 1, "spell": {"any_of": [{"subtype": "Hero"}, {"not": CREATURE}]}}})]},
    "The Apprentice's Folly": {"4397c5": [when({"chapter": [1, 2]}, {"create_copy": {"of": FIRST, "except": [
        {"remove_supertype": "legendary"}, {"add_subtype": "Reflection"}, {"add_keyword": "haste"}]}}, targets=[permanent(
            CREATURE, YOURS, {"not": "token"}, {"not": {"shares": {"what": "name", "with": {"each": every("token", YOURS)}}}})])]},
    "Ghost of Ramirez DePietro": {"a3d5d1": [when(HITS_PLAYER, {"return_to_hand": FIRST}, targets=[target({"card_in": {
        "zone": "graveyard", "filter": {"this_turn": {"any_of": [{"discards": "any"}, {"moves": {"what": "any", "from": "library", "to": "graveyard"}}]}}}}, min=0)])]},
    "Winter, Cynical Opportunist": {"fe60a2": [when(ENDS, pay([{"exile": {"what": "any", "from": "graveyard", "until": {
        "at_least": [{"kinds": {"of": "last", "what": "card_type"}}, 4]}}}], {"pick": {"from": "paid", "what": PERMANENT_CARD}},
        {"put_onto_battlefield": {"what": "picked", "counters": [["finality", 1]]}}))]},
    "Northampton Farm": {"78e27c": [activated(
        [{"mana": "{2}"}, "tap", "sacrifice_this"], {"pick": {"from": IN_ITS_MATERIALS}},
        {"return_to_hand": cards("exile", every("exiled_with_this", {"not": {"is": "picked"}}), who="each_player")},
        {"put_onto_battlefield": {"what": "picked", "yours": True}})]},
    "Sivriss, Nightmare Speaker": {"d3c646": [activated(
        ["tap", {"sacrifice": {"what": {"any_of": [every(CREATURE, "other"), ARTIFACT]}}}], for_each("each_opponent", {"mill": {"count": 1}}, {
            "pay": {"who": "that_player", "cost": [{"pay_life": 3}], "else": [{"return_to_hand": "moved"}]}}))]},
    "Timothar, Baron of Bats": {"2e956f": [when(
        {"dies": every({"subtype": "Vampire"}, "other", YOURS, {"not": "token"})}, pay([{"mana": "{1}"}], {"exile": "that"}, if_(
            "done", {"note_objects": "last"}, {"create_token": {"token": "Bat 1/1 B flying"}},
            {"exiled_with": {"what": "last_noted", "with": "last"}}, modify("last", {"add_ability": when(
                HITS_PLAYER, {"sacrifice_objects": "this"}, {"put_onto_battlefield": {"what": cards(
                    "exile", "exiled_with_this", who="each_player"), "tapped": True}})}, until="forever"))))]},
    "Watcher of Hours": {"c70983": [when({"loses_counters": {"what": "this", "kind": "time"}}, {"surveil": 1}, each_counter=True, **{"from": "exile"})]},
    "The Foretold Soldier": {"51ce67": [when({"deals_damage": {"source": "this", "to": "anything"}}, {"exile_face_down": {"what": "this", "seen_by": {"owner_of": "this"}}}, {"may_play": {
        "what": "last", "cost": [{"mana": "{1}{G}"}], "by": "foretell", "later": True, "until": "forever", "only_cast": True}})]},
    "Trench Behemoth": {"39ce88": [when({"enters": every(LAND, YOURS)}, {"later": {
        "when": {"step_begins": {"step": "begin_combat", "whose": "any"}}, "every": True, "until": {"end_of_next_turn_of": {"controller_of": FIRST}},
        "if": {"all": [{"turn_of": {"controller_of": FIRST}}, {"not": {"matches": [FIRST, {"marked": "was told to attack"}]}}]},
        "do": [modify(FIRST, {"rule": "must_attack"}, {"mark": "was told to attack"}, until="end_of_combat")]}}, targets=[permanent(CREATURE, THEIRS)])]},
    "Arcbound Tracker": {"b11757": [when({"casts_spell": {}}, counters("this"), **{"while": did({"casts_spell": {}}, 2)})]},
    "Mornsong Aria": {"c4017a": [rules({"draw_limit": 0}, who="each_player"), {"change_life_gain": {"who": "any", "times": 0}}], "22fa45": [when(
        {"step_begins": {"step": "draw", "whose": "any"}}, {"lose_life": {"amount": 3, "who": "that_player"}},
        {"search": {"who": "that_player", "what": "any", "to": "hand"}})]},
    "Draco": {"2d7fc1": [when(UPKEEP, {"pay": {"cost": "{2}", "times": {"plus": [5, {"times": [-1, {"kinds": {
        "of": {"each": every(LAND, YOURS)}, "what": "basic_land_type"}}]}]}, "else": [{"sacrifice_objects": "this"}]}})]},
    "Aspiring Champion": {"778f00": [when(HITS_PLAYER, {"sacrifice_objects": "this"}, if_(
        "done", {"dig_until": {"until": CREATURE}}, {"put_onto_battlefield": {"what": {"among": {"those": "dug", "what": CREATURE}}}},
        {"pick": {"from": "last", "all": True}}, {"shuffle": "you"}, if_({"matches": ["picked", {"subtype": "Demon"}]}, {"damage": {
            "amount": {"power_of": "picked"}, "to": "each_opponent", "from": "picked"}})))]},
    "Bronze Bombshell": {"799b4b": [when({"state": {"not": {"matches": ["this", {"owner": "you"}]}}}, {"sacrifice_objects": "this"}, if_(
        "done", {"damage": {"amount": 7, "to": "you"}}))]},
    "Vesuvan Drifter": {"f6e205": [when({"step_begins": {"step": "begin_combat", "whose": "any"}}, may({"reveal": top()}, if_(
        {"matches": ["last", CREATURE]}, {"become_copy": {"of": "last", "except": [{"add_keyword": "flying"}], "until": "end_of_turn"}})))]},
    "Isildur's Fateful Strike": {"5d3bb7": body({"destroy": FIRST}, if_(
        {"at_least": [{"hand_size_of": {"controller_of": FIRST}}, 5]}, {"pick": {
            "who": {"controller_of": FIRST}, "from": cards("hand", who={"controller_of": FIRST}), "count": {"plus": [{"hand_size_of": {"controller_of": FIRST}}, -4]}}},
        {"exile": "picked"}), targets=[permanent(CREATURE)])},
    "Captain America, Team Leader": {"960fa0": [when({"enters": every({"subtype": "Hero"}, "other", YOURS)}, modify(
        "that", {"add_keyword": "vigilance"}, {"add_keyword": "haste"}), counters({"together": ["that", "this"]}))]},
    "Mistbind Clique": {"b0b1bc": [when({"does": {"what": "this", "word": "champions"}}, {"tap": {"each": every(LAND, {"controlled_by": FIRST})}},
                                        targets=[target({"player": "any"})])]},
    "Dwarven Scorcher": {"68b059": [activated(["sacrifice_this"], may(
        {"damage": {"amount": 2, "to": {"controller_of": FIRST}}}, who={"controller_of": FIRST},
        otherwise=[{"damage": {"amount": 1, "to": FIRST}}]), targets=[permanent(CREATURE)])]},
    "Lucy MacLean, Positively Armed": {"9c8398": [when(
        {"enters": "token"}, may({"does": {"who": "you", "word": "does it this turn"}}, {"create_copy": {"of": "that", "who": FIRST}}, if_(
            {"are_among": [FIRST, "each_opponent"]}, {"draw": {}})),
        targets=[target({"player_who": {"one_of": {"except": ["each_player", {"controller_of": "that"}]}}})],
        **{"if": {"not": did({"does": {"who": "you", "what": "this", "word": "does it this turn"}})}})]},
    "Mysterio, Master of Illusion": {"bb7f89": [when({"enters": "this"}, {"create_token": {
        "token": "Illusion Villain 3/3 U", "count": {"count": every({"subtype": "Villain"}, YOURS, {"not": "token"})}}},
        {"later": {"when": {"leaves": "this"}, "do": [{"exile": "last"}]}})]},
    "Boreas Charger": {"3c4a5a": [when(
        {"leaves": "this"}, {"choose": {"what": {"player": players({"at_least": [
            {"count": every(LAND, {"controlled_by": "whom"})}, {"plus": [{"count": every(LAND, YOURS)}, 1]}]}, "each_opponent")}}},
        if_("done", {"pick": {"from": cards("library"), "what": {"subtype": "Plains"}, "search": True, "up_to": True, "count": {"plus": [
            {"count": every(LAND, {"controlled_by": "chosen_player"})}, {"times": [-1, {"count": every(LAND, YOURS)}]}]}}},
            {"reveal": "last"}, {"pick": {"from": "last"}}, {"put_onto_battlefield": {"what": "last", "tapped": True}}, {"return_to_hand": "rest"},
            {"shuffle": "you"}))]},
    "Smoke Spirits' Aid": {"4c8e69": body(for_each(FIRST, {"create_token": {"attached": "that", "token": {
        "name": "Smoke Blessing", "types": ["enchantment"], "subtypes": ["Aura"], "colors": ["R"], "enchant": CREATURE, "abilities": [when(
            {"dies": "host"}, {"damage": {"amount": 1, "to": {"controller_of": "that"}}}, "create a Treasure token")]}}}),
        targets=[permanent(CREATURE, min=0, max="x")])},
    "Increasing Confusion": {"a1b86d": body({"mill": {"who": FIRST, "count": {"if": {
        "is": {"matches": ["this", {"cast_from": ["graveyard"]}]}, "then": {"times": [2, "x"]}, "else": "x"}}}}, targets=[target({"player": "any"})])},
    "Garth One-Eye": {"449023": [{"activated": {"cost": ["tap"], "do": {"unchosen": "ever", "modes": [
        body({"copy_named": n}, {"cast": {"what": "last", "free": False}})
        for n in ("Disenchant", "Braingeyser", "Terror", "Shivan Dragon", "Regrowth", "Black Lotus")]}}}]},
    "Flickerform": {"ce6fe5": [activated(
        [{"mana": "{2}{W}{W}"}], {"pick": {"from": {"each": every({"subtype": "Aura"}, {"attached_to": "host"})}, "all": True}}, {"exile": "picked"},
        {"exile": "host"}, {"later": {"when": EACH_END_STEP, "do": [{"put_onto_battlefield": {"what": "last"}}, if_(
            "done", {"put_onto_battlefield": {"what": "picked", "attached_to": "last"}})]}})]},
    "Aloy, Savior of Meridian": {"213362": [when({"attack_with": {"what": every(ARTIFACT, CREATURE)}}, {"action": {"discover": {
        "greatest": {"of": "those", "what": "power"}}}})]},
    "Fabrication Foundry": {"4aacfc": [activated(
        [{"mana": "{2}{W}"}, "tap", {"exile": {"what": every(ARTIFACT, "other"), "from": "battlefield", "until": {"all": [
            {"at_least": [{"count_sel": "last"}, 1]}, {"at_least": [{"mana_value_of": "last"}, "x"]}]}}}],
        {"put_onto_battlefield": {"what": FIRST}}, targets=[grave(ARTIFACT, {"mana_value_at_most": "x"})], sorcery_speed=True)]},
    "Identity Thief": {"ccb847": [when({"attacks": "this"}, may({"exile": FIRST}, if_(
        "done", {"become_copy": {"of": "last", "until": "end_of_turn"}},
        {"later": {"when": EACH_END_STEP, "do": [{"put_onto_battlefield": {"what": "last"}}]}})), targets=[permanent(CREATURE, "other", {"not": "token"})])]},
    "Curse of Surveillance": {"01a670": [when(
        {"step_begins": {"step": "upkeep", "whose": "any"}}, {"draw": {"who": FIRST, "count": {"count": every(
            {"subtype": "Curse"}, {"attached_to": "enchanted_player"})}}},
        targets=[target({"player_who": {"one_of": {"except": ["each_player", "enchanted_player"]}}}, min=0, max=99)], **{"while": {"turn_of": "enchanted_player"}})]},
    "Alacrian Armory": {"08f837": [when(
        {"step_begins": {"step": "begin_combat"}},
        if_({"matches": [FIRST, {"subtype": "Mount"}]}, modify(FIRST, {"mark": "saddled"}), {"does": {"what": FIRST, "word": "saddled"}}),
        if_({"matches": [FIRST, {"subtype": "Vehicle"}]}, modify(FIRST, {"add_type": "artifact"}, {"add_type": "creature"})),
        targets=[permanent({"any_of": [{"subtype": "Mount"}, {"subtype": "Vehicle"}]}, YOURS, min=0)])]},
    "Pyretic Charge": {"c90c78": body(
        {"discard": {"count": 999}}, modify({"each": every(CREATURE, YOURS)}, {"add_pt": [{"count_sel": "moved"}, 0]}), {"draw": {"count": 4}})},
    "Stillness in Motion": {"d750e9": [when(UPKEEP, {"mill": {"count": 3}}, if_(
        {"not": {"at_least": [{"count_sel": cards("library")}, 1]}}, {"exile": "this"}, {"pick": {"from": cards("graveyard"), "count": 5}},
        {"put_on_library": {"what": "picked", "ordered": True}}))]},
    "Wheel of Potential": {"4aa6be": [], "263a7c": body(
        {"get_counters": {"kind": "energy", "count": 3}}, {"pay": {"cost": [{"pay_counters": {"kind": "energy", "count": "x"}}]}},
        for_each("each_player", may({"exile": cards("hand", who="that_player")}, if_(
            {"all": [{"at_least": ["x", 7]}, {"are_among": ["that_player", "you"]}]}, {"may_play": {"what": "last", "until": "end_of_your_next_turn"}}),
            {"draw": {"who": "that_player", "count": "x"}}, who="that_player")))},
    "Maralen of the Mornsong": {"6cd6d5": [rules({"draw_limit": 0}, who="each_player")]},
    "Jace, Cunning Castaway": {
        "532d17": [activated([{"loyalty": 1}], {"emblem": {"until": "end_of_turn", "abilities": [when({"deals_damage": {
            "source": every(CREATURE, YOURS), "to": "player", "combat_only": True}}, {"draw": {}}, {"discard": {}}, one_or_more=True)]}})],
        "d32ea3": [activated([{"loyalty": -5}], {"create_copy": {"of": "this", "count": 2, "except": [{"remove_supertype": "legendary"}]}})]},
    "The Serpent Society": {"918a40": [{"keywords": [{"ward": [{"do": [{"poison": {"count": 5}}]}]}]}]},
    "Ozox, the Clattering King": {"496a3f": [when({"dies": "this"}, {"create_token": {"token": {
        "name": "Jumblebones", "supertypes": ["legendary"], "types": ["creature"], "subtypes": ["Skeleton"], "colors": ["B"], "power": 2, "toughness": 1,
        "abilities": [static("this", {"rule": "cant_block"}), when({"leaves": "this"}, {"return_to_hand": FIRST}, targets=[
            grave({"named": "Ozox, the Clattering King"})])]}}})]},
    "Indominus Rex, Alpha": {"9718ee": [{"as_enters": [
        {"pick": {"from": cards("hand"), "what": CREATURE, "any_number": True}}, {"discard_cards": "picked"}, *[
            if_({"at_least": [those({"keyword": k}), 1]}, {"enter": {"counters": [[k.replace("_", " "), 1]]}}) for k in (
                "flying", "first_strike", "double_strike", "deathtouch", "hexproof", "haste", "indestructible", "lifelink", "menace", "reach",
                "trample", "vigilance")]]}]},
    "Fearless Swashbuckler": {"21e8b0": [when({"attack_with": {}}, {"draw": {"count": 3}}, {"discard": {"count": 2}}, **{
        "while": {"all": [have(every({"subtype": "Pirate"}, "attacking")), have(every({"subtype": "Vehicle"}, "attacking"))]}})]},
    "Ignis Scientia": {"67f0d7": [activated([{"mana": "{1}{G}{U}"}, "tap"], {"exile": FIRST}, if_(
        {"at_least": [those(CREATURE), 1]}, "create a Food token"), targets=[target({"card_in": {"zone": "graveyard", "filter": "any"}})])]},
    "Portent of Calamity": {"720d41": body(
        {"reveal": top("x")}, {"pick": {"from": "last", "up_to": True, "count": 9, "limit": {"each_of": [{"type": t} for t in (
            "artifact", "battle", "creature", "enchantment", "instant", "kindred", "land", "planeswalker", "sorcery")]}}},
        {"put_into_graveyard": "rest"}, {"exile": "picked"}, if_({"at_least": [{"count_sel": "moved"}, 4]}, {"cast": {"what": "picked", "count": 1}}),
        {"return_to_hand": {"among": {"those": "picked", "what": {"in_zone": "exile"}}}})},
    "Deceiver of Form": {"ff4f10": [when(
        {"step_begins": {"step": "begin_combat"}}, {"reveal": top()}, {"pick": {"from": "last", "all": True}}, if_({"matches": ["picked", CREATURE]}, may({
            "become_copy": {"what": {"each": every(CREATURE, YOURS, "other")}, "of": "picked", "until": "end_of_turn"}})),
        may({"put_on_library": {"what": "picked", "bottom": True}}))]},
    "Rootcoil Creeper": {"277a0a": [activated([{"mana": "{G}{U}"}, "tap", "exile_this"], {"return_to_hand": FIRST}, targets=[target({"card_in": {
        "zone": "exile", "filter": every({"has_keyword": "flashback"}, {"owner": "you"})}})])]},
    "Heirloom Epic": {"d477e8": [activated([{"one_of": [[{"mana": "{4}"}], *[
        [*([{"mana": f"{{{4 - n}}}"}] if n < 4 else []), {"tap_others": {"what": CREATURE, "count": n}}] for n in (1, 2, 3, 4)]]}, "tap"], {"draw": {}}, sorcery_speed=True)]},
    "Argentum Masticore": {"0290c7": [when(UPKEEP, pay([{"discard": {}}], {"when_you_do": body({"destroy": FIRST}, targets=[permanent(
        NOT_LAND, {"controller": "opponent"}, {"mana_value_at_most": {"mana_value_of": "paid"}})])}, **{"else": [{"sacrifice_objects": "this"}]}))]},
    "Night Soil": {"8a0c5a": [activated([{"mana": "{1}"}, {"put": {
        "what": CREATURE, "count": 2, "from": "graveyard", "to": "exile", "anyones": True}}, "same_owner"], {"create_token": {"token": "Saproling 1/1 G"}})]},
    "Rootpath Purifier": {"060f9b": [static(every(LAND, YOURS), {"add_supertype": "basic"}), static(
        every(LAND, {"owner": "you"}), {"add_supertype": "basic"}, **{"in": ["library"]})]},
    "The Fourth Doctor": {"06ac5a": [rules({"may_play": {"from": "library", "what": HISTORIC, "once": True, "then": ["create a Food token"]}})]},
    "Fealty to the Realm": {
        "a753f5": [static("host", {"controlled_by": players({"has_title": {"who": "whom", "title": "monarch"}})})],
        "d447e5": [static("host", {"rule": "must_attack"}, {"combat": {"cant_attack": {"player": "you"}}})]},
    "Indomitable Creativity": {"3192b8": body(
        {"destroy": FIRST}, {"pick": {"from": "moved", "all": True}}, for_each(
            "picked", {"dig_until": {"who": {"controller_of": "that"}, "until": {"any_of": [ARTIFACT, CREATURE]}}},
            {"exile": {"among": {"those": "dug", "what": {"any_of": [ARTIFACT, CREATURE]}}}}),
        {"put_onto_battlefield": {"what": cards("exile", "exiled_with_this", who="each_player")}}, {"shuffle": {"controller_of": "picked"}},
        targets=[permanent({"any_of": [ARTIFACT, CREATURE]}, min="x", max="x")])},
    "The Lunar Whale": {"457c65": [rules({"may_play": {"from": "library"}}, **{"if": did({"attacks": "this"})})]},
    "Myr Superion": {"ae7e05": [{"only_mana_from": {"from": "creature"}}]},
    "Signal the Clans": {"921df3": body(
        {"pick": {"from": cards("library"), "what": CREATURE, "search": True, "count": 3, "up_to": True, "reveal": True}},
        if_({"at_least": [{"kinds": {"of": "last", "what": "name"}}, 3]}, {"pick": {"from": "last", "random": True}}, {"return_to_hand": "last"}),
        {"shuffle": "you"})},
    "Baron Helmut Zemo": {"303a70": [activated(
        [{"exile": {"what": {"color": "B"}, "from": "graveyard", "until": {"at_least": [{"mana_symbols": {"of": "last", "colors": ["B"]}}, 15]}}}],
        {"copy_cards": {"what": "paid"}}, {"cast": {"what": "last", "count": 3}}, called="boast", once_per_turn=True, **{
            "if": {"matches": ["this", {"this_turn": {"attacks": "any"}}]}})]},
    "Willowdusk, Essence Seer": {"306abe": [activated([{"mana": "{1}"}, "tap"], counters(FIRST, count={"if": {
        "is": {"at_least": [{"total_of": {"gains_life": "you"}}, {"total_of": {"loses_life": "you"}}]},
        "then": {"total_of": {"gains_life": "you"}}, "else": {"total_of": {"loses_life": "you"}}}}), targets=[permanent(CREATURE, "other")], sorcery_speed=True)]},
    "You Cannot Pass!": {"1e3ec2": body({"destroy": FIRST}, targets=[permanent(CREATURE, {"this_turn": {"any_of": [
        {"blocks_one": {"who": every(CREATURE, {"supertype": "legendary"})}}, {"blocked_by": {"who": every(CREATURE, {"supertype": "legendary"})}}]}})])},
    "Talent of the Telepath": {"03cf17": [], "c231bd": body(
        {"reveal": top(7, FIRST)}, {"pick": {"from": "last", "all": True}}, {"cast": {"what": "picked", "spell": INSTANT_OR_SORCERY, "count": {"if": {
            "is": {"at_least": [{"count_sel": cards("graveyard", INSTANT_OR_SORCERY)}, 2]}, "then": 2, "else": 1}}}},
        {"put_into_graveyard": {"among": {"those": "picked", "what": {"in_zone": "library"}}}}, targets=[target({"player": "opponent"})])},
    "Flesh Reaver": {"612a09": [when({"any_of": [{"deals_damage": {"source": "this", "to": "creature"}}, {"deals_damage": {"source": "this", "to": "opponent"}}]},
                                     {"damage": {"amount": "that_much", "to": "you"}})]},
    "Brazen Cannonade": {"a96ad2": [when(
        {"step_begins": {"step": "postcombat_main"}}, {"exile": top()}, {"may_play": {"what": "last", "until": "end_of_combat_on_your_next_turn"}},
        **{"if": did({"attack_with": {}})})]},
    "Inversion Behemoth": {"a3fc37": [when({"step_begins": {"step": "begin_combat"}}, modify(FIRST, "switch_pt"), targets=[permanent(CREATURE, min=0, max=99)])]},
    "Hostile Hostel": {
        "b1b966": [activated([{"mana": "{1}"}, "tap", {"sacrifice": {"what": CREATURE}}], counters("this", "soul"), if_(
            {"at_least": [{"counters_on": {"on": "this", "kind": "soul"}}, 3]}, {"remove_all_counters": {"from": "this", "kind": "soul"}},
            {"transform": "this"}, {"untap": "this"}), sorcery_speed=True)]},
    "Creeping Inn": {
        "8427b6": [when({"attacks": "this"}, may(
            {"pick": {"from": cards("graveyard", CREATURE)}}, {"exile": "picked"}, if_(
                {"at_least": [{"count_sel": "moved"}, 1]}, {"lose_life": {"who": "each_opponent", "amount": {"count_sel": IN_ITS_MATERIALS}}},
                {"gain_life": {"amount": {"count_sel": IN_ITS_MATERIALS}}})))]},
    "Island Sanctuary": {"2fbcb5": [rules({"instead_of_draw": {"optional": True, "do": [{"rules_for": {"rules": [{"cant_be_attacked": {"by": {
        "not": {"any_of": [{"has_keyword": "flying"}, {"keyword": {"landwalk": {"subtype": "Island"}}}]}}}}], "until": "your_next_turn"}}]}}, **{
            "if": {"all": ["your_turn", {"during": ["draw"]}]}})]},
    "Mavinda, Students' Advocate": {"278234": [activated(
        [{"mana": "{0}"}], {"may_play": {"what": FIRST, "only_cast": True, "exile_after": True}},
        {"rules_for": {"rules": [{"change_cost": {"spells": {"was": FIRST}, "by": 8}}, {"change_cost": {
            "spells": {"was": FIRST}, "targets": every(CREATURE, YOURS), "by": -8}}], "until": "end_of_turn"}},
        targets=[grave(INSTANT_OR_SORCERY)], once_per_turn=True)]},
    "Archon of the Wild Rose": {"fae191": [static(
        every(CREATURE, "other", YOURS, {"has_attached": every({"subtype": "Aura"}, YOURS)}), {"set_pt": [4, 4]}, {"add_keyword": "flying"})]},
    "Oskar, Rubbish Reclaimer": {"fd4e57": [when({"discards_one": {"who": "you", "what": NOT_LAND}}, {"cast": {"what": "that", "free": False}})]},
    "Typhoid Mary, Fractured": {"22e114": mary(body("create a Treasure token"), body({"draw": {}}), body(
        {"lose_life": {"who": "each_opponent", "amount": 2}}, {"gain_life": {"amount": 2}}))},
    "Strategic Betrayal": {"28e725": body(
        {"pick": {"who": FIRST, "from": {"each": every(CREATURE, {"controlled_by": FIRST})}}}, {"exile": {"together": ["picked", cards("graveyard", who=FIRST)]}},
        targets=[target({"player": "opponent"})])},
    "Catapult Fodder": {"f6c225": [when({"step_begins": {"step": "begin_combat"}}, {"transform": "this"}, **{
        "if": {"at_least": [{"count": every(CREATURE, YOURS, "more_toughness_than_power")}, 3]}})]},
    "Mages' Contest": {"075ea2": body(
        {"add_up": 1}, {"repeat": {"do": [
            {"note": "the bid stands"},
            for_each({"controller_of": FIRST}, may(
                {"choose": {"who": "that_player", "what": {"number": [{"plus": [{"added_up": "you"}, 1]}, {"plus": [{"added_up": "you"}, 20]}]}}},
                {"add_up": {"plus": ["chosen_number", {"times": [-1, {"added_up": "that_player"}]}]}}, {"note": "topped"}, who="that_player")),
            if_({"chose": "topped"}, {"note": "the bid stands"}, may(
                {"choose": {"what": {"number": [{"plus": [{"added_up": {"controller_of": FIRST}}, 1]}, {"plus": [{"added_up": {"controller_of": FIRST}}, 20]}]}}},
                {"add_up": {"plus": ["chosen_number", {"times": [-1, {"added_up": "you"}]}]}}, "again"))]}},
        if_({"at_least": [{"added_up": "you"}, {"added_up": {"controller_of": FIRST}}]},
            {"lose_life": {"amount": {"added_up": "you"}}}, {"counter": FIRST},
            other=[{"lose_life": {"who": {"controller_of": FIRST}, "amount": {"added_up": {"controller_of": FIRST}}}}]),
        targets=[target({"spell": "any"})])},
    "Goblin Charbelcher": {"6e1711": [activated([{"mana": "{3}"}, "tap"], {"dig_until": {"until": LAND}}, {"damage": {"amount": {"if": {
        "is": {"matches": ["last", {"subtype": "Mountain"}]}, "then": {"times": [2, {"count_sel": "rest"}]}, "else": {"count_sel": "rest"}}}, "to": FIRST}},
        {"put_on_library": {"what": "dug", "bottom": True, "ordered": True}}, targets=[target("any_target")])]},
    "Kusari-Gama": {"3637ee": [when({"is_dealt": {"what": every(CREATURE, "blocking"), "by": "host"}}, {"damage": {"amount": "that_much", "to": {
        "each": every(CREATURE, {"controlled_by": {"controller_of": "that"}}, {"not": {"is": "that"}})}}})]},
    "Chandra, Fire of Kaladesh": {
        "fefdca": [activated(["tap"], {"damage": {"amount": 1, "to": FIRST}}, if_(
            {"at_least": [{"greatest": {"of": "this", "what": "damage_dealt"}}, 3]}, {"exile": "this"}, {"put_onto_battlefield": {"what": "last", "transformed": True}}),
            targets=[target({"any_of": [{"player": "any"}, {"permanent": WALKER}]})])]},
    "Chandra, Roaring Flame": {
        "844e7d": [activated([{"loyalty": -7}], {"damage": {"amount": 6, "to": "each_opponent"}}, {"emblem": {"who": "damaged", "abilities": [
            when(UPKEEP, {"damage": {"amount": 3, "to": "you"}})]}})]},
    "Strict Proctor": {"6b7508": [when({"causes_trigger": {"by": {"enters": "any"}, "of_any": True}}, {"pay": {
        "who": {"controller_of": "that"}, "cost": "{2}", "else": [{"counter": "that"}]}})]},
    "Invisible Woman, Sue Storm": {"419fc3": [when(
        {"gets_counters": {"what": every("other", {"subtype": "Hero"}, YOURS), "kind": "+1/+1", "by": "you"}}, may("create a 0/4 colorless Wall creature token with defender"),
        one_or_more=True)]},
    "Boltbender": {"52105b": [when({"turned_face_up": "this"}, {"pick": {"from": {"on_stack": {"any_of": [{"spell": "any"}, {"ability": "any"}]}}, "any_number": True}},
                                   {"new_targets": "picked"})]},
    "Thief of Blood": {"ed8c29": [{"as_enters": [{"remove_all_counters": {"from": {"each": "any"}}}, {"enter": {"counters": [["+1/+1", "counters_removed"]]}}]}]},
    "Dragon Cultist": {"483d5f": [static(every(CREATURE, "commander", {"owner": "you"}), {"add_ability": when(
        ENDS, "create a 4/4 red Dragon creature token with flying", **{"if": {"at_least": [{"greatest": {"of": {"objects_of": {
            "deals_damage": {"source": YOURS, "to": "anything"}}}, "what": "damage_dealt"}}, 5]}})})]},
    "Invasion of Arcavios": {"4c95f3": [when({"enters": "this"}, {"pick": {"from": {"together": [
        cards("library"), cards("graveyard"), cards("outside")]}, "what": INSTANT_OR_SORCERY, "search": True, "library_optional": True, "reveal": True}},
        {"return_to_hand": "last"}, {"shuffle": "searched"})]},
    "Brazen Bluff": {"a7b0e5": body(may({"exile": FIRST}, who={"controller_of": FIRST}, otherwise=[
        {"cast": {"what": cards("hand", every(NOT_LAND, {"not": CREATURE})), "count": 1, "spell": {"not": CREATURE}}}]),
        targets=[target({"spell": every({"not": CREATURE}, THEIRS)})])},
    "Rashmi and Ragavan": {"fe8149": [when(
        {"casts_spell": {}}, {"exile": top(1, FIRST)}, {"pick": {"from": "last", "all": True}}, "create a Treasure token",
        {"cast": {"what": "picked", "spell": {"mana_value_at_most": {"plus": [{"count": every(ARTIFACT, YOURS)}, -1]}}}},
        {"may_play": {"what": {"among": {"those": "picked", "what": {"in_zone": "exile"}}}, "only_cast": True}},
        targets=[target({"player": "opponent"})], nth=1, **{"while": "your_turn"})]},
    "Infectious Curse": {"521837": [{"change_cost": {"spells": "any", "targets_these": "enchanted_player", "by": -1}}]},
    "Overseer of Vault 76": {"002775": [when({"step_begins": {"step": "begin_combat"}}, pay([{"remove_counters": {"kind": "quest", "count": 3, "from": "any"}}], {
        "when_you_do": body(counters({"each": every(CREATURE, YOURS)}), modify({"each": every(CREATURE, YOURS)}, {"add_keyword": "vigilance"}))}))]},
    "Deadly Cover-Up": {"721d4a": body(
        {"destroy": {"each": CREATURE}}, if_(
            {"paid": "additional"}, {"pick": {"from": cards("graveyard", who="each_opponent")}}, {"exile": "picked"}, for_each(
                "last", {"pick": {"from": {"together": [cards(z, who={"owner_of": "that"}) for z in ("graveyard", "hand", "library")]},
                                  "what": {"shares": {"what": "name", "with": "that"}}, "search": True, "any_number": True}}, {"exile": "last"},
                {"shuffle": {"owner_of": "that"}}, {"draw": {"who": {"owner_of": "that"}, "count": those({"in_zone": "hand"})}})))},
    "River Song": {
        "9ec385": [rules("draws_from_bottom")],
        "cb1d04": [when({"any_of": [{"scries": "opponent"}, {"surveils": "opponent"}, {"searches_library": "opponent"}]},
                        counters("this"), {"damage": {"amount": {"power_of": "this"}, "to": "that_player"}})]},
    "Leaf-Crowned Elder": {"444717": [when(UPKEEP, may({"look_at": top()}, if_(
        {"matches": ["last", {"shares": {"what": "creature_type", "with": "this"}}]}, may({"reveal": "last"}, {"cast": {"what": "last", "play": True}}))))]},
    "Jadzi, Oracle of Arcavios": {
        "6da77d": [when({"casts_spell": {"what": INSTANT_OR_SORCERY, "copies": True}}, {"reveal": top()}, if_(
            {"matches": ["last", LAND]}, {"put_onto_battlefield": {"what": "last"}}, other=[{"cast": {"what": "last", "cost": [{"mana": "{1}"}]}}]))]},
    "Journey to the Oracle": {
        "92230a": body({"pick": {"from": cards("hand"), "what": LAND, "any_number": True}}, {"put_onto_battlefield": {"what": "picked"}}, if_(
            {"at_least": [{"count": every(LAND, YOURS)}, 8]}, pay([{"discard": {}}], {"return_to_hand": "this"})))},
    "Nacatl War-Pride": {
        "5f4aec": [static("this", {"combat": {"must_be_blocked": "any"}}, {"combat": {"max_blockers": 1}})],
        "3c48e5": [when({"attacks": "this"}, {"create_copy": {"of": "this", "count": {"count": every(CREATURE, {"controlled_by": "that_player"})}, "tapped": True,
                                                              "attacking": True}},
                        {"later": {"when": EACH_END_STEP, "do": [{"exile": "last"}]}})]},
    "Extraordinary Journey": {
        "62fd0f": [when({"enters": "this"}, {"exile": FIRST}, for_each("last", {"may_play": {"what": "that", "who": {"owner_of": "that"}, "until": "forever"}}),
                        targets=[permanent(CREATURE, min=0, max="x")])],
        "2a99bf": [when({"any_of": [
            {"moves": {"what": every(CREATURE, {"not": "token"}), "from": "exile", "to": "battlefield"}},
            {"enters": every(CREATURE, {"not": "token"}, {"cast_from": ["exile"]})}]}, {"draw": {}}, one_or_more=True, once_per_turn=True)]},
    "Tolsimir, Midnight's Light": {"3eff6d": [when({"attacks": every({"subtype": "Wolf"}, YOURS)}, modify(
        FIRST, {"combat": {"must_block": "that"}}, until="end_of_combat"), targets=[permanent(CREATURE, THEIRS)], **{"while": {"matches": ["this", "attacking"]}})]},
    "Smoldering Egg": {"a3124a": [when({"casts_spell": {"what": INSTANT_OR_SORCERY}}, counters("this", "ember", SPENT_ON_IT), if_(
        {"at_least": [{"counters_on": {"on": "this", "kind": "ember"}}, 7]}, {"remove_all_counters": {"from": "this", "kind": "ember"}}, {"transform": "this"}))]},
    "Leori, Sparktouched Hunter": {"f7f7ec": [when(HITS_PLAYER, {"choose": {"what": {"creature_types": PLANESWALKER_TYPES}}}, {"emblem": {
        "until": "end_of_turn", "abilities": [when({"activates": {"of": every(WALKER, {"chosen": "creature_type"}), "not_mana": True}}, {"copy_spell": {"what": "that"}})]}})]},
    "Wildgrowth Archaic": {"981f9e": [when({"casts_spell": {"what": CREATURE}}, modify(
        "that", {"enters_with": {"counters": [["+1/+1", "that_much"]]}}, until="forever"), amount=COLORS_ON_IT)]},
    "Hogaak, Arisen Necropolis": {"b5afa1": [{"only_mana_from": {"from": "nothing"}}]},
    "Rhoda, Geist Avenger": {"b69f16": [when({"tapped_not_to_attack": every(CREATURE, THEIRS)}, counters("this"))]},
    "Valiant Changeling": {"718846": [{"change_cost": {"spells": "this", "by": {"if": {
        "is": {"at_least": [{"kinds": {"of": {"each": every(CREATURE, YOURS)}, "what": "creature_type"}}, 5]}, "then": -5,
        "else": {"times": [-1, {"kinds": {"of": {"each": every(CREATURE, YOURS)}, "what": "creature_type"}}]}}}}}]},
    "Radiant Performer": {"7e4391": [when(
        {"enters": "this"}, {"copy_spell": {"what": FIRST, "new_targets": False, "aimed_at": {"except": [
            {"together": [{"each": "any"}, "each_player"]}, {"targets_of": FIRST}]}}},
        targets=[target({"any_of": [{k: every("single_target", {"any_of": [
            {"targets_only": {"permanent": "any"}}, {"targets_only": {"player": "any"}}]})} for k in ("spell", "ability")]})], **{"if": {"cast_from": "hand"}})]},
    "Avatar Destiny": {"f55129": [when(
        {"dies": "host"}, {"mill": {"count": {"power_of": "that"}}}, {"pick": {"from": "last", "what": CREATURE, "up_to": True}},
        {"return_to_hand": "this"}, {"put_onto_battlefield": {"what": "picked", "yours": True}})]},
    "Primeval Spawn": {"347966": [when({"leaves": "this"}, {"exile": top(10)}, {"cast": {"what": "last", "total_mana_value": 10}})]},
    "Cass, Hand of Vengeance": {"d0165f": [when(
        {"dies": every(CREATURE, YOURS, {"any_of": [{"has_attached": {"subtype": "Aura"}}, {"has_attached": {"subtype": "Equipment"}}]})},
        {"pick": {"from": {"among": {"those": {"became": {"attached_to": "that"}}, "what": every({"subtype": "Aura"}, {"owner": "you"}, {"in_zone": "graveyard"})}}, "any_number": True}},
        {"put_onto_battlefield": {"what": "picked", "attached_to": FIRST}},
        {"pick": {"from": {"among": {"those": {"attached_to": "that"}, "what": every({"subtype": "Equipment"}, {"in_zone": "battlefield"})}}, "any_number": True}},
        {"attach": {"what": "picked", "to": FIRST}}, targets=[permanent(CREATURE)])]},
    "Draugr Necromancer": {"54762a": [rules({"may_play": {
        "from": "exile", "what": every(NOT_LAND, {"owner": "opponent"}, {"has_counter": "ice"}), "anyones": True, "any_mana": "snow"}})]},
    "Wonderscape Sage": {"67015b": [activated(["tap", {"return": {"what": LAND}}], {"draw": {}}, if_(
        {"not": {"matches": ["paid", NONBASIC_LAND_TYPES]}}, {"discard": {}}))]},
    "Step Between Worlds": {"6f22eb": body(may(
        {"shuffle_into_library": {"together": [cards("hand", who="that_player"), cards("graveyard", who="that_player")]}}, {"draw": {"who": "that_player", "count": 7}},
        who="each_player"), {"exile": "this"})},
    "Eye of Duskmantle": {"72a700": [rules(
        {"may_play": {"from": "graveyard", "what": every(LAND, SURVEILLED)}},
        {"may_play": {"from": "graveyard", "what": every(NOT_LAND, SURVEILLED), "cost": [{"pay_life": {"mana_value_of": "this"}}]}})]},
    "Surrounded by Orcs": {"7c0d9a": body({"action": {"amass": {"number": 3, "word": "Orc", "token": "Orc Army 0/0 B"}}}, {"mill": {
        "who": FIRST, "count": {"power_of": "picked"}}}, targets=[target({"player": "any"})])},
    "Stunning Reversal": {"4e53f0": body({"rules_for": {"rules": [{"instead_of_losing": {"once": True, "do": [
        {"draw": {"count": 7}}, {"set_life": {"who": "you", "to": 1}}]}}], "until": "end_of_turn"}}), "3e5114": body({"exile": "this"})},
    "Dimir Machinations": {"931fca": body(
        {"look_at": top(3, FIRST)}, {"pick": {"from": "last", "any_number": True}}, {"exile": "picked"}, {"put_on_library": {"what": "rest", "ordered": True}},
        targets=[target({"player": "any"})])},
    "Aerith Rescue Mission": {"ccbcd5": {"choose": 1, "modes": [
        body({"create_token": {"token": "Hero 1/1 C", "count": 3}}),
        body({"tap": FIRST}, {"pick": {"from": FIRST}}, counters("picked", "stun"), targets=[permanent(CREATURE, min=0, max=3)])]}},
    "Sinister Concierge": {"fb5465": [when({"dies": "this"}, may({"exile": "this"}, if_(
        {"at_least": [{"count_sel": "last"}, 1]}, counters("last", "time", 3), {"action": {"suspend": "last"}},
        {"exile": FIRST}, counters("last", "time", 3), {"action": {"suspend": "last"}})), targets=[permanent(CREATURE, min=0)])]},
    "The Wedding of River Song": {"575d27": body(for_each(
        {"together": ["you", FIRST]}, {"draw": {"who": "that_player", "count": 2}}, may(
            {"pick": {"who": "that_player", "from": cards("hand", NOT_LAND, who="that_player")}}, {"exile": "picked"},
            counters("last", "time", {"mana_value_of": "last"}), {"action": {"suspend": "last"}}, who="that_player")), targets=[target({"player": "opponent"})]), "e3ff3c": body("time travel")},
    "The Borg Queen": {"4c4ab7": [when({"any_of": [{"enters": "this"}, {"attacks": "this"}]}, {"dig_until": {"who": FIRST, "until": CREATURE, "exile": True}},
        {"put_onto_battlefield": {"what": "last", "yours": True, "counters": [["+1/+1", 1]], "gives": [
            {"add_type": "artifact"}, {"add_type": "creature"}, {"set_creature_types": ["Borg"]}]}},
        {"put_on_library": {"what": "rest", "bottom": True, "random": True}}, targets=[target({"player": "opponent"})])]},
    "Legate Lanius, Caesar's Ace": {"c798ac": [when({"enters": "this"}, {"sacrifice": {"who": "each_opponent", "what": CREATURE, "count": {
        "share": {"of": {"count_sel": cards("battlefield", CREATURE, who="whom")}, "parts": 10, "rounded_up": True}}}})]},
    "Katara's Reversal": {"3842ea": body(
        {"counter": FIRST}, {"untap": SECOND}, targets=[target({"any_of": [{"spell": "any"}, {"ability": "any"}]}, min=0, max=4),
                                                        permanent({"any_of": [ARTIFACT, CREATURE]}, min=0, max=4)]), "e9aad2": []},
    "Prowl, Stoic Strategist": {
        "5b7f43": [when({"attacks": "this"}, {"exile": FIRST}, for_each("last", {"may_play": {"what": "that", "who": {"owner_of": "that"}, "until": "forever"}}),
                        targets=[permanent("other", "tapped", {"any_of": [CREATURE, {"subtype": "Vehicle"}]}, min=0)])],
        "068552": [when({"any_of": [{"casts_spell": {"who": "any", "what": "was_exiled_with_this"}}, {"plays_land": {"who": "any", "what": "was_exiled_with_this"}}]},
                        {"draw": {}}, {"transform": "this"})]},
    "Sheltering Ancient": {"b063f4": [{"keywords": [{"cumulative_upkeep": [{"add_counters": {"kind": "+1/+1", "on": every(CREATURE, THEIRS), "anyones": True}}]}]}]},
    "Stardew Valley": {"fe11e3": [activated(
        [{"mana": "{3}"}, "tap"], {"draw": {}}, {"choose": {"what": {"player": {"except": ["each_player", "you"]}}}},
        may({"give_control": {"what": FIRST, "to": "chosen_player"}}, who="chosen_player"), targets=[permanent(YOURS)], sorcery_speed=True)]},
    "Gideon Jura": {"8bb6a3": [activated([{"loyalty": 2}], modify(
        {"each": every(CREATURE, {"controlled_by": FIRST})}, {"combat": {"must_attack": {"permanent": "this"}}}, until={"next_turn_of": FIRST}),
        targets=[target({"player": "opponent"})])]},
    "Blim, Comedic Genius": {"d0aa19": [when(HITS_PLAYER, {"give_control": {"what": FIRST, "to": "that_player"}}, *[for_each("each_player", {do: {
        "who": "that_player", n: {"count": every({"controlled_by": "that_player"}, {"not": {"owned_by": "that_player"}})}}}) for do, n in (
            ("lose_life", "amount"), ("discard", "count"))], targets=[permanent(YOURS)])]},
    "Millicent, Restless Revenant": {"d6c38e": [when({"any_of": [{"dies": THIS_OR_SPIRIT}, {"deals_damage": {
        "source": THIS_OR_SPIRIT, "to": "player", "combat_only": True}}]}, "create a 1/1 white Spirit creature token with flying")]},
    "The Beast, Deathless Prince": {"b6d20f": [when(
        {"deals_damage": {"source": CREATURE, "to": "player", "combat_only": True}}, {"untap": "this"}, {"draw": {}}, **{
            "while": {"are_among": ["that_player", {"owner_of": "that"}]}})]},
    "Vault 21: House Gambit": {"2ef399": [when({"chapter": [3]}, {"pick": {"from": cards("hand", NOT_LAND), "count": 5, "up_to": True, "reveal": True}}, {
        "create_token": {"token": "Treasure", "count": those({"shares": {"what": "mana_value", "with": "picked", "another": True}}, "picked")}})]},
    "Lonis, Genetics Expert": {"cff146": [when(
        {"gets_counters": {"what": "this", "kind": "+1/+1"}}, {"repeat": {"times": "that_much", "do": [{"action": "investigate"}]}}, one_or_more=True)]},
    "Bioshift": {"9bfe67": body({"move_counters": {"from": FIRST, "to": SECOND, "kind": "+1/+1", "up_to": True}}, targets=[
        permanent(CREATURE), permanent(CREATURE, {"controlled_by": {"controller_of": FIRST}}, another=True)])},
    "Thermal Flux": {"81a4d0": {"choose": 1, "modes": [body(
        modify(FIRST, change), {"later": {"when": {"step_begins": {"step": "upkeep", "whose": "any"}}, "do": [{"draw": {}}]}}, targets=[permanent(which)])
        for which, change in (({"not": {"supertype": "snow"}}, {"add_supertype": "snow"}), ({"supertype": "snow"}, {"remove_supertype": "snow"}))]}, "fec6a2": []},
    "Manascape Refractor": {"bdce98": [{"any_mana": {"any": "color", "on": {"ability": "this"}}}]},
    "Ian Malcolm, Chaotician": {"4312f0": [rules({"may_play": {
        "from": "exile", "what": every(NOT_LAND, "exiled_with_this", {"not": {"owned_by": WHOSE_TURN}}), "anyones": True, "once": True, "any_mana": "type"}},
        who=WHOSE_TURN)]},
    "Araumi of the Dead Tide": {"3892c6": [activated(
        ["tap", {"exile": {"from": "graveyard", "count": {"count_sel": "each_opponent"}}}], modify(FIRST, {"add_keyword": {"encore": [{"its_mana": {}}]}}),
        targets=[grave(CREATURE)])]},
    "Crafty Cutpurse": {"4dc343": [when({"enters": "this"}, {"emblem": {"until": "end_of_turn", "abilities": [{"change_tokens": {"who": "opponent", "yours": True}}]}})]},
    "Apple of Eden, Isu Relic": {"cd73c2": [activated(
        ["tap", {"pay_life": 4}, "sacrifice_this"], {"exile_face_down": {"what": cards("hand", who=FIRST), "seen_by": "you"}},
        {"may_play": {"what": "last", "any_mana": "type"}}, {"later": {"when": {"any_of": [
            {"casts_spell": {"what": "was_exiled_with_this"}}, {"plays_land": {"what": "was_exiled_with_this"}}]}, "do": [{"draw": {"who": {"owner_of": "that"}}}],
            "until": "end_of_turn", "every": True}},
        {"later": {"when": EACH_END_STEP, "do": [{"return_to_hand": {"among": {"those": "last", "what": {"in_zone": "exile"}}}}]}},
        targets=[target({"player": "opponent"})], sorcery_speed=True)]},
    "Jinxed Choker": {
        "8b8b01": [when(ENDS, {"give_control": {"what": "this", "to": FIRST}}, counters("this", "charge"), targets=[target({"player": "opponent"})])],
        "cf303f": [activated([{"mana": "{3}"}], may(counters("this", "charge"), otherwise=[{"remove_counters": {"from": "this", "kind": "charge", "count": 1}}]))]},
    "Cut Propulsion": {"6c46f5": body({"damage": {"amount": {"if": {
        "is": {"matches": [FIRST, {"keyword": "flying"}]}, "then": {"times": [2, {"power_of": FIRST}]}, "else": {"power_of": FIRST}}}, "to": FIRST, "from": FIRST}},
        targets=[permanent(CREATURE)])},
    "Obsidian Charmaw": {"200a2a": [{"change_cost": {"spells": "this", "by": {"times": [-1, {"count": every(LAND, THEIRS, {"could_produce": "C"})}]}}}]},
    "The Last Ronin's Technique": {"0b8b06": body(if_(
        {"cast_as": "sneak"}, {"create_token": {"token": TURTLE_GHOST, "count": 3, "tapped": True, "attacking": True}},
        other=[{"create_token": {"token": TURTLE_GHOST, "count": 3}}]))},
    "Bounding Felidar": {"dfc865": [when(
        {"attacks": "this"}, counters({"each": every(CREATURE, "other", YOURS)}), {"gain_life": {"amount": {"count": every(CREATURE, "other", YOURS)}}},
        **{"while": {"matches": ["this", {"marked": "saddled"}]}})]},
    "Teferi's Reproach": {"f7a34b": body(
        for_each(FIRST, {"rules_for": {"rules": ["cant_gain_life", "cant_lose_life", {"protection": "any"}], "until": "your_next_turn"}}, as_them=True),
        {"phase_out": {"what": {"each": every(NOT_LAND, {"controlled_by": FIRST})}}}, targets=[target({"player": "opponent"})]), "3e5114": body({"exile": "this"})},
    "Icingdeath, Frost Tyrant": {"ea95c3": [when({"dies": "this"}, {"create_token": {"token": {
        "name": "Icingdeath, Frost Tongue", "supertypes": ["legendary"], "types": ["artifact"], "subtypes": ["Equipment"], "colors": ["W"],
        "keywords": [{"equip": "{2}"}], "abilities": [static("host", {"add_pt": [2, 0]}), when(
            {"attacks": "host"}, {"tap": FIRST}, targets=[permanent(CREATURE, {"controlled_by": "that_player"})])]}}})]},
    "The Seventh Doctor": {"d98db6": [when(
        {"attacks": "this"}, {"pick": {"from": cards("hand")}}, {"choose": {"who": "that_player", "what": {"word": ["greater", "not greater"]}}}, if_(
            {"any_of": [{"all": [{"chose": "greater"}, {"not": GREATER}]}, {"all": [{"chose": "not greater"}, GREATER]}]}, {"cast": {"what": "picked", "count": 1}}),
        if_({"not": {"matches": ["last", {"in_zone": "stack"}]}}, {"action": "investigate"}))]},
    "Aragorn, Company Leader": {
        "893a80": [when({"ring_tempts": "you"}, {"choose": {"what": {"word": HIS_COUNTERS}}}, *[if_({"chose": k}, counters("this", k)) for k in HIS_COUNTERS],
                        **{"if": {"at_least": [{"count": every("ring_bearer", "other", YOURS)}, 1]}})],
        "428933": [when({"gets_counters": {"what": "this", "by": "you"}}, {"for_each_kind": {"those": True, "do": [counters(FIRST, "chosen")]}},
                        targets=[permanent(CREATURE, "other", min=0)], one_or_more=True)]},
    "Sengir, the Dark Baron": {"f044d9": [when({"loses_game": "opponent"}, {"gain_life": {"amount": {"life_at_turn_start": "that_player"}}})]},
    "Hidetsugu, Devouring Chaos": {"06e91a": [activated([{"mana": "{2}{R}"}, "tap"], {"exile": top()}, {"may_play": {"what": "last"}}, if_(
        {"matches": ["last", NOT_LAND]}, {"when_you_do": body({"damage": {"amount": {"mana_value_of": "last"}, "to": FIRST}}, targets=[target("any_target")])}))]},
    "Garland, Royal Kidnapper": {"81d35d": [when(
        {"gains_title": {"who": "opponent", "title": "monarch"}}, {"choose": {"what": {"player": "that_player"}}},
        modify(FIRST, "gain_control", until={"while": {"has_title": {"who": "chosen_player", "title": "monarch"}}}),
        targets=[permanent(CREATURE, {"controlled_by": "that_player"})])]},
    "Fated Clash": {"7a68d1": [{"card": {"ways": [{"name": "flash", "flash": True, "if": {"all": [
        {"at_least": [{"count": every(CREATURE, "attacking")}, 1]}, {"at_least": [{"count": every(CREATURE, "blocking")}, 1]}]}}]}}]},
    "Starlight Spectacular": {"c0b236": [when({"step_begins": {"step": "begin_combat"}}, for_each(
        {"each": every(CREATURE, YOURS)}, modify("that", {"add_pt": [{"added_up": "you"}, {"added_up": "you"}]}), {"add_up": 1}, in_chosen_order=True))]},
    "Eligeth, Crossroads Augur": {"d08e31": [rules("draws_instead_of_scrying")]},
    "Garland, Knight of Cornelia": {"aeea22": [activated(
        [{"mana": "{3}{B}{B}{R}{R}"}], {"put_onto_battlefield": {"what": "this", "transformed": True}}, sorcery_speed=True, **{"from": "graveyard"})]},
    "Ecstatic Beauty": {"4d4447": body(
        {"exile": top(3)}, {"may_play": {"what": "last"}}, counters({"among": {"those": "last", "what": {"has_keyword": "suspend"}}}, "time", 4))},
    "Haldan, Avid Arcanist": {"d92eae": [rules({"may_play": {
        "from": "exile", "what": every({"has_counter": "fetch"}, {"exiled_by": "you"}, {"any_of": [LAND, {"not": CREATURE}]}), "anyones": True, "any_mana": "color"}})]},
    "Eye of the Storm": {"c1faf4": [when({"casts_spell": {"who": "any", "what": every(INSTANT_OR_SORCERY, {"not": "token"})}}, {"exile": "that"}, for_each(
        "that_player", {"copy_cards": {"what": cards("exile", every("exiled_with_this", INSTANT_OR_SORCERY), who="each_player")}}, {"cast": {"what": "last"}}, as_them=True))]},
    "Magar of the Magic Strings": {"1308ad": [activated([{"mana": "{1}{B}{R}"}], {"put_onto_battlefield": {"what": FIRST, "face_down": [
        {"set_pt": [3, 3]}, {"add_ability": when(HITS_PLAYER, may({"copy_cards": {"what": "this", "into": "exile"}}, {"cast": {"what": "last"}}))},
        {"rule": "exiled_instead_of_leaving"}]}}, targets=[grave(INSTANT_OR_SORCERY)])]},
    "Expedited Inheritance": {"e348b2": [when({"is_dealt_damage": CREATURE}, for_each({"controller_of": "that"}, may(
        {"exile": top("that_much")}, {"may_play": {"what": "last", "until": "end_of_your_next_turn"}}), as_them=True))]},
    "Cult of Skaro": {"34f308": [{"triggered": {"when": {"attacks": "this"}, "do": {"random": True, "modes": [
        body(counters({"each": every(ARTIFACT, CREATURE, YOURS)})), body({"draw": {"count": 2}}),
        body({"create_token": {"token": "3/3 black Dalek artifact creature token with menace"}}), body({"lose_life": {"who": "each_opponent", "amount": 4}})]}}}]},
    "Loot Dispute": {"867f30": [when({"attacks_player": {"what": every(CREATURE, YOURS), "whom": "any"}}, "create a Treasure token", one_or_more=True, **{
        "while": {"has_title": {"who": "that_player", "title": "initiative"}}})]},
    "Galloping Lizrog": {"4895bf": [when({"enters": "this"}, may(
        for_each({"each": every(CREATURE, YOURS, {"has_counter": "+1/+1"})},
                 {"choose": {"what": {"number": [0, {"counters_on": {"on": "that", "kind": "+1/+1"}}]}}},
                 {"remove_counters": {"from": "that", "kind": "+1/+1", "count": "chosen_number"}}, {"add_up": "counters_removed"}),
        counters("this", count={"times": [2, {"added_up": "you"}]})))]},
    "Zethi, Arcane Blademaster": {
        "d231a0": [when({"enters": "this"}, {"exile": FIRST}, counters("last", "kick"), targets=[target(
            {"card_in": {"zone": "graveyard", "filter": every({"type": "instant"}, {"owner": "you"})}}, min=0, max={"times_paid": "kicker"})])],
        "a40020": [when({"attacks": "this"}, {"copy_cards": {"what": cards("exile", {"has_counter": "kick"})}}, {"cast": {"what": "last", "free": False}})]},
    "Key to the Side-Door": {"0bf169": [activated([{"mana": "{1}"}, "tap", {"discard": {"what": every({"supertype": "legendary"}, {"shares": {
        "what": "name", "with": {"each": every({"supertype": "legendary"}, YOURS)}}})}}], {"draw": {"count": 2}})]},
    "Zaffai, Thunder Conductor": {"4f994a": [when(
        {"casts_spell": {"what": INSTANT_OR_SORCERY, "copies": True}}, {"scry": 1}, if_(
            {"at_least": [{"mana_value_of": "that"}, 5]}, {"create_token": {"token": "Elemental 4/4 UR"}}), if_(
            {"at_least": [{"mana_value_of": "that"}, 10]}, {"choose": {"what": {"player": "each_opponent"}, "random": True}}, {"damage": {"amount": 10, "to": "chosen_player"}}))]},
    "Pyxis of Pandemonium": {
        "3fa49a": [activated(["tap"], {"exile_face_down": {"what": top(1, "each_player")}})],
        "ec8588": [activated([{"mana": "{7}"}, "tap", "sacrifice_this"], {"turn_face_up": cards("exile", "exiled_with_this", who="each_player")}, {
            "put_onto_battlefield": {"what": cards("exile", every("exiled_with_this", PERMANENT_CARD), who="each_player")}})]},
    "Power Surge": {"09eb3d": [when({"step_begins": {"step": "upkeep", "whose": "any"}}, {"damage": {
        "amount": {"count": every(LAND, "began_untapped", {"controlled_by": "that_player"})}, "to": "that_player"}})]},
    "Read the Runes": {"e84a57": body({"draw": {"count": "x"}}, {"repeat": {"times": {"count_sel": "drawn"}, "do": [
        {"pay": {"cost": [{"sacrifice": {"what": "any"}}], "else": [{"discard": {}}]}}]}})},
    "Dark Knight's Greatsword": {"a45a93": [activated(
        [{"pay_life": 3}], {"attach": {"what": "this", "to": FIRST}}, targets=[permanent(CREATURE, YOURS)], called="equip", sorcery_speed=True, once_per_turn=True)]},
    "Trove Warden": {"b9db93": [when({"dies": "this"}, {"put_onto_battlefield": {"what": cards(
        "exile", every("exiled_with_this", PERMANENT_CARD), who="each_player")}})]},
    "Mana Web": {"44e8e1": [when({"taps_for_mana": {"who": "any", "what": every(LAND, THEIRS)}}, *[if_(
        {"matches": ["that", {"could_produce": c}]}, {"tap": {"each": every(LAND, {"controlled_by": "that_player"}, {"could_produce": c})}}) for c in "WUBRGC"])]},
    "Vault 112: Sadistic Simulation": {"cae5fb": [when({"chapter": [3]}, pay(
        [{"pay_counters": {"kind": "energy", "count": "x"}}, "nonzero_x"], {"shuffle": "you"}, {"exile": top("x")}, {"cast": {"what": "last", "play": True, "count": 1}}))]},
    "Cataclysmic Prospecting": {"e8d32a": body({"damage": {"amount": "x", "to": {"each": CREATURE}}}, {
        "create_token": {"token": "Treasure", "count": {"spent_of": {"what": "desert"}}, "tapped": True}})},
    "Rhino's Rampage": {"00f2d3": body(
        modify(FIRST, {"add_pt": [1, 0]}), {"fight": [FIRST, SECOND]}, if_({"at_least": [{"excess_on": SECOND}, 1]}, {"when_you_do": body(
            {"destroy": FIRST}, targets=[permanent(ARTIFACT, {"not": CREATURE}, {"mana_value_at_most": 3}, min=0)])}),
        targets=[permanent(CREATURE, YOURS), permanent(CREATURE, THEIRS)])},
    "Verrak, Warped Sengir": {"69d9f6": [when({"activates": {"not_mana": True}}, pay(
        [{"pay_life": {"life_paid_for": "that"}}], {"copy_spell": {"what": "that"}}), **{"if": {"at_least": [{"life_paid_for": "that"}, 1]}})]},
    "Vexing Devil": {"0267c4": [when({"enters": "this"}, {"may": {"who": "each_opponent", "do": [
        {"damage": {"amount": 4, "to": "that_player"}}]}}, if_({"at_least": [{"count_sel": "agreed"}, 1]}, {"sacrifice_objects": "this"}))]},
    "Illicit Auction": {"253259": body({"add_up": 2}, *auction(lambda who: {"give_control": {"what": FIRST, "to": who}}), targets=[permanent(CREATURE)])},
    "Pain's Reward": {"11d07a": body({"choose": {"what": {"number": [0, 40]}}}, {"add_up": {"plus": [{"times": [2, "chosen_number"]}, 2]}},
                                     *auction(lambda who: {"draw": {"who": who, "count": 4}}))},
    "Masako the Humorless": {"7af77e": [static(every(CREATURE, YOURS, "tapped"), {"rule": "blocks_tapped"})]},
    "Spellweaver Helix": {
        "b39a12": [when({"enters": "this"}, may({"exile": FIRST}), targets=[
            target({"card_in": {"zone": "graveyard", "filter": {"type": "sorcery"}}}, min=2, max=2, limit={"same": "owner"})])],
        "7ed845": [when({"casts_spell": {"who": "any", "what": {"all": [{"not": "token"}, {"shares": {"what": "name", "with": WITH_THIS}}]}}},
                        {"pick": {"from": WITH_THIS, "what": {"shares": {"what": "name", "with": "that"}}}},
                        may({"copy_cards": {"what": {"except": [WITH_THIS, "picked"]}}}, {"cast": {"what": "last"}}))]},
    "Kytheon, Hero of Akros": {"d351dc": [when(
        {"step_begins": {"step": "end_combat", "whose": "any"}}, {"exile": "this"}, {"put_onto_battlefield": {"what": "last", "transformed": True}},
        **{"if": {"this_combat": {"all": [did({"attacks": "this"}), {"at_least": [
            {"objects_of": {"attacks": every(CREATURE, "other")}}, 2]}]}}})]},
    "Gideon, Battle-Forged": {"703fdd": [activated([{"loyalty": 2}], modify(
        FIRST, {"combat": {"must_attack": {"permanent": "this"}}}, until={"end_of_next_turn_of": {"controller_of": FIRST}}),
        targets=[permanent(CREATURE, THEIRS, min=0)])]},
    "Estrid, the Masked": {
        "e5467e": [activated([{"loyalty": -1}], {"create_token": {"attached": FIRST, "token": {
            "name": "Mask", "types": ["enchantment"], "subtypes": ["Aura"], "colors": ["W"], "enchant": "any", "keywords": ["umbra_armor"]}}},
            targets=[permanent("other")])],
        "fd93ae": [activated([{"loyalty": -7}], {"mill": {"count": 7}}, *({"put_onto_battlefield": {"what": cards(
            "graveyard", every(ENCHANTMENT, aura))}} for aura in ({"not": {"subtype": "Aura"}}, {"subtype": "Aura"})))]},
    "Saruman of Many Colors": {
        "631a54": [{"keywords": [{"ward": [{"discard": {"what": {"any_of": [ENCHANTMENT, *INSTANT_OR_SORCERY["any_of"]]}}}]}]}],
        "4aa2ab": [when({"casts_spell": {"who": "you"}}, {"mill": {"who": "each_opponent", "count": 2}}, if_(
            {"at_least": [{"count_sel": "moved"}, 1]}, {"when_you_do": body(
                {"exile": FIRST}, {"copy_cards": {"what": "last"}}, {"cast": {"what": "last"}}, targets=[target({"card_in": {"zone": "graveyard", "filter": every(
                    {"any_of": [ENCHANTMENT, *INSTANT_OR_SORCERY["any_of"]]}, {"owner": "opponent"}, {"mana_value_at_most": {"mana_value_of": "that"}})}})])}), nth=2)]},
    "Liege of the Tangle": {"ef4098": [when(HITS_PLAYER, counters(FIRST, "awakening"), modify(
        FIRST, {"set_colors": ["G"]}, {"add_type": "creature"}, {"add_subtype": "Elemental"}, {"set_pt": [8, 8]}, until={"while_it": {"has_counter": "awakening"}}),
        targets=[permanent(LAND, YOURS, min=0, max=99)])]},
    "Herald of Leshrac": {
        "d8029d": [{"keywords": [{"cumulative_upkeep": [{"do": GAIN_LAND}]}]}],
        "ea0721": [when({"leaves": "this"}, {"give_control": {"what": {"each": every(LAND, YOURS, {"not": {"owner": "you"}})}}})]},
    "Delirium": {
        "a78581": [{"card": {"cast_if": {"any_player": ["each_opponent", {"turn_of": "that_player"}]}}}],
        "f7dd0f": body(
            {"tap": FIRST}, {"damage": {"amount": {"power_of": FIRST}, "to": WHOSE_TURN, "from": FIRST}},
            {"change_damage": {"how": {"to": {"permanents": {"is": FIRST}}, "combat": True, "prevent": "that_much"}}},
            {"change_damage": {"how": {"from": {"is": FIRST}, "combat": True, "prevent": "that_much"}}},
            targets=[permanent(CREATURE, {"controlled_by": WHOSE_TURN})])},
    "Captain Marvel, Apex Avenger": {"737380": [when(
        {"gets_counters": {"what": every(CREATURE, "other"), "by": "you"}}, may({"for_each_kind": {"those": True, "do": [counters("this", "chosen", "that_much")]}}),
        one_or_more=True, **{"if": {"not": {"matches": ["that", {"subtype": "Kree"}]}}})]},
    "Wernog, Rider's Chaplain": {"93ea9d": [when({"any_of": [{"enters": "this"}, {"leaves": "this"}]}, {"may": {
        "who": "each_opponent", "do": [{"action": {"investigate": {"who": "that_player"}}}], "otherwise": [{"lose_life": {"who": "that_player", "amount": 1}}]}},
        {"repeat": {"times": {"plus": [{"count_sel": "agreed"}, 1]}, "do": [{"action": "investigate"}]}})]},
    "The First Tyrannic War": {"db05df": [when({"chapter": [1]}, {"pick": {"from": cards("hand"), "what": CREATURE, "up_to": True}}, {"put_onto_battlefield": {
        "what": "picked", "counters": [["+1/+1", {"if": {"is": {"matches": ["picked", "x_in_cost"]}, "then": {"count": every(LAND, YOURS)}, "else": 0}}]]}})]},
    "Gluttonous Hellkite": {"fc67fd": [when(
        {"casts_spell": {"what": "this"}}, {"sacrifice": {"who": "each_player", "what": CREATURE, "count": {"x_of": "that"}}},
        modify("that", {"enters_with": {"counters": [["+1/+1", {"times": [2, {"count_sel": "moved"}]}]]}}, until="forever"), **{"from": "stack"})]},
    "Overclocked Electromancer": {"e1bca8": [when(
        {"deals_damage": {"source": "this", "to": "creature", "combat_only": True}}, {"get_counters": {"kind": "energy", "count": EXCESS}},
        **{"if": {"at_least": [EXCESS, 1]}})]},
    "Megatron, Destructive Force": {"7835b1": [when({"attacks": "this"}, pay([{"sacrifice": {"what": every(ARTIFACT, "other")}}], {"when_you_do": body(
        {"add_up": {"would_be_excess": {"amount": {"mana_value_of": "paid"}, "on": FIRST}}},
        {"damage": {"amount": {"mana_value_of": "paid"}, "to": FIRST, "excess": {"controller_of": "that"}}},
        if_({"at_least": [{"added_up": "you"}, 1]}, {"transform": "this"}), targets=[permanent(CREATURE)])}))]},
    "Kianne, Corrupted Memory": {
        "21cdb0": [rules({"may_play": {"flash": True, "what": {"not": CREATURE}}}, **{"if": {"matches": ["this", {"not": {"odd": "power"}}]}})],
        "e4bc82": [rules({"may_play": {"flash": True, "what": CREATURE}}, **{"if": {"matches": ["this", {"odd": "power"}]}})]},
    "Durnan of the Yawning Portal": {"404b94": [when(
        {"attacks": "this"}, {"pick": {"from": top(4), "what": CREATURE, "up_to": True}}, {"exile": "picked"},
        {"may_play": {"what": "last", "until": "forever", "only_cast": True, "gives": [{"add_keyword": "undaunted"}]}},
        {"put_on_library": {"what": "rest", "bottom": True, "ordered": True}})]},
    "Guile": {"7b2ff5": [rules("plays_instead_of_countering")]},
    "Risky Move": {"32276e": [when(
        {"loses_control": {"who": "opponent", "what": "this", "to": "you"}}, {"pick": {"from": {"each": every(CREATURE, YOURS)}}},
        {"choose": {"what": {"player": "each_opponent"}}}, {"flip_coins": {"lose": [{"give_control": {"what": "picked", "to": "chosen_player"}}]}})]},
    "Lumbering Megasloth": {"f0e29a": [{"change_cost": {"spells": "this", "by": {"times": [-1, {"plus": [
        {"counters_on": {"on": {"each": "any"}}}, {"player_counters": {"of": "each_player"}}]}]}}}]},
    "Umaro, Raging Yeti": {"f6e590": [{"triggered": {"when": COMBAT, "do": {"random": True, "modes": [
        body(modify({"each": OTHER_CREATURE}, {"add_pt": [3, 0]}, {"add_keyword": "trample"})), body({"discard": {"count": 999}}, {"draw": {"count": 4}}),
        body({"damage": {"amount": 5, "to": FIRST}}, targets=[target("any_target")])]}}}]},
    "Mindlink Mech": {"53d03b": [when({"does": {"what": "this", "word": "crewed"}}, {"become_copy": {"what": "this", "of": FIRST, "until": "end_of_turn", "except": [
        {"set_pt": [4, 3]}, {"add_type": "artifact"}, {"add_subtype": "Vehicle"}, {"add_keyword": "flying"}]}}, nth=1, targets=[permanent(
            CREATURE, {"not": {"supertype": "legendary"}}, {"this_turn": {"does": {"what": "any", "word": "crews", "to": "this"}}})])]},
    "Rift Elemental": {"5e2e77": [activated([{"mana": "{1}{R}"}, {"do": [{"pick": {"from": {"together": [
        {"each": every(YOURS, {"has_counter": "time"})}, cards("exile", every({"has_keyword": "suspend"}, {"has_counter": "time"}))]}}},
        {"remove_counters": {"from": "picked", "kind": "time", "count": 1}}]}], modify("this", {"add_pt": [2, 0]}))]},
    "Lwaxana Troi, Charming Guest": {"a9265e": [activated([{"mana": "{2}"}, "tap"], modify("this", {"add_ability": {"triggers_again": {
        "of": {"is": {"now": FIRST}}}}}, until={"while_this": "tapped"}), targets=[permanent(CREATURE, YOURS, "other")])]},
    "Lightwheel Enhancements": {"0ee27d": [{"in": {"zone": "graveyard", "ability": rules({"may_play": {"from": "graveyard", "what": "this"}}, **FULL_SPEED)}}], "d58934": []},
    "Kang Dynasty": {
        "6bd255": [when({"chapter": [1, 2]}, {"tap": FIRST}, modify(FIRST, {"combat": "goaded"}, until="your_next_turn"), {"later": {
            "when": {"deals_damage": {"source": {"is": FIRST}, "to": "player", "combat_only": True}}, "every": True, "until": "your_next_turn", "do": [{"draw": {}}]}},
            targets=[permanent(CREATURE, THEIRS, min=0, max={"count_sel": "each_opponent"}, limit={"different": "controller"})])],
        "1d0fa7": [when({"chapter": [3]}, modify(FIRST, {"add_pt": [IN_HAND, IN_HAND]}, {"rule": "cant_be_blocked"}), targets=[permanent(CREATURE, YOURS)])]},
    "Three Dog, Galaxy News DJ": {"d57f10": [when({"attack_with": {}}, pay(
        [{"mana": "{2}"}, {"sacrifice": {"what": every({"subtype": "Aura"}, {"attached_to": "this"})}}], {"when_you_do": body(
            for_each({"each": every(CREATURE, YOURS, "attacking", "other")}, {"create_copy": {"of": "paid", "attached": "that"}}))}))]},
    "Princess Yue": {"b21401": [when({"dies": "this"}, {"put_onto_battlefield": {"what": "this", "tapped": True, "yours": True, "gives": [
        {"set_name": "Moon"}, {"set_types": ["land"]}, {"add_ability": activated(["tap"], {"add_mana": {"mana": ["{C}"]}})}]}},
        **{"if": {"matches": ["this", every(CREATURE, NOT_LAND)]}})]},
    "Jaya, Fiery Negotiator": {"f93eb9": [activated([{"loyalty": -2}], {"later": {"when": {"attack_with": {}}, "every": True, "until": "end_of_turn", "do": [
        {"damage": {"amount": {"count": every(CREATURE, "attacking")}, "to": FIRST}}]}}, targets=[permanent(CREATURE, THEIRS)])]},
    "Reverse the Sands": {"df649b": body(for_each("each_player", {"choose": {"what": {"player": {"except": ["each_player", players(
        {"at_least": [{"added_up": "whom"}, 1]})]}}}}, {"set_life": {"who": "that_player", "to": {"life_before": "chosen_player"}}},
        for_each("chosen_player", {"add_up": 1})))},
    "Spirit of Resilience": {"50a7ec": [when({"moves": {"what": {"owner": "you"}, "from": "graveyard"}}, counters("this"), may(
        {"pick": {"from": {"among": {"those": "those", "what": {"not": {"any_of": [{"in_zone": "library"}, {"in_zone": "hand"}]}}}}, "what": {"any_of": [ARTIFACT, CREATURE]}}},
        {"become_copy": {"what": "this", "of": "picked", "until": "end_of_turn"}}), one_or_more=True)]},
    "Ranar the Ever-Watchful": {
        "2bfc8e": [rules({"special_action": {"name": "foretell", "less": 99}}, **{"if": {"not": did({"does": {"who": "you", "word": "foretells"}})}})],
        "e5784f": [when({"any_of": [{"moves": {"what": {"owner": "you"}, "from": "hand", "to": "exile"}}, {"caused": {
            "by": "you", "event": {"moves": {"what": "any", "from": "battlefield", "to": "exile"}}}}]}, {"create_token": {"token": "Spirit 1/1 W flying"}}, one_or_more=True)]},
    "Zabaz, the Glimmerwasp": {"9ee2cd": [{"change_counters": {"on": every(CREATURE, YOURS), "kind": "+1/+1", "plus": 1, "by_ability": "modular"}}]},
    "The Brothers' War": {"be6561": [when({"chapter": [2]}, *(modify(
        {"each": every(CREATURE, {"controlled_by": a})}, {"combat": {"must_attack": {"player": b}}}, until="your_next_turn") for a, b in ((FIRST, SECOND), (SECOND, FIRST))),
        targets=[target({"player": "any"}), target({"player": "any"}, another=True)])]},
    "Uldaros Theorix": {"819419": [when(
        {"enters": "this"}, {"exile": {"together": [{"target": i} for i in range(8)]}}, {"copy_cards": {"what": "last"}},
        {"cast": {"what": "last", "count": 99, "total_mana_value": 6}}, **{"if": "was_cast"},
        targets=[grave({"card_type": t}, NOT_LAND, min=0, another=True) for t in CARD_TYPES])]},
    "Thought Lash": {"dd53b7": [when({"does": {"what": "this", "word": "doesn't pay its cumulative upkeep"}}, {"exile": cards("library", who="that_player")})]},
    "Invincible Hymn": {"983f80": body({"set_life": {"to": {"count_sel": cards("library")}}})},
    "Ward of Bones": {"2ef711": [boned(t) for t in (CREATURE, ARTIFACT, ENCHANTMENT)], "3eef13": [boned(LAND)]},
    "Knights of the Black Rose": {"d64c4f": [when(
        {"gains_title": {"who": "opponent", "title": "monarch"}}, {"lose_life": {"who": "that_player", "amount": 2}}, {"gain_life": {"amount": 2}},
        **{"if": {"has_title": {"title": "monarch", "as_turn_began": True}}})]},
    "The Eighth Doctor": {"d6983e": [rules({"may_play": {"from": "graveyard", "what": every(HISTORIC, PERMANENT_CARD), "once": True, "gives": [
        {"rule": "exiled_instead_of_leaving"}]}}, **{"if": "your_turn"})]},
    "Lukka, Coppercoat Outcast": {"dd2d46": [activated([{"loyalty": 1}], {"exile": top(3)}, {"may_play": {
        "what": {"among": {"those": "last", "what": CREATURE}}, "until": "forever", "only_cast": True, "if": have(every(WALKER, {"subtype": "Lukka"}))}})]},
    "Overburden": {"c96f22": [when({"enters": every(CREATURE, {"not": "token"})}, {"pick": {
        "who": {"controller_of": "that"}, "from": {"each": every(LAND, {"controlled_by": {"controller_of": "that"}})}}}, {"return_to_hand": "picked"})]},
    "Lynde, Cheerful Tormentor": {
        "483791": [when({"moves": {"what": every({"subtype": "Curse"}, {"owner": "you"}), "from": "battlefield", "to": "graveyard"}}, {"later": {
            "when": {"step_begins": {"step": "end", "whose": "any"}}, "do": [{"put_onto_battlefield": {"what": "that", "attached_to": "you"}}]}})],
        "d2f940": [when(UPKEEP, may({"pick": {"from": {"each": every({"subtype": "Curse"}, {"attached_to": "you"})}}}, {"choose": {"what": {"player": "each_opponent"}}},
            {"attach": {"what": "picked", "to": "chosen_player"}}, if_({"matches": ["picked", {"attached_to": "chosen_player"}]}, {"draw": {"count": 2}})))]},
    "Trygon Prime": {"b02f7c": [when({"attacks": "this"}, counters("this"), counters(FIRST), modify(FIRST, {"rule": "cant_be_blocked"}),
                                     targets=[permanent(CREATURE, "attacking", "other", min=0)])]},
    "Martyrdom": {"ff235f": body(modify(FIRST, {"add_ability": activated([{"mana": "{0}"}], {"change_damage": {
        "how": {"to": {"players": FIRST}, "onto": "this"}, "amount": 1}}, targets=[target("any_target")], by={"now": "you"})}), targets=[permanent(CREATURE, YOURS)])},
    "Gutter Grime": {"19d9c0": [when({"dies": every(CREATURE, YOURS, {"not": "token"})}, counters("this", "slime"), {"create_token": {
        "token": {"name": "Ooze", "types": ["creature"], "subtypes": ["Ooze"], "colors": ["G"], "power": 0, "toughness": 0},
        "except": [{"add_ability": static("this", {"define_pt": [SLIME, SLIME]})}]}})]},
    "Rod of Absorption": {
        "edef8b": [when({"casts_spell": {"who": "any", "what": INSTANT_OR_SORCERY}}, {"exile_after": "that"})],
        "5e43ce": [activated([{"mana": "{X}"}, "tap", "sacrifice_this"], {"cast": {"what": WITH_THIS, "count": 99, "total_mana_value": "x"}})]},
    "Riku of Many Paths": {"40dbad": [{"triggered": {"when": {"casts_spell": {"what": "modal"}}, "do": {"choose": {"modes_chosen": "that"}, "at_least": 0, "modes": [
        body({"exile": top()}, {"may_play": {"what": "last", "until": "end_of_your_next_turn"}}),
        body(counters("this"), modify("this", {"add_keyword": "trample"})), body({"create_token": {"token": "Bird 1/1 U flying"}})]}}}]},
    "Turtles Forever": {"20570a": body(
        {"pick": {"from": {"together": [cards("library"), cards("outside")]}, "what": every(CREATURE, {"supertype": "legendary"}), "search": True, "reveal": True,
                  "count": 4, "limit": {"different": "name"}}},
        if_({"at_least": [{"count_sel": "last"}, 4]}, {"choose": {"what": {"player": "each_opponent"}}}, {"pick": {"who": "chosen_player", "from": "last", "count": 2}},
            {"return_to_hand": "last"}, {"shuffle_into_library": "rest"}, other=[{"shuffle": "you"}]))},
    "Goblin Game": {"76c898": body(
        {"vote": {"for": {"numbers": [1, 100]}, "choosers": "each_player", "secret": True}},
        for_each("each_player", {"lose_life": {"who": "that_player", "amount": {"voted_number": "that_player"}}}),
        {"lose_life": {"who": {"voters_of_number": "lowest_vote"}, "amount": {"half": {"of": {"life_of": "whom"}, "rounded_up": True}}}})},
    "Cruel Entertainment": {"11fa9a": body(*({"control_player": {"by": a, "who": b, "during": "next_turn"}} for a, b in ((FIRST, SECOND), (SECOND, FIRST))),
                                           targets=[target({"player": "any"}), target({"player": "any"}, another=True)])},
    "Boreal Outrider": {"0f49fb": [when({"casts_spell": {"what": CREATURE}}, modify("that", {"enters_with": {"counters": [["+1/+1", 1]]}}, until="forever"), **{
        "if": {"at_least": [{"spent_of": {"what": "snow_of_its_colors", "on": "that"}}, 1]}})]},
    "Timesifter": {"8276f3": [when({"step_begins": {"step": "upkeep", "whose": "any"}}, {"repeat": {"do": [
        {"exile": {"top_cards": {"who": STILL_IN, "count": 1}}},
        for_each(players({"at_least": [{"count_sel": {"among": {"those": "last", "what": every(
            {"owned_by": "whom"}, {"mana_value_at_least": {"greatest": {"of": "last", "what": "mana_value"}}})}}}, 1]}), {"add_up": 1}),
        if_({"at_least": [{"count_sel": "last"}, 1]}, if_({"at_least": [{"count_sel": STILL_IN}, 2]}, "again", other=[{"extra_turn": STILL_IN}]))]}})]},
    "Scout's Warning": {"9715c6": body(rules({"may_play": {"flash": True, "what": CREATURE}}, until={"end_of_turn_or": {"casts_spell": {
        "who": "you", "what": CREATURE}}}), {"draw": {}}), "38c218": []},
    "Scheming Fence": {
        "0a97be": [{"as_enters": [{"pick": {"from": {"each": every(NOT_LAND, "other")}, "up_to": True}}, {"note_objects": "picked"}]}],
        "88bfdb": [static("noted", {"rule": "cant_activate"})],
        "8b91c4": [static("this", {"add_abilities_of": {"of": {"each": "noted"}, "only": "activated_not_loyalty", "any_mana": "color"}})]},
    "Preston Garvey, Minuteman": {"be8c6d": [when(COMBAT, {"create_token": {"token": SETTLEMENT, "attached": FIRST}}, targets=[permanent(LAND, YOURS, min=0)])]},
    "Queen Kayla bin-Kroog": {"c32606": [activated(
        [{"mana": "{4}"}, "tap"], {"discard": {"count": 999}}, modify("moved", {"mark": "discarded this way"}, until="forever"), {"draw": {"count": {"count_sel": "moved"}}},
        *({"pick": {"from": cards("graveyard", DISCARDED), "what": every({"any_of": [ARTIFACT, CREATURE]}, of_value(n)), "up_to": True, "more": n > 1}} for n in (1, 2, 3)),
        {"unmark": {"what": cards("graveyard", DISCARDED, who="each_player"), "word": "discarded this way"}}, {"put_onto_battlefield": {"what": "last"}}, sorcery_speed=True)]},
    "The Eleventh Hour": {"3e03ac": [when({"chapter": [3]}, {"create_copy": {"of": FIRST, "except": [
        {"set_name": "Prisoner Zero"}, {"add_supertype": "legendary"}, {"set_subtypes": ["Alien"]}]}}, targets=[permanent(CREATURE)])]},
    "Embiggen": {"5bd3df": body(modify(FIRST, {"add_pt": [{"plus": [{"kinds": {"of": FIRST, "what": w}} for w in ("supertype", "card_type", "subtype")]}] * 2}),
                                targets=[permanent(CREATURE, {"not": {"subtype": "Brushwagg"}})])},
    "Fade Away": {"0aa21f": body(
        for_each("each_player", {"repeat": {"times": {"count": every(CREATURE, {"controlled_by": "that_player"})}, "do": [pay(
            "{1}", who="that_player", **{"else": [{"add_up": 1}]})]}}), {"sacrifice": {"who": "each_player", "what": "any", "count": {"added_up": "whom"}}})},
    "Ms. Marvel, Kamala Khan": {"c9470d": [when({"casts_spell": {"targets": every(CREATURE, YOURS)}}, {"draw": {}}, modify(
        "this", {"add_ability": static("this", {"set_pt": [IN_HAND, None]})}))]},
    "Karakyk Guardian": {"7300c8": [static("this", {"add_keyword": "hexproof"}, **{"if": {"matches": ["this", {"not": "has_dealt_damage"}]}})]},
    "Abandoned Sarcophagus": {
        "49d0f0": [rules({"may_play": {"from": "graveyard", "what": every(NOT_LAND, {"has_keyword": "cycling"})}})],
        "8f3c23": [{"instead_of_graveyard": {"to": "exile", "what": every(
            {"owner": "you"}, {"has_keyword": "cycling"}, {"not": "token"}, {"not": {"cast_as": "cycled"}})}}]},
    "Wan Shi Tong, All-Knowing": {
        "6b5184": [when({"enters": "this"}, *into_library(FIRST), targets=[permanent(NOT_LAND)])],
        "e29a9e": [when({"moves": {"what": {"not": "token"}, "to": "library"}}, {"create_token": {"token": SPIRITS_ONLY, "count": 2}}, one_or_more=True)]},
    "Alaundo the Seer": {"62e50a": [activated(
        ["tap"], {"draw": {}}, {"pick": {"from": cards("hand")}}, {"exile": "picked"}, counters("last", "time", {"mana_value_of": "last"}),
        modify("last", {"add_ability": when({"loses_counters": {"what": "this", "kind": "time", "last": True}}, {"cast": {"what": "this"}}, if_(
            {"matches": ["last", every(CREATURE, {"in_zone": "stack"})]}, modify("last", {"add_keyword": "haste"})), **{"from": "exile", "if": {
                "matches": ["this", {"in_zone": "exile"}]}})}, until="forever"),
        {"remove_counters": {"from": {"except": [cards("exile", {"has_counter": "time"}), "last"]}, "kind": "time", "count": 1}})]},
    "Borg Cube": {"449c32": [when({"any_of": [{"enters": "this"}, {"attacks": "this"}]}, if_(
        {"at_least": [{"count_sel": IN_ITS_MATERIALS}, 1]}, {"pick": {"from": IN_ITS_MATERIALS}}, {"put_onto_battlefield": {
            "what": "picked", "yours": True, "counters": [["+1/+1", 1]], "gives": [{"add_type": "artifact"}, {"add_type": "creature"}, {"set_creature_types": ["Borg"]}]}},
        other=[{"exile": FIRST}]), targets=[permanent(CREATURE, min=0)])]},
    "Stalwart Successor": {"6ca5f6": [when({"gets_counters": {"what": every(CREATURE, YOURS)}}, counters("that"), one_or_more=True, **{
        "while": {"not": did({"gets_counters": {"what": {"is": "that"}}}, 2)}})]},
    "Dynaheir, Invoker Adept": {"f98a68": [activated(["tap"], {"later": {"when": {"activates": {"not_mana": True}}, "until": "end_of_turn", "if": {
        "at_least": [SPENT_ON_IT, 4]}, "do": [{"copy_spell": {"what": "that"}}]}})]},
    "Scythe Specter": {"fb2aba": [when(HITS_PLAYER, {"discard": {"who": "each_opponent"}}, for_each(players({"at_least": [{"count_sel": {"among": {
        "those": "moved", "what": every({"owned_by": "whom"}, {"mana_value_at_least": WORST})}}}, 1]}), {"lose_life": {"who": "that_player", "amount": WORST}}))]},
    "Zevlor, Elturel Exile": {"c14dde": [activated([{"mana": "{2}"}, "tap"], {"later": {
        "when": {"casts_spell": {"what": every(INSTANT_OR_SORCERY, "single_target", {"any_of": [
            {"targets_only": {"player": "opponent"}}, {"targets_only": {"permanent": THEIRS}}]})}}, "until": "end_of_turn",
        "do": [for_each({"except": ["each_opponent", {"together": [AIMED_AT, {"controller_of": AIMED_AT}]}]},
                        {"choose": {"what": {"word": ["that player", "a permanent they control"]}}}, if_(
            {"chose": "that player"}, {"copy_spell": {"what": "that", "new_targets": False, "aimed_at": "that_player"}},
            other=[{"pick": {"from": {"each": {"controlled_by": "that_player"}}}}, {"copy_spell": {"what": "that", "new_targets": False, "aimed_at": "picked"}}]))]}})]},
    "Prismatic Ending": {"ca6076": body(if_({"at_least": ["colors_spent", {"mana_value_of": FIRST}]}, {"exile": FIRST}), targets=[permanent(NOT_LAND)])},
    "Ashling, the Extinguisher": {"88b3dd": [when(HITS_PLAYER, if_({"matches": [FIRST, {"controlled_by": "that_player"}]}, {"controller_sacrifices": FIRST}),
                                                  targets=[permanent(CREATURE, {"controlled_by": "that_player"})])]},
    "Karn's Sylex": {"728c58": [rules({"cant_pay_with": {"life": True, "but_mana": True}}, who="each_player")]},
    "Clara Oswald": {"58d10d": CHOSEN_BEFORE},
    "The Toymaker's Trap": {"a55e55": [when(UPKEEP, if_(
        {"not": {"matches": ["this", every(*({"marked": str(n)} for n in range(1, 6)))]}},
        {"choose": {"what": {"unmarked_number": [1, 5]}, "secret": True}}, {"add_up": "chosen_number"}, {"choose": {"what": {"player": "each_opponent"}}},
        {"choose": {"who": "chosen_player", "what": {"number": [1, 5]}}},
        *(if_({"all": equal({"added_up": "you"}, n)}, modify("this", {"mark": str(n)}, until="forever")) for n in range(1, 6)),
        if_({"all": equal({"added_up": "you"}, "chosen_number")}, {"sacrifice_objects": "this"},
            other=[{"lose_life": {"who": "chosen_player", "amount": "chosen_number"}}, {"draw": {}}])))]},
    "Over the Top": {"3d6802": body(
        {"pick": {"from": {"top_cards": {"who": "each_player", "count": {"count": every(NOT_LAND, {"controlled_by": "whom"})}}}, "what": PERMANENT_CARD, "all": True,
                  "reveal": True}}, {"put_onto_battlefield": {"what": "picked"}}, {"put_into_graveyard": "rest"})},
    "Impact Resonance": {"001cda": body({"damage_divided": 0}, targets=[permanent(
        CREATURE, min=0, max=99, divide={"most_of": {"deals_damage": {"source": "any", "to": "anything"}}})])},
    "Weftwalking": {"a1a5e4": [rules({"may_play": {"free": True, "what": NOT_LAND}}, who="each_player", **{"if": {"all": [
        {"turn_of": "that_player"}, {"not": {"at_least": [{"tally": {"who": "that_player", "of": "spells_cast"}}, 1]}}]}})]},
    "Invasion Plans": {"293838": [rules("blocks_chosen_by_attacker", who="each_player")]},
    "The Rani": {"6b458e": [when({"any_of": [{"enters": "this"}, {"attacks": "this"}]}, {"create_token": {"token": MARK_OF_THE_RANI, "attached": FIRST}},
                                 targets=[permanent(CREATURE, "other")])]},
    "Inquisitor Eisenhorn": {"4bc320": [when(HITS_PLAYER, {"repeat": {"times": "that_much", "do": [{"action": "investigate"}]}})]},
    "Complicate": {"80ee30": [when({"cycles": {"what": "this"}}, may({"counter_unless_pays": {"what": FIRST, "cost": "{1}"}}),
                                   targets=[target({"spell": "any"})], **{"from": "graveyard"})]},
    "Psychic Surgery": {"df2996": [when({"shuffles": "opponent"}, may(
        {"pick": {"from": top(2, "that_player"), "up_to": True}}, {"exile": "picked"}, {"put_on_library": {"what": "rest", "ordered": True, "by": "you"}}))]},
    "Monstrous Emergence": {
        "636459": [{"card": {"additional_costs": [{"behold": {"what": CREATURE}}]}}],
        "695188": body({"damage": {"amount": {"power_of": "paid"}, "to": FIRST}}, targets=[permanent(CREATURE)])},
    "Thief of Existence": {"296c4c": [when({"casts_spell": {"what": "this"}}, {"exile": FIRST}, if_(FOUND, modify("this", {
        "add_ability": when({"leaves": "this"}, {"draw": {"who": FIRST}}, targets=[target({"player": "opponent"})])}, until="forever")),
        targets=[permanent({"not": CREATURE}, NOT_LAND, THEIRS, {"mana_value_at_most": 4}, min=0)], **{"from": "stack"})]},
    "Rowan Kenrith": {"038139": [activated([{"loyalty": 2}], {"later": {
        "when": {"step_begins": {"step": "upkeep", "whose": "any"}}, "if": {"turn_of": FIRST}, "do": [modify(
            {"each": every(CREATURE, {"controlled_by": FIRST})}, {"rule": "must_attack"})]}}, targets=[target({"player": "any"})])]},
    "Noctis, Heir Apparent": {
        "6414ba": [when({"enters": every(CREATURE, YOURS)}, may({"attach": {"what": FIRST, "to": SECOND}}), **{"while": {"during": COMBAT_STEPS}},
                        targets=[permanent({"subtype": "Equipment"}, YOURS), permanent(CREATURE, YOURS)])],
        "4edf4c": [activated([{"mana": "{3}"}], {"exile": "this"}, {"later": {
            "when": {"step_begins": {"step": "declare_attackers", "whose": "any"}}, "if": {"turn_of": {"owner_of": "last"}}, "do": [
                {"put_onto_battlefield": {"what": "last", "tapped": True, "attacking": True}}, modify("last", {"rule": "cant_be_blocked"}, until="end_of_combat")]}})]},
    "Suspend Aggression": {"285e06": body({"exile": {"together": [FIRST, top()]}}, for_each("last", {"may_play": {
        "what": "that", "who": {"owner_of": "that"}, "until": {"end_of_next_turn_of": {"owner_of": "that"}}}}), targets=[permanent(NOT_LAND)])},
    "Mangara of Corondor": {"cca165": [activated(["tap"], {"exile": {"together": ["this", FIRST]}}, targets=[permanent("any")])]},
    "End Hostilities": {"ab8e3d": body({"destroy": {"each": {"any_of": [CREATURE, {"attached_to": {"each": CREATURE}}]}}})},
    "Storage Matrix": {"167419": [rules({"before_untapping": [{"choose": {"who": "that_player", "what": {"word": list(NAMED_TYPES)}}}, *(
        if_({"chose": name}, rules({"untaps_at_most": {"what": {"not": kind}, "count": 0}}, who="that_player")) for name, kind in NAMED_TYPES.items())]},
        who="each_player", **{"if": {"matches": ["this", {"not": "tapped"}]}})]},
    "Ashnod the Uncaring": {"32fe7f": [when({"activates": {"of": {"any_of": [ARTIFACT, CREATURE]}, "not_mana": True}}, may({"copy_spell": {"what": "that"}}), **{
        "if": {"at_least": [{"sacrificed_for": "that"}, 1]}})]},
    "Nyssa of Traken": {"738ba4": [when({"attacks": "this"}, {"sacrifice": {"what": ARTIFACT, "any_number": True}}, if_(
        {"at_least": [{"count_sel": "moved"}, 1]}, {"when_you_do": body({"draw": {"count": {"count_sel": "moved"}}}, {"tap": FIRST}, targets=[
            permanent(CREATURE, min=0, max={"count_sel": "moved"})])}))]},
    "Karn Liberated": {"d9d29d": [activated([{"loyalty": -14}], {"restart": {
        "leaving": cards("exile", every("exiled_with_this", PERMANENT_CARD, {"not": {"subtype": "Aura"}}), who="each_player"),
        "then": [{"put_onto_battlefield": {"what": "those", "yours": True}}]}})]},
    "Panglacial Wurm": {"ab9dac": [{"cast_while_searching": {}}]},
    "Cryptic Spires": {"b3817a": [{"card": {"circled_colors": 2}}], "5b0889": [activated(["tap"], {"add_mana": {"of": {"noted_colors": "Cryptic Spires"}}})]},
    "Altar of the Pantheon": {"5a10c9": [rules({"more_devotion": 1})], "463e5e": [activated(["tap"], ANY_COLOR, if_(
        have({"any_of": [{"subtype": "God"}, {"subtype": "Demigod"}, every(ENCHANTMENT, {"supertype": "legendary"})]}), {"gain_life": {"amount": 1}}))]},
    "Summon: Magus Sisters": {"253148": [{"triggered": {"when": {"chapter": [1, 2, 3]}, "do": {"random": True, "modes": [
        body(counters(FIRST, count=3), targets=[permanent(CREATURE)]),
        body(counters(FIRST, "shield"), {"gain_life": {"amount": 3}}, targets=[permanent(CREATURE)]),
        body({"fight": ["this", FIRST]}, targets=[permanent(CREATURE, THEIRS, min=0)])]}}}]},
    "Moxite Refinery": {"196c34": [activated(
        [{"mana": "{2}"}, "tap", {"remove_counters": {"count": "x", "from": every({"any_of": [ARTIFACT, CREATURE]}, YOURS)}}], sorcery_speed=True,
        do={"modes": [body(counters(FIRST, "charge", "x"), targets=[permanent(ARTIFACT)]), body(counters(FIRST, count="x"), targets=[permanent(CREATURE)])]})]},
    "Izzet Generatorium": {"bd09ec": [activated(["tap"], {"draw": {}}, **{"if": {"at_least": [{"total_of": {"player_loses_counters": {"kind": "energy"}}}, 4]}})]},
    "Angel of Jubilation": {"034354": [rules({"cant_pay_with": {"life": True, "sacrifices": CREATURE}}, who="each_player")]},
    "Yasharn, Implacable Earth": {"353c24": [rules({"cant_pay_with": {"life": True, "sacrifices": NOT_LAND}}, who="each_player")]},
    "Squandered Resources": {"53c94a": [activated([{"sacrifice": {"what": LAND}}], {"add_mana": {"of": {"lands_any_type": {"is": "paid"}}}})]},
    "War's Toll": {"5ad3eb": [static(every(CREATURE, THEIRS), {"combat": {"attacks_if": every(CREATURE, THEIRS)}})]},
    "Minthara, Merciless Soul": {"1b17dc": [{"keywords": [{"ward": [{"generic": {"player_counters": {"kind": "experience"}}}]}]}]},
    "Jace, Multiverse Architect": {"b8b009": [when({"step_begins": {"step": "begin_combat", "whose": "opponent"}}, pay("{2}", who="that_player", **{"else": [modify(
        {"each": every(CREATURE, {"controlled_by": "that_player"})}, {"combat": {"cant_attack": {"permanent": {"each": every({"subtype": "Jace"}, YOURS)}}}})]}))]},
    "Enhanced Surveillance": {"10c7fa": [rules({"change_scry": {"plus": 2, "surveil": True}})]},
    "Abstruse Appropriation": {"f508e9": body({"exile": FIRST}, {"may_play": {
        "what": "last", "until": "forever", "only_cast": True, "any_mana": "colorless"}}, targets=[permanent(NOT_LAND)])},
    "Tyvar the Bellicose": {"93c079": [static(every(CREATURE, YOURS), {"add_ability": when(
        {"activates": {"who": "any", "of": "this", "only_mana": True}}, counters("this", count="that_much"), once_per_turn=True)})]},
    "Psychic Paper": {
        "553928": [{"as_attached": [{"choose": {"what": {"name": CREATURE}}}, {"choose": {"what": "creature_type"}}]}],
        "0c9863": [static("host", {"add_keyword": {"ward": "{1}"}}, {"rule": "cant_be_blocked"}, {"chosen": "set_name"}, {"chosen": "set_creature_type"})]},
    "Gollum, Obsessed Stalker": {"8477f8": [when(ENDS, {"lose_life": {"amount": {"total_of": {"gains_life": "you"}}, "who": players(
        {"struck_by": {"who": "whom", "by": "Gollum, Obsessed Stalker"}}, "each_opponent")}})]},
    "Tromokratis": {
        "05b984": [static("this", {"add_keyword": "hexproof"}, **{"if": {"not": {"matches": ["this", {"any_of": ["attacking", "blocking"]}]}}})],
        "81888b": [static("this", {"combat": "blocked_by_all"})]},
    "Palladia-Mors, the Ruiner": {"7300c8": [static("this", {"add_keyword": "hexproof"}, **{"if": {"matches": ["this", {"not": "has_dealt_damage"}]}})]},
    "The Myriad Pools": {"da309d": [{"when_mana_spent": {"on": PERMANENT_CARD, "do": body(
        {"become_copy": {"what": FIRST, "of": "that", "until": "end_of_turn"}}, targets=[permanent(YOURS, "other", min=0)])}}]},
    "Celestial Reunion": {
        "c86caf": [{"card": {"optional_costs": [{"name": "the type", "cost": [{"behold": {"what": CREATURE, "count": 2}}, {"sharing": "creature_type"}]}]}}],
        "197cd0": body({"pick": {"from": cards("library"), "what": every(CREATURE, {"mana_value_at_most": "x"}), "search": True, "up_to": True, "reveal": True}}, if_(
            {"all": [{"paid": "the type"}, {"at_least": [{"alike": {"of": {"together": ["paid", "picked"]}, "what": "creature_type"}}, 3]}]},
            {"put_onto_battlefield": {"what": "picked"}}, other=[{"return_to_hand": "picked"}]), {"shuffle": "you"})},
    "Ob Nixilis, Captive Kingpin": {"a2f45a": [when(
        {"loses_life": "opponent"}, counters("this"), {"exile": top()}, {"may_play": {"what": "last", "until": "your_next_end_step"}}, one_or_more=True,
        **{"while": {"all": equal("that_much", 1)}})]},
    "Guff Rewrites History": {"db2ee8": body(
        {"shuffle_into_library": FIRST}, for_each({"controller_of": FIRST}, {"dig_until": {"who": "that_player", "until": NOT_LAND, "exile": True}},
            modify("last", {"mark": "rewritten"}, until="forever"), {"put_on_library": {"what": "rest", "bottom": True, "random": True}}),
        for_each("each_player", {"cast": {"who": "that_player", "what": cards("exile", {"marked": "rewritten"}, who="that_player")}}),
        {"unmark": {"what": cards("exile", {"marked": "rewritten"}, who="each_player"), "word": "rewritten"}}, targets=[permanent(
            NOT_LAND, {"not": ENCHANTMENT}, min=0, max={"count_sel": "each_player"}, limit={"different": "controller"}, as_many_as_possible=True)])},
    "Thran Portal": {"af1127": [static("this", {"mana_costs_life": 1})]},
    "Share the Spoils": {"a58fca": [rules({"may_play": {
        "from": "exile", "what": "exiled_with_this", "anyones": True, "once": True, "any_mana": "color", "then": [{"exile": top()}]}}, who="each_player", **{
            "if": {"turn_of": "that_player"}})]},
    "Mystic Reflection": {"fbc508": body({"emblem": {"until": {"end_of_turn_or": {"enters": {"any_of": [CREATURE, WALKER]}}}, "abilities": [static(
        {"any_of": [CREATURE, WALKER]}, {"add_ability": {"enters_as_copy": {"of": {"is": {"now": FIRST}}, "always": True}}})]}},
        targets=[permanent(CREATURE, {"not": {"supertype": "legendary"}})])},
    "Chef's Kiss": {"a3bcc2": body(
        modify(FIRST, "gain_control", until="forever"), {"copy_spell": {"what": FIRST, "new_targets": False}}, {"change_targets": {
            "of": {"together": [FIRST, "last"]}, "random": True, "only": {"any_of": [
                {"player": "opponent"}, {"permanent": {"not": YOURS}}, {"spell": "any"}, {"ability": "any"}, {"card_in": {"zone": "graveyard", "filter": "any"}}]}}},
        targets=[target({"spell": {"targets_only": {"any_of": [{"player": "any"}, {"permanent": "any"}]}}})])},
    "Grip of Chaos": {"31accc": [when(
        {"put_on_stack": "single_target"}, {"change_targets": {"of": "that", "random": True}}, **{"if": {"matches": ["that", "single_target"]}})]},
    "Hinata, Dawn-Crowned": {
        "efe9c4": [{"change_cost": {"spells": "any", "by": -1, "for_targets": "any"}}],
        "b1befa": [{"change_cost": {"spells": "any", "by": 1, "for_targets": "any", "who": "opponent"}}]},
    "Vizier of Many Faces": {"affcdc": [
        {"enters_as_copy": {"of": CREATURE, "if": {"not": {"matches": ["this", {"marked": "embalmed"}]}}}},
        {"enters_as_copy": {"of": CREATURE, "except": ["no_mana_cost", {"set_colors": ["W"]}, {"add_subtype": "Zombie"}, {"mark": "embalmed"}], "if": {
            "matches": ["this", {"marked": "embalmed"}]}}}]},
    "Volo, Itinerant Scholar": {
        "23d3d9": [when({"enters": "this"}, {"create_token": {"token": {
            "name": "Volo's Journal", "types": ["artifact"], "supertypes": ["legendary"], "subtypes": ["Book"], "colors": [], "keywords": ["hexproof"],
            "abilities": [when({"casts_spell": {"what": CREATURE}}, {"choose": {"what": {"new_creature_type_of": "that"}}})]}}})],
        "6b390e": [activated([{"mana": "{2}"}, "tap"], {"draw": {"count": {"types_noted_for": FIRST}}}, targets=[
            permanent(YOURS, {"named": "Volo's Journal"})])]},
    "Pulmonic Sliver": {"f36c1f": [static({"subtype": "Sliver"}, {"add_ability": {
        "instead_of_graveyard": {"what": "this", "to": "library", "at": "top", "may": True}}})]},
    "Erdwal Illuminator": {"4d4530": [when({"does": {"who": "you", "word": "investigates"}}, {"action": "investigate"}, nth=1)]},
    "Court of Vantress": {"119cc3": [when(UPKEEP, {"if": {"is": {"has_title": {"title": "monarch"}},
        "then": [{"may": {"do": [{"create_copy": {"of": FIRST}}]}}],
        "else": [{"may": {"do": [{"become_copy": {"of": FIRST, "except": ["this_ability"]}}]}}]}},
        targets=[permanent({"any_of": [{"type": "enchantment"}, {"type": "artifact"}]}, "other", min=0)])]},
}
