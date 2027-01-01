"""The dungeons (rule 309): rooms with what they do, and where they lead."""
import by_hand
from describe import describe
from hand_cards import BASIC_LAND, CREATURE, FIRST, LAND, body, permanent

NEXT_TURN = "your_next_turn"
TREASURE = {"create_token": {"token": "Treasure"}}


def modify(what, *gives, until=NEXT_TURN):
    return {"modify": {"what": what, "gives": list(gives), "until": until}}


def on_a_creature(*effects):
    return body(*effects, targets=[permanent(CREATURE)])


def grow(n):
    return on_a_creature({"put_counters": {"on": FIRST, "kind": "+1/+1", "count": n}})


def each_loses(n):
    return {"lose_life": {"who": "each_player", "amount": n}}


def unless(cost):
    """ "Each player loses 2 life unless they" do this """
    return body({"pay": {"who": "each_player", "cost": [cost], "else": [{"lose_life": {"who": "that_player", "amount": 2}}]}})


# For each room, from the top: its name, the numbers of the next ones, and what it does.
DUNGEONS = {
    "Lost Mine of Phandelver": [
        ("Cave Entrance", [1, 2], body({"scry": 1})),
        ("Goblin Lair", [3, 4], body({"create_token": {"token": "1/1 red Goblin creature token"}})),
        ("Mine Tunnels", [4, 5], body(TREASURE)),
        ("Storeroom", [6], grow(1)),
        ("Dark Pool", [6], body({"lose_life": {"who": "each_opponent", "amount": 1}}, {"gain_life": {"amount": 1}})),
        ("Fungi Cavern", [6], on_a_creature(modify(FIRST, {"add_pt": [-4, 0]}))),
        ("Temple of Dumathoin", [], body({"draw": {}})),
    ],
    "Dungeon of the Mad Mage": [
        ("Yawning Portal", [1], body({"gain_life": {"amount": 1}})),
        ("Dungeon Level", [2, 3], body({"scry": 1})),
        ("Goblin Bazaar", [4], body(TREASURE)),
        ("Twisted Caverns", [4], on_a_creature(modify(FIRST, {"rule": "cant_attack"}))),
        ("Lost Level", [5, 6], body({"scry": 2})),
        ("Runestone Caverns", [7], body({"exile": {"top_cards": {"who": "you", "count": 2}}}, {"may_play": {"what": "last", "until": "forever"}})),
        ("Muiral's Graveyard", [7], body({"create_token": {"token": "1/1 black Skeleton creature token", "count": 2}})),
        ("Deep Mines", [8], body({"scry": 3})),
        ("Mad Wizard's Lair", [], body({"draw": {"count": 3}}, {"reveal": "drawn"}, {"cast": {"what": "drawn", "free": True, "count": 1}})),
    ],
    "Tomb of Annihilation": [
        ("Trapped Entry", [1, 3], body(each_loses(1))),
        ("Veils of Fear", [2], unless({"discard": {}})),
        ("Sandfall Cell", [4], unless({"sacrifice": {"what": {"any_of": [CREATURE, {"type": "artifact"}, LAND]}}})),
        ("Oubliette", [4], body({"discard": {}}, *({"sacrifice": {"what": {"type": t}}} for t in ("creature", "artifact", "land")))),
        ("Cradle of the Death God", [], body({"create_token": {"token": "The Atropal, a legendary 4/4 black God Horror creature token with deathtouch"}})),
    ],
    "Undercity": [
        ("Secret Entrance", [1, 2], body({"search": {"what": BASIC_LAND, "to": "hand"}})),
        ("Forge", [3, 4], grow(2)),
        ("Lost Well", [4, 5], body({"scry": 2})),
        ("Trap!", [6], body({"lose_life": {"who": FIRST, "amount": 5}}, targets=[{"what": {"player": "any"}}])),
        ("Arena", [6, 7], on_a_creature(modify(FIRST, {"combat": "goaded"}))),
        ("Stash", [7], body(TREASURE)),
        ("Archives", [8], body({"draw": {}})),
        ("Catacombs", [8], body({"create_token": {"token": "4/1 black Skeleton creature token with menace"}})),
        ("Throne of the Dead Three", [], body(
            {"reveal": {"top_cards": {"who": "you", "count": 10}}}, {"pick": {"from": {"top_cards": {"who": "you", "count": 10}}, "what": CREATURE}},
            {"put_onto_battlefield": {"what": "picked", "counters": [["+1/+1", 3]]}},
            modify("last", {"add_keyword": "hexproof"}), {"shuffle": "you"})),
    ],
}


def cards(conv):
    """The definitions. Nobody has them in a deck, as with tokens."""
    for name, rooms in DUNGEONS.items():
        out = []
        for room, after, does in rooms:
            does = by_hand.filled(conv, does, conv.ctx(spell=True))
            out.append({"name": room, **({"next": after} if after else {}), "do": does, "text": describe({"types": ["sorcery"], "spell": does})})
        kind = {"subtypes": [name]} if name == "Undercity" else {}
        yield {"name": name, "types": ["dungeon"], **kind, "token": True, "rooms": out}
