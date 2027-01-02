#!/bin/sh
# Builds the JavaScript package into crates/wasm/pkg.
# Usage: crates/wasm/build.sh [web|nodejs|bundler]
# Needs the target for browsers, and the wasm-bindgen program in the version Cargo.lock names:
#   rustup target add wasm32-unknown-unknown
#   cargo install wasm-bindgen-cli --version <version>
set -eu
cd "$(dirname "$0")/../.."
cargo build -p rules-wasm --profile wasm --target wasm32-unknown-unknown
# The names of the functions would be 40% of the file. Nobody but the browser's debugger needs them.
wasm-bindgen --remove-name-section --remove-producers-section --target "${1:-web}" --out-dir crates/wasm/pkg target/wasm32-unknown-unknown/wasm/rules_wasm.wasm
