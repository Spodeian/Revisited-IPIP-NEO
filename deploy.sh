#!/usr/bin/env bash
# Cloudflare's build command, also used by .github/workflows/static.yml: installs the pinned
# tools if missing and builds the production site into dist/public (see wrangler.toml).
set -euo pipefail
cd "$(dirname "$0")"

if [ -d "/opt/buildhome" ]; then
    export CARGO_HOME="/opt/buildhome/.cargo"
    export RUSTUP_HOME="/opt/buildhome/.rustup"
else
    export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
    export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
fi

export PATH="$CARGO_HOME/bin:$HOME/.cargo/bin:/opt/buildhome/.cargo/bin:$PATH"
mkdir -p "$CARGO_HOME/bin"

SPODEIAN_GIT_TOKEN="${SPODEIAN_CORE_TOKEN:-${PRIVATE_READ_ACCESS:-${GH_PAT:-}}}"
if [ -n "$SPODEIAN_GIT_TOKEN" ]; then
    export CARGO_NET_GIT_FETCH_WITH_CLI=true
    export GIT_CONFIG_COUNT=1
    export GIT_CONFIG_KEY_0="url.https://x-access-token:${SPODEIAN_GIT_TOKEN}@github.com/.insteadOf"
    export GIT_CONFIG_VALUE_0="https://github.com/"
fi

if [ -f "$CARGO_HOME/env" ]; then
    . "$CARGO_HOME/env"
elif [ -f "$HOME/.cargo/env" ]; then
    . "$HOME/.cargo/env"
fi

if ! command -v rustup > /dev/null; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain none
fi
# rust-toolchain.toml names the toolchain.
rustup target add wasm32-unknown-unknown

LEPTOS_VERSION=0.3.14
BINDGEN_VERSION=$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p')

# fetch <url> <binary>: unpacks one binary from a release archive into Cargo's bin.
fetch() {
    curl -sSfL "$1" | tar -xzf - -C "$CARGO_HOME/bin" --strip-components=1 --wildcards "*/$2"
}
if [ "$(cargo leptos --version 2> /dev/null | awk '{print $2}')" != "$LEPTOS_VERSION" ]; then
    fetch "https://github.com/leptos-rs/cargo-leptos/releases/download/v$LEPTOS_VERSION/cargo-leptos-x86_64-unknown-linux-gnu.tar.gz" cargo-leptos
fi
if [ "$(wasm-bindgen --version 2> /dev/null | awk '{print $2}')" != "$BINDGEN_VERSION" ]; then
    fetch "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$BINDGEN_VERSION/wasm-bindgen-$BINDGEN_VERSION-x86_64-unknown-linux-musl.tar.gz" wasm-bindgen
fi
# The build checks the Worker with wrangler, found on PATH or in node_modules.
if ! command -v wrangler > /dev/null && [ ! -x node_modules/.bin/wrangler ]; then
    npm install --no-save --no-package-lock wrangler@4
fi

# fmt and clippy are the pre-merge checks' job, not the deploy's.
cargo run -p xtask -- build --env production --skip-check
