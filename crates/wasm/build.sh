#!/bin/sh
# Builds the JavaScript package into crates/wasm/pkg.
# Usage: crates/wasm/build.sh [web|nodejs|bundler]
# Needs the wasm-bindgen program in the version Cargo.lock names:
#   cargo install wasm-bindgen-cli --version <version>
set -eu
cd "$(dirname "$0")/../.."
cargo build -p rules-wasm --release --target wasm32-unknown-unknown
wasm-bindgen --target "${1:-web}" --out-dir crates/wasm/pkg target/wasm32-unknown-unknown/release/rules_wasm.wasm
