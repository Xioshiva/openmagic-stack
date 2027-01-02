#!/usr/bin/env python3
"""Writes docs/messages.d.ts: what is in every JSON message of the engine, as TypeScript types, from the Rust code.

    python3 tools/messages.py               writes the file
    python3 tools/messages.py --check       fails if the file is not what the code says
    python3 tools/messages.py --play PATH   plays games with the program rules-cli and compares every message with the types

The comments in the code become the comments in the file, so a field is explained where it is declared.
"""
import json
import pathlib
import random
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
FILE = ROOT / "docs/messages.d.ts"
BEGIN = ["Request", "Response", "EventLine", "Event", "Record", "DraftRequest", "DraftResponse", "DraftRecord", "CardSet"]
# What only has a part of a card's definition in it.
CARD = ("Ability", "Body", "Cost", "Costs", "CostItem", "Duration", "Effect", "EntersWith", "Filter", "Giver", "Keyword", "ManaRule",
        "Modification", "NamedAction", "Part", "PlayerRule", "Restriction", "Topic", "DamageSpec", "Room", "Sel", "Condition",
        "Trigger", "Value", "CombatRule", "Untargetable", "SpellsOr", "AttackOf", "Who")
# What is written in its own way.
OWN = {"ManaCost": 'string', "ManaPool": "[w: number, u: number, b: number, r: number, g: number, c: number]",
       "Zones": "Zone | Zone[]"}
ABOUT = {"ManaCost": 'Such as "{2}{R}{R}".', "ManaPool": "How much there is of each type, colourless last."}
PLAIN = {"bool": "boolean", "String": "string", "str": "string", "char": "string",
         **dict.fromkeys(("u8", "u16", "u32", "u64", "usize", "i8", "i16", "i32", "i64", "f32"), "number")}


# ---- Reading the code ----

def parts(text, sep=","):
    """Splits at the commas that are not inside of something."""
    out, depth, at = [], 0, 0
    for i, c in enumerate(text):
        if c in "([{<":
            depth += 1
        elif c in ")]}" or c == ">" and text[i - 1] not in "-=":
            depth -= 1
        elif c == sep and not depth:
            out.append(text[at:i])
            at = i + 1
    return [p for p in (*out, text[at:]) if p.strip()]


def closing(text, at):
    """The end of what opens at this place."""
    depth = 0
    for i in range(at, len(text)):
        depth += text[i] in "([{"
        depth -= text[i] in ")]}"
        if not depth:
            return i
    raise ValueError(text[at:at + 80])


def opened(text):
    """A piece of code without its comments and attributes, and those."""
    doc, serde = [], ""
    while True:
        text = text.strip()
        if text.startswith("///"):
            line, _, text = text.partition("\n")
            doc.append(line[3:].strip())
        elif text.startswith("//"):
            text = text.partition("\n")[2]
        elif text.startswith("#["):
            end = closing(text, 1)
            serde += text[2:end] if text.startswith("#[serde") else ""
            text = text[end + 1:]
        else:
            return " ".join(doc), serde, text


def without_comments(text):
    """Commas and brackets in comments would confuse the rest, so they become something else for a while."""
    return re.sub(r"///?[^\n]*", lambda m: m[0].translate(HIDE), text)


HIDE = {ord(c): chr(0xE000 + i) for i, c in enumerate("()[]{}<>,;")}
SHOW = {v: chr(k) for k, v in HIDE.items()}
SHOW = {ord(k): v for k, v in SHOW.items()}


def snake(name):
    return re.sub(r"(?<!^)(?=[A-Z])", "_", name).lower()


class Code:
    """All types of the crates whose types are in messages."""

    def __init__(self):
        self.types = {}
        for crate in ("core", "formats", "session", "draft"):
            for path in sorted((ROOT / "crates" / crate / "src").glob("*.rs")):
                self.read(without_comments(path.read_text(encoding="utf-8").split("\n#[cfg(test)]")[0]))

    def read(self, text):
        for m in re.finditer(r"id_type!\(", text):
            doc, _, rest = opened(text[m.end():closing(text, m.end() - 1)])
            self.types[rest.split(",")[0].strip()] = (doc, "", "alias", "number")
        for m in re.finditer(r"((?:^(?:///|#\[)[^\n]*\n)*)^pub (struct|enum|type) (\w+)", text, re.M):
            doc, serde, _ = opened(m[1])
            if m[2] == "type":
                self.types.setdefault(m[3], (doc, serde, "alias", text[m.end():].split("=", 1)[1].split(";")[0]))
                continue
            at = re.compile(r"[({;]").search(text, m.end()).start()
            body = text[at + 1:closing(text, at)] if text[at] != ";" else ""
            kind = m[2] if text[at] == "{" else "tuple"
            self.types.setdefault(m[3], (doc, serde, kind, body))

    def fields(self, body):
        """Name, type, comment, whether it can be missing, and whether it is only for the engine."""
        for part in parts(body):
            doc, serde, text = opened(part)
            m = re.match(r"(pub(?:\(crate\))? )?(?:r#)?(\w+)\s*:\s*(.*)", text, re.S)
            name = re.search(r'rename = "([^"]+)"', serde)
            if "serde(skip)" in serde:
                continue
            yield {"name": name[1] if name else m[2], "type": "String" if "text_number" in serde else m[3].strip(), "doc": doc, "flat": "flatten" in serde,
                   "missing": "skip_serializing_if" in serde, "default": "default" in serde, "inner": m[1] == "pub(crate) "}

    def variants(self, body, serde_of_all):
        for part in parts(body):
            doc, serde, text = opened(part)
            name = re.match(r"\w+", text)[0]
            other = re.search(r'rename = "([^"]+)"', serde)
            rest = text[len(name):].strip()
            kind = {"{": "struct", "(": "tuple"}.get(rest[:1], "unit")
            yield {"name": other[1] if other else snake(name) if "rename_all" in serde_of_all else name, "doc": doc, "kind": kind,
                   "body": rest[1:closing(rest, 0)] if kind != "unit" else ""}


# ---- The types ----

class Writer:
    def __init__(self, code):
        self.code, self.out, self.todo = code, dict.fromkeys(BEGIN), list(BEGIN)

    def type(self, t):
        t = re.sub(r"\s+", " ", t.strip()).removeprefix("&").strip()
        t = re.sub(r"^(?:\w+::)+", "", t)
        m = re.fullmatch(r"(\w+)\s*<(.*)>", t)
        if t.startswith("("):
            return "[" + ", ".join(self.type(x) for x in parts(t[1:-1])) + "]"
        if t.startswith("["):
            inner, n = t[1:-1].rsplit(";", 1)
            return "[" + ", ".join([self.type(inner)] * int(n)) + "]"
        if m:
            args = [self.type(x) for x in parts(m[2])]
            if m[1] in ("Arc", "Box", "Rc"):
                return args[0]
            if m[1] == "Option":
                return args[0] + " | null"
            if m[1] in ("Vec", "BTreeSet", "VecDeque"):
                return f"({args[0]})[]" if " | " in args[0] else args[0] + "[]"
            if m[1] == "BTreeMap":
                return f"{{ [key: string]: {args[1]} }}"
            raise ValueError(t)
        if t in PLAIN:
            return PLAIN[t]
        if t in CARD:
            return "CardPart"
        if t not in self.out:
            self.out[t] = None
            self.todo.append(t)
        return t

    def object(self, fields, tag=None, deep="  "):
        """An object type with a comment for each field."""
        lines, either = [f'type: "{tag}"'] if tag else [], []
        for f in fields:
            if f["inner"]:
                lines += ["/** Only for the engine itself. */", f"{f['name']}{'?' if f['missing'] else ''}: unknown"]
                continue
            if f["flat"] and f["type"].startswith("Option<"):
                either.append(self.type(f["type"][7:-1]))
                continue
            if f["flat"]:
                doc, _, _, body = self.code.types[f["type"]]
                lines += self.object(self.code.fields(body), deep="")[1:-1]
                continue
            t, missing = self.type(f["type"]), f["missing"] or f["default"] and self.asked
            t = t.removesuffix(" | null") if missing else t
            lines += comment(f["doc"], "") + [f"{f['name']}{'?' if missing else ''}: {t}"]
        return ["{", *(deep + x for x in lines), "}" + "".join(f" & ({t} | {{}})" for t in either)]

    def enum(self, serde, body):
        tag = re.search(r'tag = "(\w+)"', serde)
        plain = "untagged" in serde
        out, small = [], []
        for v in self.code.variants(body, serde):
            if v["kind"] == "unit":
                here = [f'{{ type: "{v["name"]}" }}' if tag else "null" if plain else f'"{v["name"]}"']
            elif v["kind"] == "struct":
                fields = list(self.code.fields(v["body"]))
                here = self.object(fields, tag and v["name"])
                if not tag and not plain:
                    here = [f"{{ {v['name']}: {{", *here[1:-1], here[-1] + " }"]
            else:
                inner = [self.type(opened(x)[2]) for x in parts(v["body"])]
                t = inner[0] if len(inner) == 1 else "[" + ", ".join(inner) + "]"
                here = [t if plain else f'{{ type: "{v["name"]}" }} & {t}' if tag else f"{{ {v['name']}: {t} }}"]
            small.append(len(here) == 1 and not v["doc"])
            out += comment(v["doc"], "") + ["| " + here[0], *here[1:]]
        if all(small) and len(" ".join(out)) < 110:
            return [" ".join(out).removeprefix("| ")]
        return ["", *("  " + x for x in out)]

    def write(self):
        done = []
        while self.todo:
            name = self.todo.pop(0)
            self.asked = name in ("Request", "Prefs", "Skip", "StopAt", "Habit", "Always", "AutoPay", "Stops", "DraftRequest", "CardSet", "Slot")
            if name in OWN:
                done.append(comment(ABOUT.get(name, ""), "") + [f"export type {name} = {OWN[name]}"])
                continue
            doc, serde, kind, body = self.code.types[name]
            if name == "EventLine":
                body = body.replace("event: Value", "event: Event")
            if name == "Event":  # See `hide` in crates/session/src/message.rs.
                body = body.replace("Moved {\n        old: ObjectId", "Moved {\n        old: Option<ObjectId>")
                body = body.replace("Drew {\n        player: PlayerId,\n        card: ObjectId", "Drew {\n        player: PlayerId,\n        card: Option<ObjectId>")
            self.out[name] = True
            if kind == "struct":
                lines = self.object(list(self.code.fields(body)))
            elif kind == "enum":
                lines = self.enum(serde, body)
            elif kind == "alias":
                lines = [body if body == "number" else self.type(body)]
            else:
                inner = [self.type(opened(x)[2].split()[-1]) for x in parts(body)]
                lines = [inner[0] if len(inner) == 1 else "[" + ", ".join(inner) + "]"]
            done.append(comment(doc, "") + [f"export type {name} = {lines[0]}".rstrip(), *lines[1:]])
        return done


def comment(doc, deep):
    doc = re.sub(r"\[`([^`\]]+)`\]", lambda m: "`" + m[1].replace("crate::", "").replace("::", ".") + "`", doc.translate(SHOW))
    if not doc:
        return []
    lines, line = [], ""
    for word in doc.split(" "):
        if len(line) + len(word) > 104:
            lines.append(line)
            line = ""
        line += word + " "
    lines = [x.rstrip() for x in (*lines, line)]
    if len(lines) == 1:
        return [f"{deep}/** {lines[0]} */"]
    return [f"{deep}/**", *(f"{deep} * {x}" for x in lines), f"{deep} */"]


HEAD = '''// Every JSON message of a game and of a draft, as TypeScript types. docs/SESSION.md and docs/DRAFT.md explain how they
// are used, and docs/HOST.md has the requests around them. Written by tools/messages.py from the code. Do not edit it by hand.
//
// - A field with `?` is left out when there is nothing to say.
// - Ids of cards that a player may not know are `null` in events.
// - New versions can add fields and new kinds of events, decisions and choices. Ignore what you don't know.

/** A part of a card's definition, see docs/CARD_FORMAT.md. */
export type CardPart = unknown
'''


def text():
    writer = Writer(Code())
    done = writer.write()
    return HEAD + "".join("\n" + "\n".join(x) + "\n" for x in done)


# ---- Comparing with real messages ----

def play(program, games=5):
    """Random games, matches and drafts. The TypeScript compiler says whether their messages fit the types (npm install typescript)."""
    engine = subprocess.Popen([program, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

    def ask(**request):
        print(json.dumps(request), file=engine.stdin, flush=True)
        answer = json.loads(engine.stdout.readline())
        if answer["type"] == "error":
            sys.exit(f"{request}\n{answer}")
        return answer
    random.seed(1)
    decks = [d["name"] for d in ask(type="decks")["decks"]]
    seen, lines = set(), [f'import type {{ Response, Record, DraftResponse, DraftRecord }} from "{FILE.with_suffix("").with_suffix("")}"']

    def shape(x):
        """What is in it, so that the same is not checked again and again."""
        if isinstance(x, dict):
            return "{" + ",".join(f"{k}:{shape(v)}" for k, v in x.items()) + "}"
        if isinstance(x, list):
            return "[" + ",".join(sorted({shape(y) for y in x})) + "]"
        return type(x).__name__ if not isinstance(x, str) or " " in x else "str"

    def check(message, kind):
        what = shape(message)
        if what not in seen:
            seen.add(what)
            lines.append(f"export const m{len(seen)}: {kind} = {json.dumps(message)}")
    for _ in range(games):
        seats = [{"deck": random.choice(decks)} for _ in range(random.choice((2, 2, 4)))]
        best_of = random.choice((1, 3)) if len(seats) == 2 else 1
        game = ask(type="start", seed=random.randrange(10**9), seats=seats, best_of=best_of)["game"]
        state = ask(type="look", game=game, seat=0)
        for _ in range(600):
            seat = state["view"]["waiting_for"]
            if seat is None:
                if state.get("match", {}).get("next") is None:
                    break
                mine, deck = state["seat"], state["match"]["next"]["deck"]
                for seat in (mine, 1 - mine):
                    deck = deck if seat == mine else {}
                    lists = {k: deck[k] for k in ("main", "sideboard") if k in deck}
                    state = ask(type="sideboard", game=game, seat=seat, seen=state["seen"], **lists)
                    check(state, "Response")
                continue
            if seat != state["seat"]:
                state = ask(type="look", game=game, seat=seat, seen=state["seen"])
            option = random.randrange(len(state["decision"]["options"]))
            state = ask(type="choose", game=game, seat=seat, option=option, revision=state["revision"], seen=state["seen"])
            check(state, "Response")
        check(ask(type="record", game=game)["record"], "Record")
    for code in [s["code"] for s in ask(type="sets")["sets"]]:
        draft = ask(type="start_draft", sets=[code] * 2, seed=1, seats=[{"name": "Ann"}, {"bot": "rules"}])["draft"]
        state = ask(type="look", draft=draft, seat=0)
        while state["stage"] == "picking":
            check(state, "DraftResponse")
            check(ask(type="ask_bot", draft=draft, seat=0), "DraftResponse")
            state = ask(type="pick", draft=draft, seat=0, revision=state["revision"], card=random.randrange(len(state["pack"])))
        advice = ask(type="ask_bot", draft=draft, seat=0)
        for message in (state, advice, ask(type="deck", draft=draft, seat=0, main=advice["deck"]["main"])):
            check(message, "DraftResponse")
        check(ask(type="draft_record", draft=draft)["record"], "DraftRecord")
    engine.stdin.close()
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder) / "messages.ts"
        file.write_text("\n".join(lines), encoding="utf-8")
        print(len(seen), "different messages")
        sys.exit(subprocess.run(["npx", "--yes", "-p", "typescript@5", "tsc", "--noEmit", "--strict", "--skipLibCheck", "false", str(file)]).returncode)


def main():
    now = text()
    if "--check" in sys.argv:
        if FILE.read_text(encoding="utf-8") != now:
            sys.exit("docs/messages.d.ts is old: run python3 tools/messages.py")
    elif "--play" in sys.argv:
        play(sys.argv[sys.argv.index("--play") + 1])
    else:
        FILE.write_text(now, encoding="utf-8")


if __name__ == "__main__":
    main()
