#!/usr/bin/env python3
"""Everything for a new version of the engine. docs/RELEASE.md explains the steps.

    python3 tools/release.py prepare 0.2.0    writes the new version into the files
    python3 tools/release.py check v0.2.0     do the files fit this tag?
    python3 tools/release.py notes            the text for the version's page on GitHub
    python3 tools/release.py pack SYSTEM      puts the built program and C library into one file to download
    python3 tools/release.py pack browser     the same for the JavaScript packages
    python3 tools/release.py try SYSTEM       unpacks that file and plays with everything in it

Nothing here publishes anything.
"""

import datetime
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
HOME = "https://github.com/Xioshiva/openmagic-stack"
WAITING = "## Not released yet"

# What the programs and libraries are called on each system. The last one is for linking on Windows.
FILES = {
    "linux": ["rules-cli", "librules.so"],
    "macos": ["rules-cli", "librules.dylib"],
    "windows": ["rules-cli.exe", "rules.dll", "rules.dll.lib"],
}

PROGRAMS = """# OpenMagic Stack {version} for {system}

The rules of Magic as a library, and as a program that other programs can talk to. Nothing has to be installed.

| File | What it is |
|---|---|
| `{program}` | The program. `{here}{program} play` plays against a bot in the terminal, `{here}{program} serve` runs games for your program, `{here}{program} --help` has the rest |
| `{library}`, `rules.h` | The same as a C library |
| `bindings` | Files to copy into your project for Python, C#, C and JavaScript, with examples |
| `messages.d.ts` | What is in the messages, as types |

For example: `python3 bindings/python/play.py {here}{library}`

How to use it from any language: {home}/blob/v{version}/docs/HOST.md
{unsigned}"""

UNSIGNED = {
    "linux": "",
    "macos": """
The files aren't signed by Apple, so macOS refuses to open them after a download. This allows it, in this folder:
`xattr -dr com.apple.quarantine .`
""",
    "windows": """
The program isn't signed, so Windows may warn before it starts it the first time.
""",
}

BROWSER = """# OpenMagic Stack {version} for browsers and Node

The rules of Magic as WebAssembly, with the cards and computer players.

| Folder | What it is |
|---|---|
| `web` | For browsers |
| `nodejs` | For Node, with the same functions: `const engine = require('./nodejs/rules_wasm.js')` |
| `cards` | All cards, formats and ready-made decks. Without them, the engine knows only its own small set |
| `messages.d.ts` | What is in the messages, as types |

```js
import init, * as engine from './web/rules_wasm.js'
const read = async name => (await fetch(`cards/${{name}}`)).text()

await init()
engine.useCards(await read('cards.jsonl'))
engine.useFormats(await read('formats.json'), await read('pools.txt'))
const decks = JSON.parse(engine.readyDecks(await read('decks.txt'), 'modern'))
```

How to use it: {home}/blob/v{version}/docs/SESSION.md#in-javascript
"""

LEGAL = """
## License

OpenMagic Stack is free software under the Mozilla Public License 2.0, in the file `LICENSE`. Its source is at
{home}/tree/v{version}. `NOTICE.md` is about the content of Wizards of the Coast, and
`LICENSES-OF-LIBRARIES.txt` has the licenses of the libraries inside.

This is an unofficial fan project, not affiliated with Wizards of the Coast.
"""

# Two bots play with real cards in Node.
NODE = """
const fs = require('node:fs')
const engine = require('./nodejs/rules_wasm.js')
const read = name => fs.readFileSync(`cards/${name}`, 'utf8')
engine.useCards(read('cards.jsonl'))
engine.useFormats(read('formats.json'), read('pools.txt'))
const decks = JSON.parse(engine.readyDecks(read('decks.txt'), 'modern'))
const seats = decks.slice(0, 2).map(({ name, list }) => ({ name, deck: JSON.parse(engine.parseDeck(list)), bot: 'rules' }))
const game = new engine.GameSession(JSON.stringify({ format: 'modern', seed: 1, seats }))
game.runBots(1000000)
if (game.waitingFor() !== undefined) throw new Error('The game did not end')
console.log(seats.map(s => s.name).join(' against '), JSON.parse(game.handle(0, '{"type": "look"}')).view.result)
"""

# The standard library is in every Rust program, but cargo doesn't list it.
RUST = """Rust standard library
=====================
License: MIT OR Apache-2.0
https://github.com/rust-lang/rust
Copyright (c) The Rust Project Contributors

"""


def read(path):
    return (ROOT / path).read_text(encoding="utf-8")


def write(path, text):
    (ROOT / path).write_text(text, encoding="utf-8", newline="\n")


def version():
    """The version that the files have now."""
    return re.search(r'^version = "(.+)"$', read("Cargo.toml"), re.M)[1]


def replace(text, pattern, new, what):
    text, n = re.subn(pattern, new, text, flags=re.M)
    return text if n else sys.exit(f"Found no {what}")


def section(title):
    """What CHANGELOG.md says under a heading."""
    found = re.search(rf"^{re.escape(title)}[^\n]*\n(.*?)(?=^## |\Z)", read("CHANGELOG.md"), re.M | re.S)
    return found[1].strip() if found else None


def prepare(new):
    if not re.fullmatch(r"\d+\.\d+\.\d+", new):
        sys.exit("A version is three numbers, such as 0.2.0")
    if section(f"## {new},") is not None:
        sys.exit(f"CHANGELOG.md has {new} already")
    waiting = section(WAITING) or sys.exit(f"CHANGELOG.md has nothing under {WAITING!r}")
    messages = re.match(r"Messages: version \d+\.", waiting) or sys.exit("Say first which version the messages have")
    if re.fullmatch(r"Nothing yet\.", waiting[messages.end():].strip()):
        sys.exit("CHANGELOG.md says that nothing is new")
    today = datetime.date.today()
    title = f"## {new}, {today:%B} {today.day}, {today.year}"
    write("CHANGELOG.md", read("CHANGELOG.md").replace(WAITING, f"{WAITING}\n\n{messages[0]}\n\nNothing yet.\n\n{title}", 1))

    write("Cargo.toml", replace(read("Cargo.toml"), r'^version = ".+"$', f'version = "{new}"', "version in Cargo.toml"))
    subprocess.run(["cargo", "update", "--workspace", "--offline", "--quiet"], cwd=ROOT, check=True)

    link = rf'git = "{re.escape(HOME)}"(, tag = "[^"]+")?'
    readme = replace(read("README.md"), link, f'git = "{HOME}", tag = "v{new}"', "dependency in README.md")
    status = r"early, before the first release\.|early\. The newest version is \[[^\n]*?\)\."
    readme = replace(readme, status, f"early. The newest version is [{new}]({HOME}/releases/tag/v{new}).", "status in README.md")
    write("README.md", readme.replace(", from the first version on", ""))
    check(f"v{new}")
    print("Now read the changes with git diff, and go on with docs/RELEASE.md")


def check(tag):
    now = version()
    if tag != f"v{now}":
        sys.exit(f"The tag is {tag}, but Cargo.toml has the version {now}")
    if section(f"## {now},") is None:
        sys.exit(f"CHANGELOG.md says nothing about {now}")
    if f'tag = "{tag}"' not in read("README.md"):
        sys.exit(f"README.md doesn't use {tag}")
    print(f"Everything says {now}")


def notes():
    now = version()
    # Before `prepare`, for trying it out, what will become the notes.
    changes = section(f"## {now},") or section(WAITING)
    # Links in the repository lead nowhere from a page of a version.
    changes = re.sub(r"\]\((?!https?:|#)([^)]+)\)", rf"]({HOME}/blob/v{now}/\1)", changes)
    print(f"""The rules of Magic as a library. An unofficial fan project, not affiliated with Wizards of the Coast.

## Download

Each file has the program `rules-cli`, the C library, and ready-made files for Python, C#, C and JavaScript.

| Your system | File |
|---|---|
| Windows | `openmagic-stack-{now}-windows-x64.zip` |
| Mac with an M chip | `openmagic-stack-{now}-macos-arm64.tar.gz` |
| Mac with an Intel chip | `openmagic-stack-{now}-macos-x64.tar.gz` |
| Linux | `openmagic-stack-{now}-linux-x64.tar.gz`, or `linux-arm64` |
| Browsers and Node | `openmagic-stack-{now}-browser.zip` |

They aren't signed, so Windows and macOS warn about them. The README inside says what to do. In Rust, no download is needed:

```toml
rules-core = {{ git = "{HOME}", tag = "v{now}" }}
```

## What's in it

{changes}""")


def licenses(package):
    """The licenses of all libraries that end up in what this package builds."""
    command = ["cargo", "metadata", "--format-version", "1", "--locked"]
    about = json.loads(subprocess.run(command, cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout)
    packages = {p["id"]: p for p in about["packages"]}
    needs = {node["id"]: node["deps"] for node in about["resolve"]["nodes"]}
    todo = [p["id"] for p in about["packages"] if p["name"] == package]
    used = set()
    while todo:
        one = todo.pop()
        # A macro runs while the program is built, and nothing of it is inside.
        if one in used or any("proc-macro" in target["kind"] for target in packages[one]["targets"]):
            continue
        used.add(one)
        todo += [d["pkg"] for d in needs[one] if any(kind["kind"] is None for kind in d["dep_kinds"])]
    out, mit = [], None
    for p in sorted((packages[i] for i in used if packages[i]["source"]), key=lambda p: p["name"]):
        title = f"{p['name']} {p['version']}"
        folder = pathlib.Path(p["manifest_path"]).parent
        texts = {f.name: f.read_text(encoding="utf-8", errors="replace").strip()
                 for f in sorted(folder.iterdir()) if f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "UNLICENSE"))}
        if not texts:
            sys.exit(f"{title} comes without the text of its license")
        mit = mit or next((t for t in texts.values() if "Permission is hereby granted" in t), None)
        out.append(f"{title}\n{'=' * len(title)}\nLicense: {p['license']}\n{p['repository'] or ''}\n\n" + "\n\n".join(texts.values()))
    permission = mit[mit.index("Permission is hereby granted"):]
    return "\n\n\n".join([RUST + permission, *out]) + "\n"


def pack(system):
    now = version()
    name = f"openmagic-stack-{now}-{system}"
    out = ROOT / "target" / "packages"
    folder = out / name
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    family = system.split("-")[0]
    if system == "browser":
        for kind in ["web", "nodejs"]:
            subprocess.run(["sh", "crates/wasm/build.sh", kind], cwd=ROOT, check=True)
            shutil.copytree(ROOT / "crates/wasm/pkg", folder / kind)
        # So that Node takes the file as what it is, whatever the project around it is.
        (folder / "nodejs" / "package.json").write_text('{ "type": "commonjs" }\n', encoding="utf-8")
        # The engine takes them as one text, in the order of `magic_cards` in crates/cards.
        data = ROOT / "crates/cards/data/magic"
        (folder / "cards").mkdir()
        cards = [(data / f"{part}.jsonl").read_bytes() for part in ["tokens", "cards", "stickers", "dungeons"]]
        (folder / "cards" / "cards.jsonl").write_bytes(b"\n".join(cards))
        for file in ["formats.json", "pools.txt", "decks.txt"]:
            shutil.copy2(data / file, folder / "cards")
        readme, package = BROWSER, "rules-wasm"
    else:
        built = ROOT / "target" / "release"
        for file in FILES[family]:
            shutil.copy2(built / file, folder)
        if family == "macos":
            # Programs that link the library look for it beside them, not where it was built.
            library = folder / "librules.dylib"
            subprocess.run(["install_name_tool", "-id", "@rpath/librules.dylib", library], check=True)
            subprocess.run(["codesign", "--force", "--sign", "-", library], check=True)
        shutil.copy2(ROOT / "crates/ffi/include/rules.h", folder)
        shutil.copytree(ROOT / "bindings", folder / "bindings", ignore=shutil.ignore_patterns("test.sh", "__pycache__", "bin", "obj"))
        readme, package = PROGRAMS, "rules-ffi"
    program, library = FILES.get(family, ["", ""])[:2]
    here = ".\\" if family == "windows" else "./"
    text = (readme + LEGAL).format(version=now, system=system, home=HOME, program=program, here=here, library=library, unsigned=UNSIGNED.get(family))
    (folder / "README.md").write_text(text, encoding="utf-8", newline="\n")
    (folder / "LICENSES-OF-LIBRARIES.txt").write_text(licenses(package), encoding="utf-8", newline="\n")
    for file in ["LICENSE", "NOTICE.md", "docs/messages.d.ts"]:
        shutil.copy2(ROOT / file, folder)

    if family in ["linux", "macos"]:
        # Keeps the mark that makes the program one that can be started.
        file = out / f"{name}.tar.gz"
        with tarfile.open(file, "w:gz") as tar:
            tar.add(folder, name)
    else:
        file = out / f"{name}.zip"
        with zipfile.ZipFile(file, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
            for f in sorted(folder.rglob("*")):
                archive.write(f, pathlib.Path(name) / f.relative_to(folder))
    print(f"{file.relative_to(ROOT)}: {file.stat().st_size / 1e6:.1f} MB")


def attempt(system):
    """Plays with what somebody gets who downloads the file, away from everything that was built here."""
    now = version()
    name = f"openmagic-stack-{now}-{system}"
    family = system.split("-")[0]
    file = ROOT / "target" / "packages" / (name + (".tar.gz" if family in ["linux", "macos"] else ".zip"))

    def run(*command, **more):
        print("+", *command, flush=True)
        subprocess.run(command, cwd=folder, check=True, **more)

    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as place:
        shutil.unpack_archive(file, place, **({"filter": "data"} if file.suffix == ".gz" else {}))
        folder = pathlib.Path(place) / name
        if system == "browser":
            (folder / "try.cjs").write_text(NODE, encoding="utf-8")
            return run("node", "try.cjs")
        program, library = (str(folder / f) for f in FILES[family][:2])
        run(program, "play", "--seed", "1", input=b"0\n" * 100_000, stdout=subprocess.DEVNULL)
        game = subprocess.run([program, "--format", "modern", "--seed", "1"], check=True, capture_output=True).stdout
        # It has to be the same game on every system.
        print("The game with seed 1:", hashlib.sha256(game.replace(b"\r\n", b"\n")).hexdigest()[:16])
        for path in [program, library]:
            run(sys.executable, "bindings/python/many_games.py", path, "2")
        if shutil.which("node"):
            run("node", "bindings/node/play.mjs", program)
        if family != "windows":
            run("cc", "-Wall", "-Werror", "bindings/c/play.c", "-I.", "-L.", "-lrules", f"-Wl,-rpath,{folder}", "-o", "try-c")
            run(str(folder / "try-c"))
        if shutil.which("dotnet"):
            places = {"linux": "LD_LIBRARY_PATH", "macos": "DYLD_LIBRARY_PATH", "windows": "PATH"}
            path = str(folder) + os.pathsep + os.environ.get(places[family], "")
            # The newest .NET will do, too.
            env = {**os.environ, places[family]: path, "DOTNET_ROLL_FORWARD": "Major"}
            run("dotnet", "run", "--project", "bindings/csharp", "--", "0", env=env, stdout=subprocess.DEVNULL)
    print(f"{file.name} works")


if __name__ == "__main__":
    if sys.platform == "win32":
        sys.stdout.reconfigure(encoding="utf-8")
    match sys.argv[1:]:
        case ["prepare", new]:
            prepare(new)
        case ["check", tag]:
            check(tag)
        case ["notes"]:
            notes()
        case ["pack", system] if system == "browser" or system.split("-")[0] in FILES:
            pack(system)
        case ["try", system] if system == "browser" or system.split("-")[0] in FILES:
            attempt(system)
        case _:
            sys.exit(__doc__)
