"""Effects that change the text of a spell or permanent (rule 612)."""
import re

from effects import rule
from phrases import fail, objects

KINDS = {"color word": "color", "basic land type": "land_type", "creature type": "creature_type"}
ONE = r"one (" + "|".join(KINDS) + r") with (another|[A-Z][a-z]+)"


@rule(r"change the text of (.+?) by replacing all instances of (one .+?)( until end of turn)?")
def r_change_text(m, c, p):
    words, to = [], None
    for part in m[2].split(" or "):
        one = re.fullmatch(ONE, part, re.I)
        if not one:
            fail("words", m[0])
        words.append(KINDS[one[1].lower()])
        to = None if one[2] == "another" else one[2]
    if to and words != ["creature_type"]:
        fail("words", m[0])
    what = objects(m[1], c)
    e = {"what": what, "words": words, **({"to": to} if to else {}), **({"until": "end_of_turn"} if m[3] else {})}
    c.it = what
    return [{"change_text": e}]
