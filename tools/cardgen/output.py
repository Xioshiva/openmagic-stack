"""Writes the card pack and the list of implemented cards."""
import json
import traceback

from describe import describe


def write(folder, cards, done, tokens, sheets, dungeons):
    folder.mkdir(parents=True, exist_ok=True)

    def lines(defs):
        return "".join(json.dumps(d, ensure_ascii=False, separators=(",", ":")) + "\n" for d in defs)
    wrong = []
    for d in list(done.values()) + list(tokens.values()):
        try:
            d["text"] = describe(d)
        except (AttributeError, KeyError, TypeError, ValueError) as e:
            at = traceback.extract_tb(e.__traceback__)[-2:]
            wrong.append(f"{d['name']}: {e!r} in " + " in ".join(f"{f.name}:{f.lineno}" for f in at))
    if wrong:
        raise SystemExit("No words in describe.py for:\n" + "\n".join(wrong))
    (folder / "cards.jsonl").write_text(lines(done[n] for n in sorted(done)))
    (folder / "tokens.jsonl").write_text(lines(tokens[n] for n in sorted(tokens)))
    (folder / "dungeons.jsonl").write_text(lines(dungeons))
    if sheets:
        (folder / "stickers.jsonl").write_text(lines(sheets[n] for n in sorted(sheets)))
    (folder / "total.txt").write_text(f"{len(cards)}\n")
