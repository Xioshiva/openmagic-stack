#!/bin/sh
# Puts the whole interface, engine included, into one HTML file that opens
# without a web server: crates/wasm/build.sh web && web/bundle.sh game.html
# A second file name puts the definitions of the real cards in as well.
set -eu
out=$(realpath "${1:?usage: web/bundle.sh OUTPUT.html [CARDS.json]}")
cards=${2:+$(realpath "$2")}
cd "$(dirname "$0")"
script=$(mktemp)
trap 'rm -f "$script"' EXIT
npx --yes esbuild@0.25.0 main.js --bundle --minify --format=esm --log-level=warning --outfile="$script" --allow-overwrite
SCRIPT=$script node - "$out" "$cards" <<'JS'
const fs = require('node:fs')
const safe = js => js.replace(/<\/(script)/gi, '<\\/$1')
const cards = process.argv[3] && JSON.stringify(fs.readFileSync(process.argv[3], 'utf8')).replace(/</g, '\\u003c')
const wasm = fs.readFileSync('../crates/wasm/pkg/rules_wasm_bg.wasm').toString('base64')
const page = fs.readFileSync('index.html', 'utf8')
  .replace('<link rel="stylesheet" href="style.css">', () => `<style>\n${fs.readFileSync('style.css', 'utf8')}</style>`)
  .replace('<script type="module" src="main.js"></script>', () =>
    `<script>globalThis.RULES_WASM = Uint8Array.from(atob("${wasm}"), c => c.charCodeAt(0))</script>\n` +
    (cards ? `<script>globalThis.REAL_CARDS = ${cards}</script>\n` : '') +
    `<script type="module">${safe(fs.readFileSync(process.env.SCRIPT, 'utf8'))}</script>`)
fs.writeFileSync(process.argv[2], page)
console.log(`${process.argv[2]}: ${(page.length / 1e6).toFixed(1)} MB`)
JS
