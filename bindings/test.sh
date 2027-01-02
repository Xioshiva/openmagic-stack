#!/bin/sh
# Plays a game in every language whose tools are installed: bindings/test.sh
set -e
cd "$(dirname "$0")/.."
cargo build --release -p rules-ffi -p rules-cli
target=$(cargo metadata --format-version 1 --no-deps | sed 's/.*"target_directory":"\([^"]*\)".*/\1/')/release
library=$(ls "$target"/librules.so "$target"/librules.dylib "$target"/rules.dll 2>/dev/null | head -n 1)
export LD_LIBRARY_PATH="$target" DYLD_LIBRARY_PATH="$target"
temporary=$(mktemp -d)
trap 'rm -r "$temporary"' EXIT

echo "C"
cc -Wall -Werror bindings/c/play.c -Icrates/ffi/include -L"$target" -lrules -o "$temporary/play"
"$temporary/play"
if command -v python3 >/dev/null; then
    echo "Python, with the library and with the program"
    python3 bindings/python/many_games.py "$library" 2
    python3 bindings/python/many_games.py "$target/rules-cli" 2
    yes 0 | python3 bindings/python/play.py "$library" | tail -n 1
fi
if command -v node >/dev/null; then
    echo "JavaScript"
    node bindings/node/play.mjs "$target/rules-cli"
fi
if command -v dotnet >/dev/null; then
    echo "C#"
    cp bindings/csharp/* "$temporary"
    (cd "$temporary" && dotnet run -- 0 | tail -n 1)
fi
