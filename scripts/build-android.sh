#!/usr/bin/env bash
# Builds the Android app with the Tauri CLI. Needs the Android SDK and NDK (ANDROID_HOME and NDK_HOME set).
# The site is built first (see tauri.conf.json), which needs cargo-leptos, wasm-bindgen and wrangler.
# Arguments go to `cargo tauri android build`, e.g. `--apk --target aarch64`.
set -euo pipefail
cd "$(dirname "$0")/../crates/native"

if ! cargo tauri --version &> /dev/null; then
    cargo install tauri-cli --version "^2" --locked
fi

# The generated project is not committed.
if [ ! -d gen/android ]; then
    cargo tauri android init --ci
    cargo tauri icon icons/icon.png
fi

cargo tauri android build "$@"
