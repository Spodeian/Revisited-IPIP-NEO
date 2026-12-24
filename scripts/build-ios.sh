#!/usr/bin/env bash
# Builds the iOS app with the Tauri CLI. Needs macOS with Xcode.
# The site is built first (see tauri.conf.json), which needs cargo-leptos, wasm-bindgen and wrangler.
# Arguments go to `cargo tauri ios build`, e.g. `--target aarch64-sim`.
set -euo pipefail
cd "$(dirname "$0")/../crates/native"

if ! cargo tauri --version &> /dev/null; then
    cargo install tauri-cli --version "^2" --locked
fi

# The generated project is not committed.
if [ ! -d gen/apple ]; then
    cargo tauri ios init --ci
    cargo tauri icon icons/icon.png
fi

cargo tauri ios build "$@"
