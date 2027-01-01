"""Writes the card pack and the list of implemented cards."""
import json

from describe import describe


def write(folder, cards, done, tokens, sheets, dungeons):
    folder.mkdir(parents=True, exist_ok=True)

    def lines(defs):
        return "".join(json.dumps(d, ensure_ascii=False, separators=(",", ":")) + "\n" for d in defs)
    for d in list(done.values()) + list(tokens.values()):
        d["text"] = describe(d)
    (folder / "cards.jsonl").write_text(lines(done[n] for n in sorted(done)))
    (folder / "tokens.jsonl").write_text(lines(tokens[n] for n in sorted(tokens)))
    (folder / "dungeons.jsonl").write_text(lines(dungeons))
    if sheets:
        (folder / "stickers.jsonl").write_text(lines(sheets[n] for n in sorted(sheets)))
    (folder / "total.txt").write_text(f"{len(cards)}\n")
