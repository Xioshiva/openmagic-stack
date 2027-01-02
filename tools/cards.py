#!/usr/bin/env python3
"""Real Magic cards: add a new set, and look at, correct or try out single cards. Run it anywhere in the repository.

A new set (docs/NEW_SET.md is the guide):
    set CODE ...        does what it can by itself and says what comes next. Run it again after each step
    lists CODE ...      brings the lists of cards and the formats up to date
    test CODE ...       plays the scenes of the set's cards, and random games with them

Cards, by name or "CODE" for all new ones of a set:
    words CARD ...      the printed words, with the official rulings
    lines CARD ...      each line with its key for hand_*.py, and what the converter did not understand
    def CARD ...        our definition and our description of it
    again CARD ...      converts these again and puts them into the pack
    play FILE|WORD      plays the scenes of a file, or those with this word in their title, and tells what happens
    keep FILE           adds the scenes of a file to those in the repository, with the states that they lead to
    like REGEX          cards whose definition has this, the shortest first
    enum NAME ...       the words that an enum of crates/core/src/card.rs knows, such as Effect, Trigger, Filter, Condition

All cards:
    get                 downloads the data of all cards (about 8 minutes, only needed for `all`)
    all                 converts everything again and says which cards were lost. It writes nothing then
    changed COMMIT      cards that are new, gone or defined in another way since a commit

The data comes from Scryfall and is kept in ~/.cache/card-data, or where CARD_DATA says. Never put it into the repository:
the texts belong to Wizards of the Coast. Read https://scryfall.com/docs/api first.
"""
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[1]
TOOLS = ROOT / "tools/cardgen"
PACK = ROOT / "crates/cards/data/magic"
SCENES = ROOT / "crates/cards/tests/scenes"
DATA = pathlib.Path(os.environ.get("CARD_DATA") or pathlib.Path.home() / ".cache/card-data")
EVERY_SET = "(f:vintage or banned:vintage or restricted:vintage)"
# These are not cards of a deck, or only jokes.
NO_CARDS = {"token", "double_faced_token", "emblem", "art_series", "planar", "scheme", "vanguard"}
HOURS = 12  # Previews come every day before a release.


# ---- Data ----

def ask(url):
    """A page of Scryfall's answers. It asks for patience between two of them."""
    head = {"User-Agent": "card-converter/1.0", "Accept": "application/json"}
    for left in range(5, -1, -1):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=head), timeout=60) as answer:
                time.sleep(0.6)
                return json.load(answer)
        except OSError as e:
            if isinstance(e, urllib.error.HTTPError) and e.code == 404 or not left:
                raise
            time.sleep(20)


def search(query, unique="cards"):
    url = "https://api.scryfall.com/cards/search?order=name&unique=" + unique + "&q=" + urllib.parse.quote(query)
    while url:
        page = ask(url)
        yield from page["data"]
        url = page.get("next_page")


def save(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def get():
    cards = list(search(EVERY_SET))
    rides = {}
    for c in sorted(search("t:attraction", "prints"), key=lambda c: c["collector_number"]):
        if c.get("security_stamp") != "acorn":
            kinds = rides.setdefault(c["name"], {**c, "attraction_versions": []})["attraction_versions"]
            if c["attraction_lights"] not in kinds:
                kinds.append(c["attraction_lights"])
    there = {c["name"] for c in cards}
    cards += [c for name, c in rides.items() if name not in there]
    save(DATA / "cards.json", cards)
    print(len(cards), "cards")


def for_decks(c):
    return (c["layout"] not in NO_CARDS and c.get("security_stamp") != "acorn" and c["set_type"] not in ("funny", "memorabilia")
            and not c.get("digital"))


def of_set(code):
    """The cards of a set, downloaded again after some hours."""
    path = DATA / "sets" / f"{code}.json"
    if not path.exists() or time.time() - path.stat().st_mtime > HOURS * 3600:
        try:
            save(path, [c for c in search(f"e:{code}") if for_decks(c)])
        except urllib.error.HTTPError as e:
            sys.exit(f"Scryfall has no cards of a set {code!r} ({e}). The codes are at https://scryfall.com/sets")
    return load(path)


def known_data():
    """What was downloaded so far, by name. A set counts more than the large file, because it is newer or more special."""
    files = [DATA / "cards.json", *sorted((DATA / "sets").glob("*.json"), key=lambda p: p.stat().st_mtime)]
    return {c["name"]: c for p in files if p.exists() for c in load(p)}


def find(words):
    """The data of cards by name, by the name of their front, or of all new cards of a set."""
    there = known_data()
    fronts = {name.split(" // ")[0]: c for name, c in there.items()}
    out = []
    for word in words:
        card = there.get(word) or fronts.get(word)
        if not card and re.fullmatch(r"[a-z0-9]{3,6}", word):
            out += new_cards([word])
            continue
        if not card:
            try:
                card = ask("https://api.scryfall.com/cards/named?exact=" + urllib.parse.quote(word))
            except urllib.error.HTTPError:
                sys.exit(f"There is no card {word!r}")
            save(DATA / "sets" / "single.json", [c for c in (*single(), card)])
        out.append(card)
    return out


def single():
    path = DATA / "sets" / "single.json"
    return load(path) if path.exists() else []


# ---- The converter and the pack ----

def converter():
    """The modules of tools/cardgen, which know all subtypes that there are."""
    sys.path.insert(0, str(TOOLS))
    import convert
    import words
    words.learn_subtypes(list(known_data().values()))
    for d in pack().values():
        for face in (d, *d.get("faces", [])):
            for s in face.get("subtypes", []):
                words.SUBTYPES.setdefault(s.lower(), s)
                if "planeswalker" in face.get("types", []):
                    words.PLANESWALKERS.add(s)
    return convert


def definitions(text):
    return {d["name"]: d for d in map(json.loads, text.splitlines())}


def pack():
    return definitions((PACK / "cards.jsonl").read_text(encoding="utf-8"))


def bare(d):
    """A definition without our descriptions."""
    if isinstance(d, dict):
        return {k: bare(v) for k, v in d.items() if k != "text"}
    return [bare(x) for x in d] if isinstance(d, list) else d


def line(d):
    return json.dumps(d, ensure_ascii=False, separators=(",", ":")) + "\n"


def put(cards):
    """Converts cards and puts them into the pack. Returns the names of those that changed and why the others failed."""
    convert = converter()
    from describe import describe
    backs, cards = [c for c in cards if convert.melded(c)], [c for c in cards if not convert.melded(c)]
    done, failed, tokens = convert.convert(cards, backs)
    done = {d["name"]: d for d in done.values()}  # the pack has a card with an Adventure under the name of its front
    for d in (*done.values(), *tokens.values()):
        d["text"] = describe(d)
    there = pack()
    changed = [name for name, d in done.items() if there.get(name) != json.loads(line(d))]
    if changed:
        there.update(done)
        (PACK / "cards.jsonl").write_text("".join(line(there[n]) for n in sorted(there)), encoding="utf-8")
        text = (PACK / "tokens.jsonl").read_text(encoding="utf-8")
        ids = {d.get("id") or d["name"] for d in map(json.loads, text.splitlines())}
        text += "".join(line(d) for d in tokens.values() if (d.get("id") or d["name"]) not in ids)
        (PACK / "tokens.jsonl").write_text(text, encoding="utf-8")
    return changed, failed


# ---- Single cards ----

def words(names):
    for c in find(names):
        for f in c.get("card_faces") or [c]:
            size = "/".join(f[k] for k in ("power", "toughness") if k in f) or f.get("loyalty") or f.get("defense") or ""
            print("==", f["name"], f.get("mana_cost", ""), "|", f.get("type_line", ""), size)
            print(f.get("oracle_text", ""))
        for r in ask(f"https://api.scryfall.com/cards/{c['id']}/rulings")["data"]:
            print("  Ruling:", r["comment"])


def lines(names):
    cards = find(names)
    convert = converter()
    import by_hand
    seen, real = {}, by_hand.find

    def spy(name, text):
        seen.setdefault(name, {})[text] = real(name, text)
        return seen[name][text]
    by_hand.find = spy
    for c in cards:
        seen.clear()
        _, failed, _ = convert.convert([c])
        print("==", c["name"], *(f"\n  not understood: {x[:300]}" for x in failed.get(c["name"], [])))
        for face, all_lines in seen.items():
            print("  --", face)
            for text, given in all_lines.items():
                print("   ", by_hand.key(text), "(by hand)" if given else "", text.replace("\n", "\n           "))
    by_hand.find = real


def show(names):
    there = pack()
    for n in [c["name"] for c in find(names)] if any(n not in there for n in names) else names:
        d = there.get(n)
        print("==", n, "\n" + d["text"] + "\n" + line(bare(d)) if d else "is not defined")


def again(names):
    changed, failed = put(find(names))
    for name, why in failed.items():
        print("not understood:", name, *(f"\n  {x[:300]}" for x in why))
    print("changed in the pack:", "; ".join(changed) or "nothing")


def like(words):
    found = []
    for text in (PACK / "cards.jsonl").read_text(encoding="utf-8").splitlines():
        if re.search(words[0], text):
            found.append(text)
    for text in sorted(found, key=len)[:12]:
        print(line(bare(json.loads(text))), end="")
    print(len(found), "cards")


def enum(names):
    text = (ROOT / "crates/core/src/card.rs").read_text(encoding="utf-8")
    for n in names:
        body = re.search(r"pub enum %s \{\n(.*?)\n\}" % n, text, re.S)
        if not body:
            sys.exit(f"There is no enum {n}, only " + ", ".join(re.findall(r"pub enum (\w+)", text)))
        print(f"## {n}\n{body[1]}")


# ---- Scenes ----

def cargo(*args, **env):
    return subprocess.run(["cargo", *args], cwd=ROOT, env={**os.environ, **env}).returncode == 0


def play(words):
    path = pathlib.Path(words[0])
    what = {"SCENES": str(path.resolve())} if path.exists() else {"SCENE": words[0]}
    return cargo("test", "-q", "-p", "rules-cards", "--features", "magic", "--test", "scene", "--", "--nocapture", **what)


def scenes_of(path):
    """The titles of a file's scenes, and what each of them says. Two can have the same title."""
    text = path.read_text(encoding="utf-8") if path.exists() else ""
    return [(title, body.strip("\n") + "\n") for title, body in (s.split("\n", 1) for s in ("\n" + text).split("\n== ")[1:])]


def keep(words):
    def order(scene):
        return re.sub(r"^(The|A) ", "", scene[0])
    new = scenes_of(pathlib.Path(words[0]))
    for path in sorted(SCENES.glob("*.txt")):
        first, last = path.stem[0], path.stem[-1]
        mine = [s for s in new if first <= order(s)[0].lower() <= last]
        if mine:
            titles = {title for title, _ in mine}
            there = [s for s in scenes_of(path) if s[0] not in titles]
            path.write_text("\n".join(f"== {title}\n{body}" for title, body in sorted(there + mine, key=order)), encoding="utf-8")
            new = [s for s in new if s not in mine]
    if new:
        print("These titles don't begin with a letter from a to z, so they were left out:", *(s[0] for s in new), sep="\n  ")
    cargo("test", "-q", "-p", "rules-cards", "--features", "magic", "--test", "scene", SCENES_WRITE="1")
    print("Read what `git diff crates/cards/tests/scenes` shows: a scene keeps what the game does now, right or wrong.")


def played():
    """Everything that was ever played, as one text to look for names in."""
    return "".join(p.read_text(encoding="utf-8") for k in ("txt", "rs") for p in (ROOT / "crates/cards/tests").rglob("*." + k))


def draft(name, d):
    """A first scene for a card, to go on from."""
    types, out = d.get("types", []), ["A: Grizzly Bears", "B: Hill Giant", f"Ah: {name}"]
    out += [f"c {name}", "s"] if "land" in types else [f"cr {name}", "s"]
    n = 0
    for a in d.get("abilities", []):
        if "activated" in a:
            slow = "t 3\n" if "tap" in a["activated"].get("cost", []) and "creature" in types and not n else ""
            out.append(f"{slow}ar {name}{f' #{n}' if n else ''}")
            n += 1
    if "creature" in types:
        out += ["t 3", f"atk {name}"]
    return f"== {name}\n" + "\n".join([*out, "s"]) + "\n"


# ---- A new set ----

def new_cards(codes):
    """Cards of these sets that no older set had."""
    out = {}
    for code in codes:
        out.update({c["name"]: c for c in of_set(code) if not c.get("reprint")})
    return list(out.values())


def plain(d):
    """Whether there is nothing to try out: no abilities, or only well-known keywords."""
    return not any(d.get(k) for k in ("abilities", "effect", "spell", "modes", "faces", "ways")) and "static" not in json.dumps(d)


def add_set(codes):
    sets = [ask(f"https://api.scryfall.com/sets/{code}") for code in codes]
    everything = [c for code in codes for c in of_set(code)]
    cards = new_cards(codes)
    print("; ".join(f"{s['name']} ({s['code']}), {s['released_at']}" for s in sets))
    there = pack()
    lost = [c["name"] for c in everything if c.get("reprint") and c["name"] not in there and front(c) not in there]
    if lost:
        print("Older cards that the pack doesn't have yet, add them with `again`:", "; ".join(lost))
    if not cards:
        return print("All of its cards are from older sets, so there is nothing to define. Go on with `lists`.")

    step(1, "Definitions")
    changed, failed = put(cards)
    print(f"  {len(cards) - len(failed)} of {len(cards)} new cards are defined" + (f", changed now: {'; '.join(changed)}" if changed else ""))
    words_of_engine = {k["name"].replace("_", " ") for k in load(ROOT / "crates/core/src/keywords.json")}
    if failed:
        print("  Not understood:")
        for name, why in failed.items():
            print(f"    {name}:", *(f"\n      {x[:300]}" for x in why))
        named = {k.lower() for c in cards if c["name"] in failed for k in c.get("keywords", [])} - words_of_engine
        if named:
            print("  Keywords on them that may need something new:", ", ".join(sorted(named)))
        return next_step(f"""Write the lines that were not understood by hand, in tools/cardgen/hand_{codes[0]}.py.
`lines "CARD"` shows each line with the key that it needs there, `like` finds cards with something similar.
See "Lines by hand" in docs/NEW_SET.md.""")

    step(2, "Reading")
    import check
    there = pack()
    tokens = {d.get("id") or d["name"]: d for d in map(json.loads, (PACK / "tokens.jsonl").read_text(encoding="utf-8").splitlines())}
    for c in cards:
        d = there.get(c["name"]) or there[front(c)]
        for found in check.problems(c, d, tokens):
            print(f"  {c['name']}: {found}")
    print("  Compare each of the lines above with `words` and `def`. Most are harmless, some are mistakes.")

    step(3, "Playing")
    text = played()
    left = [c["name"] for c in cards if not plain(there.get(c["name"]) or there[front(c)]) and front(c) not in text]
    print(f"  {len(cards) - len(left)} of {len(cards)} have a scene or a test, or need none")
    if left:
        path = DATA / "sets" / f"{codes[0]}-scenes.txt"
        old = "; ".join(title for title, _ in scenes_of(path))
        drafts = {n: draft(front_name(n), there.get(n) or there[front_name(n)]) for n in left if n not in old}
        with path.open("a", encoding="utf-8") as f:
            f.write("".join("\n" + d for d in drafts.values()))
        print("  Not yet:", "; ".join(left))
        return next_step(f"""Play them. {path}
has a first scene for each. Change it so that every sentence of the card happens once, then
    python3 tools/cards.py play {path}
Compare what happens with `words`, sentence by sentence. Correct the definition if it is wrong. Then
    python3 tools/cards.py keep {path}
See "Playing the cards" in docs/NEW_SET.md.""")

    step(4, "Lists")
    listed = (ROOT / "docs/MAGIC_CARDS.md").read_text(encoding="utf-8")
    pools = (PACK / "pools.txt").read_text(encoding="utf-8")
    missing = [c["name"] for c in cards if not (front(c) in listed and front(c) in pools)]
    if missing:
        print("  Not in them yet:", "; ".join(missing[:20]))
        return next_step(f"    python3 tools/cards.py lists {' '.join(codes)}")
    print("  They have all of the cards. Run `lists` again on the day of the release and after bans.")

    step(5, "Tests and the pull request")
    return next_step(f"""    python3 tools/cards.py test {' '.join(codes)}
Then open a pull request. Say which cards were written by hand, and what you were not sure about.""")


def front(c):
    """The name that a card has in the pack: that of its front, unless both halves are one card."""
    return front_name(c["name"])


def front_name(name):
    return name if name in pack_names() else name.split(" // ")[0]


def pack_names(cache={}):
    if not cache:
        cache.update(dict.fromkeys(pack()))
    return cache


def step(n, name):
    print(f"\n{n}. {name}")


def next_step(text):
    print("\nNext:\n" + text)


def lists(codes):
    cards = {c["name"]: c for code in codes for c in of_set(code)}
    total = PACK / "total.txt"
    total.write_text(f"{max(int(total.read_text()), len(pack()))}\n")
    with tempfile.TemporaryDirectory() as folder:
        some = pathlib.Path(folder) / "some.json"
        save(some, list(cards.values()))
        subprocess.run([sys.executable, str(ROOT / "tools/formats/update.py"), str(some), "--some"], check=True)
    return cargo("run", "-q", "-p", "rules-cards", "--features", "magic", "--bin", "card-list")


def test(codes):
    names = [front(c) for c in new_cards(codes)]
    path = DATA / "sets" / f"{codes[0]}-names.txt"
    path.write_text("\n".join(names) + "\n", encoding="utf-8")
    base = ("test", "-q", "-p", "rules-cards", "--features", "magic")
    seed = str(int(time.time()) % 1_000_000)
    return all((
        cargo(*base, "--lib", "--test", "pack", "--test", "scene"),
        cargo(*base, "--test", "magic", "random_games", MAGIC_NAMES=str(path), MAGIC_GAMES="100", MAGIC_SEED=seed),
        cargo("test", "-q", "-p", "rules-formats"),
    )) and not print("\nAll passed.")


# ---- All cards ----

def everything():
    if not (DATA / "cards.json").exists():
        sys.exit("`get` comes first")
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        new = {d["name"]: d for p in (DATA / "sets").glob("*.json") for d in load(p) if for_decks(d)}
        data = {c["name"]: c for c in load(DATA / "cards.json")}
        save(folder / "cards.json", list({**new, **data}.values()))
        subprocess.run([sys.executable, "convert.py", str(folder / "cards.json"), "--failed", str(folder / "failed.json"),
                        "--out", str(folder / "pack")], cwd=TOOLS, check=True)
        made = definitions((folder / "pack/cards.jsonl").read_text(encoding="utf-8"))
        lost = sorted(set(pack()) - set(made))
        if lost:
            sys.exit("These were lost, so nothing was written:\n  " + "\n  ".join(lost))
        for name in ("cards.jsonl", "tokens.jsonl", "dungeons.jsonl", "total.txt"):
            (PACK / name).write_text((folder / "pack" / name).read_text(encoding="utf-8"), encoding="utf-8")
        print(len(made), "cards written")


def changed(words):
    shown = ["git", "show", f"{words[0]}:crates/cards/data/magic/cards.jsonl"]
    old = definitions(subprocess.run(shown, cwd=ROOT, capture_output=True, text=True, check=True).stdout)
    new = pack()
    for what, names in (("new", set(new) - set(old)), ("gone", set(old) - set(new)),
                        ("changed", {n for n in new if n in old and bare(new[n]) != bare(old[n])})):
        print(len(names), what + ":", "; ".join(sorted(names)[:300]))


TODO = {"set": add_set, "lists": lists, "test": test, "words": words, "lines": lines, "def": show, "again": again, "play": play,
        "keep": keep, "like": like, "enum": enum, "changed": changed}

if __name__ == "__main__":
    what, rest = (sys.argv + ["help"])[1], sys.argv[2:]
    if what in TODO and rest:
        # Cargo says itself what went wrong.
        sys.exit(1 if TODO[what](rest) is False else 0)
    elif what == "get":
        get()
    elif what == "all":
        everything()
    else:
        print(__doc__)
