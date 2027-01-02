"""Nauctis: The Sunken Realm, lines that are written by hand. See by_hand.py."""
from hand_cards import *  # noqa: F403

CARDS = {
    "Goramou the Coral-Taken": {"f57919": [when(
        {"discards_one": {"what": LAND}},
        {"pick": {"from": {"among": {"those": "those", "what": {"in_zone": "graveyard"}}}, "up_to": True}},
        {"exile": "picked"},
        {"if": {"is": FOUND, "then": [{"later": {
            "when": {"step_begins": {"step": "end", "whose": "any"}},
            "do": [{"put_onto_battlefield": {"what": "last", "tapped": True}}]}}]}},
        one_or_more=True)]},
}
